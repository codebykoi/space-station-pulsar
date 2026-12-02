shared-solution-container-component-on-examine-main-text = Внутри содержится [color={$color}]{$colorName} {$desc}[/color] { $chemCount ->
        [1] химическое вещество.
       *[other] смешанное химическое вещество.
    }

examinable-solution-has-recognizable-chemicals = Вы можете распознать {$recognizedString} в растворе.
examinable-solution-recognized = [color={$color}]{$chemical}[/color]

examinable-solution-on-examine-volume = Раствор внутри { $fillLevel ->
        [exact] содержит [color=white]{$current}/{$max} ед.[/color].
       *[other] — [bold]{ -solution-vague-fill-level(fillLevel: $fillLevel) }[/bold].
    }

examinable-solution-on-examine-volume-no-max = Раствор внутри { $fillLevel ->
        [exact] содержит [color=white]{$current} ед.[/color].
       *[other] — [bold]{ -solution-vague-fill-level(fillLevel: $fillLevel) }[/bold].
    }

examinable-solution-on-examine-volume-puddle = Лужа { $fillLevel ->
        [exact] объёмом [color=white]{$current} ед.[/color].
        [full] огромная и переполненная!
        [mostlyfull] огромная и переполненная!
        [halffull] глубокая и растекающаяся.
        [halfempty] очень глубокая.
       *[mostlyempty] растекается тонким слоем.
        [empty] распадается на несколько небольших лужиц.
    }

-solution-vague-fill-level = { $fillLevel ->
        [full] [color=white]Полный[/color]
        [mostlyfull] [color=#DFDFDF]Почти полный[/color]
        [halffull] [color=#C8C8C8]Наполовину полный[/color]
        [halfempty] [color=#C8C8C8]Наполовину пустой[/color]
        [mostlyempty] [color=#A4A4A4]Почти пустой[/color]
       *[empty] [color=gray]Пустой[/color]
    }
