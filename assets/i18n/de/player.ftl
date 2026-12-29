# queue panel
queue-title = Warteschlange
queue-history = Verlauf
queue-now-playing = Läuft gerade
playing-open-lyrics = Songtext öffnen
lyrics-centre = Songtext in der Mitte
lyrics-centre-leave = Zurück zum Cover
friends-title = Freundesaktivität
friends-now = Jetzt
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Du, { $name }: { $title }, { $artists }
friends-you = Du
friends-loading = Freundesaktivität wird geladen…
friends-empty = Gerade ist niemand aktiv
friends-empty-detail = Die Leute, denen du folgst, erscheinen hier, sobald sie teilen, was sie hören.
friends-failed = Die Freundesaktivität konnte nicht geladen werden
friends-failed-detail = Dein Musikdienst bietet sie inoffiziell an, daher klappt es vielleicht nicht immer.
queue-from = Aus
queue-from-radio = { $name }-Radio
queue-next-in-queue = Als Nächstes in der Warteschlange
queue-up-next = Als Nächstes
queue-reset = Zurücksetzen
queue-clear = Leeren
queue-save = Als Playlist speichern
player-add-to-playlist = Zur Playlist hinzufügen
queue-added-by = Hinzugefügt von { $name }
queue-empty = Deine Warteschlange ist leer
queue-similar = Ähnliche Titel
queue-radio = Ähnliche Titel automatisch abspielen
queue-recommended = Von Smart Shuffle empfohlen
queue-return-playing = Zurück zur Wiedergabe
queue-peek-next = Als Nächstes
queue-peek-open = Warteschlange öffnen

# player bar
player-nothing-playing = Nichts wird abgespielt
player-shuffle = Zufallswiedergabe
player-shuffle-on = Zufallswiedergabe an
player-shuffle-smart = Smart Shuffle
player-repeat = Wiederholen
player-repeat-all = Alle wiederholen
player-repeat-one = Titel wiederholen
player-mute = Stummschalten
player-unmute = Ton einschalten
player-previous = Vorheriger Titel
player-next = Nächster Titel
player-previous-station = Vorheriger Sender
player-next-station = Nächster Sender
player-fullscreen = Läuft gerade
player-fullscreen-leave = „Läuft gerade“ verlassen
player-time-left = -{ $time }
player-time-left-spoken = Noch { $time }
devices-this-computer = Dieser Computer
devices-connecting = Wird verbunden…
player-away = Wiedergabe auf { $device }
player-away-connecting = Wird mit { $device } verbunden…
player-away-here = Hier abspielen
devices-jam-join = Einer Jam beitreten…
devices-jam-join-title = Einer Jam beitreten
devices-jam-join-detail = Füge den Link ein, den dir jemand geschickt hat
devices-jam-link-hint = Jam-Link
devices-jam-start = Jam starten
devices-jam-copy = Jam-Link kopieren
devices-jam-code-menu = QR-Code anzeigen
devices-jam-code-title = Scannen, um der Jam von { $host } beizutreten
devices-jam-code-title-anonymous = Scannen, um der Jam beizutreten
devices-jam-code-close = Schließen
devices-jam-leave = Jam verlassen
devices-jam-end = Jam beenden
devices-jam-host = Host
devices-jam-you = Du
devices-jam-remove = Entfernen
devices-jam-people = { $count ->
    [one] { $count } Person in dieser Jam
   *[other] { $count } Personen in dieser Jam
    }
devices-jam-remove-member = { $name } entfernen
devices-jam-invite-title = Der Jam von { $host } beitreten?
devices-jam-invite-title-anonymous = Dieser Jam beitreten?
devices-jam-invite-detail = { $count ->
    [one] { $count } Person ist schon in dieser Jam.
   *[other] { $count } Personen sind schon in dieser Jam.
}
devices-jam-invite-join = Beitreten
player-sessions = Sessions
devices-spotify-jams = Spotify Jams
devices-session-start = Session starten
devices-session-join = Einer Session beitreten…
devices-session-join-title = Einer Session beitreten
devices-session-join-detail = Gib den Code ein, den dir jemand geschickt hat
devices-session-join-confirm = Beitreten
player-session-looking = { $name } wird bei deinem Dienst gesucht
player-session-held = Warten, bis { $name } in der Session vorbei ist
devices-session-code = Session-Code
devices-session-code-menu = Session-Code anzeigen
devices-session-code-title = Dein Session-Code
devices-session-code-detail = Alle, die bei { $provider } angemeldet sind, können mit diesem Code beitreten
devices-session-code-detail-any = Mit diesem Code können alle beitreten, egal über welchen Dienst sie hören
devices-session-code-close = Fertig
devices-session-copy = Code kopieren
devices-session-leave = Session verlassen
devices-session-end = Session beenden
devices-session-reconnecting = Verbindung wird wiederhergestellt…
devices-session-people = { $count ->
    [one] { $count } Person in dieser Session
   *[other] { $count } Personen in dieser Session
    }
fullscreen-artwork = Cover
fullscreen-lyrics-beside = Cover und Songtext
fullscreen-panels = Ansichten von „Läuft gerade“

# play button
play-pause = Pause
play-stop = Stoppen
play-resume = Fortsetzen
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Anderer Codec

# comments
comments-title = Kommentare
comments-nothing = Spiele etwas ab, um zu lesen, was andere dazu sagen
comments-unsupported = Der Dienst dieses Songs hat keine Kommentare
comments-failed = Die Kommentare konnten nicht geladen werden
comments-empty = Diesen Song hat noch niemand kommentiert
comments-closed = Für diesen Song sind Kommentare ausgeschaltet
comments-loading = Weitere Kommentare werden geladen…
comments-row = { $name }: { $text }
comments-row-at = { $name } bei { $time }: { $text }
comments-play-from = Ab { $time } abspielen
comments-reply = Antworten
comments-delete = Löschen
comments-artist = Künstler
comments-liked-by = Gefällt { $name }
comments-replies = { $count ->
    [one] { $count } Antwort
   *[other] { $count } Antworten
}
comments-replies-hide = Antworten ausblenden
comments-replies-more = Mehr Antworten
comments-read-more = Mehr lesen
comments-loading-replies = Antworten werden geladen…
comments-like = Liken
comments-unlike = Like entfernen
comments-likes = { $count ->
    [one] { $count } Like
   *[other] { $count } Likes
}
comments-count = { $count ->
    [one] { $count } Kommentar
   *[other] { $count } Kommentare
}
comments-reposts = { $count ->
    [one] { $count } Repost
   *[other] { $count } Reposts
}
comments-repost = Reposten
comments-unrepost = Repost entfernen
comments-count-thousands = { $value } Tsd.
comments-count-millions = { $value } Mio.
comments-write-hint = Kommentar schreiben
comments-reply-hint = Antwort schreiben
comments-replying = Antwort an { $name }
comments-reply-cancel = Antwort abbrechen
comments-send = Senden
comments-post-failed = Der Kommentar konnte nicht gesendet werden
comments-age-minutes = { $count ->
    [one] Vor einer Minute
   *[other] Vor { $count } Minuten
}
comments-age-hours = { $count ->
    [one] Vor einer Stunde
   *[other] Vor { $count } Stunden
}
comments-age-days = { $count ->
    [one] Vor einem Tag
   *[other] Vor { $count } Tagen
}
comments-age-weeks = { $count ->
    [one] Vor einer Woche
   *[other] Vor { $count } Wochen
}
comments-age-months = { $count ->
    [one] Vor einem Monat
   *[other] Vor { $count } Monaten
}
comments-age-years = { $count ->
    [one] Vor einem Jahr
   *[other] Vor { $count } Jahren
}

# lyrics
lyrics-title = Songtext
lyrics-idle = Spiele etwas ab, um den Songtext zu sehen
lyrics-loading = Songtext wird gesucht…
lyrics-missing = Kein Songtext gefunden, sorry!
lyrics-instrumental = Dieser Titel ist instrumental
lyrics-failed = Der Songtext-Dienst war nicht erreichbar
lyrics-follow = Dem Song wieder folgen
lyrics-copy = Songtext kopieren
lyrics-source = Songtext von { $source }
lyrics-source-local = Songtext aus der lokalen Datei
lyrics-writers = Geschrieben von { $writers }
lyrics-submitter = Eingereicht von { $name }
lyrics-instrumental-break = Instrumentalteil
lyrics-translate = Songtext übersetzen
lyrics-pack-fetching = { $language } wird geladen…
lyrics-pack-fetching-size = { $language } wird geladen, { $size } MB…
lyrics-pack-failed = { $language } konnte nicht geladen werden
lyrics-pack-no-room = Zu wenig Speicherplatz für { $language }
lyrics-pack-stop = Download abbrechen
lyrics-translating = Wird übersetzt…
lyrics-translating-stop = Stoppen und auf diesem Computer übersetzen
lyrics-translate-again = Noch einmal übersetzen
lyrics-large-wrong-key = OpenRouter akzeptiert den Schlüssel nicht, daher übersetzt dieser Computer
lyrics-large-no-credits = Das Guthaben bei OpenRouter ist aufgebraucht, daher übersetzt dieser Computer
lyrics-large-limit = Das Limit bei OpenRouter ist erreicht, daher übersetzt vorerst dieser Computer
lyrics-large-busy = Das Modell ist ausgelastet, daher übersetzt dieser Computer
lyrics-large-slow = Das Modell hat zu lange gebraucht, daher übersetzt dieser Computer
lyrics-large-offline = OpenRouter ist nicht erreichbar, daher übersetzt dieser Computer
lyrics-large-refused = Das Modell hat diesen Songtext abgelehnt, daher übersetzt dieser Computer
lyrics-large-privacy = Die Datenschutzeinstellungen bei OpenRouter schließen dieses Modell aus, daher übersetzt dieser Computer
lyrics-large-muddled = Die Antwort des Modells ergab keinen Sinn, daher übersetzt dieser Computer
lyrics-large-gone = Das gewählte Modell gibt es nicht mehr, daher übersetzt dieser Computer. Wähle in den Einstellungen ein anderes.
likers-one = Gefällt { $first }
likers-two = Gefällt { $first } und { $second }
likers-more = Gefällt { $first }, { $second } und { $others ->
    [one] einer weiteren Person, der du folgst
   *[other] { $others } weiteren, denen du folgst
}
mini-player-title = Tafla Mini-Player
mini-player-new = Mini-Player öffnen
mini-player-main = Hauptfenster anzeigen

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }
player-apple-title = Fernsteuerung für Apple Music
player-apple-waiting = Warten auf die Wiedergabe. Starte sie in Apple Music.
player-apple-connected = Verbunden
player-apple-unavailable = Windows antwortet nicht. Neuer Versuch…
player-apple-disconnect = Fernsteuerung für Apple Music ausblenden
phone-connected = Verbunden
phone-connecting = Wird verbunden…
phone-lost = Verbindung verloren
phone-retry = Erneut versuchen
phone-unpaired = Dieses Handy ist nicht gekoppelt
phone-unpaired-detail = Scanne den Code in den Einstellungen von Tafla auf deinem Computer.
phone-nothing = Nichts wird abgespielt
phone-play = Spielen
phone-pause = Pause
phone-next = Nächster Titel
phone-previous = Vorheriger Titel
phone-volume = Lautstärke
phone-position = Position
phone-queue = Warteschlange
phone-queue-empty = Die Warteschlange ist leer
phone-queue-more = und { $count } weitere
phone-busy = Zu viele Handys sind verbunden
phone-outdated = Lade diese Seite neu
phone-live = Live
phone-now-playing = Läuft gerade
phone-library = Bibliothek
phone-back = Zurück
phone-play-all = Spielen
phone-shuffle = Zufall
phone-loading = Wird geladen…
phone-failed = Das konnte nicht geladen werden
phone-library-empty = Noch keine Playlists
phone-list-empty = Hier sind keine Songs
phone-remote-title = Per Handy steuern
phone-remote-about = Öffnet im Browser deines Handys eine Seite, auf der du siehst, was läuft, und Songs auswählst. Alles läuft über dein eigenes Netzwerk. Lass es in öffentlichen WLANs aus, denn die Verbindung ist nicht verschlüsselt.
phone-remote-turn-on = Einschalten
phone-remote-settings = Fernsteuerung einstellen
