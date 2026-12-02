"""Full-screen terminal TUI editor for Space Station Pulsar localization (built on Textual).

Uses Textual's lightweight `OptionList` + SQL pagination (200 items/page) so it stays
instant and crash-free even across 40,000+ untranslated entries.
"""

from __future__ import annotations

import math
from typing import Any

from . import ui
from .config import AppConfig
from .ftl import validate_ftl_translation
from .glossary import Glossary
from .llm import LLMClient, translate_batch
from .review import _format_context
from .storage import VALID_STATUSES, TranslationDB, TranslationEntry
from .sync import apply_translations_to_disk


PAGE_SIZE = 200

STATUS_BADGES = {
    "approved": "✓",
    "ai_draft": "AI",
    "needs_review": "?!",
    "outdated": "↻",
    "untranslated": "○",
    "skipped": "⊘",
}

STATUS_FILTER_CYCLE = [
    "pending",
    "needs_review",
    "ai_draft",
    "outdated",
    "untranslated",
    "approved",
    "all",
]


def _statuses_for_filter(filter_name: str) -> list[str] | None:
    if filter_name == "pending":
        return ["needs_review", "ai_draft", "outdated"]
    if filter_name == "all":
        return None
    parsed = [s.strip() for s in filter_name.split(",") if s.strip() in VALID_STATUSES]
    return parsed or None


def launch_tui(
    cfg: AppConfig,
    db: TranslationDB,
    glossary: Glossary,
    *,
    initial_status: str = "pending",
    path_prefix: str | None = None,
    entry_kind: str | None = None,
    warnings_only: bool = False,
    notes_only: bool = False,
    run_id: int | None = None,
    search: str = "",
    limit: int | None = None,
    sample_ids: list[int] | None = None,
    provider_override: str | None = None,
) -> int:
    try:
        from rich.text import Text
        from textual import work
        from textual.app import App, ComposeResult
        from textual.binding import Binding
        from textual.containers import Horizontal, Vertical, VerticalScroll
        from textual.screen import ModalScreen
        from textual.widgets import (
            Button,
            Footer,
            Header,
            Input,
            Label,
            OptionList,
            Static,
            TextArea,
        )
        from textual.widgets.option_list import Option
    except ImportError:
        ui.error("Для полноэкранного TUI требуется библиотека `textual`.")
        ui.info("Установите зависимости командой:")
        ui.info("  pip install -r Tools/_Pulsar/Translation/requirements.txt")
        return 1

    class RetranslateModal(ModalScreen[str | None]):
        DEFAULT_CSS = """
        RetranslateModal {
            align: center middle;
        }
        #modal-box {
            width: 74;
            height: auto;
            border: thick $accent;
            background: $surface;
            padding: 1 2;
        }
        #modal-actions {
            height: auto;
            margin-top: 1;
            align-horizontal: right;
        }
        #modal-actions Button {
            margin-left: 1;
        }
        """

        def compose(self) -> ComposeResult:
            with Vertical(id="modal-box"):
                yield Label("Переперевести строку через ИИ", markup=False)
                yield Label(
                    "Необязательная подсказка (напр. «обыграй шутку с хонком», «сделай короче»):",
                    markup=False,
                )
                yield Input(placeholder="Подсказка для ИИ (можно оставить пустым)...", id="hint-input")
                with Horizontal(id="modal-actions"):
                    yield Button("Отмена", id="cancel", variant="default")
                    yield Button("Перевести", id="submit", variant="primary")

        def on_mount(self) -> None:
            self.query_one("#hint-input", Input).focus()

        def on_input_submitted(self, event: Input.Submitted) -> None:
            self.dismiss(event.value.strip())

        def on_button_pressed(self, event: Button.Pressed) -> None:
            if event.button.id == "submit":
                val = self.query_one("#hint-input", Input).value.strip()
                self.dismiss(val)
            else:
                self.dismiss(None)

    class GlossaryModal(ModalScreen[tuple[str, str, str] | None]):
        DEFAULT_CSS = """
        GlossaryModal {
            align: center middle;
        }
        #g-box {
            width: 74;
            height: auto;
            border: thick $accent;
            background: $surface;
            padding: 1 2;
        }
        #g-box Input {
            margin-bottom: 1;
        }
        #g-actions {
            height: auto;
            align-horizontal: right;
        }
        #g-actions Button {
            margin-left: 1;
        }
        """

        def compose(self) -> ComposeResult:
            with Vertical(id="g-box"):
                yield Label(f"Добавить термин в глоссарий ({cfg.target_lang})", markup=False)
                yield Input(placeholder="Оригинал (EN), напр. robust", id="g-src")
                yield Input(placeholder=f"Перевод ({cfg.target_lang}), напр. робастный", id="g-tgt")
                yield Input(placeholder="Пояснение (необязательно)", id="g-note")
                with Horizontal(id="g-actions"):
                    yield Button("Отмена", id="cancel", variant="default")
                    yield Button("Сохранить", id="submit", variant="success")

        def on_mount(self) -> None:
            self.query_one("#g-src", Input).focus()

        def on_button_pressed(self, event: Button.Pressed) -> None:
            if event.button.id == "submit":
                src = self.query_one("#g-src", Input).value.strip()
                tgt = self.query_one("#g-tgt", Input).value.strip()
                note = self.query_one("#g-note", Input).value.strip()
                if src and tgt:
                    self.dismiss((src, tgt, note))
                else:
                    self.dismiss(None)
            else:
                self.dismiss(None)

    class PulsarTranslatorApp(App):
        TITLE = f"Space Station Pulsar Translator ({cfg.source_lang} -> {cfg.target_lang})"
        CSS = """
        Screen {
            layout: vertical;
        }
        #main-row {
            height: 1fr;
        }
        #left-pane {
            width: 38%;
            min-width: 32;
            border-right: solid $primary;
            padding: 0 1;
        }
        #filter-btn {
            width: 100%;
            margin-bottom: 1;
        }
        #search-input {
            margin-bottom: 1;
        }
        #entry-list {
            height: 1fr;
            border: round $surface-lighten-2;
        }
        #pager-row {
            height: auto;
            margin-top: 1;
            align-vertical: middle;
        }
        #pager-row Button {
            min-width: 6;
        }
        #page-label {
            width: 1fr;
            content-align: center middle;
            height: 3;
        }
        #right-pane {
            width: 62%;
            padding: 0 1;
        }
        .section-title {
            text-style: bold;
            color: $accent;
            margin-top: 1;
        }
        .readonly-box {
            border: round $surface-lighten-2;
            padding: 0 1;
            background: $surface;
            height: auto;
        }
        #note-box {
            border: round $warning;
            padding: 0 1;
            background: $surface;
            height: auto;
        }
        #warn-box {
            border: round $success;
            padding: 0 1;
            height: auto;
        }
        #warn-box.has-warnings {
            border: round $error;
            color: $error;
        }
        #editor {
            height: 7;
            min-height: 4;
            border: round $primary;
        }
        #actions-bar {
            height: auto;
            margin-top: 1;
            dock: bottom;
        }
        #actions-bar Button {
            margin-right: 1;
        }
        """

        BINDINGS = [
            Binding("ctrl+s", "approve_editor", "Принять", show=True),
            Binding("ctrl+a", "approve_ai", "ИИ как есть", show=True),
            Binding("ctrl+b", "approve_file", "Принять файл", show=True),
            Binding("ctrl+r", "retranslate", "ИИ+подсказка", show=True),
            Binding("ctrl+g", "add_glossary", "Глоссарий", show=True),
            Binding("ctrl+k", "mark_needs_review", "Отложить", show=True),
            Binding("ctrl+x", "mark_skipped", "Оригинал", show=True),
            Binding("ctrl+f", "cycle_filter", "Фильтр", show=True),
            Binding("ctrl+e", "toggle_warnings", "Ошибки", show=True),
            Binding("ctrl+n", "toggle_notes", "Заметки ИИ", show=True),
            Binding("ctrl+w", "apply_disk", "Записать .ftl", show=True),
            Binding("f2", "prev_entry", "Пред.", show=False),
            Binding("f3", "next_entry", "След.", show=False),
            Binding("f5", "prev_page", "Пред.стр", show=False),
            Binding("f6", "next_page", "След.стр", show=False),
            Binding("ctrl+q", "quit", "Выход", show=True),
        ]

        def __init__(self) -> None:
            super().__init__()
            self.filter_name = initial_status
            self.search_query = search
            self.warnings_only = warnings_only
            self.notes_only = notes_only
            self.run_id = run_id
            self.sample_ids = sample_ids
            self.page = 0
            self.page_size = min(PAGE_SIZE, limit) if (limit and limit > 0) else PAGE_SIZE
            self.total_matching = 0
            self.entries: list[TranslationEntry] = []
            self.current_index: int = -1
            self._suppress_editor_change = False
            self._suppress_highlight = False
            self._busy_ai = False

        def compose(self) -> ComposeResult:
            yield Header(show_clock=False)
            with Horizontal(id="main-row"):
                with Vertical(id="left-pane"):
                    yield Button(self._filter_label(), id="filter-btn", variant="primary")
                    yield Input(
                        value=self.search_query,
                        placeholder="Поиск (файл / ключ / текст) + Enter",
                        id="search-input",
                    )
                    yield OptionList(id="entry-list")
                    with Horizontal(id="pager-row"):
                        yield Button("◄ F5", id="btn-prev-page", variant="default")
                        yield Static("0 / 0", id="page-label", markup=False)
                        yield Button("F6 ►", id="btn-next-page", variant="default")

                with Vertical(id="right-pane"):
                    with VerticalScroll(id="detail-scroll"):
                        yield Static("", id="meta-box", classes="readonly-box", markup=False)
                        yield Label(f"Оригинал ({cfg.source_lang}):", classes="section-title", markup=False)
                        yield Static("", id="source-box", classes="readonly-box", markup=False)
                        yield Label(f"Черновик ИИ ({cfg.target_lang}):", classes="section-title", markup=False)
                        yield Static("", id="ai-box", classes="readonly-box", markup=False)
                        yield Label("Заметка ИИ (идиомы / шутки / адаптация):", classes="section-title", markup=False)
                        yield Static("", id="note-box", markup=False)
                        yield Label(f"Перевод ({cfg.target_lang}) — редактирование:", classes="section-title", markup=False)
                        yield TextArea("", id="editor")
                        yield Static("", id="warn-box", markup=False)
                    with Horizontal(id="actions-bar"):
                        yield Button("Принять ^S", id="btn-approve", variant="success")
                        yield Button("ИИ как есть ^A", id="btn-approve-ai", variant="primary")
                        yield Button("Весь файл ^B", id="btn-approve-file", variant="primary")
                        yield Button("ИИ+подсказка ^R", id="btn-retranslate", variant="warning")
                        yield Button("Отложить ^K", id="btn-skip", variant="default")
                        yield Button("Записать ^W", id="btn-apply", variant="default")
            yield Footer()

        def _filter_label(self) -> str:
            flags = []
            if self.sample_ids is not None:
                flags.append(f"sample={len(self.sample_ids)}")
            if self.warnings_only:
                flags.append("warn")
            if self.notes_only:
                flags.append("notes")
            if self.run_id is not None:
                flags.append(f"run#{self.run_id}")
            suffix = f" [{','.join(flags)}]" if flags else ""
            return f"Фильтр: {self.filter_name}{suffix} (^F)"

        def on_mount(self) -> None:
            self._reload_entries(select_index=0)

        def _total_pages(self) -> int:
            if self.total_matching <= 0:
                return 1
            return max(1, math.ceil(self.total_matching / self.page_size))

        def _reload_entries(self, select_index: int = 0) -> None:
            statuses = _statuses_for_filter(self.filter_name)
            self.total_matching = db.count_entries(
                statuses=statuses,
                path_prefix=path_prefix,
                entry_kind=entry_kind,
                warnings_only=self.warnings_only,
                has_notes_only=self.notes_only,
                exclude_references=True,
                search=self.search_query or None,
                run_id=self.run_id,
                ids=self.sample_ids,
            )
            if limit and limit > 0:
                self.total_matching = min(self.total_matching, limit)

            total_pages = self._total_pages()
            self.page = max(0, min(self.page, total_pages - 1))
            offset = self.page * self.page_size
            fetch_limit = self.page_size
            if limit and limit > 0:
                fetch_limit = min(self.page_size, max(0, limit - offset))

            self.entries = (
                db.query_entries(
                    statuses=statuses,
                    path_prefix=path_prefix,
                    entry_kind=entry_kind,
                    warnings_only=self.warnings_only,
                    has_notes_only=self.notes_only,
                    exclude_references=True,
                    search=self.search_query or None,
                    run_id=self.run_id,
                    ids=self.sample_ids,
                    limit=fetch_limit,
                    offset=offset,
                )
                if fetch_limit > 0
                else []
            )

            options: list[Option] = []
            for e in self.entries:
                badge = STATUS_BADGES.get(e.status, "?")
                warn_mark = "!" if e.warnings else ""
                note_mark = "*" if e.ai_notes else ""
                short_key = e.full_key if len(e.full_key) <= 36 else (e.full_key[:33] + "...")
                label_text = f"[{badge}{warn_mark}{note_mark}] {short_key}"
                options.append(Option(Text(label_text), id=str(e.id)))

            ol = self.query_one("#entry-list", OptionList)
            self._suppress_highlight = True
            try:
                ol.set_options(options)
                if self.entries:
                    idx = max(0, min(select_index, len(self.entries) - 1))
                    self.current_index = idx
                    ol.highlighted = idx
                else:
                    self.current_index = -1
            finally:
                self._suppress_highlight = False

            self.query_one("#filter-btn", Button).label = self._filter_label()
            self.query_one("#page-label", Static).update(
                f"Стр. {self.page + 1}/{total_pages} ({self.total_matching} шт.)"
            )
            self._update_subtitle()

            if self.entries and self.current_index >= 0:
                self._show_entry(self.entries[self.current_index])
            else:
                self._show_empty()

        def _update_subtitle(self) -> None:
            st = db.get_stats(path_prefix=path_prefix, run_id=self.run_id)
            bs = st["by_status"]
            tr_total = st["translatable"]
            done_pct = ((bs["approved"] - st["references"]) / tr_total * 100.0) if tr_total else 0.0
            self.sub_title = (
                f"Найдено: {self.total_matching} | Approved: {max(0, bs['approved'] - st['references'])}/{tr_total} ({done_pct:.1f}%) | "
                f"AI: {bs['ai_draft']} | Review: {bs['needs_review']} | Warn: {st['warnings']}"
            )

        def _set_editor_text(self, text: str) -> None:
            ed = self.query_one("#editor", TextArea)
            self._suppress_editor_change = True
            try:
                if hasattr(ed, "load_text"):
                    ed.load_text(text)
                else:
                    ed.text = text
            finally:
                self._suppress_editor_change = False

        def _show_empty(self) -> None:
            self.query_one("#meta-box", Static).update("Нет записей под текущий фильтр.")
            self.query_one("#source-box", Static).update("")
            self.query_one("#ai-box", Static).update("")
            self.query_one("#note-box", Static).update("")
            self._set_editor_text("")
            wb = self.query_one("#warn-box", Static)
            wb.remove_class("has-warnings")
            wb.update("")

        def _show_entry(self, entry: TranslationEntry) -> None:
            ctx = _format_context(entry)
            run_tag = f"  |  Run #{entry.last_run_id}" if entry.last_run_id else ""
            meta_lines = [
                f"#{entry.id}  |  {entry.rel_path}  |  {entry.full_key}",
                f"Тип: {entry.entry_kind}  |  Статус: {entry.status}{run_tag}"
                + (f"  |  Модель: {entry.provider}/{entry.model}" if entry.model else ""),
            ]
            if ctx:
                meta_lines.append(f"Контекст: {ctx}")

            self.query_one("#meta-box", Static).update("\n".join(meta_lines))
            self.query_one("#source-box", Static).update(entry.source_text)
            self.query_one("#ai-box", Static).update(entry.ai_translation or "(нет черновика ИИ)")
            self.query_one("#note-box", Static).update(entry.ai_notes or "(заметок нет)")

            initial_edit = entry.human_translation or entry.ai_translation or ""
            self._set_editor_text(initial_edit)
            self._refresh_live_warnings(entry.source_text, initial_edit)

        def _refresh_live_warnings(self, source_text: str, candidate: str) -> None:
            wb = self.query_one("#warn-box", Static)
            if not candidate.strip():
                wb.remove_class("has-warnings")
                wb.update("Перевод пока пуст.")
                return
            warns = validate_ftl_translation(source_text, candidate, cfg.target_lang)
            if warns:
                wb.add_class("has-warnings")
                wb.update("Предупреждения Fluent:\n" + "\n".join(f"  ! {w}" for w in warns))
            else:
                wb.remove_class("has-warnings")
                wb.update("✓ Fluent синтаксис, переменные и BBCode в порядке.")

        def _current_entry(self) -> TranslationEntry | None:
            if 0 <= self.current_index < len(self.entries):
                return self.entries[self.current_index]
            return None

        def on_option_list_option_highlighted(self, event: OptionList.OptionHighlighted) -> None:
            if self._suppress_highlight:
                return
            idx = event.option_index
            if 0 <= idx < len(self.entries):
                self.current_index = idx
                fresh = db.get_by_id(self.entries[idx].id)
                if fresh:
                    self.entries[idx] = fresh
                    self._show_entry(fresh)

        def on_text_area_changed(self, event: TextArea.Changed) -> None:
            if self._suppress_editor_change or event.text_area.id != "editor":
                return
            e = self._current_entry()
            if e is not None:
                self._refresh_live_warnings(e.source_text, event.text_area.text)

        def on_input_submitted(self, event: Input.Submitted) -> None:
            if event.input.id == "search-input":
                self.search_query = event.value.strip()
                self.page = 0
                self._reload_entries(select_index=0)

        def on_button_pressed(self, event: Button.Pressed) -> None:
            bid = event.button.id
            if bid == "filter-btn":
                self.action_cycle_filter()
            elif bid == "btn-prev-page":
                self.action_prev_page()
            elif bid == "btn-next-page":
                self.action_next_page()
            elif bid == "btn-approve":
                self.action_approve_editor()
            elif bid == "btn-approve-ai":
                self.action_approve_ai()
            elif bid == "btn-approve-file":
                self.action_approve_file()
            elif bid == "btn-retranslate":
                self.action_retranslate()
            elif bid == "btn-skip":
                self.action_mark_needs_review()
            elif bid == "btn-apply":
                self.action_apply_disk()

        def _refresh_after_save(self, advance: bool = True) -> None:
            next_idx = self.current_index
            stay_statuses = _statuses_for_filter(self.filter_name)
            e = self._current_entry()
            still_visible = stay_statuses is None or (e is not None and e.status in stay_statuses)
            if advance and still_visible:
                next_idx = min(self.current_index + 1, max(0, len(self.entries) - 1))
            self._reload_entries(select_index=next_idx)

        def action_approve_editor(self) -> None:
            e = self._current_entry()
            if e is None:
                return
            text = self.query_one("#editor", TextArea).text.strip("\n")
            if not text.strip():
                self.notify("Введите текст перевода перед принятием.", severity="warning")
                return
            warns = validate_ftl_translation(e.source_text, text, cfg.target_lang)
            db.save_human_decision(
                e.id,
                human_translation=text,
                status="approved",
                warnings=warns,
                note="approved in TUI",
            )
            e.status = "approved"
            self.notify(
                f"Принято: {e.full_key}" + (f" (предупреждений: {len(warns)})" if warns else ""),
                severity="warning" if warns else "information",
            )
            self._refresh_after_save(advance=True)

        def action_approve_ai(self) -> None:
            e = self._current_entry()
            if e is None:
                return
            if not e.ai_translation:
                self.notify("У этой записи нет черновика ИИ.", severity="warning")
                return
            warns = validate_ftl_translation(e.source_text, e.ai_translation, cfg.target_lang)
            db.save_human_decision(
                e.id,
                human_translation=e.ai_translation,
                status="approved",
                warnings=warns,
                note="approved AI draft in TUI",
            )
            e.status = "approved"
            self.notify(f"Принят черновик ИИ: {e.full_key}")
            self._refresh_after_save(advance=True)

        def action_approve_file(self) -> None:
            """Bulk-approve all clean `ai_draft` entries (zero Fluent warnings) in the current file."""
            e = self._current_entry()
            if e is None:
                return
            cnt = db.bulk_approve(
                exact_path=e.rel_path,
                run_id=self.run_id,
                statuses=["ai_draft"],
                allow_warnings=False,
            )
            if cnt == 0:
                self.notify(f"В {e.rel_path} нет чистых черновиков ai_draft для массового принятия.", severity="warning")
                return
            self.notify(f"Принято {cnt} чистых строк в файле {e.rel_path}!")
            self._reload_entries(select_index=self.current_index)

        def action_mark_needs_review(self) -> None:
            e = self._current_entry()
            if e is None:
                return
            db.save_human_decision(e.id, status="needs_review")
            e.status = "needs_review"
            self.notify(f"Отложено (needs_review): {e.full_key}")
            self._refresh_after_save(advance=True)

        def action_mark_skipped(self) -> None:
            e = self._current_entry()
            if e is None:
                return
            db.save_human_decision(e.id, human_translation="", status="skipped")
            e.status = "skipped"
            self.notify(f"Оставлен оригинал (skipped): {e.full_key}")
            self._refresh_after_save(advance=True)

        def action_cycle_filter(self) -> None:
            if self.filter_name in STATUS_FILTER_CYCLE:
                pos = (STATUS_FILTER_CYCLE.index(self.filter_name) + 1) % len(STATUS_FILTER_CYCLE)
                self.filter_name = STATUS_FILTER_CYCLE[pos]
            else:
                self.filter_name = STATUS_FILTER_CYCLE[0]
            self.page = 0
            self._reload_entries(select_index=0)

        def action_toggle_warnings(self) -> None:
            self.warnings_only = not self.warnings_only
            self.page = 0
            self._reload_entries(select_index=0)

        def action_toggle_notes(self) -> None:
            self.notes_only = not self.notes_only
            self.page = 0
            self._reload_entries(select_index=0)

        def action_prev_page(self) -> None:
            if self.page > 0:
                self.page -= 1
                self._reload_entries(select_index=0)

        def action_next_page(self) -> None:
            if self.page + 1 < self._total_pages():
                self.page += 1
                self._reload_entries(select_index=0)

        def action_prev_entry(self) -> None:
            if not self.entries:
                return
            if self.current_index > 0:
                idx = self.current_index - 1
                self.current_index = idx
                self.query_one("#entry-list", OptionList).highlighted = idx
                self._show_entry(self.entries[idx])
            elif self.page > 0:
                self.page -= 1
                self._reload_entries(select_index=self.page_size - 1)

        def action_next_entry(self) -> None:
            if not self.entries:
                return
            if self.current_index + 1 < len(self.entries):
                idx = self.current_index + 1
                self.current_index = idx
                self.query_one("#entry-list", OptionList).highlighted = idx
                self._show_entry(self.entries[idx])
            elif self.page + 1 < self._total_pages():
                self.page += 1
                self._reload_entries(select_index=0)

        def action_apply_disk(self) -> None:
            res = apply_translations_to_disk(cfg, db, dry_run=False)
            self.notify(
                f"Записано в {cfg.target_lang}: создано {res.files_created}, обновлено {res.files_changed}.",
                severity="information",
            )

        def action_add_glossary(self) -> None:
            def _on_close(result: tuple[str, str, str] | None) -> None:
                if result is None:
                    return
                src, tgt, note = result
                glossary.add_term(src, tgt, note)
                self.notify(f"Добавлено в глоссарий: {src} => {tgt}")

            self.push_screen(GlossaryModal(), _on_close)

        def action_retranslate(self) -> None:
            e = self._current_entry()
            if e is None:
                return
            if self._busy_ai:
                self.notify("Запрос к ИИ уже выполняется, подождите...", severity="warning")
                return

            def _on_hint(hint: str | None) -> None:
                if hint is None:
                    return
                self._busy_ai = True
                p_cfg = cfg.get_provider(provider_override)
                self.notify(f"Запрос к {p_cfg.name}/{p_cfg.model}...", severity="information")
                self._run_ai_worker(e, hint)

            self.push_screen(RetranslateModal(), _on_hint)

        @work(thread=True)
        def _run_ai_worker(self, entry: TranslationEntry, hint: str) -> None:
            try:
                p_cfg = cfg.get_provider(provider_override)
                with LLMClient(
                    p_cfg,
                    timeout_seconds=cfg.translation.timeout_seconds,
                    max_retries=cfg.translation.max_retries,
                ) as client:
                    results = translate_batch(
                        client,
                        [entry],
                        cfg=cfg,
                        glossary=glossary,
                        two_pass=cfg.translation.two_pass,
                        human_hint=hint or None,
                    )
                self.call_from_thread(self._on_ai_done, entry.id, results, p_cfg.name, p_cfg.model, None)
            except Exception as exc:
                self.call_from_thread(self._on_ai_done, entry.id, [], "", "", str(exc))

        def _on_ai_done(
            self,
            entry_id: int,
            results: list[Any],
            provider_name: str,
            model_name: str,
            err_msg: str | None,
        ) -> None:
            self._busy_ai = False
            if err_msg:
                self.notify(f"Ошибка ИИ: {err_msg}", severity="error")
                return
            if not results or not results[0].translation:
                self.notify("ИИ не вернул перевод.", severity="warning")
                return
            res = results[0]
            db.save_ai_result(
                entry_id,
                translation=res.translation,
                notes=res.note,
                needs_review=res.needs_review,
                warnings=res.warnings,
                provider=provider_name,
                model=model_name,
            )
            db.commit()
            fresh = db.get_by_id(entry_id)
            if fresh is not None:
                for i, item in enumerate(self.entries):
                    if item.id == entry_id:
                        self.entries[i] = fresh
                        if i == self.current_index:
                            self._show_entry(fresh)
                            self._set_editor_text(fresh.ai_translation)
                        break
            self._update_subtitle()
            self.notify("Получен новый вариант от ИИ!", severity="information")

    app = PulsarTranslatorApp()
    app.run()
    return 0
