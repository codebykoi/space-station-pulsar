//! Glossary & style guide loader with batch-aware term matching.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone)]
pub struct GlossaryTerm {
    pub source: String,
    pub target: String,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct IdiomExample {
    pub source: String,
    pub bad_literal: String,
    pub good_idiomatic: String,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct Glossary {
    pub language: String,
    pub language_name: String,
    pub style_guide: Vec<String>,
    pub terms: IndexMap<String, GlossaryTerm>,
    pub idiom_examples: Vec<IdiomExample>,
    pub path: Option<PathBuf>,
}

impl Glossary {
    /// Return glossary terms relevant to the given source texts.
    pub fn match_terms(&self, texts: &[String], max_terms: usize) -> Vec<GlossaryTerm> {
        let combined = texts.join("\n").to_lowercase();
        let mut matched: Vec<GlossaryTerm> = Vec::new();
        for (src_key, term) in &self.terms {
            let pattern = format!(r"\b{}\b", regex::escape(&src_key.to_lowercase()));
            if let Ok(re) = Regex::new(&pattern) {
                if re.is_match(&combined) {
                    matched.push(term.clone());
                }
            }
        }

        // Always include core universe terms if present and space remains
        let core = ["Nanotrasen", "Syndicate", "Bluespace", "Honk", "robust"];
        let mut seen: HashSet<String> = matched.iter().map(|t| t.source.to_lowercase()).collect();
        for c in core {
            let c_low = c.to_lowercase();
            for (src_key, term) in &self.terms {
                let k_low = src_key.to_lowercase();
                if k_low == c_low && !seen.contains(&k_low) {
                    matched.push(term.clone());
                    seen.insert(k_low);
                }
            }
        }

        matched.truncate(max_terms);
        matched
    }

    pub fn add_term(&mut self, source: String, target: String, note: String) -> Result<()> {
        self.terms.insert(
            source.clone(),
            GlossaryTerm {
                source,
                target,
                note,
            },
        );
        self.save()
    }

    pub fn save(&self) -> Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut sorted_terms: Vec<(&String, &GlossaryTerm)> = self.terms.iter().collect();
        sorted_terms.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        let mut terms_obj = Map::new();
        for (k, t) in sorted_terms {
            terms_obj.insert(
                k.clone(),
                json!({
                    "target": t.target,
                    "note": t.note,
                }),
            );
        }

        let examples: Vec<Value> = self
            .idiom_examples
            .iter()
            .map(|ex| {
                json!({
                    "source": ex.source,
                    "bad_literal": ex.bad_literal,
                    "good_idiomatic": ex.good_idiomatic,
                    "note": ex.note,
                })
            })
            .collect();

        let data = json!({
            "language": self.language,
            "language_name": if self.language_name.is_empty() { &self.language } else { &self.language_name },
            "style_guide": self.style_guide,
            "terms": terms_obj,
            "idiom_examples": examples,
        });

        let formatted = serde_json::to_string_pretty(&data)? + "\n";
        fs::write(path, formatted)
            .with_context(|| format!("Failed to save glossary to {}", path.display()))?;
        Ok(())
    }
}

pub fn load_glossary(path: &Path, target_lang: &str) -> Result<Glossary> {
    if !path.is_file() {
        return Ok(Glossary {
            language: target_lang.to_string(),
            language_name: target_lang.to_string(),
            style_guide: vec![
                "Translate by meaning, intent, tone, and humor rather than word-for-word.".to_string(),
                "Adapt idioms, puns, proverbs, and cultural jokes naturally into the target language.".to_string(),
                "Preserve all Fluent variables ({$var}), references ({ ent-Foo }), and BBCode tags ([color=...]).".to_string(),
            ],
            terms: IndexMap::new(),
            idiom_examples: Vec::new(),
            path: Some(path.to_path_buf()),
        });
    }

    let text = fs::read_to_string(path)
        .with_context(|| format!("Failed to read glossary {}", path.display()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let raw: Value = serde_json::from_str(text)
        .with_context(|| format!("Failed to parse glossary JSON {}", path.display()))?;

    let mut terms = IndexMap::new();
    if let Some(obj) = raw.get("terms").and_then(|v| v.as_object()) {
        for (src, info) in obj {
            if let Some(s) = info.as_str() {
                terms.insert(
                    src.clone(),
                    GlossaryTerm {
                        source: src.clone(),
                        target: s.to_string(),
                        note: String::new(),
                    },
                );
            } else if let Some(m) = info.as_object() {
                terms.insert(
                    src.clone(),
                    GlossaryTerm {
                        source: src.clone(),
                        target: m
                            .get("target")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        note: m
                            .get("note")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                );
            }
        }
    }

    let mut idiom_examples = Vec::new();
    if let Some(arr) = raw.get("idiom_examples").and_then(|v| v.as_array()) {
        for ex in arr {
            if let Some(m) = ex.as_object() {
                idiom_examples.push(IdiomExample {
                    source: m
                        .get("source")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    bad_literal: m
                        .get("bad_literal")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    good_idiomatic: m
                        .get("good_idiomatic")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    note: m
                        .get("note")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                });
            }
        }
    }

    let style_guide = raw
        .get("style_guide")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    Ok(Glossary {
        language: raw
            .get("language")
            .and_then(|v| v.as_str())
            .unwrap_or(target_lang)
            .to_string(),
        language_name: raw
            .get("language_name")
            .and_then(|v| v.as_str())
            .unwrap_or(target_lang)
            .to_string(),
        style_guide,
        terms,
        idiom_examples,
        path: Some(path.to_path_buf()),
    })
}
