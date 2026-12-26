# track menu
menu-new-playlist = Nova playlist
menu-remove-copies-from-playlist = { $count ->
    [one] Remover { $count } cópia da playlist
   *[other] Remover todas as { $count } cópias da playlist
}
menu-new-folder = Nova pasta
menu-import-playlist = Importar playlist…
menu-playlist-from-folder = Playlist a partir de pasta…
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
menu-download = Transferir
menu-remove-download = Remover transferência
menu-downloading = A transferir. Clique para parar
menu-start-radio = Iniciar rádio
menu-repost = Republicar
menu-unrepost = Remover republicação
menu-follow-person = Seguir esta pessoa
menu-unfollow-person = Deixar de seguir esta pessoa
menu-follow-checking = A verificar se segue esta pessoa…
menu-go-to-album = Ir para o álbum
menu-go-to-artist = Ir para o artista
menu-go-to-playlist = Ir para a playlist
menu-go-to-folder = Ir para a pasta
menu-move-to-folder = Mover para pasta
menu-folder-top = Sem pasta
menu-view-details = Ver detalhes
menu-open-in-apple-music = Abrir no Apple Music
menu-copy-link = Copiar ligação
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = Abre em qualquer serviço através do sono.rs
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
menu-play-from = Tocar a partir de
menu-find-copy = Procurar noutro serviço
menu-play-station = Tocar estação

# playlist editor
menu-copy-link-none = Isto não tem ligação para partilhar
menu-copy-link-local = Artistas e playlists locais não têm ligação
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
    [1] Eliminar ficheiro da faixa
   *[other] Eliminar { $count } ficheiros de faixa
}
menu-add-to-playlist = { $count ->
    [1] Adicionar à playlist
    [one] Adicionar { $count } faixa à playlist
   *[other] Adicionar { $count } faixas à playlist
}

# smart rules
smart-rules-create-title = Nova playlist inteligente
smart-rules-edit-title = Regras inteligentes
smart-rules-loading = A ler as regras do servidor…
smart-rules-saving = A guardar…
smart-rules-failed-title = Não foi possível ler as regras
smart-rules-match-all = Cumprir cada uma
smart-rules-match-any = Cumprir qualquer uma
smart-rules-match-toggle = Cumprir todas estas regras ou qualquer uma delas
smart-rules-of-following = das seguintes regras
smart-rules-add-condition = Adicionar condição
smart-rules-add-group = Adicionar grupo
smart-rules-remove-group = Remover este grupo
smart-rules-remove-condition = Remover esta regra
smart-rules-empty-group = Ainda não há regras aqui
smart-rules-field = Campo
smart-rules-custom-field = Campo personalizado
smart-rules-custom-field-pick = Campo personalizado…
smart-rules-custom-field-placeholder = Nome da etiqueta
smart-rules-operator = Operador
smart-rules-value-placeholder = Valor
smart-rules-range-and = e
smart-rules-true = Sim
smart-rules-false = Não
smart-rules-unknown-note = Mantida tal como o servidor a enviou
smart-rules-synced-title = Esta playlist é sincronizada a partir de um ficheiro
smart-rules-synced-message = A próxima análise pode substituir uma alteração feita aqui.
smart-rules-sort-label = Ordenar por
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Sem direção
smart-rules-order-asc = Crescente
smart-rules-order-desc = Decrescente
smart-rules-order-toggle = Direção da ordenação
smart-rules-limit-label = Limite
smart-rules-limit-placeholder = Todos os resultados
smart-rules-problem-empty-group = O grupo não tem regras
smart-rules-problem-missing-field = A condição não indica nenhum campo
smart-rules-problem-range = Um intervalo precisa de um limite inferior e de um superior
smart-rules-problem-days = Uma contagem de dias precisa de um número
smart-rules-problem-playlist = Uma regra de playlist precisa de uma playlist
smart-rules-problem-truth = A regra precisa de um valor verdadeiro ou falso
smart-rules-problem-compared = O valor não se adequa à regra
smart-rules-problem-boolean = Um campo booleano precisa de um valor verdadeiro ou falso
smart-rules-problem-bad-order = A ordem é asc ou desc

# playlist editor
playlist-name-placeholder = Nome da playlist
playlist-create-title = Criar playlist
playlist-create-shelf = Guardar em
playlist-edit-title = Editar playlist
playlist-cover-choose = Escolher imagem
playlist-cover-remove = Remover capa
playlist-cover-unopenable = O Tafla não consegue abrir este ficheiro
playlist-cover-too-large = Esta imagem tem mais de 40 MB
playlist-cover-not-a-picture = Este ficheiro não é uma imagem JPEG, PNG ou WebP

# cover viewer
playlist-delete-title = Eliminar playlist
folder-name-placeholder = Nome da pasta
folder-create-title = Criar pasta
folder-rename-title = Mudar o nome da pasta
folder-delete-title = Eliminar pasta
folder-delete-confirm = Eliminar “{ $name }”? As playlists que contém ficam na sua biblioteca.
playlist-again-title = Adicionar novamente?
playlist-again-confirm = Esta faixa já está em “{ $name }”. Adicionar outra cópia?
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
station-address-wrong = Introduza um endereço que comece por http:// ou https://
station-homepage = Site
station-homepage-placeholder = Opcional
station-cover = Logótipo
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
confirm-delete-track-files-title = Eliminar ficheiros das faixas?
confirm-delete-track-files = { $count ->
    [one] O ficheiro será eliminado permanentemente do disco. Isto não pode ser anulado.
   *[other] Os { $count } ficheiros serão eliminados permanentemente do disco. Isto não pode ser anulado.
    }
confirm-uninstall-widevine-title = Desinstalar o módulo Widevine?
confirm-uninstall-widevine = O Tafla elimina a cópia que transferiu do Google. { -protected-tracks } deixam de tocar até que o módulo seja transferido novamente.
confirm-remove-soloist-title = Remover o Soloist?
confirm-remove-soloist = O Tafla elimina o programa Soloist, a sua chave de API e o respetivo início de sessão. O Spotify volta ao leitor integrado.
confirm-remove-downloads-title = Remover todas as transferências?
confirm-remove-downloads = Todas as músicas que transferiu são eliminadas deste computador, de todos os serviços. Voltam a ser transmitidas até as transferir de novo.
confirm-delete-named = Eliminar “{ $name }”? Isto não pode ser anulado.
confirm-delete-comment-title = Eliminar este comentário?
confirm-delete-comment = O comentário desaparece da música para toda a gente. Isto não pode ser anulado.
confirm-open-website-title = Abrir um site?
confirm-open-website = { $url } vai abrir no seu navegador.
confirm-continue = Continuar
confirm-leave-playlist-title = Sair desta playlist?
confirm-leave-playlist = Deixa de participar em “{ $name }”. Só pode voltar se receber um novo convite.
confirm-remove-copies-title = Remover todas as cópias?
confirm-remove-copies = { $count ->
    [one] { $count } cópia vai sair da playlist, não apenas as que selecionou.
   *[other] Todas as { $count } cópias das músicas selecionadas vão sair da playlist, não apenas as que selecionou.
}
confirm-remove-copies-all = Remover todas
confirm-discard-theme-title = Descartar o tema não guardado?
confirm-discard-theme = As alterações a “{ $name }” serão perdidas.

# copying a playlist to another service
menu-copy-to-service = Copiar para outro serviço
transfer-title = Copiar para outro serviço
transfer-choose = Para onde quer copiar “{ $name }”? O Tafla procura lá cada música e mostra-lhe o resultado antes de criar seja o que for.
transfer-no-targets = Inicie primeiro sessão noutro serviço ou adicione uma pasta de música. Ainda não é possível copiar para o Deezer.
transfer-accounts = Abrir contas
transfer-opening = A preparar…
transfer-looking = A procurar as músicas de “{ $name }” ({ $service })
transfer-copying = A adicionar músicas a “{ $name }” ({ $service })
transfer-progress = { $done } de { $all }
transfer-slowed = { $service } pediu uma pausa, por isso o Tafla espera um momento.
transfer-all = Todas { $count }
transfer-found = Encontradas { $count }
transfer-unsure = Incertas { $count }
transfer-missing = Não encontradas { $count }
transfer-left-out = Excluídas { $count }
transfer-filter = Músicas a mostrar
transfer-name = Nome da nova playlist
transfer-review = Verifique as músicas antes de copiar “{ $name }” ({ $service }). A sua playlist fica como está.
transfer-private = A nova playlist será privada.
transfer-visibility = O Tafla não consegue definir quem vê as playlists no { $service }, por isso verifique lá depois.
transfer-single = As músicas repetidas só são adicionadas lá uma vez.
transfer-limit = Uma playlist no { $service } leva no máximo { $count } músicas, por isso só entram as primeiras { $count }.
transfer-unsure-note = { $count ->
    [one] Uma música de que o Tafla não tem a certeza fica de fora, a menos que a aceite.
   *[other] { $count } músicas de que o Tafla não tem a certeza ficam de fora, a menos que as aceite.
}
transfer-accept-unsure = Aceitar todas as incertas
transfer-create = { $count ->
    [one] Criar uma playlist com { $count } música
   *[other] Criar uma playlist com { $count } músicas
}
transfer-accept = Usar esta música
transfer-other = Escolher outra correspondência
transfer-leave-out = Excluir
transfer-bring-back = Voltar a incluir
transfer-nothing = Não encontrada
transfer-unchecked = Não foi possível verificar
transfer-skipped = Excluída
transfer-doubt-title = título diferente?
transfer-doubt-artist = artista diferente?
transfer-doubt-guest = convidados diferentes?
transfer-doubt-version = versão diferente?
transfer-doubt-length = duração diferente
transfer-doubt-explicit = censurada ou explícita?
transfer-picker = Escolha uma correspondência para “{ $name }”
transfer-search-placeholder = Pesquisar por artista e título
transfer-search = Pesquisar
transfer-search-empty = Nada encontrado. Experimente outras palavras.
transfer-choices = Músicas encontradas
transfer-choose-this = Escolher
transfer-chosen = Escolhida
transfer-back = Voltar à lista
transfer-hide = Continuar em segundo plano
transfer-stop = Parar
transfer-continue = Continuar
transfer-end = Terminar aqui
transfer-paused-busy = { $service } não aceita mais pedidos por enquanto. Espere alguns minutos e continue.
transfer-paused-offline = Não é possível aceder ao { $service }. Verifique a sua ligação e continue.
transfer-paused-signed-out = { $service } precisa que inicie sessão novamente. Faça-o nas definições e continue.
transfer-paused-refused = { $service } recusou o último pedido, por isso o Tafla parou.
transfer-paused-empty = Não há músicas para copiar aqui.
transfer-paused-stopped = Parou a cópia.
transfer-paused-interrupted = O Tafla fechou antes de a cópia terminar.
transfer-kept = { $done } de { $all } músicas estão em “{ $name }”. Ao continuar, só são adicionadas as restantes, nenhuma duas vezes.
transfer-done = { $count ->
    [one] { $count } música copiada para “{ $name }” ({ $service }).
   *[other] { $count } músicas copiadas para “{ $name }” ({ $service }).
}
transfer-refused = { $service } não aceitou: { $songs }
transfer-refused-more = { $service } não aceitou { $songs } e mais { $count }
transfer-short = { $count ->
    [one] { $service } mostra menos uma música do que as adicionadas pelo Tafla. Verifique lá a playlist.
   *[other] { $service } mostra menos { $count } músicas do que as adicionadas pelo Tafla. Verifique lá a playlist.
}
transfer-exposed = O Tafla não conseguiu tornar a playlist privada. Verifique quem a vê no { $service }.
transfer-open = Abrir playlist
