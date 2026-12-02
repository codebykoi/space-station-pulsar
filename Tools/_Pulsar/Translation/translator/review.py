"""Human review workflows:
1. Interactive CLI reviewer with inline editing, external $EDITOR support,
   on-the-fly AI re-translation with custom human hints, and glossary additions.
2. Export/Import to TSV (UTF-8-SIG for Excel/Sheets), CSV, or JSON for batch human editing.
"""

from __future__ import annotations

import csv
import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any

from . import ui
from .config import AppConfig
from .ftl import validate_ftl_translation
from .glossary import Glossary
from .llm import LLMClient, translate_batch
from .storage import VALID_STATUSES, TranslationDB, TranslationEntry
from .sync import apply_translations_to_disk


REVIEW_COLUMNS = [
    "id",
    "file",
    "key",
    "kind",
    "context",
    "source",
    "ai_translation",
    "ai_notes",
    "warnings",
    "human_translation",
    "status",
]


def _edit_in_external_editor(initial_text: str, editor_cmd: str | None = None) -> str | None:
    """Open a temporary UTF-8 file in $VISUAL / $EDITOR / notepad and return the edited text."""
    editor = editor_cmd or os.environ.get("VISUAL") or os.environ.get("EDITOR")
    if not editor:
        editor = "notepad" if os.name == "nt" else "nano"

    header = (
        "# Отредактируйте перевод ниже. Строки, начинающиеся с '# ', будут удалены.\n"
        "# Сохраните и закройте редактор. Оставьте пустым, чтобы отменить.\n"
    )
    with tempfile.NamedTemporaryFile(
        mode="w",
        encoding="utf-8",
        suffix=".ftl.txt",
        delete=False,
    ) as tmp:
        tmp_path = Path(tmp.name)
        tmp.write(header + initial_text)

    try:
        subprocess.run([editor, str(tmp_path)], check=False)
        raw = tmp_path.read_text(encoding="utf-8-sig")
        kept = [ln for ln in raw.replace("\r\n", "\n").splitlines() if not ln.startswith("# ")]
        result = "\n".join(kept).strip("\n")
        return result if result.strip() else None
    finally:
        try:
            tmp_path.unlink(missing_ok=True)
        except OSError:
            pass


def _read_inline_edit(default_text: str) -> str | None:
    print()
    ui.dim("Введите новый перевод. Для многострочного ввода введите '<<<' и завершите строкой '>>>'.")
    ui.dim("Оставьте строку пустой и нажмите Enter для отмены.")
    try:
        first = input("Перевод> ")
    except EOFError:
        return None
    if not first.strip():
        return None
    if first.strip() == "<<<":
        lines: list[str] = []
        while True:
            try:
                ln = input("... ")
            except EOFError:
                break
            if ln.strip() == ">>>":
                break
            lines.append(ln)
        return "\n".join(lines)
    return first.replace("\\n", "\n")


def _format_context(entry: TranslationEntry) -> str:
    if not entry.context:
        return ""
    parts: list[str] = []
    if "yaml_file" in entry.context:
        parts.append(f"YAML: {entry.context['yaml_file']}")
    if "prototype_id" in entry.context:
        parts.append(f"ID: {entry.context['prototype_id']}")
    if entry.context.get("parents"):
        parts.append(f"Parents: {', '.join(entry.context['parents'])}")
    if entry.context.get("components"):
        parts.append(f"Components: {', '.join(entry.context['components'][:8])}")
    if entry.context.get("comments"):
        parts.append(f"Comments: {' | '.join(entry.context['comments'])}")
    return " ; ".join(parts)


def _display_entry(entry: TranslationEntry, index: int, total: int, target_lang: str) -> None:
    ctx_line = _format_context(entry)
    lines = [
        f"File:   {entry.rel_path}",
        f"Key:    {entry.full_key}  [{entry.entry_kind}]  Status: {entry.status}",
    ]
    if ctx_line:
        lines.append(f"Ctx:    {ctx_line}")
    if entry.model:
        lines.append(f"Model:  {entry.provider}/{entry.model}")
    lines.append("")
    lines.append("SOURCE (en-US):")
    lines.append(f"  {entry.source_text}")
    lines.append("")
    if entry.ai_translation:
        lines.append(f"AI DRAFT ({target_lang}):")
        lines.append(f"  {entry.ai_translation}")
    if entry.ai_notes:
        lines.append("")
        lines.append(f"AI NOTE (идиома / адаптация): {entry.ai_notes}")
    if entry.human_translation:
        lines.append("")
        lines.append(f"HUMAN ({target_lang}):")
        lines.append(f"  {entry.human_translation}")
    if entry.warnings:
        lines.append("")
        lines.append("WARNINGS:")
        for w in entry.warnings:
            lines.append(f"  ! {w}")

    border = "yellow" if (entry.warnings or entry.status == "needs_review") else "cyan"
    ui.print_panel(f"[{index + 1}/{total}] #{entry.id} {entry.full_key}", "\n".join(lines), border_style=border)


def run_interactive_review(
    cfg: AppConfig,
    db: TranslationDB,
    glossary: Glossary,
    entries: list[TranslationEntry],
    *,
    editor_cmd: str | None = None,
    provider_override: str | None = None,
) -> None:
    if not entries:
        ui.info("Нет записей, подходящих под выбранные фильтры.")
        return

    ui.info(f"Найдено записей для проверки: {len(entries)}. Нажмите '?' для справки по командам.")
    idx = 0
    approved_count = 0
    edited_count = 0

    while 0 <= idx < len(entries):
        fresh = db.get_by_id(entries[idx].id)
        if fresh is not None:
            entries[idx] = fresh
        entry = entries[idx]

        _display_entry(entry, idx, len(entries), cfg.target_lang)
        prompt = "[a]принять  [e]править  [E]редактор  [r]перевести ИИ  [g]глоссарий  [s]пропуск  [k]оригинал  [b]назад  [w]записать .ftl  [q]выход > "
        try:
            cmd = input(prompt).strip()
        except (EOFError, KeyboardInterrupt):
            print()
            break

        if cmd == "?":
            print(
                "\nКоманды:\n"
                "  a / Enter — принять текущий перевод (human или ai_draft) как approved\n"
                "  e         — отредактировать перевод прямо в терминале (и пометить approved)\n"
                "  E         — открыть перевод во внешнем редакторе ($EDITOR / notepad)\n"
                "  r         — переперевести эту строку через ИИ с вашей подсказкой/пожеланием\n"
                "  g         — добавить термин в глоссарий\n"
                "  s         — отложить (пометить needs_review и перейти дальше)\n"
                "  k         — оставить оригинал (пометить skipped)\n"
                "  d         — сбросить черновик (пометить untranslated)\n"
                "  b         — вернуться к предыдущей записи\n"
                "  w         — записать все approved переводы в Resources/Locale/<lang>/ прямо сейчас\n"
                "  q         — выйти (весь прогресс уже сохранён в SQLite)\n"
            )
            continue

        if cmd in ("", "a", "а"):
            candidate = entry.human_translation or entry.ai_translation
            if not candidate:
                ui.warn("Нет текста перевода для принятия. Используйте [e] для ввода или [r] для ИИ.")
                continue
            warns = validate_ftl_translation(entry.source_text, candidate, cfg.target_lang)
            if warns:
                ui.warn("Обнаружены предупреждения Fluent:")
                for w in warns:
                    ui.warn(f"  ! {w}")
                confirm = input("Всё равно принять? [y/N]: ").strip().lower()
                if confirm not in ("y", "yes", "д", "да"):
                    continue
            db.save_human_decision(
                entry.id,
                human_translation=candidate,
                status="approved",
                warnings=warns,
                note="approved in CLI review",
            )
            approved_count += 1
            ui.success("Принято (approved).")
            idx += 1
            continue

        if cmd in ("e", "у"):
            new_text = _read_inline_edit(entry.human_translation or entry.ai_translation or entry.source_text)
            if new_text is None:
                ui.dim("Редактирование отменено.")
                continue
            warns = validate_ftl_translation(entry.source_text, new_text, cfg.target_lang)
            if warns:
                ui.warn("Предупреждения Fluent:")
                for w in warns:
                    ui.warn(f"  ! {w}")
                confirm = input("Сохранить с предупреждениями? [y/N]: ").strip().lower()
                if confirm not in ("y", "yes", "д", "да"):
                    continue
            db.save_human_decision(
                entry.id,
                human_translation=new_text,
                status="approved",
                warnings=warns,
                note="edited inline in CLI review",
            )
            edited_count += 1
            ui.success("Сохранено и принято (approved).")
            idx += 1
            continue

        if cmd == "E":
            initial = entry.human_translation or entry.ai_translation or entry.source_text
            new_text = _edit_in_external_editor(initial, editor_cmd=editor_cmd)
            if new_text is None:
                ui.dim("Редактирование во внешнем редакторе отменено.")
                continue
            warns = validate_ftl_translation(entry.source_text, new_text, cfg.target_lang)
            if warns:
                ui.warn("Предупреждения Fluent:")
                for w in warns:
                    ui.warn(f"  ! {w}")
            db.save_human_decision(
                entry.id,
                human_translation=new_text,
                status="approved",
                warnings=warns,
                note="edited in external editor",
            )
            edited_count += 1
            ui.success("Сохранено и принято (approved).")
            idx += 1
            continue

        if cmd in ("r", "к"):
            hint = input("Подсказка для ИИ (можно пусто, например 'обыграй игру слов'): ").strip()
            try:
                p_cfg = cfg.get_provider(provider_override)
                ui.info(f"Запрашиваю вариант у {p_cfg.name}/{p_cfg.model}...")
                with LLMClient(
                    p_cfg,
                    timeout_seconds=cfg.translation.timeout_seconds,
                    max_retries=cfg.translation.max_retries,
                ) as client:
                    results = translate_batch(
                        client,
                        [entry],
                        cfg=cfg,
                        glossary=glossary,
                        two_pass=cfg.translation.two_pass,
                        human_hint=hint or None,
                    )
                if results and results[0].translation:
                    res = results[0]
                    db.save_ai_result(
                        entry.id,
                        translation=res.translation,
                        notes=res.note,
                        needs_review=res.needs_review,
                        warnings=res.warnings,
                        provider=p_cfg.name,
                        model=p_cfg.model,
                    )
                    db.commit()
                    ui.success("Получен новый вариант от ИИ.")
                else:
                    ui.warn("ИИ не вернул перевод для этой записи.")
            except Exception as exc:
                ui.error(f"Ошибка обращения к ИИ: {exc}")
            continue

        if cmd in ("g", "п"):
            src_term = input("Термин (оригинал EN): ").strip()
            if not src_term:
                continue
            tgt_term = input(f"Перевод ({cfg.target_lang}): ").strip()
            if not tgt_term:
                continue
            note_term = input("Пояснение (необязательно): ").strip()
            glossary.add_term(src_term, tgt_term, note_term)
            ui.success(f"Термин добавлен в {glossary.path}: {src_term} => {tgt_term}")
            continue

        if cmd in ("s", "ы"):
            db.save_human_decision(entry.id, status="needs_review")
            idx += 1
            continue

        if cmd in ("k", "л"):
            db.save_human_decision(entry.id, human_translation="", status="skipped")
            idx += 1
            continue

        if cmd in ("d", "в"):
            db.save_human_decision(entry.id, human_translation="", status="untranslated")
            idx += 1
            continue

        if cmd in ("b", "и"):
            if idx > 0:
                idx -= 1
            else:
                ui.dim("Это первая запись.")
            continue

        if cmd in ("w", "ц"):
            res = apply_translations_to_disk(cfg, db, dry_run=False)
            ui.success(
                f"Записано в {cfg.target_locale_dir}: создано {res.files_created}, обновлено {res.files_changed}."
            )
            continue

        if cmd in ("q", "й"):
            break

        ui.warn(f"Неизвестная команда: {cmd!r}. Введите '?' для справки.")

    ui.info(f"Сессия проверки завершена. Принято: {approved_count}, отредактировано: {edited_count}.")


def export_review_file(
    entries: list[TranslationEntry],
    output_path: Path,
) -> int:
    """Export entries to .tsv, .csv, or .json for external human review & editing."""
    output_path.parent.mkdir(parents=True, exist_ok=True)
    ext = output_path.suffix.lower()

    records: list[dict[str, Any]] = []
    for e in entries:
        records.append(
            {
                "id": e.id,
                "file": e.rel_path,
                "key": e.full_key,
                "kind": e.entry_kind,
                "context": _format_context(e),
                "source": e.source_text,
                "ai_translation": e.ai_translation,
                "ai_notes": e.ai_notes,
                "warnings": " | ".join(e.warnings),
                "human_translation": e.human_translation,
                "status": e.status,
            }
        )

    if ext == ".json":
        output_path.write_text(json.dumps(records, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    elif ext in (".tsv", ".csv"):
        delimiter = "\t" if ext == ".tsv" else ","
        with output_path.open("w", encoding="utf-8-sig", newline="") as fh:
            writer = csv.DictWriter(fh, fieldnames=REVIEW_COLUMNS, delimiter=delimiter)
            writer.writeheader()
            writer.writerows(records)
    else:
        raise ValueError(f"Unsupported export extension '{ext}'. Use .tsv, .csv, or .json.")

    return len(records)


def import_review_file(
    cfg: AppConfig,
    db: TranslationDB,
    input_path: Path,
    *,
    auto_approve_edited: bool = True,
) -> dict[str, int]:
    """Import human edits from .tsv, .csv, or .json back into SQLite DB with Fluent validation."""
    if not input_path.is_file():
        raise FileNotFoundError(f"File not found: {input_path}")

    ext = input_path.suffix.lower()
    rows: list[dict[str, Any]] = []
    if ext == ".json":
        data = json.loads(input_path.read_text(encoding="utf-8-sig"))
        if not isinstance(data, list):
            raise ValueError("JSON review file must contain a list of entry objects.")
        rows = [r for r in data if isinstance(r, dict)]
    elif ext in (".tsv", ".csv"):
        delimiter = "\t" if ext == ".tsv" else ","
        with input_path.open("r", encoding="utf-8-sig", newline="") as fh:
            reader = csv.DictReader(fh, delimiter=delimiter)
            rows = list(reader)
    else:
        raise ValueError(f"Unsupported import extension '{ext}'. Use .tsv, .csv, or .json.")

    stats = {"updated": 0, "approved": 0, "warnings": 0, "skipped_unchanged": 0, "not_found": 0}

    for row in rows:
        raw_id = row.get("id")
        if raw_id in (None, ""):
            continue
        try:
            eid = int(raw_id)
        except ValueError:
            continue

        entry = db.get_by_id(eid)
        if entry is None:
            stats["not_found"] += 1
            continue

        new_human = str(row.get("human_translation") or "")
        raw_status = str(row.get("status") or "").strip().lower()

        changed = False
        target_status = entry.status
        final_human = entry.human_translation

        if new_human and new_human != entry.human_translation:
            final_human = new_human
            changed = True
            if raw_status in VALID_STATUSES and raw_status != entry.status:
                target_status = raw_status
            elif auto_approve_edited:
                target_status = "approved"
        elif raw_status in VALID_STATUSES and raw_status != entry.status:
            target_status = raw_status
            changed = True
            if target_status == "approved" and not final_human and entry.ai_translation:
                final_human = entry.ai_translation

        if not changed:
            stats["skipped_unchanged"] += 1
            continue

        check_text = final_human or entry.ai_translation
        warns = validate_ftl_translation(entry.source_text, check_text, cfg.target_lang) if check_text else []
        if warns:
            stats["warnings"] += 1

        db.save_human_decision(
            entry.id,
            human_translation=final_human,
            status=target_status,
            warnings=warns,
            note=f"imported from {input_path.name}",
        )
        stats["updated"] += 1
        if target_status == "approved":
            stats["approved"] += 1

    return stats
