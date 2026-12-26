# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Llista de Tafla
menu-tafla-playlists = Llistes de Tafla
menu-tafla-playlists-detail = Admeten cançons de tots els serveis
menu-new-tafla-playlist = Llista de Tafla nova
menu-service-playlists = Llistes de { $name }
menu-service-playlists-detail = Només admeten cançons de { $name }
menu-new-service-playlist = Llista nova a { $name }
playlist-create-in-tafla = Es desarà a Tafla i admetrà cançons de tots els serveis
playlist-create-on-service = Es desarà a { $name } i només admetrà cançons d'allà
toast-track-held = Ja és a { $name }
kept-turn-on = Activa
kept-unnamed = Cançó de { $name }
kept-unnamed-unknown = Cançó d'un altre servei

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } cançó d'aquesta llista és d'un altre servei. Activa «Tots els serveis en un» per reproduir-la
   *[other] { $count } cançons d'aquesta llista són d'altres serveis. Activa «Tots els serveis en un» per reproduir-les
}
kept-away-signed-out = { $count ->
    [one] { $count } cançó d'aquesta llista és de { $name }. Inicia la sessió a { $name } per reproduir-la
   *[other] { $count } cançons d'aquesta llista són de { $name }. Inicia la sessió a { $name } per reproduir-les
}
kept-away-main-only = { $count ->
    [one] { $count } cançó d'aquesta llista és de { $name }, que només sona com a servei principal
   *[other] { $count } cançons d'aquesta llista són de { $name }, que només sona com a servei principal
}
kept-away-offline = { $count ->
    [one] { $count } cançó d'aquesta llista necessita connexió
   *[other] { $count } cançons d'aquesta llista necessiten connexió
}
kept-away-other-server = { $count ->
    [one] { $count } cançó d'aquesta llista és en un servidor que ja no fas servir
   *[other] { $count } cançons d'aquesta llista són en un servidor que ja no fas servir
}
kept-away-gone = { $count ->
    [one] { $count } cançó d'aquesta llista ja no és al seu servei
   *[other] { $count } cançons d'aquesta llista ja no són al seu servei
}
kept-away-unknown = { $count ->
    [one] { $count } cançó d'aquesta llista és d'un servei que aquesta versió de Tafla no coneix
   *[other] { $count } cançons d'aquesta llista són de serveis que aquesta versió de Tafla no coneix
}
kept-away-unreadable = { $count ->
    [one] { $count } cançó d'aquesta llista no es pot llegir
   *[other] { $count } cançons d'aquesta llista no es poden llegir
}

# on one song that cannot play now
kept-why-switch-off = De { $name }. Activa «Tots els serveis en un» per reproduir-la
kept-why-signed-out = Inicia la sessió a { $name } per reproduir aquesta cançó
kept-why-main-only = { $name } només sona com a servei principal
kept-why-offline = Aquesta cançó necessita connexió
kept-why-other-server = Aquesta cançó és en un servidor que ja no fas servir
kept-why-gone = Ja no és a { $name }
kept-why-unknown = Aquesta versió de Tafla no coneix el servei d'aquesta cançó
kept-why-unreadable = Aquesta cançó no es pot llegir. Només la pots treure
