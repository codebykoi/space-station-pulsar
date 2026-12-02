entity-condition-guidebook-total-damage = { $max ->
        [2147483648] у него не менее {NATURALFIXED($min, 2)} суммарного урона
        *[other] { $min ->
                    [0] у него не более {NATURALFIXED($max, 2)} суммарного урона
                    *[other] у него от {NATURALFIXED($min, 2)} до {NATURALFIXED($max, 2)} суммарного урона
                 }
    }

entity-condition-guidebook-type-damage = { $max ->
        [2147483648] у него не менее {NATURALFIXED($min, 2)} урона типа {$type}
        *[other] { $min ->
                    [0] у него не более {NATURALFIXED($max, 2)} урона типа {$type}
                    *[other] у него от {NATURALFIXED($min, 2)} до {NATURALFIXED($max, 2)} урона типа {$type}
                 }
    }

entity-condition-guidebook-group-damage = { $max ->
        [2147483648] у него не менее {NATURALFIXED($min, 2)} урона типа {$type}.
        *[other] { $min ->
                    [0] у него не более {NATURALFIXED($max, 2)} урона типа {$type}.
                    *[other] у него от {NATURALFIXED($min, 2)} до {NATURALFIXED($max, 2)} урона типа {$type}
                 }
    }

entity-condition-guidebook-total-satiation = { $max ->
        [2147483648] у цели суммарный показатель {$type} не менее {NATURALFIXED($min, 2)}
        *[other] { $min ->
                    [0] у цели суммарный показатель {$type} не более {NATURALFIXED($max, 2)}
                    *[other] у цели суммарный показатель {$type} от {NATURALFIXED($min, 2)} до {NATURALFIXED($max, 2)}
                 }
    }

entity-condition-guidebook-reagent-threshold = { $max ->
        [2147483648] содержится не менее {NATURALFIXED($min, 2)} ед. реагента «{$reagent}»
        *[other] { $min ->
                    [0] содержится не более {NATURALFIXED($max, 2)} ед. реагента «{$reagent}»
                    *[other] содержится от {NATURALFIXED($min, 2)} до {NATURALFIXED($max, 2)} ед. реагента «{$reagent}»
                 }
    }

entity-condition-guidebook-mob-state-condition = существо находится в состоянии { $state }

entity-condition-guidebook-job-condition = должность цели — { $job }

entity-condition-guidebook-solution-temperature = температура раствора составляет { $max ->
            [2147483648] не менее {NATURALFIXED($min, 2)} K
            *[other] { $min ->
                        [0] не более {NATURALFIXED($max, 2)} K
                        *[other] от {NATURALFIXED($min, 2)} K до {NATURALFIXED($max, 2)} K
                     }
    }

entity-condition-guidebook-body-temperature = температура тела составляет { $max ->
            [2147483648] не менее {NATURALFIXED($min, 2)} K
            *[other] { $min ->
                        [0] не более {NATURALFIXED($max, 2)} K
                        *[other] от {NATURALFIXED($min, 2)} K до {NATURALFIXED($max, 2)} K
                     }
    }

entity-condition-guidebook-organ-type = метаболизирующий орган { $shouldhave ->
                                [true] является
                                *[false] не является
                           } органом типа «{$name}»

entity-condition-guidebook-has-tag = у цели { $invert ->
                 [true] нет
                 *[false] есть
                } тег {$tag}

entity-condition-guidebook-this-reagent = этот реагент

entity-condition-guidebook-breathing = организм { $isBreathing ->
                [true] дышит нормально
                *[false] задыхается
               }

entity-condition-guidebook-internals = организм { $usingInternals ->
                [true] использует внутреннюю подачу воздуха
                *[false] дышит атмосферным воздухом
               }

entity-condition-guidebook-mouth-uncovered-condition = у существа не закрыт рот

entity-condition-guidebook-bloodlevel = { $max ->
        [2147483648] у цели как минимум {NATURALFIXED($min, 2)}% общего объёма крови
        *[other] { $min ->
                    [0] у цели не более {NATURALFIXED($max, 2)}% общего объёма крови
                    *[other] у цели от {NATURALFIXED($min, 2)}% до {NATURALFIXED($max, 2)}% общего объёма крови
                 }
    }
