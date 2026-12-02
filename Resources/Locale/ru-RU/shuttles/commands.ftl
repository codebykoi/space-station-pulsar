# FTLdiskburner
cmd-ftldisk-desc = Создаёт диск с координатами БСС для полёта к карте, на которой находится указанный EntityID
cmd-ftldisk-help = ftldisk [EntityID]

cmd-ftldisk-no-transform = У сущности {$destination} нет компонента Transform!
cmd-ftldisk-no-map = Сущность {$destination} не находится на карте!
cmd-ftldisk-no-map-comp = Сущность {$destination} каким-то образом находится на карте {$map} без компонента карты.
cmd-ftldisk-map-not-init = Сущность {$destination} находится на карте {$map}, которая не инициализирована! Убедитесь, что инициализация безопасна, затем сначала инициализируйте карту, иначе игроки застрянут на месте!
cmd-ftldisk-map-paused = Сущность {$desintation} находится на карте {$map}, которая стоит на паузе! Сначала снимите карту с паузы, иначе игроки застрянут на месте.
cmd-ftldisk-planet = Сущность {$desintation} находится на планетарной карте {$map}, для неё потребуется точка БСС. Возможно, она уже существует.
cmd-ftldisk-already-dest-not-enabled = Сущность {$destination} находится на карте {$map}, у которой уже есть FTLDestinationComponent, но он не включён! Включите его вручную для надёжности.
cmd-ftldisk-requires-ftl-point = Сущность {$destination} находится на карте {$map}, для полёта к которой требуется точка БСС! Возможно, она уже существует.

cmd-ftldisk-hint = netID карты
