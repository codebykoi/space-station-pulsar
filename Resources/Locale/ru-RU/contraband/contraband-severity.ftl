contraband-examine-text-Minor = { $type ->
        *[item] [color={$color}]Этот предмет считается мелкой контрабандой.[/color]
        [reagent] [color={$color}]Это вещество считается мелкой контрабандой.[/color]
    }

contraband-examine-text-Restricted = { $type ->
        *[item] [color={$color}]Этот предмет доступен только определённым отделам.[/color]
        [reagent] [color={$color}]Это вещество доступно только определённым отделам.[/color]
    }

contraband-examine-text-Restricted-department = { $type ->
        *[item] [color={$color}]Этот предмет разрешён только для следующих подразделений: {$departments}. Может считаться контрабандой.[/color]
        [reagent] [color={$color}]Это вещество разрешено только для следующих подразделений: {$departments}. Может считаться контрабандой.[/color]
    }

contraband-examine-text-Major = { $type ->
        *[item] [color={$color}]Этот предмет считается крупной контрабандой.[/color]
        [reagent] [color={$color}]Это вещество считается крупной контрабандой.[/color]
    }

contraband-examine-text-GrandTheft = { $type ->
        *[item] [color={$color}]Этот предмет — крайне ценная цель для агентов Синдиката![/color]
        [reagent] [color={$color}]Это вещество — крайне ценная цель для агентов Синдиката![/color]
    }

contraband-examine-text-Highly-Illegal = { $type ->
        *[item] [color={$color}]Этот предмет — строго запрещённая контрабанда![/color]
        [reagent] [color={$color}]Это вещество — строго запрещённая контрабанда![/color]
    }

contraband-examine-text-Syndicate = { $type ->
        *[item] [color={$color}]Этот предмет — строго запрещённая контрабанда Синдиката![/color]
        [reagent] [color={$color}]Это вещество — строго запрещённая контрабанда Синдиката![/color]
    }

contraband-examine-text-Magical = { $type ->
        *[item] [color={$color}]Этот предмет — строго запрещённая магическая контрабанда![/color]
        [reagent] [color={$color}]Это вещество — строго запрещённая магическая контрабанда![/color]
    }

contraband-examine-text-avoid-carrying-around = [color=red][italic]Вероятно, вам не стоит носить это на виду без веской причины.[/italic][/color]
contraband-examine-text-in-the-clear = [color=green][italic]Вы можете спокойно носить это на виду.[/italic][/color]

contraband-examinable-verb-text = Законность
contraband-examinable-verb-message = Проверить законность этого предмета.

contraband-department-plural = {$department}
contraband-job-plural = {$job}
