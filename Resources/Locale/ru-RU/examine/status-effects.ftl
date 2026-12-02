status-effect-examine-adrenaline = [color=red]Каждая часть {POSS-ADJ($target)} тела выглядит напряжённой и настороженной.[/color]
status-effect-examine-drunk = [color=brown]{ GENDER($target) ->
        [male] Он пьян...
        [female] Она пьяна...
        [epicene] Они пьяны...
       *[other] Оно пьяно...
    }[/color]
status-effect-examine-seeing-rainbow = [color=lightgreen]{ GENDER($target) ->
        [male] Он поглядывает на то, чего нет.
        [female] Она поглядывает на то, чего нет.
        [epicene] Они поглядывают на то, чего нет.
       *[other] Оно поглядывает на то, чего нет.
    }[/color]
status-effect-examine-stunned = [color=yellow]{CAPITALIZE(POSS-ADJ($target))} тело выглядит обессиленным и неспособным двигаться.[/color]
status-effect-examine-temporary-blindness = [color=lightblue]{CAPITALIZE(POSS-ADJ($target))} глаза потеряли фокус. { GENDER($target) ->
        [male] Кажется, он с трудом видит.
        [female] Кажется, она с трудом видит.
        [epicene] Кажется, они с трудом видят.
       *[other] Кажется, оно с трудом видит.
    }[/color]
