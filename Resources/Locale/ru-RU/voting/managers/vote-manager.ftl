# Displayed as initiator of vote when no user creates the vote
ui-vote-initiator-server = Сервер

## Default.Votes

ui-vote-restart-title = Перезапуск раунда
ui-vote-restart-succeeded = Голосование за перезапуск прошло успешно.
ui-vote-restart-failed = Голосование за перезапуск провалилось (требуется { TOSTRING($ratio, "P0") }).
ui-vote-restart-fail-not-enough-ghost-players = Голосование за перезапуск не удалось: для его начала требуется не менее { $ghostPlayerRequirement }% игроков-призраков. Сейчас призраков недостаточно.
ui-vote-restart-yes = Да
ui-vote-restart-no = Нет
ui-vote-restart-abstain = Воздержаться

ui-vote-gamemode-title = Следующий режим
ui-vote-gamemode-tie = Ничья в голосовании за режим! Выбираем... { $picked }
ui-vote-gamemode-win = В голосовании за режим побеждает { $winner }!

ui-vote-map-title = Следующая карта
ui-vote-map-tie = Ничья в голосовании за карту! Выбираем... { $picked }
ui-vote-map-win = В голосовании за карту побеждает { $winner }!
ui-vote-map-notlobby = Голосование за карты доступно только в предраундовом лобби!
ui-vote-map-notlobby-time = Голосование за карты доступно только в предраундовом лобби, до конца которого осталось { $time }!
ui-vote-map-invalid = После голосования за карту вариант { $winner } стал недействительным и не будет выбран!

# Votekick votes
ui-vote-votekick-unknown-initiator = Игрок
ui-vote-votekick-unknown-target = Неизвестный игрок
ui-vote-votekick-title = { $initiator } запустил голосование за кик игрока: { $targetEntity }. Причина: { $reason }
ui-vote-votekick-yes = Да
ui-vote-votekick-no = Нет
ui-vote-votekick-abstain = Воздержаться
ui-vote-votekick-success = Голосование за кик игрока { $target } прошло успешно. Причина: { $reason }
ui-vote-votekick-failure = Голосование за кик игрока { $target } провалилось. Причина: { $reason }
ui-vote-votekick-not-enough-eligible = Недостаточно подходящих избирателей онлайн для запуска голосования за кик: { $voters }/{ $requirement }
ui-vote-votekick-server-cancelled = Голосование за кик игрока { $target } было отменено сервером.
