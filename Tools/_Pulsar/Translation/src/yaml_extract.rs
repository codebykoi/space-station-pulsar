//! SS14 YAML prototype extractor:
//! 1. Entity localization extractor (`ent-<ID>`, `.desc`, `.suffix` with parent inheritance,
//!    without modifying `.yml` files, matching RobustToolbox LocalizationManager.Entity.cs).
//! 2. Non-entity / component hardcoded YAML string extractor (`extract-yaml`) that generates
//!    kebab-case Fluent LocId keys, `.ftl` entries, and line-preserving `.yml` diffs/patches.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use rayon::prelude::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use similar::TextDiff;
use walkdir::WalkDir;

static PROTO_START_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-\s+type:\s*(\S+)").unwrap());
static TOP_FIELD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^  ([A-Za-z_][A-Za-z0-9_]*)\s*:(.*)$").unwrap());
static COMP_TYPE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^  -\s+type:\s*(\S+)").unwrap());
static ANY_FIELD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s+)([A-Za-z_][A-Za-z0-9_]*)\s*:(.*)$").unwrap());
static LIST_ITEM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*-\s+(.+)$").unwrap());
static YAML_ANCHOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&([A-Za-z0-9_-]+)\s+([^\s#,\}\]]+)").unwrap());
static VALID_FTL_KEY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?[A-Za-z][A-Za-z0-9_-]*$").unwrap());

pub const DEFAULT_HARDCODED_FIELDS: &[&str] = &[
    "name",
    "description",
    "desc",
    "title",
    "text",
    "roleName",
    "roleDescription",
    "roleRules",
    "currentLabel",
    "examineText",
    "content",
    "message",
    "suffix",
];

static PATH_LIKE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(/|[A-Za-z0-9_-]+/[A-Za-z0-9_./-]+|.*\.(rsi|png|ogg|wav|xml|yml|ftl))$")
        .unwrap()
});
static HEX_COLOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#[0-9a-fA-F]{3,8}$").unwrap());
static NUM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+(?:\.\d+)?$").unwrap());
static KEBAB_KEY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)+$").unwrap());
static IDENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.:-]+$").unwrap());
static KEBAB_CAMEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([a-z0-9])([A-Z])").unwrap());
static KEBAB_SEP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^A-Za-z0-9]+").unwrap());
static LETTER_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-zА-Яа-я]").unwrap());
static TWO_LETTERS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-zА-Яа-я]{2,}").unwrap());

pub fn strip_yaml_inline_comment(raw: &str) -> (&str, &str) {
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut prev_ws = true;

    for (idx, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            prev_ws = false;
            continue;
        }
        if in_double {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
            prev_ws = false;
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            }
            prev_ws = false;
            continue;
        }
        if ch == '"' {
            in_double = true;
            prev_ws = false;
        } else if ch == '\'' {
            in_single = true;
            prev_ws = false;
        } else if ch == '#' && (idx == 0 || prev_ws) {
            return (raw[..idx].trim_end(), &raw[idx..]);
        } else {
            prev_ws = ch.is_whitespace();
        }
    }
    (raw.trim_end(), "")
}

pub fn decode_yaml_scalar(raw: &str) -> String {
    let (val, _) = strip_yaml_inline_comment(raw.trim());
    let val = val.trim();
    if val.len() >= 2 {
        let bytes = val.as_bytes();
        if bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"' {
            let inner = &val[1..val.len() - 1];
            return inner
                .replace("\\\"", "\"")
                .replace("\\n", "\n")
                .replace("\\t", "\t")
                .replace("\\\\", "\\");
        }
        if bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'' {
            return val[1..val.len() - 1].replace("''", "'");
        }
    }
    val.to_string()
}

pub fn parse_yaml_inline_list(raw: &str) -> Vec<String> {
    let (val, _) = strip_yaml_inline_comment(raw.trim());
    let val = val.trim();
    if val.starts_with('[') && val.ends_with(']') {
        let inner = val[1..val.len() - 1].trim();
        if inner.is_empty() {
            return Vec::new();
        }
        return inner
            .split(',')
            .filter(|p| !p.trim().is_empty())
            .map(decode_yaml_scalar)
            .collect();
    }
    if !val.is_empty() {
        return vec![decode_yaml_scalar(val)];
    }
    Vec::new()
}

fn read_block_scalar(
    lines: &[&str],
    start_idx: usize,
    header_indent: usize,
    style: &str,
) -> (String, usize) {
    let mut collected: Vec<String> = Vec::new();
    let mut i = start_idx;
    let mut block_indent: Option<usize> = None;

    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            collected.push(String::new());
            i += 1;
            continue;
        }
        let stripped = line.trim_start_matches(' ');
        let indent = line.len() - stripped.len();
        if indent <= header_indent {
            break;
        }
        let bi = *block_indent.get_or_insert(indent);
        if line.len() >= bi && line.as_bytes()[..bi].iter().all(|&b| b == b' ') {
            collected.push(line[bi..].to_string());
        } else {
            collected.push(stripped.to_string());
        }
        i += 1;
    }

    while collected.last().map(|s| s.is_empty()).unwrap_or(false) {
        collected.pop();
    }

    let text = if style.starts_with('>') {
        collected
            .iter()
            .map(|ln| ln.trim())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        collected.join("\n")
    };
    (text, i)
}

fn read_create_variants_values(lines: &[&str], start_idx: usize) -> (Vec<String>, usize) {
    let mut values = Vec::new();
    let mut i = start_idx;
    let total = lines.len();

    while i < total {
        let sub = lines[i];
        let stripped = sub.trim();
        if stripped.is_empty() || stripped.starts_with('#') {
            i += 1;
            continue;
        }
        if PROTO_START_RE.is_match(sub) || TOP_FIELD_RE.is_match(sub) {
            break;
        }
        let indent = sub.len() - sub.trim_start_matches(' ').len();
        if indent <= 2 {
            break;
        }
        if let Some(afm) = ANY_FIELD_RE.captures(sub) {
            if &afm[2] == "values" {
                let vtail = afm[3].trim();
                if !vtail.is_empty() && !vtail.starts_with('#') {
                    values.extend(parse_yaml_inline_list(vtail));
                    i += 1;
                } else {
                    i += 1;
                    while i < total {
                        let item_line = lines[i];
                        if item_line.trim().is_empty() || item_line.trim().starts_with('#') {
                            i += 1;
                            continue;
                        }
                        let item_indent =
                            item_line.len() - item_line.trim_start_matches(' ').len();
                        if item_indent <= indent {
                            break;
                        }
                        if let Some(lm) = LIST_ITEM_RE.captures(item_line) {
                            values.push(decode_yaml_scalar(&lm[1]));
                            i += 1;
                        } else {
                            break;
                        }
                    }
                }
                continue;
            }
        }
        i += 1;
    }
    (values, i)
}

fn resolve_yaml_alias(raw: &str, anchors: &HashMap<String, String>) -> String {
    let val = raw.trim();
    if let Some(rest) = val.strip_prefix('*') {
        return anchors.get(rest).cloned().unwrap_or_default();
    }
    if val.starts_with('&') {
        let mut parts = val.splitn(2, char::is_whitespace);
        let _anchor = parts.next();
        return parts.next().map(|s| s.trim().to_string()).unwrap_or_default();
    }
    val.to_string()
}

#[derive(Debug, Clone)]
pub struct EntityPrototypeInfo {
    pub id: String,
    pub rel_yml_path: String,
    pub parents: Vec<String>,
    pub abstract_proto: bool,
    pub name: Option<String>,
    pub description: Option<String>,
    pub suffix: Option<String>,
    pub localization_id: Option<String>,
    pub components: Vec<String>,
    pub comments: Vec<String>,
}

impl EntityPrototypeInfo {
    pub fn loc_id(&self) -> String {
        self.localization_id
            .clone()
            .unwrap_or_else(|| format!("ent-{}", self.id))
    }
}

#[derive(Debug, Clone)]
pub struct ExtractedEntityEntry {
    pub rel_ftl_path: String,
    pub key: String,
    pub attr: String, // "" | "desc" | "suffix"
    pub source_text: String,
    pub is_reference_only: bool,
    pub context: Value,
}

pub fn yml_rel_to_ftl_rel(rel_yml_path: &str) -> String {
    let norm = rel_yml_path.replace('\\', "/");
    let norm = norm.trim_start_matches('/');
    let p = Path::new(norm).with_extension("ftl");
    let mut parts = vec!["prototypes".to_string()];
    for comp in p.components() {
        parts.push(comp.as_os_str().to_string_lossy().to_lowercase());
    }
    parts.join("/")
}

pub fn parse_entities_in_file(
    yml_path: &Path,
    prototypes_root: &Path,
) -> Vec<EntityPrototypeInfo> {
    let Ok(rel_path) = yml_path.strip_prefix(prototypes_root) else {
        return Vec::new();
    };
    let rel = rel_path.to_string_lossy().replace('\\', "/");
    let Ok(bytes) = fs::read(yml_path) else {
        return Vec::new();
    };
    let raw_str = String::from_utf8_lossy(&bytes);
    let text = raw_str.strip_prefix('\u{feff}').unwrap_or(&raw_str);
    let lines: Vec<&str> = text.lines().collect();

    let mut anchors: HashMap<String, String> = HashMap::new();
    for &ln in &lines {
        let (no_comment, _) = strip_yaml_inline_comment(ln);
        for am in YAML_ANCHOR_RE.captures_iter(no_comment) {
            anchors.insert(am[1].to_string(), decode_yaml_scalar(&am[2]));
        }
    }

    let mut entities = Vec::new();
    let mut pending_comments: Vec<String> = Vec::new();
    let mut i = 0usize;
    let total = lines.len();

    while i < total {
        let line = lines[i];
        let stripped = line.trim();
        if stripped.is_empty() {
            pending_comments.clear();
            i += 1;
            continue;
        }
        if stripped.starts_with('#') {
            let c = stripped.trim_start_matches('#').trim();
            if !c.is_empty() {
                pending_comments.push(c.to_string());
            }
            i += 1;
            continue;
        }

        let Some(m) = PROTO_START_RE.captures(line) else {
            i += 1;
            continue;
        };

        let proto_type = &m[1];
        i += 1;
        if proto_type != "entity" {
            pending_comments.clear();
            while i < total && !PROTO_START_RE.is_match(lines[i]) {
                i += 1;
            }
            continue;
        }

        let mut ent = EntityPrototypeInfo {
            id: String::new(),
            rel_yml_path: rel.clone(),
            parents: Vec::new(),
            abstract_proto: false,
            name: None,
            description: None,
            suffix: None,
            localization_id: None,
            components: Vec::new(),
            comments: std::mem::take(&mut pending_comments),
        };
        let mut variant_ids: Vec<String> = Vec::new();
        let mut in_components = false;

        while i < total {
            let cur = lines[i];
            if PROTO_START_RE.is_match(cur) {
                break;
            }
            let cur_stripped = cur.trim();
            if cur_stripped.is_empty() || cur_stripped.starts_with('#') {
                i += 1;
                continue;
            }

            if let Some(fm) = TOP_FIELD_RE.captures(cur) {
                let field_name = &fm[1];
                let tail = fm[2].trim();
                in_components = field_name == "components";

                match field_name {
                    "id" => {
                        let (val_no_comment, _) = strip_yaml_inline_comment(tail);
                        let vnc = val_no_comment.trim();
                        if vnc.starts_with("!type:CreateVariants") {
                            let (v_list, next_i) = read_create_variants_values(&lines, i + 1);
                            i = next_i;
                            variant_ids = v_list
                                .into_iter()
                                .map(|v| resolve_yaml_alias(&v, &anchors))
                                .filter(|v| !v.is_empty())
                                .collect();
                        } else if vnc.starts_with('!') {
                            i += 1;
                        } else {
                            let resolved =
                                resolve_yaml_alias(&decode_yaml_scalar(tail), &anchors);
                            ent.id = resolved;
                            i += 1;
                        }
                    }
                    "abstract" => {
                        ent.abstract_proto = decode_yaml_scalar(tail).eq_ignore_ascii_case("true");
                        i += 1;
                    }
                    "localizationId" => {
                        let resolved = resolve_yaml_alias(&decode_yaml_scalar(tail), &anchors);
                        if !resolved.is_empty() && VALID_FTL_KEY_RE.is_match(&resolved) {
                            ent.localization_id = Some(resolved);
                        }
                        i += 1;
                    }
                    "parent" => {
                        let (val_no_comment, _) = strip_yaml_inline_comment(tail);
                        let vnc = val_no_comment.trim();
                        if vnc.starts_with('!') {
                            i += 1;
                        } else if !tail.is_empty() && !tail.starts_with('#') {
                            for p in parse_yaml_inline_list(tail) {
                                let rp = resolve_yaml_alias(&p, &anchors);
                                if !rp.is_empty() && !rp.starts_with('!') {
                                    ent.parents.push(rp);
                                }
                            }
                            i += 1;
                        } else {
                            i += 1;
                            while i < total {
                                let sub = lines[i];
                                if sub.trim().is_empty() || sub.trim().starts_with('#') {
                                    i += 1;
                                    continue;
                                }
                                if PROTO_START_RE.is_match(sub) || TOP_FIELD_RE.is_match(sub) {
                                    break;
                                }
                                if let Some(lm) = LIST_ITEM_RE.captures(sub) {
                                    let rp = resolve_yaml_alias(
                                        &decode_yaml_scalar(&lm[1]),
                                        &anchors,
                                    );
                                    if !rp.is_empty() && !rp.starts_with('!') {
                                        ent.parents.push(rp);
                                    }
                                    i += 1;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    "name" | "description" | "suffix" => {
                        let (val_no_comment, _) = strip_yaml_inline_comment(tail);
                        let vnc = val_no_comment.trim();
                        if vnc.starts_with("!type:") {
                            i += 1;
                            continue;
                        }
                        let val = if matches!(vnc, "|" | "|-" | "|+" | ">" | ">-" | ">+") {
                            let (v, next_i) = read_block_scalar(&lines, i + 1, 2, vnc);
                            i = next_i;
                            v
                        } else {
                            i += 1;
                            decode_yaml_scalar(tail)
                        };
                        match field_name {
                            "name" => ent.name = Some(val),
                            "description" => ent.description = Some(val),
                            "suffix" => ent.suffix = Some(val),
                            _ => {}
                        }
                    }
                    _ => {
                        i += 1;
                    }
                }
                continue;
            }

            if in_components {
                if let Some(cm) = COMP_TYPE_RE.captures(cur) {
                    ent.components.push(cm[1].to_string());
                }
            }
            i += 1;
        }

        let candidate_ids: Vec<String> = if !variant_ids.is_empty() {
            variant_ids
        } else if !ent.id.is_empty() {
            vec![ent.id.clone()]
        } else {
            Vec::new()
        };

        for cid in candidate_ids {
            let loc_key = ent
                .localization_id
                .clone()
                .unwrap_or_else(|| format!("ent-{cid}"));
            if !VALID_FTL_KEY_RE.is_match(&loc_key) {
                continue;
            }
            entities.push(EntityPrototypeInfo {
                id: cid,
                rel_yml_path: ent.rel_yml_path.clone(),
                parents: ent.parents.clone(),
                abstract_proto: ent.abstract_proto,
                name: ent.name.clone(),
                description: ent.description.clone(),
                suffix: ent.suffix.clone(),
                localization_id: ent.localization_id.clone(),
                components: ent.components.clone(),
                comments: ent.comments.clone(),
            });
        }
    }

    entities
}

pub fn extract_entity_entries(
    prototypes_root: &Path,
    path_filter: Option<&str>,
) -> Vec<ExtractedEntityEntry> {
    if !prototypes_root.is_dir() {
        return Vec::new();
    }

    let mut yml_files: Vec<PathBuf> = WalkDir::new(prototypes_root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("yml"))
                .unwrap_or(false)
        })
        .collect();
    yml_files.sort();

    // Parse all YAML files in parallel while preserving deterministic file order
    let per_file: Vec<Vec<EntityPrototypeInfo>> = yml_files
        .par_iter()
        .map(|p| parse_entities_in_file(p, prototypes_root))
        .collect();

    let mut all_entities: HashMap<String, EntityPrototypeInfo> = HashMap::new();
    let mut ordered_entities: Vec<EntityPrototypeInfo> = Vec::new();
    for file_ents in per_file {
        for ent in file_ents {
            all_entities.insert(ent.id.clone(), ent.clone());
            ordered_entities.push(ent);
        }
    }

    let find_ancestor_with = |ent: &EntityPrototypeInfo, field_name: &str| -> Option<&EntityPrototypeInfo> {
        let mut visited: HashSet<&str> = HashSet::new();
        visited.insert(&ent.id);
        let mut queue: VecDeque<&str> = ent.parents.iter().map(|s| s.as_str()).collect();
        while let Some(pid) = queue.pop_front() {
            if !visited.insert(pid) {
                continue;
            }
            let Some(parent) = all_entities.get(pid) else {
                continue;
            };
            let has_field = match field_name {
                "name" => parent.name.is_some(),
                "description" => parent.description.is_some(),
                "suffix" => parent.suffix.is_some(),
                _ => false,
            };
            if has_field {
                return Some(parent);
            }
            for gp in &parent.parents {
                if !visited.contains(gp.as_str()) {
                    queue.push_back(gp.as_str());
                }
            }
        }
        None
    };

    let norm_filter = path_filter.map(|f| f.replace('\\', "/").trim_start_matches('/').to_lowercase());
    let mut results = Vec::new();

    for ent in &ordered_entities {
        if let Some(ref nf) = norm_filter {
            if !ent.rel_yml_path.to_lowercase().starts_with(nf) {
                continue;
            }
        }
        let loc_id = ent.loc_id();
        if !VALID_FTL_KEY_RE.is_match(&loc_id) {
            continue;
        }

        let has_own_any =
            ent.name.is_some() || ent.description.is_some() || ent.suffix.is_some();
        if ent.abstract_proto && !has_own_any {
            continue;
        }

        let rel_ftl = yml_rel_to_ftl_rel(&ent.rel_yml_path);
        let mut base_ctx = Map::new();
        base_ctx.insert("yaml_file".to_string(), json!(ent.rel_yml_path));
        base_ctx.insert("prototype_id".to_string(), json!(ent.id));
        base_ctx.insert("abstract".to_string(), json!(ent.abstract_proto));
        if !ent.parents.is_empty() {
            base_ctx.insert("parents".to_string(), json!(ent.parents));
        }
        if !ent.components.is_empty() {
            let comps: Vec<&String> = ent.components.iter().take(15).collect();
            base_ctx.insert("components".to_string(), json!(comps));
        }
        if !ent.comments.is_empty() {
            base_ctx.insert("comments".to_string(), json!(ent.comments));
        }

        let mut name_text: Option<String> = None;
        let mut name_is_ref = false;
        if let Some(ref n) = ent.name {
            name_text = Some(n.clone());
        } else if let Some(anc) = find_ancestor_with(ent, "name") {
            let anc_loc = anc.loc_id();
            if VALID_FTL_KEY_RE.is_match(&anc_loc) {
                name_text = Some(format!("{{ {anc_loc} }}"));
                name_is_ref = true;
                if let Some(ref an) = anc.name {
                    if !an.is_empty() {
                        base_ctx.insert("inherited_name".to_string(), json!(an));
                    }
                }
            }
        }

        let mut desc_text: Option<String> = None;
        let mut desc_is_ref = false;
        if let Some(ref d) = ent.description {
            desc_text = Some(d.clone());
        } else if let Some(anc) = find_ancestor_with(ent, "description") {
            let anc_loc = anc.loc_id();
            if VALID_FTL_KEY_RE.is_match(&anc_loc) {
                desc_text = Some(format!("{{ {anc_loc}.desc }}"));
                desc_is_ref = true;
                if let Some(ref ad) = anc.description {
                    if !ad.is_empty() {
                        base_ctx.insert("inherited_desc".to_string(), json!(ad));
                    }
                }
            }
        }

        let mut suffix_text: Option<String> = None;
        let mut suffix_is_ref = false;
        if let Some(ref s) = ent.suffix {
            suffix_text = Some(s.clone());
        } else if let Some(anc) = find_ancestor_with(ent, "suffix") {
            let anc_loc = anc.loc_id();
            if VALID_FTL_KEY_RE.is_match(&anc_loc) {
                suffix_text = Some(format!("{{ {anc_loc}.suffix }}"));
                suffix_is_ref = true;
            }
        }

        if name_text.is_none() && desc_text.is_none() && suffix_text.is_none() {
            continue;
        }

        let ctx_val = Value::Object(base_ctx);
        if let Some(nt) = name_text {
            results.push(ExtractedEntityEntry {
                rel_ftl_path: rel_ftl.clone(),
                key: loc_id.clone(),
                attr: String::new(),
                source_text: nt,
                is_reference_only: name_is_ref,
                context: ctx_val.clone(),
            });
        }
        if let Some(dt) = desc_text {
            results.push(ExtractedEntityEntry {
                rel_ftl_path: rel_ftl.clone(),
                key: loc_id.clone(),
                attr: "desc".to_string(),
                source_text: dt,
                is_reference_only: desc_is_ref,
                context: ctx_val.clone(),
            });
        }
        if let Some(st) = suffix_text {
            results.push(ExtractedEntityEntry {
                rel_ftl_path: rel_ftl,
                key: loc_id,
                attr: "suffix".to_string(),
                source_text: st,
                is_reference_only: suffix_is_ref,
                context: ctx_val,
            });
        }
    }

    results
}

// ---------------------------------------------------------------------------
// Non-entity / component hardcoded YAML string extractor & line-preserving patcher
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct HardcodedYamlMatch {
    pub yml_path: PathBuf,
    pub rel_yml_path: String,
    pub line_index: usize,
    pub proto_type: String,
    pub proto_id: String,
    pub component_type: String,
    pub field_name: String,
    pub raw_value: String,
    pub proposed_key: String,
    pub rel_ftl_path: String,
}

fn to_kebab(text: &str) -> String {
    let s1 = KEBAB_CAMEL_RE.replace_all(text, "$1-$2");
    let s2 = KEBAB_SEP_RE.replace_all(&s1, "-");
    s2.trim_matches('-').to_lowercase()
}

fn looks_like_human_text(
    value: &str,
    existing_loc_keys: &HashSet<String>,
    allow_single_word: bool,
) -> bool {
    let v = value.trim();
    if v.is_empty() {
        return false;
    }
    if existing_loc_keys.contains(v) {
        return false;
    }
    if v.starts_with('!') || v.starts_with('{') || v.starts_with('$') {
        return false;
    }
    if PATH_LIKE_RE.is_match(v) || HEX_COLOR_RE.is_match(v) || NUM_RE.is_match(v) {
        return false;
    }
    if matches!(
        v.to_lowercase().as_str(),
        "true" | "false" | "null" | "none" | "[]" | "{}"
    ) {
        return false;
    }
    if KEBAB_KEY_RE.is_match(v) {
        return false;
    }
    if v.contains(' ') {
        return LETTER_RE.is_match(v);
    }
    if allow_single_word {
        if IDENT_RE.is_match(v) && v.chars().skip(1).any(|c| c.is_uppercase()) {
            return false;
        }
        return TWO_LETTERS_RE.is_match(v);
    }
    false
}

pub fn scan_hardcoded_yaml_strings(
    prototypes_root: &Path,
    existing_loc_keys: &HashSet<String>,
    path_filter: Option<&str>,
    fields: Option<&HashSet<String>>,
    include_entity_components: bool,
    allow_single_word: bool,
) -> Vec<HardcodedYamlMatch> {
    if !prototypes_root.is_dir() {
        return Vec::new();
    }

    let default_fields: HashSet<String> = DEFAULT_HARDCODED_FIELDS
        .iter()
        .map(|s| s.to_string())
        .collect();
    let target_fields = fields.unwrap_or(&default_fields);
    let norm_filter = path_filter.map(|f| f.replace('\\', "/").trim_start_matches('/').to_lowercase());
    let mut used_keys = existing_loc_keys.clone();
    let mut matches = Vec::new();

    let mut yml_files: Vec<PathBuf> = WalkDir::new(prototypes_root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("yml"))
                .unwrap_or(false)
        })
        .collect();
    yml_files.sort();

    for yml_path in yml_files {
        let Ok(rel_p) = yml_path.strip_prefix(prototypes_root) else {
            continue;
        };
        let rel = rel_p.to_string_lossy().replace('\\', "/");
        if let Some(ref nf) = norm_filter {
            if !rel.to_lowercase().starts_with(nf) {
                continue;
            }
        }

        let Ok(bytes) = fs::read(&yml_path) else {
            continue;
        };
        let raw_str = String::from_utf8_lossy(&bytes);
        let text = raw_str.strip_prefix('\u{feff}').unwrap_or(&raw_str);
        let lines: Vec<&str> = text.lines().collect();

        let mut cur_type = String::new();
        let mut cur_id = String::new();
        let mut cur_comp = String::new();
        let mut in_components = false;

        let stem = Path::new(&rel)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("proto")
            .to_string();

        for (idx, line) in lines.iter().enumerate() {
            let stripped = line.trim();
            if stripped.is_empty() || stripped.starts_with('#') {
                continue;
            }

            if let Some(pm) = PROTO_START_RE.captures(line) {
                cur_type = pm[1].to_string();
                cur_id.clear();
                cur_comp.clear();
                in_components = false;
                continue;
            }

            if let Some(tfm) = TOP_FIELD_RE.captures(line) {
                let fname = &tfm[1];
                let ftail = tfm[2].trim();
                if fname == "id" {
                    cur_id = decode_yaml_scalar(ftail);
                } else if fname == "components" {
                    in_components = true;
                    cur_comp.clear();
                    continue;
                } else {
                    in_components = false;
                }

                if cur_type == "entity" && matches!(fname, "name" | "description" | "suffix") {
                    continue;
                }
            }

            if in_components {
                if let Some(cm) = COMP_TYPE_RE.captures(line) {
                    cur_comp = cm[1].to_string();
                    continue;
                }
                if cur_type == "entity" && !include_entity_components {
                    continue;
                }
            }

            let Some(afm) = ANY_FIELD_RE.captures(line) else {
                continue;
            };
            let fname = &afm[2];
            let ftail = &afm[3];
            if !target_fields.contains(fname) {
                continue;
            }

            let (val_no_comment, _) = strip_yaml_inline_comment(ftail.trim());
            let vnc = val_no_comment.trim();
            if matches!(vnc, "" | "|" | "|-" | "|+" | ">" | ">-" | ">+") {
                continue;
            }

            let decoded = decode_yaml_scalar(ftail);
            if !looks_like_human_text(&decoded, existing_loc_keys, allow_single_word) {
                continue;
            }

            let mut parts = vec![
                to_kebab(if cur_type.is_empty() { "proto" } else { &cur_type }),
                to_kebab(if cur_id.is_empty() { &stem } else { &cur_id }),
            ];
            if !cur_comp.is_empty() {
                parts.push(to_kebab(&cur_comp));
            }
            parts.push(to_kebab(fname));
            let base_key = parts
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            let mut key = base_key.clone();
            let mut suffix_num = 2usize;
            while used_keys.contains(&key) {
                key = format!("{base_key}-{suffix_num}");
                suffix_num += 1;
            }
            used_keys.insert(key.clone());

            matches.push(HardcodedYamlMatch {
                yml_path: yml_path.clone(),
                rel_yml_path: rel.clone(),
                line_index: idx,
                proto_type: if cur_type.is_empty() {
                    "unknown".to_string()
                } else {
                    cur_type.clone()
                },
                proto_id: if cur_id.is_empty() {
                    stem.clone()
                } else {
                    cur_id.clone()
                },
                component_type: cur_comp.clone(),
                field_name: fname.to_string(),
                raw_value: decoded,
                proposed_key: key,
                rel_ftl_path: yml_rel_to_ftl_rel(&rel),
            });
        }
    }

    matches
}

pub fn build_yaml_patches(
    matches: &[HardcodedYamlMatch],
) -> Result<IndexMap<PathBuf, (String, String, String)>> {
    let mut by_file: IndexMap<PathBuf, Vec<&HardcodedYamlMatch>> = IndexMap::new();
    for m in matches {
        by_file.entry(m.yml_path.clone()).or_default().push(m);
    }

    let mut result = IndexMap::new();
    for (yml_path, file_matches) in by_file {
        let raw = fs::read_to_string(&yml_path)
            .with_context(|| format!("Failed to read YAML file {}", yml_path.display()))?;
        let original = raw.strip_prefix('\u{feff}').unwrap_or(&raw).to_string();
        let eol = if original.contains("\r\n") { "\r\n" } else { "\n" };
        let mut lines: Vec<String> = original.lines().map(|s| s.to_string()).collect();

        for m in &file_matches {
            if m.line_index >= lines.len() {
                continue;
            }
            let old_line = &lines[m.line_index];
            let Some(afm) = ANY_FIELD_RE.captures(old_line) else {
                continue;
            };
            let indent_str = &afm[1];
            let fname = &afm[2];
            let ftail = &afm[3];
            let (_, comment) = strip_yaml_inline_comment(ftail);
            let comment_suffix = if comment.is_empty() {
                String::new()
            } else {
                format!(" {comment}")
            };
            lines[m.line_index] = format!("{indent_str}{fname}: {}{comment_suffix}", m.proposed_key);
        }

        let mut patched = lines.join(eol);
        if original.ends_with('\n') {
            patched.push_str(eol);
        }

        let diff = TextDiff::from_lines(&original, &patched)
            .unified_diff()
            .header(
                &format!("a/{}", file_matches[0].rel_yml_path),
                &format!("b/{}", file_matches[0].rel_yml_path),
            )
            .to_string();

        result.insert(yml_path, (original, patched, diff));
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_yml_rel_to_ftl_rel() {
        assert_eq!(
            yml_rel_to_ftl_rel("Entities/Clothing/Back/backpacks.yml"),
            "prototypes/entities/clothing/back/backpacks.ftl"
        );
    }

    #[test]
    fn test_yaml_scalar_and_comment() {
        assert_eq!(decode_yaml_scalar("\"hello # world\" # comment"), "hello # world");
        assert_eq!(decode_yaml_scalar("'it''s me'"), "it's me");
        assert_eq!(parse_yaml_inline_list("[BaseItem, BaseTool]"), vec!["BaseItem", "BaseTool"]);
    }
}
