game-ticker-restart-round = Перезапуск раунда...
game-ticker-start-round = Раунд начинается...
game-ticker-start-round-cannot-start-game-mode-fallback = Не удалось запустить режим {$failedGameMode}! Переключаемся на {$fallbackMode}...
game-ticker-start-round-cannot-start-game-mode-restart = Не удалось запустить режим {$failedGameMode}! Перезапуск раунда...
game-ticker-start-round-invalid-map = Выбранная карта {$map} не подходит для режима {$mode}. Режим может работать некорректно...
game-ticker-unknown-role = Неизвестно
game-ticker-delay-start = Начало раунда отложено на {$seconds} секунд.
game-ticker-pause-start = Начало раунда приостановлено.
game-ticker-pause-start-resumed = Отсчёт до начала раунда возобновлён.
game-ticker-player-join-game-message = Добро пожаловать в Space Station 14! Если вы играете впервые, обязательно прочитайте правила игры и не стесняйтесь просить помощи в LOOC (локальный OOC) или OOC (обычно доступен только между раундами).
game-ticker-get-info-text =
    Привет и добро пожаловать в [color=white]Space Station 14![/color]
    Текущий раунд: [color=white]#{$roundId}[/color]
    Текущее число игроков: [color=white]{$playerCount}[/color]
    Текущая карта: [color=white]{$mapName}[/color]
    Текущий режим игры: [color=white]{$gmTitle}[/color]
    >[color=yellow]{$desc}[/color]
game-ticker-get-info-preround-text =
    Привет и добро пожаловать на [color=white]Space Station 14![/color]
    Текущий раунд: [color=white]#{$roundId}[/color]
    Текущее число игроков: [color=white]{$playerCount}[/color] ([color=white]{$readyCount}[/color] {$readyCount ->
        [one] готов
        [few] готовы
        [many] готовы
        *[other] готовы
    })
    Текущая карта: [color=white]{$mapName}[/color]
    Текущий режим игры: [color=white]{$gmTitle}[/color]
    >[color=yellow]{$desc}[/color]
game-ticker-no-map-selected = [color=yellow]Карта ещё не выбрана![/color]
game-ticker-player-no-jobs-available-when-joining = При попытке войти в игру не оказалось свободных должностей.

# Displayed in chat to admins when a player joins
player-join-message = Игрок {$name} присоединился.
player-first-join-message = Игрок {$name} присоединился впервые.

# Displayed in chat to admins when a player leaves
player-leave-message = Игрок {$name} покинул игру.

latejoin-arrival-announcement = {$character} ({$job}) прибыл(а) на станцию!
latejoin-arrival-announcement-special = {$job} {$character} на борту!
latejoin-arrival-sender = Станция
latejoin-arrivals-direction = Шаттл, который доставит вас на станцию, скоро прибудет.
latejoin-arrivals-direction-time = Шаттл, который доставит вас на станцию, прибудет через {$time}.
latejoin-arrivals-dumped-from-shuttle = Таинственная сила не даёт вам покинуть шаттл прибытия.
latejoin-arrivals-teleport-to-spawn = Таинственная сила телепортирует вас с шаттла прибытия. Безопасной смены!

preset-not-enough-ready-players = Нельзя начать {$presetName}. Требуется игроков: {$minimumPlayers}, а у нас {$readyPlayersCount}.
preset-no-one-ready = Нельзя начать {$presetName}. Ни один игрок не готов.

game-run-level-PreRoundLobby = Лобби перед раундом
game-run-level-InRound = Идёт раунд
game-run-level-PostRound = После раунда
