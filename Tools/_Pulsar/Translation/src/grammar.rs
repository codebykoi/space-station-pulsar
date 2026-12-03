//! Russian localization grammar, case-agreement, and terminology auditor.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::storage::TranslationEntry;

pub const GRAMMAR_CATEGORIES: &[&str] = &[
    "prep_var_case",
    "hud_terminology",
    "raw_slot_name",
    "reagent_gender",
    "diona_case",
    "age_gender",
    "tool_quality_caps",
    "engine_lib_check",
    "calque_style",
];

pub fn category_label(cat: &str) -> &'static str {
    match cat {
        "prep_var_case" => "Падеж после предлога перед {$var}",
        "hud_terminology" => "Терминология визоров (худ/ГУИ -> визор)",
        "raw_slot_name" => "Нелокализованный {$slotName} (belt/back/...)",
        "reagent_gender" => "Согласование рода реагентов и растворов",
        "diona_case" => "Падеж составных имён дион (diona_last)",
        "age_gender" => "Род и возраст персонажа (identity-age)",
        "tool_quality_caps" => "Регистр качеств инструментов (tool-qualities)",
        "engine_lib_check" => "Движковые файлы (_engine_lib / color-naming)",
        "calque_style" => "Кальки и тавтологии при осмотре (access/power)",
        _ => "Прочее",
    }
}

#[derive(Debug, Clone)]
pub struct GrammarIssue {
    pub entry_id: i64,
    pub rel_path: String,
    pub full_key: String,
    pub category: String,
    pub message: String,
    pub fix_hint: String,
    pub current_text: String,
}

static PREP_BEFORE_VAR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)(?:^|[\s(\[«"'—–-])(от|для|из|у|к|о|об|по|без|до|после|вместо|против|со|с|над|под|перед|между)\s+(?:\[[^\]]+\])?\{\s*\$([A-Za-z0-9_-]+)\s*\}"#,
    )
    .unwrap()
});

const NUMERIC_VAR_TOKENS: &[&str] = &[
    "count", "num", "time", "sec", "min", "hour", "temp", "press", "power", "watt", "joule",
    "perc", "amount", "cost", "price", "vol", "mass", "size", "range", "dist", "level", "max",
    "cur", "total", "remaining", "delay", "rate", "speed", "damage", "hp", "charge", "unit", "qty",
    "slots", "capacity", "age", "year", "day", "radius", "ratio", "value", "chance", "limit",
    "length", "index", "number", "x", "y",
];

static BAD_HUD_WORD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[^а-яёa-z0-9])(худ[ауеы]?|худом|худов|худам|худами|худах|гуи|солнцехуд\w*|солнцегуи\w*)(?:$|[^а-яёa-z0-9])",
    )
    .unwrap()
});

static HUD_SRC_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bhud\b|heads-up display|sunhud").unwrap());
static HUD_GOOD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(визор|моновизор|монокуляр|очки)").unwrap());

const HUD_UI_EXCLUDED_PATHS: &[&str] = &[
    "escape-menu/",
    "ui/options",
    "options-menu",
    "hotbar",
    "keybinds",
    "controls.ftl",
];

static NON_NEUTER_ADJ_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(ый|ий|ой|ая|яя|ую|юю|ей|ых|их|ого|его)$").unwrap());
static ADJ_NOM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(ый|ий|ой|ая|яя|ое|ее|ые|ие)$").unwrap());
static CONS_END_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[бвгджзклмнпрстфхцчшщйь]$").unwrap());
static PLURAL_GEN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(ов|ев|ей)$").unwrap());
static VOLUME_U_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\}u\[/color\]").unwrap());
static WORD_THE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bthe\b").unwrap());
static EN_PRONOUN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(he|she|they|him|her|them|his|hers|their|himself|herself)\b").unwrap()
});
static MASC_COLOR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(ый|ий|ой)$").unwrap());
static ACCESS_TAUT_1: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)доступ\w*\s+.*с\s+доступом").unwrap());
static ACCESS_TAUT_2: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)доступом\s+\{\s*\$access\s*\}").unwrap());
static ACCESS_TAUT_3: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)доступ\s+\{\s*\$access\s*\}").unwrap());
static POWER_CALQUE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)похоже,\s+это\s+\{").unwrap());

fn is_numeric_var(var_name: &str) -> bool {
    let low = var_name.to_lowercase();
    if NUMERIC_VAR_TOKENS.contains(&low.as_str()) {
        return true;
    }
    NUMERIC_VAR_TOKENS
        .iter()
        .any(|tok| tok.len() >= 3 && low.contains(tok))
}

fn looks_diona_nominative(text: &str) -> bool {
    let cleaned = text.trim().trim_matches(|c| "«»\"'.,!?".contains(c));
    if cleaned.is_empty() {
        return false;
    }
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let Some(first_raw) = words.first() else {
        return false;
    };
    let Some(last_raw) = words.last() else {
        return false;
    };
    let first_word = first_raw.to_lowercase();
    let last_word = last_raw.to_lowercase();

    if words.len() >= 2 && ADJ_NOM_RE.is_match(&first_word) {
        return true;
    }

    if CONS_END_RE.is_match(&last_word) {
        if PLURAL_GEN_RE.is_match(&last_word) && last_word.chars().count() >= 4 {
            return false;
        }
        return true;
    }

    const NEUTER_NOM: &[&str] = &[
        "ство", "ние", "тие", "вие", "лие", "рие", "сие", "ье", "о", "е",
    ];
    if NEUTER_NOM.iter().any(|suf| last_word.ends_with(suf)) {
        return true;
    }

    if last_word.ends_with('а') || last_word.ends_with('я') {
        const NEUTER_GEN: &[&str] = &[
            "ния", "тия", "вия", "ства", "лья", "рья", "тья", "стья",
        ];
        if NEUTER_GEN.iter().any(|suf| last_word.ends_with(suf)) {
            return false;
        }
        const FEM_CAND: &[&str] = &[
            "ия", "на", "та", "да", "ра", "ла", "ка", "га", "ха", "за", "са", "ва", "ма", "па",
            "ба",
        ];
        if FEM_CAND.iter().any(|suf| last_word.ends_with(suf)) {
            const FEM_NOM_CLEAR: &[&str] = &[
                "ия", "ота", "ета", "ина", "ода", "ада", "ежда", "оза", "еза", "уга", "ега",
            ];
            return FEM_NOM_CLEAR.iter().any(|suf| last_word.ends_with(suf));
        }
    }

    false
}

fn audit_entry(entry: &TranslationEntry) -> Vec<GrammarIssue> {
    if entry.is_reference_only || matches!(entry.status.as_str(), "untranslated" | "skipped") {
        return Vec::new();
    }

    let tr = entry.effective_translation().trim();
    if tr.is_empty() {
        return Vec::new();
    }

    let rel = entry.rel_path.to_lowercase();
    let key = entry.key.as_str();
    let src = entry.source_text.as_str();
    let full_key = entry.full_key();
    let mut issues = Vec::new();

    // 1. Preposition requiring oblique case directly before non-numeric {$var}
    if entry.entry_kind != "guidebook"
        && tr.contains('{')
        && tr.contains('$')
        && !rel.starts_with("robust-toolbox/_engine_lib")
    {
        for caps in PREP_BEFORE_VAR_RE.captures_iter(tr) {
            let prep = &caps[1];
            let var_name = &caps[2];
            if is_numeric_var(var_name) {
                continue;
            }
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "prep_var_case".to_string(),
                message: format!(
                    "Предлог «{prep}» перед переменной {{${var_name}}} (приходит в именительном падеже)"
                ),
                fix_hint: format!(
                    "Предлог «{prep}» требует косвенного падежа, но {{${var_name}}} подставляется игрой \
                     в именительном падеже (напр. «Центральное Командование», «Раскатывание», «гаечный ключ»). \
                     Перестрой фразу нейтрально под именительный падеж (через двоеточие, тире, скобки или \
                     уточняющее существительное в нужном падеже, напр. «Объявление ({{$sender}}):», \
                     «Назначение инструмента: {{$qualities}}.», «от объекта «{{${var_name}}}»» / «цель: {{${var_name}}}»)."
                ),
                current_text: tr.to_string(),
            });
            break;
        }
    }

    // 2. Wearable HUD terminology
    if !HUD_UI_EXCLUDED_PATHS.iter().any(|ex| rel.contains(ex)) {
        let is_bad_hud = BAD_HUD_WORD_RE.is_match(tr)
            || (rel == "prototypes/entities/clothing/eyes/hud.ftl"
                && HUD_SRC_RE.is_match(src)
                && !HUD_GOOD_RE.is_match(tr));
        if is_bad_hud {
            let is_eyepatch =
                src.to_lowercase().contains("eyepatch") || key.to_lowercase().contains("eyepatch");
            let mid = if is_eyepatch {
                "Для `hud eyepatch` используй «моновизор» (напр. «медицинский моновизор», \
                 «моновизор службы безопасности», «диагностический моновизор», для пивного — «пивной монокуляр»). "
            } else {
                "Переводи `hud` / `heads-up display` как «визор» (напр. «медицинский визор», \
                 «визор службы безопасности», «диагностический визор»; для `sunHud` — «солнцезащитный визор»). "
            };
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "hud_terminology".to_string(),
                message: "Носимый HUD переведён как «худ/ХУД/ГУИ» вместо «визор/моновизор»"
                    .to_string(),
                fix_hint: format!(
                    "Это носимое устройство на глаза (очки/повязка/шлем), а НЕ экранный интерфейс. \
                     {mid}Никогда не используй «худ», «ХУД», «ГУИ», «Солнцехуд»."
                ),
                current_text: tr.to_string(),
            });
        }
    }

    // 3. Raw English `{$slotName}` in smart-equip-system.ftl
    if rel == "interaction/smart-equip-system.ftl" && tr.contains("$slotName") && !tr.contains("->")
    {
        issues.push(GrammarIssue {
            entry_id: entry.id,
            rel_path: entry.rel_path.clone(),
            full_key: full_key.clone(),
            category: "raw_slot_name".to_string(),
            message: "Сырой английский ID слота {$slotName} (belt/back/...) без Fluent-селектора"
                .to_string(),
            fix_hint: "SmartEquipSystem.cs передаёт в {$slotName} сырой английский ID: `back`, `belt`, `pocket1`, \
                 `pocket2`, `suitstorage`. Замени {$slotName} на многострочный Fluent-селектор:\n\
                 { $slotName ->\n\
                     [back] «спина»\n\
                     [belt] «пояс»\n\
                     [pocket1] «левый карман»\n\
                     [pocket2] «правый карман»\n\
                     [suitstorage] «крепление на костюме»\n\
                    *[other] «{ $slotName }»\n\
                 }"
                .to_string(),
            current_text: tr.to_string(),
        });
    }

    // 4. Reagent physical-desc gender agreement & shared-solution-container-component
    if rel == "reagents/meta/physical-desc.ftl" && key.starts_with("reagent-physical-desc-") {
        let words: Vec<&str> = tr.split_whitespace().collect();
        if let (Some(fw), Some(lw)) = (words.first(), words.last()) {
            let first_w = fw.to_lowercase();
            let first_w = first_w.trim_matches(|c| c == '.' || c == ',');
            let last_w = lw.to_lowercase();
            let last_w = last_w.trim_matches(|c| c == '.' || c == ',');
            let is_prep_phrase = matches!(
                first_w,
                "без" | "с" | "со" | "из" | "как" | "словно" | "напоминающее" | "пахнущее"
            );
            let is_neuter_end = last_w.ends_with("ое")
                || last_w.ends_with("ее")
                || last_w.ends_with("оеся")
                || last_w.ends_with("ееся");
            if !is_prep_phrase && (NON_NEUTER_ADJ_RE.is_match(last_w) || (words.len() == 1 && !is_neuter_end)) {
                issues.push(GrammarIssue {
                    entry_id: entry.id,
                    rel_path: entry.rel_path.clone(),
                    full_key: full_key.clone(),
                    category: "reagent_gender".to_string(),
                    message: format!(
                        "Род/падеж описания реагента «{tr}» не согласован со средним родом («химическое вещество»)"
                    ),
                    fix_hint: "Все `reagent-physical-desc-*` подставляются перед существительным среднего рода \
                        «химическое вещество» (напр. «тёмно-красное непрозрачное химическое вещество»). \
                        Переводи СТРОГО прилагательным/причастием СРЕДНЕГО рода в именительном падеже со строчной \
                        буквы (напр. «непрозрачное», «вязкое», «шипучее», «густое», «мутное», «кислотное», \
                        «кристаллическое», «слизистое», «холодное»)."
                        .to_string(),
                    current_text: tr.to_string(),
                });
            }
        }
    }

    if rel == "chemistry/solution/components/shared-solution-container-component.ftl" {
        if key == "shared-solution-container-component-on-examine-main-text"
            && tr.to_lowercase().contains("смесь")
        {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "reagent_gender".to_string(),
                message: "Женский род «смесь» конфликтует со средним родом {$colorName} и {$desc}"
                    .to_string(),
                fix_hint: "Перед веткой `$chemCount` стоят прилагательные среднего рода `{$colorName} {$desc}` \
                    (напр. «тёмно-красное непрозрачное»). Сделай ОБЕ ветки в среднем роде: \
                    `[1] химическое вещество.` и `*[other] смешанное химическое вещество.` \
                    (или `составное химическое вещество.`), чтобы грамматика совпадала на 100%."
                    .to_string(),
                current_text: tr.to_string(),
            });
        } else if key.starts_with("examinable-solution-on-examine-volume")
            && VOLUME_U_RE.is_match(tr)
        {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "reagent_gender".to_string(),
                message: "Английская единица объёма `u` вместо русской `ед.`".to_string(),
                fix_hint: "Замени английское сокращение `u` после чисел объёма на русское ` ед.` (напр. `{$current}/{$max} ед.`)."
                    .to_string(),
                current_text: tr.to_string(),
            });
        }
    }

    // 5. Diona composite names
    if rel == "species/namepreset.ftl"
        && key == "namepreset-thefirstoflast"
        && tr.to_lowercase().contains(" из ")
    {
        issues.push(GrammarIssue {
            entry_id: entry.id,
            rel_path: entry.rel_path.clone(),
            full_key: full_key.clone(),
            category: "diona_case".to_string(),
            message: "Шаблон имени дионы `{$first} из {$last}` звучит коряво — лучше `{$first} {$last}` (с родительным падежом в diona_last)"
                .to_string(),
            fix_hint: "Переведи как `{$first} {$last}` (как «Мох Спокойствия», «Зима Гнева» — без лишнего «из»)."
                .to_string(),
            current_text: tr.to_string(),
        });
    }

    if rel == "datasets/names/diona_last.ftl" && looks_diona_nominative(tr) {
        issues.push(GrammarIssue {
            entry_id: entry.id,
            rel_path: entry.rel_path.clone(),
            full_key: full_key.clone(),
            category: "diona_case".to_string(),
            message: format!("Слово «{tr}» в diona_last.ftl в именительном падеже вместо родительного"),
            fix_hint: "Это вторая часть составного имени дионы (`Мох Спокойствия`, `Зима Гнева`, `Лепесток Гармонии`). \
                Переводи ВСЕ слова в `diona_last.ftl` в РОДИТЕЛЬНОМ падеже с заглавной буквы \
                (напр. `Мира`, `Гармонии`, `Отдыха`, `Спокойствия`, `Гнева`, `Тишины`, `Счастливого Случая`)."
                .to_string(),
            current_text: tr.to_string(),
        });
    }

    // 6. Gender-neutral age
    if rel == "identity/identity-system.ftl"
        && matches!(
            key,
            "identity-age-young" | "identity-age-middle-aged" | "identity-age-old"
        )
    {
        let tr_low = tr.to_lowercase();
        if !tr_low.contains("возраста") && !tr_low.contains("лет") {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "age_gender".to_string(),
                message: format!(
                    "Возраст «{tr}» имеет фиксированный род (ломается на «диона» / «женщина»)"
                ),
                fix_hint: "Используй родо-нейтральные выражения: `identity-age-young = молодого возраста`, \
                    `identity-age-middle-aged = среднего возраста`, `identity-age-old = пожилого возраста`."
                    .to_string(),
                current_text: tr.to_string(),
            });
        }
    }

    if rel == "character-appearance/components/humanoid-appearance-component.ftl"
        && key == "humanoid-appearance-component-examine"
        && (tr.contains("({ $age })") || tr.contains("({$age})"))
    {
        issues.push(GrammarIssue {
            entry_id: entry.id,
            rel_path: entry.rel_path.clone(),
            full_key: full_key.clone(),
            category: "age_gender".to_string(),
            message: "Возраст в скобках `({ $age })` выглядит канцелярски".to_string(),
            fix_hint: "Когда `$age` имеет родо-нейтральный вид (`молодого возраста`, `среднего возраста`, `пожилого возраста`), \
                пиши естественно без скобок: `{ CAPITALIZE(SUBJECT($user)) } — { $species } { $age }.`"
                .to_string(),
            current_text: tr.to_string(),
        });
    }

    // 7. Tool qualities capitalization
    if rel == "tools/tool-qualities.ftl"
        && key.starts_with("tool-quality-")
        && key.ends_with("-name")
        && !key.ends_with("-tool-name")
        && tr.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
    {
        issues.push(GrammarIssue {
            entry_id: entry.id,
            rel_path: entry.rel_path.clone(),
            full_key: full_key.clone(),
            category: "tool_quality_caps".to_string(),
            message: format!(
                "Название действия инструмента «{tr}» с заглавной буквы (вставляется внутрь предложения)"
            ),
            fix_hint: "Пиши названия качеств инструментов (`tool-quality-*-name`) со строчной буквы (напр. `нарезание`, `пиление`, `раскатывание`, `закрепление`, `сварка`)."
                .to_string(),
            current_text: tr.to_string(),
        });
    }

    // 8. Engine files checks
    if rel == "robust-toolbox/_engine_lib.ftl" {
        if key == "zzzz-the" && WORD_THE_RE.is_match(tr) {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "engine_lib_check".to_string(),
                message: "Английский артикль `the` остался в `zzzz-the`".to_string(),
                fix_hint: "В русском нет артикля `the`. Установи `zzzz-the = { $ent }`.".to_string(),
                current_text: tr.to_string(),
            });
        } else if matches!(
            key,
            "zzzz-subject-pronoun"
                | "zzzz-object-pronoun"
                | "zzzz-dat-object"
                | "zzzz-genitive"
                | "zzzz-possessive-pronoun"
                | "zzzz-possessive-adjective"
                | "zzzz-reflexive-pronoun"
        ) && EN_PRONOUN_RE.is_match(tr)
        {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "engine_lib_check".to_string(),
                message: format!("Английские местоимения остались в `{key}`"),
                fix_hint: "Замени английские местоимения на соответствующие русские формы по `GENDER($ent)`."
                    .to_string(),
                current_text: tr.to_string(),
            });
        }
    }

    if rel == "robust-toolbox/color-naming.ftl" {
        if key == "color-hue-lightness" && !tr.contains('-') {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "engine_lib_check".to_string(),
                message: "Шаблон оттенка яркости без дефиса (лучше `{$lightness}-{$hue}` -> «тёмно-красное»)"
                    .to_string(),
                fix_hint: "Используй дефис: `{$lightness}-{$hue}` (в паре с `color-dark = тёмно`, `color-light = светло`, `color-very-dark = очень тёмно`, `color-very-light = очень светло`)."
                    .to_string(),
                current_text: tr.to_string(),
            });
        } else if key == "color-hue-chroma" && !tr.contains('-') {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "engine_lib_check".to_string(),
                message: "Шаблон насыщенности без дефиса (лучше `{$chroma}-{$hue}` -> «бледно-розовое»)"
                    .to_string(),
                fix_hint: "Используй дефис: `{$chroma}-{$hue}` (в паре с `color-pale = бледно`, `color-gray-adjective = серо`, `color-strong = ярко`)."
                    .to_string(),
                current_text: tr.to_string(),
            });
        } else if key.starts_with("color-")
            && !matches!(
                key,
                "color-hue-chroma-lightness"
                    | "color-hue-chroma"
                    | "color-hue-lightness"
                    | "color-mixed-hue"
                    | "color-very-dark"
                    | "color-dark"
                    | "color-light"
                    | "color-very-light"
                    | "color-pale"
                    | "color-gray-adjective"
                    | "color-strong"
                    | "color-unknown"
            )
            && MASC_COLOR_RE.is_match(&tr.to_lowercase())
        {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "engine_lib_check".to_string(),
                message: format!("Цвет «{tr}» в мужском роде вместо среднего («химическое вещество»)"),
                fix_hint: "Переводи названия цветов в `color-naming.ftl` прилагательными СРЕДНЕГО рода (`красное`, `синее`, `зелёное`, `розовато-красное` и т.д.)."
                    .to_string(),
                current_text: tr.to_string(),
            });
        }
    }

    // 9. Common inspect calques & tautologies
    if rel == "access/systems/access-reader-system.ftl"
        && matches!(
            key,
            "access-reader-examination"
                | "access-reader-examination-functionality-restricted"
                | "access-reader-access-settings-modified-message"
        )
        && (ACCESS_TAUT_1.is_match(tr) || ACCESS_TAUT_2.is_match(tr) || ACCESS_TAUT_3.is_match(tr))
    {
        issues.push(GrammarIssue {
            entry_id: entry.id,
            rel_path: entry.rel_path.clone(),
            full_key: full_key.clone(),
            category: "calque_style".to_string(),
            message: "Тавтология или несогласованный падеж перед {$access} («с доступом Служба безопасности»)"
                .to_string(),
            fix_hint: "Убери тавтологию и используй двоеточие перед {$access}, чтобы любое название доступа \
                («Служба безопасности», «Медицинский») читалось естественно: \
                `Обычно требуется уровень доступа: {$access}.` / \
                `Для некоторых функций может потребоваться уровень доступа: {$access}.` / \
                `[italic]Считыватель доступа перенастроен на уровень доступа: {$access}.[/italic]`."
                .to_string(),
            current_text: tr.to_string(),
        });
    }

    if rel == "power/components/power-receiver-component.ftl" {
        if key == "power-receiver-component-on-examine-main" && POWER_CALQUE_RE.is_match(tr) {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "calque_style".to_string(),
                message: "Калька «Похоже, это {$stateText}.» вместо естественной фразы о питании"
                    .to_string(),
                fix_hint: "Переведи связкой с `power-receiver-component-on-examine-powered` (`[color=darkgreen]имеется[/color]`) \
                    и `unpowered` (`[color=darkred]отсутствует[/color]`): `Похоже, питание {$stateText}.`"
                    .to_string(),
                current_text: tr.to_string(),
            });
        } else if key == "power-receiver-component-on-examine-powered"
            && tr.to_lowercase().contains("под напряжением")
        {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "calque_style".to_string(),
                message: "Согласуй с «Похоже, питание {$stateText}.»".to_string(),
                fix_hint: "Замени на `[color=darkgreen]имеется[/color]` (в паре с `Похоже, питание {$stateText}.`)."
                    .to_string(),
                current_text: tr.to_string(),
            });
        } else if key == "power-receiver-component-on-examine-unpowered"
            && tr.to_lowercase().contains("без питания")
        {
            issues.push(GrammarIssue {
                entry_id: entry.id,
                rel_path: entry.rel_path.clone(),
                full_key: full_key.clone(),
                category: "calque_style".to_string(),
                message: "Согласуй с «Похоже, питание {$stateText}.»".to_string(),
                fix_hint: "Замени на `[color=darkred]отсутствует[/color]` (в паре с `Похоже, питание {$stateText}.`)."
                    .to_string(),
                current_text: tr.to_string(),
            });
        }
    }

    issues
}

pub fn audit_russian_entries(
    entries: &[TranslationEntry],
    categories: Option<&HashSet<String>>,
) -> Vec<GrammarIssue> {
    let mut all_issues = Vec::new();
    for entry in entries {
        for issue in audit_entry(entry) {
            if let Some(cats) = categories {
                if !cats.contains(&issue.category) {
                    continue;
                }
            }
            all_issues.push(issue);
        }
    }
    all_issues
}
