members-title = Participantes
members-empty = Inicia una Sesión o únete a una para ver quién escucha contigo
members-picked = Añadió a la cola la canción que suena ahora
members-listens-on = { $name }, escuchando en { $service }

participants-title = Participantes
participants-open = Mostrar los participantes
participants-two = { $first } y { $second }
participants-more = { $first }, { $second } y { $others } más
participants-you = { $name } (tú)
participants-creator = Creó la lista
participants-contributor = Colabora
participants-viewer = Puede escuchar
participants-added = { $count ->
    [0] Ninguna canción añadida
    [one] { $count } canción
   *[other] { $count } canciones
}
participants-profile = Abrir el perfil
participants-incomplete = Aquí puede faltar alguien que no haya añadido nada.
participants-open-in = Abrir en { $service }
playlist-invite = Copiar enlace de invitación
playlist-leave = Salir de la lista

# login
login-restoring = Comprobando tu sesión guardada…
login-authorizing = Esperando la autorización en tu navegador…
login-browser-confirmed = Inicio de sesión completado. Ya puedes volver a Tafla.
login-signed-in = Sesión iniciada como { $name }
login-failed-title = No se pudo iniciar sesión
login-window-title = Iniciar sesión en { $provider }
challenge-window-title = Demuéstrale a { $provider } que no eres un robot
login-problem-region = Spotify no abre una sesión desde el país en el que estás. Inicia sesión desde tu país de origen o cambia el país en tu cuenta de Spotify.
login-problem-credentials = Tu sesión guardada de este servicio ya no es válida. Inicia sesión de nuevo para continuar.
login-problem-password = El servidor no aceptó ese nombre de usuario y contraseña. Revísalos e inténtalo de nuevo.
login-problem-server = Tafla no pudo conectarse con ese servidor. Revisa la dirección y el puerto, que el servidor esté en marcha y, si la dirección es https, que su certificado sea de confianza.
login-problem-network = Tafla no pudo conectarse con el servicio de música. Revisa tu conexión a internet e inténtalo de nuevo.
login-problem-blocked = El servicio de música rechaza las conexiones desde tu red. Si usas una VPN, prueba otro servidor o desactívala.
login-problem-cancelled = El inicio de sesión no se aprobó en el navegador o se agotó el tiempo. Empieza de nuevo para terminar.
login-problem-refused = Spotify rechazó el inicio de sesión. Espera un momento e inténtalo de nuevo.
login-problem-window = No se pudo abrir la ventana de inicio de sesión. Necesita Microsoft Edge WebView2. Instala o actualiza WebView2 desde el sitio web de Microsoft, o elige pegar las cookies manualmente.
login-problem-premium = Tafla reproduce a través de Spotify Premium y esta cuenta no lo tiene. Inicia sesión con una cuenta Premium para continuar.
login-problem-subscription = Este ID de Apple no tiene ninguna suscripción activa.
login-subscription-check = Comprobar Apple Music
login-sign-in = Iniciar sesión con { $provider }
login-connect-cookies = Pegar las cookies manualmente
login-cookie-open = Abrir { $provider }
login-cookie-submit = Continuar
login-cookie-hint = Pega aquí el encabezado de solicitud Cookie
login-cookie-step-1 = Abre music.youtube.com y comprueba que has iniciado sesión. Funciona mejor en una ventana de incógnito.
login-cookie-step-2 = Pulsa F12, abre la pestaña Red y recarga la página.
login-cookie-step-3 = Selecciona cualquier solicitud llamada "browse" o "next".
login-cookie-step-4 = En Encabezados, busca Cookie dentro de los encabezados de solicitud, haz clic derecho y copia su valor.
login-cookie-step-note = Pega el valor completo abajo: el panel de cookies de la solicitud no basta, porque el valor tiene que llevar SAPISID y __Secure-3PAPISID.
login-cookie-header-title = Pega las cookies de { $provider } para terminar de iniciar sesión
login-cookie-apple-step-3 = Selecciona cualquier solicitud a { $site }.
login-cookie-apple-note = Asegúrate de pegar el valor completo, incluido { $cookie }.
login-cookie-named-title = Pega la cookie de { $provider } para terminar de iniciar sesión
login-cookie-named-hint = Pega aquí el valor de la cookie
login-cookie-named-step-1 = Abre { $site } y comprueba que has iniciado sesión.
login-cookie-named-step-2 = Pulsa F12 y abre la pestaña Almacenamiento en Firefox, o la pestaña Aplicación en Chrome.
login-cookie-named-step-3 = Despliega Cookies, selecciona { $site } y busca la cookie llamada { $cookie }.
login-cookie-named-step-4 = Haz doble clic en su valor y cópialo.
login-cookie-named-note = Basta con el valor de { $cookie }. También sirve un encabezado Cookie completo copiado desde la pestaña Red.
login-guest-title = Modo invitado
login-guest-use = Usar el modo invitado
login-device-code = Introduce este código en { $url }
login-server-title = Conéctate a tu servidor Subsonic
login-server-detail = Navidrome, Gonic o cualquier servidor OpenSubsonic.
login-subsonic-hint = Para Navidrome, Gonic y cualquier otro servidor OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Conectar con Jellyfin
login-jellyfin-detail = Inicia sesión con tu cuenta de Jellyfin.
login-quick-connect = Iniciar sesión con Quick Connect
login-username-hint = Nombre de usuario
login-password-hint = Contraseña
login-server-submit = Iniciar sesión
login-server-edit-title = Editar servidor
login-password-keep = Déjala vacía para conservar la contraseña actual.
login-connection-name = Nombre
login-connection-name-hint = Servidor de casa
login-account-title = Elige una cuenta
login-account-detail = Esta sesión incluye más de una cuenta de Google. Elige la que debe usar Tafla.
login-profile-title = Elige un perfil
login-profile-detail = Esta cuenta tiene más de un perfil. Elige el que debe usar Tafla.
login-server-pick-title = Elige un servidor
login-server-pick-detail = Esta cuenta de Plex puede usar más de un servidor. Elige desde cuál debe reproducir Tafla.
login-library-title = Elige una biblioteca de música
login-library-detail = Este servidor tiene más de una biblioteca de música. Elige la que debe mostrar Tafla.
login-choose-title = Iniciar sesión en { $provider }
login-choose-detail = Elige cómo iniciar sesión en { $provider }.
login-providers = Servicios de música
login-welcome-title = Te damos la bienvenida a Tafla
login-welcome-detail = Puedes añadir más servicios más tarde en Ajustes.
login-headline = Toda tu música
login-spotify-detail = Conecta tu cuenta de Spotify Premium. El inicio de sesión se abre en tu navegador, en la página de Spotify.
login-connect-spotify = Conectar con Spotify
login-other-services = Otros servicios
login-or = o
login-offline-title = Sin conexión
login-offline-use = Continuar sin conexión
folder-empty = Esta carpeta está vacía
folder-missing = Esta carpeta ya no está en tu biblioteca

# album and playlist pages

# artist page
artist-eyebrow = Artista
artist-monthly-listeners = { $count ->
    [one] { $value } oyente mensual
   *[other] { $value } oyentes mensuales
}
artist-followers = { $count ->
    [one] { $value } seguidor
   *[other] { $value } seguidores
}
artist-popular = Populares
artist-popular-empty = Todavía no hay nada que reproducir de este artista
artist-favorite-songs = Tus canciones favoritas
artist-favorite-songs-count = { $count ->
    [one] { $count } canción en tus Favoritos
   *[other] { $count } canciones en tus Favoritos
}
artist-releases = Lanzamientos
release-countdown-heading = Cuenta atrás para el lanzamiento
release-countdown-left =
    Sale en { $days ->
        [one] { $days } día
       *[other] { $days } días
    }, { $hours ->
        [one] { $hours } hora
       *[other] { $hours } horas
    }, { $minutes ->
        [one] { $minutes } minuto
       *[other] { $minutes } minutos
    } y { $seconds ->
        [one] { $seconds } segundo
       *[other] { $seconds } segundos
    }
release-countdown-days = { $count ->
        [one] Día
       *[other] Días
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
artist-filter-all = Todo
artist-filter-singles = Sencillos
artist-filter-eps = EP
artist-playlists = Listas
artist-appears-on = Aparece en
album-also-like = También te puede gustar
album-more-by = Más de { $artist }
album-similar-artists = Artistas similares
album-label = ℗ { $label }
album-disc = Disco { $number }
album-disc-work = Disco { $number } · { $work }
album-other-tracks = Otras pistas

# user profile page
user-eyebrow = Perfil
user-followers = { $count ->
    [one] { $value } seguidor
   *[other] { $value } seguidores
}
user-following = { $count ->
   *[other] { $value } siguiendo
}
user-follow = Seguir
user-followed = Siguiendo
user-unfollow = Dejar de seguir
user-playlists = Listas públicas
user-playlists-empty = Todavía no hay listas públicas

# home page
home-greeting-morning = Buenos días
home-greeting-afternoon = Buenas tardes
home-greeting-evening = Buenas noches
home-quick-picks = Selección rápida
home-quick-picks-empty = Marca algunas canciones como favoritas y aparecerán aquí
home-recently-added = Añadidos recientemente
home-newest-releases = Lanzamientos más recientes
home-recently-played = Reproducidos recientemente
home-suggested = Canciones por descubrir
home-most-played = Lo más reproducido
home-favorite-albums = Álbumes favoritos
home-artists = Artistas
home-collection-albums = Álbumes de tu colección

# powerbar (quick search)
powerbar-title = Búsqueda rápida
powerbar-open = Abrir
powerbar-queue = Añadir a la cola
powerbar-song = Ir a la canción
powerbar-mine = En tu biblioteca
powerbar-others = En { $name }

# search page
search-placeholder = ¿Qué quieres escuchar?
search-browse = Explorar
search-submit = Buscar
search-open-link = Abrir el enlace en Tafla
search-recent = Búsquedas recientes
search-forget = Quitar del historial
genre-empty = Todavía no hay nada que mostrar aquí
genre-featured = Destacados
search-best-match = Mejor coincidencia
search-no-matches = Sin coincidencias
search-results = Resultados
search-artists = Artistas
search-albums-playlists = Álbumes y listas
search-songs-stations = Canciones y estaciones de radio
search-services = Servicios en estos resultados
search-also-on = También en { $name }
search-plays-from = Suena desde { $name }
search-services-all = Todos
search-service-count = { $name } · { $count }
search-service-asking = Buscando en { $name }…
search-service-waiting = Todavía buscando…
search-service-found = { $name }: { $count ->
    [0] no se encontró nada
    [one] { $count } resultado
   *[other] { $count } resultados
}
search-service-lost = Ahora mismo no se puede conectar con { $name }. Pulsa para reintentar
search-service-checked = { $name } quiere comprobar que eres una persona. Pulsa para hacer la comprobación
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } canción en la biblioteca
       *[other] { $count } canciones en la biblioteca
    }

# song page
song-eyebrow = Canción
song-view-album = Ver álbum
song-on-album = En { $album }
song-similar = Más como esta
song-waveform = Forma de onda
song-yours = Tú y esta canción
song-yours-plays = { $count ->
    [one] Reproducida una vez
   *[other] Reproducida { $count } veces
}
song-yours-liked = En Favoritos desde el { $date }
song-yours-playlists = { $count ->
    [one] En tu lista
   *[other] En tus listas
}
song-show-in-folder = Mostrar en la carpeta
song-album-artist = Artista del álbum
song-streams-count = { $count ->
    [one] { $shown } reproducción
   *[other] { $shown } reproducciones
}
song-description = Descripción
song-position = Posición
song-label = Sello
song-credits = Créditos
song-performed-by = Interpretada por
song-credits-performance = Intérpretes
song-credits-writing = Composición y letra
song-credits-production = Producción e ingeniería
song-credits-sources = Fuentes
song-role-main-artist = Artista principal
song-role-featured-artist = Artista invitado
song-role-performer = Intérprete
song-role-remixer = Remezclador
song-role-actor = Actor
song-role-conductor = Director
song-role-orchestra = Orquesta
song-role-composer = Compositor
song-role-lyricist = Letrista
song-role-writer = Autor
song-role-arranger = Arreglista
song-role-producer = Productor
song-role-co-producer = Coproductor
song-role-mixing-engineer = Ingeniero de mezcla
song-role-mastering-engineer = Ingeniero de masterización
song-role-recording-engineer = Ingeniero de grabación
song-role-engineer = Ingeniero
song-role-publisher = Editorial
song-role-assistant-engineer = Asistente de ingeniería
song-role-executive-producer = Productor ejecutivo
song-role-vocalist = Voz
song-role-background-vocalist = Coros
song-role-programmer = Programación
song-role-soloist = Solista
song-role-choir = Coro
song-role-chorus-master = Director de coro
song-role-concertmaster = Concertino
song-tempo = Tempo
song-language = Idioma
song-explicit = Explícito
song-local = Archivo local
artist-about = Sobre el artista
artist-about-fallback = Descubre las canciones populares y los lanzamientos del artista.
artist-about-open = Ir al artista
song-copyright = © { $notice }
track-row-name = { $title } de { $artists }

# tags
tags-edit-title = Editar etiquetas
tags-sheet-song = Canción
tags-sheet-album = Álbum
tags-sheet-details = Detalles
tags-title = Título
tags-artist = Artista
tags-artists = Artistas
tags-add-artist = Añadir un artista
tags-remove-artist = Quitar este artista
tags-track = Número de pista
tags-track-total = Pistas del lanzamiento
tags-disc = Número de disco
tags-disc-total = Discos del lanzamiento
tags-album = Álbum
tags-album-artist = Artista del álbum
tags-album-artists = Artistas del álbum
tags-year = Año
tags-genre = Género
tags-composer = Compositor
tags-publisher = Editorial
tags-isrc = ISRC
tags-comment = Comentario
tags-keep-dates = Mantener fecha del archivo

# Nuevos lanzamientos
releases-eyebrow = De los artistas que sigues
releases-checking = Consultando { $done } de { $total } artistas
releases-filters = Tipos de lanzamiento
releases-filter-albums = Álbumes
releases-filter-singles = Sencillos y EP
releases-filter-compilations = Recopilatorios
releases-filter-appears-on = Colaboraciones
releases-empty = Los artistas que sigues no tienen lanzamientos en este período.
releases-no-artists = Sigue a artistas para ver aquí sus nuevos lanzamientos.
releases-filtered = No hay lanzamientos de estos tipos.
releases-not-loaded = No se pudieron cargar los nuevos lanzamientos.
releases-load-more = Cargar más
releases-this-week = Esta semana
releases-last-week = La semana pasada
releases-month = { $month ->
    [1] enero
    [2] febrero
    [3] marzo
    [4] abril
    [5] mayo
    [6] junio
    [7] julio
    [8] agosto
    [9] septiembre
    [10] octubre
    [11] noviembre
   *[12] diciembre
}
releases-month-year = { releases-month } de { $year }
releases-unsupported = Este servicio aún no admite los nuevos lanzamientos.
releases-guest = Nuevos lanzamientos no está disponible en modo invitado. Como no has iniciado sesión, Tafla no puede saber qué artistas sigues.
releases-offline = Vuelve a conectarte para terminar de cargar los lanzamientos.
releases-incomplete = No se pudieron cargar los lanzamientos de algunos artistas.
statistics-title = Tus estadísticas
statistics-periods = Período
statistics-period-week = Semana
statistics-period-month = Mes
statistics-period-year = Año
statistics-period-all = Desde siempre
statistics-listened-week = Tiempo de escucha esta semana
statistics-listened-month = Tiempo de escucha este mes
statistics-listened-year = Tiempo de escucha este año
statistics-listened-all = Tiempo de escucha en total
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } más que a estas alturas { $period ->
    [week] de la semana pasada
    [month] del mes pasado
   *[year] del año pasado
}
statistics-less = { $time } menos que a estas alturas { $period ->
    [week] de la semana pasada
    [month] del mes pasado
   *[year] del año pasado
}
statistics-same = Lo mismo que a estas alturas { $period ->
    [week] de la semana pasada
    [month] del mes pasado
   *[year] del año pasado
}
statistics-plays = { $count ->
    [one] reproducción
   *[other] reproducciones
}
statistics-songs = { $count ->
    [one] canción distinta
   *[other] canciones distintas
}
statistics-peak = Cuando más escuchas
statistics-chart-days = Tiempo de escucha día a día
statistics-chart-months = Tiempo de escucha mes a mes
statistics-chart-hours = Tiempo de escucha por hora del día
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Artistas más reproducidos
statistics-top-songs = Canciones más reproducidas
statistics-top-albums = Álbumes más reproducidos
statistics-empty = Todavía hay muy poco que contar
statistics-empty-detail = Escucha unas cuantas canciones y aquí aparecerán tus artistas, canciones y álbumes favoritos.
statistics-not-loaded = No se pudieron cargar las estadísticas.
statistics-note = Se cuenta lo que reproduces en Tafla, y en otros dispositivos solo mientras Tafla está abierto.
statistics-note-since = { statistics-note } Datos desde el { $date }.
statistics-estimated = El tiempo de escucha hasta el { $date } es una estimación a partir de tu historial de reproducción.
statistics-earlier = Antes
statistics-later = Después
statistics-listened = Tiempo de escucha
statistics-listened-range = Tiempo de escucha: { $range }
statistics-day = { $weekday }, { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } más que { $period ->
    [week] la semana
    [month] el mes
   *[year] el año
} anterior
statistics-less-before = { $time } menos que { $period ->
    [week] la semana
    [month] el mes
   *[year] el año
} anterior
statistics-same-before = Lo mismo que { $period ->
    [week] la semana
    [month] el mes
   *[year] el año
} anterior
statistics-share = { $percent } % de { $period ->
    [week] toda la semana
    [month] todo el mes
    [year] todo el año
   *[all] todo lo que has escuchado
}
statistics-back = Volver al período completo
statistics-back-hours = Volver a todas las horas
statistics-day-ahead = Este día aún no ha llegado
statistics-month-ahead = Este mes aún no ha llegado
statistics-quiet = Aquí reina el silencio
statistics-quiet-day = Ese día no sonó nada.
statistics-quiet-then = En ese período no sonó nada.
statistics-quiet-hour = A esta hora no sonó nada.
statistics-quiet-yet = Todavía no ha sonado nada. Pon algo y aparecerá aquí.
statistics-open-history = Abre tu historial de reproducción
statistics-show-songs = Muestra la clasificación completa de canciones
statistics-open-day = Muestra ese día
statistics-order = Orden
statistics-order-plays = Reproducciones
statistics-order-time = Tiempo
statistics-long-artists = Artistas con más tiempo de escucha
statistics-long-songs = Canciones con más tiempo de escucha
statistics-long-albums = Álbumes con más tiempo de escucha
statistics-show-all = Ver todo ({ $count })
statistics-play-top = Reproducir el top { $count }
statistics-save = Guardar como lista
statistics-days = { $count ->
    [one] { $count } día
   *[other] { $count } días
}
statistics-streak = seguidos con música, tu récord es de { $longest }
statistics-streak-record = seguidos con música, ¡es tu récord!
statistics-streak-longest = seguidos con música, tu racha más larga
statistics-busiest = Cuando más escuchaste: { $time }
statistics-newcomers = { $count ->
    [one] artista que escuchaste por primera vez
   *[other] artistas que escuchaste por primera vez
}
song-fans = Fans
song-fans-boards = Tabla de fans
song-fans-top = Más escuchas
song-fans-first = Primeros
song-fans-top-caption = Quienes más la han escuchado
song-fans-first-caption = Quienes más la escucharon en { $days ->
    [one] su primer día
   *[other] sus primeros { $days } días
}
song-fan-plays = { $count ->
    [one] { $shown } reproducción
   *[other] { $shown } reproducciones
}
