# ban
cmd-ban-desc = Банит кого-либо
cmd-ban-help = Использование: ban <имя или ID пользователя> <причина> [длительность в минутах; пропустите или укажите 0 для бессрочного бана]
cmd-ban-player = Не удалось найти игрока с таким именем.
cmd-ban-invalid-minutes = {$minutes} — недопустимое количество минут!
cmd-ban-invalid-severity = {$severity} — недопустимая степень тяжести!
cmd-ban-invalid-arguments = Недопустимое количество аргументов
cmd-ban-hint = <имя/ID пользователя>
cmd-ban-hint-reason = <причина>
cmd-ban-hint-duration = [длительность]
cmd-ban-hint-severity = [серьёзность]

cmd-ban-hint-duration-1 = Навсегда
cmd-ban-hint-duration-2 = 1 день
cmd-ban-hint-duration-3 = 3 дня
cmd-ban-hint-duration-4 = 1 неделя
cmd-ban-hint-duration-5 = 2 недели
cmd-ban-hint-duration-6 = 1 месяц

# ban panel
cmd-banpanel-desc = Открывает панель банов
cmd-banpanel-help = Использование: banpanel [имя или GUID пользователя]
cmd-banpanel-server = Это нельзя использовать из консоли сервера
cmd-banpanel-player-err = Указанный игрок не найден

# listbans
cmd-banlist-desc = Показывает активные баны пользователя.
cmd-banlist-help = Использование: banlist <имя или ID пользователя>
cmd-banlist-empty = У пользователя {$user} нет активных банов
cmd-banlist-hint = <имя/ID пользователя>

cmd-ban_exemption_update-desc = Установить игроку исключение из определённого типа бана.
cmd-ban_exemption_update-help =
    Использование: ban_exemption_update <игрок> <флаг> [<флаг> [...]]
    Укажите несколько флагов, чтобы выдать игроку несколько флагов исключений из банов.
    Чтобы снять все исключения, выполните эту команду и укажите "None" в качестве единственного флага.

cmd-ban_exemption_update-nargs = Ожидается как минимум 2 аргумента
cmd-ban_exemption_update-locate = Не удалось найти игрока '{$player}'.
cmd-ban_exemption_update-invalid-flag = Недопустимый флаг '{$flag}'.
cmd-ban_exemption_update-success = Флаги исключений из банов для '{$player}' ({$uid}) обновлены.
cmd-ban_exemption_update-arg-player = <игрок>
cmd-ban_exemption_update-arg-flag = <флаг>

cmd-ban_exemption_get-desc = Показать исключения из банов для указанного игрока.
cmd-ban_exemption_get-help = Использование: ban_exemption_get <игрок>

cmd-ban_exemption_get-nargs = Ожидается ровно 1 аргумент
cmd-ban_exemption_get-none = Пользователь не имеет исключений из банов.
cmd-ban_exemption_get-show = Пользователь имеет исключения по следующим флагам банов: {$flags}.
cmd-ban_exemption_get-arg-player = <игрок>

# Ban panel
ban-panel-title = Панель банов
ban-panel-player = Игрок
ban-panel-ip = IP
ban-panel-hwid = HWID
ban-panel-reason = Причина
ban-panel-last-conn = Использовать IP и HWID из последнего подключения?
ban-panel-submit = Забанить
ban-panel-confirm = Вы уверены?
ban-panel-tabs-basic = Основная информация
ban-panel-tabs-reason = Причина
ban-panel-tabs-players = Список игроков
ban-panel-tabs-role = Информация о ролевом бане
ban-panel-no-data = Для бана необходимо указать пользователя, IP или HWID
ban-panel-invalid-ip = Не удалось разобрать IP-адрес. Попробуйте ещё раз
ban-panel-select = Выберите тип
ban-panel-server = Бан на сервере
ban-panel-role = Бан роли
ban-panel-minutes = Минуты
ban-panel-hours = Часы
ban-panel-days = Дни
ban-panel-weeks = Недели
ban-panel-months = Месяцы
ban-panel-years = Годы
ban-panel-permanent = Навсегда
ban-panel-ip-hwid-tooltip = Оставьте пустым и отметьте флажок ниже, чтобы использовать данные последнего подключения
ban-panel-severity = Строгость:
ban-panel-erase = Удалить сообщения чата и игрока из раунда
ban-panel-expiry-error = err

# Ban string
server-ban-string = {$admin} выдал(а) серверный бан со строгостью {$severity}, истекающий {$expires}, для [{$name}, {$ip}, {$hwid}], причина: {$reason}
server-ban-string-no-pii = Серверный бан выдан. Администратор: {$admin}. Уровень строгости: {$severity}. Истекает: {$expires}. Игрок: {$name}. Причина: {$reason}
server-ban-string-never = никогда

# Kick on ban
ban-kick-reason = Вы забанены
