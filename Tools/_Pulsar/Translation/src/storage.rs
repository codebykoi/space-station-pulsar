//! SQLite translation state database for resumable AI translation, run tracking, and human review.
//! 100% schema-compatible with `.state/ru-RU.sqlite3` created by the Python version.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use indexmap::IndexMap;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use rusqlite::{params, params_from_iter, types::Value as SqlValue, Connection, Row};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const VALID_STATUSES: &[&str] = &[
    "untranslated",
    "ai_draft",
    "needs_review",
    "approved",
    "outdated",
    "skipped",
];

pub fn sha256_text(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    // First 8 bytes = 16 hex chars, identical to Python's hexdigest()[:16]
    let mut out = String::with_capacity(16);
    for b in &digest[..8] {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn utc_now_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct TranslationEntry {
    pub id: i64,
    pub rel_path: String,
    pub key: String,
    pub attr: String,
    pub entry_kind: String, // "ftl" | "entity" | "yaml_extracted" | "guidebook" | "map"
    pub is_term: bool,
    pub source_text: String,
    pub source_hash: String,
    pub context: Value,
    pub is_reference_only: bool,
    pub ai_translation: String,
    pub ai_notes: String,
    pub human_translation: String,
    pub status: String,
    pub warnings: Vec<String>,
    pub provider: String,
    pub model: String,
    pub updated_at: String,
    pub last_run_id: Option<i64>,
}

impl TranslationEntry {
    pub fn full_key(&self) -> String {
        if self.attr.is_empty() {
            self.key.clone()
        } else {
            format!("{}.{}", self.key, self.attr)
        }
    }

    pub fn effective_translation(&self) -> &str {
        if !self.human_translation.is_empty() {
            &self.human_translation
        } else if !self.ai_translation.is_empty() {
            &self.ai_translation
        } else {
            ""
        }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct TranslationRun {
    pub id: i64,
    pub started_at: String,
    pub finished_at: String,
    pub provider: String,
    pub model: String,
    pub path_filter: String,
    pub entry_kind: String,
    pub two_pass: bool,
    pub total_planned: i64,
    pub translated_count: i64,
    pub needs_review_count: i64,
    pub warning_count: i64,
    pub error_count: i64,
    pub status: String,
    pub notes: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost_usd: f64,
}

impl TranslationRun {
    pub fn total_tokens(&self) -> i64 {
        self.prompt_tokens + self.completion_tokens
    }
}

#[derive(Debug, Clone, Default)]
pub struct TotalUsage {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: i64,
    pub reasoning_tokens: i64,
    pub total_tokens: i64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Default)]
pub struct QueryFilter {
    pub statuses: Option<Vec<String>>,
    pub path_prefix: Option<String>,
    pub entry_kind: Option<String>,
    pub warnings_only: bool,
    pub exclude_references: bool,
    pub search: Option<String>,
    pub run_id: Option<i64>,
    pub has_notes_only: bool,
    pub ids: Option<Vec<i64>>,
    pub rel_paths: Option<Vec<String>>,
    pub limit: Option<usize>,
    pub offset: usize,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct FileProgress {
    pub rel_path: String,
    pub total: i64,
    pub approved: i64,
    pub ai_draft: i64,
    pub needs_review: i64,
    pub outdated: i64,
    pub untranslated: i64,
    pub skipped: i64,
    pub warnings: i64,
    pub with_notes: i64,
    pub translated: i64,
    pub pct_translated: f64,
    pub pct_approved: f64,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct FolderStats {
    pub folder: String,
    pub total: i64,
    pub translatable: i64,
    pub approved: i64,
    pub ai_pending: i64,
    pub outdated: i64,
    pub untranslated: i64,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DbStats {
    pub total: i64,
    pub translatable: i64,
    pub warnings: i64,
    pub references: i64,
    pub with_notes: i64,
    pub by_status: HashMap<String, i64>,
    pub by_folder: Vec<FolderStats>,
}

#[allow(dead_code)]
pub struct TranslationDB {
    pub db_path: PathBuf,
    pub conn: Connection,
}

impl TranslationDB {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create state dir {}", parent.display()))?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("Failed to open SQLite DB {}", db_path.display()))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=10000;")?;
        let db = Self {
            db_path: db_path.to_path_buf(),
            conn,
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                rel_path TEXT NOT NULL,
                key TEXT NOT NULL,
                attr TEXT NOT NULL DEFAULT '',
                entry_kind TEXT NOT NULL DEFAULT 'ftl',
                is_term INTEGER NOT NULL DEFAULT 0,
                source_text TEXT NOT NULL,
                source_hash TEXT NOT NULL,
                context TEXT NOT NULL DEFAULT '{}',
                is_reference_only INTEGER NOT NULL DEFAULT 0,
                ai_translation TEXT NOT NULL DEFAULT '',
                ai_notes TEXT NOT NULL DEFAULT '',
                human_translation TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'untranslated',
                warnings TEXT NOT NULL DEFAULT '[]',
                provider TEXT NOT NULL DEFAULT '',
                model TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT '',
                last_run_id INTEGER DEFAULT NULL,
                UNIQUE(rel_path, key, attr)
            );

            CREATE INDEX IF NOT EXISTS idx_entries_status ON entries(status);
            CREATE INDEX IF NOT EXISTS idx_entries_path ON entries(rel_path);
            CREATE INDEX IF NOT EXISTS idx_entries_kind ON entries(entry_kind);

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                entry_id INTEGER NOT NULL,
                author TEXT NOT NULL,
                old_text TEXT NOT NULL,
                new_text TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                FOREIGN KEY(entry_id) REFERENCES entries(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                started_at TEXT NOT NULL,
                finished_at TEXT NOT NULL DEFAULT '',
                provider TEXT NOT NULL,
                model TEXT NOT NULL,
                path_filter TEXT NOT NULL DEFAULT '',
                entry_kind TEXT NOT NULL DEFAULT '',
                two_pass INTEGER NOT NULL DEFAULT 0,
                total_planned INTEGER NOT NULL DEFAULT 0,
                translated_count INTEGER NOT NULL DEFAULT 0,
                needs_review_count INTEGER NOT NULL DEFAULT 0,
                warning_count INTEGER NOT NULL DEFAULT 0,
                error_count INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'running',
                notes TEXT NOT NULL DEFAULT '',
                prompt_tokens INTEGER NOT NULL DEFAULT 0,
                completion_tokens INTEGER NOT NULL DEFAULT 0,
                cached_tokens INTEGER NOT NULL DEFAULT 0,
                reasoning_tokens INTEGER NOT NULL DEFAULT 0,
                cost_usd REAL NOT NULL DEFAULT 0.0
            );
            ",
        )?;

        let entry_cols = self.table_columns("entries")?;
        if !entry_cols.contains("last_run_id") {
            self.conn
                .execute("ALTER TABLE entries ADD COLUMN last_run_id INTEGER DEFAULT NULL;", [])?;
        }
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entries_run ON entries(last_run_id);",
            [],
        )?;

        let run_cols = self.table_columns("runs")?;
        for (col_name, col_def) in [
            ("prompt_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("completion_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("cached_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("reasoning_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("cost_usd", "REAL NOT NULL DEFAULT 0.0"),
        ] {
            if !run_cols.contains(col_name) {
                self.conn.execute(
                    &format!("ALTER TABLE runs ADD COLUMN {col_name} {col_def};"),
                    [],
                )?;
            }
        }

        Ok(())
    }

    fn table_columns(&self, table: &str) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let cols = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<std::result::Result<HashSet<_>, _>>()?;
        Ok(cols)
    }

    pub fn begin_transaction(&self) -> Result<()> {
        self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        Ok(())
    }

    pub fn commit_transaction(&self) -> Result<()> {
        self.conn.execute_batch("COMMIT;")?;
        Ok(())
    }

    pub fn rollback_transaction(&self) {
        let _ = self.conn.execute_batch("ROLLBACK;");
    }

    fn row_to_entry(row: &Row) -> rusqlite::Result<TranslationEntry> {
        let ctx_str: String = row.get("context")?;
        let warn_str: String = row.get("warnings")?;
        let context: Value =
            serde_json::from_str(&ctx_str).unwrap_or_else(|_| Value::Object(Default::default()));
        let warnings: Vec<String> = serde_json::from_str(&warn_str).unwrap_or_default();
        Ok(TranslationEntry {
            id: row.get("id")?,
            rel_path: row.get("rel_path")?,
            key: row.get("key")?,
            attr: row.get("attr")?,
            entry_kind: row.get("entry_kind")?,
            is_term: row.get::<_, i64>("is_term")? != 0,
            source_text: row.get("source_text")?,
            source_hash: row.get("source_hash")?,
            context,
            is_reference_only: row.get::<_, i64>("is_reference_only")? != 0,
            ai_translation: row.get("ai_translation")?,
            ai_notes: row.get("ai_notes")?,
            human_translation: row.get("human_translation")?,
            status: row.get("status")?,
            warnings,
            provider: row.get("provider")?,
            model: row.get("model")?,
            updated_at: row.get("updated_at")?,
            last_run_id: row.get("last_run_id")?,
        })
    }

    fn row_to_run(row: &Row) -> rusqlite::Result<TranslationRun> {
        Ok(TranslationRun {
            id: row.get("id")?,
            started_at: row.get("started_at")?,
            finished_at: row.get("finished_at")?,
            provider: row.get("provider")?,
            model: row.get("model")?,
            path_filter: row.get("path_filter")?,
            entry_kind: row.get("entry_kind")?,
            two_pass: row.get::<_, i64>("two_pass")? != 0,
            total_planned: row.get("total_planned")?,
            translated_count: row.get("translated_count")?,
            needs_review_count: row.get("needs_review_count")?,
            warning_count: row.get("warning_count")?,
            error_count: row.get("error_count")?,
            status: row.get("status")?,
            notes: row.get("notes")?,
            prompt_tokens: row.get::<_, Option<i64>>("prompt_tokens")?.unwrap_or(0),
            completion_tokens: row.get::<_, Option<i64>>("completion_tokens")?.unwrap_or(0),
            cached_tokens: row.get::<_, Option<i64>>("cached_tokens")?.unwrap_or(0),
            reasoning_tokens: row.get::<_, Option<i64>>("reasoning_tokens")?.unwrap_or(0),
            cost_usd: row.get::<_, Option<f64>>("cost_usd")?.unwrap_or(0.0),
        })
    }

    // ------------------------------------------------------------------
    // Run tracking
    // ------------------------------------------------------------------

    pub fn create_run(
        &self,
        provider: &str,
        model: &str,
        path_filter: &str,
        entry_kind: &str,
        two_pass: bool,
        total_planned: i64,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO runs (started_at, provider, model, path_filter, entry_kind, two_pass, total_planned, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'running')",
            params![
                utc_now_iso(),
                provider,
                model,
                path_filter,
                entry_kind,
                i64::from(two_pass),
                total_planned,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_run_progress(
        &self,
        run_id: i64,
        translated_count: i64,
        needs_review_count: i64,
        warning_count: i64,
        error_count: i64,
        prompt_tokens: Option<i64>,
        completion_tokens: Option<i64>,
        cached_tokens: Option<i64>,
        reasoning_tokens: Option<i64>,
        cost_usd: Option<f64>,
        status: Option<&str>,
        notes: Option<&str>,
    ) -> Result<()> {
        if let Some(st) = status {
            let finished = if matches!(st, "completed" | "interrupted" | "failed") {
                utc_now_iso()
            } else {
                String::new()
            };
            self.conn.execute(
                "UPDATE runs
                 SET translated_count = ?1, needs_review_count = ?2, warning_count = ?3,
                     error_count = ?4,
                     prompt_tokens = COALESCE(?5, prompt_tokens),
                     completion_tokens = COALESCE(?6, completion_tokens),
                     cached_tokens = COALESCE(?7, cached_tokens),
                     reasoning_tokens = COALESCE(?8, reasoning_tokens),
                     cost_usd = COALESCE(?9, cost_usd),
                     status = ?10, finished_at = ?11, notes = COALESCE(?12, notes)
                 WHERE id = ?13",
                params![
                    translated_count,
                    needs_review_count,
                    warning_count,
                    error_count,
                    prompt_tokens,
                    completion_tokens,
                    cached_tokens,
                    reasoning_tokens,
                    cost_usd,
                    st,
                    finished,
                    notes,
                    run_id,
                ],
            )?;
        } else {
            self.conn.execute(
                "UPDATE runs
                 SET translated_count = ?1, needs_review_count = ?2, warning_count = ?3, error_count = ?4,
                     prompt_tokens = COALESCE(?5, prompt_tokens),
                     completion_tokens = COALESCE(?6, completion_tokens),
                     cached_tokens = COALESCE(?7, cached_tokens),
                     reasoning_tokens = COALESCE(?8, reasoning_tokens),
                     cost_usd = COALESCE(?9, cost_usd)
                 WHERE id = ?10",
                params![
                    translated_count,
                    needs_review_count,
                    warning_count,
                    error_count,
                    prompt_tokens,
                    completion_tokens,
                    cached_tokens,
                    reasoning_tokens,
                    cost_usd,
                    run_id,
                ],
            )?;
        }
        Ok(())
    }

    pub fn list_runs(&self, limit: usize) -> Result<Vec<TranslationRun>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM runs ORDER BY id DESC LIMIT ?1")?;
        let rows = stmt
            .query_map([limit as i64], Self::row_to_run)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_run(&self, run_id: i64) -> Result<Option<TranslationRun>> {
        let mut stmt = self.conn.prepare("SELECT * FROM runs WHERE id = ?1")?;
        let mut rows = stmt.query_map([run_id], Self::row_to_run)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn get_latest_run(&self) -> Result<Option<TranslationRun>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM runs ORDER BY id DESC LIMIT 1")?;
        let mut rows = stmt.query_map([], Self::row_to_run)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn get_total_usage(&self) -> Result<TotalUsage> {
        let row = self.conn.query_row(
            "SELECT
                COALESCE(SUM(prompt_tokens), 0),
                COALESCE(SUM(completion_tokens), 0),
                COALESCE(SUM(cached_tokens), 0),
                COALESCE(SUM(reasoning_tokens), 0),
                COALESCE(SUM(cost_usd), 0.0)
             FROM runs",
            [],
            |r| {
                let p: i64 = r.get(0)?;
                let c: i64 = r.get(1)?;
                Ok(TotalUsage {
                    prompt_tokens: p,
                    completion_tokens: c,
                    cached_tokens: r.get(2)?,
                    reasoning_tokens: r.get(3)?,
                    total_tokens: p + c,
                    cost_usd: r.get(4)?,
                })
            },
        )?;
        Ok(row)
    }

    // ------------------------------------------------------------------
    // Entry CRUD
    // ------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_source(
        &self,
        rel_path: &str,
        key: &str,
        attr: &str,
        entry_kind: &str,
        is_term: bool,
        source_text: &str,
        context: &Value,
        is_reference_only: bool,
    ) -> Result<&'static str> {
        let src_hash = sha256_text(source_text);
        let ctx_json = serde_json::to_string(context)?;
        let now = utc_now_iso();

        let existing: Option<(i64, String, String, String, String, i64)> = self
            .conn
            .query_row(
                "SELECT id, source_hash, status, human_translation, context, is_reference_only
                 FROM entries WHERE rel_path = ?1 AND key = ?2 AND attr = ?3",
                params![rel_path, key, attr],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .ok();

        let Some((id, ex_hash, ex_status, ex_human, ex_ctx, ex_ref)) = existing else {
            let status = if is_reference_only {
                "approved"
            } else {
                "untranslated"
            };
            let human = if is_reference_only { source_text } else { "" };
            self.conn.execute(
                "INSERT INTO entries (
                    rel_path, key, attr, entry_kind, is_term,
                    source_text, source_hash, context, is_reference_only,
                    human_translation, status, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    rel_path,
                    key,
                    attr,
                    entry_kind,
                    i64::from(is_term),
                    source_text,
                    src_hash,
                    ctx_json,
                    i64::from(is_reference_only),
                    human,
                    status,
                    now,
                ],
            )?;
            return Ok("inserted");
        };

        if ex_hash != src_hash {
            let mut new_status = ex_status.as_str();
            let mut human = ex_human.as_str();
            if is_reference_only {
                new_status = "approved";
                human = source_text;
            } else if matches!(ex_status.as_str(), "approved" | "ai_draft" | "needs_review") {
                new_status = "outdated";
            }
            self.conn.execute(
                "UPDATE entries
                 SET source_text = ?1, source_hash = ?2, context = ?3,
                     entry_kind = ?4, is_term = ?5, is_reference_only = ?6,
                     human_translation = ?7, status = ?8, updated_at = ?9
                 WHERE id = ?10",
                params![
                    source_text,
                    src_hash,
                    ctx_json,
                    entry_kind,
                    i64::from(is_term),
                    i64::from(is_reference_only),
                    human,
                    new_status,
                    now,
                    id,
                ],
            )?;
            return Ok(if new_status == "outdated" {
                "outdated"
            } else {
                "updated"
            });
        }

        if ex_ctx != ctx_json || (ex_ref != 0) != is_reference_only {
            self.conn.execute(
                "UPDATE entries SET context = ?1, is_reference_only = ?2 WHERE id = ?3",
                params![ctx_json, i64::from(is_reference_only), id],
            )?;
            return Ok("updated");
        }

        Ok("unchanged")
    }

    pub fn import_existing_target(
        &self,
        rel_path: &str,
        key: &str,
        attr: &str,
        target_text: &str,
        warnings: &[String],
    ) -> Result<bool> {
        let existing: Option<(i64, String, String, String)> = self
            .conn
            .query_row(
                "SELECT id, status, human_translation, ai_translation
                 FROM entries WHERE rel_path = ?1 AND key = ?2 AND attr = ?3",
                params![rel_path, key, attr],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .ok();

        let Some((id, status, human, ai)) = existing else {
            return Ok(false);
        };
        if human == target_text && status == "approved" {
            return Ok(false);
        }
        if status == "untranslated" || (human.is_empty() && ai.is_empty()) {
            let warn_json = serde_json::to_string(warnings)?;
            self.conn.execute(
                "UPDATE entries
                 SET human_translation = ?1, status = 'approved', warnings = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![target_text, warn_json, utc_now_iso(), id],
            )?;
            return Ok(true);
        }
        Ok(false)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_ai_result(
        &self,
        entry_id: i64,
        translation: &str,
        notes: &str,
        needs_review: bool,
        warnings: &[String],
        provider: &str,
        model: &str,
        run_id: Option<i64>,
        clear_human: bool,
    ) -> Result<()> {
        let old: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT ai_translation, human_translation FROM entries WHERE id = ?1",
                [entry_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let old_text = old
            .map(|(ai, hum)| if !hum.is_empty() { hum } else { ai })
            .unwrap_or_default();

        let status = if needs_review || !warnings.is_empty() {
            "needs_review"
        } else {
            "ai_draft"
        };
        let now = utc_now_iso();
        let warn_json = serde_json::to_string(warnings)?;

        if clear_human {
            self.conn.execute(
                "UPDATE entries
                 SET ai_translation = ?1, human_translation = '', ai_notes = ?2, status = ?3, warnings = ?4,
                     provider = ?5, model = ?6, updated_at = ?7, last_run_id = COALESCE(?8, last_run_id)
                 WHERE id = ?9",
                params![
                    translation,
                    notes,
                    status,
                    warn_json,
                    provider,
                    model,
                    now,
                    run_id,
                    entry_id,
                ],
            )?;
        } else {
            self.conn.execute(
                "UPDATE entries
                 SET ai_translation = ?1, ai_notes = ?2, status = ?3, warnings = ?4,
                     provider = ?5, model = ?6, updated_at = ?7, last_run_id = COALESCE(?8, last_run_id)
                 WHERE id = ?9",
                params![
                    translation,
                    notes,
                    status,
                    warn_json,
                    provider,
                    model,
                    now,
                    run_id,
                    entry_id,
                ],
            )?;
        }

        self.conn.execute(
            "INSERT INTO history (entry_id, author, old_text, new_text, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                entry_id,
                format!("ai:{provider}/{model}"),
                old_text,
                translation,
                notes,
                now,
            ],
        )?;
        Ok(())
    }

    pub fn save_human_decision(
        &self,
        entry_id: i64,
        human_translation: Option<&str>,
        status: &str,
        warnings: Option<&[String]>,
        note: &str,
    ) -> Result<()> {
        if !VALID_STATUSES.contains(&status) {
            return Err(anyhow!("Invalid status: {status}"));
        }
        let existing: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT human_translation, warnings FROM entries WHERE id = ?1",
                [entry_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let Some((old_text, old_warns)) = existing else {
            return Ok(());
        };

        let new_text = human_translation.unwrap_or(&old_text);
        let warn_json = match warnings {
            Some(w) => serde_json::to_string(w)?,
            None => old_warns,
        };
        let now = utc_now_iso();

        self.conn.execute(
            "UPDATE entries
             SET human_translation = ?1, status = ?2, warnings = ?3, updated_at = ?4
             WHERE id = ?5",
            params![new_text, status, warn_json, now, entry_id],
        )?;

        if let Some(ht) = human_translation {
            if ht != old_text {
                self.conn.execute(
                    "INSERT INTO history (entry_id, author, old_text, new_text, note, created_at)
                     VALUES (?1, 'human', ?2, ?3, ?4, ?5)",
                    params![entry_id, old_text, new_text, note, now],
                )?;
            }
        }
        Ok(())
    }

    pub fn bulk_approve(
        &self,
        path_prefix: Option<&str>,
        exact_path: Option<&str>,
        run_id: Option<i64>,
        statuses: Option<&[String]>,
        allow_warnings: bool,
        dry_run: bool,
    ) -> Result<i64> {
        let default_statuses = vec!["ai_draft".to_string()];
        let target_statuses = statuses.unwrap_or(&default_statuses);

        let mut clauses: Vec<String> = vec![
            "is_reference_only = 0".to_string(),
            "ai_translation != ''".to_string(),
        ];
        let mut vals: Vec<SqlValue> = Vec::new();

        let placeholders = vec!["?"; target_statuses.len()].join(",");
        clauses.push(format!("status IN ({placeholders})"));
        for s in target_statuses {
            vals.push(SqlValue::Text(s.clone()));
        }

        if !allow_warnings {
            clauses.push("warnings = '[]'".to_string());
        }

        if let Some(ep) = exact_path {
            let norm = ep.replace('\\', "/");
            let norm = norm.trim_start_matches('/').to_string();
            clauses.push("rel_path = ?".to_string());
            vals.push(SqlValue::Text(norm));
        } else if let Some(pp) = path_prefix {
            let norm = pp.replace('\\', "/");
            let norm = norm.trim_start_matches('/');
            clauses.push("rel_path LIKE ?".to_string());
            vals.push(SqlValue::Text(format!("{norm}%")));
        }

        if let Some(rid) = run_id {
            clauses.push("last_run_id = ?".to_string());
            vals.push(SqlValue::Integer(rid));
        }

        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let cnt: i64 = self.conn.query_row(
            &format!("SELECT COUNT(*) FROM entries {where_sql}"),
            params_from_iter(vals.iter()),
            |r| r.get(0),
        )?;

        if dry_run || cnt == 0 {
            return Ok(cnt);
        }

        let mut update_vals = vec![SqlValue::Text(utc_now_iso())];
        update_vals.extend(vals);
        self.conn.execute(
            &format!(
                "UPDATE entries
                 SET human_translation = CASE WHEN human_translation != '' THEN human_translation ELSE ai_translation END,
                     status = 'approved',
                     updated_at = ?
                 {where_sql}"
            ),
            params_from_iter(update_vals.iter()),
        )?;
        Ok(cnt)
    }

    pub fn update_warnings(&self, entry_id: i64, warnings: &[String]) -> Result<()> {
        let warn_json = serde_json::to_string(warnings)?;
        self.conn.execute(
            "UPDATE entries SET warnings = ?1 WHERE id = ?2",
            params![warn_json, entry_id],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Querying, stratified sampling, pagination, progress & stats
    // ------------------------------------------------------------------

    fn build_where(filter: &QueryFilter) -> (String, Vec<SqlValue>) {
        let mut clauses: Vec<String> = Vec::new();
        let mut vals: Vec<SqlValue> = Vec::new();

        if let Some(ref ids) = filter.ids {
            if ids.is_empty() {
                return ("WHERE 1 = 0".to_string(), Vec::new());
            }
            let id_list = ids
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",");
            clauses.push(format!("id IN ({id_list})"));
        }

        if let Some(ref rel_paths) = filter.rel_paths {
            if rel_paths.is_empty() {
                return ("WHERE 1 = 0".to_string(), Vec::new());
            }
            let ph = vec!["?"; rel_paths.len()].join(",");
            clauses.push(format!("rel_path IN ({ph})"));
            for rp in rel_paths {
                vals.push(SqlValue::Text(rp.clone()));
            }
        }

        if let Some(ref statuses) = filter.statuses {
            if !statuses.is_empty() {
                let ph = vec!["?"; statuses.len()].join(",");
                clauses.push(format!("status IN ({ph})"));
                for s in statuses {
                    vals.push(SqlValue::Text(s.clone()));
                }
            }
        }

        if let Some(ref pp) = filter.path_prefix {
            if !pp.is_empty() {
                let norm = pp.replace('\\', "/");
                let norm = norm.trim_start_matches('/');
                clauses.push("rel_path LIKE ?".to_string());
                vals.push(SqlValue::Text(format!("{norm}%")));
            }
        }

        if let Some(ref ek) = filter.entry_kind {
            if !ek.is_empty() {
                clauses.push("entry_kind = ?".to_string());
                vals.push(SqlValue::Text(ek.clone()));
            }
        }

        if filter.warnings_only {
            clauses.push("warnings != '[]'".to_string());
        }

        if filter.exclude_references {
            clauses.push("is_reference_only = 0".to_string());
        }

        if let Some(rid) = filter.run_id {
            clauses.push("last_run_id = ?".to_string());
            vals.push(SqlValue::Integer(rid));
        }

        if filter.has_notes_only {
            clauses.push("ai_notes != ''".to_string());
        }

        if let Some(ref search) = filter.search {
            if !search.is_empty() {
                let like = format!("%{search}%");
                clauses.push(
                    "(rel_path LIKE ? OR key LIKE ? OR source_text LIKE ? OR ai_translation LIKE ? OR human_translation LIKE ? OR ai_notes LIKE ?)"
                        .to_string(),
                );
                for _ in 0..6 {
                    vals.push(SqlValue::Text(like.clone()));
                }
            }
        }

        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        (where_sql, vals)
    }

    pub fn sample_rel_paths(
        &self,
        file_count: usize,
        filter: &QueryFilter,
        seed: Option<u64>,
    ) -> Result<Vec<String>> {
        if file_count == 0 {
            return Ok(Vec::new());
        }
        let (where_sql, vals) = Self::build_where(filter);
        let mut stmt = self.conn.prepare(&format!(
            "SELECT DISTINCT rel_path FROM entries {where_sql} ORDER BY rel_path"
        ))?;
        let mut files: Vec<String> = stmt
            .query_map(params_from_iter(vals.iter()), |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let mut rng = match seed {
            Some(s) => StdRng::seed_from_u64(s),
            None => StdRng::from_entropy(),
        };
        files.shuffle(&mut rng);
        files.truncate(file_count);
        files.sort();
        Ok(files)
    }

    pub fn sample_entry_ids(
        &self,
        sample_size: usize,
        filter: &QueryFilter,
        keep_key_groups: bool,
        seed: Option<u64>,
    ) -> Result<Vec<i64>> {
        if sample_size == 0 {
            return Ok(Vec::new());
        }
        let (where_sql, vals) = Self::build_where(filter);
        let mut stmt = self.conn.prepare(&format!(
            "SELECT id, rel_path, key FROM entries {where_sql} ORDER BY id"
        ))?;
        let rows: Vec<(i64, String, String)> = stmt
            .query_map(params_from_iter(vals.iter()), |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        if rows.is_empty() {
            return Ok(Vec::new());
        }

        let mut rng = match seed {
            Some(s) => StdRng::seed_from_u64(s),
            None => StdRng::from_entropy(),
        };
        let mut picked: Vec<i64> = Vec::new();

        if keep_key_groups {
            let mut by_file_keys: IndexMap<String, IndexMap<String, Vec<i64>>> = IndexMap::new();
            for (id, rel_path, key) in rows {
                by_file_keys
                    .entry(rel_path)
                    .or_default()
                    .entry(key)
                    .or_default()
                    .push(id);
            }
            let mut file_keys: Vec<String> = by_file_keys.keys().cloned().collect();
            file_keys.shuffle(&mut rng);

            let mut by_file_groups: HashMap<String, Vec<Vec<i64>>> = HashMap::new();
            for fk in &file_keys {
                let mut groups: Vec<Vec<i64>> =
                    by_file_keys.shift_remove(fk).unwrap().into_values().collect();
                groups.shuffle(&mut rng);
                by_file_groups.insert(fk.clone(), groups);
            }

            let mut active = file_keys;
            while !active.is_empty() && picked.len() < sample_size {
                let mut next_active = Vec::new();
                for fk in &active {
                    if let Some(bucket) = by_file_groups.get_mut(fk) {
                        if let Some(grp) = bucket.pop() {
                            picked.extend(grp);
                            if picked.len() >= sample_size {
                                break;
                            }
                            if !bucket.is_empty() {
                                next_active.push(fk.clone());
                            }
                        }
                    }
                }
                next_active.shuffle(&mut rng);
                active = next_active;
            }
            return Ok(picked);
        }

        let mut by_file: IndexMap<String, Vec<i64>> = IndexMap::new();
        for (id, rel_path, _) in rows {
            by_file.entry(rel_path).or_default().push(id);
        }
        let mut file_keys: Vec<String> = by_file.keys().cloned().collect();
        file_keys.shuffle(&mut rng);
        for fk in &file_keys {
            if let Some(v) = by_file.get_mut(fk) {
                v.shuffle(&mut rng);
            }
        }

        let mut active = file_keys;
        while !active.is_empty() && picked.len() < sample_size {
            let mut next_active = Vec::new();
            for fk in &active {
                if let Some(bucket) = by_file.get_mut(fk) {
                    if let Some(id) = bucket.pop() {
                        picked.push(id);
                        if picked.len() >= sample_size {
                            break;
                        }
                        if !bucket.is_empty() {
                            next_active.push(fk.clone());
                        }
                    }
                }
            }
            next_active.shuffle(&mut rng);
            active = next_active;
        }

        Ok(picked)
    }

    pub fn count_entries(&self, filter: &QueryFilter) -> Result<i64> {
        let (where_sql, vals) = Self::build_where(filter);
        let cnt: i64 = self.conn.query_row(
            &format!("SELECT COUNT(*) FROM entries {where_sql}"),
            params_from_iter(vals.iter()),
            |r| r.get(0),
        )?;
        Ok(cnt)
    }

    pub fn query_entries(&self, filter: &QueryFilter) -> Result<Vec<TranslationEntry>> {
        let (where_sql, vals) = Self::build_where(filter);
        let mut sql = format!("SELECT * FROM entries {where_sql} ORDER BY rel_path, id");
        if let Some(lim) = filter.limit {
            if lim > 0 {
                sql.push_str(&format!(" LIMIT {lim}"));
                if filter.offset > 0 {
                    sql.push_str(&format!(" OFFSET {}", filter.offset));
                }
            }
        } else if filter.offset > 0 {
            sql.push_str(&format!(" LIMIT -1 OFFSET {}", filter.offset));
        }
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(vals.iter()), Self::row_to_entry)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_by_id(&self, entry_id: i64) -> Result<Option<TranslationEntry>> {
        let mut stmt = self.conn.prepare("SELECT * FROM entries WHERE id = ?1")?;
        let mut rows = stmt.query_map([entry_id], Self::row_to_entry)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    #[allow(dead_code)]
    pub fn get_file_entries(&self, rel_path: &str) -> Result<Vec<TranslationEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM entries WHERE rel_path = ?1 ORDER BY id")?;
        let rows = stmt
            .query_map([rel_path], Self::row_to_entry)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    #[allow(dead_code)]
    pub fn list_rel_paths(
        &self,
        path_prefix: Option<&str>,
        entry_kind: Option<&str>,
        run_id: Option<i64>,
    ) -> Result<Vec<String>> {
        let mut clauses = Vec::new();
        let mut vals = Vec::new();
        if let Some(pp) = path_prefix {
            if !pp.is_empty() {
                let norm = pp.replace('\\', "/");
                let norm = norm.trim_start_matches('/');
                clauses.push("rel_path LIKE ?".to_string());
                vals.push(SqlValue::Text(format!("{norm}%")));
            }
        }
        if let Some(ek) = entry_kind {
            if !ek.is_empty() {
                clauses.push("entry_kind = ?".to_string());
                vals.push(SqlValue::Text(ek.to_string()));
            }
        }
        if let Some(rid) = run_id {
            clauses.push("last_run_id = ?".to_string());
            vals.push(SqlValue::Integer(rid));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let mut stmt = self.conn.prepare(&format!(
            "SELECT DISTINCT rel_path FROM entries {where_sql} ORDER BY rel_path"
        ))?;
        let rows = stmt
            .query_map(params_from_iter(vals.iter()), |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_file_progress(
        &self,
        path_prefix: Option<&str>,
        run_id: Option<i64>,
        mode: &str,
    ) -> Result<Vec<FileProgress>> {
        let mut clauses = vec!["is_reference_only = 0".to_string()];
        let mut vals = Vec::new();
        if let Some(pp) = path_prefix {
            if !pp.is_empty() {
                let norm = pp.replace('\\', "/");
                let norm = norm.trim_start_matches('/');
                clauses.push("rel_path LIKE ?".to_string());
                vals.push(SqlValue::Text(format!("{norm}%")));
            }
        }
        if let Some(rid) = run_id {
            clauses.push("last_run_id = ?".to_string());
            vals.push(SqlValue::Integer(rid));
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let sql = format!(
            "SELECT
                rel_path,
                COUNT(*) AS total,
                SUM(CASE WHEN status = 'approved' THEN 1 ELSE 0 END) AS approved,
                SUM(CASE WHEN status = 'ai_draft' THEN 1 ELSE 0 END) AS ai_draft,
                SUM(CASE WHEN status = 'needs_review' THEN 1 ELSE 0 END) AS needs_review,
                SUM(CASE WHEN status = 'outdated' THEN 1 ELSE 0 END) AS outdated,
                SUM(CASE WHEN status = 'untranslated' THEN 1 ELSE 0 END) AS untranslated,
                SUM(CASE WHEN status = 'skipped' THEN 1 ELSE 0 END) AS skipped,
                SUM(CASE WHEN warnings != '[]' THEN 1 ELSE 0 END) AS warnings,
                SUM(CASE WHEN ai_notes != '' THEN 1 ELSE 0 END) AS with_notes
            FROM entries
            {where_sql}
            GROUP BY rel_path
            ORDER BY rel_path"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(vals.iter()), |r| {
                let total: i64 = r.get(1)?;
                let approved: i64 = r.get::<_, Option<i64>>(2)?.unwrap_or(0);
                let ai_draft: i64 = r.get::<_, Option<i64>>(3)?.unwrap_or(0);
                let needs_review: i64 = r.get::<_, Option<i64>>(4)?.unwrap_or(0);
                let outdated: i64 = r.get::<_, Option<i64>>(5)?.unwrap_or(0);
                let untranslated: i64 = r.get::<_, Option<i64>>(6)?.unwrap_or(0);
                let skipped: i64 = r.get::<_, Option<i64>>(7)?.unwrap_or(0);
                let warnings: i64 = r.get::<_, Option<i64>>(8)?.unwrap_or(0);
                let with_notes: i64 = r.get::<_, Option<i64>>(9)?.unwrap_or(0);
                let denom = total.max(1) as f64;
                let translated = approved + ai_draft + needs_review;
                Ok(FileProgress {
                    rel_path: r.get(0)?,
                    total,
                    approved,
                    ai_draft,
                    needs_review,
                    outdated,
                    untranslated,
                    skipped,
                    warnings,
                    with_notes,
                    translated,
                    pct_translated: translated as f64 / denom * 100.0,
                    pct_approved: approved as f64 / denom * 100.0,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let filtered = rows
            .into_iter()
            .filter(|d| match mode {
                "untranslated" => d.translated == 0,
                "partial" => d.translated > 0 && d.translated < d.total,
                "done" => d.untranslated == 0,
                "has-drafts" => (d.ai_draft + d.needs_review) > 0,
                "needs-review" => d.needs_review > 0,
                "warnings" => d.warnings > 0,
                _ => true,
            })
            .collect();
        Ok(filtered)
    }

    pub fn get_stats(&self, path_prefix: Option<&str>, run_id: Option<i64>) -> Result<DbStats> {
        let mut clauses = Vec::new();
        let mut vals = Vec::new();
        if let Some(pp) = path_prefix {
            if !pp.is_empty() {
                let norm = pp.replace('\\', "/");
                let norm = norm.trim_start_matches('/');
                clauses.push("rel_path LIKE ?".to_string());
                vals.push(SqlValue::Text(format!("{norm}%")));
            }
        }
        if let Some(rid) = run_id {
            clauses.push("last_run_id = ?".to_string());
            vals.push(SqlValue::Integer(rid));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };

        let mut stmt = self.conn.prepare(&format!(
            "SELECT status, COUNT(*) AS cnt,
                    SUM(CASE WHEN warnings != '[]' THEN 1 ELSE 0 END) AS warn_cnt,
                    SUM(CASE WHEN is_reference_only = 1 THEN 1 ELSE 0 END) AS ref_cnt,
                    SUM(CASE WHEN ai_notes != '' THEN 1 ELSE 0 END) AS notes_cnt
             FROM entries
             {where_sql}
             GROUP BY status"
        ))?;

        let mut by_status: HashMap<String, i64> = VALID_STATUSES
            .iter()
            .map(|s| (s.to_string(), 0i64))
            .collect();
        let mut total = 0i64;
        let mut total_warnings = 0i64;
        let mut total_refs = 0i64;
        let mut total_notes = 0i64;

        let rows = stmt.query_map(params_from_iter(vals.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                r.get::<_, Option<i64>>(4)?.unwrap_or(0),
            ))
        })?;

        for row in rows {
            let (st, cnt, warn_cnt, ref_cnt, notes_cnt) = row?;
            by_status.insert(st, cnt);
            total += cnt;
            total_warnings += warn_cnt;
            total_refs += ref_cnt;
            total_notes += notes_cnt;
        }

        let mut fstmt = self.conn.prepare(&format!(
            "SELECT
                CASE
                    WHEN INSTR(rel_path, '/') > 0 THEN SUBSTR(rel_path, 1, INSTR(rel_path, '/') - 1)
                    ELSE '(root)'
                END AS folder,
                COUNT(*) AS total,
                SUM(CASE WHEN is_reference_only = 0 THEN 1 ELSE 0 END) AS translatable,
                SUM(CASE WHEN status = 'approved' AND is_reference_only = 0 THEN 1 ELSE 0 END) AS approved,
                SUM(CASE WHEN status IN ('ai_draft', 'needs_review') THEN 1 ELSE 0 END) AS ai_pending,
                SUM(CASE WHEN status = 'outdated' THEN 1 ELSE 0 END) AS outdated,
                SUM(CASE WHEN status = 'untranslated' THEN 1 ELSE 0 END) AS untranslated
            FROM entries
            {where_sql}
            GROUP BY folder
            ORDER BY total DESC"
        ))?;

        let by_folder = fstmt
            .query_map(params_from_iter(vals.iter()), |r| {
                Ok(FolderStats {
                    folder: r.get(0)?,
                    total: r.get(1)?,
                    translatable: r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    approved: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                    ai_pending: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    outdated: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                    untranslated: r.get::<_, Option<i64>>(6)?.unwrap_or(0),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(DbStats {
            total,
            translatable: total - total_refs,
            warnings: total_warnings,
            references: total_refs,
            with_notes: total_notes,
            by_status,
            by_folder,
        })
    }

    #[allow(dead_code)]
    pub fn lookup_source_text(&self, rel_path: &str, key: &str, attr: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT source_text FROM entries WHERE rel_path = ?1 AND key = ?2 AND attr = ?3",
                params![rel_path, key, attr],
                |r| r.get(0),
            )
            .ok()
    }

    #[allow(dead_code)]
    pub fn delete_invalid_entity_keys(&self, valid_re: &regex::Regex) -> Result<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, key FROM entries WHERE entry_kind = 'entity'")?;
        let bad_ids: Vec<i64> = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|r| r.ok())
            .filter(|(_, key)| !valid_re.is_match(key))
            .map(|(id, _)| id)
            .collect();

        let count = bad_ids.len();
        for bid in bad_ids {
            self.conn.execute("DELETE FROM entries WHERE id = ?1", [bid])?;
        }
        Ok(count)
    }
}

#[allow(dead_code)]
pub fn format_context_map(ctx: &BTreeMap<String, String>) -> Value {
    let mut map = serde_json::Map::new();
    for (k, v) in ctx {
        map.insert(k.clone(), Value::String(v.clone()));
    }
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_text_matches_python() {
        // hashlib.sha256(b"hello").hexdigest()[:16] == "2cf24dba5fb0a30e"
        assert_eq!(sha256_text("hello"), "2cf24dba5fb0a30e");
    }
}
