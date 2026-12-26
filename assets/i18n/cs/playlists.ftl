# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Playlist Tafly
menu-tafla-playlists = Playlisty Tafly
menu-tafla-playlists-detail = Přijímají skladby ze všech služeb
menu-new-tafla-playlist = Nový playlist Tafly
menu-service-playlists = Playlisty služby { $name }
menu-service-playlists-detail = Přijímají jen skladby ze služby { $name }
menu-new-service-playlist = Nový playlist na službě { $name }
playlist-create-in-tafla = Zůstane v Tafle a bude brát skladby ze všech služeb
playlist-create-on-service = Zůstane na službě { $name } a bude brát jen skladby odtamtud
toast-track-held = Už je v { $name }
kept-turn-on = Zapnout
kept-unnamed = Skladba ze služby { $name }
kept-unnamed-unknown = Skladba z jiné služby

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } skladba v tomto playlistu je z jiné služby. Pro přehrání zapni „Všechny služby v jedné“
    [few] { $count } skladby v tomto playlistu jsou z jiných služeb. Pro přehrání zapni „Všechny služby v jedné“
   *[other] { $count } skladeb v tomto playlistu je z jiných služeb. Pro přehrání zapni „Všechny služby v jedné“
}
kept-away-signed-out = { $count ->
    [one] { $count } skladba v tomto playlistu je ze služby { $name }. Pro přehrání se k službě { $name } přihlas
    [few] { $count } skladby v tomto playlistu jsou ze služby { $name }. Pro přehrání se k službě { $name } přihlas
   *[other] { $count } skladeb v tomto playlistu je ze služby { $name }. Pro přehrání se k službě { $name } přihlas
}
kept-away-main-only = { $count ->
    [one] { $count } skladba v tomto playlistu je ze služby { $name }, která hraje jen jako hlavní služba
    [few] { $count } skladby v tomto playlistu jsou ze služby { $name }, která hraje jen jako hlavní služba
   *[other] { $count } skladeb v tomto playlistu je ze služby { $name }, která hraje jen jako hlavní služba
}
kept-away-offline = { $count ->
    [one] { $count } skladba v tomto playlistu potřebuje připojení
    [few] { $count } skladby v tomto playlistu potřebují připojení
   *[other] { $count } skladeb v tomto playlistu potřebuje připojení
}
kept-away-other-server = { $count ->
    [one] { $count } skladba v tomto playlistu je na serveru, který už nepoužíváš
    [few] { $count } skladby v tomto playlistu jsou na serveru, který už nepoužíváš
   *[other] { $count } skladeb v tomto playlistu je na serveru, který už nepoužíváš
}
kept-away-gone = { $count ->
    [one] { $count } skladba v tomto playlistu už na své službě není
    [few] { $count } skladby v tomto playlistu už na své službě nejsou
   *[other] { $count } skladeb v tomto playlistu už na své službě není
}
kept-away-unknown = { $count ->
    [one] { $count } skladba v tomto playlistu je ze služby, kterou tato verze Tafly nezná
    [few] { $count } skladby v tomto playlistu jsou ze služeb, které tato verze Tafly nezná
   *[other] { $count } skladeb v tomto playlistu je ze služeb, které tato verze Tafly nezná
}
kept-away-unreadable = { $count ->
    [one] { $count } skladbu v tomto playlistu nelze přečíst
    [few] { $count } skladby v tomto playlistu nelze přečíst
   *[other] { $count } skladeb v tomto playlistu nelze přečíst
}

# on one song that cannot play now
kept-why-switch-off = Ze služby { $name }. Pro přehrání zapni „Všechny služby v jedné“
kept-why-signed-out = Pro přehrání této skladby se přihlas ke službě { $name }
kept-why-main-only = Služba { $name } hraje jen jako hlavní služba
kept-why-offline = Tato skladba potřebuje připojení
kept-why-other-server = Tato skladba je na serveru, který už nepoužíváš
kept-why-gone = Na službě { $name } už není
kept-why-unknown = Tato verze Tafly nezná službu této skladby
kept-why-unreadable = Tuto skladbu nelze přečíst. Můžeš ji jen odebrat
