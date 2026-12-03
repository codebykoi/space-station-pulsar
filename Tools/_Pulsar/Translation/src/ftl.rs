//! Fluent (.ftl) parser, serializer, normalizer, and syntax validator tailored for SS14.
//!
//! Uses Mozilla's official `fluent-syntax` AST parser alongside SS14-specific checks
//! (BBCode tags, term `$var` args, select expressions, English-only functions).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use regex::Regex;

static ENTRY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(-?[A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$").unwrap());
static ATTR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t]+\.([A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$").unwrap());
static PURE_REF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\{\s*(-?[A-Za-z][A-Za-z0-9_-]*(?:\.[A-Za-z][A-Za-z0-9_-]*)?)\s*\}$").unwrap()
});
static VAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$([A-Za-z][A-Za-z0-9_-]*)").unwrap());
static TERM_REF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\s*(-[A-Za-z][A-Za-z0-9_-]*(?:\.[A-Za-z][A-Za-z0-9_-]*)?)\s*\}").unwrap()
});
static TERM_CALL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(-[A-Za-z][A-Za-z0-9_-]*(?:\.[A-Za-z][A-Za-z0-9_-]*)?\s*\([^)]*\))").unwrap()
});
static NAMED_VAR_ARG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\b[A-Za-z][A-Za-z0-9_-]*\s*:\s*)\$[A-Za-z][A-Za-z0-9_-]*").unwrap()
});
static FLUENT_ESCAPED_LBRACKET_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\{\s*"\["\s*\}"#).unwrap());
static BBCODE_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[(/?)([a-zA-Z][a-zA-Z0-9_-]*)(?:\s*=\s*(?:\{[^}]*\}|[^\]]*?)|\s+[^\]]*?)?(/?)\]")
        .unwrap()
});
static FUNC_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b([A-Z][A-Z0-9_-]*)\s*\(").unwrap());
static VARIANT_MARKER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\*?\[[A-Za-z0-9_.-]+\])").unwrap());

const SS14_BBCODE_PAIRED_TAGS: &[&str] = &[
    "bold",
    "bolditalic",
    "italic",
    "color",
    "font",
    "head",
    "mono",
    "cmdlink",
    "textlink",
    "scramble",
    "bubbleheader",
    "bubblecontent",
];

const SS14_BBCODE_SELF_CLOSING_TAGS: &[&str] = &["bullet", "keybind", "protodata"];

const ENGLISH_ONLY_FUNCS: &[&str] = &[
    "CONJUGATE-BE",
    "CONJUGATE-HAVE",
    "CONJUGATE-BASIC",
    "MAKEPLURAL",
    "MANY",
    "INDEFINITE",
];

pub fn has_strict_fluent_parser() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FtlNodeKind {
    Blank,
    Comment,
    Entry,
}

#[derive(Debug, Clone)]
pub struct FtlNode {
    pub kind: FtlNodeKind,
    pub text: String,
    pub key: String,
    pub is_term: bool,
    pub value: Option<String>,
    pub attributes: IndexMap<String, String>,
    pub leading_comments: Vec<String>,
    #[allow(dead_code)]
    pub line_number: usize,
}

#[derive(Debug, Clone, Default)]
pub struct FtlDocument {
    pub nodes: Vec<FtlNode>,
}

impl FtlDocument {
    pub fn entries(&self) -> Vec<&FtlNode> {
        self.nodes
            .iter()
            .filter(|n| n.kind == FtlNodeKind::Entry)
            .collect()
    }

    pub fn entry_map(&self) -> HashMap<String, &FtlNode> {
        self.nodes
            .iter()
            .filter(|n| n.kind == FtlNodeKind::Entry)
            .map(|n| (n.key.clone(), n))
            .collect()
    }
}

/// Return true if value is purely a Fluent message/attribute reference like `{ ent-Foo.desc }`.
pub fn is_pure_fluent_reference(value: &str) -> bool {
    PURE_REF_RE.is_match(value.trim())
}

fn clean_multiline_block(first_part: &str, cont_lines: &[String]) -> String {
    if cont_lines.is_empty() {
        return first_part.trim().to_string();
    }

    let min_indent = cont_lines
        .iter()
        .filter(|ln| !ln.trim().is_empty())
        .map(|ln| ln.len() - ln.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);

    let dedented: Vec<String> = cont_lines
        .iter()
        .map(|ln| {
            if ln.len() >= min_indent && ln.as_bytes()[..min_indent].iter().all(|&b| b == b' ') {
                ln[min_indent..].to_string()
            } else if ln.len() >= min_indent {
                let lead = ln.len() - ln.trim_start_matches(' ').len();
                ln[lead.min(min_indent)..].to_string()
            } else {
                String::new()
            }
        })
        .collect();

    let first = first_part.trim();
    let mut lines = Vec::new();
    if !first.is_empty() {
        lines.push(first.to_string());
    }
    lines.extend(dedented);

    while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n")
}

fn is_inside_open_braces(first: &str, cont: &[String]) -> bool {
    let mut depth: i32 = 0;
    let mut in_str = false;
    let mut esc = false;

    for part in std::iter::once(first).chain(cont.iter().map(|s| s.as_str())) {
        for ch in part.chars() {
            if esc {
                esc = false;
                continue;
            }
            if in_str {
                if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    in_str = false;
                }
                continue;
            }
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth = (depth - 1).max(0);
            } else if ch == '"' && depth > 0 {
                in_str = true;
            }
        }
    }
    depth > 0
}

pub fn parse_ftl(content: &str) -> FtlDocument {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }

    let mut doc = FtlDocument::default();
    let mut pending_comments: Vec<String> = Vec::new();
    let mut section_comments: Vec<String> = Vec::new();
    let mut i = 0usize;
    let total = lines.len();

    while i < total {
        let line = lines[i];
        let stripped = line.trim();

        if stripped.is_empty() {
            doc.nodes.push(FtlNode {
                kind: FtlNodeKind::Blank,
                text: String::new(),
                key: String::new(),
                is_term: false,
                value: None,
                attributes: IndexMap::new(),
                leading_comments: Vec::new(),
                line_number: i + 1,
            });
            pending_comments.clear();
            i += 1;
            continue;
        }

        if stripped.starts_with('#') {
            doc.nodes.push(FtlNode {
                kind: FtlNodeKind::Comment,
                text: line.to_string(),
                key: String::new(),
                is_term: false,
                value: None,
                attributes: IndexMap::new(),
                leading_comments: Vec::new(),
                line_number: i + 1,
            });
            let comment_body = stripped.trim_start_matches('#').trim().to_string();
            if stripped.starts_with("##") {
                section_comments = if comment_body.is_empty() {
                    Vec::new()
                } else {
                    vec![comment_body]
                };
            } else if !comment_body.is_empty() {
                pending_comments.push(comment_body);
            }
            i += 1;
            continue;
        }

        let Some(m) = ENTRY_RE.captures(line) else {
            doc.nodes.push(FtlNode {
                kind: FtlNodeKind::Comment,
                text: line.to_string(),
                key: String::new(),
                is_term: false,
                value: None,
                attributes: IndexMap::new(),
                leading_comments: Vec::new(),
                line_number: i + 1,
            });
            i += 1;
            continue;
        };

        let key = m[1].to_string();
        let first_val = m[2].to_string();
        let start_line = i + 1;
        i += 1;

        let mut val_cont: Vec<String> = Vec::new();
        let mut attributes: IndexMap<String, String> = IndexMap::new();
        let mut current_attr: Option<String> = None;
        let mut current_attr_first = String::new();
        let mut current_attr_cont: Vec<String> = Vec::new();

        let flush_attr = |current_attr: &mut Option<String>,
                          current_attr_first: &mut String,
                          current_attr_cont: &mut Vec<String>,
                          attributes: &mut IndexMap<String, String>| {
            if let Some(aname) = current_attr.take() {
                attributes.insert(
                    aname,
                    clean_multiline_block(current_attr_first, current_attr_cont),
                );
                current_attr_first.clear();
                current_attr_cont.clear();
            }
        };

        while i < total {
            let nxt = lines[i];
            let nxt_stripped = nxt.trim();

            let inside_braces = if current_attr.is_some() {
                is_inside_open_braces(&current_attr_first, &current_attr_cont)
            } else {
                is_inside_open_braces(&first_val, &val_cont)
            };

            if nxt_stripped.is_empty() {
                let mut look = i + 1;
                while look < total && lines[look].trim().is_empty() {
                    look += 1;
                }
                if look < total {
                    let look_line = lines[look];
                    let look_stripped = look_line.trim();
                    if look_line.starts_with(' ')
                        || look_line.starts_with('\t')
                        || (inside_braces
                            && !look_stripped.starts_with('#')
                            && !ENTRY_RE.is_match(look_line))
                    {
                        if current_attr.is_some() {
                            current_attr_cont.push(String::new());
                        } else {
                            val_cont.push(String::new());
                        }
                        i += 1;
                        continue;
                    }
                }
                break;
            }

            if nxt.starts_with(' ') || nxt.starts_with('\t') {
                if !inside_braces {
                    if let Some(am) = ATTR_RE.captures(nxt) {
                        flush_attr(
                            &mut current_attr,
                            &mut current_attr_first,
                            &mut current_attr_cont,
                            &mut attributes,
                        );
                        current_attr = Some(am[1].to_string());
                        current_attr_first = am[2].to_string();
                        current_attr_cont.clear();
                        i += 1;
                        continue;
                    }
                }
                if current_attr.is_some() {
                    current_attr_cont.push(nxt.to_string());
                } else {
                    val_cont.push(nxt.to_string());
                }
                i += 1;
                continue;
            }

            if inside_braces && !nxt_stripped.starts_with('#') && !ENTRY_RE.is_match(nxt) {
                if current_attr.is_some() {
                    current_attr_cont.push(nxt.to_string());
                } else {
                    val_cont.push(nxt.to_string());
                }
                i += 1;
                continue;
            }

            let active_empty = if current_attr.is_some() {
                current_attr_first.trim().is_empty() && current_attr_cont.is_empty()
            } else {
                first_val.trim().is_empty() && val_cont.is_empty()
            };
            if !inside_braces && nxt.starts_with('{') && active_empty {
                if current_attr.is_some() {
                    current_attr_cont.push(nxt.to_string());
                } else {
                    val_cont.push(nxt.to_string());
                }
                i += 1;
                continue;
            }

            break;
        }

        flush_attr(
            &mut current_attr,
            &mut current_attr_first,
            &mut current_attr_cont,
            &mut attributes,
        );

        let value_str = clean_multiline_block(&first_val, &val_cont);
        let value = if !value_str.is_empty() || attributes.is_empty() {
            Some(value_str)
        } else {
            None
        };

        let mut entry_comments = section_comments.clone();
        entry_comments.append(&mut pending_comments);

        let is_term = key.starts_with('-');
        doc.nodes.push(FtlNode {
            kind: FtlNodeKind::Entry,
            text: String::new(),
            key,
            is_term,
            value,
            attributes,
            leading_comments: entry_comments,
            line_number: start_line,
        });
    }

    doc
}

pub fn parse_ftl_file(path: &Path) -> Result<FtlDocument> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read FTL file {}", path.display()))?;
    let text = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    Ok(parse_ftl(text))
}

fn escape_continuation_line(line: &str, brace_depth: i32) -> String {
    if brace_depth > 0 || line.is_empty() {
        return line.to_string();
    }
    let stripped = line.trim_start_matches(' ');
    if stripped.is_empty() {
        return line.to_string();
    }
    let lead_spaces = line.len() - stripped.len();
    let mut chars = stripped.chars();
    if let Some(first_ch) = chars.next() {
        if matches!(first_ch, '[' | '*' | '.') {
            return format!("{}{{\"{}\"}}{}", " ".repeat(lead_spaces), first_ch, chars.as_str());
        }
    }
    line.to_string()
}

fn advance_brace_depth(line: &str, mut depth: i32) -> i32 {
    let mut in_str = false;
    let mut esc = false;
    for ch in line.chars() {
        if esc {
            esc = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth = (depth - 1).max(0);
        } else if ch == '"' && depth > 0 {
            in_str = true;
        }
    }
    depth
}

pub fn format_ftl_entry(
    key: &str,
    value: Option<&str>,
    attributes: Option<&IndexMap<String, String>>,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    match value {
        None => lines.push(format!("{key} =")),
        Some(v) => {
            let norm = v.replace("\r\n", "\n");
            let val_lines: Vec<&str> = norm.split('\n').collect();
            if val_lines.len() == 1 {
                let single = val_lines[0];
                if single.is_empty() {
                    lines.push(format!("{key} ="));
                } else {
                    lines.push(format!("{key} = {single}"));
                }
            } else {
                let first = val_lines[0];
                let first_trim = first.trim_start();
                let inline_first = first.contains("->")
                    || first_trim.starts_with('[')
                    || first_trim.starts_with('*')
                    || first_trim.starts_with('.');
                if inline_first {
                    lines.push(format!("{key} = {first}"));
                    let mut depth = advance_brace_depth(first, 0);
                    for sub in &val_lines[1..] {
                        let safe_sub = if !sub.is_empty() {
                            escape_continuation_line(sub, depth)
                        } else {
                            String::new()
                        };
                        lines.push(if !safe_sub.is_empty() {
                            format!("    {safe_sub}")
                        } else {
                            String::new()
                        });
                        depth = advance_brace_depth(sub, depth);
                    }
                } else {
                    lines.push(format!("{key} ="));
                    let mut depth = 0;
                    for sub in &val_lines {
                        let safe_sub = if !sub.is_empty() {
                            escape_continuation_line(sub, depth)
                        } else {
                            String::new()
                        };
                        lines.push(if !safe_sub.is_empty() {
                            format!("    {safe_sub}")
                        } else {
                            String::new()
                        });
                        depth = advance_brace_depth(sub, depth);
                    }
                }
            }
        }
    }

    if let Some(attrs) = attributes {
        for (attr_name, attr_val) in attrs {
            let norm = attr_val.replace("\r\n", "\n");
            let a_lines: Vec<&str> = norm.split('\n').collect();
            if a_lines.len() == 1 {
                let single = a_lines[0];
                if single.is_empty() {
                    lines.push(format!("    .{attr_name} ="));
                } else {
                    lines.push(format!("    .{attr_name} = {single}"));
                }
            } else {
                let first = a_lines[0];
                let first_trim = first.trim_start();
                let inline_first = first.contains("->")
                    || first_trim.starts_with('[')
                    || first_trim.starts_with('*')
                    || first_trim.starts_with('.');
                if inline_first {
                    lines.push(format!("    .{attr_name} = {first}"));
                    let mut depth = advance_brace_depth(first, 0);
                    for sub in &a_lines[1..] {
                        let safe_sub = if !sub.is_empty() {
                            escape_continuation_line(sub, depth)
                        } else {
                            String::new()
                        };
                        lines.push(if !safe_sub.is_empty() {
                            format!("        {safe_sub}")
                        } else {
                            String::new()
                        });
                        depth = advance_brace_depth(sub, depth);
                    }
                } else {
                    lines.push(format!("    .{attr_name} ="));
                    let mut depth = 0;
                    for sub in &a_lines {
                        let safe_sub = if !sub.is_empty() {
                            escape_continuation_line(sub, depth)
                        } else {
                            String::new()
                        };
                        lines.push(if !safe_sub.is_empty() {
                            format!("        {safe_sub}")
                        } else {
                            String::new()
                        });
                        depth = advance_brace_depth(sub, depth);
                    }
                }
            }
        }
    }

    lines.join("\n")
}

pub fn serialize_ftl(doc: &FtlDocument) -> String {
    let mut out: Vec<String> = Vec::with_capacity(doc.nodes.len());
    for node in &doc.nodes {
        match node.kind {
            FtlNodeKind::Blank => out.push(String::new()),
            FtlNodeKind::Comment => out.push(node.text.clone()),
            FtlNodeKind::Entry => {
                out.push(format_ftl_entry(
                    &node.key,
                    node.value.as_deref(),
                    Some(&node.attributes),
                ));
            }
        }
    }
    let text = out.join("\n");
    let trimmed = text.trim_end_matches('\n');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\n")
    }
}

fn extract_brace_balance(text: &str) -> (bool, i32) {
    let mut depth: i32 = 0;
    let mut in_str = false;
    let mut esc = false;
    for ch in text.chars() {
        if esc {
            esc = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth < 0 {
                return (false, depth);
            }
        } else if ch == '"' && depth > 0 {
            in_str = true;
        }
    }
    (depth == 0 && !in_str, depth)
}

fn format_select_block(block: &str) -> String {
    let Some(arrow_idx) = block.find("->") else {
        return block.to_string();
    };
    let header = block[..arrow_idx + 2].trim_end();
    if block.len() <= arrow_idx + 3 {
        return block.to_string();
    }
    let inner = block[arrow_idx + 2..block.len() - 1].trim();
    if inner.is_empty() {
        return block.to_string();
    }

    let mut depth: i32 = 0;
    let mut in_str = false;
    let mut esc = false;
    let mut markers: Vec<(usize, usize, String)> = Vec::new();

    let mut iter = inner.char_indices().peekable();
    while let Some((i, ch)) = iter.next() {
        if esc {
            esc = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if ch == '{' {
            depth += 1;
            continue;
        }
        if ch == '}' {
            depth = (depth - 1).max(0);
            continue;
        }
        if ch == '"' && depth > 0 {
            in_str = true;
            continue;
        }
        if depth == 0 && (ch == '[' || (ch == '*' && inner[i + 1..].starts_with('['))) {
            if let Some(m) = VARIANT_MARKER_RE.find(&inner[i..]) {
                let tag = m.as_str().to_string();
                let tag_name = tag
                    .trim_start_matches('*')
                    .trim_matches(|c| c == '[' || c == ']')
                    .to_lowercase();
                if !SS14_BBCODE_PAIRED_TAGS.contains(&tag_name.as_str())
                    && !SS14_BBCODE_SELF_CLOSING_TAGS.contains(&tag_name.as_str())
                {
                    let end = i + m.end();
                    markers.push((i, end, tag));
                    while let Some(&(next_i, _)) = iter.peek() {
                        if next_i < end {
                            iter.next();
                        } else {
                            break;
                        }
                    }
                }
            }
        }
    }

    if markers.is_empty() {
        return block.to_string();
    }

    let mut lines = vec![header.to_string()];
    for (idx, (_, end, tag)) in markers.iter().enumerate() {
        let next_start = if idx + 1 < markers.len() {
            markers[idx + 1].0
        } else {
            inner.len()
        };
        let val = inner[*end..next_start].trim();
        let indent = if tag.starts_with('*') { "   " } else { "    " };
        if val.is_empty() {
            lines.push(format!("{indent}{tag}"));
        } else {
            lines.push(format!("{indent}{tag} {val}"));
        }
    }
    lines.push("}".to_string());
    lines.join("\n")
}

/// Deterministically expand inline single-line Fluent select expressions into valid multiline syntax.
pub fn normalize_fluent_select_layout(translation: &str) -> String {
    if translation.is_empty() || !translation.contains("->") {
        return translation.to_string();
    }

    let before_errs = validate_with_mozilla_fluent(translation);
    if before_errs.is_empty() {
        return translation.to_string();
    }

    let mut out = String::with_capacity(translation.len() + 32);
    let mut iter = translation.char_indices().peekable();
    while let Some((i, ch)) = iter.next() {
        if ch != '{' {
            out.push(ch);
            continue;
        }
        let start = i;
        let mut depth: i32 = 1;
        let mut in_str = false;
        let mut esc = false;
        let mut end = translation.len();

        while let Some((j, c)) = iter.next() {
            if esc {
                esc = false;
            } else if in_str {
                if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
            } else if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    end = j + c.len_utf8();
                    break;
                }
            } else if c == '"' {
                in_str = true;
            }
        }
        let block = &translation[start..end];
        if block.contains("->") && block.ends_with('}') {
            out.push_str(&format_select_block(block));
        } else {
            out.push_str(block);
        }
    }

    let after_errs = validate_with_mozilla_fluent(&out);
    if after_errs.len() < before_errs.len() {
        out
    } else {
        translation.to_string()
    }
}

fn extract_ss14_bbcode_tags(text: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let normalized = FLUENT_ESCAPED_LBRACKET_RE.replace_all(text, "[");
    let mut paired_open = Vec::new();
    let mut paired_close = Vec::new();
    let mut self_closing = Vec::new();

    for caps in BBCODE_TAG_RE.captures_iter(&normalized) {
        let is_close = !caps[1].is_empty();
        let tag = caps[2].to_lowercase();
        let is_self = !caps[3].is_empty();
        if SS14_BBCODE_SELF_CLOSING_TAGS.contains(&tag.as_str()) {
            if !is_close {
                self_closing.push(tag);
            }
        } else if SS14_BBCODE_PAIRED_TAGS.contains(&tag.as_str()) {
            if is_close {
                paired_close.push(tag);
            } else if is_self {
                self_closing.push(tag);
            } else {
                paired_open.push(tag);
            }
        }
    }
    (paired_open, paired_close, self_closing)
}

fn relax_ss14_term_var_args(text: &str) -> String {
    if !text.contains('-') || !text.contains('(') {
        return text.to_string();
    }
    TERM_CALL_RE
        .replace_all(text, |caps: &regex::Captures| {
            NAMED_VAR_ARG_RE
                .replace_all(&caps[1], "${1}\"__ss14_var__\"")
                .into_owned()
        })
        .into_owned()
}

fn validate_with_mozilla_fluent(translation: &str) -> Vec<String> {
    let relaxed = relax_ss14_term_var_args(translation);
    let sample = format!("{}\n", format_ftl_entry("validation-check-msg", Some(&relaxed), None));
    let mut errors = Vec::new();

    match fluent_syntax::parser::parse(sample.as_str()) {
        Ok(res) => {
            if res.body.len() > 1 {
                errors.push(
                    "Fluent AST parsed translation as multiple top-level entries (check indentation/newlines)."
                        .to_string(),
                );
            }
        }
        Err((res, parse_errs)) => {
            if parse_errs.is_empty() {
                errors.push("Fluent AST parse error (Junk entry).".to_string());
            } else {
                for err in parse_errs {
                    errors.push(format!("Fluent AST error: {}", err.kind));
                }
            }
            if res.body.len() > 1 && errors.is_empty() {
                errors.push(
                    "Fluent AST parsed translation as multiple top-level entries (check indentation/newlines)."
                        .to_string(),
                );
            }
        }
    }
    errors
}

/// Validate a translated Fluent value against its source value.
/// Returns a list of human-readable warning/error strings (empty == valid).
pub fn validate_ftl_translation(source: &str, translation: &str, target_lang: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    let src = source.trim();
    let tr = translation.trim();

    if !src.is_empty() && tr.is_empty() {
        warnings.push("Translation is empty while source is non-empty.".to_string());
        return warnings;
    }

    // 1. Pure reference protection
    if is_pure_fluent_reference(src) {
        if tr != src {
            warnings.push(format!(
                "Pure Fluent reference was altered: expected '{src}', got '{tr}'."
            ));
        }
        return warnings;
    }

    // 2. Balanced `{` and `}`
    let (ok, _) = extract_brace_balance(translation);
    if !ok {
        warnings.push(
            "Unbalanced Fluent braces '{' / '}' or unclosed string literal inside placeable."
                .to_string(),
        );
    }

    // 3. Official Mozilla fluent-syntax AST check
    for ast_err in validate_with_mozilla_fluent(translation) {
        if !warnings.contains(&ast_err) {
            warnings.push(ast_err);
        }
    }

    // 4. Preserve `$variables`
    let src_vars: BTreeSet<String> = VAR_RE
        .captures_iter(source)
        .map(|c| c[1].to_string())
        .collect();
    let tr_vars: BTreeSet<String> = VAR_RE
        .captures_iter(translation)
        .map(|c| c[1].to_string())
        .collect();
    let missing_vars: Vec<String> = src_vars
        .difference(&tr_vars)
        .map(|v| format!("${v}"))
        .collect();
    let extra_vars: Vec<String> = tr_vars
        .difference(&src_vars)
        .map(|v| format!("${v}"))
        .collect();
    if !missing_vars.is_empty() {
        warnings.push(format!(
            "Missing Fluent variable(s): {}",
            missing_vars.join(", ")
        ));
    }
    if !extra_vars.is_empty() {
        warnings.push(format!(
            "Unexpected Fluent variable(s) not in source: {}",
            extra_vars.join(", ")
        ));
    }

    // 5. Preserve Fluent term references (`{ -term-name }`)
    let src_terms: BTreeSet<String> = TERM_REF_RE
        .captures_iter(source)
        .map(|c| c[1].to_string())
        .collect();
    if !src_terms.is_empty() {
        let tr_terms: BTreeSet<String> = TERM_REF_RE
            .captures_iter(translation)
            .map(|c| c[1].to_string())
            .collect();
        let missing_terms: Vec<String> = src_terms.difference(&tr_terms).cloned().collect();
        if !missing_terms.is_empty() {
            warnings.push(format!(
                "Missing Fluent term reference(s): {}",
                missing_terms.join(", ")
            ));
        }
    }

    // 6. Check select expressions (`->`) have a default variant `*[...]`
    if translation.contains("->") && !translation.contains("*[") {
        warnings.push("Fluent select expression ('->') is missing a default variant '*[...]'.".to_string());
    }

    // 7. Genuine SS14 BBCode markup tags
    let (src_open, src_close, mut src_self) = extract_ss14_bbcode_tags(source);
    let (tr_open, tr_close, mut tr_self) = extract_ss14_bbcode_tags(translation);

    let src_open_set: BTreeSet<&String> = src_open.iter().collect();
    let src_close_set: BTreeSet<&String> = src_close.iter().collect();
    let src_required_types: BTreeSet<String> = src_open_set
        .intersection(&src_close_set)
        .map(|s| (*s).clone())
        .collect();
    let src_required_open: Vec<String> = src_open
        .iter()
        .filter(|t| src_required_types.contains(*t))
        .cloned()
        .collect();
    let src_unclosed_only: BTreeSet<String> = src_open_set
        .difference(&src_close_set)
        .map(|s| (*s).clone())
        .collect();
    let tr_open_set: BTreeSet<String> = tr_open.iter().cloned().collect();
    let tr_has_unpaired_cli_only =
        tr_close.is_empty() && tr_open_set.is_subset(&src_unclosed_only);

    if !tr_has_unpaired_cli_only {
        let mut tr_open_sorted = tr_open.clone();
        let mut tr_close_sorted = tr_close.clone();
        tr_open_sorted.sort();
        tr_close_sorted.sort();
        if tr_open_sorted != tr_close_sorted {
            warnings.push(format!(
                "Unbalanced SS14 BBCode tags: opened={:?}, closed={:?}.",
                tr_open, tr_close
            ));
        } else {
            let src_open_types: BTreeSet<String> = src_open.iter().cloned().collect();
            let all_tag_types: BTreeSet<String> =
                src_open_types.union(&tr_open_set).cloned().collect();
            if source.contains("->") || translation.contains("->") {
                let missing_types: Vec<&String> =
                    src_required_types.difference(&tr_open_set).collect();
                let extra_types: Vec<&String> =
                    tr_open_set.difference(&src_open_types).collect();
                if !missing_types.is_empty() || !extra_types.is_empty() {
                    warnings.push(format!(
                        "SS14 BBCode tag types differ from source: source={:?}, translation={:?}.",
                        src_open_types, tr_open_set
                    ));
                }
            } else {
                let mut mismatch = false;
                for t in &all_tag_types {
                    let tr_cnt = tr_open.iter().filter(|x| *x == t).count();
                    let min_cnt = src_open
                        .iter()
                        .filter(|x| *x == t)
                        .count()
                        .min(src_close.iter().filter(|x| *x == t).count());
                    let max_cnt = src_open.iter().filter(|x| *x == t).count();
                    if tr_cnt < min_cnt || tr_cnt > max_cnt {
                        mismatch = true;
                        break;
                    }
                }
                if mismatch {
                    let shown_src = if src_required_open.is_empty() {
                        &src_open
                    } else {
                        &src_required_open
                    };
                    warnings.push(format!(
                        "SS14 BBCode tags differ from source: source={:?}, translation={:?}.",
                        shown_src, tr_open
                    ));
                }
            }
        }
    }
    src_self.sort();
    tr_self.sort();
    if src_self != tr_self {
        warnings.push(format!(
            "SS14 self-closing tags differ from source: source={:?}, translation={:?}.",
            src_self, tr_self
        ));
    }

    // 8. Warn on English-only Fluent functions in non-English target locales
    if !target_lang.to_lowercase().starts_with("en") {
        let used_funcs: BTreeSet<String> = FUNC_RE
            .captures_iter(translation)
            .map(|c| c[1].to_string())
            .collect();
        let bad_funcs: Vec<String> = used_funcs
            .into_iter()
            .filter(|f| ENGLISH_ONLY_FUNCS.contains(&f.as_str()))
            .collect();
        if !bad_funcs.is_empty() {
            warnings.push(format!(
                "English-only Fluent function(s) used in {target_lang}: {}.",
                bad_funcs.join(", ")
            ));
        }
    }

    // 9. Catch literal `\n` accidentally emitted instead of real newline
    if !source.contains("\\n") && translation.contains("\\n") {
        warnings.push("Literal '\\n' found in translation (expected an actual newline).".to_string());
    }

    // 10. Check leading attribute-like line inside multiline value
    if translation.contains('\n') {
        for (idx, line) in translation.lines().enumerate().skip(1) {
            if line.starts_with('.') && line.contains('=') {
                warnings.push(format!(
                    "Line {} starts with '.attr =' inside a value; this would be parsed as a Fluent attribute.",
                    idx + 1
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
    fn test_parse_and_serialize_ftl() {
        let input = "## Section\n# Comment\nent-Foo = bar\n    .desc = Baz\n    .suffix = qux\n";
        let doc = parse_ftl(input);
        let entries = doc.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].key, "ent-Foo");
        assert_eq!(entries[0].value.as_deref(), Some("bar"));
        assert_eq!(entries[0].attributes.get("desc").map(|s| s.as_str()), Some("Baz"));
        assert_eq!(entries[0].leading_comments, vec!["Section", "Comment"]);
        assert_eq!(serialize_ftl(&doc), input);
    }

    #[test]
    fn test_validate_ftl_translation() {
        assert!(validate_ftl_translation("Hello {$user}!", "Привет, {$user}!", "ru-RU").is_empty());
        let errs = validate_ftl_translation("Hello {$user}!", "Привет!", "ru-RU");
        assert!(errs.iter().any(|w| w.contains("$user")));
        let bad_fn = validate_ftl_translation("test", "{ CONJUGATE-BE($x) }", "ru-RU");
        assert!(bad_fn.iter().any(|w| w.contains("CONJUGATE-BE")));
    }

    #[test]
    fn test_normalize_select_layout() {
        let inline = "[color=brown]{ GENDER($target) -> [male] Он пьян *[other] Оно пьяно }[/color]";
        let fixed = normalize_fluent_select_layout(inline);
        assert!(fixed.contains("\n    [male] Он пьян\n"));
        assert!(validate_ftl_translation("[color=brown]{ $target }[/color]", &fixed, "ru-RU").is_empty());
    }
}
