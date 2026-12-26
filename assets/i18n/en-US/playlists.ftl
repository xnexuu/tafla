# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Tafla playlist
menu-tafla-playlists = Tafla playlists
menu-tafla-playlists-detail = Take songs from every service
menu-new-tafla-playlist = New Tafla playlist
menu-service-playlists = { $name } playlists
menu-service-playlists-detail = Take only songs from { $name }
menu-new-service-playlist = New playlist on { $name }
playlist-create-in-tafla = It will be kept in Tafla and take songs from every service
playlist-create-on-service = It will be kept on { $name } and take only songs from there
toast-track-held = Already in { $name }
kept-turn-on = Turn on
kept-unnamed = Song from { $name }
kept-unnamed-unknown = Song from another service

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } song in this playlist is from another service. Turn on All services in one to play it
   *[other] { $count } songs in this playlist are from other services. Turn on All services in one to play them
}
kept-away-signed-out = { $count ->
    [one] { $count } song in this playlist is from { $name }. Sign in to { $name } to play it
   *[other] { $count } songs in this playlist are from { $name }. Sign in to { $name } to play them
}
kept-away-main-only = { $count ->
    [one] { $count } song in this playlist is from { $name }, which plays only as your main service
   *[other] { $count } songs in this playlist are from { $name }, which plays only as your main service
}
kept-away-offline = { $count ->
    [one] { $count } song in this playlist needs a connection
   *[other] { $count } songs in this playlist need a connection
}
kept-away-other-server = { $count ->
    [one] { $count } song in this playlist is on a server you no longer use
   *[other] { $count } songs in this playlist are on a server you no longer use
}
kept-away-gone = { $count ->
    [one] { $count } song in this playlist is no longer on its service
   *[other] { $count } songs in this playlist are no longer on their service
}
kept-away-unknown = { $count ->
    [one] { $count } song in this playlist is from a service this Tafla does not know
   *[other] { $count } songs in this playlist are from services this Tafla does not know
}
kept-away-unreadable = { $count ->
    [one] { $count } song in this playlist cannot be read
   *[other] { $count } songs in this playlist cannot be read
}

# on one song that cannot play now
kept-why-switch-off = From { $name }. Turn on All services in one to play it
kept-why-signed-out = Sign in to { $name } to play this song
kept-why-main-only = { $name } plays only as your main service
kept-why-offline = This song needs a connection
kept-why-other-server = This song is on a server you no longer use
kept-why-gone = No longer on { $name }
kept-why-unknown = This Tafla does not know the service of this song
kept-why-unreadable = This song cannot be read. You can only remove it
