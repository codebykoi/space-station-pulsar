//! Lossless parser, segmenter, validator, and reconstructor for SS14 ServerInfo Guidebook XML & TXT files.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use regex::Regex;
use walkdir::WalkDir;

static XML_TOKEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(<!--[\s\S]*?-->|<[^>]+>)").unwrap());
static TAG_HEAD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^<([A-Za-z][A-Za-z0-9_:-]*)(\s[\s\S]*?)?(/?)>$").unwrap());
static ENTITY_ATTR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bEntity\s*=\s*"([^"]+)""#).unwrap());
static HAS_LETTER_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-zА-Яа-яЁё]").unwrap());
static HEADING_PREFIX_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+").unwrap());
static KEYBIND_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\[keybind="([^"]+)"\]"#).unwrap());
static PROTODATA_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[protodata=[^\]]+\]").unwrap());
static TEXTLINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\[textlink="([^"]*)"\s+link="([^"]+)"\]"#).unwrap());
static BBCODE_COLOR_OPEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[color=([^\]]+)\]").unwrap());
static BBCODE_STRIP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\[/?[a-zA-Z0-9_=#"'\s-]+\]"#).unwrap());
static STRAY_XML_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"</?(?:Document|Box|Table|ColorBox|Guide[A-Za-z]+|CommandButton)\b").unwrap()
});
static PARA_SPLIT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n[ \t]*\n+").unwrap());
static LEAD_NL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([ \t]*\n)+").unwrap());
static TRAIL_NL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\n[ \t]*)+$").unwrap());

const BBCODE_SIMPLE_TAGS: &[&str] = &["bold", "italic", "bolditalic"];
const TRANSLATABLE_SERVERINFO_TXT: &[&str] = &["Intro.txt", "Gameplay.txt", "Sandbox.txt"];

fn translatable_xml_attrs(tag_name: &str) -> Option<&'static [&'static str]> {
    match tag_name {
        "GuideEntityEmbed" => Some(&["Caption"]),
        "CommandButton" => Some(&["Text"]),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct GuideSegment {
    pub key: String,
    pub attr: String,
    pub source_text: String,
    #[allow(dead_code)]
    pub indent: String,
    pub context: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
enum Piece {
    Raw(String),
    TextSeg {
        raw: String,
        seg_key: String,
        seg_attr: String,
        indent: String,
    },
    AttrSeg {
        raw: String,
        seg_key: String,
        seg_attr: String,
        quote: char,
    },
}

fn has_translatable_text(text: &str) -> bool {
    let s1 = PROTODATA_RE.replace_all(text, "");
    let s2 = KEYBIND_RE.replace_all(&s1, "");
    let s3 = BBCODE_STRIP_RE.replace_all(&s2, "");
    HAS_LETTER_RE.is_match(&s3)
}

fn dedent_block(block: &str) -> (String, String) {
    let lines: Vec<&str> = block.split('\n').collect();
    let non_empty: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|ln| !ln.trim().is_empty())
        .collect();
    if non_empty.is_empty() {
        return (String::new(), String::new());
    }

    let prefixes: Vec<&str> = non_empty
        .iter()
        .map(|ln| {
            let trimmed = ln.trim_start_matches([' ', '\t']);
            &ln[..ln.len() - trimmed.len()]
        })
        .collect();

    let mut common = prefixes[0].to_string();
    for p in &prefixes[1..] {
        while !common.is_empty() && !p.starts_with(&common) {
            common.pop();
        }
    }

    let cleaned: Vec<&str> = lines
        .iter()
        .map(|ln| ln.strip_prefix(&common).unwrap_or(ln))
        .collect();
    let joined = cleaned.join("\n");
    let clean_text = joined.trim_end_matches(['\r', '\n']).to_string();
    (common, clean_text)
}

fn reindent_block(translated: &str, indent: &str) -> String {
    if indent.is_empty() {
        return translated.to_string();
    }
    translated
        .split('\n')
        .map(|ln| {
            if ln.trim().is_empty() {
                String::new()
            } else {
                format!("{indent}{ln}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn split_long_paragraph(block: &str, max_chars: usize) -> Vec<String> {
    if block.chars().count() <= max_chars {
        return vec![block.to_string()];
    }
    let mut chunks = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut cur_len = 0usize;
    for ln in block.split('\n') {
        let ln_len = ln.chars().count();
        if !cur.is_empty() && cur_len + ln_len + 1 > max_chars {
            chunks.push(cur.join("\n"));
            cur = vec![ln];
            cur_len = ln_len;
        } else {
            cur.push(ln);
            cur_len += ln_len + 1;
        }
    }
    if !cur.is_empty() {
        chunks.push(cur.join("\n"));
    }
    chunks
}

fn parse_text_chunk(
    raw_text: &str,
    pieces: &mut Vec<Piece>,
    segments: &mut Vec<GuideSegment>,
    seg_counter: &mut usize,
    file_title: &str,
    max_block_chars: usize,
) {
    if raw_text.trim().is_empty() {
        pieces.push(Piece::Raw(raw_text.to_string()));
        return;
    }

    // Split preserving delimiters matching Python `re.split(r"(\n[ \t]*\n+)", raw_text)`
    let mut parts: Vec<&str> = Vec::new();
    let mut last = 0usize;
    for m in PARA_SPLIT_RE.find_iter(raw_text) {
        if m.start() > last {
            parts.push(&raw_text[last..m.start()]);
        }
        parts.push(m.as_str());
        last = m.end();
    }
    if last < raw_text.len() {
        parts.push(&raw_text[last..]);
    }

    for part in parts {
        if part.is_empty() {
            continue;
        }
        if part.trim().is_empty() {
            pieces.push(Piece::Raw(part.to_string()));
            continue;
        }

        let lead_nl = LEAD_NL_RE.find(part).map(|m| m.as_str()).unwrap_or("");
        let rest = &part[lead_nl.len()..];
        let trail_nl = TRAIL_NL_RE.find(rest).map(|m| m.as_str()).unwrap_or("");
        let core = &rest[..rest.len() - trail_nl.len()];

        if !lead_nl.is_empty() {
            pieces.push(Piece::Raw(lead_nl.to_string()));
        }

        let sub_blocks = split_long_paragraph(core, max_block_chars);
        for (idx, sub) in sub_blocks.iter().enumerate() {
            if idx > 0 {
                pieces.push(Piece::Raw("\n".to_string()));
            }
            let (indent, clean) = dedent_block(sub);
            if clean.trim().is_empty() || !has_translatable_text(&clean) {
                pieces.push(Piece::Raw(sub.clone()));
                continue;
            }

            *seg_counter += 1;
            let key = format!("seg-{:04}", *seg_counter);
            let mut ctx = BTreeMap::new();
            ctx.insert("guide".to_string(), file_title.to_string());
            let stripped_clean = clean.trim_start();
            let elem = if HEADING_PREFIX_RE.is_match(stripped_clean) {
                "heading"
            } else if stripped_clean.starts_with("- ") {
                "list"
            } else {
                "paragraph"
            };
            ctx.insert("element".to_string(), elem.to_string());

            segments.push(GuideSegment {
                key: key.clone(),
                attr: String::new(),
                source_text: clean,
                indent: indent.clone(),
                context: ctx,
            });
            pieces.push(Piece::TextSeg {
                raw: sub.clone(),
                seg_key: key,
                seg_attr: String::new(),
                indent,
            });
        }

        if !trail_nl.is_empty() {
            pieces.push(Piece::Raw(trail_nl.to_string()));
        }
    }
}

/// Scan XML attributes `Name="Value"` or `Name='Value'` without needing regex backreferences.
/// Returns `(attr_name, quote_char, val_start, val_end)`.
fn scan_xml_attrs(tag_raw: &str) -> Vec<(String, char, usize, usize)> {
    let mut results = Vec::new();
    let bytes = tag_raw.as_bytes();
    let len = bytes.len();
    // Skip leading '<' and tag name
    let mut i = 1usize;
    while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/' {
        i += 1;
    }

    while i < len {
        // Skip whitespace
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] == b'>' || bytes[i] == b'/' {
            break;
        }
        if !bytes[i].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let name_start = i;
        while i < len
            && (bytes[i].is_ascii_alphanumeric()
                || matches!(bytes[i], b'_' | b':' | b'-'))
        {
            i += 1;
        }
        let name_end = i;
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            continue;
        }
        i += 1; // skip '='
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || (bytes[i] != b'"' && bytes[i] != b'\'') {
            continue;
        }
        let quote = bytes[i] as char;
        i += 1;
        let val_start = i;
        while i < len && bytes[i] != quote as u8 {
            i += 1;
        }
        if i >= len {
            break;
        }
        let val_end = i;
        i += 1; // skip closing quote
        results.push((
            tag_raw[name_start..name_end].to_string(),
            quote,
            val_start,
            val_end,
        ));
    }

    results
}

fn parse_xml_tag(
    tag_raw: &str,
    pieces: &mut Vec<Piece>,
    segments: &mut Vec<GuideSegment>,
    attr_counter: &mut usize,
    file_title: &str,
) {
    let Some(m) = TAG_HEAD_RE.captures(tag_raw) else {
        pieces.push(Piece::Raw(tag_raw.to_string()));
        return;
    };
    let tag_name = &m[1];
    let Some(allowed_attrs) = translatable_xml_attrs(tag_name) else {
        pieces.push(Piece::Raw(tag_raw.to_string()));
        return;
    };

    let entity_hint = ENTITY_ATTR_RE
        .captures(tag_raw)
        .map(|c| c[1].to_string())
        .unwrap_or_default();

    let mut cursor = 0usize;
    for (attr_name, quote, val_start, val_end) in scan_xml_attrs(tag_raw) {
        if !allowed_attrs.contains(&attr_name.as_str()) {
            continue;
        }
        let val = &tag_raw[val_start..val_end];
        if val.trim().is_empty() || !has_translatable_text(val) {
            continue;
        }

        pieces.push(Piece::Raw(tag_raw[cursor..val_start].to_string()));

        *attr_counter += 1;
        let key = format!("attr-{:04}", *attr_counter);
        let attr_lower = attr_name.to_lowercase();
        let mut ctx = BTreeMap::new();
        ctx.insert("guide".to_string(), file_title.to_string());
        ctx.insert("xml_tag".to_string(), tag_name.to_string());
        ctx.insert("xml_attr".to_string(), attr_name);
        if !entity_hint.is_empty() {
            ctx.insert("entity".to_string(), entity_hint.clone());
        }

        segments.push(GuideSegment {
            key: key.clone(),
            attr: attr_lower.clone(),
            source_text: val.to_string(),
            indent: String::new(),
            context: ctx,
        });
        pieces.push(Piece::AttrSeg {
            raw: val.to_string(),
            seg_key: key,
            seg_attr: attr_lower,
            quote,
        });
        cursor = val_end;
    }

    if cursor < tag_raw.len() {
        pieces.push(Piece::Raw(tag_raw[cursor..].to_string()));
    }
}

#[derive(Debug, Clone)]
pub struct ParsedGuideFile {
    pub segments: Vec<GuideSegment>,
    pieces: Vec<Piece>,
}

impl ParsedGuideFile {
    pub fn render(&self, translations: &HashMap<(String, String), String>) -> String {
        let mut out = String::new();
        for p in &self.pieces {
            match p {
                Piece::Raw(s) => out.push_str(s),
                Piece::TextSeg {
                    raw,
                    seg_key,
                    seg_attr,
                    indent,
                } => {
                    if let Some(tr) = translations.get(&(seg_key.clone(), seg_attr.clone())) {
                        out.push_str(&reindent_block(tr.trim_matches(['\r', '\n']), indent));
                    } else {
                        out.push_str(raw);
                    }
                }
                Piece::AttrSeg {
                    raw,
                    seg_key,
                    seg_attr,
                    quote,
                } => {
                    if let Some(tr) = translations.get(&(seg_key.clone(), seg_attr.clone())) {
                        let mut safe = tr.lines().collect::<Vec<_>>().join(" ").trim().to_string();
                        if *quote == '"' {
                            safe = safe.replace('"', "&quot;");
                        } else if *quote == '\'' {
                            safe = safe.replace('\'', "&apos;");
                        }
                        out.push_str(&safe);
                    } else {
                        out.push_str(raw);
                    }
                }
            }
        }
        out
    }
}

pub fn parse_guidebook_content(text: &str, is_xml: bool, file_title: &str) -> ParsedGuideFile {
    let normalized = text.replace("\r\n", "\n");
    let mut pieces = Vec::new();
    let mut segments = Vec::new();
    let mut seg_counter = 0usize;
    let mut attr_counter = 0usize;

    if !is_xml {
        parse_text_chunk(
            &normalized,
            &mut pieces,
            &mut segments,
            &mut seg_counter,
            file_title,
            1400,
        );
        return ParsedGuideFile { segments, pieces };
    }

    let mut cursor = 0usize;
    for m in XML_TOKEN_RE.find_iter(&normalized) {
        if m.start() > cursor {
            parse_text_chunk(
                &normalized[cursor..m.start()],
                &mut pieces,
                &mut segments,
                &mut seg_counter,
                file_title,
                1400,
            );
        }
        let tok = m.as_str();
        if tok.starts_with("<!--") {
            pieces.push(Piece::Raw(tok.to_string()));
        } else {
            parse_xml_tag(
                tok,
                &mut pieces,
                &mut segments,
                &mut attr_counter,
                file_title,
            );
        }
        cursor = m.end();
    }

    if cursor < normalized.len() {
        parse_text_chunk(
            &normalized[cursor..],
            &mut pieces,
            &mut segments,
            &mut seg_counter,
            file_title,
            1400,
        );
    }

    ParsedGuideFile { segments, pieces }
}

pub fn parse_guidebook_file(path: &Path) -> Result<ParsedGuideFile> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read guidebook {}", path.display()))?;
    let text = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let is_xml = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("xml"))
        .unwrap_or(false);
    let file_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    Ok(parse_guidebook_content(text, is_xml, file_title))
}

pub fn iter_server_info_files(server_info_root: &Path) -> Vec<PathBuf> {
    if !server_info_root.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = WalkDir::new(server_info_root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if ext == "xml" {
                return true;
            }
            if ext == "txt" {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                return TRANSLATABLE_SERVERINFO_TXT.contains(&name)
                    && p.parent() == Some(server_info_root);
            }
            false
        })
        .collect();
    files.sort();
    files
}

pub fn validate_guidebook_translation(
    source: &str,
    translated: &str,
    is_attr: bool,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let tr = translated.trim();
    if tr.is_empty() {
        return vec!["Empty guidebook translation.".to_string()];
    }

    if is_attr {
        if tr.contains('\n') {
            warnings.push("XML attribute translation must be single-line.".to_string());
        }
        if tr.contains('<') || tr.contains('>') {
            warnings.push(
                "XML attribute translation contains raw `<` or `>` characters.".to_string(),
            );
        }
        return warnings;
    }

    // 1. Stray XML tags
    if STRAY_XML_TAG_RE.is_match(tr) {
        warnings.push(
            "Translation introduced raw XML layout tags (`<Box>`, `<GuideEntityEmbed>`, etc.) inside a text block."
                .to_string(),
        );
    }

    // 2. Keybinds
    let mut src_kb: Vec<String> = KEYBIND_RE
        .captures_iter(source)
        .map(|c| c[1].to_string())
        .collect();
    let mut tr_kb: Vec<String> = KEYBIND_RE
        .captures_iter(tr)
        .map(|c| c[1].to_string())
        .collect();
    src_kb.sort();
    tr_kb.sort();
    if src_kb != tr_kb {
        warnings.push(format!(
            "Mismatch in [keybind=...] tags: expected {:?}, got {:?}.",
            src_kb, tr_kb
        ));
    }

    // 3. Protodata
    let mut src_pd: Vec<String> = PROTODATA_RE
        .find_iter(source)
        .map(|m| m.as_str().to_string())
        .collect();
    let mut tr_pd: Vec<String> = PROTODATA_RE
        .find_iter(tr)
        .map(|m| m.as_str().to_string())
        .collect();
    src_pd.sort();
    tr_pd.sort();
    if src_pd != tr_pd {
        warnings.push(format!(
            "Mismatch in [protodata=...] tags: expected {}, got {}.",
            src_pd.len(),
            tr_pd.len()
        ));
    }

    // 4. Textlink targets
    let mut src_links: Vec<String> = TEXTLINK_RE
        .captures_iter(source)
        .map(|c| c[2].to_string())
        .collect();
    let mut tr_links: Vec<String> = TEXTLINK_RE
        .captures_iter(tr)
        .map(|c| c[2].to_string())
        .collect();
    src_links.sort();
    tr_links.sort();
    if src_links != tr_links {
        warnings.push(format!(
            "Mismatch in [textlink=\"...\" link=\"...\"] targets: expected {:?}, got {:?}.",
            src_links, tr_links
        ));
    }

    // 5. Balanced [color=...] and simple BBCode tags
    let src_color_open = BBCODE_COLOR_OPEN_RE.find_iter(source).count();
    let src_color_close = source.matches("[/color]").count();
    let tr_color_open = BBCODE_COLOR_OPEN_RE.find_iter(tr).count();
    let tr_color_close = tr.matches("[/color]").count();
    if src_color_open == src_color_close && tr_color_open != tr_color_close {
        warnings.push(format!(
            "Unbalanced [color] tags ({tr_color_open} open vs {tr_color_close} close)."
        ));
    } else if src_color_open > 0 && tr_color_open == 0 {
        warnings.push(format!(
            "All {src_color_open} [color=...] tags from source were dropped."
        ));
    }

    for tag in BBCODE_SIMPLE_TAGS {
        let open_pat = format!("[{tag}]");
        let close_pat = format!("[/{tag}]");
        let so = source.matches(&open_pat).count();
        let sc = source.matches(&close_pat).count();
        let to = tr.matches(&open_pat).count();
        let tc = tr.matches(&close_pat).count();
        if so == sc && to != tc {
            warnings.push(format!(
                "Unbalanced [{tag}] tags ({to} open vs {tc} close)."
            ));
        }
    }

    // 6. Markdown heading level preservation on single-line headings
    let src_trim = source.trim();
    if !src_trim.contains('\n') {
        if let Some(src_h) = HEADING_PREFIX_RE.captures(src_trim) {
            let tr_h = HEADING_PREFIX_RE.captures(tr);
            if tr_h.map(|c| c[1].to_string()).as_deref() != Some(&src_h[1]) {
                warnings.push(format!(
                    "Heading prefix `{} ` was changed or removed.",
                    &src_h[1]
                ));
            }
        }
    }

    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guidebook_roundtrip_and_attrs() {
        let xml = "<Document>\n  # Title\n  <GuideEntityEmbed Entity=\"Wrench\" Caption=\"A wrench\"/>\n  Hello & Welcome!\n</Document>\n";
        let parsed = parse_guidebook_content(xml, true, "Test");
        assert_eq!(parsed.segments.len(), 3);
        assert_eq!(parsed.segments[1].attr, "caption");
        assert_eq!(parsed.segments[1].source_text, "A wrench");

        // Identity render with empty map must match verbatim
        assert_eq!(parsed.render(&HashMap::new()), xml);

        let mut tr = HashMap::new();
        tr.insert(("attr-0001".to_string(), "caption".to_string()), "Гаечный \"ключ\"".to_string());
        let rendered = parsed.render(&tr);
        assert!(rendered.contains("Caption=\"Гаечный &quot;ключ&quot;\""));
    }
}
