# track menu
menu-new-playlist = Новый плейлист
menu-remove-copies-from-playlist = { $count ->
    [one] Удалить { $count } копию из плейлиста
    [few] Удалить все { $count } копии из плейлиста
    [many] Удалить все { $count } копий из плейлиста
   *[other] Удалить все { $count } копии из плейлиста
}
menu-new-folder = Новая папка
menu-import-playlist = Импорт плейлиста…
menu-playlist-from-folder = Плейлист из папки…
menu-no-playlists = Нет плейлистов
menu-search-playlists = Поиск плейлиста
menu-search-folders = Поиск папки
menu-save-library = Медиатека
menu-add-to-library = В избранное
menu-remove-from-library = Убрать из избранного
menu-side-like = Добавить в избранное в сервисе { $name }
menu-side-unlike = Убрать из избранного в сервисе { $name }
menu-remove-tracks-from-playlist = { $count ->
    [one] Удалить { $count } трек из плейлиста
    [few] Удалить { $count } трека из плейлиста
   *[other] Удалить { $count } треков из плейлиста
}
menu-remove-tracks-from-history = { $count ->
    [one] Удалить { $count } трек из истории
    [few] Удалить { $count } трека из истории
   *[other] Удалить { $count } треков из истории
}
menu-download = Скачать
menu-remove-download = Удалить загрузку
menu-downloading = Скачивается. Щёлкните для остановки
menu-start-radio = Запустить радио
menu-repost = Сделать репост
menu-unrepost = Удалить репост
menu-follow-person = Подписаться на этого человека
menu-unfollow-person = Отписаться от этого человека
menu-follow-checking = Проверяем подписку…
menu-go-to-album = Перейти к альбому
menu-go-to-artist = Перейти к исполнителю
menu-go-to-playlist = Перейти к плейлисту
menu-go-to-folder = Перейти к папке
menu-move-to-folder = Переместить в папку
menu-folder-top = Без папки
menu-view-details = Подробнее
menu-open-in-apple-music = Открыть в Apple Music
menu-copy-link = Копировать ссылку
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = Откроется в любом сервисе через sono.rs
menu-copy-local-path = Путь к файлу
menu-select-all = Выделить всё
menu-remove-from-queue = Убрать из очереди
menu-export-playlist = Экспортировать плейлист…
menu-add-playlist-to-library = Добавить в медиатеку
menu-remove-playlist-from-library = Удалить из медиатеки
menu-make-playlist-public = Сделать публичным
menu-make-playlist-private = Сделать приватным
menu-play-artist = Играть исполнителя
menu-play-album = Играть альбом
menu-play-playlist = Играть плейлист
menu-play-from = Играть из
menu-find-copy = Найти в другом сервисе
menu-play-station = Играть станцию

# playlist editor
menu-copy-link-none = Здесь нет ссылки, которой можно поделиться
menu-copy-link-local = У локальных исполнителей и плейлистов нет ссылок
menu-play-next = { $count ->
    [1] Играть следующим
    [one] Играть { $count } трек следующим
    [few] Играть { $count } трека следующими
   *[other] Играть { $count } треков следующими
}
menu-add-to-queue = { $count ->
    [1] Добавить в очередь
    [one] Добавить { $count } трек в очередь
    [few] Добавить { $count } трека в очередь
   *[other] Добавить { $count } треков в очередь
}
menu-play-last = { $count ->
    [1] Играть в конце
    [one] Играть { $count } трек в конце
    [few] Играть { $count } трека в конце
   *[other] Играть { $count } треков в конце
}
menu-delete-track-files = { $count ->
    [1] Удалить файл трека
   *[other] Удалить файлы треков ({ $count })
}
menu-add-to-playlist = { $count ->
    [1] Добавить в плейлист
    [one] Добавить { $count } трек в плейлист
    [few] Добавить { $count } трека в плейлист
   *[other] Добавить { $count } треков в плейлист
}

# smart rules
smart-rules-create-title = Новый умный плейлист
smart-rules-edit-title = Умные правила
smart-rules-loading = Читаем правила с сервера…
smart-rules-saving = Сохранение…
smart-rules-failed-title = Не удалось прочитать правила
smart-rules-match-all = Все
smart-rules-match-any = Любое
smart-rules-match-toggle = Выполнять все эти правила или любое из них
smart-rules-of-following = из следующих правил
smart-rules-add-condition = Добавить условие
smart-rules-add-group = Добавить группу
smart-rules-remove-group = Удалить эту группу
smart-rules-remove-condition = Удалить это правило
smart-rules-empty-group = Здесь пока нет правил
smart-rules-field = Поле
smart-rules-custom-field = Своё поле
smart-rules-custom-field-pick = Своё поле…
smart-rules-custom-field-placeholder = Название тега
smart-rules-operator = Оператор
smart-rules-value-placeholder = Значение
smart-rules-range-and = и
smart-rules-true = Да
smart-rules-false = Нет
smart-rules-unknown-note = Сохранено так, как прислал сервер
smart-rules-synced-title = Этот плейлист синхронизируется из файла
smart-rules-synced-message = Следующее сканирование может перезаписать изменения, сделанные здесь.
smart-rules-sort-label = Сортировка
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Без направления
smart-rules-order-asc = По возрастанию
smart-rules-order-desc = По убыванию
smart-rules-order-toggle = Направление сортировки
smart-rules-limit-label = Лимит
smart-rules-limit-placeholder = Все совпадения
smart-rules-problem-empty-group = В группе нет правил
smart-rules-problem-missing-field = В условии не указано поле
smart-rules-problem-range = Для диапазона нужны нижняя и верхняя границы
smart-rules-problem-days = Для числа дней нужно число
smart-rules-problem-playlist = Для правила плейлиста нужен плейлист
smart-rules-problem-truth = Правилу нужно значение «да» или «нет»
smart-rules-problem-compared = Значение не подходит для правила
smart-rules-problem-boolean = Логическому полю нужно значение «да» или «нет»
smart-rules-problem-bad-order = Порядок может быть только asc или desc

# playlist editor
playlist-name-placeholder = Название плейлиста
playlist-create-title = Создать плейлист
playlist-create-shelf = Сохранить в
playlist-edit-title = Редактировать плейлист
playlist-cover-choose = Выбрать картинку
playlist-cover-remove = Убрать обложку
playlist-cover-unopenable = Tafla не может открыть этот файл
playlist-cover-too-large = Картинка больше 40 МБ
playlist-cover-not-a-picture = Это не картинка в JPEG, PNG или WebP

# cover viewer
playlist-delete-title = Удалить плейлист
folder-name-placeholder = Название папки
folder-create-title = Создать папку
folder-rename-title = Переименовать папку
folder-delete-title = Удалить папку
folder-delete-confirm = Удалить «{ $name }»? Плейлисты из неё останутся в медиатеке.
playlist-again-title = Добавить ещё раз?
playlist-again-confirm = Этот трек уже есть в «{ $name }». Добавить копию?
playlist-again-add = Добавить ещё раз

# station editor
station-create = Новая станция
station-create-title = Новая радиостанция
station-edit-title = Изменить радиостанцию
station-delete-title = Удалить радиостанцию
station-name = Название
station-name-placeholder = Название станции
station-name-missing = Введите название станции
station-address = Адрес потока
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Введите адрес, который начинается с http:// или https://
station-homepage = Сайт
station-homepage-placeholder = Необязательно
station-cover = Логотип
station-cover-placeholder = Адрес картинки, необязательно
station-cover-choose = Выбрать картинку
station-play = Играть
station-website = Открыть сайт
station-copy-address = Копировать адрес потока
station-edit = Изменить
station-remove = Удалить
stations-import = Импорт станций
stations-export = Экспорт станций
menu-import-stations = Импорт станций…
menu-export-stations = Экспорт станций…

# confirm

# cover viewer
cover-view = Посмотреть обложку
cover-zoom-in = Увеличить
cover-zoom-out = Уменьшить
cover-zoom-fit = По размеру окна
cover-copy-address = Копировать адрес картинки

# confirm
confirm-delete-track-files-title = Удалить файлы треков?
confirm-delete-track-files = { $count ->
    [one] { $count } файл будет безвозвратно удалён с диска. Это действие нельзя отменить.
    [few] { $count } файла будут безвозвратно удалены с диска. Это действие нельзя отменить.
    [many] { $count } файлов будут безвозвратно удалены с диска. Это действие нельзя отменить.
   *[other] { $count } файла будут безвозвратно удалены с диска. Это действие нельзя отменить.
    }
confirm-uninstall-widevine-title = Удалить модуль Widevine?
confirm-uninstall-widevine = Tafla удалит копию, скачанную у Google. { -protected-tracks } перестанут играть, пока модуль не будет скачан снова.
confirm-remove-soloist-title = Удалить Soloist?
confirm-remove-soloist = Tafla удалит программу Soloist, ваш API-ключ и её вход в аккаунт. Spotify вернётся на встроенный плеер.
confirm-remove-downloads-title = Удалить все загрузки?
confirm-remove-downloads = Все скачанные треки из всех сервисов будут удалены с этого компьютера. Они снова будут играть по сети, пока вы не скачаете их заново.
confirm-delete-named = Удалить «{ $name }»? Это действие нельзя отменить.
confirm-delete-comment-title = Удалить этот комментарий?
confirm-delete-comment = Комментарий исчезнет для всех. Это действие нельзя отменить.
confirm-open-website-title = Открыть сайт?
confirm-open-website = Ссылка { $url } откроется в браузере.
confirm-continue = Продолжить
confirm-leave-playlist-title = Покинуть этот плейлист?
confirm-leave-playlist = Вы больше не будете участвовать в «{ $name }». Вернуться можно только по новому приглашению.
confirm-remove-copies-title = Удалить все копии?
confirm-remove-copies = { $count ->
    [one] Из плейлиста будет удалена { $count } копия выбранных треков, а не только выделенные.
    [few] Из плейлиста будут удалены все { $count } копии выбранных треков, а не только выделенные.
    [many] Из плейлиста будут удалены все { $count } копий выбранных треков, а не только выделенные.
   *[other] Из плейлиста будут удалены все { $count } копии выбранных треков, а не только выделенные.
}
confirm-remove-copies-all = Удалить все
confirm-discard-theme-title = Отбросить несохранённую тему?
confirm-discard-theme = Изменения в теме «{ $name }» будут потеряны.

# copying a playlist to another service
menu-copy-to-service = Копировать в другой сервис
transfer-title = Копирование в другой сервис
transfer-choose = Куда скопировать «{ $name }»? Tafla поищет там каждый трек и покажет результат, прежде чем что-либо создавать.
transfer-no-targets = Сначала войдите в другой сервис или добавьте папку с музыкой. Копировать в Deezer пока нельзя.
transfer-accounts = Открыть аккаунты
transfer-opening = Подготовка…
transfer-looking = Ищем треки из «{ $name }» ({ $service })
transfer-copying = Добавляем треки в «{ $name }» ({ $service })
transfer-progress = { $done } из { $all }
transfer-slowed = { $service } просит паузу, поэтому Tafla немного подождёт.
transfer-all = Все { $count }
transfer-found = Найдено { $count }
transfer-unsure = Под вопросом { $count }
transfer-missing = Не найдено { $count }
transfer-left-out = Пропущено { $count }
transfer-filter = Какие треки показать
transfer-name = Название нового плейлиста
transfer-review = Проверьте треки, прежде чем копировать «{ $name }» ({ $service }). Ваш плейлист останется без изменений.
transfer-private = Новый плейлист будет приватным.
transfer-visibility = Tafla не может задать, кому видны плейлисты в { $service }, поэтому после копирования проверьте это там.
transfer-single = Повторяющийся трек попадёт туда только один раз.
transfer-limit = В плейлисте { $service } может быть не больше { $count } треков, поэтому добавятся только первые { $count }.
transfer-unsure-note = { $count ->
    [one] { $count } трек, в котором Tafla не уверена, будет скопирован, только если вы его примете.
    [few] { $count } трека, в которых Tafla не уверена, будут скопированы, только если вы их примете.
    [many] { $count } треков, в которых Tafla не уверена, будут скопированы, только если вы их примете.
   *[other] { $count } трека, в которых Tafla не уверена, будут скопированы, только если вы их примете.
}
transfer-accept-unsure = Принять все под вопросом
transfer-create = { $count ->
    [one] Создать плейлист из { $count } трека
   *[other] Создать плейлист из { $count } треков
}
transfer-accept = Взять этот трек
transfer-other = Выбрать другой вариант
transfer-leave-out = Пропустить
transfer-bring-back = Вернуть
transfer-nothing = Не найдено
transfer-unchecked = Не удалось проверить
transfer-skipped = Пропущено
transfer-doubt-title = другое название?
transfer-doubt-artist = другой исполнитель?
transfer-doubt-guest = другие гости?
transfer-doubt-version = другая версия?
transfer-doubt-length = другая длительность
transfer-doubt-explicit = с цензурой или без?
transfer-picker = Выберите вариант для «{ $name }»
transfer-search-placeholder = Поиск по исполнителю и названию
transfer-search = Найти
transfer-search-empty = Ничего не найдено. Попробуйте другие слова.
transfer-choices = Найденные треки
transfer-choose-this = Выбрать
transfer-chosen = Выбрано
transfer-back = Назад к списку
transfer-hide = Продолжить в фоне
transfer-stop = Остановить
transfer-continue = Продолжить
transfer-end = Закончить на этом
transfer-paused-busy = { $service } пока не принимает новые запросы. Подождите несколько минут и продолжите.
transfer-paused-offline = Не удалось связаться с { $service }. Проверьте подключение и продолжите.
transfer-paused-signed-out = { $service } просит войти заново. Сделайте это в настройках и продолжите.
transfer-paused-refused = { $service } отклоняет запрос, поэтому Tafla остановила копирование.
transfer-paused-empty = Здесь нет треков для копирования.
transfer-paused-stopped = Вы остановили копирование.
transfer-paused-interrupted = Tafla закрылась, не закончив копирование.
transfer-kept = В «{ $name }» уже есть { $done } из { $all }. При продолжении добавятся только остальные треки, без повторов.
transfer-done = { $count ->
    [one] Скопирован { $count } трек в «{ $name }» ({ $service }).
    [few] Скопировано { $count } трека в «{ $name }» ({ $service }).
    [many] Скопировано { $count } треков в «{ $name }» ({ $service }).
   *[other] Скопировано { $count } трека в «{ $name }» ({ $service }).
}
transfer-refused = Не удалось добавить в { $service }: { $songs }
transfer-refused-more = Не удалось добавить в { $service }: { $songs } и ещё { $count }
transfer-short = { $count ->
    [one] { $service } показывает на { $count } трек меньше, чем добавила Tafla. Проверьте плейлист в этом сервисе.
    [few] { $service } показывает на { $count } трека меньше, чем добавила Tafla. Проверьте плейлист в этом сервисе.
    [many] { $service } показывает на { $count } треков меньше, чем добавила Tafla. Проверьте плейлист в этом сервисе.
   *[other] { $service } показывает на { $count } трека меньше, чем добавила Tafla. Проверьте плейлист в этом сервисе.
}
transfer-exposed = Tafla не смогла сделать плейлист приватным. Проверьте в { $service }, кому он виден.
transfer-open = Открыть плейлист
