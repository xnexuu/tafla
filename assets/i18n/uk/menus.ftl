# track menu
menu-new-playlist = Новий плейлист
menu-remove-copies-from-playlist = { $count ->
    [1] Вилучити { $count } копію з плейлиста
    [one] Вилучити всі копії з плейлиста: { $count }
    [few] Вилучити всі { $count } копії з плейлиста
    [many] Вилучити всі { $count } копій з плейлиста
   *[other] Вилучити всі { $count } копії з плейлиста
}
menu-new-folder = Нова папка
menu-import-playlist = Імпортувати плейлист…
menu-playlist-from-folder = Плейлист із папки…
menu-no-playlists = Немає плейлистів
menu-search-playlists = Пошук плейлиста
menu-search-folders = Пошук папки
menu-save-library = Медіатека
menu-add-to-library = До улюбленого
menu-remove-from-library = Прибрати з улюбленого
menu-side-like = Додати в улюблене в сервісі { $name }
menu-side-unlike = Прибрати з улюбленого в сервісі { $name }
menu-remove-tracks-from-playlist = { $count ->
    [one] Вилучити { $count } трек з плейлиста
    [few] Вилучити { $count } треки з плейлиста
   *[other] Вилучити { $count } треків з плейлиста
}
menu-remove-tracks-from-history = { $count ->
    [one] Вилучити { $count } трек з історії
    [few] Вилучити { $count } треки з історії
   *[other] Вилучити { $count } треків з історії
}
menu-download = Завантажити
menu-remove-download = Видалити завантаження
menu-downloading = Завантажується. Натисніть, щоб зупинити
menu-start-radio = Запустити радіо
menu-repost = Зробити репост
menu-unrepost = Прибрати репост
menu-follow-person = Підписатися на цю людину
menu-unfollow-person = Відписатися від цієї людини
menu-follow-checking = Перевіряємо, чи ви підписані…
menu-go-to-album = Перейти до альбому
menu-go-to-artist = Перейти до виконавця
menu-go-to-playlist = Перейти до плейлиста
menu-go-to-folder = Перейти до папки
menu-move-to-folder = Перемістити в папку
menu-folder-top = Без папки
menu-view-details = Докладніше
menu-open-in-apple-music = Відкрити в Apple Music
menu-copy-link = Копіювати посилання
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = Відкривається в будь-якому сервісі через sono.rs
menu-copy-local-path = Локальний шлях
menu-select-all = Вибрати все
menu-remove-from-queue = Вилучити з черги
menu-export-playlist = Експортувати плейлист…
menu-add-playlist-to-library = Додати до медіатеки
menu-remove-playlist-from-library = Вилучити з медіатеки
menu-make-playlist-public = Зробити публічним
menu-make-playlist-private = Зробити приватним
menu-play-artist = Відтворити виконавця
menu-play-album = Відтворити альбом
menu-play-playlist = Відтворити плейлист
menu-play-from = Відтворити з
menu-find-copy = Знайти в іншому сервісі
menu-play-station = Відтворити станцію

# playlist editor
menu-copy-link-none = Тут немає посилання, яким можна поділитися
menu-copy-link-local = Локальні виконавці й плейлисти не мають посилань
menu-play-next = { $count ->
    [1] Відтворити наступним
    [one] Відтворити { $count } трек наступним
    [few] Відтворити { $count } треки наступними
   *[other] Відтворити { $count } треків наступними
}
menu-add-to-queue = { $count ->
    [1] Додати до черги
    [one] Додати { $count } трек до черги
    [few] Додати { $count } треки до черги
   *[other] Додати { $count } треків до черги
}
menu-play-last = { $count ->
    [1] Відтворити наприкінці
    [one] Відтворити { $count } трек наприкінці
    [few] Відтворити { $count } треки наприкінці
   *[other] Відтворити { $count } треків наприкінці
}
menu-delete-track-files = { $count ->
    [1] Видалити файл треку
   *[other] Видалити файли треків: { $count }
}
menu-add-to-playlist = { $count ->
    [1] Додати до плейлиста
    [one] Додати { $count } трек до плейлиста
    [few] Додати { $count } треки до плейлиста
    [many] Додати { $count } треків до плейлиста
   *[other] Додати { $count } треку до плейлиста
}

# smart rules
smart-rules-create-title = Новий розумний плейлист
smart-rules-edit-title = Розумні правила
smart-rules-loading = Читаємо правила із сервера…
smart-rules-saving = Збереження…
smart-rules-failed-title = Не вдалося прочитати правила
smart-rules-match-all = Усі
smart-rules-match-any = Будь-яке
smart-rules-match-toggle = Виконувати всі ці правила або будь-яке з них
smart-rules-of-following = з наступних правил
smart-rules-add-condition = Додати умову
smart-rules-add-group = Додати групу
smart-rules-remove-group = Вилучити цю групу
smart-rules-remove-condition = Вилучити це правило
smart-rules-empty-group = Тут ще немає правил
smart-rules-field = Поле
smart-rules-custom-field = Власне поле
smart-rules-custom-field-pick = Власне поле…
smart-rules-custom-field-placeholder = Назва тегу
smart-rules-operator = Оператор
smart-rules-value-placeholder = Значення
smart-rules-range-and = і
smart-rules-true = Так
smart-rules-false = Ні
smart-rules-unknown-note = Збережено так, як надіслав сервер
smart-rules-synced-title = Цей плейлист синхронізується з файлу
smart-rules-synced-message = Наступне сканування може перезаписати зміни, зроблені тут.
smart-rules-sort-label = Сортування
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Без напрямку
smart-rules-order-asc = За зростанням
smart-rules-order-desc = За спаданням
smart-rules-order-toggle = Напрямок сортування
smart-rules-limit-label = Ліміт
smart-rules-limit-placeholder = Усі збіги
smart-rules-problem-empty-group = У групі немає правил
smart-rules-problem-missing-field = В умові не вказано поле
smart-rules-problem-range = Для діапазону потрібні нижня й верхня межі
smart-rules-problem-days = Для кількості днів потрібне число
smart-rules-problem-playlist = Для правила плейлиста потрібен плейлист
smart-rules-problem-truth = Правилу потрібне значення «так» або «ні»
smart-rules-problem-compared = Значення не підходить для правила
smart-rules-problem-boolean = Логічному полю потрібне значення «так» або «ні»
smart-rules-problem-bad-order = Порядок може бути лише asc або desc

# playlist editor
playlist-name-placeholder = Назва плейлиста
playlist-create-title = Створити плейлист
playlist-create-shelf = Зберегти в
playlist-edit-title = Редагувати плейлист
playlist-cover-choose = Вибрати зображення
playlist-cover-remove = Прибрати обкладинку
playlist-cover-unopenable = Tafla не може відкрити цей файл
playlist-cover-too-large = Зображення більше за 40 МБ
playlist-cover-not-a-picture = Це не зображення JPEG, PNG чи WebP

# cover viewer
playlist-delete-title = Видалити плейлист
folder-name-placeholder = Назва папки
folder-create-title = Створити папку
folder-rename-title = Перейменувати папку
folder-delete-title = Видалити папку
folder-delete-confirm = Видалити «{ $name }»? Плейлисти з неї залишаться в медіатеці.
playlist-again-title = Додати ще раз?
playlist-again-confirm = Цей трек уже є в «{ $name }». Додати копію?
playlist-again-add = Додати ще раз

# station editor
station-create = Нова станція
station-create-title = Нова радіостанція
station-edit-title = Редагувати радіостанцію
station-delete-title = Видалити радіостанцію
station-name = Назва
station-name-placeholder = Назва станції
station-name-missing = Дайте станції назву
station-address = Адреса потоку
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Введіть адресу, що починається з http:// або https://
station-homepage = Сайт
station-homepage-placeholder = Необов'язково
station-cover = Логотип
station-cover-placeholder = Адреса зображення, необов'язково
station-cover-choose = Вибрати зображення
station-play = Відтворити
station-website = Відкрити сайт
station-copy-address = Копіювати адресу потоку
station-edit = Редагувати
station-remove = Видалити
stations-import = Імпортувати станції
stations-export = Експортувати станції
menu-import-stations = Імпортувати станції…
menu-export-stations = Експортувати станції…

# confirm

# cover viewer
cover-view = Переглянути обкладинку
cover-zoom-in = Збільшити
cover-zoom-out = Зменшити
cover-zoom-fit = За розміром вікна
cover-copy-address = Копіювати адресу зображення

# confirm
confirm-delete-track-files-title = Видалити файли треків?
confirm-delete-track-files = { $count ->
    [one] { $count } файл буде остаточно видалено з диска. Цю дію неможливо скасувати.
    [few] { $count } файли буде остаточно видалено з диска. Цю дію неможливо скасувати.
    [many] { $count } файлів буде остаточно видалено з диска. Цю дію неможливо скасувати.
   *[other] { $count } файлу буде остаточно видалено з диска. Цю дію неможливо скасувати.
    }
confirm-uninstall-widevine-title = Видалити модуль Widevine?
confirm-uninstall-widevine = Tafla видалить копію, завантажену від Google. { -protected-tracks } перестануть грати, доки модуль не буде завантажено знову.
confirm-remove-soloist-title = Видалити Soloist?
confirm-remove-soloist = Tafla видалить програму Soloist, ваш API-ключ і її вхід в акаунт. Spotify повернеться до вбудованого плеєра.
confirm-remove-downloads-title = Видалити всі завантаження?
confirm-remove-downloads = Усі завантажені треки з усіх сервісів буде видалено з цього комп'ютера. Вони знову гратимуть із мережі, доки ви не завантажите їх ще раз.
confirm-delete-named = Видалити «{ $name }»? Цю дію неможливо скасувати.
confirm-delete-comment-title = Видалити цей коментар?
confirm-delete-comment = Коментар зникне для всіх. Цю дію неможливо скасувати.
confirm-open-website-title = Відкрити сайт?
confirm-open-website = Посилання { $url } відкриється в браузері.
confirm-continue = Продовжити
confirm-leave-playlist-title = Вийти з цього плейлиста?
confirm-leave-playlist = Ви більше не братимете участі в «{ $name }». Повернутися можна буде лише за новим запрошенням.
confirm-remove-copies-title = Вилучити всі копії?
confirm-remove-copies = { $count ->
    [one] Із плейлиста буде вилучено { $count } копію вибраних треків, а не лише виділені.
    [few] Із плейлиста буде вилучено всі { $count } копії вибраних треків, а не лише виділені.
    [many] Із плейлиста буде вилучено всі { $count } копій вибраних треків, а не лише виділені.
   *[other] Із плейлиста буде вилучено всі { $count } копії вибраних треків, а не лише виділені.
}
confirm-remove-copies-all = Вилучити всі
confirm-discard-theme-title = Відкинути незбережену тему?
confirm-discard-theme = Зміни в темі «{ $name }» буде втрачено.

# copying a playlist to another service
menu-copy-to-service = Копіювати в інший сервіс
transfer-title = Копіювання в інший сервіс
transfer-choose = Куди скопіювати «{ $name }»? Tafla пошукає там кожен трек і покаже результат, перш ніж щось створювати.
transfer-no-targets = Спершу увійдіть в інший сервіс або додайте папку з музикою. Копіювати в Deezer поки не можна.
transfer-accounts = Відкрити акаунти
transfer-opening = Готуємося…
transfer-looking = Шукаємо треки з «{ $name }» ({ $service })
transfer-copying = Додаємо треки до «{ $name }» ({ $service })
transfer-progress = { $done } з { $all }
transfer-slowed = { $service } просить перерви, тож Tafla трохи чекає.
transfer-all = Усі { $count }
transfer-found = Знайдено { $count }
transfer-unsure = Сумнівні { $count }
transfer-missing = Не знайдено { $count }
transfer-left-out = Пропущено { $count }
transfer-filter = Які треки показувати
transfer-name = Назва нового плейлиста
transfer-review = Перевірте треки, перш ніж копіювати «{ $name }» ({ $service }). Ваш плейлист залишиться без змін.
transfer-private = Новий плейлист буде приватним.
transfer-visibility = Tafla не може вибрати, хто бачить плейлисти в { $service }, тож перевірте це там після копіювання.
transfer-single = Трек, який повторюється, потрапить туди лише раз.
transfer-limit = У плейлисті { $service } може бути щонайбільше { $count } треків, тому буде додано лише перші { $count }.
transfer-unsure-note = { $count ->
    [one] { $count } трек, у якому Tafla не впевнена, буде пропущено, якщо ви його не приймете.
    [few] { $count } треки, у яких Tafla не впевнена, буде пропущено, якщо ви їх не приймете.
    [many] { $count } треків, у яких Tafla не впевнена, буде пропущено, якщо ви їх не приймете.
   *[other] { $count } треку, у яких Tafla не впевнена, буде пропущено, якщо ви їх не приймете.
}
transfer-accept-unsure = Прийняти всі сумнівні
transfer-create = { $count ->
    [one] Створити плейлист із { $count } треком
    [few] Створити плейлист із { $count } треками
    [many] Створити плейлист із { $count } треками
   *[other] Створити плейлист із { $count } треку
}
transfer-accept = Узяти цей трек
transfer-other = Вибрати інший варіант
transfer-leave-out = Пропустити
transfer-bring-back = Повернути
transfer-nothing = Не знайдено
transfer-unchecked = Не вдалося перевірити
transfer-skipped = Пропущено
transfer-doubt-title = інша назва?
transfer-doubt-artist = інший виконавець?
transfer-doubt-guest = інші гості?
transfer-doubt-version = інша версія?
transfer-doubt-length = інша тривалість
transfer-doubt-explicit = із цензурою чи без?
transfer-picker = Виберіть варіант для «{ $name }»
transfer-search-placeholder = Пошук за виконавцем і назвою
transfer-search = Знайти
transfer-search-empty = Нічого не знайдено. Спробуйте інші слова.
transfer-choices = Знайдені треки
transfer-choose-this = Вибрати
transfer-chosen = Вибрано
transfer-back = Назад до списку
transfer-hide = Продовжити у фоні
transfer-stop = Зупинити
transfer-continue = Продовжити
transfer-end = Завершити тут
transfer-paused-busy = { $service } поки не приймає нових запитів. Зачекайте кілька хвилин і продовжте.
transfer-paused-offline = Не вдається зв'язатися з { $service }. Перевірте з'єднання й продовжте.
transfer-paused-signed-out = { $service } просить увійти знову. Зробіть це в налаштуваннях і продовжте.
transfer-paused-refused = { $service } відхиляє запити, тож Tafla зупинилася.
transfer-paused-empty = Тут немає треків, які можна скопіювати.
transfer-paused-stopped = Ви зупинили копіювання.
transfer-paused-interrupted = Tafla закрилася до завершення копіювання.
transfer-kept = У «{ $name }» вже є { $done } з { $all } треків. Якщо продовжити, Tafla додасть лише решту, жодного треку двічі.
transfer-done = { $count ->
    [one] Скопійовано { $count } трек до «{ $name }» ({ $service }).
    [few] Скопійовано { $count } треки до «{ $name }» ({ $service }).
    [many] Скопійовано { $count } треків до «{ $name }» ({ $service }).
   *[other] Скопійовано { $count } треку до «{ $name }» ({ $service }).
}
transfer-refused = { $service } не приймає: { $songs }
transfer-refused-more = { $service } не приймає: { $songs } і ще { $count }
transfer-short = { $count ->
    [one] { $service } показує на { $count } трек менше, ніж додала Tafla. Перевірте там плейлист.
    [few] { $service } показує на { $count } треки менше, ніж додала Tafla. Перевірте там плейлист.
    [many] { $service } показує на { $count } треків менше, ніж додала Tafla. Перевірте там плейлист.
   *[other] { $service } показує на { $count } треку менше, ніж додала Tafla. Перевірте там плейлист.
}
transfer-exposed = Tafla не вдалося зробити плейлист приватним. Перевірте в { $service }, хто його бачить.
transfer-open = Відкрити плейлист
