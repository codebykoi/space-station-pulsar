"""SQLite translation state database for resumable AI translation, run tracking, and human review."""

from __future__ import annotations

import hashlib
import json
import random
import sqlite3
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


VALID_STATUSES = (
    "untranslated",
    "ai_draft",
    "needs_review",
    "approved",
    "outdated",
    "skipped",
)


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:16]


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


@dataclass
class TranslationEntry:
    id: int
    rel_path: str
    key: str
    attr: str
    entry_kind: str  # "ftl" | "entity" | "yaml_extracted"
    is_term: bool
    source_text: str
    source_hash: str
    context: dict[str, Any]
    is_reference_only: bool
    ai_translation: str
    ai_notes: str
    human_translation: str
    status: str
    warnings: list[str]
    provider: str
    model: str
    updated_at: str
    last_run_id: int | None = None

    @property
    def full_key(self) -> str:
        return f"{self.key}.{self.attr}" if self.attr else self.key

    @property
    def effective_translation(self) -> str:
        if self.human_translation:
            return self.human_translation
        if self.ai_translation:
            return self.ai_translation
        return ""


@dataclass
class TranslationRun:
    id: int
    started_at: str
    finished_at: str
    provider: str
    model: str
    path_filter: str
    entry_kind: str
    two_pass: bool
    total_planned: int
    translated_count: int
    needs_review_count: int
    warning_count: int
    error_count: int
    status: str
    notes: str
    prompt_tokens: int = 0
    completion_tokens: int = 0
    cached_tokens: int = 0
    reasoning_tokens: int = 0
    cost_usd: float = 0.0

    @property
    def total_tokens(self) -> int:
        return self.prompt_tokens + self.completion_tokens


class TranslationDB:
    def __init__(self, db_path: Path) -> None:
        self.db_path = db_path
        self.db_path.parent.mkdir(parents=True, exist_ok=True)
        self.conn = sqlite3.connect(str(db_path))
        self.conn.row_factory = sqlite3.Row
        self.conn.execute("PRAGMA journal_mode=WAL;")
        self.conn.execute("PRAGMA foreign_keys=ON;")
        self._init_schema()

    def close(self) -> None:
        self.conn.close()

    def __enter__(self) -> "TranslationDB":
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        self.close()

    def _init_schema(self) -> None:
        self.conn.executescript(
            """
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
            """
        )

        cols = {row["name"] for row in self.conn.execute("PRAGMA table_info(entries)").fetchall()}
        if "last_run_id" not in cols:
            self.conn.execute("ALTER TABLE entries ADD COLUMN last_run_id INTEGER DEFAULT NULL;")
        self.conn.execute("CREATE INDEX IF NOT EXISTS idx_entries_run ON entries(last_run_id);")

        run_cols = {row["name"] for row in self.conn.execute("PRAGMA table_info(runs)").fetchall()}
        for col_name, col_def in (
            ("prompt_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("completion_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("cached_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("reasoning_tokens", "INTEGER NOT NULL DEFAULT 0"),
            ("cost_usd", "REAL NOT NULL DEFAULT 0.0"),
        ):
            if col_name not in run_cols:
                self.conn.execute(f"ALTER TABLE runs ADD COLUMN {col_name} {col_def};")

        self.conn.commit()

    @staticmethod
    def _row_to_entry(row: sqlite3.Row) -> TranslationEntry:
        return TranslationEntry(
            id=row["id"],
            rel_path=row["rel_path"],
            key=row["key"],
            attr=row["attr"],
            entry_kind=row["entry_kind"],
            is_term=bool(row["is_term"]),
            source_text=row["source_text"],
            source_hash=row["source_hash"],
            context=json.loads(row["context"] or "{}"),
            is_reference_only=bool(row["is_reference_only"]),
            ai_translation=row["ai_translation"],
            ai_notes=row["ai_notes"],
            human_translation=row["human_translation"],
            status=row["status"],
            warnings=json.loads(row["warnings"] or "[]"),
            provider=row["provider"],
            model=row["model"],
            updated_at=row["updated_at"],
            last_run_id=row["last_run_id"],
        )

    @staticmethod
    def _row_to_run(row: sqlite3.Row) -> TranslationRun:
        return TranslationRun(
            id=row["id"],
            started_at=row["started_at"],
            finished_at=row["finished_at"],
            provider=row["provider"],
            model=row["model"],
            path_filter=row["path_filter"],
            entry_kind=row["entry_kind"],
            two_pass=bool(row["two_pass"]),
            total_planned=row["total_planned"],
            translated_count=row["translated_count"],
            needs_review_count=row["needs_review_count"],
            warning_count=row["warning_count"],
            error_count=row["error_count"],
            status=row["status"],
            notes=row["notes"],
            prompt_tokens=int(row["prompt_tokens"] or 0),
            completion_tokens=int(row["completion_tokens"] or 0),
            cached_tokens=int(row["cached_tokens"] or 0),
            reasoning_tokens=int(row["reasoning_tokens"] or 0),
            cost_usd=float(row["cost_usd"] or 0.0),
        )

    # ------------------------------------------------------------------
    # Run tracking
    # ------------------------------------------------------------------

    def create_run(
        self,
        *,
        provider: str,
        model: str,
        path_filter: str = "",
        entry_kind: str = "",
        two_pass: bool = False,
        total_planned: int = 0,
    ) -> int:
        cur = self.conn.execute(
            """
            INSERT INTO runs (started_at, provider, model, path_filter, entry_kind, two_pass, total_planned, status)
            VALUES (?, ?, ?, ?, ?, ?, ?, 'running')
            """,
            (utc_now_iso(), provider, model, path_filter, entry_kind, int(two_pass), total_planned),
        )
        self.conn.commit()
        assert cur.lastrowid is not None
        return int(cur.lastrowid)

    def update_run_progress(
        self,
        run_id: int,
        *,
        translated_count: int,
        needs_review_count: int,
        warning_count: int,
        error_count: int,
        prompt_tokens: int | None = None,
        completion_tokens: int | None = None,
        cached_tokens: int | None = None,
        reasoning_tokens: int | None = None,
        cost_usd: float | None = None,
        status: str | None = None,
        notes: str | None = None,
    ) -> None:
        finished = utc_now_iso() if status in ("completed", "interrupted", "failed") else ""
        if status is not None:
            self.conn.execute(
                """
                UPDATE runs
                SET translated_count = ?, needs_review_count = ?, warning_count = ?,
                    error_count = ?,
                    prompt_tokens = COALESCE(?, prompt_tokens),
                    completion_tokens = COALESCE(?, completion_tokens),
                    cached_tokens = COALESCE(?, cached_tokens),
                    reasoning_tokens = COALESCE(?, reasoning_tokens),
                    cost_usd = COALESCE(?, cost_usd),
                    status = ?, finished_at = ?, notes = COALESCE(?, notes)
                WHERE id = ?
                """,
                (
                    translated_count,
                    needs_review_count,
                    warning_count,
                    error_count,
                    prompt_tokens,
                    completion_tokens,
                    cached_tokens,
                    reasoning_tokens,
                    cost_usd,
                    status,
                    finished,
                    notes,
                    run_id,
                ),
            )
        else:
            self.conn.execute(
                """
                UPDATE runs
                SET translated_count = ?, needs_review_count = ?, warning_count = ?, error_count = ?,
                    prompt_tokens = COALESCE(?, prompt_tokens),
                    completion_tokens = COALESCE(?, completion_tokens),
                    cached_tokens = COALESCE(?, cached_tokens),
                    reasoning_tokens = COALESCE(?, reasoning_tokens),
                    cost_usd = COALESCE(?, cost_usd)
                WHERE id = ?
                """,
                (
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
                ),
            )
        self.conn.commit()

    def list_runs(self, limit: int = 20) -> list[TranslationRun]:
        rows = self.conn.execute(
            "SELECT * FROM runs ORDER BY id DESC LIMIT ?",
            (int(limit),),
        ).fetchall()
        return [self._row_to_run(r) for r in rows]

    def get_run(self, run_id: int) -> TranslationRun | None:
        row = self.conn.execute("SELECT * FROM runs WHERE id = ?", (int(run_id),)).fetchone()
        return self._row_to_run(row) if row else None

    def get_latest_run(self) -> TranslationRun | None:
        row = self.conn.execute("SELECT * FROM runs ORDER BY id DESC LIMIT 1").fetchone()
        return self._row_to_run(row) if row else None

    def get_total_usage(self) -> dict[str, Any]:
        row = self.conn.execute(
            """
            SELECT
                COALESCE(SUM(prompt_tokens), 0) AS prompt_tokens,
                COALESCE(SUM(completion_tokens), 0) AS completion_tokens,
                COALESCE(SUM(cached_tokens), 0) AS cached_tokens,
                COALESCE(SUM(reasoning_tokens), 0) AS reasoning_tokens,
                COALESCE(SUM(cost_usd), 0.0) AS cost_usd
            FROM runs
            """
        ).fetchone()
        p = int(row["prompt_tokens"]) if row else 0
        c = int(row["completion_tokens"]) if row else 0
        return {
            "prompt_tokens": p,
            "completion_tokens": c,
            "cached_tokens": int(row["cached_tokens"]) if row else 0,
            "reasoning_tokens": int(row["reasoning_tokens"]) if row else 0,
            "total_tokens": p + c,
            "cost_usd": float(row["cost_usd"]) if row else 0.0,
        }

    # ------------------------------------------------------------------
    # Entry CRUD
    # ------------------------------------------------------------------

    def upsert_source(
        self,
        *,
        rel_path: str,
        key: str,
        attr: str,
        entry_kind: str,
        is_term: bool,
        source_text: str,
        context: dict[str, Any],
        is_reference_only: bool,
    ) -> str:
        """Upsert a source entry. Returns action taken: 'inserted' | 'outdated' | 'updated' | 'unchanged'."""
        src_hash = sha256_text(source_text)
        ctx_json = json.dumps(context, ensure_ascii=False)
        now = utc_now_iso()

        existing = self.conn.execute(
            "SELECT * FROM entries WHERE rel_path = ? AND key = ? AND attr = ?",
            (rel_path, key, attr),
        ).fetchone()

        if existing is None:
            status = "approved" if is_reference_only else "untranslated"
            human = source_text if is_reference_only else ""
            self.conn.execute(
                """
                INSERT INTO entries (
                    rel_path, key, attr, entry_kind, is_term,
                    source_text, source_hash, context, is_reference_only,
                    human_translation, status, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    rel_path,
                    key,
                    attr,
                    entry_kind,
                    int(is_term),
                    source_text,
                    src_hash,
                    ctx_json,
                    int(is_reference_only),
                    human,
                    status,
                    now,
                ),
            )
            return "inserted"

        if existing["source_hash"] != src_hash:
            new_status = existing["status"]
            human = existing["human_translation"]
            if is_reference_only:
                new_status = "approved"
                human = source_text
            elif existing["status"] in ("approved", "ai_draft", "needs_review"):
                new_status = "outdated"
            self.conn.execute(
                """
                UPDATE entries
                SET source_text = ?, source_hash = ?, context = ?,
                    entry_kind = ?, is_term = ?, is_reference_only = ?,
                    human_translation = ?, status = ?, updated_at = ?
                WHERE id = ?
                """,
                (
                    source_text,
                    src_hash,
                    ctx_json,
                    entry_kind,
                    int(is_term),
                    int(is_reference_only),
                    human,
                    new_status,
                    now,
                    existing["id"],
                ),
            )
            return "outdated" if new_status == "outdated" else "updated"

        if existing["context"] != ctx_json or bool(existing["is_reference_only"]) != is_reference_only:
            self.conn.execute(
                "UPDATE entries SET context = ?, is_reference_only = ? WHERE id = ?",
                (ctx_json, int(is_reference_only), existing["id"]),
            )
            return "updated"

        return "unchanged"

    def import_existing_target(
        self,
        *,
        rel_path: str,
        key: str,
        attr: str,
        target_text: str,
        warnings: list[str],
    ) -> bool:
        """Import an existing translation already present in Resources/Locale/<target_lang>/."""
        row = self.conn.execute(
            "SELECT * FROM entries WHERE rel_path = ? AND key = ? AND attr = ?",
            (rel_path, key, attr),
        ).fetchone()
        if row is None:
            return False

        if row["human_translation"] == target_text and row["status"] == "approved":
            return False

        if row["status"] == "untranslated" or (not row["human_translation"] and not row["ai_translation"]):
            self.conn.execute(
                """
                UPDATE entries
                SET human_translation = ?, status = 'approved', warnings = ?, updated_at = ?
                WHERE id = ?
                """,
                (target_text, json.dumps(warnings, ensure_ascii=False), utc_now_iso(), row["id"]),
            )
            return True
        return False

    def save_ai_result(
        self,
        entry_id: int,
        *,
        translation: str,
        notes: str,
        needs_review: bool,
        warnings: list[str],
        provider: str,
        model: str,
        run_id: int | None = None,
        clear_human: bool = False,
    ) -> None:
        old = self.conn.execute("SELECT ai_translation, human_translation FROM entries WHERE id = ?", (entry_id,)).fetchone()
        old_text = (old["human_translation"] or old["ai_translation"]) if old else ""
        status = "needs_review" if (needs_review or warnings) else "ai_draft"
        now = utc_now_iso()

        if clear_human:
            self.conn.execute(
                """
                UPDATE entries
                SET ai_translation = ?, human_translation = '', ai_notes = ?, status = ?, warnings = ?,
                    provider = ?, model = ?, updated_at = ?, last_run_id = COALESCE(?, last_run_id)
                WHERE id = ?
                """,
                (
                    translation,
                    notes,
                    status,
                    json.dumps(warnings, ensure_ascii=False),
                    provider,
                    model,
                    now,
                    run_id,
                    entry_id,
                ),
            )
        else:
            self.conn.execute(
                """
                UPDATE entries
                SET ai_translation = ?, ai_notes = ?, status = ?, warnings = ?,
                    provider = ?, model = ?, updated_at = ?, last_run_id = COALESCE(?, last_run_id)
                WHERE id = ?
                """,
                (
                    translation,
                    notes,
                    status,
                    json.dumps(warnings, ensure_ascii=False),
                    provider,
                    model,
                    now,
                    run_id,
                    entry_id,
                ),
            )
        self.conn.execute(
            "INSERT INTO history (entry_id, author, old_text, new_text, note, created_at) VALUES (?, ?, ?, ?, ?, ?)",
            (entry_id, f"ai:{provider}/{model}", old_text, translation, notes, now),
        )

    def save_human_decision(
        self,
        entry_id: int,
        *,
        human_translation: str | None = None,
        status: str,
        warnings: list[str] | None = None,
        note: str = "",
    ) -> None:
        if status not in VALID_STATUSES:
            raise ValueError(f"Invalid status: {status}")
        row = self.conn.execute("SELECT human_translation, warnings FROM entries WHERE id = ?", (entry_id,)).fetchone()
        if row is None:
            return
        old_text = row["human_translation"]
        new_text = old_text if human_translation is None else human_translation
        warn_json = row["warnings"] if warnings is None else json.dumps(warnings, ensure_ascii=False)
        now = utc_now_iso()

        self.conn.execute(
            """
            UPDATE entries
            SET human_translation = ?, status = ?, warnings = ?, updated_at = ?
            WHERE id = ?
            """,
            (new_text, status, warn_json, now, entry_id),
        )
        if human_translation is not None and human_translation != old_text:
            self.conn.execute(
                "INSERT INTO history (entry_id, author, old_text, new_text, note, created_at) VALUES (?, ?, ?, ?, ?, ?)",
                (entry_id, "human", old_text, new_text, note, now),
            )
        self.conn.commit()

    def bulk_approve(
        self,
        *,
        path_prefix: str | None = None,
        exact_path: str | None = None,
        run_id: int | None = None,
        statuses: list[str] | None = None,
        allow_warnings: bool = False,
        dry_run: bool = False,
    ) -> int:
        """Mass-approve AI drafts (copying ai_translation -> human_translation)."""
        target_statuses = statuses or ["ai_draft"]
        clauses = ["is_reference_only = 0", "ai_translation != ''"]
        params: list[Any] = []

        placeholders = ",".join("?" for _ in target_statuses)
        clauses.append(f"status IN ({placeholders})")
        params.extend(target_statuses)

        if not allow_warnings:
            clauses.append("warnings = '[]'")

        if exact_path:
            clauses.append("rel_path = ?")
            params.append(exact_path.replace("\\", "/").lstrip("/"))
        elif path_prefix:
            norm = path_prefix.replace("\\", "/").lstrip("/")
            clauses.append("rel_path LIKE ?")
            params.append(f"{norm}%")

        if run_id is not None:
            clauses.append("last_run_id = ?")
            params.append(int(run_id))

        where = "WHERE " + " AND ".join(clauses)
        count_row = self.conn.execute(f"SELECT COUNT(*) AS cnt FROM entries {where}", params).fetchone()
        cnt = int(count_row["cnt"]) if count_row else 0
        if dry_run or cnt == 0:
            return cnt

        now = utc_now_iso()
        self.conn.execute(
            f"""
            UPDATE entries
            SET human_translation = CASE WHEN human_translation != '' THEN human_translation ELSE ai_translation END,
                status = 'approved',
                updated_at = ?
            {where}
            """,
            [now, *params],
        )
        self.conn.commit()
        return cnt

    def update_warnings(self, entry_id: int, warnings: list[str]) -> None:
        self.conn.execute(
            "UPDATE entries SET warnings = ? WHERE id = ?",
            (json.dumps(warnings, ensure_ascii=False), entry_id),
        )

    def commit(self) -> None:
        self.conn.commit()

    # ------------------------------------------------------------------
    # Filtering, stratified sampling, pagination, file progress & stats
    # ------------------------------------------------------------------

    def _build_where(
        self,
        *,
        statuses: list[str] | None = None,
        path_prefix: str | None = None,
        entry_kind: str | None = None,
        warnings_only: bool = False,
        exclude_references: bool = False,
        search: str | None = None,
        run_id: int | None = None,
        has_notes_only: bool = False,
        ids: list[int] | None = None,
        rel_paths: list[str] | None = None,
    ) -> tuple[str, list[Any]]:
        clauses: list[str] = []
        params: list[Any] = []

        if ids is not None:
            if not ids:
                return "WHERE 1 = 0", []
            id_list = ",".join(str(int(x)) for x in ids)
            clauses.append(f"id IN ({id_list})")

        if rel_paths is not None:
            if not rel_paths:
                return "WHERE 1 = 0", []
            placeholders = ",".join("?" for _ in rel_paths)
            clauses.append(f"rel_path IN ({placeholders})")
            params.extend(rel_paths)

        if statuses:
            placeholders = ",".join("?" for _ in statuses)
            clauses.append(f"status IN ({placeholders})")
            params.extend(statuses)

        if path_prefix:
            norm = path_prefix.replace("\\", "/").lstrip("/")
            clauses.append("rel_path LIKE ?")
            params.append(f"{norm}%")

        if entry_kind:
            clauses.append("entry_kind = ?")
            params.append(entry_kind)

        if warnings_only:
            clauses.append("warnings != '[]'")

        if exclude_references:
            clauses.append("is_reference_only = 0")

        if run_id is not None:
            clauses.append("last_run_id = ?")
            params.append(int(run_id))

        if has_notes_only:
            clauses.append("ai_notes != ''")

        if search:
            like = f"%{search}%"
            clauses.append(
                "(rel_path LIKE ? OR key LIKE ? OR source_text LIKE ? OR ai_translation LIKE ? OR human_translation LIKE ? OR ai_notes LIKE ?)"
            )
            params.extend([like, like, like, like, like, like])

        where = ("WHERE " + " AND ".join(clauses)) if clauses else ""
        return where, params

    def sample_rel_paths(
        self,
        file_count: int,
        *,
        statuses: list[str] | None = None,
        path_prefix: str | None = None,
        entry_kind: str | None = None,
        warnings_only: bool = False,
        exclude_references: bool = True,
        search: str | None = None,
        run_id: int | None = None,
        has_notes_only: bool = False,
        seed: int | None = None,
    ) -> list[str]:
        """Select up to `file_count` random distinct `rel_path` files matching filters."""
        if file_count <= 0:
            return []
        where, params = self._build_where(
            statuses=statuses,
            path_prefix=path_prefix,
            entry_kind=entry_kind,
            warnings_only=warnings_only,
            exclude_references=exclude_references,
            search=search,
            run_id=run_id,
            has_notes_only=has_notes_only,
        )
        rows = self.conn.execute(
            f"SELECT DISTINCT rel_path FROM entries {where} ORDER BY rel_path",
            params,
        ).fetchall()
        files = [r["rel_path"] for r in rows]
        if not files:
            return []
        rng = random.Random(seed)
        rng.shuffle(files)
        return sorted(files[:file_count])

    def sample_entry_ids(
        self,
        sample_size: int,
        *,
        statuses: list[str] | None = None,
        path_prefix: str | None = None,
        entry_kind: str | None = None,
        warnings_only: bool = False,
        exclude_references: bool = True,
        search: str | None = None,
        run_id: int | None = None,
        has_notes_only: bool = False,
        rel_paths: list[str] | None = None,
        keep_key_groups: bool = False,
        seed: int | None = None,
    ) -> list[int]:
        """Select random entry IDs spread evenly across distinct files (stratified round-robin).

        When `keep_key_groups=True`, sibling entries sharing `(rel_path, key)` (e.g. `ent-Foo` + `.desc`)
        are sampled together as a single coherent unit so AI keeps name & description aligned.
        """
        if sample_size <= 0:
            return []
        where, params = self._build_where(
            statuses=statuses,
            path_prefix=path_prefix,
            entry_kind=entry_kind,
            warnings_only=warnings_only,
            exclude_references=exclude_references,
            search=search,
            run_id=run_id,
            has_notes_only=has_notes_only,
            rel_paths=rel_paths,
        )
        rows = self.conn.execute(
            f"SELECT id, rel_path, key FROM entries {where} ORDER BY id",
            params,
        ).fetchall()
        if not rows:
            return []

        rng = random.Random(seed)
        picked: list[int] = []

        if keep_key_groups:
            by_file_keys: dict[str, dict[str, list[int]]] = {}
            for r in rows:
                by_file_keys.setdefault(r["rel_path"], {}).setdefault(r["key"], []).append(int(r["id"]))

            by_file_groups: dict[str, list[list[int]]] = {}
            file_keys = list(by_file_keys.keys())
            rng.shuffle(file_keys)
            for fk in file_keys:
                groups = list(by_file_keys[fk].values())
                rng.shuffle(groups)
                by_file_groups[fk] = groups

            active = list(file_keys)
            while active and len(picked) < sample_size:
                next_active: list[str] = []
                for fk in active:
                    bucket = by_file_groups[fk]
                    if bucket:
                        picked.extend(bucket.pop())
                        if len(picked) >= sample_size:
                            break
                        if bucket:
                            next_active.append(fk)
                rng.shuffle(next_active)
                active = next_active
            return picked

        by_file: dict[str, list[int]] = {}
        for r in rows:
            by_file.setdefault(r["rel_path"], []).append(int(r["id"]))

        file_keys = list(by_file.keys())
        rng.shuffle(file_keys)
        for fk in file_keys:
            rng.shuffle(by_file[fk])

        active = list(file_keys)
        while active and len(picked) < sample_size:
            next_active = []
            for fk in active:
                bucket = by_file[fk]
                if bucket:
                    picked.append(bucket.pop())
                    if len(picked) >= sample_size:
                        break
                    if bucket:
                        next_active.append(fk)
            rng.shuffle(next_active)
            active = next_active

        return picked

    def count_entries(
        self,
        *,
        statuses: list[str] | None = None,
        path_prefix: str | None = None,
        entry_kind: str | None = None,
        warnings_only: bool = False,
        exclude_references: bool = False,
        search: str | None = None,
        run_id: int | None = None,
        has_notes_only: bool = False,
        ids: list[int] | None = None,
        rel_paths: list[str] | None = None,
    ) -> int:
        where, params = self._build_where(
            statuses=statuses,
            path_prefix=path_prefix,
            entry_kind=entry_kind,
            warnings_only=warnings_only,
            exclude_references=exclude_references,
            search=search,
            run_id=run_id,
            has_notes_only=has_notes_only,
            ids=ids,
            rel_paths=rel_paths,
        )
        row = self.conn.execute(f"SELECT COUNT(*) AS cnt FROM entries {where}", params).fetchone()
        return int(row["cnt"]) if row else 0

    def query_entries(
        self,
        *,
        statuses: list[str] | None = None,
        path_prefix: str | None = None,
        entry_kind: str | None = None,
        warnings_only: bool = False,
        exclude_references: bool = False,
        search: str | None = None,
        run_id: int | None = None,
        has_notes_only: bool = False,
        ids: list[int] | None = None,
        rel_paths: list[str] | None = None,
        limit: int | None = None,
        offset: int = 0,
    ) -> list[TranslationEntry]:
        where, params = self._build_where(
            statuses=statuses,
            path_prefix=path_prefix,
            entry_kind=entry_kind,
            warnings_only=warnings_only,
            exclude_references=exclude_references,
            search=search,
            run_id=run_id,
            has_notes_only=has_notes_only,
            ids=ids,
            rel_paths=rel_paths,
        )
        sql = f"SELECT * FROM entries {where} ORDER BY rel_path, id"
        if limit is not None and limit > 0:
            sql += f" LIMIT {int(limit)}"
            if offset > 0:
                sql += f" OFFSET {int(offset)}"
        elif offset > 0:
            sql += f" LIMIT -1 OFFSET {int(offset)}"

        rows = self.conn.execute(sql, params).fetchall()
        return [self._row_to_entry(r) for r in rows]

    def get_by_id(self, entry_id: int) -> TranslationEntry | None:
        row = self.conn.execute("SELECT * FROM entries WHERE id = ?", (entry_id,)).fetchone()
        return self._row_to_entry(row) if row else None

    def get_file_entries(self, rel_path: str) -> list[TranslationEntry]:
        rows = self.conn.execute(
            "SELECT * FROM entries WHERE rel_path = ? ORDER BY id",
            (rel_path,),
        ).fetchall()
        return [self._row_to_entry(r) for r in rows]

    def list_rel_paths(
        self,
        path_prefix: str | None = None,
        entry_kind: str | None = None,
        run_id: int | None = None,
    ) -> list[str]:
        clauses: list[str] = []
        params: list[Any] = []
        if path_prefix:
            norm = path_prefix.replace("\\", "/").lstrip("/")
            clauses.append("rel_path LIKE ?")
            params.append(f"{norm}%")
        if entry_kind:
            clauses.append("entry_kind = ?")
            params.append(entry_kind)
        if run_id is not None:
            clauses.append("last_run_id = ?")
            params.append(int(run_id))
        where = ("WHERE " + " AND ".join(clauses)) if clauses else ""
        rows = self.conn.execute(f"SELECT DISTINCT rel_path FROM entries {where} ORDER BY rel_path", params).fetchall()
        return [r["rel_path"] for r in rows]

    def get_file_progress(
        self,
        *,
        path_prefix: str | None = None,
        run_id: int | None = None,
        mode: str = "all",
    ) -> list[dict[str, Any]]:
        """Per-file translation breakdown (ignoring pure `{ ent-Parent }` references in counts)."""
        clauses = ["is_reference_only = 0"]
        params: list[Any] = []
        if path_prefix:
            norm = path_prefix.replace("\\", "/").lstrip("/")
            clauses.append("rel_path LIKE ?")
            params.append(f"{norm}%")
        if run_id is not None:
            clauses.append("last_run_id = ?")
            params.append(int(run_id))

        where = "WHERE " + " AND ".join(clauses)
        rows = self.conn.execute(
            f"""
            SELECT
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
            {where}
            GROUP BY rel_path
            ORDER BY rel_path
            """,
            params,
        ).fetchall()

        out: list[dict[str, Any]] = []
        for r in rows:
            d = dict(r)
            total = d["total"] or 1
            translated = d["approved"] + d["ai_draft"] + d["needs_review"]
            d["translated"] = translated
            d["pct_translated"] = translated / total * 100.0
            d["pct_approved"] = d["approved"] / total * 100.0

            if mode == "untranslated" and d["translated"] > 0:
                continue
            if mode == "partial" and not (0 < d["translated"] < d["total"]):
                continue
            if mode == "done" and d["untranslated"] > 0:
                continue
            if mode == "has-drafts" and (d["ai_draft"] + d["needs_review"]) == 0:
                continue
            if mode == "needs-review" and d["needs_review"] == 0:
                continue
            if mode == "warnings" and d["warnings"] == 0:
                continue
            out.append(d)

        return out

    def get_stats(self, path_prefix: str | None = None, run_id: int | None = None) -> dict[str, Any]:
        clauses = []
        params: list[Any] = []
        if path_prefix:
            norm = path_prefix.replace("\\", "/").lstrip("/")
            clauses.append("rel_path LIKE ?")
            params.append(f"{norm}%")
        if run_id is not None:
            clauses.append("last_run_id = ?")
            params.append(int(run_id))
        where = ("WHERE " + " AND ".join(clauses)) if clauses else ""

        rows = self.conn.execute(
            f"""
            SELECT status, COUNT(*) AS cnt,
                   SUM(CASE WHEN warnings != '[]' THEN 1 ELSE 0 END) AS warn_cnt,
                   SUM(CASE WHEN is_reference_only = 1 THEN 1 ELSE 0 END) AS ref_cnt,
                   SUM(CASE WHEN ai_notes != '' THEN 1 ELSE 0 END) AS notes_cnt
            FROM entries
            {where}
            GROUP BY status
            """,
            params,
        ).fetchall()

        by_status = {s: 0 for s in VALID_STATUSES}
        total = 0
        total_warnings = 0
        total_refs = 0
        total_notes = 0
        for r in rows:
            by_status[r["status"]] = r["cnt"]
            total += r["cnt"]
            total_warnings += r["warn_cnt"] or 0
            total_refs += r["ref_cnt"] or 0
            total_notes += r["notes_cnt"] or 0

        folder_rows = self.conn.execute(
            f"""
            SELECT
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
            {where}
            GROUP BY folder
            ORDER BY total DESC
            """,
            params,
        ).fetchall()

        return {
            "total": total,
            "translatable": total - total_refs,
            "warnings": total_warnings,
            "references": total_refs,
            "with_notes": total_notes,
            "by_status": by_status,
            "by_folder": [dict(r) for r in folder_rows],
        }
