# playlists kept in Tafla
kept-owner = Tafla
kind-tafla-playlist = Playlist do Tafla
menu-tafla-playlists = Playlists do Tafla
menu-tafla-playlists-detail = Aceitam músicas de todos os serviços
menu-new-tafla-playlist = Nova playlist do Tafla
menu-service-playlists = Playlists do { $name }
menu-service-playlists-detail = Aceitam apenas músicas do { $name }
menu-new-service-playlist = Nova playlist no { $name }
playlist-create-in-tafla = Ela ficará no Tafla e aceitará músicas de todos os serviços
playlist-create-on-service = Ela ficará no { $name } e aceitará apenas músicas de lá
toast-track-held = Já está em { $name }
kept-turn-on = Ativar
kept-unnamed = Música do { $name }
kept-unnamed-unknown = Música de outro serviço

# above a playlist and in the toast on play, for the songs that cannot play now
kept-away-switch-off = { $count ->
    [one] { $count } música desta playlist é de outro serviço. Ative “Todos os serviços em um” para tocá-la
   *[other] { $count } músicas desta playlist são de outros serviços. Ative “Todos os serviços em um” para tocá-las
}
kept-away-signed-out = { $count ->
    [one] { $count } música desta playlist é do { $name }. Entre no { $name } para tocá-la
   *[other] { $count } músicas desta playlist são do { $name }. Entre no { $name } para tocá-las
}
kept-away-main-only = { $count ->
    [one] { $count } música desta playlist é do { $name }, que só toca como serviço principal
   *[other] { $count } músicas desta playlist são do { $name }, que só toca como serviço principal
}
kept-away-offline = { $count ->
    [one] { $count } música desta playlist precisa de conexão
   *[other] { $count } músicas desta playlist precisam de conexão
}
kept-away-other-server = { $count ->
    [one] { $count } música desta playlist está em um servidor que você não usa mais
   *[other] { $count } músicas desta playlist estão em um servidor que você não usa mais
}
kept-away-gone = { $count ->
    [one] { $count } música desta playlist não está mais no serviço dela
   *[other] { $count } músicas desta playlist não estão mais no serviço delas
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
kept-why-switch-off = Do { $name }. Ative “Todos os serviços em um” para tocar
kept-why-signed-out = Entre no { $name } para tocar esta música
kept-why-main-only = O { $name } só toca como serviço principal
kept-why-offline = Esta música precisa de conexão
kept-why-other-server = Esta música está em um servidor que você não usa mais
kept-why-gone = Não está mais no { $name }
kept-why-unknown = Esta versão do Tafla não conhece o serviço desta música
kept-why-unreadable = Não é possível ler esta música. Você só pode removê-la
