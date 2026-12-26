# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Playlist di Tafla
menu-tafla-playlists = Playlist di Tafla
menu-tafla-playlists-detail = Accettano brani da tutti i servizi
menu-new-tafla-playlist = Nuova playlist di Tafla
menu-service-playlists = Playlist di { $name }
menu-service-playlists-detail = Accettano solo brani di { $name }
menu-new-service-playlist = Nuova playlist su { $name }
playlist-create-in-tafla = Resterà in Tafla e accetterà brani da tutti i servizi
playlist-create-on-service = Resterà su { $name } e accetterà solo brani di quel servizio
toast-track-held = Già in { $name }
kept-turn-on = Attiva
kept-unnamed = Brano da { $name }
kept-unnamed-unknown = Brano da un altro servizio

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } brano di questa playlist è di un altro servizio. Attiva “Tutti i servizi in uno” per riprodurlo
   *[other] { $count } brani di questa playlist sono di altri servizi. Attiva “Tutti i servizi in uno” per riprodurli
}
kept-away-signed-out = { $count ->
    [one] { $count } brano di questa playlist è di { $name }. Accedi a { $name } per riprodurlo
   *[other] { $count } brani di questa playlist sono di { $name }. Accedi a { $name } per riprodurli
}
kept-away-main-only = { $count ->
    [one] { $count } brano di questa playlist è di { $name }, che si riproduce solo come servizio principale
   *[other] { $count } brani di questa playlist sono di { $name }, che si riproduce solo come servizio principale
}
kept-away-offline = { $count ->
    [one] { $count } brano di questa playlist richiede la connessione
   *[other] { $count } brani di questa playlist richiedono la connessione
}
kept-away-other-server = { $count ->
    [one] { $count } brano di questa playlist è su un server che non usi più
   *[other] { $count } brani di questa playlist sono su un server che non usi più
}
kept-away-gone = { $count ->
    [one] { $count } brano di questa playlist non è più sul suo servizio
   *[other] { $count } brani di questa playlist non sono più sul loro servizio
}
kept-away-unknown = { $count ->
    [one] { $count } brano di questa playlist è di un servizio che questa versione di Tafla non conosce
   *[other] { $count } brani di questa playlist sono di servizi che questa versione di Tafla non conosce
}
kept-away-unreadable = { $count ->
    [one] { $count } brano di questa playlist non si può leggere
   *[other] { $count } brani di questa playlist non si possono leggere
}

# on one song that cannot play now
kept-why-switch-off = Da { $name }. Attiva “Tutti i servizi in uno” per riprodurlo
kept-why-signed-out = Accedi a { $name } per riprodurre questo brano
kept-why-main-only = { $name } si riproduce solo come servizio principale
kept-why-offline = Questo brano richiede la connessione
kept-why-other-server = Questo brano è su un server che non usi più
kept-why-gone = Non è più su { $name }
kept-why-unknown = Questa versione di Tafla non conosce il servizio di questo brano
kept-why-unreadable = Questo brano non si può leggere. Puoi solo rimuoverlo
