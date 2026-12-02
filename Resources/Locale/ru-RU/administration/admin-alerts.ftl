admin-alert-shared-connection = {$player} использует общее подключение с { $otherCount ->
        [one] {$otherCount} подключённым игроком
        [few] {$otherCount} подключёнными игроками
        [many] {$otherCount} подключёнными игроками
       *[other] {$otherCount} подключёнными игроками
    }: {$otherList}
admin-alert-ipintel-blocked = {$player} не был допущен к игре: вероятность того, что его IP принадлежит VPN/дата-центру, составляет {TOSTRING($percent, "P2")}.
admin-alert-ipintel-warning = IP игрока {$player} с вероятностью {TOSTRING($percent, "P2")} принадлежит VPN/дата-центру. Пожалуйста, присмотрите за ним.
admin-alert-antag-label = {$message} [АНТАГ: {$name}, {$subtype}]
admin-alert-tp-to-players-header = Игроки:{" "}
admin-alert-tp-to-coords-header = Координаты:{" "}
