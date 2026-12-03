# Инструмент локализации Space Station Pulsar

CLI/TUI-инструмент на Rust (`pulsar-translate`) для перевода `.ftl`-файлов, руководств `ServerInfo` (`.xml`/`.txt`), строк карт и извлечения захардкоженных строк из `.yml`-прототипов SS14 с помощью ИИ (OpenRouter или локальные модели) и последующей ручной проверкой/редактурой человеком.

#### Сборка

Требуется установленный Rust toolchain (`cargo`):

```powershell
cargo build --release --manifest-path Tools/_Pulsar/Translation/Cargo.toml
```

Собранный бинарник: `Tools/_Pulsar/Translation/target/release/pulsar-translate.exe` (далее в примерах можно запускать его напрямую либо через `cargo run --release --manifest-path Tools/_Pulsar/Translation/Cargo.toml -- <команда>`).

Встроенные зависимости (без внешних runtime-зависимостей):
- `ratatui` + `crossterm` — полноэкранный TUI с пагинацией, подсветкой и цветным diff
- `fluent-syntax` — официальный AST-валидатор Fluent от Mozilla
- `rusqlite` (bundled SQLite) — локальная база прогресса и истории правок
- `reqwest` — HTTP-клиент с пулом соединений и поддержкой прокси

---

## Сценарий 1: Пробный тест модели и полный перевод всей игры

### 1. Первичная настройка
```powershell
.\Tools\_Pulsar\Translation\target\release\pulsar-translate.exe init
```
Укажите `OPENROUTER_API_KEY` (в окружении, `.env` или `config.json`) либо настройте `local` / `ollama`.

### 2. Пробный перевод перед запуском на всю игру (случайные строки или файлы)
Чтобы сначала оценить качество модели (юмор, термины, синтаксис Fluent) без перевода всех 40 000 строк:
```powershell
# Вариант А — перевести ~50 случайных строк равномерно из разных файлов (пары name + .desc держатся вместе):
pulsar-translate translate --sample 50

# Вариант Б — выбрать 5 случайных файлов и перевести их целиком:
pulsar-translate translate --sample-files 5

# То же одной командой с предварительной синхронизацией и Markdown-отчётом:
pulsar-translate auto --with-entities --sample 60

# Сначала посмотреть, какие файлы попадут в выборку, без отправки запросов к ИИ (--dry-run):
pulsar-translate translate --sample-files 5 --seed 42 --dry-run

# Посмотреть весь пробный прогон целиком в TUI:
pulsar-translate tui --run latest
```

### 3. Запуск полного прогона одной командой (`auto`)
```powershell
# Через OpenRouter (4 параллельных потока, сразу с сущностями из YAML и отчётом):
pulsar-translate auto --with-entities --workers 4 --apply-drafts

# Через локальную модель Ollama (1 поток):
pulsar-translate --provider ollama --model qwen2.5:14b auto --with-entities --apply-drafts
```
- Прогресс сохраняется в `.state/ru-RU.sqlite3` после каждого батча (уже переведённые на пробном шаге строки повторно не переводятся).
- Можно прервать (`Ctrl+C`) и запустить заново — перевод продолжится с того места, где остановился.
- Каждому прогону присваивается `Run #ID`, пишется лог `.state/runs/run_<id>.log` и Markdown-отчёт `.state/runs/run_<id>_report.md`.

### 4. Как отследить, что переведено, а что нет
```powershell
# Общий прогресс по проекту (строки, %, файлы готово/частично/не тронуто):
pulsar-translate status

# Пофайловая таблица (фильтры: all | untranslated | partial | done | has-drafts | needs-review | warnings):
pulsar-translate files --filter partial
pulsar-translate files --filter untranslated
pulsar-translate files --filter needs-review

# История всех прогонов ИИ:
pulsar-translate runs

# Подробный отчёт по последнему прогону (затронутые файлы, идиомы/шутки, предупреждения Fluent):
pulsar-translate report --run latest
pulsar-translate report --run latest -o Tools/_Pulsar/Translation/exports/run_report.md
```

### 5. Выборочная проверка и принятие переводов после массового прогона
Не нужно вручную прокликивать все 40 000 строк:
1. Сначала проверьте в TUI **проблемные и спорные места** (ошибки Fluent и заметки ИИ про идиомы/шутки):
   ```powershell
   # Предупреждения Fluent:
   pulsar-translate tui --warnings-only

   # Строки, которые ИИ сам пометил для проверки человеком (шутки, идиомы, двусмысленности):
   pulsar-translate tui --status needs_review --run latest

   # Только строки с заметками ИИ:
   pulsar-translate tui --notes-only --run latest
   ```
2. Сделайте **случайную выборку по разным файлам** (`--sample N`), чтобы оценить общее качество прогона без ручной проверки всех строк (флаг работает в `tui`, `review` и `export-review`; опционально `--seed` фиксирует выборку):
   ```powershell
   # 100 случайных строк, равномерно набранных из разных файлов последнего прогона:
   pulsar-translate tui --run latest --sample 100

   # 50 случайных черновиков ИИ в конкретном разделе (с фиксированным seed):
   pulsar-translate tui --status ai_draft --path prototypes/entities/ --sample 50 --seed 42

   # Или выгрузить случайную выборку 150 строк в таблицу .tsv для быстрого просмотра в Excel/VS Code:
   pulsar-translate export-review --run latest --sample 150 -o Tools/_Pulsar/Translation/exports/qa_sample.tsv
   ```
3. Если качество выборки устраивает, **массово примите** все чистые черновики ИИ (`ai_draft` без предупреждений Fluent):
   ```powershell
   # Предпросмотр количества:
   pulsar-translate approve --run latest --dry-run

   # Принять (по всему прогону или по отдельной папке --path):
   pulsar-translate approve --run latest
   ```
4. Запишите принятые переводы в `Resources/Locale/ru-RU/`:
   ```powershell
   pulsar-translate apply --dry-run --diff
   pulsar-translate apply
   ```

---

## Сценарий 2: Пошаговая работа по папкам/файлам

```powershell
# 1. Синхронизация .ftl и/или entity из YAML:
pulsar-translate sync --with-entities

# 2. Перевод конкретного раздела с 2-проходной вычиткой идиом и шуток:
pulsar-translate translate --path prototypes/entities/clothing/ --two-pass --workers 4

# 3. Проверка в полноэкранном TUI:
pulsar-translate tui --path prototypes/entities/clothing/

# 4. Запись в Resources/Locale/ru-RU/:
pulsar-translate apply --path prototypes/entities/clothing/
```

### Извлечение захардкоженных строк из YAML
- **`extract-entities`** — по правилам SS14 (`LocalizationManager.Entity.cs`) генерирует `ent-<ID>`, `.desc`, `.suffix` и ссылки наследования `{ ent-Parent }` / `{ ent-Parent.desc }` **без изменения `.yml`**.
- **`extract-yaml`** — для не-entity прототипов и полей компонентов (`--dry-run` по умолчанию; с `--apply` выносит ключи в `en-US` `.ftl` и заменяет строки в `.yml` на `LocId`):
  ```powershell
  pulsar-translate extract-yaml --path _Pulsar --include-components --diff
  pulsar-translate extract-yaml --path _Pulsar --include-components --apply
  ```

---

## Горячие клавиши TUI (`pulsar-translate tui`)

TUI использует список с пагинацией по 200 строк на страницу (работает мгновенно даже на 40 000+ записей):
- `Ctrl+S` — принять отредактированный перевод (`approved`) и перейти дальше
- `Ctrl+A` — принять черновик ИИ как есть (`approved`)
- `Ctrl+B` — массово принять все чистые `ai_draft` в текущем `.ftl`-файле
- `Ctrl+R` — переперевести текущую строку через ИИ в фоне с вашей подсказкой
- `Ctrl+G` — добавить термин в `glossary.<lang>.json`
- `Ctrl+K` — отложить (`needs_review`)
- `Ctrl+X` — оставить оригинал (`skipped`)
- `Ctrl+F` — переключить фильтр статусов (`pending` -> `needs_review` -> `ai_draft` -> `outdated` -> `untranslated` -> `approved` -> `all`)
- `Ctrl+E` — переключить фильтр «только предупреждения Fluent»
- `Ctrl+N` — переключить фильтр «только заметки ИИ (идиомы/шутки)»
- `Ctrl+W` — записать все `approved` переводы в `Resources/Locale/<lang>/`
- `F2` / `F3` — предыдущая / следующая запись
- `F5` / `F6` — предыдущая / следующая страница
- `Ctrl+Q` — выход

### Экспорт/импорт таблиц для внешней правки
```powershell
pulsar-translate export-review -o Tools/_Pulsar/Translation/exports/review.tsv --run latest --status needs_review
pulsar-translate export-review -o Tools/_Pulsar/Translation/exports/sample.tsv --run latest --sample 100
pulsar-translate import-review -i Tools/_Pulsar/Translation/exports/review.tsv
```
