members-title = Participantes
members-empty = Inicie uma sessão ou entre em uma para ver quem está ouvindo com você
members-picked = Adicionou à fila a música que está tocando
members-listens-on = { $name }, ouvindo no { $service }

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
participants-incomplete = Quem ainda não adicionou nada pode não aparecer aqui.
participants-open-in = Abrir no { $service }
playlist-invite = Copiar link de convite
playlist-leave = Sair da playlist

# login
login-restoring = Verificando sua sessão salva…
login-authorizing = Aguardando autorização no seu navegador…
login-browser-confirmed = Login concluído. Você já pode voltar ao Tafla.
login-signed-in = Conectado como { $name }
login-failed-title = Falha no login
login-window-title = Entrar no { $provider }
challenge-window-title = Mostre ao { $provider } que você não é um robô
login-problem-region = O Spotify não abrirá uma sessão do país onde você está. Faça login do seu país de origem ou altere o país na sua conta do Spotify.
login-problem-credentials = Sua sessão salva deste serviço não é mais válida. Faça login novamente para continuar.
login-problem-password = O servidor não aceitou esse nome de usuário e senha. Confira os dados e tente novamente.
login-problem-server = O Tafla não conseguiu se conectar a esse servidor. Confira o endereço e a porta, se o servidor está no ar e, em um endereço https, se o certificado dele é confiável.
login-problem-network = O Tafla não conseguiu acessar o serviço de música. Verifique sua conexão com a internet e tente novamente.
login-problem-blocked = O serviço de música está recusando conexões da sua rede. Se você usa uma VPN, tente outro servidor ou desative-a.
login-problem-cancelled = O login não foi aprovado no navegador ou o tempo esgotou. Recomece para finalizar.
login-problem-refused = O Spotify recusou o login. Aguarde um momento e tente novamente.
login-problem-window = A janela de login não pôde ser aberta. Ela precisa do Microsoft Edge WebView2. Instale ou atualize o WebView2 pelo site da Microsoft, ou escolha colar os cookies manualmente.
login-problem-premium = O Tafla usa o Spotify Premium para reproduzir, e esta conta não possui o plano. Faça login com uma conta Premium para continuar.
login-problem-subscription = Este ID Apple não tem uma assinatura ativa.
login-subscription-check = Verificar Apple Music
login-sign-in = Entrar com { $provider }
login-connect-cookies = Colar cookies manualmente
login-cookie-open = Abrir { $provider }
login-cookie-submit = Continuar
login-cookie-hint = Cole o cabeçalho Cookie aqui
login-cookie-step-1 = Acesse music.youtube.com e certifique-se de estar conectado. Funciona melhor em uma janela anônima.
login-cookie-step-2 = Pressione F12, abra a guia Rede e recarregue a página.
login-cookie-step-3 = Selecione qualquer requisição chamada "browse" ou "next".
login-cookie-step-4 = Em Cabeçalhos, encontre Cookie em Cabeçalhos da Requisição, clique com o botão direito e copie o valor.
login-cookie-step-note = Cole o valor completo abaixo: o painel Cookies da requisição não é suficiente, pois o valor precisa conter SAPISID e __Secure-3PAPISID.
login-cookie-header-title = Cole seus cookies do { $provider } para concluir o login
login-cookie-apple-step-3 = Selecione qualquer requisição para { $site }.
login-cookie-apple-note = Cole o valor completo, incluindo { $cookie }.
login-cookie-named-title = Cole seu cookie do { $provider } para concluir o login
login-cookie-named-hint = Cole o valor do cookie aqui
login-cookie-named-step-1 = Acesse { $site } e certifique-se de estar conectado.
login-cookie-named-step-2 = Pressione F12 e abra a guia Armazenamento no Firefox ou a guia Aplicativo no Chrome.
login-cookie-named-step-3 = Expanda Cookies, selecione { $site } e encontre o cookie chamado { $cookie }.
login-cookie-named-step-4 = Clique duas vezes no valor e copie-o.
login-cookie-named-note = Só o valor de { $cookie } já basta. Um cabeçalho Cookie inteiro copiado da guia Rede também funciona.
login-guest-title = Modo convidado
login-guest-use = Usar modo convidado
login-device-code = Digite este código em { $url }
login-server-title = Conecte-se ao seu servidor Subsonic
login-server-detail = Navidrome, Gonic ou qualquer servidor OpenSubsonic.
login-subsonic-hint = Para Navidrome, Gonic e qualquer outro servidor OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Conectar ao Jellyfin
login-jellyfin-detail = Entre com sua conta do Jellyfin.
login-quick-connect = Entrar com Quick Connect
login-username-hint = Usuário
login-password-hint = Senha
login-server-submit = Entrar
login-server-edit-title = Editar servidor
login-password-keep = Deixe em branco para manter a senha atual.
login-connection-name = Nome
login-connection-name-hint = Servidor de casa
login-account-title = Escolha uma conta
login-account-detail = Esta sessão está conectada a mais de uma conta Google. Escolha qual o Tafla deve usar.
login-profile-title = Escolha um perfil
login-profile-detail = Esta conta tem mais de um perfil. Escolha qual o Tafla deve usar.
login-server-pick-title = Escolha um servidor
login-server-pick-detail = Esta conta do Plex pode usar mais de um servidor. Escolha de qual o Tafla deve tocar.
login-library-title = Escolha uma biblioteca de música
login-library-detail = Este servidor tem mais de uma biblioteca de música. Escolha qual o Tafla deve mostrar.
login-choose-title = Entrar no { $provider }
login-choose-detail = Escolha como entrar no { $provider }.
login-providers = Serviços de música
login-welcome-title = Boas-vindas ao Tafla
login-welcome-detail = Você pode adicionar mais serviços depois nas configurações.
login-headline = Toda a sua música
login-spotify-detail = Conecte sua conta do Spotify Premium. O login abre no seu navegador, na página do próprio Spotify.
login-connect-spotify = Conectar o Spotify
login-other-services = Outros serviços
login-or = ou
login-offline-title = Offline
login-offline-use = Continuar offline

# album and playlist pages

# playlist folder page
folder-empty = Esta pasta está vazia
folder-missing = Esta pasta não está mais na sua biblioteca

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
artist-favorite-songs = Suas músicas favoritas
artist-favorite-songs-count = { $count ->
    [one] { $count } música nas suas Favoritas
   *[other] { $count } músicas nas suas Favoritas
}
artist-releases = Lançamentos
release-countdown-heading = Contagem regressiva para o lançamento
release-countdown-left =
    Sai em { $days ->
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
album-also-like = Você também pode gostar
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
   *[other] { $value } seguindo
}
user-follow = Seguir
user-followed = Seguindo
user-unfollow = Deixar de seguir
user-playlists = Playlists públicas
user-playlists-empty = Nenhuma playlist pública ainda

# home page
home-greeting-morning = Bom dia
home-greeting-afternoon = Boa tarde
home-greeting-evening = Boa noite
home-quick-picks = Escolhas rápidas
home-quick-picks-empty = Curta algumas músicas e elas aparecerão aqui
home-recently-added = Adicionados recentemente
home-newest-releases = Lançamentos mais recentes
home-recently-played = Tocados recentemente
home-suggested = Músicas para descobrir
home-most-played = Mais ouvidas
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
search-placeholder = O que você quer ouvir?
search-browse = Explorar
search-submit = Buscar
search-open-link = Abrir link no Tafla
search-recent = Buscas recentes
search-forget = Remover do histórico
genre-empty = Nada para mostrar aqui ainda
genre-featured = Destaques
search-best-match = Melhor resultado
search-no-matches = Nenhum resultado
search-results = Resultados
search-artists = Artistas
search-albums-playlists = Álbuns e playlists
search-songs-stations = Músicas e estações de rádio
search-services = Serviços nestes resultados
search-also-on = Também no { $name }
search-plays-from = Toca pelo { $name }
search-services-all = Todos
search-service-count = { $name } · { $count }
search-service-asking = Buscando no { $name }…
search-service-waiting = Ainda buscando…
search-service-found = { $name }: { $count ->
    [0] nada encontrado
    [one] { $count } resultado
   *[other] { $count } resultados
}
search-service-lost = Não é possível acessar o { $name } agora. Clique para tentar de novo
search-service-checked = O { $name } quer confirmar que você é humano. Clique para fazer a verificação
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
song-yours = Você e esta música
song-yours-plays = { $count ->
    [one] Tocada uma vez
   *[other] Tocada { $count } vezes
}
song-yours-liked = Curtida em { $date }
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
song-label = Gravadora
song-credits = Créditos
song-performed-by = Interpretada por
song-credits-performance = Intérpretes
song-credits-writing = Composição e letra
song-credits-production = Produção e engenharia
song-credits-sources = Fontes
song-role-main-artist = Artista principal
song-role-featured-artist = Participação
song-role-performer = Intérprete
song-role-remixer = Remix
song-role-actor = Atuação
song-role-conductor = Regência
song-role-orchestra = Orquestra
song-role-composer = Composição
song-role-lyricist = Letra
song-role-writer = Autoria
song-role-arranger = Arranjo
song-role-producer = Produção
song-role-co-producer = Coprodução
song-role-mixing-engineer = Engenharia de mixagem
song-role-mastering-engineer = Engenharia de masterização
song-role-recording-engineer = Engenharia de gravação
song-role-engineer = Engenharia de som
song-role-publisher = Editora
song-role-assistant-engineer = Assistência de engenharia
song-role-executive-producer = Produção executiva
song-role-vocalist = Vocais
song-role-background-vocalist = Vocais de apoio
song-role-programmer = Programação
song-role-soloist = Solista
song-role-choir = Coro
song-role-chorus-master = Regência do coro
song-role-concertmaster = Spalla
song-tempo = Andamento
song-language = Idioma
song-explicit = Explícito
song-local = Arquivo local
artist-about = Sobre o artista
artist-about-fallback = Explore as músicas e lançamentos populares do artista.
artist-about-open = Ir para o artista
song-copyright = © { $notice }
track-row-name = { $title } de { $artists }

# tags
tags-edit-title = Editar tags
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
tags-genre = Gênero
tags-composer = Compositor
tags-publisher = Editora
tags-isrc = ISRC
tags-comment = Comentário
tags-keep-dates = Manter data do arquivo

# New releases
releases-eyebrow = De artistas que você segue
releases-checking = Verificando { $done } de { $total } artistas
releases-filters = Tipos de lançamento
releases-filter-albums = Álbuns
releases-filter-singles = Singles e EPs
releases-filter-compilations = Compilações
releases-filter-appears-on = Aparece em
releases-empty = Nenhum lançamento dos artistas que você segue neste período.
releases-no-artists = Siga artistas para ver os novos lançamentos deles aqui.
releases-filtered = Nenhum lançamento desses tipos.
releases-not-loaded = Os novos lançamentos não puderam ser carregados.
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
releases-unsupported = A página Novos lançamentos ainda não funciona com este serviço.
releases-guest = Os novos lançamentos não estão disponíveis no modo convidado. Sem uma conta conectada, o Tafla não consegue ver quais artistas você segue.
releases-offline = Reconecte-se para terminar de carregar os novos lançamentos.
releases-incomplete = Os lançamentos de alguns artistas não puderam ser carregados.

statistics-title = Suas estatísticas
statistics-periods = Período
statistics-period-week = Semana
statistics-period-month = Mês
statistics-period-year = Ano
statistics-period-all = Todo o período
statistics-listened-week = Tempo de escuta nesta semana
statistics-listened-month = Tempo de escuta neste mês
statistics-listened-year = Tempo de escuta neste ano
statistics-listened-all = Tempo total de escuta
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } a mais do que até este momento { $period ->
    [week] da semana passada
    [month] do mês passado
   *[year] do ano passado
}
statistics-less = { $time } a menos do que até este momento { $period ->
    [week] da semana passada
    [month] do mês passado
   *[year] do ano passado
}
statistics-same = O mesmo que até este momento { $period ->
    [week] da semana passada
    [month] do mês passado
   *[year] do ano passado
}
statistics-plays = { $count ->
    [one] reprodução
   *[other] reproduções
}
statistics-songs = { $count ->
    [one] música diferente
   *[other] músicas diferentes
}
statistics-peak = Quando você mais ouve
statistics-chart-days = Tempo de escuta dia a dia
statistics-chart-months = Tempo de escuta mês a mês
statistics-chart-hours = Tempo de escuta por hora do dia
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artistas mais ouvidos
statistics-top-songs = Músicas mais ouvidas
statistics-top-albums = Álbuns mais ouvidos
statistics-empty = Ainda não há dados suficientes
statistics-empty-detail = Ouça algumas músicas, e seus artistas, músicas e álbuns favoritos aparecerão aqui.
statistics-not-loaded = As estatísticas não puderam ser carregadas.
statistics-note = Conta o que você toca no Tafla e, em outros dispositivos, só enquanto o Tafla está aberto.
statistics-note-since = { statistics-note } Contando desde { $date }.
statistics-estimated = O tempo de escuta até { $date } é estimado a partir do seu histórico de reprodução.
statistics-earlier = Anterior
statistics-later = Próximo
statistics-listened = Tempo de escuta
statistics-listened-range = Tempo de escuta: { $range }
statistics-day = { $weekday }, { $day } de { $month }
statistics-with-year = { $when } de { $year }
statistics-range-month = { $from }–{ $to } de { $month }
statistics-range-months = { $from } de { $first } – { $to } de { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } a mais do que { $period ->
    [week] na semana
    [month] no mês
   *[year] no ano
} anterior
statistics-less-before = { $time } a menos do que { $period ->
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
   *[all] de tudo o que você ouviu
}
statistics-back = Voltar ao período inteiro
statistics-back-hours = Voltar a todas as horas
statistics-day-ahead = Este dia ainda está por vir
statistics-month-ahead = Este mês ainda está por vir
statistics-quiet = Tudo quieto por aqui
statistics-quiet-day = Nada tocou nesse dia.
statistics-quiet-then = Nada tocou nesse período.
statistics-quiet-hour = Nada tocou nesse horário.
statistics-quiet-yet = Nada tocou ainda. Toque algo e aparecerá aqui.
statistics-open-history = Abre seu histórico de reprodução
statistics-show-songs = Mostra o ranking completo de músicas
statistics-open-day = Mostra esse dia
statistics-order = Ordem
statistics-order-plays = Reproduções
statistics-order-time = Tempo
statistics-long-artists = Artistas que você ouviu por mais tempo
statistics-long-songs = Músicas que você ouviu por mais tempo
statistics-long-albums = Álbuns que você ouviu por mais tempo
statistics-show-all = Mostrar tudo ({ $count })
statistics-play-top = Tocar o top { $count }
statistics-save = Salvar como playlist
statistics-days = { $count ->
    [one] { $count } dia
   *[other] { $count } dias
}
statistics-streak = seguidos com música, seu recorde é { $longest }
statistics-streak-record = seguidos com música, este é o seu recorde!
statistics-streak-longest = seguidos com música, sua maior sequência
statistics-busiest = Quando você mais ouviu: { $time }
statistics-newcomers = { $count ->
    [one] artista que você ouviu pela primeira vez
   *[other] artistas que você ouviu pela primeira vez
}
song-fans = Fãs
song-fans-boards = Ranking de fãs
song-fans-top = Top
song-fans-first = Na estreia
song-fans-top-caption = Quem mais ouviu
song-fans-first-caption = Quem mais ouviu { $days ->
    [one] no primeiro dia
   *[other] nos primeiros { $days } dias
}
song-fan-plays = { $count ->
    [one] { $shown } reprodução
   *[other] { $shown } reproduções
}
