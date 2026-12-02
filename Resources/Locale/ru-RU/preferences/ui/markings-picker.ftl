markings-search = Поиск
-markings-selection = { $selectable ->
        [0] У вас не осталось доступных отметок.
        [one] Вы можете выбрать ещё одну отметку.
        [few] Вы можете выбрать ещё { $selectable } отметки.
        [many] Вы можете выбрать ещё { $selectable } отметок.
       *[other] Вы можете выбрать ещё { $selectable } отметки.
    }
markings-limits = { $required ->
        [true] { $count ->
            [-1] Выберите хотя бы одну отметку.
            [0] Вы не можете выбрать ни одной отметки, но каким-то образом должны? Это баг.
            [one] Выберите одну отметку.
           *[other] Выберите хотя бы одну отметку, но не более {$count} отметок. { -markings-selection(selectable: $selectable) }
        }
       *[false] { $count ->
            [-1] Выберите любое количество отметок.
            [0] Вы не можете выбрать ни одной отметки.
            [one] Выберите не более одной отметки.
           *[other] Выберите не более {$count} отметок. { -markings-selection(selectable: $selectable) }
        }
    }
markings-reorder = Изменить порядок отметок

humanoid-marking-modifier-respect-limits = Учитывать ограничения
humanoid-marking-modifier-respect-group-sex = Учитывать ограничения группы и пола
humanoid-marking-modifier-base-layers = Базовые слои
humanoid-marking-modifier-enable = Включить
humanoid-marking-modifier-prototype-id = ID прототипа:

# Categories

markings-organ-Torso = Торс
markings-organ-Head = Голова
markings-organ-ArmLeft = Левая рука
markings-organ-ArmRight = Правая рука
markings-organ-HandRight = Правая кисть
markings-organ-HandLeft = Левая кисть
markings-organ-LegLeft = Левая нога
markings-organ-LegRight = Правая нога
markings-organ-FootLeft = Левая ступня
markings-organ-FootRight = Правая ступня
markings-organ-Eyes = Глаза

markings-layer-Special = Особые
markings-layer-Tail = Хвост
markings-layer-Tail-Moth = Крылья
markings-layer-Hair = Волосы
markings-layer-FacialHair = Растительность на лице
markings-layer-UndergarmentTop = Майка
markings-layer-UndergarmentBottom = Трусы
markings-layer-Chest = Грудь
markings-layer-Head = Голова
markings-layer-Snout = Морда
markings-layer-SnoutCover = Морда (покрытие)
markings-layer-HeadSide = Голова (сбоку)
markings-layer-HeadTop = Голова (сверху)
markings-layer-Eyes = Глаза
markings-layer-OverEyes = Поверх глаз
markings-layer-RArm = Правая рука
markings-layer-LArm = Левая рука
markings-layer-RHand = Правая кисть
markings-layer-LHand = Левая кисть
markings-layer-RLeg = Правая нога
markings-layer-LLeg = Левая нога
markings-layer-RFoot = Правая стопа
markings-layer-LFoot = Левая стопа
markings-layer-Overlay = Наложение
markings-layer-TailOverlay = Наложение хвоста
