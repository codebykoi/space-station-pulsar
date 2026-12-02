tool-component-qualities = Назначение инструмента: [color=yellow]{ $qualities }[/color].
tool-component-doafter-examine = { GENDER($user) ->
        [male] Он
        [female] Она
        [epicene] Они
       *[other] Оно
    }
    {"["}color=orange]($quality)[/color].
tool-component-target-doafter-examine = { GENDER($user) ->
        [male] Он
        [female] Она
        [epicene] Они
       *[other] Оно
    }
    {"["}color=orange]{ $quality } { $target }[/color].
