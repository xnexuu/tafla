# track menu
menu-new-playlist = Llista de reproducció nova
menu-remove-copies-from-playlist = { $count ->
    [one] Treu { $count } còpia de la llista
   *[other] Treu les { $count } còpies de la llista
}
menu-new-folder = Carpeta nova
menu-import-playlist = Importa una llista…
menu-playlist-from-folder = Crea una llista a partir d'una carpeta…
menu-no-playlists = No hi ha cap llista de reproducció
menu-search-playlists = Cerca una llista de reproducció
menu-search-folders = Cerca una carpeta
menu-save-library = Biblioteca
menu-add-to-library = Afegeix als preferits
menu-remove-from-library = Treu dels preferits
menu-side-like = Afegeix als preferits de { $name }
menu-side-unlike = Treu dels teus preferits de { $name }
menu-remove-tracks-from-playlist = { $count ->
    [one] Treu { $count } pista de la llista
   *[other] Treu { $count } pistes de la llista
}
menu-remove-tracks-from-history = { $count ->
    [one] Treu { $count } pista de l'historial
   *[other] Treu { $count } pistes de l'historial
}
menu-download = Baixa
menu-remove-download = Suprimeix la baixada
menu-downloading = S'està baixant. Fes-hi clic per aturar la baixada
menu-start-radio = Inicia la ràdio
menu-repost = Republica
menu-unrepost = Desfés la republicació
menu-follow-person = Segueix aquesta persona
menu-unfollow-person = Deixa de seguir aquesta persona
menu-follow-checking = S'està comprovant si la segueixes…
menu-go-to-album = Ves a l'àlbum
menu-go-to-artist = Ves a l'artista
menu-go-to-playlist = Ves a la llista
menu-go-to-folder = Ves a la carpeta
menu-move-to-folder = Mou a una carpeta
menu-folder-top = Sense carpeta
menu-view-details = Mostra els detalls
menu-open-in-apple-music = Obre a Apple Music
menu-copy-link = Copia l'enllaç
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = S'obre en qualsevol servei mitjançant sono.rs
menu-copy-local-path = Camí local
menu-select-all = Selecciona-ho tot
menu-remove-from-queue = Treu de la cua
menu-export-playlist = Exporta la llista de reproducció…
menu-add-playlist-to-library = Afegeix a la biblioteca
menu-remove-playlist-from-library = Treu de la biblioteca
menu-make-playlist-public = Fes-la pública
menu-make-playlist-private = Fes-la privada
menu-play-artist = Reprodueix l'artista
menu-play-album = Reprodueix l'àlbum
menu-play-playlist = Reprodueix la llista
menu-play-from = Reprodueix des de
menu-find-copy = Cerca en un altre servei
menu-play-station = Reprodueix l'emissora

# playlist editor
menu-copy-link-none = No hi ha cap enllaç per compartir
menu-copy-link-local = Els artistes i les llistes de reproducció locals no tenen enllaç
menu-play-next = { $count ->
    [1] Reprodueix a continuació
    [one] Reprodueix { $count } pista a continuació
   *[other] Reprodueix { $count } pistes a continuació
}
menu-add-to-queue = { $count ->
    [1] Afegeix a la cua
    [one] Afegeix { $count } pista a la cua
   *[other] Afegeix { $count } pistes a la cua
}
menu-play-last = { $count ->
    [1] Reprodueix al final
    [one] Reprodueix { $count } pista al final
   *[other] Reprodueix { $count } pistes al final
}
menu-delete-track-files = { $count ->
    [1] Suprimeix el fitxer de la pista
    [one] Suprimeix el fitxer d'{ $count } pista
   *[other] Suprimeix els fitxers de { $count } pistes
}
menu-add-to-playlist = { $count ->
    [1] Afegeix a la llista
    [one] Afegeix { $count } pista a la llista
   *[other] Afegeix { $count } pistes a la llista
}

# smart rules
smart-rules-create-title = Llista de reproducció intel·ligent nova
smart-rules-edit-title = Regles intel·ligents
smart-rules-loading = S'estan llegint les regles del servidor…
smart-rules-saving = S'està desant…
smart-rules-failed-title = No s'han pogut llegir les regles
smart-rules-match-all = Compleix totes
smart-rules-match-any = Compleix alguna
smart-rules-match-toggle = Fes que es compleixin totes aquestes regles o només alguna
smart-rules-of-following = de les següents
smart-rules-add-condition = Afegeix una condició
smart-rules-add-group = Afegeix un grup
smart-rules-remove-group = Suprimeix aquest grup
smart-rules-remove-condition = Suprimeix aquesta regla
smart-rules-empty-group = Aquí encara no hi ha cap regla
smart-rules-field = Camp
smart-rules-custom-field = Camp personalitzat
smart-rules-custom-field-pick = Camp personalitzat…
smart-rules-custom-field-placeholder = Nom de l'etiqueta
smart-rules-operator = Operador
smart-rules-value-placeholder = Valor
smart-rules-range-and = i
smart-rules-true = Sí
smart-rules-false = No
smart-rules-unknown-note = Es conserva tal com ho ha enviat el servidor
smart-rules-synced-title = Aquesta llista se sincronitza a partir d'un fitxer
smart-rules-synced-message = La pròxima exploració pot sobreescriure els canvis que facis aquí.
smart-rules-sort-label = Ordena per
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Sense sentit definit
smart-rules-order-asc = Ascendent
smart-rules-order-desc = Descendent
smart-rules-order-toggle = Sentit de l'ordre
smart-rules-limit-label = Límit
smart-rules-limit-placeholder = Totes les coincidències
smart-rules-problem-empty-group = El grup no conté cap regla
smart-rules-problem-missing-field = La condició no especifica cap camp
smart-rules-problem-range = Un interval requereix un límit inferior i un de superior
smart-rules-problem-days = El nombre de dies ha de ser un número
smart-rules-problem-playlist = La regla requereix una llista de reproducció
smart-rules-problem-truth = La regla requereix un valor booleà
smart-rules-problem-compared = El valor no és vàlid per a la regla
smart-rules-problem-boolean = Un camp booleà requereix un valor booleà
smart-rules-problem-bad-order = L'ordre ha de ser asc o desc

# playlist editor
playlist-name-placeholder = Nom de la llista de reproducció
playlist-create-title = Crea una llista de reproducció
playlist-create-shelf = Desa a
playlist-edit-title = Edita la llista de reproducció
playlist-cover-choose = Tria una imatge
playlist-cover-remove = Treu la portada
playlist-cover-unopenable = Tafla no pot obrir aquest fitxer
playlist-cover-too-large = Aquesta imatge supera els 40 MB
playlist-cover-not-a-picture = El fitxer no és una imatge JPEG, PNG ni WebP

playlist-delete-title = Suprimeix la llista de reproducció
folder-name-placeholder = Nom de la carpeta
folder-create-title = Crea una carpeta
folder-rename-title = Canvia el nom de la carpeta
folder-delete-title = Suprimeix la carpeta
folder-delete-confirm = Vols suprimir «{ $name }»? Les llistes de reproducció que conté es conservaran a la teva biblioteca.
playlist-again-title = Vols tornar-la a afegir?
playlist-again-confirm = Aquesta pista ja és a «{ $name }». Vols afegir-ne una altra còpia?
playlist-again-add = Torna-la a afegir

# station editor
station-create = Emissora nova
station-create-title = Emissora de ràdio nova
station-edit-title = Edita l'emissora de ràdio
station-delete-title = Suprimeix l'emissora de ràdio
station-name = Nom
station-name-placeholder = Nom de l'emissora
station-name-missing = Posa un nom a l'emissora
station-address = Adreça del flux
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Introdueix una adreça que comenci per http:// o https://
station-homepage = Lloc web
station-homepage-placeholder = Opcional
station-cover = Logotip
station-cover-placeholder = Adreça de la imatge, opcional
station-cover-choose = Tria una imatge
station-play = Reprodueix
station-website = Obre el lloc web
station-copy-address = Copia l'adreça del flux
station-edit = Edita
station-remove = Suprimeix
stations-import = Importa emissores
stations-export = Exporta les emissores
menu-import-stations = Importa emissores…
menu-export-stations = Exporta les emissores…

# cover viewer
cover-view = Mostra la portada
cover-zoom-in = Amplia
cover-zoom-out = Redueix
cover-zoom-fit = Ajusta a la finestra
cover-copy-address = Copia l'adreça de la imatge

# confirm
confirm-delete-track-files-title = Vols suprimir els fitxers de les pistes?
confirm-delete-track-files = { $count ->
    [one] El fitxer se suprimirà del disc definitivament. Aquesta acció no es pot desfer.
   *[other] Els { $count } fitxers se suprimiran del disc definitivament. Aquesta acció no es pot desfer.
}
confirm-uninstall-widevine-title = Vols desinstal·lar el mòdul Widevine?
confirm-uninstall-widevine = Tafla suprimirà la còpia que ha baixat de Google. { -protected-tracks } deixaran de reproduir-se fins que es torni a baixar.
confirm-remove-soloist-title = Vols eliminar Soloist?
confirm-remove-soloist = Tafla suprimirà el programa Soloist, la teva clau de l'API i la sessió iniciada a Soloist. Spotify tornarà a fer servir el reproductor integrat.
confirm-remove-downloads-title = Vols suprimir totes les baixades?
confirm-remove-downloads = Se suprimiran d'aquest ordinador totes les cançons que hagis baixat, de tots els serveis. Es tornaran a reproduir en línia fins que les tornis a baixar.
confirm-delete-named = Vols suprimir «{ $name }»? Aquesta acció no es pot desfer.
confirm-delete-comment-title = Vols suprimir aquest comentari?
confirm-delete-comment = Desapareixerà de la cançó per a tothom. Aquesta acció no es pot desfer.
confirm-open-website-title = Vols obrir un lloc web?
confirm-open-website = S'obrirà { $url } al navegador.
confirm-continue = Continua
confirm-leave-playlist-title = Vols sortir d'aquesta llista de reproducció?
confirm-leave-playlist = Deixaràs de participar a «{ $name }». Només hi podràs tornar si algú et torna a convidar.
confirm-remove-copies-title = Vols treure totes les còpies?
confirm-remove-copies = { $count ->
    [one] { $count } còpia sortirà de la llista de reproducció, no només les que has seleccionat.
   *[other] Les { $count } còpies de les cançons que has seleccionat sortiran de la llista de reproducció, no només les seleccionades.
}
confirm-remove-copies-all = Treu-les totes
confirm-discard-theme-title = Vols descartar el tema sense desar?
confirm-discard-theme = Els canvis fets a «{ $name }» es perdran.

# copying a playlist to another service
menu-copy-to-service = Copia a un altre servei
transfer-title = Copia a un altre servei
transfer-choose = On vols copiar «{ $name }»? Tafla hi cercarà totes les cançons i et mostrarà el resultat abans de crear res.
transfer-no-targets = Primer, inicia la sessió en un altre servei o afegeix una carpeta de música. Encara no es pot copiar a Deezer.
transfer-accounts = Obre els comptes
transfer-opening = S'està preparant…
transfer-looking = S'estan cercant les cançons de «{ $name }» ({ $service })
transfer-copying = S'estan afegint cançons a «{ $name }» ({ $service })
transfer-progress = { $done } de { $all }
transfer-slowed = { $service } ha demanat una pausa i Tafla espera un moment.
transfer-all = Totes { $count }
transfer-found = Trobades { $count }
transfer-unsure = Dubtoses { $count }
transfer-missing = No trobades { $count }
transfer-left-out = Omeses { $count }
transfer-filter = Cançons que es mostren
transfer-name = Nom de la llista nova
transfer-review = Revisa les cançons abans de copiar «{ $name }» ({ $service }). La teva llista no canviarà.
transfer-private = La llista nova serà privada.
transfer-visibility = Tafla no pot definir qui veu les llistes a { $service }. Comprova-ho allà després de la còpia.
transfer-single = Si una cançó es repeteix, només s'hi afegirà una vegada.
transfer-limit = A { $service }, una llista té com a màxim { $count } cançons, així que només hi entraran les primeres { $count }.
transfer-unsure-note = { $count ->
    [one] Hi ha una cançó dubtosa que no es copiarà si no l'acceptes.
   *[other] Hi ha { $count } cançons dubtoses que no es copiaran si no les acceptes.
}
transfer-accept-unsure = Accepta totes les dubtoses
transfer-create = { $count ->
    [one] Crea una llista amb { $count } cançó
   *[other] Crea una llista amb { $count } cançons
}
transfer-accept = Fes servir aquesta cançó
transfer-other = Tria una altra coincidència
transfer-leave-out = Omet
transfer-bring-back = Recupera
transfer-nothing = No s'ha trobat
transfer-unchecked = No s'ha pogut comprovar
transfer-skipped = Omesa
transfer-doubt-title = un altre títol?
transfer-doubt-artist = un altre artista?
transfer-doubt-guest = altres col·laboracions?
transfer-doubt-version = una altra versió?
transfer-doubt-length = durada diferent
transfer-doubt-explicit = censurada o explícita?
transfer-picker = Tria una coincidència per a «{ $name }»
transfer-search-placeholder = Cerca per artista i títol
transfer-search = Cerca
transfer-search-empty = No s'ha trobat res. Prova-ho amb altres paraules.
transfer-choices = Cançons trobades
transfer-choose-this = Tria
transfer-chosen = Triada
transfer-back = Torna a la llista
transfer-hide = Continua en segon pla
transfer-stop = Atura
transfer-continue = Continua
transfer-end = Acaba aquí
transfer-paused-busy = De moment, { $service } no accepta més sol·licituds. Espera uns minuts i continua.
transfer-paused-offline = No s'ha pogut connectar amb { $service }. Comprova la connexió i continua.
transfer-paused-signed-out = Has de tornar a iniciar la sessió a { $service }. Fes-ho a la configuració i continua.
transfer-paused-refused = { $service } ha rebutjat l'última sol·licitud i Tafla s'ha aturat.
transfer-paused-empty = Aquí no hi ha cap cançó per copiar.
transfer-paused-stopped = Has aturat la còpia.
transfer-paused-interrupted = Tafla s'ha tancat abans d'acabar la còpia.
transfer-kept = «{ $name }» ja té { $done } de { $all } cançons. Si continues, només s'hi afegirà la resta, sense repetir-ne cap.
transfer-done = { $count ->
    [one] S'ha copiat { $count } cançó a «{ $name }» ({ $service }).
   *[other] S'han copiat { $count } cançons a «{ $name }» ({ $service }).
}
transfer-refused = { $service } no ha acceptat: { $songs }
transfer-refused-more = { $service } no ha acceptat: { $songs } i { $count } més
transfer-short = { $count ->
    [one] { $service } mostra una cançó menys de les que ha afegit Tafla. Comprova-hi la llista.
   *[other] { $service } mostra { $count } cançons menys de les que ha afegit Tafla. Comprova-hi la llista.
}
transfer-exposed = Tafla no ha pogut fer privada la llista. Comprova qui la pot veure a { $service }.
transfer-open = Obre la llista
