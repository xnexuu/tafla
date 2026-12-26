# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Playlist do Tafla
menu-tafla-playlists = Playlists do Tafla
menu-tafla-playlists-detail = Aceitam músicas de todos os serviços
menu-new-tafla-playlist = Nova playlist do Tafla
menu-service-playlists = Playlists do { $name }
menu-service-playlists-detail = Aceitam apenas músicas do { $name }
menu-new-service-playlist = Nova playlist no { $name }
playlist-create-in-tafla = Ficará no Tafla e aceitará músicas de todos os serviços
playlist-create-on-service = Ficará no { $name } e aceitará apenas músicas de lá
toast-track-held = Já está em { $name }
kept-turn-on = Ativar
kept-unnamed = Música do { $name }
kept-unnamed-unknown = Música de outro serviço

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } música desta playlist é de outro serviço. Ative “Todos os serviços num só” para a tocar
   *[other] { $count } músicas desta playlist são de outros serviços. Ative “Todos os serviços num só” para as tocar
}
kept-away-signed-out = { $count ->
    [one] { $count } música desta playlist é do { $name }. Inicie sessão no { $name } para a tocar
   *[other] { $count } músicas desta playlist são do { $name }. Inicie sessão no { $name } para as tocar
}
kept-away-main-only = { $count ->
    [one] { $count } música desta playlist é do { $name }, que só toca como serviço principal
   *[other] { $count } músicas desta playlist são do { $name }, que só toca como serviço principal
}
kept-away-offline = { $count ->
    [one] { $count } música desta playlist precisa de ligação
   *[other] { $count } músicas desta playlist precisam de ligação
}
kept-away-other-server = { $count ->
    [one] { $count } música desta playlist está num servidor que já não utiliza
   *[other] { $count } músicas desta playlist estão num servidor que já não utiliza
}
kept-away-gone = { $count ->
    [one] { $count } música desta playlist já não está no respetivo serviço
   *[other] { $count } músicas desta playlist já não estão no respetivo serviço
}
kept-away-unknown = { $count ->
    [one] { $count } música desta playlist é de um serviço que esta versão do Tafla não conhece
   *[other] { $count } músicas desta playlist são de serviços que esta versão do Tafla não conhece
}
kept-away-unreadable = { $count ->
    [one] { $count } música desta playlist não pode ser lida
   *[other] { $count } músicas desta playlist não podem ser lidas
}

# on one song that cannot play now
kept-why-switch-off = Do { $name }. Ative “Todos os serviços num só” para a tocar
kept-why-signed-out = Inicie sessão no { $name } para tocar esta música
kept-why-main-only = O { $name } só toca como serviço principal
kept-why-offline = Esta música precisa de ligação
kept-why-other-server = Esta música está num servidor que já não utiliza
kept-why-gone = Já não está no { $name }
kept-why-unknown = Esta versão do Tafla não conhece o serviço desta música
kept-why-unreadable = Não é possível ler esta música. Só a pode remover
