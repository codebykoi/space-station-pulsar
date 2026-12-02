cmd-mapping-desc = Создаёт или загружает карту и телепортирует вас на неё.
cmd-mapping-help = Использование: mapping [MapID] [Path] [Grid]
cmd-mapping-server = Эту команду могут использовать только игроки.
cmd-mapping-error = При создании новой карты произошла ошибка.
cmd-mapping-try-grid = Не удалось загрузить файл как карту. Пробуем загрузить файл как сетку...
cmd-mapping-success-load = Создана неинициализированная карта из файла {$path} с id {$mapId}.
cmd-mapping-success-load-grid = Неинициализированная сетка из файла {$path} загружена на новую карту с id {$mapId}.
cmd-mapping-success = Создана неинициализированная карта с id {$mapId}.
cmd-mapping-warning = ВНИМАНИЕ: сервер использует отладочную сборку. Вы рискуете потерять свои изменения.


# duplicate text from engine load/save map commands.
# I CBF making this PR depend on that one.
cmd-mapping-failure-integer = {$arg} не является допустимым целым числом.
cmd-mapping-failure-float = {$arg} не является допустимым числом с плавающей точкой.
cmd-mapping-failure-bool = {$arg} не является допустимым логическим значением.
cmd-mapping-nullspace = Нельзя загрузиться на карту 0.
cmd-hint-mapping-id = [MapID]
cmd-mapping-hint-grid = [Grid]
cmd-hint-mapping-path = [Путь]
cmd-mapping-exists = Карта {$mapId} уже существует.
