members-title = Membres
members-empty = Lancez ou rejoignez une Session pour voir qui écoute avec vous
members-picked = A ajouté le titre en cours à la file d'attente
members-listens-on = { $name }, écoute sur { $service }

participants-title = Participants
participants-open = Afficher les participants
participants-two = { $first } et { $second }
participants-more = { $first }, { $second } et { $others } de plus
participants-you = { $name } (vous)
participants-creator = A créé la playlist
participants-contributor = Participe
participants-viewer = Peut écouter
participants-added = { $count ->
    [0] Aucun titre ajouté
    [one] { $count } titre
   *[other] { $count } titres
}
participants-profile = Ouvrir le profil
participants-incomplete = Les personnes qui n'ont rien ajouté peuvent manquer ici.
participants-open-in = Ouvrir dans { $service }
playlist-invite = Copier le lien d'invitation
playlist-leave = Quitter la playlist

# login
login-restoring = Vérification de votre session enregistrée…
login-authorizing = En attente de l'autorisation dans votre navigateur…
login-browser-confirmed = Connexion réussie. Vous pouvez revenir dans Tafla.
login-signed-in = Connecté en tant que { $name }
login-failed-title = Échec de la connexion
login-window-title = Se connecter à { $provider }
challenge-window-title = Montrez à { $provider } que vous n'êtes pas un robot
login-problem-region = Spotify n'ouvre pas de session depuis le pays où vous êtes. Connectez-vous depuis votre pays d'origine, ou changez le pays de votre compte Spotify.
login-problem-credentials = Votre session enregistrée pour ce service n'est plus valide. Reconnectez-vous pour continuer.
login-problem-password = Le serveur n'a pas accepté ce nom d'utilisateur et ce mot de passe. Vérifiez-les et réessayez.
login-problem-server = Tafla n'a pas pu se connecter à ce serveur. Vérifiez l'adresse et le port, que le serveur est en marche et, pour une adresse https, que son certificat est approuvé.
login-problem-network = Tafla n'a pas pu joindre le service de musique. Vérifiez votre connexion internet et réessayez.
login-problem-blocked = Le service de musique refuse les connexions depuis votre réseau. Si vous utilisez un VPN, essayez un autre serveur ou désactivez-le.
login-problem-cancelled = La connexion n'a pas été approuvée dans le navigateur, ou le délai a expiré. Recommencez pour aller au bout.
login-problem-refused = Spotify a refusé la connexion. Patientez un instant et réessayez.
login-problem-window = La fenêtre de connexion n'a pas pu s'ouvrir. Elle a besoin de Microsoft Edge WebView2. Installez ou mettez à jour WebView2 depuis le site de Microsoft, ou choisissez de coller les cookies manuellement.
login-problem-premium = Tafla diffuse via Spotify Premium, et ce compte ne l'a pas. Connectez-vous avec un compte Premium pour continuer.
login-problem-subscription = Aucun abonnement actif sur cet identifiant Apple.
login-subscription-check = Vérifier Apple Music
login-sign-in = Se connecter avec { $provider }
login-connect-cookies = Coller les cookies manuellement
login-cookie-open = Ouvrir { $provider }
login-cookie-submit = Continuer
login-cookie-hint = Collez ici l'en-tête de requête Cookie
login-cookie-step-1 = Ouvrez music.youtube.com et vérifiez que vous êtes connecté. Une fenêtre de navigation privée fonctionne le mieux.
login-cookie-step-2 = Appuyez sur F12, ouvrez l'onglet Réseau et rechargez la page.
login-cookie-step-3 = Sélectionnez une requête nommée « browse » ou « next ».
login-cookie-step-4 = Dans les en-têtes, trouvez Cookie sous les en-têtes de requête, faites un clic droit dessus et copiez sa valeur.
login-cookie-step-note = Collez la valeur entière ci-dessous : le panneau Cookies de la requête ne suffit pas, car la valeur doit contenir SAPISID et __Secure-3PAPISID.
login-cookie-header-title = Collez vos cookies { $provider } pour terminer la connexion
login-cookie-apple-step-3 = Sélectionnez n'importe quelle requête vers { $site }.
login-cookie-apple-note = Veillez à coller la valeur entière, y compris { $cookie }.
login-cookie-named-title = Collez votre cookie { $provider } pour terminer la connexion
login-cookie-named-hint = Collez ici la valeur du cookie
login-cookie-named-step-1 = Ouvrez { $site } et vérifiez que vous êtes connecté.
login-cookie-named-step-2 = Appuyez sur F12 et ouvrez l'onglet Stockage dans Firefox, ou l'onglet Application dans Chrome.
login-cookie-named-step-3 = Dépliez Cookies, sélectionnez { $site } et trouvez le cookie nommé { $cookie }.
login-cookie-named-step-4 = Double-cliquez sur sa valeur et copiez-la.
login-cookie-named-note = La valeur de { $cookie } seule suffit. Un en-tête Cookie entier copié depuis l'onglet Réseau fonctionne aussi.
login-guest-title = Mode invité
login-guest-use = Utiliser le mode invité
login-device-code = Saisissez ce code sur { $url }
login-server-title = Connectez-vous à votre serveur Subsonic
login-server-detail = Navidrome, Gonic ou tout autre serveur OpenSubsonic.
login-subsonic-hint = Pour Navidrome, Gonic et tout autre serveur OpenSubsonic.
login-server-hint = https://music.example.com
login-jellyfin-title = Se connecter à Jellyfin
login-jellyfin-detail = Connectez-vous avec votre compte Jellyfin.
login-quick-connect = Se connecter avec Quick Connect
login-username-hint = Nom d'utilisateur
login-password-hint = Mot de passe
login-server-submit = Se connecter
login-server-edit-title = Modifier le serveur
login-password-keep = Laissez vide pour garder le mot de passe actuel.
login-connection-name = Nom
login-connection-name-hint = Serveur de la maison
login-account-title = Choisir un compte
login-account-detail = Cette session est connectée à plusieurs comptes Google. Choisissez celui que Tafla doit utiliser.
login-profile-title = Choisir un profil
login-profile-detail = Ce compte a plusieurs profils. Choisissez celui que Tafla doit utiliser.
login-server-pick-title = Choisir un serveur
login-server-pick-detail = Ce compte Plex a accès à plusieurs serveurs. Choisissez celui sur lequel Tafla doit lire.
login-library-title = Choisir une bibliothèque musicale
login-library-detail = Ce serveur a plusieurs bibliothèques musicales. Choisissez celle que Tafla doit afficher.
login-choose-title = Se connecter à { $provider }
login-choose-detail = Choisissez comment vous connecter à { $provider }.
login-providers = Services de musique
login-welcome-title = Bienvenue dans Tafla
login-welcome-detail = Vous pourrez ajouter d'autres services plus tard dans les paramètres.
login-headline = Toute votre musique
login-spotify-detail = Connectez votre compte Spotify Premium. La connexion s'ouvre dans votre navigateur, sur la page de Spotify.
login-connect-spotify = Connecter Spotify
login-other-services = Autres services
login-or = ou
login-offline-title = Hors ligne
login-offline-use = Continuer hors ligne

# album and playlist pages

# playlist folder page
folder-empty = Ce dossier est vide
folder-missing = Ce dossier n'est plus dans votre bibliothèque

# artist page
artist-eyebrow = Artiste
artist-monthly-listeners = { $count ->
    [one] { $value } auditeur mensuel
   *[other] { $value } auditeurs mensuels
}
artist-followers = { $count ->
    [one] { $value } abonné
   *[other] { $value } abonnés
}
artist-popular = Populaires
artist-popular-empty = Rien à écouter de cet artiste pour l'instant
artist-favorite-songs = Vos titres favoris
artist-favorite-songs-count = { $count ->
    [one] { $count } titre dans vos favoris
   *[other] { $count } titres dans vos favoris
}
artist-releases = Sorties
release-countdown-heading = Compte à rebours avant la sortie
release-countdown-left =
    Sortie dans { $days ->
        [one] { $days } jour
       *[other] { $days } jours
    }, { $hours ->
        [one] { $hours } heure
       *[other] { $hours } heures
    }, { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    } et { $seconds ->
        [one] { $seconds } seconde
       *[other] { $seconds } secondes
    }
release-countdown-days = { $count ->
        [one] Jour
       *[other] Jours
    }
release-countdown-hours = { $count ->
        [one] Heure
       *[other] Heures
    }
release-countdown-minutes = { $count ->
        [one] Minute
       *[other] Minutes
    }
release-countdown-seconds = { $count ->
        [one] Seconde
       *[other] Secondes
    }
artist-filter-all = Toutes
artist-filter-singles = Singles
artist-filter-eps = EP
artist-playlists = Playlists
artist-appears-on = Apparaît sur
album-also-like = Vous aimerez peut-être aussi
album-more-by = Plus de { $artist }
album-similar-artists = Artistes similaires
album-label = ℗ { $label }
album-disc = Disque { $number }
album-disc-work = Disque { $number } · { $work }
album-other-tracks = Autres titres

# user profile page
user-eyebrow = Profil
user-followers = { $count ->
    [one] { $value } abonné
   *[other] { $value } abonnés
}
user-following = { $count ->
    [one] { $value } abonnement
   *[other] { $value } abonnements
}
user-follow = Suivre
user-followed = Suivi
user-unfollow = Ne plus suivre
user-playlists = Playlists publiques
user-playlists-empty = Aucune playlist publique pour le moment

# home page
home-greeting-morning = Bonjour
home-greeting-afternoon = Bonjour
home-greeting-evening = Bonsoir
home-quick-picks = Sélection rapide
home-quick-picks-empty = Likez quelques titres et ils apparaîtront ici
home-recently-added = Ajoutés récemment
home-newest-releases = Dernières sorties
home-recently-played = Écoutés récemment
home-suggested = Titres à découvrir
home-most-played = Les plus écoutés
home-favorite-albums = Albums favoris
home-artists = Artistes
home-collection-albums = Albums de votre collection

# powerbar (quick search)
powerbar-title = Recherche rapide
powerbar-open = Ouvrir
powerbar-queue = Ajouter à la file d'attente
powerbar-song = Aller au titre
powerbar-mine = Dans votre bibliothèque
powerbar-others = Sur { $name }

# search page
search-placeholder = Que voulez-vous écouter ?
search-browse = Parcourir
search-submit = Rechercher
search-open-link = Ouvrir le lien dans Tafla
search-recent = Recherches récentes
search-forget = Retirer de l'historique
genre-empty = Rien à afficher ici pour l'instant
genre-featured = À la une
search-best-match = Meilleur résultat
search-no-matches = Aucun résultat
search-results = Résultats
search-artists = Artistes
search-albums-playlists = Albums et playlists
search-songs-stations = Titres et stations de radio
search-services = Services dans ces résultats
search-also-on = Aussi sur { $name }
search-plays-from = Lu depuis { $name }
search-services-all = Tous
search-service-count = { $name } · { $count }
search-service-asking = Recherche sur { $name }…
search-service-waiting = Recherche toujours en cours…
search-service-found = { $name } : { $count ->
    [0] aucun résultat
    [one] { $count } résultat
   *[other] { $count } résultats
}
search-service-lost = { $name } est injoignable pour le moment. Cliquez pour réessayer
search-service-checked = { $name } veut s'assurer que vous êtes humain. Cliquez pour faire la vérification
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } titre dans la bibliothèque
       *[other] { $count } titres dans la bibliothèque
    }

# song page
song-eyebrow = Titre
song-view-album = Voir l'album
song-on-album = Sur { $album }
song-similar = Titres similaires
song-waveform = Forme d'onde
song-yours = Ce titre et vous
song-yours-plays = { $count ->
    [one] Écouté une fois
   *[other] Écouté { $count } fois
}
song-yours-liked = Aimé le { $date }
song-yours-playlists = { $count ->
    [one] Dans votre playlist
   *[other] Dans vos playlists
}
song-show-in-folder = Afficher dans le dossier
song-album-artist = Artiste de l'album
song-streams-count = { $count ->
    [one] { $shown } écoute
   *[other] { $shown } écoutes
}
song-description = Description
song-position = Position
song-label = Label
song-credits = Crédits
song-performed-by = Interprété par
song-credits-performance = Interprétation
song-credits-writing = Composition et paroles
song-credits-production = Production et ingénierie
song-credits-sources = Sources
song-role-main-artist = Artiste principal
song-role-featured-artist = Artiste invité
song-role-performer = Interprète
song-role-remixer = Remix
song-role-actor = Acteur
song-role-conductor = Direction d'orchestre
song-role-orchestra = Orchestre
song-role-composer = Composition
song-role-lyricist = Paroles
song-role-writer = Écriture
song-role-arranger = Arrangements
song-role-producer = Production
song-role-co-producer = Coproduction
song-role-mixing-engineer = Mixage
song-role-mastering-engineer = Mastering
song-role-recording-engineer = Enregistrement
song-role-engineer = Ingénierie du son
song-role-publisher = Édition
song-role-assistant-engineer = Ingénierie du son (assistance)
song-role-executive-producer = Production exécutive
song-role-vocalist = Chant
song-role-background-vocalist = Chœurs
song-role-programmer = Programmation
song-role-soloist = Soliste
song-role-choir = Chœur
song-role-chorus-master = Direction de chœur
song-role-concertmaster = Violon solo
song-tempo = Tempo
song-language = Langue
song-explicit = Explicite
song-local = Fichier local
artist-about = À propos de l'artiste
artist-about-fallback = Découvrez les titres populaires et les sorties de l'artiste.
artist-about-open = Aller à l'artiste
song-copyright = © { $notice }
track-row-name = { $title } par { $artists }

# tags
tags-edit-title = Modifier les tags
tags-sheet-song = Titre
tags-sheet-album = Album
tags-sheet-details = Détails
tags-title = Titre
tags-artist = Artiste
tags-artists = Artistes
tags-add-artist = Ajouter un artiste
tags-remove-artist = Retirer cet artiste
tags-track = Numéro de piste
tags-track-total = Titres dans la sortie
tags-disc = Numéro de disque
tags-disc-total = Disques dans la sortie
tags-album = Album
tags-album-artist = Artiste de l’album
tags-album-artists = Artistes de l'album
tags-year = Année
tags-genre = Genre
tags-composer = Compositeur
tags-publisher = Éditeur
tags-isrc = ISRC
tags-comment = Commentaire
tags-keep-dates = Garder la date du fichier

# New releases
releases-eyebrow = Des artistes que vous suivez
releases-checking = Vérification des artistes : { $done } sur { $total }
releases-filters = Types de sorties
releases-filter-albums = Albums
releases-filter-singles = Singles et EP
releases-filter-compilations = Compilations
releases-filter-appears-on = Participations
releases-empty = Aucune sortie des artistes que vous suivez sur cette période.
releases-no-artists = Suivez des artistes pour voir leurs nouvelles sorties ici.
releases-filtered = Aucune sortie de ces types.
releases-not-loaded = Impossible de charger les nouvelles sorties.
releases-load-more = Charger plus
releases-this-week = Cette semaine
releases-last-week = La semaine dernière
releases-month = { $month ->
    [1] Janvier
    [2] Février
    [3] Mars
    [4] Avril
    [5] Mai
    [6] Juin
    [7] Juillet
    [8] Août
    [9] Septembre
    [10] Octobre
    [11] Novembre
   *[12] Décembre
}
releases-month-year = { releases-month } { $year }
releases-unsupported = Ce service ne prend pas encore en charge les nouvelles sorties.
releases-guest = Les nouvelles sorties ne sont pas disponibles en mode invité. Sans compte connecté, Tafla ne peut pas voir quels artistes vous suivez.
releases-offline = Reconnectez-vous à internet pour finir de charger les nouvelles sorties.
releases-incomplete = Les sorties de certains artistes n'ont pas pu être chargées.

statistics-title = Vos statistiques
statistics-periods = Période
statistics-period-week = Semaine
statistics-period-month = Mois
statistics-period-year = Année
statistics-period-all = Depuis le début
statistics-listened-week = Temps d'écoute cette semaine
statistics-listened-month = Temps d'écoute ce mois-ci
statistics-listened-year = Temps d'écoute cette année
statistics-listened-all = Temps d'écoute total
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } de plus qu'au même moment { $period ->
    [week] la semaine dernière
    [month] le mois dernier
   *[year] l'année dernière
}
statistics-less = { $time } de moins qu'au même moment { $period ->
    [week] la semaine dernière
    [month] le mois dernier
   *[year] l'année dernière
}
statistics-same = Autant qu'au même moment { $period ->
    [week] la semaine dernière
    [month] le mois dernier
   *[year] l'année dernière
}
statistics-plays = { $count ->
    [one] écoute
   *[other] écoutes
}
statistics-songs = { $count ->
    [one] titre différent
   *[other] titres différents
}
statistics-peak = Le moment où vous écoutez le plus
statistics-chart-days = Temps d'écoute jour par jour
statistics-chart-months = Temps d'écoute mois par mois
statistics-chart-hours = Temps d'écoute selon l'heure de la journée
statistics-bar = { $when } : { $time }, { $plays }
statistics-top-artists = Artistes les plus écoutés
statistics-top-songs = Titres les plus écoutés
statistics-top-albums = Albums les plus écoutés
statistics-empty = Pas encore assez d'écoutes
statistics-empty-detail = Écoutez quelques titres, et vos artistes, titres et albums préférés apparaîtront ici.
statistics-not-loaded = Impossible de charger les statistiques.
statistics-note = Ces chiffres comptent ce que vous écoutez dans Tafla, et sur d'autres appareils seulement quand Tafla est ouverte.
statistics-note-since = { statistics-note } Données depuis le { $date }.
statistics-estimated = Le temps d'écoute jusqu'au { $date } est estimé à partir de votre historique d'écoute.
statistics-earlier = Plus tôt
statistics-later = Plus tard
statistics-listened = Temps d'écoute
statistics-listened-range = Temps d'écoute : { $range }
statistics-day = { $weekday } { $day } { $month }
statistics-with-year = { $when } { $year }
statistics-range-month = { $from }–{ $to } { $month }
statistics-range-months = { $from } { $first } – { $to } { $last }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } de plus que { $period ->
    [week] la semaine
    [month] le mois
   *[year] l'année
} d'avant
statistics-less-before = { $time } de moins que { $period ->
    [week] la semaine
    [month] le mois
   *[year] l'année
} d'avant
statistics-same-before = Autant que { $period ->
    [week] la semaine
    [month] le mois
   *[year] l'année
} d'avant
statistics-share = { $percent } % { $period ->
    [week] de toute la semaine
    [month] de tout le mois
    [year] de toute l'année
   *[all] de toutes vos écoutes
}
statistics-back = Revenir à toute la période
statistics-back-hours = Revenir à toutes les heures
statistics-day-ahead = Ce jour n'est pas encore arrivé
statistics-month-ahead = Ce mois n'est pas encore arrivé
statistics-quiet = Silence complet
statistics-quiet-day = Aucune écoute ce jour-là.
statistics-quiet-then = Aucune écoute à cette période.
statistics-quiet-hour = Aucune écoute à cette heure-là.
statistics-quiet-yet = Aucune écoute pour l'instant. Lancez un titre et il apparaîtra ici.
statistics-open-history = Ouvre votre historique d'écoute
statistics-show-songs = Affiche le classement complet des titres
statistics-open-day = Affiche ce jour
statistics-order = Ordre
statistics-order-plays = Écoutes
statistics-order-time = Temps
statistics-long-artists = Artistes écoutés le plus longtemps
statistics-long-songs = Titres écoutés le plus longtemps
statistics-long-albums = Albums écoutés le plus longtemps
statistics-show-all = Tout afficher ({ $count })
statistics-play-top = Lire le top { $count }
statistics-save = Enregistrer comme playlist
statistics-days = { $count ->
    [one] { $count } jour
   *[other] { $count } jours
}
statistics-streak = de musique d'affilée, votre record est de { $longest }
statistics-streak-record = de musique d'affilée, c'est votre record !
statistics-streak-longest = d'affilée, votre plus longue série en musique
statistics-busiest = Votre plus grosse journée d'écoute : { $time }
statistics-newcomers = { $count ->
    [one] artiste écouté pour la première fois
   *[other] artistes écoutés pour la première fois
}
song-fans = Fans
song-fans-boards = Classement des fans
song-fans-top = Top
song-fans-first = Premiers
song-fans-top-caption = L'ont le plus écouté
song-fans-first-caption = L'ont le plus écouté { $days ->
    [one] le premier jour
   *[other] les { $days } premiers jours
}
song-fan-plays = { $count ->
    [one] { $shown } écoute
   *[other] { $shown } écoutes
}
