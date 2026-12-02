#!/usr/bin/env python3
"""Space Station Pulsar Localization Tool (CLI + TUI).

Supports:
- Translating Fluent (.ftl) files to any target language (default: ru-RU)
- Extracting hardcoded SS14 entity strings from .yml -> ent-<ID> .ftl (with parent inheritance, no YAML edits)
- Extracting hardcoded non-entity / component YAML strings -> .ftl + LocId YAML patches (with dry-run diff)
- Semantic, idiomatic, humor-preserving AI translation via OpenRouter or Local LLM (LM Studio / Ollama / llama.cpp)
- Full-project translation with run tracking, token & USD cost accounting, parallel workers, file-level progress, Markdown audit reports, and bulk approval
- Trial/sample translation (`translate --sample N` / `--sample-files K`) and stratified QA review (`tui --sample N`)
- Human review & correction in crash-free paginated Textual TUI, interactive CLI mode, or via TSV/CSV/JSON export/import
"""

from __future__ import annotations

import argparse
import concurrent.futures
import shutil
import sys
import time
from pathlib import Path
from typing import Any

from translator import ui
from translator.config import TOOL_DIR, AppConfig, load_config
from translator.ftl import (
    format_ftl_entry,
    has_strict_fluent_parser,
    parse_ftl_file,
    validate_ftl_translation,
)
from translator.glossary import load_glossary
from translator.grammar import CATEGORY_LABELS, GRAMMAR_CATEGORIES, audit_russian_entries
from translator.llm import LLMClient, UsageStats, group_entries_into_batches, translate_batch
from translator.report import build_markdown_report, save_report
from translator.review import export_review_file, import_review_file, run_interactive_review
from translator.storage import VALID_STATUSES, TranslationDB, TranslationEntry
from translator.guidebook import validate_guidebook_translation
from translator.sync import (
    apply_translations_to_disk,
    sync_entity_sources,
    sync_ftl_sources,
    sync_guidebook_sources,
    sync_map_sources,
)
from translator.tui import launch_tui
from translator.yaml_extract import (
    DEFAULT_HARDCODED_FIELDS,
    build_yaml_patches,
    scan_hardcoded_yaml_strings,
)


def _format_tokens(n: int) -> str:
    if n >= 1_000_000:
        return f"{n / 1_000_000:.2f}M"
    if n >= 1_000:
        return f"{n / 1_000:.1f}k"
    return str(n)


def _format_usd(cost: float) -> str:
    if cost <= 0:
        return "$0.00"
    if cost < 0.01:
        return f"${cost:.5f}"
    if cost < 1.0:
        return f"${cost:.4f}"
    return f"${cost:.2f}"


def _format_usage_summary(
    *,
    prompt_tokens: int,
    completion_tokens: int,
    cached_tokens: int,
    reasoning_tokens: int,
    cost_usd: float,
) -> str:
    extra_in = f" (кэш: {cached_tokens:,})" if cached_tokens else ""
    extra_out = f" (reasoning: {reasoning_tokens:,})" if reasoning_tokens else ""
    total = prompt_tokens + completion_tokens
    return (
        f"вход {prompt_tokens:,}{extra_in} / выход {completion_tokens:,}{extra_out} "
        f"(всего {total:,}) | стоимость: {_format_usd(cost_usd)}"
    )


def _load_cfg_from_args(args: argparse.Namespace) -> AppConfig:
    return load_config(
        config_path=Path(args.config) if getattr(args, "config", None) else None,
        source_lang=getattr(args, "source_lang", None),
        target_lang=getattr(args, "lang", None),
        provider=getattr(args, "provider", None),
        model=getattr(args, "model", None),
        base_url=getattr(args, "base_url", None),
    )


def _resolve_run_id(db: TranslationDB, run_arg: str | None) -> int | None:
    if not run_arg:
        return None
    if run_arg.lower() == "latest":
        latest = db.get_latest_run()
        if latest is None:
            raise ValueError("В базе ещё нет ни одного прогона ИИ.")
        return latest.id
    return int(run_arg)


def _parse_status_filter(status_arg: str) -> list[str] | None:
    if status_arg == "pending":
        return ["needs_review", "ai_draft", "outdated"]
    if status_arg == "all":
        return None
    return [s.strip() for s in status_arg.split(",") if s.strip() in VALID_STATUSES] or None


def cmd_init(args: argparse.Namespace) -> int:
    target_cfg = TOOL_DIR / "config.json"
    example_cfg = TOOL_DIR / "config.example.json"
    if target_cfg.is_file() and not args.force:
        ui.info(f"Файл конфигурации уже существует: {target_cfg}")
    elif example_cfg.is_file():
        shutil.copyfile(example_cfg, target_cfg)
        ui.success(f"Создан файл конфигурации: {target_cfg}")
        ui.dim("Укажите OPENROUTER_API_KEY в переменных окружения (или .env / config.json) либо настройте local/ollama.")
    else:
        ui.error("Не найден config.example.json.")
        return 1

    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path):
        ui.success(f"База состояния инициализирована: {cfg.db_path}")
    ui.dim(f"Корень репозитория: {cfg.repo_root}")
    return 0


def cmd_sync(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path) as db:
        ui.info(f"Синхронизация .ftl ({cfg.source_lang} -> {cfg.target_lang})...")
        rep = sync_ftl_sources(cfg, db, path_filter=args.path)
        ui.success(
            f"FTL: файлов {rep.ftl_files_scanned} | новых {rep.inserted} | обновлено {rep.updated} | "
            f"устарело {rep.outdated} | импортировано готовых {rep.existing_target_imported}"
        )
        if args.with_entities:
            ui.info("Извлечение entity-прототипов из Resources/Prototypes/...")
            erep = sync_entity_sources(cfg, db, path_filter=args.entity_path)
            ui.success(
                f"Entities: записей {erep.entities_scanned} | новых {erep.inserted} | обновлено {erep.updated} | "
                f"устарело {erep.outdated} | импортировано готовых {erep.existing_target_imported}"
            )
        if getattr(args, "with_guidebooks", False):
            ui.info("Синхронизация руководств из Resources/ServerInfo/...")
            grep = sync_guidebook_sources(cfg, db, path_filter=getattr(args, "guidebook_path", None))
            ui.success(
                f"Guidebooks: файлов {grep.guidebooks_scanned} | новых {grep.inserted} | обновлено {grep.updated} | "
                f"устарело {grep.outdated} | импортировано готовых {grep.existing_target_imported}"
            )
        if getattr(args, "with_maps", False):
            ui.info("Извлечение имён/описаний MetaData из Resources/Maps/...")
            mrep = sync_map_sources(cfg, db, path_filter=getattr(args, "map_path", None))
            ui.success(
                f"Maps: карт {mrep.maps_scanned} | уникальных строк {mrep.entities_scanned} | новых {mrep.inserted} | "
                f"обновлено {mrep.updated} | устарело {mrep.outdated} | импортировано {mrep.existing_target_imported}"
            )
    return 0


def cmd_sync_guidebooks(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path) as db:
        ui.info(f"Сканирование руководств в {cfg.server_info_root} (фильтр: {args.path or 'все'})...")
        rep = sync_guidebook_sources(cfg, db, path_filter=args.path)
        ui.success(
            f"Guidebooks: файлов {rep.guidebooks_scanned} | новых сегментов {rep.inserted} | "
            f"обновлено {rep.updated} | устарело {rep.outdated} | импортировано {rep.existing_target_imported}"
        )
        ui.dim(
            f"Исходные XML/TXT не изменяются; переводы выгружаются в "
            f"Resources/Locale/{cfg.target_lang}/{cfg.server_info_locale_prefix}/."
        )
    return 0


def cmd_sync_maps(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path) as db:
        ui.info(f"Сканирование MetaData в картах {cfg.maps_root} (фильтр: {args.path or 'все'})...")
        rep = sync_map_sources(cfg, db, path_filter=args.path)
        ui.success(
            f"Maps: карт {rep.maps_scanned} | уникальных строк {rep.entities_scanned} | новых {rep.inserted} | "
            f"обновлено {rep.updated} | устарело {rep.outdated} | импортировано {rep.existing_target_imported}"
        )
        ui.dim(
            f"Исходные .yml карты не изменяются; словарь сохраняется в "
            f"Resources/Locale/{cfg.target_lang}/_pulsar/map-names.ftl и map-descs.ftl."
        )
    return 0


def cmd_extract_entities(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path) as db:
        ui.info(f"Сканирование type: entity в {cfg.prototypes_root} (фильтр: {args.path or 'все'})...")
        rep = sync_entity_sources(cfg, db, path_filter=args.path)
        ui.success(
            f"Извлечено полей сущностей: {rep.entities_scanned} | новых {rep.inserted} | "
            f"обновлено {rep.updated} | устарело {rep.outdated} | импортировано готовых {rep.existing_target_imported}"
        )
        ui.dim("Исходные .yml файлы не изменялись (SS14 подхватывает локализацию через ent-<ID> в .ftl).")
    return 0


def _collect_existing_loc_keys(locale_dir: Path) -> set[str]:
    keys: set[str] = set()
    if not locale_dir.is_dir():
        return keys
    for p in locale_dir.rglob("*.ftl"):
        doc = parse_ftl_file(p)
        for node in doc.entries():
            keys.add(node.key)
    return keys


def cmd_extract_yaml(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    existing_keys = _collect_existing_loc_keys(cfg.source_locale_dir)
    fields = (
        {f.strip() for f in args.fields.split(",") if f.strip()}
        if args.fields
        else set(DEFAULT_HARDCODED_FIELDS)
    )

    ui.info(
        f"Поиск захардкоженных строк в не-entity YAML (путь: {args.path or 'все'}, "
        f"компоненты entity: {'да' if args.include_components else 'нет'})..."
    )
    matches = scan_hardcoded_yaml_strings(
        cfg.prototypes_root,
        existing_keys,
        path_filter=args.path,
        fields=fields,
        include_entity_components=args.include_components,
        allow_single_word=args.allow_single_word,
    )

    if not matches:
        ui.info("Захардкоженных строк, подходящих под критерии, не найдено.")
        return 0

    rows = [
        (
            m.rel_yml_path,
            str(m.line_index + 1),
            f"{m.proto_type}/{m.component_type or '-'}",
            m.field_name,
            m.proposed_key,
            m.raw_value[:60] + ("..." if len(m.raw_value) > 60 else ""),
        )
        for m in matches[: args.limit]
    ]
    ui.print_table(
        f"Найдено кандидатов: {len(matches)} (показано {len(rows)})",
        ["YAML", "Строка", "Тип/Комп.", "Поле", "Предложенный LocId", "Текст"],
        rows,
    )

    patches = build_yaml_patches(matches)
    if args.diff:
        for _, (_, _, diff_text) in patches.items():
            if diff_text:
                ui.print_diff(diff_text)

    if not args.apply:
        ui.warn(
            "Режим предпросмотра (--dry-run по умолчанию). Файлы НЕ изменены.\n"
            "Проверьте, что целевые поля действительно передаются в Loc.GetString в C#, "
            "и повторите с флагом --apply для записи .ftl и патча .yml."
        )
        return 0

    ftl_groups: dict[str, list] = {}
    for m in matches:
        ftl_groups.setdefault(m.rel_ftl_path, []).append(m)

    for rel_ftl, items in ftl_groups.items():
        src_ftl_path = cfg.source_locale_dir / rel_ftl
        src_ftl_path.parent.mkdir(parents=True, exist_ok=True)
        existing_text = src_ftl_path.read_text(encoding="utf-8-sig") if src_ftl_path.is_file() else ""
        additions = [format_ftl_entry(m.proposed_key, m.raw_value) for m in items]
        sep = "\n" if (existing_text and not existing_text.endswith("\n\n")) else ""
        if existing_text and not existing_text.endswith("\n"):
            sep = "\n\n"
        new_ftl = existing_text + sep + "\n".join(additions) + "\n"
        src_ftl_path.write_text(new_ftl, encoding="utf-8", newline="\n")

    for yml_path, (_, patched_text, _) in patches.items():
        yml_path.write_text(patched_text, encoding="utf-8")

    with TranslationDB(cfg.db_path) as db:
        for m in matches:
            db.upsert_source(
                rel_path=m.rel_ftl_path,
                key=m.proposed_key,
                attr="",
                entry_kind="yaml_extracted",
                is_term=False,
                source_text=m.raw_value,
                context={
                    "yaml_file": m.rel_yml_path,
                    "prototype_type": m.proto_type,
                    "prototype_id": m.proto_id,
                    "component": m.component_type,
                    "field": m.field_name,
                },
                is_reference_only=False,
            )
        db.commit()

    ui.success(
        f"Извлечено строк: {len(matches)} | обновлено YAML: {len(patches)} | "
        f"обновлено .ftl ({cfg.source_lang}): {len(ftl_groups)} | добавлено в очередь перевода."
    )
    return 0


def _run_translation_job(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    path_filter: str | None = None,
    entry_kind: str | None = None,
    limit: int | None = None,
    sample: int | None = None,
    sample_files: int | None = None,
    seed: int | None = None,
    batch_size: int | None = None,
    two_pass: bool = False,
    search: str | None = None,
    ids_filter: list[int] | None = None,
    per_item_hints: dict[int, str] | None = None,
    run_label: str | None = None,
    include_outdated: bool = False,
    include_needs_review: bool = False,
    retranslate: bool = False,
    continue_on_error: bool = False,
    workers: int = 1,
    dry_run: bool = False,
) -> tuple[int, int | None]:
    if retranslate and not (path_filter or search or ids_filter or sample or sample_files or limit):
        ui.error("Для --retranslate обязательно укажите фильтр (--path, --search, --sample или --limit), чтобы случайно не переперевести всю базу.")
        return 1, None

    provider_cfg = cfg.get_provider()
    glossary = load_glossary(cfg.glossary_path, cfg.target_lang)
    workers = max(1, int(workers))

    if retranslate:
        statuses = ["untranslated", "ai_draft", "needs_review", "outdated", "approved"]
    else:
        statuses = ["untranslated"]
        if include_outdated:
            statuses.append("outdated")
        if include_needs_review:
            statuses.append("needs_review")

    selected_rel_paths: list[str] | None = None
    sample_ids: list[int] | None = None

    if sample_files:
        selected_rel_paths = db.sample_rel_paths(
            sample_files,
            statuses=statuses,
            path_prefix=path_filter,
            entry_kind=entry_kind,
            exclude_references=True,
            seed=seed,
        )
        if not selected_rel_paths:
            ui.info("Нет файлов с непереведёнными строками по заданным фильтрам.")
            return 0, None
        preview = ", ".join(selected_rel_paths[:6])
        more = f" (+ ещё {len(selected_rel_paths) - 6})" if len(selected_rel_paths) > 6 else ""
        ui.info(f"Случайно выбрано файлов: {len(selected_rel_paths)} ({preview}{more})")

    if sample:
        sample_ids = db.sample_entry_ids(
            sample,
            statuses=statuses,
            path_prefix=path_filter,
            entry_kind=entry_kind,
            exclude_references=True,
            rel_paths=selected_rel_paths,
            keep_key_groups=True,
            seed=seed,
        )

    effective_ids = ids_filter if ids_filter is not None else sample_ids
    entries = db.query_entries(
        statuses=statuses,
        path_prefix=path_filter,
        entry_kind=entry_kind,
        search=search,
        exclude_references=True,
        rel_paths=selected_rel_paths,
        ids=effective_ids,
        limit=limit,
    )

    if not entries:
        ui.info("Нет записей для перевода по заданным фильтрам.")
        return 0, None

    distinct_files = sorted({e.rel_path for e in entries})
    if sample or sample_files:
        ui.info(
            f"Пробная выборка для перевода: {len(entries)} строк из {len(distinct_files)} файлов"
            + (f" (seed={seed})" if seed is not None else "")
            + "."
        )

    batches = group_entries_into_batches(
        entries,
        batch_size=batch_size or cfg.translation.batch_size,
        max_chars=cfg.translation.max_chars_per_batch,
    )

    ui.info(
        f"Провайдер: {provider_cfg.name} ({provider_cfg.model}) | "
        f"Язык: {cfg.source_lang} -> {cfg.target_lang} | "
        f"Записей: {len(entries)} | Батчей: {len(batches)} | "
        f"Потоков: {workers} | 2-pass: {'да' if two_pass else 'нет'}"
    )

    if dry_run:
        if sample or sample_files:
            ui.dim("Выбранные файлы:")
            for fp in distinct_files[:15]:
                ui.dim(f"  - {fp}")
            if len(distinct_files) > 15:
                ui.dim(f"  ... и ещё {len(distinct_files) - 15} файлов.")
        for i, b in enumerate(batches[:5], start=1):
            ui.dim(f"  Batch {i}: {len(b)} шт. ({b[0].rel_path} ... {b[-1].full_key})")
        if len(batches) > 5:
            ui.dim(f"  ... и ещё {len(batches) - 5} батчей.")
        ui.warn("Dry-run завершён, запросы к ИИ не отправлялись.")
        return 0, None

    run_scope = run_label or path_filter or ""
    if sample or sample_files:
        tag = f"sample={len(entries)}/{len(distinct_files)}f"
        run_scope = f"{run_scope} [{tag}]" if run_scope else f"[{tag}]"

    run_id = db.create_run(
        provider=provider_cfg.name,
        model=provider_cfg.model,
        path_filter=run_scope,
        entry_kind=entry_kind or "",
        two_pass=two_pass,
        total_planned=len(entries),
    )

    runs_dir = cfg.state_root / "runs"
    runs_dir.mkdir(parents=True, exist_ok=True)
    log_path = runs_dir / f"run_{run_id}.log"
    ui.info(f"Запущен прогон Run #{run_id} (лог: {log_path})")

    done_items = 0
    flagged_review = 0
    warn_items = 0
    err_batches = 0
    run_usage = UsageStats()
    t0 = time.monotonic()
    final_status = "completed"

    def _log(msg: str) -> None:
        with log_path.open("a", encoding="utf-8") as fh:
            fh.write(msg + "\n")

    def _usage_tag() -> str:
        parts: list[str] = []
        if run_usage.total_tokens > 0:
            parts.append(f"{_format_tokens(run_usage.total_tokens)} tok")
        if run_usage.cost_usd > 0:
            cost_s = _format_usd(run_usage.cost_usd)
            if 0 < done_items < len(entries):
                est_total = run_usage.cost_usd / done_items * len(entries)
                cost_s += f" / ~{_format_usd(est_total)}"
            parts.append(cost_s)
        return (" | " + " | ".join(parts)) if parts else ""

    def _batch_usage_log(u: UsageStats) -> str:
        if u.total_tokens == 0 and u.cost_usd <= 0:
            return ""
        extra = f", cached={u.cached_tokens}" if u.cached_tokens else ""
        extra += f", reason={u.reasoning_tokens}" if u.reasoning_tokens else ""
        return f" | in={u.prompt_tokens}, out={u.completion_tokens}{extra}, cost={_format_usd(u.cost_usd)}"

    def _persist_run_progress(status: str | None = None) -> None:
        db.update_run_progress(
            run_id,
            translated_count=done_items,
            needs_review_count=flagged_review,
            warning_count=warn_items,
            error_count=err_batches,
            prompt_tokens=run_usage.prompt_tokens,
            completion_tokens=run_usage.completion_tokens,
            cached_tokens=run_usage.cached_tokens,
            reasoning_tokens=run_usage.reasoning_tokens,
            cost_usd=run_usage.cost_usd,
            status=status,
        )

    _log(
        f"=== Run #{run_id} | {provider_cfg.name}/{provider_cfg.model} | "
        f"{cfg.source_lang}->{cfg.target_lang} | planned={len(entries)} | batches={len(batches)} | workers={workers} ==="
    )

    def _commit_batch_results(
        b_idx: int,
        batch: list[TranslationEntry],
        results: list[Any],
        batch_usage: UsageStats,
    ) -> None:
        nonlocal done_items, flagged_review, warn_items
        run_usage.add(batch_usage)
        entry_map = {e.id: e for e in batch}
        for res in results:
            if not res.translation:
                warn_items += 1
                _log(f"  [WARN] #{res.entry_id} missing translation")
                continue
            db.save_ai_result(
                res.entry_id,
                translation=res.translation,
                notes=res.note,
                needs_review=res.needs_review,
                warnings=res.warnings,
                provider=provider_cfg.name,
                model=provider_cfg.model,
                run_id=run_id,
                clear_human=retranslate,
            )
            done_items += 1
            e = entry_map.get(res.entry_id)
            key_label = f"{e.rel_path}::{e.full_key}" if e else f"#{res.entry_id}"
            if res.needs_review:
                flagged_review += 1
                _log(f"  [REVIEW] {key_label} | note={res.note!r}")
            if res.warnings:
                warn_items += 1
                _log(f"  [FLUENT WARN] {key_label} | {'; '.join(res.warnings)}")
        _persist_run_progress()

    def _worker_call(batch: list[TranslationEntry]) -> tuple[list[Any], UsageStats]:
        with LLMClient(
            provider_cfg,
            timeout_seconds=cfg.translation.timeout_seconds,
            max_retries=cfg.translation.max_retries,
        ) as local_client:
            try:
                results = translate_batch(
                    local_client,
                    batch,
                    cfg=cfg,
                    glossary=glossary,
                    two_pass=two_pass,
                    per_item_hints=per_item_hints,
                )
                return results, local_client.total_usage
            except Exception as exc:
                exc._usage = local_client.total_usage  # type: ignore[attr-defined]
                raise

    try:
        with ui.progress_bar(len(batches), description=f"Run #{run_id}: перевод...") as prog:
            if workers == 1:
                with LLMClient(
                    provider_cfg,
                    timeout_seconds=cfg.translation.timeout_seconds,
                    max_retries=cfg.translation.max_retries,
                ) as client:
                    for b_idx, batch in enumerate(batches, start=1):
                        elapsed = max(1.0, time.monotonic() - t0)
                        speed = done_items / elapsed * 60.0
                        prog.update(
                            f"Run #{run_id} [{b_idx}/{len(batches)}] {batch[0].rel_path} ({speed:.0f} стр/мин{_usage_tag()})"
                        )
                        try:
                            results = translate_batch(
                                client,
                                batch,
                                cfg=cfg,
                                glossary=glossary,
                                two_pass=two_pass,
                                per_item_hints=per_item_hints,
                            )
                            batch_usage = client.drain_usage()
                            _commit_batch_results(b_idx, batch, results, batch_usage)
                            _log(
                                f"[OK] Batch {b_idx}/{len(batches)} ({batch[0].rel_path}, {len(batch)} items)"
                                f"{_batch_usage_log(batch_usage)}"
                            )
                            elapsed = max(1.0, time.monotonic() - t0)
                            speed = done_items / elapsed * 60.0
                            prog.update(
                                f"Run #{run_id} [{b_idx}/{len(batches)}] {batch[0].rel_path} ({speed:.0f} стр/мин{_usage_tag()})"
                            )
                        except Exception as exc:
                            failed_usage = client.drain_usage()
                            run_usage.add(failed_usage)
                            err_batches += 1
                            _log(
                                f"[ERROR] Batch {b_idx}/{len(batches)} ({batch[0].rel_path}): {exc}"
                                f"{_batch_usage_log(failed_usage)}"
                            )
                            ui.error(f"Ошибка на батче {b_idx}: {exc}")
                            _persist_run_progress()
                            if not continue_on_error:
                                final_status = "failed"
                                return 1, run_id
                        prog.advance(1)
            else:
                with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
                    future_map = {
                        pool.submit(_worker_call, batch): (b_idx, batch)
                        for b_idx, batch in enumerate(batches, start=1)
                    }
                    completed_batches = 0
                    for fut in concurrent.futures.as_completed(future_map):
                        b_idx, batch = future_map[fut]
                        completed_batches += 1
                        try:
                            results, batch_usage = fut.result()
                            _commit_batch_results(b_idx, batch, results, batch_usage)
                            _log(
                                f"[OK] Batch {b_idx}/{len(batches)} ({batch[0].rel_path}, {len(batch)} items)"
                                f"{_batch_usage_log(batch_usage)}"
                            )
                        except Exception as exc:
                            failed_usage = getattr(exc, "_usage", None)
                            if isinstance(failed_usage, UsageStats):
                                run_usage.add(failed_usage)
                            err_batches += 1
                            _log(
                                f"[ERROR] Batch {b_idx}/{len(batches)} ({batch[0].rel_path}): {exc}"
                                + (_batch_usage_log(failed_usage) if isinstance(failed_usage, UsageStats) else "")
                            )
                            ui.error(f"Ошибка на батче {b_idx}: {exc}")
                            _persist_run_progress()
                            if not continue_on_error:
                                final_status = "failed"
                                for pending in future_map:
                                    pending.cancel()
                                return 1, run_id
                        elapsed = max(1.0, time.monotonic() - t0)
                        speed = done_items / elapsed * 60.0
                        prog.update(
                            f"Run #{run_id} [{completed_batches}/{len(batches)}] {batch[0].rel_path} ({speed:.0f} стр/мин{_usage_tag()})"
                        )
                        prog.advance(1)
    except KeyboardInterrupt:
        final_status = "interrupted"
        _log("[INTERRUPTED] Stopped by user; progress saved in SQLite.")
        ui.warn(f"\nПрогон Run #{run_id} остановлен пользователем. Весь переведённый прогресс сохранён!")
        if run_usage.total_tokens > 0 or run_usage.cost_usd > 0:
            usage_line = _format_usage_summary(
                prompt_tokens=run_usage.prompt_tokens,
                completion_tokens=run_usage.completion_tokens,
                cached_tokens=run_usage.cached_tokens,
                reasoning_tokens=run_usage.reasoning_tokens,
                cost_usd=run_usage.cost_usd,
            )
            _log(f"[USAGE] {usage_line}")
            ui.info(f"Расход за прогон: {usage_line}")
        return 130, run_id
    finally:
        _persist_run_progress(status=final_status)

    ui.success(
        f"Run #{run_id} завершён! Переведено: {done_items} | needs_review: {flagged_review} | "
        f"предупреждений Fluent: {warn_items} | ошибок батчей: {err_batches}."
    )
    if run_usage.total_tokens > 0 or run_usage.cost_usd > 0:
        usage_line = _format_usage_summary(
            prompt_tokens=run_usage.prompt_tokens,
            completion_tokens=run_usage.completion_tokens,
            cached_tokens=run_usage.cached_tokens,
            reasoning_tokens=run_usage.reasoning_tokens,
            cost_usd=run_usage.cost_usd,
        )
        _log(f"[USAGE] {usage_line}")
        ui.info(f"Расход за прогон: {usage_line}")
    ui.dim(f"Отчёт по прогону:   python Tools/_Pulsar/Translation/main.py report --run {run_id}")
    if done_items <= 200:
        ui.dim(f"Открыть всё в TUI:  python Tools/_Pulsar/Translation/main.py tui --run {run_id}")
    else:
        ui.dim(f"Выборка 100 в TUI:  python Tools/_Pulsar/Translation/main.py tui --run {run_id} --sample 100")
    ui.dim(f"Принять чистые:     python Tools/_Pulsar/Translation/main.py approve --run {run_id}")
    return 0, run_id


def cmd_translate(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    two_pass = bool(args.two_pass or cfg.translation.two_pass)
    with TranslationDB(cfg.db_path) as db:
        rc, _ = _run_translation_job(
            cfg,
            db,
            path_filter=args.path,
            entry_kind=args.kind,
            limit=args.limit,
            sample=args.sample,
            sample_files=args.sample_files,
            seed=args.seed,
            batch_size=args.batch_size,
            two_pass=two_pass,
            search=args.search,
            include_outdated=args.include_outdated,
            include_needs_review=args.include_needs_review,
            retranslate=args.retranslate,
            continue_on_error=args.continue_on_error,
            workers=args.workers,
            dry_run=args.dry_run,
        )
        return rc


def cmd_auto(args: argparse.Namespace) -> int:
    """One-command full pipeline: sync -> translate -> validate -> report -> optional apply."""
    cfg = _load_cfg_from_args(args)
    if not (TOOL_DIR / "config.json").is_file() and (TOOL_DIR / "config.example.json").is_file():
        shutil.copyfile(TOOL_DIR / "config.example.json", TOOL_DIR / "config.json")
        ui.info(f"Создан config.json из шаблона: {TOOL_DIR / 'config.json'}")

    two_pass = bool(args.two_pass or cfg.translation.two_pass)
    with TranslationDB(cfg.db_path) as db:
        ui.info(f"[1/4] Синхронизация .ftl ({cfg.source_lang} -> {cfg.target_lang})...")
        rep = sync_ftl_sources(cfg, db, path_filter=args.path)
        ui.success(f"FTL: новых {rep.inserted}, устарело {rep.outdated}, импортировано {rep.existing_target_imported}")

        if args.with_entities:
            ui.info("[1b/4] Извлечение entity-прототипов из YAML...")
            erep = sync_entity_sources(cfg, db, path_filter=args.entity_path)
            ui.success(f"Entities: новых {erep.inserted}, устарело {erep.outdated}")

        if getattr(args, "with_guidebooks", False):
            ui.info("[1c/4] Синхронизация руководств из Resources/ServerInfo/...")
            grep = sync_guidebook_sources(cfg, db, path_filter=getattr(args, "guidebook_path", None))
            ui.success(f"Guidebooks: файлов {grep.guidebooks_scanned}, новых {grep.inserted}, устарело {grep.outdated}")

        if getattr(args, "with_maps", False):
            ui.info("[1d/4] Извлечение имён/описаний карт из Resources/Maps/...")
            mrep = sync_map_sources(cfg, db, path_filter=getattr(args, "map_path", None))
            ui.success(f"Maps: карт {mrep.maps_scanned}, новых {mrep.inserted}, устарело {mrep.outdated}")

        ui.info("[2/4] Запуск перевода ИИ...")
        rc, run_id = _run_translation_job(
            cfg,
            db,
            path_filter=args.path,
            entry_kind=args.kind,
            limit=args.limit,
            sample=args.sample,
            sample_files=args.sample_files,
            seed=args.seed,
            batch_size=args.batch_size,
            two_pass=two_pass,
            include_outdated=True,
            include_needs_review=args.include_needs_review,
            continue_on_error=True,
            workers=args.workers,
            dry_run=args.dry_run,
        )

        if args.dry_run:
            return rc

        ui.info("[3/4] Генерация отчёта...")
        run_obj = db.get_run(run_id) if run_id is not None else None
        md = build_markdown_report(cfg, db, run=run_obj, path_prefix=args.path)
        report_name = f"run_{run_id}_report.md" if run_id is not None else "latest_report.md"
        report_path = save_report(md, cfg.state_root / "runs" / report_name)
        ui.success(f"Отчёт сохранён: {report_path}")

        if args.apply_drafts:
            ui.info("[4/4] Запись переводов (включая черновики ИИ) в Resources/Locale/...")
            ares = apply_translations_to_disk(
                cfg,
                db,
                path_filter=args.path,
                include_ai_drafts=True,
                dry_run=False,
                skip_pure_ref_only_files=not args.include_ref_files,
            )
            ui.success(
                f"Записано в {cfg.target_locale_dir}: создано {ares.files_created}, обновлено {ares.files_changed}."
            )
        else:
            ui.dim("[4/4] Файлы в Resources/Locale/ не записывались (укажите --apply-drafts или запустите `apply`).")

        return rc


def cmd_review(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    glossary = load_glossary(cfg.glossary_path, cfg.target_lang)
    statuses = _parse_status_filter(args.status)

    with TranslationDB(cfg.db_path) as db:
        run_id = _resolve_run_id(db, args.run)
        sample_ids: list[int] | None = None
        if args.sample:
            sample_ids = db.sample_entry_ids(
                args.sample,
                statuses=statuses,
                path_prefix=args.path,
                entry_kind=args.kind,
                warnings_only=args.warnings_only,
                has_notes_only=args.notes_only,
                exclude_references=True,
                search=args.search,
                run_id=run_id,
                seed=args.seed,
            )
            ui.info(f"Сформирована равномерная выборка по файлам: {len(sample_ids)} строк.")

        entries = db.query_entries(
            statuses=statuses,
            path_prefix=args.path,
            entry_kind=args.kind,
            warnings_only=args.warnings_only,
            has_notes_only=args.notes_only,
            exclude_references=True,
            search=args.search,
            run_id=run_id,
            ids=sample_ids,
            limit=args.limit,
        )
        run_interactive_review(
            cfg,
            db,
            glossary,
            entries,
            editor_cmd=args.editor,
            provider_override=args.provider,
        )
    return 0


def cmd_tui(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    glossary = load_glossary(cfg.glossary_path, cfg.target_lang)
    statuses = _parse_status_filter(args.status)

    with TranslationDB(cfg.db_path) as db:
        run_id = _resolve_run_id(db, args.run)
        sample_ids: list[int] | None = None
        if args.sample:
            sample_ids = db.sample_entry_ids(
                args.sample,
                statuses=statuses,
                path_prefix=args.path,
                entry_kind=args.kind,
                warnings_only=args.warnings_only,
                has_notes_only=args.notes_only,
                exclude_references=True,
                search=args.search,
                run_id=run_id,
                seed=args.seed,
            )
        return launch_tui(
            cfg,
            db,
            glossary,
            initial_status=args.status,
            path_prefix=args.path,
            entry_kind=args.kind,
            warnings_only=args.warnings_only,
            notes_only=args.notes_only,
            run_id=run_id,
            search=args.search or "",
            limit=args.limit,
            sample_ids=sample_ids,
            provider_override=args.provider,
        )


def cmd_approve(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    statuses = ["ai_draft"]
    if args.include_needs_review:
        statuses.append("needs_review")
    if args.include_outdated:
        statuses.append("outdated")

    with TranslationDB(cfg.db_path) as db:
        run_id = _resolve_run_id(db, args.run)
        cnt = db.bulk_approve(
            path_prefix=args.path,
            run_id=run_id,
            statuses=statuses,
            allow_warnings=args.allow_warnings,
            dry_run=args.dry_run,
        )

    prefix = "[DRY-RUN] " if args.dry_run else ""
    if cnt == 0:
        ui.info(f"{prefix}Подходящих записей для массового принятия не найдено.")
    else:
        ui.success(
            f"{prefix}Переведено в статус approved: {cnt} записей "
            f"(статусы: {', '.join(statuses)}, предупреждения: {'разрешены' if args.allow_warnings else 'исключены'})."
        )
        if not args.dry_run:
            ui.dim("Теперь можно записать их в игру: python Tools/_Pulsar/Translation/main.py apply")
    return 0


def cmd_files(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    if not cfg.db_path.is_file():
        ui.warn(f"База состояния ещё не создана ({cfg.db_path}). Запустите `python main.py sync`.")
        return 0

    with TranslationDB(cfg.db_path) as db:
        run_id = _resolve_run_id(db, args.run)
        files = db.get_file_progress(path_prefix=args.path, run_id=run_id, mode=args.filter)

    if not files:
        ui.info("Нет файлов, подходящих под выбранный фильтр.")
        return 0

    rows = [
        (
            f["rel_path"],
            str(f["total"]),
            f"{f['pct_translated']:.0f}%",
            str(f["approved"]),
            str(f["ai_draft"]),
            str(f["needs_review"]),
            str(f["untranslated"]),
            str(f["warnings"]),
        )
        for f in files[: args.limit]
    ]
    ui.print_table(
        f"Файлы ({args.filter}): показано {len(rows)} из {len(files)}",
        ["Файл", "Всего", "Перев.%", "Approved", "AI Draft", "Review", "Не перев.", "Warn"],
        rows,
    )
    return 0


def cmd_runs(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    if not cfg.db_path.is_file():
        ui.warn(f"База состояния ещё не создана ({cfg.db_path}).")
        return 0

    with TranslationDB(cfg.db_path) as db:
        runs = db.list_runs(limit=args.limit)
        tot = db.get_total_usage()

    if not runs:
        ui.info("Ещё не было ни одного прогона ИИ.")
        return 0

    rows = []
    for r in runs:
        tok_cell = _format_tokens(r.total_tokens) if r.total_tokens > 0 else "-"
        if r.cost_usd > 0:
            cost_cell = _format_usd(r.cost_usd)
        elif r.total_tokens > 0 and r.provider in ("local", "ollama"):
            cost_cell = "$0.00"
        else:
            cost_cell = "-"
        rows.append(
            (
                f"#{r.id}",
                r.started_at,
                f"{r.provider}/{r.model}",
                r.path_filter or "(весь)",
                f"{r.translated_count}/{r.total_planned}",
                str(r.needs_review_count),
                str(r.warning_count),
                str(r.error_count),
                tok_cell,
                cost_cell,
                r.status,
            )
        )
    ui.print_table(
        f"История прогонов ИИ ({cfg.target_lang})",
        ["Run", "Начало (UTC)", "Модель", "Область", "Переведено", "Review", "Warn", "Err", "Токены", "Стоимость", "Статус"],
        rows,
    )
    if tot["total_tokens"] > 0 or tot["cost_usd"] > 0:
        ui.info(
            "Суммарный расход по всем прогонам: "
            + _format_usage_summary(
                prompt_tokens=tot["prompt_tokens"],
                completion_tokens=tot["completion_tokens"],
                cached_tokens=tot["cached_tokens"],
                reasoning_tokens=tot["reasoning_tokens"],
                cost_usd=tot["cost_usd"],
            )
        )
    return 0


def cmd_report(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    if not cfg.db_path.is_file():
        ui.warn(f"База состояния ещё не создана ({cfg.db_path}).")
        return 0

    with TranslationDB(cfg.db_path) as db:
        run_obj = None
        if args.run:
            rid = _resolve_run_id(db, args.run)
            run_obj = db.get_run(rid) if rid is not None else None
            if run_obj is None:
                ui.error(f"Прогон #{args.run} не найден.")
                return 1
        md = build_markdown_report(
            cfg,
            db,
            run=run_obj,
            path_prefix=args.path,
            max_spotlight=args.limit,
        )

    if args.output:
        out_path = save_report(md, Path(args.output))
        ui.success(f"Отчёт сохранён в {out_path}")
    else:
        print(md)
    return 0


def cmd_export_review(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    statuses = _parse_status_filter(args.status)

    with TranslationDB(cfg.db_path) as db:
        run_id = _resolve_run_id(db, args.run)
        sample_ids: list[int] | None = None
        if args.sample:
            sample_ids = db.sample_entry_ids(
                args.sample,
                statuses=statuses,
                path_prefix=args.path,
                entry_kind=args.kind,
                warnings_only=args.warnings_only,
                has_notes_only=args.notes_only,
                exclude_references=True,
                search=args.search,
                run_id=run_id,
                seed=args.seed,
            )
            ui.info(f"Сформирована равномерная выборка по файлам: {len(sample_ids)} строк.")

        entries = db.query_entries(
            statuses=statuses,
            path_prefix=args.path,
            entry_kind=args.kind,
            warnings_only=args.warnings_only,
            has_notes_only=args.notes_only,
            exclude_references=True,
            search=args.search,
            run_id=run_id,
            ids=sample_ids,
            limit=args.limit,
        )
        out_path = Path(args.output)
        count = export_review_file(entries, out_path)
        ui.success(f"Экспортировано записей: {count} -> {out_path}")
        ui.dim("Отредактируйте колонку human_translation (и при желании status), затем импортируйте через `import-review`.")
    return 0


def cmd_import_review(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path) as db:
        stats = import_review_file(
            cfg,
            db,
            Path(args.input),
            auto_approve_edited=not args.no_auto_approve,
        )
        ui.success(
            f"Импорт завершён: обновлено {stats['updated']} | принято (approved) {stats['approved']} | "
            f"с предупреждениями Fluent {stats['warnings']} | без изменений {stats['skipped_unchanged']}"
        )
    return 0


def cmd_apply(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    with TranslationDB(cfg.db_path) as db:
        res = apply_translations_to_disk(
            cfg,
            db,
            path_filter=args.path,
            include_ai_drafts=args.include_ai_drafts,
            dry_run=args.dry_run,
            collect_diff=args.diff,
            skip_pure_ref_only_files=not args.include_ref_files,
        )
        if args.diff:
            for d in res.diffs:
                ui.print_diff(d)
        prefix = "[DRY-RUN] " if args.dry_run else ""
        ui.success(
            f"{prefix}Целевой каталог: {cfg.target_locale_dir} | "
            f"создано: {res.files_created} | обновлено: {res.files_changed} | без изменений: {res.files_unchanged}"
        )
    return 0


def cmd_polish(args: argparse.Namespace) -> int:
    """Audit Russian translations for grammar/case/gender/terminology issues and optionally fix them with AI."""
    cfg = _load_cfg_from_args(args)
    selected_cats: set[str] | None = None
    if args.category and args.category.lower() != "all":
        raw_cats = [c.strip() for c in args.category.split(",") if c.strip()]
        invalid = [c for c in raw_cats if c not in GRAMMAR_CATEGORIES]
        if invalid:
            ui.error(
                f"Неизвестные категории: {', '.join(invalid)}. Доступные: {', '.join(GRAMMAR_CATEGORIES)}"
            )
            return 1
        selected_cats = set(raw_cats)

    with TranslationDB(cfg.db_path) as db:
        entries = db.query_entries(
            statuses=["ai_draft", "needs_review", "outdated", "approved"],
            path_prefix=args.path,
            exclude_references=True,
        )
        issues = audit_russian_entries(entries, categories=selected_cats)

        if not issues:
            ui.success("Грамматических и терминологических проблем по выбранным правилам не найдено!")
            return 0

        by_cat: dict[str, list[Any]] = {}
        for iss in issues:
            by_cat.setdefault(iss.category, []).append(iss)

        hints_by_id: dict[int, list[str]] = {}
        for iss in issues:
            hints_by_id.setdefault(iss.entry_id, []).append(iss.fix_hint)
        combined_hints = {eid: " | ".join(dict.fromkeys(hs)) for eid, hs in hints_by_id.items()}
        target_ids = list(combined_hints.keys())
        if args.limit and len(target_ids) > args.limit:
            target_ids = target_ids[: args.limit]
            combined_hints = {eid: combined_hints[eid] for eid in target_ids}

        summary_rows = [
            [
                cat,
                CATEGORY_LABELS.get(cat, cat),
                str(len(items)),
                f"{items[0].rel_path}::{items[0].full_key}",
            ]
            for cat, items in sorted(by_cat.items(), key=lambda kv: -len(kv[1]))
        ]
        ui.print_table(
            f"Аудит русской грамматики и терминологии (всего записей: {len(hints_by_id)}, проблем: {len(issues)})",
            ["Категория", "Описание", "Строк", "Пример ключа"],
            summary_rows,
        )

        if not args.fix:
            sample_rows = [
                [iss.category, f"{iss.rel_path}::{iss.full_key}", iss.message, iss.current_text.replace("\n", " ")[:65]]
                for iss in issues[: args.show]
            ]
            ui.print_table(
                f"Примеры найденных проблем (показано {len(sample_rows)} из {len(issues)})",
                ["Категория", "Ключ", "Проблема", "Текущий перевод"],
                sample_rows,
            )
            ui.info("Это режим аудита (ничего не изменено). Чтобы точечно исправить всё с ИИ:")
            cat_arg = f" --category {args.category}" if args.category and args.category != "all" else ""
            path_arg = f" --path {args.path}" if args.path else ""
            ui.dim(f"  python Tools/_Pulsar/Translation/main.py polish --fix{cat_arg}{path_arg} -w 4")
            return 0

        two_pass = not args.no_two_pass
        label = f"polish:{args.category or 'all'}" + (f" ({args.path})" if args.path else "")
        rc, _ = _run_translation_job(
            cfg,
            db,
            path_filter=args.path,
            ids_filter=target_ids,
            per_item_hints=combined_hints,
            run_label=label,
            batch_size=args.batch_size,
            two_pass=two_pass,
            retranslate=True,
            continue_on_error=args.continue_on_error,
            workers=args.workers,
            dry_run=args.dry_run,
        )
        return rc


def cmd_validate(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    parser_mode = "Mozilla fluent.syntax AST + SS14 checks" if has_strict_fluent_parser() else "built-in validator"
    ui.dim(f"Режим валидации: {parser_mode}")

    with TranslationDB(cfg.db_path) as db:
        entries = db.query_entries(
            path_prefix=args.path,
            exclude_references=False,
        )
        issues = 0
        rows = []
        for e in entries:
            text = e.human_translation or e.ai_translation
            if not text:
                continue
            if e.entry_kind == "guidebook":
                warns = validate_guidebook_translation(e.source_text, text, is_attr=bool(e.attr))
            else:
                warns = validate_ftl_translation(e.source_text, text, cfg.target_lang)
            db.update_warnings(e.id, warns)
            if warns:
                issues += 1
                if len(rows) < args.limit:
                    rows.append((str(e.id), e.rel_path, e.full_key, e.status, " | ".join(warns)))
        db.commit()

        if issues == 0:
            ui.success("Ошибок и предупреждений Fluent не обнаружено!")
        else:
            ui.print_table(
                f"Найдено проблемных записей: {issues} (показано {len(rows)})",
                ["ID", "Файл", "Ключ", "Статус", "Предупреждения"],
                rows,
            )
    return 0


def cmd_status(args: argparse.Namespace) -> int:
    cfg = _load_cfg_from_args(args)
    if not cfg.db_path.is_file():
        ui.warn(f"База состояния ещё не создана ({cfg.db_path}). Запустите `python main.py sync`.")
        return 0

    with TranslationDB(cfg.db_path) as db:
        st = db.get_stats(path_prefix=args.path)
        files = db.get_file_progress(path_prefix=args.path, mode="all")
        tot_u = db.get_total_usage()

    translatable = st["translatable"]
    bs = st["by_status"]
    approved_real = max(0, bs["approved"] - st["references"])
    translated_total = approved_real + bs["ai_draft"] + bs["needs_review"]
    pct_tr = (translated_total / translatable * 100.0) if translatable else 0.0
    pct_app = (approved_real / translatable * 100.0) if translatable else 0.0

    done_files = sum(1 for f in files if f["untranslated"] == 0)
    partial_files = sum(1 for f in files if 0 < f["translated"] < f["total"])
    untouched_files = sum(1 for f in files if f["translated"] == 0)

    summary_rows = [
        ("Переводимых строк (без ссылок)", str(translatable)),
        ("Переведено всего (approved + AI)", f"{translated_total} ({pct_tr:.1f}%)"),
        ("Принято человеком (approved)", f"{approved_real} ({pct_app:.1f}%)"),
        ("Чистых ссылок наследования ({ ent-... })", str(st["references"])),
        ("Черновики ИИ (ai_draft)", str(bs["ai_draft"])),
        ("Требует проверки (needs_review)", str(bs["needs_review"])),
        ("Устарело (outdated)", str(bs["outdated"])),
        ("Не переведено (untranslated)", str(bs["untranslated"])),
        ("Пропущено (skipped)", str(bs["skipped"])),
        ("С предупреждениями Fluent", str(st["warnings"])),
        ("С заметками ИИ об идиомах/шутках", str(st["with_notes"])),
        ("Файлы (готово / частично / не тронуто)", f"{done_files} / {partial_files} / {untouched_files} (всего {len(files)})"),
    ]
    if tot_u["total_tokens"] > 0 or tot_u["cost_usd"] > 0:
        summary_rows.append(
            (
                "Расход ИИ (все прогоны)",
                f"{_format_tokens(tot_u['total_tokens'])} tok | {_format_usd(tot_u['cost_usd'])}",
            )
        )
    ui.print_table(
        f"Статус локализации {cfg.source_lang} -> {cfg.target_lang}",
        ["Метрика", "Значение"],
        summary_rows,
    )

    if st["by_folder"]:
        f_rows = [
            (
                r["folder"],
                str(r["translatable"]),
                f"{((r['approved'] + r['ai_pending']) / r['translatable'] * 100.0) if r['translatable'] else 100.0:.0f}%",
                str(r["approved"]),
                str(r["ai_pending"]),
                str(r["outdated"]),
                str(r["untranslated"]),
            )
            for r in st["by_folder"][: args.top]
        ]
        ui.print_table(
            f"Топ-{len(f_rows)} разделов",
            ["Раздел", "Строк", "Перев.%", "Approved", "AI/Review", "Outdated", "Untranslated"],
            f_rows,
        )
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="pulsar-translate",
        description="Инструмент локализации Space Station Pulsar (ИИ + человек, FTL + YAML, CLI + TUI).",
    )
    parser.add_argument("--config", help="Путь к JSON-файлу конфигурации (по умолчанию config.json)")
    parser.add_argument("--source-lang", help="Исходный язык (по умолчанию en-US)")
    parser.add_argument("--lang", "-l", help="Целевой язык (по умолчанию ru-RU)")
    parser.add_argument("--provider", "-p", help="Провайдер ИИ: openrouter | local | ollama")
    parser.add_argument("--model", "-m", help="Переопределить модель ИИ")
    parser.add_argument("--base-url", help="Переопределить URL API провайдера")

    sub = parser.add_subparsers(dest="command", required=True)

    # init
    p_init = sub.add_parser("init", help="Создать config.json из шаблона и инициализировать БД")
    p_init.add_argument("--force", action="store_true", help="Перезаписать существующий config.json")
    p_init.set_defaults(func=cmd_init)

    # sync
    p_sync = sub.add_parser("sync", help="Синхронизировать .ftl (и опционально entities) в базу перевода")
    p_sync.add_argument("--path", help="Фильтр по пути внутри Resources/Locale/<source_lang>/")
    p_sync.add_argument("--with-entities", action="store_true", help="Также извлечь все type: entity из YAML")
    p_sync.add_argument("--entity-path", help="Фильтр пути внутри Resources/Prototypes/ для --with-entities")
    p_sync.add_argument("--with-guidebooks", action="store_true", help="Также синхронизировать XML/TXT руководства из Resources/ServerInfo/")
    p_sync.add_argument("--guidebook-path", help="Фильтр пути внутри Resources/ServerInfo/ для --with-guidebooks")
    p_sync.add_argument("--with-maps", action="store_true", help="Также извлечь уникальные MetaData.name/desc из карт Resources/Maps/")
    p_sync.add_argument("--map-path", help="Фильтр пути карты для --with-maps (напр. box.yml)")
    p_sync.set_defaults(func=cmd_sync)

    # sync-guidebooks
    p_gb = sub.add_parser(
        "sync-guidebooks",
        help="Синхронизировать XML/TXT руководства из Resources/ServerInfo/ (без изменения апстрим-файлов)",
    )
    p_gb.add_argument("--path", help="Фильтр пути внутри Resources/ServerInfo/ (напр. Guidebook/Antagonist)")
    p_gb.set_defaults(func=cmd_sync_guidebooks)

    # sync-maps
    p_mp = sub.add_parser(
        "sync-maps",
        help="Извлечь уникальные MetaData.name/desc из карт Resources/Maps/ в словарь _pulsar/map-*.ftl",
    )
    p_mp.add_argument("--path", help="Фильтр имени/пути карты (напр. box.yml; если не указан — все карты)")
    p_mp.set_defaults(func=cmd_sync_maps)

    # extract-entities
    p_ent = sub.add_parser(
        "extract-entities",
        help="Извлечь name/description/suffix у type: entity в ent-<ID> без изменения .yml",
    )
    p_ent.add_argument("--path", help="Фильтр пути внутри Resources/Prototypes/ (напр. Entities/Clothing)")
    p_ent.set_defaults(func=cmd_extract_entities)

    # extract-yaml
    p_yml = sub.add_parser(
        "extract-yaml",
        help="Найти и вынести захардкоженные строки из не-entity/компонентных YAML в .ftl (по умолчанию dry-run)",
    )
    p_yml.add_argument("--path", help="Фильтр пути внутри Resources/Prototypes/ (напр. _Pulsar)")
    p_yml.add_argument("--fields", help="Список YAML-полей через запятую (по умолчанию name,description,desc,title,text,...)")
    p_yml.add_argument("--include-components", action="store_true", help="Также проверять поля внутри components у entity")
    p_yml.add_argument("--allow-single-word", action="store_true", help="Включать однословные строки (выше риск ложных срабатываний)")
    p_yml.add_argument("--diff", action="store_true", help="Показать цветной unified diff изменений YAML")
    p_yml.add_argument("--limit", type=int, default=50, help="Сколько кандидатов показать в таблице (по умолчанию 50)")
    p_yml.add_argument("--apply", action="store_true", help="Применить: записать ключи в en-US .ftl и заменить строки в .yml")
    p_yml.set_defaults(func=cmd_extract_yaml)

    # translate
    p_tr = sub.add_parser("translate", help="Перевести непереведённые строки с помощью ИИ (с записью Run #ID)")
    p_tr.add_argument("--path", help="Фильтр пути (напр. generic.ftl или prototypes/entities/clothing/)")
    p_tr.add_argument("--kind", choices=["ftl", "entity", "yaml_extracted", "guidebook", "map"], help="Тип записей")
    p_tr.add_argument("--limit", type=int, help="Максимум записей за один запуск (по порядку)")
    p_tr.add_argument("--sample", type=int, help="Пробный перевод: выбрать ~N случайных строк равномерно из разных файлов (сохраняя пары name+.desc)")
    p_tr.add_argument("--sample-files", type=int, help="Пробный перевод: выбрать K случайных файлов и перевести их целиком")
    p_tr.add_argument("--seed", type=int, help="Зерно ГСЧ для воспроизводимой выборки --sample / --sample-files")
    p_tr.add_argument("--batch-size", type=int, help="Размер батча (переопределяет config.json)")
    p_tr.add_argument("--workers", "-w", type=int, default=1, help="Число параллельных запросов к ИИ (для OpenRouter: 3-6; для локальной: 1)")
    p_tr.add_argument("--two-pass", action="store_true", help="Двухпроходный перевод: перевод + редакторская вычитка идиом/шуток")
    p_tr.add_argument("--search", help="Фильтр подстроки по ключу/оригиналу/переводу (удобно с --retranslate)")
    p_tr.add_argument("--include-outdated", action="store_true", help="Также переперевести устаревшие (outdated) записи")
    p_tr.add_argument("--include-needs-review", action="store_true", help="Также переперевести needs_review")
    p_tr.add_argument("--retranslate", action="store_true", help="Переперевести уже переведённые записи (требует --path / --search / --limit)")
    p_tr.add_argument("--continue-on-error", action="store_true", help="Не останавливаться при ошибке отдельного батча")
    p_tr.add_argument("--dry-run", action="store_true", help="Показать план батчей и выбранные файлы без отправки запросов к ИИ")
    p_tr.set_defaults(func=cmd_translate)

    # auto
    p_auto = sub.add_parser(
        "auto",
        help="Полный автоматический прогон: sync -> translate -> отчёт (и опционально apply)",
    )
    p_auto.add_argument("--path", help="Ограничить прогон путём (если не указан — вся игра)")
    p_auto.add_argument("--with-entities", action="store_true", help="Также синхронизировать все entity из YAML")
    p_auto.add_argument("--entity-path", help="Фильтр пути YAML для --with-entities")
    p_auto.add_argument("--with-guidebooks", action="store_true", help="Также синхронизировать руководства Resources/ServerInfo/")
    p_auto.add_argument("--guidebook-path", help="Фильтр пути для --with-guidebooks")
    p_auto.add_argument("--with-maps", action="store_true", help="Также синхронизировать имена/описания карт Resources/Maps/")
    p_auto.add_argument("--map-path", help="Фильтр пути для --with-maps")
    p_auto.add_argument("--kind", choices=["ftl", "entity", "yaml_extracted", "guidebook", "map"], help="Тип записей")
    p_auto.add_argument("--limit", type=int, help="Максимум записей за этот прогон (по порядку)")
    p_auto.add_argument("--sample", type=int, help="Пробный прогон: перевести ~N случайных строк из разных файлов")
    p_auto.add_argument("--sample-files", type=int, help="Пробный прогон: перевести K случайных файлов целиком")
    p_auto.add_argument("--seed", type=int, help="Зерно ГСЧ для --sample / --sample-files")
    p_auto.add_argument("--batch-size", type=int, help="Размер батча")
    p_auto.add_argument("--workers", "-w", type=int, default=1, help="Число параллельных потоков к ИИ")
    p_auto.add_argument("--two-pass", action="store_true", help="Двухпроходный режим с редакторской полировкой")
    p_auto.add_argument("--include-needs-review", action="store_true", help="Также переперевести needs_review")
    p_auto.add_argument("--apply-drafts", action="store_true", help="Сразу записать черновики ИИ в Resources/Locale/<lang>/")
    p_auto.add_argument("--include-ref-files", action="store_true", help="Создавать также чистые файлы-ссылки { ent-Parent }")
    p_auto.add_argument("--dry-run", action="store_true", help="Показать план без запросов к ИИ")
    p_auto.set_defaults(func=cmd_auto)

    # tui
    p_tui = sub.add_parser("tui", help="Полноэкранный TUI-редактор с пагинацией (Textual)")
    p_tui.add_argument("--status", default="pending", help="pending | all | список статусов через запятую")
    p_tui.add_argument("--path", help="Фильтр по пути .ftl")
    p_tui.add_argument("--kind", choices=["ftl", "entity", "yaml_extracted", "guidebook", "map"], help="Тип записей")
    p_tui.add_argument("--run", help="Фильтр по прогону ИИ (ID или 'latest')")
    p_tui.add_argument("--warnings-only", action="store_true", help="Показать только записи с предупреждениями Fluent")
    p_tui.add_argument("--notes-only", action="store_true", help="Показать только записи с заметками ИИ об идиомах/шутках")
    p_tui.add_argument("--search", help="Начальный поисковый запрос")
    p_tui.add_argument("--sample", type=int, help="Случайная равномерная выборка N строк по разным файлам для выборочной проверки")
    p_tui.add_argument("--seed", type=int, help="Зерно ГСЧ для воспроизводимой выборки --sample")
    p_tui.add_argument("--limit", type=int, help="Максимум записей")
    p_tui.set_defaults(func=cmd_tui)

    # review (plain interactive CLI)
    p_rev = sub.add_parser("review", help="Пошаговая интерактивная проверка переводов в терминале (без TUI)")
    p_rev.add_argument("--status", default="pending", help="pending | all | список статусов через запятую")
    p_rev.add_argument("--path", help="Фильтр по пути .ftl")
    p_rev.add_argument("--kind", choices=["ftl", "entity", "yaml_extracted", "guidebook", "map"], help="Тип записей")
    p_rev.add_argument("--run", help="Фильтр по прогону ИИ (ID или 'latest')")
    p_rev.add_argument("--warnings-only", action="store_true", help="Показать только записи с предупреждениями Fluent")
    p_rev.add_argument("--notes-only", action="store_true", help="Показать только записи с заметками ИИ")
    p_rev.add_argument("--search", help="Поиск по ключу/оригиналу/переводу/заметкам")
    p_rev.add_argument("--sample", type=int, help="Случайная равномерная выборка N строк по разным файлам")
    p_rev.add_argument("--seed", type=int, help="Зерно ГСЧ для --sample")
    p_rev.add_argument("--limit", type=int, help="Максимум записей")
    p_rev.add_argument("--editor", help="Команда внешнего редактора для клавиши [E] (напр. code --wait / notepad)")
    p_rev.set_defaults(func=cmd_review)

    # approve (bulk)
    p_appr = sub.add_parser(
        "approve",
        help="Массово принять чистые черновики ИИ (по умолчанию только ai_draft без предупреждений Fluent)",
    )
    p_appr.add_argument("--path", help="Фильтр файла или папки .ftl")
    p_appr.add_argument("--run", help="Принять только из конкретного прогона ИИ (ID или 'latest')")
    p_appr.add_argument("--include-needs-review", action="store_true", help="Также принять строки со статусом needs_review")
    p_appr.add_argument("--include-outdated", action="store_true", help="Также принять outdated")
    p_appr.add_argument("--allow-warnings", action="store_true", help="Разрешить принятие строк с предупреждениями Fluent")
    p_appr.add_argument("--dry-run", action="store_true", help="Только посчитать, сколько строк будет принято")
    p_appr.set_defaults(func=cmd_approve)

    # files
    p_files = sub.add_parser("files", help="Пофайловый прогресс: что переведено, что частично, что не тронуто")
    p_files.add_argument(
        "--filter",
        default="all",
        choices=["all", "untranslated", "partial", "done", "has-drafts", "needs-review", "warnings"],
        help="Фильтр состояния файлов",
    )
    p_files.add_argument("--path", help="Фильтр префикса пути")
    p_files.add_argument("--run", help="Показать только файлы, затронутые прогоном (ID или 'latest')")
    p_files.add_argument("--limit", type=int, default=50, help="Сколько файлов показать в таблице")
    p_files.set_defaults(func=cmd_files)

    # runs
    p_runs = sub.add_parser("runs", help="История всех прогонов ИИ (модель, объём, токены, стоимость, предупреждения, ошибки)")
    p_runs.add_argument("--limit", type=int, default=20, help="Сколько последних прогонов показать")
    p_runs.set_defaults(func=cmd_runs)

    # report
    p_rep = sub.add_parser("report", help="Отчёт о том, что перевёл ИИ (файлы, идиомы/шутки, предупреждения Fluent, расход)")
    p_rep.add_argument("--run", help="Отчёт по конкретному прогону (ID или 'latest'; если не указан — по всему проекту)")
    p_rep.add_argument("--path", help="Фильтр пути")
    p_rep.add_argument("--limit", type=int, default=100, help="Максимум примеров в секциях идиом и предупреждений")
    p_rep.add_argument("-o", "--output", help="Сохранить отчёт в Markdown-файл (иначе вывод в консоль)")
    p_rep.set_defaults(func=cmd_report)

    # export-review
    p_exp = sub.add_parser("export-review", help="Экспортировать переводы в .tsv/.csv/.json для внешней правки")
    p_exp.add_argument("-o", "--output", required=True, help="Путь к выходному файлу (.tsv, .csv или .json)")
    p_exp.add_argument("--status", default="pending", help="pending | all | список статусов через запятую")
    p_exp.add_argument("--path", help="Фильтр по пути .ftl")
    p_exp.add_argument("--kind", choices=["ftl", "entity", "yaml_extracted", "guidebook", "map"], help="Тип записей")
    p_exp.add_argument("--run", help="Фильтр по прогону ИИ (ID или 'latest')")
    p_exp.add_argument("--warnings-only", action="store_true", help="Только с предупреждениями Fluent")
    p_exp.add_argument("--notes-only", action="store_true", help="Только с заметками ИИ")
    p_exp.add_argument("--search", help="Поиск по подстроке")
    p_exp.add_argument("--sample", type=int, help="Случайная равномерная выборка N строк по разным файлам")
    p_exp.add_argument("--seed", type=int, help="Зерно ГСЧ для --sample")
    p_exp.add_argument("--limit", type=int, help="Максимум записей")
    p_exp.set_defaults(func=cmd_export_review)

    # import-review
    p_imp = sub.add_parser("import-review", help="Импортировать отредактированный .tsv/.csv/.json обратно в базу")
    p_imp.add_argument("-i", "--input", required=True, help="Путь к файлу (.tsv, .csv или .json)")
    p_imp.add_argument("--no-auto-approve", action="store_true", help="Не менять статус на approved автоматически при правке")
    p_imp.set_defaults(func=cmd_import_review)

    # apply
    p_app = sub.add_parser("apply", help="Записать переводы из базы в Resources/Locale/<lang>/")
    p_app.add_argument("--path", help="Ограничить запись указанным префиксом пути")
    p_app.add_argument("--include-ai-drafts", action="store_true", help="Записывать также непроверенные черновики ИИ (для тестов в игре)")
    p_app.add_argument("--include-ref-files", action="store_true", help="Создавать файлы, состоящие только из ссылок { ent-Parent }")
    p_app.add_argument("--dry-run", action="store_true", help="Не записывать файлы, только показать статистику")
    p_app.add_argument("--diff", action="store_true", help="Показать цветной unified diff изменяемых .ftl файлов")
    p_app.set_defaults(func=cmd_apply)

    # polish (Russian grammar, case-agreement & terminology audit/fix)
    p_pol = sub.add_parser(
        "polish",
        help="Аудит и точечная полировка русской грамматики, падежей, рода и терминологии (по умолчанию только отчёт)",
    )
    p_pol.add_argument(
        "--category",
        default="all",
        help=f"all или список через запятую: {', '.join(GRAMMAR_CATEGORIES)}",
    )
    p_pol.add_argument("--path", help="Ограничить аудит/полировку путём .ftl")
    p_pol.add_argument("--show", type=int, default=25, help="Сколько примеров показать в таблице аудита")
    p_pol.add_argument("--limit", type=int, help="Максимум записей для исправления за один запуск")
    p_pol.add_argument("--fix", action="store_true", help="Исправить найденные проблемы с помощью ИИ (2-pass редактор)")
    p_pol.add_argument("--no-two-pass", action="store_true", help="Отключить второй редакторский проход при --fix (дешевле)")
    p_pol.add_argument("--batch-size", type=int, help="Размер батча при --fix")
    p_pol.add_argument("--workers", "-w", type=int, default=1, help="Число параллельных запросов к ИИ при --fix")
    p_pol.add_argument("--continue-on-error", action="store_true", help="Не останавливаться при ошибке батча")
    p_pol.add_argument("--dry-run", action="store_true", help="Показать план батчей при --fix без запросов к ИИ")
    p_pol.set_defaults(func=cmd_polish)

    # validate
    p_val = sub.add_parser("validate", help="Проверить синтаксис Fluent, переменные и BBCode у всех переводов")
    p_val.add_argument("--path", help="Фильтр по пути")
    p_val.add_argument("--limit", type=int, default=50, help="Максимум строк в отчёте")
    p_val.set_defaults(func=cmd_validate)

    # status
    p_st = sub.add_parser("status", help="Показать прогресс перевода по статусам, файлам и разделам")
    p_st.add_argument("--path", help="Фильтр по пути")
    p_st.add_argument("--top", type=int, default=20, help="Сколько разделов показать")
    p_st.set_defaults(func=cmd_status)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        return int(args.func(args))
    except KeyboardInterrupt:
        print()
        ui.warn("Прервано пользователем.")
        return 130
    except Exception as exc:
        ui.error(str(exc))
        return 1


if __name__ == "__main__":
    sys.exit(main())
