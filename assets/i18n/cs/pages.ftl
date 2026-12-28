members-title = Účastníci
members-empty = Spusť Relaci nebo se k nějaké připoj a uvidíš, kdo poslouchá s tebou
members-picked = Tato osoba zařadila skladbu, která teď hraje
members-listens-on = { $name }, poslouchá na { $service }

participants-title = Účastníci
participants-open = Zobrazit účastníky
participants-two = { $first } a { $second }
participants-more = { $first }, { $second } a ještě { $others }
participants-you = { $name } (ty)
participants-creator = Autor
participants-contributor = Spoluautor
participants-viewer = Může poslouchat
participants-added = { $count ->
    [0] Žádné přidané skladby
    [one] { $count } skladba
    [few] { $count } skladby
   *[other] { $count } skladeb
}
participants-profile = Otevřít profil
participants-incomplete = Může tu chybět někdo, kdo nic nepřidal.
participants-open-in = Otevřít ve službě { $service }
playlist-invite = Kopírovat odkaz s pozvánkou
playlist-leave = Opustit playlist

# login
login-restoring = Kontroluji uloženou relaci…
login-authorizing = Čekám na autorizaci v prohlížeči…
login-browser-confirmed = Přihlášení je dokončeno. Můžeš se vrátit do Tafly.
login-signed-in = Přihlášeno jako { $name }
login-failed-title = Přihlášení se nezdařilo
login-window-title = Přihlásit se k { $provider }
challenge-window-title = Potvrď službě { $provider }, že nejsi robot
login-problem-region = Spotify neotevře relaci ze země, ve které právě jsi. Přihlas se ze své domovské země, nebo změň zemi na svém účtu Spotify.
login-problem-credentials = Tvoje uložená relace pro tuto službu už není platná. Pro pokračování se přihlas znovu.
login-problem-password = Server nepřijal toto uživatelské jméno a heslo. Zkontroluj je a zkus to znovu.
login-problem-server = Tafla se k tomuto serveru nepřipojila. Zkontroluj adresu a port, jestli server běží, a u adresy https také, jestli je jeho certifikát důvěryhodný.
login-problem-network = Tafla se nedostala k hudební službě. Zkontroluj připojení k internetu a zkus to znovu.
login-problem-blocked = Hudební služba odmítá připojení z tvé sítě. Pokud používáš VPN, zkus jiný server nebo ji vypni.
login-problem-cancelled = Přihlášení nebylo v prohlížeči schváleno, nebo vypršel čas. Začni znovu, aby se přihlášení dokončilo.
login-problem-refused = Spotify přihlášení odmítlo. Počkej chvíli a zkus to znovu.
login-problem-window = Přihlašovací okno se nepodařilo otevřít. Potřebuje Microsoft Edge WebView2. Nainstaluj nebo aktualizuj WebView2 z webu Microsoftu, nebo zvol ruční vložení cookies.
login-problem-premium = Tafla streamuje přes Spotify Premium a tento účet ho nemá. Pro pokračování se přihlas účtem s Premium.
login-problem-subscription = Toto Apple ID nemá aktivní předplatné.
login-subscription-check = Zkontrolovat Apple Music
login-sign-in = Přihlásit se přes { $provider }
login-connect-cookies = Vložit cookies ručně
login-cookie-open = Otevřít { $provider }
login-cookie-submit = Pokračovat
login-cookie-hint = Sem vlož hlavičku Cookie z požadavku
login-cookie-step-1 = Otevři music.youtube.com a zkontroluj, že je tvůj účet přihlášený. Nejlépe funguje anonymní okno.
login-cookie-step-2 = Stiskni F12, otevři kartu Network a obnov stránku.
login-cookie-step-3 = Vyber jakýkoli požadavek s názvem „browse“ nebo „next“.
login-cookie-step-4 = V kartě Headers najdi Cookie v části Request Headers, klikni na něj pravým tlačítkem a zkopíruj jeho hodnotu.
login-cookie-step-note = Vlož celou hodnotu včetně SAPISID a __Secure-3PAPISID.
login-cookie-header-title = Vlož své cookies { $provider } a dokonči přihlášení
login-cookie-apple-step-3 = Vyber jakýkoli požadavek na { $site }.
login-cookie-apple-note = Vlož celou hodnotu včetně { $cookie }.
login-cookie-named-title = Vlož cookie { $provider } a dokonči přihlášení
login-cookie-named-hint = Sem vlož hodnotu cookie
login-cookie-named-step-1 = Otevři { $site } a zkontroluj, že je tvůj účet přihlášený.
login-cookie-named-step-2 = Stiskni F12 a ve Firefoxu otevři kartu Storage, v Chromu kartu Application.
login-cookie-named-step-3 = Rozbal Cookies, vyber { $site } a najdi cookie s názvem { $cookie }.
login-cookie-named-step-4 = Dvojklikni na jeho hodnotu a zkopíruj ji.
login-cookie-named-note = Stačí samotná hodnota { $cookie }. Funguje i celá hlavička Cookie zkopírovaná z karty Network.
login-guest-title = Režim hosta
login-guest-use = Použít režim hosta
login-device-code = Zadej tento kód na { $url }
login-server-title = Připojit se ke svému serveru Subsonic
login-server-detail = Navidrome, Gonic nebo jakýkoli server OpenSubsonic.
login-subsonic-hint = Pro Navidrome, Gonic a jakýkoli jiný server OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Připojit se k Jellyfin
login-jellyfin-detail = Přihlas se svým účtem Jellyfin.
login-quick-connect = Přihlásit se přes Quick Connect
login-username-hint = Uživatelské jméno
login-password-hint = Heslo
login-server-submit = Přihlásit se
login-server-edit-title = Upravit server
login-password-keep = Nech prázdné, pokud se má zachovat současné heslo.
login-connection-name = Název
login-connection-name-hint = Domácí server
login-account-title = Vyber účet
login-account-detail = Tato relace je přihlášena k více účtům Google. Vyber ten, který má Tafla používat.
login-profile-title = Vyber profil
login-profile-detail = Tento účet má víc než jeden profil. Vyber ten, který má Tafla používat.
login-server-pick-title = Vyber server
login-server-pick-detail = Tento účet Plex může používat víc než jeden server. Vyber ten, ze kterého má Tafla přehrávat.
login-library-title = Vyber hudební knihovnu
login-library-detail = Tento server má víc než jednu hudební knihovnu. Vyber tu, kterou má Tafla zobrazovat.
login-choose-title = Přihlásit se k { $provider }
login-choose-detail = Vyber způsob přihlášení k { $provider }.
login-providers = Hudební služby
login-welcome-title = Vítej v Tafle
login-welcome-detail = Další služby můžeš přidat později v Nastavení.
login-headline = Všechna tvoje hudba
login-spotify-detail = Připoj svůj účet Spotify Premium. Přihlášení se otevře v prohlížeči, přímo na stránce Spotify.
login-connect-spotify = Připojit Spotify
login-other-services = Další služby
login-or = nebo
login-offline-title = Offline
login-offline-use = Pokračovat offline

folder-empty = Tato složka je prázdná
folder-missing = Tato složka už v tvé knihovně není

# album and playlist pages

# artist page
artist-eyebrow = Interpret
artist-monthly-listeners = { $count ->
    [one] { $value } měsíční posluchač
    [few] { $value } měsíční posluchači
   *[other] { $value } měsíčních posluchačů
}
artist-followers = { $count ->
    [one] { $value } sledující
    [few] { $value } sledující
    [many] { $value } sledujícího
   *[other] { $value } sledujících
}
artist-popular = Populární
artist-popular-empty = Zatím tu není co přehrát
artist-favorite-songs = Tvoje oblíbené skladby
artist-favorite-songs-count = { $count ->
    [one] { $count } skladba v Oblíbených
    [few] { $count } skladby v Oblíbených
    [many] { $count } skladby v Oblíbených
   *[other] { $count } skladeb v Oblíbených
}
artist-releases = Vydání
release-countdown-heading = Odpočet do vydání
release-countdown-left =
    Vychází za { $days ->
        [one] { $days } den
        [few] { $days } dny
       *[other] { $days } dní
    }, { $hours ->
        [one] { $hours } hodinu
        [few] { $hours } hodiny
       *[other] { $hours } hodin
    }, { $minutes ->
        [one] { $minutes } minutu
        [few] { $minutes } minuty
       *[other] { $minutes } minut
    } a { $seconds ->
        [one] { $seconds } sekundu
        [few] { $seconds } sekundy
       *[other] { $seconds } sekund
    }
release-countdown-days = { $count ->
        [one] Den
        [few] Dny
       *[other] Dní
    }
release-countdown-hours = { $count ->
        [one] Hodina
        [few] Hodiny
       *[other] Hodin
    }
release-countdown-minutes = { $count ->
        [one] Minuta
        [few] Minuty
       *[other] Minut
    }
release-countdown-seconds = { $count ->
        [one] Sekunda
        [few] Sekundy
       *[other] Sekund
    }
artist-filter-all = Vše
artist-filter-singles = Singly
artist-filter-eps = EP
artist-playlists = Playlisty
artist-appears-on = Objevuje se na
album-also-like = Možná se ti bude líbit
album-more-by = Další od { $artist }
album-similar-artists = Podobní interpreti
album-label = ℗ { $label }
album-disc = Disk { $number }
album-disc-work = Disk { $number } · { $work }
album-other-tracks = Ostatní skladby

# user profile page
user-eyebrow = Profil
user-followers = { $count ->
    [one] { $value } sledující
    [few] { $value } sledující
   *[other] { $value } sledujících
}
user-following = { $count ->
    [one] { $value } sledovaný
    [few] { $value } sledovaní
   *[other] { $value } sledovaných
}
user-follow = Sledovat
user-followed = Sleduješ
user-unfollow = Přestat sledovat
user-playlists = Veřejné playlisty
user-playlists-empty = Zatím žádné veřejné playlisty

# home page
home-greeting-morning = Dobré ráno
home-greeting-afternoon = Dobré odpoledne
home-greeting-evening = Dobrý večer
home-quick-picks = Rychlý výběr
home-quick-picks-empty = Označ pár skladeb jako oblíbené a objeví se tady
home-recently-added = Nedávno přidané
home-newest-releases = Nejnovější vydání
home-recently-played = Nedávno přehrávané
home-suggested = Skladby k objevení
home-most-played = Nejpřehrávanější
home-favorite-albums = Oblíbená alba
home-artists = Interpreti
home-collection-albums = Alba z tvé knihovny

# powerbar (quick search)
powerbar-title = Rychlé hledání
powerbar-open = Otevřít
powerbar-queue = Fronta
powerbar-song = Přejít na skladbu
powerbar-mine = V tvé knihovně
powerbar-others = Na { $name }

# search page
search-placeholder = Co chceš poslouchat?
search-browse = Procházet
search-submit = Hledat
search-open-link = Otevřít odkaz v Tafle
search-recent = Nedávná hledání
search-forget = Odebrat z historie
genre-empty = Tady zatím nic není
genre-featured = Doporučené
search-best-match = Nejlepší shoda
search-no-matches = Žádné výsledky
search-results = Výsledky
search-artists = Interpreti
search-albums-playlists = Alba a playlisty
search-songs-stations = Skladby a rádiové stanice
search-services = Služby v těchto výsledcích
search-also-on = Také na službě { $name }
search-plays-from = Hraje ze služby { $name }
search-services-all = Vše
search-service-count = { $name } · { $count }
search-service-asking = Hledání na službě { $name }…
search-service-waiting = Stále se hledá…
search-service-found = { $name }: { $count ->
    [0] nic nenalezeno
    [one] { $count } výsledek
    [few] { $count } výsledky
   *[other] { $count } výsledků
}
search-service-lost = Službu { $name } teď nelze kontaktovat. Stiskni pro další pokus
search-service-checked = Služba { $name } si chce ověřit, že jsi člověk. Stiskni a projdi ověřením
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } skladba v knihovně
        [few] { $count } skladby v knihovně
       *[other] { $count } skladeb v knihovně
    }

# song page
song-eyebrow = Skladba
song-view-album = Zobrazit album
song-on-album = Na albu { $album }
song-similar = Podobné skladby
song-waveform = Zvuková vlna
song-yours = U tebe
song-yours-plays = { $count ->
    [one] Přehráno jednou
   *[other] Přehráno { $count }krát
}
song-yours-liked = V oblíbených od { $date }
song-yours-playlists = { $count ->
    [one] Ve tvém playlistu
   *[other] Ve tvých playlistech
}
song-show-in-folder = Zobrazit ve složce
song-album-artist = Interpret alba
song-streams-count = { $count ->
    [one] { $shown } přehrání
    [few] { $shown } přehrání
   *[other] { $shown } přehrání
}
song-description = Popis
song-position = Pozice
song-label = Vydavatelství
song-credits = Autoři
song-performed-by = Účinkující
song-credits-performance = Účinkující
song-credits-writing = Hudba a text
song-credits-production = Produkce a zvuk
song-credits-sources = Zdroje
song-role-main-artist = Hlavní interpret
song-role-featured-artist = Host
song-role-performer = Účinkující
song-role-remixer = Autor remixu
song-role-actor = Herec
song-role-conductor = Dirigent
song-role-orchestra = Orchestr
song-role-composer = Skladatel
song-role-lyricist = Textař
song-role-writer = Autor
song-role-arranger = Aranžér
song-role-producer = Producent
song-role-co-producer = Koproducent
song-role-mixing-engineer = Mix
song-role-mastering-engineer = Mastering
song-role-recording-engineer = Nahrávání
song-role-engineer = Zvukový inženýr
song-role-publisher = Vydavatel
song-role-assistant-engineer = Asistent zvukového inženýra
song-role-executive-producer = Výkonný producent
song-role-vocalist = Zpěv
song-role-background-vocalist = Doprovodný zpěv
song-role-programmer = Programování
song-role-soloist = Sólista
song-role-choir = Sbor
song-role-chorus-master = Sbormistr
song-role-concertmaster = Koncertní mistr
song-tempo = Tempo
song-language = Jazyk
song-explicit = Explicitní
song-local = Místní soubor
artist-about = O interpretu
artist-about-fallback = Prozkoumej populární skladby a vydání interpreta.
artist-about-open = Přejít na interpreta
song-copyright = © { $notice }
track-row-name = { $title }, interpret: { $artists }

# tags
tags-edit-title = Upravit tagy
tags-sheet-song = Skladba
tags-sheet-album = Album
tags-sheet-details = Podrobnosti
tags-title = Název
tags-artist = Interpret
tags-artists = Interpreti
tags-add-artist = Přidat interpreta
tags-remove-artist = Odebrat tohoto interpreta
tags-track = Číslo skladby
tags-track-total = Celkem skladeb
tags-disc = Číslo disku
tags-disc-total = Celkem disků
tags-album = Album
tags-album-artist = Interpret alba
tags-album-artists = Interpreti alba
tags-year = Rok
tags-genre = Žánr
tags-composer = Skladatel
tags-publisher = Vydavatel
tags-isrc = ISRC
tags-comment = Komentář
tags-keep-dates = Zachovat datum souboru
releases-eyebrow = Od interpretů, které sleduješ
releases-checking = Kontroluje se { $done } z { $total } interpretů
releases-filters = Typy vydání
releases-filter-albums = Alba
releases-filter-singles = Singly a EP
releases-filter-compilations = Kompilace
releases-filter-appears-on = Objevuje se na
releases-empty = Interpreti, které sleduješ, v tomto období nic nevydali.
releases-no-artists = Sleduj interprety a jejich nová vydání se zobrazí tady.
releases-filtered = Žádná vydání těchto typů.
releases-not-loaded = Nová vydání se nepodařilo načíst.
releases-load-more = Načíst další
releases-this-week = Tento týden
releases-last-week = Minulý týden
releases-month = { $month ->
    [1] Leden
    [2] Únor
    [3] Březen
    [4] Duben
    [5] Květen
    [6] Červen
    [7] Červenec
    [8] Srpen
    [9] Září
    [10] Říjen
    [11] Listopad
   *[12] Prosinec
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Tato služba zatím nová vydání nepodporuje.
releases-guest = Nová vydání nejsou v režimu hosta dostupná. Bez přihlášeného účtu Tafla nevidí, které interprety sleduješ.
releases-offline = Připoj se znovu k internetu, aby se dokončilo načítání nových vydání.
releases-incomplete = Vydání některých interpretů se nepodařilo načíst.

statistics-title = Tvoje statistiky
statistics-periods = Období
statistics-period-week = Týden
statistics-period-month = Měsíc
statistics-period-year = Rok
statistics-period-all = Za celou dobu
statistics-listened-week = Doba poslechu tento týden
statistics-listened-month = Doba poslechu tento měsíc
statistics-listened-year = Doba poslechu letos
statistics-listened-all = Doba poslechu celkem
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = O { $time } víc než touto dobou { $period ->
    [week] minulý týden
    [month] minulý měsíc
   *[year] loni
}
statistics-less = O { $time } méně než touto dobou { $period ->
    [week] minulý týden
    [month] minulý měsíc
   *[year] loni
}
statistics-same = Stejně jako touto dobou { $period ->
    [week] minulý týden
    [month] minulý měsíc
   *[year] loni
}
statistics-plays = { $count ->
    [one] přehrání
    [few] přehrání
   *[other] přehrání
}
statistics-songs = { $count ->
    [one] různá skladba
    [few] různé skladby
   *[other] různých skladeb
}
statistics-peak = Tehdy posloucháš nejvíc
statistics-chart-days = Doba poslechu den po dni
statistics-chart-months = Doba poslechu měsíc po měsíci
statistics-chart-hours = Doba poslechu podle hodiny
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Nejpřehrávanější interpreti
statistics-top-songs = Nejpřehrávanější skladby
statistics-top-albums = Nejpřehrávanější alba
statistics-empty = Zatím není co sčítat
statistics-empty-detail = Poslechni si pár skladeb a objeví se tu tvoji oblíbení interpreti, skladby a alba.
statistics-not-loaded = Statistiky se nepodařilo načíst.
statistics-note = Počítá se, co přehraješ v Tafle, a na jiných zařízeních jen to, co hraje, když je Tafla otevřená.
statistics-note-since = { statistics-note } Počítá se od { $date }.
statistics-estimated = Doba poslechu do { $date } je odhadnutá z historie přehrávání.
statistics-earlier = Dřívější
statistics-later = Pozdější
statistics-listened = Doba poslechu
statistics-listened-range = Doba poslechu: { $range }
statistics-day = { $weekday } { $day }. { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }.–{ $to }. { $month }
statistics-range-months = { $from }. { $first } – { $to }. { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = O { $time } víc než { $period ->
    [week] týden
    [month] měsíc
   *[year] rok
} předtím
statistics-less-before = O { $time } méně než { $period ->
    [week] týden
    [month] měsíc
   *[year] rok
} předtím
statistics-same-before = Stejně jako { $period ->
    [week] týden
    [month] měsíc
   *[year] rok
} předtím
statistics-share = { $percent } % { $period ->
    [week] celého týdne
    [month] celého měsíce
    [year] celého roku
   *[all] veškerého poslechu
}
statistics-back = Zpět na celé období
statistics-back-hours = Zpět na všechny hodiny
statistics-day-ahead = Tento den teprve přijde
statistics-month-ahead = Tento měsíc teprve přijde
statistics-quiet = Tady je ticho
statistics-quiet-day = Ten den nic nehrálo.
statistics-quiet-then = Tehdy nic nehrálo.
statistics-quiet-hour = V tuto hodinu nic nehrálo.
statistics-quiet-yet = Zatím nic nehrálo. Pusť si něco a objeví se to tady.
statistics-open-history = Otevře historii poslouchání
statistics-show-songs = Zobrazí celý žebříček skladeb
statistics-open-day = Zobrazí tento den
statistics-order = Řazení
statistics-order-plays = Přehrání
statistics-order-time = Čas
statistics-long-artists = Nejdéle poslouchaní interpreti
statistics-long-songs = Nejdéle poslouchané skladby
statistics-long-albums = Nejdéle poslouchaná alba
statistics-show-all = Zobrazit vše ({ $count })
statistics-play-top = Přehrát top { $count }
statistics-save = Uložit jako playlist
statistics-days = { $count ->
    [one] { $count } den
    [few] { $count } dny
   *[other] { $count } dní
}
statistics-streak = s hudbou v řadě, tvůj rekord je { $longest }
statistics-streak-record = s hudbou v řadě, a to je tvůj rekord!
statistics-streak-longest = v řadě je tvoje nejdelší série s hudbou
statistics-busiest = Tehdy hrálo nejvíc hudby: { $time }
statistics-newcomers = { $count ->
    [one] interpret slyšený poprvé
    [few] interpreti slyšení poprvé
   *[other] interpretů slyšených poprvé
}
song-fans = Fanoušci
song-fans-boards = Žebříček fanoušků
song-fans-top = Nejvíc
song-fans-first = První
song-fans-top-caption = Nejvíc přehrání
song-fans-first-caption = Nejvíc přehrání { $days ->
    [one] první den
    [few] za první { $days } dny
   *[other] za prvních { $days } dní
}
song-fan-plays = { $count ->
    [one] { $shown } přehrání
    [few] { $shown } přehrání
   *[other] { $shown } přehrání
}
