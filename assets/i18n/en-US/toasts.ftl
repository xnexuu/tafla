toast-playlist-created = Playlist created
toast-playlist-renamed = Playlist renamed
toast-playlist-updated = Playlist updated
toast-playlist-cover-changed = Playlist cover changed
toast-playlist-cover-removed = Playlist cover removed
toast-playlist-reorder-unsupported = This service doesn't let Tafla change a playlist's order
toast-playlist-reorder-ruled = This playlist is sorted by its rules. Change the sort in Smart rules
toast-playlist-ruled = This playlist picks its own songs from its rules
toast-playlist-deleted = Playlist deleted
toast-local-delete-failed = Some track files could not be deleted
toast-playlist-added = Playlist added to your library
toast-playlist-removed = Playlist removed from your library
toast-playlist-left = You left { $name }
toast-playlist-invite-copied = Copied. For 7 days, anyone with this link can add songs
toast-playlist-invite-failed = Could not make an invite. Nothing changed
toast-playlist-leave-unconfirmed = Could not confirm whether you left { $name }. Check it before trying again
toast-playlist-leave-refused = The service does not let you leave { $name }
toast-playlist-leave-failed = Could not leave { $name }. Nothing changed
toast-playlist-visibility = Playlist visibility changed
toast-folder-created = Folder created
toast-folder-renamed = Folder renamed
toast-folder-deleted = Folder deleted
toast-folder-left = Moved out of the folder
toast-track-added = Added to { $name }
toast-track-removed = Removed from { $name }
toast-track-moved = Moved to { $name }
toast-track-removed-unnamed = Removed from the playlist
toast-playlist-failed = That change could not be saved
toast-playlist-created-partly = Created { $name }, but not every song could be added
toast-playlist-add-again = Some of the songs may be in it already. Add them again and only the missing ones go in.
toast-playlist-busy = Another change is still running
toast-playlist-load-before-removing = Load the full playlist before removing tracks
toast-playlist-signed-out = Sign in to change playlists
toast-guest-refused = Sign in to your { $name } account to do that
toast-playlist-imported = Imported { $name }
toast-playlist-imported-partly = Imported { $name }, leaving out { $count ->
        [one] one song
       *[other] { $count } songs
    } not in your library
toast-playlist-import-empty = None of the songs in { $name } are in your library
toast-playlist-folder-unscanned = { $name } is not one of your music folders
toast-playlist-exported = Playlist exported
toast-file-dialog-failed = Could not open the file dialog
toast-background-image-failed = Could not show that image as the background
toast-queued-track = { $name } added to the queue
toast-next-track = { $name } plays next
toast-last-track = { $name } plays last
toast-queued-album = Album added to the queue
toast-next-album = Album plays next
toast-last-album = Album plays last
toast-queued-playlist = Playlist added to the queue
toast-next-playlist = Playlist plays next
toast-last-playlist = Playlist plays last
toast-queued-artist = Artist added to the queue
toast-next-artist = Artist plays next
toast-last-artist = Artist plays last
toast-queue-failed = That could not be added to the queue
toast-transfer-failed = Could not play on that device
toast-queue-local-elsewhere = Local files cannot be queued on another device
side-waking = Signing in to { $name }…
side-signing-in = Still signing in to { $name }. Try again in a moment
side-signed-in = Signed in to { $name }. The main service and the queue stay as they were
side-signed-in-note = To make it the main service, switch to it. That empties the queue
side-lapsed = { $name } no longer takes the saved sign-in. Sign in to it again in Settings
side-unreachable = { $name } cannot be reached right now
side-unplayable = { $name } has nothing here that can be played
side-checked = { $name } wants to make sure you are human
side-resting = { $name } asked for a break. Try again in a few minutes
side-page-signed-out = This page is from { $name }. Sign in to it to see the page
side-page-switched-off = This page is from { $name }. To see it, turn on All services in one in Settings
side-page-leads = { $name } is your main service now
side-page-leads-open = Open this page there
side-page-changed = The { $name } account changed while this page was open
side-page-lost = { $name } could not open this page
side-page-empty = There is nothing to play here yet
side-page-more = Show more songs
side-refused-steered = Songs from another service play only on this computer, so they cannot be added while another device is playing
side-refused-jam = Songs from another service cannot be added during a Jam
side-refused-session = Songs from another service cannot be added during a Session
side-refused-closed = To play this song, sign in to its service and turn on All services in one in Settings
side-stays-here = Songs from another service play only on this computer, and the queue has nothing else to move to another device
side-not-pinned = Songs from another service cannot be pinned. Drop them on a Tafla playlist to keep them
side-left-out = { $count ->
    [one] { $count } song from another service was left out
   *[other] { $count } songs from another service were left out
}
kept-refused-switch-off = { $count ->
    [one] The song was left out. Turn on All services in one to add songs from a service to a Tafla playlist
   *[other] { $count } songs were left out. Turn on All services in one to add songs from a service to a Tafla playlist
}
kept-refused-signed-out = { $count ->
    [one] The song was left out. Sign in to { $name } to add it
   *[other] { $count } songs were left out. Sign in to { $name } to add them
}
kept-refused-main-only = { $count ->
    [one] The song was left out. { $name } can only be read here as your main service
   *[other] { $count } songs were left out. { $name } can only be read here as your main service
}
kept-refused-offline = { $count ->
    [one] The song was left out. Adding it needs a connection
   *[other] { $count } songs were left out. Adding them needs a connection
}
kept-refused-other-server = { $count ->
    [one] The song was left out. It is on a server you no longer use
   *[other] { $count } songs were left out. They are on a server you no longer use
}
kept-refused-gone = { $count ->
    [one] The song was left out. Its service no longer has it
   *[other] { $count } songs were left out. Their service no longer has them
}
kept-refused-unknown = { $count ->
    [one] The song was left out. This Tafla does not know its service
   *[other] { $count } songs were left out. This Tafla does not know their service
}
kept-refused-not-a-song = { $count ->
    [one] It was left out. A playlist takes only songs
   *[other] { $count } items were left out. A playlist takes only songs
}
kept-refused-unread = { $count ->
    [one] The song was left out. Its service did not answer
   *[other] { $count } songs were left out. Their service did not answer
}
kept-refused-other-service = { $count ->
    [one] The song was left out. This playlist takes only songs from { $name }
   *[other] { $count } songs were left out. This playlist takes only songs from { $name }
}
side-waits-session = { $count ->
    [one] { $count } song from another service waits until the Session ends
   *[other] { $count } songs from another service wait until the Session ends
}
side-waits-jam = { $count ->
    [one] { $count } song from another service waits until the Jam ends
   *[other] { $count } songs from another service wait until the Jam ends
}
side-back-session = { $count ->
    [one] The Session is over. { $count } song from another service is back in the queue
   *[other] The Session is over. { $count } songs from another service are back in the queue
}
side-back-jam = { $count ->
    [one] The Jam is over. { $count } song from another service is back in the queue
   *[other] The Jam is over. { $count } songs from another service are back in the queue
}
side-back = { $count ->
    [one] { $count } song from another service is back in the queue
   *[other] { $count } songs from another service are back in the queue
}
side-queue-replaced = Playback from another app or device replaced your queue
side-link-beside = This link switches Tafla to { $name } and empties the queue. To play it in this queue, paste it into search instead
side-link-switches = This link switches Tafla to { $name } and empties the queue
side-link-switch = Switch
side-from = From { $name }
side-likes-reading = Reading the songs you liked on { $name }…
side-lists-reading = Reading your playlists on { $name }…
side-likes-queued = The songs you liked on { $name } are already in the queue
side-liked = Liked on { $name }
side-liked-note = The song is in Favorites too
side-liked-open = Open Favorites
side-liked-note-there = Look for the song in your likes on that service. It does not join Favorites in Tafla
side-unliked = Removed { $name } from your likes
side-unliked-songs = Removed { $count ->
    [one] { $count } song
   *[other] { $count } songs
} from your likes
side-like-failed = { $name } did not take the like
side-unlike-failed = { $name } did not remove the song from your likes
side-like-check = Do the check
side-cut = This { $name } list has more than { $count } songs, so only the first { $count } were taken
side-set-cut = { $name } · only the first { $count } songs
side-set = { $name } · { $count ->
    [one] { $count } song
   *[other] { $count } songs
}
toast-queued-tracks = { $count ->
    [one] { $count } track added to the queue
   *[other] { $count } tracks added to the queue
}
toast-next-tracks = { $count ->
    [one] { $count } track plays next
   *[other] { $count } tracks play next
}
toast-last-tracks = { $count ->
    [one] { $count } track plays last
   *[other] { $count } tracks play last
}
toast-queue-cleared = Queue cleared
toast-queue-removed-track = Removed { $name } from the queue
toast-queue-removed-tracks = { $count ->
    [one] Removed { $count } track from the queue
   *[other] Removed { $count } tracks from the queue
}
toast-sleep-ended = Sleep timer ended
toast-radio-failed = Could not start radio for { $name }
toast-reposted = Reposted to your followers
toast-repost-removed = Repost removed
toast-repost-failed = Could not change the repost
toast-follow-failed = Could not follow { $name }
toast-unfollow-failed = Could not unfollow { $name }
toast-follow-unsure = Could not confirm whether you follow { $name }
toast-follow-elsewhere = Open in Spotify
toast-comment-delete-failed = Could not delete the comment
toast-comment-kept = Your unsent comment waits at the song you wrote it for
toast-similar-failed = Could not find tracks similar to { $name }
toast-open-failed = Could not open { $name }
toast-open-unsupported = { $name } is not an audio file Tafla can play
toast-open-all-failed = { $count ->
    [one] { $count } file could not be opened
   *[other] { $count } files could not be opened
}
toast-open-some-failed = Some files could not be opened
toast-keys-error = Playback key error
toast-keys-refused = Spotify may not work here
toast-keys-soloist = Spotify gives the built-in player no keys to whole songs. Soloist can play them
toast-why = Why?
toast-soloist-refused = Soloist can no longer sign in
toast-soloist-remove-failed = Soloist could not be removed
toast-soloist-unstartable = Spotify's player won't start, so Tafla paused. Press play to try again
toast-sign-in-to-play = { $name } only streams to a signed-in listener
toast-plan-refused = { $name } only plays music on a paid plan
toast-plan-upgrade = See plans
toast-restore-failed = { $name } could not sign back in, so Tafla carried on without it
toast-session-invalidated = Your { $name } session was invalidated
toast-sign-in = Sign in
toast-track-unplayable = { $name } could not be played
toast-track-unavailable = { $name } is not available to stream
copy-look = Find it elsewhere
copy-looking = Looking for { $name } on other services…
copy-found = { $name } has the same song
copy-queue = Add to queue
copy-none = Could not find the same recording of { $name } elsewhere
copy-none-note = Covers, live versions and remixes do not count
copy-unanswered = Could not look for { $name } elsewhere
toast-nothing-available = None of these songs are available to stream
toast-playback-stopped = Playback stopped after several tracks in a row could not be played
toast-track-timed-out = { $name } timed out. Check your connection
toast-playback-timed-out = Playback stopped after several tracks in a row could not be played. The last one timed out, so check your connection
toast-track-unverified = SoundCloud doesn't let Tafla play { $name } on Windows or macOS
toast-playback-unverified = Playback stopped. SoundCloud doesn't let Tafla play these songs on Windows or macOS
toast-widevine-failed = Playback failed
toast-widevine-borrowed = Try updating Widevine
toast-throttled = { $name } is limiting playback for now. Trying again in a moment
toast-still-throttled = { $name } is still limiting playback. Press play to try again
toast-song-stuck = Spotify isn't sending the rest of this song. Tafla keeps trying
toast-songs-stuck = Spotify isn't sending the rest of the songs right now. It may be an outage on their side. Tafla keeps trying
toast-songs-still-stuck = Spotify still isn't sending whole songs, so Tafla paused. Press play to try again
toast-network-blocked = { $name } is refusing connections from your network. If you use a VPN, try another server or turn it off
toast-subsonic-library-failed = The library choice could not be saved
toast-library-add-failed = { $name } could not be added to your library
toast-library-remove-failed = { $name } could not be removed from your library
toast-library-adds-failed = { $count ->
        [one] One item
       *[other] { $count } items
    } could not be added to your library
toast-library-removes-failed = { $count ->
        [one] One item
       *[other] { $count } items
    } could not be removed from your library
toast-library-offline = No connection. You can change your library once you are back online.
toast-library-not-ready = Your library is still getting ready. Try again in a moment.
toast-library-signed-out = Sign in to change your library
toast-library-added = Added to your library
toast-library-removed-one = Removed { $name } from your library
toast-library-songs-removed = Removed { $count ->
        [one] one song
       *[other] { $count } songs
    } from your library
toast-library-albums-removed = Removed { $count ->
        [one] one album
       *[other] { $count } albums
    } from your library
toast-playlists-removed = Removed { $count ->
        [one] one playlist
       *[other] { $count } playlists
    } from your library
toast-favorite-removed = Removed { $name } from your favorites
toast-favorite-songs-removed = Removed { $count ->
        [one] one song
       *[other] { $count } songs
    } from your favorites
toast-favorite-albums-removed = Removed { $count ->
        [one] one album
       *[other] { $count } albums
    } from your favorites
toast-favorite-artists-removed = Removed { $count ->
        [one] one artist
       *[other] { $count } artists
    } from your favorites
toast-tracks-removed = Removed { $count ->
        [one] one song
       *[other] { $count } songs
    } from { $name }
toast-tracks-removed-unnamed = Removed { $count ->
        [one] one song
       *[other] { $count } songs
    } from the playlist
toast-unpinned = Unpinned { $name }
toast-tags-saved = Saved the tags for { $name }
toast-tags-failed = The tags could not be saved
toast-output-select-failed = Unable to select { $name }
toast-output-default-failed = Unable to select the system default device
toast-output-direct-failed = Unable to play directly on the device
toast-output-rate-failed = Unable to switch the device's sample rate
toast-library-pin-failed = Could not update the pin.
toast-jam-unreadable = That link does not lead to a Jam you can join.
toast-jam-needs-connect = Turn on “Show as a Spotify device” in settings to join a Jam
toast-jam-failed = The Jam could not be started or joined.
toast-jam-ended = Jam ended
toast-jam-left = You left the Jam
toast-jam-leave-failed = The Jam could not be ended or left.
toast-session-needs-provider = Sign in to a streaming service to start a Session.
toast-session-join-needs-provider = Sign in to a streaming service to join a Session.
toast-session-needs-server = The official Sessions server is off. Turn it on or save your own server's address in the settings.
toast-session-not-found = No Session goes by that code.
toast-session-provider = This Session plays from { $name }. Sign in to { $name } to join it.
toast-session-not-here = { $name } is not on this service. Playback pauses here until the Session moves on.
toast-session-lookup-failed = { $name } could not be looked for on this service. Playback pauses here until the Session moves on.
toast-session-clean-only = Only a clean copy of { $name } is on this service, so that is the one playing here.
toast-session-track-failed = { $name } will not play here. The Session stays on it, and playback picks up with the next song.
toast-session-unsupported = This Session's members listen on different services. Update Tafla to join it.
toast-session-full = That Session is full.
toast-session-rate-limited = Too many wrong codes. Try again in a few minutes.
toast-session-too-many = Your network already hosts as many Sessions as it may. End one to start another.
toast-session-unreachable = Could not reach Tafla Session. Try again later.
toast-session-failed = The Session could not be started or joined.
toast-session-lost = Lost the connection to the Session
toast-session-ended = Session ended
toast-session-left = You left the Session
toast-session-kicked = The host removed you from the Session
toast-sessions-server-saved = Sessions server saved
toast-sessions-server-empty = Type the address of your server first
toast-sessions-server-malformed = That does not read as a server address
toast-sessions-server-silent = No Tafla Sessions server answers at this address, so it was not saved
toast-cover-server-saved = Cover server saved
toast-cover-server-empty = Type the address of your cover server first

# trouble
trouble-offline = No connection
trouble-offline-detail = Check your internet connection and try again.
trouble-not-loaded = Could not load
trouble-retry = Try again
trouble-busy = Service is busy
trouble-busy-detail = Too many requests went out at once. Wait a minute and try again.
trouble-blocked = This network is blocked
trouble-blocked-detail = The service is refusing connections from your network. If you use a VPN, try another server or turn it off.
trouble-failed-detail = Something went wrong on the service's side. Try again in a moment.
toast-offline = No connection. Nothing will stream until it is back.
toast-offline-unsupported = { $name } plays downloads only when online.
toast-offline-missing = The downloaded file is missing. Remove the download and get the song again once you are online.
toast-offline-mode = You are offline. Go online to stream this song.
offline-title = You are offline.
offline-go-online = Go online
toast-download-failed = Could not list the tracks to download.
toast-download-started = Started downloading { $name }
toast-downloads-started = { $count ->
    [one] Started downloading { $count } song
   *[other] Started downloading { $count } songs
}
toast-download-cancelled = Cancelled downloading { $name }
toast-downloads-cancelled = { $count ->
    [one] Cancelled downloading { $count } track
   *[other] Cancelled downloading { $count } tracks
}
toast-settings-broken = Fix line { $name } of settings.toml to save changes
toast-settings-unmoved = Fix { $name } and restart Tafla to keep your settings
toast-state-unread = Tafla could not read everything it had saved, such as pins or the queue
toast-tray-unavailable = There is no system tray to put the icon in
toast-autostart-failed = Could not change whether Tafla opens at login
toast-link-copied = Link copied
toast-path-copied = Path copied
toast-share-failed = The server could not make a share link
toast-universal-link-failed = sono.rs could not find it
toast-lyrics-copied = Lyrics copied
toast-link-sign-in = Sign in to { $name } to open this link
toast-downloads-locked = Your downloads are locked. Restart Tafla and let it use the system keychain.
toast-keybind-taken = { $name } no longer has that shortcut
toast-keybind-needs-modifier = Hold Ctrl, Alt or the Windows key as well
toast-keybind-types = Ctrl+Alt with a letter types special characters on some keyboards. Choose a different shortcut.
toast-system-key-taken = Another app already uses the shortcut for quick search. Choose a different one in Settings.
toast-system-key-refused = Windows cannot use the shortcut chosen for quick search. Choose a different one in Settings.
toast-link-unreadable = That link does not lead anywhere Tafla can open
toast-theme-link-unreadable = That theme link is damaged or holds something other than a theme
toast-theme-install-failed = Cannot install { $name }
toast-theme-delete-failed = Cannot delete { $name }
toast-theme-save-failed = Cannot save { $name }
toast-code-copied = Code copied
toast-settings-save-failed = Settings could not be saved
toast-settings-overwritten = settings.toml changed on disk, so your last change was not saved
toast-widevine-download-failed = Widevine could not be downloaded
toast-widevine-install-failed = Widevine could not be installed
toast-widevine-remove-failed = Widevine could not be removed
toast-library-scanned = { $count ->
    [one] Library scanned, one song found
   *[other] Library scanned, { $count } songs found
}
toast-scan-failed = Your music folders could not be scanned
toast-scan-issues = { $count ->
    [one] One music file or folder could not be read
   *[other] { $count } music files or folders could not be read
}
toast-folder-removed = Removed { $name }
toast-folder-missing = { $name } is no longer on disk
toast-folder-covered = This folder overlaps { $name }, which is already added
toast-station-not-saved = The radio station could not be saved
toast-station-not-removed = The radio station could not be removed
toast-stations-imported = { $count ->
    [one] Imported one radio station
   *[other] Imported { $count } radio stations
}
toast-stations-none-found = No radio stations found in this file
toast-stations-not-imported = The radio stations could not be imported
toast-stations-exported = Radio stations exported
toast-stations-not-exported = The radio stations could not be exported
toast-history-removed = { $count ->
    [one] Removed from history
   *[other] Removed { $count } songs from history
}
toast-history-remove-failed = A song could not be removed from history
toast-history-restore-failed = History could not be restored
toast-history-clear-failed = History could not be cleared

toast-sample-plain = Event has been created
toast-sample-done = Saved to your library
toast-sample-info = Arrive 10 minutes before the event.
toast-sample-warning = Your session ends in five minutes
toast-sample-failed = The server could not be reached
toast-sample-loading = Uploading your tracks
toast-sample-event = Event created
toast-sample-event-detail = Sunday, December 3 at 9:00 AM
toast-sample-delete = Deleted { $name }
toast-sample-undo = Undo
toast-sample-cancel = Cancel
toast-sample-undone = Undone
toast-sample-queued = { $name } added to the queue
toast-sample-long = This toast says a good deal more than the others, so the text has to wrap onto a second and maybe a third line without pushing the close button out of the card
toast-sample-saving = Saving { $name }
toast-sample-saved = Saved { $name }
toast-sample-save-failed = { $name } could not be saved
toast-sample-save-failed-detail = The server answered 503 Service Unavailable
toast-sample-lasting = This one stays until you close it
toast-sample-burst = Toast number { $name }
toast-scrobble-key-refused = { $name } refused the API key
toast-scrobble-key-refused-note = Reconnect in Settings, or use an API key of your own.
toast-apple-open-failed = Could not open Apple Music. Check that the app is installed.
toast-apple-command-failed = Apple Music did not accept the command

# copying a playlist to another service
toast-playlist-copy-looking = Looking for the songs of { $name }
toast-playlist-copy-copying = Copying { $name }
toast-playlist-copy-review = { $name } is ready to check
toast-playlist-copy-paused = Copying { $name } stopped
toast-playlist-copy-done = Copied { $name }
toast-playlist-copy-partly = { $count ->
    [0] Copied { $name }, but it may not be private
    [one] Copied { $name } without one song
   *[other] Copied { $name } without { $count } songs
}
toast-playlist-copy-show = Show
toast-playlist-copy-search-failed = Couldn't search for another match
toast-phone-remote-unsaved = Could not save the new code. After Tafla restarts, disconnect all phones once more and scan again.
