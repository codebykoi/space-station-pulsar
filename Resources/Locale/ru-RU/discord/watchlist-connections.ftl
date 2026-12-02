discord-watchlist-connection-header = { $players ->
        [one] {$players} игрок из списка наблюдения подключился
        [few] {$players} игрока из списка наблюдения подключились
        [many] {$players} игроков из списка наблюдения подключились
       *[other] {$players} игрока из списка наблюдения подключились
    } к серверу {$serverName}

discord-watchlist-connection-entry = - {$playerName} с сообщением «{$message}»{ $expiry ->
        [0] {""}
        *[other] {" "}(истекает <t:{$expiry}:R>)
    }{ $otherWatchlists ->
        [0] {""}
        [one] {" "}и ещё {$otherWatchlists} список наблюдения
        [few] {" "}и ещё {$otherWatchlists} списка наблюдения
        [many] {" "}и ещё {$otherWatchlists} списков наблюдения
       *[other] {" "}и ещё {$otherWatchlists} списка наблюдения
    }
