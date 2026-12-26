# track menu
menu-new-playlist = Nouvelle playlist
menu-remove-copies-from-playlist = { $count ->
    [one] Retirer { $count } copie de la playlist
   *[other] Retirer les { $count } copies de la playlist
}
menu-new-folder = Nouveau dossier
menu-import-playlist = Importer une playlist…
menu-playlist-from-folder = Playlist depuis un dossier…
menu-no-playlists = Aucune playlist
menu-search-playlists = Rechercher une playlist
menu-search-folders = Rechercher un dossier
menu-save-library = Bibliothèque
menu-add-to-library = Ajouter aux favoris
menu-remove-from-library = Retirer des favoris
menu-side-like = Ajouter aux favoris sur { $name }
menu-side-unlike = Retirer de vos favoris sur { $name }
menu-remove-tracks-from-playlist = { $count ->
    [one] Retirer { $count } titre de la playlist
   *[other] Retirer { $count } titres de la playlist
}
menu-remove-tracks-from-history = { $count ->
    [one] Retirer { $count } titre de l'historique
   *[other] Retirer { $count } titres de l'historique
}
menu-download = Télécharger
menu-remove-download = Supprimer le téléchargement
menu-downloading = Téléchargement en cours. Cliquer pour arrêter
menu-start-radio = Lancer la radio
menu-repost = Reposter
menu-unrepost = Retirer le repost
menu-follow-person = Suivre cette personne
menu-unfollow-person = Ne plus suivre cette personne
menu-follow-checking = Vérification du suivi…
menu-go-to-album = Aller à l'album
menu-go-to-artist = Aller à l'artiste
menu-go-to-playlist = Aller à la playlist
menu-go-to-folder = Aller au dossier
menu-move-to-folder = Déplacer vers un dossier
menu-folder-top = Aucun dossier
menu-view-details = Voir les détails
menu-open-in-apple-music = Ouvrir dans Apple Music
menu-copy-link = Copier le lien
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = S'ouvre sur n'importe quel service via sono.rs
menu-copy-local-path = Chemin local
menu-select-all = Tout sélectionner
menu-remove-from-queue = Retirer de la file d'attente
menu-export-playlist = Exporter la playlist…
menu-add-playlist-to-library = Ajouter à la bibliothèque
menu-remove-playlist-from-library = Retirer de la bibliothèque
menu-make-playlist-public = Rendre publique
menu-make-playlist-private = Rendre privée
menu-play-artist = Lire l'artiste
menu-play-album = Lire l'album
menu-play-playlist = Lire la playlist
menu-play-from = Lire depuis
menu-find-copy = Chercher sur un autre service
menu-play-station = Écouter la station

# playlist editor
menu-copy-link-none = Aucun lien à partager
menu-copy-link-local = Les artistes et playlists locaux n'ont pas de lien
menu-play-next = { $count ->
    [1] Lire juste après
    [one] Lire { $count } titre juste après
   *[other] Lire { $count } titres juste après
}
menu-add-to-queue = { $count ->
    [1] Ajouter à la file d'attente
    [one] Ajouter { $count } titre à la file d'attente
   *[other] Ajouter { $count } titres à la file d'attente
}
menu-play-last = { $count ->
    [1] Lire en dernier
    [one] Lire { $count } titre en dernier
   *[other] Lire { $count } titres en dernier
}
menu-delete-track-files = { $count ->
    [1] Supprimer le fichier du titre
    [one] Supprimer le fichier de { $count } titre
   *[other] Supprimer les fichiers de { $count } titres
}
menu-add-to-playlist = { $count ->
    [1] Ajouter à une playlist
    [one] Ajouter { $count } titre à une playlist
   *[other] Ajouter { $count } titres à une playlist
}

# smart rules
smart-rules-create-title = Nouvelle playlist intelligente
smart-rules-edit-title = Règles intelligentes
smart-rules-loading = Lecture des règles depuis le serveur…
smart-rules-saving = Enregistrement…
smart-rules-failed-title = Impossible de lire les règles
smart-rules-match-all = Respecter chacune
smart-rules-match-any = Respecter l'une
smart-rules-match-toggle = Respecter toutes ces règles, ou l'une d'entre elles
smart-rules-of-following = des règles suivantes
smart-rules-add-condition = Ajouter une condition
smart-rules-add-group = Ajouter un groupe
smart-rules-remove-group = Retirer ce groupe
smart-rules-remove-condition = Retirer cette règle
smart-rules-empty-group = Aucune règle pour l'instant
smart-rules-field = Champ
smart-rules-custom-field = Champ personnalisé
smart-rules-custom-field-pick = Champ personnalisé…
smart-rules-custom-field-placeholder = Nom du tag
smart-rules-operator = Opérateur
smart-rules-value-placeholder = Valeur
smart-rules-range-and = et
smart-rules-true = Oui
smart-rules-false = Non
smart-rules-unknown-note = Conservé tel que le serveur l'a envoyé
smart-rules-synced-title = Cette playlist est synchronisée depuis un fichier
smart-rules-synced-message = La prochaine analyse peut écraser une modification faite ici.
smart-rules-sort-label = Trier par
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = Aucun sens
smart-rules-order-asc = Croissant
smart-rules-order-desc = Décroissant
smart-rules-order-toggle = Sens du tri
smart-rules-limit-label = Limite
smart-rules-limit-placeholder = Tous les résultats
smart-rules-problem-empty-group = Le groupe ne contient aucune règle
smart-rules-problem-missing-field = La condition ne nomme aucun champ
smart-rules-problem-range = Une plage demande une borne inférieure et une borne supérieure
smart-rules-problem-days = Un nombre de jours demande un nombre
smart-rules-problem-playlist = Une règle de playlist demande une playlist
smart-rules-problem-truth = La règle demande une valeur vrai ou faux
smart-rules-problem-compared = La valeur ne correspond pas à la règle
smart-rules-problem-boolean = Un champ booléen demande une valeur vrai ou faux
smart-rules-problem-bad-order = Le sens est asc ou desc

# playlist editor
playlist-name-placeholder = Nom de la playlist
playlist-create-title = Créer une playlist
playlist-create-shelf = Enregistrer dans
playlist-edit-title = Modifier la playlist
playlist-cover-choose = Choisir une image
playlist-cover-remove = Retirer la couverture
playlist-cover-unopenable = Tafla ne peut pas ouvrir ce fichier
playlist-cover-too-large = Cette image dépasse 40 Mo
playlist-cover-not-a-picture = Ce fichier n'est pas une image JPEG, PNG ou WebP

# cover viewer
playlist-delete-title = Supprimer la playlist
folder-name-placeholder = Nom du dossier
folder-create-title = Créer un dossier
folder-rename-title = Renommer le dossier
folder-delete-title = Supprimer le dossier
folder-delete-confirm = Supprimer « { $name } » ? Les playlists qu'il contient restent dans votre bibliothèque.
playlist-again-title = L'ajouter encore ?
playlist-again-confirm = Ce titre est déjà dans « { $name } ». En ajouter une copie ?
playlist-again-add = Ajouter quand même

# station editor
station-create = Nouvelle station
station-create-title = Nouvelle station de radio
station-edit-title = Modifier la station de radio
station-delete-title = Supprimer la station de radio
station-name = Nom
station-name-placeholder = Nom de la station
station-name-missing = Donnez un nom à la station
station-address = Adresse du flux
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Saisissez une adresse commençant par http:// ou https://
station-homepage = Site web
station-homepage-placeholder = Facultatif
station-cover = Logo
station-cover-placeholder = Adresse de l'image (facultatif)
station-cover-choose = Choisir une image
station-play = Lire
station-website = Ouvrir le site web
station-copy-address = Copier l'adresse du flux
station-edit = Modifier
station-remove = Supprimer
stations-import = Importer des stations
stations-export = Exporter les stations
menu-import-stations = Importer des stations…
menu-export-stations = Exporter les stations…

# confirm

# cover viewer
cover-view = Voir la pochette
cover-zoom-in = Zoom avant
cover-zoom-out = Zoom arrière
cover-zoom-fit = Ajuster à la fenêtre
cover-copy-address = Copier l'adresse de l'image

# confirm
confirm-delete-track-files-title = Supprimer les fichiers des titres ?
confirm-delete-track-files = { $count ->
    [one] Le fichier sera définitivement supprimé du disque. Cette action est irréversible.
   *[other] Les { $count } fichiers seront définitivement supprimés du disque. Cette action est irréversible.
    }
confirm-uninstall-widevine-title = Désinstaller le module Widevine ?
confirm-uninstall-widevine = Tafla supprime la copie téléchargée depuis Google. { -protected-tracks } ne pourront plus être lus tant que Tafla ne l'aura pas téléchargée à nouveau.
confirm-remove-soloist-title = Supprimer Soloist ?
confirm-remove-soloist = Tafla supprime le programme Soloist, votre clé API et sa connexion. Spotify repasse par le lecteur intégré.
confirm-remove-downloads-title = Supprimer tous les téléchargements ?
confirm-remove-downloads = Tous les titres téléchargés sont supprimés de cet ordinateur, pour tous les services. Ils seront de nouveau lus en streaming jusqu'à ce que vous les téléchargiez à nouveau.
confirm-delete-named = Supprimer « { $name } » ? Cette action est irréversible.
confirm-delete-comment-title = Supprimer ce commentaire ?
confirm-delete-comment = Il disparaîtra du titre pour tout le monde. Cette action est irréversible.
confirm-open-website-title = Ouvrir un site web ?
confirm-open-website = { $url } va s’ouvrir dans votre navigateur.
confirm-continue = Continuer
confirm-leave-playlist-title = Quitter cette playlist ?
confirm-leave-playlist = Vous ne participerez plus à « { $name } ». Vous ne pourrez revenir que si quelqu'un vous invite à nouveau.
confirm-remove-copies-title = Retirer toutes les copies ?
confirm-remove-copies = { $count ->
    [one] { $count } copie sera retirée de la playlist, pas seulement celles que vous avez sélectionnées.
   *[other] Les { $count } copies des titres sélectionnés seront retirées de la playlist, pas seulement celles que vous avez sélectionnées.
}
confirm-remove-copies-all = Tout retirer
confirm-discard-theme-title = Abandonner le thème non enregistré ?
confirm-discard-theme = Vos modifications de « { $name } » seront perdues.

# copying a playlist to another service
menu-copy-to-service = Copier vers un autre service
transfer-title = Copier vers un autre service
transfer-choose = Où copier « { $name } » ? Tafla y cherche chaque titre et vous montre le résultat avant de créer quoi que ce soit.
transfer-no-targets = Connectez-vous d'abord à un autre service, ou ajoutez un dossier de musique. La copie vers Deezer n'est pas encore possible.
transfer-accounts = Ouvrir les comptes
transfer-opening = Préparation…
transfer-looking = Recherche des titres de « { $name } » ({ $service })
transfer-copying = Ajout des titres à « { $name } » ({ $service })
transfer-progress = { $done } sur { $all }
transfer-slowed = { $service } demande une pause, Tafla patiente donc un instant.
transfer-all = Tous { $count }
transfer-found = Trouvés { $count }
transfer-unsure = Incertains { $count }
transfer-missing = Introuvables { $count }
transfer-left-out = Écartés { $count }
transfer-filter = Titres à afficher
transfer-name = Nom de la nouvelle playlist
transfer-review = Vérifiez les titres avant de copier « { $name } » ({ $service }). Votre playlist reste telle quelle.
transfer-private = La nouvelle playlist sera privée.
transfer-visibility = Tafla ne peut pas choisir qui voit les playlists sur { $service }. Pensez à vérifier ce réglage sur le service après la copie.
transfer-single = Un titre présent plusieurs fois n'y est ajouté qu'une seule fois.
transfer-limit = Une playlist sur { $service } contient au maximum { $count } titres, seuls les { $count } premiers y sont donc ajoutés.
transfer-unsure-note = { $count ->
    [one] Un titre dont Tafla n'est pas sûre est écarté, sauf si vous l'acceptez.
   *[other] { $count } titres dont Tafla n'est pas sûre sont écartés, sauf si vous les acceptez.
}
transfer-accept-unsure = Accepter tous les incertains
transfer-create = { $count ->
    [one] Créer une playlist avec { $count } titre
   *[other] Créer une playlist avec { $count } titres
}
transfer-accept = Utiliser ce titre
transfer-other = Choisir une autre correspondance
transfer-leave-out = Écarter
transfer-bring-back = Remettre
transfer-nothing = Introuvable
transfer-unchecked = Vérification impossible
transfer-skipped = Écarté
transfer-doubt-title = autre titre ?
transfer-doubt-artist = autre artiste ?
transfer-doubt-guest = autres invités ?
transfer-doubt-version = autre version ?
transfer-doubt-length = durée différente
transfer-doubt-explicit = censuré ou explicite ?
transfer-picker = Choisir une correspondance pour « { $name } »
transfer-search-placeholder = Rechercher par artiste et titre
transfer-search = Rechercher
transfer-search-empty = Aucun résultat. Essayez d'autres mots.
transfer-choices = Titres trouvés
transfer-choose-this = Choisir
transfer-chosen = Choisi
transfer-back = Revenir à la liste
transfer-hide = Continuer en arrière-plan
transfer-stop = Arrêter
transfer-continue = Continuer
transfer-end = Terminer ici
transfer-paused-busy = { $service } n'accepte plus de requêtes pour l'instant. Patientez quelques minutes, puis continuez.
transfer-paused-offline = { $service } est injoignable. Vérifiez votre connexion, puis continuez.
transfer-paused-signed-out = { $service } demande une nouvelle connexion. Reconnectez-vous dans les paramètres, puis continuez.
transfer-paused-refused = { $service } a refusé la dernière requête, Tafla s'est donc arrêtée.
transfer-paused-empty = Il n'y a aucun titre à copier ici.
transfer-paused-stopped = Vous avez arrêté la copie.
transfer-paused-interrupted = Tafla a été fermée avant la fin de la copie.
transfer-kept = « { $name } » contient déjà { $done } des { $all } titres. Si vous continuez, seul le reste est ajouté, sans doublon.
transfer-done = { $count ->
    [one] { $count } titre copié dans « { $name } » ({ $service }).
   *[other] { $count } titres copiés dans « { $name } » ({ $service }).
}
transfer-refused = { $service } n'a pas accepté : { $songs }
transfer-refused-more = { $service } n'a pas accepté { $songs } et { $count } de plus
transfer-short = { $count ->
    [one] { $service } affiche un titre de moins que ce que Tafla a ajouté. Vérifiez la playlist sur ce service.
   *[other] { $service } affiche { $count } titres de moins que ce que Tafla a ajouté. Vérifiez la playlist sur ce service.
}
transfer-exposed = Tafla n'a pas pu rendre la playlist privée. Vérifiez qui la voit sur { $service }.
transfer-open = Ouvrir la playlist
