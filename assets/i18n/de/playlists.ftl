# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Tafla-Playlist
menu-tafla-playlists = Tafla-Playlists
menu-tafla-playlists-detail = Nehmen Titel aus allen Diensten auf
menu-new-tafla-playlist = Neue Tafla-Playlist
menu-service-playlists = Playlists bei { $name }
menu-service-playlists-detail = Nehmen nur Titel von { $name } auf
menu-new-service-playlist = Neue Playlist bei { $name }
playlist-create-in-tafla = Sie bleibt in Tafla und nimmt Titel aus allen Diensten auf
playlist-create-on-service = Sie liegt bei { $name } und nimmt nur Titel von dort auf
toast-track-held = Bereits in { $name }
kept-turn-on = Einschalten
kept-unnamed = Titel von { $name }
kept-unnamed-unknown = Titel aus einem anderen Dienst

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } Titel in dieser Playlist stammt aus einem anderen Dienst. Schalte „Alle Dienste in einem“ ein, um ihn abzuspielen
   *[other] { $count } Titel in dieser Playlist stammen aus anderen Diensten. Schalte „Alle Dienste in einem“ ein, um sie abzuspielen
}
kept-away-signed-out = { $count ->
    [one] { $count } Titel in dieser Playlist stammt von { $name }. Melde dich bei { $name } an, um ihn abzuspielen
   *[other] { $count } Titel in dieser Playlist stammen von { $name }. Melde dich bei { $name } an, um sie abzuspielen
}
kept-away-main-only = { $count ->
    [one] { $count } Titel in dieser Playlist stammt von { $name } und läuft nur, wenn das dein Hauptdienst ist
   *[other] { $count } Titel in dieser Playlist stammen von { $name } und laufen nur, wenn das dein Hauptdienst ist
}
kept-away-offline = { $count ->
    [one] { $count } Titel in dieser Playlist braucht eine Verbindung
   *[other] { $count } Titel in dieser Playlist brauchen eine Verbindung
}
kept-away-other-server = { $count ->
    [one] { $count } Titel in dieser Playlist liegt auf einem Server, den du nicht mehr nutzt
   *[other] { $count } Titel in dieser Playlist liegen auf einem Server, den du nicht mehr nutzt
}
kept-away-gone = { $count ->
    [one] { $count } Titel in dieser Playlist ist bei seinem Dienst nicht mehr verfügbar
   *[other] { $count } Titel in dieser Playlist sind bei ihrem Dienst nicht mehr verfügbar
}
kept-away-unknown = { $count ->
    [one] { $count } Titel in dieser Playlist stammt aus einem Dienst, den diese Tafla-Version nicht kennt
   *[other] { $count } Titel in dieser Playlist stammen aus Diensten, die diese Tafla-Version nicht kennt
}
kept-away-unreadable = { $count ->
    [one] { $count } Titel in dieser Playlist kann nicht gelesen werden
   *[other] { $count } Titel in dieser Playlist können nicht gelesen werden
}

# on one song that cannot play now
kept-why-switch-off = Von { $name }. Schalte „Alle Dienste in einem“ ein, um ihn abzuspielen
kept-why-signed-out = Melde dich bei { $name } an, um diesen Titel abzuspielen
kept-why-main-only = { $name } spielt nur als dein Hauptdienst
kept-why-offline = Dieser Titel braucht eine Verbindung
kept-why-other-server = Dieser Titel liegt auf einem Server, den du nicht mehr nutzt
kept-why-gone = Nicht mehr bei { $name }
kept-why-unknown = Diese Tafla-Version kennt den Dienst dieses Titels nicht
kept-why-unreadable = Dieser Titel kann nicht gelesen werden. Du kannst ihn nur entfernen
