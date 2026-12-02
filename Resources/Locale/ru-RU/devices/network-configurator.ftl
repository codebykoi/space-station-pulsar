# Popups

network-configurator-device-saved = Сетевое устройство {$device} с адресом {$address} успешно сохранено!
network-configurator-device-failed = Не удалось сохранить сетевое устройство {$device}! Адрес не назначен!
network-configurator-too-many-devices = На этом устройстве сохранено слишком много устройств!
network-configurator-update-ok = Хранилище устройств обновлено.
network-configurator-device-already-saved = Сетевое устройство: {$device} уже сохранено.
network-configurator-device-access-denied = Доступ запрещён!
network-configurator-link-mode-started = Начата привязка устройства: {$device}
network-configurator-link-mode-stopped = Привязка остановлена.
network-configurator-mode-link = Привязка
network-configurator-mode-list = Список
network-configurator-switched-mode = Режим переключён на: {$mode}

# Verbs
network-configurator-save-device = Сохранить устройство
network-configurator-configure = Настроить
network-configurator-switch-mode = Переключить режим
network-configurator-link-defaults = Привязать стандартные
network-configurator-start-link = Начать связывание
network-configurator-link = Связать

# ui
network-configurator-title-saved-devices = Сохранённые устройства
network-configurator-title-device-configuration = Конфигурация устройства
network-configurator-ui-clear-button = Очистить
network-configurator-ui-count-label = { $count ->
        [one] {$count} устройство
        [few] {$count} устройства
        [many] {$count} устройств
       *[other] {$count} устройства
    }

network-configurator-text-set = Установить
network-configurator-text-add = Добавить
network-configurator-text-clear = Очистить
network-configurator-text-copy = Копировать
network-configurator-text-show = Показать

# tooltips
network-configurator-tooltip-set = Задаёт список устройств цели
network-configurator-tooltip-add = Добавляет в список устройств цели
network-configurator-tooltip-edit = Редактировать список устройств цели
network-configurator-tooltip-clear = Очистить список устройств цели
network-configurator-tooltip-copy = Скопировать список устройств цели в инструмент в руке
network-configurator-tooltip-show = Показать голографическую визуализацию списка устройств цели

# examine
network-configurator-examine-mode-link = [color=red]Связь[/color]
network-configurator-examine-mode-list = [color=green]Список[/color]
network-configurator-examine-current-mode = Текущий режим: {$mode}
network-configurator-examine-switch-modes = Нажмите {$key} для смены режима

# item status
network-configurator-item-status-label =
    Режим: {$mode}
    Переключение: {$keybinding}

# command
cmd-clearnetworklinkoverlays-desc = Очистить все оверлеи сетевых связей.
cmd-clearnetworklinkoverlays-help = Использование: clearnetworklinkoverlays
