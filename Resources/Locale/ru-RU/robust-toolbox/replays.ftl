# Playback Commands

cmd-replay-play-desc = Возобновить воспроизведение реплея.
cmd-replay-play-help = replay_play

cmd-replay-pause-desc = Приостановить воспроизведение реплея
cmd-replay-pause-help = replay_pause

cmd-replay-toggle-desc = Возобновить или приостановить воспроизведение реплея.
cmd-replay-toggle-help = replay_toggle

cmd-replay-toggle-screenshot-mode-desc = Переключает режим скриншотов для реплеев, скрывая виджет управления реплеем.
cmd-replay-toggle-screenshot-mode-help = replay_toggle_screenshot_mode

cmd-replay-stop-desc = Остановить и выгрузить реплей.
cmd-replay-stop-help = replay_stop

cmd-replay-load-desc = Загрузить и запустить реплей.
cmd-replay-load-help = replay_load <папка реплея>
cmd-replay-load-hint = Папка реплея

cmd-replay-skip-desc = Перемотать вперёд или назад.
cmd-replay-skip-help = replay_skip <тик или интервал времени>
cmd-replay-skip-hint = Тики или интервал времени (ЧЧ:ММ:СС).

cmd-replay-set-time-desc = Перейти вперёд или назад к определённому моменту времени.
cmd-replay-set-time-help = replay_set <тик или время>
cmd-replay-set-time-hint = Тик или интервал времени (ЧЧ:ММ:СС), начиная с

cmd-replay-error-time = "{$time}" не является целым числом или интервалом времени.
cmd-replay-error-args = Неверное количество аргументов.
cmd-replay-error-no-replay = Воспроизведение записи сейчас не запущено.
cmd-replay-error-already-loaded = Запись уже загружена.
cmd-replay-error-run-level = Нельзя загрузить запись, пока вы подключены к серверу.

cmd-replay-toggleui-desc = Переключает интерфейс управления воспроизведением записи.

# Recording commands

cmd-replay-recording-start-desc = Начинает запись воспроизведения, при необходимости с ограничением по времени.
cmd-replay-recording-start-help = Использование: replay_recording_start [имя] [перезапись] [лимит времени]
cmd-replay-recording-start-success = Начата запись воспроизведения.
cmd-replay-recording-start-already-recording = Запись воспроизведения уже идёт.
cmd-replay-recording-start-error = При попытке начать запись произошла ошибка.
cmd-replay-recording-start-hint-time = [лимит времени (минуты)]
cmd-replay-recording-start-hint-name = [имя]
cmd-replay-recording-start-hint-overwrite = [перезапись (bool)]

cmd-replay-recording-stop-desc = Останавливает запись реплея.
cmd-replay-recording-stop-help = Использование: replay_recording_stop
cmd-replay-recording-stop-success = Запись реплея остановлена.
cmd-replay-recording-stop-not-recording = Запись реплея сейчас не ведётся.

cmd-replay-recording-stats-desc = Показывает сведения о текущей записи реплея.
cmd-replay-recording-stats-help = Использование: replay_recording_stats
cmd-replay-recording-stats-result = Длительность: {$time} мин, тиков: {$ticks}, размер: {$size} МБ, скорость: {$rate} МБ/мин.


# Time Control UI
replay-time-box-scrubbing-label = Динамическая перемотка
replay-time-box-replay-time-label = Время записи: {$current} / {$end}  ({$percentage}%)
replay-time-box-server-time-label = Время сервера: {$current} / {$end}
replay-time-box-index-label = Индекс: {$current} / {$total}
replay-time-box-tick-label = Тик: {$current} / {$total}
