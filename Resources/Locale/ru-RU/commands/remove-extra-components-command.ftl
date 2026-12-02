cmd-removeextracomponents-desc = Удаляет все компоненты у всех сущностей с указанным id, если этого компонента нет в их прототипе.\nЕсли id не указан, команда применяется ко всем сущностям.
cmd-removeextracomponents-help = removeextracomponents / removeextracomponents <id сущности>
cmd-removeextracomponents-invalid-prototype-id = Не удалось найти прототип сущности с id {$id}.
cmd-removeextracomponents-success = { $count ->
        [one] Удалён {$count} компонент
        [few] Удалено {$count} компонента
        *[other] Удалено {$count} компонентов
    } ({$entities}),
cmd-removeextracomponents-success-with-id = { $count ->
        [one] Удалён {$count} компонент
        [few] Удалено {$count} компонента
        *[other] Удалено {$count} компонентов
    } с ID {$id} ({$entities}).
