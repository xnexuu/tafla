members-title = Anëtarët
members-empty = Nis ose bashkohu në një Seancë për të parë kush po dëgjon me ty
members-picked = Shtoi në radhë këngën që po luhet tani
members-listens-on = { $name }, dëgjon në { $service }

participants-title = Pjesëmarrësit
participants-open = Shfaq pjesëmarrësit
participants-two = { $first } dhe { $second }
participants-more = { $first }, { $second } dhe { $others } të tjerë
participants-you = { $name } (Ti)
participants-creator = Krijues
participants-contributor = Bashkëpunëtor
participants-viewer = Mund të dëgjojë
participants-added = { $count ->
    [0] Asnjë këngë e shtuar
    [one] { $count } këngë
   *[other] { $count } këngë
}
participants-profile = Hap profilin
participants-incomplete = Këtu mund të mungojë dikush që nuk ka shtuar asgjë.
participants-open-in = Hap në { $service }
playlist-invite = Kopjo lidhjen e ftesës
playlist-leave = Largohu nga lista e luajtjes

# login
login-restoring = Duke kontrolluar seancën e ruajtur…
login-authorizing = Duke pritur autorizimin në shfletues…
login-browser-confirmed = Hyrja përfundoi. Mund të kthehesh te Tafla.
login-signed-in = Ke hyrë si { $name }
login-failed-title = Hyrja dështoi
login-window-title = Hyr te { $provider }
challenge-window-title = Tregoji { $provider } se nuk je robot
login-problem-region = Spotify nuk hap një seancë nga vendi ku ndodhesh. Hyr nga vendi yt i origjinës, ose ndrysho vendin në llogarinë Spotify.
login-problem-credentials = Seanca e ruajtur për këtë shërbim nuk është më e vlefshme. Hyr përsëri për të vazhduar.
login-problem-password = Serveri nuk e pranoi atë emër përdoruesi dhe fjalëkalim. Kontrolloji dhe provo përsëri.
login-problem-server = Tafla nuk mund të lidhej me atë server. Kontrollo adresën dhe portën, që serveri të jetë në punë dhe, për një adresë https, që certifikata e tij të jetë e besuar.
login-problem-network = Tafla nuk mund të lidhej me shërbimin muzikor. Kontrollo lidhjen e internetit dhe provo përsëri.
login-problem-blocked = Shërbimi muzikor po refuzon lidhjet nga rrjeti yt. Nëse përdor VPN, provo një server tjetër ose fike.
login-problem-cancelled = Hyrja nuk u miratua në shfletues ose i mbaroi koha. Fillo përsëri për ta përfunduar.
login-problem-refused = Spotify refuzoi hyrjen. Prit pak dhe provo përsëri.
login-problem-window = Dritarja e hyrjes nuk mund të hapej. Ajo ka nevojë për Microsoft Edge WebView2. Instalo ose përditëso WebView2 nga faqja e Microsoft-it, ose zgjidh të ngjitësh cookies manualisht.
login-problem-premium = Tafla transmeton përmes Spotify Premium, dhe kjo llogari nuk e ka. Hyr me një llogari Premium për të vazhduar.
login-problem-subscription = Nuk ka abonim aktiv në këtë Apple ID.
login-subscription-check = Kontrollo Apple Music
login-sign-in = Hyr me { $provider }
login-connect-cookies = Ngjit cookies manualisht
login-cookie-open = Hap { $provider }
login-cookie-submit = Vazhdo
login-cookie-hint = Ngjit këtu header-in Cookie të kërkesës
login-cookie-step-1 = Hap music.youtube.com dhe sigurohu që ke hyrë në llogari. Një dritare inkognito funksionon më mirë.
login-cookie-step-2 = Shtyp F12, hap skedën Network dhe ringarko faqen.
login-cookie-step-3 = Zgjidh çdo kërkesë me emrin "browse" ose "next".
login-cookie-step-4 = Te Headers, gjej Cookie nën Request Headers, kliko me të djathtën dhe kopjo vlerën.
login-cookie-step-note = Sigurohu që të ngjitësh të gjithë vlerën, përfshirë SAPISID dhe __Secure-3PAPISID.
login-cookie-header-title = Ngjit cookies e { $provider } për të përfunduar hyrjen
login-cookie-apple-step-3 = Zgjidh çdo kërkesë drejt { $site }.
login-cookie-apple-note = Sigurohu që të ngjitësh të gjithë vlerën, përfshirë { $cookie }.
login-cookie-named-title = Ngjit cookie-n e { $provider } për të përfunduar hyrjen
login-cookie-named-hint = Ngjit këtu vlerën e cookie-t
login-cookie-named-step-1 = Hap { $site } dhe sigurohu që ke hyrë në llogari.
login-cookie-named-step-2 = Shtyp F12 dhe hap skedën Storage në Firefox, ose skedën Application në Chrome.
login-cookie-named-step-3 = Zgjero Cookies, zgjidh { $site } dhe gjej cookie-n me emrin { $cookie }.
login-cookie-named-step-4 = Kliko dy herë vlerën dhe kopjoje.
login-cookie-named-note = Vetëm vlera e { $cookie } mjafton. Edhe një header i plotë Cookie i kopjuar nga skeda Network funksionon.
login-guest-title = Modaliteti mysafir
login-guest-use = Përdor modalitetin mysafir
login-device-code = Shkruaj këtë kod te { $url }
login-server-title = Lidhu me serverin tënd Subsonic
login-server-detail = Navidrome, Gonic ose çdo server OpenSubsonic.
login-subsonic-hint = Për Navidrome, Gonic dhe çdo server tjetër OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Lidhu me Jellyfin
login-jellyfin-detail = Hyr me llogarinë tënde Jellyfin.
login-quick-connect = Hyr me Quick Connect
login-username-hint = Emri i përdoruesit
login-password-hint = Fjalëkalimi
login-server-submit = Hyr
login-server-edit-title = Ndrysho serverin
login-password-keep = Lëre bosh për të mbajtur fjalëkalimin aktual.
login-connection-name = Emri
login-connection-name-hint = Serveri i shtëpisë
login-account-title = Zgjidh një llogari
login-account-detail = Kjo seancë është e lidhur me më shumë se një llogari Google. Zgjidh atë që Tafla duhet të përdorë.
login-profile-title = Zgjidh një profil
login-profile-detail = Kjo llogari ka më shumë se një profil. Zgjidh atë që Tafla duhet të përdorë.
login-server-pick-title = Zgjidh një server
login-server-pick-detail = Kjo llogari Plex mund të përdorë më shumë se një server. Zgjidh atë nga i cili Tafla duhet të luajë.
login-library-title = Zgjidh një bibliotekë muzikore
login-library-detail = Ky server ka më shumë se një bibliotekë muzikore. Zgjidh atë që Tafla duhet të shfaqë.
login-choose-title = Hyr te { $provider }
login-choose-detail = Zgjidh se si të hysh te { $provider }.
login-providers = Shërbime muzikore
login-welcome-title = Mirë se vjen në Tafla
login-welcome-detail = Mund të shtosh më shumë shërbime më vonë te Cilësimet.
login-headline = E gjithë muzika jote
login-spotify-detail = Lidh llogarinë tënde Spotify Premium. Hyrja hapet në shfletues, në faqen e vetë Spotify.
login-connect-spotify = Lidh Spotify
login-other-services = Shërbime të tjera
login-or = ose
login-offline-title = Jashtë linje
login-offline-use = Vazhdo jashtë linje

folder-empty = Kjo dosje është bosh
folder-missing = Kjo dosje nuk është më në bibliotekën tënde

# album and playlist pages

# artist page
artist-eyebrow = Artist
artist-monthly-listeners = { $count ->
    [one] { $value } dëgjues mujor
   *[other] { $value } dëgjues mujorë
}
artist-followers = { $count ->
    [one] { $value } ndjekës
   *[other] { $value } ndjekës
}
artist-popular = Më të njohurat
artist-popular-empty = Ende asgjë për të luajtur nga ky artist
artist-favorite-songs = Këngët e tua të preferuara
artist-favorite-songs-count = { $count ->
    [one] { $count } këngë te Të preferuarat
   *[other] { $count } këngë te Të preferuarat
}
artist-releases = Publikime
release-countdown-heading = Numërimi deri te publikimi
release-countdown-left =
    Del pas { $days ->
        [one] { $days } dite
       *[other] { $days } ditësh
    }, { $hours ->
        [one] { $hours } ore
       *[other] { $hours } orësh
    }, { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutash
    } dhe { $seconds ->
        [one] { $seconds } sekonde
       *[other] { $seconds } sekondash
    }
release-countdown-days = { $count ->
        [one] Ditë
       *[other] Ditë
    }
release-countdown-hours = { $count ->
        [one] Orë
       *[other] Orë
    }
release-countdown-minutes = { $count ->
        [one] Minutë
       *[other] Minuta
    }
release-countdown-seconds = { $count ->
        [one] Sekondë
       *[other] Sekonda
    }
artist-filter-all = Të gjitha
artist-filter-singles = Single
artist-filter-eps = EP
artist-playlists = Lista luajtjeje
artist-appears-on = Shfaqet në
album-also-like = Mund të të pëlqejnë edhe
album-more-by = Më shumë nga { $artist }
album-similar-artists = Artistë të ngjashëm
album-label = ℗ { $label }
album-disc = Disku { $number }
album-disc-work = Disku { $number } · { $work }
album-other-tracks = Këngë të tjera

# user profile page
user-eyebrow = Profili
user-followers = { $count ->
    [one] { $value } ndjekës
   *[other] { $value } ndjekës
}
user-following = { $count ->
   *[other] Ndjek { $value }
}
user-follow = Ndiq
user-followed = Duke ndjekur
user-unfollow = Mos e ndiq më
user-playlists = Lista publike luajtjeje
user-playlists-empty = Ende asnjë listë publike luajtjeje

# home page
home-greeting-morning = Mirëmëngjes
home-greeting-afternoon = Mirëdita
home-greeting-evening = Mirëmbrëma
home-quick-picks = Zgjedhje të shpejta
home-quick-picks-empty = Pëlqe disa këngë dhe ato do të shfaqen këtu
home-recently-added = Shtuar së fundi
home-newest-releases = Publikimet më të reja
home-recently-played = Luajtur së fundi
home-suggested = Këngë për t’u zbuluar
home-most-played = Më të luajturat
home-favorite-albums = Albumet e preferuara
home-artists = Artistë
home-collection-albums = Albume nga koleksioni yt

# powerbar (quick search)
powerbar-title = Kërkim i shpejtë
powerbar-open = Hap
powerbar-queue = Shto në radhë
powerbar-song = Shko te kënga
powerbar-mine = Në bibliotekën tënde
powerbar-others = Në { $name }

# search page
search-placeholder = Çfarë do të dëgjosh?
search-browse = Shfleto
search-submit = Kërko
search-open-link = Hap lidhjen në Tafla
search-recent = Kërkimet e fundit
search-forget = Hiqe nga historiku
genre-empty = Ende asgjë për të shfaqur këtu
genre-featured = Të veçuara
search-best-match = Përputhja më e mirë
search-no-matches = Asnjë përputhje
search-results = Rezultatet
search-artists = Artistë
search-albums-playlists = Albume dhe lista luajtjeje
search-songs-stations = Këngë dhe stacione radioje
search-services = Shërbimet në këto rezultate
search-also-on = Edhe në { $name }
search-plays-from = Luhet nga { $name }
search-services-all = Të gjitha
search-service-count = { $name } · { $count }
search-service-asking = Po kërkohet në { $name }…
search-service-waiting = Ende po kërkohet…
search-service-found = { $name }: { $count ->
    [0] nuk u gjet asgjë
    [one] { $count } rezultat
   *[other] { $count } rezultate
}
search-service-lost = { $name } nuk mund të arrihet tani. Kliko për të provuar sërish
search-service-checked = { $name } do të sigurohet që je njeri. Kliko për të bërë verifikimin
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } këngë në Bibliotekë
       *[other] { $count } këngë në Bibliotekë
    }

# song page
song-eyebrow = Këngë
song-view-album = Shiko albumin
song-on-album = Në { $album }
song-similar = Të ngjashme me këtë
song-waveform = Forma e valës
song-yours = Ti dhe kjo këngë
song-yours-plays = { $count ->
    [one] Luajtur një herë
   *[other] Luajtur { $count } herë
}
song-yours-liked = Pëlqyer më { $date }
song-yours-playlists = { $count ->
    [one] Në listën tënde të luajtjes
   *[other] Në listat e tua të luajtjes
}
song-show-in-folder = Shfaq në dosje
song-album-artist = Artisti i albumit
song-streams-count = { $count ->
    [one] { $shown } dëgjim
   *[other] { $shown } dëgjime
}
song-description = Përshkrimi
song-position = Pozicioni
song-label = Shtëpia diskografike
song-credits = Kontribuesit
song-performed-by = Interpretuar nga
song-credits-performance = Interpretimi
song-credits-writing = Kompozimi dhe teksti
song-credits-production = Produksioni dhe inxhinieria e zërit
song-credits-sources = Burimet
song-role-main-artist = Artist kryesor
song-role-featured-artist = Artist i ftuar
song-role-performer = Interpretues
song-role-remixer = Remiksues
song-role-actor = Aktor
song-role-conductor = Dirigjent
song-role-orchestra = Orkestër
song-role-composer = Kompozitor
song-role-lyricist = Tekstshkrues
song-role-writer = Autor
song-role-arranger = Aranzhues
song-role-producer = Producent
song-role-co-producer = Bashkëproducent
song-role-mixing-engineer = Inxhinier miksimi
song-role-mastering-engineer = Inxhinier masterizimi
song-role-recording-engineer = Inxhinier regjistrimi
song-role-engineer = Inxhinier zëri
song-role-publisher = Botues
song-role-assistant-engineer = Ndihmësinxhinier
song-role-executive-producer = Producent ekzekutiv
song-role-vocalist = Vokal
song-role-background-vocalist = Vokal shoqërues
song-role-programmer = Programim
song-role-soloist = Solist
song-role-choir = Kor
song-role-chorus-master = Drejtues kori
song-role-concertmaster = Koncertmaestër
song-tempo = Tempo
song-language = Gjuha
song-explicit = Eksplicite
song-local = Skedar lokal
artist-about = Rreth artistit
artist-about-fallback = Eksploro këngët dhe publikimet më të njohura të artistit.
artist-about-open = Shko te artisti
song-copyright = © { $notice }
track-row-name = { $title } nga { $artists }

# tags
tags-edit-title = Ndrysho etiketat
tags-sheet-song = Kënga
tags-sheet-album = Albumi
tags-sheet-details = Detajet
tags-title = Titulli
tags-artist = Artisti
tags-artists = Artistët
tags-add-artist = Shto një artist
tags-remove-artist = Hiq këtë artist
tags-track = Numri i këngës
tags-track-total = Këngë në publikim
tags-disc = Numri i diskut
tags-disc-total = Disqe në publikim
tags-album = Albumi
tags-album-artist = Artisti i albumit
tags-album-artists = Artistët e albumit
tags-year = Viti
tags-genre = Zhanri
tags-composer = Kompozitori
tags-publisher = Botuesi
tags-isrc = ISRC
tags-comment = Komenti
tags-keep-dates = Ruaj datën e skedarit

releases-eyebrow = Nga artistët që ndjek
releases-checking = Duke kontrolluar artistët: { $done } nga { $total }
releases-filters = Llojet e publikimeve
releases-filter-albums = Albume
releases-filter-singles = Single dhe EP
releases-filter-compilations = Përmbledhje
releases-filter-appears-on = Pjesëmarrje
releases-empty = Asnjë publikim nga artistët që ndjek në këtë periudhë.
releases-no-artists = Ndiq artistë për të parë këtu publikimet e tyre të reja.
releases-filtered = Asnjë publikim i këtyre llojeve.
releases-not-loaded = Publikimet e reja nuk mund të ngarkoheshin.
releases-load-more = Ngarko më shumë
releases-this-week = Këtë javë
releases-last-week = Javën e kaluar
releases-month = { $month ->
    [1] Janar
    [2] Shkurt
    [3] Mars
    [4] Prill
    [5] Maj
    [6] Qershor
    [7] Korrik
    [8] Gusht
    [9] Shtator
    [10] Tetor
    [11] Nëntor
   *[12] Dhjetor
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Ky shërbim nuk i mbështet ende publikimet e reja.
releases-guest = Publikimet e reja nuk janë të disponueshme në modalitetin mysafir. Pa një llogari të lidhur, Tafla nuk e di cilët artistë ndjek.
releases-offline = Rilidhu për të përfunduar ngarkimin e publikimeve të reja.
releases-incomplete = Publikimet e disa artistëve nuk mund të ngarkoheshin.

statistics-title = Statistikat e tua
statistics-periods = Periudha
statistics-period-week = Java
statistics-period-month = Muaji
statistics-period-year = Viti
statistics-period-all = Që nga fillimi
statistics-listened-week = Koha e dëgjimit këtë javë
statistics-listened-month = Koha e dëgjimit këtë muaj
statistics-listened-year = Koha e dëgjimit këtë vit
statistics-listened-all = Koha e dëgjimit gjithsej
statistics-hours = { $hours } orë { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } më shumë se në këtë kohë { $period ->
    [week] javën e kaluar
    [month] muajin e kaluar
   *[year] vitin e kaluar
}
statistics-less = { $time } më pak se në këtë kohë { $period ->
    [week] javën e kaluar
    [month] muajin e kaluar
   *[year] vitin e kaluar
}
statistics-same = Po aq sa në këtë kohë { $period ->
    [week] javën e kaluar
    [month] muajin e kaluar
   *[year] vitin e kaluar
}
statistics-plays = { $count ->
    [one] luajtje
   *[other] luajtje
}
statistics-songs = { $count ->
    [one] këngë e ndryshme
   *[other] këngë të ndryshme
}
statistics-peak = Kur dëgjon më shumë
statistics-chart-days = Koha e dëgjimit ditë pas dite
statistics-chart-months = Koha e dëgjimit muaj pas muaji
statistics-chart-hours = Koha e dëgjimit sipas orës së ditës
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artistët më të luajtur
statistics-top-songs = Këngët më të luajtura
statistics-top-albums = Albumet më të luajtura
statistics-empty = Ende tepër pak për të llogaritur
statistics-empty-detail = Dëgjo disa këngë, dhe artistët, këngët e albumet e tua të preferuara do të shfaqen këtu.
statistics-not-loaded = Statistikat nuk mund të ngarkoheshin.
statistics-note = Këtu numërohet ajo që luan në Tafla, dhe në pajisje të tjera vetëm ndërsa Tafla është e hapur.
statistics-note-since = { statistics-note } Numërohet që më { $date }.
statistics-estimated = Koha e dëgjimit deri më { $date } është vlerësuar nga historiku yt i luajtjeve.
statistics-earlier = Më herët
statistics-later = Më vonë
statistics-listened = Koha e dëgjimit
statistics-listened-range = Koha e dëgjimit: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } më shumë sesa { $period ->
    [week] një javë
    [month] një muaj
   *[year] një vit
} më parë
statistics-less-before = { $time } më pak sesa { $period ->
    [week] një javë
    [month] një muaj
   *[year] një vit
} më parë
statistics-same-before = Po aq sa { $period ->
    [week] një javë
    [month] një muaj
   *[year] një vit
} më parë
statistics-share = { $percent }% e { $period ->
    [week] gjithë javës
    [month] gjithë muajit
    [year] gjithë vitit
   *[all] gjithë kohës së dëgjimit
}
statistics-back = Kthehu te e gjithë periudha
statistics-back-hours = Kthehu te të gjitha orët
statistics-day-ahead = Kjo ditë nuk ka ardhur ende
statistics-month-ahead = Ky muaj nuk ka ardhur ende
statistics-quiet = Qetësi e plotë këtu
statistics-quiet-day = Atë ditë nuk u luajt asgjë.
statistics-quiet-then = Atëherë nuk u luajt asgjë.
statistics-quiet-hour = Në këtë orë nuk u luajt asgjë.
statistics-quiet-yet = Ende nuk është luajtur asgjë. Luaj diçka dhe do të shfaqet këtu.
statistics-open-history = Hap historikun e dëgjimit
statistics-show-songs = Shfaq renditjen e plotë të këngëve
statistics-open-day = Shfaq atë ditë
statistics-order = Renditja
statistics-order-plays = Luajtjet
statistics-order-time = Koha
statistics-long-artists = Artistët me të cilët kalove më shumë kohë
statistics-long-songs = Këngët me të cilat kalove më shumë kohë
statistics-long-albums = Albumet me të cilat kalove më shumë kohë
statistics-show-all = Shfaq të gjitha ({ $count })
statistics-play-top = Luaj top { $count }
statistics-save = Ruaj si listë luajtjeje
statistics-days = { $count ->
    [one] { $count } ditë
   *[other] { $count } ditë
}
statistics-streak = me muzikë radhazi, rekordi yt është { $longest }
statistics-streak-record = me muzikë radhazi, ky është rekordi yt!
statistics-streak-longest = radhazi, seria jote më e gjatë me muzikë
statistics-busiest = Kur dëgjove më shumë: { $time }
statistics-newcomers = { $count ->
    [one] artist që dëgjove për herë të parë
   *[other] artistë që dëgjove për herë të parë
}
song-fans = Fansat
song-fans-boards = Renditja e fansave
song-fans-top = Top
song-fans-first = Të parët
song-fans-top-caption = E luajtën më shumë
song-fans-first-caption = E luajtën më shumë në { $days ->
    [one] ditën e parë
   *[other] { $days } ditët e para
}
song-fan-plays = { $count ->
    [one] { $shown } luajtje
   *[other] { $shown } luajtje
}
