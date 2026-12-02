mopping-system-target-container-empty = { GENDER($target) ->
        [male] { CAPITALIZE($target) } пуст!
        [female] { CAPITALIZE($target) } пуста!
        [epicene] { CAPITALIZE($target) } пусты!
       *[other] { CAPITALIZE($target) } пусто!
    }
mopping-system-target-container-empty-water = { CAPITALIZE($target) } без воды!
mopping-system-puddle-space = { GENDER($used) ->
        [male] { CAPITALIZE($used) } полон воды.
        [female] { CAPITALIZE($used) } полна воды.
        [epicene] { CAPITALIZE($used) } полны воды.
       *[other] { CAPITALIZE($used) } полно воды.
    }
mopping-system-puddle-already-mopped = { GENDER($target) ->
        [male] { CAPITALIZE($target) } уже убран.
        [female] { CAPITALIZE($target) } уже убрана.
        [epicene] { CAPITALIZE($target) } уже убраны.
       *[other] { CAPITALIZE($target) } уже убрано.
    }
mopping-system-no-water = { CAPITALIZE($used) } без воды!
mopping-system-no-hands = У вас нет рук!

mopping-system-full = { GENDER($used) ->
        [male] { CAPITALIZE($used) } полон!
        [female] { CAPITALIZE($used) } полна!
        [epicene] { CAPITALIZE($used) } полны!
       *[other] { CAPITALIZE($used) } полно!
    }
mopping-system-empty = { GENDER($used) ->
        [male] { CAPITALIZE($used) } пуст!
        [female] { CAPITALIZE($used) } пуста!
        [epicene] { CAPITALIZE($used) } пусты!
       *[other] { CAPITALIZE($used) } пусто!
    }
