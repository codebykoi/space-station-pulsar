//! Sync project .ftl/.yml/ServerInfo/Maps sources <-> SQLite DB, and safely apply translations to Resources/Locale/<lang>/.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use rayon::prelude::*;
use regex::Regex;
use rusqlite::types::Value as SqlValue;
use rusqlite::params_from_iter;
use serde_json::{json, Value};
use similar::TextDiff;
use walkdir::WalkDir;

use crate::config::AppConfig;
use crate::ftl::{
    format_ftl_entry, is_pure_fluent_reference, parse_ftl, parse_ftl_file, serialize_ftl,
    validate_ftl_translation, FtlDocument, FtlNode, FtlNodeKind,
};
use crate::guidebook::{
    iter_server_info_files, parse_guidebook_file, validate_guidebook_translation,
};
use crate::maps::extract_map_strings;
use crate::storage::{TranslationDB, TranslationEntry};
use crate::yaml_extract::extract_entity_entries;

static VALID_FTL_KEY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?[A-Za-z][A-Za-z0-9_-]*$").unwrap());

#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub ftl_files_scanned: usize,
    pub entities_scanned: usize,
    pub guidebooks_scanned: usize,
    pub maps_scanned: usize,
    pub inserted: usize,
    pub updated: usize,
    pub outdated: usize,
    pub existing_target_imported: usize,
}

fn count_action(report: &mut SyncReport, action: &str) {
    match action {
        "inserted" => report.inserted += 1,
        "updated" => report.updated += 1,
        "outdated" => report.outdated += 1,
        _ => {}
    }
}

fn collect_sorted_ftl_files(root: &Path) -> Vec<PathBuf> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("ftl"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
}

fn rel_posix(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn import_target_pair(
    db: &TranslationDB,
    rel_path: &str,
    key: &str,
    attr: &str,
    target_val: &str,
    target_lang: &str,
) -> Result<bool> {
    let source_text: Option<String> = db
        .conn
        .query_row(
            "SELECT source_text FROM entries WHERE rel_path = ?1 AND key = ?2 AND attr = ?3",
            rusqlite::params![rel_path, key, attr],
            |r| r.get(0),
        )
        .ok();
    let Some(source_text) = source_text else {
        return Ok(false);
    };
    let warns = validate_ftl_translation(&source_text, target_val, target_lang);
    db.import_existing_target(rel_path, key, attr, target_val, &warns)
}

/// Scan content & RobustToolbox `<source_lang>/**/*.ftl` into DB and import existing target translations.
pub fn sync_ftl_sources(
    cfg: &AppConfig,
    db: &TranslationDB,
    path_filter: Option<&str>,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    let tgt_root = cfg.target_locale_dir();
    let norm_filter = path_filter.map(|f| f.replace('\\', "/").trim_start_matches('/').to_lowercase());

    let mut source_roots: Vec<(PathBuf, String)> = vec![(cfg.source_locale_dir(), String::new())];
    let eng_src = cfg.engine_source_locale_dir();
    if eng_src.is_dir() {
        let prefix = if cfg.engine_locale_prefix.is_empty() {
            String::new()
        } else {
            format!("{}/", cfg.engine_locale_prefix)
        };
        source_roots.push((eng_src, prefix));
    }

    db.begin_transaction()?;
    let res: Result<()> = (|| {
        for (src_root, rel_prefix) in &source_roots {
            if !src_root.is_dir() {
                continue;
            }
            for ftl_path in collect_sorted_ftl_files(src_root) {
                let rel = format!("{}{}", rel_prefix, rel_posix(&ftl_path, src_root));
                if let Some(ref nf) = norm_filter {
                    if !rel.to_lowercase().starts_with(nf) {
                        continue;
                    }
                }
                report.ftl_files_scanned += 1;
                let doc = parse_ftl_file(&ftl_path)?;
                for node in doc.entries() {
                    let ctx = if node.leading_comments.is_empty() {
                        json!({})
                    } else {
                        json!({ "comments": node.leading_comments })
                    };
                    if let Some(ref val) = node.value {
                        let act = db.upsert_source(
                            &rel,
                            &node.key,
                            "",
                            "ftl",
                            node.is_term,
                            val,
                            &ctx,
                            is_pure_fluent_reference(val),
                        )?;
                        count_action(&mut report, act);
                    }
                    for (attr_name, attr_val) in &node.attributes {
                        let act = db.upsert_source(
                            &rel,
                            &node.key,
                            attr_name,
                            "ftl",
                            node.is_term,
                            attr_val,
                            &ctx,
                            is_pure_fluent_reference(attr_val),
                        )?;
                        count_action(&mut report, act);
                    }
                }
            }
        }

        // Import any already-translated files in target locale
        if tgt_root.is_dir() {
            for tgt_path in collect_sorted_ftl_files(&tgt_root) {
                let rel = rel_posix(&tgt_path, &tgt_root);
                if let Some(ref nf) = norm_filter {
                    if !rel.to_lowercase().starts_with(nf) {
                        continue;
                    }
                }
                let doc = parse_ftl_file(&tgt_path)?;
                for node in doc.entries() {
                    if let Some(ref val) = node.value {
                        if import_target_pair(db, &rel, &node.key, "", val, &cfg.target_lang)? {
                            report.existing_target_imported += 1;
                        }
                    }
                    for (attr_name, attr_val) in &node.attributes {
                        if import_target_pair(
                            db,
                            &rel,
                            &node.key,
                            attr_name,
                            attr_val,
                            &cfg.target_lang,
                        )? {
                            report.existing_target_imported += 1;
                        }
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(e) = res {
        db.rollback_transaction();
        return Err(e);
    }
    db.commit_transaction()?;
    Ok(report)
}

/// Extract `type: entity` prototypes from `Resources/Prototypes/` into DB as `ent-*` entries.
pub fn sync_entity_sources(
    cfg: &AppConfig,
    db: &TranslationDB,
    path_filter: Option<&str>,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();

    let extracted = extract_entity_entries(&cfg.prototypes_root(), path_filter);
    report.entities_scanned = extracted.len();

    db.begin_transaction()?;
    let res: Result<()> = (|| {
        // Clean up any legacy invalid-key entity rows (e.g. `ent-!type:CreateVariants`, `ent-*Alias`)
        let bad_ids: Vec<i64> = {
            let mut stmt = db
                .conn
                .prepare("SELECT id, key FROM entries WHERE entry_kind = 'entity'")?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows.into_iter()
                .filter(|(_, k)| !VALID_FTL_KEY_RE.is_match(k))
                .map(|(id, _)| id)
                .collect()
        };
        if !bad_ids.is_empty() {
            let mut del_stmt = db.conn.prepare("DELETE FROM entries WHERE id = ?1")?;
            for bid in bad_ids {
                del_stmt.execute([bid])?;
            }
        }

        for item in &extracted {
            let act = db.upsert_source(
                &item.rel_ftl_path,
                &item.key,
                &item.attr,
                "entity",
                false,
                &item.source_text,
                &item.context,
                item.is_reference_only,
            )?;
            count_action(&mut report, act);
        }

        // Also import any existing `prototypes/**/*.ftl` in target locale
        let tgt_locale = cfg.target_locale_dir();
        let tgt_proto_root = tgt_locale.join("prototypes");
        if tgt_proto_root.is_dir() {
            for tgt_path in collect_sorted_ftl_files(&tgt_proto_root) {
                let rel = rel_posix(&tgt_path, &tgt_locale);
                let doc = parse_ftl_file(&tgt_path)?;
                for node in doc.entries() {
                    if let Some(ref val) = node.value {
                        if import_target_pair(db, &rel, &node.key, "", val, &cfg.target_lang)? {
                            report.existing_target_imported += 1;
                        }
                    }
                    for (attr_name, attr_val) in &node.attributes {
                        if import_target_pair(
                            db,
                            &rel,
                            &node.key,
                            attr_name,
                            attr_val,
                            &cfg.target_lang,
                        )? {
                            report.existing_target_imported += 1;
                        }
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(e) = res {
        db.rollback_transaction();
        return Err(e);
    }
    db.commit_transaction()?;
    Ok(report)
}

/// Scan `Resources/ServerInfo/**/*.xml` + whitelisted `.txt` files into DB as `entry_kind='guidebook'`.
pub fn sync_guidebook_sources(
    cfg: &AppConfig,
    db: &TranslationDB,
    path_filter: Option<&str>,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    let src_root = cfg.server_info_root();
    if !src_root.is_dir() {
        return Ok(report);
    }

    let prefix = if cfg.server_info_locale_prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", cfg.server_info_locale_prefix)
    };
    let norm_filter = path_filter.map(|f| f.replace('\\', "/").trim_start_matches('/').to_lowercase());
    let tgt_locale = cfg.target_locale_dir();

    db.begin_transaction()?;
    let res: Result<()> = (|| {
        for src_path in iter_server_info_files(&src_root) {
            let sub_rel = rel_posix(&src_path, &src_root);
            let rel = format!("{prefix}{sub_rel}");
            if let Some(ref nf) = norm_filter {
                if !rel.to_lowercase().starts_with(nf) && !sub_rel.to_lowercase().starts_with(nf) {
                    continue;
                }
            }

            report.guidebooks_scanned += 1;
            let parsed = parse_guidebook_file(&src_path)?;
            for seg in &parsed.segments {
                let ctx: Value = serde_json::to_value(&seg.context)?;
                let act = db.upsert_source(
                    &rel,
                    &seg.key,
                    &seg.attr,
                    "guidebook",
                    false,
                    &seg.source_text,
                    &ctx,
                    false,
                )?;
                count_action(&mut report, act);
            }

            // Import existing localized ServerInfo file on disk if structure matches
            let tgt_path = tgt_locale.join(&rel);
            if tgt_path.is_file() {
                let tgt_parsed = parse_guidebook_file(&tgt_path)?;
                let tgt_map: HashMap<(String, String), String> = tgt_parsed
                    .segments
                    .into_iter()
                    .map(|s| ((s.key, s.attr), s.source_text))
                    .collect();
                for seg in &parsed.segments {
                    let Some(tval) = tgt_map.get(&(seg.key.clone(), seg.attr.clone())) else {
                        continue;
                    };
                    if tval.is_empty() || tval.trim() == seg.source_text.trim() {
                        continue;
                    }
                    let warns = validate_guidebook_translation(
                        &seg.source_text,
                        tval,
                        !seg.attr.is_empty(),
                    );
                    if db.import_existing_target(&rel, &seg.key, &seg.attr, tval, &warns)? {
                        report.existing_target_imported += 1;
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(e) = res {
        db.rollback_transaction();
        return Err(e);
    }
    db.commit_transaction()?;
    Ok(report)
}

/// Extract unique overridden `MetaData.name` / `MetaData.desc` from `Resources/Maps/**/*.yml` into DB.
pub fn sync_map_sources(
    cfg: &AppConfig,
    db: &TranslationDB,
    path_filter: Option<&str>,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    let (items, maps_scanned) = extract_map_strings(&cfg.maps_root(), path_filter);
    report.maps_scanned = maps_scanned;
    report.entities_scanned = items.len();

    db.begin_transaction()?;
    let res: Result<()> = (|| {
        for item in &items {
            let ctx = json!({
                "field": item.field_kind,
                "maps": item.maps,
            });
            let act = db.upsert_source(
                &item.rel_ftl_path,
                &item.key,
                "",
                "map",
                false,
                &item.source_text,
                &ctx,
                false,
            )?;
            count_action(&mut report, act);
        }

        // Import any existing `_pulsar/map-*.ftl` translations from disk
        let tgt_locale = cfg.target_locale_dir();
        for rel in ["_pulsar/map-names.ftl", "_pulsar/map-descs.ftl"] {
            let tgt_path = tgt_locale.join(rel);
            if !tgt_path.is_file() {
                continue;
            }
            let doc = parse_ftl_file(&tgt_path)?;
            for node in doc.entries() {
                if let Some(ref val) = node.value {
                    if import_target_pair(db, rel, &node.key, "", val, &cfg.target_lang)? {
                        report.existing_target_imported += 1;
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(e) = res {
        db.rollback_transaction();
        return Err(e);
    }
    db.commit_transaction()?;
    Ok(report)
}

/// Lightweight projection of `entries` used during bulk `apply` rendering (avoids parsing unused JSON columns).
struct RenderEntry {
    key: String,
    attr: String,
    entry_kind: String,
    source_text: String,
    is_reference_only: bool,
    ai_translation: String,
    human_translation: String,
    status: String,
}

impl RenderEntry {
    fn from_full(e: &TranslationEntry) -> Self {
        Self {
            key: e.key.clone(),
            attr: e.attr.clone(),
            entry_kind: e.entry_kind.clone(),
            source_text: e.source_text.clone(),
            is_reference_only: e.is_reference_only,
            ai_translation: e.ai_translation.clone(),
            human_translation: e.human_translation.clone(),
            status: e.status.clone(),
        }
    }

    fn pick_output_text(&self, include_ai_drafts: bool) -> Option<&str> {
        if self.is_reference_only {
            return Some(&self.source_text);
        }
        if self.status == "approved" && !self.human_translation.is_empty() {
            return Some(&self.human_translation);
        }
        if self.status == "skipped" {
            return None;
        }
        if include_ai_drafts
            && matches!(
                self.status.as_str(),
                "ai_draft" | "needs_review" | "outdated"
            )
        {
            if !self.human_translation.is_empty() {
                return Some(&self.human_translation);
            }
            if !self.ai_translation.is_empty() {
                return Some(&self.ai_translation);
            }
        }
        None
    }
}

fn load_render_entries_grouped(
    db: &TranslationDB,
    path_filter: Option<&str>,
) -> Result<Vec<(String, Vec<RenderEntry>)>> {
    let mut vals: Vec<SqlValue> = Vec::new();
    let where_sql = if let Some(pp) = path_filter {
        if !pp.is_empty() {
            let norm = pp.replace('\\', "/");
            let norm = norm.trim_start_matches('/');
            vals.push(SqlValue::Text(format!("{norm}%")));
            "WHERE rel_path LIKE ?1"
        } else {
            ""
        }
    } else {
        ""
    };

    let sql = format!(
        "SELECT rel_path, key, attr, entry_kind, source_text, is_reference_only, ai_translation, human_translation, status
         FROM entries {where_sql}
         ORDER BY rel_path, id"
    );
    let mut stmt = db.conn.prepare(&sql)?;
    let mut rows = stmt.query(params_from_iter(vals.iter()))?;

    let mut grouped: Vec<(String, Vec<RenderEntry>)> = Vec::new();
    while let Some(row) = rows.next()? {
        let rel_path: String = row.get(0)?;
        let item = RenderEntry {
            key: row.get(1)?,
            attr: row.get(2)?,
            entry_kind: row.get(3)?,
            source_text: row.get(4)?,
            is_reference_only: row.get::<_, i64>(5)? != 0,
            ai_translation: row.get(6)?,
            human_translation: row.get(7)?,
            status: row.get(8)?,
        };
        if let Some((last_rel, vec)) = grouped.last_mut() {
            if *last_rel == rel_path {
                vec.push(item);
                continue;
            }
        }
        grouped.push((rel_path, vec![item]));
    }
    Ok(grouped)
}

fn render_target_guidebook_inner(
    cfg: &AppConfig,
    rel_path: &str,
    entries: &[RenderEntry],
    include_ai_drafts: bool,
) -> Result<String> {
    let src_file = cfg.resolve_source_server_info(rel_path);
    if !src_file.is_file() {
        return Ok(String::new());
    }

    let mut translations: HashMap<(String, String), String> = HashMap::new();
    for e in entries {
        if let Some(out) = e.pick_output_text(include_ai_drafts) {
            translations.insert((e.key.clone(), e.attr.clone()), out.to_string());
        }
    }
    if translations.is_empty() {
        return Ok(String::new());
    }

    let parsed = parse_guidebook_file(&src_file)?;
    Ok(parsed.render(&translations))
}

/// Reconstruct a localized `.xml` / `.txt` ServerInfo file losslessly from translated DB segments.
#[allow(dead_code)]
pub fn render_target_guidebook(
    cfg: &AppConfig,
    rel_path: &str,
    entries: &[TranslationEntry],
    include_ai_drafts: bool,
) -> Result<String> {
    let slim: Vec<RenderEntry> = entries.iter().map(RenderEntry::from_full).collect();
    render_target_guidebook_inner(cfg, rel_path, &slim, include_ai_drafts)
}

fn render_target_ftl_inner(
    cfg: &AppConfig,
    rel_path: &str,
    entries: &[RenderEntry],
    include_ai_drafts: bool,
    existing_tgt_text: Option<&str>,
) -> Result<String> {
    let mut by_key: IndexMap<&str, IndexMap<&str, &RenderEntry>> = IndexMap::new();
    for e in entries {
        if !VALID_FTL_KEY_RE.is_match(&e.key) {
            continue;
        }
        by_key
            .entry(e.key.as_str())
            .or_default()
            .insert(e.attr.as_str(), e);
    }

    let src_file = cfg.resolve_source_ftl(rel_path);

    let existing_tgt_doc = existing_tgt_text.map(parse_ftl);
    let existing_tgt_map: HashMap<String, &FtlNode> = existing_tgt_doc
        .as_ref()
        .map(|d| d.entry_map())
        .unwrap_or_default();

    if src_file.is_file() {
        let src_doc = parse_ftl_file(&src_file)?;
        let mut out_nodes: Vec<FtlNode> = Vec::new();
        let mut pending_header: Vec<FtlNode> = Vec::new();
        let mut has_any_entry = false;

        for node in &src_doc.nodes {
            if matches!(node.kind, FtlNodeKind::Comment | FtlNodeKind::Blank) {
                pending_header.push(node.clone());
                continue;
            }

            let attrs_map = by_key.get(node.key.as_str());
            let new_val = attrs_map
                .and_then(|m| m.get(""))
                .and_then(|e| e.pick_output_text(include_ai_drafts))
                .map(|s| s.to_string());

            let mut new_attrs: IndexMap<String, String> = IndexMap::new();
            for aname in node.attributes.keys() {
                if let Some(av) = attrs_map
                    .and_then(|m| m.get(aname.as_str()))
                    .and_then(|e| e.pick_output_text(include_ai_drafts))
                {
                    new_attrs.insert(aname.clone(), av.to_string());
                }
            }

            // Preserve any target-only grammar attributes (e.g. `.gender`) already on disk
            if let Some(ex_node) = existing_tgt_map.get(&node.key) {
                for (ex_attr, ex_val) in &ex_node.attributes {
                    if !node.attributes.contains_key(ex_attr) && !new_attrs.contains_key(ex_attr) {
                        new_attrs.insert(ex_attr.clone(), ex_val.clone());
                    }
                }
            }

            if new_val.is_none() && new_attrs.is_empty() {
                pending_header.clear();
                continue;
            }

            out_nodes.extend(pending_header.drain(..));
            out_nodes.push(FtlNode {
                kind: FtlNodeKind::Entry,
                text: String::new(),
                key: node.key.clone(),
                is_term: node.is_term,
                value: new_val,
                attributes: new_attrs,
                leading_comments: Vec::new(),
                line_number: 0,
            });
            has_any_entry = true;
        }

        return Ok(if has_any_entry {
            serialize_ftl(&FtlDocument { nodes: out_nodes })
        } else {
            String::new()
        });
    }

    // Entity / Map / generated FTL rendering
    let mut blocks: Vec<String> = Vec::new();
    let is_map_file = !entries.is_empty() && entries.iter().all(|e| e.entry_kind == "map");

    for (key, attrs_map) in &by_key {
        let val_entry = attrs_map.get("").copied();
        let val_text = val_entry.and_then(|e| e.pick_output_text(include_ai_drafts));

        let mut attr_order: Vec<&str> = vec!["desc", "suffix"];
        for &a in attrs_map.keys() {
            if a != "" && a != "desc" && a != "suffix" {
                attr_order.push(a);
            }
        }

        let mut out_attrs: IndexMap<String, String> = IndexMap::new();
        for aname in attr_order {
            if let Some(ae) = attrs_map.get(aname) {
                if let Some(av) = ae.pick_output_text(include_ai_drafts) {
                    out_attrs.insert(aname.to_string(), av.to_string());
                }
            }
        }

        // Preserve manual target-only attributes (e.g. `.gender = male` for Russian grammar)
        if let Some(ex_node) = existing_tgt_map.get(*key) {
            for (ex_attr, ex_val) in &ex_node.attributes {
                if !out_attrs.contains_key(ex_attr) && !attrs_map.contains_key(ex_attr.as_str()) {
                    out_attrs.insert(ex_attr.clone(), ex_val.clone());
                }
            }
        }

        // RobustToolbox `LocalizationManager.Entity.cs` always queries `.desc` when an `ent-*`
        // entry has any attribute (e.g. `.suffix`) and logs `[ERRO] loc: No value: ent-Foo.desc`
        // if `.desc` is missing. Emit `.desc = { "" }` when the entity has no description at all.
        if !out_attrs.is_empty()
            && !out_attrs.contains_key("desc")
            && !attrs_map.contains_key("desc")
            && key.starts_with("ent-")
        {
            let mut with_desc: IndexMap<String, String> = IndexMap::new();
            with_desc.insert("desc".to_string(), "{ \"\" }".to_string());
            with_desc.extend(out_attrs);
            out_attrs = with_desc;
        }

        if val_text.is_none() && out_attrs.is_empty() {
            continue;
        }

        let mut entry_block = format_ftl_entry(key, val_text, Some(&out_attrs));
        if is_map_file {
            if let Some(ve) = val_entry {
                let one_line_en = ve.source_text.lines().collect::<Vec<_>>().join(" ");
                entry_block = format!("# EN: {one_line_en}\n{entry_block}");
            }
        }
        blocks.push(entry_block);
    }

    if blocks.is_empty() {
        return Ok(String::new());
    }
    if is_map_file {
        let header = concat!(
            "### Auto-generated map MetaData localization dictionary (FNV-1a 64-bit keys).\n",
            "### Loaded at runtime by MapLocalizationSystem — upstream map .yml files stay untouched.\n\n",
        );
        return Ok(format!("{header}{}\n", blocks.join("\n")));
    }
    Ok(format!("{}\n", blocks.join("\n")))
}

/// Render the target `.ftl` file content from DB entries.
#[allow(dead_code)]
pub fn render_target_ftl(
    cfg: &AppConfig,
    rel_path: &str,
    entries: &[TranslationEntry],
    include_ai_drafts: bool,
) -> Result<String> {
    let tgt_file = cfg.target_locale_dir().join(rel_path);
    let existing = if tgt_file.is_file() {
        let raw = fs::read_to_string(&tgt_file)
            .with_context(|| format!("Failed to read FTL file {}", tgt_file.display()))?;
        Some(raw.strip_prefix('\u{feff}').unwrap_or(&raw).to_string())
    } else {
        None
    };
    let slim: Vec<RenderEntry> = entries.iter().map(RenderEntry::from_full).collect();
    render_target_ftl_inner(cfg, rel_path, &slim, include_ai_drafts, existing.as_deref())
}

#[derive(Debug, Clone, Default)]
pub struct ApplyResult {
    pub files_changed: usize,
    pub files_created: usize,
    pub files_unchanged: usize,
    pub diffs: Vec<String>,
}

enum FileApplyOutcome {
    Skip,
    Unchanged,
    Write {
        tgt_path: PathBuf,
        existed: bool,
        rendered: String,
        diff: Option<String>,
    },
}

/// Write translated `.ftl` and `server-info/*` files into `Resources/Locale/<target_lang>/`.
pub fn apply_translations_to_disk(
    cfg: &AppConfig,
    db: &TranslationDB,
    path_filter: Option<&str>,
    include_ai_drafts: bool,
    dry_run: bool,
    collect_diff: bool,
    skip_pure_ref_only_files: bool,
) -> Result<ApplyResult> {
    let grouped = load_render_entries_grouped(db, path_filter)?;
    let tgt_locale = cfg.target_locale_dir();

    let outcomes: Vec<Result<FileApplyOutcome>> = grouped
        .par_iter()
        .map(|(rel, entries)| {
            let is_guidebook = cfg.is_server_info_rel_path(rel)
                || (!entries.is_empty() && entries.iter().all(|e| e.entry_kind == "guidebook"));

            let tgt_path = tgt_locale.join(rel);

            if !is_guidebook && skip_pure_ref_only_files {
                let has_real_translation = entries.iter().any(|e| {
                    !e.is_reference_only && e.pick_output_text(include_ai_drafts).is_some()
                });
                let has_only_refs = entries.iter().all(|e| e.is_reference_only);
                if !has_real_translation && !has_only_refs {
                    return Ok(FileApplyOutcome::Skip);
                }
                if has_only_refs && !tgt_path.is_file() {
                    return Ok(FileApplyOutcome::Skip);
                }
            }

            let existed = tgt_path.is_file();
            let old_text = if existed {
                let raw = fs::read_to_string(&tgt_path)
                    .with_context(|| format!("Failed to read {}", tgt_path.display()))?;
                raw.strip_prefix('\u{feff}')
                    .unwrap_or(&raw)
                    .replace("\r\n", "\n")
            } else {
                String::new()
            };

            let rendered = if is_guidebook {
                render_target_guidebook_inner(cfg, rel, entries, include_ai_drafts)?
            } else {
                let existing_opt = if existed { Some(old_text.as_str()) } else { None };
                render_target_ftl_inner(cfg, rel, entries, include_ai_drafts, existing_opt)?
            };

            if rendered.is_empty() {
                return Ok(FileApplyOutcome::Skip);
            }

            if old_text == rendered {
                return Ok(FileApplyOutcome::Unchanged);
            }

            let diff = if collect_diff {
                Some(
                    TextDiff::from_lines(&old_text, &rendered)
                        .unified_diff()
                        .header(
                            &format!("a/{}/{rel}", cfg.target_lang),
                            &format!("b/{}/{rel}", cfg.target_lang),
                        )
                        .to_string(),
                )
            } else {
                None
            };

            Ok(FileApplyOutcome::Write {
                tgt_path,
                existed,
                rendered,
                diff,
            })
        })
        .collect();

    let mut res = ApplyResult::default();
    for outcome in outcomes {
        match outcome? {
            FileApplyOutcome::Skip => {}
            FileApplyOutcome::Unchanged => {
                res.files_unchanged += 1;
            }
            FileApplyOutcome::Write {
                tgt_path,
                existed,
                rendered,
                diff,
            } => {
                if existed {
                    res.files_changed += 1;
                } else {
                    res.files_created += 1;
                }
                if let Some(d) = diff {
                    res.diffs.push(d);
                }
                if !dry_run {
                    if let Some(parent) = tgt_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::write(&tgt_path, rendered.as_bytes())
                        .with_context(|| format!("Failed to write {}", tgt_path.display()))?;
                }
            }
        }
    }

    Ok(res)
}
