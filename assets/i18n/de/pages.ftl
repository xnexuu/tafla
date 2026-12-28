members-title = Mitglieder
members-empty = Starte eine Session oder tritt einer bei, um zu sehen, wer mit dir hört
members-picked = Hat den laufenden Song eingereiht
members-listens-on = { $name }, hört über { $service }
participants-title = Beteiligte
participants-open = Beteiligte anzeigen
participants-two = { $first } und { $second }
participants-more = { $first }, { $second } und { $others } weitere
participants-you = { $name } (Du)
participants-creator = Ersteller
participants-contributor = Wirkt mit
participants-viewer = Kann anhören
participants-added = { $count ->
    [0] Keine Songs hinzugefügt
    [one] { $count } Song
   *[other] { $count } Songs
}
participants-profile = Profil öffnen
participants-incomplete = Wer noch nichts hinzugefügt hat, fehlt hier vielleicht.
participants-open-in = In { $service } öffnen
playlist-invite = Einladungslink kopieren
playlist-leave = Playlist verlassen

# login
login-restoring = Gespeicherte Sitzung wird geprüft…
login-authorizing = Warten auf die Bestätigung im Browser…
login-browser-confirmed = Anmeldung abgeschlossen. Du kannst zu Tafla zurückkehren.
login-signed-in = Angemeldet als { $name }
login-failed-title = Anmeldung fehlgeschlagen
login-window-title = Bei { $provider } anmelden
challenge-window-title = Zeig { $provider }, dass du kein Roboter bist
login-problem-region = Spotify öffnet keine Sitzung aus dem Land, in dem du dich befindest. Melde dich aus deinem Heimatland an oder ändere das Land in deinem Spotify-Konto.
login-problem-credentials = Deine gespeicherte Sitzung für diesen Dienst ist nicht mehr gültig. Melde dich erneut an, um fortzufahren.
login-problem-password = Der Server hat diesen Benutzernamen und dieses Passwort nicht akzeptiert. Prüfe sie und versuche es erneut.
login-problem-server = Tafla konnte keine Verbindung zu diesem Server herstellen. Prüfe Adresse und Port, ob der Server läuft und bei einer https-Adresse, ob seinem Zertifikat vertraut wird.
login-problem-network = Tafla konnte den Musikdienst nicht erreichen. Prüfe deine Internetverbindung und versuche es erneut.
login-problem-blocked = Der Musikdienst lehnt Verbindungen aus deinem Netzwerk ab. Wenn du ein VPN nutzt, versuche einen anderen Server oder schalte es aus.
login-problem-cancelled = Die Anmeldung wurde im Browser nicht bestätigt oder die Zeit ist abgelaufen. Fang noch einmal an, um sie abzuschließen.
login-problem-refused = Spotify hat die Anmeldung abgelehnt. Warte einen Moment und versuche es erneut.
login-problem-window = Das Anmeldefenster konnte nicht geöffnet werden. Es braucht Microsoft Edge WebView2. Installiere oder aktualisiere WebView2 über die Website von Microsoft oder füge die Cookies manuell ein.
login-problem-premium = Tafla streamt über Spotify Premium, und dieses Konto hat es nicht. Melde dich mit einem Premium-Konto an, um fortzufahren.
login-problem-subscription = Diese Apple-ID hat kein aktives Abo.
login-subscription-check = Apple Music prüfen
login-sign-in = Mit { $provider } anmelden
login-connect-cookies = Cookies manuell einfügen
login-cookie-open = { $provider } öffnen
login-cookie-submit = Weiter
login-cookie-hint = Füge hier den Cookie-Request-Header ein
login-cookie-step-1 = Öffne music.youtube.com und stelle sicher, dass du angemeldet bist. Am besten funktioniert ein Inkognitofenster.
login-cookie-step-2 = Drücke F12, öffne den Tab „Netzwerkanalyse“ und lade die Seite neu.
login-cookie-step-3 = Wähle eine Anfrage namens „browse“ oder „next“.
login-cookie-step-4 = Suche unter „Kopfzeilen“ bei den Anfrage-Headern den Eintrag „Cookie“, klicke ihn mit der rechten Maustaste an und kopiere seinen Wert.
login-cookie-step-note = Füge unbedingt den ganzen Wert ein, einschließlich SAPISID und __Secure-3PAPISID.
login-cookie-header-title = Füge deine { $provider }-Cookies ein, um die Anmeldung abzuschließen
login-cookie-apple-step-3 = Wähle eine beliebige Anfrage an { $site }.
login-cookie-apple-note = Füge unbedingt den ganzen Wert ein, einschließlich { $cookie }.
login-cookie-named-title = Füge dein { $provider }-Cookie ein, um die Anmeldung abzuschließen
login-cookie-named-hint = Cookie-Wert hier einfügen
login-cookie-named-step-1 = Öffne { $site } und stelle sicher, dass du angemeldet bist.
login-cookie-named-step-2 = Drücke F12 und öffne in Firefox den Tab „Web-Speicher“ oder in Chrome den Tab „Anwendung“.
login-cookie-named-step-3 = Klappe „Cookies“ auf, wähle { $site } und suche das Cookie namens { $cookie }.
login-cookie-named-step-4 = Doppelklicke auf seinen Wert und kopiere ihn.
login-cookie-named-note = Der Wert von { $cookie } allein genügt. Ein ganzer Cookie-Header aus dem Netzwerk-Tab funktioniert auch.
login-guest-title = Gastmodus
login-guest-use = Gastmodus verwenden
login-device-code = Gib diesen Code auf { $url } ein
login-server-title = Mit deinem Subsonic-Server verbinden
login-server-detail = Navidrome, Gonic oder ein anderer OpenSubsonic-Server.
login-subsonic-hint = Für Navidrome, Gonic und jeden anderen OpenSubsonic-Server.
login-server-hint = https://music.example.com
login-jellyfin-title = Mit Jellyfin verbinden
login-jellyfin-detail = Melde dich mit deinem Jellyfin-Konto an.
login-quick-connect = Mit Quick Connect anmelden
login-username-hint = Benutzername
login-password-hint = Passwort
login-server-submit = Anmelden
login-server-edit-title = Server bearbeiten
login-password-keep = Leer lassen, um das aktuelle Passwort zu behalten.
login-connection-name = Name
login-connection-name-hint = Heimserver
login-account-title = Konto auswählen
login-account-detail = Diese Sitzung ist bei mehreren Google-Konten angemeldet. Wähle das Konto, das Tafla verwenden soll.
login-profile-title = Profil auswählen
login-profile-detail = Dieses Konto hat mehrere Profile. Wähle das, das Tafla verwenden soll.
login-server-pick-title = Server auswählen
login-server-pick-detail = Dieses Plex-Konto kann mehrere Server nutzen. Wähle den, von dem Tafla abspielen soll.
login-library-title = Musikbibliothek auswählen
login-library-detail = Dieser Server hat mehrere Musikbibliotheken. Wähle die, die Tafla anzeigen soll.
login-choose-title = Bei { $provider } anmelden
login-choose-detail = Wähle, wie du dich bei { $provider } anmeldest.
login-providers = Musikdienste
login-welcome-title = Willkommen bei Tafla
login-welcome-detail = Weitere Dienste kannst du später in den Einstellungen hinzufügen.
login-headline = Deine ganze Musik
login-spotify-detail = Verbinde dein Spotify-Premium-Konto. Die Anmeldung öffnet sich in deinem Browser, auf der Seite von Spotify.
login-connect-spotify = Spotify verbinden
login-other-services = Andere Dienste
login-or = oder
login-offline-title = Offline
login-offline-use = Offline fortfahren

# playlist folder page
folder-empty = Dieser Ordner ist leer
folder-missing = Dieser Ordner ist nicht mehr in deiner Bibliothek

# album and playlist pages

# artist page
artist-eyebrow = Künstler
artist-monthly-listeners = { $count ->
    [one] { $value } monatlicher Hörer
   *[other] { $value } monatliche Hörer
}
artist-followers = { $count ->
    [one] { $value } Follower
   *[other] { $value } Follower
}
artist-popular = Beliebt
artist-popular-empty = Von diesem Künstler gibt es noch nichts zum Abspielen
artist-favorite-songs = Deine Lieblingssongs
artist-favorite-songs-count = { $count ->
    [one] { $count } Song in deinen Favoriten
   *[other] { $count } Songs in deinen Favoriten
}
artist-releases = Veröffentlichungen
release-countdown-heading = Countdown zur Veröffentlichung
release-countdown-left =
    Erscheint in { $days ->
        [one] { $days } Tag
       *[other] { $days } Tagen
    }, { $hours ->
        [one] { $hours } Stunde
       *[other] { $hours } Stunden
    }, { $minutes ->
        [one] { $minutes } Minute
       *[other] { $minutes } Minuten
    } und { $seconds ->
        [one] { $seconds } Sekunde
       *[other] { $seconds } Sekunden
    }
release-countdown-days = { $count ->
        [one] Tag
       *[other] Tage
    }
release-countdown-hours = { $count ->
        [one] Stunde
       *[other] Stunden
    }
release-countdown-minutes = { $count ->
        [one] Minute
       *[other] Minuten
    }
release-countdown-seconds = { $count ->
        [one] Sekunde
       *[other] Sekunden
    }
artist-filter-all = Alle
artist-filter-singles = Singles
artist-filter-eps = EPs
artist-playlists = Playlists
artist-appears-on = Enthalten auf
album-also-like = Das könnte dir auch gefallen
album-more-by = Mehr von { $artist }
album-similar-artists = Ähnliche Künstler
album-label = ℗ { $label }
album-disc = CD { $number }
album-disc-work = CD { $number } · { $work }
album-other-tracks = Weitere Titel

# user profile page
user-eyebrow = Profil
user-followers = { $count ->
    [one] { $value } Follower
   *[other] { $value } Follower
}
user-following = { $count ->
   *[other] Folgt { $value }
}
user-follow = Folgen
user-followed = Folge ich
user-unfollow = Nicht mehr folgen
user-playlists = Öffentliche Playlists
user-playlists-empty = Noch keine öffentlichen Playlists
home-greeting-morning = Guten Morgen
home-greeting-afternoon = Guten Tag
home-greeting-evening = Guten Abend

# home page
home-quick-picks = Schnellauswahl
home-quick-picks-empty = Markiere ein paar Songs als Favoriten, dann erscheinen sie hier
home-recently-added = Kürzlich hinzugefügt
home-newest-releases = Neueste Veröffentlichungen
home-recently-played = Kürzlich gespielt
home-suggested = Songs zum Entdecken
home-most-played = Meistgespielt
home-favorite-albums = Lieblingsalben
home-artists = Künstler
home-collection-albums = Alben aus deiner Sammlung

# powerbar (quick search)
powerbar-title = Schnellsuche
powerbar-open = Öffnen
powerbar-queue = Zur Warteschlange hinzufügen
powerbar-song = Zum Song
powerbar-mine = In deiner Bibliothek
powerbar-others = Bei { $name }

# search page
search-placeholder = Was möchtest du hören?
search-browse = Entdecken
search-submit = Suchen
search-open-link = Link in Tafla öffnen
search-recent = Letzte Suchen
search-forget = Aus dem Verlauf entfernen
genre-empty = Hier gibt es noch nichts zu sehen
genre-featured = Im Fokus
search-best-match = Beste Übereinstimmung
search-no-matches = Keine Treffer
search-results = Ergebnisse
search-artists = Künstler
search-albums-playlists = Alben & Playlists
search-songs-stations = Songs & Radiosender
search-services = Dienste in diesen Ergebnissen
search-also-on = Auch bei { $name }
search-plays-from = Läuft von { $name }
search-services-all = Alle
search-service-count = { $name } · { $count }
search-service-asking = { $name } wird durchsucht …
search-service-waiting = Suche läuft noch …
search-service-found = { $name }: { $count ->
    [0] nichts gefunden
    [one] { $count } Ergebnis
   *[other] { $count } Ergebnisse
}
search-service-lost = { $name } ist gerade nicht erreichbar. Klicke, um es erneut zu versuchen
search-service-checked = { $name } möchte sichergehen, dass du ein Mensch bist. Klicke für die Prüfung
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } Song in der Bibliothek
       *[other] { $count } Songs in der Bibliothek
    }

# song page
song-eyebrow = Song
song-view-album = Album anzeigen
song-on-album = Auf { $album }
song-similar = Ähnliche Songs
song-waveform = Wellenform
song-yours = Bei dir
song-yours-plays = { $count ->
    [one] Einmal gespielt
   *[other] { $count }-mal gespielt
}
song-yours-liked = Favorisiert: { $date }
song-yours-playlists = { $count ->
    [one] In deiner Playlist
   *[other] In deinen Playlists
}
song-show-in-folder = Im Ordner anzeigen
song-album-artist = Album-Künstler
song-streams-count = { $count ->
    [one] { $shown } Stream
   *[other] { $shown } Streams
}
song-description = Beschreibung
song-position = Position
song-label = Label
song-credits = Mitwirkende
song-performed-by = Interpretiert von
song-credits-performance = Interpreten
song-credits-writing = Komposition & Text
song-credits-production = Produktion & Tontechnik
song-credits-sources = Quellen
song-role-main-artist = Hauptkünstler
song-role-featured-artist = Gastkünstler
song-role-performer = Interpret
song-role-remixer = Remix
song-role-actor = Schauspiel
song-role-conductor = Dirigat
song-role-orchestra = Orchester
song-role-composer = Komposition
song-role-lyricist = Text
song-role-writer = Songwriting
song-role-arranger = Arrangement
song-role-producer = Produktion
song-role-co-producer = Koproduktion
song-role-mixing-engineer = Mix
song-role-mastering-engineer = Mastering
song-role-recording-engineer = Aufnahme
song-role-engineer = Tontechnik
song-role-publisher = Musikverlag
song-role-assistant-engineer = Tonassistenz
song-role-executive-producer = Ausführende Produktion
song-role-vocalist = Gesang
song-role-background-vocalist = Hintergrundgesang
song-role-programmer = Programmierung
song-role-soloist = Solo
song-role-choir = Chor
song-role-chorus-master = Chorleitung
song-role-concertmaster = Konzertmeister
song-tempo = Tempo
song-language = Sprache
song-explicit = Explizit
song-local = Lokale Datei
artist-about = Über den Künstler
artist-about-fallback = Entdecke die beliebten Songs und Veröffentlichungen des Künstlers.
artist-about-open = Zum Künstler
song-copyright = © { $notice }
track-row-name = { $title } von { $artists }

# tags
tags-edit-title = Tags bearbeiten
tags-sheet-song = Titel
tags-sheet-album = Album
tags-sheet-details = Details
tags-title = Titel
tags-artist = Künstler
tags-artists = Künstler
tags-add-artist = Künstler hinzufügen
tags-remove-artist = Diesen Künstler entfernen
tags-track = Titelnummer
tags-track-total = Titel auf dem Release
tags-disc = CD-Nummer
tags-disc-total = CDs im Release
tags-album = Album
tags-album-artist = Album-Künstler
tags-album-artists = Album-Künstler
tags-year = Jahr
tags-genre = Genre
tags-composer = Komponist
tags-publisher = Label
tags-isrc = ISRC
tags-comment = Kommentar
tags-keep-dates = Dateidatum beibehalten

# New releases
releases-eyebrow = Von Künstlern, denen du folgst
releases-checking = Prüfe { $done } von { $total } Künstlern
releases-filters = Veröffentlichungsarten
releases-filter-albums = Alben
releases-filter-singles = Singles und EPs
releases-filter-compilations = Kompilationen
releases-filter-appears-on = Enthalten auf
releases-empty = Keine Veröffentlichungen deiner Künstler in diesem Zeitraum.
releases-no-artists = Folge Künstlern, um ihre Neuerscheinungen hier zu sehen.
releases-filtered = Keine Veröffentlichungen dieser Arten.
releases-not-loaded = Die Neuerscheinungen konnten nicht geladen werden.
releases-load-more = Mehr laden
releases-this-week = Diese Woche
releases-last-week = Letzte Woche
releases-month = { $month ->
    [1] Januar
    [2] Februar
    [3] März
    [4] April
    [5] Mai
    [6] Juni
    [7] Juli
    [8] August
    [9] September
    [10] Oktober
    [11] November
   *[12] Dezember
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Dieser Dienst unterstützt Neuerscheinungen noch nicht.
releases-guest = Neuerscheinungen gibt es im Gastmodus nicht. Ohne angemeldetes Konto sieht Tafla nicht, welchen Künstlern du folgst.
releases-offline = Verbinde dich wieder, um die Neuerscheinungen fertig zu laden.
releases-incomplete = Die Veröffentlichungen einiger Künstler konnten nicht geladen werden.
statistics-title = Deine Statistik
statistics-periods = Zeitraum
statistics-period-week = Woche
statistics-period-month = Monat
statistics-period-year = Jahr
statistics-period-all = Gesamt
statistics-listened-week = Hörzeit diese Woche
statistics-listened-month = Hörzeit diesen Monat
statistics-listened-year = Hörzeit dieses Jahr
statistics-listened-all = Gesamte Hörzeit
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } mehr als { $period ->
        [week] letzte Woche
        [month] letzten Monat
       *[year] letztes Jahr
    } um diese Zeit
statistics-less = { $time } weniger als { $period ->
        [week] letzte Woche
        [month] letzten Monat
       *[year] letztes Jahr
    } um diese Zeit
statistics-same = So viel wie { $period ->
        [week] letzte Woche
        [month] letzten Monat
       *[year] letztes Jahr
    } um diese Zeit
statistics-plays = { $count ->
    [one] Wiedergabe
   *[other] Wiedergaben
}
statistics-songs = { $count ->
    [one] Song
   *[other] verschiedene Songs
}
statistics-peak = Dann hörst du am meisten
statistics-chart-days = Hörzeit Tag für Tag
statistics-chart-months = Hörzeit Monat für Monat
statistics-chart-hours = Hörzeit nach Tageszeit
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Meistgespielte Künstler
statistics-top-songs = Meistgespielte Songs
statistics-top-albums = Meistgespielte Alben
statistics-empty = Noch zu wenig zum Auswerten
statistics-empty-detail = Hör ein paar Songs, dann erscheinen hier deine Lieblingskünstler, -songs und -alben.
statistics-not-loaded = Die Statistik konnte nicht geladen werden.
statistics-note = Gezählt wird, was du in Tafla abspielst. Andere Geräte zählen nur, solange Tafla geöffnet ist.
statistics-note-since = { statistics-note } Gezählt seit { $date }.
statistics-estimated = Die Hörzeit bis { $date } ist aus deinem Wiedergabeverlauf geschätzt.
statistics-earlier = Früher
statistics-later = Später
statistics-listened = Hörzeit
statistics-listened-range = Hörzeit: { $range }
statistics-day = { $weekday }, { $day }. { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }.–{ $to }. { $month }
statistics-range-months = { $from }. { $first } – { $to }. { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } mehr als { $period ->
    [week] in der Woche
    [month] im Monat
   *[year] im Jahr
} davor
statistics-less-before = { $time } weniger als { $period ->
    [week] in der Woche
    [month] im Monat
   *[year] im Jahr
} davor
statistics-same-before = So viel wie { $period ->
    [week] in der Woche
    [month] im Monat
   *[year] im Jahr
} davor
statistics-share = { $percent } % { $period ->
    [week] der ganzen Woche
    [month] des ganzen Monats
    [year] des ganzen Jahres
   *[all] deiner gesamten Hörzeit
}
statistics-back = Zurück zum ganzen Zeitraum
statistics-back-hours = Zurück zu allen Stunden
statistics-day-ahead = Dieser Tag kommt erst noch
statistics-month-ahead = Dieser Monat kommt erst noch
statistics-quiet = Hier ist alles still
statistics-quiet-day = An diesem Tag lief nichts.
statistics-quiet-then = Damals lief nichts.
statistics-quiet-hour = Zu dieser Stunde lief nichts.
statistics-quiet-yet = Bisher lief noch nichts. Spiele etwas ab, dann erscheint es hier.
statistics-open-history = Öffnet deinen Wiedergabeverlauf
statistics-show-songs = Zeigt die ganze Song-Rangliste
statistics-open-day = Zeigt diesen Tag
statistics-order = Reihenfolge
statistics-order-plays = Wiedergaben
statistics-order-time = Zeit
statistics-long-artists = Künstler mit der längsten Hörzeit
statistics-long-songs = Songs mit der längsten Hörzeit
statistics-long-albums = Alben mit der längsten Hörzeit
statistics-show-all = Alle anzeigen ({ $count })
statistics-play-top = Top { $count } spielen
statistics-save = Als Playlist speichern
statistics-days = { $count ->
    [one] { $count } Tag
   *[other] { $count } Tage
}
statistics-streak = in Folge mit Musik, dein Rekord: { $longest }
statistics-streak-record = in Folge mit Musik, das ist dein Rekord!
statistics-streak-longest = in Folge, deine längste Serie mit Musik
statistics-busiest = Da hast du am meisten gehört: { $time }
statistics-newcomers = { $count ->
    [one] Künstler zum ersten Mal gehört
   *[other] Künstler zum ersten Mal gehört
}
song-fans = Fans
song-fans-boards = Fan-Rangliste
song-fans-top = Top
song-fans-first = Erste
song-fans-top-caption = Haben den Song am meisten gespielt
song-fans-first-caption = Haben den Song { $days ->
        [one] am ersten Tag
       *[other] in den ersten { $days } Tagen
    } am meisten gespielt
song-fan-plays = { $count ->
    [one] { $shown } Wiedergabe
   *[other] { $shown } Wiedergaben
}
