lathe-menu-title = Меню станка
lathe-menu-queue = Очередь
lathe-menu-server-list = Список серверов
lathe-menu-sync = Синхронизация
lathe-menu-search-designs = Поиск чертежей
lathe-menu-category-all = Все
lathe-menu-search-filter = Фильтр:
lathe-menu-amount = Количество:
lathe-menu-recipe-count = { $count ->
        [one] {$count} рецепт
        [few] {$count} рецепта
        [many] {$count} рецептов
       *[other] {$count} рецепта
    }
lathe-menu-reagent-slot-examine = Сбоку есть слот для мензурки.
lathe-reagent-dispense-no-container = Жидкость выливается на пол! Источник — {$name}.
lathe-menu-result-reagent-display = {$reagent} ({$amount} ед.)
lathe-menu-material-display = {$material} ({$amount})
lathe-menu-tooltip-display = {$material}: {$amount}
lathe-menu-description-display = [italic]{$description}[/italic]
lathe-menu-material-amount = {NATURALFIXED($amount, 2)} {$unit}
lathe-menu-material-amount-missing = { $amount ->
        [1] {$material}: {NATURALFIXED($amount, 2)} {$unit} ([color=red]не хватает {NATURALFIXED($missingAmount, 2)} {$unit}[/color])
       *[other] {$material}: {NATURALFIXED($amount, 2)} {$unit} ([color=red]не хватает {NATURALFIXED($missingAmount, 2)} {$unit}[/color])
    }
lathe-menu-no-materials-message = Материалы не загружены.
lathe-menu-silo-linked-message = Силос подключён
lathe-menu-fabricating-message = Изготовление...
lathe-menu-materials-title = Материалы
lathe-menu-queue-title = Очередь производства
lathe-menu-delete-fabricating-tooltip = Отменить печать текущего предмета.
lathe-menu-delete-item-tooltip = Отменить печать этой партии.
lathe-menu-move-up-tooltip = Переместить эту партию вперёд в очереди.
lathe-menu-move-down-tooltip = Переместить эту партию назад в очереди.
lathe-menu-item-single = {$index}. {$name}
lathe-menu-item-batch = {$index}. {$name} ({$printed}/{$total})
