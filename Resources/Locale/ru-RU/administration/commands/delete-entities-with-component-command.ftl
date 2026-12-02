delete-entities-with-component-command-description = Удаляет сущности с указанными компонентами.
delete-entities-with-component-command-help-text =
    Использование: deleteewc <имяКомпонента_1> <имяКомпонента_2> ... <имяКомпонента_n>
    Удаляет все сущности с указанными компонентами.
delete-entities-with-component-command-deleted-components = { $count ->
        [one] Удалена {$count} сущность
        [few] Удалено {$count} сущности
        [many] Удалено {$count} сущностей
       *[other] Удалено {$count} сущностей
    }
