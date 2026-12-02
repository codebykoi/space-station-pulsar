"""Russian localization grammar, case-agreement, and terminology auditor.

Detects systemic quality issues that make Russian SS14 translations sound awkward or ungrammatical:
- `prep_var_case`: Russian oblique-case preposition right before a non-numeric `{$var}`
  (e.g. `Объявление от {$sender}:` -> `от Центральное Командование`, `для {$qualities}` -> `для Раскатывание`).
- `hud_terminology`: literal `худ` / `ХУД` / `ГУИ` on wearable visors/eyepatches instead of `визор` / `моновизор`.
- `raw_slot_name`: untranslated raw slot ID `{$slotName}` in `smart-equip-system.ftl` without a Fluent selector.
- `reagent_gender`: mixed grammatical genders in `reagents/meta/physical-desc.ftl` or feminine `смесь` after
  neuter adjectives in `shared-solution-container-component.ftl`.
- `diona_case`: Diona `of {$last}` (`из {$last}`) and nominative-case words in `datasets/names/diona_last.ftl`.
- `age_gender`: gendered age adjectives (`молодой`/`пожилой`) in `identity-system.ftl` instead of
  gender-neutral `молодого/среднего/пожилого возраста`, or parenthesized `({ $age })`.
- `tool_quality_caps`: capitalized tool quality names in `tools/tool-qualities.ftl` (`Нарезание` -> `нарезание`)
  or `для {$qualities}` in `tool-component.ftl`.
- `engine_lib_check`: English `the ` left in `robust-toolbox/_engine_lib.ftl` or non-neuter / unhyphenated
  color templates in `robust-toolbox/color-naming.ftl`.
"""

from __future__ import annotations

import re
from dataclasses import dataclass

from .storage import TranslationEntry


GRAMMAR_CATEGORIES: tuple[str, ...] = (
    "prep_var_case",
    "hud_terminology",
    "raw_slot_name",
    "reagent_gender",
    "diona_case",
    "age_gender",
    "tool_quality_caps",
    "engine_lib_check",
    "calque_style",
)

CATEGORY_LABELS: dict[str, str] = {
    "prep_var_case": "Падеж после предлога перед {$var}",
    "hud_terminology": "Терминология визоров (худ/ГУИ -> визор)",
    "raw_slot_name": "Нелокализованный {$slotName} (belt/back/...)",
    "reagent_gender": "Согласование рода реагентов и растворов",
    "diona_case": "Падеж составных имён дион (diona_last)",
    "age_gender": "Род и возраст персонажа (identity-age)",
    "tool_quality_caps": "Регистр качеств инструментов (tool-qualities)",
    "engine_lib_check": "Движковые файлы (_engine_lib / color-naming)",
    "calque_style": "Кальки и тавтологии при осмотре (access/power)",
}


@dataclass(frozen=True)
class GrammarIssue:
    entry_id: int
    rel_path: str
    full_key: str
    category: str
    message: str
    fix_hint: str
    current_text: str


# Oblique-case Russian prepositions that break grammar when followed by a nominative Fluent variable.
_PREP_BEFORE_VAR_RE = re.compile(
    r"(?i)(?:^|[\s(\[«\"'—–-])"
    r"(от|для|из|у|к|о|об|по|без|до|после|вместо|против|со|с|над|под|перед|между)"
    r"\s+(?:\[[^\]]+\])?\{\s*\$([A-Za-z0-9_-]+)\s*\}"
)

# Variable names that typically expand to numbers/quantities where prepositions (`от 5`, `до 10%`, `по 2`) are valid.
_NUMERIC_VAR_TOKENS: tuple[str, ...] = (
    "count",
    "num",
    "time",
    "sec",
    "min",
    "hour",
    "temp",
    "press",
    "power",
    "watt",
    "joule",
    "perc",
    "amount",
    "cost",
    "price",
    "vol",
    "mass",
    "size",
    "range",
    "dist",
    "level",
    "max",
    "cur",
    "total",
    "remaining",
    "delay",
    "rate",
    "speed",
    "damage",
    "hp",
    "charge",
    "unit",
    "qty",
    "slots",
    "capacity",
    "age",
    "year",
    "day",
    "radius",
    "ratio",
    "value",
    "chance",
    "limit",
    "length",
    "index",
    "number",
    "x",
    "y",
)

_BAD_HUD_WORD_RE = re.compile(
    r"(?i)(?:^|[^а-яёa-z0-9])(худ[ауеы]?|худом|худов|худам|худами|худах|гуи|солнцехуд\w*|солнцегуи\w*)(?:$|[^а-яёa-z0-9])"
)

_HUD_UI_EXCLUDED_PATHS: tuple[str, ...] = (
    "escape-menu/",
    "ui/options",
    "options-menu",
    "hotbar",
    "keybinds",
    "controls.ftl",
)

# Neuter singular Russian adjective/participle endings (for `химическое вещество`).
_NEUTER_ADJ_ENDINGS: tuple[str, ...] = ("ое", "ее", "оеся", "ееся")
_NON_NEUTER_ADJ_RE = re.compile(r"(?i)(ый|ий|ой|ая|яя|ую|юю|ей|ых|их|ого|его)$")

# Common Russian nominative endings in `diona_last.ftl` that clearly indicate nominative instead of genitive
# (e.g. Мир, Гнев, Отдых, Уют, Гармония, Тишина, Спокойствие, Единство, Самоанализ, Случай).
_DIONA_GENITIVE_ENDINGS: tuple[str, ...] = (
    "ия",  # спокойствия, единения, умиротворения, расслабления (note: Гармония ends in -ия too! Handle below)
    "ья",
    "ти",  # радости, нежности, стойкости, срочности, честности, лёгкости
    "ны",  # тишины
    "ды",  # свободы, правды
    "ры",  # веры
    "ты",  # красоты, доброты, чистоты, пустоты, мечты
    "вы",  # славы
    "лы",  # силы
    "ги",  # тревоги
    "ки",  # тоски, муки
    "хи",
    "чи",
    "ши",
    "щи",
    "ви",  # любви
    "ли",  # боли, воли, печали
    "ни",  # жизни, тени, брани
    "ри",
    "си",
    "зи",
    "ди",
    "ов",  # снов, ветров
    "ев",
    "ей",  # страстей, теней
)


def _is_numeric_var(var_name: str) -> bool:
    low = var_name.lower()
    if low in _NUMERIC_VAR_TOKENS:
        return True
    return any(tok in low for tok in _NUMERIC_VAR_TOKENS if len(tok) >= 3)


def _looks_diona_nominative(text: str) -> bool:
    """Heuristic detecting nominative-case Russian nouns in `datasets/names/diona_last.ftl`."""
    cleaned = text.strip().strip("«»\"'.,!?")
    if not cleaned:
        return False
    # Check head word (first word or last word for adj+noun like "Счастливый случай")
    words = cleaned.split()
    last_word = words[-1].lower()
    first_word = words[0].lower()

    # Adjective in nominative singular/plural before noun (e.g. "Счастливый случай", "Жизненная сила")
    if len(words) >= 2 and re.search(r"(ый|ий|ой|ая|яя|ое|ее|ые|ие)$", first_word):
        return True

    # Clearly nominative endings: consonant-final masculine (Мир, Гнев, Отдых, Уют, Анализ, Страх, Сон)
    if re.search(r"[бвгджзклмнпрстфхцчшщйь]$", last_word):
        # Soft-sign feminine nominative (Боль, Радость, Скорбь, Любовь, Тишь) -> nominative!
        # Plural genitive in -ов/-ев/-ей:
        if re.search(r"(ов|ев|ей)$", last_word) and len(last_word) >= 4:
            return False
        return True

    # Neuter nominative in -о / -е (Спокойствие, Единство, Блаженство, Веселье, Горе, Чудо)
    if last_word.endswith(("ство", "ние", "тие", "вие", "лие", "рие", "сие", "ье", "о", "е")):
        return True

    # Feminine nominative in -а / -я (Тишина, Гармония, Эйфория, Сила, Свобода, Мечта, Тревога)
    # Note: neuter genitive ends in -ия (Спокойствия, Единения, Самопознания) while feminine nom ends in -ия (Гармония, Энергия, Эйфория)!
    if last_word.endswith(("а", "я")):
        # Neuter -ние -> -ния, -тие -> -тия, -вие -> -вия, -ство -> -ства are genitive!
        if last_word.endswith(("ния", "тия", "вия", "ства", "лья", "рья", "тья", "стья")):
            return False
        # Feminine nominative -а / -я (Гармония, Тишина, Эйфория, Доброта, Сила, Красота)
        if last_word.endswith(("ия", "на", "та", "да", "ра", "ла", "ка", "га", "ха", "за", "са", "ва", "ма", "па", "ба")):
            # Careful: masculine genitive ends in -а/-я (Мира, Гнева, Отдыха, Уюта, Баланса, Покоя, Восторга, Оптимизма)!
            # Masculine genitive words from English abstract nouns usually don't end in -ия/-ота/-ина/-ость.
            if last_word.endswith(("ия", "ота", "ета", "ина", "ода", "ада", "ежда", "оза", "еза", "уга", "ега")):
                return True
            return False

    return False


def _audit_entry(entry: TranslationEntry) -> list[GrammarIssue]:
    if entry.is_reference_only or entry.status in ("untranslated", "skipped"):
        return []

    tr = (entry.human_translation or entry.ai_translation or "").strip()
    if not tr:
        return []

    rel = entry.rel_path.lower()
    key = entry.key
    src = entry.source_text or ""
    issues: list[GrammarIssue] = []

    # 1. Preposition requiring oblique case directly before non-numeric {$var}
    if entry.entry_kind != "guidebook" and "{" in tr and "$" in tr and not rel.startswith("robust-toolbox/_engine_lib"):
        for m in _PREP_BEFORE_VAR_RE.finditer(tr):
            prep = m.group(1)
            var_name = m.group(2)
            if _is_numeric_var(var_name):
                continue
            # Ignore if wrapped inside quotes like `от «{$var}»`? Still slightly awkward, wait: regex requires space directly before `{`, so `от «{$var}»` is NOT matched!
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="prep_var_case",
                    message=f"Предлог «{prep}» перед переменной {{${var_name}}} (приходит в именительном падеже)",
                    fix_hint=(
                        f"Предлог «{prep}» требует косвенного падежа, но {{${var_name}}} подставляется игрой "
                        f"в именительном падеже (напр. «Центральное Командование», «Раскатывание», «гаечный ключ»). "
                        f"Перестрой фразу нейтрально под именительный падеж (через двоеточие, тире, скобки или "
                        f"уточняющее существительное в нужном падеже, напр. «Объявление ({{$sender}}):», "
                        f"«Назначение инструмента: {{$qualities}}.», «от объекта «{{${var_name}}}»» / «цель: {{${var_name}}}»)."
                    ),
                    current_text=tr,
                )
            )
            break

    # 2. Wearable HUD terminology (`худ` / `ХУД` / `ГУИ` -> `визор` / `моновизор`)
    if not any(ex in rel for ex in _HUD_UI_EXCLUDED_PATHS):
        if _BAD_HUD_WORD_RE.search(tr) or (
            rel == "prototypes/entities/clothing/eyes/hud.ftl"
            and re.search(r"\bhud\b|heads-up display|sunhud", src, re.I)
            and not re.search(r"(визор|моновизор|монокуляр|очки)", tr, re.I)
        ):
            is_eyepatch = "eyepatch" in src.lower() or "eyepatch" in key.lower()
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="hud_terminology",
                    message="Носимый HUD переведён как «худ/ХУД/ГУИ» вместо «визор/моновизор»",
                    fix_hint=(
                        "Это носимое устройство на глаза (очки/повязка/шлем), а НЕ экранный интерфейс. "
                        + (
                            "Для `hud eyepatch` используй «моновизор» (напр. «медицинский моновизор», "
                            "«моновизор службы безопасности», «диагностический моновизор», для пивного — «пивной монокуляр»). "
                            if is_eyepatch
                            else "Переводи `hud` / `heads-up display` как «визор» (напр. «медицинский визор», "
                            "«визор службы безопасности», «диагностический визор»; для `sunHud` — «солнцезащитный визор»). "
                        )
                        + "Никогда не используй «худ», «ХУД», «ГУИ», «Солнцехуд»."
                    ),
                    current_text=tr,
                )
            )

    # 3. Raw English `{$slotName}` in smart-equip-system.ftl
    if rel == "interaction/smart-equip-system.ftl" and "$slotName" in tr and "->" not in tr:
        issues.append(
            GrammarIssue(
                entry_id=entry.id,
                rel_path=entry.rel_path,
                full_key=entry.full_key,
                category="raw_slot_name",
                message="Сырой английский ID слота {$slotName} (belt/back/...) без Fluent-селектора",
                fix_hint=(
                    "SmartEquipSystem.cs передаёт в {$slotName} сырой английский ID: `back`, `belt`, `pocket1`, "
                    "`pocket2`, `suitstorage`. Замени {$slotName} на многострочный Fluent-селектор:\n"
                    "{ $slotName ->\n"
                    "    [back] «спина»\n"
                    "    [belt] «пояс»\n"
                    "    [pocket1] «левый карман»\n"
                    "    [pocket2] «правый карман»\n"
                    "    [suitstorage] «крепление на костюме»\n"
                    "   *[other] «{ $slotName }»\n"
                    "}"
                ),
                current_text=tr,
            )
        )

    # 4. Reagent physical-desc gender agreement & shared-solution-container-component
    if rel == "reagents/meta/physical-desc.ftl" and key.startswith("reagent-physical-desc-"):
        # Phrases like "без запаха" / "с экзотическим запахом" are fine; single/compound adjectives must be neuter!
        first_w = tr.split()[0].lower().strip(".,")
        last_w = tr.split()[-1].lower().strip(".,")
        is_prep_phrase = first_w in ("без", "с", "со", "из", "как", "словно", "напоминающее", "пахнущее")
        if not is_prep_phrase and (
            _NON_NEUTER_ADJ_RE.search(last_w)
            or (len(tr.split()) == 1 and not last_w.endswith(("ое", "ее", "оеся", "ееся")))
        ):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="reagent_gender",
                    message=f"Род/падеж описания реагента «{tr}» не согласован со средним родом («химическое вещество»)",
                    fix_hint=(
                        "Все `reagent-physical-desc-*` подставляются перед существительным среднего рода "
                        "«химическое вещество» (напр. «тёмно-красное непрозрачное химическое вещество»). "
                        "Переводи СТРОГО прилагательным/причастием СРЕДНЕГО рода в именительном падеже со строчной "
                        "буквы (напр. «непрозрачное», «вязкое», «шипучее», «густое», «мутное», «кислотное», "
                        "«кристаллическое», «слизистое», «холодное»)."
                    ),
                    current_text=tr,
                )
            )

    if rel == "chemistry/solution/components/shared-solution-container-component.ftl":
        if key == "shared-solution-container-component-on-examine-main-text" and "смесь" in tr.lower():
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="reagent_gender",
                    message="Женский род «смесь» конфликтует со средним родом {$colorName} и {$desc}",
                    fix_hint=(
                        "Перед веткой `$chemCount` стоят прилагательные среднего рода `{$colorName} {$desc}` "
                        "(напр. «тёмно-красное непрозрачное»). Сделай ОБЕ ветки в среднем роде: "
                        "`[1] химическое вещество.` и `*[other] смешанное химическое вещество.` "
                        "(или `составное химическое вещество.`), чтобы грамматика совпадала на 100%."
                    ),
                    current_text=tr,
                )
            )
        elif key.startswith("examinable-solution-on-examine-volume") and re.search(r"\}u\[/color\]", tr):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="reagent_gender",
                    message="Английская единица объёма `u` вместо русской `ед.`",
                    fix_hint="Замени английское сокращение `u` после чисел объёма на русское ` ед.` (напр. `{$current}/{$max} ед.`).",
                    current_text=tr,
                )
            )

    # 5. Diona composite names (`The {$first} of {$last}` + `diona_last.ftl`)
    if rel == "species/namepreset.ftl" and key == "namepreset-thefirstoflast" and " из " in tr.lower():
        issues.append(
            GrammarIssue(
                entry_id=entry.id,
                rel_path=entry.rel_path,
                full_key=entry.full_key,
                category="diona_case",
                message="Шаблон имени дионы `{$first} из {$last}` звучит коряво — лучше `{$first} {$last}` (с родительным падежом в diona_last)",
                fix_hint="Переведи как `{$first} {$last}` (как «Мох Спокойствия», «Зима Гнева» — без лишнего «из»).",
                current_text=tr,
            )
        )

    if rel == "datasets/names/diona_last.ftl" and _looks_diona_nominative(tr):
        issues.append(
            GrammarIssue(
                entry_id=entry.id,
                rel_path=entry.rel_path,
                full_key=entry.full_key,
                category="diona_case",
                message=f"Слово «{tr}» в diona_last.ftl в именительном падеже вместо родительного",
                fix_hint=(
                    "Это вторая часть составного имени дионы (`Мох Спокойствия`, `Зима Гнева`, `Лепесток Гармонии`). "
                    "Переводи ВСЕ слова в `diona_last.ftl` в РОДИТЕЛЬНОМ падеже с заглавной буквы "
                    "(напр. `Мира`, `Гармонии`, `Отдыха`, `Спокойствия`, `Гнева`, `Тишины`, `Счастливого Случая`)."
                ),
                current_text=tr,
            )
        )

    # 6. Gender-neutral age (`identity-age-*` + `humanoid-appearance-component-examine`)
    if rel == "identity/identity-system.ftl" and key in (
        "identity-age-young",
        "identity-age-middle-aged",
        "identity-age-old",
    ):
        if "возраста" not in tr.lower() and "лет" not in tr.lower():
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="age_gender",
                    message=f"Возраст «{tr}» имеет фиксированный род (ломается на «диона» / «женщина»)",
                    fix_hint=(
                        "Используй родо-нейтральные выражения: `identity-age-young = молодого возраста`, "
                        "`identity-age-middle-aged = среднего возраста`, `identity-age-old = пожилого возраста`."
                    ),
                    current_text=tr,
                )
            )

    if rel == "character-appearance/components/humanoid-appearance-component.ftl" and key == "humanoid-appearance-component-examine":
        if "({ $age })" in tr or "({$age})" in tr:
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="age_gender",
                    message="Возраст в скобках `({ $age })` выглядит канцелярски",
                    fix_hint=(
                        "Когда `$age` имеет родо-нейтральный вид (`молодого возраста`, `среднего возраста`, `пожилого возраста`), "
                        "пиши естественно без скобок: `{ CAPITALIZE(SUBJECT($user)) } — { $species } { $age }.`"
                    ),
                    current_text=tr,
                )
            )

    # 7. Tool qualities capitalization & tool-component phrasing
    if rel == "tools/tool-qualities.ftl" and key.startswith("tool-quality-") and key.endswith("-name") and not key.endswith("-tool-name"):
        if tr and tr[0].isupper():
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="tool_quality_caps",
                    message=f"Название действия инструмента «{tr}» с заглавной буквы (вставляется внутрь предложения)",
                    fix_hint="Пиши названия качеств инструментов (`tool-quality-*-name`) со строчной буквы (напр. `нарезание`, `пиление`, `раскатывание`, `закрепление`, `сварка`).",
                    current_text=tr,
                )
            )

    # 8. Engine files checks (`_engine_lib.ftl` & `color-naming.ftl`)
    if rel == "robust-toolbox/_engine_lib.ftl":
        if key == "zzzz-the" and re.search(r"\bthe\b", tr, re.I):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="engine_lib_check",
                    message="Английский артикль `the` остался в `zzzz-the`",
                    fix_hint="В русском нет артикля `the`. Установи `zzzz-the = { $ent }`.",
                    current_text=tr,
                )
            )
        elif key in (
            "zzzz-subject-pronoun",
            "zzzz-object-pronoun",
            "zzzz-dat-object",
            "zzzz-genitive",
            "zzzz-possessive-pronoun",
            "zzzz-possessive-adjective",
            "zzzz-reflexive-pronoun",
        ) and re.search(r"\b(he|she|they|him|her|them|his|hers|their|himself|herself)\b", tr, re.I):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="engine_lib_check",
                    message=f"Английские местоимения остались в `{key}`",
                    fix_hint="Замени английские местоимения на соответствующие русские формы по `GENDER($ent)`.",
                    current_text=tr,
                )
            )

    if rel == "robust-toolbox/color-naming.ftl":
        if key == "color-hue-lightness" and "-" not in tr:
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="engine_lib_check",
                    message="Шаблон оттенка яркости без дефиса (лучше `{$lightness}-{$hue}` -> «тёмно-красное»)",
                    fix_hint="Используй дефис: `{$lightness}-{$hue}` (в паре с `color-dark = тёмно`, `color-light = светло`, `color-very-dark = очень тёмно`, `color-very-light = очень светло`).",
                    current_text=tr,
                )
            )
        elif key == "color-hue-chroma" and "-" not in tr:
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="engine_lib_check",
                    message="Шаблон насыщенности без дефиса (лучше `{$chroma}-{$hue}` -> «бледно-розовое»)",
                    fix_hint="Используй дефис: `{$chroma}-{$hue}` (в паре с `color-pale = бледно`, `color-gray-adjective = серо`, `color-strong = ярко`).",
                    current_text=tr,
                )
            )
        elif key.startswith("color-") and key not in (
            "color-hue-chroma-lightness",
            "color-hue-chroma",
            "color-hue-lightness",
            "color-mixed-hue",
            "color-very-dark",
            "color-dark",
            "color-light",
            "color-very-light",
            "color-pale",
            "color-gray-adjective",
            "color-strong",
            "color-unknown",
        ) and re.search(r"(ый|ий|ой)$", tr.strip().lower()):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="engine_lib_check",
                    message=f"Цвет «{tr}» в мужском роде вместо среднего («химическое вещество»)",
                    fix_hint="Переводи названия цветов в `color-naming.ftl` прилагательными СРЕДНЕГО рода (`красное`, `синее`, `зелёное`, `розовато-красное` и т.д.).",
                    current_text=tr,
                )
            )

    # 9. Common inspect calques & tautologies (`access-reader-system.ftl`, `power-receiver-component.ftl`)
    if rel == "access/systems/access-reader-system.ftl":
        if key in (
            "access-reader-examination",
            "access-reader-examination-functionality-restricted",
            "access-reader-access-settings-modified-message",
        ) and (
            re.search(r"(?i)доступ\w*\s+.*с\s+доступом", tr)
            or re.search(r"(?i)доступом\s+\{\s*\$access\s*\}", tr)
            or re.search(r"(?i)доступ\s+\{\s*\$access\s*\}", tr)
        ):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="calque_style",
                    message="Тавтология или несогласованный падеж перед {$access} («с доступом Служба безопасности»)",
                    fix_hint=(
                        "Убери тавтологию и используй двоеточие перед {$access}, чтобы любое название доступа "
                        "(«Служба безопасности», «Медицинский») читалось естественно: "
                        "`Обычно требуется уровень доступа: {$access}.` / "
                        "`Для некоторых функций может потребоваться уровень доступа: {$access}.` / "
                        "`[italic]Считыватель доступа перенастроен на уровень доступа: {$access}.[/italic]`."
                    ),
                    current_text=tr,
                )
            )

    if rel == "power/components/power-receiver-component.ftl":
        if key == "power-receiver-component-on-examine-main" and re.search(r"(?i)похоже,\s+это\s+\{", tr):
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="calque_style",
                    message="Калька «Похоже, это {$stateText}.» вместо естественной фразы о питании",
                    fix_hint=(
                        "Переведи связкой с `power-receiver-component-on-examine-powered` (`[color=darkgreen]имеется[/color]`) "
                        "и `unpowered` (`[color=darkred]отсутствует[/color]`): `Похоже, питание {$stateText}.`"
                    ),
                    current_text=tr,
                )
            )
        elif key == "power-receiver-component-on-examine-powered" and "под напряжением" in tr.lower():
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="calque_style",
                    message="Согласуй с «Похоже, питание {$stateText}.»",
                    fix_hint="Замени на `[color=darkgreen]имеется[/color]` (в паре с `Похоже, питание {$stateText}.`).",
                    current_text=tr,
                )
            )
        elif key == "power-receiver-component-on-examine-unpowered" and "без питания" in tr.lower():
            issues.append(
                GrammarIssue(
                    entry_id=entry.id,
                    rel_path=entry.rel_path,
                    full_key=entry.full_key,
                    category="calque_style",
                    message="Согласуй с «Похоже, питание {$stateText}.»",
                    fix_hint="Замени на `[color=darkred]отсутствует[/color]` (в паре с `Похоже, питание {$stateText}.`).",
                    current_text=tr,
                )
            )

    return issues


def audit_russian_entries(
    entries: list[TranslationEntry],
    *,
    categories: set[str] | None = None,
) -> list[GrammarIssue]:
    """Scan translated entries and return all detected Russian grammar/terminology issues."""
    all_issues: list[GrammarIssue] = []
    for entry in entries:
        for issue in _audit_entry(entry):
            if categories and issue.category not in categories:
                continue
            all_issues.append(issue)
    return all_issues
