//! Audit report generator for full-project translation and individual AI runs.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::config::AppConfig;
use crate::storage::{QueryFilter, TranslationDB, TranslationRun};

pub fn fmt_usd(cost: f64) -> String {
    if cost <= 0.0 {
        return "$0.00".to_string();
    }
    if cost < 0.01 {
        return format!("${cost:.5}");
    }
    if cost < 1.0 {
        return format!("${cost:.4}");
    }
    format!("${cost:.2}")
}

/// Format integer with comma thousand separators (matches Python's `{n:,}`).
pub fn fmt_int_commas(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + usize::from(neg));
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn build_markdown_report(
    cfg: &AppConfig,
    db: &TranslationDB,
    run: Option<&TranslationRun>,
    path_prefix: Option<&str>,
    max_spotlight: usize,
) -> Result<String> {
    let run_id = run.map(|r| r.id);
    let st = db.get_stats(path_prefix, run_id)?;
    let files = db.get_file_progress(path_prefix, run_id, "all")?;
    let bs = &st.by_status;

    let get_s = |k: &str| -> i64 { *bs.get(k).unwrap_or(&0) };
    let translatable = st.translatable;
    let approved_real = (get_s("approved") - st.references).max(0);
    let translated_total = approved_real + get_s("ai_draft") + get_s("needs_review");
    let pct_tr = if translatable > 0 {
        translated_total as f64 / translatable as f64 * 100.0
    } else {
        0.0
    };
    let pct_app = if translatable > 0 {
        approved_real as f64 / translatable as f64 * 100.0
    } else {
        0.0
    };

    let mut lines: Vec<String> = Vec::new();
    if let Some(run) = run {
        lines.push(format!(
            "# Отчёт по прогону ИИ #{} ({} -> {})",
            run.id, cfg.source_lang, cfg.target_lang
        ));
        lines.push(String::new());
        lines.push(format!(
            "- **Провайдер / модель:** `{}` / `{}`",
            run.provider, run.model
        ));
        let fin = if run.finished_at.is_empty() {
            "in progress"
        } else {
            &run.finished_at
        };
        lines.push(format!(
            "- **Статус:** `{}` ({} .. {})",
            run.status, run.started_at, fin
        ));
        let pf = if run.path_filter.is_empty() {
            "(весь проект)"
        } else {
            &run.path_filter
        };
        lines.push(format!(
            "- **Фильтр пути:** `{}` | **2-pass:** `{}`",
            pf,
            if run.two_pass { "да" } else { "нет" }
        ));
        lines.push(format!(
            "- **Итого за прогон:** переведено `{}` из `{}` | `needs_review`: `{}` | предупреждений Fluent: `{}` | ошибок батчей: `{}`",
            run.translated_count,
            run.total_planned,
            run.needs_review_count,
            run.warning_count,
            run.error_count
        ));
        if run.prompt_tokens != 0 || run.completion_tokens != 0 || run.cost_usd > 0.0 {
            let extra_in = if run.cached_tokens != 0 {
                format!(" (кэш: {})", fmt_int_commas(run.cached_tokens))
            } else {
                String::new()
            };
            let extra_out = if run.reasoning_tokens != 0 {
                format!(" (reasoning: {})", fmt_int_commas(run.reasoning_tokens))
            } else {
                String::new()
            };
            lines.push(format!(
                "- **Токены и стоимость:** вход `{}`{} / выход `{}`{} | всего `{}` | потрачено `{}`",
                fmt_int_commas(run.prompt_tokens),
                extra_in,
                fmt_int_commas(run.completion_tokens),
                extra_out,
                fmt_int_commas(run.total_tokens()),
                fmt_usd(run.cost_usd)
            ));
        }
    } else {
        lines.push(format!(
            "# Общий отчёт по локализации ({} -> {})",
            cfg.source_lang, cfg.target_lang
        ));
        if let Some(pp) = path_prefix {
            if !pp.is_empty() {
                lines.push(format!("- **Фильтр пути:** `{pp}`"));
            }
        }
        let tot_u = db.get_total_usage()?;
        if tot_u.total_tokens != 0 || tot_u.cost_usd > 0.0 {
            lines.push(format!(
                "- **Суммарный расход по всем прогонам:** вход `{}` / выход `{}` (всего `{}`) | потрачено `{}`",
                fmt_int_commas(tot_u.prompt_tokens),
                fmt_int_commas(tot_u.completion_tokens),
                fmt_int_commas(tot_u.total_tokens),
                fmt_usd(tot_u.cost_usd)
            ));
        }
    }

    lines.push(String::new());
    lines.push("## Сводка".to_string());
    lines.push(String::new());
    lines.push("| Метрика | Значение |".to_string());
    lines.push("|---|---:|".to_string());
    lines.push(format!(
        "| Переводимых строк (без чистых ссылок) | {translatable} |"
    ));
    lines.push(format!(
        "| Переведено всего (approved + AI) | {translated_total} ({pct_tr:.1}%) |"
    ));
    lines.push(format!(
        "| Принято человеком (approved) | {approved_real} ({pct_app:.1}%) |"
    ));
    lines.push(format!(
        "| Чистые ссылки наследования (`{{ ent-... }}`) | {} |",
        st.references
    ));
    lines.push(format!("| Черновики ИИ (`ai_draft`) | {} |", get_s("ai_draft")));
    lines.push(format!(
        "| Требуют проверки (`needs_review`) | {} |",
        get_s("needs_review")
    ));
    lines.push(format!("| Устаревшие (`outdated`) | {} |", get_s("outdated")));
    lines.push(format!(
        "| Не переведено (`untranslated`) | {} |",
        get_s("untranslated")
    ));
    lines.push(format!("| С предупреждениями Fluent | {} |", st.warnings));
    lines.push(format!(
        "| С заметками ИИ об идиомах/шутках | {} |",
        st.with_notes
    ));

    // File breakdown summary
    let done_files = files.iter().filter(|f| f.untranslated == 0).count();
    let partial_files = files
        .iter()
        .filter(|f| f.translated > 0 && f.translated < f.total)
        .count();
    let untouched_files = files.iter().filter(|f| f.translated == 0).count();

    lines.push(String::new());
    lines.push(format!(
        "## Файлы (всего {}: готово {}, частично {}, не тронуто {})",
        files.len(),
        done_files,
        partial_files,
        untouched_files
    ));
    lines.push(String::new());
    lines.push(
        "| Файл | Всего | Переведено % | Approved | AI Draft | Review | Не переведено | Warn |"
            .to_string(),
    );
    lines.push("|---|---:|---:|---:|---:|---:|---:|---:|".to_string());
    for f in files.iter().take(200) {
        lines.push(format!(
            "| `{}` | {} | {:.0}% | {} | {} | {} | {} | {} |",
            f.rel_path,
            f.total,
            f.pct_translated,
            f.approved,
            f.ai_draft,
            f.needs_review,
            f.untranslated,
            f.warnings
        ));
    }
    if files.len() > 200 {
        lines.push(format!(
            "| *(и ещё {} файлов — см. `pulsar-translate files`)* | | | | | | | |",
            files.len() - 200
        ));
    }

    // Spotlight: Fluent warnings
    let warn_entries = db.query_entries(&QueryFilter {
        path_prefix: path_prefix.map(|s| s.to_string()),
        run_id,
        warnings_only: true,
        exclude_references: true,
        limit: Some(max_spotlight),
        ..Default::default()
    })?;
    lines.push(String::new());
    lines.push(format!(
        "## Предупреждения Fluent (показано {})",
        warn_entries.len()
    ));
    lines.push(String::new());
    if warn_entries.is_empty() {
        lines.push("Предупреждений нет.".to_string());
    } else {
        for e in &warn_entries {
            let tr = e.effective_translation();
            lines.push(format!(
                "- **#{} `{}` :: `{}`** (`{}`)",
                e.id,
                e.rel_path,
                e.full_key(),
                e.status
            ));
            lines.push(format!("  - EN: `{}`", e.source_text));
            lines.push(format!("  - TR: `{tr}`"));
            lines.push(format!("  - WARN: {}", e.warnings.join("; ")));
        }
    }

    // Spotlight: Idioms / puns / AI adaptation notes
    let note_entries = db.query_entries(&QueryFilter {
        path_prefix: path_prefix.map(|s| s.to_string()),
        run_id,
        has_notes_only: true,
        exclude_references: true,
        limit: Some(max_spotlight),
        ..Default::default()
    })?;
    lines.push(String::new());
    lines.push(format!(
        "## Адаптации идиом, шуток и заметки ИИ (показано {})",
        note_entries.len()
    ));
    lines.push(String::new());
    if note_entries.is_empty() {
        lines.push("Заметок ИИ нет.".to_string());
    } else {
        for e in &note_entries {
            let tr = e.effective_translation();
            lines.push(format!(
                "- **#{} `{}` :: `{}`** (`{}`)",
                e.id,
                e.rel_path,
                e.full_key(),
                e.status
            ));
            lines.push(format!("  - EN: `{}`", e.source_text));
            lines.push(format!("  - TR: `{tr}`"));
            lines.push(format!("  - Заметка ИИ: *{}*", e.ai_notes));
        }
    }

    lines.push(String::new());
    Ok(lines.join("\n"))
}

pub fn save_report(content: &str, out_path: &Path) -> Result<PathBuf> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out_path, content.as_bytes())
        .with_context(|| format!("Failed to write report to {}", out_path.display()))?;
    Ok(out_path.to_path_buf())
}
