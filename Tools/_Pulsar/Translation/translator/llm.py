"""AI translation client (OpenRouter + Local OpenAI-compatible + Native Ollama)
designed for semantic, idiomatic, humor-preserving game localization.

Uses `httpx` with connection pooling & proxy support when installed, falling back
automatically to Python stdlib `urllib.request`.
"""

from __future__ import annotations

import json
import re
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from typing import Any

from .config import AppConfig, ProviderConfig
from .ftl import is_pure_fluent_reference, normalize_fluent_select_layout, validate_ftl_translation
from .guidebook import validate_guidebook_translation
from .glossary import Glossary
from .storage import TranslationEntry

try:
    import httpx

    _HAS_HTTPX = True
except ImportError:
    httpx = None  # type: ignore[assignment]
    _HAS_HTTPX = False


@dataclass
class UsageStats:
    prompt_tokens: int = 0
    completion_tokens: int = 0
    cached_tokens: int = 0
    reasoning_tokens: int = 0
    cost_usd: float = 0.0
    requests: int = 0

    @property
    def total_tokens(self) -> int:
        return self.prompt_tokens + self.completion_tokens

    def add(self, other: "UsageStats") -> None:
        self.prompt_tokens += other.prompt_tokens
        self.completion_tokens += other.completion_tokens
        self.cached_tokens += other.cached_tokens
        self.reasoning_tokens += other.reasoning_tokens
        self.cost_usd += other.cost_usd
        self.requests += other.requests


@dataclass
class AiItemResult:
    entry_id: int
    translation: str
    note: str
    needs_review: bool
    warnings: list[str]


_JSON_FENCE_RE = re.compile(r"```(?:json)?\s*([\s\S]*?)\s*```", re.I)
_ACCENT_PAIR_RE = re.compile(r"^(accent-[a-z0-9_-]+?)-(?:words(?:-replace)?|replacement)-(\d+)$", re.I)


def _extract_openai_usage(data: dict[str, Any]) -> UsageStats:
    usage = data.get("usage")
    if not isinstance(usage, dict):
        return UsageStats(requests=1)

    prompt_tok = int(usage.get("prompt_tokens") or 0)
    comp_tok = int(usage.get("completion_tokens") or 0)

    cached_tok = 0
    pt_details = usage.get("prompt_tokens_details")
    if isinstance(pt_details, dict):
        cached_tok = int(pt_details.get("cached_tokens") or 0)

    reasoning_tok = 0
    ct_details = usage.get("completion_tokens_details")
    if isinstance(ct_details, dict):
        reasoning_tok = int(ct_details.get("reasoning_tokens") or 0)

    raw_cost = usage.get("cost")
    if raw_cost is None:
        raw_cost = usage.get("total_cost")
    try:
        cost_usd = float(raw_cost) if raw_cost is not None else 0.0
    except (TypeError, ValueError):
        cost_usd = 0.0

    return UsageStats(
        prompt_tokens=prompt_tok,
        completion_tokens=comp_tok,
        cached_tokens=cached_tok,
        reasoning_tokens=reasoning_tok,
        cost_usd=cost_usd,
        requests=1,
    )


def _extract_ollama_usage(data: dict[str, Any]) -> UsageStats:
    return UsageStats(
        prompt_tokens=int(data.get("prompt_eval_count") or 0),
        completion_tokens=int(data.get("eval_count") or 0),
        requests=1,
    )


def _extract_json_payload(raw_text: str) -> Any:
    """Robustly extract JSON from an LLM response (handles markdown fences or surrounding chatter)."""
    text = raw_text.strip()
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        pass

    m = _JSON_FENCE_RE.search(text)
    if m:
        try:
            return json.loads(m.group(1).strip())
        except json.JSONDecodeError:
            pass

    start_obj = text.find("{")
    end_obj = text.rfind("}")
    if start_obj != -1 and end_obj > start_obj:
        try:
            return json.loads(text[start_obj : end_obj + 1])
        except json.JSONDecodeError:
            pass

    start_arr = text.find("[")
    end_arr = text.rfind("]")
    if start_arr != -1 and end_arr > start_arr:
        try:
            return json.loads(text[start_arr : end_arr + 1])
        except json.JSONDecodeError:
            pass

    raise ValueError(f"LLM did not return valid JSON. Raw preview: {text[:300]!r}")


class LLMClient:
    def __init__(self, provider: ProviderConfig, timeout_seconds: int = 180, max_retries: int = 3) -> None:
        self.provider = provider
        self.timeout_seconds = timeout_seconds
        self.max_retries = max_retries
        self.total_usage = UsageStats()
        self._pending_usage = UsageStats()
        self._httpx_client = (
            httpx.Client(timeout=timeout_seconds, follow_redirects=True) if _HAS_HTTPX else None
        )

    def drain_usage(self) -> UsageStats:
        """Return and reset usage accumulated since the last `drain_usage()` call."""
        drained = self._pending_usage
        self._pending_usage = UsageStats()
        return drained

    def _record_usage(self, stats: UsageStats) -> None:
        self.total_usage.add(stats)
        self._pending_usage.add(stats)

    def close(self) -> None:
        if self._httpx_client is not None:
            self._httpx_client.close()

    def __enter__(self) -> "LLMClient":
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        self.close()

    def _post_json(self, url: str, payload: dict[str, Any], headers: dict[str, str]) -> dict[str, Any]:
        if self._httpx_client is not None:
            resp = self._httpx_client.post(url, json=payload, headers=headers)
            if resp.status_code >= 400:
                err = urllib.error.HTTPError(
                    url, resp.status_code, resp.reason_phrase, hdrs=None, fp=None  # type: ignore[arg-type]
                )
                err._body_text = resp.text[:500]  # type: ignore[attr-defined]
                raise err
            return resp.json()

        req = urllib.request.Request(
            url,
            data=json.dumps(payload).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=self.timeout_seconds) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def chat_json(
        self,
        *,
        system_prompt: str,
        user_prompt: str,
        temperature: float = 0.35,
    ) -> Any:
        last_err: Exception | None = None
        for attempt in range(1, self.max_retries + 1):
            try:
                raw = self._send_request(
                    system_prompt=system_prompt,
                    user_prompt=user_prompt,
                    temperature=temperature,
                )
                return _extract_json_payload(raw)
            except urllib.error.HTTPError as exc:
                body = getattr(exc, "_body_text", "")
                if not body:
                    try:
                        body = exc.read().decode("utf-8", errors="replace")[:500]
                    except Exception:
                        pass
                last_err = RuntimeError(f"HTTP {exc.code} from {self.provider.name}: {body}")
                if exc.code in (408, 429, 500, 502, 503, 504) and attempt < self.max_retries:
                    time.sleep(min(2**attempt, 16))
                    continue
                raise last_err from exc
            except Exception as exc:
                # Handles URLError, httpx.HTTPError, TimeoutError, ValueError, JSONDecodeError
                last_err = exc
                if attempt < self.max_retries:
                    time.sleep(min(2**attempt, 10))
                    continue
                raise RuntimeError(f"LLM request failed after {attempt} attempt(s): {exc}") from exc
        assert last_err is not None
        raise last_err

    def _send_request(self, *, system_prompt: str, user_prompt: str, temperature: float) -> str:
        if self.provider.type == "ollama":
            return self._send_ollama(system_prompt, user_prompt, temperature)
        return self._send_openai_compat(system_prompt, user_prompt, temperature)

    def _send_openai_compat(self, system_prompt: str, user_prompt: str, temperature: float) -> str:
        base = self.provider.base_url.rstrip("/")
        url = f"{base}/chat/completions"
        api_key = self.provider.resolve_api_key()

        if self.provider.name == "openrouter" and not api_key:
            raise RuntimeError(
                "OpenRouter API key not found. Set OPENROUTER_API_KEY in environment or config.json."
            )

        headers = {
            "Content-Type": "application/json",
            "User-Agent": "SpaceStationPulsar-Translator/1.0",
        }
        if api_key:
            headers["Authorization"] = f"Bearer {api_key}"
        if self.provider.site_url:
            headers["HTTP-Referer"] = self.provider.site_url
        if self.provider.app_name:
            headers["X-Title"] = self.provider.app_name

        payload: dict[str, Any] = {
            "model": self.provider.model,
            "temperature": temperature,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_prompt},
            ],
        }
        if self.provider.name == "openrouter":
            payload["response_format"] = {"type": "json_object"}
            payload["usage"] = {"include": True}

        data = self._post_json(url, payload, headers)
        self._record_usage(_extract_openai_usage(data))

        choices = data.get("choices") or []
        if not choices:
            raise ValueError(f"Empty choices in response: {data}")
        msg = choices[0].get("message") or {}
        content = msg.get("content")
        if not isinstance(content, str):
            raise ValueError(f"Unexpected message content: {msg}")
        return content

    def _send_ollama(self, system_prompt: str, user_prompt: str, temperature: float) -> str:
        base = self.provider.base_url.rstrip("/")
        url = f"{base}/api/chat"
        payload = {
            "model": self.provider.model,
            "stream": False,
            "format": "json",
            "options": {
                "temperature": temperature,
                "num_ctx": self.provider.num_ctx,
            },
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_prompt},
            ],
        }
        data = self._post_json(url, payload, {"Content-Type": "application/json"})
        self._record_usage(_extract_ollama_usage(data))

        msg = data.get("message") or {}
        content = msg.get("content")
        if not isinstance(content, str):
            raise ValueError(f"Unexpected Ollama response: {data}")
        return content


def _build_batch_category_hints(entries: list[TranslationEntry], target_lang: str) -> str:
    """Emit concise, targeted SS14 rules only when relevant file categories/patterns appear in the batch."""
    hints: list[str] = []
    paths = [e.rel_path.lower() for e in entries]
    sources = [e.source_text for e in entries]

    if any(p.startswith("accent/") for p in paths):
        hints.append(
            "- SPEECH ACCENTS (`accent/*.ftl`): Entries like `*-words-N` and `*-replace*-N` / `*-replacement-N` "
            "are live in-game chat word-replacement dictionaries (trigger word -> accented replacement), plus chat prefixes/suffixes. "
            f"Adapt BOTH trigger and replacement naturally into {target_lang} chat words and the corresponding dialect/accent/slang "
            "(pirate, cowboy, mobster, German, animal sounds, etc.) so players typing in {target_lang} actually trigger the accent! "
            "Keep each numbered trigger/replacement pair cohesive."
        )

    if any(p.startswith("commands/") or p.startswith("administration/commands/") for p in paths):
        hints.append(
            "- CONSOLE COMMANDS (`commands/`): Keep actual console command names (e.g. `delaystart`, `announce`, `tp`) "
            "UNTRANSLATED in English because players type them in the debug/chat console. Translate help text and argument "
            "placeholders like `<message>` / `[seconds]` naturally."
        )

    if any(p.startswith("datasets/names/") for p in paths):
        hints.append(
            "- NAME DATASETS (`datasets/names/`): For ordinary personal/species names, transliterate cleanly into "
            f"{target_lang} (matching grammatical gender for `first_male`/`first_female`). For comedic/pun datasets "
            "(clown, mime, borg, atv, etc.), adapt the joke or wordplay naturally."
        )

    if target_lang.lower().startswith("ru"):
        if any(p == "datasets/names/diona_last.ftl" for p in paths):
            hints.append(
                "- DIONA SECOND NAMES (`datasets/names/diona_last.ftl`): Forms poetic Russian names together with "
                "`diona_first.ftl` (e.g. `Мох Спокойствия`, `Зима Гнева`, `Лепесток Гармонии`). "
                "Translate EVERY entry in GENITIVE CASE (родительный падеж) capitalized: "
                "`Peace` -> `Мира`, `Harmony` -> `Гармонии`, `Wrath` -> `Гнева`, `Calmness` -> `Спокойствия`, "
                "`Quietude` -> `Тишины`, `Serendipity` -> `Счастливого Случая`."
            )

        if any(p == "species/namepreset.ftl" for p in paths):
            hints.append(
                "- DIONA NAME TEMPLATE (`species/namepreset.ftl`): For `namepreset-thefirstoflast` (`The {$first} of {$last}`), "
                "use `{$first} {$last}` (without «из») so genitive `diona_last.ftl` reads naturally (`Зима Гнева`, `Мох Спокойствия`)."
            )

        if any(p == "identity/identity-system.ftl" for p in paths):
            hints.append(
                "- GENDER-NEUTRAL AGE (`identity/identity-system.ftl`): `identity-age-*` is inserted after ANY species name "
                "of ANY grammatical gender (`Он человек ...`, `Она диона ...`). Use gender-neutral phrases: "
                "`identity-age-young = молодого возраста`, `identity-age-middle-aged = среднего возраста`, "
                "`identity-age-old = пожилого возраста`."
            )

        if any(p == "character-appearance/components/humanoid-appearance-component.ftl" for p in paths):
            hints.append(
                "- HUMANOID EXAMINE (`humanoid-appearance-component.ftl`): Since `$age` is `молодого/среднего/пожилого возраста`, "
                "translate `humanoid-appearance-component-examine` cleanly without parentheses: "
                "`{ CAPITALIZE(SUBJECT($user)) } — { $species } { $age }.`"
            )

        if any(p == "interaction/smart-equip-system.ftl" for p in paths):
            hints.append(
                "- SMART EQUIP SLOTS (`interaction/smart-equip-system.ftl`): `$slotName` arrives as a raw English slot ID "
                "(`back`, `belt`, `pocket1`, `pocket2`, `suitstorage`). ALWAYS wrap `$slotName` in a multiline Fluent select:\n"
                "  { $slotName ->\n"
                "      [back] «спина»\n"
                "      [belt] «пояс»\n"
                "      [pocket1] «левый карман»\n"
                "      [pocket2] «правый карман»\n"
                "      [suitstorage] «крепление на костюме»\n"
                "     *[other] «{ $slotName }»\n"
                "  }"
            )

        if any(p == "tools/tool-qualities.ftl" for p in paths):
            hints.append(
                "- TOOL QUALITIES (`tools/tool-qualities.ftl`): Write all `tool-quality-*-name` entries in LOWERCASE "
                "(`нарезание`, `отпиливание`, `раскатывание`, `закрепление`, `сварка`, `откручивание`, `копание`) "
                "because they are inserted mid-sentence."
            )

        if any(p == "tools/components/tool-component.ftl" for p in paths):
            hints.append(
                "- TOOL EXAMINE (`tools/components/tool-component.ftl`): `$qualities` arrives in nominative case "
                "(`нарезание и отпиливание`). Do NOT use `для {$qualities}`! Write: "
                "`Назначение инструмента: [color=yellow]{ $qualities }[/color].`"
            )

        if any(p == "reagents/meta/physical-desc.ftl" for p in paths):
            hints.append(
                "- REAGENT PHYSICAL DESCRIPTIONS (`reagents/meta/physical-desc.ftl`): Inserted directly before the neuter "
                "noun `химическое вещество` (`тёмно-красное непрозрачное химическое вещество`). "
                "Translate EVERY adjective/participle strictly in NEUTER SINGULAR NOMINATIVE lowercase "
                "(`непрозрачное`, `вязкое`, `шипучее`, `густое`, `мутное`, `кислое`, `кристаллическое`, `слизистое`, "
                "`холодное`, `сладкое`, `едкое`). Prepositional phrases (`без запаха`, `с экзотическим запахом`) are OK when needed."
            )

        if any(p == "chemistry/solution/components/shared-solution-container-component.ftl" for p in paths):
            hints.append(
                "- SOLUTION EXAMINE (`shared-solution-container-component.ftl`): `$colorName` and `$desc` are NEUTER "
                "adjectives (`тёмно-красное непрозрачное`). Keep BOTH branches of `$chemCount` in NEUTER gender "
                "(`[1] химическое вещество.` and `*[other] смешанное химическое вещество.`) so grammar ALWAYS agrees! "
                "Use ` ед.` instead of English `u` for reagent volume."
            )

        if any(p == "chat/managers/chat-manager.ftl" for p in paths):
            hints.append(
                "- ANNOUNCEMENTS (`chat/managers/chat-manager.ftl`): `$sender` arrives in nominative case "
                "(`Центральное Командование`). Do NOT write `Объявление от {$sender}:` — write `Объявление ({$sender}):`!"
            )

        if any(p == "robust-toolbox/_engine_lib.ftl" for p in paths):
            hints.append(
                "- ENGINE GRAMMAR LIBRARY (`robust-toolbox/_engine_lib.ftl`): Russian has NO definite article -> "
                "`zzzz-the = { $ent }`. Translate pronoun selectors into natural Russian by `GENDER($ent)`: "
                "`zzzz-subject-pronoun` (он/она/они/оно), `zzzz-object-pronoun` (его/её/их/его), "
                "`zzzz-dat-object` (ему/ей/им/ему), `zzzz-genitive` (него/неё/них/него), "
                "`zzzz-possessive-pronoun` & `zzzz-possessive-adjective` (его/её/их/его), "
                "`zzzz-reflexive-pronoun` (сам/сама/сами/само), `zzzz-conjugate-have` (имеют/имеет)."
            )

        if any(p == "robust-toolbox/color-naming.ftl" for p in paths):
            hints.append(
                "- COLOR NAMING (`robust-toolbox/color-naming.ftl`): Used before neuter `химическое вещество`! "
                "Use HYPHENATED Russian compound forms in NEUTER gender so every combination reads like native Russian:\n"
                "  * `color-hue-lightness = {$lightness}-{$hue}` with `color-dark = тёмно`, `color-light = светло`, "
                "`color-very-dark = очень тёмно`, `color-very-light = очень светло` (-> `тёмно-красное`, `светло-синее`)\n"
                "  * `color-hue-chroma = {$chroma}-{$hue}` with `color-pale = бледно`, `color-gray-adjective = серо`, "
                "`color-strong = ярко` (-> `бледно-розовое`, `ярко-зелёное`)\n"
                "  * `color-hue-chroma-lightness = {$lightness}-{$chroma}-{$hue}`\n"
                "  * All base & mixed hues in NEUTER singular (`красное`, `синее`, `голубое`, `зелёное`, `жёлтое`, "
                "`оранжевое`, `розовое`, `фиолетовое`, `коричневое`, `белое`, `серое`, `чёрное`, `розовато-красное`, etc.)."
            )

        if any(p == "access/systems/access-reader-system.ftl" for p in paths):
            hints.append(
                "- ACCESS READER EXAMINE (`access/systems/access-reader-system.ftl`): Avoid tautology `Доступ ... с доступом {$access}` "
                "and hanging nominative after `с доступом`! Write cleanly with a colon so any access level (`Служба безопасности`, "
                "`Медицинский`, `Командование`) reads naturally:\n"
                "  * `access-reader-examination = Обычно требуется уровень доступа: {$access}.`\n"
                "  * `access-reader-examination-functionality-restricted = Для некоторых функций может потребоваться уровень доступа: {$access}.`\n"
                "  * `access-reader-access-settings-modified-message = [italic]Считыватель доступа перенастроен на уровень доступа: {$access}.[/italic]`"
            )

        if any(p == "power/components/power-receiver-component.ftl" for p in paths):
            hints.append(
                "- POWER RECEIVER EXAMINE (`power/components/power-receiver-component.ftl`): Avoid stiff calque `Похоже, это под напряжением.`! "
                "Translate naturally as a cohesive set:\n"
                "  * `power-receiver-component-on-examine-main = Похоже, питание {$stateText}.`\n"
                "  * `power-receiver-component-on-examine-powered = [color=darkgreen]имеется[/color]`\n"
                "  * `power-receiver-component-on-examine-unpowered = [color=darkred]отсутствует[/color]`"
            )

    if any(e.entry_kind == "guidebook" for e in entries):
        hints.append(
            "- GUIDEBOOK / SERVER INFO (`entry_kind == guidebook`): Player-facing manual pages (pseudo-XAML / Markdown + SS14 BBCode).\n"
            "  * Keep Markdown headings (`# `, `## `, `### `) and bullet prefixes (`- `) EXACTLY at the same level.\n"
            "  * Keep `[keybind=\"...\"]` and `[protodata=...]` tags 100% VERBATIM.\n"
            "  * In `[textlink=\"Visible Text\" link=\"TargetGuideId\"]`, translate ONLY `Visible Text` and keep `link=\"TargetGuideId\"` 100% UNCHANGED!\n"
            "  * Keep `[color=...]`, `[bold]`, `[italic]`, `[bolditalic]`, `[head=...]` balanced and intact.\n"
            "  * NEVER insert raw XML layout tags (`<Box>`, `<GuideEntityEmbed>`, `<Document>`, etc.) inside a text segment.\n"
            "  * For short XML attribute captions (`attr == caption` or `attr == text`), translate concisely as a short UI label on one line.\n"
            "  * Write clear, engaging, native Russian prose matching SS14 Russian terminology."
        )

    if any(e.entry_kind == "map" for e in entries):
        hints.append(
            "- MAP ENTITY OVERRIDES (`entry_kind == map`): Overridden room/airlock/alarm/APC/device names & descriptions placed on station maps.\n"
            "  * For names (`_pulsar/map-names.ftl`): concise, natural Russian room/device labels without trailing periods "
            "(`Security Checkpoint` -> `КПП Службы безопасности`, `Psych office` -> `Кабинет психолога`, "
            "`Bridge Air Alarm` -> `Воздушная тревога — Мостик`, `AI Core APC` -> `ЛКП — Ядро ИИ`, `Red Armory` -> `Красная оружейная`).\n"
            "  * Keep common SS14 abbreviations consistent (`APC` -> `ЛКП`, `SMES` -> `СМЭС`, `AI` -> `ИИ`, `R&D` -> `НИО`, `EVA` -> `ВКД`, `ID` -> `ID`)."
        )

    if any("debugging/" in p or "marker" in p for p in paths):
        hints.append(
            "- DEBUG/MAPPING ENTITIES: Keep technical debug/marker entity names concise and readable; do NOT set "
            "`needs_review: true` unless genuinely broken."
        )

    if any(e.attr == "suffix" for e in entries):
        hints.append(
            "- ENTITY SUFFIXES (`.suffix`): Displayed in parentheses next to the entity name (e.g. `шкаф (заполненный)`, "
            "`карта (синяя)`). Check the sibling entity name or `context.inherited_name` to agree in grammatical gender and number!"
        )

    if not target_lang.lower().startswith("en") and any(
        fn in s
        for s in sources
        for fn in ("CONJUGATE-", "MAKEPLURAL(", "MANY(", "INDEFINITE(", "SUBJECT(", "POSS-ADJ(", "OBJECT(")
    ):
        hints.append(
            "- SS14 GRAMMAR FUNCTIONS IN NON-ENGLISH LOCALES:\n"
            "  * NEVER output `CONJUGATE-BE`, `CONJUGATE-HAVE`, `CONJUGATE-BASIC`, `MAKEPLURAL`, `MANY`, or `INDEFINITE`.\n"
            "  * ALWAYS keep EVERY `$variable` from the source (do NOT drop `$target`!). `POSS-ADJ($target)` (его/её/их), "
            "`SUBJECT($target)`, `THE($var)`, and `CAPITALIZE(...)` work natively in SS14!\n"
            "  * When Russian verb/adjective endings depend on gender, use a MULTILINE `GENDER($target)` select expression "
            "(EVERY `[variant]` AND the closing `}` MUST be on its own newline `\\n`, even inside `[color=...]...[/color]`!):\n"
            "    [color=brown]{ GENDER($target) ->\n"
            "        [male] Он пьян...\n"
            "        [female] Она пьяна...\n"
            "        [epicene] Они пьяны...\n"
            "       *[other] Оно пьяно...\n"
            "    }[/color]"
        )

    if not hints:
        return ""
    return "\nCONTEXT-SPECIFIC RULES FOR THIS BATCH:\n" + "\n".join(hints) + "\n"


def build_system_prompt(
    *,
    source_lang: str,
    target_lang: str,
    glossary: Glossary,
    matched_terms: list[Any],
    category_hints: str = "",
) -> str:
    lang_label = glossary.language_name or target_lang

    style_lines = "\n".join(f"- {rule}" for rule in glossary.style_guide)

    term_lines = []
    for t in matched_terms:
        note_part = f" — {t.note}" if t.note else ""
        term_lines.append(f"- {t.source} => {t.target}{note_part}")
    terms_block = "\n".join(term_lines) if term_lines else "(No specific glossary terms triggered for this batch.)"

    examples_block = ""
    if glossary.idiom_examples:
        ex_parts = []
        for ex in glossary.idiom_examples[:10]:
            ex_parts.append(
                f'  Source: "{ex.source}"\n'
                f'  BAD (literal): "{ex.bad_literal}"\n'
                f'  GOOD (idiomatic): "{ex.good_idiomatic}"\n'
                f'  Why: {ex.note}'
            )
        examples_block = "\nEXAMPLES OF MEANING-FIRST ADAPTATION:\n" + "\n\n".join(ex_parts) + "\n"

    return f"""You are a senior video-game localization specialist translating Space Station 14 / Space Station Pulsar from {source_lang} into {lang_label} ({target_lang}).

CORE MISSION — MEANING, INTENT & HUMOR OVER LITERAL TRANSLATION:
1. First understand WHAT the text actually means in the context of Space Station 14 (a chaotic sci-fi space station simulation full of corporate satire, dark comedy, Nanotrasen bureaucracy, clown/mime absurdity, pop-culture references, and community in-jokes).
2. Translate the ORIGINAL IDEA, TONE, AND HUMOR so a native {lang_label} speaker feels the exact same comedic, technical, or atmospheric impact.
3. NEVER produce stiff literal calques of English idioms, proverbs, slang, or puns. Adapt idioms and wordplay into natural {lang_label} equivalents that carry the same spirit and joke.
4. Keep sibling entries cohesive: when an entity's name (`ent-Foo`) and its `.desc` / `.suffix` appear together, make sure grammar, gender, wordplay, and tone match across them!
5. Whenever you adapt an idiom, pun, cultural reference, or SS14 meme — OR when the source is ambiguous and benefits from a human editor's eye — explain your choice briefly in the `note` field (in {lang_label}) and set `needs_review: true`. Leave `note` empty (`""`) and `needs_review: false` for straightforward translations.

FLUENT (.ftl) & SS14 TECHNICAL RULES (STRICT):
- Preserve ALL Fluent variables from the source (`{{$user}}`, `{{$target}}`, `{{$count}}`, etc.) — do NOT omit any `$variable`.
- Preserve ALL SS14 BBCode markup tags exactly: `[color=red]...[/color]`, `[bold]...[/bold]`, `[italic]...[/italic]`, `[font=...]`, `[bullet/]`, `[keybind="..."]`.
- Preserve ALL pure entity/message/term references untouched: `{{ ent-Parent }}`, `{{ ent-Parent.desc }}`, `{{ -term }}`.
- Preserve valid Fluent syntax! In select expressions (`{{ $var -> ... }}` or `{{ GENDER($target) -> ... }}`), ALWAYS put each `[variant]` / `*[other]` and the closing `}}` on separate lines (`\\n`) — NEVER inline on one line!
- For non-English locales, NEVER copy English-only SS14 functions (`CONJUGATE-BE`, `CONJUGATE-HAVE`, `CONJUGATE-BASIC`, `MAKEPLURAL`, `MANY`, `INDEFINITE`). Rewrite naturally using target-language grammar, `GENDER($var)` select expressions, or Fluent plural selectors.
- Do NOT wrap the entire translation in extra quotation marks unless quotes exist in the source.
{category_hints}
STYLE GUIDE FOR {target_lang}:
{style_lines}

GLOSSARY TERMS FOR THIS BATCH:
{terms_block}
{examples_block}
OUTPUT FORMAT:
Return ONLY a valid JSON object of the exact shape:
{{
  "items": [
    {{
      "id": <integer entry id>,
      "translation": "<translated Fluent value string>",
      "note": "<short translator note about idiom/pun/adaptation or empty string>",
      "needs_review": <true or false>
    }}
  ]
}}
Every input item MUST appear in "items" with the exact same integer "id"."""


def build_refinement_system_prompt(source_lang: str, target_lang: str, glossary: Glossary) -> str:
    lang_label = glossary.language_name or target_lang
    return f"""You are a native {lang_label} ({target_lang}) lead game localization editor reviewing AI draft translations for Space Station 14 / Space Station Pulsar (source: {source_lang}).

Your job is to CRITIQUE and POLISH the draft translations:
1. Eliminate English calques ("канцелярит", literal word-for-word phrasing, unnatural word order).
2. Check every idiom, pun, sarcastic remark, or SS14 joke: if the draft flattened the joke or translated an idiom literally, rewrite it so the original wit and meaning shine naturally in {lang_label}!
3. Ensure entity name + `.desc` + `.suffix` groups agree in tone, gender, and wordplay.
4. Keep ALL Fluent syntax, `$variables`, `{{ ent-... }}` references, and BBCode `[color=...]` tags strictly intact. Never use English-only functions like `CONJUGATE-BE` or `MAKEPLURAL`. Always format select expressions (`->`) with newlines (`\\n`) before each `[variant]` and closing `}}`.
5. Update `note` briefly if you improved an idiom/joke or want a human reviewer to inspect a creative choice.

Return ONLY valid JSON:
{{
  "items": [
    {{
      "id": <integer id>,
      "translation": "<polished translation>",
      "note": "<short note or empty string>",
      "needs_review": <true or false>
    }}
  ]
}}"""


def _batch_unit_key(entry: TranslationEntry) -> tuple[str, str]:
    """Group key keeping sibling entries together:
    - Same `(rel_path, key)` keeps `ent-Foo` + `.desc` + `.suffix` together.
    - In `accent/` files, keeps `accent-foo-words-12` + `accent-foo-replacement-12` together.
    """
    if entry.rel_path.lower().startswith("accent/"):
        m = _ACCENT_PAIR_RE.match(entry.key)
        if m:
            return (entry.rel_path, f"{m.group(1)}#{m.group(2)}")
    return (entry.rel_path, entry.key)


def group_entries_into_batches(
    entries: list[TranslationEntry],
    *,
    batch_size: int = 15,
    max_chars: int = 6000,
) -> list[list[TranslationEntry]]:
    """Group entries by file and message/accent unit so related lines always stay together."""
    units: list[list[TranslationEntry]] = []
    unit_map: dict[tuple[str, str], list[TranslationEntry]] = {}
    for e in entries:
        if e.is_reference_only or is_pure_fluent_reference(e.source_text):
            continue
        ukey = _batch_unit_key(e)
        if ukey not in unit_map:
            unit_map[ukey] = []
            units.append(unit_map[ukey])
        unit_map[ukey].append(e)

    batches: list[list[TranslationEntry]] = []
    cur_batch: list[TranslationEntry] = []
    cur_chars = 0
    cur_file = ""

    for unit in units:
        unit_chars = sum(len(x.source_text) + 120 for x in unit)
        unit_file = unit[0].rel_path

        should_flush = False
        unit_kind = unit[0].entry_kind
        if cur_batch:
            if unit_kind != cur_batch[0].entry_kind and (
                unit_kind == "guidebook" or cur_batch[0].entry_kind == "guidebook"
            ):
                should_flush = True
            elif len(cur_batch) + len(unit) > batch_size or cur_chars + unit_chars > max_chars:
                should_flush = True
            elif unit_file != cur_file and len(cur_batch) >= max(4, batch_size // 2):
                should_flush = True

        if should_flush:
            batches.append(cur_batch)
            cur_batch = []
            cur_chars = 0

        cur_batch.extend(unit)
        cur_chars += unit_chars
        cur_file = unit_file

    if cur_batch:
        batches.append(cur_batch)
    return batches


def _serialize_entries_for_prompt(
    entries: list[TranslationEntry],
    per_item_hints: dict[int, str] | None = None,
) -> list[dict[str, Any]]:
    payload = []
    for e in entries:
        item: dict[str, Any] = {
            "id": e.id,
            "file": e.rel_path,
            "key": e.full_key,
            "kind": e.entry_kind,
            "source": e.source_text,
        }
        if e.context:
            item["context"] = e.context
        hint = per_item_hints.get(e.id) if per_item_hints else None
        if hint:
            cur_tr = e.human_translation or e.ai_translation
            if cur_tr:
                item["current_translation"] = cur_tr
            item["grammar_issue_to_fix"] = hint
        elif e.status == "outdated" and (e.human_translation or e.ai_translation):
            item["previous_translation"] = e.human_translation or e.ai_translation
        payload.append(item)
    return payload


def translate_batch(
    client: LLMClient,
    entries: list[TranslationEntry],
    *,
    cfg: AppConfig,
    glossary: Glossary,
    two_pass: bool = False,
    human_hint: str | None = None,
    per_item_hints: dict[int, str] | None = None,
) -> list[AiItemResult]:
    """Translate a batch of related entries with semantic context, optional 2-pass polish,
    automatic Fluent select-layout normalization, and automatic Fluent syntax repair.
    """
    matched_terms = glossary.match_terms(
        [e.source_text for e in entries]
        + [e.key for e in entries]
        + [str(e.context.get("inherited_name", "")) for e in entries if e.context]
    )
    category_hints = _build_batch_category_hints(entries, cfg.target_lang)
    sys_prompt = build_system_prompt(
        source_lang=cfg.source_lang,
        target_lang=cfg.target_lang,
        glossary=glossary,
        matched_terms=matched_terms,
        category_hints=category_hints,
    )

    user_obj: dict[str, Any] = {
        "entries": _serialize_entries_for_prompt(entries, per_item_hints=per_item_hints),
    }
    if per_item_hints:
        user_obj["polish_mode_instruction"] = (
            "Each entry with `grammar_issue_to_fix` currently has a Russian grammar, case-agreement, "
            "gender-agreement, or terminology defect shown in `current_translation`. "
            "Fix the defect cleanly so the result reads like native, polished Russian while preserving "
            "all Fluent syntax, variables, and BBCode tags."
        )
    if human_hint:
        user_obj["human_translator_hint"] = human_hint

    user_prompt = json.dumps(user_obj, ensure_ascii=False, indent=2)
    raw_resp = client.chat_json(
        system_prompt=sys_prompt,
        user_prompt=user_prompt,
        temperature=cfg.translation.temperature,
    )

    parsed_map = _parse_items_response(raw_resp)

    if two_pass and parsed_map:
        draft_items = []
        for e in entries:
            d = parsed_map.get(e.id)
            if not d:
                continue
            draft_item: dict[str, Any] = {
                "id": e.id,
                "file": e.rel_path,
                "key": e.full_key,
                "source": e.source_text,
                "context": e.context,
                "draft_translation": d["translation"],
                "draft_note": d["note"],
            }
            if per_item_hints and e.id in per_item_hints:
                draft_item["grammar_issue_to_fix"] = per_item_hints[e.id]
            draft_items.append(draft_item)
        if draft_items:
            refine_sys = build_refinement_system_prompt(cfg.source_lang, cfg.target_lang, glossary)
            refine_resp = client.chat_json(
                system_prompt=refine_sys,
                user_prompt=json.dumps({"items": draft_items}, ensure_ascii=False, indent=2),
                temperature=max(0.2, cfg.translation.temperature - 0.1),
            )
            refined_map = _parse_items_response(refine_resp)
            for eid, rdata in refined_map.items():
                if eid in parsed_map:
                    parsed_map[eid] = rdata

    results: list[AiItemResult] = []
    broken_for_repair: list[dict[str, Any]] = []
    entry_by_id = {e.id: e for e in entries}

    for e in entries:
        item = parsed_map.get(e.id)
        if item is None:
            results.append(
                AiItemResult(
                    entry_id=e.id,
                    translation="",
                    note="AI omitted this entry from response.",
                    needs_review=True,
                    warnings=["Entry missing in AI JSON response."],
                )
            )
            continue

        raw_tr = str(item["translation"])
        if e.entry_kind == "guidebook":
            tr_text = raw_tr.strip("\r\n")
            warns = validate_guidebook_translation(e.source_text, tr_text, is_attr=bool(e.attr))
        else:
            tr_text = normalize_fluent_select_layout(raw_tr)
            warns = validate_ftl_translation(e.source_text, tr_text, cfg.target_lang)
        note = str(item["note"])
        needs_rev = bool(item["needs_review"])

        if warns and cfg.translation.auto_repair_fluent:
            broken_for_repair.append(
                {
                    "id": e.id,
                    "key": e.full_key,
                    "source": e.source_text,
                    "broken_translation": tr_text,
                    "validation_errors": warns,
                }
            )

        results.append(
            AiItemResult(
                entry_id=e.id,
                translation=tr_text,
                note=note,
                needs_review=needs_rev,
                warnings=warns,
            )
        )

    if broken_for_repair:
        try:
            has_guidebook_repair = any(entry_by_id[b["id"]].entry_kind == "guidebook" for b in broken_for_repair)
            if has_guidebook_repair:
                repair_sys = (
                    f"You fix SS14 Guidebook markup errors in {cfg.target_lang} translations while preserving "
                    f"natural meaning. Rules: keep ALL [keybind=\"...\"] and [protodata=...] verbatim, keep "
                    f"link=\"...\" targets in [textlink=\"...\" link=\"...\"] verbatim, keep [color=...]/[bold]/[italic] "
                    f"balanced, keep Markdown heading prefixes (`# `, `## `), and NEVER insert XML tags (`<Box>`, etc.). "
                    f'Return ONLY JSON: {{"items": [{{"id": <int>, "translation": "<fixed>", "note": "<note>", "needs_review": <bool>}}]}}'
                )
            else:
                repair_sys = (
                    f"You fix Fluent (.ftl) syntax errors in {cfg.target_lang} translations while preserving "
                    f"the exact idiomatic meaning. Rules: keep ALL $variables from source (e.g. POSS-ADJ($target) "
                    f"or GENDER($target)), keep SS14 BBCode tags, avoid English-only functions, and in select "
                    f"expressions (`->`) put EVERY `[variant]` / `*[other]` and closing `}}` on its own line (`\\n`). "
                    f'Return ONLY JSON: {{"items": [{{"id": <int>, "translation": "<fixed>", "note": "<note>", "needs_review": <bool>}}]}}'
                )
            repair_resp = client.chat_json(
                system_prompt=repair_sys,
                user_prompt=json.dumps({"items": broken_for_repair}, ensure_ascii=False, indent=2),
                temperature=0.1,
            )
            repaired_map = _parse_items_response(repair_resp)
            for res in results:
                if res.entry_id in repaired_map:
                    fixed = repaired_map[res.entry_id]
                    e = entry_by_id[res.entry_id]
                    if e.entry_kind == "guidebook":
                        new_tr = str(fixed["translation"]).strip("\r\n")
                        new_warns = validate_guidebook_translation(e.source_text, new_tr, is_attr=bool(e.attr))
                    else:
                        new_tr = normalize_fluent_select_layout(str(fixed["translation"]))
                        new_warns = validate_ftl_translation(e.source_text, new_tr, cfg.target_lang)
                    if len(new_warns) < len(res.warnings):
                        res.translation = new_tr
                        res.warnings = new_warns
                        if fixed.get("note"):
                            res.note = str(fixed["note"])
        except Exception:
            pass

    return results


def _parse_items_response(raw_resp: Any) -> dict[int, dict[str, Any]]:
    items_list = raw_resp.get("items") if isinstance(raw_resp, dict) else raw_resp
    if not isinstance(items_list, list):
        raise ValueError(f"Expected JSON object with 'items' array, got: {type(raw_resp).__name__}")
    out: dict[int, dict[str, Any]] = {}
    for obj in items_list:
        if not isinstance(obj, dict) or "id" not in obj:
            continue
        try:
            eid = int(obj["id"])
        except (TypeError, ValueError):
            continue
        out[eid] = {
            "translation": obj.get("translation", ""),
            "note": obj.get("note", "") or "",
            "needs_review": bool(obj.get("needs_review", False)),
        }
    return out
