# Refill Messages
comp-entity-provider-cannot-receive = {CAPITALIZE(THE($refillTarget))} нельзя заправить!
comp-entity-provider-cannot-transfer = {CAPITALIZE(THE($provider))} нельзя использовать для заправки!
comp-entity-provider-full = { GENDER($provider) ->
        [male] {CAPITALIZE(THE($provider))} уже полон!
        [female] {CAPITALIZE(THE($provider))} уже полна!
        [epicene] {CAPITALIZE(THE($provider))} уже полны!
       *[other] {CAPITALIZE(THE($provider))} уже заполнено!
    }

# Ejection Messages
comp-entity-provider-no-ejected = Нечего извлекать!

# Menu Messages
comp-entity-provider-select-entity = Выбрать: {$entity}
comp-entity-provider-eject-all-specified-entities = Извлечь все: {$entity}
comp-entity-provider-select-new-active = Сменить выбранный объект

# Examine Description

comp-entity-provider-no-stored-entities = Пусто.
comp-entity-provider-has-entities = Содержит следующее:
comp-entity-provider-entity-listing = {$amount ->
        [one] [color=yellow]{$amount}[/color] [color=gray]{$name}[/color]
        *[other] [color=yellow]{$amount}[/color] [color=gray]{$name}[/color]
    }
