## UI

injector-volume-transfer-label =
    Объём: [color=white]{$currentVolume}/{$totalVolume} ед.[/color]
    Режим: [color=white]{$modeString}[/color] ([color=white]{$transferVolume} ед.[/color])
injector-volume-label =
    Объём: [color=white]{$currentVolume}/{$totalVolume} ед.[/color]
    Режим: [color=white]{$modeString}[/color]
injector-toggle-verb-text = Переключить режим инъектора

## Entity

injector-component-inject-mode-name = инъекция
injector-component-draw-mode-name = забор
injector-component-dynamic-mode-name = динамический
injector-component-mode-changed-text = Теперь: {$mode}
injector-component-transfer-success-message = Вы переливаете {$amount} ед. в {$target}.
injector-component-transfer-success-message-self = Вы переливаете {$amount} ед. в себя.
injector-component-inject-success-message = Вы вводите {$amount} ед. в {$target}!
injector-component-inject-success-message-self = Вы вводите {$amount} ед. в себя!
injector-component-draw-success-message = Вы набираете {$amount} ед. (источник — {$target}).
injector-component-draw-success-message-self = Вы набираете {$amount} ед. из себя.

## Fail Messages

injector-component-target-already-full-message = {CAPITALIZE($target)} больше не примет!
injector-component-target-already-full-message-self = Вы уже полны!
injector-component-target-is-empty-message = { GENDER($target) ->
        [male] {CAPITALIZE(THE($target))} пуст!
        [female] {CAPITALIZE(THE($target))} пуста!
        [epicene] {CAPITALIZE(THE($target))} пусты!
       *[other] {CAPITALIZE(THE($target))} пусто!
    }
injector-component-target-is-empty-message-self = В вас пусто!
injector-component-cannot-toggle-draw-message = Слишком полон, чтобы набрать!
injector-component-cannot-toggle-inject-message = Нечего вводить!
injector-component-cannot-toggle-dynamic-message = Нельзя переключить динамический режим!
injector-component-empty-message = {CAPITALIZE(THE($injector))} пуст!
injector-component-blocked-user = Защитное снаряжение заблокировало вашу инъекцию!
injector-component-blocked-other = {CAPITALIZE(POSS-ADJ($target))} броня заблокировала инъекцию, которую пытается ввести {THE($user)}!
injector-component-cannot-transfer-message = Вы не можете перелить в {THE($target)}!
injector-component-cannot-transfer-message-self = Вы не можете перелить в себя!
injector-component-cannot-inject-message = Вы не можете ввести препарат в {THE($target)}!
injector-component-cannot-inject-message-self = Вы не можете ввести препарат в себя!
injector-component-cannot-draw-message = Вы не можете набрать из {THE($target)}!
injector-component-cannot-draw-message-self = Вы не можете набрать из себя!
injector-component-ignore-mobs = Этот инжектор может взаимодействовать только с контейнерами!

## mob-inject doafter messages

injector-component-needle-injecting-user = Вы начинаете вводить иглу.
injector-component-needle-injecting-target = {$user} пытается ввести вам иглу!
injector-component-needle-drawing-user = Вы начинаете набирать жидкость иглой.
injector-component-needle-drawing-target = {$user} пытается вытянуть из вас жидкость иглой!
injector-component-spray-injecting-user = Вы начинаете готовить распылительную насадку.
injector-component-spray-injecting-target = {$user} пытается приставить к вам распылительную насадку!

## Target Popup Success messages
injector-component-feel-prick-message = Вы чувствуете лёгкий укол!
