members-title = Members
members-empty = Start or join a Session to see who is listening with you
members-picked = Queued the song playing now
members-listens-on = { $name }, listening on { $service }

participants-title = Participants
participants-open = Show participants
participants-two = { $first } and { $second }
participants-more = { $first }, { $second } and { $others } more
participants-you = { $name } (You)
participants-creator = Creator
participants-contributor = Contributor
participants-viewer = Can listen
participants-added = { $count ->
    [0] No songs added
    [one] { $count } song
   *[other] { $count } songs
}
participants-profile = Open profile
participants-incomplete = Someone who has not added anything may be missing here.
participants-open-in = Open in { $service }
playlist-invite = Copy invite link
playlist-leave = Leave playlist

# login
login-restoring = Checking your saved session…
login-authorizing = Waiting for authorization in your browser…
login-browser-confirmed = Sign-in complete. You can return to Tafla.
login-signed-in = Signed in as { $name }
login-failed-title = Sign-in failed
login-window-title = Sign in to { $provider }
challenge-window-title = Show { $provider } you are not a robot
login-problem-region = Spotify will not open a session from the country you are in. Sign in from your home country, or change the country on your Spotify account.
login-problem-credentials = Your saved session for this service is no longer valid. Sign in again to continue.
login-problem-password = The server did not accept that username and password. Check them and try again.
login-problem-server = Tafla could not connect to that server. Check the address and the port, that the server is running, and, for an https address, that its certificate is trusted.
login-problem-network = Tafla could not reach the music service. Check your internet connection and try again.
login-problem-blocked = The music service is refusing connections from your network. If you use a VPN, try another server or turn it off.
login-problem-cancelled = The sign-in was not approved in the browser, or ran out of time. Start again to finish.
login-problem-refused = Spotify turned down the sign-in. Wait a moment and try again.
login-problem-window = The sign-in window could not open. It needs Microsoft Edge WebView2. Install or update WebView2 from Microsoft's website, or choose to paste cookies manually.
login-problem-premium = Tafla streams through Spotify Premium, and this account does not have it. Sign in with a Premium account to continue.
login-problem-subscription = No active subscription on this Apple ID.
login-subscription-check = Check Apple Music
login-sign-in = Sign in with { $provider }
login-connect-cookies = Paste cookies manually
login-cookie-open = Open { $provider }
login-cookie-submit = Continue
login-cookie-hint = Paste the Cookie request header here
login-cookie-step-1 = Open music.youtube.com and make sure you are signed in. An incognito window works best.
login-cookie-step-2 = Press F12, open the Network tab and reload the page.
login-cookie-step-3 = Select any request named "browse" or "next".
login-cookie-step-4 = In Headers, find Cookie under Request Headers, right-click it and copy its value.
login-cookie-step-note = Make sure to paste the whole value, including SAPISID and __Secure-3PAPISID.
login-cookie-header-title = Paste your { $provider } cookies to finish signing in
login-cookie-apple-step-3 = Select any request to { $site }.
login-cookie-apple-note = Make sure to paste the whole value, including { $cookie }.
login-cookie-named-title = Paste your { $provider } cookie to finish signing in
login-cookie-named-hint = Paste the cookie value here
login-cookie-named-step-1 = Open { $site } and make sure you are signed in.
login-cookie-named-step-2 = Press F12 and open the Storage tab in Firefox, or the Application tab in Chrome.
login-cookie-named-step-3 = Expand Cookies, select { $site } and find the cookie named { $cookie }.
login-cookie-named-step-4 = Double-click its value and copy it.
login-cookie-named-note = The { $cookie } value alone is enough. A whole Cookie header copied from the Network tab works too.
login-guest-title = Guest mode
login-guest-use = Use Guest mode
login-device-code = Enter this code at { $url }
login-server-title = Connect to your Subsonic server
login-server-detail = Navidrome, Gonic or any OpenSubsonic server.
login-subsonic-hint = For Navidrome, Gonic and any other OpenSubsonic server.
login-server-hint = https://music.example.com
login-jellyfin-title = Connect to Jellyfin
login-jellyfin-detail = Sign in with your Jellyfin account.
login-quick-connect = Sign in with Quick Connect
login-username-hint = Username
login-password-hint = Password
login-server-submit = Sign in
login-server-edit-title = Edit server
login-password-keep = Leave empty to keep the current password.
login-connection-name = Name
login-connection-name-hint = Home server
login-account-title = Choose an account
login-account-detail = This session is signed in to more than one Google account. Pick the one Tafla should use.
login-profile-title = Choose a profile
login-profile-detail = This account has more than one profile. Pick the one Tafla should use.
login-server-pick-title = Choose a server
login-server-pick-detail = This Plex account can use more than one server. Pick the one Tafla should play from.
login-library-title = Choose a music library
login-library-detail = This server has more than one music library. Pick the one Tafla should show.
login-choose-title = Sign in to { $provider }
login-choose-detail = Choose how to sign in to { $provider }.
login-providers = Music services
login-welcome-title = Welcome to Tafla
login-welcome-detail = You can add more services later in Settings.
login-headline = All your music
login-spotify-detail = Connect your Spotify Premium account. Sign-in opens in your browser, on Spotify's own page.
login-connect-spotify = Connect Spotify
login-other-services = Other services
login-or = or
login-offline-title = Offline
login-offline-use = Continue offline

# album and playlist pages

# playlist folder page
folder-empty = This folder is empty
folder-missing = This folder is no longer in your library

# artist page
artist-eyebrow = Artist
artist-monthly-listeners = { $count ->
    [one] { $value } monthly listener
   *[other] { $value } monthly listeners
}
artist-followers = { $count ->
    [one] { $value } follower
   *[other] { $value } followers
}
artist-popular = Popular
artist-popular-empty = Nothing to play from this artist yet
artist-favorite-songs = Your favorite songs
artist-favorite-songs-count = { $count ->
    [one] { $count } song in your Favorites
   *[other] { $count } songs in your Favorites
}
artist-releases = Releases
release-countdown-heading = Release countdown
release-countdown-left =
    Out in { $days ->
        [one] { $days } day
       *[other] { $days } days
    }, { $hours ->
        [one] { $hours } hour
       *[other] { $hours } hours
    }, { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    } and { $seconds ->
        [one] { $seconds } second
       *[other] { $seconds } seconds
    }
release-countdown-days = { $count ->
        [one] Day
       *[other] Days
    }
release-countdown-hours = { $count ->
        [one] Hour
       *[other] Hours
    }
release-countdown-minutes = { $count ->
        [one] Minute
       *[other] Minutes
    }
release-countdown-seconds = { $count ->
        [one] Second
       *[other] Seconds
    }
artist-filter-all = All
artist-filter-singles = Singles
artist-filter-eps = EPs
artist-playlists = Playlists
artist-appears-on = Appears on
album-also-like = You might also like
album-more-by = More by { $artist }
album-similar-artists = Similar artists
album-label = ℗ { $label }
album-disc = Disc { $number }
album-disc-work = Disc { $number } · { $work }
album-other-tracks = Other tracks

# user profile page
user-eyebrow = Profile
user-followers = { $count ->
    [one] { $value } follower
   *[other] { $value } followers
}
user-following = { $count ->
   *[other] { $value } following
}
user-follow = Follow
user-followed = Following
user-unfollow = Unfollow
user-playlists = Public playlists
user-playlists-empty = No public playlists yet

# home page
home-greeting-morning = Good morning
home-greeting-afternoon = Good afternoon
home-greeting-evening = Good evening
home-quick-picks = Quick picks
home-quick-picks-empty = Like a few songs and they will show up here
home-recently-added = Recently added
home-newest-releases = Newest releases
home-recently-played = Recently played
home-suggested = Songs to discover
home-most-played = Most played
home-favorite-albums = Favorite albums
home-artists = Artists
home-collection-albums = Albums from your collection

# powerbar (quick search)
powerbar-title = Quick search
powerbar-open = Open
powerbar-queue = Add to queue
powerbar-song = Go to song
powerbar-mine = In your library
powerbar-others = On { $name }

# search page
search-placeholder = What do you want to listen to?
search-browse = Browse
search-submit = Search
search-open-link = Open link in Tafla
search-recent = Recent searches
search-forget = Remove from history
genre-empty = Nothing to show here yet
genre-featured = Featured
search-best-match = Best match
search-no-matches = No matches
search-results = Results
search-artists = Artists
search-albums-playlists = Albums & playlists
search-songs-stations = Songs & radio stations
search-services = Services in these results
search-also-on = Also on { $name }
search-plays-from = Plays from { $name }
search-services-all = All
search-service-count = { $name } · { $count }
search-service-asking = Searching { $name }…
search-service-waiting = Still searching…
search-service-found = { $name }: { $count ->
    [0] nothing found
    [one] { $count } result
   *[other] { $count } results
}
search-service-lost = { $name } cannot be reached right now. Press to try again
search-service-checked = { $name } wants to make sure you are human. Press to do the check
search-tag = { $kind } ·
search-saved =
    { $count ->
        [one] { $count } song in Library
       *[other] { $count } songs in Library
    }

# song page
song-eyebrow = Song
song-view-album = View album
song-on-album = On { $album }
song-similar = More like this
song-waveform = Waveform
song-yours = Yours
song-yours-plays = { $count ->
    [one] Played once
   *[other] Played { $count } times
}
song-yours-liked = Liked on { $date }
song-yours-playlists = { $count ->
    [one] In your playlist
   *[other] In your playlists
}
song-show-in-folder = Show in folder
song-album-artist = Album artist
song-streams-count = { $count ->
    [one] { $shown } stream
   *[other] { $shown } streams
}
song-description = Description
song-position = Position
song-label = Label
song-credits = Credits
song-performed-by = Performed by
song-credits-performance = Performers
song-credits-writing = Composition & lyrics
song-credits-production = Production & engineering
song-credits-sources = Sources
song-role-main-artist = Main artist
song-role-featured-artist = Featured artist
song-role-performer = Performer
song-role-remixer = Remixer
song-role-actor = Actor
song-role-conductor = Conductor
song-role-orchestra = Orchestra
song-role-composer = Composer
song-role-lyricist = Lyricist
song-role-writer = Writer
song-role-arranger = Arranger
song-role-producer = Producer
song-role-co-producer = Co-producer
song-role-mixing-engineer = Mixing engineer
song-role-mastering-engineer = Mastering engineer
song-role-recording-engineer = Recording engineer
song-role-engineer = Engineer
song-role-publisher = Publisher
song-role-assistant-engineer = Assistant engineer
song-role-executive-producer = Executive producer
song-role-vocalist = Vocals
song-role-background-vocalist = Background vocals
song-role-programmer = Programming
song-role-soloist = Soloist
song-role-choir = Choir
song-role-chorus-master = Chorus master
song-role-concertmaster = Concertmaster
song-tempo = Tempo
song-language = Language
song-explicit = Explicit
song-local = Local file
artist-about = About the artist
artist-about-fallback = Explore the artist's popular songs and releases.
artist-about-open = Go to artist
song-copyright = © { $notice }
track-row-name = { $title } by { $artists }

# tags
tags-edit-title = Edit tags
tags-sheet-song = Song
tags-sheet-album = Album
tags-sheet-details = Details
tags-title = Title
tags-artist = Artist
tags-artists = Artists
tags-add-artist = Add an artist
tags-remove-artist = Remove this artist
tags-track = Track number
tags-track-total = Tracks on release
tags-disc = Disc number
tags-disc-total = Discs in release
tags-album = Album
tags-album-artist = Album artist
tags-album-artists = Album artists
tags-year = Year
tags-genre = Genre
tags-composer = Composer
tags-publisher = Publisher
tags-isrc = ISRC
tags-comment = Comment
tags-keep-dates = Keep file date

# New releases
releases-eyebrow = From artists you follow
releases-checking = Checking { $done } of { $total } artists
releases-filters = Release types
releases-filter-albums = Albums
releases-filter-singles = Singles and EPs
releases-filter-compilations = Compilations
releases-filter-appears-on = Appears on
releases-empty = No releases from the artists you follow in this period.
releases-no-artists = Follow artists to see their new releases here.
releases-filtered = No releases of these types.
releases-not-loaded = New releases could not be loaded.
releases-load-more = Load more
releases-this-week = This week
releases-last-week = Last week
releases-month = { $month ->
    [1] January
    [2] February
    [3] March
    [4] April
    [5] May
    [6] June
    [7] July
    [8] August
    [9] September
    [10] October
    [11] November
   *[12] December
}
releases-month-year = { releases-month } { $year }
releases-unsupported = This service doesn't support New Releases yet.
releases-guest = New Releases is unavailable in guest mode. Without a signed-in account, Tafla can't see which artists you follow.
releases-offline = Reconnect to finish loading new releases.
releases-incomplete = Some artists' releases could not be loaded.

statistics-title = Your statistics
statistics-periods = Period
statistics-period-week = Week
statistics-period-month = Month
statistics-period-year = Year
statistics-period-all = All time
statistics-listened-week = Time listened this week
statistics-listened-month = Time listened this month
statistics-listened-year = Time listened this year
statistics-listened-all = Time listened in all
statistics-hours = { $hours } h { $minutes } min
statistics-minutes = { $minutes } min
statistics-more = { $time } more than by this time last { $period ->
    [week] week
    [month] month
   *[year] year
}
statistics-less = { $time } less than by this time last { $period ->
    [week] week
    [month] month
   *[year] year
}
statistics-same = As much as by this time last { $period ->
    [week] week
    [month] month
   *[year] year
}
statistics-plays = { $count ->
    [one] play
   *[other] plays
}
statistics-songs = { $count ->
    [one] different song
   *[other] different songs
}
statistics-peak = When you listen the most
statistics-chart-days = Time listened day by day
statistics-chart-months = Time listened month by month
statistics-chart-hours = Time listened by hour of the day
statistics-bar = { $when }: { $time }, { $plays }
statistics-top-artists = Most played artists
statistics-top-songs = Most played songs
statistics-top-albums = Most played albums
statistics-empty = Too little to add up yet
statistics-empty-detail = Listen to a few songs, and your favourite artists, songs and albums will show up here.
statistics-not-loaded = The statistics could not be loaded.
statistics-note = This counts what you play in Tafla, and on other devices only while Tafla is open.
statistics-note-since = { statistics-note } Counting since { $date }.
statistics-estimated = Time listened up to { $date } is estimated from your play history.
statistics-earlier = Earlier
statistics-later = Later
statistics-listened = Time listened
statistics-listened-range = Time listened: { $range }
statistics-day = { $weekday }, { $month } { $day }
statistics-with-year = { $when }, { $year }
statistics-range-month = { $month } { $from }–{ $to }
statistics-range-months = { $first } { $from } – { $last } { $to }
statistics-range-full = { $from } – { $to }
statistics-more-before = { $time } more than the { $period ->
    [week] week
    [month] month
   *[year] year
} before
statistics-less-before = { $time } less than the { $period ->
    [week] week
    [month] month
   *[year] year
} before
statistics-same-before = As much as the { $period ->
    [week] week
    [month] month
   *[year] year
} before
statistics-share = { $percent }% of { $period ->
    [week] the whole week
    [month] the whole month
    [year] the whole year
   *[all] everything you listened to
}
statistics-back = Back to the whole period
statistics-back-hours = Back to every hour
statistics-day-ahead = This day is yet to come
statistics-month-ahead = This month is yet to come
statistics-quiet = All quiet here
statistics-quiet-day = Nothing played that day.
statistics-quiet-then = Nothing played back then.
statistics-quiet-hour = Nothing played at this hour.
statistics-quiet-yet = Nothing has played yet. Put something on and it will show up here.
statistics-open-history = Opens your listening history
statistics-show-songs = Shows the whole song ranking
statistics-open-day = Shows that day
statistics-order = Order
statistics-order-plays = Plays
statistics-order-time = Time
statistics-long-artists = Artists you spent the most time with
statistics-long-songs = Songs you spent the most time with
statistics-long-albums = Albums you spent the most time with
statistics-show-all = Show all ({ $count })
statistics-play-top = Play top { $count }
statistics-save = Save as playlist
statistics-days = { $count ->
    [one] { $count } day
   *[other] { $count } days
}
statistics-streak = with music in a row, your record is { $longest }
statistics-streak-record = with music in a row, that is your record!
statistics-streak-longest = in a row is your longest run with music
statistics-busiest = When you listened the most: { $time }
statistics-newcomers = { $count ->
    [one] artist you heard for the first time
   *[other] artists you heard for the first time
}
song-fans = Fans
song-fans-boards = Fans board
song-fans-top = Top
song-fans-first = First
song-fans-top-caption = Played it the most
song-fans-first-caption = Played it the most in its first { $days ->
    [one] day
   *[other] { $days } days
}
song-fan-plays = { $count ->
    [one] { $shown } play
   *[other] { $shown } plays
}
