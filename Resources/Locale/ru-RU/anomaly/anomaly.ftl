anomaly-component-contact-damage = Аномалия сжигает вашу кожу!

anomaly-vessel-component-anomaly-assigned = Аномалия привязана к сосуду.
anomaly-vessel-component-not-assigned = Этот сосуд не привязан ни к одной аномалии. Попробуйте применить к нему сканер.
anomaly-vessel-component-assigned = Этот сосуд сейчас привязан к аномалии.

anomaly-particles-delta = Дельта-частицы
anomaly-particles-epsilon = Эпсилон-частицы
anomaly-particles-zeta = Дзета-частицы
anomaly-particles-omega = Омега-частицы
anomaly-particles-sigma = Сигма-частицы

anomaly-scanner-component-scan-complete = Сканирование завершено!

anomaly-scanner-ui-title = сканер аномалий
anomaly-scanner-no-anomaly = Аномалия в данный момент не просканирована.
anomaly-scanner-severity-percentage = Текущая серьёзность: [color=gray]{$percent}[/color]
anomaly-scanner-severity-percentage-unknown = Текущая серьёзность: [color=red]ОШИБКА[/color]
anomaly-scanner-stability-low = Текущее состояние аномалии: [color=gold]Затухает[/color]
anomaly-scanner-stability-medium = Текущее состояние аномалии: [color=forestgreen]Стабильна[/color]
anomaly-scanner-stability-high = Текущее состояние аномалии: [color=crimson]Растёт[/color]
anomaly-scanner-stability-unknown = Текущее состояние аномалии: [color=red]ОШИБКА[/color]
anomaly-scanner-point-output = Выработка очков: [color=gray]{$point}[/color]
anomaly-scanner-point-output-unknown = Выработка очков: [color=red]ОШИБКА[/color]
anomaly-scanner-particle-readout = Анализ реакций частиц:
anomaly-scanner-particle-danger = - [color=crimson]Тип опасности:[/color] {$type}
anomaly-scanner-particle-unstable = - [color=plum]Тип нестабильности:[/color] {$type}
anomaly-scanner-particle-containment = - [color=goldenrod]Тип сдерживания:[/color] {$type}
anomaly-scanner-particle-transformation = - [color=#6b75fa]Тип трансформации:[/color] {$type}
anomaly-scanner-particle-danger-unknown = - [color=crimson]Тип опасности:[/color] [color=red]ОШИБКА[/color]
anomaly-scanner-particle-unstable-unknown = - [color=plum]Нестабильный тип:[/color] [color=red]ОШИБКА[/color]
anomaly-scanner-particle-containment-unknown = - [color=goldenrod]Тип сдерживания:[/color] [color=red]ОШИБКА[/color]
anomaly-scanner-particle-transformation-unknown = - [color=#6b75fa]Тип трансформации:[/color] [color=red]ОШИБКА[/color]
anomaly-scanner-pulse-timer = Время до следующего импульса: [color=gray]{$time}[/color]
anomaly-scanner-doafter-examine = { CAPITALIZE(SUBJECT($user)) } [color=plum]{ GENDER($user) ->
        [male] сканирует аномалию
        [female] сканирует аномалию
        [epicene] сканируют аномалию
       *[other] сканирует аномалию
    }[/color].

anomaly-gorilla-core-slot-name = Ядро аномалии
anomaly-gorilla-charge-none = Внутри нет [bold]ядра аномалии[/bold].
anomaly-gorilla-charge-limit = Осталось [color={$count ->
        [3]green
        [2]yellow
        [1]orange
        [0]red
       *[other]purple
    }]{$count} {$count ->
        [one]заряд
        [few]заряда
        [many]зарядов
       *[other]заряда
    }[/color].
anomaly-gorilla-charge-infinite = У него [color=gold]бесконечный заряд[/color]. [italic]Пока что...[/italic]

anomaly-sync-connected = Аномалия успешно подключена
anomaly-sync-disconnected = Связь с аномалией потеряна!
anomaly-sync-no-anomaly = В радиусе действия нет аномалий.
anomaly-sync-examine-connected = Оно [color=darkgreen]подключено[/color] к аномалии.
anomaly-sync-examine-not-connected = Оно [color=darkred]не подключено[/color] к аномалии.
anomaly-sync-connect-verb-text = Подключить аномалию
anomaly-sync-connect-verb-message = Прикрепить ближайшую аномалию к устройству: {$machine}.
anomaly-sync-disconnect-verb-text = Отсоединить аномалию
anomaly-sync-disconnect-verb-message = Отсоединить подключённую аномалию от устройства: {$machine}.

anomaly-generator-ui-title = Генератор аномалий
anomaly-generator-fuel-display = Топливо:
anomaly-generator-cooldown = Перезарядка: [color=gray]{$time}[/color]
anomaly-generator-no-cooldown = Перезарядка: [color=gray]Завершена[/color]
anomaly-generator-yes-fire = Статус: [color=forestgreen]Готов[/color]
anomaly-generator-no-fire = Статус: [color=crimson]Не готов[/color]
anomaly-generator-generate = Сгенерировать аномалию
anomaly-generator-charges = {$charges ->
        [one] {$charges} заряд
        [few] {$charges} заряда
        [many] {$charges} зарядов
       *[other] {$charges} заряда
    }
anomaly-generator-announcement = Аномалия сгенерирована!

anomaly-command-pulse = Посылает импульс целевой аномалии
anomaly-command-supercritical = Вводит целевую аномалию в сверхкритическое состояние

# Flavor text on the footer
anomaly-generator-flavor-left = Аномалия может появиться прямо внутри оператора.
anomaly-generator-flavor-right = v1.1

anomaly-behavior-unknown = [color=red]ОШИБКА. Невозможно прочитать.[/color]

anomaly-behavior-title = Анализ поведенческих отклонений:
anomaly-behavior-point = [color=gold]Аномалия приносит {$mod}% очков[/color]

anomaly-behavior-safe = [color=forestgreen]Аномалия чрезвычайно стабильна. Пульсации крайне редки.[/color]
anomaly-behavior-slow = [color=forestgreen]Пульсации происходят значительно реже.[/color]
anomaly-behavior-light = [color=forestgreen]Мощность пульсаций значительно снижена.[/color]
anomaly-behavior-balanced = Отклонений поведения не обнаружено.
anomaly-behavior-delayed-force = Частота пульсаций значительно снижена, но их мощность повышена.
anomaly-behavior-rapid = Частота пульсаций гораздо выше, но их сила ослаблена.
anomaly-behavior-reflect = Обнаружено защитное покрытие.
anomaly-behavior-nonsensivity = Обнаружена слабая реакция на частицы.
anomaly-behavior-sensivity = Обнаружена усиленная реакция на частицы.
anomaly-behavior-invisibility = Обнаружено искажение световых волн.
anomaly-behavior-secret = Обнаружены помехи. Некоторые данные невозможно прочитать.
anomaly-behavior-inconstancy = [color=crimson]Обнаружена непостоянность. Типы частиц могут меняться со временем.[/color]
anomaly-behavior-fast = [color=crimson]Частота пульсации сильно возросла.[/color]
anomaly-behavior-strenght = [color=crimson]Мощность пульсации значительно возросла.[/color]
anomaly-behavior-moving = [color=crimson]Обнаружена нестабильность координат.[/color]
anomaly-secret-admin = [color=red](ОШИБКА)[/color]
