# queue panel
queue-title = Kolejka
queue-history = Historia
queue-now-playing = Teraz odtwarzane
playing-open-lyrics = Otwórz tekst
lyrics-centre = Tekst na środku
lyrics-centre-leave = Wróć do okładki
friends-title = Aktywność znajomych
friends-now = Teraz
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Ty, { $name }: { $title }, { $artists }
friends-you = Ty
friends-loading = Sprawdzamy, czego słuchają znajomi…
friends-empty = Żaden znajomy nie jest teraz aktywny
friends-empty-detail = Osoby, które obserwujesz, pojawią się tutaj, gdy udostępnią to, czego słuchają.
friends-failed = Nie udało się wczytać aktywności znajomych
friends-failed-detail = Twój serwis muzyczny udostępnia ją nieoficjalnie, więc może nie zawsze działać.
queue-from = Źródło
queue-from-radio = Radio { $name }
queue-next-in-queue = Następne w kolejce
queue-up-next = Następne
queue-reset = Resetuj
queue-clear = Wyczyść
queue-save = Zapisz jako playlistę
player-add-to-playlist = Dodaj do playlisty
queue-added-by = Dodane przez { $name }
queue-empty = Twoja kolejka jest pusta
queue-similar = Podobne utwory
queue-radio = Automatycznie odtwarzaj podobne utwory
queue-recommended = Polecane przez inteligentne losowanie
queue-return-playing = Do bieżącego utworu
queue-peek-next = Następny
queue-peek-open = Otwórz kolejkę

# player bar
player-nothing-playing = Nic nie jest odtwarzane
player-shuffle = Losowo
player-shuffle-on = Losowanie włączone
player-shuffle-smart = Inteligentne losowanie
player-repeat = Powtarzaj
player-repeat-all = Powtarzaj wszystko
player-repeat-one = Powtarzaj utwór
player-mute = Wycisz
player-unmute = Wyłącz wyciszenie
player-previous = Poprzedni utwór
player-next = Następny utwór
player-previous-station = Poprzednia stacja
player-next-station = Następna stacja
player-fullscreen = Teraz odtwarzane
player-fullscreen-leave = Zamknij Teraz odtwarzane
player-time-left = -{ $time }
player-time-left-spoken = Pozostało { $time }
devices-this-computer = Ten komputer
devices-connecting = Łączenie…
player-away = Odtwarzanie na: { $device }
player-away-connecting = Łączenie z: { $device }
player-away-here = Graj tutaj
devices-jam-join = Dołącz do Jamu…
devices-jam-join-title = Dołącz do Jamu
devices-jam-join-detail = Wklej link udostępniony przez znajomego
devices-jam-link-hint = Link do Jamu
devices-jam-start = Rozpocznij Jam
devices-jam-copy = Kopiuj link do Jamu
devices-jam-code-menu = Pokaż kod QR
devices-jam-code-title = Zeskanuj, aby dołączyć do Jamu, który prowadzi { $host }
devices-jam-code-title-anonymous = Zeskanuj, aby dołączyć do Jamu
devices-jam-code-close = Zamknij
devices-jam-leave = Opuść Jam
devices-jam-end = Zakończ Jam
devices-jam-host = Gospodarz
devices-jam-you = Ty
devices-jam-remove = Usuń
devices-jam-people = { $count ->
    [one] { $count } osoba w tym Jamie
    [few] { $count } osoby w tym Jamie
    [many] { $count } osób w tym Jamie
   *[other] { $count } osób w tym Jamie
    }
devices-jam-remove-member = Usuń { $name }
devices-jam-invite-title = Dołączyć do Jamu, który prowadzi { $host }?
devices-jam-invite-title-anonymous = Dołączyć do tego Jamu?
devices-jam-invite-detail = { $count ->
    [one] { $count } osoba jest już w tym Jamie.
    [few] { $count } osoby są już w tym Jamie.
    [many] { $count } osób jest już w tym Jamie.
   *[other] { $count } osób jest już w tym Jamie.
}
devices-jam-invite-join = Dołącz
player-sessions = Sesje
player-session-looking = Szukamy { $name } w twoim serwisie
player-session-held = Czekamy, aż w Sesji skończy się { $name }
devices-spotify-jams = Jamy Spotify
devices-session-start = Rozpocznij Sesję
devices-session-join = Dołącz do Sesji…
devices-session-join-title = Dołącz do Sesji
devices-session-join-detail = Wpisz kod udostępniony przez znajomego
devices-session-join-confirm = Dołącz
devices-session-code = Kod Sesji
devices-session-code-menu = Pokaż kod Sesji
devices-session-code-title = Twój kod Sesji
devices-session-code-detail = Z tym kodem może dołączyć każdy, kto ma konto w { $provider }
devices-session-code-detail-any = Każdy może dołączyć za pomocą tego kodu, w dowolnym serwisie
devices-session-code-close = Gotowe
devices-session-copy = Kopiuj kod
devices-session-leave = Opuść Sesję
devices-session-end = Zakończ Sesję
devices-session-reconnecting = Ponowne łączenie…
devices-session-people = { $count ->
    [one] { $count } osoba w tej Sesji
    [few] { $count } osoby w tej Sesji
    [many] { $count } osób w tej Sesji
   *[other] { $count } osób w tej Sesji
    }
fullscreen-artwork = Okładka
fullscreen-lyrics-beside = Okładka i tekst
fullscreen-panels = Widoki Teraz odtwarzane

# play button
play-pause = Wstrzymaj
play-stop = Zatrzymaj
play-resume = Wznów
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Inny kodek

comments-title = Komentarze
comments-nothing = Włącz coś, aby przeczytać, co piszą słuchacze
comments-unsupported = Serwis tego utworu nie ma komentarzy
comments-failed = Nie udało się wczytać komentarzy
comments-empty = Nikt jeszcze nie skomentował tego utworu
comments-closed = Komentarze pod tym utworem są wyłączone
comments-loading = Wczytywanie kolejnych komentarzy…
comments-row = { $name }: { $text }
comments-row-at = { $name }, { $time }: { $text }
comments-play-from = Odtwórz od { $time }
comments-reply = Odpowiedz
comments-delete = Usuń
comments-artist = Wykonawca
comments-liked-by = Lubi to { $name }
comments-replies = { $count ->
    [one] { $count } odpowiedź
    [few] { $count } odpowiedzi
    [many] { $count } odpowiedzi
   *[other] { $count } odpowiedzi
}
comments-replies-hide = Ukryj odpowiedzi
comments-replies-more = Więcej odpowiedzi
comments-read-more = Czytaj więcej
comments-loading-replies = Wczytywanie odpowiedzi…
comments-like = Polub
comments-unlike = Cofnij polubienie
comments-likes = { $count ->
    [one] { $count } polubienie
    [few] { $count } polubienia
    [many] { $count } polubień
   *[other] { $count } polubień
}
comments-count = { $count ->
    [one] { $count } komentarz
    [few] { $count } komentarze
    [many] { $count } komentarzy
   *[other] { $count } komentarzy
}
comments-reposts = { $count ->
    [one] { $count } udostępnienie
    [few] { $count } udostępnienia
    [many] { $count } udostępnień
   *[other] { $count } udostępnień
}
comments-repost = Udostępnij obserwującym
comments-unrepost = Cofnij udostępnienie
comments-count-thousands = { $value } tys.
comments-count-millions = { $value } mln
comments-write-hint = Napisz komentarz
comments-reply-hint = Napisz odpowiedź
comments-replying = Odpowiadasz: { $name }
comments-reply-cancel = Anuluj odpowiedź
comments-send = Wyślij
comments-post-failed = Nie udało się dodać komentarza
comments-age-minutes = { $count ->
    [one] Minutę temu
    [few] { $count } minuty temu
    [many] { $count } minut temu
   *[other] { $count } minut temu
}
comments-age-hours = { $count ->
    [one] Godzinę temu
    [few] { $count } godziny temu
    [many] { $count } godzin temu
   *[other] { $count } godzin temu
}
comments-age-days = { $count ->
    [one] Dzień temu
    [few] { $count } dni temu
    [many] { $count } dni temu
   *[other] { $count } dni temu
}
comments-age-weeks = { $count ->
    [one] Tydzień temu
    [few] { $count } tygodnie temu
    [many] { $count } tygodni temu
   *[other] { $count } tygodni temu
}
comments-age-months = { $count ->
    [one] Miesiąc temu
    [few] { $count } miesiące temu
    [many] { $count } miesięcy temu
   *[other] { $count } miesięcy temu
}
comments-age-years = { $count ->
    [one] Rok temu
    [few] { $count } lata temu
    [many] { $count } lat temu
   *[other] { $count } lat temu
}

# lyrics
lyrics-title = Tekst
lyrics-idle = Włącz utwór, aby zobaczyć tekst
lyrics-loading = Szukamy tekstu…
lyrics-missing = Nie znaleziono tekstu, przepraszamy!
lyrics-instrumental = Ten utwór jest instrumentalny
lyrics-failed = Nie udało się połączyć z serwisem tekstów
lyrics-follow = Znów podążaj za utworem
lyrics-copy = Kopiuj tekst
lyrics-source = Tekst z { $source }
lyrics-source-local = Tekst z lokalnego pliku
lyrics-writers = Autorzy: { $writers }
lyrics-submitter = Przesłane przez: { $name }
lyrics-instrumental-break = Przerwa instrumentalna
lyrics-translate = Tłumaczenie tekstu
lyrics-pack-fetching = Pobieram { $language }…
lyrics-pack-fetching-size = Pobieram { $language }, { $size } MB…
lyrics-pack-failed = Nie udało się pobrać: { $language }
lyrics-pack-no-room = Za mało miejsca na dysku na { $language }
lyrics-pack-stop = Przerwij pobieranie
lyrics-translating = Tłumaczę…
lyrics-translating-stop = Przerwij i tłumacz na tym komputerze
lyrics-translate-again = Przetłumacz jeszcze raz
lyrics-large-wrong-key = OpenRouter nie przyjmuje klucza, więc tłumaczy ten komputer
lyrics-large-no-credits = Skończyły się środki w OpenRouter, więc tłumaczy ten komputer
lyrics-large-limit = Limit w OpenRouter jest wyczerpany, więc na razie tłumaczy ten komputer
lyrics-large-busy = Model jest zajęty, więc tłumaczy ten komputer
lyrics-large-slow = Model nie odpowiedział na czas, więc tłumaczy ten komputer
lyrics-large-offline = Nie ma połączenia z OpenRouter, więc tłumaczy ten komputer
lyrics-large-refused = Model nie przyjął tego tekstu, więc tłumaczy ten komputer
lyrics-large-privacy = Ustawienia prywatności w OpenRouter wykluczają ten model, więc tłumaczy ten komputer
lyrics-large-muddled = Odpowiedź modelu nie miała sensu, więc tłumaczy ten komputer
lyrics-large-gone = Wybranego modelu już nie ma, więc tłumaczy ten komputer. Wybierz inny w ustawieniach.
likers-one = Lubi to { $first }
likers-two = Lubią to { $first } i { $second }
likers-more = Lubią to { $first }, { $second } i { $others ->
    [one] jeszcze jedna obserwowana osoba
    [few] jeszcze { $others } obserwowane osoby
    [many] jeszcze { $others } obserwowanych osób
   *[other] jeszcze { $others } obserwowanych osób
}
mini-player-title = Miniodtwarzacz Tafli
mini-player-new = Otwórz miniodtwarzacz
mini-player-main = Pokaż główne okno

output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Sterowanie Apple Music
player-apple-waiting = Czekam na odtwarzanie. Włącz utwór w Apple Music.
player-apple-connected = Połączono
player-apple-unavailable = Windows nie odpowiada. Próbuję ponownie…
player-apple-disconnect = Ukryj sterowanie Apple Music

phone-connected = Połączono
phone-connecting = Łączenie…
phone-lost = Utracono połączenie
phone-retry = Spróbuj ponownie
phone-unpaired = Ten telefon nie jest sparowany
phone-unpaired-detail = Zeskanuj kod w ustawieniach Tafli na komputerze.
phone-nothing = Nic teraz nie gra
phone-play = Odtwórz
phone-pause = Wstrzymaj
phone-next = Następny utwór
phone-previous = Poprzedni utwór
phone-volume = Głośność
phone-position = Pozycja
phone-queue = Kolejka
phone-queue-empty = Kolejka jest pusta
phone-queue-more = i jeszcze { $count }
phone-busy = Połączono zbyt wiele telefonów
phone-outdated = Odśwież tę stronę
phone-live = Na żywo
phone-now-playing = Teraz gra
phone-library = Biblioteka
phone-back = Wstecz
phone-play-all = Odtwórz
phone-shuffle = Losowo
phone-loading = Wczytywanie…
phone-failed = Nie udało się tego wczytać
phone-library-empty = Nie ma jeszcze playlist
phone-list-empty = Nie ma tu utworów
phone-remote-title = Steruj z telefonu
phone-remote-about = Otwiera w przeglądarce telefonu stronę, na której widzisz, co gra, i wybierasz utwory, przez twoją własną sieć. W publicznych sieciach Wi-Fi lepiej tego nie włączaj, bo połączenie nie jest szyfrowane.
phone-remote-turn-on = Włącz
phone-remote-settings = Ustawienia pilota
