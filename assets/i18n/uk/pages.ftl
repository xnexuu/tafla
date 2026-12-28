members-title = Учасники
members-empty = Почніть сесію або приєднайтеся до неї, щоб побачити, хто слухає разом із вами
members-picked = Зараз грає трек цього учасника
members-listens-on = { $name }, слухає в { $service }

participants-title = Учасники
participants-open = Показати учасників
participants-two = { $first } і { $second }
participants-more = { $first }, { $second } і ще { $others }
participants-you = { $name } (ви)
participants-creator = Автор
participants-contributor = Співавтор
participants-viewer = Може слухати
participants-added = { $count ->
    [0] Не додано треків
    [one] { $count } трек
    [few] { $count } треки
    [many] { $count } треків
   *[other] { $count } треку
}
participants-profile = Відкрити профіль
participants-incomplete = Тут може бракувати тих, хто нічого не додавав.
participants-open-in = Відкрити в { $service }
playlist-invite = Копіювати запрошення
playlist-leave = Вийти з плейлиста

# login
login-restoring = Перевіряємо збережений сеанс…
login-authorizing = Очікуємо авторизацію у браузері…
login-browser-confirmed = Вхід виконано. Можна повернутися до Tafla.
login-signed-in = Ви увійшли як { $name }
login-failed-title = Не вдалося увійти
login-window-title = Вхід у { $provider }
challenge-window-title = Доведіть { $provider }, що ви не робот
login-problem-region = Spotify не відкриває сеанс із країни, де ви перебуваєте. Увійдіть із домашньої країни або змініть країну в акаунті Spotify.
login-problem-credentials = Збережений сеанс цього сервісу більше не дійсний. Увійдіть знову, щоб продовжити.
login-problem-password = Сервер не прийняв це ім'я користувача й пароль. Перевірте їх і спробуйте ще раз.
login-problem-server = Tafla не змогла під'єднатися до цього сервера. Перевірте адресу й порт, чи працює сервер, а для адреси https — чи довірений його сертифікат.
login-problem-network = Tafla не змогла зв'язатися з музичним сервісом. Перевірте інтернет-з'єднання та спробуйте ще раз.
login-problem-blocked = Музичний сервіс відхиляє з'єднання з вашої мережі. Якщо ви користуєтеся VPN, спробуйте інший сервер або вимкніть його.
login-problem-cancelled = Вхід не підтвердили в браузері, або час очікування минув. Почніть знову, щоб завершити вхід.
login-problem-refused = Spotify відхилив вхід. Зачекайте трохи і спробуйте ще раз.
login-problem-window = Не вдалося відкрити вікно входу. Для нього потрібен Microsoft Edge WebView2. Установіть або оновіть WebView2 із сайту Microsoft чи виберіть вставлення cookie вручну.
login-problem-premium = Tafla відтворює музику через Spotify Premium, а цей акаунт його не має. Увійдіть в акаунт з Premium, щоб продовжити.
login-problem-subscription = На цьому Apple ID немає активної підписки.
login-subscription-check = Перевірити Apple Music
login-sign-in = Увійти через { $provider }
login-connect-cookies = Вставити cookie вручну
login-cookie-open = Відкрити { $provider }
login-cookie-submit = Продовжити
login-cookie-hint = Вставте сюди заголовок запиту Cookie
login-cookie-step-1 = Відкрийте music.youtube.com і переконайтеся, що ви увійшли в акаунт. Найкраще працює вікно анонімного перегляду.
login-cookie-step-2 = Натисніть F12, відкрийте вкладку «Мережа» та перезавантажте сторінку.
login-cookie-step-3 = Виберіть будь-який запит з назвою «browse» або «next».
login-cookie-step-4 = На вкладці «Заголовки» знайдіть Cookie серед заголовків запиту, клацніть правою кнопкою та скопіюйте значення.
login-cookie-step-note = Вставте значення повністю: воно має містити SAPISID і __Secure-3PAPISID.
login-cookie-header-title = Вставте cookie { $provider }, щоб завершити вхід
login-cookie-apple-step-3 = Виберіть будь-який запит до { $site }.
login-cookie-apple-note = Вставте значення повністю: воно має містити { $cookie }.
login-cookie-named-title = Вставте cookie { $provider }, щоб завершити вхід
login-cookie-named-hint = Вставте сюди значення cookie
login-cookie-named-step-1 = Відкрийте { $site } і переконайтеся, що ви увійшли в акаунт.
login-cookie-named-step-2 = Натисніть F12 і відкрийте вкладку «Сховище» у Firefox або «Application» у Chrome.
login-cookie-named-step-3 = Розгорніть Cookies, виберіть { $site } і знайдіть cookie з назвою { $cookie }.
login-cookie-named-step-4 = Двічі клацніть його значення та скопіюйте його.
login-cookie-named-note = Достатньо самого значення { $cookie }. Цілий заголовок Cookie з вкладки «Мережа» також підійде.
login-guest-title = Гостьовий режим
login-guest-use = Відкрити гостьовий режим
login-device-code = Введіть цей код на { $url }
login-server-title = Підключіться до свого сервера Subsonic
login-server-detail = Navidrome, Gonic або будь-який сервер OpenSubsonic.
login-subsonic-hint = Для Navidrome, Gonic і будь-якого іншого сервера OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Підключіться до Jellyfin
login-jellyfin-detail = Увійдіть у свій акаунт Jellyfin.
login-quick-connect = Увійти через Quick Connect
login-username-hint = Ім'я користувача
login-password-hint = Пароль
login-server-submit = Увійти
login-server-edit-title = Редагувати сервер
login-password-keep = Залиште порожнім, щоб не змінювати поточний пароль.
login-connection-name = Назва
login-connection-name-hint = Домашній сервер
login-account-title = Виберіть акаунт
login-account-detail = У цьому сеансі виконано вхід у кілька акаунтів Google. Виберіть той, який має використовувати Tafla.
login-profile-title = Виберіть профіль
login-profile-detail = У цьому акаунті кілька профілів. Виберіть той, який має використовувати Tafla.
login-server-pick-title = Виберіть сервер
login-server-pick-detail = Цьому акаунту Plex доступно кілька серверів. Виберіть той, з якого гратиме Tafla.
login-library-title = Виберіть музичну бібліотеку
login-library-detail = На цьому сервері кілька музичних бібліотек. Виберіть ту, яку показуватиме Tafla.
login-choose-title = Вхід у { $provider }
login-choose-detail = Виберіть спосіб входу в { $provider }.
login-providers = Музичні сервіси
login-welcome-title = Вітаємо в Tafla
login-welcome-detail = Інші сервіси можна додати пізніше в налаштуваннях.
login-headline = Уся ваша музика
login-spotify-detail = Підключіть свій акаунт Spotify Premium. Вхід відкриється в браузері, на сторінці самого Spotify.
login-connect-spotify = Підключити Spotify
login-other-services = Інші сервіси
login-or = або
login-offline-title = Офлайн
login-offline-use = Продовжити офлайн

# album and playlist pages

# playlist folder page
folder-empty = Ця папка порожня
folder-missing = Цієї папки більше немає у вашій медіатеці

# artist page
artist-eyebrow = Виконавець
artist-monthly-listeners = { $count ->
    [one] { $value } слухач на місяць
    [few] { $value } слухачі на місяць
   *[other] { $value } слухачів на місяць
}
artist-followers = { $count ->
    [one] { $value } підписник
    [few] { $value } підписники
    [many] { $value } підписників
   *[other] { $value } підписника
}
artist-popular = Популярне
artist-popular-empty = Поки немає чого слухати в цього виконавця
artist-favorite-songs = Ваші улюблені треки
artist-favorite-songs-count = { $count ->
    [one] { $count } трек в улюбленому
    [few] { $count } треки в улюбленому
    [many] { $count } треків в улюбленому
   *[other] { $count } треку в улюбленому
}
artist-releases = Релізи
release-countdown-heading = Відлік до релізу
release-countdown-left =
    Реліз через { $days ->
        [one] { $days } день
        [few] { $days } дні
        [many] { $days } днів
       *[other] { $days } дня
    }, { $hours ->
        [one] { $hours } годину
        [few] { $hours } години
        [many] { $hours } годин
       *[other] { $hours } години
    }, { $minutes ->
        [one] { $minutes } хвилину
        [few] { $minutes } хвилини
        [many] { $minutes } хвилин
       *[other] { $minutes } хвилини
    } і { $seconds ->
        [one] { $seconds } секунду
        [few] { $seconds } секунди
        [many] { $seconds } секунд
       *[other] { $seconds } секунди
    }
release-countdown-days = { $count ->
        [one] День
        [few] Дні
        [many] Днів
       *[other] Дня
    }
release-countdown-hours = { $count ->
        [one] Година
        [few] Години
        [many] Годин
       *[other] Години
    }
release-countdown-minutes = { $count ->
        [one] Хвилина
        [few] Хвилини
        [many] Хвилин
       *[other] Хвилини
    }
release-countdown-seconds = { $count ->
        [one] Секунда
        [few] Секунди
        [many] Секунд
       *[other] Секунди
    }
artist-filter-all = Усі
artist-filter-singles = Сингли
artist-filter-eps = EP
artist-playlists = Плейлисти
artist-appears-on = Гостьова участь
album-also-like = Вам також може сподобатися
album-more-by = Більше від { $artist }
album-similar-artists = Схожі виконавці
album-label = ℗ { $label }
album-disc = Диск { $number }
album-disc-work = Диск { $number } · { $work }
album-other-tracks = Інші треки

# user profile page
user-eyebrow = Профіль
user-followers = { $count ->
    [one] { $value } підписник
    [few] { $value } підписники
   *[other] { $value } підписників
}
user-following = { $count ->
    [one] { $value } підписка
    [few] { $value } підписки
   *[other] { $value } підписок
}
user-follow = Підписатися
user-followed = Ви підписані
user-unfollow = Відписатися
user-playlists = Публічні плейлисти
user-playlists-empty = Поки немає публічних плейлистів

# home page
home-greeting-morning = Доброго ранку
home-greeting-afternoon = Добрий день
home-greeting-evening = Добрий вечір
home-quick-picks = Швидкий вибір
home-quick-picks-empty = Додайте кілька треків до улюбленого, і вони з'являться тут
home-recently-added = Нещодавно додане
home-newest-releases = Нові релізи
home-recently-played = Нещодавно прослухане
home-suggested = Пісні для відкриттів
home-most-played = Найчастіше слухаєте
home-favorite-albums = Улюблені альбоми
home-artists = Виконавці
home-collection-albums = Альбоми з вашої колекції

# powerbar (quick search)
powerbar-title = Швидкий пошук
powerbar-open = Відкрити
powerbar-queue = Додати до черги
powerbar-song = Перейти до треку
powerbar-mine = У вашій медіатеці
powerbar-others = У сервісі { $name }

# search page
search-placeholder = Що хочете послухати?
search-browse = Огляд
search-submit = Знайти
search-open-link = Відкрити посилання в Tafla
search-recent = Нещодавні запити
search-forget = Видалити з історії
genre-empty = Тут поки що порожньо
genre-featured = Рекомендоване
search-best-match = Найкращий збіг
search-no-matches = Нічого не знайдено
search-results = Результати
search-artists = Виконавці
search-albums-playlists = Альбоми та плейлисти
search-songs-stations = Треки й радіостанції
search-services = Сервіси в цих результатах
search-also-on = Є також у сервісі { $name }
search-plays-from = Грає з сервісу { $name }
search-services-all = Усі
search-service-count = { $name } · { $count }
search-service-asking = Пошук у сервісі { $name }…
search-service-waiting = Пошук ще триває…
search-service-found = { $name }: { $count ->
    [0] нічого не знайдено
    [one] { $count } результат
    [few] { $count } результати
    [many] { $count } результатів
   *[other] { $count } результатів
}
search-service-lost = Сервіс { $name } зараз недоступний. Натисніть, щоб спробувати ще
search-service-checked = Сервіс { $name } хоче переконатися, що ви людина. Натисніть, щоб пройти перевірку
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } трек у медіатеці
        [few] { $count } треки у медіатеці
       *[other] { $count } треків у медіатеці
    }

# song page
song-eyebrow = Трек
song-view-album = Відкрити альбом
song-on-album = З альбому { $album }
song-similar = Схожі треки
song-waveform = Форма хвилі
song-yours = У вас
song-yours-plays = { $count ->
    [1] Прослухано один раз
    [one] Прослухано { $count } раз
    [few] Прослухано { $count } рази
    [many] Прослухано { $count } разів
   *[other] Прослухано { $count } раза
}
song-yours-liked = В улюбленому з { $date }
song-yours-playlists = { $count ->
    [1] У вашому плейлисті
   *[other] У ваших плейлистах
}
song-show-in-folder = Показати в папці
song-album-artist = Виконавець альбому
song-streams-count = { $count ->
    [one] { $shown } прослуховування
    [few] { $shown } прослуховування
    [many] { $shown } прослуховувань
   *[other] { $shown } прослуховування
}
song-description = Опис
song-position = Позиція
song-label = Лейбл
song-credits = Автори
song-performed-by = Виконання
song-credits-performance = Виконавці
song-credits-writing = Музика й слова
song-credits-production = Продюсування та звукорежисура
song-credits-sources = Джерела
song-role-main-artist = Основний виконавець
song-role-featured-artist = Запрошений виконавець
song-role-performer = Виконавець
song-role-remixer = Автор реміксу
song-role-actor = Актор
song-role-conductor = Диригент
song-role-orchestra = Оркестр
song-role-composer = Композитор
song-role-lyricist = Автор слів
song-role-writer = Автор
song-role-arranger = Аранжувальник
song-role-producer = Продюсер
song-role-co-producer = Співпродюсер
song-role-mixing-engineer = Інженер зведення
song-role-mastering-engineer = Інженер мастерингу
song-role-recording-engineer = Інженер звукозапису
song-role-engineer = Звукорежисер
song-role-publisher = Видавець
song-role-assistant-engineer = Асистент звукорежисера
song-role-executive-producer = Виконавчий продюсер
song-role-vocalist = Вокал
song-role-background-vocalist = Бек-вокал
song-role-programmer = Програмування
song-role-soloist = Соліст
song-role-choir = Хор
song-role-chorus-master = Хормейстер
song-role-concertmaster = Концертмейстер
song-tempo = Темп
song-language = Мова
song-explicit = Ненормативна лексика
song-local = Локальний файл
artist-about = Про виконавця
artist-about-fallback = Послухайте популярні треки та релізи виконавця.
artist-about-open = Перейти до виконавця
song-copyright = © { $notice }
track-row-name = { $title } — { $artists }

# tags
tags-edit-title = Редагування тегів
tags-sheet-song = Трек
tags-sheet-album = Альбом
tags-sheet-details = Деталі
tags-title = Назва
tags-artist = Виконавець
tags-artists = Виконавці
tags-add-artist = Додати виконавця
tags-remove-artist = Вилучити цього виконавця
tags-track = Номер треку
tags-track-total = Треків у релізі
tags-disc = Номер диска
tags-disc-total = Дисків у релізі
tags-album = Альбом
tags-album-artist = Виконавець альбому
tags-album-artists = Виконавці альбому
tags-year = Рік
tags-genre = Жанр
tags-composer = Композитор
tags-publisher = Видавець
tags-isrc = ISRC
tags-comment = Коментар
tags-keep-dates = Зберегти дату файлу

# New releases
releases-eyebrow = Від виконавців, на яких ви підписані
releases-checking = Перевірено виконавців: { $done } з { $total }
releases-filters = Типи релізів
releases-filter-albums = Альбоми
releases-filter-singles = Сингли та EP
releases-filter-compilations = Збірки
releases-filter-appears-on = Гостьова участь
releases-empty = Виконавці, на яких ви підписані, нічого не випустили за цей період.
releases-no-artists = Підпишіться на виконавців, щоб бачити тут їхні нові релізи.
releases-filtered = Немає релізів цих типів.
releases-not-loaded = Не вдалося завантажити нові релізи.
releases-load-more = Показати ще
releases-this-week = Цього тижня
releases-last-week = Минулого тижня
releases-month = { $month ->
    [1] Січень
    [2] Лютий
    [3] Березень
    [4] Квітень
    [5] Травень
    [6] Червень
    [7] Липень
    [8] Серпень
    [9] Вересень
    [10] Жовтень
    [11] Листопад
   *[12] Грудень
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Цей сервіс поки не підтримує нові релізи.
releases-guest = Нові релізи недоступні в гостьовому режимі. Без входу в акаунт Tafla не бачить, на яких виконавців ви підписані.
releases-offline = Відновіть з'єднання, щоб завантажити решту нових релізів.
releases-incomplete = Не вдалося завантажити релізи деяких виконавців.

statistics-title = Ваша статистика
statistics-periods = Період
statistics-period-week = Тиждень
statistics-period-month = Місяць
statistics-period-year = Рік
statistics-period-all = Увесь час
statistics-listened-week = Прослухано цього тижня
statistics-listened-month = Прослухано цього місяця
statistics-listened-year = Прослухано цього року
statistics-listened-all = Прослухано за весь час
statistics-hours = { $hours } год { $minutes } хв
statistics-minutes = { $minutes } хв
statistics-more = На { $time } більше, ніж на цей час { $period ->
    [week] минулого тижня
    [month] минулого місяця
   *[year] минулого року
}
statistics-less = На { $time } менше, ніж на цей час { $period ->
    [week] минулого тижня
    [month] минулого місяця
   *[year] минулого року
}
statistics-same = Стільки ж, скільки на цей час { $period ->
    [week] минулого тижня
    [month] минулого місяця
   *[year] минулого року
}
statistics-plays = { $count ->
    [one] прослуховування
    [few] прослуховування
    [many] прослуховувань
   *[other] прослуховування
}
statistics-songs = { $count ->
    [one] унікальний трек
    [few] унікальні треки
    [many] унікальних треків
   *[other] унікального треку
}
statistics-peak = У цей час ви слухаєте найбільше
statistics-chart-days = Час прослуховування за днями
statistics-chart-months = Час прослуховування за місяцями
statistics-chart-hours = Час прослуховування за годинами доби
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Виконавці, яких ви слухали найчастіше
statistics-top-songs = Треки, які ви слухали найчастіше
statistics-top-albums = Альбоми, які ви слухали найчастіше
statistics-empty = Поки замало даних для підрахунку
statistics-empty-detail = Послухайте кілька треків, і тут з'являться ваші улюблені виконавці, треки й альбоми.
statistics-not-loaded = Не вдалося завантажити статистику.
statistics-note = Враховується те, що ви слухаєте в Tafla, а на інших пристроях — лише поки Tafla відкрита.
statistics-note-since = { statistics-note } Підрахунок ведеться з { $date }.
statistics-estimated = Час прослуховування до { $date } приблизно обчислено за вашою історією прослуховувань.
statistics-earlier = Раніше
statistics-later = Пізніше
statistics-listened = Прослухано
statistics-listened-range = Прослухано: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = На { $time } більше, ніж за { $period ->
    [week] тиждень
    [month] місяць
   *[year] рік
} до того
statistics-less-before = На { $time } менше, ніж за { $period ->
    [week] тиждень
    [month] місяць
   *[year] рік
} до того
statistics-same-before = Стільки ж, скільки за { $period ->
    [week] тиждень
    [month] місяць
   *[year] рік
} до того
statistics-share = { $percent }% { $period ->
    [week] усього тижня
    [month] усього місяця
    [year] усього року
   *[all] усього прослуханого
}
statistics-back = Назад до всього періоду
statistics-back-hours = Назад до всіх годин
statistics-day-ahead = Цей день ще попереду
statistics-month-ahead = Цей місяць ще попереду
statistics-quiet = Тут тиша
statistics-quiet-day = Того дня нічого не грало.
statistics-quiet-then = Тоді нічого не грало.
statistics-quiet-hour = О цій годині нічого не грало.
statistics-quiet-yet = Ще нічого не грало. Увімкніть щось, і воно з'явиться тут.
statistics-open-history = Відкриває історію прослуховувань
statistics-show-songs = Показує весь рейтинг треків
statistics-open-day = Показує цей день
statistics-order = Порядок
statistics-order-plays = Прослуховування
statistics-order-time = Час
statistics-long-artists = Виконавці, яких ви слухали найдовше
statistics-long-songs = Треки, які ви слухали найдовше
statistics-long-albums = Альбоми, які ви слухали найдовше
statistics-show-all = Показати всі ({ $count })
statistics-play-top = Відтворити топ-{ $count }
statistics-save = Зберегти як плейлист
statistics-days = { $count ->
    [one] { $count } день
    [few] { $count } дні
    [many] { $count } днів
   *[other] { $count } дня
}
statistics-streak = поспіль із музикою, ваш рекорд — { $longest }
statistics-streak-record = поспіль із музикою, і це ваш рекорд!
statistics-streak-longest = поспіль — ваша найдовша серія з музикою
statistics-busiest = Тоді ви слухали найбільше: { $time }
statistics-newcomers = { $count ->
    [one] виконавець, якого ви почули вперше
    [few] виконавці, яких ви почули вперше
    [many] виконавців, яких ви почули вперше
   *[other] виконавця, якого ви почули вперше
}
song-fans = Фанати
song-fans-boards = Рейтинг фанатів
song-fans-top = Топ
song-fans-first = Перші
song-fans-top-caption = Слухали найбільше
song-fans-first-caption = Слухали найбільше за { $days ->
    [1] перший день
    [one] перші { $days } день
    [few] перші { $days } дні
    [many] перші { $days } днів
   *[other] перші { $days } дня
}
song-fan-plays = { $count ->
    [one] { $shown } прослуховування
    [few] { $shown } прослуховування
    [many] { $shown } прослуховувань
   *[other] { $shown } прослуховування
}
