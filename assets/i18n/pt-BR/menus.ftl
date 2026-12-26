# track menu
menu-new-playlist = Nova playlist
menu-remove-copies-from-playlist = { $count ->
    [one] Remover { $count } cópia da playlist
   *[other] Remover todas as { $count } cópias da playlist
}
menu-new-folder = Nova pasta
menu-import-playlist = Importar playlist…
menu-playlist-from-folder = Playlist a partir de uma pasta…
menu-no-playlists = Nenhuma playlist
menu-search-playlists = Pesquisar playlist
menu-search-folders = Pesquisar pasta
menu-save-library = Biblioteca
menu-add-to-library = Adicionar às Favoritas
menu-remove-from-library = Remover das Favoritas
menu-side-like = Adicionar às favoritas no { $name }
menu-side-unlike = Remover das suas favoritas no { $name }
menu-remove-tracks-from-playlist = { $count ->
    [one] Remover { $count } faixa da playlist
   *[other] Remover { $count } faixas da playlist
}
menu-remove-tracks-from-history = { $count ->
    [one] Remover { $count } faixa do histórico
   *[other] Remover { $count } faixas do histórico
}
menu-download = Baixar
menu-remove-download = Remover download
menu-downloading = Baixando. Clique para parar
menu-start-radio = Iniciar rádio
menu-repost = Repostar
menu-unrepost = Remover repost
menu-follow-person = Seguir esta pessoa
menu-unfollow-person = Deixar de seguir esta pessoa
menu-follow-checking = Verificando se você segue esta pessoa…
menu-go-to-album = Ir para o álbum
menu-go-to-artist = Ir para o artista
menu-go-to-playlist = Ir para a playlist
menu-go-to-folder = Ir para a pasta
menu-move-to-folder = Mover para a pasta
menu-folder-top = Sem pasta
menu-view-details = Ver detalhes
menu-open-in-apple-music = Abrir no Apple Music
menu-copy-link = Copiar link
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = Abre em qualquer serviço pelo sono.rs
menu-copy-local-path = Caminho local
menu-select-all = Selecionar tudo
menu-remove-from-queue = Remover da fila
menu-export-playlist = Exportar playlist…
menu-add-playlist-to-library = Adicionar à Biblioteca
menu-remove-playlist-from-library = Remover da Biblioteca
menu-make-playlist-public = Tornar pública
menu-make-playlist-private = Tornar privada
menu-play-artist = Tocar artista
menu-play-album = Tocar álbum
menu-play-playlist = Tocar playlist
menu-play-from = Tocar de
menu-find-copy = Procurar em outro serviço
menu-play-station = Tocar estação

# playlist editor
menu-copy-link-none = Isto não tem link para compartilhar
menu-copy-link-local = Artistas e playlists locais não têm link
menu-play-next = { $count ->
    [1] Tocar a seguir
    [one] Tocar { $count } faixa a seguir
   *[other] Tocar { $count } faixas a seguir
}
menu-add-to-queue = { $count ->
    [1] Adicionar à fila
    [one] Adicionar { $count } faixa à fila
   *[other] Adicionar { $count } faixas à fila
}
menu-play-last = { $count ->
    [1] Tocar por último
    [one] Tocar { $count } faixa por último
   *[other] Tocar { $count } faixas por último
}
menu-delete-track-files = { $count ->
    [1] Excluir arquivo da faixa
   *[other] Excluir { $count } arquivos de faixa
}
menu-add-to-playlist = { $count ->
    [1] Adicionar à playlist
    [one] Adicionar { $count } faixa à playlist
   *[other] Adicionar { $count } faixas à playlist
}

# smart rules
smart-rules-create-title = Nova playlist inteligente
smart-rules-edit-title = Regras inteligentes
smart-rules-loading = Carregando as regras do servidor…
smart-rules-saving = Salvando…
smart-rules-failed-title = Não foi possível carregar as regras
smart-rules-match-all = Atender a cada uma
smart-rules-match-any = Atender a qualquer uma
smart-rules-match-toggle = Atender a todas as regras ou a qualquer uma delas
smart-rules-of-following = das regras a seguir
smart-rules-add-condition = Adicionar condição
smart-rules-add-group = Adicionar grupo
smart-rules-remove-group = Remover este grupo
smart-rules-remove-condition = Remover esta regra
smart-rules-empty-group = Nenhuma regra neste grupo ainda
smart-rules-field = Campo
smart-rules-custom-field = Campo personalizado
smart-rules-custom-field-pick = Campo personalizado…
smart-rules-custom-field-placeholder = Nome da tag
smart-rules-operator = Operador
smart-rules-value-placeholder = Valor
smart-rules-range-and = e
smart-rules-true = Sim
smart-rules-false = Não
smart-rules-unknown-note = Mantida como foi enviada pelo servidor
smart-rules-synced-title = Esta playlist é sincronizada a partir de um arquivo
smart-rules-synced-message = A próxima varredura pode sobrescrever as alterações feitas aqui.
smart-rules-sort-label = Ordenar por
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Sem ordem definida
smart-rules-order-asc = Crescente
smart-rules-order-desc = Decrescente
smart-rules-order-toggle = Sentido da ordenação
smart-rules-limit-label = Limite
smart-rules-limit-placeholder = Todos os resultados
smart-rules-problem-empty-group = O grupo não contém regras
smart-rules-problem-missing-field = A condição não especifica um campo
smart-rules-problem-range = Um intervalo precisa de um limite inferior e um superior
smart-rules-problem-days = A quantidade de dias deve ser um número
smart-rules-problem-playlist = Uma regra de playlist precisa de uma playlist
smart-rules-problem-truth = A regra precisa de um valor verdadeiro ou falso
smart-rules-problem-compared = O valor não é válido para esta regra
smart-rules-problem-boolean = Um campo booleano precisa de um valor verdadeiro ou falso
smart-rules-problem-bad-order = A ordem deve ser asc ou desc

# playlist editor
playlist-name-placeholder = Nome da playlist
playlist-create-title = Criar playlist
playlist-create-shelf = Salvar em
playlist-edit-title = Editar playlist
playlist-cover-choose = Escolher imagem
playlist-cover-remove = Remover capa
playlist-cover-unopenable = O Tafla não consegue abrir este arquivo
playlist-cover-too-large = Esta imagem tem mais de 40 MB
playlist-cover-not-a-picture = Este arquivo não é uma imagem JPEG, PNG ou WebP

# cover viewer
playlist-delete-title = Excluir playlist
folder-name-placeholder = Nome da pasta
folder-create-title = Criar pasta
folder-rename-title = Renomear pasta
folder-delete-title = Excluir pasta
folder-delete-confirm = Excluir "{ $name }"? As playlists dela continuam na sua biblioteca.
playlist-again-title = Adicionar novamente?
playlist-again-confirm = Esta faixa já está em "{ $name }". Adicionar outra cópia?
playlist-again-add = Adicionar novamente

# station editor
station-create = Nova estação
station-create-title = Nova estação de rádio
station-edit-title = Editar estação de rádio
station-delete-title = Remover estação de rádio
station-name = Nome
station-name-placeholder = Nome da estação
station-name-missing = Dê um nome à estação
station-address = Endereço do stream
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Digite um endereço que comece com http:// ou https://
station-homepage = Site
station-homepage-placeholder = Opcional
station-cover = Logo
station-cover-placeholder = Endereço da imagem, opcional
station-cover-choose = Escolher imagem
station-play = Tocar
station-website = Abrir site
station-copy-address = Copiar endereço do stream
station-edit = Editar
station-remove = Remover
stations-import = Importar estações
stations-export = Exportar estações
menu-import-stations = Importar estações…
menu-export-stations = Exportar estações…

# confirm

# cover viewer
cover-view = Ver capa
cover-zoom-in = Ampliar
cover-zoom-out = Reduzir
cover-zoom-fit = Ajustar à janela
cover-copy-address = Copiar endereço da imagem

# confirm
confirm-delete-track-files-title = Excluir arquivos das faixas?
confirm-delete-track-files = { $count ->
    [one] O arquivo será excluído do disco permanentemente. Isto não pode ser desfeito.
   *[other] Os { $count } arquivos serão excluídos do disco permanentemente. Isto não pode ser desfeito.
    }
confirm-uninstall-widevine-title = Desinstalar o módulo Widevine?
confirm-uninstall-widevine = O Tafla exclui a cópia que baixou do Google. { -protected-tracks } param de tocar até que ele seja baixado novamente.
confirm-remove-soloist-title = Remover o Soloist?
confirm-remove-soloist = O Tafla exclui o programa Soloist, sua chave de API e os dados de login dele. O Spotify volta a usar o reprodutor integrado.
confirm-remove-downloads-title = Remover todos os downloads?
confirm-remove-downloads = Todas as músicas que você baixou são excluídas deste computador, de todos os serviços. Elas voltam a ser transmitidas até você baixá-las de novo.
confirm-delete-named = Excluir "{ $name }"? Isto não pode ser desfeito.
confirm-delete-comment-title = Excluir este comentário?
confirm-delete-comment = Ele será removido da música para todo mundo. Isto não pode ser desfeito.
confirm-open-website-title = Abrir um site?
confirm-open-website = { $url } será aberto no seu navegador.
confirm-continue = Continuar
confirm-leave-playlist-title = Sair desta playlist?
confirm-leave-playlist = Você deixa de participar de "{ $name }". Só dá para voltar se alguém convidar você de novo.
confirm-remove-copies-title = Remover todas as cópias?
confirm-remove-copies = { $count ->
    [one] { $count } cópia vai sair da playlist, não só as que você selecionou.
   *[other] Todas as { $count } cópias das músicas selecionadas vão sair da playlist, não só as que você selecionou.
}
confirm-remove-copies-all = Remover todas
confirm-discard-theme-title = Descartar o tema não salvo?
confirm-discard-theme = Suas alterações em "{ $name }" serão perdidas.

# copying a playlist to another service
menu-copy-to-service = Copiar para outro serviço
transfer-title = Copiar para outro serviço
transfer-choose = Para onde copiar "{ $name }"? O Tafla procura cada música lá e mostra o resultado antes de criar qualquer coisa.
transfer-no-targets = Primeiro, entre em outro serviço ou adicione uma pasta de música. Ainda não é possível copiar para o Deezer.
transfer-accounts = Abrir contas
transfer-opening = Preparando…
transfer-looking = Procurando as músicas de "{ $name }" ({ $service })
transfer-copying = Adicionando músicas a "{ $name }" ({ $service })
transfer-progress = { $done } de { $all }
transfer-slowed = O { $service } pediu uma pausa, então o Tafla vai esperar um momento.
transfer-all = Todas { $count }
transfer-found = Encontradas { $count }
transfer-unsure = Incertas { $count }
transfer-missing = Não encontradas { $count }
transfer-left-out = De fora { $count }
transfer-filter = Músicas a mostrar
transfer-name = Nome da nova playlist
transfer-review = Confira as músicas antes de copiar "{ $name }" ({ $service }). Sua playlist fica como está.
transfer-private = A nova playlist será privada.
transfer-visibility = O Tafla não consegue definir quem vê as playlists no { $service }, então confira isso lá depois.
transfer-single = Uma música repetida entra lá só uma vez.
transfer-limit = Uma playlist no { $service } comporta no máximo { $count } músicas, então só as primeiras { $count } entram.
transfer-unsure-note = { $count ->
    [one] Uma música da qual o Tafla não tem certeza fica de fora, a menos que você a aceite.
   *[other] { $count } músicas das quais o Tafla não tem certeza ficam de fora, a menos que você as aceite.
}
transfer-accept-unsure = Aceitar todas as incertas
transfer-create = { $count ->
    [one] Criar uma playlist com { $count } música
   *[other] Criar uma playlist com { $count } músicas
}
transfer-accept = Usar esta música
transfer-other = Escolher outra música
transfer-leave-out = Deixar de fora
transfer-bring-back = Incluir de novo
transfer-nothing = Não encontrada
transfer-unchecked = Não foi possível verificar
transfer-skipped = Deixada de fora
transfer-doubt-title = título diferente?
transfer-doubt-artist = artista diferente?
transfer-doubt-guest = participações diferentes?
transfer-doubt-version = versão diferente?
transfer-doubt-length = duração diferente
transfer-doubt-explicit = censurada ou explícita?
transfer-picker = Escolha a música que corresponde a "{ $name }"
transfer-search-placeholder = Pesquise por artista e título
transfer-search = Pesquisar
transfer-search-empty = Nada encontrado. Tente outras palavras.
transfer-choices = Músicas encontradas
transfer-choose-this = Escolher
transfer-chosen = Escolhida
transfer-back = Voltar à lista
transfer-hide = Continuar em segundo plano
transfer-stop = Parar
transfer-continue = Continuar
transfer-end = Encerrar aqui
transfer-paused-busy = O { $service } não aceita mais solicitações por enquanto. Aguarde alguns minutos e continue.
transfer-paused-offline = Não foi possível acessar o { $service }. Verifique sua conexão e continue.
transfer-paused-signed-out = O { $service } precisa que você entre novamente. Faça isso nas configurações e continue.
transfer-paused-refused = O { $service } recusou a última solicitação, então o Tafla parou.
transfer-paused-empty = Não há músicas para copiar aqui.
transfer-paused-stopped = Você parou a cópia.
transfer-paused-interrupted = O Tafla foi fechado antes de a cópia terminar.
transfer-kept = { $done } de { $all } músicas estão em "{ $name }". Ao continuar, só as restantes são adicionadas, sem repetir nenhuma.
transfer-done = { $count ->
    [one] { $count } música copiada para "{ $name }" ({ $service }).
   *[other] { $count } músicas copiadas para "{ $name }" ({ $service }).
}
transfer-refused = Recusadas ({ $service }): { $songs }
transfer-refused-more = Recusadas ({ $service }): { $songs } e mais { $count }
transfer-short = { $count ->
    [one] A playlist tem uma música a menos do que o Tafla adicionou ({ $service }). Confira-a lá.
   *[other] A playlist tem { $count } músicas a menos do que o Tafla adicionou ({ $service }). Confira-a lá.
}
transfer-exposed = O Tafla não conseguiu tornar a playlist privada. Confira quem a vê no { $service }.
transfer-open = Abrir playlist
