# queue panel
queue-title = Fila
queue-history = Histórico
queue-now-playing = Em reprodução
playing-open-lyrics = Abrir letras
lyrics-centre = Letras ao centro
lyrics-centre-leave = Voltar à capa
friends-title = Atividade dos amigos
friends-now = Agora
friends-row = { $name }: { $title }, { $artists }
friends-own-row = Você, { $name }: { $title }, { $artists }
friends-you = Você
friends-loading = A ver o que os seus amigos estão a ouvir…
friends-empty = Nenhum dos seus amigos está ativo
friends-empty-detail = As pessoas que segue aparecem aqui quando partilham o que ouvem.
friends-failed = Não foi possível carregar a atividade dos amigos
friends-failed-detail = O seu serviço de música disponibiliza-a de forma não oficial, por isso pode nem sempre funcionar.
queue-from = De
queue-from-radio = Rádio de { $name }
queue-next-in-queue = A seguir na fila
queue-up-next = A seguir
queue-reset = Repor
queue-clear = Limpar
queue-save = Guardar como playlist
player-add-to-playlist = Adicionar à playlist
queue-added-by = Adicionado por { $name }
queue-empty = A sua fila está vazia
queue-similar = Faixas semelhantes
queue-radio = Reprodução automática de faixas semelhantes
queue-recommended = Recomendada pelo aleatório inteligente
queue-return-playing = Voltar ao que está a tocar
queue-peek-next = A seguir
queue-peek-open = Abrir fila

# player bar
player-nothing-playing = Nada em reprodução
player-shuffle = Aleatório
player-shuffle-on = Aleatório ligado
player-shuffle-smart = Aleatório inteligente
player-repeat = Repetir
player-repeat-all = Repetir tudo
player-repeat-one = Repetir uma
player-mute = Silenciar
player-unmute = Ativar som
player-previous = Faixa anterior
player-next = Faixa seguinte
player-previous-station = Estação anterior
player-next-station = Estação seguinte
player-fullscreen = Em reprodução
player-fullscreen-leave = Sair de Em reprodução
player-time-left = -{ $time }
player-time-left-spoken = Faltam { $time }
devices-this-computer = Este computador
devices-connecting = A ligar…
player-away = A tocar em { $device }
player-away-connecting = A ligar a { $device }
player-away-here = Tocar aqui
devices-jam-join = Entrar numa Jam…
devices-jam-join-title = Entrar numa Jam
devices-jam-join-detail = Cole a ligação que um amigo partilhou consigo
devices-jam-link-hint = Ligação da Jam
devices-jam-start = Iniciar uma Jam
devices-jam-copy = Copiar ligação da Jam
devices-jam-code-menu = Mostrar código QR
devices-jam-code-title = Digitalize para entrar na Jam de { $host }
devices-jam-code-title-anonymous = Digitalize para entrar na Jam
devices-jam-code-close = Fechar
devices-jam-leave = Sair da Jam
devices-jam-end = Terminar Jam
devices-jam-host = Anfitrião
devices-jam-you = Você
devices-jam-remove = Remover
devices-jam-people = { $count ->
    [one] { $count } pessoa nesta Jam
   *[other] { $count } pessoas nesta Jam
    }
devices-jam-remove-member = Remover { $name }
devices-jam-invite-title = Entrar na Jam de { $host }?
devices-jam-invite-title-anonymous = Entrar nesta Jam?
devices-jam-invite-detail = { $count ->
    [one] { $count } pessoa já está nesta Jam.
   *[other] { $count } pessoas já estão nesta Jam.
}
devices-jam-invite-join = Entrar
player-sessions = Sessões
devices-spotify-jams = Jams do Spotify
devices-session-start = Iniciar uma Sessão
devices-session-join = Entrar numa Sessão…
devices-session-join-title = Entrar numa Sessão
devices-session-join-detail = Introduza o código que um amigo partilhou consigo
devices-session-join-confirm = Entrar
player-session-looking = A procurar { $name } no seu serviço
player-session-held = A aguardar que { $name } termine na Sessão
devices-session-code = Código da Sessão
devices-session-code-menu = Mostrar código da Sessão
devices-session-code-title = O código da sua Sessão
devices-session-code-detail = Qualquer pessoa com sessão iniciada no { $provider } pode entrar com este código
devices-session-code-detail-any = Qualquer pessoa pode entrar com este código, seja qual for o serviço em que ouve
devices-session-code-close = Concluído
devices-session-copy = Copiar código
devices-session-leave = Sair da Sessão
devices-session-end = Terminar Sessão
devices-session-reconnecting = A restabelecer a ligação…
devices-session-people = { $count ->
    [one] { $count } pessoa nesta Sessão
   *[other] { $count } pessoas nesta Sessão
    }
fullscreen-artwork = Capa
fullscreen-lyrics-beside = Capa e letras
fullscreen-panels = Vistas Em reprodução

# play button
play-pause = Pausar
play-stop = Parar
play-resume = Retomar
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Outro codec

# comments
comments-title = Comentários
comments-nothing = Toque algo para ler o que dizem os ouvintes
comments-unsupported = O serviço desta música não tem comentários
comments-failed = Não foi possível carregar os comentários
comments-empty = Ainda ninguém comentou esta música
comments-closed = Os comentários estão desativados para esta música
comments-loading = A carregar mais comentários…
comments-row = { $name }: { $text }
comments-row-at = { $name } em { $time }: { $text }
comments-play-from = Tocar a partir de { $time }
comments-reply = Responder
comments-delete = Eliminar
comments-artist = Artista
comments-liked-by = { $name } gosta disto
comments-replies = { $count ->
    [one] { $count } resposta
   *[other] { $count } respostas
}
comments-replies-hide = Ocultar respostas
comments-replies-more = Mais respostas
comments-read-more = Ler mais
comments-loading-replies = A carregar respostas…
comments-like = Gosto
comments-unlike = Remover gosto
comments-likes = { $count ->
    [one] { $count } gosto
   *[other] { $count } gostos
}
comments-count = { $count ->
    [one] { $count } comentário
   *[other] { $count } comentários
}
comments-reposts = { $count ->
    [one] { $count } republicação
   *[other] { $count } republicações
}
comments-repost = Republicar
comments-unrepost = Remover republicação
comments-count-thousands = { $value } mil
comments-count-millions = { $value } M
comments-write-hint = Escreva um comentário
comments-reply-hint = Escreva uma resposta
comments-replying = A responder a { $name }
comments-reply-cancel = Cancelar a resposta
comments-send = Enviar
comments-post-failed = Não foi possível publicar o comentário
comments-age-minutes = { $count ->
    [one] Há um minuto
   *[other] Há { $count } minutos
}
comments-age-hours = { $count ->
    [one] Há uma hora
   *[other] Há { $count } horas
}
comments-age-days = { $count ->
    [one] Há um dia
   *[other] Há { $count } dias
}
comments-age-weeks = { $count ->
    [one] Há uma semana
   *[other] Há { $count } semanas
}
comments-age-months = { $count ->
    [one] Há um mês
   *[other] Há { $count } meses
}
comments-age-years = { $count ->
    [one] Há um ano
   *[other] Há { $count } anos
}

# lyrics
lyrics-title = Letras
lyrics-idle = Toque algo para ver as letras
lyrics-loading = A procurar letras…
lyrics-missing = Nenhuma letra encontrada, lamentamos!
lyrics-instrumental = Esta música é instrumental
lyrics-failed = Não foi possível aceder ao serviço de letras
lyrics-follow = Voltar a acompanhar a música
lyrics-copy = Copiar letra
lyrics-source = Letras de { $source }
lyrics-source-local = Letras do ficheiro local
lyrics-writers = Escrita por { $writers }
lyrics-submitter = Enviadas por { $name }
lyrics-instrumental-break = Pausa instrumental
lyrics-translate = Traduzir a letra
lyrics-pack-fetching = A transferir { $language }…
lyrics-pack-fetching-size = A transferir { $language }, { $size } MB…
lyrics-pack-failed = Não foi possível transferir: { $language }
lyrics-pack-no-room = Não há espaço em disco para { $language }
lyrics-pack-stop = Parar a transferência
lyrics-translating = A traduzir…
lyrics-translating-stop = Parar e traduzir neste computador
lyrics-translate-again = Traduzir de novo
lyrics-large-wrong-key = O OpenRouter não aceita a chave, por isso traduz este computador
lyrics-large-no-credits = O saldo do OpenRouter acabou, por isso traduz este computador
lyrics-large-limit = O limite do OpenRouter foi atingido, por isso, para já, traduz este computador
lyrics-large-busy = O modelo está ocupado, por isso traduz este computador
lyrics-large-slow = O modelo demorou demasiado, por isso traduz este computador
lyrics-large-offline = Não há ligação ao OpenRouter, por isso traduz este computador
lyrics-large-refused = O modelo recusou esta letra, por isso traduz este computador
lyrics-large-privacy = As definições de privacidade do OpenRouter excluem este modelo, por isso traduz este computador
lyrics-large-muddled = A resposta do modelo não fazia sentido, por isso traduz este computador
lyrics-large-gone = O modelo escolhido já não existe, por isso traduz este computador. Escolha outro nas definições.
likers-one = { $first } gosta disto
likers-two = { $first } e { $second } gostam disto
likers-more = { $first }, { $second } e mais { $others ->
    [one] uma pessoa que segue gostam disto
   *[other] { $others } pessoas que segue gostam disto
}

mini-player-title = Mini leitor do Tafla
mini-player-new = Abrir mini leitor
mini-player-main = Mostrar janela principal

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Comando do Apple Music
player-apple-waiting = A aguardar a reprodução. Prima Reproduzir no Apple Music.
player-apple-connected = Ligado
player-apple-unavailable = O Windows não responde. A tentar novamente…
player-apple-disconnect = Ocultar o comando do Apple Music

phone-connected = Ligado
phone-connecting = A ligar…
phone-lost = Ligação perdida
phone-retry = Tentar novamente
phone-unpaired = Este telemóvel não está emparelhado
phone-unpaired-detail = Digitalize o código nas definições do Tafla no computador.
phone-nothing = Nada em reprodução
phone-play = Tocar
phone-pause = Pausar
phone-next = Seguinte
phone-previous = Anterior
phone-volume = Volume
phone-position = Posição
phone-queue = Fila
phone-queue-empty = A fila está vazia
phone-queue-more = e mais { $count }
phone-busy = Há demasiados telemóveis ligados
phone-outdated = Recarregue esta página
phone-live = Em direto
phone-now-playing = Em reprodução
phone-library = Biblioteca
phone-back = Voltar
phone-play-all = Tocar
phone-shuffle = Aleatório
phone-loading = A carregar…
phone-failed = Não foi possível carregar
phone-library-empty = Nenhuma playlist ainda
phone-list-empty = Nenhuma música aqui
phone-remote-title = Controlar pelo telemóvel
phone-remote-about = Abre uma página no navegador do telemóvel onde vê o que está a tocar e escolhe músicas, através da sua própria rede. Mantenha isto desligado em redes Wi-Fi públicas, pois a ligação não é encriptada.
phone-remote-turn-on = Ligar
phone-remote-settings = Definições do comando
