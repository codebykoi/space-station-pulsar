### Localization used for the invoke verb command.
# Mostly help + error messages.

invoke-verb-command-description = Вызывает у сущности глагол с указанным именем, используя сущность игрока в качестве источника.
invoke-verb-command-help = invokeverb <playerUid | "self"> <targetUid> <verbName | "interaction" | "activation" | "alternative">

invoke-verb-command-invalid-args = invokeverb принимает 2 аргумента.

invoke-verb-command-invalid-player-uid = Не удалось разобрать uid игрока, либо не было передано "self".
invoke-verb-command-invalid-target-uid = Не удалось разобрать uid цели.

invoke-verb-command-invalid-player-entity = Указанный uid игрока не соответствует существующей сущности.
invoke-verb-command-invalid-target-entity = Указанный uid цели не соответствует существующей сущности.

invoke-verb-command-success = Вызван глагол «{ $verb }». Цель: { $target }. Пользователь: { $player }.

invoke-verb-command-verb-not-found = Глагол «{ $verb }» не найден. Цель: { $target }.
