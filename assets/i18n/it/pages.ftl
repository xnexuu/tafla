members-title = Membri
members-empty = Avvia una Sessione o unisciti a una per vedere chi sta ascoltando con te
members-picked = Ha messo in coda il brano in riproduzione
members-listens-on = { $name }, in ascolto su { $service }

participants-title = Partecipanti
participants-open = Mostra partecipanti
participants-two = { $first } e { $second }
participants-more = { $first }, { $second } e altri { $others }
participants-you = { $name } (tu)
participants-creator = Ha creato la playlist
participants-contributor = Collabora
participants-viewer = Può ascoltare
participants-added = { $count ->
    [0] Nessun brano aggiunto
    [one] { $count } brano
   *[other] { $count } brani
}
participants-profile = Apri profilo
participants-incomplete = Qui può mancare chi non ha aggiunto nulla.
participants-open-in = Apri in { $service }
playlist-invite = Copia link di invito
playlist-leave = Esci dalla playlist

# login
login-restoring = Verifica della sessione salvata…
login-authorizing = In attesa dell'autorizzazione nel browser…
login-browser-confirmed = Accesso completato. Puoi tornare su Tafla.
login-signed-in = Connesso come { $name }
login-failed-title = Accesso non riuscito
login-window-title = Accedi a { $provider }
challenge-window-title = Dimostra a { $provider } che non sei un robot
login-problem-region = Spotify non apre sessioni dal paese in cui ti trovi. Accedi dal tuo paese di residenza o cambia il paese del tuo account Spotify.
login-problem-credentials = La sessione salvata per questo servizio non è più valida. Accedi di nuovo per continuare.
login-problem-password = Il server non ha accettato quel nome utente e quella password. Controllali e riprova.
login-problem-server = Tafla non è riuscita a connettersi a quel server. Controlla l'indirizzo e la porta, che il server sia in funzione e, per un indirizzo https, che il suo certificato sia attendibile.
login-problem-network = Tafla non è riuscita a raggiungere il servizio musicale. Controlla la connessione internet e riprova.
login-problem-blocked = Il servizio musicale sta rifiutando le connessioni dalla tua rete. Se usi una VPN, prova un altro server o disattivala.
login-problem-cancelled = L'accesso non è stato approvato nel browser oppure il tempo è scaduto. Ricomincia per completarlo.
login-problem-refused = Spotify ha rifiutato l'accesso. Attendi un momento e riprova.
login-problem-window = Impossibile aprire la finestra di accesso. Serve Microsoft Edge WebView2. Installa o aggiorna WebView2 dal sito di Microsoft oppure scegli di incollare i cookie manualmente.
login-problem-premium = Tafla trasmette tramite Spotify Premium, che questo account non ha. Accedi con un account Premium per continuare.
login-problem-subscription = Nessun abbonamento attivo su questo ID Apple.
login-subscription-check = Verifica Apple Music
login-sign-in = Accedi con { $provider }
login-connect-cookies = Incolla i cookie manualmente
login-cookie-open = Apri { $provider }
login-cookie-submit = Continua
login-cookie-hint = Incolla qui l'intestazione Cookie della richiesta
login-cookie-step-1 = Apri music.youtube.com e assicurati di aver effettuato l'accesso. Una finestra in incognito funziona meglio.
login-cookie-step-2 = Premi F12, apri la scheda Rete e ricarica la pagina.
login-cookie-step-3 = Seleziona una richiesta chiamata "browse" o "next".
login-cookie-step-4 = In Intestazioni, trova Cookie tra le intestazioni della richiesta, fai clic con il pulsante destro e copia il valore.
login-cookie-step-note = Assicurati di incollare l'intero valore, inclusi SAPISID e __Secure-3PAPISID.
login-cookie-header-title = Incolla i cookie di { $provider } per completare l'accesso
login-cookie-apple-step-3 = Seleziona una richiesta qualsiasi a { $site }.
login-cookie-apple-note = Assicurati di incollare l'intero valore, incluso { $cookie }.
login-cookie-named-title = Incolla il cookie di { $provider } per completare l'accesso
login-cookie-named-hint = Incolla qui il valore del cookie
login-cookie-named-step-1 = Apri { $site } e assicurati di aver effettuato l'accesso.
login-cookie-named-step-2 = Premi F12 e apri la scheda Archiviazione in Firefox, o la scheda Applicazione in Chrome.
login-cookie-named-step-3 = Espandi Cookie, seleziona { $site } e trova il cookie chiamato { $cookie }.
login-cookie-named-step-4 = Fai doppio clic sul suo valore e copialo.
login-cookie-named-note = Basta il solo valore di { $cookie }. Funziona anche un'intera intestazione Cookie copiata dalla scheda Rete.
login-guest-title = Modalità ospite
login-guest-use = Usa modalità ospite
login-device-code = Inserisci questo codice su { $url }
login-server-title = Connettiti al tuo server Subsonic
login-server-detail = Navidrome, Gonic o qualsiasi server OpenSubsonic.
login-subsonic-hint = Per Navidrome, Gonic e qualsiasi altro server OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Connettiti a Jellyfin
login-jellyfin-detail = Accedi con il tuo account Jellyfin.
login-quick-connect = Accedi con Quick Connect
login-username-hint = Nome utente
login-password-hint = Password
login-server-submit = Accedi
login-server-edit-title = Modifica server
login-password-keep = Lascia vuoto per mantenere la password attuale.
login-connection-name = Nome
login-connection-name-hint = Server di casa
login-account-title = Scegli un account
login-account-detail = Questa sessione ha effettuato l'accesso a più di un account Google. Scegli quello che Tafla deve usare.
login-profile-title = Scegli un profilo
login-profile-detail = Questo account ha più di un profilo. Scegli quello che Tafla deve usare.
login-server-pick-title = Scegli un server
login-server-pick-detail = Questo account Plex può usare più di un server. Scegli quello da cui Tafla deve riprodurre.
login-library-title = Scegli una libreria musicale
login-library-detail = Questo server ha più di una libreria musicale. Scegli quella che Tafla deve mostrare.
login-choose-title = Accedi a { $provider }
login-choose-detail = Scegli come accedere a { $provider }.
login-providers = Servizi musicali
login-welcome-title = Ti diamo il benvenuto in Tafla
login-welcome-detail = Puoi aggiungere altri servizi più tardi nelle Impostazioni.
login-headline = Tutta la tua musica
login-spotify-detail = Collega il tuo account Spotify Premium. L'accesso si apre nel browser, sulla pagina di Spotify.
login-connect-spotify = Collega Spotify
login-other-services = Altri servizi
login-or = o
login-offline-title = Offline
login-offline-use = Continua offline

# album and playlist pages

# playlist folder page
folder-empty = Questa cartella è vuota
folder-missing = Questa cartella non è più nella tua libreria

# artist page
artist-eyebrow = Artista
artist-monthly-listeners = { $count ->
    [one] { $value } ascoltatore mensile
   *[other] { $value } ascoltatori mensili
}
artist-followers = { $count ->
    [one] { $value } follower
   *[other] { $value } follower
}
artist-popular = Popolari
artist-popular-empty = Ancora nulla da riprodurre di questo artista
artist-favorite-songs = I tuoi brani preferiti
artist-favorite-songs-count = { $count ->
    [one] { $count } brano nei tuoi Preferiti
   *[other] { $count } brani nei tuoi Preferiti
}
artist-releases = Uscite
release-countdown-heading = Conto alla rovescia per l'uscita
release-countdown-left =
    Esce tra { $days ->
        [one] { $days } giorno
       *[other] { $days } giorni
    }, { $hours ->
        [one] { $hours } ora
       *[other] { $hours } ore
    }, { $minutes ->
        [one] { $minutes } minuto
       *[other] { $minutes } minuti
    } e { $seconds ->
        [one] { $seconds } secondo
       *[other] { $seconds } secondi
    }
release-countdown-days = { $count ->
        [one] Giorno
       *[other] Giorni
    }
release-countdown-hours = { $count ->
        [one] Ora
       *[other] Ore
    }
release-countdown-minutes = { $count ->
        [one] Minuto
       *[other] Minuti
    }
release-countdown-seconds = { $count ->
        [one] Secondo
       *[other] Secondi
    }
artist-filter-all = Tutti
artist-filter-singles = Singoli
artist-filter-eps = EP
artist-playlists = Playlist
artist-appears-on = Appare in
album-also-like = Potrebbe piacerti anche
album-more-by = Altro di { $artist }
album-similar-artists = Artisti simili
album-label = ℗ { $label }
album-disc = Disco { $number }
album-disc-work = Disco { $number } · { $work }
album-other-tracks = Altri brani

# user profile page
user-eyebrow = Profilo
user-followers = { $count ->
    [one] { $value } follower
   *[other] { $value } follower
}
user-following = { $count ->
    [one] { $value } seguito
   *[other] { $value } seguiti
}
user-follow = Segui
user-followed = Segui già
user-unfollow = Smetti di seguire
user-playlists = Playlist pubbliche
user-playlists-empty = Ancora nessuna playlist pubblica

# home page
home-greeting-morning = Buongiorno
home-greeting-afternoon = Buon pomeriggio
home-greeting-evening = Buonasera
home-quick-picks = Scelte rapide
home-quick-picks-empty = Metti Mi piace a qualche brano e lo troverai qui
home-recently-added = Aggiunti di recente
home-newest-releases = Nuove uscite
home-recently-played = Ascoltati di recente
home-suggested = Brani da scoprire
home-most-played = Più ascoltati
home-favorite-albums = Album preferiti
home-artists = Artisti
home-collection-albums = Album dalla tua collezione

# powerbar (quick search)
powerbar-title = Ricerca rapida
powerbar-open = Apri
powerbar-queue = Aggiungi alla coda
powerbar-song = Vai al brano
powerbar-mine = Nella tua libreria
powerbar-others = Su { $name }

# search page
search-placeholder = Cosa vuoi ascoltare?
search-browse = Sfoglia
search-submit = Cerca
search-open-link = Apri link in Tafla
search-recent = Ricerche recenti
search-forget = Rimuovi dalla cronologia
genre-empty = Nulla da mostrare qui
genre-featured = In evidenza
search-best-match = Miglior risultato
search-no-matches = Nessun risultato
search-results = Risultati
search-artists = Artisti
search-albums-playlists = Album e playlist
search-songs-stations = Brani e stazioni radio
search-services = Servizi in questi risultati
search-also-on = Anche su { $name }
search-plays-from = Riprodotto da { $name }
search-services-all = Tutti
search-service-count = { $name } · { $count }
search-service-asking = Ricerca su { $name }…
search-service-waiting = Ancora in ricerca…
search-service-found = { $name }: { $count ->
    [0] nessun risultato
    [one] { $count } risultato
   *[other] { $count } risultati
}
search-service-lost = Al momento { $name } non è raggiungibile. Premi per riprovare
search-service-checked = { $name } vuole assicurarsi che tu sia una persona. Premi per fare la verifica
search-tag = { $kind } ·
search-saved = { $count ->
    [one] { $count } brano in libreria
   *[other] { $count } brani in libreria
}

# song page
song-eyebrow = Brano
song-view-album = Mostra album
song-on-album = Nell'album { $album }
song-similar = Altri brani simili
song-waveform = Forma d'onda
song-yours = Tu e questo brano
song-yours-plays = { $count ->
    [one] Ascoltato una volta
   *[other] Ascoltato { $count } volte
}
song-yours-liked = Aggiunto ai Preferiti: { $date }
song-yours-playlists = { $count ->
    [one] In una tua playlist
   *[other] Nelle tue playlist
}
song-show-in-folder = Mostra nella cartella
song-album-artist = Artista album
song-streams-count = { $count ->
    [one] { $shown } riproduzione
   *[other] { $shown } riproduzioni
}
song-description = Descrizione
song-position = Posizione
song-label = Etichetta
song-credits = Crediti
song-performed-by = Interpretato da
song-credits-performance = Interpreti
song-credits-writing = Musica e testo
song-credits-production = Produzione e ingegneria del suono
song-credits-sources = Fonti
song-role-main-artist = Artista principale
song-role-featured-artist = Artista ospite
song-role-performer = Interprete
song-role-remixer = Remix
song-role-actor = Recitazione
song-role-conductor = Direzione d'orchestra
song-role-orchestra = Orchestra
song-role-composer = Composizione
song-role-lyricist = Testo
song-role-writer = Scrittura
song-role-arranger = Arrangiamento
song-role-producer = Produzione
song-role-co-producer = Coproduzione
song-role-mixing-engineer = Missaggio
song-role-mastering-engineer = Mastering
song-role-recording-engineer = Registrazione
song-role-engineer = Ingegneria del suono
song-role-publisher = Editore
song-role-assistant-engineer = Assistente di studio
song-role-executive-producer = Produzione esecutiva
song-role-vocalist = Voce
song-role-background-vocalist = Cori
song-role-programmer = Programmazione
song-role-soloist = Solista
song-role-choir = Coro
song-role-chorus-master = Direzione del coro
song-role-concertmaster = Violino di spalla
song-tempo = Tempo
song-language = Lingua
song-explicit = Esplicito
song-local = File locale
artist-about = Sull'artista
artist-about-fallback = Esplora i brani popolari e le uscite dell'artista.
artist-about-open = Vai all'artista
song-copyright = © { $notice }
track-row-name = { $title } di { $artists }

# tags
tags-edit-title = Modifica tag
tags-sheet-song = Brano
tags-sheet-album = Album
tags-sheet-details = Dettagli
tags-title = Titolo
tags-artist = Artista
tags-artists = Artisti
tags-add-artist = Aggiungi un artista
tags-remove-artist = Rimuovi questo artista
tags-track = Numero traccia
tags-track-total = Totale tracce
tags-disc = Numero disco
tags-disc-total = Totale dischi
tags-album = Album
tags-album-artist = Artista album
tags-album-artists = Artisti album
tags-year = Anno
tags-genre = Genere
tags-composer = Compositore
tags-publisher = Editore
tags-isrc = ISRC
tags-comment = Commento
tags-keep-dates = Mantieni data del file

# New releases
releases-eyebrow = Dagli artisti che segui
releases-checking = Artisti controllati: { $done } di { $total }
releases-filters = Tipi di uscite
releases-filter-albums = Album
releases-filter-singles = Singoli ed EP
releases-filter-compilations = Compilation
releases-filter-appears-on = Appare in
releases-empty = Nessuna uscita in questo periodo dagli artisti che segui.
releases-no-artists = Segui degli artisti per vedere qui le loro nuove uscite.
releases-filtered = Nessuna uscita di questi tipi.
releases-not-loaded = Impossibile caricare le nuove uscite.
releases-load-more = Carica altro
releases-this-week = Questa settimana
releases-last-week = La settimana scorsa
releases-month = { $month ->
    [1] Gennaio
    [2] Febbraio
    [3] Marzo
    [4] Aprile
    [5] Maggio
    [6] Giugno
    [7] Luglio
    [8] Agosto
    [9] Settembre
    [10] Ottobre
    [11] Novembre
   *[12] Dicembre
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Questo servizio non supporta ancora le Nuove uscite.
releases-guest = Le Nuove uscite non sono disponibili in modalità ospite. Senza un account connesso, Tafla non può vedere quali artisti segui.
releases-offline = Riconnettiti per completare il caricamento delle nuove uscite.
releases-incomplete = Impossibile caricare le uscite di alcuni artisti.

statistics-title = Le tue statistiche
statistics-periods = Periodo
statistics-period-week = Settimana
statistics-period-month = Mese
statistics-period-year = Anno
statistics-period-all = Da sempre
statistics-listened-week = Tempo di ascolto questa settimana
statistics-listened-month = Tempo di ascolto questo mese
statistics-listened-year = Tempo di ascolto quest'anno
statistics-listened-all = Tempo di ascolto totale
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } in più rispetto a questo punto { $period ->
    [week] della settimana scorsa
    [month] del mese scorso
   *[year] dell'anno scorso
}
statistics-less = { $time } in meno rispetto a questo punto { $period ->
    [week] della settimana scorsa
    [month] del mese scorso
   *[year] dell'anno scorso
}
statistics-same = Quanto a questo punto { $period ->
    [week] della settimana scorsa
    [month] del mese scorso
   *[year] dell'anno scorso
}
statistics-plays = { $count ->
    [one] riproduzione
   *[other] riproduzioni
}
statistics-songs = { $count ->
    [one] brano diverso
   *[other] brani diversi
}
statistics-peak = Quando ascolti di più
statistics-chart-days = Tempo di ascolto giorno per giorno
statistics-chart-months = Tempo di ascolto mese per mese
statistics-chart-hours = Tempo di ascolto per ora del giorno
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artisti più ascoltati
statistics-top-songs = Brani più ascoltati
statistics-top-albums = Album più ascoltati
statistics-empty = Ancora troppo poco per fare i conti
statistics-empty-detail = Ascolta qualche brano e qui appariranno i tuoi artisti, brani e album preferiti.
statistics-not-loaded = Impossibile caricare le statistiche.
statistics-note = Conta ciò che ascolti in Tafla e, sugli altri dispositivi, solo ciò che ascolti mentre Tafla è aperta.
statistics-note-since = { statistics-note } Inizio del conteggio: { $date }.
statistics-estimated = Fino a { $date } il tempo di ascolto è stimato in base alla tua cronologia.
statistics-earlier = Prima
statistics-later = Dopo
statistics-listened = Tempo di ascolto
statistics-listened-range = Tempo di ascolto: { $range }
statistics-day = { $weekday } { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } in più rispetto { $period ->
    [week] alla settimana
    [month] al mese
   *[year] all'anno
} precedente
statistics-less-before = { $time } in meno rispetto { $period ->
    [week] alla settimana
    [month] al mese
   *[year] all'anno
} precedente
statistics-same-before = Quanto { $period ->
    [week] la settimana
    [month] il mese
   *[year] l'anno
} precedente
statistics-share = { $percent }% { $period ->
    [week] dell'intera settimana
    [month] dell'intero mese
    [year] dell'intero anno
   *[all] di tutti i tuoi ascolti
}
statistics-back = Torna all'intero periodo
statistics-back-hours = Torna a tutte le ore
statistics-day-ahead = Questo giorno deve ancora arrivare
statistics-month-ahead = Questo mese deve ancora arrivare
statistics-quiet = Qui tutto tace
statistics-quiet-day = Quel giorno non hai ascoltato nulla.
statistics-quiet-then = In quel periodo non hai ascoltato nulla.
statistics-quiet-hour = A quest'ora non hai ascoltato nulla.
statistics-quiet-yet = Non hai ancora ascoltato nulla. Metti un po' di musica e apparirà qui.
statistics-open-history = Apre la cronologia di ascolto
statistics-show-songs = Mostra l'intera classifica dei brani
statistics-open-day = Mostra quel giorno
statistics-order = Ordine
statistics-order-plays = Riproduzioni
statistics-order-time = Tempo
statistics-long-artists = Artisti ascoltati più a lungo
statistics-long-songs = Brani ascoltati più a lungo
statistics-long-albums = Album ascoltati più a lungo
statistics-show-all = Mostra tutto ({ $count })
statistics-play-top = Riproduci la top { $count }
statistics-save = Salva come playlist
statistics-days = { $count ->
    [one] { $count } giorno
   *[other] { $count } giorni
}
statistics-streak = di fila con la musica, il tuo record è di { $longest }
statistics-streak-record = di fila con la musica, è il tuo record!
statistics-streak-longest = di fila con la musica, la tua serie più lunga
statistics-busiest = Quando hai ascoltato di più: { $time }
statistics-newcomers = { $count ->
    [one] artista che hai ascoltato per la prima volta
   *[other] artisti che hai ascoltato per la prima volta
}
song-fans = Fan
song-fans-boards = Classifica dei fan
song-fans-top = Top
song-fans-first = Primi
song-fans-top-caption = Chi l'ha ascoltato di più
song-fans-first-caption = Chi l'ha ascoltato di più { $days ->
    [one] nel primo giorno
   *[other] nei primi { $days } giorni
}
song-fan-plays = { $count ->
    [one] { $shown } riproduzione
   *[other] { $shown } riproduzioni
}
