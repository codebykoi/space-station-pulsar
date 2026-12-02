# UI
admin-notes-title = Заметки об игроке {$player}
admin-notes-new-note = Новая заметка
admin-notes-show-more = Показать ещё
admin-notes-for = Заметка для: {$player}
admin-notes-id = ID: {$id}
admin-notes-type = Тип: {$type}
admin-notes-severity = Серьёзность: {$severity}
admin-notes-secret = Секретная
admin-notes-notsecret = Не секретная
admin-notes-expires = Истекает: {$expires}
admin-notes-expires-never = Бессрочная
admin-notes-edited-never = Никогда
admin-notes-round-id = ID раунда: {$id}
admin-notes-round-id-unknown = ID раунда: неизвестен
admin-notes-created-by = Создано: {$author}
admin-notes-created-at = Дата создания: {$date}
admin-notes-last-edited-by = Последнее изменение: {$author}
admin-notes-last-edited-at = Дата последнего изменения: {$date}
admin-notes-edit = Изменить
admin-notes-delete = Удалить
admin-notes-hide = Скрыть
admin-notes-delete-confirm = Подтвердить удаление
admin-notes-edited = Последнее изменение: {$author}, {$date}
admin-notes-unbanned = Разбанен {$admin}, {$date}
admin-notes-message-desc = [color=white]С тех пор как вы последний раз играли на этом сервере, вы получили { $count ->
        [one] административное сообщение
        [few] административных сообщения
        [many] административных сообщений
       *[other] административного сообщения
    }.[/color]
admin-notes-message-admin = От [bold]{ $admin }[/bold], написано { TOSTRING($date, "f") }:
admin-notes-message-wait = Кнопка принятия станет доступна через { $time ->
    [one] {$time} секунду
    [few] {$time} секунды
    [many] {$time} секунд
    *[other] {$time} секунды
    }.
admin-notes-message-accept = Отклонить навсегда
admin-notes-message-dismiss = Отклонить на время
admin-notes-message-seen = Просмотрено
admin-notes-banned-from = Забанен: 
admin-notes-the-server = сервер
admin-notes-permanently = навсегда
admin-notes-days = { $days ->
        [one] {$days} день
        [few] {$days} дня
        [many] {$days} дней
       *[other] {$days} дней
    }
admin-notes-hours = { $hours ->
        [one] {$hours} час
        [few] {$hours} часа
        [many] {$hours} часов
       *[other] {$hours} часов
    }
admin-notes-minutes = { $minutes ->
        [one] {$minutes} минута
        [few] {$minutes} минуты
        [many] {$minutes} минут
       *[other] {$minutes} минут
    }

# Note editor UI
admin-note-editor-title-new = Создание новой заметки (игрок: {$player})
admin-note-editor-title-existing = Редактирование заметки {$id} (игрок: {$player}, автор: {$author})
admin-note-editor-pop-out = Открепить
admin-note-editor-secret = Секретная?
admin-note-editor-secret-tooltip = Если отметить это, заметка не будет видна игроку
admin-note-editor-type-note = Заметка
admin-note-editor-type-message = Сообщение
admin-note-editor-type-watchlist = Список наблюдения
admin-note-editor-type-server-ban = Бан на сервере
admin-note-editor-type-role-ban = Бан на роль
admin-note-editor-severity-select = Выбрать
admin-note-editor-severity-none = Нет
admin-note-editor-severity-low = Низкая
admin-note-editor-severity-medium = Средняя
admin-note-editor-severity-high = Высокая
admin-note-editor-expiry-checkbox = Бессрочно?
admin-note-editor-expiry-checkbox-tooltip = Отметьте, чтобы срок истёк
admin-note-editor-expiry-label = Истекает через:
admin-note-editor-expiry-label-params = Истекает: {$date} (через {$expiresIn})
admin-note-editor-expiry-label-expired = Истёк
admin-note-editor-expiry-placeholder = Введите время истечения (целое число).
admin-note-editor-submit = Отправить
admin-note-editor-submit-confirm = Вы уверены?

# Time
admin-note-button-minutes = Минуты
admin-note-button-hours = Часы
admin-note-button-days = Дни
admin-note-button-weeks = Недели
admin-note-button-months = Месяцы
admin-note-button-years = Годы
admin-note-button-centuries = Века


# Verb
admin-notes-verb-text = Открыть админ-заметки

# Watchlist and message login
admin-notes-watchlist = Список наблюдения за {$player}: {$message}
admin-notes-new-message = Вы получили сообщение от администратора {$admin}: {$message}
admin-notes-fallback-admin-name = [Система]

# Admin remarks
admin-remarks-command-description = Открывает страницу примечаний администрации
admin-remarks-command-error = Примечания администрации отключены
admin-remarks-title = Примечания администрации

# Misc
system-user = [Система]
