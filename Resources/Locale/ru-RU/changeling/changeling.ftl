# antag selection
roles-antag-changeling-name = Генокрад
roles-antag-changeling-objective = Используйте изменение облика и мутации, чтобы скрываться среди экипажа и незаметно пожирать его.

# devour
changeling-devour-attempt-failed-cannot-devour = Мы не можем это поглотить!
changeling-devour-attempt-failed-already-devoured = Мы уже поглотили это тело!
changeling-devour-attempt-failed-devoured-recently = Это тело слишком изуродовано, чтобы его поглотить!
changeling-devour-attempt-failed-not-dead = Это тело ещё живо! Мы не можем поглотить его живым!
changeling-devour-attempt-failed-rotting = В этом трупе лишь гнилая биомасса.
changeling-devour-attempt-failed-protected = Биомасса этой жертвы защищена бронёй!
changeling-devour-attempt-failed-no-space = Мы превысили максимальное число маскировок!

changeling-devour-begin-windup-self = Наша жуткая пасть раскрывается, источая потусторонний голод.
changeling-devour-begin-windup-others = { CAPITALIZE(POSS-ADJ($user)) } жуткая пасть раскрывается, источая потусторонний голод.
changeling-devour-begin-consume-self = Жуткая пасть вгрызается глубоко в жертву.
changeling-devour-begin-consume-others = { CAPITALIZE(POSS-ADJ($user)) } жуткая пасть вгрызается глубоко в { POSS-ADJ($user) } жертву.
changeling-devour-consume-complete-self = Наша жуткая пасть скрывается — биомасса поглощена.
changeling-devour-consume-complete-others = { CAPITALIZE(POSS-ADJ($user)) } жуткая пасть скрывается.

changeling-devour-doafter-windup = [color=red]{ CAPITALIZE(POSS-ADJ($user)) } лицо разверзается, готовясь к пиршеству![/color]
changeling-devour-doafter = [color=red]{ GENDER($user) ->
        [male] Он вгрызается в плоть {$target}!
        [female] Она вгрызается в плоть {$target}!
        [epicene] Они вгрызаются в плоть {$target}!
       *[other] Оно вгрызается в плоть {$target}!
    }[/color]

# transformation
changeling-transform-attempt-self = Наши кости хрустят, мышцы рвутся, одна плоть становится другой.
changeling-transform-attempt-others = { CAPITALIZE(POSS-ADJ($user)) } кости хрустят, мышцы рвутся, тело принимает новый облик.

changeling-transform-doafter = [color=red]Поверхность { POSS-ADJ($user) } кожи плавится, принимая иную форму.[/color]

# transformation BUI
changeling-transform-bui-select-entity = {$entity}
changeling-transform-bui-drop-identity-menu = Стереть поглощённую личность из памяти.
changeling-transform-bui-drop-identity-entity = Стереть {$entity}
changeling-transform-bui-drop-identity-entity-popup = Мы стёрли {$entity} из памяти.
changeling-transform-bui-drop-identity-cannot-drop = Мы не можем стереть текущую личность.

# voice mimicry
changeling-voice-mimic-window-title = Имитация голоса

# flesh clothing
changeling-flesh-clothing-removed-popop = {CAPITALIZE(THE($item))} распадается на куски плоти!
changeling-flesh-clothing-examine-wearer = [color=crimson]Этот предмет — замаскированная часть вашего тела. Он исчезнет, если вы его снимете![/color]
changeling-flesh-clothing-alert-name = Способность «Плоть-одежда»
changeling-flesh-clothing-alert-desc = Включено ли превращение в одежду. Нажмите, чтобы переключить.

# biodegrade
changeling-biodegrade-used-popup = {CAPITALIZE($user)} сблёвывает кислоту на {POSS-ADJ($user)} {$restraint}!
changeling-biodegrade-used-popup-self = Мы сблёвываем кислоту на {$restraint}!

# last resort
changeling-takeover-not-dead = Это тело ещё живо! Мы не можем вселиться в него, пока в нём теплится жизнь.
changeling-takeover-is-changeling = Это тело отвергает наши попытки завладеть им!
changeling-takeover-start-others = {CAPITALIZE($user)} начинает заползать внутрь трупа!
changeling-takeover-doafter = [color=red]{ GENDER($user) ->
        [male] {CAPITALIZE(SUBJECT($user))} заползает внутрь {$target}!
        [female] {CAPITALIZE(SUBJECT($user))} заползает внутрь {$target}!
        [epicene] {CAPITALIZE(SUBJECT($user))} заползают внутрь {$target}!
       *[other] {CAPITALIZE(SUBJECT($user))} заползает внутрь {$target}!
    }[/color]

# stings
changeling-sting-success = Мы беззвучно жалим {THE($target)}!
changeling-sting-hemotoxin = Вы чувствуете острую боль в груди!

# mindshield
changeling-fake-mindshield-enabled = Мы излучаем ложные волны щита разума.
changeling-fake-mindshield-disabled = Мы перестаём излучать ложные волны щита разума.

# chemicals
changeling-not-enough-chemicals = Нам не хватает химикатов.

# other
changeling-action-fail-generic = Мы не можем сделать это прямо сейчас.
changeling-paused-map-name = Карта хранилища личностей генокрада
changeling-cocoon-success = Мы замуровываем {THE($target)} в мясной гробнице.
changeling-cocoon-doafter = [color=red]{ GENDER($user) ->
        [male] {CAPITALIZE(SUBJECT($user))} покрывает {THE($target)} мясной массой!
        [female] {CAPITALIZE(SUBJECT($user))} покрывает {THE($target)} мясной массой!
        [epicene] {CAPITALIZE(SUBJECT($user))} покрывают {THE($target)} мясной массой!
       *[other] {CAPITALIZE(SUBJECT($user))} покрывает {THE($target)} мясной массой!
    }[/color]

# horror transformation
changeling-horror-alert-time-name = Оставшееся время
changeling-horror-alert-time-desc = Когда этот счётчик достигнет нуля, наши силы иссякнут.
changeling-horror-force-transform-self = Наша энергия иссякла — мы больше не в силах удерживать эту форму.
changeling-horror-force-transform-others = { CAPITALIZE(POSS-ADJ($user)) } плоть стремительно усыхает и отмирает.
changeling-horror-transform-fail = Нам не хватает запасов ДНК, чтобы раскрыть себя.
