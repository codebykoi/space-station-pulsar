set-game-preset-command-description = Устанавливает игровой пресет на указанное число предстоящих раундов. Также может отображать в лобби название и описание другого пресета, чтобы обмануть игроков.
set-game-preset-command-help-text = setgamepreset <id> [число раундов, по умолчанию 1] [пресет-приманка]
set-game-preset-command-hint-1 = <id>
set-game-preset-command-hint-2 = [число раундов]
set-game-preset-command-hint-3 = [пресет-приманка]

set-game-preset-optional-argument-not-integer = Если указан аргумент 2, он должен быть числом.
set-game-preset-preset-error = Не удалось найти игровой пресет "{$preset}"
set-game-preset-decoy-error = Если указан аргумент 3, он должен быть допустимым пресетом. Не удалось найти игровой пресет "{$preset}"

#set-game-preset-preset-set = Set game preset to "{$preset}"
set-game-preset-preset-set-finite = Игровой пресет установлен на "{$preset}" на { $rounds ->
        [one] следующий {$rounds} раунд
        [few] следующие {$rounds} раунда
       *[other] следующие {$rounds} раундов
    }.
set-game-preset-preset-set-finite-with-decoy = Игровой пресет установлен на "{$preset}" на { $rounds ->
        [one] следующий {$rounds} раунд
        [few] следующие {$rounds} раунда
       *[other] следующие {$rounds} раундов
    }, в лобби отображается {$decoy}.
