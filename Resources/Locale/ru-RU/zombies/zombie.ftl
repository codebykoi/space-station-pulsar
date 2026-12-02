zombie-transform = { GENDER($target) ->
        [male] {CAPITALIZE($target)} превратился в зомби!
        [female] {CAPITALIZE($target)} превратилась в зомби!
       *[other] {CAPITALIZE($target)} превратилось в зомби!
    }
zombie-infection-greeting = Вы стали зомби. Ваша цель — найти живых и попытаться их заразить. Действуйте сообща с другими зомби и оставшимися изначально заражёнными, чтобы захватить станцию.

zombie-generic = зомби
zombie-name-prefix = зомбированный {$baseName}
zombie-role-desc = Злобное порождение мира мёртвых.
zombie-role-rules = Вы — [color={role-type-team-antagonist-color}][bold]{role-type-team-antagonist-name}[/bold][/color]. Ищите живых и кусайте их, чтобы заразить и превратить в зомби. Действуйте сообща с другими зомби и оставшимися изначально заражёнными, чтобы захватить станцию.

zombie-permadeath = На этот раз вы мертвы по-настоящему.

zombification-resistance-coefficient-value = - [color=violet]Шанс заражения[/color] снижен на [color=lightblue]{$value}%[/color].

zombie-roleban-ghosted = Вы стали призраком, поскольку вам запрещено играть за зомби.
