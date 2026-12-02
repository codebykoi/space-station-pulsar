action-name-wake = Проснуться

sleep-onomatopoeia = Zzz...
sleep-examined = [color=lightblue]{ GENDER($target) ->
        [male] Он спит.
        [female] Она спит.
        [epicene] Они спят.
       *[other] Оно спит.
    }[/color]

wake-other-success = Вы трясёте {THE($target)}, чтобы разбудить.
wake-other-failure = Вы трясёте {THE($target)}, но { GENDER($target) ->
        [male] он не просыпается.
        [female] она не просыпается.
        [epicene] они не просыпаются.
       *[other] оно не просыпается.
    }
