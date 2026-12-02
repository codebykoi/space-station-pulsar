bloodstream-component-looks-pale = [color=bisque]{ GENDER($target) ->
        [male] Он выглядит бледным.
        [female] Она выглядит бледной.
        [epicene] Они выглядят бледными.
       *[other] Оно выглядит бледным.
    }[/color]
bloodstream-component-slight-bleeding = [color=#ffa8a8]{ GENDER($target) ->
        [male] С него капает кровь.
        [female] С неё капает кровь.
        [epicene] С них капает кровь.
       *[other] Из него капает кровь.
    }[/color]
bloodstream-component-bleeding = [color=#e65353]{ GENDER($target) ->
        [male] Он кровоточит.
        [female] Она кровоточит.
        [epicene] Они кровоточат.
       *[other] Оно кровоточит.
    }[/color]
bloodstream-component-strong-bleeding = [color=#d10a0a]{ GENDER($target) ->
        [male] Он истекает кровью.
        [female] Она истекает кровью.
        [epicene] Они истекают кровью.
       *[other] Оно истекает кровью.
    }[/color]
bloodstream-component-massive-bleeding = [color=#d4003c]Кровь хлещет из { POSS-ADJ($target) } тела![/color]

bloodstream-component-wounds-cauterized = Вы чувствуете, как ваши раны болезненно затягиваются!
