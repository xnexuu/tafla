members-title = Membres
members-empty = Inicia una sessió o uneix-t'hi per veure qui escolta música amb tu
members-picked = S'ha afegit a la cua la cançó que sona ara
members-listens-on = { $name }, escolta a { $service }
participants-title = Participants
participants-open = Mostra els participants
participants-two = { $first } i { $second }
participants-more = { $first }, { $second } i { $others } més
participants-you = { $name } (tu)
participants-creator = Ha creat la llista
participants-contributor = Hi col·labora
participants-viewer = La pot escoltar
participants-added = { $count ->
    [0] Cap cançó afegida
    [one] { $count } cançó
   *[other] { $count } cançons
}
participants-profile = Obre el perfil
participants-incomplete = Pot ser que aquí falti algú que no hi ha afegit res.
participants-open-in = Obre a { $service }
playlist-invite = Copia l'enllaç d'invitació
playlist-leave = Surt de la llista

# login
login-restoring = S'està comprovant la sessió desada…
login-authorizing = S'està esperant l'autorització al navegador…
login-browser-confirmed = Ja has iniciat la sessió. Pots tornar a Tafla.
login-signed-in = Has iniciat la sessió com a { $name }
login-failed-title = No s'ha pogut iniciar la sessió
login-window-title = Inicia la sessió a { $provider }
challenge-window-title = Demostra a { $provider } que no ets un robot
login-problem-region = Spotify no pot obrir cap sessió des del país on ets. Inicia la sessió des del teu país o canvia el país del compte de Spotify.
login-problem-credentials = La sessió desada d'aquest servei ja no és vàlida. Torna a iniciar la sessió per continuar.
login-problem-password = El servidor no ha acceptat aquest nom d'usuari i contrasenya. Comprova'ls i torna-ho a provar.
login-problem-server = Tafla no s'ha pogut connectar a aquest servidor. Comprova l'adreça i el port, que el servidor estigui en marxa i, si l'adreça és https, que el seu certificat sigui de confiança.
login-problem-network = Tafla no s'ha pogut connectar al servei de música. Comprova la connexió a Internet i torna-ho a provar.
login-problem-blocked = El servei de música rebutja les connexions des de la teva xarxa. Si fas servir una VPN, prova un altre servidor o desactiva-la.
login-problem-cancelled = No s'ha aprovat l'inici de sessió al navegador o s'ha esgotat el temps d'espera. Torna a començar per completar-lo.
login-problem-refused = Spotify ha rebutjat l'inici de sessió. Espera un moment i torna-ho a provar.
login-problem-window = No s'ha pogut obrir la finestra d'inici de sessió. Necessita Microsoft Edge WebView2. Instal·la o actualitza el WebView2 des del lloc web de Microsoft, o tria enganxar les galetes manualment.
login-problem-premium = Tafla reprodueix música amb Spotify Premium i aquest compte no en disposa. Inicia la sessió amb un compte Premium per continuar.
login-problem-subscription = Aquest ID d'Apple no té cap subscripció activa.
login-subscription-check = Comprova Apple Music
login-sign-in = Inicia la sessió amb { $provider }
login-connect-cookies = Enganxa les galetes manualment
login-cookie-open = Obre { $provider }
login-cookie-submit = Continua
login-cookie-hint = Enganxa aquí la capçalera Cookie de la sol·licitud
login-cookie-step-1 = Obre music.youtube.com i assegura't que hi has iniciat la sessió. És millor fer servir una finestra d'incògnit.
login-cookie-step-2 = Prem F12, obre la pestanya de xarxa («Network») i torna a carregar la pàgina.
login-cookie-step-3 = Selecciona qualsevol sol·licitud que es digui «browse» o «next».
login-cookie-step-4 = A la secció de capçaleres («Headers»), cerca Cookie a les capçaleres de sol·licitud («Request Headers»), fes-hi clic amb el botó dret i copia'n el valor.
login-cookie-step-note = Assegura't d'enganxar el valor sencer, inclosos SAPISID i __Secure-3PAPISID.
login-cookie-header-title = Enganxa les galetes de { $provider } per acabar d'iniciar la sessió
login-cookie-apple-step-3 = Selecciona qualsevol sol·licitud a { $site }.
login-cookie-apple-note = Assegura't d'enganxar el valor sencer, inclòs { $cookie }.
login-cookie-named-title = Enganxa la galeta de { $provider } per acabar d'iniciar la sessió
login-cookie-named-hint = Enganxa aquí el valor de la galeta
login-cookie-named-step-1 = Obre { $site } i assegura't que hi has iniciat la sessió.
login-cookie-named-step-2 = Prem F12 i obre la pestanya d'emmagatzematge («Storage») al Firefox o la d'aplicació («Application») al Chrome.
login-cookie-named-step-3 = Desplega la secció de galetes («Cookies»), selecciona { $site } i cerca la galeta { $cookie }.
login-cookie-named-step-4 = Fes doble clic al valor i copia'l.
login-cookie-named-note = N'hi ha prou amb el valor de { $cookie }. També pots copiar la capçalera Cookie sencera des de la pestanya de xarxa.
login-guest-title = Mode de convidat
login-guest-use = Fes servir el mode de convidat
login-device-code = Introdueix aquest codi a { $url }
login-server-title = Connecta't al teu servidor Subsonic
login-server-detail = Navidrome, Gonic o qualsevol servidor OpenSubsonic.
login-subsonic-hint = Per a Navidrome, Gonic i qualsevol altre servidor OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Connecta't a Jellyfin
login-jellyfin-detail = Inicia la sessió amb el teu compte de Jellyfin.
login-quick-connect = Inicia la sessió amb Quick Connect
login-username-hint = Nom d'usuari
login-password-hint = Contrasenya
login-server-submit = Inicia la sessió
login-server-edit-title = Edita el servidor
login-password-keep = Deixa-ho en blanc per conservar la contrasenya actual.
login-connection-name = Nom
login-connection-name-hint = Servidor de casa
login-account-title = Tria un compte
login-account-detail = En aquesta sessió hi ha més d'un compte de Google actiu. Tria quin vols que faci servir Tafla.
login-profile-title = Tria un perfil
login-profile-detail = Aquest compte té més d'un perfil. Tria quin vols que faci servir Tafla.
login-server-pick-title = Tria un servidor
login-server-pick-detail = Aquest compte de Plex pot fer servir més d'un servidor. Tria des de quin vols que Tafla reprodueixi la música.
login-library-title = Tria una biblioteca musical
login-library-detail = Aquest servidor té més d'una biblioteca musical. Tria quina vols que mostri Tafla.
login-choose-title = Inicia la sessió a { $provider }
login-choose-detail = Tria com vols iniciar la sessió a { $provider }.
login-providers = Serveis de música
login-welcome-title = Et donem la benvinguda a Tafla
login-welcome-detail = Pots afegir més serveis després a Configuració.
login-headline = Tota la teva música
login-spotify-detail = Connecta el teu compte de Spotify Premium. L'inici de sessió s'obre al navegador, a la pàgina de Spotify.
login-connect-spotify = Connecta Spotify
login-other-services = Altres serveis
login-or = o
login-offline-title = Fora de línia
login-offline-use = Continua fora de línia

# playlist folder page
folder-empty = Aquesta carpeta és buida
folder-missing = Aquesta carpeta ja no és a la teva biblioteca

# artist page
artist-eyebrow = Artista
artist-monthly-listeners = { $count ->
    [one] { $value } oient mensual
   *[other] { $value } oients mensuals
}
artist-followers = { $count ->
    [one] { $value } seguidor
   *[other] { $value } seguidors
}
artist-popular = Cançons populars
artist-popular-empty = Encara no hi ha res per reproduir d'aquest artista
artist-favorite-songs = Les teves cançons preferides
artist-favorite-songs-count = { $count ->
    [one] { $count } cançó als preferits
   *[other] { $count } cançons als preferits
}
artist-releases = Publicacions
release-countdown-heading = Compte enrere per al llançament
release-countdown-left =
    Es publica d'aquí a { $days ->
        [one] { $days } dia
       *[other] { $days } dies
    }, { $hours ->
        [one] { $hours } hora
       *[other] { $hours } hores
    }, { $minutes ->
        [one] { $minutes } minut
       *[other] { $minutes } minuts
    } i { $seconds ->
        [one] { $seconds } segon
       *[other] { $seconds } segons
    }
release-countdown-days = { $count ->
        [one] Dia
       *[other] Dies
    }
release-countdown-hours = { $count ->
        [one] Hora
       *[other] Hores
    }
release-countdown-minutes = { $count ->
        [one] Minut
       *[other] Minuts
    }
release-countdown-seconds = { $count ->
        [one] Segon
       *[other] Segons
    }
artist-filter-all = Tot
artist-filter-singles = Senzills
artist-filter-eps = EP
artist-playlists = Llistes de reproducció
artist-appears-on = Apareix a
album-also-like = També et pot agradar
album-more-by = Més de { $artist }
album-similar-artists = Artistes similars
album-label = ℗ { $label }
album-disc = Disc { $number }
album-disc-work = Disc { $number } · { $work }
album-other-tracks = Altres pistes

# user profile page
user-eyebrow = Perfil
user-followers = { $count ->
    [one] { $value } seguidor
   *[other] { $value } seguidors
}
user-following = { $count ->
   *[other] En segueix { $value }
}
user-follow = Segueix
user-followed = Seguint
user-unfollow = Deixa de seguir
user-playlists = Llistes de reproducció públiques
user-playlists-empty = Encara no hi ha cap llista de reproducció pública

# home page
home-greeting-morning = Bon dia
home-greeting-afternoon = Bona tarda
home-greeting-evening = Bon vespre
home-quick-picks = Selecció ràpida
home-quick-picks-empty = Marca algunes cançons com a preferides i apareixeran aquí
home-recently-added = Afegits recentment
home-newest-releases = Últimes novetats
home-recently-played = Reproduïts recentment
home-suggested = Cançons per descobrir
home-most-played = Més reproduïts
home-favorite-albums = Àlbums preferits
home-artists = Artistes
home-collection-albums = Àlbums de la teva col·lecció

# powerbar (quick search)
powerbar-title = Cerca ràpida
powerbar-open = Obre
powerbar-queue = Afegeix a la cua
powerbar-song = Ves a la cançó
powerbar-mine = A la teva biblioteca
powerbar-others = A { $name }

# search page
search-placeholder = Què vols escoltar?
search-browse = Explora
search-submit = Cerca
search-open-link = Obre l'enllaç a Tafla
search-recent = Cerques recents
search-forget = Treu de l'historial
genre-empty = Encara no hi ha res per mostrar aquí
genre-featured = Destacats
search-best-match = Millor coincidència
search-no-matches = No hi ha coincidències
search-results = Resultats
search-artists = Artistes
search-albums-playlists = Àlbums i llistes de reproducció
search-songs-stations = Cançons i emissores de ràdio
search-services = Serveis en aquests resultats
search-also-on = També a { $name }
search-plays-from = Sona des de { $name }
search-services-all = Tots
search-service-count = { $name } · { $count }
search-service-asking = S'està cercant a { $name }…
search-service-waiting = Encara s'està cercant…
search-service-found = { $name }: { $count ->
    [0] no s'ha trobat res
    [one] { $count } resultat
   *[other] { $count } resultats
}
search-service-lost = Ara mateix no es pot connectar amb { $name }. Prem per tornar-ho a provar
search-service-checked = { $name } vol comprovar que ets una persona. Prem per fer la comprovació
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } cançó a la biblioteca
       *[other] { $count } cançons a la biblioteca
    }

# song page
song-eyebrow = Cançó
song-view-album = Mostra l'àlbum
song-on-album = A l'àlbum { $album }
song-similar = Més com aquesta
song-waveform = Forma d'ona
song-yours = Tu i aquesta cançó
song-yours-plays = { $count ->
    [one] Reproduïda una vegada
   *[other] Reproduïda { $count } vegades
}
song-yours-liked = Afegida als preferits: { $date }
song-yours-playlists = { $count ->
    [one] A la teva llista de reproducció
   *[other] A les teves llistes de reproducció
}
song-show-in-folder = Mostra a la carpeta
song-album-artist = Artista de l'àlbum
song-streams-count = { $count ->
    [one] { $shown } reproducció
   *[other] { $shown } reproduccions
}
song-description = Descripció
song-position = Posició
song-label = Segell discogràfic
song-credits = Crèdits
song-performed-by = Interpretada per
song-credits-performance = Intèrprets
song-credits-writing = Composició i lletra
song-credits-production = Producció i enginyeria
song-credits-sources = Fonts
song-role-main-artist = Artista principal
song-role-featured-artist = Col·laboració
song-role-performer = Intèrpret
song-role-remixer = Remescla
song-role-actor = Interpretació dramàtica
song-role-conductor = Direcció musical
song-role-orchestra = Orquestra
song-role-composer = Composició
song-role-lyricist = Lletra
song-role-writer = Autoria
song-role-arranger = Arranjaments
song-role-producer = Producció
song-role-co-producer = Coproducció
song-role-mixing-engineer = Enginyeria de mescla
song-role-mastering-engineer = Enginyeria de masterització
song-role-recording-engineer = Enginyeria de gravació
song-role-engineer = Enginyeria de so
song-role-publisher = Editorial
song-role-assistant-engineer = Assistència d'enginyeria
song-role-executive-producer = Producció executiva
song-role-vocalist = Veu
song-role-background-vocalist = Veus de suport
song-role-programmer = Programació
song-role-soloist = Solista
song-role-choir = Cor
song-role-chorus-master = Direcció del cor
song-role-concertmaster = Concertino
song-tempo = Tempo
song-language = Llengua
song-explicit = Explícit
song-local = Fitxer local
artist-about = Sobre l'artista
artist-about-fallback = Explora les cançons populars i les publicacions de l'artista.
artist-about-open = Ves a l'artista
song-copyright = © { $notice }
track-row-name = { $title }, de { $artists }

# tags
tags-edit-title = Edita les etiquetes
tags-sheet-song = Cançó
tags-sheet-album = Àlbum
tags-sheet-details = Detalls
tags-title = Títol
tags-artist = Artista
tags-artists = Artistes
tags-add-artist = Afegeix un artista
tags-remove-artist = Treu aquest artista
tags-track = Número de pista
tags-track-total = Nombre de pistes de la publicació
tags-disc = Número de disc
tags-disc-total = Nombre de discos de la publicació
tags-album = Àlbum
tags-album-artist = Artista de l'àlbum
tags-album-artists = Artistes de l'àlbum
tags-year = Any
tags-genre = Gènere
tags-composer = Compositor
tags-publisher = Editor
tags-isrc = ISRC
tags-comment = Comentari
tags-keep-dates = Conserva la data del fitxer

# Noves publicacions
releases-eyebrow = Dels artistes que segueixes
releases-checking = S'estan consultant { $done } de { $total } artistes
releases-filters = Tipus de publicació
releases-filter-albums = Àlbums
releases-filter-singles = Senzills i EP
releases-filter-compilations = Recopilacions
releases-filter-appears-on = Col·laboracions
releases-empty = No hi ha cap publicació dels artistes que segueixes en aquest període.
releases-no-artists = Segueix artistes per veure aquí les seves noves publicacions.
releases-filtered = No hi ha cap publicació dels tipus seleccionats.
releases-not-loaded = No s'han pogut carregar les noves publicacions.
releases-load-more = Carrega'n més
releases-this-week = Aquesta setmana
releases-last-week = La setmana passada
releases-month = { $month ->
    [1] Gener
    [2] Febrer
    [3] Març
    [4] Abril
    [5] Maig
    [6] Juny
    [7] Juliol
    [8] Agost
    [9] Setembre
    [10] Octubre
    [11] Novembre
   *[12] Desembre
}
releases-month-year = { releases-month } del { $year }
releases-unsupported = Aquest servei encara no admet les noves publicacions.
releases-guest = Les noves publicacions no estan disponibles en mode de convidat. Com que no has iniciat sessió, Tafla no pot saber quins artistes segueixes.
releases-offline = Torna a connectar-te per acabar de carregar les noves publicacions.
releases-incomplete = No s'han pogut carregar les publicacions d'alguns artistes.
statistics-title = Les teves estadístiques
statistics-periods = Període
statistics-period-week = Setmana
statistics-period-month = Mes
statistics-period-year = Any
statistics-period-all = Sempre
statistics-listened-week = Temps d'escolta aquesta setmana
statistics-listened-month = Temps d'escolta aquest mes
statistics-listened-year = Temps d'escolta aquest any
statistics-listened-all = Temps d'escolta total
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } més que a aquestes alçades { $period ->
    [week] de la setmana passada
    [month] del mes passat
   *[year] de l'any passat
}
statistics-less = { $time } menys que a aquestes alçades { $period ->
    [week] de la setmana passada
    [month] del mes passat
   *[year] de l'any passat
}
statistics-same = El mateix que a aquestes alçades { $period ->
    [week] de la setmana passada
    [month] del mes passat
   *[year] de l'any passat
}
statistics-plays = { $count ->
    [one] reproducció
   *[other] reproduccions
}
statistics-songs = { $count ->
    [one] cançó diferent
   *[other] cançons diferents
}
statistics-peak = Quan escoltes més música
statistics-chart-days = Temps d'escolta dia a dia
statistics-chart-months = Temps d'escolta mes a mes
statistics-chart-hours = Temps d'escolta per hora del dia
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artistes més reproduïts
statistics-top-songs = Cançons més reproduïdes
statistics-top-albums = Àlbums més reproduïts
statistics-empty = Encara no hi ha prou dades
statistics-empty-detail = Escolta unes quantes cançons i aquí apareixeran els teus artistes, cançons i àlbums preferits.
statistics-not-loaded = No s'han pogut carregar les estadístiques.
statistics-note = Es compta el que reprodueixes a Tafla i, en altres dispositius, només mentre Tafla està obert.
statistics-note-since = { statistics-note } Dades des del { $date }.
statistics-estimated = El temps d'escolta fins al { $date } és una estimació a partir de l'historial de reproducció.
statistics-earlier = Anterior
statistics-later = Posterior
statistics-listened = Temps d'escolta
statistics-listened-range = Temps d'escolta: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } més que { $period ->
    [week] la setmana
    [month] el mes
   *[year] l'any
} anterior
statistics-less-before = { $time } menys que { $period ->
    [week] la setmana
    [month] el mes
   *[year] l'any
} anterior
statistics-same-before = El mateix que { $period ->
    [week] la setmana
    [month] el mes
   *[year] l'any
} anterior
statistics-share = { $percent } % { $period ->
    [week] de tota la setmana
    [month] de tot el mes
    [year] de tot l'any
   *[all] de tot el que has escoltat
}
statistics-back = Torna a tot el període
statistics-back-hours = Torna a totes les hores
statistics-day-ahead = Aquest dia encara ha d'arribar
statistics-month-ahead = Aquest mes encara ha d'arribar
statistics-quiet = Aquí tot és silenci
statistics-quiet-day = Aquell dia no es va reproduir res.
statistics-quiet-then = Llavors no es va reproduir res.
statistics-quiet-hour = A aquesta hora no s'ha reproduït res.
statistics-quiet-yet = Encara no s'ha reproduït res. Posa música i apareixerà aquí.
statistics-open-history = Obre el teu historial de reproducció
statistics-show-songs = Mostra tota la classificació de cançons
statistics-open-day = Mostra aquell dia
statistics-order = Ordre
statistics-order-plays = Reproduccions
statistics-order-time = Temps
statistics-long-artists = Artistes que has escoltat més temps
statistics-long-songs = Cançons que has escoltat més temps
statistics-long-albums = Àlbums que has escoltat més temps
statistics-show-all = Mostra-ho tot ({ $count })
statistics-play-top = Reprodueix les { $count } primeres
statistics-save = Desa com a llista de reproducció
statistics-days = { $count ->
    [one] { $count } dia
   *[other] { $count } dies
}
statistics-streak = seguits amb música. El teu rècord: { $longest }
statistics-streak-record = seguits amb música. És el teu rècord!
statistics-streak-longest = seguits, la teva ratxa més llarga amb música
statistics-busiest = El dia que vas escoltar més música: { $time }
statistics-newcomers = { $count ->
    [one] artista que has escoltat per primera vegada
   *[other] artistes que has escoltat per primera vegada
}
song-fans = Fans
song-fans-boards = Classificació de fans
song-fans-top = Més escoltes
song-fans-first = Primers dies
song-fans-top-caption = Qui l'ha escoltada més
song-fans-first-caption = Qui la va escoltar més { $days ->
    [one] el primer dia
   *[other] els primers { $days } dies
}
song-fan-plays = { $count ->
    [one] { $shown } reproducció
   *[other] { $shown } reproduccions
}
