members-title = Uczestnicy
members-empty = Rozpocznij Sesję lub dołącz do niej, aby zobaczyć, kto słucha razem z tobą
members-picked = Ta osoba dodała odtwarzany utwór
members-listens-on = { $name }, słucha w { $service }

participants-title = Uczestnicy
participants-open = Pokaż uczestników
participants-two = { $first } i { $second }
participants-more = { $first }, { $second } i jeszcze { $others }
participants-you = { $name } (Ty)
participants-creator = Twórca
participants-contributor = Współtwórca
participants-viewer = Może słuchać
participants-added = { $count ->
    [0] Brak dodanych utworów
    [one] { $count } utwór
    [few] { $count } utwory
   *[other] { $count } utworów
}
participants-profile = Otwórz profil
participants-incomplete = Może tu brakować osób, które niczego nie dodały.
participants-open-in = Otwórz w { $service }
playlist-invite = Kopiuj zaproszenie
playlist-leave = Opuść playlistę

# login
login-restoring = Sprawdzanie zapisanej sesji…
login-authorizing = Oczekiwanie na autoryzację w przeglądarce…
login-browser-confirmed = Zalogowano. Możesz wrócić do Tafli.
login-signed-in = Zalogowano jako { $name }
login-failed-title = Logowanie nie powiodło się
login-window-title = Zaloguj się do { $provider }
challenge-window-title = Pokaż { $provider }, że nie jesteś robotem
login-problem-region = Spotify nie otworzy sesji z kraju, w którym jesteś. Zaloguj się z kraju macierzystego albo zmień kraj na koncie Spotify.
login-problem-credentials = Zapisana sesja tego serwisu straciła ważność. Zaloguj się ponownie, aby kontynuować.
login-problem-password = Serwer nie przyjął tej nazwy użytkownika i hasła. Sprawdź je i spróbuj ponownie.
login-problem-server = Tafla nie mogła połączyć się z tym serwerem. Sprawdź adres i port oraz to, czy serwer działa, a przy adresie https także, czy jego certyfikat jest zaufany.
login-problem-network = Tafla nie mogła połączyć się z serwisem muzycznym. Sprawdź połączenie internetowe i spróbuj ponownie.
login-problem-blocked = Serwis muzyczny odrzuca połączenia z twojej sieci. Jeśli używasz VPN, wybierz inny serwer albo go wyłącz.
login-problem-cancelled = Logowanie nie zostało zatwierdzone w przeglądarce albo upłynął czas. Zacznij od nowa, aby je dokończyć.
login-problem-refused = Spotify odrzucił logowanie. Odczekaj chwilę i spróbuj ponownie.
login-problem-window = Okno logowania nie mogło się otworzyć. Potrzebuje składnika Microsoft Edge WebView2. Zainstaluj go lub zaktualizuj ze strony Microsoftu albo wybierz ręczne wklejenie plików cookie.
login-problem-premium = Tafla odtwarza muzykę przez Spotify Premium, a to konto go nie ma. Zaloguj się na konto z Premium, aby kontynuować.
login-problem-subscription = Ten Apple ID nie ma aktywnej subskrypcji.
login-subscription-check = Sprawdź Apple Music
login-sign-in = Zaloguj się przez { $provider }
login-connect-cookies = Wklej pliki cookie ręcznie
login-cookie-open = Otwórz { $provider }
login-cookie-submit = Kontynuuj
login-cookie-hint = Wklej tutaj nagłówek żądania Cookie
login-cookie-step-1 = Otwórz music.youtube.com i zaloguj się, jeśli trzeba. Najlepiej działa okno incognito.
login-cookie-step-2 = Naciśnij F12, otwórz kartę Sieć i odśwież stronę.
login-cookie-step-3 = Wybierz dowolne żądanie o nazwie „browse” lub „next”.
login-cookie-step-4 = Na karcie Nagłówki znajdź Cookie wśród nagłówków żądania, kliknij prawym przyciskiem i skopiuj wartość.
login-cookie-step-note = Wklej całą wartość: panel Ciasteczka nie wystarczy, bo wartość musi zawierać SAPISID i __Secure-3PAPISID.
login-cookie-header-title = Wklej pliki cookie { $provider }, aby dokończyć logowanie
login-cookie-apple-step-3 = Wybierz dowolne żądanie do { $site }.
login-cookie-apple-note = Wklej całą wartość: musi zawierać { $cookie }.
login-cookie-named-title = Wklej plik cookie { $provider }, aby dokończyć logowanie
login-cookie-named-hint = Wklej tutaj wartość pliku cookie
login-cookie-named-step-1 = Otwórz { $site } i zaloguj się, jeśli trzeba.
login-cookie-named-step-2 = Naciśnij F12 i otwórz kartę Dane w Firefoksie lub Application w Chrome.
login-cookie-named-step-3 = Rozwiń Cookies, wybierz { $site } i znajdź plik cookie o nazwie { $cookie }.
login-cookie-named-step-4 = Kliknij dwukrotnie jego wartość i skopiuj ją.
login-cookie-named-note = Sama wartość { $cookie } wystarczy. Cały nagłówek Cookie skopiowany z karty Sieć też zadziała.
login-guest-title = Tryb gościa
login-guest-use = Otwórz tryb gościa
login-device-code = Wpisz ten kod na stronie { $url }
login-server-title = Połącz się ze swoim serwerem Subsonic
login-server-detail = Navidrome, Gonic lub dowolny serwer OpenSubsonic.
login-subsonic-hint = Dla serwerów Navidrome, Gonic i każdego innego zgodnego z OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Połącz się z Jellyfin
login-jellyfin-detail = Zaloguj się na swoje konto Jellyfin.
login-quick-connect = Zaloguj się przez Quick Connect
login-username-hint = Nazwa użytkownika
login-password-hint = Hasło
login-server-submit = Zaloguj się
login-server-edit-title = Edytuj serwer
login-password-keep = Zostaw puste, aby zachować obecne hasło.
login-connection-name = Nazwa
login-connection-name-hint = Serwer domowy
login-account-title = Wybierz konto
login-account-detail = W tej sesji zalogowano więcej niż jedno konto Google. Wybierz to, którego ma używać Tafla.
login-profile-title = Wybierz profil
login-profile-detail = To konto ma więcej niż jeden profil. Wybierz ten, którego ma używać Tafla.
login-server-pick-title = Wybierz serwer
login-server-pick-detail = To konto Plex ma dostęp do więcej niż jednego serwera. Wybierz ten, z którego Tafla ma odtwarzać.
login-library-title = Wybierz bibliotekę muzyczną
login-library-detail = Ten serwer ma więcej niż jedną bibliotekę muzyczną. Wybierz tę, którą Tafla ma pokazywać.
login-choose-title = Zaloguj się do { $provider }
login-choose-detail = Wybierz sposób logowania do { $provider }.
login-providers = Serwisy muzyczne
login-welcome-title = Witaj w Tafli
login-welcome-detail = Więcej serwisów możesz dodać później w Ustawieniach.
login-headline = Cała twoja muzyka
login-spotify-detail = Połącz konto Spotify Premium. Zalogujesz się w przeglądarce, na stronie Spotify.
login-connect-spotify = Połącz ze Spotify
login-other-services = Inne serwisy
login-or = lub
login-offline-title = Offline
login-offline-use = Kontynuuj offline

folder-empty = Ten folder jest pusty
folder-missing = Tego folderu nie ma już w bibliotece

# album and playlist pages

# artist page
artist-eyebrow = Wykonawca
artist-monthly-listeners = { $count ->
    [one] { $value } słuchacz miesięcznie
    [few] { $value } słuchaczy miesięcznie
    [many] { $value } słuchaczy miesięcznie
   *[other] { $value } słuchaczy miesięcznie
}
artist-followers = { $count ->
    [one] { $value } obserwujący
    [few] { $value } obserwujących
    [many] { $value } obserwujących
   *[other] { $value } obserwujących
}
artist-popular = Popularne
artist-popular-empty = Nie ma jeszcze czego odtworzyć u tego wykonawcy
artist-favorite-songs = Twoje polubione utwory
artist-favorite-songs-count = { $count ->
    [one] { $count } utwór w Polubionych
    [few] { $count } utwory w Polubionych
    [many] { $count } utworów w Polubionych
   *[other] { $count } utworów w Polubionych
}
artist-releases = Wydawnictwa
release-countdown-heading = Odliczanie do premiery
release-countdown-left = Premiera za { $days ->
        [one] { $days } dzień
        [few] { $days } dni
        [many] { $days } dni
       *[other] { $days } dni
    }, { $hours ->
        [one] { $hours } godzinę
        [few] { $hours } godziny
        [many] { $hours } godzin
       *[other] { $hours } godzin
    }, { $minutes ->
        [one] { $minutes } minutę
        [few] { $minutes } minuty
        [many] { $minutes } minut
       *[other] { $minutes } minut
    } i { $seconds ->
        [one] { $seconds } sekundę
        [few] { $seconds } sekundy
        [many] { $seconds } sekund
       *[other] { $seconds } sekund
    }
release-countdown-days = { $count ->
        [one] Dzień
        [few] Dni
        [many] Dni
       *[other] Dni
    }
release-countdown-hours = { $count ->
        [one] Godzina
        [few] Godziny
        [many] Godzin
       *[other] Godzin
    }
release-countdown-minutes = { $count ->
        [one] Minuta
        [few] Minuty
        [many] Minut
       *[other] Minut
    }
release-countdown-seconds = { $count ->
        [one] Sekunda
        [few] Sekundy
        [many] Sekund
       *[other] Sekund
    }
artist-filter-all = Wszystkie
artist-filter-singles = Single
artist-filter-eps = EP
artist-playlists = Playlisty
artist-appears-on = Występuje w
album-also-like = Może ci się spodobać
album-more-by = Więcej od: { $artist }
album-similar-artists = Podobni wykonawcy
album-label = ℗ { $label }
album-disc = Płyta { $number }
album-disc-work = Płyta { $number } · { $work }
album-other-tracks = Pozostałe utwory

# user profile page
user-eyebrow = Profil
user-followers = { $count ->
    [one] { $value } obserwujący
    [few] { $value } obserwujących
    [many] { $value } obserwujących
   *[other] { $value } obserwujących
}
user-following = { $count ->
    [one] { $value } obserwowany
    [few] { $value } obserwowanych
    [many] { $value } obserwowanych
   *[other] { $value } obserwowanych
}
user-follow = Obserwuj
user-followed = Obserwujesz
user-unfollow = Przestań obserwować
user-playlists = Publiczne playlisty
user-playlists-empty = Brak publicznych playlist

# home page
home-greeting-morning = Dzień dobry
home-greeting-afternoon = Dzień dobry
home-greeting-evening = Dobry wieczór
home-quick-picks = Szybki wybór
home-quick-picks-empty = Polub kilka utworów, a pojawią się tutaj
home-recently-added = Ostatnio dodane
home-newest-releases = Najnowsze wydania
home-recently-played = Ostatnio słuchane
home-suggested = Dobrane dla ciebie
home-most-played = Najczęściej odtwarzane
home-favorite-albums = Polubione albumy
home-artists = Wykonawcy
home-collection-albums = Albumy z twojej kolekcji

# powerbar (quick search)
powerbar-title = Szybkie wyszukiwanie
powerbar-open = Otwórz
powerbar-queue = Dodaj do kolejki
powerbar-song = Przejdź do utworu
powerbar-mine = W twojej bibliotece
powerbar-others = W serwisie { $name }

# search page
search-placeholder = Czego chcesz posłuchać?
search-browse = Przeglądaj
search-submit = Szukaj
search-open-link = Otwórz link w Tafli
search-recent = Ostatnie wyszukiwania
search-forget = Usuń z historii
genre-empty = Nie ma tu jeszcze nic
genre-featured = Wyróżnione
search-best-match = Najlepszy wynik
search-no-matches = Brak wyników
search-results = Wyniki
search-artists = Wykonawcy
search-albums-playlists = Albumy i playlisty
search-songs-stations = Utwory i stacje radiowe
search-services = Serwisy w tych wynikach
search-also-on = Jest też w: { $name }
search-plays-from = Zagra { $name ->
    [Spotify] ze Spotify
    [SoundCloud] z SoundClouda
   *[other] z { $name }
}
search-services-all = Wszystkie
search-service-count = { $name } · { $count }
search-service-asking = Trwa wyszukiwanie w { $name ->
    [SoundCloud] SoundCloudzie
   *[other] { $name }
}…
search-service-waiting = Trwa wyszukiwanie…
search-service-found = { $name }: { $count ->
    [0] brak wyników
    [one] { $count } wynik
    [few] { $count } wyniki
    [many] { $count } wyników
   *[other] { $count } wyniku
}
search-service-lost = Nie można teraz połączyć się z { $name ->
    [SoundCloud] SoundCloudem
   *[other] { $name }
}. Kliknij, aby spróbować ponownie
search-service-checked = { $name } chce sprawdzić, czy jesteś człowiekiem. Kliknij, aby przejść weryfikację
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } utwór w bibliotece
        [few] { $count } utwory w bibliotece
        [many] { $count } utworów w bibliotece
       *[other] { $count } utworów w bibliotece
    }

# song page
song-eyebrow = Utwór
song-view-album = Zobacz album
song-on-album = Na albumie { $album }
song-similar = Coś podobnego
song-waveform = Przebieg fali
song-yours = U ciebie
song-yours-plays = { $count ->
    [one] Odtworzono raz
    [few] Odtworzono { $count } razy
    [many] Odtworzono { $count } razy
   *[other] Odtworzono { $count } razy
}
song-yours-liked = Polubiono { $date }
song-yours-playlists = { $count ->
    [one] W twojej playliście
    [few] W twoich playlistach
    [many] W twoich playlistach
   *[other] W twoich playlistach
}
song-show-in-folder = Pokaż w folderze
song-album-artist = Wykonawca albumu
song-streams-count = { $count ->
    [one] { $shown } odtworzenie
    [few] Odtworzenia: { $shown }
    [many] Odtworzenia: { $shown }
   *[other] Odtworzenia: { $shown }
}
song-description = Opis
song-position = Pozycja
song-label = Wytwórnia
song-credits = Twórcy
song-performed-by = Wykonanie
song-credits-performance = Wykonawcy
song-credits-writing = Muzyka i tekst
song-credits-production = Produkcja i realizacja
song-credits-sources = Źródła
song-role-main-artist = Główny wykonawca
song-role-featured-artist = Gościnnie
song-role-performer = Wykonawca
song-role-remixer = Autor remiksu
song-role-actor = Aktor
song-role-conductor = Dyrygent
song-role-orchestra = Orkiestra
song-role-composer = Kompozytor
song-role-lyricist = Autor tekstu
song-role-writer = Autor
song-role-arranger = Aranżer
song-role-producer = Producent
song-role-co-producer = Współproducent
song-role-mixing-engineer = Realizator miksu
song-role-mastering-engineer = Realizator masteringu
song-role-recording-engineer = Realizator nagrania
song-role-engineer = Realizator dźwięku
song-role-publisher = Wydawca
song-role-assistant-engineer = Asystent realizatora
song-role-executive-producer = Producent wykonawczy
song-role-vocalist = Wokal
song-role-background-vocalist = Chórki
song-role-programmer = Programowanie
song-role-soloist = Solista
song-role-choir = Chór
song-role-chorus-master = Kierownik chóru
song-role-concertmaster = Koncertmistrz
song-tempo = Tempo
song-language = Język
song-explicit = Wulgaryzmy
song-local = Plik lokalny
artist-about = O wykonawcy
artist-about-fallback = Poznaj popularne utwory i wydawnictwa tego wykonawcy.
artist-about-open = Przejdź do wykonawcy
song-copyright = © { $notice }
track-row-name = { $title }, wykonawca: { $artists }

# tags
tags-edit-title = Edycja tagów
tags-sheet-song = Utwór
tags-sheet-album = Album
tags-sheet-details = Szczegóły
tags-title = Tytuł
tags-artist = Wykonawca
tags-artists = Wykonawcy
tags-add-artist = Dodaj wykonawcę
tags-remove-artist = Usuń tego wykonawcę
tags-track = Numer utworu
tags-track-total = Utworów w wydaniu
tags-disc = Numer płyty
tags-disc-total = Płyt w wydaniu
tags-album = Album
tags-album-artist = Wykonawca albumu
tags-album-artists = Wykonawcy albumu
tags-year = Rok
tags-genre = Gatunek
tags-composer = Kompozytor
tags-publisher = Wydawca
tags-isrc = ISRC
tags-comment = Komentarz
tags-keep-dates = Zachowaj datę pliku

releases-eyebrow = Od obserwowanych wykonawców
releases-checking = Sprawdzanie wykonawców: { $done } z { $total }
releases-filters = Typy wydawnictw
releases-filter-albums = Albumy
releases-filter-singles = Single i EP
releases-filter-compilations = Kompilacje
releases-filter-appears-on = Występy gościnne
releases-empty = Obserwowani wykonawcy nie wydali nic w tym okresie.
releases-no-artists = Obserwuj wykonawców, aby widzieć tu ich nowe wydania.
releases-filtered = Brak wydawnictw tego typu.
releases-not-loaded = Nie udało się wczytać nowych wydań.
releases-load-more = Wczytaj więcej
releases-this-week = W tym tygodniu
releases-last-week = W zeszłym tygodniu
releases-month = { $month ->
    [1] Styczeń
    [2] Luty
    [3] Marzec
    [4] Kwiecień
    [5] Maj
    [6] Czerwiec
    [7] Lipiec
    [8] Sierpień
    [9] Wrzesień
    [10] Październik
    [11] Listopad
   *[12] Grudzień
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Ten serwis nie obsługuje jeszcze nowych wydań.
releases-guest = Nowe wydania są niedostępne w trybie gościa. Bez zalogowanego konta Tafla nie wie, których wykonawców obserwujesz.
releases-offline = Połącz się z internetem, aby dokończyć wczytywanie nowych wydań.
releases-incomplete = Nie udało się wczytać wydawnictw części wykonawców.

statistics-title = Twoje statystyki
statistics-periods = Okres
statistics-period-week = Tydzień
statistics-period-month = Miesiąc
statistics-period-year = Rok
statistics-period-all = Od początku
statistics-listened-week = Czas słuchania w tym tygodniu
statistics-listened-month = Czas słuchania w tym miesiącu
statistics-listened-year = Czas słuchania w tym roku
statistics-listened-all = Czas słuchania od początku
statistics-hours = { $hours } godz. { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = O { $time } więcej niż o tej porze { $period ->
    [week] w zeszłym tygodniu
    [month] w zeszłym miesiącu
   *[year] w zeszłym roku
}
statistics-less = O { $time } mniej niż o tej porze { $period ->
    [week] w zeszłym tygodniu
    [month] w zeszłym miesiącu
   *[year] w zeszłym roku
}
statistics-same = Tyle samo co o tej porze { $period ->
    [week] w zeszłym tygodniu
    [month] w zeszłym miesiącu
   *[year] w zeszłym roku
}
statistics-plays = { $count ->
    [one] odtworzenie
    [few] odtworzenia
    [many] odtworzeń
   *[other] odtworzenia
}
statistics-songs = { $count ->
    [one] różny utwór
    [few] różne utwory
    [many] różnych utworów
   *[other] różnych utworów
}
statistics-peak = Wtedy słuchasz najwięcej
statistics-chart-days = Czas słuchania dzień po dniu
statistics-chart-months = Czas słuchania miesiąc po miesiącu
statistics-chart-hours = Czas słuchania według godziny
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Najczęściej słuchani wykonawcy
statistics-top-songs = Najczęściej słuchane utwory
statistics-top-albums = Najczęściej słuchane albumy
statistics-empty = Jeszcze za mało, żeby coś policzyć
statistics-empty-detail = Posłuchaj kilku utworów, a pojawią się tu twoi ulubieni wykonawcy, utwory i albumy.
statistics-not-loaded = Nie udało się wczytać statystyk.
statistics-note = Liczy się to, czego słuchasz w aplikacji Tafla, a na innych urządzeniach tylko wtedy, gdy jest ona otwarta.
statistics-note-since = { statistics-note } Dane od { $date }.
statistics-estimated = Czas słuchania do { $date } oszacowano na podstawie historii odtwarzania.
statistics-earlier = Wcześniej
statistics-later = Później
statistics-listened = Czas słuchania
statistics-listened-range = Czas słuchania: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = O { $time } więcej niż { $period ->
    [week] tydzień
    [month] miesiąc
   *[year] rok
} wcześniej
statistics-less-before = O { $time } mniej niż { $period ->
    [week] tydzień
    [month] miesiąc
   *[year] rok
} wcześniej
statistics-same-before = Tyle samo co { $period ->
    [week] tydzień
    [month] miesiąc
   *[year] rok
} wcześniej
statistics-share = { $percent }% { $period ->
    [week] całego tygodnia
    [month] całego miesiąca
    [year] całego roku
   *[all] całego słuchania
}
statistics-back = Wróć do całego okresu
statistics-back-hours = Wróć do wszystkich godzin
statistics-day-ahead = Ten dzień dopiero przed tobą
statistics-month-ahead = Ten miesiąc dopiero przed tobą
statistics-quiet = Cisza jak makiem zasiał
statistics-quiet-day = Tego dnia nic nie grało.
statistics-quiet-then = Wtedy nic nie grało.
statistics-quiet-hour = O tej godzinie nic nie grało.
statistics-quiet-yet = Na razie nic nie grało. Włącz coś, a pojawi się tutaj.
statistics-open-history = Otwiera historię odtwarzania
statistics-show-songs = Pokazuje cały ranking utworów
statistics-open-day = Pokazuje ten dzień
statistics-order = Kolejność
statistics-order-plays = Odtworzenia
statistics-order-time = Czas
statistics-long-artists = Najdłużej słuchani wykonawcy
statistics-long-songs = Najdłużej słuchane utwory
statistics-long-albums = Najdłużej słuchane albumy
statistics-show-all = Pokaż wszystko ({ $count })
statistics-play-top = Odtwórz top { $count }
statistics-save = Zapisz jako playlistę
statistics-days = { $count ->
    [one] { $count } dzień
    [few] { $count } dni
    [many] { $count } dni
   *[other] { $count } dnia
}
statistics-streak = z muzyką z rzędu, a rekord to { $longest }
statistics-streak-record = z muzyką z rzędu, to twój rekord!
statistics-streak-longest = z rzędu to twoja najdłuższa seria z muzyką
statistics-busiest = Wtedy grało najwięcej: { $time }
statistics-newcomers = { $count ->
    [one] wykonawca usłyszany po raz pierwszy
    [few] wykonawcy usłyszani po raz pierwszy
    [many] wykonawców usłyszanych po raz pierwszy
   *[other] wykonawcy usłyszanego po raz pierwszy
}
song-fans = Fani
song-fans-boards = Ranking fanów
song-fans-top = Najwięcej
song-fans-first = Pierwsi
song-fans-top-caption = Słuchali najwięcej
song-fans-first-caption = Słuchali najwięcej { $days ->
    [one] pierwszego dnia
    [few] w pierwszych { $days } dniach
    [many] w pierwszych { $days } dniach
   *[other] w pierwszych { $days } dniach
}
song-fan-plays = { $count ->
    [one] { $shown } odtworzenie
    [few] Odtworzenia: { $shown }
    [many] Odtworzenia: { $shown }
   *[other] Odtworzenia: { $shown }
}
