//! Space Station Pulsar Localization Tool (CLI + TUI) — Rust rewrite.
//!
//! Full parity with `main.py` across all 20 subcommands, SQLite state `.state/ru-RU.sqlite3`,
//! `config.json`, `glossary.ru-RU.json`, and full-screen `ratatui` TUI.

mod config;
mod ftl;
mod glossary;
mod grammar;
mod guidebook;
mod llm;
mod maps;
mod report;
mod review;
mod storage;
mod sync;
mod tui;
mod ui;
mod yaml_extract;

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use indexmap::IndexMap;
use serde_json::json;
use walkdir::WalkDir;

use crate::config::{detect_tool_dir, load_config, AppConfig};
use crate::ftl::{format_ftl_entry, has_strict_fluent_parser, parse_ftl_file, validate_ftl_translation};
use crate::glossary::load_glossary;
use crate::grammar::{audit_russian_entries, category_label, GRAMMAR_CATEGORIES};
use crate::guidebook::validate_guidebook_translation;
use crate::llm::{
    group_entries_into_batches, translate_batch, AiItemResult, LLMClient, UsageStats,
};
use crate::report::{build_markdown_report, fmt_int_commas, fmt_usd, save_report};
use crate::review::{export_review_file, import_review_file, run_interactive_review};
use crate::storage::{QueryFilter, TranslationDB, TranslationEntry, VALID_STATUSES};
use crate::sync::{
    apply_translations_to_disk, sync_entity_sources, sync_ftl_sources, sync_guidebook_sources,
    sync_map_sources,
};
use crate::tui::{launch_tui, TuiOptions};
use crate::yaml_extract::{
    build_yaml_patches, scan_hardcoded_yaml_strings, DEFAULT_HARDCODED_FIELDS,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum EntryKindArg {
    Ftl,
    Entity,
    #[value(name = "yaml_extracted")]
    YamlExtracted,
    Guidebook,
    Map,
}

impl EntryKindArg {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Ftl => "ftl",
            Self::Entity => "entity",
            Self::YamlExtracted => "yaml_extracted",
            Self::Guidebook => "guidebook",
            Self::Map => "map",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FilesFilterArg {
    All,
    Untranslated,
    Partial,
    Done,
    #[value(name = "has-drafts")]
    HasDrafts,
    #[value(name = "needs-review")]
    NeedsReview,
    Warnings,
}

impl FilesFilterArg {
    fn as_str(&self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Untranslated => "untranslated",
            Self::Partial => "partial",
            Self::Done => "done",
            Self::HasDrafts => "has-drafts",
            Self::NeedsReview => "needs-review",
            Self::Warnings => "warnings",
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "pulsar-translate",
    about = "Инструмент локализации Space Station Pulsar (ИИ + человек, FTL + YAML, CLI + TUI)."
)]
struct Cli {
    /// Путь к JSON-файлу конфигурации (по умолчанию config.json)
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// Исходный язык (по умолчанию en-US)
    #[arg(long = "source-lang", global = true)]
    source_lang: Option<String>,

    /// Целевой язык (по умолчанию ru-RU)
    #[arg(short = 'l', long = "lang", global = true)]
    lang: Option<String>,

    /// Провайдер ИИ: openrouter | local | ollama
    #[arg(short = 'p', long = "provider", global = true)]
    provider: Option<String>,

    /// Переопределить модель ИИ
    #[arg(short = 'm', long = "model", global = true)]
    model: Option<String>,

    /// Переопределить URL API провайдера
    #[arg(long = "base-url", global = true)]
    base_url: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Создать config.json из шаблона и инициализировать БД
    Init(InitArgs),
    /// Синхронизировать .ftl (и опционально entities/guidebooks/maps) в базу перевода
    Sync(SyncArgs),
    /// Синхронизировать XML/TXT руководства из Resources/ServerInfo/ (без изменения апстрим-файлов)
    #[command(name = "sync-guidebooks")]
    SyncGuidebooks(PathOnlyArgs),
    /// Извлечь уникальные MetaData.name/desc из карт Resources/Maps/ в словарь _pulsar/map-*.ftl
    #[command(name = "sync-maps")]
    SyncMaps(PathOnlyArgs),
    /// Извлечь name/description/suffix у type: entity в ent-<ID> без изменения .yml
    #[command(name = "extract-entities")]
    ExtractEntities(PathOnlyArgs),
    /// Найти и вынести захардкоженные строки из не-entity/компонентных YAML в .ftl (по умолчанию dry-run)
    #[command(name = "extract-yaml")]
    ExtractYaml(ExtractYamlArgs),
    /// Перевести непереведённые строки с помощью ИИ (с записью Run #ID)
    Translate(TranslateArgs),
    /// Полный автоматический прогон: sync -> translate -> отчёт (и опционально apply)
    Auto(AutoArgs),
    /// Полноэкранный TUI-редактор с пагинацией (ratatui)
    Tui(TuiArgs),
    /// Пошаговая интерактивная проверка переводов в терминале (без TUI)
    Review(ReviewArgs),
    /// Массово принять чистые черновики ИИ (по умолчанию только ai_draft без предупреждений Fluent)
    Approve(ApproveArgs),
    /// Пофайловый прогресс: что переведено, что частично, что не тронуто
    Files(FilesArgs),
    /// История всех прогонов ИИ (модель, объём, токены, стоимость, предупреждения, ошибки)
    Runs(RunsArgs),
    /// Отчёт о том, что перевёл ИИ (файлы, идиомы/шутки, предупреждения Fluent, расход)
    Report(ReportArgs),
    /// Экспортировать переводы в .tsv/.csv/.json для внешней правки
    #[command(name = "export-review")]
    ExportReview(ExportReviewArgs),
    /// Импортировать отредактированный .tsv/.csv/.json обратно в базу
    #[command(name = "import-review")]
    ImportReview(ImportReviewArgs),
    /// Записать переводы из базы в Resources/Locale/<lang>/
    Apply(ApplyArgs),
    /// Аудит и точечная полировка русской грамматики, падежей, рода и терминологии (по умолчанию только отчёт)
    Polish(PolishArgs),
    /// Проверить синтаксис Fluent, переменные и BBCode у всех переводов
    Validate(ValidateArgs),
    /// Показать прогресс перевода по статусам, файлам и разделам
    Status(StatusArgs),
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Перезаписать существующий config.json
    #[arg(long)]
    force: bool,
}

#[derive(Args, Debug)]
struct PathOnlyArgs {
    /// Фильтр пути
    #[arg(long)]
    path: Option<String>,
}

#[derive(Args, Debug)]
struct SyncArgs {
    /// Фильтр по пути внутри Resources/Locale/<source_lang>/
    #[arg(long)]
    path: Option<String>,
    /// Также извлечь все type: entity из YAML
    #[arg(long = "with-entities")]
    with_entities: bool,
    /// Фильтр пути внутри Resources/Prototypes/ для --with-entities
    #[arg(long = "entity-path")]
    entity_path: Option<String>,
    /// Также синхронизировать XML/TXT руководства из Resources/ServerInfo/
    #[arg(long = "with-guidebooks")]
    with_guidebooks: bool,
    /// Фильтр пути внутри Resources/ServerInfo/ для --with-guidebooks
    #[arg(long = "guidebook-path")]
    guidebook_path: Option<String>,
    /// Также извлечь уникальные MetaData.name/desc из карт Resources/Maps/
    #[arg(long = "with-maps")]
    with_maps: bool,
    /// Фильтр пути карты для --with-maps (напр. box.yml)
    #[arg(long = "map-path")]
    map_path: Option<String>,
}

#[derive(Args, Debug)]
struct ExtractYamlArgs {
    /// Фильтр пути внутри Resources/Prototypes/ (напр. _Pulsar)
    #[arg(long)]
    path: Option<String>,
    /// Список YAML-полей через запятую (по умолчанию name,description,desc,title,text,...)
    #[arg(long)]
    fields: Option<String>,
    /// Также проверять поля внутри components у entity
    #[arg(long = "include-components")]
    include_components: bool,
    /// Включать однословные строки (выше риск ложных срабатываний)
    #[arg(long = "allow-single-word")]
    allow_single_word: bool,
    /// Показать цветной unified diff изменений YAML
    #[arg(long)]
    diff: bool,
    /// Сколько кандидатов показать в таблице (по умолчанию 50)
    #[arg(long, default_value_t = 50)]
    limit: usize,
    /// Применить: записать ключи в en-US .ftl и заменить строки в .yml
    #[arg(long)]
    apply: bool,
}

#[derive(Args, Debug)]
struct TranslateArgs {
    /// Фильтр пути (напр. generic.ftl или prototypes/entities/clothing/)
    #[arg(long)]
    path: Option<String>,
    /// Тип записей
    #[arg(long, value_enum)]
    kind: Option<EntryKindArg>,
    /// Максимум записей за один запуск (по порядку)
    #[arg(long)]
    limit: Option<usize>,
    /// Пробный перевод: выбрать ~N случайных строк равномерно из разных файлов
    #[arg(long)]
    sample: Option<usize>,
    /// Пробный перевод: выбрать K случайных файлов и перевести их целиком
    #[arg(long = "sample-files")]
    sample_files: Option<usize>,
    /// Зерно ГСЧ для воспроизводимой выборки --sample / --sample-files
    #[arg(long)]
    seed: Option<u64>,
    /// Размер батча (переопределяет config.json)
    #[arg(long = "batch-size")]
    batch_size: Option<usize>,
    /// Число параллельных запросов к ИИ (для OpenRouter: 3-6; для локальной: 1)
    #[arg(short = 'w', long, default_value_t = 1)]
    workers: usize,
    /// Двухпроходный перевод: перевод + редакторская вычитка идиом/шуток
    #[arg(long = "two-pass")]
    two_pass: bool,
    /// Фильтр подстроки по ключу/оригиналу/переводу (удобно с --retranslate)
    #[arg(long)]
    search: Option<String>,
    /// Также переперевести устаревшие (outdated) записи
    #[arg(long = "include-outdated")]
    include_outdated: bool,
    /// Также переперевести needs_review
    #[arg(long = "include-needs-review")]
    include_needs_review: bool,
    /// Переперевести уже переведённые записи (требует --path / --search / --limit)
    #[arg(long)]
    retranslate: bool,
    /// Не останавливаться при ошибке отдельного батча
    #[arg(long = "continue-on-error")]
    continue_on_error: bool,
    /// Показать план батчей и выбранные файлы без отправки запросов к ИИ
    #[arg(long = "dry-run")]
    dry_run: bool,
}

#[derive(Args, Debug)]
struct AutoArgs {
    /// Ограничить прогон путём (если не указан — вся игра)
    #[arg(long)]
    path: Option<String>,
    /// Также синхронизировать все entity из YAML
    #[arg(long = "with-entities")]
    with_entities: bool,
    /// Фильтр пути YAML для --with-entities
    #[arg(long = "entity-path")]
    entity_path: Option<String>,
    /// Также синхронизировать руководства Resources/ServerInfo/
    #[arg(long = "with-guidebooks")]
    with_guidebooks: bool,
    /// Фильтр пути для --with-guidebooks
    #[arg(long = "guidebook-path")]
    guidebook_path: Option<String>,
    /// Также синхронизировать имена/описания карт Resources/Maps/
    #[arg(long = "with-maps")]
    with_maps: bool,
    /// Фильтр пути для --with-maps
    #[arg(long = "map-path")]
    map_path: Option<String>,
    /// Тип записей
    #[arg(long, value_enum)]
    kind: Option<EntryKindArg>,
    /// Максимум записей за этот прогон (по порядку)
    #[arg(long)]
    limit: Option<usize>,
    /// Пробный прогон: перевести ~N случайных строк из разных файлов
    #[arg(long)]
    sample: Option<usize>,
    /// Пробный прогон: перевести K случайных файлов целиком
    #[arg(long = "sample-files")]
    sample_files: Option<usize>,
    /// Зерно ГСЧ для --sample / --sample-files
    #[arg(long)]
    seed: Option<u64>,
    /// Размер батча
    #[arg(long = "batch-size")]
    batch_size: Option<usize>,
    /// Число параллельных потоков к ИИ
    #[arg(short = 'w', long, default_value_t = 1)]
    workers: usize,
    /// Двухпроходный режим с редакторской полировкой
    #[arg(long = "two-pass")]
    two_pass: bool,
    /// Также переперевести needs_review
    #[arg(long = "include-needs-review")]
    include_needs_review: bool,
    /// Сразу записать черновики ИИ в Resources/Locale/<lang>/
    #[arg(long = "apply-drafts")]
    apply_drafts: bool,
    /// Создавать также чистые файлы-ссылки { ent-Parent }
    #[arg(long = "include-ref-files")]
    include_ref_files: bool,
    /// Показать план без запросов к ИИ
    #[arg(long = "dry-run")]
    dry_run: bool,
}

#[derive(Args, Debug)]
struct TuiArgs {
    /// pending | all | список статусов через запятую
    #[arg(long, default_value = "pending")]
    status: String,
    /// Фильтр по пути .ftl
    #[arg(long)]
    path: Option<String>,
    /// Тип записей
    #[arg(long, value_enum)]
    kind: Option<EntryKindArg>,
    /// Фильтр по прогону ИИ (ID или 'latest')
    #[arg(long)]
    run: Option<String>,
    /// Показать только записи с предупреждениями Fluent
    #[arg(long = "warnings-only")]
    warnings_only: bool,
    /// Показать только записи с заметками ИИ об идиомах/шутках
    #[arg(long = "notes-only")]
    notes_only: bool,
    /// Начальный поисковый запрос
    #[arg(long)]
    search: Option<String>,
    /// Случайная равномерная выборка N строк по разным файлам
    #[arg(long)]
    sample: Option<usize>,
    /// Зерно ГСЧ для воспроизводимой выборки --sample
    #[arg(long)]
    seed: Option<u64>,
    /// Максимум записей
    #[arg(long)]
    limit: Option<usize>,
}

#[derive(Args, Debug)]
struct ReviewArgs {
    /// pending | all | список статусов через запятую
    #[arg(long, default_value = "pending")]
    status: String,
    /// Фильтр по пути .ftl
    #[arg(long)]
    path: Option<String>,
    /// Тип записей
    #[arg(long, value_enum)]
    kind: Option<EntryKindArg>,
    /// Фильтр по прогону ИИ (ID или 'latest')
    #[arg(long)]
    run: Option<String>,
    /// Показать только записи с предупреждениями Fluent
    #[arg(long = "warnings-only")]
    warnings_only: bool,
    /// Показать только записи с заметками ИИ
    #[arg(long = "notes-only")]
    notes_only: bool,
    /// Поиск по ключу/оригиналу/переводу/заметкам
    #[arg(long)]
    search: Option<String>,
    /// Случайная равномерная выборка N строк по разным файлам
    #[arg(long)]
    sample: Option<usize>,
    /// Зерно ГСЧ для --sample
    #[arg(long)]
    seed: Option<u64>,
    /// Максимум записей
    #[arg(long)]
    limit: Option<usize>,
    /// Команда внешнего редактора для клавиши [E]
    #[arg(long)]
    editor: Option<String>,
}

#[derive(Args, Debug)]
struct ApproveArgs {
    /// Фильтр файла или папки .ftl
    #[arg(long)]
    path: Option<String>,
    /// Принять только из конкретного прогона ИИ (ID или 'latest')
    #[arg(long)]
    run: Option<String>,
    /// Также принять строки со статусом needs_review
    #[arg(long = "include-needs-review")]
    include_needs_review: bool,
    /// Также принять outdated
    #[arg(long = "include-outdated")]
    include_outdated: bool,
    /// Разрешить принятие строк с предупреждениями Fluent
    #[arg(long = "allow-warnings")]
    allow_warnings: bool,
    /// Только посчитать, сколько строк будет принято
    #[arg(long = "dry-run")]
    dry_run: bool,
}

#[derive(Args, Debug)]
struct FilesArgs {
    /// Фильтр состояния файлов
    #[arg(long, value_enum, default_value_t = FilesFilterArg::All)]
    filter: FilesFilterArg,
    /// Фильтр префикса пути
    #[arg(long)]
    path: Option<String>,
    /// Показать только файлы, затронутые прогоном (ID или 'latest')
    #[arg(long)]
    run: Option<String>,
    /// Сколько файлов показать в таблице
    #[arg(long, default_value_t = 50)]
    limit: usize,
}

#[derive(Args, Debug)]
struct RunsArgs {
    /// Сколько последних прогонов показать
    #[arg(long, default_value_t = 20)]
    limit: usize,
}

#[derive(Args, Debug)]
struct ReportArgs {
    /// Отчёт по конкретному прогону (ID или 'latest'; если не указан — по всему проекту)
    #[arg(long)]
    run: Option<String>,
    /// Фильтр пути
    #[arg(long)]
    path: Option<String>,
    /// Максимум примеров в секциях идиом и предупреждений
    #[arg(long, default_value_t = 100)]
    limit: usize,
    /// Сохранить отчёт в Markdown-файл (иначе вывод в консоль)
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug)]
struct ExportReviewArgs {
    /// Путь к выходному файлу (.tsv, .csv или .json)
    #[arg(short = 'o', long)]
    output: PathBuf,
    /// pending | all | список статусов через запятую
    #[arg(long, default_value = "pending")]
    status: String,
    /// Фильтр по пути .ftl
    #[arg(long)]
    path: Option<String>,
    /// Тип записей
    #[arg(long, value_enum)]
    kind: Option<EntryKindArg>,
    /// Фильтр по прогону ИИ (ID или 'latest')
    #[arg(long)]
    run: Option<String>,
    /// Только с предупреждениями Fluent
    #[arg(long = "warnings-only")]
    warnings_only: bool,
    /// Только с заметками ИИ
    #[arg(long = "notes-only")]
    notes_only: bool,
    /// Поиск по подстроке
    #[arg(long)]
    search: Option<String>,
    /// Случайная равномерная выборка N строк по разным файлам
    #[arg(long)]
    sample: Option<usize>,
    /// Зерно ГСЧ для --sample
    #[arg(long)]
    seed: Option<u64>,
    /// Максимум записей
    #[arg(long)]
    limit: Option<usize>,
}

#[derive(Args, Debug)]
struct ImportReviewArgs {
    /// Путь к файлу (.tsv, .csv или .json)
    #[arg(short = 'i', long)]
    input: PathBuf,
    /// Не менять статус на approved автоматически при правке
    #[arg(long = "no-auto-approve")]
    no_auto_approve: bool,
}

#[derive(Args, Debug)]
struct ApplyArgs {
    /// Ограничить запись указанным префиксом пути
    #[arg(long)]
    path: Option<String>,
    /// Записывать также непроверенные черновики ИИ (для тестов в игре)
    #[arg(long = "include-ai-drafts")]
    include_ai_drafts: bool,
    /// Создавать файлы, состоящие только из ссылок { ent-Parent }
    #[arg(long = "include-ref-files")]
    include_ref_files: bool,
    /// Не записывать файлы, только показать статистику
    #[arg(long = "dry-run")]
    dry_run: bool,
    /// Показать цветной unified diff изменяемых .ftl файлов
    #[arg(long)]
    diff: bool,
}

#[derive(Args, Debug)]
struct PolishArgs {
    /// all или список категорий через запятую
    #[arg(long, default_value = "all")]
    category: String,
    /// Ограничить аудит/полировку путём .ftl
    #[arg(long)]
    path: Option<String>,
    /// Сколько примеров показать в таблице аудита
    #[arg(long, default_value_t = 25)]
    show: usize,
    /// Максимум записей для исправления за один запуск
    #[arg(long)]
    limit: Option<usize>,
    /// Исправить найденные проблемы с помощью ИИ (2-pass редактор)
    #[arg(long)]
    fix: bool,
    /// Отключить второй редакторский проход при --fix (дешевле)
    #[arg(long = "no-two-pass")]
    no_two_pass: bool,
    /// Размер батча при --fix
    #[arg(long = "batch-size")]
    batch_size: Option<usize>,
    /// Число параллельных запросов к ИИ при --fix
    #[arg(short = 'w', long, default_value_t = 1)]
    workers: usize,
    /// Не останавливаться при ошибке батча
    #[arg(long = "continue-on-error")]
    continue_on_error: bool,
    /// Показать план батчей при --fix без запросов к ИИ
    #[arg(long = "dry-run")]
    dry_run: bool,
}

#[derive(Args, Debug)]
struct ValidateArgs {
    /// Фильтр по пути
    #[arg(long)]
    path: Option<String>,
    /// Максимум строк в отчёте
    #[arg(long, default_value_t = 50)]
    limit: usize,
}

#[derive(Args, Debug)]
struct StatusArgs {
    /// Фильтр по пути
    #[arg(long)]
    path: Option<String>,
    /// Сколько разделов показать
    #[arg(long, default_value_t = 20)]
    top: usize,
}

// ---------------------------------------------------------------------------
// Formatting & CLI helpers
// ---------------------------------------------------------------------------

fn format_tokens(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn format_usage_summary(
    prompt_tokens: i64,
    completion_tokens: i64,
    cached_tokens: i64,
    reasoning_tokens: i64,
    cost_usd: f64,
) -> String {
    let extra_in = if cached_tokens != 0 {
        format!(" (кэш: {})", fmt_int_commas(cached_tokens))
    } else {
        String::new()
    };
    let extra_out = if reasoning_tokens != 0 {
        format!(" (reasoning: {})", fmt_int_commas(reasoning_tokens))
    } else {
        String::new()
    };
    let total = prompt_tokens + completion_tokens;
    format!(
        "вход {}{} / выход {}{} (всего {}) | стоимость: {}",
        fmt_int_commas(prompt_tokens),
        extra_in,
        fmt_int_commas(completion_tokens),
        extra_out,
        fmt_int_commas(total),
        fmt_usd(cost_usd)
    )
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars).collect();
        out.push_str("...");
        out
    }
}

fn load_cfg_from_cli(cli: &Cli) -> Result<AppConfig> {
    load_config(
        cli.config.as_deref(),
        cli.source_lang.as_deref(),
        cli.lang.as_deref(),
        cli.provider.as_deref(),
        cli.model.as_deref(),
        cli.base_url.as_deref(),
    )
}

fn resolve_run_id(db: &TranslationDB, run_arg: Option<&str>) -> Result<Option<i64>> {
    let Some(raw) = run_arg.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if raw.eq_ignore_ascii_case("latest") {
        let latest = db
            .get_latest_run()?
            .ok_or_else(|| anyhow!("В базе ещё нет ни одного прогона ИИ."))?;
        return Ok(Some(latest.id));
    }
    let id: i64 = raw
        .parse()
        .map_err(|_| anyhow!("Некорректный ID прогона: {raw}"))?;
    Ok(Some(id))
}

fn parse_status_filter(status_arg: &str) -> Option<Vec<String>> {
    if status_arg == "pending" {
        return Some(vec![
            "needs_review".to_string(),
            "ai_draft".to_string(),
            "outdated".to_string(),
        ]);
    }
    if status_arg == "all" {
        return None;
    }
    let parsed: Vec<String> = status_arg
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

// ---------------------------------------------------------------------------
// Translation job runner (single-thread + parallel worker pool + Ctrl+C)
// ---------------------------------------------------------------------------

struct TranslationJobOpts {
    path_filter: Option<String>,
    entry_kind: Option<String>,
    limit: Option<usize>,
    sample: Option<usize>,
    sample_files: Option<usize>,
    seed: Option<u64>,
    batch_size: Option<usize>,
    two_pass: bool,
    search: Option<String>,
    ids_filter: Option<Vec<i64>>,
    per_item_hints: Option<HashMap<i64, String>>,
    run_label: Option<String>,
    include_outdated: bool,
    include_needs_review: bool,
    retranslate: bool,
    continue_on_error: bool,
    workers: usize,
    dry_run: bool,
}

fn append_log(log_path: &Path, msg: &str) {
    if let Ok(mut fh) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(fh, "{msg}");
    }
}

fn batch_usage_log(u: &UsageStats) -> String {
    if u.total_tokens() == 0 && u.cost_usd <= 0.0 {
        return String::new();
    }
    let mut extra = String::new();
    if u.cached_tokens != 0 {
        extra.push_str(&format!(", cached={}", u.cached_tokens));
    }
    if u.reasoning_tokens != 0 {
        extra.push_str(&format!(", reason={}", u.reasoning_tokens));
    }
    format!(
        " | in={}, out={}{}, cost={}",
        u.prompt_tokens,
        u.completion_tokens,
        extra,
        fmt_usd(u.cost_usd)
    )
}

fn usage_tag(run_usage: &UsageStats, done_items: i64, total_entries: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    if run_usage.total_tokens() > 0 {
        parts.push(format!("{} tok", format_tokens(run_usage.total_tokens())));
    }
    if run_usage.cost_usd > 0.0 {
        let mut cost_s = fmt_usd(run_usage.cost_usd);
        if done_items > 0 && (done_items as usize) < total_entries {
            let est = run_usage.cost_usd / done_items as f64 * total_entries as f64;
            cost_s.push_str(&format!(" / ~{}", fmt_usd(est)));
        }
        parts.push(cost_s);
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" | {}", parts.join(" | "))
    }
}

fn run_translation_job(
    cfg: &AppConfig,
    db: &TranslationDB,
    opts: TranslationJobOpts,
    interrupted: &Arc<AtomicBool>,
) -> Result<(i32, Option<i64>)> {
    if opts.retranslate
        && opts.path_filter.is_none()
        && opts.search.is_none()
        && opts.ids_filter.is_none()
        && opts.sample.is_none()
        && opts.sample_files.is_none()
        && opts.limit.is_none()
    {
        ui::error(
            "Для --retranslate обязательно укажите фильтр (--path, --search, --sample или --limit), чтобы случайно не переперевести всю базу.",
        );
        return Ok((1, None));
    }

    let provider_cfg = cfg.get_provider(None)?.clone();
    let glossary = load_glossary(&cfg.glossary_path(), &cfg.target_lang)?;
    let workers = opts.workers.max(1);

    let statuses: Vec<String> = if opts.retranslate {
        vec![
            "untranslated".into(),
            "ai_draft".into(),
            "needs_review".into(),
            "outdated".into(),
            "approved".into(),
        ]
    } else {
        let mut s = vec!["untranslated".to_string()];
        if opts.include_outdated {
            s.push("outdated".to_string());
        }
        if opts.include_needs_review {
            s.push("needs_review".to_string());
        }
        s
    };

    let mut selected_rel_paths: Option<Vec<String>> = None;
    let mut sample_ids: Option<Vec<i64>> = None;

    if let Some(sf) = opts.sample_files {
        let base_filter = QueryFilter {
            statuses: Some(statuses.clone()),
            path_prefix: opts.path_filter.clone(),
            entry_kind: opts.entry_kind.clone(),
            exclude_references: true,
            ..Default::default()
        };
        let paths = db.sample_rel_paths(sf, &base_filter, opts.seed)?;
        if paths.is_empty() {
            ui::info("Нет файлов с непереведёнными строками по заданным фильтрам.");
            return Ok((0, None));
        }
        let preview = paths.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        let more = if paths.len() > 6 {
            format!(" (+ ещё {})", paths.len() - 6)
        } else {
            String::new()
        };
        ui::info(&format!(
            "Случайно выбрано файлов: {} ({}{})",
            paths.len(),
            preview,
            more
        ));
        selected_rel_paths = Some(paths);
    }

    if let Some(sn) = opts.sample {
        let base_filter = QueryFilter {
            statuses: Some(statuses.clone()),
            path_prefix: opts.path_filter.clone(),
            entry_kind: opts.entry_kind.clone(),
            exclude_references: true,
            rel_paths: selected_rel_paths.clone(),
            ..Default::default()
        };
        sample_ids = Some(db.sample_entry_ids(sn, &base_filter, true, opts.seed)?);
    }

    let effective_ids = opts.ids_filter.clone().or(sample_ids);
    let entries = db.query_entries(&QueryFilter {
        statuses: Some(statuses),
        path_prefix: opts.path_filter.clone(),
        entry_kind: opts.entry_kind.clone(),
        search: opts.search.clone(),
        exclude_references: true,
        rel_paths: selected_rel_paths,
        ids: effective_ids,
        limit: opts.limit,
        ..Default::default()
    })?;

    if entries.is_empty() {
        ui::info("Нет записей для перевода по заданным фильтрам.");
        return Ok((0, None));
    }

    let distinct_files: Vec<String> = entries
        .iter()
        .map(|e| e.rel_path.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    if opts.sample.is_some() || opts.sample_files.is_some() {
        let seed_tag = opts
            .seed
            .map(|s| format!(" (seed={s})"))
            .unwrap_or_default();
        ui::info(&format!(
            "Пробная выборка для перевода: {} строк из {} файлов{}.",
            entries.len(),
            distinct_files.len(),
            seed_tag
        ));
    }

    let batches = group_entries_into_batches(
        &entries,
        opts.batch_size.unwrap_or(cfg.translation.batch_size),
        cfg.translation.max_chars_per_batch,
    );

    ui::info(&format!(
        "Провайдер: {} ({}) | Язык: {} -> {} | Записей: {} | Батчей: {} | Потоков: {} | 2-pass: {}",
        provider_cfg.name,
        provider_cfg.model,
        cfg.source_lang,
        cfg.target_lang,
        entries.len(),
        batches.len(),
        workers,
        if opts.two_pass { "да" } else { "нет" }
    ));

    if opts.dry_run {
        if opts.sample.is_some() || opts.sample_files.is_some() {
            ui::dim("Выбранные файлы:");
            for fp in distinct_files.iter().take(15) {
                ui::dim(&format!("  - {fp}"));
            }
            if distinct_files.len() > 15 {
                ui::dim(&format!("  ... и ещё {} файлов.", distinct_files.len() - 15));
            }
        }
        for (i, b) in batches.iter().take(5).enumerate() {
            ui::dim(&format!(
                "  Batch {}: {} шт. ({} ... {})",
                i + 1,
                b.len(),
                b[0].rel_path,
                b.last().unwrap().full_key()
            ));
        }
        if batches.len() > 5 {
            ui::dim(&format!("  ... и ещё {} батчей.", batches.len() - 5));
        }
        ui::warn("Dry-run завершён, запросы к ИИ не отправлялись.");
        return Ok((0, None));
    }

    let mut run_scope = opts
        .run_label
        .clone()
        .or_else(|| opts.path_filter.clone())
        .unwrap_or_default();
    if opts.sample.is_some() || opts.sample_files.is_some() {
        let tag = format!("sample={}/{}f", entries.len(), distinct_files.len());
        if run_scope.is_empty() {
            run_scope = format!("[{tag}]");
        } else {
            run_scope = format!("{run_scope} [{tag}]");
        }
    }

    let run_id = db.create_run(
        &provider_cfg.name,
        &provider_cfg.model,
        &run_scope,
        opts.entry_kind.as_deref().unwrap_or(""),
        opts.two_pass,
        entries.len() as i64,
    )?;

    let runs_dir = cfg.state_root().join("runs");
    fs::create_dir_all(&runs_dir)?;
    let log_path = runs_dir.join(format!("run_{run_id}.log"));
    ui::info(&format!(
        "Запущен прогон Run #{run_id} (лог: {})",
        log_path.display()
    ));

    let mut done_items: i64 = 0;
    let mut flagged_review: i64 = 0;
    let mut warn_items: i64 = 0;
    let mut err_batches: i64 = 0;
    let mut run_usage = UsageStats::default();
    let t0 = Instant::now();
    let mut final_status = "completed";
    let mut exit_code = 0i32;

    append_log(
        &log_path,
        &format!(
            "=== Run #{run_id} | {}/{} | {}->{} | planned={} | batches={} | workers={} ===",
            provider_cfg.name,
            provider_cfg.model,
            cfg.source_lang,
            cfg.target_lang,
            entries.len(),
            batches.len(),
            workers
        ),
    );

    let persist_progress = |db: &TranslationDB,
                            done: i64,
                            flagged: i64,
                            warns: i64,
                            errs: i64,
                            u: &UsageStats,
                            status: Option<&str>| {
        let _ = db.update_run_progress(
            run_id,
            done,
            flagged,
            warns,
            errs,
            Some(u.prompt_tokens),
            Some(u.completion_tokens),
            Some(u.cached_tokens),
            Some(u.reasoning_tokens),
            Some(u.cost_usd),
            status,
            None,
        );
    };

    let commit_batch = |db: &TranslationDB,
                        batch: &[TranslationEntry],
                        results: &[AiItemResult],
                        batch_usage: &UsageStats,
                        done_items: &mut i64,
                        flagged_review: &mut i64,
                        warn_items: &mut i64,
                        err_batches: i64,
                        run_usage: &mut UsageStats|
     -> Result<()> {
        run_usage.add(batch_usage);
        let entry_map: HashMap<i64, &TranslationEntry> =
            batch.iter().map(|e| (e.id, e)).collect();

        db.begin_transaction()?;
        let res: Result<()> = (|| {
            for r in results {
                if r.translation.is_empty() {
                    *warn_items += 1;
                    append_log(&log_path, &format!("  [WARN] #{} missing translation", r.entry_id));
                    continue;
                }
                db.save_ai_result(
                    r.entry_id,
                    &r.translation,
                    &r.note,
                    r.needs_review,
                    &r.warnings,
                    &provider_cfg.name,
                    &provider_cfg.model,
                    Some(run_id),
                    opts.retranslate,
                )?;
                *done_items += 1;
                let key_label = entry_map
                    .get(&r.entry_id)
                    .map(|e| format!("{}::{}", e.rel_path, e.full_key()))
                    .unwrap_or_else(|| format!("#{}", r.entry_id));
                if r.needs_review {
                    *flagged_review += 1;
                    append_log(
                        &log_path,
                        &format!("  [REVIEW] {key_label} | note={:?}", r.note),
                    );
                }
                if !r.warnings.is_empty() {
                    *warn_items += 1;
                    append_log(
                        &log_path,
                        &format!("  [FLUENT WARN] {key_label} | {}", r.warnings.join("; ")),
                    );
                }
            }
            persist_progress(
                db,
                *done_items,
                *flagged_review,
                *warn_items,
                err_batches,
                run_usage,
                None,
            );
            Ok(())
        })();
        if let Err(e) = res {
            db.rollback_transaction();
            return Err(e);
        }
        db.commit_transaction()?;
        Ok(())
    };

    let mut prog = ui::ProgressHandle::new(batches.len() as u64, &format!("Run #{run_id}: перевод..."));
    let total_batches = batches.len();

    if workers == 1 {
        let mut client = LLMClient::new(
            provider_cfg.clone(),
            cfg.translation.timeout_seconds,
            cfg.translation.max_retries,
        )?;
        for (idx0, batch) in batches.iter().enumerate() {
            if interrupted.load(Ordering::Relaxed) {
                final_status = "interrupted";
                exit_code = 130;
                break;
            }
            let b_idx = idx0 + 1;
            let elapsed = t0.elapsed().as_secs_f64().max(1.0);
            let speed = done_items as f64 / elapsed * 60.0;
            prog.update(&format!(
                "Run #{run_id} [{b_idx}/{total_batches}] {} ({speed:.0} стр/мин{})",
                batch[0].rel_path,
                usage_tag(&run_usage, done_items, entries.len())
            ));

            match translate_batch(
                &mut client,
                batch,
                cfg,
                &glossary,
                opts.two_pass,
                None,
                opts.per_item_hints.as_ref(),
            ) {
                Ok(results) => {
                    let batch_usage = client.drain_usage();
                    commit_batch(
                        db,
                        batch,
                        &results,
                        &batch_usage,
                        &mut done_items,
                        &mut flagged_review,
                        &mut warn_items,
                        err_batches,
                        &mut run_usage,
                    )?;
                    append_log(
                        &log_path,
                        &format!(
                            "[OK] Batch {b_idx}/{total_batches} ({}, {} items){}",
                            batch[0].rel_path,
                            batch.len(),
                            batch_usage_log(&batch_usage)
                        ),
                    );
                    let elapsed = t0.elapsed().as_secs_f64().max(1.0);
                    let speed = done_items as f64 / elapsed * 60.0;
                    prog.update(&format!(
                        "Run #{run_id} [{b_idx}/{total_batches}] {} ({speed:.0} стр/мин{})",
                        batch[0].rel_path,
                        usage_tag(&run_usage, done_items, entries.len())
                    ));
                }
                Err(exc) => {
                    let failed_usage = client.drain_usage();
                    run_usage.add(&failed_usage);
                    err_batches += 1;
                    append_log(
                        &log_path,
                        &format!(
                            "[ERROR] Batch {b_idx}/{total_batches} ({}): {exc}{}",
                            batch[0].rel_path,
                            batch_usage_log(&failed_usage)
                        ),
                    );
                    prog.println(&format!("Ошибка на батче {b_idx}: {exc}"));
                    persist_progress(
                        db,
                        done_items,
                        flagged_review,
                        warn_items,
                        err_batches,
                        &run_usage,
                        None,
                    );
                    if !opts.continue_on_error {
                        final_status = "failed";
                        exit_code = 1;
                        break;
                    }
                }
            }
            prog.advance(1);
        }
    } else {
        struct WorkerMsg {
            b_idx: usize,
            batch: Vec<TranslationEntry>,
            outcome: std::result::Result<Vec<AiItemResult>, String>,
            usage: UsageStats,
        }

        let queue: Arc<Mutex<VecDeque<(usize, Vec<TranslationEntry>)>>> = Arc::new(Mutex::new(
            batches
                .into_iter()
                .enumerate()
                .map(|(i, b)| (i + 1, b))
                .collect(),
        ));
        let abort_flag = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<WorkerMsg>();

        let cfg_arc = Arc::new(cfg.clone());
        let glossary_arc = Arc::new(glossary);
        let hints_arc = Arc::new(opts.per_item_hints);
        let provider_arc = Arc::new(provider_cfg.clone());

        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let q = Arc::clone(&queue);
            let tx_c = tx.clone();
            let int_c = Arc::clone(interrupted);
            let abort_c = Arc::clone(&abort_flag);
            let cfg_c = Arc::clone(&cfg_arc);
            let gloss_c = Arc::clone(&glossary_arc);
            let hints_c = Arc::clone(&hints_arc);
            let prov_c = Arc::clone(&provider_arc);
            let two_pass = opts.two_pass;

            handles.push(thread::spawn(move || {
                let mut client = match LLMClient::new(
                    (*prov_c).clone(),
                    cfg_c.translation.timeout_seconds,
                    cfg_c.translation.max_retries,
                ) {
                    Ok(c) => c,
                    Err(e) => {
                        if let Ok(mut guard) = q.lock() {
                            if let Some((b_idx, batch)) = guard.pop_front() {
                                let _ = tx_c.send(WorkerMsg {
                                    b_idx,
                                    batch,
                                    outcome: Err(e.to_string()),
                                    usage: UsageStats::default(),
                                });
                            }
                        }
                        return;
                    }
                };

                loop {
                    if int_c.load(Ordering::Relaxed) || abort_c.load(Ordering::Relaxed) {
                        break;
                    }
                    let next_item = {
                        let Ok(mut guard) = q.lock() else { break };
                        guard.pop_front()
                    };
                    let Some((b_idx, batch)) = next_item else {
                        break;
                    };
                    let outcome = translate_batch(
                        &mut client,
                        &batch,
                        &cfg_c,
                        &gloss_c,
                        two_pass,
                        None,
                        hints_c.as_ref().as_ref(),
                    )
                    .map_err(|e| e.to_string());
                    let usage = client.drain_usage();
                    if tx_c
                        .send(WorkerMsg {
                            b_idx,
                            batch,
                            outcome,
                            usage,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
        drop(tx);

        let mut completed_batches = 0usize;
        loop {
            if interrupted.load(Ordering::Relaxed) {
                final_status = "interrupted";
                exit_code = 130;
                abort_flag.store(true, Ordering::Relaxed);
                // Drain any already-finished messages without blocking long
                while let Ok(msg) = rx.try_recv() {
                    if let Ok(results) = msg.outcome {
                        let _ = commit_batch(
                            db,
                            &msg.batch,
                            &results,
                            &msg.usage,
                            &mut done_items,
                            &mut flagged_review,
                            &mut warn_items,
                            err_batches,
                            &mut run_usage,
                        );
                    }
                }
                break;
            }
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(msg) => {
                    completed_batches += 1;
                    match msg.outcome {
                        Ok(results) => {
                            commit_batch(
                                db,
                                &msg.batch,
                                &results,
                                &msg.usage,
                                &mut done_items,
                                &mut flagged_review,
                                &mut warn_items,
                                err_batches,
                                &mut run_usage,
                            )?;
                            append_log(
                                &log_path,
                                &format!(
                                    "[OK] Batch {}/{total_batches} ({}, {} items){}",
                                    msg.b_idx,
                                    msg.batch[0].rel_path,
                                    msg.batch.len(),
                                    batch_usage_log(&msg.usage)
                                ),
                            );
                        }
                        Err(exc) => {
                            run_usage.add(&msg.usage);
                            err_batches += 1;
                            append_log(
                                &log_path,
                                &format!(
                                    "[ERROR] Batch {}/{total_batches} ({}): {exc}{}",
                                    msg.b_idx,
                                    msg.batch[0].rel_path,
                                    batch_usage_log(&msg.usage)
                                ),
                            );
                            prog.println(&format!("Ошибка на батче {}: {exc}", msg.b_idx));
                            persist_progress(
                                db,
                                done_items,
                                flagged_review,
                                warn_items,
                                err_batches,
                                &run_usage,
                                None,
                            );
                            if !opts.continue_on_error {
                                final_status = "failed";
                                exit_code = 1;
                                abort_flag.store(true, Ordering::Relaxed);
                                break;
                            }
                        }
                    }
                    let elapsed = t0.elapsed().as_secs_f64().max(1.0);
                    let speed = done_items as f64 / elapsed * 60.0;
                    prog.update(&format!(
                        "Run #{run_id} [{completed_batches}/{total_batches}] {} ({speed:.0} стр/мин{})",
                        msg.batch[0].rel_path,
                        usage_tag(&run_usage, done_items, entries.len())
                    ));
                    prog.advance(1);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        if final_status == "completed" {
            for h in handles {
                let _ = h.join();
            }
        }
    }

    prog.finish();
    persist_progress(
        db,
        done_items,
        flagged_review,
        warn_items,
        err_batches,
        &run_usage,
        Some(final_status),
    );

    if final_status == "interrupted" {
        append_log(&log_path, "[INTERRUPTED] Stopped by user; progress saved in SQLite.");
        ui::warn(&format!(
            "\nПрогон Run #{run_id} остановлен пользователем. Весь переведённый прогресс сохранён!"
        ));
        if run_usage.total_tokens() > 0 || run_usage.cost_usd > 0.0 {
            let usage_line = format_usage_summary(
                run_usage.prompt_tokens,
                run_usage.completion_tokens,
                run_usage.cached_tokens,
                run_usage.reasoning_tokens,
                run_usage.cost_usd,
            );
            append_log(&log_path, &format!("[USAGE] {usage_line}"));
            ui::info(&format!("Расход за прогон: {usage_line}"));
        }
        return Ok((130, Some(run_id)));
    }

    if exit_code != 0 {
        return Ok((exit_code, Some(run_id)));
    }

    ui::success(&format!(
        "Run #{run_id} завершён! Переведено: {done_items} | needs_review: {flagged_review} | предупреждений Fluent: {warn_items} | ошибок батчей: {err_batches}."
    ));
    if run_usage.total_tokens() > 0 || run_usage.cost_usd > 0.0 {
        let usage_line = format_usage_summary(
            run_usage.prompt_tokens,
            run_usage.completion_tokens,
            run_usage.cached_tokens,
            run_usage.reasoning_tokens,
            run_usage.cost_usd,
        );
        append_log(&log_path, &format!("[USAGE] {usage_line}"));
        ui::info(&format!("Расход за прогон: {usage_line}"));
    }
    ui::dim(&format!("Отчёт по прогону:   pulsar-translate report --run {run_id}"));
    if done_items <= 200 {
        ui::dim(&format!("Открыть всё в TUI:  pulsar-translate tui --run {run_id}"));
    } else {
        ui::dim(&format!(
            "Выборка 100 в TUI:  pulsar-translate tui --run {run_id} --sample 100"
        ));
    }
    ui::dim(&format!("Принять чистые:     pulsar-translate approve --run {run_id}"));
    Ok((0, Some(run_id)))
}

// ---------------------------------------------------------------------------
// Subcommand handlers
// ---------------------------------------------------------------------------

fn cmd_init(cli: &Cli, args: &InitArgs) -> Result<i32> {
    let tool_dir = detect_tool_dir();
    let target_cfg = tool_dir.join("config.json");
    let example_cfg = tool_dir.join("config.example.json");
    if target_cfg.is_file() && !args.force {
        ui::info(&format!(
            "Файл конфигурации уже существует: {}",
            target_cfg.display()
        ));
    } else if example_cfg.is_file() {
        fs::copy(&example_cfg, &target_cfg)?;
        ui::success(&format!(
            "Создан файл конфигурации: {}",
            target_cfg.display()
        ));
        ui::dim("Укажите OPENROUTER_API_KEY в переменных окружения (или .env / config.json) либо настройте local/ollama.");
    } else {
        ui::error("Не найден config.example.json.");
        return Ok(1);
    }

    let cfg = load_cfg_from_cli(cli)?;
    let _db = TranslationDB::open(&cfg.db_path())?;
    ui::success(&format!(
        "База состояния инициализирована: {}",
        cfg.db_path().display()
    ));
    ui::dim(&format!("Корень репозитория: {}", cfg.repo_root.display()));
    Ok(0)
}

fn cmd_sync(cli: &Cli, args: &SyncArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let db = TranslationDB::open(&cfg.db_path())?;
    ui::info(&format!(
        "Синхронизация .ftl ({} -> {})...",
        cfg.source_lang, cfg.target_lang
    ));
    let rep = sync_ftl_sources(&cfg, &db, args.path.as_deref())?;
    ui::success(&format!(
        "FTL: файлов {} | новых {} | обновлено {} | устарело {} | импортировано готовых {}",
        rep.ftl_files_scanned,
        rep.inserted,
        rep.updated,
        rep.outdated,
        rep.existing_target_imported
    ));

    if args.with_entities {
        ui::info("Извлечение entity-прототипов из Resources/Prototypes/...");
        let erep = sync_entity_sources(&cfg, &db, args.entity_path.as_deref())?;
        ui::success(&format!(
            "Entities: записей {} | новых {} | обновлено {} | устарело {} | импортировано готовых {}",
            erep.entities_scanned,
            erep.inserted,
            erep.updated,
            erep.outdated,
            erep.existing_target_imported
        ));
    }
    if args.with_guidebooks {
        ui::info("Синхронизация руководств из Resources/ServerInfo/...");
        let grep = sync_guidebook_sources(&cfg, &db, args.guidebook_path.as_deref())?;
        ui::success(&format!(
            "Guidebooks: файлов {} | новых {} | обновлено {} | устарело {} | импортировано готовых {}",
            grep.guidebooks_scanned,
            grep.inserted,
            grep.updated,
            grep.outdated,
            grep.existing_target_imported
        ));
    }
    if args.with_maps {
        ui::info("Извлечение имён/описаний MetaData из Resources/Maps/...");
        let mrep = sync_map_sources(&cfg, &db, args.map_path.as_deref())?;
        ui::success(&format!(
            "Maps: карт {} | уникальных строк {} | новых {} | обновлено {} | устарело {} | импортировано готовых {}",
            mrep.maps_scanned,
            mrep.entities_scanned,
            mrep.inserted,
            mrep.updated,
            mrep.outdated,
            mrep.existing_target_imported
        ));
    }
    Ok(0)
}

fn cmd_sync_guidebooks(cli: &Cli, args: &PathOnlyArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let db = TranslationDB::open(&cfg.db_path())?;
    ui::info(&format!(
        "Сканирование руководств в {} (фильтр: {})...",
        cfg.server_info_root().display(),
        args.path.as_deref().unwrap_or("все")
    ));
    let rep = sync_guidebook_sources(&cfg, &db, args.path.as_deref())?;
    ui::success(&format!(
        "Guidebooks: файлов {} | новых сегментов {} | обновлено {} | устарело {} | импортировано готовых {}",
        rep.guidebooks_scanned,
        rep.inserted,
        rep.updated,
        rep.outdated,
        rep.existing_target_imported
    ));
    ui::dim(&format!(
        "Исходные XML/TXT не изменяются; переводы выгружаются в Resources/Locale/{}/{}/.",
        cfg.target_lang, cfg.server_info_locale_prefix
    ));
    Ok(0)
}

fn cmd_sync_maps(cli: &Cli, args: &PathOnlyArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let db = TranslationDB::open(&cfg.db_path())?;
    ui::info(&format!(
        "Сканирование MetaData в картах {} (фильтр: {})...",
        cfg.maps_root().display(),
        args.path.as_deref().unwrap_or("все")
    ));
    let rep = sync_map_sources(&cfg, &db, args.path.as_deref())?;
    ui::success(&format!(
        "Maps: карт {} | уникальных строк {} | новых {} | обновлено {} | устарело {} | импортировано готовых {}",
        rep.maps_scanned,
        rep.entities_scanned,
        rep.inserted,
        rep.updated,
        rep.outdated,
        rep.existing_target_imported
    ));
    ui::dim(&format!(
        "Исходные .yml карты не изменяются; словарь сохраняется в Resources/Locale/{}/_pulsar/map-names.ftl и map-descs.ftl.",
        cfg.target_lang
    ));
    Ok(0)
}

fn cmd_extract_entities(cli: &Cli, args: &PathOnlyArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let db = TranslationDB::open(&cfg.db_path())?;
    ui::info(&format!(
        "Сканирование type: entity в {} (фильтр: {})...",
        cfg.prototypes_root().display(),
        args.path.as_deref().unwrap_or("все")
    ));
    let rep = sync_entity_sources(&cfg, &db, args.path.as_deref())?;
    ui::success(&format!(
        "Извлечено полей сущностей: {} | новых {} | обновлено {} | устарело {} | импортировано готовых {}",
        rep.entities_scanned,
        rep.inserted,
        rep.updated,
        rep.outdated,
        rep.existing_target_imported
    ));
    ui::dim("Исходные .yml файлы не изменялись (SS14 подхватывает локализацию через ent-<ID> в .ftl).");
    Ok(0)
}

fn collect_existing_loc_keys(locale_dir: &Path) -> HashSet<String> {
    let mut keys = HashSet::new();
    if !locale_dir.is_dir() {
        return keys;
    }
    for entry in WalkDir::new(locale_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("ftl"))
                .unwrap_or(false)
        {
            if let Ok(doc) = parse_ftl_file(entry.path()) {
                for node in doc.entries() {
                    keys.insert(node.key.clone());
                }
            }
        }
    }
    keys
}

fn cmd_extract_yaml(cli: &Cli, args: &ExtractYamlArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let existing_keys = collect_existing_loc_keys(&cfg.source_locale_dir());
    let fields: HashSet<String> = if let Some(ref raw) = args.fields {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        DEFAULT_HARDCODED_FIELDS
            .iter()
            .map(|s| s.to_string())
            .collect()
    };

    ui::info(&format!(
        "Поиск захардкоженных строк в не-entity YAML (путь: {}, компоненты entity: {})...",
        args.path.as_deref().unwrap_or("все"),
        if args.include_components { "да" } else { "нет" }
    ));

    let matches = scan_hardcoded_yaml_strings(
        &cfg.prototypes_root(),
        &existing_keys,
        args.path.as_deref(),
        Some(&fields),
        args.include_components,
        args.allow_single_word,
    );

    if matches.is_empty() {
        ui::info("Захардкоженных строк, подходящих под критерии, не найдено.");
        return Ok(0);
    }

    let rows: Vec<Vec<String>> = matches
        .iter()
        .take(args.limit)
        .map(|m| {
            let comp = if m.component_type.is_empty() {
                "-"
            } else {
                &m.component_type
            };
            vec![
                m.rel_yml_path.clone(),
                (m.line_index + 1).to_string(),
                format!("{}/{comp}", m.proto_type),
                m.field_name.clone(),
                m.proposed_key.clone(),
                truncate_str(&m.raw_value, 60),
            ]
        })
        .collect();

    ui::print_table(
        &format!(
            "Найдено кандидатов: {} (показано {})",
            matches.len(),
            rows.len()
        ),
        &[
            "YAML",
            "Строка",
            "Тип/Комп.",
            "Поле",
            "Предложенный LocId",
            "Текст",
        ],
        &rows,
    );

    let patches = build_yaml_patches(&matches)?;
    if args.diff {
        for (_, (_, _, diff_text)) in &patches {
            if !diff_text.is_empty() {
                ui::print_diff(diff_text);
            }
        }
    }

    if !args.apply {
        ui::warn(
            "Режим предпросмотра (--dry-run по умолчанию). Файлы НЕ изменены.\n\
             Проверьте, что целевые поля действительно передаются в Loc.GetString в C#, \
             и повторите с флагом --apply для записи .ftl и патча .yml.",
        );
        return Ok(0);
    }

    let mut ftl_groups: IndexMap<&str, Vec<_>> = IndexMap::new();
    for m in &matches {
        ftl_groups.entry(m.rel_ftl_path.as_str()).or_default().push(m);
    }

    let src_locale = cfg.source_locale_dir();
    for (rel_ftl, items) in &ftl_groups {
        let src_ftl_path = src_locale.join(rel_ftl);
        if let Some(parent) = src_ftl_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let existing_text = if src_ftl_path.is_file() {
            let raw = fs::read_to_string(&src_ftl_path)?;
            raw.strip_prefix('\u{feff}')
                .unwrap_or(&raw)
                .replace("\r\n", "\n")
        } else {
            String::new()
        };
        let additions: Vec<String> = items
            .iter()
            .map(|m| format_ftl_entry(&m.proposed_key, Some(&m.raw_value), None))
            .collect();
        let sep = if existing_text.is_empty() || existing_text.ends_with("\n\n") {
            ""
        } else if existing_text.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let new_ftl = format!("{existing_text}{sep}{}\n", additions.join("\n"));
        fs::write(&src_ftl_path, new_ftl.as_bytes())?;
    }

    for (yml_path, (_, patched_text, _)) in &patches {
        fs::write(yml_path, patched_text.as_bytes())?;
    }

    let db = TranslationDB::open(&cfg.db_path())?;
    db.begin_transaction()?;
    for m in &matches {
        let ctx = json!({
            "yaml_file": m.rel_yml_path,
            "prototype_type": m.proto_type,
            "prototype_id": m.proto_id,
            "component": m.component_type,
            "field": m.field_name,
        });
        db.upsert_source(
            &m.rel_ftl_path,
            &m.proposed_key,
            "",
            "yaml_extracted",
            false,
            &m.raw_value,
            &ctx,
            false,
        )?;
    }
    db.commit_transaction()?;

    ui::success(&format!(
        "Извлечено строк: {} | обновлено YAML: {} | обновлено .ftl ({}): {} | добавлено в очередь перевода.",
        matches.len(),
        patches.len(),
        cfg.source_lang,
        ftl_groups.len()
    ));
    Ok(0)
}

fn cmd_translate(cli: &Cli, args: &TranslateArgs, interrupted: &Arc<AtomicBool>) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let two_pass = args.two_pass || cfg.translation.two_pass;
    let db = TranslationDB::open(&cfg.db_path())?;
    let (rc, _) = run_translation_job(
        &cfg,
        &db,
        TranslationJobOpts {
            path_filter: args.path.clone(),
            entry_kind: args.kind.map(|k| k.as_str().to_string()),
            limit: args.limit,
            sample: args.sample,
            sample_files: args.sample_files,
            seed: args.seed,
            batch_size: args.batch_size,
            two_pass,
            search: args.search.clone(),
            ids_filter: None,
            per_item_hints: None,
            run_label: None,
            include_outdated: args.include_outdated,
            include_needs_review: args.include_needs_review,
            retranslate: args.retranslate,
            continue_on_error: args.continue_on_error,
            workers: args.workers,
            dry_run: args.dry_run,
        },
        interrupted,
    )?;
    Ok(rc)
}

fn cmd_auto(cli: &Cli, args: &AutoArgs, interrupted: &Arc<AtomicBool>) -> Result<i32> {
    let tool_dir = detect_tool_dir();
    let target_cfg = tool_dir.join("config.json");
    let example_cfg = tool_dir.join("config.example.json");
    if !target_cfg.is_file() && example_cfg.is_file() {
        fs::copy(&example_cfg, &target_cfg)?;
        ui::info(&format!(
            "Создан config.json из шаблона: {}",
            target_cfg.display()
        ));
    }

    let cfg = load_cfg_from_cli(cli)?;
    let two_pass = args.two_pass || cfg.translation.two_pass;
    let db = TranslationDB::open(&cfg.db_path())?;

    ui::info(&format!(
        "[1/4] Синхронизация .ftl ({} -> {})...",
        cfg.source_lang, cfg.target_lang
    ));
    let rep = sync_ftl_sources(&cfg, &db, args.path.as_deref())?;
    ui::success(&format!(
        "FTL: новых {}, устарело {}, импортировано {}",
        rep.inserted, rep.outdated, rep.existing_target_imported
    ));

    if args.with_entities {
        ui::info("[1b/4] Извлечение entity-прототипов из YAML...");
        let erep = sync_entity_sources(&cfg, &db, args.entity_path.as_deref())?;
        ui::success(&format!(
            "Entities: новых {}, устарело {}",
            erep.inserted, erep.outdated
        ));
    }
    if args.with_guidebooks {
        ui::info("[1c/4] Синхронизация руководств из Resources/ServerInfo/...");
        let grep = sync_guidebook_sources(&cfg, &db, args.guidebook_path.as_deref())?;
        ui::success(&format!(
            "Guidebooks: файлов {}, новых {}, устарело {}",
            grep.guidebooks_scanned, grep.inserted, grep.outdated
        ));
    }
    if args.with_maps {
        ui::info("[1d/4] Извлечение имён/описаний карт из Resources/Maps/...");
        let mrep = sync_map_sources(&cfg, &db, args.map_path.as_deref())?;
        ui::success(&format!(
            "Maps: карт {}, новых {}, устарело {}",
            mrep.maps_scanned, mrep.inserted, mrep.outdated
        ));
    }

    ui::info("[2/4] Запуск перевода ИИ...");
    let (rc, run_id) = run_translation_job(
        &cfg,
        &db,
        TranslationJobOpts {
            path_filter: args.path.clone(),
            entry_kind: args.kind.map(|k| k.as_str().to_string()),
            limit: args.limit,
            sample: args.sample,
            sample_files: args.sample_files,
            seed: args.seed,
            batch_size: args.batch_size,
            two_pass,
            search: None,
            ids_filter: None,
            per_item_hints: None,
            run_label: None,
            include_outdated: true,
            include_needs_review: args.include_needs_review,
            retranslate: false,
            continue_on_error: true,
            workers: args.workers,
            dry_run: args.dry_run,
        },
        interrupted,
    )?;

    if args.dry_run {
        return Ok(rc);
    }

    ui::info("[3/4] Генерация отчёта...");
    let run_obj = match run_id {
        Some(rid) => db.get_run(rid)?,
        None => None,
    };
    let md = build_markdown_report(&cfg, &db, run_obj.as_ref(), args.path.as_deref(), 100)?;
    let report_name = match run_id {
        Some(rid) => format!("run_{rid}_report.md"),
        None => "latest_report.md".to_string(),
    };
    let report_path = save_report(&md, &cfg.state_root().join("runs").join(report_name))?;
    ui::success(&format!("Отчёт сохранён: {}", report_path.display()));

    if args.apply_drafts {
        ui::info("[4/4] Запись переводов (включая черновики ИИ) в Resources/Locale/...");
        let ares = apply_translations_to_disk(
            &cfg,
            &db,
            args.path.as_deref(),
            true,
            false,
            false,
            !args.include_ref_files,
        )?;
        ui::success(&format!(
            "Записано в {}: создано {}, обновлено {}.",
            cfg.target_locale_dir().display(),
            ares.files_created,
            ares.files_changed
        ));
    } else {
        ui::dim("[4/4] Файлы в Resources/Locale/ не записывались (укажите --apply-drafts или запустите `apply`).");
    }

    Ok(rc)
}

fn cmd_tui(cli: &Cli, args: &TuiArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let mut glossary = load_glossary(&cfg.glossary_path(), &cfg.target_lang)?;
    let statuses = parse_status_filter(&args.status);

    let db = TranslationDB::open(&cfg.db_path())?;
    let run_id = resolve_run_id(&db, args.run.as_deref())?;
    let sample_ids = if let Some(sn) = args.sample {
        let qf = QueryFilter {
            statuses,
            path_prefix: args.path.clone(),
            entry_kind: args.kind.map(|k| k.as_str().to_string()),
            warnings_only: args.warnings_only,
            has_notes_only: args.notes_only,
            exclude_references: true,
            search: args.search.clone(),
            run_id,
            ..Default::default()
        };
        Some(db.sample_entry_ids(sn, &qf, false, args.seed)?)
    } else {
        None
    };

    launch_tui(
        &cfg,
        &db,
        &mut glossary,
        TuiOptions {
            initial_status: args.status.clone(),
            path_prefix: args.path.clone(),
            entry_kind: args.kind.map(|k| k.as_str().to_string()),
            warnings_only: args.warnings_only,
            notes_only: args.notes_only,
            run_id,
            search: args.search.clone().unwrap_or_default(),
            limit: args.limit,
            sample_ids,
            provider_override: cli.provider.clone(),
        },
    )
}

fn cmd_review(cli: &Cli, args: &ReviewArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let mut glossary = load_glossary(&cfg.glossary_path(), &cfg.target_lang)?;
    let statuses = parse_status_filter(&args.status);

    let db = TranslationDB::open(&cfg.db_path())?;
    let run_id = resolve_run_id(&db, args.run.as_deref())?;
    let base_qf = QueryFilter {
        statuses: statuses.clone(),
        path_prefix: args.path.clone(),
        entry_kind: args.kind.map(|k| k.as_str().to_string()),
        warnings_only: args.warnings_only,
        has_notes_only: args.notes_only,
        exclude_references: true,
        search: args.search.clone(),
        run_id,
        ..Default::default()
    };

    let sample_ids = if let Some(sn) = args.sample {
        let ids = db.sample_entry_ids(sn, &base_qf, false, args.seed)?;
        ui::info(&format!(
            "Сформирована равномерная выборка по файлам: {} строк.",
            ids.len()
        ));
        Some(ids)
    } else {
        None
    };

    let entries = db.query_entries(&QueryFilter {
        ids: sample_ids,
        limit: args.limit,
        ..base_qf
    })?;

    run_interactive_review(
        &cfg,
        &db,
        &mut glossary,
        entries,
        args.editor.as_deref(),
        cli.provider.as_deref(),
    )?;
    Ok(0)
}

fn cmd_approve(cli: &Cli, args: &ApproveArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let mut statuses = vec!["ai_draft".to_string()];
    if args.include_needs_review {
        statuses.push("needs_review".to_string());
    }
    if args.include_outdated {
        statuses.push("outdated".to_string());
    }

    let db = TranslationDB::open(&cfg.db_path())?;
    let run_id = resolve_run_id(&db, args.run.as_deref())?;
    let cnt = db.bulk_approve(
        args.path.as_deref(),
        None,
        run_id,
        Some(&statuses),
        args.allow_warnings,
        args.dry_run,
    )?;

    let prefix = if args.dry_run { "[DRY-RUN] " } else { "" };
    if cnt == 0 {
        ui::info(&format!(
            "{prefix}Подходящих записей для массового принятия не найдено."
        ));
    } else {
        ui::success(&format!(
            "{prefix}Переведено в статус approved: {cnt} записей (статусы: {}, предупреждения: {}).",
            statuses.join(", "),
            if args.allow_warnings {
                "разрешены"
            } else {
                "исключены"
            }
        ));
        if !args.dry_run {
            ui::dim("Теперь можно записать их в игру: pulsar-translate apply");
        }
    }
    Ok(0)
}

fn cmd_files(cli: &Cli, args: &FilesArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    if !cfg.db_path().is_file() {
        ui::warn(&format!(
            "База состояния ещё не создана ({}). Запустите `pulsar-translate sync`.",
            cfg.db_path().display()
        ));
        return Ok(0);
    }

    let db = TranslationDB::open(&cfg.db_path())?;
    let run_id = resolve_run_id(&db, args.run.as_deref())?;
    let mode = args.filter.as_str();
    let files = db.get_file_progress(args.path.as_deref(), run_id, mode)?;

    if files.is_empty() {
        ui::info("Нет файлов, подходящих под выбранный фильтр.");
        return Ok(0);
    }

    let rows: Vec<Vec<String>> = files
        .iter()
        .take(args.limit)
        .map(|f| {
            vec![
                f.rel_path.clone(),
                f.total.to_string(),
                format!("{:.0}%", f.pct_translated),
                f.approved.to_string(),
                f.ai_draft.to_string(),
                f.needs_review.to_string(),
                f.untranslated.to_string(),
                f.warnings.to_string(),
            ]
        })
        .collect();

    ui::print_table(
        &format!("Файлы ({mode}): показано {} из {}", rows.len(), files.len()),
        &[
            "Файл",
            "Всего",
            "Перев.%",
            "Approved",
            "AI Draft",
            "Review",
            "Не перев.",
            "Warn",
        ],
        &rows,
    );
    Ok(0)
}

fn cmd_runs(cli: &Cli, args: &RunsArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    if !cfg.db_path().is_file() {
        ui::warn(&format!(
            "База состояния ещё не создана ({}).",
            cfg.db_path().display()
        ));
        return Ok(0);
    }

    let db = TranslationDB::open(&cfg.db_path())?;
    let runs = db.list_runs(args.limit)?;
    let tot = db.get_total_usage()?;

    if runs.is_empty() {
        ui::info("Ещё не было ни одного прогона ИИ.");
        return Ok(0);
    }

    let rows: Vec<Vec<String>> = runs
        .iter()
        .map(|r| {
            let tok_cell = if r.total_tokens() > 0 {
                format_tokens(r.total_tokens())
            } else {
                "-".to_string()
            };
            let cost_cell = if r.cost_usd > 0.0 {
                fmt_usd(r.cost_usd)
            } else if r.total_tokens() > 0 && matches!(r.provider.as_str(), "local" | "ollama") {
                "$0.00".to_string()
            } else {
                "-".to_string()
            };
            vec![
                format!("#{}", r.id),
                r.started_at.clone(),
                format!("{}/{}", r.provider, r.model),
                if r.path_filter.is_empty() {
                    "(весь)".to_string()
                } else {
                    r.path_filter.clone()
                },
                format!("{}/{}", r.translated_count, r.total_planned),
                r.needs_review_count.to_string(),
                r.warning_count.to_string(),
                r.error_count.to_string(),
                tok_cell,
                cost_cell,
                r.status.clone(),
            ]
        })
        .collect();

    ui::print_table(
        &format!("История прогонов ИИ ({})", cfg.target_lang),
        &[
            "Run",
            "Начало (UTC)",
            "Модель",
            "Область",
            "Переведено",
            "Review",
            "Warn",
            "Err",
            "Токены",
            "Стоимость",
            "Статус",
        ],
        &rows,
    );

    if tot.total_tokens > 0 || tot.cost_usd > 0.0 {
        ui::info(&format!(
            "Суммарный расход по всем прогонам: {}",
            format_usage_summary(
                tot.prompt_tokens,
                tot.completion_tokens,
                tot.cached_tokens,
                tot.reasoning_tokens,
                tot.cost_usd
            )
        ));
    }
    Ok(0)
}

fn cmd_report(cli: &Cli, args: &ReportArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    if !cfg.db_path().is_file() {
        ui::warn(&format!(
            "База состояния ещё не создана ({}).",
            cfg.db_path().display()
        ));
        return Ok(0);
    }

    let db = TranslationDB::open(&cfg.db_path())?;
    let run_obj = if let Some(ref raw_run) = args.run {
        let rid = resolve_run_id(&db, Some(raw_run))?;
        let obj = match rid {
            Some(id) => db.get_run(id)?,
            None => None,
        };
        if obj.is_none() {
            ui::error(&format!("Прогон #{raw_run} не найден."));
            return Ok(1);
        }
        obj
    } else {
        None
    };

    let md = build_markdown_report(
        &cfg,
        &db,
        run_obj.as_ref(),
        args.path.as_deref(),
        args.limit,
    )?;

    if let Some(ref out_path) = args.output {
        let saved = save_report(&md, out_path)?;
        ui::success(&format!("Отчёт сохранён в {}", saved.display()));
    } else {
        println!("{md}");
    }
    Ok(0)
}

fn cmd_export_review(cli: &Cli, args: &ExportReviewArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let statuses = parse_status_filter(&args.status);

    let db = TranslationDB::open(&cfg.db_path())?;
    let run_id = resolve_run_id(&db, args.run.as_deref())?;
    let base_qf = QueryFilter {
        statuses,
        path_prefix: args.path.clone(),
        entry_kind: args.kind.map(|k| k.as_str().to_string()),
        warnings_only: args.warnings_only,
        has_notes_only: args.notes_only,
        exclude_references: true,
        search: args.search.clone(),
        run_id,
        ..Default::default()
    };

    let sample_ids = if let Some(sn) = args.sample {
        let ids = db.sample_entry_ids(sn, &base_qf, false, args.seed)?;
        ui::info(&format!(
            "Сформирована равномерная выборка по файлам: {} строк.",
            ids.len()
        ));
        Some(ids)
    } else {
        None
    };

    let entries = db.query_entries(&QueryFilter {
        ids: sample_ids,
        limit: args.limit,
        ..base_qf
    })?;

    let count = export_review_file(&entries, &args.output)?;
    ui::success(&format!(
        "Экспортировано записей: {count} -> {}",
        args.output.display()
    ));
    ui::dim("Отредактируйте колонку human_translation (и при желании status), затем импортируйте через `import-review`.");
    Ok(0)
}

fn cmd_import_review(cli: &Cli, args: &ImportReviewArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let db = TranslationDB::open(&cfg.db_path())?;
    let stats = import_review_file(&cfg, &db, &args.input, !args.no_auto_approve)?;
    ui::success(&format!(
        "Импорт завершён: обновлено {} | принято (approved) {} | с предупреждениями Fluent {} | без изменений {}",
        stats.updated, stats.approved, stats.warnings, stats.skipped_unchanged
    ));
    Ok(0)
}

fn cmd_apply(cli: &Cli, args: &ApplyArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let db = TranslationDB::open(&cfg.db_path())?;
    let res = apply_translations_to_disk(
        &cfg,
        &db,
        args.path.as_deref(),
        args.include_ai_drafts,
        args.dry_run,
        args.diff,
        !args.include_ref_files,
    )?;

    if args.diff {
        for d in &res.diffs {
            ui::print_diff(d);
        }
    }
    let prefix = if args.dry_run { "[DRY-RUN] " } else { "" };
    ui::success(&format!(
        "{prefix}Целевой каталог: {} | создано: {} | обновлено: {} | без изменений: {}",
        cfg.target_locale_dir().display(),
        res.files_created,
        res.files_changed,
        res.files_unchanged
    ));
    Ok(0)
}

fn cmd_polish(cli: &Cli, args: &PolishArgs, interrupted: &Arc<AtomicBool>) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let selected_cats: Option<HashSet<String>> = if !args.category.eq_ignore_ascii_case("all") {
        let raw_cats: Vec<String> = args
            .category
            .split(',')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        let invalid: Vec<&String> = raw_cats
            .iter()
            .filter(|c| !GRAMMAR_CATEGORIES.contains(&c.as_str()))
            .collect();
        if !invalid.is_empty() {
            let inv_str = invalid
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            ui::error(&format!(
                "Неизвестные категории: {inv_str}. Доступные: {}",
                GRAMMAR_CATEGORIES.join(", ")
            ));
            return Ok(1);
        }
        Some(raw_cats.into_iter().collect())
    } else {
        None
    };

    let db = TranslationDB::open(&cfg.db_path())?;
    let entries = db.query_entries(&QueryFilter {
        statuses: Some(vec![
            "ai_draft".into(),
            "needs_review".into(),
            "outdated".into(),
            "approved".into(),
        ]),
        path_prefix: args.path.clone(),
        exclude_references: true,
        ..Default::default()
    })?;

    let issues = audit_russian_entries(&entries, selected_cats.as_ref());
    if issues.is_empty() {
        ui::success("Грамматических и терминологических проблем по выбранным правилам не найдено!");
        return Ok(0);
    }

    let mut by_cat: HashMap<&str, Vec<_>> = HashMap::new();
    let mut hints_by_id: IndexMap<i64, Vec<&str>> = IndexMap::new();
    for iss in &issues {
        by_cat.entry(iss.category.as_str()).or_default().push(iss);
        let vec_h = hints_by_id.entry(iss.entry_id).or_default();
        if !vec_h.contains(&iss.fix_hint.as_str()) {
            vec_h.push(iss.fix_hint.as_str());
        }
    }

    let total_flagged_entries = hints_by_id.len();
    let mut target_ids: Vec<i64> = hints_by_id.keys().copied().collect();
    if let Some(lim) = args.limit {
        if target_ids.len() > lim {
            target_ids.truncate(lim);
        }
    }
    let combined_hints: HashMap<i64, String> = target_ids
        .iter()
        .map(|&eid| (eid, hints_by_id[&eid].join(" | ")))
        .collect();

    let mut cat_vec: Vec<(&str, Vec<_>)> = by_cat.into_iter().collect();
    cat_vec.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));

    let summary_rows: Vec<Vec<String>> = cat_vec
        .iter()
        .map(|(cat, items)| {
            vec![
                (*cat).to_string(),
                category_label(cat).to_string(),
                items.len().to_string(),
                format!("{}::{}", items[0].rel_path, items[0].full_key),
            ]
        })
        .collect();

    ui::print_table(
        &format!(
            "Аудит русской грамматики и терминологии (всего записей: {total_flagged_entries}, проблем: {})",
            issues.len()
        ),
        &["Категория", "Описание", "Строк", "Пример ключа"],
        &summary_rows,
    );

    if !args.fix {
        let sample_rows: Vec<Vec<String>> = issues
            .iter()
            .take(args.show)
            .map(|iss| {
                vec![
                    iss.category.clone(),
                    format!("{}::{}", iss.rel_path, iss.full_key),
                    iss.message.clone(),
                    truncate_str(&iss.current_text.replace('\n', " "), 65),
                ]
            })
            .collect();
        ui::print_table(
            &format!(
                "Примеры найденных проблем (показано {} из {})",
                sample_rows.len(),
                issues.len()
            ),
            &["Категория", "Ключ", "Проблема", "Текущий перевод"],
            &sample_rows,
        );
        ui::info("Это режим аудита (ничего не изменено). Чтобы точечно исправить всё с ИИ:");
        let cat_arg = if args.category.eq_ignore_ascii_case("all") {
            String::new()
        } else {
            format!(" --category {}", args.category)
        };
        let path_arg = args
            .path
            .as_deref()
            .map(|p| format!(" --path {p}"))
            .unwrap_or_default();
        ui::dim(&format!(
            "  pulsar-translate polish --fix{cat_arg}{path_arg} -w 4"
        ));
        return Ok(0);
    }

    let two_pass = !args.no_two_pass;
    let label = format!(
        "polish:{}{}",
        args.category,
        args.path
            .as_deref()
            .map(|p| format!(" ({p})"))
            .unwrap_or_default()
    );
    let (rc, _) = run_translation_job(
        &cfg,
        &db,
        TranslationJobOpts {
            path_filter: args.path.clone(),
            entry_kind: None,
            limit: None,
            sample: None,
            sample_files: None,
            seed: None,
            batch_size: args.batch_size,
            two_pass,
            search: None,
            ids_filter: Some(target_ids),
            per_item_hints: Some(combined_hints),
            run_label: Some(label),
            include_outdated: false,
            include_needs_review: false,
            retranslate: true,
            continue_on_error: args.continue_on_error,
            workers: args.workers,
            dry_run: args.dry_run,
        },
        interrupted,
    )?;
    Ok(rc)
}

fn cmd_validate(cli: &Cli, args: &ValidateArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    let parser_mode = if has_strict_fluent_parser() {
        "Mozilla fluent-syntax AST + SS14 checks"
    } else {
        "built-in validator"
    };
    ui::dim(&format!("Режим валидации: {parser_mode}"));

    let db = TranslationDB::open(&cfg.db_path())?;
    let entries = db.query_entries(&QueryFilter {
        path_prefix: args.path.clone(),
        exclude_references: false,
        ..Default::default()
    })?;

    let mut issues = 0usize;
    let mut rows: Vec<Vec<String>> = Vec::new();

    db.begin_transaction()?;
    let res: Result<()> = (|| {
        for e in &entries {
            let text = e.effective_translation();
            if text.is_empty() {
                continue;
            }
            let warns = if e.entry_kind == "guidebook" {
                validate_guidebook_translation(&e.source_text, text, !e.attr.is_empty())
            } else {
                validate_ftl_translation(&e.source_text, text, &cfg.target_lang)
            };
            db.update_warnings(e.id, &warns)?;
            if !warns.is_empty() {
                issues += 1;
                if rows.len() < args.limit {
                    rows.push(vec![
                        e.id.to_string(),
                        e.rel_path.clone(),
                        e.full_key(),
                        e.status.clone(),
                        warns.join(" | "),
                    ]);
                }
            }
        }
        Ok(())
    })();
    if let Err(e) = res {
        db.rollback_transaction();
        return Err(e);
    }
    db.commit_transaction()?;

    if issues == 0 {
        ui::success("Ошибок и предупреждений Fluent не обнаружено!");
    } else {
        ui::print_table(
            &format!(
                "Найдено проблемных записей: {issues} (показано {})",
                rows.len()
            ),
            &["ID", "Файл", "Ключ", "Статус", "Предупреждения"],
            &rows,
        );
    }
    Ok(0)
}

fn cmd_status(cli: &Cli, args: &StatusArgs) -> Result<i32> {
    let cfg = load_cfg_from_cli(cli)?;
    if !cfg.db_path().is_file() {
        ui::warn(&format!(
            "База состояния ещё не создана ({}). Запустите `pulsar-translate sync`.",
            cfg.db_path().display()
        ));
        return Ok(0);
    }

    let db = TranslationDB::open(&cfg.db_path())?;
    let st = db.get_stats(args.path.as_deref(), None)?;
    let files = db.get_file_progress(args.path.as_deref(), None, "all")?;
    let tot_u = db.get_total_usage()?;

    let bs = &st.by_status;
    let get_s = |k: &str| *bs.get(k).unwrap_or(&0);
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

    let done_files = files.iter().filter(|f| f.untranslated == 0).count();
    let partial_files = files
        .iter()
        .filter(|f| f.translated > 0 && f.translated < f.total)
        .count();
    let untouched_files = files.iter().filter(|f| f.translated == 0).count();

    let mut summary_rows: Vec<Vec<String>> = vec![
        vec![
            "Переводимых строк (без ссылок)".into(),
            translatable.to_string(),
        ],
        vec![
            "Переведено всего (approved + AI)".into(),
            format!("{translated_total} ({pct_tr:.1}%)"),
        ],
        vec![
            "Принято человеком (approved)".into(),
            format!("{approved_real} ({pct_app:.1}%)"),
        ],
        vec![
            "Чистых ссылок наследования ({ ent-... })".into(),
            st.references.to_string(),
        ],
        vec!["Черновики ИИ (ai_draft)".into(), get_s("ai_draft").to_string()],
        vec![
            "Требует проверки (needs_review)".into(),
            get_s("needs_review").to_string(),
        ],
        vec!["Устарело (outdated)".into(), get_s("outdated").to_string()],
        vec![
            "Не переведено (untranslated)".into(),
            get_s("untranslated").to_string(),
        ],
        vec!["Пропущено (skipped)".into(), get_s("skipped").to_string()],
        vec!["С предупреждениями Fluent".into(), st.warnings.to_string()],
        vec![
            "С заметками ИИ об идиомах/шутках".into(),
            st.with_notes.to_string(),
        ],
        vec![
            "Файлы (готово / частично / не тронуто)".into(),
            format!(
                "{done_files} / {partial_files} / {untouched_files} (всего {})",
                files.len()
            ),
        ],
    ];

    if tot_u.total_tokens > 0 || tot_u.cost_usd > 0.0 {
        summary_rows.push(vec![
            "Расход ИИ (все прогоны)".into(),
            format!(
                "{} tok | {}",
                format_tokens(tot_u.total_tokens),
                fmt_usd(tot_u.cost_usd)
            ),
        ]);
    }

    ui::print_table(
        &format!("Статус локализации {} -> {}", cfg.source_lang, cfg.target_lang),
        &["Метрика", "Значение"],
        &summary_rows,
    );

    if !st.by_folder.is_empty() {
        let f_rows: Vec<Vec<String>> = st
            .by_folder
            .iter()
            .take(args.top)
            .map(|r| {
                let pct = if r.translatable > 0 {
                    (r.approved + r.ai_pending) as f64 / r.translatable as f64 * 100.0
                } else {
                    100.0
                };
                vec![
                    r.folder.clone(),
                    r.translatable.to_string(),
                    format!("{pct:.0}%"),
                    r.approved.to_string(),
                    r.ai_pending.to_string(),
                    r.outdated.to_string(),
                    r.untranslated.to_string(),
                ]
            })
            .collect();
        ui::print_table(
            &format!("Топ-{} разделов", f_rows.len()),
            &[
                "Раздел",
                "Строк",
                "Перев.%",
                "Approved",
                "AI/Review",
                "Outdated",
                "Untranslated",
            ],
            &f_rows,
        );
    }
    Ok(0)
}

fn dispatch(cli: &Cli, interrupted: &Arc<AtomicBool>) -> Result<i32> {
    match &cli.command {
        Commands::Init(args) => cmd_init(cli, args),
        Commands::Sync(args) => cmd_sync(cli, args),
        Commands::SyncGuidebooks(args) => cmd_sync_guidebooks(cli, args),
        Commands::SyncMaps(args) => cmd_sync_maps(cli, args),
        Commands::ExtractEntities(args) => cmd_extract_entities(cli, args),
        Commands::ExtractYaml(args) => cmd_extract_yaml(cli, args),
        Commands::Translate(args) => cmd_translate(cli, args, interrupted),
        Commands::Auto(args) => cmd_auto(cli, args, interrupted),
        Commands::Tui(args) => cmd_tui(cli, args),
        Commands::Review(args) => cmd_review(cli, args),
        Commands::Approve(args) => cmd_approve(cli, args),
        Commands::Files(args) => cmd_files(cli, args),
        Commands::Runs(args) => cmd_runs(cli, args),
        Commands::Report(args) => cmd_report(cli, args),
        Commands::ExportReview(args) => cmd_export_review(cli, args),
        Commands::ImportReview(args) => cmd_import_review(cli, args),
        Commands::Apply(args) => cmd_apply(cli, args),
        Commands::Polish(args) => cmd_polish(cli, args, interrupted),
        Commands::Validate(args) => cmd_validate(cli, args),
        Commands::Status(args) => cmd_status(cli, args),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let interrupted = Arc::new(AtomicBool::new(false));
    // Install Ctrl+C handler for non-TUI commands (TUI handles raw key events directly)
    if !matches!(cli.command, Commands::Tui(_)) {
        let flag = Arc::clone(&interrupted);
        let _ = ctrlc::set_handler(move || {
            flag.store(true, Ordering::Relaxed);
        });
    }

    match dispatch(&cli, &interrupted) {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(exc) => {
            ui::error(&exc.to_string());
            ExitCode::from(1)
        }
    }
}
