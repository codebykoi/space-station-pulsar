//! Terminal UI helpers: ANSI colors, BBCode-safe panels, tables, diffs, and progress bars.

use std::io::IsTerminal;

use comfy_table::{presets::UTF8_FULL_CONDENSED, ContentArrangement, Table};
use indicatif::{ProgressBar, ProgressStyle};
use owo_colors::OwoColorize;

pub fn info(msg: &str) {
    println!("{}", msg.cyan());
}

pub fn success(msg: &str) {
    println!("{}", msg.green());
}

pub fn warn(msg: &str) {
    println!("{}", msg.yellow());
}

pub fn error(msg: &str) {
    eprintln!("{}", msg.red().bold());
}

pub fn dim(msg: &str) {
    println!("{}", msg.dimmed());
}

/// Render a framed panel safely without interpreting SS14 BBCode tags.
pub fn print_panel(title: &str, body: &str, border_style: &str) {
    let width = 78usize;
    let bar = "═".repeat(width);
    let sep = "─".repeat(width);
    println!();
    match border_style {
        "yellow" => {
            println!("{}", bar.yellow().bold());
            println!("{}", title.yellow().bold());
            println!("{}", sep.dimmed());
            println!("{body}");
            println!("{}", bar.yellow());
        }
        "red" => {
            println!("{}", bar.red().bold());
            println!("{}", title.red().bold());
            println!("{}", sep.dimmed());
            println!("{body}");
            println!("{}", bar.red());
        }
        _ => {
            println!("{}", bar.cyan().bold());
            println!("{}", title.bold());
            println!("{}", sep.dimmed());
            println!("{body}");
            println!("{}", bar.cyan());
        }
    }
}

pub fn print_table(title: &str, columns: &[&str], rows: &[Vec<String>]) {
    println!();
    println!("{}", title.bold());
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL_CONDENSED)
        .set_content_arrangement(ContentArrangement::Dynamic);
    table.set_header(columns);
    for row in rows {
        table.add_row(row);
    }
    println!("{table}");
}

pub fn print_diff(diff_text: &str) {
    if diff_text.is_empty() {
        return;
    }
    for line in diff_text.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            println!("{}", line.bold());
        } else if line.starts_with("@@") {
            println!("{}", line.cyan());
        } else if line.starts_with('+') {
            println!("{}", line.green());
        } else if line.starts_with('-') {
            println!("{}", line.red());
        } else {
            println!("{line}");
        }
    }
}

pub struct ProgressHandle {
    bar: Option<ProgressBar>,
    total: u64,
    current: u64,
}

impl ProgressHandle {
    pub fn new(total: u64, description: &str) -> Self {
        if std::io::stdout().is_terminal() {
            let pb = ProgressBar::new(total);
            let style = ProgressStyle::with_template(
                "{spinner:.cyan} {msg} [{bar:30.cyan/blue}] {pos}/{len} ({elapsed_precise} / ETA {eta_precise})",
            )
            .unwrap_or_else(|_| ProgressStyle::default_bar())
            .progress_chars("█▓░");
            pb.set_style(style);
            pb.set_message(description.to_string());
            Self {
                bar: Some(pb),
                total,
                current: 0,
            }
        } else {
            info(&format!("[0/{total}] {description}"));
            Self {
                bar: None,
                total,
                current: 0,
            }
        }
    }

    pub fn update(&self, status: &str) {
        if let Some(pb) = &self.bar {
            pb.set_message(status.to_string());
        } else {
            info(&format!("[{}/{}] {status}", self.current, self.total));
        }
    }

    pub fn advance(&mut self, step: u64) {
        self.current += step;
        if let Some(pb) = &self.bar {
            pb.inc(step);
        }
    }

    pub fn println(&self, msg: &str) {
        if let Some(pb) = &self.bar {
            pb.println(msg);
        } else {
            eprintln!("{msg}");
        }
    }

    pub fn finish(&self) {
        if let Some(pb) = &self.bar {
            pb.finish();
        }
    }
}
