members-title = Membros
members-empty = Inicie ou entre numa Sessão para ver quem está a ouvir consigo
members-picked = Pôs na fila a música que está a tocar
members-listens-on = { $name }, a ouvir no { $service }

participants-title = Participantes
participants-open = Mostrar participantes
participants-two = { $first } e { $second }
participants-more = { $first }, { $second } e mais { $others }
participants-you = { $name } (você)
participants-creator = Criou a playlist
participants-contributor = Colabora
participants-viewer = Pode ouvir
participants-added = { $count ->
    [0] Nenhuma música adicionada
    [one] { $count } música
   *[other] { $count } músicas
}
participants-profile = Abrir perfil
participants-incomplete = Pode faltar aqui quem ainda não adicionou nada.
participants-open-in = Abrir no { $service }
playlist-invite = Copiar convite
playlist-leave = Sair da playlist

# login
login-restoring = A verificar a sua sessão guardada…
login-authorizing = A aguardar autorização no seu navegador…
login-browser-confirmed = Sessão iniciada. Pode voltar ao Tafla.
login-signed-in = Sessão iniciada como { $name }
login-failed-title = Falha ao iniciar sessão
login-window-title = Iniciar sessão no { $provider }
challenge-window-title = Mostre ao { $provider } que não é um robô
login-problem-region = O Spotify não abrirá uma sessão a partir do país onde está. Inicie sessão a partir do seu país de origem ou altere o país na sua conta do Spotify.
login-problem-credentials = A sua sessão guardada deste serviço já não é válida. Inicie sessão novamente para continuar.
login-problem-password = O servidor não aceitou esse utilizador e palavra-passe. Verifique-os e tente novamente.
login-problem-server = O Tafla não conseguiu ligar-se a esse servidor. Verifique o endereço e a porta, se o servidor está a funcionar e, num endereço https, se o respetivo certificado é de confiança.
login-problem-network = O Tafla não conseguiu aceder ao serviço de música. Verifique a sua ligação à internet e tente novamente.
login-problem-blocked = O serviço de música está a recusar ligações da sua rede. Se usa uma VPN, experimente outro servidor ou desligue-a.
login-problem-cancelled = O início de sessão não foi aprovado no navegador ou o tempo esgotou. Recomece para concluir.
login-problem-refused = O Spotify recusou o início de sessão. Aguarde um momento e tente novamente.
login-problem-window = Não foi possível abrir a janela de início de sessão. Precisa do Microsoft Edge WebView2. Instale ou atualize o WebView2 a partir do site da Microsoft, ou opte por colar os cookies manualmente.
login-problem-premium = O Tafla usa o Spotify Premium para reproduzir, e esta conta não tem esse plano. Inicie sessão com uma conta Premium para continuar.
login-problem-subscription = Este ID Apple não tem nenhuma subscrição ativa.
login-subscription-check = Verificar o Apple Music
login-sign-in = Iniciar sessão com { $provider }
login-connect-cookies = Colar cookies manualmente
login-cookie-open = Abrir { $provider }
login-cookie-submit = Continuar
login-cookie-hint = Cole o cabeçalho Cookie aqui
login-cookie-step-1 = Aceda a music.youtube.com e certifique-se de que tem sessão iniciada. Funciona melhor numa janela anónima.
login-cookie-step-2 = Prima F12, abra o separador Rede e recarregue a página.
login-cookie-step-3 = Selecione qualquer pedido chamado "browse" ou "next".
login-cookie-step-4 = Em Cabeçalhos, encontre Cookie em Cabeçalhos do pedido, clique com o botão direito e copie o valor.
login-cookie-step-note = Cole o valor completo, incluindo SAPISID e __Secure-3PAPISID.
login-cookie-header-title = Cole os seus cookies do { $provider } para concluir o início de sessão
login-cookie-apple-step-3 = Selecione qualquer pedido para { $site }.
login-cookie-apple-note = Cole o valor completo, incluindo { $cookie }.
login-cookie-named-title = Cole o seu cookie do { $provider } para concluir o início de sessão
login-cookie-named-hint = Cole o valor do cookie aqui
login-cookie-named-step-1 = Aceda a { $site } e certifique-se de que tem sessão iniciada.
login-cookie-named-step-2 = Prima F12 e abra o separador Armazenamento no Firefox ou o separador Aplicação no Chrome.
login-cookie-named-step-3 = Expanda Cookies, selecione { $site } e encontre o cookie chamado { $cookie }.
login-cookie-named-step-4 = Faça duplo clique no valor e copie-o.
login-cookie-named-note = Só o valor de { $cookie } já basta. Um cabeçalho Cookie inteiro copiado do separador Rede também funciona.
login-guest-title = Modo convidado
login-guest-use = Usar modo convidado
login-device-code = Introduza este código em { $url }
login-server-title = Ligue-se ao seu servidor Subsonic
login-server-detail = Navidrome, Gonic ou qualquer servidor OpenSubsonic.
login-subsonic-hint = Para Navidrome, Gonic e qualquer outro servidor OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Ligar ao Jellyfin
login-jellyfin-detail = Inicie sessão com a sua conta Jellyfin.
login-quick-connect = Iniciar sessão com o Quick Connect
login-username-hint = Utilizador
login-password-hint = Palavra-passe
login-server-submit = Iniciar sessão
login-server-edit-title = Editar servidor
login-password-keep = Deixe vazio para manter a palavra-passe atual.
login-connection-name = Nome
login-connection-name-hint = Servidor de casa
login-account-title = Escolha uma conta
login-account-detail = Esta sessão está iniciada em mais de uma conta Google. Escolha qual o Tafla deve usar.
login-profile-title = Escolha um perfil
login-profile-detail = Esta conta tem mais de um perfil. Escolha qual o Tafla deve usar.
login-server-pick-title = Escolha um servidor
login-server-pick-detail = Esta conta Plex pode usar mais de um servidor. Escolha a partir de qual o Tafla deve tocar.
login-library-title = Escolha uma biblioteca de música
login-library-detail = Este servidor tem mais de uma biblioteca de música. Escolha qual o Tafla deve mostrar.
login-choose-title = Iniciar sessão no { $provider }
login-choose-detail = Escolha como iniciar sessão no { $provider }.
login-providers = Serviços de música
login-welcome-title = Boas-vindas ao Tafla
login-welcome-detail = Pode adicionar mais serviços mais tarde nas Definições.
login-headline = Toda a sua música
login-spotify-detail = Ligue a sua conta Spotify Premium. O início de sessão abre no navegador, na página do próprio Spotify.
login-connect-spotify = Ligar o Spotify
login-other-services = Outros serviços
login-or = ou
login-offline-title = Offline
login-offline-use = Continuar offline

# album and playlist pages

# playlist folder page
folder-empty = Esta pasta está vazia
folder-missing = Esta pasta já não está na sua biblioteca

# artist page
artist-eyebrow = Artista
artist-monthly-listeners = { $count ->
    [one] { $value } ouvinte mensal
   *[other] { $value } ouvintes mensais
}
artist-followers = { $count ->
    [one] { $value } seguidor
   *[other] { $value } seguidores
}
artist-popular = Populares
artist-popular-empty = Nada para tocar deste artista ainda
artist-favorite-songs = As suas músicas favoritas
artist-favorite-songs-count = { $count ->
    [one] { $count } música nas suas Favoritas
   *[other] { $count } músicas nas suas Favoritas
}
artist-releases = Lançamentos
release-countdown-heading = Contagem decrescente
release-countdown-left =
    Sai dentro de { $days ->
        [one] { $days } dia
       *[other] { $days } dias
    }, { $hours ->
        [one] { $hours } hora
       *[other] { $hours } horas
    }, { $minutes ->
        [one] { $minutes } minuto
       *[other] { $minutes } minutos
    } e { $seconds ->
        [one] { $seconds } segundo
       *[other] { $seconds } segundos
    }
release-countdown-days = { $count ->
        [one] Dia
       *[other] Dias
    }
release-countdown-hours = { $count ->
        [one] Hora
       *[other] Horas
    }
release-countdown-minutes = { $count ->
        [one] Minuto
       *[other] Minutos
    }
release-countdown-seconds = { $count ->
        [one] Segundo
       *[other] Segundos
    }
artist-filter-all = Tudo
artist-filter-singles = Singles
artist-filter-eps = EPs
artist-playlists = Playlists
artist-appears-on = Aparece em
album-also-like = Também pode gostar
album-more-by = Mais de { $artist }
album-similar-artists = Artistas semelhantes
album-label = ℗ { $label }
album-disc = Disco { $number }
album-disc-work = Disco { $number } · { $work }
album-other-tracks = Outras faixas

# user profile page
user-eyebrow = Perfil
user-followers = { $count ->
    [one] { $value } seguidor
   *[other] { $value } seguidores
}
user-following = { $count ->
   *[other] { $value } a seguir
}
user-follow = Seguir
user-followed = A seguir
user-unfollow = Deixar de seguir
user-playlists = Playlists públicas
user-playlists-empty = Nenhuma playlist pública ainda

# home page
home-greeting-morning = Bom dia
home-greeting-afternoon = Boa tarde
home-greeting-evening = Boa noite
home-quick-picks = Escolhas rápidas
home-quick-picks-empty = Marque algumas músicas como favoritas e elas aparecerão aqui
home-recently-added = Adicionados recentemente
home-newest-releases = Lançamentos mais recentes
home-recently-played = Tocados recentemente
home-suggested = Músicas por descobrir
home-most-played = Mais tocadas
home-favorite-albums = Álbuns favoritos
home-artists = Artistas
home-collection-albums = Álbuns da sua coleção

# powerbar (quick search)
powerbar-title = Pesquisa rápida
powerbar-open = Abrir
powerbar-queue = Adicionar à fila
powerbar-song = Ir para a música
powerbar-mine = Na sua biblioteca
powerbar-others = No { $name }

# search page
search-placeholder = O que quer ouvir?
search-browse = Explorar
search-submit = Pesquisar
search-open-link = Abrir ligação no Tafla
search-recent = Pesquisas recentes
search-forget = Remover do histórico
genre-empty = Nada para mostrar aqui ainda
genre-featured = Em destaque
search-best-match = Melhor resultado
search-no-matches = Nenhum resultado
search-results = Resultados
search-artists = Artistas
search-albums-playlists = Álbuns e playlists
search-songs-stations = Músicas e estações de rádio
search-services = Serviços nestes resultados
search-also-on = Também no { $name }
search-plays-from = Toca a partir do { $name }
search-services-all = Todos
search-service-count = { $name } · { $count }
search-service-asking = A pesquisar no { $name }…
search-service-waiting = Ainda a pesquisar…
search-service-found = { $name }: { $count ->
    [0] nada encontrado
    [one] { $count } resultado
   *[other] { $count } resultados
}
search-service-lost = Não é possível aceder ao { $name } neste momento. Clique para tentar novamente
search-service-checked = O { $name } quer confirmar que é uma pessoa. Clique para fazer a verificação
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } música na Biblioteca
       *[other] { $count } músicas na Biblioteca
    }

# song page
song-eyebrow = Música
song-view-album = Ver álbum
song-on-album = No álbum { $album }
song-similar = Mais como esta
song-waveform = Forma de onda
song-yours = A sua atividade
song-yours-plays = { $count ->
    [one] Tocada uma vez
   *[other] Tocada { $count } vezes
}
song-yours-liked = Adicionada às Favoritas: { $date }
song-yours-playlists = { $count ->
    [one] Na sua playlist
   *[other] Nas suas playlists
}
song-show-in-folder = Mostrar na pasta
song-album-artist = Artista do álbum
song-streams-count = { $count ->
    [one] { $shown } reprodução
   *[other] { $shown } reproduções
}
song-description = Descrição
song-position = Posição
song-label = Editora
song-credits = Créditos
song-performed-by = Interpretada por
song-credits-performance = Interpretação
song-credits-writing = Composição e letra
song-credits-production = Produção e engenharia de som
song-credits-sources = Fontes
song-role-main-artist = Artista principal
song-role-featured-artist = Participação especial
song-role-performer = Intérprete
song-role-remixer = Remistura
song-role-actor = Representação
song-role-conductor = Direção de orquestra
song-role-orchestra = Orquestra
song-role-composer = Composição
song-role-lyricist = Letra
song-role-writer = Autoria
song-role-arranger = Arranjos
song-role-producer = Produção
song-role-co-producer = Coprodução
song-role-mixing-engineer = Mistura
song-role-mastering-engineer = Masterização
song-role-recording-engineer = Gravação
song-role-engineer = Engenharia de som
song-role-publisher = Editora
song-role-assistant-engineer = Assistência de engenharia de som
song-role-executive-producer = Produção executiva
song-role-vocalist = Voz
song-role-background-vocalist = Coros
song-role-programmer = Programação
song-role-soloist = Solista
song-role-choir = Coro
song-role-chorus-master = Direção do coro
song-role-concertmaster = Concertino
song-tempo = Andamento
song-language = Idioma
song-explicit = Explícito
song-local = Ficheiro local
artist-about = Sobre o artista
artist-about-fallback = Explore as músicas e lançamentos populares do artista.
artist-about-open = Ir para o artista
song-copyright = © { $notice }
track-row-name = { $title } de { $artists }

# tags
tags-edit-title = Editar etiquetas
tags-sheet-song = Música
tags-sheet-album = Álbum
tags-sheet-details = Detalhes
tags-title = Título
tags-artist = Artista
tags-artists = Artistas
tags-add-artist = Adicionar um artista
tags-remove-artist = Remover este artista
tags-track = Número da faixa
tags-track-total = Faixas no lançamento
tags-disc = Número do disco
tags-disc-total = Discos no lançamento
tags-album = Álbum
tags-album-artist = Artista do álbum
tags-album-artists = Artistas do álbum
tags-year = Ano
tags-genre = Género
tags-composer = Compositor
tags-publisher = Editora
tags-isrc = ISRC
tags-comment = Comentário
tags-keep-dates = Manter data do ficheiro

# New releases
releases-eyebrow = De artistas que segue
releases-checking = A verificar artistas: { $done } de { $total }
releases-filters = Tipos de lançamento
releases-filter-albums = Álbuns
releases-filter-singles = Singles e EPs
releases-filter-compilations = Compilações
releases-filter-appears-on = Aparece em
releases-empty = Nenhum lançamento dos artistas que segue neste período.
releases-no-artists = Siga artistas para ver aqui os seus novos lançamentos.
releases-filtered = Nenhum lançamento destes tipos.
releases-not-loaded = Não foi possível carregar os novos lançamentos.
releases-load-more = Carregar mais
releases-this-week = Esta semana
releases-last-week = Semana passada
releases-month = { $month ->
    [1] Janeiro
    [2] Fevereiro
    [3] Março
    [4] Abril
    [5] Maio
    [6] Junho
    [7] Julho
    [8] Agosto
    [9] Setembro
    [10] Outubro
    [11] Novembro
   *[12] Dezembro
}
releases-month-year = { releases-month } de { $year }
releases-unsupported = Este serviço ainda não suporta os Novos lançamentos.
releases-guest = Os Novos lançamentos não estão disponíveis no modo convidado. Sem uma conta com sessão iniciada, o Tafla não consegue ver que artistas segue.
releases-offline = Volte a ligar-se à internet para acabar de carregar os novos lançamentos.
releases-incomplete = Não foi possível carregar os lançamentos de alguns artistas.

statistics-title = As suas estatísticas
statistics-periods = Período
statistics-period-week = Semana
statistics-period-month = Mês
statistics-period-year = Ano
statistics-period-all = Desde sempre
statistics-listened-week = Tempo de audição esta semana
statistics-listened-month = Tempo de audição este mês
statistics-listened-year = Tempo de audição este ano
statistics-listened-all = Tempo de audição total
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = Mais { $time } do que por esta altura { $period ->
    [week] na semana passada
    [month] no mês passado
   *[year] no ano passado
}
statistics-less = Menos { $time } do que por esta altura { $period ->
    [week] na semana passada
    [month] no mês passado
   *[year] no ano passado
}
statistics-same = O mesmo que por esta altura { $period ->
    [week] na semana passada
    [month] no mês passado
   *[year] no ano passado
}
statistics-plays = { $count ->
    [one] reprodução
   *[other] reproduções
}
statistics-songs = { $count ->
    [one] música diferente
   *[other] músicas diferentes
}
statistics-peak = Quando ouve mais
statistics-chart-days = Tempo de audição por dia
statistics-chart-months = Tempo de audição por mês
statistics-chart-hours = Tempo de audição por hora do dia
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artistas mais tocados
statistics-top-songs = Músicas mais tocadas
statistics-top-albums = Álbuns mais tocados
statistics-empty = Ainda é pouco para fazer contas
statistics-empty-detail = Ouça algumas músicas, e os seus artistas, músicas e álbuns favoritos aparecerão aqui.
statistics-not-loaded = Não foi possível carregar as estatísticas.
statistics-note = Conta o que toca no Tafla e, noutros dispositivos, só enquanto o Tafla está aberto.
statistics-note-since = { statistics-note } A contar desde { $date }.
statistics-estimated = O tempo de audição até { $date } é uma estimativa a partir do seu histórico de reprodução.
statistics-earlier = Anterior
statistics-later = Seguinte
statistics-listened = Tempo de audição
statistics-listened-range = Tempo de audição: { $range }
statistics-day = { $weekday }, { $day } de { $month }
statistics-with-year = { $when } de { $year }
statistics-range-month = { $from }–{ $to } de { $month }
statistics-range-months = { $from } de { $first } – { $to } de { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = Mais { $time } do que { $period ->
    [week] na semana
    [month] no mês
   *[year] no ano
} anterior
statistics-less-before = Menos { $time } do que { $period ->
    [week] na semana
    [month] no mês
   *[year] no ano
} anterior
statistics-same-before = O mesmo que { $period ->
    [week] na semana
    [month] no mês
   *[year] no ano
} anterior
statistics-share = { $percent }% { $period ->
    [week] da semana inteira
    [month] do mês inteiro
    [year] do ano inteiro
   *[all] de tudo o que ouviu
}
statistics-back = Voltar ao período completo
statistics-back-hours = Voltar a todas as horas
statistics-day-ahead = Este dia ainda está para vir
statistics-month-ahead = Este mês ainda está para vir
statistics-quiet = Tudo em silêncio por aqui
statistics-quiet-day = Nada tocou nesse dia.
statistics-quiet-then = Nada tocou nessa altura.
statistics-quiet-hour = Nada tocou a esta hora.
statistics-quiet-yet = Ainda nada tocou. Ponha algo a tocar e aparecerá aqui.
statistics-open-history = Abre o seu histórico de reprodução
statistics-show-songs = Mostra a classificação completa das músicas
statistics-open-day = Mostra esse dia
statistics-order = Ordem
statistics-order-plays = Reproduções
statistics-order-time = Tempo
statistics-long-artists = Artistas que ouviu durante mais tempo
statistics-long-songs = Músicas que ouviu durante mais tempo
statistics-long-albums = Álbuns que ouviu durante mais tempo
statistics-show-all = Mostrar tudo ({ $count })
statistics-play-top = Tocar o top { $count }
statistics-save = Guardar como playlist
statistics-days = { $count ->
    [one] { $count } dia
   *[other] { $count } dias
}
statistics-streak = seguidos com música, o seu recorde é de { $longest }
statistics-streak-record = seguidos com música, é o seu recorde!
statistics-streak-longest = seguidos com música, a sua maior série
statistics-busiest = Quando ouviu mais: { $time }
statistics-newcomers = { $count ->
    [one] artista que ouviu pela primeira vez
   *[other] artistas que ouviu pela primeira vez
}
song-fans = Fãs
song-fans-boards = Tabela de fãs
song-fans-top = Top
song-fans-first = Primeiros
song-fans-top-caption = Quem mais a ouviu
song-fans-first-caption = Quem mais a ouviu { $days ->
    [one] no primeiro dia
   *[other] nos primeiros { $days } dias
}
song-fan-plays = { $count ->
    [one] { $shown } reprodução
   *[other] { $shown } reproduções
}
