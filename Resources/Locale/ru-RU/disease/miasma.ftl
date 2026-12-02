ammonia-smell = Чем-то резко пахнет!

## Perishable

perishable-1 = [color=green]{ CAPITALIZE(POSS-ADJ($target)) } труп всё ещё выглядит свежим.[/color]
perishable-2 = [color=orangered]{ CAPITALIZE(POSS-ADJ($target)) } труп выглядит довольно свежим.[/color]
perishable-3 = [color=red]{ CAPITALIZE(POSS-ADJ($target)) } труп выглядит не очень свежим.[/color]

perishable-1-nonmob = [color=green]{ GENDER($target) ->
        [male] Он всё ещё выглядит свежим.
        [female] Она всё ещё выглядит свежей.
        [epicene] Они всё ещё выглядят свежими.
       *[other] Оно всё ещё выглядит свежим.
    }[/color]
perishable-2-nonmob = [color=orangered]{ GENDER($target) ->
        [male] Он выглядит довольно свежим.
        [female] Она выглядит довольно свежей.
        [epicene] Они выглядят довольно свежими.
       *[other] Оно выглядит довольно свежим.
    }[/color]
perishable-3-nonmob = [color=red]{ GENDER($target) ->
        [male] Он выглядит не очень свежим.
        [female] Она выглядит не очень свежей.
        [epicene] Они выглядят не очень свежими.
       *[other] Оно выглядит не очень свежим.
    }[/color]

## Rotting

rotting-rotting = [color=orange]{ CAPITALIZE(POSS-ADJ($target)) } труп гниёт![/color]
rotting-bloated = [color=orangered]{ CAPITALIZE(POSS-ADJ($target)) } труп раздулся![/color]
rotting-extremely-bloated = [color=red]{ CAPITALIZE(POSS-ADJ($target)) } труп чудовищно раздулся![/color]

rotting-rotting-nonmob = [color=orange]{ GENDER($target) ->
        [male] Он гниёт!
        [female] Она гниёт!
        [epicene] Они гниют!
       *[other] Оно гниёт!
    }[/color]
rotting-bloated-nonmob = [color=orangered]{ GENDER($target) ->
        [male] Он раздулся!
        [female] Она раздулась!
        [epicene] Они раздулись!
       *[other] Оно раздулось!
    }[/color]
rotting-extremely-bloated-nonmob = [color=red]{ GENDER($target) ->
        [male] Он чрезвычайно раздут!
        [female] Она чрезвычайно раздута!
        [epicene] Они чрезвычайно раздуты!
       *[other] Оно чрезвычайно раздуто!
    }[/color]
