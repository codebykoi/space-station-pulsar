# Examine text after when they're holding something (in-hand)
comp-hands-examine = { GENDER($user) ->
        [male] Он держит { $items }.
        [female] Она держит { $items }.
        [epicene] Они держат { $items }.
       *[other] Оно держит { $items }.
    }
comp-hands-examine-empty = { GENDER($user) ->
        [male] Он ничего не держит.
        [female] Она ничего не держит.
        [epicene] Они ничего не держат.
       *[other] Оно ничего не держит.
    }
comp-hands-examine-wrapper = [color=paleturquoise]{$item}[/color]

hands-system-blocked-by = Заблокировано
