# queue panel
queue-title = Очередь
queue-history = История
queue-now-playing = Сейчас играет
playing-open-lyrics = Открыть текст
lyrics-centre = Текст по центру
lyrics-centre-leave = Назад к обложке
friends-title = Активность друзей
friends-now = Сейчас
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Вы, { $name }: { $title }, { $artists }
friends-you = Вы
friends-loading = Смотрим, что слушают друзья…
friends-empty = Сейчас никто из друзей не активен
friends-empty-detail = Здесь появятся люди, на которых вы подписаны, когда они поделятся тем, что слушают.
friends-failed = Не удалось загрузить активность друзей
friends-failed-detail = В музыкальном сервисе это неофициальная функция, поэтому она может работать не всегда.
queue-from = Из
queue-from-radio = Радио: { $name }
queue-next-in-queue = Следующие в очереди
queue-up-next = Далее
queue-reset = Сбросить
queue-clear = Очистить
queue-save = Сохранить как плейлист
player-add-to-playlist = Добавить в плейлист
queue-added-by = Добавил(а): { $name }
queue-empty = Очередь пуста
queue-similar = Похожие треки
queue-radio = Автовоспроизведение похожих треков
queue-recommended = Рекомендовано умным перемешиванием
queue-return-playing = К текущему треку
queue-peek-next = Далее
queue-peek-open = Открыть очередь

# player bar
player-nothing-playing = Ничего не играет
player-shuffle = Перемешать
player-shuffle-on = Перемешивание включено
player-shuffle-smart = Умное перемешивание
player-repeat = Повтор
player-repeat-all = Повторять всё
player-repeat-one = Повторять трек
player-mute = Выключить звук
player-unmute = Включить звук
player-previous = Предыдущий трек
player-next = Следующий трек
player-previous-station = Предыдущая станция
player-next-station = Следующая станция
player-fullscreen = Сейчас играет
player-fullscreen-leave = Закрыть «Сейчас играет»
player-time-left = -{ $time }
player-time-left-spoken = Осталось { $time }
devices-this-computer = Этот компьютер
devices-connecting = Подключение…
player-away = Играет на { $device }
player-away-connecting = Подключение к { $device }
player-away-here = Играть здесь
devices-jam-join = Присоединиться к Jam…
devices-jam-join-title = Присоединиться к Jam
devices-jam-join-detail = Вставьте ссылку, которой поделился друг
devices-jam-link-hint = Ссылка на Jam
devices-jam-start = Начать Jam
devices-jam-copy = Копировать ссылку на Jam
devices-jam-code-menu = Показать QR-код
devices-jam-code-title = Отсканируйте, чтобы присоединиться к Jam { $host }
devices-jam-code-title-anonymous = Отсканируйте, чтобы присоединиться к Jam
devices-jam-code-close = Закрыть
devices-jam-leave = Покинуть Jam
devices-jam-end = Завершить Jam
devices-jam-host = Организатор
devices-jam-you = Вы
devices-jam-remove = Убрать
devices-jam-people = { $count ->
    [one] { $count } человек в этом Jam
    [few] { $count } человека в этом Jam
    [many] { $count } человек в этом Jam
   *[other] { $count } человека в этом Jam
    }
devices-jam-remove-member = Убрать { $name }
devices-jam-invite-title = Присоединиться к Jam { $host }?
devices-jam-invite-title-anonymous = Присоединиться к этому Jam?
devices-jam-invite-detail = { $count ->
    [one] В этом Jam уже { $count } человек.
    [few] В этом Jam уже { $count } человека.
   *[other] В этом Jam уже { $count } человек.
}
devices-jam-invite-join = Присоединиться
player-sessions = Сессии
devices-spotify-jams = Spotify Jams
devices-session-start = Начать сессию
devices-session-join = Присоединиться к сессии…
devices-session-join-title = Присоединиться к сессии
devices-session-join-detail = Введите код, которым с вами поделились
devices-session-join-confirm = Присоединиться
player-session-looking = Ищем «{ $name }» в вашем сервисе
player-session-held = Ждём, пока сессия перейдёт дальше с «{ $name }»
devices-session-code = Код сессии
devices-session-code-menu = Показать код сессии
devices-session-code-title = Код вашей сессии
devices-session-code-detail = Присоединиться по этому коду может любой, кто вошёл в { $provider }
devices-session-code-detail-any = Присоединиться по этому коду может любой, в каком бы сервисе он ни слушал
devices-session-code-close = Готово
devices-session-copy = Скопировать код
devices-session-leave = Покинуть сессию
devices-session-end = Завершить сессию
devices-session-reconnecting = Переподключение…
devices-session-people = { $count ->
    [one] { $count } человек в этой сессии
    [few] { $count } человека в этой сессии
   *[many] { $count } человек в этой сессии
    }
fullscreen-artwork = Обложка
fullscreen-lyrics-beside = Обложка и текст
fullscreen-panels = Экраны «Сейчас играет»

# play button
play-pause = Пауза
play-stop = Остановить
play-resume = Продолжить
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Другой кодек

# comments
comments-title = Комментарии
comments-nothing = Включите что-нибудь, чтобы почитать, что о нём пишут слушатели
comments-unsupported = У сервиса этого трека нет комментариев
comments-failed = Не удалось загрузить комментарии
comments-empty = Этот трек ещё никто не прокомментировал
comments-closed = Комментарии к этому треку отключены
comments-loading = Загружаем ещё комментарии…
comments-row = { $name }: { $text }
comments-row-at = { $name } на { $time }: { $text }
comments-play-from = Включить с { $time }
comments-reply = Ответить
comments-delete = Удалить
comments-artist = Исполнитель
comments-liked-by = Нравится { $name }
comments-replies = { $count ->
    [one] { $count } ответ
    [few] { $count } ответа
   *[other] { $count } ответов
}
comments-replies-hide = Скрыть ответы
comments-replies-more = Ещё ответы
comments-read-more = Читать дальше
comments-loading-replies = Загружаем ответы…
comments-like = Нравится
comments-unlike = Убрать лайк
comments-likes = { $count ->
    [one] { $count } лайк
    [few] { $count } лайка
   *[other] { $count } лайков
}
comments-count = { $count ->
    [one] { $count } комментарий
    [few] { $count } комментария
    [many] { $count } комментариев
   *[other] { $count } комментария
}
comments-reposts = { $count ->
    [one] { $count } репост
    [few] { $count } репоста
    [many] { $count } репостов
   *[other] { $count } репоста
}
comments-repost = Сделать репост
comments-unrepost = Удалить репост
comments-count-thousands = { $value } тыс.
comments-count-millions = { $value } млн
comments-write-hint = Написать комментарий
comments-reply-hint = Написать ответ
comments-replying = Ответ для { $name }
comments-reply-cancel = Отменить ответ
comments-send = Отправить
comments-post-failed = Не удалось отправить комментарий
comments-age-minutes = { $count ->
    [one] { $count } минуту назад
    [few] { $count } минуты назад
   *[other] { $count } минут назад
}
comments-age-hours = { $count ->
    [one] { $count } час назад
    [few] { $count } часа назад
   *[other] { $count } часов назад
}
comments-age-days = { $count ->
    [one] { $count } день назад
    [few] { $count } дня назад
   *[other] { $count } дней назад
}
comments-age-weeks = { $count ->
    [one] { $count } неделю назад
    [few] { $count } недели назад
   *[other] { $count } недель назад
}
comments-age-months = { $count ->
    [one] { $count } месяц назад
    [few] { $count } месяца назад
   *[other] { $count } месяцев назад
}
comments-age-years = { $count ->
    [one] { $count } год назад
    [few] { $count } года назад
   *[other] { $count } лет назад
}

# lyrics
lyrics-title = Текст
lyrics-idle = Включите трек, чтобы увидеть текст
lyrics-loading = Ищем текст…
lyrics-missing = Текста не нашлось, извините!
lyrics-instrumental = Эта песня инструментальная
lyrics-failed = Не удалось связаться со службой текстов
lyrics-follow = Снова следовать за песней
lyrics-copy = Копировать текст
lyrics-source = Текст из { $source }
lyrics-source-local = Текст из локального файла
lyrics-writers = Авторы: { $writers }
lyrics-submitter = Текст добавил(а): { $name }
lyrics-instrumental-break = Инструментальный проигрыш
lyrics-translate = Перевод текста
lyrics-pack-fetching = Загружается { $language }…
lyrics-pack-fetching-size = Загружается { $language }, { $size } МБ…
lyrics-pack-failed = Не удалось загрузить: { $language }
lyrics-pack-no-room = Не хватает места на диске: { $language }
lyrics-pack-stop = Остановить загрузку
lyrics-translating = Перевожу…
lyrics-translating-stop = Остановить и переводить на этом компьютере
lyrics-translate-again = Перевести ещё раз
lyrics-large-wrong-key = OpenRouter не принимает ключ, поэтому переводит этот компьютер
lyrics-large-no-credits = Средства в OpenRouter закончились, поэтому переводит этот компьютер
lyrics-large-limit = Лимит OpenRouter исчерпан, поэтому пока переводит этот компьютер
lyrics-large-busy = Модель занята, поэтому переводит этот компьютер
lyrics-large-slow = Модель не ответила вовремя, поэтому переводит этот компьютер
lyrics-large-offline = Нет связи с OpenRouter, поэтому переводит этот компьютер
lyrics-large-refused = Модель отклонила этот текст, поэтому переводит этот компьютер
lyrics-large-privacy = Настройки конфиденциальности OpenRouter исключают эту модель, поэтому переводит этот компьютер
lyrics-large-muddled = Ответ модели не имел смысла, поэтому переводит этот компьютер
lyrics-large-gone = Выбранной модели больше нет, поэтому переводит этот компьютер. Выберите другую в настройках.
likers-one = Нравится { $first }
likers-two = Нравится { $first } и { $second }
likers-more = Нравится { $first }, { $second } и ещё { $others ->
    [one] { $others } человеку, на которого вы подписаны
   *[other] { $others } людям, на которых вы подписаны
}

mini-player-title = Мини-плеер Tafla
mini-player-new = Открыть мини-плеер
mini-player-main = Показать главное окно

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Пульт Apple Music
player-apple-waiting = Ждём воспроизведения. Включите музыку в Apple Music.
player-apple-connected = Подключено
player-apple-unavailable = Windows не отвечает. Пробуем снова…
player-apple-disconnect = Скрыть пульт Apple Music

phone-connected = Подключено
phone-connecting = Подключение…
phone-lost = Соединение потеряно
phone-retry = Повторить
phone-unpaired = Этот телефон не сопряжён
phone-unpaired-detail = Отсканируйте код в настройках Tafla на компьютере.
phone-nothing = Ничего не играет
phone-play = Играть
phone-pause = Пауза
phone-next = Следующий трек
phone-previous = Предыдущий трек
phone-volume = Громкость
phone-position = Позиция
phone-queue = Очередь
phone-queue-empty = Очередь пуста
phone-queue-more = и ещё { $count }
phone-busy = Подключено слишком много телефонов
phone-outdated = Обновите эту страницу
phone-live = В эфире
phone-now-playing = Сейчас играет
phone-library = Медиатека
phone-back = Назад
phone-play-all = Играть
phone-shuffle = Перемешать
phone-loading = Загрузка…
phone-failed = Не удалось загрузить
phone-library-empty = Пока нет плейлистов
phone-list-empty = Здесь нет треков
phone-remote-title = Управление с телефона
phone-remote-about = Открывает в браузере телефона страницу, где видно, что играет, и можно выбирать треки. Всё идёт через вашу собственную сеть. В общественных сетях Wi-Fi лучше не включать, потому что соединение не шифруется.
phone-remote-turn-on = Включить
phone-remote-settings = Настройки пульта
