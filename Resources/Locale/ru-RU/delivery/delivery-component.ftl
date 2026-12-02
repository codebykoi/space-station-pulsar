delivery-recipient-examine = Получатель этого — {$recipient}, {$job}.
delivery-already-opened-examine = Его уже открывали.
delivery-earnings-examine = За доставку этого станция получит [color=yellow]{$spesos}[/color] спезо.
delivery-recipient-no-name = Без имени
delivery-recipient-no-job = Неизвестно

delivery-unlocked-self = Вы разблокируете {$delivery} своим отпечатком пальца.
delivery-opened-self = Вы открываете {$delivery}.
delivery-unlocked-others = {CAPITALIZE($recipient)} разблокировал {$delivery} с помощью {POSS-ADJ($possadj)} отпечатка пальца.
delivery-opened-others = {CAPITALIZE($recipient)} открыл {$delivery}.

delivery-unlock-verb = Разблокировать
delivery-open-verb = Открыть
delivery-slice-verb = Вспороть

delivery-teleporter-amount-examine = { $amount ->
        [one] Внутри [color=yellow]{$amount}[/color] посылка.
        [few] Внутри {$amount} посылки.
        [many] Внутри {$amount} посылок.
       *[other] Внутри [color=yellow]{$amount}[/color] посылки.
    }
delivery-teleporter-empty = Внутри {$entity} пусто.
delivery-teleporter-empty-verb = Забрать почту


# modifiers
delivery-priority-examine = Это [color=orange]приоритетная {$type}[/color]. У вас осталось [color=orange]{$time}[/color], чтобы доставить её и получить бонус.
delivery-priority-delivered-examine = Это [color=orange]приоритетная {$type}[/color]. Доставлена вовремя.
delivery-priority-expired-examine = Это [color=orange]приоритетная {$type}[/color]. Время вышло.

delivery-fragile-examine = Это [color=red]хрупкая {$type}[/color]. Доставьте её целой, чтобы получить бонус.
delivery-fragile-broken-examine = Это [color=red]хрупкая {$type}[/color]. Похоже, сильно повреждена.

delivery-bomb-examine = Это [color=purple]{$type} с бомбой[/color]. О нет.
delivery-bomb-primed-examine = Это [color=purple]{$type} с бомбой[/color]. Читать это — пустая трата времени.
