### Localization for role ban command

cmd-roleban-desc = Выдаёт игроку бан на роль
cmd-roleban-help = Использование: roleban <имя или ID пользователя> <должность> <причина> [длительность в минутах; пропустите или укажите 0 для бессрочного бана]

## Completion result hints
cmd-roleban-hint-1 = <имя или ID пользователя>
cmd-roleban-hint-2 = <должность>
cmd-roleban-hint-3 = <причина>
cmd-roleban-hint-4 = [длительность в минутах; пропустите или укажите 0 для бессрочного бана]
cmd-roleban-hint-5 = [серьёзность]

cmd-roleban-hint-duration-1 = Бессрочно
cmd-roleban-hint-duration-2 = 1 день
cmd-roleban-hint-duration-3 = 3 дня
cmd-roleban-hint-duration-4 = 1 неделя
cmd-roleban-hint-duration-5 = 2 недели
cmd-roleban-hint-duration-6 = 1 месяц


### Localization for role unban command

cmd-roleunban-desc = Снимает блокировку роли с игрока
cmd-roleunban-help = Использование: roleunban <ID блокировки роли>
cmd-roleunban-unable-to-parse-id =
    Не удалось распознать {$id} как целочисленный ID блокировки.
    {$help}

## Completion result hints
cmd-roleunban-hint-1 = <ID блокировки роли>


### Localization for roleban list command

cmd-rolebanlist-desc = Показывает блокировки ролей пользователя
cmd-rolebanlist-help = Использование: <имя или ID пользователя> [включая снятые]

## Completion result hints
cmd-rolebanlist-hint-1 = <имя или ID пользователя>
cmd-rolebanlist-hint-2 = [включая снятые]


cmd-roleban-minutes-parse = {$time} — недопустимое количество минут.\n{$help}
cmd-roleban-severity-parse = ${severity} — недопустимая степень строгости.\n{$help}.
cmd-roleban-arg-count = Недопустимое количество аргументов.
cmd-roleban-job-parse = Должности {$job} не существует.
cmd-roleban-name-parse = Не удалось найти игрока с таким именем.
cmd-roleban-success = Игрок {$target} заблокирован для роли {$role} по причине {$reason} {$length}.

cmd-roleban-inf = навсегда
cmd-roleban-until = срок: {$expires}

# Department bans
cmd-departmentban-desc = Запрещает игроку занимать должности, входящие в отдел
cmd-departmentban-help = Использование: departmentban <имя или ID пользователя> <отдел> <причина> [длительность в минутах; пропустите или укажите 0 для бессрочного бана]
