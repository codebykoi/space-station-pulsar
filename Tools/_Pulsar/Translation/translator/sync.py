"""Sync project .ftl/.yml/ServerInfo/Maps sources <-> SQLite DB, and safely apply translations to Resources/Locale/<lang>/."""

from __future__ import annotations

import difflib
import re
from dataclasses import dataclass
from pathlib import Path

from .config import AppConfig
from .ftl import (
    FtlDocument,
    FtlNode,
    format_ftl_entry,
    is_pure_fluent_reference,
    parse_ftl_file,
    serialize_ftl,
    validate_ftl_translation,
)
from .guidebook import (
    iter_server_info_files,
    parse_guidebook_file,
    validate_guidebook_translation,
)
from .maps import extract_map_strings
from .storage import TranslationDB, TranslationEntry
from .yaml_extract import extract_entity_entries


_VALID_FTL_KEY_RE = re.compile(r"^-?[A-Za-z][A-Za-z0-9_-]*$")


@dataclass
class SyncReport:
    ftl_files_scanned: int = 0
    entities_scanned: int = 0
    guidebooks_scanned: int = 0
    maps_scanned: int = 0
    inserted: int = 0
    updated: int = 0
    outdated: int = 0
    existing_target_imported: int = 0


def sync_ftl_sources(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    path_filter: str | None = None,
) -> SyncReport:
    """Scan content & RobustToolbox `<source_lang>/**/*.ftl` into DB and import existing target translations."""
    report = SyncReport()
    tgt_root = cfg.target_locale_dir
    norm_filter = path_filter.replace("\\", "/").lstrip("/").lower() if path_filter else None

    source_roots: list[tuple[Path, str]] = [(cfg.source_locale_dir, "")]
    if cfg.engine_source_locale_dir.is_dir():
        prefix = f"{cfg.engine_locale_prefix}/" if cfg.engine_locale_prefix else ""
        source_roots.append((cfg.engine_source_locale_dir, prefix))

    for src_root, rel_prefix in source_roots:
        if not src_root.is_dir():
            continue
        for ftl_path in sorted(src_root.rglob("*.ftl")):
            rel = rel_prefix + ftl_path.relative_to(src_root).as_posix()
            if norm_filter and not rel.lower().startswith(norm_filter):
                continue
            report.ftl_files_scanned += 1
            doc = parse_ftl_file(ftl_path)
            for node in doc.entries():
                ctx = {"comments": node.leading_comments} if node.leading_comments else {}
                if node.value is not None:
                    act = db.upsert_source(
                        rel_path=rel,
                        key=node.key,
                        attr="",
                        entry_kind="ftl",
                        is_term=node.is_term,
                        source_text=node.value,
                        context=ctx,
                        is_reference_only=is_pure_fluent_reference(node.value),
                    )
                    _count_action(report, act)
                for attr_name, attr_val in node.attributes.items():
                    act = db.upsert_source(
                        rel_path=rel,
                        key=node.key,
                        attr=attr_name,
                        entry_kind="ftl",
                        is_term=node.is_term,
                        source_text=attr_val,
                        context=ctx,
                        is_reference_only=is_pure_fluent_reference(attr_val),
                    )
                    _count_action(report, act)

    # Import any already-translated files in target locale
    if tgt_root.is_dir():
        for tgt_path in sorted(tgt_root.rglob("*.ftl")):
            rel = tgt_path.relative_to(tgt_root).as_posix()
            if norm_filter and not rel.lower().startswith(norm_filter):
                continue
            doc = parse_ftl_file(tgt_path)
            for node in doc.entries():
                if node.value is not None:
                    imported = _import_target_pair(db, rel, node.key, "", node.value, cfg.target_lang)
                    if imported:
                        report.existing_target_imported += 1
                for attr_name, attr_val in node.attributes.items():
                    imported = _import_target_pair(db, rel, node.key, attr_name, attr_val, cfg.target_lang)
                    if imported:
                        report.existing_target_imported += 1

    db.commit()
    return report


def sync_entity_sources(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    path_filter: str | None = None,
) -> SyncReport:
    """Extract `type: entity` prototypes from `Resources/Prototypes/` into DB as `ent-*` entries."""
    report = SyncReport()

    # Clean up any legacy invalid-key entity rows (e.g. `ent-!type:CreateVariants`, `ent-*Alias`)
    bad_ids = [
        r["id"]
        for r in db.conn.execute("SELECT id, key FROM entries WHERE entry_kind = 'entity'").fetchall()
        if not _VALID_FTL_KEY_RE.match(r["key"])
    ]
    if bad_ids:
        db.conn.executemany("DELETE FROM entries WHERE id = ?", [(bid,) for bid in bad_ids])

    extracted = extract_entity_entries(cfg.prototypes_root, path_filter=path_filter)
    report.entities_scanned = len(extracted)

    for item in extracted:
        act = db.upsert_source(
            rel_path=item.rel_ftl_path,
            key=item.key,
            attr=item.attr,
            entry_kind="entity",
            is_term=False,
            source_text=item.source_text,
            context=item.context,
            is_reference_only=item.is_reference_only,
        )
        _count_action(report, act)

    # Also import any existing `prototypes/**/*.ftl` in target locale
    tgt_proto_root = cfg.target_locale_dir / "prototypes"
    if tgt_proto_root.is_dir():
        for tgt_path in sorted(tgt_proto_root.rglob("*.ftl")):
            rel = tgt_path.relative_to(cfg.target_locale_dir).as_posix()
            doc = parse_ftl_file(tgt_path)
            for node in doc.entries():
                if node.value is not None:
                    if _import_target_pair(db, rel, node.key, "", node.value, cfg.target_lang):
                        report.existing_target_imported += 1
                for attr_name, attr_val in node.attributes.items():
                    if _import_target_pair(db, rel, node.key, attr_name, attr_val, cfg.target_lang):
                        report.existing_target_imported += 1

    db.commit()
    return report


def sync_guidebook_sources(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    path_filter: str | None = None,
) -> SyncReport:
    """Scan `Resources/ServerInfo/**/*.xml` + whitelisted `.txt` files into DB as `entry_kind='guidebook'`."""
    report = SyncReport()
    src_root = cfg.server_info_root
    if not src_root.is_dir():
        return report

    prefix = f"{cfg.server_info_locale_prefix}/" if cfg.server_info_locale_prefix else ""
    norm_filter = path_filter.replace("\\", "/").lstrip("/").lower() if path_filter else None

    for src_path in iter_server_info_files(src_root):
        sub_rel = src_path.relative_to(src_root).as_posix()
        rel = prefix + sub_rel
        if norm_filter and not (
            rel.lower().startswith(norm_filter) or sub_rel.lower().startswith(norm_filter)
        ):
            continue

        report.guidebooks_scanned += 1
        parsed = parse_guidebook_file(src_path)
        for seg in parsed.segments:
            act = db.upsert_source(
                rel_path=rel,
                key=seg.key,
                attr=seg.attr,
                entry_kind="guidebook",
                is_term=False,
                source_text=seg.source_text,
                context=seg.context,
                is_reference_only=False,
            )
            _count_action(report, act)

        # Import existing localized ServerInfo file on disk if structure matches
        tgt_path = cfg.target_locale_dir / rel
        if tgt_path.is_file():
            tgt_parsed = parse_guidebook_file(tgt_path)
            tgt_map = {(s.key, s.attr): s.source_text for s in tgt_parsed.segments}
            for seg in parsed.segments:
                tval = tgt_map.get((seg.key, seg.attr))
                if not tval or tval.strip() == seg.source_text.strip():
                    continue
                warns = validate_guidebook_translation(
                    seg.source_text,
                    tval,
                    is_attr=bool(seg.attr),
                )
                if db.import_existing_target(
                    rel_path=rel,
                    key=seg.key,
                    attr=seg.attr,
                    target_text=tval,
                    warnings=warns,
                ):
                    report.existing_target_imported += 1

    db.commit()
    return report


def sync_map_sources(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    path_filter: str | None = None,
) -> SyncReport:
    """Extract unique overridden `MetaData.name` / `MetaData.desc` from `Resources/Maps/**/*.yml` into DB."""
    report = SyncReport()
    items, maps_scanned = extract_map_strings(cfg.maps_root, path_filter=path_filter)
    report.maps_scanned = maps_scanned
    report.entities_scanned = len(items)

    for item in items:
        act = db.upsert_source(
            rel_path=item.rel_ftl_path,
            key=item.key,
            attr="",
            entry_kind="map",
            is_term=False,
            source_text=item.source_text,
            context={"field": item.field_kind, "maps": item.maps},
            is_reference_only=False,
        )
        _count_action(report, act)

    # Import any existing `_pulsar/map-*.ftl` translations from disk
    for rel in ("_pulsar/map-names.ftl", "_pulsar/map-descs.ftl"):
        tgt_path = cfg.target_locale_dir / rel
        if not tgt_path.is_file():
            continue
        doc = parse_ftl_file(tgt_path)
        for node in doc.entries():
            if node.value is not None:
                if _import_target_pair(db, rel, node.key, "", node.value, cfg.target_lang):
                    report.existing_target_imported += 1

    db.commit()
    return report


def _import_target_pair(
    db: TranslationDB,
    rel_path: str,
    key: str,
    attr: str,
    target_val: str,
    target_lang: str,
) -> bool:
    rows = db.conn.execute(
        "SELECT source_text FROM entries WHERE rel_path = ? AND key = ? AND attr = ?",
        (rel_path, key, attr),
    ).fetchone()
    if rows is None:
        return False
    warns = validate_ftl_translation(rows["source_text"], target_val, target_lang)
    return db.import_existing_target(
        rel_path=rel_path,
        key=key,
        attr=attr,
        target_text=target_val,
        warnings=warns,
    )


def _count_action(report: SyncReport, action: str) -> None:
    if action == "inserted":
        report.inserted += 1
    elif action == "updated":
        report.updated += 1
    elif action == "outdated":
        report.outdated += 1


def _pick_output_text(entry: TranslationEntry, include_ai_drafts: bool) -> str | None:
    if entry.is_reference_only:
        return entry.source_text
    if entry.status == "approved" and entry.human_translation:
        return entry.human_translation
    if entry.status == "skipped":
        return None
    if include_ai_drafts and entry.status in ("ai_draft", "needs_review", "outdated"):
        return entry.human_translation or entry.ai_translation or None
    return None


def render_target_guidebook(
    cfg: AppConfig,
    rel_path: str,
    entries: list[TranslationEntry],
    *,
    include_ai_drafts: bool = False,
) -> str:
    """Reconstruct a localized `.xml` / `.txt` ServerInfo file losslessly from translated DB segments."""
    src_file = cfg.resolve_source_server_info(rel_path)
    if not src_file.is_file():
        return ""

    translations: dict[tuple[str, str], str] = {}
    for e in entries:
        out = _pick_output_text(e, include_ai_drafts)
        if out is not None:
            translations[(e.key, e.attr)] = out

    if not translations:
        return ""

    parsed = parse_guidebook_file(src_file)
    return parsed.render(translations)


def render_target_ftl(
    cfg: AppConfig,
    rel_path: str,
    entries: list[TranslationEntry],
    *,
    include_ai_drafts: bool = False,
) -> str:
    """Render the target `.ftl` file content from DB entries.

    - If a corresponding source `.ftl` exists in `Resources/Locale/<source_lang>/`
      (or `RobustToolbox/Resources/Locale/<source_lang>/` for `robust-toolbox/*`),
      preserves its comments, blank lines, and ordering, omitting untranslated keys so
      SS14 falls back cleanly to the source locale.
    - Otherwise (e.g. extracted `ent-*` entity files or `_pulsar/map-*.ftl`), emits grouped
      Fluent entries cleanly, preserving any extra manual attributes already present on disk.
    """
    by_key: dict[str, dict[str, TranslationEntry]] = {}
    key_order: list[str] = []
    for e in entries:
        if not _VALID_FTL_KEY_RE.match(e.key):
            continue
        if e.key not in by_key:
            by_key[e.key] = {}
            key_order.append(e.key)
        by_key[e.key][e.attr] = e

    src_file = cfg.resolve_source_ftl(rel_path)
    tgt_file = cfg.target_locale_dir / rel_path

    existing_tgt_map: dict[str, FtlNode] = {}
    if tgt_file.is_file():
        existing_tgt_map = parse_ftl_file(tgt_file).entry_map()

    if src_file.is_file():
        src_doc = parse_ftl_file(src_file)
        out_nodes: list[FtlNode] = []
        pending_header: list[FtlNode] = []
        has_any_entry = False

        for node in src_doc.nodes:
            if node.kind in ("comment", "blank"):
                pending_header.append(node)
                continue

            attrs_map = by_key.get(node.key, {})
            val_entry = attrs_map.get("")
            new_val = _pick_output_text(val_entry, include_ai_drafts) if val_entry else None

            new_attrs: dict[str, str] = {}
            for aname in node.attributes.keys():
                ae = attrs_map.get(aname)
                av = _pick_output_text(ae, include_ai_drafts) if ae else None
                if av is not None:
                    new_attrs[aname] = av

            # Preserve any target-only grammar attributes (e.g. `.gender`) already on disk
            if node.key in existing_tgt_map:
                for ex_attr, ex_val in existing_tgt_map[node.key].attributes.items():
                    if ex_attr not in node.attributes and ex_attr not in new_attrs:
                        new_attrs[ex_attr] = ex_val

            if new_val is None and not new_attrs:
                pending_header.clear()
                continue

            out_nodes.extend(pending_header)
            pending_header.clear()
            out_nodes.append(
                FtlNode(
                    kind="entry",
                    key=node.key,
                    is_term=node.is_term,
                    value=new_val,
                    attributes=new_attrs,
                )
            )
            has_any_entry = True

        return serialize_ftl(FtlDocument(nodes=out_nodes)) if has_any_entry else ""

    # Entity / Map / generated FTL rendering
    blocks: list[str] = []
    is_map_file = bool(entries) and all(e.entry_kind == "map" for e in entries)
    for key in key_order:
        attrs_map = by_key[key]
        val_entry = attrs_map.get("")
        val_text = _pick_output_text(val_entry, include_ai_drafts) if val_entry else None

        attr_order = ["desc", "suffix", *[a for a in attrs_map.keys() if a not in ("", "desc", "suffix")]]
        out_attrs: dict[str, str] = {}
        for aname in attr_order:
            ae = attrs_map.get(aname)
            if ae is None:
                continue
            av = _pick_output_text(ae, include_ai_drafts)
            if av is not None:
                out_attrs[aname] = av

        # Preserve manual target-only attributes (e.g. `.gender = male` for Russian grammar)
        if key in existing_tgt_map:
            for ex_attr, ex_val in existing_tgt_map[key].attributes.items():
                if ex_attr not in out_attrs and ex_attr not in attrs_map:
                    out_attrs[ex_attr] = ex_val

        # RobustToolbox `LocalizationManager.Entity.cs` always queries `.desc` when an `ent-*`
        # entry has any attribute (e.g. `.suffix`) and logs `[ERRO] loc: No value: ent-Foo.desc`
        # if `.desc` is missing. Emit `.desc = { "" }` when the entity has no description at all.
        if out_attrs and "desc" not in out_attrs and "desc" not in attrs_map and key.startswith("ent-"):
            out_attrs = {"desc": '{ "" }', **out_attrs}

        if val_text is None and not out_attrs:
            continue

        entry_block = format_ftl_entry(key, val_text, out_attrs)
        if is_map_file and val_entry is not None:
            one_line_en = " ".join(val_entry.source_text.splitlines())
            entry_block = f"# EN: {one_line_en}\n{entry_block}"
        blocks.append(entry_block)

    if not blocks:
        return ""
    if is_map_file:
        header = (
            "### Auto-generated map MetaData localization dictionary (FNV-1a 64-bit keys).\n"
            "### Loaded at runtime by MapLocalizationSystem — upstream map .yml files stay untouched.\n\n"
        )
        return header + "\n".join(blocks) + "\n"
    return "\n".join(blocks) + "\n"


@dataclass
class ApplyResult:
    files_changed: int = 0
    files_created: int = 0
    files_unchanged: int = 0
    diffs: list[str] = None  # type: ignore[assignment]

    def __post_init__(self) -> None:
        if self.diffs is None:
            self.diffs = []


def apply_translations_to_disk(
    cfg: AppConfig,
    db: TranslationDB,
    *,
    path_filter: str | None = None,
    include_ai_drafts: bool = False,
    dry_run: bool = False,
    collect_diff: bool = False,
    skip_pure_ref_only_files: bool = True,
) -> ApplyResult:
    """Write translated `.ftl` and `server-info/*` files into `Resources/Locale/<target_lang>/`."""
    res = ApplyResult()
    rel_paths = db.list_rel_paths(path_prefix=path_filter)

    for rel in rel_paths:
        entries = db.get_file_entries(rel)
        is_guidebook = cfg.is_server_info_rel_path(rel) or (
            bool(entries) and all(e.entry_kind == "guidebook" for e in entries)
        )

        if is_guidebook:
            rendered = render_target_guidebook(cfg, rel, entries, include_ai_drafts=include_ai_drafts)
        else:
            if skip_pure_ref_only_files:
                has_real_translation = any(
                    (not e.is_reference_only) and (_pick_output_text(e, include_ai_drafts) is not None)
                    for e in entries
                )
                has_only_refs = all(e.is_reference_only for e in entries)
                if not has_real_translation and not has_only_refs:
                    continue
                if has_only_refs and not (cfg.target_locale_dir / rel).is_file():
                    continue
            rendered = render_target_ftl(cfg, rel, entries, include_ai_drafts=include_ai_drafts)

        if not rendered:
            continue

        tgt_path = cfg.target_locale_dir / rel
        existed = tgt_path.is_file()
        old_text = tgt_path.read_text(encoding="utf-8-sig") if existed else ""

        if old_text == rendered:
            res.files_unchanged += 1
            continue

        if existed:
            res.files_changed += 1
        else:
            res.files_created += 1

        if collect_diff:
            diff = "".join(
                difflib.unified_diff(
                    old_text.splitlines(keepends=True),
                    rendered.splitlines(keepends=True),
                    fromfile=f"a/{cfg.target_lang}/{rel}",
                    tofile=f"b/{cfg.target_lang}/{rel}",
                )
            )
            res.diffs.append(diff)

        if not dry_run:
            tgt_path.parent.mkdir(parents=True, exist_ok=True)
            tgt_path.write_text(rendered, encoding="utf-8", newline="\n")

    return res
