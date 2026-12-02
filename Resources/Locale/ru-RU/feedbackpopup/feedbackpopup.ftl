feedbackpopup-window-name = Запрос обратной связи

feedbackpopup-control-button-text = Открыть ссылку

feedbackpopup-control-total-surveys = {$num ->
        [one] {$num} запись
        [few] {$num} записи
        [many] {$num} записей
       *[other] {$num} записи
    }
feedbackpopup-control-no-entries = Нет записей
feedbackpopup-control-ui-footer = Расскажите, что вы думаете!

# Command strings
command-description-openfeedbackpopup = Открывает окно запроса обратной связи.
command-description-feedback-show = Открывает окно запроса обратной связи для указанных сессий.
command-description-feedback-add = Добавляет прототип запроса обратной связи указанным клиентам и открывает окно, если у клиента этого прототипа ещё не было.
command-description-feedback-remove = Удаляет прототип запроса обратной связи у указанных клиентов.

feedbackpopup-give-command-name = givefeedbackpopup
feedbackpopup-show-command-name = showfeedbackpopup
cmd-givefeedbackpopup-desc = Выдаёт выбранному игроку запрос обратной связи.
cmd-givefeedbackpopup-help = Использование: givefeedbackpopup <playerUid> <prototypeId>
cmd-showfeedbackpopup-desc = Открывает окно запроса обратной связи.
cmd-showfeedbackpopup-help = Использование: showfeedbackpopup
feedbackpopup-command-error-invalid-proto = Некорректный прототип всплывающего окна обратной связи.
feedbackpopup-command-error-popup-send-fail = Не удалось отправить всплывающее окно! Вероятно, к указанной сущности не привязан разум.
feedbackpopup-command-success = Всплывающее окно отправлено!
feedbackpopup-command-hint-playerUid = <playerUid>
feedbackpopup-command-hint-protoId = <prototypeId>
