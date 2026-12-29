# queue panel
queue-title = Черга
queue-history = Історія
queue-now-playing = Зараз грає
playing-open-lyrics = Відкрити текст
lyrics-centre = Текст по центру
lyrics-centre-leave = Повернутися до обкладинки
friends-title = Активність друзів
friends-now = Зараз
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Ви, { $name }: { $title }, { $artists }
friends-you = Ви
friends-loading = Дізнаємося, що слухають ваші друзі…
friends-empty = Ніхто з друзів зараз не активний
friends-empty-detail = Люди, на яких ви підписані, з'являться тут, щойно поділяться тим, що слухають.
friends-failed = Не вдалося завантажити активність друзів
friends-failed-detail = Ваш музичний сервіс надає її неофіційно, тож вона може працювати не завжди.
queue-from = З
queue-from-radio = Радіо: { $name }
queue-next-in-queue = Наступні в черзі
queue-up-next = Далі
queue-reset = Скинути
queue-clear = Очистити
queue-save = Зберегти як плейлист
player-add-to-playlist = Додати до плейлиста
queue-added-by = Додано: { $name }
queue-empty = Черга порожня
queue-similar = Схожі треки
queue-radio = Автовідтворення схожих треків
queue-recommended = Рекомендовано розумним перемішуванням
queue-return-playing = До поточного треку
queue-peek-next = Далі
queue-peek-open = Відкрити чергу

# player bar
player-nothing-playing = Нічого не грає
player-shuffle = Перемішати
player-shuffle-on = Перемішування ввімкнено
player-shuffle-smart = Розумне перемішування
player-repeat = Повтор
player-repeat-all = Повторювати все
player-repeat-one = Повторювати трек
player-mute = Вимкнути звук
player-unmute = Увімкнути звук
player-previous = Попередній трек
player-next = Наступний трек
player-previous-station = Попередня станція
player-next-station = Наступна станція
player-fullscreen = Зараз грає
player-fullscreen-leave = Закрити «Зараз грає»
player-time-left = -{ $time }
player-time-left-spoken = Лишилося { $time }
devices-this-computer = Цей комп'ютер
devices-connecting = Підключення…
player-away = Грає на { $device }
player-away-connecting = Підключення до { $device }
player-away-here = Грати тут
devices-jam-join = Приєднатися до Jam…
devices-jam-join-title = Приєднатися до Jam
devices-jam-join-detail = Вставте посилання, яким поділився друг
devices-jam-link-hint = Посилання на Jam
devices-jam-start = Почати Jam
devices-jam-copy = Скопіювати посилання на Jam
devices-jam-code-menu = Показати QR-код
devices-jam-code-title = Скануйте, щоб приєднатися до Jam користувача { $host }
devices-jam-code-title-anonymous = Скануйте, щоб приєднатися до Jam
devices-jam-code-close = Закрити
devices-jam-leave = Вийти з Jam
devices-jam-end = Завершити Jam
devices-jam-host = Організатор
devices-jam-you = Ви
devices-jam-remove = Вилучити
devices-jam-people = { $count ->
    [one] { $count } учасник у цьому Jam
    [few] { $count } учасники в цьому Jam
    [many] { $count } учасників у цьому Jam
   *[other] { $count } учасника в цьому Jam
    }
devices-jam-remove-member = Вилучити { $name }
devices-jam-invite-title = Приєднатися до Jam користувача { $host }?
devices-jam-invite-title-anonymous = Приєднатися до цього Jam?
devices-jam-invite-detail = { $count ->
    [one] У цьому Jam уже { $count } учасник.
    [few] У цьому Jam уже { $count } учасники.
   *[other] У цьому Jam уже { $count } учасників.
}
devices-jam-invite-join = Приєднатися
player-sessions = Сесії
devices-spotify-jams = Spotify Jams
devices-session-start = Почати сесію
devices-session-join = Приєднатися до сесії…
devices-session-join-title = Приєднатися до сесії
devices-session-join-detail = Введіть код, яким із вами поділився друг
devices-session-join-confirm = Приєднатися
player-session-looking = Шукаємо { $name } у вашому сервісі
player-session-held = Чекаємо, поки в сесії закінчиться { $name }
devices-session-code = Код сесії
devices-session-code-menu = Показати код сесії
devices-session-code-title = Код вашої сесії
devices-session-code-detail = Приєднатися за цим кодом може будь-хто, хто увійшов у { $provider }
devices-session-code-detail-any = Приєднатися за цим кодом може будь-хто, хоч би яким сервісом користувався
devices-session-code-close = Готово
devices-session-copy = Скопіювати код
devices-session-leave = Вийти із сесії
devices-session-end = Завершити сесію
devices-session-reconnecting = Повторне підключення…
devices-session-people = { $count ->
    [one] { $count } учасник у цій сесії
    [few] { $count } учасники в цій сесії
    [many] { $count } учасників у цій сесії
   *[other] { $count } учасника в цій сесії
    }
fullscreen-artwork = Обкладинка
fullscreen-lyrics-beside = Обкладинка й текст
fullscreen-panels = Екрани «Зараз грає»

# play button
play-pause = Пауза
play-stop = Зупинити
play-resume = Продовжити
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Інший кодек

# comments
comments-title = Коментарі
comments-nothing = Увімкніть щось, щоб прочитати, що про це пишуть слухачі
comments-unsupported = Сервіс цього треку не має коментарів
comments-failed = Не вдалося завантажити коментарі
comments-empty = Цей трек ще ніхто не коментував
comments-closed = Коментарі до цього треку вимкнено
comments-loading = Завантажуємо ще коментарі…
comments-row = { $name }: { $text }
comments-row-at = { $name }, { $time }: { $text }
comments-play-from = Відтворити з { $time }
comments-reply = Відповісти
comments-delete = Видалити
comments-artist = Виконавець
comments-liked-by = Вподобання: { $name }
comments-replies = { $count ->
    [one] { $count } відповідь
    [few] { $count } відповіді
    [many] { $count } відповідей
   *[other] { $count } відповіді
}
comments-replies-hide = Сховати відповіді
comments-replies-more = Ще відповіді
comments-read-more = Читати далі
comments-loading-replies = Завантажуємо відповіді…
comments-like = Вподобати
comments-unlike = Прибрати вподобання
comments-likes = { $count ->
    [one] { $count } вподобання
    [few] { $count } вподобання
    [many] { $count } вподобань
   *[other] { $count } вподобання
}
comments-count = { $count ->
    [one] { $count } коментар
    [few] { $count } коментарі
    [many] { $count } коментарів
   *[other] { $count } коментаря
}
comments-reposts = { $count ->
    [one] { $count } репост
    [few] { $count } репости
    [many] { $count } репостів
   *[other] { $count } репосту
}
comments-repost = Зробити репост
comments-unrepost = Прибрати репост
comments-count-thousands = { $value } тис.
comments-count-millions = { $value } млн
comments-write-hint = Напишіть коментар
comments-reply-hint = Напишіть відповідь
comments-replying = Відповідь користувачу { $name }
comments-reply-cancel = Скасувати відповідь
comments-send = Надіслати
comments-post-failed = Не вдалося опублікувати коментар
comments-age-minutes = { $count ->
    [1] Хвилину тому
    [one] { $count } хвилину тому
    [few] { $count } хвилини тому
    [many] { $count } хвилин тому
   *[other] { $count } хвилини тому
}
comments-age-hours = { $count ->
    [1] Годину тому
    [one] { $count } годину тому
    [few] { $count } години тому
    [many] { $count } годин тому
   *[other] { $count } години тому
}
comments-age-days = { $count ->
    [1] День тому
    [one] { $count } день тому
    [few] { $count } дні тому
    [many] { $count } днів тому
   *[other] { $count } дня тому
}
comments-age-weeks = { $count ->
    [1] Тиждень тому
    [one] { $count } тиждень тому
    [few] { $count } тижні тому
    [many] { $count } тижнів тому
   *[other] { $count } тижня тому
}
comments-age-months = { $count ->
    [1] Місяць тому
    [one] { $count } місяць тому
    [few] { $count } місяці тому
    [many] { $count } місяців тому
   *[other] { $count } місяця тому
}
comments-age-years = { $count ->
    [1] Рік тому
    [one] { $count } рік тому
    [few] { $count } роки тому
    [many] { $count } років тому
   *[other] { $count } року тому
}

# lyrics
lyrics-title = Текст
lyrics-idle = Увімкніть трек, щоб побачити текст
lyrics-loading = Шукаємо текст…
lyrics-missing = Тексту не знайшлося, вибачте!
lyrics-instrumental = Ця пісня інструментальна
lyrics-failed = Не вдалося зв'язатися зі службою текстів
lyrics-follow = Знову стежити за піснею
lyrics-copy = Скопіювати текст
lyrics-source = Текст із { $source }
lyrics-source-local = Текст із локального файлу
lyrics-writers = Автори: { $writers }
lyrics-submitter = Надіслано користувачем { $name }
lyrics-instrumental-break = Інструментальний програш
lyrics-translate = Переклад тексту
lyrics-pack-fetching = Завантажується { $language }…
lyrics-pack-fetching-size = Завантажується { $language }, { $size } МБ…
lyrics-pack-failed = Не вдалося завантажити: { $language }
lyrics-pack-no-room = Бракує місця на диску: { $language }
lyrics-pack-stop = Зупинити завантаження
lyrics-translating = Перекладаю…
lyrics-translating-stop = Зупинити й перекладати на цьому комп'ютері
lyrics-translate-again = Перекласти ще раз
lyrics-large-wrong-key = OpenRouter не приймає ключ, тому перекладає цей комп'ютер
lyrics-large-no-credits = Кошти в OpenRouter закінчилися, тому перекладає цей комп'ютер
lyrics-large-limit = Ліміт OpenRouter вичерпано, тому поки що перекладає цей комп'ютер
lyrics-large-busy = Модель зайнята, тому перекладає цей комп'ютер
lyrics-large-slow = Модель не відповіла вчасно, тому перекладає цей комп'ютер
lyrics-large-offline = Немає зв'язку з OpenRouter, тому перекладає цей комп'ютер
lyrics-large-refused = Модель відхилила цей текст, тому перекладає цей комп'ютер
lyrics-large-privacy = Налаштування приватності OpenRouter виключають цю модель, тому перекладає цей комп'ютер
lyrics-large-muddled = Відповідь моделі не мала сенсу, тому перекладає цей комп'ютер
lyrics-large-gone = Вибраної моделі більше немає, тому перекладає цей комп'ютер. Виберіть іншу в налаштуваннях.
likers-one = Вподобання: { $first }
likers-two = Вподобання: { $first } і { $second }
likers-more = Вподобання: { $first }, { $second } і ще { $others ->
    [one] { $others } людина, на яку ви підписані
    [few] { $others } людини, на яких ви підписані
    [many] { $others } людей, на яких ви підписані
   *[other] { $others } людини, на яких ви підписані
}

mini-player-title = Мініплеєр Tafla
mini-player-new = Відкрити мініплеєр
mini-player-main = Показати головне вікно

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Керування Apple Music
player-apple-waiting = Чекаємо на відтворення. Увімкніть трек в Apple Music.
player-apple-connected = Підключено
player-apple-unavailable = Windows не відповідає. Пробуємо ще раз…
player-apple-disconnect = Сховати керування Apple Music

phone-connected = Підключено
phone-connecting = Підключення…
phone-lost = З'єднання втрачено
phone-retry = Спробувати ще раз
phone-unpaired = Цей телефон не сполучено
phone-unpaired-detail = Відскануйте код у налаштуваннях Tafla на комп'ютері.
phone-nothing = Нічого не грає
phone-play = Відтворити
phone-pause = Пауза
phone-next = Наступний трек
phone-previous = Попередній трек
phone-volume = Гучність
phone-position = Позиція
phone-queue = Черга
phone-queue-empty = Черга порожня
phone-queue-more = і ще { $count }
phone-busy = Підключено забагато телефонів
phone-outdated = Оновіть цю сторінку
phone-live = Наживо
phone-now-playing = Зараз грає
phone-library = Медіатека
phone-back = Назад
phone-play-all = Відтворити
phone-shuffle = Перемішати
phone-loading = Завантаження…
phone-failed = Не вдалося це завантажити
phone-library-empty = Плейлистів ще немає
phone-list-empty = Тут немає треків
phone-remote-title = Керування з телефона
phone-remote-about = Відкриває в браузері телефона сторінку, де видно, що грає, і можна вибирати треки. Усе працює через вашу власну мережу. Не вмикайте в публічних мережах Wi-Fi, бо з'єднання не шифрується.
phone-remote-turn-on = Увімкнути
phone-remote-settings = Налаштування пульта
