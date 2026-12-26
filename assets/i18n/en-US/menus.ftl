# track menu
menu-new-playlist = New playlist
menu-remove-copies-from-playlist = { $count ->
    [one] Remove { $count } copy from playlist
   *[other] Remove all { $count } copies from playlist
}
menu-new-folder = New folder
menu-import-playlist = Import playlist…
menu-playlist-from-folder = Playlist from folder…
menu-no-playlists = No playlists
menu-search-playlists = Search a playlist
menu-search-folders = Search a folder
menu-save-library = Library
menu-add-to-library = Add to Favorites
menu-remove-from-library = Remove from Favorites
menu-side-like = Like on { $name }
menu-side-unlike = Remove from your likes on { $name }
menu-remove-tracks-from-playlist = { $count ->
    [one] Remove { $count } track from playlist
   *[other] Remove { $count } tracks from playlist
}
menu-remove-tracks-from-history = { $count ->
    [one] Remove { $count } track from history
   *[other] Remove { $count } tracks from history
}
menu-download = Download
menu-remove-download = Remove download
menu-downloading = Downloading. Click to stop
menu-start-radio = Start radio
menu-repost = Repost
menu-unrepost = Remove repost
menu-follow-person = Follow this person
menu-unfollow-person = Unfollow this person
menu-follow-checking = Checking if you follow them…
menu-go-to-album = Go to album
menu-go-to-artist = Go to artist
menu-go-to-playlist = Go to playlist
menu-go-to-folder = Go to folder
menu-move-to-folder = Move to folder
menu-folder-top = No folder
menu-view-details = View details
menu-open-in-apple-music = Open in Apple Music
menu-copy-link = Copy link
menu-copy-link-universal = Tafla
menu-copy-link-universal-hint = Opens on any service through sono.rs
menu-copy-local-path = Local path
menu-select-all = Select all
menu-remove-from-queue = Remove from queue
menu-export-playlist = Export playlist…
menu-add-playlist-to-library = Add to Library
menu-remove-playlist-from-library = Remove from Library
menu-make-playlist-public = Make public
menu-make-playlist-private = Make private
menu-play-artist = Play artist
menu-play-album = Play album
menu-play-playlist = Play playlist
menu-play-from = Play from
menu-find-copy = Find on another service
menu-play-station = Play station

# playlist editor
menu-copy-link-none = This has no link to share
menu-copy-link-local = Local artists and playlists have no link
menu-play-next = { $count ->
    [1] Play next
    [one] Play { $count } track next
   *[other] Play { $count } tracks next
}
menu-add-to-queue = { $count ->
    [1] Add to queue
    [one] Add { $count } track to queue
   *[other] Add { $count } tracks to queue
}
menu-play-last = { $count ->
    [1] Play last
    [one] Play { $count } track last
   *[other] Play { $count } tracks last
}
menu-delete-track-files = { $count ->
    [1] Delete track file
    [one] Delete { $count } track file
   *[other] Delete { $count } track files
}
menu-add-to-playlist = { $count ->
    [1] Add to playlist
    [one] Add { $count } track to playlist
   *[other] Add { $count } tracks to playlist
}

# smart rules
smart-rules-create-title = New smart playlist
smart-rules-edit-title = Smart rules
smart-rules-loading = Reading the rules from the server…
smart-rules-saving = Saving…
smart-rules-failed-title = The rules could not be read
smart-rules-match-all = Match all
smart-rules-match-any = Match any
smart-rules-match-toggle = Match all of these rules, or any of them
smart-rules-of-following = of the following
smart-rules-add-condition = Add condition
smart-rules-add-group = Add group
smart-rules-remove-group = Remove this group
smart-rules-remove-condition = Remove this rule
smart-rules-empty-group = No rules here yet
smart-rules-field = Field
smart-rules-custom-field = Custom field
smart-rules-custom-field-pick = Custom field…
smart-rules-custom-field-placeholder = Tag name
smart-rules-operator = Operator
smart-rules-value-placeholder = Value
smart-rules-range-and = and
smart-rules-true = Yes
smart-rules-false = No
smart-rules-unknown-note = Kept as the server sent it
smart-rules-synced-title = This playlist syncs from a file
smart-rules-synced-message = The next scan can overwrite an edit made here.
smart-rules-sort-label = Sort by
smart-rules-sort-placeholder = title, dateloved, random…
smart-rules-order-none = No direction
smart-rules-order-asc = Ascending
smart-rules-order-desc = Descending
smart-rules-order-toggle = Sort direction
smart-rules-limit-label = Limit
smart-rules-limit-placeholder = All matches
smart-rules-problem-empty-group = The group holds no rules
smart-rules-problem-missing-field = The condition names no field
smart-rules-problem-range = A range takes a lower and an upper bound
smart-rules-problem-days = A day count takes a number
smart-rules-problem-playlist = A playlist rule takes a playlist
smart-rules-problem-truth = The rule takes a truth value
smart-rules-problem-compared = The value does not fit the rule
smart-rules-problem-boolean = A boolean field takes a truth value
smart-rules-problem-bad-order = The order is asc or desc

# playlist editor
playlist-name-placeholder = Playlist name
playlist-create-title = Create playlist
playlist-create-shelf = Save to
playlist-edit-title = Edit playlist
playlist-cover-choose = Choose picture
playlist-cover-remove = Remove cover
playlist-cover-unopenable = Tafla can't open this file
playlist-cover-too-large = This picture is larger than 40 MB
playlist-cover-not-a-picture = This file is not a JPEG, PNG or WebP picture

# cover viewer
playlist-delete-title = Delete playlist
folder-name-placeholder = Folder name
folder-create-title = Create folder
folder-rename-title = Rename folder
folder-delete-title = Delete folder
folder-delete-confirm = Delete “{ $name }”? The playlists in it stay in your library.
playlist-again-title = Add it again?
playlist-again-confirm = This track is already in “{ $name }”. Add another copy?
playlist-again-add = Add again

# station editor
station-create = New station
station-create-title = New radio station
station-edit-title = Edit radio station
station-delete-title = Remove radio station
station-name = Name
station-name-placeholder = Station name
station-name-missing = Give the station a name
station-address = Stream address
station-address-placeholder = https://example.com/stream.mp3
station-address-wrong = Enter an address starting with http:// or https://
station-homepage = Website
station-homepage-placeholder = Optional
station-cover = Logo
station-cover-placeholder = Picture address, optional
station-cover-choose = Choose picture
station-play = Play
station-website = Open website
station-copy-address = Copy stream address
station-edit = Edit
station-remove = Remove
stations-import = Import stations
stations-export = Export stations
menu-import-stations = Import stations…
menu-export-stations = Export stations…

# confirm

# cover viewer
cover-view = View cover
cover-zoom-in = Zoom in
cover-zoom-out = Zoom out
cover-zoom-fit = Fit to window
cover-copy-address = Copy image address

# confirm
confirm-delete-track-files-title = Delete track files?
confirm-delete-track-files = { $count ->
    [one] The file will be permanently deleted from disk. This cannot be undone.
   *[other] The { $count } files will be permanently deleted from disk. This cannot be undone.
    }
confirm-uninstall-widevine-title = Uninstall the Widevine module?
confirm-uninstall-widevine = Tafla deletes the copy it downloaded from Google. { -protected-tracks } stop playing until it is downloaded again.
confirm-remove-soloist-title = Remove Soloist?
confirm-remove-soloist = Tafla deletes the Soloist program, your API key and its sign-in. Spotify goes back to the built-in player.
confirm-remove-downloads-title = Remove all downloads?
confirm-remove-downloads = Every song you downloaded is deleted from this computer, from every service. They stream again until you download them once more.
confirm-delete-named = Delete “{ $name }”? This cannot be undone.
confirm-delete-comment-title = Delete this comment?
confirm-delete-comment = It goes from the song for everyone, and this cannot be undone.
confirm-open-website-title = Open a website?
confirm-open-website = This opens { $url } in your browser.
confirm-continue = Continue
confirm-leave-playlist-title = Leave this playlist?
confirm-leave-playlist = You stop taking part in “{ $name }”. You can only come back if someone invites you again.
confirm-remove-copies-title = Remove every copy?
confirm-remove-copies = { $count ->
    [one] { $count } copy leaves the playlist, not only the ones you picked.
   *[other] All { $count } copies of the songs you picked leave the playlist, not only the picked ones.
}
confirm-remove-copies-all = Remove all
confirm-discard-theme-title = Discard the unsaved theme?
confirm-discard-theme = Your changes to “{ $name }” will be lost.

# copying a playlist to another service
menu-copy-to-service = Copy to another service
transfer-title = Copy to another service
transfer-choose = Where should “{ $name }” go? Tafla looks for every song there and shows you the result before it creates anything.
transfer-no-targets = Sign in to another service first, or add a music folder. Copying to Deezer is not possible yet.
transfer-accounts = Open accounts
transfer-opening = Getting ready…
transfer-looking = Looking for the songs of “{ $name }” ({ $service })
transfer-copying = Adding songs to “{ $name }” ({ $service })
transfer-progress = { $done } of { $all }
transfer-slowed = { $service } asked for a break, so Tafla waits a moment.
transfer-all = All { $count }
transfer-found = Found { $count }
transfer-unsure = Unsure { $count }
transfer-missing = Not found { $count }
transfer-left-out = Left out { $count }
transfer-filter = Songs to show
transfer-name = Name of the new playlist
transfer-review = Check the songs before “{ $name }” is copied ({ $service }). Your playlist stays as it is.
transfer-private = The new playlist will be private.
transfer-visibility = Tafla can't set who sees playlists on { $service }, so check that there afterwards.
transfer-single = A song that repeats goes in only once there.
transfer-limit = A playlist on { $service } holds { $count } songs at most, so only the first { $count } go in.
transfer-unsure-note = { $count ->
    [one] One song Tafla isn't sure about stays out unless you accept it.
   *[other] { $count } songs Tafla isn't sure about stay out unless you accept them.
}
transfer-accept-unsure = Accept all unsure
transfer-create = { $count ->
    [one] Create a playlist with { $count } song
   *[other] Create a playlist with { $count } songs
}
transfer-accept = Use this song
transfer-other = Pick another match
transfer-leave-out = Leave out
transfer-bring-back = Bring back
transfer-nothing = Not found
transfer-unchecked = Couldn't be checked
transfer-skipped = Left out
transfer-doubt-title = different title?
transfer-doubt-artist = different artist?
transfer-doubt-guest = different guests?
transfer-doubt-version = different version?
transfer-doubt-length = different length
transfer-doubt-explicit = clean or explicit?
transfer-picker = Pick a match for “{ $name }”
transfer-search-placeholder = Search by artist and title
transfer-search = Search
transfer-search-empty = Nothing found. Try other words.
transfer-choices = Songs found
transfer-choose-this = Choose
transfer-chosen = Chosen
transfer-back = Back to the list
transfer-hide = Continue in the background
transfer-stop = Stop
transfer-continue = Continue
transfer-end = End here
transfer-paused-busy = { $service } doesn't take more requests for now. Wait a few minutes and continue.
transfer-paused-offline = { $service } can't be reached. Check your connection and continue.
transfer-paused-signed-out = { $service } needs you to sign in again. Do that in settings and continue.
transfer-paused-refused = { $service } refused the last request, so Tafla stopped.
transfer-paused-empty = There are no songs to copy here.
transfer-paused-stopped = You stopped the copy.
transfer-paused-interrupted = Tafla closed before the copy was done.
transfer-kept = { $done } of { $all } songs are in “{ $name }”. Continuing adds only the rest, none of them twice.
transfer-done = { $count ->
    [one] Copied { $count } song to “{ $name }” ({ $service }).
   *[other] Copied { $count } songs to “{ $name }” ({ $service }).
}
transfer-refused = { $service } didn't take: { $songs }
transfer-refused-more = { $service } didn't take { $songs } and { $count } more
transfer-short = { $count ->
    [one] { $service } shows one song fewer than Tafla added. Check the playlist there.
   *[other] { $service } shows { $count } songs fewer than Tafla added. Check the playlist there.
}
transfer-exposed = Tafla couldn't make the playlist private. Check who sees it on { $service }.
transfer-open = Open playlist
