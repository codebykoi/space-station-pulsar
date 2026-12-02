
gun-selected-mode-examine = Текущий режим стрельбы: [color={$color}]{$mode}[/color].
gun-fire-rate-examine = Скорострельность: [color={$color}]{$fireRate}[/color] в секунду.
gun-selector-verb = Переключить на {$mode}
gun-selected-mode = Выбран режим: {$mode}
gun-disabled = Вы не можете пользоваться оружием!
gun-set-fire-mode-examine = Установлен режим [color=yellow]{$mode}[/color].
gun-set-fire-mode-popup = Переключено на {$mode}
gun-magazine-whitelist-fail = Это не подойдёт к оружию!
gun-magazine-fired-empty = Патроны кончились!

# SelectiveFire
gun-SemiAuto = полуавтомат
gun-Burst = Очередь
gun-FullAuto = Автоматический огонь

# BallisticAmmoProvider
gun-ballistic-cycle = Передёрнуть затвор
gun-ballistic-cycled = Затвор передёрнут
gun-ballistic-cycled-empty = Затвор передёрнут (пусто)
gun-ballistic-transfer-invalid = {CAPITALIZE($ammoEntity)} не помещается в {$targetEntity}!
gun-ballistic-transfer-empty = {CAPITALIZE($entity)}: патронов нет.
gun-ballistic-transfer-target-full = {CAPITALIZE($entity)}: уже полный боекомплект.

# CartridgeAmmo
gun-cartridge-spent = Он [color=red]отстрелян[/color].
gun-cartridge-unspent = Он [color=lime]не отстрелян[/color].

# BatteryAmmoProvider
gun-battery-examine = Заряда хватит на [color={$color}]{ $count ->
        [one] {$count} выстрел
        [few] {$count} выстрела
        [many] {$count} выстрелов
       *[other] {$count} выстрела
    }[/color].

# CartridgeAmmoProvider
gun-chamber-bolt-ammo = Затвор не закрыт
gun-chamber-bolt = Состояние затвора: [color={$color}]{$bolt}[/color].
gun-chamber-bolt-closed = Закрытый затвор
gun-chamber-bolt-opened = Открытый затвор
gun-chamber-bolt-close = Закрыть затвор
gun-chamber-bolt-open = Открыть затвор
gun-chamber-bolt-closed-state = открыт
gun-chamber-bolt-open-state = закрыт
gun-chamber-rack = Передёрнуть затвор

# MagazineAmmoProvider
gun-magazine-examine = Осталось выстрелов: [color={$color}]{$count}[/color].

# RevolverAmmoProvider
gun-revolver-empty = Пустой револьвер
gun-revolver-full = Револьвер заряжен
gun-revolver-insert = Вставлено
gun-revolver-spin = Крутить револьвер
gun-revolver-spun = Прокручен
gun-speedloader-empty = Спидлоадер пуст

# GunSpreadModifier
examine-gun-spread-modifier-reduction = Разброс снижен на [color=yellow]{$percentage}%[/color].
examine-gun-spread-modifier-increase = Разброс увеличен на [color=yellow]{$percentage}%[/color].

gun-access-locked = {$target}: доступ заблокирован!
gun-toggle-on = {$target} включается.
gun-toggle-off = {$target} выключается.
gun-not-anchored = { GENDER($target) ->
        [male] {$target} не закреплён на полу!
        [female] {$target} не закреплена на полу!
        [epicene] {$target} не закреплены на полу!
       *[other] {$target} не закреплено на полу!
    }
gun-network-ammo-examine = Текущий тип снаряда: [color=yellow]{$ammo}[/color].
