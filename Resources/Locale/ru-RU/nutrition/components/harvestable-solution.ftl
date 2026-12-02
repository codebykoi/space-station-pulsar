harvestable-solution-success = Вы переливаете {$amount}u ({THE($source)} → {THE($target)}).
harvestable-solution-empty = {CAPITALIZE(THE($source))}: собирать нечего.
harvestable-solution-target-full = { GENDER($target) ->
        [male] {CAPITALIZE(THE($target))} полон!
        [female] {CAPITALIZE(THE($target))} полна!
        [epicene] {CAPITALIZE(THE($target))} полны!
       *[other] {CAPITALIZE(THE($target))} полно!
    }
harvestable-solution-verb = Собрать
