"""Audit report generator for full-project translation and individual AI runs."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from .config import AppConfig
from .storage import TranslationDB, TranslationRun


def _fmt_usd(cost: float) -> str:
    if cost <= 0:
        return "$0.00"
    if cost < 0.01:
        return f"${cost:.5f}"
    if cost < 1.0:
        return f"${cost:.4f}"
    return f"${cost:.2f}"


def build_markdown_report(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    run: TranslationRun | None = None,
    path_prefix: str | None = None,
    max_spotlight: int = 100,
) -> str:
    run_id = run.id if run else None
    st = db.get_stats(path_prefix=path_prefix, run_id=run_id)
    files = db.get_file_progress(path_prefix=path_prefix, run_id=run_id, mode="all")
    bs = st["by_status"]
    translatable = st["translatable"]
    approved_real = max(0, bs["approved"] - st["references"])
    translated_total = approved_real + bs["ai_draft"] + bs["needs_review"]
    pct_tr = (translated_total / translatable * 100.0) if translatable else 0.0
    pct_app = (approved_real / translatable * 100.0) if translatable else 0.0

    lines: list[str] = []
    if run is not None:
        lines.append(f"# Отчёт по прогону ИИ #{run.id} ({cfg.source_lang} -> {cfg.target_lang})")
        lines.append("")
        lines.append(f"- **Провайдер / модель:** `{run.provider}` / `{run.model}`")
        lines.append(f"- **Статус:** `{run.status}` ({run.started_at} .. {run.finished_at or 'in progress'})")
        lines.append(f"- **Фильтр пути:** `{run.path_filter or '(весь проект)'}` | **2-pass:** `{'да' if run.two_pass else 'нет'}`")
        lines.append(
            f"- **Итого за прогон:** переведено `{run.translated_count}` из `{run.total_planned}` | "
            f"`needs_review`: `{run.needs_review_count}` | предупреждений Fluent: `{run.warning_count}` | ошибок батчей: `{run.error_count}`"
        )
        if run.prompt_tokens or run.completion_tokens or run.cost_usd > 0:
            extra_in = f" (кэш: {run.cached_tokens:,})" if run.cached_tokens else ""
            extra_out = f" (reasoning: {run.reasoning_tokens:,})" if run.reasoning_tokens else ""
            lines.append(
                f"- **Токены и стоимость:** вход `{run.prompt_tokens:,}`{extra_in} / "
                f"выход `{run.completion_tokens:,}`{extra_out} | всего `{run.total_tokens:,}` | "
                f"потрачено `{_fmt_usd(run.cost_usd)}`"
            )
    else:
        lines.append(f"# Общий отчёт по локализации ({cfg.source_lang} -> {cfg.target_lang})")
        if path_prefix:
            lines.append(f"- **Фильтр пути:** `{path_prefix}`")
        tot_u = db.get_total_usage()
        if tot_u["total_tokens"] or tot_u["cost_usd"] > 0:
            lines.append(
                f"- **Суммарный расход по всем прогонам:** вход `{tot_u['prompt_tokens']:,}` / "
                f"выход `{tot_u['completion_tokens']:,}` (всего `{tot_u['total_tokens']:,}`) | "
                f"потрачено `{_fmt_usd(tot_u['cost_usd'])}`"
            )

    lines.append("")
    lines.append("## Сводка")
    lines.append("")
    lines.append("| Метрика | Значение |")
    lines.append("|---|---:|")
    lines.append(f"| Переводимых строк (без чистых ссылок) | {translatable} |")
    lines.append(f"| Переведено всего (approved + AI) | {translated_total} ({pct_tr:.1f}%) |")
    lines.append(f"| Принято человеком (approved) | {approved_real} ({pct_app:.1f}%) |")
    lines.append(f"| Чистые ссылки наследования (`{{ ent-... }}`) | {st['references']} |")
    lines.append(f"| Черновики ИИ (`ai_draft`) | {bs['ai_draft']} |")
    lines.append(f"| Требуют проверки (`needs_review`) | {bs['needs_review']} |")
    lines.append(f"| Устаревшие (`outdated`) | {bs['outdated']} |")
    lines.append(f"| Не переведено (`untranslated`) | {bs['untranslated']} |")
    lines.append(f"| С предупреждениями Fluent | {st['warnings']} |")
    lines.append(f"| С заметками ИИ об идиомах/шутках | {st['with_notes']} |")

    # File breakdown summary
    done_files = sum(1 for f in files if f["untranslated"] == 0)
    partial_files = sum(1 for f in files if 0 < f["translated"] < f["total"])
    untouched_files = sum(1 for f in files if f["translated"] == 0)
    lines.append("")
    lines.append(
        f"## Файлы (всего {len(files)}: готово {done_files}, частично {partial_files}, не тронуто {untouched_files})"
    )
    lines.append("")
    lines.append("| Файл | Всего | Переведено % | Approved | AI Draft | Review | Не переведено | Warn |")
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|")
    for f in files[:200]:
        lines.append(
            f"| `{f['rel_path']}` | {f['total']} | {f['pct_translated']:.0f}% | "
            f"{f['approved']} | {f['ai_draft']} | {f['needs_review']} | {f['untranslated']} | {f['warnings']} |"
        )
    if len(files) > 200:
        lines.append(f"| *(и ещё {len(files) - 200} файлов — см. `python main.py files`)* | | | | | | | |")

    # Spotlight: Fluent warnings
    warn_entries = db.query_entries(
        path_prefix=path_prefix,
        run_id=run_id,
        warnings_only=True,
        exclude_references=True,
        limit=max_spotlight,
    )
    lines.append("")
    lines.append(f"## Предупреждения Fluent (показано {len(warn_entries)})")
    lines.append("")
    if not warn_entries:
        lines.append("Предупреждений нет.")
    else:
        for e in warn_entries:
            tr = e.human_translation or e.ai_translation
            lines.append(f"- **#{e.id} `{e.rel_path}` :: `{e.full_key}`** (`{e.status}`)")
            lines.append(f"  - EN: `{e.source_text}`")
            lines.append(f"  - TR: `{tr}`")
            lines.append(f"  - WARN: {'; '.join(e.warnings)}")

    # Spotlight: Idioms / puns / AI adaptation notes
    note_entries = db.query_entries(
        path_prefix=path_prefix,
        run_id=run_id,
        has_notes_only=True,
        exclude_references=True,
        limit=max_spotlight,
    )
    lines.append("")
    lines.append(f"## Адаптации идиом, шуток и заметки ИИ (показано {len(note_entries)})")
    lines.append("")
    if not note_entries:
        lines.append("Заметок ИИ нет.")
    else:
        for e in note_entries:
            tr = e.human_translation or e.ai_translation
            lines.append(f"- **#{e.id} `{e.rel_path}` :: `{e.full_key}`** (`{e.status}`)")
            lines.append(f"  - EN: `{e.source_text}`")
            lines.append(f"  - TR: `{tr}`")
            lines.append(f"  - Заметка ИИ: *{e.ai_notes}*")

    lines.append("")
    return "\n".join(lines)


def save_report(content: str, out_path: Path) -> Path:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(content, encoding="utf-8", newline="\n")
    return out_path
