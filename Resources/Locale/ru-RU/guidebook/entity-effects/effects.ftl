-create-3rd-person = { $chance ->
        [1] Создаёт
        *[other] создать
    }

-cause-3rd-person = { $chance ->
        [1] Вызывает
        *[other] вызвать
    }

-satiate-3rd-person = { $chance ->
        [1] Утоляет
        *[other] утолить
    }

entity-effect-guidebook-spawn-entity = { $chance ->
        [1] Создаёт
        *[other] создать
    } { $amount ->
        [1] { $entname }
        *[other] { $amount } шт. ({ $entname })
    }

entity-effect-guidebook-destroy = { $chance ->
        [1] Уничтожает
        *[other] уничтожить
    } объект

entity-effect-guidebook-break = { $chance ->
        [1] Ломает
        *[other] сломать
    } объект

entity-effect-guidebook-explosion = { $chance ->
        [1] Вызывает
        *[other] вызвать
    } взрыв

entity-effect-guidebook-emp = { $chance ->
        [1] Вызывает
        *[other] вызвать
    } электромагнитный импульс

entity-effect-guidebook-flash = { $chance ->
        [1] Вызывает
        *[other] вызвать
    } ослепляющую вспышку

entity-effect-guidebook-foam-area = { $chance ->
        [1] Создаёт
        *[other] создать
    } большое количество пены

entity-effect-guidebook-smoke-area = { $chance ->
        [1] Создаёт
        *[other] создать
    } большое количество дыма

entity-effect-guidebook-satiate = { $chance ->
        [1] Утоляет
        *[other] утолить
    } { $relative ->
        [1] { $type } в среднем
        *[other] { $type } со скоростью {NATURALFIXED($relative, 3)}× от средней
    }

entity-effect-guidebook-health-change = { $chance ->
        [1] { $healsordeals ->
                [heals] Восстанавливает здоровье на
                [deals] Наносит урон в размере
                *[both] Изменяет здоровье на
             }
        *[other] { $healsordeals ->
                    [heals] восстановить здоровье на
                    [deals] нанести урон в размере
                    *[both] изменить здоровье на
                 }
    } { $changes }

entity-effect-guidebook-even-health-change = { $chance ->
        [1] { $healsordeals ->
            [heals] Равномерно восстанавливает здоровье на
            [deals] Равномерно наносит урон в размере
            *[both] Равномерно изменяет здоровье на
        }
        *[other] { $healsordeals ->
            [heals] равномерно восстановить здоровье на
            [deals] равномерно нанести урон в размере
            *[both] равномерно изменить здоровье на
        }
    } { $changes }

entity-effect-guidebook-status-effect-old = { $type ->
        [update]{ $chance ->
                    [1] Вызывает
                     *[other] вызывает
                 } {LOC($key)} как минимум на {NATURALFIXED($time, 3)} сек. без накопления
        [add]   { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } {LOC($key)} как минимум на {NATURALFIXED($time, 3)} сек. с накоплением
        [set]  { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } {LOC($key)} на {NATURALFIXED($time, 3)} сек. без накопления
        *[remove]{ $chance ->
                    [1] Снимает
                    *[other] снимает
                } {LOC($key)} на {NATURALFIXED($time, 3)} сек.
    }

entity-effect-guidebook-status-effect = { $type ->
        [update]{ $chance ->
                    [1] Вызывает
                    *[other] вызывает
                 } {$key} как минимум на {NATURALFIXED($time, 3)} сек. без накопления
        [add]   { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } {$key} как минимум на {NATURALFIXED($time, 3)} сек. с накоплением
        [set]  { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } {$key} как минимум на {NATURALFIXED($time, 3)} сек. без накопления
        *[remove]{ $chance ->
                    [1] Снимает
                    *[other] снимает
                } {$key} на {NATURALFIXED($time, 3)} сек.
    } { $delay ->
        [0] сразу
        *[other] с задержкой {NATURALFIXED($delay, 3)} сек.
    }

entity-effect-guidebook-status-effect-indef = { $type ->
        [update]{ $chance ->
                    [1] Вызывает
                    *[other] вызывает
                 } {$key} навсегда
        [add]   { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } {$key} навсегда
        [set]  { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } {$key} навсегда
        *[remove]{ $chance ->
                    [1] Снимает
                    *[other] снимает
                } {$key}
    } { $delay ->
        [0] сразу
        *[other] с задержкой {NATURALFIXED($delay, 3)} сек.
    }

entity-effect-guidebook-knockdown = { $type ->
        [update]{ $chance ->
                    [1] Вызывает
                    *[other] вызывает
                    } {LOC($key)} как минимум на {NATURALFIXED($time, 3)} сек. без накопления
        [add]   { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } нокдаун как минимум на {NATURALFIXED($time, 3)} сек. с накоплением
        *[set]  { $chance ->
                    [1] Вызывает
                    *[other] вызывает
                } нокдаун как минимум на {NATURALFIXED($time, 3)} сек. без накопления
        [remove]{ $chance ->
                    [1] Снимает
                    *[other] снимает
                } нокдаун на {NATURALFIXED($time, 3)} сек.
    }

entity-effect-guidebook-set-solution-temperature-effect = { $chance ->
        [1] Устанавливает
        *[other] устанавливает
    } температуру раствора ровно на {NATURALFIXED($temperature, 2)} K

entity-effect-guidebook-adjust-solution-temperature-effect = { $chance ->
        [1] { $deltasign ->
                [1] Добавляет
                *[-1] Убирает
            }
        *[other]
            { $deltasign ->
                [1] добавляет
                *[-1] убирает
            }
    } тепло { $deltasign ->
        [1] в раствор, пока температура не достигнет значения не более {NATURALFIXED($maxtemp, 2)} K
        *[-1] из раствора, пока температура не достигнет значения не менее {NATURALFIXED($mintemp, 2)} K
    }

entity-effect-guidebook-adjust-reagent-reagent = { $chance ->
        [1] { $deltasign ->
                [1] Добавляет
                *[-1] Убирает
            }
        *[other]
            { $deltasign ->
                [1] добавляет
                *[-1] убирает
            }
    } {$reagent} в количестве {NATURALFIXED($amount, 2)} ед. { $deltasign ->
        [1] в раствор
        *[-1] из раствора
    }

entity-effect-guidebook-adjust-reagent-group = { $chance ->
        [1] { $deltasign ->
                [1] Добавляет
                *[-1] Убирает
            }
        *[other]
            { $deltasign ->
                [1] добавляет
                *[-1] убирает
            }
    } реагенты группы {$group} в количестве {NATURALFIXED($amount, 2)} ед. { $deltasign ->
        [1] в раствор
        *[-1] из раствора
    }

entity-effect-guidebook-adjust-temperature = { $chance ->
        [1] { $deltasign ->
                [1] Добавляет
                *[-1] Убирает
            }
        *[other]
            { $deltasign ->
                [1] добавляет
                *[-1] убирает
            }
    } {POWERJOULES($amount)} тепла { $deltasign ->
        [1] телу, в котором находится
        *[-1] из тела, в котором находится
    }

entity-effect-guidebook-chem-cause-disease = { $chance ->
        [1] Вызывает
        *[other] вызывает
    } болезнь { $disease }

entity-effect-guidebook-chem-cause-random-disease = { $chance ->
        [1] Вызывает
        *[other] вызывает
    } болезни { $diseases }

entity-effect-guidebook-jittering = { $chance ->
        [1] Вызывает
        *[other] вызывает
    } дрожь

entity-effect-guidebook-clean-bloodstream = { $chance ->
        [1] Очищает
        *[other] очищает
    } кровоток от других химикатов

entity-effect-guidebook-cure-disease = { $chance ->
        [1] Лечит
        *[other] лечит
    } болезни

entity-effect-guidebook-eye-damage = { $chance ->
        [1] { $deltasign ->
                [1] Наносит урон глазам
                *[-1] Лечит повреждения глаз
            }
        *[other]
            { $deltasign ->
                [1] наносит урон глазам
                *[-1] лечит повреждения глаз
            }
    }

entity-effect-guidebook-vomit = { $chance ->
        [1] Вызывает
        *[other] вызывает
    } рвоту

entity-effect-guidebook-create-gas = { $chance ->
        [1] Создаёт
        *[other] создаёт
    } { $gas } в количестве { $moles } { $moles ->
        [one] моль
        [few] моля
        [many] молей
       *[other] моля
    }

entity-effect-guidebook-drunk = { $chance ->
        [1] Вызывает
        *[other] вызывает
    } опьянение

entity-effect-guidebook-electrocute = { $chance ->
        [1] { $stuns ->
            [true] Электрошокирует метаболизатор
            *[false] Бьёт метаболизатор током
            }
        *[other] { $stuns ->
            [true] электрошокирует метаболизатор
            *[false] бьёт метаболизатор током
            }
    } в течение {NATURALFIXED($time, 3)} { $time ->
        [one] секунды
        [few] секунд
        [many] секунд
       *[other] секунды
    }

entity-effect-guidebook-emote = { $chance ->
        [1] Заставит
        *[other] заставит
    } метаболизатор выполнить эмоцию [bold][color=white]{$emote}[/color][/bold]

entity-effect-guidebook-extinguish-reaction = { $chance ->
        [1] Тушит
        *[other] тушит
    } огонь

entity-effect-guidebook-flammable-reaction = { $chance ->
        [1] Повышает
        *[other] повышает
    } воспламеняемость

entity-effect-guidebook-ignite = { $chance ->
        [1] Поджигает
        *[other] поджигает
    } метаболизатор

entity-effect-guidebook-make-sentient = { $chance ->
        [1] Наделяет
        *[other] наделяет
    } метаболизатор разумом

entity-effect-guidebook-make-polymorph = { $chance ->
        [1] Превращает
        *[other] превращает
    } метаболизатор в { $entityname }

entity-effect-guidebook-modify-bleed-amount = { $chance ->
        [1] { $deltasign ->
                [1] Вызывает
                *[-1] Уменьшает
            }
        *[other] { $deltasign ->
                    [1] вызывает
                    *[-1] уменьшает
                 }
    } кровотечение

entity-effect-guidebook-modify-blood-level = { $chance ->
        [1] { $deltasign ->
                [1] Повышает
                *[-1] Понижает
            }
        *[other] { $deltasign ->
                    [1] повышает
                    *[-1] понижает
                 }
    } уровень крови

entity-effect-guidebook-paralyze = { $chance ->
        [1] Парализует
        *[other] парализовать
    } метаболизатора как минимум на {NATURALFIXED($time, 3)} { $time ->
        [one] секунду
        [few] секунды
        [many] секунд
       *[other] секунды
    }

entity-effect-guidebook-movespeed-modifier = { $chance ->
        [1] Изменяет
        *[other] изменять
    } скорость передвижения с коэффициентом {NATURALFIXED($sprintspeed, 3)}x как минимум на {NATURALFIXED($time, 3)} { $time ->
        [one] секунду
        [few] секунды
        [many] секунд
       *[other] секунды
    }

entity-effect-guidebook-reset-narcolepsy = { $chance ->
        [1] Временно подавляет
        *[other] временно подавлять
    } нарколепсию

entity-effect-guidebook-wash-cream-pie-reaction = { $chance ->
        [1] Смывает
        *[other] смывать
    } кремовый пирог с лица

entity-effect-guidebook-cure-zombie-infection = { $chance ->
        [1] Лечит
        *[other] лечить
    } текущую зомби-инфекцию

entity-effect-guidebook-cause-zombie-infection = { $chance ->
        [1] Даёт
        *[other] давать
    } существу зомби-инфекцию

entity-effect-guidebook-innoculate-zombie-infection = { $chance ->
        [1] Лечит текущую зомби-инфекцию и даёт иммунитет к будущим заражениям
        *[other] лечить текущую зомби-инфекцию и давать иммунитет к будущим заражениям
    }

entity-effect-guidebook-reduce-rotting = { $chance ->
        [1] Восстанавливает
        *[other] восстанавливать
    } {NATURALFIXED($time, 3)} { $time ->
        [one] секунду
        [few] секунды
        [many] секунд
       *[other] секунды
    } гниения

entity-effect-guidebook-area-reaction = { $chance ->
        [1] Вызывает
        *[other] вызывать
    } дымовую или пенную реакцию на {NATURALFIXED($duration, 3)} { $duration ->
        [one] секунду
        [few] секунды
        [many] секунд
       *[other] секунды
    }

entity-effect-guidebook-add-to-solution-reaction = { $chance ->
        [1] Вызывает
        *[other] вызывать
    } добавление {$reagent} в его внутренний контейнер раствора

entity-effect-guidebook-artifact-unlock = { $chance ->
        [1] Помогает
        *[other] помогать
    } разблокировать инопланетный артефакт.

entity-effect-guidebook-artifact-durability-restore = Восстанавливает {$restored} прочности в активных узлах инопланетного артефакта.

entity-effect-guidebook-plant-attribute = { $chance ->
        [1] Изменяет
        *[other] изменять
    } {$attribute} на {$positive ->
        [false] [color=red]{$amount}[/color]
        *[true] [color=green]{$amount}[/color]
    }

entity-effect-guidebook-plant-cryoxadone = { $chance ->
        [1] Омолаживает
        *[other] омолаживать
    } растение в зависимости от возраста растения и времени его роста

entity-effect-guidebook-plant-phalanximine = { $chance ->
        [1] Восстанавливает
        *[other] восстанавливать
    } жизнеспособность растения, ставшего нежизнеспособным из-за мутации

entity-effect-guidebook-plant-diethylamine = { $chance ->
        [1] Увеличивает
        *[other] увеличить
    } продолжительность жизни и/или базовое здоровье растения с шансом 10% для каждого

entity-effect-guidebook-plant-robust-harvest = { $chance ->
        [1] Повышает
        *[other] повысить
    } потенцию растения на {$increase} вплоть до максимума {$limit}. Заставляет растение терять семена, когда потенция достигает {$seedlesstreshold}. Попытка повысить потенцию сверх {$limit} может с шансом 10% снизить урожайность

entity-effect-guidebook-plant-seeds-add = { $chance ->
        [1] Восстанавливает
        *[other] восстановить
    } семена растения

entity-effect-guidebook-plant-seeds-remove = { $chance ->
        [1] Удаляет
        *[other] удалить
    } семена растения

entity-effect-guidebook-plant-change-trait = { $chance ->
        [1] { $change ->
            [Add] добавляет {$trait} растению
            [Remove] удаляет {$trait} у растения
            [Toggle] переключает {$trait} у растения
            *[other] изменяет {$trait} у растения
        }
        *[other] { $change ->
            [Add] добавить {$trait} растению
            [Remove] удалить {$trait} у растения
            [Toggle] переключить {$trait} у растения
            *[other] изменить {$trait} у растения
        }
    }

entity-effect-guidebook-plant-mutate-exude-gasses = { $chance ->
        [1] Мутирует
        *[other] мутировать
    } растение, заставляя его выделять газы в количестве от {$minValue} до {$maxValue} моль

entity-effect-guidebook-plant-mutate-consume-gasses = { $chance ->
        [1] Мутирует
        *[other] мутировать
    } растение, заставляя его потреблять газы в количестве от {$minValue} до {$maxValue} моль

entity-effect-guidebook-plant-mutate-chemicals = { $chance ->
        [1] Мутирует
        *[other] мутировать
    } растение, чтобы оно производило {$name}

entity-effect-guidebook-add-reagent-to-bloodstream = { $chance ->
        [1] Вводит
        *[other] ввести
    } {$reagent} в количестве {$quantity} непосредственно в кровоток

entity-effect-disarm = { $chance ->
        [1] Обезоруживает
        *[other] обезоруживает
    } сущность

entity-effect-guidebook-make-trap-in-container = { $chance ->
        [1] Запирает
        *[other] запирает
    } метаболизатора внутри { $entityname }
