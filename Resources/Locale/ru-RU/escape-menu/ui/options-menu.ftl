## General stuff

ui-options-title = Настройки игры
ui-options-tab-accessibility = Доступность
ui-options-tab-admin = Админ
ui-options-tab-graphics = Графика
ui-options-tab-controls = Управление
ui-options-tab-audio = Звук
ui-options-tab-network = Сеть
ui-options-tab-misc = Общие

ui-options-apply = Сохранить и применить
ui-options-reset-all = Сбросить изменения
ui-options-default = Сбросить по умолчанию

ui-options-value-percent = { TOSTRING($value, "P0") }

# Misc/General menu

ui-options-discordrich = Включить Discord Rich Presence
ui-options-general-ui-style = Стиль интерфейса
ui-options-general-discord = Discord
ui-options-general-cursor = Курсор
ui-options-general-speech = Речь
ui-options-general-storage = Хранилище
ui-options-general-accessibility = Доступность

## Audio menu

ui-options-master-volume = Общая громкость:
ui-options-midi-volume = Громкость MIDI (инструментов):
ui-options-ambient-music-volume = Громкость фоновой музыки:
ui-options-ambience-volume = Громкость звуков окружения:
ui-options-lobby-volume = Громкость лобби и конца раунда:
ui-options-interface-volume = Громкость интерфейса:
ui-options-ambience-max-sounds = Одновременных звуков окружения:
ui-options-lobby-music = Музыка лобби и конца раунда
ui-options-restart-sounds = Звуки перезапуска раунда
ui-options-event-music = Музыка событий
ui-options-admin-sounds = Воспроизводить звуки администрации
ui-options-bwoink-sound = Воспроизводить звук уведомления AHelp
ui-options-mute-unfocused = Отключать звук при потере фокуса окна
ui-options-audio-device = Устройство вывода:
ui-options-audio-device-default = Системное по умолчанию
ui-options-audio-hrtf = Включить обработку звука HRTF (требуется перезапуск)
ui-options-volume-label = Громкость

## Graphics menu

ui-options-display-label = Экран
ui-options-quality-label = Качество
ui-options-misc-label = Разное
ui-options-interface-label = Интерфейс


ui-options-auto-fill-highlights = Автоматически заполнять список подсветки на основе имени и должности вашего персонажа
ui-options-highlights-color = Цвет подсветки:
ui-options-highlights-color-example = Это подсвеченный текст.
ui-options-show-held-item = Показывать предмет в руке рядом с курсором
ui-options-show-combat-mode-indicators = Показывать индикаторы боевого режима у курсора
ui-options-opaque-storage-window = Непрозрачное окно хранилища
ui-options-show-ooc-patron-color = Показывать цвет Patreon в OOC
ui-options-show-looc-on-head = Показывать LOOC-чат над головой персонажа
ui-options-fancy-speech = Показывать имена в речевых пузырях
ui-options-fancy-name-background = Добавлять фон к именам в речевых пузырях
ui-options-vsync = Вертикальная синхронизация
ui-options-max-fps = Максимум FPS:
ui-options-max-fps-display-rate = Частота обновления
ui-options-max-fps-tooltip = Максимальная частота кадров клиента. Установите 0, чтобы снять ограничение. Не действует при включённой вертикальной синхронизации.
ui-options-fullscreen = Полноэкранный режим
ui-options-lighting-label = Качество освещения:
ui-options-lighting-very-low = Очень низкое
ui-options-lighting-low = Низкое
ui-options-lighting-medium = Среднее
ui-options-lighting-high = Высокое
ui-options-scale-label = Масштаб интерфейса:
ui-options-scale-auto = Автоматически ({ TOSTRING($scale, "P0") })
ui-options-scale-75 = 75%
ui-options-scale-100 = 100%
ui-options-scale-125 = 125%
ui-options-scale-150 = 150%
ui-options-scale-175 = 175%
ui-options-scale-200 = 200%
ui-options-hud-theme = Тема HUD:
ui-options-hud-theme-default = По умолчанию
ui-options-hud-theme-plasmafire = Плазменный пожар
ui-options-hud-theme-slimecore = Слаймкор
ui-options-hud-theme-clockwork = Часовой механизм
ui-options-hud-theme-retro = Ретро
ui-options-hud-theme-minimalist = Минимализм
ui-options-hud-theme-ashen = Пепельный
ui-options-hud-theme-trasen = Трасен-Нокс
ui-options-hud-layout-default = По умолчанию
ui-options-hud-layout-separated = Раздельный
ui-options-vp-stretch = Растягивать область просмотра по размеру окна игры
ui-options-vp-scale = Фиксированный масштаб области просмотра:
ui-options-vp-scale-value = x{ $scale }
ui-options-vp-integer-scaling = Предпочитать целочисленное масштабирование (может вызвать чёрные полосы/обрезку)
ui-options-vp-integer-scaling-tooltip =
    Если эта опция включена, область просмотра будет масштабироваться на целое значение
    при определённых разрешениях. Это даёт чёткие текстуры, но зачастую
    означает появление чёрных полос сверху/снизу экрана или то, что часть
    области просмотра остаётся невидимой.
ui-options-filter-label = Фильтр масштабирования:
ui-options-filter-nearest = Ближайший (без сглаживания)
ui-options-filter-bilinear = Билинейный (со сглаживанием)
ui-options-vp-vertical-fit = Подгонка области просмотра по вертикали
ui-options-vp-vertical-fit-tooltip =
    Если включено, основная область просмотра при подгонке под экран
    полностью игнорирует горизонтальную ось. Если ваш экран меньше области
    просмотра, это приведёт к обрезке области просмотра по горизонтали.
ui-options-vp-low-res = Область просмотра низкого разрешения
ui-options-parallax-low-quality = Параллакс низкого качества (фон)
ui-options-ambient-occlusion = Показывать затенение окружения
ui-options-fps-counter = Показывать счётчик FPS
ui-options-vp-width = Ширина области просмотра:
ui-options-hud-layout = Раскладка интерфейса:
ui-options-sharpness = Резкость:

## Controls menu

ui-options-hold-to-attack-melee = Удерживать для атаки (ближний бой)
ui-options-hold-to-attack-ranged = Удерживать для атаки (дальний бой)

ui-options-binds-reset-all = Сбросить ВСЕ привязки клавиш
ui-options-binds-explanation = Нажмите, чтобы изменить привязку; ПКМ — чтобы очистить
ui-options-unbound = Не назначено
ui-options-bind-reset = Сбросить
ui-options-key-prompt = Нажмите клавишу...

ui-options-header-movement = Движение
ui-options-header-camera = Камера
ui-options-header-interaction-basic = Базовое взаимодействие
ui-options-header-interaction-adv = Расширенное взаимодействие
ui-options-header-ui = Пользовательский интерфейс
ui-options-header-misc = Разное
ui-options-header-hotbar = Панель быстрого доступа
ui-options-header-shuttle = Шаттл
ui-options-header-map-editor = Редактор карт
ui-options-header-dev = Разработка
ui-options-header-general = Общие
ui-options-header-text-cursor = Текстовый курсор
ui-options-header-text-cursor-select = Выделение текста
ui-options-header-text-edit = Редактирование текста
ui-options-header-text-chat = Чат
ui-options-header-text-other = Прочий ввод текста

ui-options-hotkey-keymap = Использовать клавиши US QWERTY
ui-options-hotkey-toggle-walk = Переключить ходьбу

ui-options-function-move-up = Движение вверх
ui-options-function-move-left = Движение влево
ui-options-function-move-down = Движение вниз
ui-options-function-move-right = Движение вправо
ui-options-function-walk = Ходьба
ui-options-function-toggle-knockdown = Переключить ползание

ui-options-function-camera-rotate-left = Повернуть влево
ui-options-function-camera-rotate-right = Повернуть вправо
ui-options-function-camera-reset = Сброс
ui-options-function-zoom-in = Приблизить
ui-options-function-zoom-out = Отдалить
ui-options-function-reset-zoom = Сбросить масштаб

ui-options-function-use = Использовать
ui-options-function-use-secondary = Вторичное использование
ui-options-function-alt-use = Альтернативное использование
ui-options-function-wide-attack = Широкий удар
ui-options-function-activate-item-in-hand = Активировать предмет в руке
ui-options-function-alt-activate-item-in-hand = Альтернативная активация предмета в руке
ui-options-function-activate-item-in-world = Активировать предмет в мире
ui-options-function-alt-activate-item-in-world = Альтернативная активация предмета в мире
ui-options-function-drop = Выбросить предмет
ui-options-function-examine-entity = Осмотреть
ui-options-function-swap-hands = Сменить руку
ui-options-function-swap-hands-reverse = Сменить руку (в обратную сторону)
ui-options-function-move-stored-item = Переместить предмет в хранилище
ui-options-function-rotate-stored-item = Повернуть предмет в хранилище
ui-options-function-save-item-location = Сохранить положение предмета
ui-options-static-storage-ui = Закрепить окно хранилища за панелью быстрого доступа

ui-options-function-smart-equip-backpack = Умная экипировка в рюкзак
ui-options-function-smart-equip-belt = Умное экипирование в пояс
ui-options-function-smart-equip-suit-storage = Умное экипирование в хранилище костюма
ui-options-function-smart-equip-pocket1 = Умное экипирование в карман 1
ui-options-function-smart-equip-pocket2 = Умное экипирование в карман 2
ui-options-function-open-backpack = Открыть рюкзак
ui-options-function-open-belt = Открыть пояс
ui-options-function-throw-item-in-hand = Бросить предмет
ui-options-function-try-pull-object = Тянуть объект
ui-options-function-move-pulled-object = Двигать перетаскиваемый объект
ui-options-function-release-pulled-object = Отпустить перетаскиваемый объект
ui-options-function-point = Указать на место
ui-options-function-rotate-object-clockwise = Повернуть по часовой стрелке
ui-options-function-rotate-object-counterclockwise = Повернуть против часовой стрелки
ui-options-function-flip-object = Перевернуть

ui-options-function-focus-chat-input-window = Фокус на чате
ui-options-function-focus-local-chat-window = Фокус на чат (IC)
ui-options-function-focus-emote = Фокус на чат (эмоции)
ui-options-function-focus-whisper-chat-window = Фокус на чат (шёпот)
ui-options-function-focus-radio-window = Фокус на чат (рация)
ui-options-function-focus-looc-window = Фокус на чат (LOOC)
ui-options-function-focus-ooc-window = Фокус на чат (OOC)
ui-options-function-focus-admin-chat-window = Фокус на чат (админ)
ui-options-function-focus-dead-chat-window = Фокус на чат (мёртвые)
ui-options-function-focus-console-chat-window = Фокус на чат (консоль)
ui-options-function-cycle-chat-channel-forward = Переключить канал (вперёд)
ui-options-function-cycle-chat-channel-backward = Переключить канал (назад)
ui-options-function-open-character-menu = Открыть меню персонажа
ui-options-function-open-context-menu = Открыть контекстное меню
ui-options-function-open-crafting-menu = Открыть меню крафта
ui-options-function-open-inventory-menu = Открыть инвентарь
ui-options-function-open-a-help = Открыть помощь администрации
ui-options-function-open-abilities-menu = Открыть меню действий
ui-options-function-open-emotes-menu = Открыть меню эмоций
ui-options-function-toggle-round-end-summary-window = Переключить окно итогов раунда
ui-options-function-open-entity-spawn-window = Открыть меню спавна сущностей
ui-options-function-open-sandbox-window = Открыть меню песочницы
ui-options-function-open-tile-spawn-window = Открыть меню спавна тайлов
ui-options-function-open-decal-spawn-window = Открыть меню спавна декалей
ui-options-function-open-admin-menu = Открыть меню администратора
ui-options-function-open-guidebook = Открыть руководство
ui-options-function-window-close-all = Закрыть все окна
ui-options-function-window-close-recent = Закрыть последнее окно
ui-options-function-show-escape-menu = Переключить игровое меню
ui-options-function-escape-context = Закрыть последнее окно или переключить игровое меню

ui-options-function-take-screenshot = Сделать скриншот
ui-options-function-take-screenshot-no-ui = Сделать скриншот (без интерфейса)
ui-options-function-toggle-fullscreen = Переключить полноэкранный режим

ui-options-function-editor-place-object = Разместить объект
ui-options-function-editor-cancel-place = Отменить размещение
ui-options-function-editor-grid-place = Разместить по сетке
ui-options-function-editor-line-place = Разместить линию
ui-options-function-editor-rotate-object = Повернуть
ui-options-function-editor-flip-object = Отразить
ui-options-function-editor-copy-object = Копировать

ui-options-function-show-debug-console = Открыть консоль
ui-options-function-show-debug-monitors = Показать отладочные мониторы
ui-options-function-inspect-entity = Инспектировать сущность
ui-options-function-inspect-entity-tooltip = Открыть окно ViewVariables для сущности, на которую в данный момент наведён курсор мыши.
ui-options-function-inspect-server-component = Инспектировать серверный компонент
ui-options-function-inspect-server-component-tooltip = Открыть окно ViewVariables с серверным компонентом, заданным командой "quickinspect", для сущности, на которую в данный момент наведён курсор мыши.
ui-options-function-inspect-client-component = Просмотреть клиентский компонент
ui-options-function-inspect-client-component-tooltip = Открыть окно ViewVariables с клиентским компонентом, заданным командой "quickinspect", для сущности, на которую в данный момент наведён курсор мыши.
ui-options-function-hide-ui = Скрыть интерфейс

ui-options-function-hotbar1 = Слот хотбара 1
ui-options-function-hotbar2 = Слот хотбара 2
ui-options-function-hotbar3 = Слот хотбара 3
ui-options-function-hotbar4 = Слот хотбара 4
ui-options-function-hotbar5 = Слот хотбара 5
ui-options-function-hotbar6 = Слот хотбара 6
ui-options-function-hotbar7 = Слот хотбара 7
ui-options-function-hotbar8 = Слот хотбара 8
ui-options-function-hotbar9 = Слот хотбара 9
ui-options-function-hotbar0 = Слот хотбара 0
ui-options-function-hotbar-shift1 = Слот хотбара Shift+1
ui-options-function-hotbar-shift2 = Слот хотбара Shift+2
ui-options-function-hotbar-shift3 = Слот быстрого доступа Shift+3
ui-options-function-hotbar-shift4 = Слот быстрого доступа Shift+4
ui-options-function-hotbar-shift5 = Слот быстрого доступа Shift+5
ui-options-function-hotbar-shift6 = Слот быстрого доступа Shift+6
ui-options-function-hotbar-shift7 = Слот быстрого доступа Shift+7
ui-options-function-hotbar-shift8 = Слот быстрого доступа Shift+8
ui-options-function-hotbar-shift9 = Слот быстрого доступа Shift+9
ui-options-function-hotbar-shift0 = Слот быстрого доступа Shift+0
ui-options-function-loadout1 = Набор быстрого доступа 1
ui-options-function-loadout2 = Набор быстрого доступа 2
ui-options-function-loadout3 = Набор быстрого доступа 3
ui-options-function-loadout4 = Набор быстрого доступа 4
ui-options-function-loadout5 = Набор быстрого доступа 5
ui-options-function-loadout6 = Набор быстрого доступа 6
ui-options-function-loadout7 = Набор быстрого доступа 7
ui-options-function-loadout8 = Быстрый слот 8
ui-options-function-loadout9 = Быстрый слот 9
ui-options-function-loadout0 = Быстрый слот 0
ui-options-function-loadoutshift1 = Быстрый слот Shift+1
ui-options-function-loadoutshift2 = Быстрый слот Shift+2
ui-options-function-loadoutshift3 = Быстрый слот Shift+3
ui-options-function-loadoutshift4 = Быстрый слот Shift+4
ui-options-function-loadoutshift5 = Быстрый слот Shift+5
ui-options-function-loadoutshift6 = Быстрый слот Shift+6
ui-options-function-loadoutshift7 = Быстрый слот Shift+7
ui-options-function-loadoutshift8 = Быстрый слот Shift+8
ui-options-function-loadoutshift9 = Быстрый слот Shift+9
ui-options-function-loadoutshift0 = Быстрый слот Shift+0

ui-options-function-shuttle-strafe-up = Стрейф вверх
ui-options-function-shuttle-strafe-right = Стрейф вправо
ui-options-function-shuttle-strafe-left = Стрейф влево
ui-options-function-shuttle-strafe-down = Стрейф вниз
ui-options-function-shuttle-rotate-left = Поворот влево
ui-options-function-shuttle-rotate-right = Поворот вправо
ui-options-function-shuttle-brake = Тормоз

ui-options-function-text-cursor-left = Переместить курсор влево
ui-options-function-text-cursor-right = Переместить курсор вправо
ui-options-function-text-cursor-up = Переместить курсор вверх
ui-options-function-text-cursor-down = Переместить курсор вниз
ui-options-function-text-cursor-word-left = Переместить курсор на слово влево
ui-options-function-text-cursor-word-right = Переместить курсор на слово вправо
ui-options-function-text-cursor-begin = Переместить курсор в начало
ui-options-function-text-cursor-end = Переместить курсор в конец
ui-options-function-text-cursor-select = Выделить текст
ui-options-function-text-cursor-select-left = Расширить выделение влево
ui-options-function-text-cursor-select-right = Расширить выделение вправо
ui-options-function-text-cursor-select-up = Расширить выделение вверх
ui-options-function-text-cursor-select-down = Расширить выделение вниз
ui-options-function-text-cursor-select-word-left = Расширить выделение влево по слову
ui-options-function-text-cursor-select-word-right = Расширить выделение вправо по слову
ui-options-function-text-cursor-select-begin = Расширить выделение до начала
ui-options-function-text-cursor-select-end = Расширить выделение до конца
ui-options-function-text-backspace = Удалить символ назад
ui-options-function-text-delete = Удалить символ вперёд
ui-options-function-text-word-backspace = Удалить слово назад
ui-options-function-text-word-delete = Удалить слово вперёд
ui-options-function-text-newline = Новая строка
ui-options-function-text-submit = Отправить
ui-options-function-multiline-text-submit = Отправить многострочный текст
ui-options-function-text-select-all = Выделить всё
ui-options-function-text-copy = Копировать
ui-options-function-text-cut = Вырезать
ui-options-function-text-paste = Вставить
ui-options-function-text-history-prev = Предыдущее из истории
ui-options-function-text-history-next = Следующее из истории
ui-options-function-text-release-focus = Снять фокус
ui-options-function-text-scroll-to-bottom = Прокрутить вниз
ui-options-function-text-tab-complete = Автодополнение по Tab
ui-options-function-text-complete-next = Следующее дополнение
ui-options-function-text-complete-prev = Предыдущее дополнение

## Network menu

ui-options-net-predict = Клиентское предсказание

ui-options-net-interp-ratio = Размер буфера состояний
ui-options-net-interp-ratio-tooltip =
    Увеличение этого значения, как правило, повышает устойчивость игры
    к потере пакетов от сервера к клиенту, однако при этом
    фактически немного возрастает задержка и клиенту требуется
    предсказывать больше будущих тиков.

ui-options-net-predict-tick-bias = Смещение тика предсказания
ui-options-net-predict-tick-bias-tooltip =
    Увеличение этого значения, как правило, повышает устойчивость игры
    к потере пакетов от клиента к серверу, однако при этом
    фактически немного возрастает задержка и клиенту требуется
    предсказывать больше будущих тиков.

ui-options-net-pvs-spawn = Бюджет спавна сущностей PVS
ui-options-net-pvs-spawn-tooltip =
    Ограничивает скорость, с которой сервер отправляет клиенту
    новые заспавненные сущности. Снижение может уменьшить
    подёргивания из-за спавна сущностей, но приведёт к постепенному появлению объектов.

ui-options-net-pvs-entry = Бюджет сущностей PVS
ui-options-net-pvs-entry-tooltip =
    Ограничивает скорость, с которой сервер отправляет клиенту
    новые видимые сущности. Снижение может уменьшить
    подёргивания, но приведёт к постепенному появлению объектов.

ui-options-net-pvs-leave = Скорость открепления PVS
ui-options-net-pvs-leave-tooltip =
    Ограничивает скорость, с которой клиент удаляет
    сущности вне поля зрения. Снижение может уменьшить
    подёргивания при ходьбе, но иногда
    приводит к рассинхрону предсказаний и другим проблемам.

## Toggle window console command
cmd-options-desc = Открывает меню настроек, при необходимости — с выбранной вкладкой.
cmd-options-help = Использование: options [вкладка]

## Accessibility menu

ui-options-accessibility-header-reduced-motion = Уменьшенное движение
ui-options-accessibility-header-visuals = Визуальные эффекты
ui-options-accessibility-header-content = Контент

ui-options-enable-color-name = Добавлять цвета к именам персонажей
ui-options-colorblind-friendly = Режим для дальтоников

ui-options-reduced-motion = Уменьшить общие визуальные эффекты
ui-options-reduced-motion-tooltip = Включите, чтобы отображать альтернативные спрайты с уменьшенным движением для некоторых предметов.

# accessibility option tooltips taken from CVar summary blocks.

ui-options-disable-ai-static = Помехи камеры ИИ
ui-options-disable-ai-static-tooltip = Заменяет эффект помех камеры ИИ на простой градиент.
ui-options-disable-blurry-vision = Размытое зрение
ui-options-disable-blurry-vision-tooltip = Заменяет движение в шейдере размытия на статичный эффект.
ui-options-disable-drunk-overlay = Эффект опьянения
ui-options-disable-drunk-overlay-tooltip = Заменяет движение в шейдере опьянения на статичное смещение.
ui-options-disable-flash-effect = Вспышка
ui-options-disable-flash-effect-tooltip = Заменяет эффект «вспышки» на менее интенсивное движение.
ui-options-disable-heat-distortion = Тепловое искажение
ui-options-disable-heat-distortion-tooltip = Снижает движение в шейдере теплового искажения.
ui-options-disable-nv-noise = Эффект ночного зрения
ui-options-disable-nv-noise-tooltip = Отключает эффект шума в наложении ночного зрения.
ui-options-disable-rainbow-overlay = Радужный эффект
ui-options-disable-rainbow-overlay-tooltip = Заменяет движение в шейдере радужного наложения на статичное смещение.
ui-options-disable-singulo-warp = Сингулярность
ui-options-disable-singulo-warp-tooltip = Отключает эффект искажения экрана от сингулярности.

ui-options-screen-shake-intensity = Интенсивность тряски экрана

ui-options-chat-window-opacity = Непрозрачность окна чата
ui-options-speech-bubble-text-opacity = Непрозрачность текста речевого пузыря
ui-options-speech-bubble-speaker-opacity = Непрозрачность имени говорящего в речевом пузыре
ui-options-speech-bubble-background-opacity = Непрозрачность фона речевого пузыря
ui-options-chat-preview = Показывать пузыри предпросмотра чата при наборе текста
ui-options-preview-bubble-background-opacity = Непрозрачность фона пузыря предпросмотра
ui-options-vacuum-overlay-intensity = Интенсивность оверлея вакуума

ui-options-censor-nudity = Цензурировать наготу персонажа

## Admin menu

ui-options-admin-player-panel = Список игроков в админ-меню

ui-options-admin-player-tab-symbol-setting = Символы антагонистов в колонке персонажа
ui-options-admin-player-tab-symbol-setting-off = Без символа антагониста
ui-options-admin-player-tab-symbol-setting-basic = Показывать стандартный символ антагониста
ui-options-admin-player-tab-symbol-setting-specific = Показывать конкретный символ антагониста

ui-options-admin-player-tab-role-setting = Настройки отображения ролей
ui-options-admin-player-tab-role-setting-roletype = Показывать тип роли
ui-options-admin-player-tab-role-setting-subtype = Показывать подтип
ui-options-admin-player-tab-role-setting-roletypesubtype = Показывать тип и подтип роли
ui-options-admin-player-tab-role-setting-subtyperoletype = Показывать подтип и тип роли

ui-options-admin-player-tab-color-setting = Настройки цветов
ui-options-admin-player-tab-color-setting-off = Ненавижу цвета
ui-options-admin-player-tab-color-setting-character = Раскрашивать имена антагонистов
ui-options-admin-player-tab-color-setting-roletype = Раскрашивать все типы ролей
ui-options-admin-player-tab-color-setting-both = Раскрашивать и то, и другое

ui-options-admin-overlay-title = Оверлей администратора

ui-options-admin-overlay-antag-format = Стиль метки антагониста
ui-options-admin-overlay-antag-format-binary = Показывать статус антагониста
ui-options-admin-overlay-antag-format-roletype = Показывать тип роли
ui-options-admin-overlay-antag-format-subtype = Показывать подтип

ui-options-admin-overlay-antag-symbol = Стиль символа антагониста
ui-options-admin-overlay-antag-symbol-off = Без символа антагониста
ui-options-admin-overlay-antag-symbol-basic = Показывать стандартный символ антагониста
ui-options-admin-overlay-antag-symbol-specific = Показывать конкретный символ антагониста

ui-options-admin-enable-overlay-playtime = Показывать наигранное время
ui-options-admin-enable-overlay-starting-job = Показывать стартовую должность
ui-options-admin-overlay-merge-distance = Дистанция объединения стопок
ui-options-admin-overlay-ghost-fade-distance = Дальность затухания оверлея призраков от курсора
ui-options-admin-overlay-ghost-hide-distance = Дальность скрытия оверлея призраков от курсора

ui-options-admin-strip-overlay-title = Оверлей раздевания
ui-options-admin-strip-overlay-setting = Показывать оверлей раздевания по умолчанию
