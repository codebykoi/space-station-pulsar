### Localization for engine console commands

cmd-hint-float = [float]

## generic command errors

cmd-invalid-arg-number-error = Неверное количество аргументов.

cmd-parse-failure-integer = {$arg} не является допустимым целым числом.
cmd-parse-failure-float = {$arg} не является допустимым числом с плавающей точкой.
cmd-parse-failure-bool = {$arg} не является допустимым логическим значением.
cmd-parse-failure-uid = {$arg} не является допустимым UID сущности.
cmd-parse-failure-mapid = {$arg} не является допустимым MapId.
cmd-parse-failure-enum = {$arg} не является допустимым значением перечисления {$enum}.
cmd-parse-failure-grid = {$arg} не является допустимой сеткой.
cmd-parse-failure-cultureinfo = "{$arg}" — недопустимый CultureInfo.
cmd-parse-failure-entity-exist = UID {$arg} не соответствует существующей сущности.
cmd-parse-failure-session = Нет сессии с именем пользователя: {$username}
cmd-parse-failure-session-guid = Нет сессии с GUID: {$guid}

cmd-error-file-not-found = Не удалось найти файл: {$file}.
cmd-error-dir-not-found = Не удалось найти каталог: {$dir}.

cmd-failure-no-attached-entity = К этой оболочке не привязана ни одна сущность.

## 'help' command
cmd-help-desc = Показать общую справку или справку по конкретной команде.
cmd-help-help =
    Использование: {$command} [имя команды]
    Если имя команды не указано, выводится общая справка. Если имя команды указано, выводится справка по этой команде.

cmd-help-no-args = Чтобы показать справку по конкретной команде, введите 'help <команда>'. Чтобы вывести список всех доступных команд, введите 'list'. Для поиска команд используйте 'list <фильтр>'.
cmd-help-unknown = Неизвестная команда: { $command }
cmd-help-top = { $command } — { $description }
cmd-help-invalid-args = Неверное количество аргументов.
cmd-help-arg-cmdname = [имя команды]

## 'cvar' command
cmd-cvar-desc = Получает или задаёт CVar.
cmd-cvar-help =
    Использование: {$command} <имя | ?> [значение]
    Если значение передано, оно разбирается и сохраняется как новое значение CVar.
    Если нет, отображается текущее значение CVar.
    Используйте 'cvar ?', чтобы получить список всех зарегистрированных CVar.

cmd-cvar-invalid-args = Необходимо указать ровно один или два аргумента.
cmd-cvar-not-registered = CVar '{ $cvar }' не зарегистрирован. Используйте 'cvar ?', чтобы получить список всех зарегистрированных CVar.
cmd-cvar-parse-error = Введённое значение имеет неверный формат для типа { $type }
cmd-cvar-compl-list = Список доступных CVar
cmd-cvar-arg-name = <имя | ?>
cmd-cvar-value-hidden = <значение скрыто>

## 'cvar_subs' command
cmd-cvar_subs-desc = Выводит список подписок OnValueChanged для CVar.
cmd-cvar_subs-help = Использование: {$command} <имя>

cmd-cvar_subs-invalid-args = Необходимо указать ровно один аргумент.
cmd-cvar_subs-arg-name = <имя>

## 'list' command
cmd-list-desc = Выводит список доступных команд с необязательным фильтром поиска.
cmd-list-help =
    Использование: {$command} [фильтр]
    Выводит список всех доступных команд. Если указан аргумент, он используется для фильтрации команд по имени.

cmd-list-heading = СТОРОНА ИМЯ      ОПИСАНИЕ{"\u000A"}-------------------------{"\u000A"}

cmd-list-arg-filter = [фильтр]

## '>' command, aka remote exec
cmd-remoteexec-desc = Выполняет серверные команды.
cmd-remoteexec-help =
    Использование: > <команда> [аргумент] [аргумент] [аргумент...]
    Выполняет команду на сервере. Это необходимо, если на клиенте существует команда с тем же именем, так как при простом вызове команды сначала выполнилась бы клиентская.

## 'gc' command
cmd-gc-desc = Запускает сборщик мусора (GC).
cmd-gc-help =
    Использование: {$command} [поколение]
    Вызывает сборщик мусора через GC.Collect().
    Если указан аргумент, он интерпретируется как номер поколения GC и используется GC.Collect(int).
    Используйте команду 'gfc' для полной сборки мусора с уплотнением LOH.
cmd-gc-failed-parse = Не удалось разобрать аргумент.
cmd-gc-arg-generation = [поколение]

## 'gcf' command
cmd-gcf-desc = Запустить полную сборку мусора со сжатием LOH и всем прочим.
cmd-gcf-help =
    Использование: {$command}
    Выполняет полный GC.Collect(2, GCCollectionMode.Forced, true, true) с одновременным сжатием LOH.
    Скорее всего, это приведёт к зависанию на сотни миллисекунд — имейте в виду.

## 'gc_mode' command
cmd-gc_mode-desc = Изменить/прочитать режим задержки GC.
cmd-gc_mode-help =
    Использование: {$command} [тип]
    Если аргумент не указан, возвращает текущий режим задержки GC.
    Если аргумент указан, он разбирается как GCLatencyMode и устанавливается в качестве режима задержки GC.

cmd-gc_mode-current = текущий режим задержки GC: { $prevMode }
cmd-gc_mode-possible = возможные режимы:
cmd-gc_mode-option = - { $mode }
cmd-gc_mode-unknown = неизвестный режим задержки GC: { $arg }
cmd-gc_mode-attempt = попытка смены режима задержки GC: { $prevMode } → { $mode }
cmd-gc_mode-result = итоговый режим задержки GC: { $mode }
cmd-gc_mode-arg-type = [тип]

## 'mem' command
cmd-mem-desc = Выводит информацию об управляемой памяти.
cmd-mem-help = Использование: {$command}

cmd-mem-report =
    Размер кучи: { TOSTRING($heapSize, "N0") }
    Всего выделено: { TOSTRING($totalAllocated, "N0") }

## 'physics' command
cmd-physics-overlay = {$overlay} — неизвестный оверлей

## 'lsasm' command
cmd-lsasm-desc = Выводит список загруженных сборок по контексту загрузки.
cmd-lsasm-help = Использование: lsasm

## 'exec' command
cmd-exec-desc = Выполняет файл сценария из пользовательских данных игры, доступных для записи.
cmd-exec-help =
    Использование: {$command} <имя_файла>
    Каждая строка файла выполняется как отдельная команда, если не начинается с #

cmd-exec-arg-filename = <имя_файла>

## 'dump_net_comps' command
cmd-dump_net_comps-desc = Выводит таблицу сетевых компонентов.
cmd-dump_net_comps-help = Использование: {$command}

cmd-dump_net_comps-error-writeable = Регистрация всё ещё доступна для записи — сетевые идентификаторы не сгенерированы.
cmd-dump_net_comps-header = Регистрации сетевых компонентов:

## 'dump_event_tables' command
cmd-dump_event_tables-desc = Выводит таблицы направленных событий для сущности.
cmd-dump_event_tables-help = Использование: {$command} <UID сущности>

cmd-dump_event_tables-missing-arg-entity = Не указан аргумент сущности
cmd-dump_event_tables-error-entity = Недопустимая сущность
cmd-dump_event_tables-arg-entity = <entityUid>

## 'monitor' command
cmd-monitor-desc = Включает и выключает отладочный монитор в меню F3.
cmd-monitor-help =
    Использование: {$command} <name>
    Доступные мониторы: { $monitors }
    Также можно использовать особые значения "-all" и "+all", чтобы скрыть или показать все мониторы соответственно.

cmd-monitor-arg-monitor = <monitor>
cmd-monitor-invalid-name = Недопустимое имя монитора
cmd-monitor-arg-count = Отсутствует аргумент монитора
cmd-monitor-minus-all-hint = Скрывает все мониторы
cmd-monitor-plus-all-hint = Показывает все мониторы


## 'setambientlight' command
cmd-set-ambient-light-desc = Позволяет задать фоновое освещение для указанной карты в SRGB.
cmd-set-ambient-light-help = Использование: {$command} [mapid] [r g b a]
cmd-set-ambient-light-parse = Не удалось разобрать аргументы как байтовые значения цвета.

## Mapping commands

cmd-savemap-desc = Сохраняет карту на диск. Не сохраняет карту после инициализации без принудительного указания.
cmd-savemap-help = Использование: {$command} <MapID> <Path> [force]
cmd-savemap-not-exist = Целевая карта не существует.
cmd-savemap-init-warning = Попытка сохранить карту после инициализации без принудительного сохранения.
cmd-savemap-attempt = Сохранение карты {$mapId} по пути {$path}.
cmd-savemap-success = Карта успешно сохранена.
cmd-savemap-error = Не удалось сохранить карту! Подробности — в логе сервера.
cmd-hint-savemap-id = <ID карты>
cmd-hint-savemap-path = <Путь>
cmd-hint-savemap-force = [bool]

cmd-loadmap-desc = Загружает карту с диска в игру.
cmd-loadmap-help = Использование: {$command} <ID карты> <Путь> [x] [y] [поворот] [consistentUids]
cmd-loadmap-nullspace = Нельзя загружать карту 0.
cmd-loadmap-exists = Карта {$mapId} уже существует.
cmd-loadmap-success = Карта {$mapId} загружена. Путь загрузки: {$path}.
cmd-loadmap-error = При загрузке карты произошла ошибка. Путь: {$path}.
cmd-hint-loadmap-x-position = [позиция по X]
cmd-hint-loadmap-y-position = [позиция по Y]
cmd-hint-loadmap-rotation = [поворот]
cmd-hint-loadmap-uids = [дробное число]

cmd-hint-savebp-id = <EntityID сетки>

## 'flushcookies' command
# Note: the flushcookies command is from Robust.Client.WebView, it's not in the main engine code.

cmd-flushcookies-desc = Сбрасывает хранилище cookie CEF на диск.
cmd-flushcookies-help =
    Использование: {$command}
    Гарантирует корректное сохранение cookie на диск в случае некорректного завершения работы.
    Учтите, что операция выполняется асинхронно.

cmd-ldrsc-desc = Предварительно кэширует ресурс.
cmd-ldrsc-help = Использование: {$command} <путь> <тип>

cmd-rldrsc-desc = Перезагружает ресурс.
cmd-rldrsc-help = Использование: {$command} <путь> <тип>

cmd-gridtc-desc = Возвращает количество тайлов сетки.
cmd-gridtc-help = Использование: {$command} <gridId>


# Client-side commands
cmd-guidump-desc = Сохраняет дерево GUI в /guidump.txt в пользовательских данных.
cmd-guidump-help = Использование: {$command}

cmd-uitest-desc = Открывает тестовое окно интерфейса.
cmd-uitest-help = Использование: {$command}

## 'uitest2' command
cmd-uitest2-desc = Открывает системное окно тестирования элементов интерфейса.
cmd-uitest2-help = Использование: {$command} <вкладка>
cmd-uitest2-arg-tab = <вкладка>
cmd-uitest2-error-args = Ожидается не более одного аргумента
cmd-uitest2-error-tab = Недопустимая вкладка: '{$value}'
cmd-uitest2-title = UITest2


cmd-setclipboard-desc = Устанавливает содержимое системного буфера обмена.
cmd-setclipboard-help = Использование: {$command} <текст>

cmd-getclipboard-desc = Получает содержимое системного буфера обмена.
cmd-getclipboard-help = Использование: {$command}

cmd-togglelight-desc = Переключает отрисовку освещения.
cmd-togglelight-help = Использование: {$command}

cmd-togglefov-desc = Переключает поле зрения для клиента.
cmd-togglefov-help = Использование: {$command}

cmd-togglehardfov-desc = Переключает жёсткое поле зрения для клиента. (для отладки space-station-14#2353)
cmd-togglehardfov-help = Использование: {$command}

cmd-toggleshadows-desc = Переключает отрисовку теней.
cmd-toggleshadows-help = Использование: {$command}

cmd-togglelightbuf-desc = Переключает отрисовку освещения. Включает тени, но не поле зрения (FOV).
cmd-togglelightbuf-help = Использование: {$command}

cmd-chunkinfo-desc = Выводит информацию о чанке под курсором мыши.
cmd-chunkinfo-help = Использование: {$command}

cmd-chunkentities-desc = Выводит список сущностей чанка в области просмотра клиента ИЛИ в указанном диапазоне.
cmd-chunkentities-help = Использование: {$command} [<корневая сущность> <x> <y> <диапазон>]
cmd-chunkentities-error-invalid-root = Недопустимая корневая сущность: {$root}
cmd-chunkentities-error-parse = x, y и диапазон должны быть числами.
cmd-chunkentities-error-nullspace = Текущая точка обзора находится в нульпространстве.
cmd-chunkentities-error-no-map = Не найдена сущность карты для карты текущей точки обзора {$map}.
cmd-chunkentities-range-header = Сущности чанка ({$root}) вокруг ({$x}, {$y}), радиус {$range}:
cmd-chunkentities-viewport-header = Сущности чанка в области просмотра клиента на карте {$map} ({$viewport}):
cmd-chunkentities-total = Всего: {$count}
cmd-chunkentities-root-count = Корень {$root}: {$count}
cmd-chunkentities-entry = {$netEntity} uid={$uid} root={$root} chunk={$chunk} comps={$componentCount} {$name}
cmd-chunkentities-arg-root = <корневая сущность>
cmd-chunkentities-arg-x = <x>
cmd-chunkentities-arg-y = <y>
cmd-chunkentities-arg-range = <диапазон>

cmd-rldshader-desc = Перезагружает все шейдеры.
cmd-rldshader-help = Использование: {$command}

cmd-cldbglyr-desc = Переключает отладочные слои поля зрения и освещения.
cmd-cldbglyr-help =
    Использование: {$command} <layer>: переключить <layer>
    cldbglyr: отключить все слои

cmd-key-info-desc = Выводит информацию о клавише.
cmd-key-info-help = Использование: {$command} <клавиша>

## 'bind' command
cmd-bind-desc = Привязывает сочетание клавиш к команде ввода.
cmd-bind-help =
    Использование: {$command} { cmd-bind-arg-key } { cmd-bind-arg-mode } { cmd-bind-arg-command }
    Обратите внимание: привязки НЕ сохраняются автоматически.
    Для сохранения конфигурации привязок используйте команду 'svbind'.

cmd-bind-arg-key = <ИмяКлавиши>
cmd-bind-arg-mode = <BindMode>
cmd-bind-arg-command = <InputCommand>

cmd-net-draw-interp-desc = Переключает отладочную отрисовку сетевой интерполяции.
cmd-net-draw-interp-help = Использование: {$command}

cmd-net-watch-ent-desc = Выводит в консоль все сетевые обновления для EntityId.
cmd-net-watch-ent-help = Использование: {$command} <0|EntityUid>

cmd-net-refresh-desc = Запрашивает полное состояние сервера.
cmd-net-refresh-help = Использование: {$command}

cmd-net-entity-report-desc = Переключает панель отчёта о сетевых сущностях.
cmd-net-entity-report-help = Использование: {$command}

cmd-fill-desc = Заполняет консоль для отладки.
cmd-fill-help =
    Использование: {$command}
    Заполняет консоль всякой ерундой для отладки.

cmd-cls-desc = Очищает консоль.
cmd-cls-help =
    Использование: {$command}
    Очищает консоль отладки от всех сообщений.

cmd-sendgarbage-desc = Отправляет мусор на сервер.
cmd-sendgarbage-help =
    Использование: {$command}
    Сервер ответит «no u»

cmd-loadgrid-desc = Загружает сетку из файла в существующую карту.
cmd-loadgrid-help = Использование: {$command} <MapID> <Path> [x y] [rotation] [storeUids]

cmd-loc-desc = Выводит абсолютные координаты сущности игрока в консоль.
cmd-loc-help = Использование: {$command}

cmd-tpgrid-desc = Телепортирует сетку в новое место.
cmd-tpgrid-help = Использование: {$command} <gridId> <X> <Y> [<MapId>]

cmd-rmgrid-desc = Удаляет сетку с карты. Сетку по умолчанию удалить нельзя.
cmd-rmgrid-help = Использование: {$command} <gridId>

cmd-mapinit-desc = Запускает инициализацию карты.
cmd-mapinit-help = Использование: {$command} <mapID>

cmd-lsmap-desc = Выводит список карт.
cmd-lsmap-help = Использование: {$command}

cmd-lsgrid-desc = Выводит список сеток.
cmd-lsgrid-help = Использование: {$command}

cmd-addmap-desc = Добавляет в раунд новую пустую карту. Если mapID уже существует, команда ничего не делает.
cmd-addmap-help = Использование: {$command} <mapID> [pre-init]

cmd-rmmap-desc = Удаляет карту из мира. Удалить nullspace нельзя.
cmd-rmmap-help = Использование: {$command} <mapId>

cmd-pausemap-desc = Ставит карту на паузу, приостанавливая все процессы симуляции на ней.
cmd-pausemap-help = Использование: pausemap <map ID>

cmd-unpausemap-desc = Снимает карту с паузы, возобновляя все процессы симуляции на ней.
cmd-unpausemap-help = Использование: unpausemap <map ID>

cmd-querymappaused-desc = Проверяет, стоит ли карта на паузе.
cmd-querymappaused-help = Использование: querymappaused <map ID>

cmd-savegrid-desc = Сериализует сетку на диск.
cmd-savegrid-help = Использование: {$command} <gridID> <Path>

cmd-testbed-desc = Загружает физический тестовый стенд на указанной карте.
cmd-testbed-help = Использование: {$command} <mapid> <test>

## 'flushcookies' command
# Note: the flushcookies command is from Robust.Client.WebView, it's not in the main engine code.

## 'addcomp' command
cmd-addcomp-desc = Добавляет компонент сущности.
cmd-addcomp-help = Использование: {$command} <uid> <componentName>
cmd-addcompc-desc = Добавляет компонент сущности на клиенте.
cmd-addcompc-help = Использование: {$command} <uid> <componentName>

## 'rmcomp' command
cmd-rmcomp-desc = Удаляет компонент у сущности.
cmd-rmcomp-help = Использование: {$command} <uid> <componentName>
cmd-rmcompc-desc = Удаляет компонент у сущности на клиенте.
cmd-rmcompc-help = Использование: {$command} <uid> <componentName>

## 'addview' command
cmd-addview-desc = Позволяет подписаться на представление сущности для отладки.
cmd-addview-help = Использование: {$command} <entityUid>
cmd-addviewc-desc = Позволяет подписаться на представление сущности для отладки.
cmd-addviewc-help = Использование: {$command} <entityUid>

## 'removeview' command
cmd-removeview-desc = Позволяет отписаться от представления сущности для отладки.
cmd-removeview-help = Использование: {$command} <entityUid>

## 'loglevel' command
cmd-loglevel-desc = Изменяет уровень журналирования для указанной пилорамы.
cmd-loglevel-help =
    Использование: {$command} <sawmill> <level>
    sawmill: метка, предваряющая сообщения журнала. Это пилорама, для которой задаётся уровень.
    level: Уровень журнала. Должен совпадать с одним из значений перечисления LogLevel.

cmd-testlog-desc = Записывает тестовый лог в sawmill (приёмник логов).
cmd-testlog-help =
    Использование: {$command} <sawmill> <level> <message>
    sawmill: Метка-префикс для записываемого сообщения.
    level: Уровень логирования. Должен совпадать с одним из значений перечисления LogLevel.
    message: Сообщение для записи. Заключите его в двойные кавычки, если хотите использовать пробелы.

## 'vv' command
cmd-vv-desc = Открывает View Variables (просмотр переменных).
cmd-vv-help = Использование: {$command} <ID сущности|имя интерфейса IoC|имя интерфейса SIoC>

## 'showvelocities' command
cmd-showvelocities-desc = Отображает ваши угловую и линейную скорости.
cmd-showvelocities-help = Использование: {$command}

## 'setinputcontext' command
cmd-setinputcontext-desc = Устанавливает активный контекст ввода.
cmd-setinputcontext-help = Использование: {$command} <контекст>

## 'forall' command
cmd-forall-desc = Выполняет команду для всех сущностей с заданным компонентом.
cmd-forall-help = Использование: {$command} <запрос BQL> do <команда...>

## 'delete' command
cmd-delete-desc = Удаляет сущность с указанным ID.
cmd-delete-help = Использование: {$command} <UID сущности>

# System commands
cmd-showtime-desc = Показывает серверное время.
cmd-showtime-help = Использование: {$command}

cmd-restart-desc = Корректно перезапускает сервер (а не только раунд).
cmd-restart-help = Использование: {$command}

cmd-shutdown-desc = Корректно завершает работу сервера.
cmd-shutdown-help = Использование: {$command} [<Причина>]
cmd-shutdown-hint-1 = Причина

cmd-saveconfig-desc = Сохраняет конфигурацию сервера в файл конфигурации.
cmd-saveconfig-help = Использование: {$command}

cmd-netaudit-desc = Выводит сведения о безопасности NetMsg.
cmd-netaudit-help = Использование: {$command}

# Player commands
cmd-tp-desc = Телепортирует игрока в любую точку раунда.
cmd-tp-help = Использование: {$command} <x> <y> [<mapID>]

cmd-tpto-desc = Телепортирует текущего игрока или указанных игроков/сущности к местоположению первого игрока/сущности.
cmd-tpto-help = Использование: {$command} <имя_пользователя|uid> [имя_пользователя|NetEntity]...
cmd-tpto-destination-hint = назначение (NetEntity или имя пользователя)
cmd-tpto-victim-hint = сущность для телепортации (NetEntity или имя пользователя)
cmd-tpto-parse-error = Не удаётся определить сущность или игрока: {$str}

cmd-listplayers-desc = Выводит список всех подключённых игроков.
cmd-listplayers-help = Использование: {$command}

cmd-kick-desc = Выкидывает подключённого игрока с сервера, разрывая соединение.
cmd-kick-help = Использование: {$command} <ИндексИгрока> [<Причина>]

# Spin command
cmd-spin-desc = Заставляет сущность вращаться. По умолчанию используется родительская сущность прикреплённого игрока.
cmd-spin-help = Использование: {$command} скорость [затухание] [entityUid]

# Localization command
cmd-rldloc-desc = Перезагружает локализацию (клиент и сервер).
cmd-rldloc-help = Использование: {$command}

# Debug entity controls
cmd-spawn-desc = Создаёт сущность указанного типа.
cmd-spawn-help = Использование: {$command} <прототип> | {$command} <прототип> <ID относительной сущности> | {$command} <прототип> <x> <y>
cmd-cspawn-desc = Создаёт клиентскую сущность указанного типа у ваших ног.
cmd-cspawn-help = Использование: {$command} <тип сущности>

cmd-dumpentities-desc = Выгружает список сущностей.
cmd-dumpentities-help =
    Использование: {$command}
    Выгружает список сущностей с их UID и прототипами.

cmd-getcomponentregistration-desc = Выводит информацию о регистрации компонентов.
cmd-getcomponentregistration-help = Использование: {$command} <componentName>

cmd-showrays-desc = Переключает отладочную отрисовку физических лучей. Необходимо указать целое число для <raylifetime>.
cmd-showrays-help = Использование: {$command} <raylifetime>

cmd-disconnect-desc = Немедленно отключиться от сервера и вернуться в главное меню.
cmd-disconnect-help = Использование: {$command}

cmd-entfo-desc = Отображает подробную диагностику сущности.
cmd-entfo-help =
    Использование: {$command} <entityuid>
    UID сущности можно предварить символом 'c', чтобы преобразовать его в UID клиентской сущности.

cmd-fuck-desc = Выбрасывает исключение.
cmd-fuck-help = Использование: {$command}

cmd-showpos-desc = Показывает позицию всех сущностей на экране.
cmd-showpos-help = Использование: {$command}

cmd-showrot-desc = Показывает поворот всех сущностей на экране.
cmd-showrot-help = Использование: {$command}

cmd-showvel-desc = Показывает локальную скорость всех сущностей на экране.
cmd-showvel-help = Использование: {$command}

cmd-showangvel-desc = Показывает угловую скорость всех сущностей на экране.
cmd-showangvel-help = Использование: {$command}

cmd-sggcell-desc = Выводит список сущностей в ячейке сетки привязки.
cmd-sggcell-help = Использование: {$command} <gridID> <vector2i>\nПараметр vector2i задаётся в формате x<int>,y<int>.

cmd-overrideplayername-desc = Изменяет имя, используемое при попытке подключения к серверу.
cmd-overrideplayername-help = Использование: {$command} <name>

cmd-showanchored-desc = Показывает закреплённые сущности на указанном тайле.
cmd-showanchored-help = Использование: {$command}

cmd-dmetamem-desc = Выводит члены типа в формате, подходящем для файла конфигурации песочницы.
cmd-dmetamem-help = Использование: {$command} <type>

cmd-launchauth-desc = Загружает токены аутентификации из данных лаунчера для упрощения тестирования живых серверов.
cmd-launchauth-help = Использование: {$command} <account name>

cmd-lightbb-desc = Переключает отображение ограничивающих рамок источников света.
cmd-lightbb-help = Использование: {$command}

cmd-monitorinfo-desc = Отображает информацию мониторинга.
cmd-monitorinfo-help = Использование: {$command} <id>

cmd-setmonitor-desc = Установить монитор.
cmd-setmonitor-help = Использование: {$command} <id>

cmd-physics-desc = Показывает отладочное наложение физики. Аргумент задаёт тип наложения.
cmd-physics-help = Использование: {$command} <aabbs / com / contactnormals / contactpoints / distance / joints / shapeinfo / shapes>

cmd-hardquit-desc = Мгновенно завершает работу клиента игры.
cmd-hardquit-help =
    Использование: {$command}
    Мгновенно завершает клиент игры, не оставляя следов. Серверу даже «до свидания» не скажет.

cmd-quit-desc = Корректно завершает работу клиента игры.
cmd-quit-help =
    Использование: {$command}
    Корректно завершает клиент игры, уведомляя подключённый сервер и всё такое.

cmd-csi-desc = Открывает интерактивную консоль C#.
cmd-csi-help = Использование: {$command}

cmd-scsi-desc = Открывает интерактивную консоль C# на сервере.
cmd-scsi-help = Использование: {$command}

cmd-watch-desc = Открывает окно отслеживания переменных.
cmd-watch-help = Использование: {$command}

cmd-showspritebb-desc = Переключает отображение границ спрайтов.
cmd-showspritebb-help = Использование: {$command}

cmd-togglelookup-desc = Показывает / скрывает границы entitylookup с помощью оверлея.
cmd-togglelookup-help = Использование: {$command}

cmd-net_entityreport-desc = Переключает панель отчёта о сетевых сущностях.
cmd-net_entityreport-help = Использование: {$command}

cmd-net_refresh-desc = Запрашивает полное состояние сервера.
cmd-net_refresh-help = Использование: {$command}

cmd-net_graph-desc = Переключает панель сетевой статистики.
cmd-net_graph-help = Использование: {$command}

cmd-net_watchent-desc = Выводит в консоль все сетевые обновления для EntityId.
cmd-net_watchent-help = Использование: {$command} <0|EntityUid>

cmd-net_draw_interp-desc = Переключает отладочную отрисовку сетевой интерполяции.
cmd-net_draw_interp-help = Использование: {$command} <0|EntityUid>

cmd-vram-desc = Отображает статистику использования видеопамяти игрой.
cmd-vram-help = Использование: {$command}

cmd-showislands-desc = Показывает текущие физические тела, входящие в каждый физический остров.
cmd-showislands-help = Использование: {$command}

cmd-showgridnodes-desc = Показывает узлы, используемые для разделения сетки.
cmd-showgridnodes-help = Использование: {$command}

cmd-profsnap-desc = Создаёт снимок профилирования.
cmd-profsnap-help = Использование: {$command}

cmd-devwindow-desc = Окно разработчика.
cmd-devwindow-help = Использование: {$command}

cmd-scene-desc = Немедленно переключает сцену/состояние интерфейса.
cmd-scene-help = Использование: {$command} <className>

cmd-szr_stats-desc = Выводит статистику сериализатора.
cmd-szr_stats-help = Использование: {$command}

cmd-hwid-desc = Возвращает текущий HWID (HardWare ID).
cmd-hwid-help = Использование: {$command}

cmd-vvread-desc = Получить значение по пути с помощью VV (просмотра переменных).
cmd-vvread-help = Использование: {$command} <путь>

cmd-vvwrite-desc = Изменить значение по пути с помощью VV (просмотра переменных).
cmd-vvwrite-help = Использование: {$command} <путь>

cmd-vvinvoke-desc = Вызвать метод по пути с аргументами с помощью VV.
cmd-vvinvoke-help = Использование: {$command} <путь> [аргументы...]

cmd-dump_dependency_injectors-desc = Вывести кэш инжектора зависимостей IoCManager.
cmd-dump_dependency_injectors-help = Использование: {$command}
cmd-dump_dependency_injectors-total-count = Всего: { $total }

cmd-dump_netserializer_type_map-desc = Вывести карту типов NetSerializer и хэш сериализатора.
cmd-dump_netserializer_type_map-help = Использование: {$command}

cmd-hub_advertise_now-desc = Немедленно отправить объявление на мастер-сервер хаба.
cmd-hub_advertise_now-help = Использование: {$command}

cmd-echo-desc = Вывести аргументы обратно в консоль.
cmd-echo-help = Использование: {$command} "<сообщение>"

## 'vfs_ls' command
cmd-vfs_ls-desc = Выводит содержимое каталога в VFS.
cmd-vfs_ls-help =
    Использование: {$command} <путь>
    Пример:
    vfs_list /Assemblies

cmd-vfs_ls-err-args = Требуется ровно 1 аргумент.
cmd-vfs_ls-hint-path = <путь>

cmd-reloadtiletextures-desc = Перезагружает атлас текстур тайлов, позволяя горячую перезагрузку спрайтов тайлов.
cmd-reloadtiletextures-help = Использование: {$command}

cmd-audio_length-desc = Показывает длительность аудиофайла
cmd-audio_length-help = Использование: {$command} { cmd-audio_length-arg-file-name }
cmd-audio_length-arg-file-name = <имя файла>

## PVS
cmd-pvs-override-info-desc = Выводит информацию о переопределениях PVS, связанных с сущностью.
cmd-pvs-override-info-empty = У сущности {$nuid} нет переопределений PVS.
cmd-pvs-override-info-global = У сущности {$nuid} есть глобальное переопределение.
cmd-pvs-override-info-clients = У сущности {$nuid} есть переопределение сессии. Клиенты: {$clients}.

cmd-localization_set_culture-desc = Устанавливает DefaultCulture для клиентского LocalizationManager.
cmd-localization_set_culture-help = Использование: {$command} <cultureName>
cmd-localization_set_culture-culture-name = <название культуры>
cmd-localization_set_culture-changed = Локализация изменена на { $code } ({ $nativeName } / { $englishName })

cmd-addmap-hint-2 = runMapInit [true / false]
