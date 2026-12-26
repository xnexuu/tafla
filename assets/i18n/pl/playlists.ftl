# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Playlista Tafli
menu-tafla-playlists = Playlisty Tafli
menu-tafla-playlists-detail = Przyjmują utwory z każdego serwisu
menu-new-tafla-playlist = Nowa playlista Tafli
menu-service-playlists = Playlisty { $name ->
    [SoundCloud] SoundClouda
   *[other] { $name }
}
menu-service-playlists-detail = Przyjmują tylko utwory z { $name ->
    [SoundCloud] SoundClouda
   *[other] { $name }
}
menu-new-service-playlist = Nowa playlista { $name ->
    [SoundCloud] na SoundCloudzie
   *[other] w { $name }
}
playlist-create-in-tafla = Będzie w Tafli i przyjmie utwory z każdego serwisu
playlist-create-on-service = Będzie { $name ->
    [SoundCloud] na SoundCloudzie
   *[other] w { $name }
} i przyjmie tylko utwory stamtąd
toast-track-held = Jest już w { $name }
kept-turn-on = Włącz
kept-unnamed = Utwór z { $name ->
    [SoundCloud] SoundClouda
   *[other] { $name }
}
kept-unnamed-unknown = Utwór z innego serwisu

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } utwór na tej playliście jest z innego serwisu. Włącz „Wszystkie serwisy w jednym”, aby go odtworzyć
    [few] { $count } utwory na tej playliście są z innych serwisów. Włącz „Wszystkie serwisy w jednym”, aby je odtworzyć
    [many] { $count } utworów na tej playliście jest z innych serwisów. Włącz „Wszystkie serwisy w jednym”, aby je odtworzyć
   *[other] { $count } utworów na tej playliście jest z innych serwisów. Włącz „Wszystkie serwisy w jednym”, aby je odtworzyć
}
kept-away-signed-out = { $count ->
    [one] { $count } utwór na tej playliście czeka na logowanie do { $name ->
        [SoundCloud] SoundClouda
       *[other] { $name }
    }
    [few] { $count } utwory na tej playliście czekają na logowanie do { $name ->
        [SoundCloud] SoundClouda
       *[other] { $name }
    }
    [many] { $count } utworów na tej playliście czeka na logowanie do { $name ->
        [SoundCloud] SoundClouda
       *[other] { $name }
    }
   *[other] { $count } utworów na tej playliście czeka na logowanie do { $name ->
        [SoundCloud] SoundClouda
       *[other] { $name }
    }
}
kept-away-main-only = { $name } gra tylko jako główny serwis, więc { $count ->
    [one] { $count } utwór na tej playliście teraz nie zagra
    [few] { $count } utwory na tej playliście teraz nie zagrają
    [many] { $count } utworów na tej playliście teraz nie zagra
   *[other] { $count } utworów na tej playliście teraz nie zagra
}
kept-away-offline = { $count ->
    [one] { $count } utwór na tej playliście wymaga połączenia
    [few] { $count } utwory na tej playliście wymagają połączenia
    [many] { $count } utworów na tej playliście wymaga połączenia
   *[other] { $count } utworów na tej playliście wymaga połączenia
}
kept-away-other-server = { $count ->
    [one] { $count } utwór na tej playliście jest na serwerze, z którego już nie korzystasz
    [few] { $count } utwory na tej playliście są na serwerze, z którego już nie korzystasz
    [many] { $count } utworów na tej playliście jest na serwerze, z którego już nie korzystasz
   *[other] { $count } utworów na tej playliście jest na serwerze, z którego już nie korzystasz
}
kept-away-gone = { $count ->
    [one] { $count } utworu z tej playlisty nie ma już w jego serwisie
    [few] { $count } utworów z tej playlisty nie ma już w ich serwisie
    [many] { $count } utworów z tej playlisty nie ma już w ich serwisie
   *[other] { $count } utworów z tej playlisty nie ma już w ich serwisie
}
kept-away-unknown = { $count ->
    [one] { $count } utwór na tej playliście jest z serwisu, którego ta Tafla nie zna
    [few] { $count } utwory na tej playliście są z serwisów, których ta Tafla nie zna
    [many] { $count } utworów na tej playliście jest z serwisów, których ta Tafla nie zna
   *[other] { $count } utworów na tej playliście jest z serwisów, których ta Tafla nie zna
}
kept-away-unreadable = { $count ->
    [one] { $count } utworu na tej playliście nie da się odczytać
    [few] { $count } utworów na tej playliście nie da się odczytać
    [many] { $count } utworów na tej playliście nie da się odczytać
   *[other] { $count } utworów na tej playliście nie da się odczytać
}

# on one song that cannot play now
kept-why-switch-off = Z { $name ->
    [SoundCloud] SoundClouda
   *[other] { $name }
}. Włącz „Wszystkie serwisy w jednym”, aby odtworzyć
kept-why-signed-out = Zaloguj się do { $name ->
    [SoundCloud] SoundClouda
   *[other] { $name }
}, aby odtworzyć ten utwór
kept-why-main-only = { $name } gra tylko jako główny serwis
kept-why-offline = Ten utwór wymaga połączenia
kept-why-other-server = Ten utwór jest na serwerze, z którego już nie korzystasz
kept-why-gone = Nie ma go już { $name ->
    [SoundCloud] na SoundCloudzie
   *[other] w { $name }
}
kept-why-unknown = Ta wersja Tafli nie zna serwisu tego utworu
kept-why-unreadable = Tego utworu nie da się odczytać. Można go tylko usunąć
