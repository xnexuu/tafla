# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Lista de Tafla
menu-tafla-playlists = Listas de Tafla
menu-tafla-playlists-detail = Admiten canciones de todos los servicios
menu-new-tafla-playlist = Nueva lista de Tafla
menu-service-playlists = Listas de { $name }
menu-service-playlists-detail = Solo admiten canciones de { $name }
menu-new-service-playlist = Nueva lista en { $name }
playlist-create-in-tafla = Se guardará en Tafla y admitirá canciones de todos los servicios
playlist-create-on-service = Se guardará en { $name } y solo admitirá canciones de allí
toast-track-held = Ya está en { $name }
kept-turn-on = Activar
kept-unnamed = Canción de { $name }
kept-unnamed-unknown = Canción de otro servicio

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } canción de esta lista es de otro servicio. Activa “Todos los servicios en uno” para reproducirla
   *[other] { $count } canciones de esta lista son de otros servicios. Activa “Todos los servicios en uno” para reproducirlas
}
kept-away-signed-out = { $count ->
    [one] { $count } canción de esta lista es de { $name }. Inicia sesión en { $name } para reproducirla
   *[other] { $count } canciones de esta lista son de { $name }. Inicia sesión en { $name } para reproducirlas
}
kept-away-main-only = { $count ->
    [one] { $count } canción de esta lista es de { $name }, que solo suena como servicio principal
   *[other] { $count } canciones de esta lista son de { $name }, que solo suena como servicio principal
}
kept-away-offline = { $count ->
    [one] { $count } canción de esta lista necesita conexión
   *[other] { $count } canciones de esta lista necesitan conexión
}
kept-away-other-server = { $count ->
    [one] { $count } canción de esta lista está en un servidor que ya no usas
   *[other] { $count } canciones de esta lista están en un servidor que ya no usas
}
kept-away-gone = { $count ->
    [one] { $count } canción de esta lista ya no está en su servicio
   *[other] { $count } canciones de esta lista ya no están en su servicio
}
kept-away-unknown = { $count ->
    [one] { $count } canción de esta lista es de un servicio que esta versión de Tafla no conoce
   *[other] { $count } canciones de esta lista son de servicios que esta versión de Tafla no conoce
}
kept-away-unreadable = { $count ->
    [one] { $count } canción de esta lista no se puede leer
   *[other] { $count } canciones de esta lista no se pueden leer
}

# on one song that cannot play now
kept-why-switch-off = De { $name }. Activa “Todos los servicios en uno” para reproducirla
kept-why-signed-out = Inicia sesión en { $name } para reproducir esta canción
kept-why-main-only = { $name } solo suena como servicio principal
kept-why-offline = Esta canción necesita conexión
kept-why-other-server = Esta canción está en un servidor que ya no usas
kept-why-gone = Ya no está en { $name }
kept-why-unknown = Esta versión de Tafla no conoce el servicio de esta canción
kept-why-unreadable = Esta canción no se puede leer. Solo puedes quitarla
