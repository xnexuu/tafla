# queue panel
queue-title = Queue
queue-history = History
queue-now-playing = Now playing
playing-open-lyrics = Open lyrics
lyrics-centre = Lyrics in the centre
lyrics-centre-leave = Back to the cover
friends-title = Friend activity
friends-now = Now
friends-row = { $name }: { $title }, { $artists }
friends-own-row = You, { $name }: { $title }, { $artists }
friends-you = You
friends-loading = Looking up what your friends play…
friends-empty = None of your friends are active
friends-empty-detail = The people you follow show up here once they share what they play.
friends-failed = Could not load friend activity
friends-failed-detail = Your music service offers it unofficially, so it may not work every time.
queue-from = From
queue-from-radio = { $name } radio
queue-next-in-queue = Next in queue
queue-up-next = Up next
queue-reset = Reset
queue-clear = Clear
queue-save = Save as playlist
player-add-to-playlist = Add to playlist
queue-added-by = Added by { $name }
queue-empty = Your queue is empty
queue-similar = Similar tracks
queue-radio = Autoplay similar tracks
queue-recommended = Recommended by smart shuffle
queue-return-playing = Back to now playing
queue-peek-next = Next
queue-peek-open = Open queue

# player bar
player-nothing-playing = Nothing playing
player-shuffle = Shuffle
player-shuffle-on = Shuffle on
player-shuffle-smart = Smart shuffle
player-repeat = Repeat
player-repeat-all = Repeat all
player-repeat-one = Repeat one
player-mute = Mute
player-unmute = Unmute
player-previous = Previous track
player-next = Next track
player-previous-station = Previous station
player-next-station = Next station
player-fullscreen = Now playing
player-fullscreen-leave = Leave Now playing
player-time-left = -{ $time }
player-time-left-spoken = { $time } left
devices-this-computer = This computer
devices-connecting = Connecting…
player-away = Playing on { $device }
player-away-connecting = Connecting to { $device }
player-away-here = Play here
devices-jam-join = Join a Jam…
devices-jam-join-title = Join a Jam
devices-jam-join-detail = Paste the link a friend shared with you
devices-jam-link-hint = Jam link
devices-jam-start = Start a Jam
devices-jam-copy = Copy Jam link
devices-jam-code-menu = Show QR code
devices-jam-code-title = Scan to join { $host }'s Jam
devices-jam-code-title-anonymous = Scan to join the Jam
devices-jam-code-close = Close
devices-jam-leave = Leave Jam
devices-jam-end = End Jam
devices-jam-host = Host
devices-jam-you = You
devices-jam-remove = Remove
devices-jam-people = { $count ->
    [one] { $count } person in this Jam
   *[other] { $count } people in this Jam
    }
devices-jam-remove-member = Remove { $name }
devices-jam-invite-title = Join { $host }'s Jam?
devices-jam-invite-title-anonymous = Join this Jam?
devices-jam-invite-detail = { $count ->
    [one] { $count } person is already in this Jam.
   *[other] { $count } people are already in this Jam.
}
devices-jam-invite-join = Join
player-sessions = Sessions
devices-spotify-jams = Spotify Jams
devices-session-start = Start a Session
devices-session-join = Join a Session…
devices-session-join-title = Join a Session
devices-session-join-detail = Enter the code a friend shared with you
devices-session-join-confirm = Join
player-session-looking = Looking for { $name } on your service
player-session-held = Waiting until the Session moves on from { $name }
devices-session-code = Session code
devices-session-code-menu = Show Session code
devices-session-code-title = Your Session code
devices-session-code-detail = Anyone signed in to { $provider } can join with this code
devices-session-code-detail-any = Anyone can join with this code, whichever service they listen on
devices-session-code-close = Done
devices-session-copy = Copy code
devices-session-leave = Leave Session
devices-session-end = End Session
devices-session-reconnecting = Reconnecting…
devices-session-people = { $count ->
    [one] { $count } person in this Session
   *[other] { $count } people in this Session
    }
fullscreen-artwork = Artwork
fullscreen-lyrics-beside = Cover and lyrics
fullscreen-panels = Now playing views

# play button
play-pause = Pause
play-stop = Stop
play-resume = Resume
signal-path-codec-alac = ALAC
signal-path-codec-pcm = PCM
signal-path-codec-other = Other codec

# comments
comments-title = Comments
comments-nothing = Play something to read what listeners say about it
comments-unsupported = This song's service keeps no comments
comments-failed = Could not load the comments
comments-empty = Nobody has commented on this song yet
comments-closed = Comments are turned off for this song
comments-loading = Loading more comments…
comments-row = { $name }: { $text }
comments-row-at = { $name } at { $time }: { $text }
comments-play-from = Play from { $time }
comments-reply = Reply
comments-delete = Delete
comments-artist = Artist
comments-liked-by = Liked by { $name }
comments-replies = { $count ->
    [one] { $count } reply
   *[other] { $count } replies
}
comments-replies-hide = Hide replies
comments-replies-more = More replies
comments-read-more = Read more
comments-loading-replies = Loading replies…
comments-like = Like
comments-unlike = Remove like
comments-likes = { $count ->
    [one] { $count } like
   *[other] { $count } likes
}
comments-count = { $count ->
    [one] { $count } comment
   *[other] { $count } comments
}
comments-reposts = { $count ->
    [one] { $count } repost
   *[other] { $count } reposts
}
comments-repost = Repost
comments-unrepost = Remove repost
comments-count-thousands = { $value }K
comments-count-millions = { $value }M
comments-write-hint = Write a comment
comments-reply-hint = Write a reply
comments-replying = Replying to { $name }
comments-reply-cancel = Cancel the reply
comments-send = Send
comments-post-failed = Could not post the comment
comments-age-minutes = { $count ->
    [one] A minute ago
   *[other] { $count } minutes ago
}
comments-age-hours = { $count ->
    [one] An hour ago
   *[other] { $count } hours ago
}
comments-age-days = { $count ->
    [one] A day ago
   *[other] { $count } days ago
}
comments-age-weeks = { $count ->
    [one] A week ago
   *[other] { $count } weeks ago
}
comments-age-months = { $count ->
    [one] A month ago
   *[other] { $count } months ago
}
comments-age-years = { $count ->
    [one] A year ago
   *[other] { $count } years ago
}

# lyrics
lyrics-title = Lyrics
lyrics-idle = Play something to see its lyrics
lyrics-loading = Looking for lyrics…
lyrics-missing = No lyrics found, sorry!
lyrics-instrumental = This song is instrumental
lyrics-failed = Could not reach the lyrics service
lyrics-follow = Follow the song again
lyrics-copy = Copy lyrics
lyrics-source = Lyrics from { $source }
lyrics-source-local = Lyrics from the local file
lyrics-writers = Written by { $writers }
lyrics-submitter = Submitted by { $name }
lyrics-instrumental-break = Instrumental break
lyrics-translate = Translate lyrics
lyrics-pack-fetching = Downloading { $language }…
lyrics-pack-fetching-size = Downloading { $language }, { $size } MB…
lyrics-pack-failed = Could not download { $language }
lyrics-pack-no-room = Not enough disk space for { $language }
lyrics-pack-stop = Stop downloading
lyrics-translating = Translating…
lyrics-translating-stop = Stop and translate on this computer
lyrics-translate-again = Translate again
lyrics-large-wrong-key = OpenRouter does not accept the key, so this computer translates
lyrics-large-no-credits = The OpenRouter credits have run out, so this computer translates
lyrics-large-limit = The OpenRouter limit is reached, so this computer translates for now
lyrics-large-busy = The model is busy, so this computer translates
lyrics-large-slow = The model took too long, so this computer translates
lyrics-large-offline = OpenRouter is out of reach, so this computer translates
lyrics-large-refused = The model turned these lyrics down, so this computer translates
lyrics-large-privacy = The privacy settings at OpenRouter rule this model out, so this computer translates
lyrics-large-muddled = The model's answer made no sense, so this computer translates
lyrics-large-gone = The chosen model no longer exists, so this computer translates. Choose another in the settings.
likers-one = Liked by { $first }
likers-two = Liked by { $first } and { $second }
likers-more = Liked by { $first }, { $second } and { $others ->
    [one] one more you follow
   *[other] { $others } more you follow
}

mini-player-title = Tafla mini player
mini-player-new = Open mini player
mini-player-main = Show main window

# the audio stream, as volume mixers list it
output-stream-track = Tafla · { $title } - { $artists }
output-stream-title = Tafla · { $title }

player-apple-title = Apple Music remote
player-apple-waiting = Waiting for playback. Press play in Apple Music.
player-apple-connected = Connected
player-apple-unavailable = Windows does not answer. Trying again…
player-apple-disconnect = Hide the Apple Music remote

phone-connected = Connected
phone-connecting = Connecting…
phone-lost = Connection lost
phone-retry = Try again
phone-unpaired = This phone is not paired
phone-unpaired-detail = Scan the code in Tafla's settings on your computer.
phone-nothing = Nothing is playing
phone-play = Play
phone-pause = Pause
phone-next = Next
phone-previous = Previous
phone-volume = Volume
phone-position = Position
phone-queue = Queue
phone-queue-empty = The queue is empty
phone-queue-more = and { $count } more
phone-busy = Too many phones are connected
phone-outdated = Reload this page
phone-live = Live
phone-now-playing = Now playing
phone-library = Library
phone-back = Back
phone-play-all = Play
phone-shuffle = Shuffle
phone-loading = Loading…
phone-failed = Could not load this
phone-library-empty = No playlists yet
phone-list-empty = No songs here
phone-remote-title = Control from your phone
phone-remote-about = Opens a page in your phone's browser where you see what plays and pick songs, over your own network. Leave it off on public Wi-Fi, since the connection is not encrypted.
phone-remote-turn-on = Turn on
phone-remote-settings = Remote settings
