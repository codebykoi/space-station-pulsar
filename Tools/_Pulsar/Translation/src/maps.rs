//! Extract hardcoded `MetaData.name` and `MetaData.desc` overrides from SS14 map `.yml` files.
//!
//! Produces deterministic FNV-1a 64-bit Fluent keys (`map-name-<16hex>` / `map-desc-<16hex>`)
//! matching the C# `MapLocalizationSystem` hook at runtime.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use walkdir::WalkDir;

static HAS_LATIN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z]").unwrap());
static HAS_CYRILLIC_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[А-Яа-яЁё]").unwrap());
static PURE_CODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z0-9_.\-/:#]+$").unwrap());

/// Deterministic 64-bit FNV-1a hex digest over UTF-8 bytes (identical to C# implementation).
pub fn fnv1a_64_hex(text: &str) -> String {
    let mut h: u64 = 0xCBF29CE484222325;
    for &b in text.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001B3);
    }
    format!("{h:016x}")
}

#[derive(Debug, Clone)]
pub struct MapStringItem {
    pub rel_ftl_path: String,
    pub key: String,
    pub field_kind: String, // "name" | "desc"
    pub source_text: String,
    pub maps: Vec<String>,
}

fn unquote_yaml_scalar(raw: &str) -> String {
    let val = raw.trim();
    if val.len() >= 2 {
        let bytes = val.as_bytes();
        if bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"' {
            let inner = &val[1..val.len() - 1];
            return inner
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
                .replace("\\n", "\n")
                .replace("\\t", "\t");
        }
        if bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'' {
            let inner = &val[1..val.len() - 1];
            return inner.replace("''", "'");
        }
    }
    val.to_string()
}

fn should_translate_map_string(text: &str, field_kind: &str) -> bool {
    let s = text.trim();
    if s.is_empty() {
        return false;
    }
    if HAS_CYRILLIC_RE.is_match(s) || !HAS_LATIN_RE.is_match(s) {
        return false;
    }
    if s.chars().count() <= 2 && field_kind == "name" {
        return false;
    }
    if PURE_CODE_RE.is_match(s) && !s.contains(' ') && s.chars().count() <= 6 {
        return false;
    }
    true
}

/// Scan `Resources/Maps/**/*.yml` for overridden `MetaData` `name` and `desc` fields.
/// Returns `(items, maps_scanned)`.
pub fn extract_map_strings(
    maps_root: &Path,
    path_filter: Option<&str>,
) -> (Vec<MapStringItem>, usize) {
    if !maps_root.is_dir() {
        return (Vec::new(), 0);
    }

    let norm_filter = path_filter.map(|f| f.replace('\\', "/").trim_start_matches('/').to_lowercase());

    let mut yml_files: Vec<PathBuf> = WalkDir::new(maps_root)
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

    let mut names_map: HashMap<String, MapStringItem> = HashMap::new();
    let mut descs_map: HashMap<String, MapStringItem> = HashMap::new();
    let mut maps_scanned = 0usize;

    for yml_path in yml_files {
        let Ok(rel_path) = yml_path.strip_prefix(maps_root) else {
            continue;
        };
        let rel_map = rel_path.to_string_lossy().replace('\\', "/");
        if let Some(ref nf) = norm_filter {
            if !rel_map.to_lowercase().contains(nf) {
                continue;
            }
        }
        maps_scanned += 1;

        let Ok(bytes) = fs::read(&yml_path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);

        let mut in_meta = false;
        let mut meta_indent = 0usize;
        for line in text.lines() {
            let stripped = line.trim_start_matches(' ');
            let indent = line.len() - stripped.len();

            if stripped.starts_with("- type: MetaData") {
                in_meta = true;
                meta_indent = indent;
                continue;
            }
            if !in_meta {
                continue;
            }
            if stripped.is_empty() || stripped.starts_with('#') {
                continue;
            }
            if indent <= meta_indent {
                in_meta = false;
                continue;
            }

            if let Some(rest) = stripped.strip_prefix("name:") {
                let val = unquote_yaml_scalar(rest);
                if should_translate_map_string(&val, "name") {
                    names_map
                        .entry(val.clone())
                        .and_modify(|item| {
                            if item.maps.len() < 5 && !item.maps.contains(&rel_map) {
                                item.maps.push(rel_map.clone());
                            }
                        })
                        .or_insert_with(|| MapStringItem {
                            rel_ftl_path: "_pulsar/map-names.ftl".to_string(),
                            key: format!("map-name-{}", fnv1a_64_hex(&val)),
                            field_kind: "name".to_string(),
                            source_text: val,
                            maps: vec![rel_map.clone()],
                        });
                }
            } else if let Some(rest) = stripped.strip_prefix("desc:") {
                let val = unquote_yaml_scalar(rest);
                if should_translate_map_string(&val, "desc") {
                    descs_map
                        .entry(val.clone())
                        .and_modify(|item| {
                            if item.maps.len() < 5 && !item.maps.contains(&rel_map) {
                                item.maps.push(rel_map.clone());
                            }
                        })
                        .or_insert_with(|| MapStringItem {
                            rel_ftl_path: "_pulsar/map-descs.ftl".to_string(),
                            key: format!("map-desc-{}", fnv1a_64_hex(&val)),
                            field_kind: "desc".to_string(),
                            source_text: val,
                            maps: vec![rel_map.clone()],
                        });
                }
            }
        }
    }

    let mut names: Vec<MapStringItem> = names_map.into_values().collect();
    names.sort_by(|a, b| a.source_text.to_lowercase().cmp(&b.source_text.to_lowercase()));

    let mut descs: Vec<MapStringItem> = descs_map.into_values().collect();
    descs.sort_by(|a, b| a.source_text.to_lowercase().cmp(&b.source_text.to_lowercase()));

    names.extend(descs);
    (names, maps_scanned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fnv1a_64_hex() {
        // Known FNV-1a 64-bit vectors
        assert_eq!(fnv1a_64_hex(""), "cbf29ce484222325");
        assert_eq!(fnv1a_64_hex("foobar"), "85944171f73967e8");
    }
}
