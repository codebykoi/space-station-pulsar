# Loading Screen

replay-loading = Загрузка ({$cur}/{$total})
replay-loading-reading = Чтение файлов
replay-loading-processing = Обработка файлов
replay-loading-spawning = Создание сущностей
replay-loading-initializing = Инициализация сущностей
replay-loading-starting = Запуск сущностей
replay-loading-failed =
    Не удалось загрузить реплей. Ошибка:
    {$reason}
replay-loading-retry = Попробовать загрузить с повышенной терпимостью к исключениям — МОЖЕТ ВЫЗВАТЬ ОШИБКИ!
replay-loading-cancel = Отмена

# Main Menu
replay-menu-subtext = Клиент реплеев
replay-menu-load = Загрузить выбранный реплей
replay-menu-select = Выберите реплей
replay-menu-open = Открыть папку реплеев
replay-menu-none = Реплеи не найдены.

# Main Menu Info Box
replay-info-title = Информация о повторе
replay-info-none-selected = Повтор не выбран
replay-info-invalid = [color=red]Выбран недопустимый повтор[/color]
replay-info-info =
    {"["}color=gray]Выбрано:[/color]  {$name} ({$file})
    {"["}color=gray]Время:[/color]   {$time}
    {"["}color=gray]ID раунда:[/color]   {$roundId}
    {"["}color=gray]Длительность:[/color]   {$duration}
    {"["}color=gray]ForkId:[/color]   {$forkId}
    {"["}color=gray]Версия:[/color]   {$version}
    {"["}color=gray]Движок:[/color]   {$engVersion}
    {"["}color=gray]Хеш типов:[/color]   {$hash}
    {"["}color=gray]Хеш компонентов:[/color]   {$compHash}

# Replay selection window
replay-menu-select-title = Выбор повтора

# Replay related verbs
replay-verb-spectate = Наблюдать

# command
cmd-replay-spectate-help = replay_spectate [сущность (необязательно)]
cmd-replay-spectate-desc = Привязывает или отвязывает локального игрока к сущности с указанным UID.
cmd-replay-spectate-hint = EntityUid (необязательно)
