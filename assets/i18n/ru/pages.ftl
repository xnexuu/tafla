members-title = Участники
members-empty = Начните сессию или присоединитесь к ней, чтобы увидеть, кто слушает вместе с вами
members-picked = Добавил(а) трек, который сейчас играет
members-listens-on = { $name }, слушает в { $service }

participants-title = Участники
participants-open = Показать участников
participants-two = { $first } и { $second }
participants-more = { $first }, { $second } и ещё { $others }
participants-you = { $name } (вы)
participants-creator = Автор
participants-contributor = Соавтор
participants-viewer = Может слушать
participants-added = { $count ->
    [0] Нет добавленных треков
    [one] { $count } трек
    [few] { $count } трека
    [many] { $count } треков
   *[other] { $count } трека
}
participants-profile = Открыть профиль
participants-incomplete = Здесь может не быть тех, кто ничего не добавил.
participants-open-in = Открыть в { $service }
playlist-invite = Копировать приглашение
playlist-leave = Покинуть плейлист

# login
login-restoring = Проверяем сохранённую сессию…
login-authorizing = Ожидаем авторизацию в браузере…
login-browser-confirmed = Вход выполнен. Можно вернуться в Tafla.
login-signed-in = Вы вошли как { $name }
login-failed-title = Не удалось войти
login-window-title = Вход в { $provider }
challenge-window-title = { $provider }: подтвердите, что вы не робот
login-problem-region = Spotify не открывает сессию из страны, где вы находитесь. Войдите из домашней страны или смените страну в аккаунте Spotify.
login-problem-credentials = Сохранённая сессия этого сервиса больше недействительна. Войдите заново, чтобы продолжить.
login-problem-password = Сервер не принял это имя пользователя и пароль. Проверьте их и попробуйте снова.
login-problem-server = Tafla не смогла подключиться к этому серверу. Проверьте адрес и порт, работает ли сервер, а для адреса https — доверенный ли у него сертификат.
login-problem-network = Tafla не смогла связаться с музыкальным сервисом. Проверьте интернет-соединение и попробуйте снова.
login-problem-blocked = Музыкальный сервис отклоняет подключения из вашей сети. Если вы пользуетесь VPN, попробуйте другой сервер или выключите его.
login-problem-cancelled = Вход не подтвердили в браузере, или время ожидания истекло. Начните заново, чтобы завершить вход.
login-problem-refused = Spotify отклонил вход. Подождите немного и попробуйте снова.
login-problem-window = Не удалось открыть окно входа. Для него нужен Microsoft Edge WebView2. Установите или обновите WebView2 с сайта Microsoft или выберите вставку cookie вручную.
login-problem-premium = Tafla играет музыку через Spotify Premium, а у этого аккаунта его нет. Войдите в аккаунт с Premium, чтобы продолжить.
login-problem-subscription = На этом Apple ID нет активной подписки.
login-subscription-check = Проверить Apple Music
login-sign-in = Войти через { $provider }
login-connect-cookies = Вставить cookie вручную
login-cookie-open = Открыть { $provider }
login-cookie-submit = Продолжить
login-cookie-hint = Вставьте сюда заголовок запроса Cookie
login-cookie-step-1 = Откройте music.youtube.com и убедитесь, что вы вошли в аккаунт. Лучше всего работает окно в режиме инкогнито.
login-cookie-step-2 = Нажмите F12, откройте вкладку «Сеть» и перезагрузите страницу.
login-cookie-step-3 = Выберите любой запрос с именем «browse» или «next».
login-cookie-step-4 = На вкладке «Заголовки» найдите Cookie в заголовках запроса, щёлкните правой кнопкой и скопируйте значение.
login-cookie-step-note = Вставьте значение целиком: панели «Куки» недостаточно, потому что значение должно содержать SAPISID и __Secure-3PAPISID.
login-cookie-header-title = Вставьте cookie { $provider }, чтобы завершить вход
login-cookie-apple-step-3 = Выберите любой запрос к { $site }.
login-cookie-apple-note = Вставьте значение целиком: оно должно содержать { $cookie }.
login-cookie-named-title = Вставьте cookie { $provider }, чтобы завершить вход
login-cookie-named-hint = Вставьте сюда значение cookie
login-cookie-named-step-1 = Откройте { $site } и убедитесь, что вы вошли в аккаунт.
login-cookie-named-step-2 = Нажмите F12 и откройте вкладку Хранилище в Firefox или Application в Chrome.
login-cookie-named-step-3 = Раскройте Cookies, выберите { $site } и найдите cookie с именем { $cookie }.
login-cookie-named-step-4 = Дважды щёлкните по его значению и скопируйте его.
login-cookie-named-note = Достаточно одного значения { $cookie }. Целый заголовок Cookie из вкладки Сеть тоже подойдёт.
login-guest-title = Гостевой режим
login-guest-use = Открыть гостевой режим
login-device-code = Введите этот код на { $url }
login-server-title = Подключитесь к своему серверу Subsonic
login-server-detail = Navidrome, Gonic или любой сервер OpenSubsonic.
login-subsonic-hint = Для Navidrome, Gonic и любого другого сервера OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Подключитесь к Jellyfin
login-jellyfin-detail = Войдите в свой аккаунт Jellyfin.
login-quick-connect = Войти через Quick Connect
login-username-hint = Имя пользователя
login-password-hint = Пароль
login-server-submit = Войти
login-server-edit-title = Изменить сервер
login-password-keep = Оставьте пустым, чтобы сохранить текущий пароль.
login-connection-name = Название
login-connection-name-hint = Домашний сервер
login-account-title = Выберите аккаунт
login-account-detail = В этой сессии выполнен вход в несколько аккаунтов Google. Выберите тот, который должна использовать Tafla.
login-profile-title = Выберите профиль
login-profile-detail = В этом аккаунте несколько профилей. Выберите тот, который должна использовать Tafla.
login-server-pick-title = Выберите сервер
login-server-pick-detail = Этому аккаунту Plex доступно несколько серверов. Выберите тот, с которого будет играть Tafla.
login-library-title = Выберите музыкальную библиотеку
login-library-detail = На этом сервере несколько музыкальных библиотек. Выберите ту, которую будет показывать Tafla.
login-choose-title = Вход в { $provider }
login-choose-detail = Выберите способ входа в { $provider }.
login-providers = Музыкальные сервисы
login-welcome-title = Добро пожаловать в Tafla
login-welcome-detail = Другие сервисы можно добавить позже в настройках.
login-headline = Вся ваша музыка
login-spotify-detail = Подключите аккаунт Spotify Premium. Вход откроется в браузере, на странице самого Spotify.
login-connect-spotify = Подключить Spotify
login-other-services = Другие сервисы
login-or = или
login-offline-title = Офлайн
login-offline-use = Продолжить офлайн

# album and playlist pages

# playlist folder page
folder-empty = Эта папка пуста
folder-missing = Этой папки больше нет в вашей медиатеке

# artist page
artist-eyebrow = Исполнитель
artist-monthly-listeners = { $count ->
    [one] { $value } слушатель в месяц
    [few] { $value } слушателя в месяц
   *[other] { $value } слушателей в месяц
}
artist-followers = { $count ->
    [one] { $value } подписчик
    [few] { $value } подписчика
    [many] { $value } подписчиков
   *[other] { $value } подписчика
}
artist-popular = Популярное
artist-popular-empty = Пока нечего слушать у этого исполнителя
artist-favorite-songs = Ваши любимые треки
artist-favorite-songs-count = { $count ->
    [one] { $count } трек в избранном
    [few] { $count } трека в избранном
    [many] { $count } треков в избранном
   *[other] { $count } трека в избранном
}
artist-releases = Релизы
release-countdown-heading = До релиза осталось
release-countdown-left =
    Выйдет через { $days ->
        [one] { $days } день
        [few] { $days } дня
        [many] { $days } дней
       *[other] { $days } дня
    }, { $hours ->
        [one] { $hours } час
        [few] { $hours } часа
        [many] { $hours } часов
       *[other] { $hours } часа
    }, { $minutes ->
        [one] { $minutes } минуту
        [few] { $minutes } минуты
        [many] { $minutes } минут
       *[other] { $minutes } минуты
    } и { $seconds ->
        [one] { $seconds } секунду
        [few] { $seconds } секунды
        [many] { $seconds } секунд
       *[other] { $seconds } секунды
    }
release-countdown-days = { $count ->
        [one] День
        [few] Дня
        [many] Дней
       *[other] Дня
    }
release-countdown-hours = { $count ->
        [one] Час
        [few] Часа
        [many] Часов
       *[other] Часа
    }
release-countdown-minutes = { $count ->
        [one] Минута
        [few] Минуты
        [many] Минут
       *[other] Минуты
    }
release-countdown-seconds = { $count ->
        [one] Секунда
        [few] Секунды
        [many] Секунд
       *[other] Секунды
    }
artist-filter-all = Все
artist-filter-singles = Синглы
artist-filter-eps = EP
artist-playlists = Плейлисты
artist-appears-on = С участием исполнителя
album-also-like = Вам также может понравиться
album-more-by = Ещё от исполнителя { $artist }
album-similar-artists = Похожие исполнители
album-label = ℗ { $label }
album-disc = Диск { $number }
album-disc-work = Диск { $number } · { $work }
album-other-tracks = Другие треки

# user profile page
user-eyebrow = Профиль
user-followers = { $count ->
    [one] { $value } подписчик
    [few] { $value } подписчика
   *[other] { $value } подписчиков
}
user-following = { $count ->
    [one] { $value } подписка
    [few] { $value } подписки
   *[other] { $value } подписок
}
user-follow = Подписаться
user-followed = Вы подписаны
user-unfollow = Отписаться
user-playlists = Публичные плейлисты
user-playlists-empty = Пока нет публичных плейлистов

# home page
home-greeting-morning = Доброе утро
home-greeting-afternoon = Добрый день
home-greeting-evening = Добрый вечер
home-quick-picks = Быстрый выбор
home-quick-picks-empty = Добавьте несколько треков в избранное, и они появятся здесь
home-recently-added = Недавно добавленные
home-newest-releases = Новые релизы
home-recently-played = Недавно прослушанные
home-suggested = Песни для открытий
home-most-played = Чаще всего слушаете
home-favorite-albums = Избранные альбомы
home-artists = Исполнители
home-collection-albums = Альбомы из вашей коллекции

# powerbar (quick search)
powerbar-title = Быстрый поиск
powerbar-open = Открыть
powerbar-queue = Добавить в очередь
powerbar-song = Перейти к треку
powerbar-mine = В вашей медиатеке
powerbar-others = В { $name }

# search page
search-placeholder = Что хотите послушать?
search-browse = Обзор
search-submit = Найти
search-open-link = Открыть ссылку в Tafla
search-recent = Недавние запросы
search-forget = Удалить из истории
genre-empty = Здесь пока пусто
genre-featured = Рекомендуемое
search-best-match = Лучшее совпадение
search-no-matches = Ничего не найдено
search-results = Результаты
search-artists = Исполнители
search-albums-playlists = Альбомы и плейлисты
search-songs-stations = Треки и радиостанции
search-services = Сервисы в этих результатах
search-also-on = Есть и в сервисе { $name }
search-plays-from = Играет из сервиса { $name }
search-services-all = Все
search-service-count = { $name } · { $count }
search-service-asking = Поиск в сервисе { $name }…
search-service-waiting = Поиск ещё идёт…
search-service-found = { $name }: { $count ->
    [0] ничего не найдено
    [one] { $count } результат
    [few] { $count } результата
    [many] { $count } результатов
   *[other] { $count } результатов
}
search-service-lost = Сервис { $name } сейчас недоступен. Нажмите, чтобы повторить
search-service-checked = Сервис { $name } хочет убедиться, что вы человек. Нажмите, чтобы пройти проверку
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } трек в медиатеке
        [few] { $count } трека в медиатеке
       *[other] { $count } треков в медиатеке
    }

# song page
song-eyebrow = Трек
song-view-album = Открыть альбом
song-on-album = На альбоме «{ $album }»
song-similar = Похожее
song-waveform = Форма волны
song-yours = У вас
song-yours-plays = { $count ->
    [1] Прослушано один раз
    [one] Прослушано { $count } раз
    [few] Прослушано { $count } раза
    [many] Прослушано { $count } раз
   *[other] Прослушано { $count } раза
}
song-yours-liked = В избранном с { $date }
song-yours-playlists = { $count ->
    [1] В вашем плейлисте
   *[other] В ваших плейлистах
}
song-show-in-folder = Показать в папке
song-album-artist = Исполнитель альбома
song-streams-count = Прослушиваний: { $shown }
song-description = Описание
song-position = Позиция
song-label = Лейбл
song-credits = Авторы
song-performed-by = Исполнение
song-credits-performance = Исполнители
song-credits-writing = Музыка и слова
song-credits-production = Продюсирование и звук
song-credits-sources = Источники
song-role-main-artist = Основной исполнитель
song-role-featured-artist = Приглашённый исполнитель
song-role-performer = Исполнитель
song-role-remixer = Автор ремикса
song-role-actor = Актёр
song-role-conductor = Дирижёр
song-role-orchestra = Оркестр
song-role-composer = Композитор
song-role-lyricist = Автор слов
song-role-writer = Автор
song-role-arranger = Аранжировщик
song-role-producer = Продюсер
song-role-co-producer = Сопродюсер
song-role-mixing-engineer = Инженер по сведению
song-role-mastering-engineer = Инженер по мастерингу
song-role-recording-engineer = Инженер звукозаписи
song-role-engineer = Звукорежиссёр
song-role-publisher = Издатель
song-role-assistant-engineer = Ассистент звукорежиссёра
song-role-executive-producer = Исполнительный продюсер
song-role-vocalist = Вокал
song-role-background-vocalist = Бэк-вокал
song-role-programmer = Программирование
song-role-soloist = Солист
song-role-choir = Хор
song-role-chorus-master = Хормейстер
song-role-concertmaster = Концертмейстер
song-tempo = Темп
song-language = Язык
song-explicit = Ненормативная лексика
song-local = Локальный файл
artist-about = Об исполнителе
artist-about-fallback = Послушайте популярные треки и релизы исполнителя.
artist-about-open = Перейти к исполнителю
song-copyright = © { $notice }
track-row-name = { $title } — { $artists }

# tags
tags-edit-title = Изменение тегов
tags-sheet-song = Трек
tags-sheet-album = Альбом
tags-sheet-details = Детали
tags-title = Название
tags-artist = Исполнитель
tags-artists = Исполнители
tags-add-artist = Добавить исполнителя
tags-remove-artist = Удалить этого исполнителя
tags-track = Номер трека
tags-track-total = Треков в релизе
tags-disc = Номер диска
tags-disc-total = Дисков в релизе
tags-album = Альбом
tags-album-artist = Исполнитель альбома
tags-album-artists = Исполнители альбома
tags-year = Год
tags-genre = Жанр
tags-composer = Композитор
tags-publisher = Издатель
tags-isrc = ISRC
tags-comment = Комментарий
tags-keep-dates = Сохранить дату файла

# New releases
releases-eyebrow = От исполнителей, на которых вы подписаны
releases-checking = Проверено исполнителей: { $done } из { $total }
releases-filters = Типы релизов
releases-filter-albums = Альбомы
releases-filter-singles = Синглы и EP
releases-filter-compilations = Сборники
releases-filter-appears-on = С участием
releases-empty = За это время у исполнителей, на которых вы подписаны, не было релизов.
releases-no-artists = Подпишитесь на исполнителей, чтобы видеть здесь их новые релизы.
releases-filtered = Релизов таких типов нет.
releases-not-loaded = Не удалось загрузить новые релизы.
releases-load-more = Загрузить ещё
releases-this-week = На этой неделе
releases-last-week = На прошлой неделе
releases-month = { $month ->
    [1] Январь
    [2] Февраль
    [3] Март
    [4] Апрель
    [5] Май
    [6] Июнь
    [7] Июль
    [8] Август
    [9] Сентябрь
    [10] Октябрь
    [11] Ноябрь
   *[12] Декабрь
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Этот сервис пока не поддерживает раздел «Новые релизы».
releases-guest = Раздел «Новые релизы» недоступен в гостевом режиме. Без входа в аккаунт Tafla не видит, на каких исполнителей вы подписаны.
releases-offline = Подключитесь к интернету, чтобы догрузить новые релизы.
releases-incomplete = Не удалось загрузить релизы некоторых исполнителей.

statistics-title = Ваша статистика
statistics-periods = Период
statistics-period-week = Неделя
statistics-period-month = Месяц
statistics-period-year = Год
statistics-period-all = Всё время
statistics-listened-week = Время прослушивания за эту неделю
statistics-listened-month = Время прослушивания за этот месяц
statistics-listened-year = Время прослушивания за этот год
statistics-listened-all = Общее время прослушивания
statistics-hours = { $hours } ч { $minutes } мин
statistics-minutes = { $minutes } мин
statistics-more = На { $time } больше, чем к этому моменту { $period ->
    [week] на прошлой неделе
    [month] в прошлом месяце
   *[year] в прошлом году
}
statistics-less = На { $time } меньше, чем к этому моменту { $period ->
    [week] на прошлой неделе
    [month] в прошлом месяце
   *[year] в прошлом году
}
statistics-same = Столько же, сколько к этому моменту { $period ->
    [week] на прошлой неделе
    [month] в прошлом месяце
   *[year] в прошлом году
}
statistics-plays = { $count ->
    [one] прослушивание
    [few] прослушивания
    [many] прослушиваний
   *[other] прослушивания
}
statistics-songs = { $count ->
    [one] уникальный трек
    [few] уникальных трека
    [many] уникальных треков
   *[other] уникального трека
}
statistics-peak = Пик прослушивания
statistics-chart-days = Время прослушивания по дням
statistics-chart-months = Время прослушивания по месяцам
statistics-chart-hours = Время прослушивания по часам
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Самые прослушиваемые исполнители
statistics-top-songs = Самые прослушиваемые треки
statistics-top-albums = Самые прослушиваемые альбомы
statistics-empty = Пока слишком мало данных
statistics-empty-detail = Послушайте несколько треков, и здесь появятся ваши любимые исполнители, треки и альбомы.
statistics-not-loaded = Не удалось загрузить статистику.
statistics-note = Учитывается то, что вы слушаете в Tafla, а на других устройствах только пока Tafla открыта.
statistics-note-since = { statistics-note } Данные с { $date }.
statistics-estimated = Время прослушивания до { $date } рассчитано приблизительно по истории прослушиваний.
statistics-earlier = Раньше
statistics-later = Позже
statistics-listened = Время прослушивания
statistics-listened-range = Время прослушивания: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = На { $time } больше, чем { $period ->
    [week] неделей
    [month] месяцем
   *[year] годом
} ранее
statistics-less-before = На { $time } меньше, чем { $period ->
    [week] неделей
    [month] месяцем
   *[year] годом
} ранее
statistics-same-before = Столько же, сколько { $period ->
    [week] неделей
    [month] месяцем
   *[year] годом
} ранее
statistics-share = { $percent }% от прослушанного { $period ->
    [week] за всю неделю
    [month] за весь месяц
    [year] за весь год
   *[all] за всё время
}
statistics-back = Назад ко всему периоду
statistics-back-hours = Назад ко всем часам
statistics-day-ahead = Этот день ещё впереди
statistics-month-ahead = Этот месяц ещё впереди
statistics-quiet = Здесь тишина
statistics-quiet-day = В этот день ничего не играло.
statistics-quiet-then = Тогда ничего не играло.
statistics-quiet-hour = В этот час ничего не играло.
statistics-quiet-yet = Пока ничего не играло. Включите что-нибудь, и оно появится здесь.
statistics-open-history = Открывает историю прослушиваний
statistics-show-songs = Показывает весь рейтинг треков
statistics-open-day = Показывает этот день
statistics-order = Порядок
statistics-order-plays = Прослушивания
statistics-order-time = Время
statistics-long-artists = Исполнители, которых вы слушали дольше всего
statistics-long-songs = Треки, которые вы слушали дольше всего
statistics-long-albums = Альбомы, которые вы слушали дольше всего
statistics-show-all = Показать все ({ $count })
statistics-play-top = Играть топ-{ $count }
statistics-save = Сохранить как плейлист
statistics-days = { $count ->
    [one] { $count } день
    [few] { $count } дня
    [many] { $count } дней
   *[other] { $count } дня
}
statistics-streak = подряд с музыкой, ваш рекорд: { $longest }
statistics-streak-record = подряд с музыкой, это ваш рекорд!
statistics-streak-longest = подряд с музыкой, ваша самая длинная серия
statistics-busiest = Больше всего музыки: { $time }
statistics-newcomers = { $count ->
    [one] исполнитель, которого вы услышали впервые
    [few] исполнителя, которых вы услышали впервые
    [many] исполнителей, которых вы услышали впервые
   *[other] исполнителя, которых вы услышали впервые
}
song-fans = Фанаты
song-fans-boards = Рейтинг фанатов
song-fans-top = Топ
song-fans-first = Первые
song-fans-top-caption = Слушали больше всех
song-fans-first-caption = Слушали больше всех { $days ->
    [1] в первый день
    [one] за первый { $days } день
    [few] за первые { $days } дня
    [many] за первые { $days } дней
   *[other] за первые { $days } дня
}
song-fan-plays = Прослушиваний: { $shown }
