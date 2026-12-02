nukeops-title = Ядерные оперативники
nukeops-description = Ядерные оперативники нацелились на станцию. Не дайте им взвести и подорвать боеголовку — защищайте диск ядерной аутентификации!

nukeops-welcome =
    Вы — ядерный оперативник. Ваша цель — взорвать {$station} и превратить её в груду обломков. Ваше начальство, Синдикат, снабдило вас всем необходимым для выполнения задачи.
    Операция «{$name}» начинается! Смерть Нанотрейзен!
nukeops-briefing = Задача проста: доставить заряд и уйти до его детонации. Приступайте к операции.

nukeops-opsmajor = [color=crimson]Крупная победа Синдиката![/color]
nukeops-opsminor = [color=crimson]Малая победа Синдиката![/color]
nukeops-neutral = [color=yellow]Нейтральный исход![/color]
nukeops-crewminor = [color=green]Малая победа экипажа![/color]
nukeops-crewmajor = [color=green]Крупная победа экипажа![/color]

nukeops-cond-nukeexplodedoncorrectstation = Ядерным оперативникам удалось взорвать станцию.
nukeops-cond-nukeexplodedonnukieoutpost = Аванпост ядерных оперативников был уничтожен ядерным взрывом!
nukeops-cond-nukeexplodedonincorrectlocation = Ядерная бомба взорвалась вне станции.
nukeops-cond-nukeactiveinstation = Ядерная бомба осталась взведённой на станции.
nukeops-cond-nukeactiveatcentcom = Ядерная бомба была взведена и доставлена в Центральное Командование!
nukeops-cond-nukediskoncentcom = Экипаж сбежал вместе с диском ядерной аутентификации.
nukeops-cond-nukedisknotoncentcom = Экипаж бросил диск ядерной аутентификации.
nukeops-cond-nukiesabandoned = Ядерные оперативники были брошены.
nukeops-cond-allnukiesdead = Все ядерные оперативники погибли.
nukeops-cond-somenukiesalive = Часть ядерных оперативников погибла.
nukeops-cond-allnukiesalive = Ни один ядерный оперативник не погиб.

nukeops-disk-location-title = Конечное местоположение диска:
nukeops-disk-carried-by = {" "}несёт [color=White]{$name}[/color], [color=orange]{$job}[/color], {$location} { $user ->
        [unknown] { "" }
        *[other] ([color=gray]{$user}[/color])
    }

storage-hierarchy-list = { $items-left ->
      [0] { $existing-text } { $item },
      *[other] { $existing-text } { $item }, в
    }

nukeops-list-start = Ядерные оперативники:
nukeops-list-name = - [color=White]{$name}[/color]
nukeops-list-name-user = - [color=White]{$name}[/color] ([color=gray]{$user}[/color])
nukeops-not-enough-ready-players = Недостаточно готовых игроков! Готовы {$readyPlayersCount} игроков из {$minimumPlayers} необходимых. Нельзя начать «Ядерные оперативники».
nukeops-no-one-ready = Ни один игрок не готов! Нельзя начать «Ядерные оперативники».

nukeops-role-commander = Командир
nukeops-role-agent = Санитар
nukeops-role-operator = Оператор
