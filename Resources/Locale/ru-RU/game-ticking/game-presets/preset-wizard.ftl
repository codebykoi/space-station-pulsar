## Survivor

roles-antag-survivor-name = Выживший
# It's a Halo reference
roles-antag-survivor-objective = Текущая задача: выжить

survivor-role-greeting =
    Вы — Выживший. Прежде всего вам нужно живым добраться до Центрального Командования.
    Соберите столько огневой мощи, сколько потребуется для гарантии выживания.
    Не доверяйте никому.

survivor-round-end-dead-count =
    {
        $deadCount ->
            [one] [color=red]{$deadCount}[/color] выживший погиб.
            [few] [color=red]{$deadCount}[/color] выживших погибло.
            [many] [color=red]{$deadCount}[/color] выживших погибло.
            *[other] [color=red]{$deadCount}[/color] выживших погибло.
    }

survivor-round-end-alive-count =
    {
        $aliveCount ->
            [one] [color=yellow]{$aliveCount}[/color] выживший остался на станции.
            [few] [color=yellow]{$aliveCount}[/color] выживших осталось на станции.
            [many] [color=yellow]{$aliveCount}[/color] выживших осталось на станции.
            *[other] [color=yellow]{$aliveCount}[/color] выживших осталось на станции.
    }

survivor-round-end-alive-on-shuttle-count =
    {
        $aliveCount ->
            [one] [color=green]{$aliveCount}[/color] выживший спасся.
            [few] [color=green]{$aliveCount}[/color] выживших спаслось.
            [many] [color=green]{$aliveCount}[/color] выживших спаслось.
            *[other] [color=green]{$aliveCount}[/color] выживших спаслось.
    }

## Wizard

objective-issuer-swf = [color=turquoise]Федерация Космических Волшебников[/color]

wizard-title = Волшебник
wizard-description = На станции волшебник! Никогда не знаешь, что он выкинет.

roles-antag-wizard-name = Волшебник
roles-antag-wizard-objective = Используй своё мастерство в тайных искусствах, чтобы сеять хаос и раздор.

wizard-role-greeting =
    Настало время волшебства!
    Напряжённость между Федерацией Космических Волшебников и Нанотрейзен растёт. Тебя выбрали нанести визит на одну из космических станций Нанотрейзен и «напомнить» им, почему с волшебниками лучше не связываться.
    Сей хаос и разрушение! Что именно делать — решать тебе, но помни: твоё начальство хочет, чтобы ты выбрался живым.

wizard-round-end-name = волшебник
