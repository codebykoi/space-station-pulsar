ore-silo-ui-title = Силос материалов
ore-silo-ui-label-clients = Устройства
ore-silo-ui-label-mats = Материалы
ore-silo-ui-itemlist-entry = {$linked ->
        [true] {"[Связано] "}
        *[False] {""}
    } {$name} ({$beacon}) {$inRange ->
        [true] {""}
        *[false] (Вне зоны действия)
    }
