### UI

# Shown when a stack is examined in details range
comp-stack-examine-detail-count = {$count ->
        [one] В стопке [color={$markupCountColor}]{$count}[/color] штука
        [few] В стопке [color={$markupCountColor}]{$count}[/color] штуки
        [many] В стопке [color={$markupCountColor}]{$count}[/color] штук
        *[other] В стопке [color={$markupCountColor}]{$count}[/color] штук
    }

# Stack status control
comp-stack-status = Количество: [color=white]{$count}[/color]

### Interaction Messages

# Shown when attempting to add to a stack that is full
comp-stack-already-full = Стопка уже заполнена.

# Shown when a stack becomes full
comp-stack-becomes-full = Стопка теперь заполнена.

# Text related to splitting a stack
comp-stack-split = Вы разделили стопку.
comp-stack-split-halve = Пополам
comp-stack-split-too-small = Стопка слишком мала для разделения.
