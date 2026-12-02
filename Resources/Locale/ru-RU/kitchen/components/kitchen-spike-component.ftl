comp-kitchen-spike-begin-hook-self = Вы начинаете насаживать себя на { $hook }!
comp-kitchen-spike-begin-hook-self-other = { CAPITALIZE($victim) } начинает насаживать себя на { $hook }!

comp-kitchen-spike-begin-hook-other-self = Вы начинаете насаживать { CAPITALIZE($victim) } на { $hook }!
comp-kitchen-spike-begin-hook-other = { CAPITALIZE($user) } начинает насаживать { CAPITALIZE($victim) } на { $hook }!

comp-kitchen-spike-hook-self = Вы бросили себя на { $hook }!
comp-kitchen-spike-hook-self-other = { CAPITALIZE($victim) } { GENDER($victim) ->
        [male] бросил
        [female] бросила
        [epicene] бросили
       *[other] бросило
    } себя на { $hook }!

comp-kitchen-spike-hook-other-self = Вы бросили { CAPITALIZE($victim) } на { $hook }!
comp-kitchen-spike-hook-other = { CAPITALIZE($user) } { GENDER($user) ->
        [male] бросил
        [female] бросила
        [epicene] бросили
       *[other] бросило
    } { CAPITALIZE($victim) } на { $hook }!

comp-kitchen-spike-begin-unhook-self = Вы начинаете слезать с объекта «{ $hook }»!
comp-kitchen-spike-begin-unhook-self-other = { CAPITALIZE($victim) } начинает слезать с объекта «{ $hook }»!

comp-kitchen-spike-begin-unhook-other-self = Вы начинаете стаскивать { CAPITALIZE($victim) } с объекта «{ $hook }»!
comp-kitchen-spike-begin-unhook-other = { CAPITALIZE($user) } начинает стаскивать { CAPITALIZE($victim) } с объекта «{ $hook }»!

comp-kitchen-spike-unhook-self = Вы слезли с объекта «{ $hook }»!
comp-kitchen-spike-unhook-self-other = { CAPITALIZE($victim) } { GENDER($victim) ->
        [male] слез
        [female] слезла
        [epicene] слезли
       *[other] слезло
    } с объекта «{ $hook }»!

comp-kitchen-spike-unhook-other-self = Вы стащили { CAPITALIZE($victim) } с объекта «{ $hook }»!
comp-kitchen-spike-unhook-other = { GENDER($user) ->
        [male] { CAPITALIZE(THE($user)) } снял { CAPITALIZE(THE($victim)) } с { THE($hook) }!
        [female] { CAPITALIZE(THE($user)) } сняла { CAPITALIZE(THE($victim)) } с { THE($hook) }!
       *[other] { CAPITALIZE(THE($user)) } сняли { CAPITALIZE(THE($victim)) } с { THE($hook) }!
    }

comp-kitchen-spike-begin-butcher-self = Вы начинаете разделывать { THE($victim) }!
comp-kitchen-spike-begin-butcher = { CAPITALIZE(THE($user)) } начинает разделывать { THE($victim) }!

comp-kitchen-spike-butcher-self = Вы разделали { THE($victim) }!
comp-kitchen-spike-butcher = { GENDER($user) ->
        [male] { CAPITALIZE(THE($user)) } разделал { THE($victim) }!
        [female] { CAPITALIZE(THE($user)) } разделала { THE($victim) }!
       *[other] { CAPITALIZE(THE($user)) } разделали { THE($victim) }!
    }

comp-kitchen-spike-butcher-empty = { CAPITALIZE(THE($victim)) }: мяса для разделки не осталось!

comp-kitchen-spike-need-tool-quality = Для разделки { THE($target) } требуется инструмент: { $quality }.

comp-kitchen-spike-unhook-verb = Снять с крюка

comp-kitchen-spike-hooked = [color=red]{ CAPITALIZE(THE($victim)) } на этом крюке![/color]

comp-kitchen-spike-meat-name = { $name } ({ $victim })

comp-kitchen-spike-victim-examine = [color=orange]{ GENDER($target) ->
        [male] { CAPITALIZE(SUBJECT($target)) } выглядит довольно тощим.
        [female] { CAPITALIZE(SUBJECT($target)) } выглядит довольно тощей.
       *[other] { CAPITALIZE(SUBJECT($target)) } выглядит довольно тощим.
    }[/color]

comp-kitchen-spike-deconstruct-occupied = Далее [color=red]снимите тело с крюка[/color].
