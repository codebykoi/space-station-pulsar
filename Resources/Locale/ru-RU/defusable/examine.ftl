defusable-examine-defused = Устройство «{CAPITALIZE($name)}» [color=lime]обезврежено[/color].
defusable-examine-live = Устройство «{CAPITALIZE($name)}» [color=red]тикает[/color], осталось [color=red]{$time}[/color] сек.
defusable-examine-live-display-off = Устройство «{CAPITALIZE($name)}» [color=red]тикает[/color], но таймер, похоже, выключен.
defusable-examine-inactive = Устройство «{CAPITALIZE($name)}» [color=lime]неактивно[/color], но его всё ещё можно взвести.
defusable-examine-bolts = Болты {$down ->
        [true] [color=red]опущены[/color]
       *[false] [color=green]подняты[/color]
    }.
