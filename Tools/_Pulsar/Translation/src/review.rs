//! Human review workflows:
//! 1. Interactive CLI reviewer with inline editing, external $EDITOR support,
//!    on-the-fly AI re-translation with custom human hints, and glossary additions.
//! 2. Export/Import to TSV (UTF-8-SIG for Excel/Sheets), CSV, or JSON for batch human editing.

use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::AppConfig;
use crate::ftl::validate_ftl_translation;
use crate::glossary::Glossary;
use crate::guidebook::validate_guidebook_translation;
use crate::llm::{translate_batch, LLMClient};
use crate::storage::{TranslationDB, TranslationEntry, VALID_STATUSES};
use crate::sync::apply_translations_to_disk;
use crate::ui;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReviewRecord {
    id: i64,
    file: String,
    key: String,
    kind: String,
    context: String,
    source: String,
    ai_translation: String,
    ai_notes: String,
    warnings: String,
    human_translation: String,
    status: String,
}

#[derive(Debug, Clone, Default)]
pub struct ImportReviewStats {
    pub updated: usize,
    pub approved: usize,
    pub warnings: usize,
    pub skipped_unchanged: usize,
    pub not_found: usize,
}

pub fn validate_entry_translation(
    entry: &TranslationEntry,
    candidate: &str,
    target_lang: &str,
) -> Vec<String> {
    if entry.entry_kind == "guidebook" {
        validate_guidebook_translation(&entry.source_text, candidate, !entry.attr.is_empty())
    } else {
        validate_ftl_translation(&entry.source_text, candidate, target_lang)
    }
}

pub fn format_context(entry: &TranslationEntry) -> String {
    let Some(obj) = entry.context.as_object() else {
        return String::new();
    };
    if obj.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(yf) = obj.get("yaml_file").and_then(|v| v.as_str()) {
        parts.push(format!("YAML: {yf}"));
    }
    if let Some(pid) = obj.get("prototype_id").and_then(|v| v.as_str()) {
        parts.push(format!("ID: {pid}"));
    }
    if let Some(parents) = obj.get("parents").and_then(|v| v.as_array()) {
        let items: Vec<&str> = parents.iter().filter_map(|v| v.as_str()).collect();
        if !items.is_empty() {
            parts.push(format!("Parents: {}", items.join(", ")));
        }
    }
    if let Some(comps) = obj.get("components").and_then(|v| v.as_array()) {
        let items: Vec<&str> = comps.iter().take(8).filter_map(|v| v.as_str()).collect();
        if !items.is_empty() {
            parts.push(format!("Components: {}", items.join(", ")));
        }
    }
    if let Some(comments) = obj.get("comments").and_then(|v| v.as_array()) {
        let items: Vec<&str> = comments.iter().filter_map(|v| v.as_str()).collect();
        if !items.is_empty() {
            parts.push(format!("Comments: {}", items.join(" | ")));
        }
    }
    parts.join(" ; ")
}

fn read_line_prompt(prompt: &str) -> io::Result<Option<String>> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut buf = String::new();
    let n = io::stdin().read_line(&mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    Ok(Some(buf.trim_end_matches(['\r', '\n']).to_string()))
}

fn edit_in_external_editor(initial_text: &str, editor_cmd: Option<&str>) -> Option<String> {
    let editor = editor_cmd
        .map(|s| s.to_string())
        .or_else(|| env::var("VISUAL").ok().filter(|s| !s.is_empty()))
        .or_else(|| env::var("EDITOR").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "notepad".to_string()
            } else {
                "nano".to_string()
            }
        });

    let header = concat!(
        "# Отредактируйте перевод ниже. Строки, начинающиеся с '# ', будут удалены.\n",
        "# Сохраните и закройте редактор. Оставьте пустым, чтобы отменить.\n",
    );

    let mut tmp = tempfile::Builder::new()
        .suffix(".ftl.txt")
        .tempfile()
        .ok()?;
    tmp.write_all(header.as_bytes()).ok()?;
    tmp.write_all(initial_text.as_bytes()).ok()?;
    tmp.flush().ok()?;
    let tmp_path = tmp.into_temp_path();

    let _ = Command::new(&editor).arg(&*tmp_path).status();

    let raw = fs::read_to_string(&*tmp_path).ok()?;
    let cleaned = raw.strip_prefix('\u{feff}').unwrap_or(&raw).replace("\r\n", "\n");
    let kept: Vec<&str> = cleaned
        .lines()
        .filter(|ln| !ln.starts_with("# "))
        .collect();
    let result = kept.join("\n").trim_matches('\n').to_string();
    if result.trim().is_empty() {
        None
    } else {
        Some(result)
    }
}

fn read_inline_edit() -> Option<String> {
    println!();
    ui::dim("Введите новый перевод. Для многострочного ввода введите '<<<' и завершите строкой '>>>'.");
    ui::dim("Оставьте строку пустой и нажмите Enter для отмены.");
    let first = read_line_prompt("Перевод> ").ok()??;
    if first.trim().is_empty() {
        return None;
    }
    if first.trim() == "<<<" {
        let mut lines = Vec::new();
        while let Ok(Some(ln)) = read_line_prompt("... ") {
            if ln.trim() == ">>>" {
                break;
            }
            lines.push(ln);
        }
        return Some(lines.join("\n"));
    }
    Some(first.replace("\\n", "\n"))
}

fn display_entry(entry: &TranslationEntry, index: usize, total: usize, target_lang: &str) {
    let ctx_line = format_context(entry);
    let mut lines = vec![
        format!("File:   {}", entry.rel_path),
        format!(
            "Key:    {}  [{}]  Status: {}",
            entry.full_key(),
            entry.entry_kind,
            entry.status
        ),
    ];
    if !ctx_line.is_empty() {
        lines.push(format!("Ctx:    {ctx_line}"));
    }
    if !entry.model.is_empty() {
        lines.push(format!("Model:  {}/{}", entry.provider, entry.model));
    }
    lines.push(String::new());
    lines.push("SOURCE (en-US):".to_string());
    lines.push(format!("  {}", entry.source_text));
    lines.push(String::new());
    if !entry.ai_translation.is_empty() {
        lines.push(format!("AI DRAFT ({target_lang}):"));
        lines.push(format!("  {}", entry.ai_translation));
    }
    if !entry.ai_notes.is_empty() {
        lines.push(String::new());
        lines.push(format!("AI NOTE (идиома / адаптация): {}", entry.ai_notes));
    }
    if !entry.human_translation.is_empty() {
        lines.push(String::new());
        lines.push(format!("HUMAN ({target_lang}):"));
        lines.push(format!("  {}", entry.human_translation));
    }
    if !entry.warnings.is_empty() {
        lines.push(String::new());
        lines.push("WARNINGS:".to_string());
        for w in &entry.warnings {
            lines.push(format!("  ! {w}"));
        }
    }

    let border = if !entry.warnings.is_empty() || entry.status == "needs_review" {
        "yellow"
    } else {
        "cyan"
    };
    ui::print_panel(
        &format!("[{}/{}] #{} {}", index + 1, total, entry.id, entry.full_key()),
        &lines.join("\n"),
        border,
    );
}

pub fn run_interactive_review(
    cfg: &AppConfig,
    db: &TranslationDB,
    glossary: &mut Glossary,
    mut entries: Vec<TranslationEntry>,
    editor_cmd: Option<&str>,
    provider_override: Option<&str>,
) -> Result<()> {
    if entries.is_empty() {
        ui::info("Нет записей, подходящих под выбранные фильтры.");
        return Ok(());
    }

    ui::info(&format!(
        "Найдено записей для проверки: {}. Нажмите '?' для справки по командам.",
        entries.len()
    ));
    let mut idx: usize = 0;
    let mut approved_count = 0usize;
    let mut edited_count = 0usize;

    while idx < entries.len() {
        if let Some(fresh) = db.get_by_id(entries[idx].id)? {
            entries[idx] = fresh;
        }
        let entry = entries[idx].clone();

        display_entry(&entry, idx, entries.len(), &cfg.target_lang);
        let prompt = "[a]принять  [e]править  [E]редактор  [r]перевести ИИ  [g]глоссарий  [s]пропуск  [k]оригинал  [b]назад  [w]записать .ftl  [q]выход > ";
        let cmd = match read_line_prompt(prompt) {
            Ok(Some(s)) => s.trim().to_string(),
            Ok(None) | Err(_) => {
                println!();
                break;
            }
        };

        if cmd == "?" {
            println!(
                "\nКоманды:\n\
                 \x20 a / Enter — принять текущий перевод (human или ai_draft) как approved\n\
                 \x20 e         — отредактировать перевод прямо в терминале (и пометить approved)\n\
                 \x20 E         — открыть перевод во внешнем редакторе ($EDITOR / notepad)\n\
                 \x20 r         — переперевести эту строку через ИИ с вашей подсказкой/пожеланием\n\
                 \x20 g         — добавить термин в глоссарий\n\
                 \x20 s         — отложить (пометить needs_review и перейти дальше)\n\
                 \x20 k         — оставить оригинал (пометить skipped)\n\
                 \x20 d         — сбросить черновик (пометить untranslated)\n\
                 \x20 b         — вернуться к предыдущей записи\n\
                 \x20 w         — записать все approved переводы в Resources/Locale/<lang>/ прямо сейчас\n\
                 \x20 q         — выйти (весь прогресс уже сохранён в SQLite)\n"
            );
            continue;
        }

        if matches!(cmd.as_str(), "" | "a" | "а") {
            let candidate = entry.effective_translation().to_string();
            if candidate.is_empty() {
                ui::warn("Нет текста перевода для принятия. Используйте [e] для ввода или [r] для ИИ.");
                continue;
            }
            let warns = validate_entry_translation(&entry, &candidate, &cfg.target_lang);
            if !warns.is_empty() {
                ui::warn("Обнаружены предупреждения Fluent:");
                for w in &warns {
                    ui::warn(&format!("  ! {w}"));
                }
                let confirm = read_line_prompt("Всё равно принять? [y/N]: ")
                    .ok()
                    .flatten()
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase();
                if !matches!(confirm.as_str(), "y" | "yes" | "д" | "да") {
                    continue;
                }
            }
            db.save_human_decision(
                entry.id,
                Some(&candidate),
                "approved",
                Some(&warns),
                "approved in CLI review",
            )?;
            approved_count += 1;
            ui::success("Принято (approved).");
            idx += 1;
            continue;
        }

        if matches!(cmd.as_str(), "e" | "у") {
            let Some(new_text) = read_inline_edit() else {
                ui::dim("Редактирование отменено.");
                continue;
            };
            let warns = validate_entry_translation(&entry, &new_text, &cfg.target_lang);
            if !warns.is_empty() {
                ui::warn("Предупреждения Fluent:");
                for w in &warns {
                    ui::warn(&format!("  ! {w}"));
                }
                let confirm = read_line_prompt("Сохранить с предупреждениями? [y/N]: ")
                    .ok()
                    .flatten()
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase();
                if !matches!(confirm.as_str(), "y" | "yes" | "д" | "да") {
                    continue;
                }
            }
            db.save_human_decision(
                entry.id,
                Some(&new_text),
                "approved",
                Some(&warns),
                "edited inline in CLI review",
            )?;
            edited_count += 1;
            ui::success("Сохранено и принято (approved).");
            idx += 1;
            continue;
        }

        if cmd == "E" {
            let initial = if !entry.human_translation.is_empty() {
                &entry.human_translation
            } else if !entry.ai_translation.is_empty() {
                &entry.ai_translation
            } else {
                &entry.source_text
            };
            let Some(new_text) = edit_in_external_editor(initial, editor_cmd) else {
                ui::dim("Редактирование во внешнем редакторе отменено.");
                continue;
            };
            let warns = validate_entry_translation(&entry, &new_text, &cfg.target_lang);
            if !warns.is_empty() {
                ui::warn("Предупреждения Fluent:");
                for w in &warns {
                    ui::warn(&format!("  ! {w}"));
                }
            }
            db.save_human_decision(
                entry.id,
                Some(&new_text),
                "approved",
                Some(&warns),
                "edited in external editor",
            )?;
            edited_count += 1;
            ui::success("Сохранено и принято (approved).");
            idx += 1;
            continue;
        }

        if matches!(cmd.as_str(), "r" | "к") {
            let hint = read_line_prompt(
                "Подсказка для ИИ (можно пусто, например 'обыграй игру слов'): ",
            )
            .ok()
            .flatten()
            .unwrap_or_default()
            .trim()
            .to_string();
            let result: Result<()> = (|| {
                let p_cfg = cfg.get_provider(provider_override)?;
                ui::info(&format!(
                    "Запрашиваю вариант у {}/{}...",
                    p_cfg.name, p_cfg.model
                ));
                let mut client = LLMClient::new(
                    p_cfg.clone(),
                    cfg.translation.timeout_seconds,
                    cfg.translation.max_retries,
                )?;
                let results = translate_batch(
                    &mut client,
                    std::slice::from_ref(&entry),
                    cfg,
                    glossary,
                    cfg.translation.two_pass,
                    if hint.is_empty() { None } else { Some(&hint) },
                    None,
                )?;
                if let Some(res) = results.first().filter(|r| !r.translation.is_empty()) {
                    db.save_ai_result(
                        entry.id,
                        &res.translation,
                        &res.note,
                        res.needs_review,
                        &res.warnings,
                        &p_cfg.name,
                        &p_cfg.model,
                        None,
                        false,
                    )?;
                    ui::success("Получен новый вариант от ИИ.");
                } else {
                    ui::warn("ИИ не вернул перевод для этой записи.");
                }
                Ok(())
            })();
            if let Err(exc) = result {
                ui::error(&format!("Ошибка обращения к ИИ: {exc}"));
            }
            continue;
        }

        if matches!(cmd.as_str(), "g" | "п") {
            let src_term = read_line_prompt("Термин (оригинал EN): ")
                .ok()
                .flatten()
                .unwrap_or_default()
                .trim()
                .to_string();
            if src_term.is_empty() {
                continue;
            }
            let tgt_term = read_line_prompt(&format!("Перевод ({}): ", cfg.target_lang))
                .ok()
                .flatten()
                .unwrap_or_default()
                .trim()
                .to_string();
            if tgt_term.is_empty() {
                continue;
            }
            let note_term = read_line_prompt("Пояснение (необязательно): ")
                .ok()
                .flatten()
                .unwrap_or_default()
                .trim()
                .to_string();
            glossary.add_term(src_term.clone(), tgt_term.clone(), note_term)?;
            let gpath = glossary
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "glossary".to_string());
            ui::success(&format!("Термин добавлен в {gpath}: {src_term} => {tgt_term}"));
            continue;
        }

        if matches!(cmd.as_str(), "s" | "ы") {
            db.save_human_decision(entry.id, None, "needs_review", None, "")?;
            idx += 1;
            continue;
        }

        if matches!(cmd.as_str(), "k" | "л") {
            db.save_human_decision(entry.id, Some(""), "skipped", None, "")?;
            idx += 1;
            continue;
        }

        if matches!(cmd.as_str(), "d" | "в") {
            db.save_human_decision(entry.id, Some(""), "untranslated", None, "")?;
            idx += 1;
            continue;
        }

        if matches!(cmd.as_str(), "b" | "и") {
            if idx > 0 {
                idx -= 1;
            } else {
                ui::dim("Это первая запись.");
            }
            continue;
        }

        if matches!(cmd.as_str(), "w" | "ц") {
            let res = apply_translations_to_disk(cfg, db, None, false, false, false, true)?;
            ui::success(&format!(
                "Записано в {}: создано {}, обновлено {}.",
                cfg.target_locale_dir().display(),
                res.files_created,
                res.files_changed
            ));
            continue;
        }

        if matches!(cmd.as_str(), "q" | "й") {
            break;
        }

        ui::warn(&format!("Неизвестная команда: {cmd:?}. Введите '?' для справки."));
    }

    ui::info(&format!(
        "Сессия проверки завершена. Принято: {approved_count}, отредактировано: {edited_count}."
    ));
    Ok(())
}

/// Export entries to .tsv, .csv (UTF-8-SIG for Excel/Sheets), or .json for external human review & editing.
pub fn export_review_file(entries: &[TranslationEntry], output_path: &Path) -> Result<usize> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let ext = output_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_default();

    let records: Vec<ReviewRecord> = entries
        .iter()
        .map(|e| ReviewRecord {
            id: e.id,
            file: e.rel_path.clone(),
            key: e.full_key(),
            kind: e.entry_kind.clone(),
            context: format_context(e),
            source: e.source_text.clone(),
            ai_translation: e.ai_translation.clone(),
            ai_notes: e.ai_notes.clone(),
            warnings: e.warnings.join(" | "),
            human_translation: e.human_translation.clone(),
            status: e.status.clone(),
        })
        .collect();

    match ext.as_str() {
        ".json" => {
            let text = format!("{}\n", serde_json::to_string_pretty(&records)?);
            fs::write(output_path, text.as_bytes())
                .with_context(|| format!("Failed to write {}", output_path.display()))?;
        }
        ".tsv" | ".csv" => {
            let delimiter = if ext == ".tsv" { b'\t' } else { b',' };
            let mut file = File::create(output_path)
                .with_context(|| format!("Failed to create {}", output_path.display()))?;
            // UTF-8 BOM for Excel / Sheets compatibility (matches Python utf-8-sig)
            file.write_all(b"\xEF\xBB\xBF")?;
            let mut wtr = csv::WriterBuilder::new()
                .delimiter(delimiter)
                .from_writer(file);
            for rec in &records {
                wtr.serialize(rec)?;
            }
            wtr.flush()?;
        }
        _ => {
            bail!("Unsupported export extension '{ext}'. Use .tsv, .csv, or .json.");
        }
    }

    Ok(records.len())
}

/// Import human edits from .tsv, .csv, or .json back into SQLite DB with Fluent/Guidebook validation.
pub fn import_review_file(
    cfg: &AppConfig,
    db: &TranslationDB,
    input_path: &Path,
    auto_approve_edited: bool,
) -> Result<ImportReviewStats> {
    if !input_path.is_file() {
        bail!("File not found: {}", input_path.display());
    }

    let ext = input_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_default();

    let rows: Vec<HashMap<String, String>> = match ext.as_str() {
        ".json" => {
            let raw = fs::read_to_string(input_path)
                .with_context(|| format!("Failed to read {}", input_path.display()))?;
            let cleaned = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
            let data: Value = serde_json::from_str(cleaned)?;
            let arr = data
                .as_array()
                .ok_or_else(|| anyhow!("JSON review file must contain a list of entry objects."))?;
            arr.iter()
                .filter_map(|v| v.as_object())
                .map(|obj| {
                    obj.iter()
                        .map(|(k, v)| {
                            let s = match v {
                                Value::String(s) => s.clone(),
                                Value::Null => String::new(),
                                other => other.to_string(),
                            };
                            (k.clone(), s)
                        })
                        .collect()
                })
                .collect()
        }
        ".tsv" | ".csv" => {
            let delimiter = if ext == ".tsv" { b'\t' } else { b',' };
            let raw = fs::read_to_string(input_path)
                .with_context(|| format!("Failed to read {}", input_path.display()))?;
            let cleaned = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
            let mut rdr = csv::ReaderBuilder::new()
                .delimiter(delimiter)
                .from_reader(cleaned.as_bytes());
            let headers: Vec<String> = rdr.headers()?.iter().map(|s| s.to_string()).collect();
            let mut out = Vec::new();
            for rec in rdr.records() {
                let rec = rec?;
                let mut map = HashMap::new();
                for (i, h) in headers.iter().enumerate() {
                    map.insert(h.clone(), rec.get(i).unwrap_or("").to_string());
                }
                out.push(map);
            }
            out
        }
        _ => {
            bail!("Unsupported import extension '{ext}'. Use .tsv, .csv, or .json.");
        }
    };

    let mut stats = ImportReviewStats::default();
    let filename = input_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("review");

    db.begin_transaction()?;
    let res: Result<()> = (|| {
        for row in rows {
            let Some(raw_id) = row.get("id").map(|s| s.trim()).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Ok(eid) = raw_id.parse::<i64>() else {
                continue;
            };

            let Some(entry) = db.get_by_id(eid)? else {
                stats.not_found += 1;
                continue;
            };

            let new_human = row
                .get("human_translation")
                .cloned()
                .unwrap_or_default();
            let raw_status = row
                .get("status")
                .map(|s| s.trim().to_lowercase())
                .unwrap_or_default();

            let mut changed = false;
            let mut target_status = entry.status.clone();
            let mut final_human = entry.human_translation.clone();

            if !new_human.is_empty() && new_human != entry.human_translation {
                final_human = new_human;
                changed = true;
                if VALID_STATUSES.contains(&raw_status.as_str()) && raw_status != entry.status {
                    target_status = raw_status;
                } else if auto_approve_edited {
                    target_status = "approved".to_string();
                }
            } else if VALID_STATUSES.contains(&raw_status.as_str()) && raw_status != entry.status {
                target_status = raw_status;
                changed = true;
                if target_status == "approved"
                    && final_human.is_empty()
                    && !entry.ai_translation.is_empty()
                {
                    final_human = entry.ai_translation.clone();
                }
            }

            if !changed {
                stats.skipped_unchanged += 1;
                continue;
            }

            let check_text = if !final_human.is_empty() {
                &final_human
            } else {
                &entry.ai_translation
            };
            let warns = if !check_text.is_empty() {
                validate_entry_translation(&entry, check_text, &cfg.target_lang)
            } else {
                Vec::new()
            };
            if !warns.is_empty() {
                stats.warnings += 1;
            }

            db.save_human_decision(
                entry.id,
                Some(&final_human),
                &target_status,
                Some(&warns),
                &format!("imported from {filename}"),
            )?;
            stats.updated += 1;
            if target_status == "approved" {
                stats.approved += 1;
            }
        }
        Ok(())
    })();

    if let Err(e) = res {
        db.rollback_transaction();
        return Err(e);
    }
    db.commit_transaction()?;
    Ok(stats)
}
