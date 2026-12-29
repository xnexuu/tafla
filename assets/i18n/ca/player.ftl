# queue panel
queue-title = Cua
queue-history = Historial
queue-now-playing = En reproducció
playing-open-lyrics = Obre la lletra
lyrics-centre = Lletra al centre
lyrics-centre-leave = Torna a la portada
friends-title = Activitat dels amics
friends-now = Ara
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Tu, { $name }: { $title }, { $artists }
friends-you = Tu
friends-loading = S'està consultant què escolten els teus amics…
friends-empty = Ara mateix no hi ha activitat dels teus amics
friends-empty-detail = Les persones que segueixes apareixeran aquí quan comparteixin el que escolten.
friends-failed = No s'ha pogut carregar l'activitat dels amics
friends-failed-detail = El teu servei de música l'ofereix de manera no oficial i pot ser que no funcioni sempre.
queue-from = De
queue-from-radio = Ràdio de { $name }
queue-next-in-queue = Següent a la cua
queue-up-next = A continuació
queue-reset = Restableix
queue-clear = Buida
queue-save = Desa com a llista de reproducció
player-add-to-playlist = Afegeix a la llista
queue-added-by = Afegit per { $name }
queue-empty = La cua és buida
queue-similar = Pistes similars
queue-radio = Reprodueix automàticament pistes similars
queue-recommended = Recomanat per la reproducció aleatòria intel·ligent
queue-return-playing = Torna a la pista en reproducció
queue-peek-next = Següent
queue-peek-open = Obre la cua

# player bar
player-nothing-playing = No s'està reproduint res
player-shuffle = Reproducció aleatòria
player-shuffle-on = Reproducció aleatòria activada
player-shuffle-smart = Reproducció aleatòria intel·ligent
player-repeat = Repetició
player-repeat-all = Repeteix-ho tot
player-repeat-one = Repeteix una pista
player-mute = Silencia
player-unmute = Activa el so
player-previous = Pista anterior
player-next = Pista següent
player-previous-station = Emissora anterior
player-next-station = Emissora següent
player-fullscreen = En reproducció
player-fullscreen-leave = Surt de la vista «En reproducció»
player-time-left = -{ $time }
player-time-left-spoken = Temps restant: { $time }
devices-this-computer = Aquest ordinador
devices-connecting = S'està connectant…
player-away = S'està reproduint a { $device }
player-away-connecting = S'està connectant a { $device }
player-away-here = Reprodueix aquí
devices-jam-join = Uneix-te a una Jam…
devices-jam-join-title = Uneix-te a una Jam
devices-jam-join-detail = Enganxa l'enllaç que t'han compartit
devices-jam-link-hint = Enllaç de la Jam
devices-jam-start = Inicia una Jam
devices-jam-copy = Copia l'enllaç de la Jam
devices-jam-code-menu = Mostra el codi QR
devices-jam-code-title = Escaneja el codi per unir-te a la Jam de { $host }
devices-jam-code-title-anonymous = Escaneja el codi per unir-te a la Jam
devices-jam-code-close = Tanca
devices-jam-leave = Surt de la Jam
devices-jam-end = Finalitza la Jam
devices-jam-host = Amfitrió
devices-jam-you = Tu
devices-jam-remove = Expulsa
devices-jam-people = { $count ->
    [one] { $count } persona en aquesta Jam
   *[other] { $count } persones en aquesta Jam
}
devices-jam-remove-member = Expulsa { $name }
devices-jam-invite-title = Vols unir-te a la Jam de { $host }?
devices-jam-invite-title-anonymous = Vols unir-te a aquesta Jam?
devices-jam-invite-detail = { $count ->
    [one] Ja hi ha { $count } persona en aquesta Jam.
   *[other] Ja hi ha { $count } persones en aquesta Jam.
}
devices-jam-invite-join = Uneix-t'hi
player-sessions = Sessions
devices-spotify-jams = Jams de Spotify
devices-session-start = Inicia una sessió
devices-session-join = Uneix-te a una sessió…
devices-session-join-title = Uneix-te a una sessió
devices-session-join-detail = Escriu el codi que t'han compartit
devices-session-join-confirm = Uneix-t'hi
player-session-looking = S'està cercant { $name } al teu servei
player-session-held = S'està esperant que acabi { $name } a la sessió
devices-session-code = Codi de la sessió
devices-session-code-menu = Mostra el codi de la sessió
devices-session-code-title = Codi de la teva sessió
devices-session-code-detail = Qualsevol persona que hagi iniciat la sessió a { $provider } s'hi pot unir amb aquest codi
devices-session-code-detail-any = Qualsevol persona s'hi pot unir amb aquest codi, sigui quin sigui el seu servei de música
devices-session-code-close = Fet
devices-session-copy = Copia el codi
devices-session-leave = Surt de la sessió
devices-session-end = Finalitza la sessió
devices-session-reconnecting = S'està restablint la connexió…
devices-session-people = { $count ->
    [one] { $count } persona en aquesta sessió
   *[other] { $count } persones en aquesta sessió
}
fullscreen-artwork = Portada
fullscreen-lyrics-beside = Portada i lletra
fullscreen-panels = Vistes d'«En reproducció»

# play button
play-pause = Posa en pausa
play-stop = Atura
play-resume = Reprèn
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Un altre còdec

# comments
comments-title = Comentaris
comments-nothing = Reprodueix una cançó per llegir què en diu la gent
comments-unsupported = El servei d'aquesta cançó no té comentaris
comments-failed = No s'han pogut carregar els comentaris
comments-empty = Encara no hi ha cap comentari sobre aquesta cançó
comments-closed = Els comentaris d'aquesta cançó estan desactivats
comments-loading = S'estan carregant més comentaris…
comments-row = { $name }: { $text }
comments-row-at = { $name }, { $time }: { $text }
comments-play-from = Reprodueix des de { $time }
comments-reply = Respon
comments-delete = Suprimeix
comments-artist = Artista
comments-liked-by = A { $name } li agrada
comments-replies = { $count ->
    [one] { $count } resposta
   *[other] { $count } respostes
}
comments-replies-hide = Amaga les respostes
comments-replies-more = Més respostes
comments-read-more = Llegeix-ne més
comments-loading-replies = S'estan carregant les respostes…
comments-like = M'agrada
comments-unlike = Ja no m'agrada
comments-likes = { $count ->
    [one] { $count } «M'agrada»
   *[other] { $count } «M'agrada»
}
comments-count = { $count ->
    [one] { $count } comentari
   *[other] { $count } comentaris
}
comments-reposts = { $count ->
    [one] { $count } republicació
   *[other] { $count } republicacions
}
comments-repost = Republica
comments-unrepost = Desfés la republicació
comments-count-thousands = { $value } mil
comments-count-millions = { $value } M
comments-write-hint = Escriu un comentari
comments-reply-hint = Escriu una resposta
comments-replying = Estàs responent a { $name }
comments-reply-cancel = Cancel·la la resposta
comments-send = Envia
comments-post-failed = No s'ha pogut publicar el comentari
comments-age-minutes = { $count ->
    [one] Fa un minut
   *[other] Fa { $count } minuts
}
comments-age-hours = { $count ->
    [one] Fa una hora
   *[other] Fa { $count } hores
}
comments-age-days = { $count ->
    [one] Fa un dia
   *[other] Fa { $count } dies
}
comments-age-weeks = { $count ->
    [one] Fa una setmana
   *[other] Fa { $count } setmanes
}
comments-age-months = { $count ->
    [one] Fa un mes
   *[other] Fa { $count } mesos
}
comments-age-years = { $count ->
    [one] Fa un any
   *[other] Fa { $count } anys
}

# lyrics
lyrics-title = Lletra
lyrics-idle = Reprodueix una cançó per veure'n la lletra
lyrics-loading = S'està cercant la lletra…
lyrics-missing = No s'ha trobat la lletra. Ho sentim!
lyrics-instrumental = Aquesta cançó és instrumental
lyrics-failed = No s'ha pogut contactar amb el servei de lletres
lyrics-follow = Torna a seguir la cançó
lyrics-copy = Copia la lletra
lyrics-source = Lletra de { $source }
lyrics-source-local = Lletra del fitxer local
lyrics-writers = Autoria: { $writers }
lyrics-submitter = Enviada per { $name }
lyrics-instrumental-break = Passatge instrumental
lyrics-translate = Tradueix la lletra
lyrics-pack-fetching = S'està baixant: { $language }…
lyrics-pack-fetching-size = S'està baixant: { $language }, { $size } MB…
lyrics-pack-failed = No s'ha pogut baixar: { $language }
lyrics-pack-no-room = No hi ha prou espai al disc per a: { $language }
lyrics-pack-stop = Atura la baixada
lyrics-translating = S'està traduint…
lyrics-translating-stop = Atura i tradueix en aquest ordinador
lyrics-translate-again = Torna a traduir
lyrics-large-wrong-key = OpenRouter no accepta la clau, així que tradueix aquest ordinador
lyrics-large-no-credits = El saldo d'OpenRouter s'ha esgotat, així que tradueix aquest ordinador
lyrics-large-limit = S'ha arribat al límit d'OpenRouter, així que de moment tradueix aquest ordinador
lyrics-large-busy = El model està ocupat, així que tradueix aquest ordinador
lyrics-large-slow = El model ha trigat massa, així que tradueix aquest ordinador
lyrics-large-offline = No es pot connectar amb OpenRouter, així que tradueix aquest ordinador
lyrics-large-refused = El model ha rebutjat aquesta lletra, així que tradueix aquest ordinador
lyrics-large-privacy = La configuració de privadesa d'OpenRouter exclou aquest model, així que tradueix aquest ordinador
lyrics-large-muddled = La resposta del model no tenia sentit, així que tradueix aquest ordinador
lyrics-large-gone = El model triat ja no existeix, així que tradueix aquest ordinador. Tria'n un altre a la configuració.
likers-one = A { $first } li agrada
likers-two = A { $first } i { $second } els agrada
likers-more = A { $first }, { $second } i { $others ->
    [one] una persona més que segueixes
   *[other] { $others } persones més que segueixes
    } els agrada
mini-player-title = Minireproductor de Tafla
mini-player-new = Obre el minireproductor
mini-player-main = Mostra la finestra principal

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }
player-apple-title = Control remot d'Apple Music
player-apple-waiting = S'està esperant la reproducció. Prem el botó de reproducció a Apple Music.
player-apple-connected = Connectat
player-apple-unavailable = El Windows no respon. S'està tornant a provar…
player-apple-disconnect = Amaga el control remot d'Apple Music
phone-connected = Connectat
phone-connecting = S'està connectant…
phone-lost = S'ha perdut la connexió
phone-retry = Torna-ho a provar
phone-unpaired = Aquest telèfon no està emparellat
phone-unpaired-detail = Escaneja el codi que hi ha a la configuració de Tafla a l'ordinador.
phone-nothing = No s'està reproduint res
phone-play = Reprodueix
phone-pause = Posa en pausa
phone-next = Següent
phone-previous = Anterior
phone-volume = Volum
phone-position = Posició
phone-queue = Cua
phone-queue-empty = La cua és buida
phone-queue-more = i { $count } més
phone-busy = Hi ha massa telèfons connectats
phone-outdated = Torna a carregar aquesta pàgina
phone-live = En directe
phone-now-playing = En reproducció
phone-library = Biblioteca
phone-back = Enrere
phone-play-all = Reprodueix
phone-shuffle = Aleatori
phone-loading = S'està carregant…
phone-failed = No s'ha pogut carregar
phone-library-empty = Encara no hi ha cap llista de reproducció
phone-list-empty = Aquí no hi ha cap cançó
phone-remote-title = Controla Tafla amb el telèfon
phone-remote-about = Obre, a través de la teva pròpia xarxa, una pàgina al navegador del telèfon per veure què sona i triar cançons. No ho activis en xarxes Wi-Fi públiques, perquè la connexió no està xifrada.
phone-remote-turn-on = Activa
phone-remote-settings = Configuració del control remot
