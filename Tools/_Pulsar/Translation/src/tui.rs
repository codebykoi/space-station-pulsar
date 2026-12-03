//! Full-screen terminal TUI editor for Space Station Pulsar localization (built on ratatui + crossterm).
//!
//! Uses SQL pagination (200 items/page) so it stays instant and crash-free even across
//! 40,000+ untranslated entries, with live Fluent/Guidebook validation, UTF-8/Cyrillic
//! multi-line editor, background AI retranslation (`Ctrl+R`), and glossary modal (`Ctrl+G`).

use std::io::{self, Stdout};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap,
};
use ratatui::{Frame, Terminal};
use unicode_width::UnicodeWidthStr;

use crate::config::AppConfig;
use crate::glossary::Glossary;
use crate::llm::{translate_batch, AiItemResult, LLMClient};
use crate::review::{format_context, validate_entry_translation};
use crate::storage::{QueryFilter, TranslationDB, TranslationEntry, VALID_STATUSES};
use crate::sync::apply_translations_to_disk;

pub const PAGE_SIZE: usize = 200;

const STATUS_FILTER_CYCLE: &[&str] = &[
    "pending",
    "needs_review",
    "ai_draft",
    "outdated",
    "untranslated",
    "approved",
    "all",
];

fn status_badge(status: &str) -> &'static str {
    match status {
        "approved" => "✓",
        "ai_draft" => "AI",
        "needs_review" => "?!",
        "outdated" => "↻",
        "untranslated" => "○",
        "skipped" => "⊘",
        _ => "?",
    }
}

fn status_color(status: &str) -> Color {
    match status {
        "approved" => Color::Green,
        "ai_draft" => Color::Cyan,
        "needs_review" => Color::Yellow,
        "outdated" => Color::Magenta,
        "skipped" => Color::DarkGray,
        _ => Color::White,
    }
}

fn statuses_for_filter(filter_name: &str) -> Option<Vec<String>> {
    if filter_name == "pending" {
        return Some(vec![
            "needs_review".to_string(),
            "ai_draft".to_string(),
            "outdated".to_string(),
        ]);
    }
    if filter_name == "all" {
        return None;
    }
    let parsed: Vec<String> = filter_name
        .split(',')
        .map(|s| s.trim())
        .filter(|s| VALID_STATUSES.contains(s))
        .map(|s| s.to_string())
        .collect();
    if parsed.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let keep = max_chars.saturating_sub(3);
    let mut out: String = s.chars().take(keep).collect();
    out.push_str("...");
    out
}

/// Single-line UTF-8/Cyrillic text input widget state.
#[derive(Debug, Clone, Default)]
struct LineInput {
    text: String,
    cursor: usize, // char index
}

impl LineInput {
    fn new(initial: &str) -> Self {
        let cursor = initial.chars().count();
        Self {
            text: initial.to_string(),
            cursor,
        }
    }

    fn insert_char(&mut self, ch: char) {
        let byte_idx = char_to_byte_idx(&self.text, self.cursor);
        self.text.insert(byte_idx, ch);
        self.cursor += 1;
    }

    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let end_b = char_to_byte_idx(&self.text, self.cursor);
        let start_b = char_to_byte_idx(&self.text, self.cursor - 1);
        self.text.drain(start_b..end_b);
        self.cursor -= 1;
    }

    fn delete(&mut self) {
        let len = self.text.chars().count();
        if self.cursor >= len {
            return;
        }
        let start_b = char_to_byte_idx(&self.text, self.cursor);
        let end_b = char_to_byte_idx(&self.text, self.cursor + 1);
        self.text.drain(start_b..end_b);
    }

    fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    fn move_right(&mut self) {
        let len = self.text.chars().count();
        if self.cursor < len {
            self.cursor += 1;
        }
    }

    fn move_home(&mut self) {
        self.cursor = 0;
    }

    fn move_end(&mut self) {
        self.cursor = self.text.chars().count();
    }

    fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        match (key.code, key.modifiers) {
            (KeyCode::Left, _) => self.move_left(),
            (KeyCode::Right, _) => self.move_right(),
            (KeyCode::Home, _) => self.move_home(),
            (KeyCode::End, _) => self.move_end(),
            (KeyCode::Backspace, _) => self.backspace(),
            (KeyCode::Delete, _) => self.delete(),
            (KeyCode::Char('u'), m) if m.contains(KeyModifiers::CONTROL) => self.clear(),
            (KeyCode::Char(c), m)
                if !m.contains(KeyModifiers::CONTROL) && !m.contains(KeyModifiers::ALT) =>
            {
                self.insert_char(c);
            }
            _ => return false,
        }
        true
    }

    fn cursor_display_x(&self) -> u16 {
        let b = char_to_byte_idx(&self.text, self.cursor);
        UnicodeWidthStr::width(&self.text[..b]) as u16
    }
}

/// Multi-line UTF-8/Cyrillic text editor widget state.
#[derive(Debug, Clone)]
struct TextEditor {
    lines: Vec<String>,
    row: usize,
    col: usize, // char index within lines[row]
    scroll_row: usize,
}

impl Default for TextEditor {
    fn default() -> Self {
        Self {
            lines: vec![String::new()],
            row: 0,
            col: 0,
            scroll_row: 0,
        }
    }
}

impl TextEditor {
    fn set_text(&mut self, text: &str) {
        let normalized = text.replace("\r\n", "\n");
        let lines: Vec<String> = if normalized.is_empty() {
            vec![String::new()]
        } else {
            normalized.split('\n').map(|s| s.to_string()).collect()
        };
        self.row = lines.len().saturating_sub(1);
        self.col = lines[self.row].chars().count();
        self.lines = lines;
        self.scroll_row = 0;
    }

    fn text(&self) -> String {
        self.lines.join("\n")
    }

    fn cur_line_chars(&self) -> usize {
        self.lines[self.row].chars().count()
    }

    fn insert_char(&mut self, ch: char) {
        let b = char_to_byte_idx(&self.lines[self.row], self.col);
        self.lines[self.row].insert(b, ch);
        self.col += 1;
    }

    fn insert_newline(&mut self) {
        let b = char_to_byte_idx(&self.lines[self.row], self.col);
        let rest = self.lines[self.row].split_off(b);
        self.row += 1;
        self.lines.insert(self.row, rest);
        self.col = 0;
    }

    fn backspace(&mut self) {
        if self.col > 0 {
            let end_b = char_to_byte_idx(&self.lines[self.row], self.col);
            let start_b = char_to_byte_idx(&self.lines[self.row], self.col - 1);
            self.lines[self.row].drain(start_b..end_b);
            self.col -= 1;
        } else if self.row > 0 {
            let cur = self.lines.remove(self.row);
            self.row -= 1;
            self.col = self.lines[self.row].chars().count();
            self.lines[self.row].push_str(&cur);
        }
    }

    fn delete(&mut self) {
        let len = self.cur_line_chars();
        if self.col < len {
            let start_b = char_to_byte_idx(&self.lines[self.row], self.col);
            let end_b = char_to_byte_idx(&self.lines[self.row], self.col + 1);
            self.lines[self.row].drain(start_b..end_b);
        } else if self.row + 1 < self.lines.len() {
            let next = self.lines.remove(self.row + 1);
            self.lines[self.row].push_str(&next);
        }
    }

    fn move_left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.cur_line_chars();
        }
    }

    fn move_right(&mut self) {
        let len = self.cur_line_chars();
        if self.col < len {
            self.col += 1;
        } else if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    fn move_up(&mut self) {
        if self.row > 0 {
            self.row -= 1;
            self.col = self.col.min(self.cur_line_chars());
        }
    }

    fn move_down(&mut self) {
        if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = self.col.min(self.cur_line_chars());
        }
    }

    fn move_home(&mut self) {
        self.col = 0;
    }

    fn move_end(&mut self) {
        self.col = self.cur_line_chars();
    }

    fn clear_line(&mut self) {
        self.lines[self.row].clear();
        self.col = 0;
    }

    fn ensure_visible(&mut self, viewport_height: usize) {
        let h = viewport_height.max(1);
        if self.row < self.scroll_row {
            self.scroll_row = self.row;
        } else if self.row >= self.scroll_row + h {
            self.scroll_row = self.row + 1 - h;
        }
    }

    fn cursor_display_x(&self) -> u16 {
        let b = char_to_byte_idx(&self.lines[self.row], self.col);
        UnicodeWidthStr::width(&self.lines[self.row][..b]) as u16
    }

    /// Returns true if text content changed.
    fn handle_key(&mut self, key: KeyEvent) -> bool {
        match (key.code, key.modifiers) {
            (KeyCode::Left, _) => {
                self.move_left();
                false
            }
            (KeyCode::Right, _) => {
                self.move_right();
                false
            }
            (KeyCode::Up, _) => {
                self.move_up();
                false
            }
            (KeyCode::Down, _) => {
                self.move_down();
                false
            }
            (KeyCode::Home, _) => {
                self.move_home();
                false
            }
            (KeyCode::End, _) => {
                self.move_end();
                false
            }
            (KeyCode::Enter, _) => {
                self.insert_newline();
                true
            }
            (KeyCode::Backspace, _) => {
                self.backspace();
                true
            }
            (KeyCode::Delete, _) => {
                self.delete();
                true
            }
            (KeyCode::Char('u'), m) if m.contains(KeyModifiers::CONTROL) => {
                self.clear_line();
                true
            }
            (KeyCode::Char(c), m)
                if !m.contains(KeyModifiers::CONTROL) && !m.contains(KeyModifiers::ALT) =>
            {
                self.insert_char(c);
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    EntryList,
    Search,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToastLevel {
    Info,
    Warning,
    Error,
}

struct Toast {
    message: String,
    level: ToastLevel,
    created_at: Instant,
}

enum ModalState {
    None,
    Retranslate {
        input: LineInput,
    },
    Glossary {
        src: LineInput,
        tgt: LineInput,
        note: LineInput,
        field: usize, // 0=src, 1=tgt, 2=note
    },
}

struct AiJobOutcome {
    entry_id: i64,
    results: Vec<AiItemResult>,
    provider_name: String,
    model_name: String,
    err_msg: Option<String>,
}

/// Interactive click regions captured during render for mouse support.
#[derive(Default, Clone, Copy)]
struct LayoutHitboxes {
    filter_btn: Rect,
    search_box: Rect,
    entry_list: Rect,
    prev_page_btn: Rect,
    next_page_btn: Rect,
    editor_box: Rect,
    action_buttons: [Rect; 6],
}

fn rect_contains(r: Rect, x: u16, y: u16) -> bool {
    x >= r.x && x < r.x.saturating_add(r.width) && y >= r.y && y < r.y.saturating_add(r.height)
}

/// RAII terminal guard that guarantees raw mode + alternate screen cleanup even on error/panic.
struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    fn new() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(
            self.terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        );
        let _ = self.terminal.show_cursor();
    }
}

pub struct TuiOptions {
    pub initial_status: String,
    pub path_prefix: Option<String>,
    pub entry_kind: Option<String>,
    pub warnings_only: bool,
    pub notes_only: bool,
    pub run_id: Option<i64>,
    pub search: String,
    pub limit: Option<usize>,
    pub sample_ids: Option<Vec<i64>>,
    pub provider_override: Option<String>,
}

struct TuiApp<'a> {
    cfg: &'a AppConfig,
    db: &'a TranslationDB,
    glossary: &'a mut Glossary,
    path_prefix: Option<String>,
    entry_kind: Option<String>,
    limit: Option<usize>,
    provider_override: Option<String>,

    filter_name: String,
    search_input: LineInput,
    applied_search: String,
    warnings_only: bool,
    notes_only: bool,
    run_id: Option<i64>,
    sample_ids: Option<Vec<i64>>,

    page: usize,
    page_size: usize,
    total_matching: usize,
    entries: Vec<TranslationEntry>,
    list_state: ListState,
    current_index: Option<usize>,

    editor: TextEditor,
    live_warnings: Vec<String>,
    subtitle: String,
    focus: Focus,
    modal: ModalState,
    toast: Option<Toast>,

    busy_ai: bool,
    ai_rx: Option<Receiver<AiJobOutcome>>,
    hitboxes: LayoutHitboxes,
    should_quit: bool,
}

impl<'a> TuiApp<'a> {
    fn new(
        cfg: &'a AppConfig,
        db: &'a TranslationDB,
        glossary: &'a mut Glossary,
        opts: TuiOptions,
    ) -> Result<Self> {
        let page_size = opts
            .limit
            .filter(|&l| l > 0)
            .map(|l| PAGE_SIZE.min(l))
            .unwrap_or(PAGE_SIZE);

        let mut app = Self {
            cfg,
            db,
            glossary,
            path_prefix: opts.path_prefix,
            entry_kind: opts.entry_kind,
            limit: opts.limit,
            provider_override: opts.provider_override,
            filter_name: opts.initial_status,
            search_input: LineInput::new(&opts.search),
            applied_search: opts.search,
            warnings_only: opts.warnings_only,
            notes_only: opts.notes_only,
            run_id: opts.run_id,
            sample_ids: opts.sample_ids,
            page: 0,
            page_size,
            total_matching: 0,
            entries: Vec::new(),
            list_state: ListState::default(),
            current_index: None,
            editor: TextEditor::default(),
            live_warnings: Vec::new(),
            subtitle: String::new(),
            focus: Focus::EntryList,
            modal: ModalState::None,
            toast: None,
            busy_ai: false,
            ai_rx: None,
            hitboxes: LayoutHitboxes::default(),
            should_quit: false,
        };
        app.reload_entries(0)?;
        Ok(app)
    }

    fn notify(&mut self, msg: impl Into<String>, level: ToastLevel) {
        self.toast = Some(Toast {
            message: msg.into(),
            level,
            created_at: Instant::now(),
        });
    }

    fn total_pages(&self) -> usize {
        if self.total_matching == 0 {
            1
        } else {
            self.total_matching.div_ceil(self.page_size).max(1)
        }
    }

    fn filter_label(&self) -> String {
        let mut flags: Vec<String> = Vec::new();
        if let Some(ref sids) = self.sample_ids {
            flags.push(format!("sample={}", sids.len()));
        }
        if self.warnings_only {
            flags.push("warn".to_string());
        }
        if self.notes_only {
            flags.push("notes".to_string());
        }
        if let Some(rid) = self.run_id {
            flags.push(format!("run#{rid}"));
        }
        let suffix = if flags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", flags.join(","))
        };
        format!("Фильтр: {}{suffix} (^F)", self.filter_name)
    }

    fn current_entry(&self) -> Option<&TranslationEntry> {
        self.current_index.and_then(|i| self.entries.get(i))
    }

    fn build_query_filter(&self) -> QueryFilter {
        QueryFilter {
            statuses: statuses_for_filter(&self.filter_name),
            path_prefix: self.path_prefix.clone(),
            entry_kind: self.entry_kind.clone(),
            warnings_only: self.warnings_only,
            has_notes_only: self.notes_only,
            exclude_references: true,
            search: if self.applied_search.is_empty() {
                None
            } else {
                Some(self.applied_search.clone())
            },
            run_id: self.run_id,
            ids: self.sample_ids.clone(),
            rel_paths: None,
            limit: None,
            offset: 0,
        }
    }

    fn reload_entries(&mut self, select_index: usize) -> Result<()> {
        let mut qf = self.build_query_filter();
        let mut total = self.db.count_entries(&qf)? as usize;
        if let Some(lim) = self.limit.filter(|&l| l > 0) {
            total = total.min(lim);
        }
        self.total_matching = total;

        let tp = self.total_pages();
        self.page = self.page.min(tp.saturating_sub(1));
        let offset = self.page * self.page_size;
        let fetch_limit = if let Some(lim) = self.limit.filter(|&l| l > 0) {
            self.page_size.min(lim.saturating_sub(offset))
        } else {
            self.page_size
        };

        self.entries = if fetch_limit > 0 {
            qf.limit = Some(fetch_limit);
            qf.offset = offset;
            self.db.query_entries(&qf)?
        } else {
            Vec::new()
        };

        if self.entries.is_empty() {
            self.current_index = None;
            self.list_state.select(None);
            self.editor.set_text("");
            self.live_warnings.clear();
        } else {
            let idx = select_index.min(self.entries.len() - 1);
            self.current_index = Some(idx);
            self.list_state.select(Some(idx));
            self.load_entry_into_editor(idx);
        }

        self.update_subtitle()?;
        Ok(())
    }

    fn load_entry_into_editor(&mut self, idx: usize) {
        if let Some(entry) = self.entries.get(idx) {
            let initial = if !entry.human_translation.is_empty() {
                &entry.human_translation
            } else if !entry.ai_translation.is_empty() {
                &entry.ai_translation
            } else {
                ""
            };
            self.editor.set_text(initial);
            self.refresh_live_warnings();
        }
    }

    fn select_index(&mut self, idx: usize) -> Result<()> {
        if idx >= self.entries.len() {
            return Ok(());
        }
        self.current_index = Some(idx);
        self.list_state.select(Some(idx));
        if let Some(fresh) = self.db.get_by_id(self.entries[idx].id)? {
            self.entries[idx] = fresh;
        }
        self.load_entry_into_editor(idx);
        Ok(())
    }

    fn refresh_live_warnings(&mut self) {
        let Some(e) = self.current_entry() else {
            self.live_warnings.clear();
            return;
        };
        let candidate = self.editor.text();
        if candidate.trim().is_empty() {
            self.live_warnings.clear();
            return;
        }
        self.live_warnings = validate_entry_translation(e, &candidate, &self.cfg.target_lang);
    }

    fn update_subtitle(&mut self) -> Result<()> {
        let st = self
            .db
            .get_stats(self.path_prefix.as_deref(), self.run_id)?;
        let bs = &st.by_status;
        let get_s = |k: &str| *bs.get(k).unwrap_or(&0);
        let tr_total = st.translatable;
        let approved_real = (get_s("approved") - st.references).max(0);
        let done_pct = if tr_total > 0 {
            approved_real as f64 / tr_total as f64 * 100.0
        } else {
            0.0
        };
        let busy_tag = if self.busy_ai { " | ⏳ ИИ работает..." } else { "" };
        self.subtitle = format!(
            "Найдено: {} | Approved: {}/{} ({:.1}%) | AI: {} | Review: {} | Warn: {}{}",
            self.total_matching,
            approved_real,
            tr_total,
            done_pct,
            get_s("ai_draft"),
            get_s("needs_review"),
            st.warnings,
            busy_tag
        );
        Ok(())
    }

    fn refresh_after_save(&mut self, saved_status: &str, advance: bool) -> Result<()> {
        let cur = self.current_index.unwrap_or(0);
        let stay_statuses = statuses_for_filter(&self.filter_name);
        let still_visible = stay_statuses
            .as_ref()
            .map(|v| v.iter().any(|s| s == saved_status))
            .unwrap_or(true);
        let next_idx = if advance && still_visible {
            (cur + 1).min(self.entries.len().saturating_sub(1))
        } else {
            cur
        };
        self.reload_entries(next_idx)
    }

    fn action_approve_editor(&mut self) -> Result<()> {
        let Some(e) = self.current_entry().cloned() else {
            return Ok(());
        };
        let text = self.editor.text().trim_matches('\n').to_string();
        if text.trim().is_empty() {
            self.notify("Введите текст перевода перед принятием.", ToastLevel::Warning);
            return Ok(());
        }
        let warns = validate_entry_translation(&e, &text, &self.cfg.target_lang);
        self.db.save_human_decision(
            e.id,
            Some(&text),
            "approved",
            Some(&warns),
            "approved in TUI",
        )?;
        let warn_suffix = if warns.is_empty() {
            String::new()
        } else {
            format!(" (предупреждений: {})", warns.len())
        };
        self.notify(
            format!("Принято: {}{warn_suffix}", e.full_key()),
            if warns.is_empty() {
                ToastLevel::Info
            } else {
                ToastLevel::Warning
            },
        );
        self.refresh_after_save("approved", true)
    }

    fn action_approve_ai(&mut self) -> Result<()> {
        let Some(e) = self.current_entry().cloned() else {
            return Ok(());
        };
        if e.ai_translation.is_empty() {
            self.notify("У этой записи нет черновика ИИ.", ToastLevel::Warning);
            return Ok(());
        }
        let warns = validate_entry_translation(&e, &e.ai_translation, &self.cfg.target_lang);
        self.db.save_human_decision(
            e.id,
            Some(&e.ai_translation),
            "approved",
            Some(&warns),
            "approved AI draft in TUI",
        )?;
        self.notify(format!("Принят черновик ИИ: {}", e.full_key()), ToastLevel::Info);
        self.refresh_after_save("approved", true)
    }

    fn action_approve_file(&mut self) -> Result<()> {
        let Some(e) = self.current_entry().cloned() else {
            return Ok(());
        };
        let statuses = vec!["ai_draft".to_string()];
        let cnt = self.db.bulk_approve(
            None,
            Some(&e.rel_path),
            self.run_id,
            Some(&statuses),
            false,
            false,
        )?;
        if cnt == 0 {
            self.notify(
                format!(
                    "В {} нет чистых черновиков ai_draft для массового принятия.",
                    e.rel_path
                ),
                ToastLevel::Warning,
            );
            return Ok(());
        }
        self.notify(
            format!("Принято {cnt} чистых строк в файле {}!", e.rel_path),
            ToastLevel::Info,
        );
        let idx = self.current_index.unwrap_or(0);
        self.reload_entries(idx)
    }

    fn action_mark_needs_review(&mut self) -> Result<()> {
        let Some(e) = self.current_entry().cloned() else {
            return Ok(());
        };
        self.db
            .save_human_decision(e.id, None, "needs_review", None, "")?;
        self.notify(
            format!("Отложено (needs_review): {}", e.full_key()),
            ToastLevel::Info,
        );
        self.refresh_after_save("needs_review", true)
    }

    fn action_mark_skipped(&mut self) -> Result<()> {
        let Some(e) = self.current_entry().cloned() else {
            return Ok(());
        };
        self.db
            .save_human_decision(e.id, Some(""), "skipped", None, "")?;
        self.notify(
            format!("Оставлен оригинал (skipped): {}", e.full_key()),
            ToastLevel::Info,
        );
        self.refresh_after_save("skipped", true)
    }

    fn action_cycle_filter(&mut self) -> Result<()> {
        if let Some(pos) = STATUS_FILTER_CYCLE
            .iter()
            .position(|&s| s == self.filter_name)
        {
            self.filter_name =
                STATUS_FILTER_CYCLE[(pos + 1) % STATUS_FILTER_CYCLE.len()].to_string();
        } else {
            self.filter_name = STATUS_FILTER_CYCLE[0].to_string();
        }
        self.page = 0;
        self.reload_entries(0)
    }

    fn action_toggle_warnings(&mut self) -> Result<()> {
        self.warnings_only = !self.warnings_only;
        self.page = 0;
        self.reload_entries(0)
    }

    fn action_toggle_notes(&mut self) -> Result<()> {
        self.notes_only = !self.notes_only;
        self.page = 0;
        self.reload_entries(0)
    }

    fn action_prev_page(&mut self) -> Result<()> {
        if self.page > 0 {
            self.page -= 1;
            self.reload_entries(0)?;
        }
        Ok(())
    }

    fn action_next_page(&mut self) -> Result<()> {
        if self.page + 1 < self.total_pages() {
            self.page += 1;
            self.reload_entries(0)?;
        }
        Ok(())
    }

    fn action_prev_entry(&mut self) -> Result<()> {
        if self.entries.is_empty() {
            return Ok(());
        }
        let cur = self.current_index.unwrap_or(0);
        if cur > 0 {
            self.select_index(cur - 1)?;
        } else if self.page > 0 {
            self.page -= 1;
            self.reload_entries(self.page_size.saturating_sub(1))?;
        }
        Ok(())
    }

    fn action_next_entry(&mut self) -> Result<()> {
        if self.entries.is_empty() {
            return Ok(());
        }
        let cur = self.current_index.unwrap_or(0);
        if cur + 1 < self.entries.len() {
            self.select_index(cur + 1)?;
        } else if self.page + 1 < self.total_pages() {
            self.page += 1;
            self.reload_entries(0)?;
        }
        Ok(())
    }

    fn action_apply_disk(&mut self) -> Result<()> {
        let res = apply_translations_to_disk(self.cfg, self.db, None, false, false, false, true)?;
        self.notify(
            format!(
                "Записано в {}: создано {}, обновлено {}.",
                self.cfg.target_lang, res.files_created, res.files_changed
            ),
            ToastLevel::Info,
        );
        Ok(())
    }

    fn open_retranslate_modal(&mut self) {
        if self.current_entry().is_none() {
            return;
        }
        if self.busy_ai {
            self.notify("Запрос к ИИ уже выполняется, подождите...", ToastLevel::Warning);
            return;
        }
        self.modal = ModalState::Retranslate {
            input: LineInput::default(),
        };
    }

    fn start_ai_retranslate(&mut self, hint: String) -> Result<()> {
        let Some(entry) = self.current_entry().cloned() else {
            return Ok(());
        };
        let p_cfg = match self.cfg.get_provider(self.provider_override.as_deref()) {
            Ok(p) => p.clone(),
            Err(e) => {
                self.notify(format!("Ошибка провайдера: {e}"), ToastLevel::Error);
                return Ok(());
            }
        };

        self.busy_ai = true;
        self.notify(
            format!("Запрос к {}/{}...", p_cfg.name, p_cfg.model),
            ToastLevel::Info,
        );
        self.update_subtitle()?;

        let (tx, rx) = mpsc::channel();
        self.ai_rx = Some(rx);

        let cfg_clone = self.cfg.clone();
        let glossary_clone = self.glossary.clone();
        let entry_id = entry.id;
        let provider_name = p_cfg.name.clone();
        let model_name = p_cfg.model.clone();

        thread::spawn(move || {
            let outcome = (|| -> Result<Vec<AiItemResult>> {
                let mut client = LLMClient::new(
                    p_cfg,
                    cfg_clone.translation.timeout_seconds,
                    cfg_clone.translation.max_retries,
                )?;
                translate_batch(
                    &mut client,
                    std::slice::from_ref(&entry),
                    &cfg_clone,
                    &glossary_clone,
                    cfg_clone.translation.two_pass,
                    if hint.is_empty() { None } else { Some(&hint) },
                    None,
                )
            })();

            let msg = match outcome {
                Ok(results) => AiJobOutcome {
                    entry_id,
                    results,
                    provider_name,
                    model_name,
                    err_msg: None,
                },
                Err(e) => AiJobOutcome {
                    entry_id,
                    results: Vec::new(),
                    provider_name,
                    model_name,
                    err_msg: Some(e.to_string()),
                },
            };
            let _ = tx.send(msg);
        });

        Ok(())
    }

    fn poll_ai_result(&mut self) -> Result<()> {
        let outcome = match self.ai_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(msg)) => {
                self.ai_rx = None;
                self.busy_ai = false;
                Some(msg)
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.ai_rx = None;
                self.busy_ai = false;
                self.notify("Фоновый поток ИИ завершился неожиданно.", ToastLevel::Error);
                self.update_subtitle()?;
                None
            }
            _ => None,
        };

        let Some(outcome) = outcome else {
            return Ok(());
        };

        if let Some(err) = outcome.err_msg {
            self.notify(format!("Ошибка ИИ: {err}"), ToastLevel::Error);
            self.update_subtitle()?;
            return Ok(());
        }
        let Some(res) = outcome.results.first().filter(|r| !r.translation.is_empty()) else {
            self.notify("ИИ не вернул перевод.", ToastLevel::Warning);
            self.update_subtitle()?;
            return Ok(());
        };

        self.db.save_ai_result(
            outcome.entry_id,
            &res.translation,
            &res.note,
            res.needs_review,
            &res.warnings,
            &outcome.provider_name,
            &outcome.model_name,
            None,
            false,
        )?;

        if let Some(fresh) = self.db.get_by_id(outcome.entry_id)? {
            for (i, item) in self.entries.iter().enumerate() {
                if item.id == outcome.entry_id {
                    let ai_tr = fresh.ai_translation.clone();
                    self.entries[i] = fresh;
                    if self.current_index == Some(i) {
                        self.editor.set_text(&ai_tr);
                        self.refresh_live_warnings();
                    }
                    break;
                }
            }
        }
        self.update_subtitle()?;
        self.notify("Получен новый вариант от ИИ!", ToastLevel::Info);
        Ok(())
    }

    fn handle_modal_key(&mut self, key: KeyEvent) -> Result<()> {
        match &mut self.modal {
            ModalState::None => {}
            ModalState::Retranslate { input } => match key.code {
                KeyCode::Esc => {
                    self.modal = ModalState::None;
                }
                KeyCode::Enter => {
                    let hint = input.text.trim().to_string();
                    self.modal = ModalState::None;
                    self.start_ai_retranslate(hint)?;
                }
                _ => {
                    input.handle_key(key);
                }
            },
            ModalState::Glossary {
                src,
                tgt,
                note,
                field,
            } => match key.code {
                KeyCode::Esc => {
                    self.modal = ModalState::None;
                }
                KeyCode::Tab | KeyCode::Down => {
                    *field = (*field + 1) % 3;
                }
                KeyCode::BackTab | KeyCode::Up => {
                    *field = (*field + 2) % 3;
                }
                KeyCode::Enter => {
                    let s = src.text.trim().to_string();
                    let t = tgt.text.trim().to_string();
                    let n = note.text.trim().to_string();
                    if *field < 2 && (s.is_empty() || t.is_empty()) {
                        *field += 1;
                    } else if !s.is_empty() && !t.is_empty() {
                        self.modal = ModalState::None;
                        self.glossary.add_term(s.clone(), t.clone(), n)?;
                        self.notify(format!("Добавлено в глоссарий: {s} => {t}"), ToastLevel::Info);
                    } else {
                        self.modal = ModalState::None;
                    }
                }
                _ => match *field {
                    0 => {
                        src.handle_key(key);
                    }
                    1 => {
                        tgt.handle_key(key);
                    }
                    _ => {
                        note.handle_key(key);
                    }
                },
            },
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) -> Result<()> {
        if key.kind == KeyEventKind::Release {
            return Ok(());
        }

        if !matches!(self.modal, ModalState::None) {
            return self.handle_modal_key(key);
        }

        // Global shortcuts (work regardless of focused pane)
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            match key.code {
                KeyCode::Char('q') | KeyCode::Char('Q') => {
                    self.should_quit = true;
                    return Ok(());
                }
                KeyCode::Char('s') | KeyCode::Char('S') => return self.action_approve_editor(),
                KeyCode::Char('a') | KeyCode::Char('A') => return self.action_approve_ai(),
                KeyCode::Char('b') | KeyCode::Char('B') => return self.action_approve_file(),
                KeyCode::Char('r') | KeyCode::Char('R') => {
                    self.open_retranslate_modal();
                    return Ok(());
                }
                KeyCode::Char('g') | KeyCode::Char('G') => {
                    self.modal = ModalState::Glossary {
                        src: LineInput::default(),
                        tgt: LineInput::default(),
                        note: LineInput::default(),
                        field: 0,
                    };
                    return Ok(());
                }
                KeyCode::Char('k') | KeyCode::Char('K') => return self.action_mark_needs_review(),
                KeyCode::Char('x') | KeyCode::Char('X') => return self.action_mark_skipped(),
                KeyCode::Char('f') | KeyCode::Char('F') => return self.action_cycle_filter(),
                KeyCode::Char('e') | KeyCode::Char('E') => return self.action_toggle_warnings(),
                KeyCode::Char('n') | KeyCode::Char('N') => return self.action_toggle_notes(),
                KeyCode::Char('w') | KeyCode::Char('W') => return self.action_apply_disk(),
                _ => {}
            }
        }

        match key.code {
            KeyCode::F(2) => return self.action_prev_entry(),
            KeyCode::F(3) => return self.action_next_entry(),
            KeyCode::F(5) => return self.action_prev_page(),
            KeyCode::F(6) => return self.action_next_page(),
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::EntryList => Focus::Editor,
                    Focus::Editor => Focus::Search,
                    Focus::Search => Focus::EntryList,
                };
                return Ok(());
            }
            KeyCode::BackTab => {
                self.focus = match self.focus {
                    Focus::EntryList => Focus::Search,
                    Focus::Search => Focus::Editor,
                    Focus::Editor => Focus::EntryList,
                };
                return Ok(());
            }
            KeyCode::Esc if self.focus != Focus::EntryList => {
                self.focus = Focus::EntryList;
                return Ok(());
            }
            _ => {}
        }

        match self.focus {
            Focus::EntryList => match key.code {
                KeyCode::Up | KeyCode::Char('k') => self.action_prev_entry()?,
                KeyCode::Down | KeyCode::Char('j') => self.action_next_entry()?,
                KeyCode::PageUp => {
                    let cur = self.current_index.unwrap_or(0);
                    let target = cur.saturating_sub(15);
                    self.select_index(target)?;
                }
                KeyCode::PageDown => {
                    if !self.entries.is_empty() {
                        let cur = self.current_index.unwrap_or(0);
                        let target = (cur + 15).min(self.entries.len() - 1);
                        self.select_index(target)?;
                    }
                }
                KeyCode::Home => {
                    if !self.entries.is_empty() {
                        self.select_index(0)?;
                    }
                }
                KeyCode::End => {
                    if !self.entries.is_empty() {
                        self.select_index(self.entries.len() - 1)?;
                    }
                }
                KeyCode::Enter => {
                    self.focus = Focus::Editor;
                }
                KeyCode::Char('/') => {
                    self.focus = Focus::Search;
                }
                _ => {}
            },
            Focus::Search => match key.code {
                KeyCode::Enter => {
                    self.applied_search = self.search_input.text.trim().to_string();
                    self.page = 0;
                    self.reload_entries(0)?;
                    self.focus = Focus::EntryList;
                }
                _ => {
                    self.search_input.handle_key(key);
                }
            },
            Focus::Editor => {
                if self.editor.handle_key(key) {
                    self.refresh_live_warnings();
                }
            }
        }
        Ok(())
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) -> Result<()> {
        if !matches!(self.modal, ModalState::None) {
            return Ok(());
        }
        let (x, y) = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if rect_contains(self.hitboxes.filter_btn, x, y) {
                    self.action_cycle_filter()?;
                } else if rect_contains(self.hitboxes.search_box, x, y) {
                    self.focus = Focus::Search;
                } else if rect_contains(self.hitboxes.entry_list, x, y) {
                    self.focus = Focus::EntryList;
                    let inner_y = y.saturating_sub(self.hitboxes.entry_list.y + 1) as usize;
                    let offset = self.list_state.offset();
                    let clicked = offset + inner_y;
                    if clicked < self.entries.len() {
                        self.select_index(clicked)?;
                    }
                } else if rect_contains(self.hitboxes.prev_page_btn, x, y) {
                    self.action_prev_page()?;
                } else if rect_contains(self.hitboxes.next_page_btn, x, y) {
                    self.action_next_page()?;
                } else if rect_contains(self.hitboxes.editor_box, x, y) {
                    self.focus = Focus::Editor;
                } else if rect_contains(self.hitboxes.action_buttons[0], x, y) {
                    self.action_approve_editor()?;
                } else if rect_contains(self.hitboxes.action_buttons[1], x, y) {
                    self.action_approve_ai()?;
                } else if rect_contains(self.hitboxes.action_buttons[2], x, y) {
                    self.action_approve_file()?;
                } else if rect_contains(self.hitboxes.action_buttons[3], x, y) {
                    self.open_retranslate_modal();
                } else if rect_contains(self.hitboxes.action_buttons[4], x, y) {
                    self.action_mark_needs_review()?;
                } else if rect_contains(self.hitboxes.action_buttons[5], x, y) {
                    self.action_apply_disk()?;
                }
            }
            MouseEventKind::ScrollUp => {
                if rect_contains(self.hitboxes.entry_list, x, y) {
                    self.action_prev_entry()?;
                }
            }
            MouseEventKind::ScrollDown => {
                if rect_contains(self.hitboxes.entry_list, x, y) {
                    self.action_next_entry()?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn draw(&mut self, frame: &mut Frame) {
        let size = frame.area();

        // Expire old toast after 5 seconds
        if let Some(ref t) = self.toast {
            if t.created_at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
            }
        }

        let root_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2), // Header + subtitle
                Constraint::Min(10),   // Main split
                Constraint::Length(1), // Toast / status line
                Constraint::Length(1), // Footer bindings
            ])
            .split(size);

        // Header bar
        let header_lines = vec![
            Line::from(vec![
                Span::styled(
                    format!(
                        " Space Station Pulsar Translator ({} -> {}) ",
                        self.cfg.source_lang, self.cfg.target_lang
                    ),
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  Tab: фокус | /: поиск | F2/F3: запись | F5/F6: стр."),
            ]),
            Line::from(Span::styled(
                format!(" {}", self.subtitle),
                Style::default().fg(Color::Gray),
            )),
        ];
        frame.render_widget(Paragraph::new(header_lines), root_chunks[0]);

        // Main horizontal split (38% left / 62% right)
        let panes = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
            .split(root_chunks[1]);

        self.draw_left_pane(frame, panes[0]);
        self.draw_right_pane(frame, panes[1]);

        // Toast line
        if let Some(ref toast) = self.toast {
            let style = match toast.level {
                ToastLevel::Info => Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                ToastLevel::Warning => {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                }
                ToastLevel::Error => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            };
            frame.render_widget(
                Paragraph::new(format!(" {}", toast.message)).style(style),
                root_chunks[2],
            );
        }

        // Footer keybindings
        let footer = Paragraph::new(Line::from(vec![
            Span::styled(" ^S", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw(" Принять "),
            Span::styled("^A", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" ИИ "),
            Span::styled("^B", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" Файл "),
            Span::styled("^R", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(" ИИ+подсказка "),
            Span::styled("^G", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw(" Глоссарий "),
            Span::styled("^K", Style::default().fg(Color::Yellow)),
            Span::raw(" Отложить "),
            Span::styled("^X", Style::default().fg(Color::DarkGray)),
            Span::raw(" Оригинал "),
            Span::styled("^F", Style::default().fg(Color::Blue)),
            Span::raw(" Фильтр "),
            Span::styled("^E", Style::default().fg(Color::Red)),
            Span::raw(" Warn "),
            Span::styled("^N", Style::default().fg(Color::Yellow)),
            Span::raw(" Notes "),
            Span::styled("^W", Style::default().fg(Color::Green)),
            Span::raw(" Записать "),
            Span::styled("^Q", Style::default().fg(Color::Red)),
            Span::raw(" Выход"),
        ]))
        .style(Style::default().bg(Color::DarkGray).fg(Color::White));
        frame.render_widget(footer, root_chunks[3]);

        // Modal overlay
        self.draw_modal(frame, size);
    }

    fn draw_left_pane(&mut self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Filter button
                Constraint::Length(3), // Search box
                Constraint::Min(5),    // Entry list
                Constraint::Length(3), // Pager
            ])
            .split(area);

        self.hitboxes.filter_btn = chunks[0];
        self.hitboxes.search_box = chunks[1];
        self.hitboxes.entry_list = chunks[2];

        // Filter button
        let filter_p = Paragraph::new(self.filter_label())
            .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL).title("Статус"));
        frame.render_widget(filter_p, chunks[0]);

        // Search input
        let search_border = if self.focus == Focus::Search {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let search_display = if self.search_input.text.is_empty() && self.focus != Focus::Search {
            Span::styled(
                "Поиск (файл / ключ / текст) + Enter",
                Style::default().fg(Color::DarkGray),
            )
        } else {
            Span::raw(self.search_input.text.as_str())
        };
        let search_p = Paragraph::new(Line::from(search_display)).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(search_border)
                .title("Поиск (/)"),
        );
        frame.render_widget(search_p, chunks[1]);
        if self.focus == Focus::Search && matches!(self.modal, ModalState::None) {
            let cx = chunks[1].x + 1 + self.search_input.cursor_display_x();
            let max_x = chunks[1].x + chunks[1].width.saturating_sub(2);
            frame.set_cursor_position((cx.min(max_x), chunks[1].y + 1));
        }

        // Entry list
        let list_border = if self.focus == Focus::EntryList {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let inner_w = chunks[2].width.saturating_sub(4) as usize;
        let max_key_len = inner_w.saturating_sub(8).max(16).min(36);
        let items: Vec<ListItem> = self
            .entries
            .iter()
            .map(|e| {
                let badge = status_badge(&e.status);
                let warn_mark = if e.warnings.is_empty() { "" } else { "!" };
                let note_mark = if e.ai_notes.is_empty() { "" } else { "*" };
                let short_key = truncate_chars(&e.full_key(), max_key_len);
                let line = Line::from(vec![
                    Span::styled(
                        format!("[{badge}{warn_mark}{note_mark}] "),
                        Style::default().fg(status_color(&e.status)),
                    ),
                    Span::raw(short_key),
                ]);
                ListItem::new(line)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(list_border)
                    .title(format!("Записи ({})", self.entries.len())),
            )
            .highlight_style(
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            );
        frame.render_stateful_widget(list, chunks[2], &mut self.list_state);

        // Pager
        let pager_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(9),
                Constraint::Min(10),
                Constraint::Length(9),
            ])
            .split(chunks[3]);
        self.hitboxes.prev_page_btn = pager_chunks[0];
        self.hitboxes.next_page_btn = pager_chunks[2];

        let prev_btn = Paragraph::new(" ◄ F5 ").block(Block::default().borders(Borders::ALL));
        let page_lbl = Paragraph::new(format!(
            "Стр. {}/{} ({} шт.)",
            self.page + 1,
            self.total_pages(),
            self.total_matching
        ))
        .block(Block::default().borders(Borders::ALL));
        let next_btn = Paragraph::new(" F6 ► ").block(Block::default().borders(Borders::ALL));
        frame.render_widget(prev_btn, pager_chunks[0]);
        frame.render_widget(page_lbl, pager_chunks[1]);
        frame.render_widget(next_btn, pager_chunks[2]);
    }

    fn draw_right_pane(&mut self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(5), // Meta
                Constraint::Min(4),    // Source
                Constraint::Min(4),    // AI draft
                Constraint::Length(4), // AI note
                Constraint::Length(8), // Multi-line Editor
                Constraint::Length(4), // Live warnings
                Constraint::Length(3), // Actions bar
            ])
            .split(area);

        self.hitboxes.editor_box = chunks[4];

        if let Some(entry) = self.current_entry().cloned() {
            // Meta
            let ctx = format_context(&entry);
            let run_tag = entry
                .last_run_id
                .map(|r| format!("  |  Run #{r}"))
                .unwrap_or_default();
            let model_tag = if entry.model.is_empty() {
                String::new()
            } else {
                format!("  |  Модель: {}/{}", entry.provider, entry.model)
            };
            let mut meta_lines = vec![
                format!("#{}  |  {}  |  {}", entry.id, entry.rel_path, entry.full_key()),
                format!(
                    "Тип: {}  |  Статус: {}{}{}",
                    entry.entry_kind, entry.status, run_tag, model_tag
                ),
            ];
            if !ctx.is_empty() {
                meta_lines.push(format!("Контекст: {ctx}"));
            }
            let meta_p = Paragraph::new(meta_lines.join("\n"))
                .wrap(Wrap { trim: false })
                .block(Block::default().borders(Borders::ALL).title("Метаданные"));
            frame.render_widget(meta_p, chunks[0]);

            // Source
            let src_p = Paragraph::new(entry.source_text.as_str())
                .wrap(Wrap { trim: false })
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(format!("Оригинал ({})", self.cfg.source_lang)),
                );
            frame.render_widget(src_p, chunks[1]);

            // AI draft
            let ai_text = if entry.ai_translation.is_empty() {
                "(нет черновика ИИ)"
            } else {
                entry.ai_translation.as_str()
            };
            let ai_p = Paragraph::new(ai_text)
                .wrap(Wrap { trim: false })
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(format!("Черновик ИИ ({})", self.cfg.target_lang)),
                );
            frame.render_widget(ai_p, chunks[2]);

            // AI note
            let note_text = if entry.ai_notes.is_empty() {
                "(заметок нет)"
            } else {
                entry.ai_notes.as_str()
            };
            let note_border = if entry.ai_notes.is_empty() {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default().fg(Color::Yellow)
            };
            let note_p = Paragraph::new(note_text)
                .wrap(Wrap { trim: false })
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(note_border)
                        .title("Заметка ИИ (идиомы / шутки / адаптация)"),
                );
            frame.render_widget(note_p, chunks[3]);
        } else {
            let empty_p = Paragraph::new("Нет записей под текущий фильтр.")
                .block(Block::default().borders(Borders::ALL).title("Метаданные"));
            frame.render_widget(empty_p, chunks[0]);
            frame.render_widget(Block::default().borders(Borders::ALL).title("Оригинал"), chunks[1]);
            frame.render_widget(Block::default().borders(Borders::ALL).title("Черновик ИИ"), chunks[2]);
            frame.render_widget(Block::default().borders(Borders::ALL).title("Заметка ИИ"), chunks[3]);
        }

        // Multi-line Editor
        let editor_inner_h = chunks[4].height.saturating_sub(2) as usize;
        self.editor.ensure_visible(editor_inner_h);
        let editor_border = if self.focus == Focus::Editor {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::Cyan)
        };
        let visible_lines: Vec<Line> = self
            .editor
            .lines
            .iter()
            .skip(self.editor.scroll_row)
            .take(editor_inner_h.max(1))
            .map(|l| Line::from(l.as_str()))
            .collect();
        let editor_p = Paragraph::new(visible_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(editor_border)
                .title(format!(
                    "Перевод ({}) — редактирование [стр. {}:{}]",
                    self.cfg.target_lang,
                    self.editor.row + 1,
                    self.editor.col + 1
                )),
        );
        frame.render_widget(editor_p, chunks[4]);
        if self.focus == Focus::Editor && matches!(self.modal, ModalState::None) {
            let cy = chunks[4].y + 1 + (self.editor.row.saturating_sub(self.editor.scroll_row)) as u16;
            let cx = chunks[4].x + 1 + self.editor.cursor_display_x();
            let max_x = chunks[4].x + chunks[4].width.saturating_sub(2);
            let max_y = chunks[4].y + chunks[4].height.saturating_sub(2);
            frame.set_cursor_position((cx.min(max_x), cy.min(max_y)));
        }

        // Live validation box
        let (warn_text, warn_style) = if self.current_entry().is_none() {
            (String::new(), Style::default().fg(Color::DarkGray))
        } else if self.editor.text().trim().is_empty() {
            (
                "Перевод пока пуст.".to_string(),
                Style::default().fg(Color::DarkGray),
            )
        } else if self.live_warnings.is_empty() {
            (
                "✓ Синтаксис, переменные и BBCode в порядке.".to_string(),
                Style::default().fg(Color::Green),
            )
        } else {
            let joined = self
                .live_warnings
                .iter()
                .map(|w| format!("! {w}"))
                .collect::<Vec<_>>()
                .join("\n");
            (joined, Style::default().fg(Color::Red))
        };
        let warn_p = Paragraph::new(warn_text)
            .style(warn_style)
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(warn_style)
                    .title("Валидация"),
            );
        frame.render_widget(warn_p, chunks[5]);

        // Actions bar (6 clickable buttons)
        let btn_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Ratio(1, 6),
                Constraint::Ratio(1, 6),
                Constraint::Ratio(1, 6),
                Constraint::Ratio(1, 6),
                Constraint::Ratio(1, 6),
                Constraint::Ratio(1, 6),
            ])
            .split(chunks[6]);

        let labels = [
            ("Принять ^S", Color::Green),
            ("ИИ как есть ^A", Color::Cyan),
            ("Весь файл ^B", Color::Cyan),
            ("ИИ+подсказка ^R", Color::Yellow),
            ("Отложить ^K", Color::Gray),
            ("Записать ^W", Color::Green),
        ];
        for (i, (label, color)) in labels.iter().enumerate() {
            self.hitboxes.action_buttons[i] = btn_chunks[i];
            let btn = Paragraph::new(*label)
                .style(Style::default().fg(*color))
                .block(Block::default().borders(Borders::ALL));
            frame.render_widget(btn, btn_chunks[i]);
        }
    }

    fn draw_modal(&self, frame: &mut Frame, area: Rect) {
        match &self.modal {
            ModalState::None => {}
            ModalState::Retranslate { input } => {
                let popup = centered_rect(72, 9, area);
                frame.render_widget(Clear, popup);
                let block = Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Yellow))
                    .title("Переперевести строку через ИИ (Enter — отправить, Esc — отмена)");
                let inner = block.inner(popup);
                frame.render_widget(block, popup);

                let rows = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(2),
                        Constraint::Length(3),
                        Constraint::Min(1),
                    ])
                    .split(inner);

                let desc = Paragraph::new(
                    "Необязательная подсказка (напр. «обыграй шутку с хонком», «сделай короче»):",
                )
                .wrap(Wrap { trim: false });
                frame.render_widget(desc, rows[0]);

                let inp = Paragraph::new(input.text.as_str()).block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(Color::Cyan))
                        .title("Подсказка"),
                );
                frame.render_widget(inp, rows[1]);

                let cx = rows[1].x + 1 + input.cursor_display_x();
                let max_x = rows[1].x + rows[1].width.saturating_sub(2);
                frame.set_cursor_position((cx.min(max_x), rows[1].y + 1));
            }
            ModalState::Glossary {
                src,
                tgt,
                note,
                field,
            } => {
                let popup = centered_rect(72, 14, area);
                frame.render_widget(Clear, popup);
                let block = Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Magenta))
                    .title(format!(
                        "Добавить термин в глоссарий ({}) — Tab: поле, Enter: сохранить, Esc: отмена",
                        self.cfg.target_lang
                    ));
                let inner = block.inner(popup);
                frame.render_widget(block, popup);

                let rows = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(3),
                        Constraint::Length(3),
                        Constraint::Length(3),
                        Constraint::Min(1),
                    ])
                    .split(inner);

                let fields: [(&str, &LineInput, usize); 3] = [
                    ("Оригинал (EN), напр. robust", src, 0),
                    ("Перевод, напр. робастный", tgt, 1),
                    ("Пояснение (необязательно)", note, 2),
                ];

                for (title, inp, idx) in fields {
                    let active = *field == idx;
                    let border = if active {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    let p = Paragraph::new(inp.text.as_str()).block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_style(border)
                            .title(title),
                    );
                    frame.render_widget(p, rows[idx]);
                    if active {
                        let cx = rows[idx].x + 1 + inp.cursor_display_x();
                        let max_x = rows[idx].x + rows[idx].width.saturating_sub(2);
                        frame.set_cursor_position((cx.min(max_x), rows[idx].y + 1));
                    }
                }
            }
        }
    }
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width.saturating_sub(2)).max(20);
    let h = height.min(area.height.saturating_sub(2)).max(6);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

pub fn launch_tui(
    cfg: &AppConfig,
    db: &TranslationDB,
    glossary: &mut Glossary,
    opts: TuiOptions,
) -> Result<i32> {
    let mut app = TuiApp::new(cfg, db, glossary, opts)?;
    let mut guard = TerminalGuard::new()?;

    while !app.should_quit {
        app.poll_ai_result()?;
        guard.terminal.draw(|f| app.draw(f))?;

        if event::poll(Duration::from_millis(80))? {
            match event::read()? {
                Event::Key(key) => app.handle_key(key)?,
                Event::Mouse(mouse) => app.handle_mouse(mouse)?,
                Event::Paste(text) => {
                    for ch in text.chars() {
                        if ch == '\r' {
                            continue;
                        }
                        if ch == '\n' {
                            if app.focus == Focus::Editor && matches!(app.modal, ModalState::None) {
                                app.editor.insert_newline();
                            }
                        } else {
                            match &mut app.modal {
                                ModalState::Retranslate { input } => input.insert_char(ch),
                                ModalState::Glossary {
                                    src,
                                    tgt,
                                    note,
                                    field,
                                } => match *field {
                                    0 => src.insert_char(ch),
                                    1 => tgt.insert_char(ch),
                                    _ => note.insert_char(ch),
                                },
                                ModalState::None => match app.focus {
                                    Focus::Search => app.search_input.insert_char(ch),
                                    Focus::Editor => app.editor.insert_char(ch),
                                    Focus::EntryList => {}
                                },
                            }
                        }
                    }
                    if app.focus == Focus::Editor {
                        app.refresh_live_warnings();
                    }
                }
                _ => {}
            }
        }
    }

    Ok(0)
}
