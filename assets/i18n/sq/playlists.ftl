# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Listë luajtjeje e Tafla-s
menu-tafla-playlists = Listat e Tafla-s
menu-tafla-playlists-detail = Pranojnë këngë nga çdo shërbim
menu-new-tafla-playlist = Listë e re e Tafla-s
menu-service-playlists = Listat në { $name }
menu-service-playlists-detail = Pranojnë vetëm këngë nga { $name }
menu-new-service-playlist = Listë e re në { $name }
playlist-create-in-tafla = Do të ruhet në Tafla dhe do të pranojë këngë nga çdo shërbim
playlist-create-on-service = Do të ruhet në { $name } dhe do të pranojë vetëm këngë prej andej
toast-track-held = Është tashmë në { $name }
kept-turn-on = Aktivizo
kept-unnamed = Këngë nga { $name }
kept-unnamed-unknown = Këngë nga një shërbim tjetër

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } këngë në këtë listë është nga një shërbim tjetër. Aktivizo “Të gjitha shërbimet në një” për ta luajtur
   *[other] { $count } këngë në këtë listë janë nga shërbime të tjera. Aktivizo “Të gjitha shërbimet në një” për t'i luajtur
}
kept-away-signed-out = { $count ->
    [one] { $count } këngë në këtë listë është nga { $name }. Hyr në { $name } për ta luajtur
   *[other] { $count } këngë në këtë listë janë nga { $name }. Hyr në { $name } për t'i luajtur
}
kept-away-main-only = { $count ->
    [one] { $count } këngë në këtë listë është nga { $name }, që luhet vetëm si shërbimi kryesor
   *[other] { $count } këngë në këtë listë janë nga { $name }, që luhet vetëm si shërbimi kryesor
}
kept-away-offline = { $count ->
    [one] { $count } këngë në këtë listë ka nevojë për lidhje
   *[other] { $count } këngë në këtë listë kanë nevojë për lidhje
}
kept-away-other-server = { $count ->
    [one] { $count } këngë në këtë listë është në një server që nuk e përdor më
   *[other] { $count } këngë në këtë listë janë në një server që nuk e përdor më
}
kept-away-gone = { $count ->
    [one] { $count } këngë në këtë listë nuk është më në shërbimin e saj
   *[other] { $count } këngë në këtë listë nuk janë më në shërbimin e tyre
}
kept-away-unknown = { $count ->
    [one] { $count } këngë në këtë listë është nga një shërbim që ky version i Tafla-s nuk e njeh
   *[other] { $count } këngë në këtë listë janë nga shërbime që ky version i Tafla-s nuk i njeh
}
kept-away-unreadable = { $count ->
    [one] { $count } këngë në këtë listë nuk mund të lexohet
   *[other] { $count } këngë në këtë listë nuk mund të lexohen
}

# on one song that cannot play now
kept-why-switch-off = Nga { $name }. Aktivizo “Të gjitha shërbimet në një” për ta luajtur
kept-why-signed-out = Hyr në { $name } për ta luajtur këtë këngë
kept-why-main-only = { $name } luhet vetëm si shërbimi kryesor
kept-why-offline = Kjo këngë ka nevojë për lidhje
kept-why-other-server = Kjo këngë është në një server që nuk e përdor më
kept-why-gone = Nuk është më në { $name }
kept-why-unknown = Ky version i Tafla-s nuk e njeh shërbimin e kësaj kënge
kept-why-unreadable = Kjo këngë nuk mund të lexohet. Mund vetëm ta heqësh
