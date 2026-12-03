//! AI translation client (OpenRouter + Local OpenAI-compatible + Native Ollama)
//! designed for semantic, idiomatic, humor-preserving game localization.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::thread;
use std::time::Duration;

use anyhow::{anyhow, Result};
use indexmap::IndexMap;
use regex::Regex;
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use serde_json::{json, Map, Value};

use crate::config::{AppConfig, ProviderConfig};
use crate::ftl::{
    is_pure_fluent_reference, normalize_fluent_select_layout, validate_ftl_translation,
};
use crate::glossary::{Glossary, GlossaryTerm};
use crate::guidebook::validate_guidebook_translation;
use crate::storage::TranslationEntry;

#[derive(Debug, Clone, Default)]
pub struct UsageStats {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost_usd: f64,
    pub requests: i64,
}

impl UsageStats {
    pub fn total_tokens(&self) -> i64 {
        self.prompt_tokens + self.completion_tokens
    }

    pub fn add(&mut self, other: &UsageStats) {
        self.prompt_tokens += other.prompt_tokens;
        self.completion_tokens += other.completion_tokens;
        self.cached_tokens += other.cached_tokens;
        self.reasoning_tokens += other.reasoning_tokens;
        self.cost_usd += other.cost_usd;
        self.requests += other.requests;
    }
}

#[derive(Debug, Clone)]
pub struct AiItemResult {
    pub entry_id: i64,
    pub translation: String,
    pub note: String,
    pub needs_review: bool,
    pub warnings: Vec<String>,
}

static JSON_FENCE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)```(?:json)?\s*([\s\S]*?)\s*```").unwrap());
static ACCENT_PAIR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(accent-[a-z0-9_-]+?)-(?:words(?:-replace)?|replacement)-(\d+)$").unwrap()
});

fn extract_openai_usage(data: &Value) -> UsageStats {
    let Some(usage) = data.get("usage").and_then(|v| v.as_object()) else {
        return UsageStats {
            requests: 1,
            ..Default::default()
        };
    };

    let prompt_tokens = usage
        .get("prompt_tokens")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let completion_tokens = usage
        .get("completion_tokens")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let cached_tokens = usage
        .get("prompt_tokens_details")
        .and_then(|v| v.get("cached_tokens"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let reasoning_tokens = usage
        .get("completion_tokens_details")
        .and_then(|v| v.get("reasoning_tokens"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let cost_usd = usage
        .get("cost")
        .or_else(|| usage.get("total_cost"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    UsageStats {
        prompt_tokens,
        completion_tokens,
        cached_tokens,
        reasoning_tokens,
        cost_usd,
        requests: 1,
    }
}

fn extract_ollama_usage(data: &Value) -> UsageStats {
    UsageStats {
        prompt_tokens: data
            .get("prompt_eval_count")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        completion_tokens: data.get("eval_count").and_then(|v| v.as_i64()).unwrap_or(0),
        requests: 1,
        ..Default::default()
    }
}

pub fn extract_json_payload(raw_text: &str) -> Result<Value> {
    let text = raw_text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(v);
    }

    if let Some(caps) = JSON_FENCE_RE.captures(text) {
        if let Ok(v) = serde_json::from_str::<Value>(caps[1].trim()) {
            return Ok(v);
        }
    }

    if let (Some(s), Some(e)) = (text.find('{'), text.rfind('}')) {
        if e > s {
            if let Ok(v) = serde_json::from_str::<Value>(&text[s..=e]) {
                return Ok(v);
            }
        }
    }

    if let (Some(s), Some(e)) = (text.find('['), text.rfind(']')) {
        if e > s {
            if let Ok(v) = serde_json::from_str::<Value>(&text[s..=e]) {
                return Ok(v);
            }
        }
    }

    let preview: String = text.chars().take(300).collect();
    Err(anyhow!(
        "LLM did not return valid JSON. Raw preview: {:?}",
        preview
    ))
}

pub struct LLMClient {
    pub provider: ProviderConfig,
    pub max_retries: usize,
    pub total_usage: UsageStats,
    pending_usage: UsageStats,
    http: Client,
}

impl LLMClient {
    pub fn new(
        provider: ProviderConfig,
        timeout_seconds: u64,
        max_retries: usize,
    ) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(timeout_seconds))
            .build()?;
        Ok(Self {
            provider,
            max_retries: max_retries.max(1),
            total_usage: UsageStats::default(),
            pending_usage: UsageStats::default(),
            http,
        })
    }

    pub fn drain_usage(&mut self) -> UsageStats {
        std::mem::take(&mut self.pending_usage)
    }

    fn record_usage(&mut self, stats: UsageStats) {
        self.total_usage.add(&stats);
        self.pending_usage.add(&stats);
    }

    fn post_json(&self, url: &str, payload: &Value, headers: HeaderMap) -> Result<(u16, String)> {
        let resp = self
            .http
            .post(url)
            .headers(headers)
            .json(payload)
            .send()?;
        let status = resp.status().as_u16();
        let body = resp.text()?;
        Ok((status, body))
    }

    pub fn chat_json(
        &mut self,
        system_prompt: &str,
        user_prompt: &str,
        temperature: f64,
    ) -> Result<Value> {
        let mut last_err: Option<anyhow::Error> = None;
        for attempt in 1..=self.max_retries {
            match self.send_request(system_prompt, user_prompt, temperature) {
                Ok(raw) => match extract_json_payload(&raw) {
                    Ok(v) => return Ok(v),
                    Err(e) => {
                        last_err = Some(e);
                        if attempt < self.max_retries {
                            thread::sleep(Duration::from_secs((1u64 << attempt).min(10)));
                            continue;
                        }
                    }
                },
                Err((status_opt, err)) => {
                    let retryable = match status_opt {
                        Some(code) => matches!(code, 408 | 429 | 500 | 502 | 503 | 504),
                        None => true,
                    };
                    if retryable && attempt < self.max_retries {
                        let secs = if status_opt.is_some() {
                            (1u64 << attempt).min(16)
                        } else {
                            (1u64 << attempt).min(10)
                        };
                        last_err = Some(err);
                        thread::sleep(Duration::from_secs(secs));
                        continue;
                    }
                    return Err(err);
                }
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow!("LLM request failed after retries")))
    }

    fn send_request(
        &mut self,
        system_prompt: &str,
        user_prompt: &str,
        temperature: f64,
    ) -> std::result::Result<String, (Option<u16>, anyhow::Error)> {
        if self.provider.kind == "ollama" {
            self.send_ollama(system_prompt, user_prompt, temperature)
        } else {
            self.send_openai_compat(system_prompt, user_prompt, temperature)
        }
    }

    fn send_openai_compat(
        &mut self,
        system_prompt: &str,
        user_prompt: &str,
        temperature: f64,
    ) -> std::result::Result<String, (Option<u16>, anyhow::Error)> {
        let base = self.provider.base_url.trim_end_matches('/');
        let url = format!("{base}/chat/completions");
        let api_key = self.provider.resolve_api_key();

        if self.provider.name == "openrouter" && api_key.is_empty() {
            return Err((
                Some(401),
                anyhow!(
                    "OpenRouter API key not found. Set OPENROUTER_API_KEY in environment or config.json."
                ),
            ));
        }

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("SpaceStationPulsar-Translator/1.0"),
        );
        if !api_key.is_empty() {
            if let Ok(hv) = HeaderValue::from_str(&format!("Bearer {api_key}")) {
                headers.insert(AUTHORIZATION, hv);
            }
        }
        if !self.provider.site_url.is_empty() {
            if let Ok(hv) = HeaderValue::from_str(&self.provider.site_url) {
                headers.insert(HeaderName::from_static("http-referer"), hv);
            }
        }
        if !self.provider.app_name.is_empty() {
            if let Ok(hv) = HeaderValue::from_str(&self.provider.app_name) {
                headers.insert(HeaderName::from_static("x-title"), hv);
            }
        }

        let mut payload = json!({
            "model": self.provider.model,
            "temperature": temperature,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_prompt},
            ],
        });
        if self.provider.name == "openrouter" {
            if let Some(obj) = payload.as_object_mut() {
                obj.insert("response_format".to_string(), json!({"type": "json_object"}));
                obj.insert("usage".to_string(), json!({"include": true}));
            }
        }

        let (status, body) = self
            .post_json(&url, &payload, headers)
            .map_err(|e| (None, e))?;
        if status >= 400 {
            let preview: String = body.chars().take(500).collect();
            return Err((
                Some(status),
                anyhow!("HTTP {status} from {}: {preview}", self.provider.name),
            ));
        }

        let data: Value = serde_json::from_str(&body).map_err(|e| (None, e.into()))?;
        self.record_usage(extract_openai_usage(&data));

        let choices = data
            .get("choices")
            .and_then(|v| v.as_array())
            .ok_or_else(|| (None, anyhow!("Empty choices in response: {data}")))?;
        if choices.is_empty() {
            return Err((None, anyhow!("Empty choices in response: {data}")));
        }
        let content = choices[0]
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| (None, anyhow!("Unexpected message content in response")))?;
        Ok(content.to_string())
    }

    fn send_ollama(
        &mut self,
        system_prompt: &str,
        user_prompt: &str,
        temperature: f64,
    ) -> std::result::Result<String, (Option<u16>, anyhow::Error)> {
        let base = self.provider.base_url.trim_end_matches('/');
        let url = format!("{base}/api/chat");

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        let payload = json!({
            "model": self.provider.model,
            "stream": false,
            "format": "json",
            "options": {
                "temperature": temperature,
                "num_ctx": self.provider.num_ctx,
            },
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_prompt},
            ],
        });

        let (status, body) = self
            .post_json(&url, &payload, headers)
            .map_err(|e| (None, e))?;
        if status >= 400 {
            let preview: String = body.chars().take(500).collect();
            return Err((
                Some(status),
                anyhow!("HTTP {status} from {}: {preview}", self.provider.name),
            ));
        }

        let data: Value = serde_json::from_str(&body).map_err(|e| (None, e.into()))?;
        self.record_usage(extract_ollama_usage(&data));

        let content = data
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .ok_or_else(|| (None, anyhow!("Unexpected Ollama response: {data}")))?;
        Ok(content.to_string())
    }
}

fn build_batch_category_hints(entries: &[TranslationEntry], target_lang: &str) -> String {
    let mut hints: Vec<String> = Vec::new();
    let paths: Vec<String> = entries.iter().map(|e| e.rel_path.to_lowercase()).collect();
    let sources: Vec<&str> = entries.iter().map(|e| e.source_text.as_str()).collect();

    if paths.iter().any(|p| p.starts_with("accent/")) {
        hints.push(format!(
            "- SPEECH ACCENTS (`accent/*.ftl`): Entries like `*-words-N` and `*-replace*-N` / `*-replacement-N` \
             are live in-game chat word-replacement dictionaries (trigger word -> accented replacement), plus chat prefixes/suffixes. \
             Adapt BOTH trigger and replacement naturally into {target_lang} chat words and the corresponding dialect/accent/slang \
             (pirate, cowboy, mobster, German, animal sounds, etc.) so players typing in {target_lang} actually trigger the accent! \
             Keep each numbered trigger/replacement pair cohesive."
        ));
    }

    if paths
        .iter()
        .any(|p| p.starts_with("commands/") || p.starts_with("administration/commands/"))
    {
        hints.push(
            "- CONSOLE COMMANDS (`commands/`): Keep actual console command names (e.g. `delaystart`, `announce`, `tp`) \
             UNTRANSLATED in English because players type them in the debug/chat console. Translate help text and argument \
             placeholders like `<message>` / `[seconds]` naturally."
                .to_string(),
        );
    }

    if paths.iter().any(|p| p.starts_with("datasets/names/")) {
        hints.push(format!(
            "- NAME DATASETS (`datasets/names/`): For ordinary personal/species names, transliterate cleanly into \
             {target_lang} (matching grammatical gender for `first_male`/`first_female`). For comedic/pun datasets \
             (clown, mime, borg, atv, etc.), adapt the joke or wordplay naturally."
        ));
    }

    if target_lang.to_lowercase().starts_with("ru") {
        if paths.iter().any(|p| p == "datasets/names/diona_last.ftl") {
            hints.push(
                "- DIONA SECOND NAMES (`datasets/names/diona_last.ftl`): Forms poetic Russian names together with \
                 `diona_first.ftl` (e.g. `Мох Спокойствия`, `Зима Гнева`, `Лепесток Гармонии`). \
                 Translate EVERY entry in GENITIVE CASE (родительный падеж) capitalized: \
                 `Peace` -> `Мира`, `Harmony` -> `Гармонии`, `Wrath` -> `Гнева`, `Calmness` -> `Спокойствия`, \
                 `Quietude` -> `Тишины`, `Serendipity` -> `Счастливого Случая`."
                    .to_string(),
            );
        }

        if paths.iter().any(|p| p == "species/namepreset.ftl") {
            hints.push(
                "- DIONA NAME TEMPLATE (`species/namepreset.ftl`): For `namepreset-thefirstoflast` (`The {$first} of {$last}`), \
                 use `{$first} {$last}` (without «из») so genitive `diona_last.ftl` reads naturally (`Зима Гнева`, `Мох Спокойствия`)."
                    .to_string(),
            );
        }

        if paths.iter().any(|p| p == "identity/identity-system.ftl") {
            hints.push(
                "- GENDER-NEUTRAL AGE (`identity/identity-system.ftl`): `identity-age-*` is inserted after ANY species name \
                 of ANY grammatical gender (`Он человек ...`, `Она диона ...`). Use gender-neutral phrases: \
                 `identity-age-young = молодого возраста`, `identity-age-middle-aged = среднего возраста`, \
                 `identity-age-old = пожилого возраста`."
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "character-appearance/components/humanoid-appearance-component.ftl")
        {
            hints.push(
                "- HUMANOID EXAMINE (`humanoid-appearance-component.ftl`): Since `$age` is `молодого/среднего/пожилого возраста`, \
                 translate `humanoid-appearance-component-examine` cleanly without parentheses: \
                 `{ CAPITALIZE(SUBJECT($user)) } — { $species } { $age }.`"
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "interaction/smart-equip-system.ftl")
        {
            hints.push(
                "- SMART EQUIP SLOTS (`interaction/smart-equip-system.ftl`): `$slotName` arrives as a raw English slot ID \
                 (`back`, `belt`, `pocket1`, `pocket2`, `suitstorage`). ALWAYS wrap `$slotName` in a multiline Fluent select:\n\
                   { $slotName ->\n\
                       [back] «спина»\n\
                       [belt] «пояс»\n\
                       [pocket1] «левый карман»\n\
                       [pocket2] «правый карман»\n\
                       [suitstorage] «крепление на костюме»\n\
                      *[other] «{ $slotName }»\n\
                   }"
                    .to_string(),
            );
        }

        if paths.iter().any(|p| p == "tools/tool-qualities.ftl") {
            hints.push(
                "- TOOL QUALITIES (`tools/tool-qualities.ftl`): Write all `tool-quality-*-name` entries in LOWERCASE \
                 (`нарезание`, `отпиливание`, `раскатывание`, `закрепление`, `сварка`, `откручивание`, `копание`) \
                 because they are inserted mid-sentence."
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "tools/components/tool-component.ftl")
        {
            hints.push(
                "- TOOL EXAMINE (`tools/components/tool-component.ftl`): `$qualities` arrives in nominative case \
                 (`нарезание и отпиливание`). Do NOT use `для {$qualities}`! Write: \
                 `Назначение инструмента: [color=yellow]{ $qualities }[/color].`"
                    .to_string(),
            );
        }

        if paths.iter().any(|p| p == "reagents/meta/physical-desc.ftl") {
            hints.push(
                "- REAGENT PHYSICAL DESCRIPTIONS (`reagents/meta/physical-desc.ftl`): Inserted directly before the neuter \
                 noun `химическое вещество` (`тёмно-красное непрозрачное химическое вещество`). \
                 Translate EVERY adjective/participle strictly in NEUTER SINGULAR NOMINATIVE lowercase \
                 (`непрозрачное`, `вязкое`, `шипучее`, `густое`, `мутное`, `кислое`, `кристаллическое`, `слизистое`, \
                 `холодное`, `сладкое`, `едкое`). Prepositional phrases (`без запаха`, `с экзотическим запахом`) are OK when needed."
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "chemistry/solution/components/shared-solution-container-component.ftl")
        {
            hints.push(
                "- SOLUTION EXAMINE (`shared-solution-container-component.ftl`): `$colorName` and `$desc` are NEUTER \
                 adjectives (`тёмно-красное непрозрачное`). Keep BOTH branches of `$chemCount` in NEUTER gender \
                 (`[1] химическое вещество.` and `*[other] смешанное химическое вещество.`) so grammar ALWAYS agrees! \
                 Use ` ед.` instead of English `u` for reagent volume."
                    .to_string(),
            );
        }

        if paths.iter().any(|p| p == "chat/managers/chat-manager.ftl") {
            hints.push(
                "- ANNOUNCEMENTS (`chat/managers/chat-manager.ftl`): `$sender` arrives in nominative case \
                 (`Центральное Командование`). Do NOT write `Объявление от {$sender}:` — write `Объявление ({$sender}):`!"
                    .to_string(),
            );
        }

        if paths.iter().any(|p| p == "robust-toolbox/_engine_lib.ftl") {
            hints.push(
                "- ENGINE GRAMMAR LIBRARY (`robust-toolbox/_engine_lib.ftl`): Russian has NO definite article -> \
                 `zzzz-the = { $ent }`. Translate pronoun selectors into natural Russian by `GENDER($ent)`: \
                 `zzzz-subject-pronoun` (он/она/они/оно), `zzzz-object-pronoun` (его/её/их/его), \
                 `zzzz-dat-object` (ему/ей/им/ему), `zzzz-genitive` (него/неё/них/него), \
                 `zzzz-possessive-pronoun` & `zzzz-possessive-adjective` (его/её/их/его), \
                 `zzzz-reflexive-pronoun` (сам/сама/сами/само), `zzzz-conjugate-have` (имеют/имеет)."
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "robust-toolbox/color-naming.ftl")
        {
            hints.push(
                "- COLOR NAMING (`robust-toolbox/color-naming.ftl`): Used before neuter `химическое вещество`! \
                 Use HYPHENATED Russian compound forms in NEUTER gender so every combination reads like native Russian:\n\
                   * `color-hue-lightness = {$lightness}-{$hue}` with `color-dark = тёмно`, `color-light = светло`, \
                 `color-very-dark = очень тёмно`, `color-very-light = очень светло` (-> `тёмно-красное`, `светло-синее`)\n\
                   * `color-hue-chroma = {$chroma}-{$hue}` with `color-pale = бледно`, `color-gray-adjective = серо`, \
                 `color-strong = ярко` (-> `бледно-розовое`, `ярко-зелёное`)\n\
                   * `color-hue-chroma-lightness = {$lightness}-{$chroma}-{$hue}`\n\
                   * All base & mixed hues in NEUTER singular (`красное`, `синее`, `голубое`, `зелёное`, `жёлтое`, \
                 `оранжевое`, `розовое`, `фиолетовое`, `коричневое`, `белое`, `серое`, `чёрное`, `розовато-красное`, etc.)."
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "access/systems/access-reader-system.ftl")
        {
            hints.push(
                "- ACCESS READER EXAMINE (`access/systems/access-reader-system.ftl`): Avoid tautology `Доступ ... с доступом {$access}` \
                 and hanging nominative after `с доступом`! Write cleanly with a colon so any access level (`Служба безопасности`, \
                 `Медицинский`, `Командование`) reads naturally:\n\
                   * `access-reader-examination = Обычно требуется уровень доступа: {$access}.`\n\
                   * `access-reader-examination-functionality-restricted = Для некоторых функций может потребоваться уровень доступа: {$access}.`\n\
                   * `access-reader-access-settings-modified-message = [italic]Считыватель доступа перенастроен на уровень доступа: {$access}.[/italic]`"
                    .to_string(),
            );
        }

        if paths
            .iter()
            .any(|p| p == "power/components/power-receiver-component.ftl")
        {
            hints.push(
                "- POWER RECEIVER EXAMINE (`power/components/power-receiver-component.ftl`): Avoid stiff calque `Похоже, это под напряжением.`! \
                 Translate naturally as a cohesive set:\n\
                   * `power-receiver-component-on-examine-main = Похоже, питание {$stateText}.`\n\
                   * `power-receiver-component-on-examine-powered = [color=darkgreen]имеется[/color]`\n\
                   * `power-receiver-component-on-examine-unpowered = [color=darkred]отсутствует[/color]`"
                    .to_string(),
            );
        }
    }

    if entries.iter().any(|e| e.entry_kind == "guidebook") {
        hints.push(
            "- GUIDEBOOK / SERVER INFO (`entry_kind == guidebook`): Player-facing manual pages (pseudo-XAML / Markdown + SS14 BBCode).\n\
               * Keep Markdown headings (`# `, `## `, `### `) and bullet prefixes (`- `) EXACTLY at the same level.\n\
               * Keep `[keybind=\"...\"]` and `[protodata=...]` tags 100% VERBATIM.\n\
               * In `[textlink=\"Visible Text\" link=\"TargetGuideId\"]`, translate ONLY `Visible Text` and keep `link=\"TargetGuideId\"` 100% UNCHANGED!\n\
               * Keep `[color=...]`, `[bold]`, `[italic]`, `[bolditalic]`, `[head=...]` balanced and intact.\n\
               * NEVER insert raw XML layout tags (`<Box>`, `<GuideEntityEmbed>`, `<Document>`, etc.) inside a text segment.\n\
               * For short XML attribute captions (`attr == caption` or `attr == text`), translate concisely as a short UI label on one line.\n\
               * Write clear, engaging, native Russian prose matching SS14 Russian terminology."
                .to_string(),
        );
    }

    if entries.iter().any(|e| e.entry_kind == "map") {
        hints.push(
            "- MAP ENTITY OVERRIDES (`entry_kind == map`): Overridden room/airlock/alarm/APC/device names & descriptions placed on station maps.\n\
               * For names (`_pulsar/map-names.ftl`): concise, natural Russian room/device labels without trailing periods \
             (`Security Checkpoint` -> `КПП Службы безопасности`, `Psych office` -> `Кабинет психолога`, \
             `Bridge Air Alarm` -> `Воздушная тревога — Мостик`, `AI Core APC` -> `ЛКП — Ядро ИИ`, `Red Armory` -> `Красная оружейная`).\n\
               * Keep common SS14 abbreviations consistent (`APC` -> `ЛКП`, `SMES` -> `СМЭС`, `AI` -> `ИИ`, `R&D` -> `НИО`, `EVA` -> `ВКД`, `ID` -> `ID`)."
                .to_string(),
        );
    }

    if paths
        .iter()
        .any(|p| p.contains("debugging/") || p.contains("marker"))
    {
        hints.push(
            "- DEBUG/MAPPING ENTITIES: Keep technical debug/marker entity names concise and readable; do NOT set \
             `needs_review: true` unless genuinely broken."
                .to_string(),
        );
    }

    if entries.iter().any(|e| e.attr == "suffix") {
        hints.push(
            "- ENTITY SUFFIXES (`.suffix`): Displayed in parentheses next to the entity name (e.g. `шкаф (заполненный)`, \
             `карта (синяя)`). Check the sibling entity name or `context.inherited_name` to agree in grammatical gender and number!"
                .to_string(),
        );
    }

    const GRAMMAR_FNS: &[&str] = &[
        "CONJUGATE-",
        "MAKEPLURAL(",
        "MANY(",
        "INDEFINITE(",
        "SUBJECT(",
        "POSS-ADJ(",
        "OBJECT(",
    ];
    if !target_lang.to_lowercase().starts_with("en")
        && sources
            .iter()
            .any(|s| GRAMMAR_FNS.iter().any(|fn_name| s.contains(fn_name)))
    {
        hints.push(
            "- SS14 GRAMMAR FUNCTIONS IN NON-ENGLISH LOCALES:\n\
               * NEVER output `CONJUGATE-BE`, `CONJUGATE-HAVE`, `CONJUGATE-BASIC`, `MAKEPLURAL`, `MANY`, or `INDEFINITE`.\n\
               * ALWAYS keep EVERY `$variable` from the source (do NOT drop `$target`!). `POSS-ADJ($target)` (его/её/их), \
             `SUBJECT($target)`, `THE($var)`, and `CAPITALIZE(...)` work natively in SS14!\n\
               * When Russian verb/adjective endings depend on gender, use a MULTILINE `GENDER($target)` select expression \
             (EVERY `[variant]` AND the closing `}` MUST be on its own newline `\\n`, even inside `[color=...]...[/color]`!):\n\
                 [color=brown]{ GENDER($target) ->\n\
                     [male] Он пьян...\n\
                     [female] Она пьяна...\n\
                     [epicene] Они пьяны...\n\
                    *[other] Оно пьяно...\n\
                 }[/color]"
                .to_string(),
        );
    }

    if hints.is_empty() {
        String::new()
    } else {
        format!("\nCONTEXT-SPECIFIC RULES FOR THIS BATCH:\n{}\n", hints.join("\n"))
    }
}

pub fn build_system_prompt(
    source_lang: &str,
    target_lang: &str,
    glossary: &Glossary,
    matched_terms: &[GlossaryTerm],
    category_hints: &str,
) -> String {
    let lang_label = if glossary.language_name.is_empty() {
        target_lang
    } else {
        &glossary.language_name
    };

    let style_lines = glossary
        .style_guide
        .iter()
        .map(|r| format!("- {r}"))
        .collect::<Vec<_>>()
        .join("\n");

    let terms_block = if matched_terms.is_empty() {
        "(No specific glossary terms triggered for this batch.)".to_string()
    } else {
        matched_terms
            .iter()
            .map(|t| {
                if t.note.is_empty() {
                    format!("- {} => {}", t.source, t.target)
                } else {
                    format!("- {} => {} — {}", t.source, t.target, t.note)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let examples_block = if glossary.idiom_examples.is_empty() {
        String::new()
    } else {
        let ex_parts: Vec<String> = glossary
            .idiom_examples
            .iter()
            .take(10)
            .map(|ex| {
                format!(
                    "  Source: \"{}\"\n  BAD (literal): \"{}\"\n  GOOD (idiomatic): \"{}\"\n  Why: {}",
                    ex.source, ex.bad_literal, ex.good_idiomatic, ex.note
                )
            })
            .collect();
        format!("\nEXAMPLES OF MEANING-FIRST ADAPTATION:\n{}\n", ex_parts.join("\n\n"))
    };

    format!(
        "You are a senior video-game localization specialist translating Space Station 14 / Space Station Pulsar from {source_lang} into {lang_label} ({target_lang}).\n\
\n\
CORE MISSION — MEANING, INTENT & HUMOR OVER LITERAL TRANSLATION:\n\
1. First understand WHAT the text actually means in the context of Space Station 14 (a chaotic sci-fi space station simulation full of corporate satire, dark comedy, Nanotrasen bureaucracy, clown/mime absurdity, pop-culture references, and community in-jokes).\n\
2. Translate the ORIGINAL IDEA, TONE, AND HUMOR so a native {lang_label} speaker feels the exact same comedic, technical, or atmospheric impact.\n\
3. NEVER produce stiff literal calques of English idioms, proverbs, slang, or puns. Adapt idioms and wordplay into natural {lang_label} equivalents that carry the same spirit and joke.\n\
4. Keep sibling entries cohesive: when an entity's name (`ent-Foo`) and its `.desc` / `.suffix` appear together, make sure grammar, gender, wordplay, and tone match across them!\n\
5. Whenever you adapt an idiom, pun, cultural reference, or SS14 meme — OR when the source is ambiguous and benefits from a human editor's eye — explain your choice briefly in the `note` field (in {lang_label}) and set `needs_review: true`. Leave `note` empty (`\"\"`) and `needs_review: false` for straightforward translations.\n\
\n\
FLUENT (.ftl) & SS14 TECHNICAL RULES (STRICT):\n\
- Preserve ALL Fluent variables from the source (`{{$user}}`, `{{$target}}`, `{{$count}}`, etc.) — do NOT omit any `$variable`.\n\
- Preserve ALL SS14 BBCode markup tags exactly: `[color=red]...[/color]`, `[bold]...[/bold]`, `[italic]...[/italic]`, `[font=...]`, `[bullet/]`, `[keybind=\"...\"]`.\n\
- Preserve ALL pure entity/message/term references untouched: `{{ ent-Parent }}`, `{{ ent-Parent.desc }}`, `{{ -term }}`.\n\
- Preserve valid Fluent syntax! In select expressions (`{{ $var -> ... }}` or `{{ GENDER($target) -> ... }}`), ALWAYS put each `[variant]` / `*[other]` and the closing `}}` on separate lines (`\\n`) — NEVER inline on one line!\n\
- For non-English locales, NEVER copy English-only SS14 functions (`CONJUGATE-BE`, `CONJUGATE-HAVE`, `CONJUGATE-BASIC`, `MAKEPLURAL`, `MANY`, `INDEFINITE`). Rewrite naturally using target-language grammar, `GENDER($var)` select expressions, or Fluent plural selectors.\n\
- Do NOT wrap the entire translation in extra quotation marks unless quotes exist in the source.\n\
{category_hints}\n\
STYLE GUIDE FOR {target_lang}:\n\
{style_lines}\n\
\n\
GLOSSARY TERMS FOR THIS BATCH:\n\
{terms_block}\n\
{examples_block}\n\
OUTPUT FORMAT:\n\
Return ONLY a valid JSON object of the exact shape:\n\
{{\n\
  \"items\": [\n\
    {{\n\
      \"id\": <integer entry id>,\n\
      \"translation\": \"<translated Fluent value string>\",\n\
      \"note\": \"<short translator note about idiom/pun/adaptation or empty string>\",\n\
      \"needs_review\": <true or false>\n\
    }}\n\
  ]\n\
}}\n\
Every input item MUST appear in \"items\" with the exact same integer \"id\"."
    )
}

pub fn build_refinement_system_prompt(
    source_lang: &str,
    target_lang: &str,
    glossary: &Glossary,
) -> String {
    let lang_label = if glossary.language_name.is_empty() {
        target_lang
    } else {
        &glossary.language_name
    };
    format!(
        "You are a native {lang_label} ({target_lang}) lead game localization editor reviewing AI draft translations for Space Station 14 / Space Station Pulsar (source: {source_lang}).\n\
\n\
Your job is to CRITIQUE and POLISH the draft translations:\n\
1. Eliminate English calques (\"канцелярит\", literal word-for-word phrasing, unnatural word order).\n\
2. Check every idiom, pun, sarcastic remark, or SS14 joke: if the draft flattened the joke or translated an idiom literally, rewrite it so the original wit and meaning shine naturally in {lang_label}!\n\
3. Ensure entity name + `.desc` + `.suffix` groups agree in tone, gender, and wordplay.\n\
4. Keep ALL Fluent syntax, `$variables`, `{{ ent-... }}` references, and BBCode `[color=...]` tags strictly intact. Never use English-only functions like `CONJUGATE-BE` or `MAKEPLURAL`. Always format select expressions (`->`) with newlines (`\\n`) before each `[variant]` and closing `}}`.\n\
5. Update `note` briefly if you improved an idiom/joke or want a human reviewer to inspect a creative choice.\n\
\n\
Return ONLY valid JSON:\n\
{{\n\
  \"items\": [\n\
    {{\n\
      \"id\": <integer id>,\n\
      \"translation\": \"<polished translation>\",\n\
      \"note\": \"<short note or empty string>\",\n\
      \"needs_review\": <true or false>\n\
    }}\n\
  ]\n\
}}"
    )
}

fn batch_unit_key(entry: &TranslationEntry) -> (String, String) {
    if entry.rel_path.to_lowercase().starts_with("accent/") {
        if let Some(caps) = ACCENT_PAIR_RE.captures(&entry.key) {
            return (entry.rel_path.clone(), format!("{}#{}", &caps[1], &caps[2]));
        }
    }
    (entry.rel_path.clone(), entry.key.clone())
}

pub fn group_entries_into_batches(
    entries: &[TranslationEntry],
    batch_size: usize,
    max_chars: usize,
) -> Vec<Vec<TranslationEntry>> {
    let mut unit_map: IndexMap<(String, String), Vec<TranslationEntry>> = IndexMap::new();
    for e in entries {
        if e.is_reference_only || is_pure_fluent_reference(&e.source_text) {
            continue;
        }
        let ukey = batch_unit_key(e);
        unit_map.entry(ukey).or_default().push(e.clone());
    }

    let mut batches: Vec<Vec<TranslationEntry>> = Vec::new();
    let mut cur_batch: Vec<TranslationEntry> = Vec::new();
    let mut cur_chars = 0usize;
    let mut cur_file = String::new();

    for (_, unit) in unit_map {
        let unit_chars: usize = unit.iter().map(|x| x.source_text.chars().count() + 120).sum();
        let unit_file = unit[0].rel_path.clone();
        let unit_kind = unit[0].entry_kind.as_str();

        let mut should_flush = false;
        if !cur_batch.is_empty() {
            let cur_kind = cur_batch[0].entry_kind.as_str();
            if unit_kind != cur_kind && (unit_kind == "guidebook" || cur_kind == "guidebook") {
                should_flush = true;
            } else if cur_batch.len() + unit.len() > batch_size || cur_chars + unit_chars > max_chars
            {
                should_flush = true;
            } else if unit_file != cur_file && cur_batch.len() >= (batch_size / 2).max(4) {
                should_flush = true;
            }
        }

        if should_flush {
            batches.push(std::mem::take(&mut cur_batch));
            cur_chars = 0;
        }

        cur_batch.extend(unit);
        cur_chars += unit_chars;
        cur_file = unit_file;
    }

    if !cur_batch.is_empty() {
        batches.push(cur_batch);
    }
    batches
}

fn serialize_entries_for_prompt(
    entries: &[TranslationEntry],
    per_item_hints: Option<&HashMap<i64, String>>,
) -> Vec<Value> {
    let mut payload = Vec::with_capacity(entries.len());
    for e in entries {
        let mut item = Map::new();
        item.insert("id".to_string(), json!(e.id));
        item.insert("file".to_string(), json!(e.rel_path));
        item.insert("key".to_string(), json!(e.full_key()));
        item.insert("kind".to_string(), json!(e.entry_kind));
        item.insert("source".to_string(), json!(e.source_text));
        if e.context.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
            item.insert("context".to_string(), e.context.clone());
        }
        if let Some(hint) = per_item_hints.and_then(|m| m.get(&e.id)) {
            let cur_tr = e.effective_translation();
            if !cur_tr.is_empty() {
                item.insert("current_translation".to_string(), json!(cur_tr));
            }
            item.insert("grammar_issue_to_fix".to_string(), json!(hint));
        } else if e.status == "outdated" && !e.effective_translation().is_empty() {
            item.insert(
                "previous_translation".to_string(),
                json!(e.effective_translation()),
            );
        }
        payload.push(Value::Object(item));
    }
    payload
}

#[derive(Debug, Clone)]
struct ParsedAiItem {
    translation: String,
    note: String,
    needs_review: bool,
}

fn parse_items_response(raw_resp: &Value) -> Result<HashMap<i64, ParsedAiItem>> {
    let items_list = if let Some(obj) = raw_resp.as_object() {
        obj.get("items").and_then(|v| v.as_array())
    } else {
        raw_resp.as_array()
    }
    .ok_or_else(|| anyhow!("Expected JSON object with 'items' array"))?;

    let mut out = HashMap::new();
    for obj in items_list {
        let Some(m) = obj.as_object() else {
            continue;
        };
        let eid = match m.get("id") {
            Some(Value::Number(n)) => n.as_i64(),
            Some(Value::String(s)) => s.parse::<i64>().ok(),
            _ => None,
        };
        let Some(eid) = eid else {
            continue;
        };
        let translation = match m.get("translation") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        let note = match m.get("note") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        let needs_review = m
            .get("needs_review")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        out.insert(
            eid,
            ParsedAiItem {
                translation,
                note,
                needs_review,
            },
        );
    }
    Ok(out)
}

pub fn translate_batch(
    client: &mut LLMClient,
    entries: &[TranslationEntry],
    cfg: &AppConfig,
    glossary: &Glossary,
    two_pass: bool,
    human_hint: Option<&str>,
    per_item_hints: Option<&HashMap<i64, String>>,
) -> Result<Vec<AiItemResult>> {
    let mut match_texts: Vec<String> = Vec::with_capacity(entries.len() * 3);
    for e in entries {
        match_texts.push(e.source_text.clone());
        match_texts.push(e.key.clone());
        if let Some(inh) = e.context.get("inherited_name").and_then(|v| v.as_str()) {
            match_texts.push(inh.to_string());
        }
    }
    let matched_terms = glossary.match_terms(&match_texts, 40);
    let category_hints = build_batch_category_hints(entries, &cfg.target_lang);
    let sys_prompt = build_system_prompt(
        &cfg.source_lang,
        &cfg.target_lang,
        glossary,
        &matched_terms,
        &category_hints,
    );

    let mut user_obj = Map::new();
    user_obj.insert(
        "entries".to_string(),
        Value::Array(serialize_entries_for_prompt(entries, per_item_hints)),
    );
    if per_item_hints.map(|m| !m.is_empty()).unwrap_or(false) {
        user_obj.insert(
            "polish_mode_instruction".to_string(),
            json!(
                "Each entry with `grammar_issue_to_fix` currently has a Russian grammar, case-agreement, \
                 gender-agreement, or terminology defect shown in `current_translation`. \
                 Fix the defect cleanly so the result reads like native, polished Russian while preserving \
                 all Fluent syntax, variables, and BBCode tags."
            ),
        );
    }
    if let Some(h) = human_hint {
        if !h.is_empty() {
            user_obj.insert("human_translator_hint".to_string(), json!(h));
        }
    }

    let user_prompt = serde_json::to_string_pretty(&Value::Object(user_obj))?;
    let raw_resp = client.chat_json(&sys_prompt, &user_prompt, cfg.translation.temperature)?;
    let mut parsed_map = parse_items_response(&raw_resp)?;

    if two_pass && !parsed_map.is_empty() {
        let mut draft_items = Vec::new();
        for e in entries {
            let Some(d) = parsed_map.get(&e.id) else {
                continue;
            };
            let mut di = Map::new();
            di.insert("id".to_string(), json!(e.id));
            di.insert("file".to_string(), json!(e.rel_path));
            di.insert("key".to_string(), json!(e.full_key()));
            di.insert("source".to_string(), json!(e.source_text));
            di.insert("context".to_string(), e.context.clone());
            di.insert("draft_translation".to_string(), json!(d.translation));
            di.insert("draft_note".to_string(), json!(d.note));
            if let Some(hint) = per_item_hints.and_then(|m| m.get(&e.id)) {
                di.insert("grammar_issue_to_fix".to_string(), json!(hint));
            }
            draft_items.push(Value::Object(di));
        }
        if !draft_items.is_empty() {
            let refine_sys =
                build_refinement_system_prompt(&cfg.source_lang, &cfg.target_lang, glossary);
            let refine_user = serde_json::to_string_pretty(&json!({"items": draft_items}))?;
            let refine_resp = client.chat_json(
                &refine_sys,
                &refine_user,
                (cfg.translation.temperature - 0.1).max(0.2),
            )?;
            let refined_map = parse_items_response(&refine_resp)?;
            for (eid, rdata) in refined_map {
                if parsed_map.contains_key(&eid) {
                    parsed_map.insert(eid, rdata);
                }
            }
        }
    }

    let mut results: Vec<AiItemResult> = Vec::with_capacity(entries.len());
    let mut broken_for_repair: Vec<Value> = Vec::new();
    let entry_by_id: HashMap<i64, &TranslationEntry> =
        entries.iter().map(|e| (e.id, e)).collect();

    for e in entries {
        let Some(item) = parsed_map.get(&e.id) else {
            results.push(AiItemResult {
                entry_id: e.id,
                translation: String::new(),
                note: "AI omitted this entry from response.".to_string(),
                needs_review: true,
                warnings: vec!["Entry missing in AI JSON response.".to_string()],
            });
            continue;
        };

        let (tr_text, warns) = if e.entry_kind == "guidebook" {
            let t = item.translation.trim_matches(['\r', '\n']).to_string();
            let w = validate_guidebook_translation(&e.source_text, &t, !e.attr.is_empty());
            (t, w)
        } else {
            let t = normalize_fluent_select_layout(&item.translation);
            let w = validate_ftl_translation(&e.source_text, &t, &cfg.target_lang);
            (t, w)
        };

        if !warns.is_empty() && cfg.translation.auto_repair_fluent {
            broken_for_repair.push(json!({
                "id": e.id,
                "key": e.full_key(),
                "source": e.source_text,
                "broken_translation": tr_text,
                "validation_errors": warns,
            }));
        }

        results.push(AiItemResult {
            entry_id: e.id,
            translation: tr_text,
            note: item.note.clone(),
            needs_review: item.needs_review,
            warnings: warns,
        });
    }

    if !broken_for_repair.is_empty() {
        let has_guidebook_repair = broken_for_repair.iter().any(|b| {
            b.get("id")
                .and_then(|v| v.as_i64())
                .and_then(|id| entry_by_id.get(&id))
                .map(|e| e.entry_kind == "guidebook")
                .unwrap_or(false)
        });
        let repair_sys = if has_guidebook_repair {
            format!(
                "You fix SS14 Guidebook markup errors in {} translations while preserving \
                 natural meaning. Rules: keep ALL [keybind=\"...\"] and [protodata=...] verbatim, keep \
                 link=\"...\" targets in [textlink=\"...\" link=\"...\"] verbatim, keep [color=...]/[bold]/[italic] \
                 balanced, keep Markdown heading prefixes (`# `, `## `), and NEVER insert XML tags (`<Box>`, etc.). \
                 Return ONLY JSON: {{\"items\": [{{\"id\": <int>, \"translation\": \"<fixed>\", \"note\": \"<note>\", \"needs_review\": <bool>}}]}}",
                cfg.target_lang
            )
        } else {
            format!(
                "You fix Fluent (.ftl) syntax errors in {} translations while preserving \
                 the exact idiomatic meaning. Rules: keep ALL $variables from source (e.g. POSS-ADJ($target) \
                 or GENDER($target)), keep SS14 BBCode tags, avoid English-only functions, and in select \
                 expressions (`->`) put EVERY `[variant]` / `*[other]` and closing `}}` on its own line (`\\n`). \
                 Return ONLY JSON: {{\"items\": [{{\"id\": <int>, \"translation\": \"<fixed>\", \"note\": \"<note>\", \"needs_review\": <bool>}}]}}",
                cfg.target_lang
            )
        };

        if let Ok(repair_user) = serde_json::to_string_pretty(&json!({"items": broken_for_repair}))
        {
            if let Ok(repair_resp) = client.chat_json(&repair_sys, &repair_user, 0.1) {
                if let Ok(repaired_map) = parse_items_response(&repair_resp) {
                    for res in &mut results {
                        if let Some(fixed) = repaired_map.get(&res.entry_id) {
                            if let Some(e) = entry_by_id.get(&res.entry_id) {
                                let (new_tr, new_warns) = if e.entry_kind == "guidebook" {
                                    let t = fixed.translation.trim_matches(['\r', '\n']).to_string();
                                    let w = validate_guidebook_translation(
                                        &e.source_text,
                                        &t,
                                        !e.attr.is_empty(),
                                    );
                                    (t, w)
                                } else {
                                    let t = normalize_fluent_select_layout(&fixed.translation);
                                    let w = validate_ftl_translation(
                                        &e.source_text,
                                        &t,
                                        &cfg.target_lang,
                                    );
                                    (t, w)
                                };
                                if new_warns.len() < res.warnings.len() {
                                    res.translation = new_tr;
                                    res.warnings = new_warns;
                                    if !fixed.note.is_empty() {
                                        res.note = fixed.note.clone();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(results)
}
