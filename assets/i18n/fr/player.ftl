# queue panel
queue-title = File d'attente
queue-history = Historique
queue-now-playing = En cours de lecture
playing-open-lyrics = Ouvrir les paroles
lyrics-centre = Paroles au centre
lyrics-centre-leave = Revenir à la pochette
friends-title = Activité de vos amis
friends-now = Maintenant
friends-row = { $name } : { $title }, { $artists }
friends-own-row = Vous, { $name } : { $title }, { $artists }
friends-you = Vous
friends-loading = Recherche de ce qu'écoutent vos amis…
friends-empty = Aucun de vos amis n'est actif
friends-empty-detail = Les personnes que vous suivez apparaissent ici dès qu'elles partagent ce qu'elles écoutent.
friends-failed = Impossible de charger l'activité de vos amis
friends-failed-detail = Votre service de musique ne la propose pas officiellement, elle peut donc parfois ne pas fonctionner.
queue-from = Depuis
queue-from-radio = Radio de { $name }
queue-next-in-queue = Suivant dans la file d'attente
queue-up-next = À suivre
queue-reset = Réinitialiser
queue-clear = Vider
queue-save = Enregistrer comme playlist
player-add-to-playlist = Ajouter à une playlist
queue-added-by = Ajouté par { $name }
queue-empty = Votre file d'attente est vide
queue-similar = Titres similaires
queue-radio = Lire automatiquement des titres similaires
queue-recommended = Recommandé par la lecture aléatoire intelligente
queue-return-playing = Revenir à la lecture en cours
queue-peek-next = Suivant
queue-peek-open = Ouvrir la file d'attente

# player bar
player-nothing-playing = Aucune lecture en cours
player-shuffle = Lecture aléatoire
player-shuffle-on = Lecture aléatoire activée
player-shuffle-smart = Lecture aléatoire intelligente
player-repeat = Répéter
player-repeat-all = Tout répéter
player-repeat-one = Répéter le titre
player-mute = Couper le son
player-unmute = Rétablir le son
player-previous = Titre précédent
player-next = Titre suivant
player-previous-station = Station précédente
player-next-station = Station suivante
player-fullscreen = En cours de lecture
player-fullscreen-leave = Quitter « En cours de lecture »
player-time-left = -{ $time }
player-time-left-spoken = Il reste { $time }
devices-this-computer = Cet ordinateur
devices-connecting = Connexion…
player-away = Lecture sur { $device }
player-away-connecting = Connexion à { $device }
player-away-here = Lire ici
devices-jam-join = Rejoindre une Jam…
devices-jam-join-title = Rejoindre une Jam
devices-jam-join-detail = Collez le lien qu'un ami vous a envoyé
devices-jam-link-hint = Lien de la Jam
devices-jam-start = Lancer une Jam
devices-jam-copy = Copier le lien de la Jam
devices-jam-code-menu = Afficher le code QR
devices-jam-code-title = Scannez pour rejoindre la Jam de { $host }
devices-jam-code-title-anonymous = Scannez pour rejoindre la Jam
devices-jam-code-close = Fermer
devices-jam-leave = Quitter la Jam
devices-jam-end = Terminer la Jam
devices-jam-host = Hôte
devices-jam-you = Vous
devices-jam-remove = Retirer
devices-jam-people = { $count ->
    [one] { $count } personne dans cette Jam
   *[other] { $count } personnes dans cette Jam
    }
devices-jam-remove-member = Retirer { $name }
devices-jam-invite-title = Rejoindre la Jam de { $host } ?
devices-jam-invite-title-anonymous = Rejoindre cette Jam ?
devices-jam-invite-detail = { $count ->
    [one] { $count } personne est déjà dans cette Jam.
   *[other] { $count } personnes sont déjà dans cette Jam.
}
devices-jam-invite-join = Rejoindre
player-sessions = Sessions
devices-spotify-jams = Jams Spotify
devices-session-start = Lancer une Session
devices-session-join = Rejoindre une Session…
devices-session-join-title = Rejoindre une Session
devices-session-join-detail = Saisissez le code qu'un ami vous a envoyé
devices-session-join-confirm = Rejoindre
player-session-looking = Recherche de { $name } sur votre service
player-session-held = En attente de la fin de { $name } dans la Session
devices-session-code = Code de la Session
devices-session-code-menu = Afficher le code de la Session
devices-session-code-title = Votre code de Session
devices-session-code-detail = Toute personne connectée à { $provider } peut rejoindre avec ce code
devices-session-code-detail-any = Tout le monde peut rejoindre avec ce code, quel que soit le service d'écoute
devices-session-code-close = OK
devices-session-copy = Copier le code
devices-session-leave = Quitter la Session
devices-session-end = Terminer la Session
devices-session-reconnecting = Reconnexion…
devices-session-people = { $count ->
    [one] { $count } personne dans cette Session
   *[other] { $count } personnes dans cette Session
    }
fullscreen-artwork = Pochette
fullscreen-lyrics-beside = Pochette et paroles
fullscreen-panels = Vues de la lecture en cours

# play button
play-pause = Pause
play-stop = Arrêter
play-resume = Reprendre
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Autre codec

# comments
comments-title = Commentaires
comments-nothing = Lancez un titre pour lire ce qu'on en dit
comments-unsupported = Le service de ce titre ne propose pas de commentaires
comments-failed = Impossible de charger les commentaires
comments-empty = Personne n'a encore commenté ce titre
comments-closed = Les commentaires sont désactivés pour ce titre
comments-loading = Chargement d'autres commentaires…
comments-row = { $name } : { $text }
comments-row-at = { $name } à { $time } : { $text }
comments-play-from = Lire à partir de { $time }
comments-reply = Répondre
comments-delete = Supprimer
comments-artist = Artiste
comments-liked-by = Aimé par { $name }
comments-replies = { $count ->
    [one] { $count } réponse
   *[other] { $count } réponses
}
comments-replies-hide = Masquer les réponses
comments-replies-more = Afficher plus de réponses
comments-read-more = Lire la suite
comments-loading-replies = Chargement des réponses…
comments-like = J'aime
comments-unlike = Je n'aime plus
comments-likes = { $count ->
    [one] { $count } j'aime
   *[other] { $count } j'aime
}
comments-count = { $count ->
    [one] { $count } commentaire
   *[other] { $count } commentaires
}
comments-reposts = { $count ->
    [one] { $count } repost
   *[other] { $count } reposts
}
comments-repost = Reposter
comments-unrepost = Retirer le repost
comments-count-thousands = { $value } k
comments-count-millions = { $value } M
comments-write-hint = Écrire un commentaire
comments-reply-hint = Écrire une réponse
comments-replying = Réponse à { $name }
comments-reply-cancel = Annuler la réponse
comments-send = Envoyer
comments-post-failed = Impossible de publier le commentaire
comments-age-minutes = { $count ->
    [one] Il y a une minute
   *[other] Il y a { $count } minutes
}
comments-age-hours = { $count ->
    [one] Il y a une heure
   *[other] Il y a { $count } heures
}
comments-age-days = { $count ->
    [one] Il y a un jour
   *[other] Il y a { $count } jours
}
comments-age-weeks = { $count ->
    [one] Il y a une semaine
   *[other] Il y a { $count } semaines
}
comments-age-months = { $count ->
    [one] Il y a un mois
   *[other] Il y a { $count } mois
}
comments-age-years = { $count ->
    [one] Il y a un an
   *[other] Il y a { $count } ans
}

# lyrics
lyrics-title = Paroles
lyrics-idle = Lancez une lecture pour voir les paroles
lyrics-loading = Recherche des paroles…
lyrics-missing = Aucune parole trouvée, désolé !
lyrics-instrumental = Ce morceau est instrumental
lyrics-failed = Le service de paroles est injoignable
lyrics-follow = Suivre à nouveau le titre
lyrics-copy = Copier les paroles
lyrics-source = Paroles fournies par { $source }
lyrics-source-local = Paroles du fichier local
lyrics-writers = Écrit par { $writers }
lyrics-submitter = Envoyées par { $name }
lyrics-instrumental-break = Pause instrumentale
lyrics-translate = Traduire les paroles
lyrics-pack-fetching = Téléchargement : { $language }…
lyrics-pack-fetching-size = Téléchargement : { $language }, { $size } Mo…
lyrics-pack-failed = Échec du téléchargement : { $language }
lyrics-pack-no-room = Pas assez d'espace disque pour : { $language }
lyrics-pack-stop = Arrêter le téléchargement
lyrics-translating = Traduction en cours…
lyrics-translating-stop = Arrêter et traduire sur cet ordinateur
lyrics-translate-again = Traduire à nouveau
lyrics-large-wrong-key = OpenRouter refuse la clé, cet ordinateur traduit donc à la place
lyrics-large-no-credits = Le crédit OpenRouter est épuisé, cet ordinateur traduit donc à la place
lyrics-large-limit = La limite d'OpenRouter est atteinte, cet ordinateur traduit donc pour l'instant
lyrics-large-busy = Le modèle est occupé, cet ordinateur traduit donc à la place
lyrics-large-slow = Le modèle a mis trop de temps, cet ordinateur traduit donc à la place
lyrics-large-offline = OpenRouter est injoignable, cet ordinateur traduit donc à la place
lyrics-large-refused = Le modèle a refusé ces paroles, cet ordinateur traduit donc à la place
lyrics-large-privacy = Les réglages de confidentialité d'OpenRouter excluent ce modèle, cet ordinateur traduit donc à la place
lyrics-large-muddled = La réponse du modèle n'avait pas de sens, cet ordinateur traduit donc à la place
lyrics-large-gone = Le modèle choisi n'existe plus, cet ordinateur traduit donc à la place. Choisissez-en un autre dans les réglages.
likers-one = Aimé par { $first }
likers-two = Aimé par { $first } et { $second }
likers-more = Aimé par { $first }, { $second } et { $others ->
    [one] une autre personne que vous suivez
   *[other] { $others } autres personnes que vous suivez
}

mini-player-title = Mini-lecteur Tafla
mini-player-new = Ouvrir le mini-lecteur
mini-player-main = Afficher la fenêtre principale

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Télécommande Apple Music
player-apple-waiting = En attente de la lecture. Lancez-la dans Apple Music.
player-apple-connected = Connecté
player-apple-unavailable = Windows ne répond pas. Nouvel essai…
player-apple-disconnect = Masquer la télécommande Apple Music

phone-connected = Connecté
phone-connecting = Connexion…
phone-lost = Connexion perdue
phone-retry = Réessayer
phone-unpaired = Ce téléphone n'est pas associé
phone-unpaired-detail = Scannez le code dans les paramètres de Tafla sur votre ordinateur.
phone-nothing = Aucune lecture en cours
phone-play = Lire
phone-pause = Pause
phone-next = Suivant
phone-previous = Précédent
phone-volume = Volume
phone-position = Position
phone-queue = File d'attente
phone-queue-empty = La file d'attente est vide
phone-queue-more = et { $count } de plus
phone-busy = Trop de téléphones sont connectés
phone-outdated = Rechargez cette page
phone-live = En direct
phone-now-playing = En cours de lecture
phone-library = Bibliothèque
phone-back = Retour
phone-play-all = Lire
phone-shuffle = Aléatoire
phone-loading = Chargement…
phone-failed = Chargement impossible
phone-library-empty = Aucune playlist pour l'instant
phone-list-empty = Aucun titre ici
phone-remote-title = Contrôler depuis votre téléphone
phone-remote-about = Ouvre une page dans le navigateur de votre téléphone pour voir ce qui passe et choisir des titres, via votre propre réseau. Ne l'activez pas sur un Wi-Fi public, car la connexion n'est pas chiffrée.
phone-remote-turn-on = Activer
phone-remote-settings = Paramètres de la télécommande
