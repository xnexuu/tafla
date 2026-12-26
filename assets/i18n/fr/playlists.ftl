# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Playlist Tafla
menu-tafla-playlists = Playlists Tafla
menu-tafla-playlists-detail = Acceptent les titres de tous les services
menu-new-tafla-playlist = Nouvelle playlist Tafla
menu-service-playlists = Playlists de { $name }
menu-service-playlists-detail = N'acceptent que les titres de { $name }
menu-new-service-playlist = Nouvelle playlist sur { $name }
playlist-create-in-tafla = Elle sera gardée dans Tafla et acceptera les titres de tous les services
playlist-create-on-service = Elle sera gardée sur { $name } et n'acceptera que les titres de ce service
toast-track-held = Déjà dans { $name }
kept-turn-on = Activer
kept-unnamed = Titre de { $name }
kept-unnamed-unknown = Titre d'un autre service

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } titre de cette playlist vient d'un autre service. Activez « Tous les services en un » pour le lire
   *[other] { $count } titres de cette playlist viennent d'autres services. Activez « Tous les services en un » pour les lire
}
kept-away-signed-out = { $count ->
    [one] { $count } titre de cette playlist vient de { $name }. Connectez-vous à { $name } pour le lire
   *[other] { $count } titres de cette playlist viennent de { $name }. Connectez-vous à { $name } pour les lire
}
kept-away-main-only = { $count ->
    [one] { $count } titre de cette playlist vient de { $name }, lu uniquement comme service principal
   *[other] { $count } titres de cette playlist viennent de { $name }, lus uniquement comme service principal
}
kept-away-offline = { $count ->
    [one] { $count } titre de cette playlist nécessite une connexion
   *[other] { $count } titres de cette playlist nécessitent une connexion
}
kept-away-other-server = { $count ->
    [one] { $count } titre de cette playlist se trouve sur un serveur que vous n'utilisez plus
   *[other] { $count } titres de cette playlist se trouvent sur un serveur que vous n'utilisez plus
}
kept-away-gone = { $count ->
    [one] { $count } titre de cette playlist n'est plus sur son service
   *[other] { $count } titres de cette playlist ne sont plus sur leur service
}
kept-away-unknown = { $count ->
    [one] { $count } titre de cette playlist vient d'un service que cette version de Tafla ne connaît pas
   *[other] { $count } titres de cette playlist viennent de services que cette version de Tafla ne connaît pas
}
kept-away-unreadable = { $count ->
    [one] { $count } titre de cette playlist est illisible
   *[other] { $count } titres de cette playlist sont illisibles
}

# on one song that cannot play now
kept-why-switch-off = De { $name }. Activez « Tous les services en un » pour le lire
kept-why-signed-out = Connectez-vous à { $name } pour lire ce titre
kept-why-main-only = { $name } n'est lu que comme service principal
kept-why-offline = Ce titre nécessite une connexion
kept-why-other-server = Ce titre se trouve sur un serveur que vous n'utilisez plus
kept-why-gone = N'est plus sur { $name }
kept-why-unknown = Cette version de Tafla ne connaît pas le service de ce titre
kept-why-unreadable = Ce titre est illisible. Vous pouvez seulement le retirer
