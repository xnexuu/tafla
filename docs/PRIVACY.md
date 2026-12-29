# Privacy Policy

Tafla does not require a Tafla account. It does not collect or store users' music libraries, listening history, streaming credentials or personal profiles on any server of its own.

Tafla does reach the network on its own in a few cases: update checks, announcements, lyrics lookups and, only after you agree to it, anonymous counting. Everything else on this page happens only after the user does something that needs it, such as signing in to a service, turning a feature on, opening a shared link or opening the About page. This page lists every place Tafla sends data and what it sends.

## Anonymous counting

Tafla can count anonymously how many people use it. It asks once whether it may, and nothing is sent before the answer is yes. Closing the question without an answer counts as no answer: nothing is sent, and Tafla may ask one more time on a later day.

After a yes, Tafla creates a random number for this installation and keeps it in its own database on the device. While the app is open, it sends a report to Tafla's counter (tafla.pages.dev) soon after it starts and then about every five minutes. A report only contains:

- the random number
- the version of Tafla
- whether the system is Windows 10, Windows 11 or something else
- whether music is playing right now
- the chosen style, Panels or Capsule
- the language of the app
- the kind of problem that keeps music from playing, if there is one: sign-in, refused by the service, network, player or Spotify

The kind "Spotify" means that the account in use is Spotify, the computer is online, and Spotify's songs will not play: two different songs in a row got stuck, or three in a row failed to load or ended after their first seconds. It therefore also shows that you use Spotify. Tafla keeps reporting it until a song plays properly for 45 seconds, or for 15 minutes after the last failure. It is only sent if you agreed after this kind was added. If you agreed earlier, your reports stay as before, unless you turn counting off and on again.

A report never contains a name, an account, a song, a playlist, an error message or anything else about what you listen to. The random number is not made from the computer, the account or anything else that could identify you. Nothing is sent in offline mode.

The choice can be changed at any time with "Anonymous counting" in the settings, under General. Turning it off stops the reports at once. Tafla then asks the counter to forget the random number and deletes it from the device. If that request does not get through, Tafla keeps the number only to repeat the request the next time it starts. Turning counting on again creates a new number. Saying no does not change how Tafla works.

The counter runs on Cloudflare, which handles the connection. As with any website, Cloudflare sees the IP address the request comes from. Tafla does not put the IP address in the report.

## Update checks

Tafla asks GitHub (api.github.com) for the latest release when it starts and every hour while it runs. With automatic updates on, it downloads the new release and its checksums from github.com. GitHub receives the request like it would from a web browser, along with the Tafla version.

A downloaded update goes in the next time Tafla starts. On Windows, a copy installed for one user that has sat in the tray for 15 minutes with nothing playing restarts into it by itself and returns to the tray. This sends nothing: the file is the one already downloaded from github.com, checked again against the checksum of its release.

Update checks are on by default on Windows and for copies that update themselves, such as the AppImage and the macOS app. They are off for copies installed through a package manager. They can be turned off with "Check for updates" in the settings. Switching the update channel checks once even when checks are off.

## Announcements

Tafla asks its own website (tafla.pages.dev) whether there is an important message, for example about a Spotify outage, shortly after it starts and every ten minutes while it runs. The request carries the Tafla version and nothing about you, your accounts or the number used for counting, whether or not you agreed to counting. The site runs on Cloudflare, which sees the IP address the request comes from.

An announcement can say that the running version should be updated. Tafla then shows a card with a button, and nothing happens until the button is pressed. The button runs the same update as above, from GitHub and against its checksum. Nothing in an announcement can name a file to download.

Announcements are on by default and can be turned off with "Show announcements" in the settings. Turning them off stops the requests.

## Lyrics

Lyrics are on by default. While they are on, Tafla looks up lyrics for every track that plays and for the next one in the queue, whether or not the lyrics are on screen. Each enabled source receives the track's title and artist, and some also receive its album and length. Tracks from local files are looked up too.

The sources on by default are:

- lrc.red, listed as "Apple Music" in the settings, which receives title, artist, album and length
- LRCLIB, which receives title and artist
- Unison (unison.betterlyrics.org), which receives title, artist and length, and for a YouTube Music, Spotify, Apple Music or Tidal track also the track's ID on that service, which shows which service you use
- YouTube Music, searched as a guest with title and artist, even without a YouTube account
- Spotify, searched with title and artist through the signed-in account, only when a Spotify account is signed in

Kugou, NetEase and Genius are off by default. When turned on, they receive the title and artist. Subsonic, Jellyfin and Plex servers are asked only for lyrics of their own tracks.

Lyrics can be turned off entirely, per source, or for local files alone in the settings. Offline mode stops all online lookups.

Translating lyrics is off by default. Unless you choose otherwise, the translation is made on your device, and neither the lyrics nor the translation is sent anywhere. The first time a language is needed, Tafla downloads its files from GitHub, so GitHub sees which languages were asked for and the IP address the request comes from. The request carries the Tafla version and nothing about you or what plays. The languages stay on the device until you delete them in the settings, and translations are kept in Tafla's cache. Offline mode downloads nothing.

You can instead choose a large AI model through OpenRouter (openrouter.ai) in the settings, and paste a key of your own. Nothing is translated there without both. While the lyrics are on screen and their translation is not kept yet, Tafla then sends OpenRouter the whole text of the song, its title and artist, the two languages, the chosen model and your key. A song is sent once, and again only for lines that came back missing or broken or had not come yet when the answer broke off or you left the song, when better lyrics of the same song turn up, or when you change the model or ask for it again. The whole text goes along each time. When you leave a song or close the lyrics early, Tafla ends the request, unless the model is free or its provider would go on writing anyway. OpenRouter passes the text on to the provider of the model. Providers of free models may keep it and learn from it, and what others may do depends on the privacy settings of your OpenRouter account. A song already in your language, a song translated before, the next song in the queue and a text of more than 20,000 letters or 400 lines are not sent. The lyrics of local files are sent only while "Look up lyrics for local files" is on, and then with the title and artist only as far as the file's own tags name them, never with the name of a file or a folder. The model you choose is never replaced by another one: when it no longer exists, your device translates until you choose again. Only the free choice may move between free models.

The key is checked with OpenRouter when you save it and is kept only in the password store of your system: Windows Credential Manager, the macOS keychain or the Secret Service on Linux. Tafla never writes it to its settings or its log, and you can remove it in the settings. Where there is no such store, no key is kept. The list of models comes from OpenRouter when you open the page or the menu with these settings while this way is in use, or about once a week while the large model translates, and that request carries no key. Just before a song is sent, Tafla may also open the connection with a request that carries neither the key nor anything of the song. All of these requests carry the Tafla version and, like any request, your IP address. Offline mode stops them all.

## Streaming and third-party services

When you use Spotify, Apple Music, YouTube Music, Deezer, Tidal, SoundCloud, Subsonic, Jellyfin, Plex or another online integration, Tafla communicates with that service as needed to provide what you asked for. Data handled by those services is subject to their own privacy policies and terms.

Some services are told what you play. Apple Music receives a report for every catalog track played. YouTube Music and SoundCloud receive every track played, for the history of the signed-in account, and SoundCloud also the playlist it was played from. A YouTube Music guest sends nothing. Spotify receives a report of every play, as from its own apps: when it started and ended, how long it played, whether shuffle was on, what it was played from, such as a playlist, and why it started and stopped. When Spotify's own player plays the track, that player reports it instead. Subsonic, Jellyfin and Plex servers receive now-playing and stop reports with the playback position. To check that the network is up, Tafla opens a connection to the current service's host.

Plex and Jellyfin receive the computer's hostname as the device name with their requests, along with a random identifier Tafla keeps on the device. Plex sees the same identifier for every Plex account on the device, and Jellyfin gets a new one at each sign-in.

Signing in to YouTube Music, Apple Music, Deezer, SoundCloud or Plex opens the service's own sign-in page in a separate window that keeps no cookies or data after it closes. To play YouTube tracks, Tafla may load a YouTube page in a hidden window of the same kind, where Google's own scripts check that playback comes from a real client.

## Protected playback

Apple Music tracks and, on Linux, label releases on SoundCloud are encrypted, and playing them needs Google's Widevine module. When no browser on the device already has a copy, Tafla asks before downloading it from Google (update.googleapis.com), then shows Google's terms from the download and installs the module only once the user accepts them. Google receives the operating system and processor architecture. After Tafla installs the module, it asks Google for a newer version each time it starts.

Spotify plays through Spotify's own player program. Tafla asks before downloading it from Spotify (soloist-builds.spotifycdn.com) and afterwards downloads new versions without asking.

## Spotify Connect

When a Spotify account is signed in, Tafla shows up as a Spotify Connect device by default, so Spotify's apps can see what it plays and control it. To do this, Tafla sends Spotify a device name and a device identifier.

With the default naming, the device name contains the computer's hostname, as in "Tafla (my-laptop)". Every device signed in to the same Spotify account shows this name in its device list. The name can be changed to "Tafla" alone or to a custom name, and Spotify Connect can be turned off, in the settings.

The device identifier is created once and kept on the device, so Spotify sees the same identifier every time Tafla starts. Starting, joining or managing a Jam sends this identifier to Spotify too, or that of Spotify's player while it plays.

When Spotify's player is paired with an account, it announces itself on the local network.

## Google Cast

While YouTube Music is the current service, Tafla looks for Google Cast devices on the local network and asks each one it finds whether it can play YouTube. Casting to a device gives that device and YouTube a random identifier that Tafla keeps on the device. This is controlled by the same setting as Spotify Connect and is on by default.

## Phone remote

The phone remote is off by default. While it is on, Tafla serves a page on the local network, straight from your computer to your phone, and nothing about it goes through a server of Tafla's or anyone else's. Only a phone that scanned the code gets anything: the playing song with its cover, the queue, the volume, and the names, covers and songs of your playlists and favorites. It can control playback but cannot change a playlist.

The connection is not encrypted, so someone who can watch the traffic of the same network could read it. It is best left off on public Wi-Fi. The code holds a random key, which Tafla keeps in its accounts folder and the phone keeps in its browser. "Disconnect all phones" in the settings makes a new key, and the old one stops working.

## Tafla Sessions

Tafla Sessions lets people listen together. It runs on the Sonora project's server at sessions.sonorahq.org and is used only when the user starts or joins a session. A different server can be set in the settings. With the official server turned off and no other address saved, no session starts.

While in a session, Tafla sends the server and every other member:

- the display name of the signed-in account, and its profile picture link when the service's pictures are public
- which services the user is signed in to
- the playing track and up to 100 upcoming tracks, with their title, artists, album, length and ISRC, and their cover link when the service's covers are public
- whether playback is paused and where it is in the track

Local files are never shared with a session. Covers from Subsonic, Jellyfin and Plex are never sent, since their links carry the server's address, and for Subsonic and Plex its sign-in. Each member loads them through their own account instead.

## Shared links

Opening a spotify.link or Deezer short link (link.deezer.com, deezer.page.link or dzr.page.link), or a YouTube channel link written with an @ handle, makes Tafla fetch that link from its host to find out where it points. The host receives the request like it would from a web browser.

Opening the "Copy link" menu of a song, an album or an artist from Spotify, Apple Music, YouTube Music, Deezer or Tidal sends the item's public link, or its title and artist when it has no link, to sono.rs (api.sono.rs), which finds the same item on other services. This happens as soon as the menu opens, so that the "Tafla" link is ready when you choose it. For anything else, such as a local file or a song from your own server, nothing is sent until you choose the "Tafla" link. sono.rs then receives the title and artist. When Tafla knows such a song's ISRC, it makes the link itself and sends nothing.

## Internet radio

Playing an internet radio station connects to the station's own address. When the station says which song it plays, as an artist and a title, Tafla searches for its cover by those two on Deezer, then on iTunes when Deezer has none. The search carries only the artist and the title, and nothing about you or the station.

## Headphone corrections

Picking your headphones on the equalizer page asks GitHub (raw.githubusercontent.com) for that model's file from the AutoEq repository, so GitHub sees which model was asked for and the IP address the request comes from. The request carries the Tafla version and nothing about you or your device. The correction is kept in the settings and is not asked for again. Searching the list and recognising headphones from the device's name happen on your device, and offline mode asks nothing.

## SponsorBlock

SponsorBlock is off by default. When it is on, Tafla asks SponsorBlock (sponsor.ajay.app) which parts of a YouTube video to skip. The request carries only the first four characters of a hash of the video's ID, and SponsorBlock answers with every video it knows whose hash starts the same way. SponsorBlock can only narrow the video down to those, and it can tell which one it was when no other video shares the prefix.

## Discord rich presence

Discord rich presence is off by default. When it is turned on and Discord is running on the same computer, Tafla sends Discord the title, artist and album of the playing track, a link to its cover, and when it started. Discord shows this on the user's profile. By default the status also carries a button linking to the track on its provider, and its lines and cover link there too. Only tracks from Spotify, Apple Music, YouTube Music, Deezer and Tidal get such links, so the address of your own server never appears on your profile. The settings can hide the track details, so the status only says that music is playing.

Discord can only show a cover it can download. When the track's own cover is not public, as for local files and Subsonic, Jellyfin or Plex tracks, Tafla by default uploads a copy of the cover, at most 512 pixels wide, to Sonora's cover server at covers.sonorahq.org. The server keeps the picture in memory, serves it to anyone who has its link and deletes it after three hours. Tafla uploads it again every two and a half hours while the status stays up. The settings take the address of another cover server, such as one the user runs, and uploading can be turned off there too.

When the upload is off or fails, Tafla searches public catalogs for a cover by the track's artist and album, or its title when it has no album. It asks Deezer first, then iTunes, then MusicBrainz and the Cover Art Archive. For local files this search can be turned off in the settings.

Covers are uploaded and searched for only while Discord answers. After Discord closes, this may still happen for one more track before Tafla notices.

## Scrobbling

Scrobbling is off until an account is linked in the settings. Tafla can scrobble to Last.fm, Libre.fm, ListenBrainz, a self-hosted Maloja server and teal.fm. A linked service receives the artist, title, album and length of each track played long enough to count, and when it was played. Last.fm, Libre.fm, ListenBrainz and teal.fm are also told which track is playing right now.

ListenBrainz also receives the ISRC, the track and disc numbers and, for a track from Spotify, Apple Music, YouTube Music, Deezer or Tidal, the name of that service and the track's link there. For Spotify the links to its album and artists go along too, and for YouTube Music the video's ID.

To link each listen to a recording, Tafla looks the track up on MusicBrainz (musicbrainz.org) by its ISRC, or by its title and artist. It does so for ListenBrainz and teal.fm, for local files and tracks from your own server as well.

teal.fm has no server of its own to send listens to. Tafla signs in to the user's ATProto account, usually on Bluesky, with an app password and writes each listen and the current track as records in that account's repository. Those records are public, like posts, and teal.fm and any other ATProto app can read them. To find the account's server, Tafla looks the handle up on the handle's own domain, then on Bluesky's public API, and reads the account's identity document from the PLC directory or the domain of a `did:web` identity.

The keys, tokens and app passwords that link these accounts are stored in Tafla's accounts folder next to the streaming sign-ins, in files on Linux and macOS only the user can read.

## About page

The About section of the settings loads contributors' profile pictures from GitHub when it is opened.

## Offline mode

Offline mode plays only what is on the device. It does not stop update checks, announcements, scrobbling, or the Discord status and its covers. Each of these can be turned off on its own in the settings.

## Authentication credentials

Authentication credentials used by Tafla are stored locally on the user's device.

Tafla does not transmit Spotify, Apple Music, YouTube Music, Deezer, Tidal, SoundCloud, or other provider credentials to servers run by Tafla or Sonora.

Credentials are sent only to the relevant third-party service when required for authentication or API requests.

## Local data

Tafla stores application data locally on the user's device, including settings, playback state, provider credentials, local-library information, and other application state required for the application to function correctly.

By default, Tafla keeps the tracks you play on disk, so playing them again downloads nothing. This cache takes up to 2 GB, which can be changed in the settings, and Spotify keeps up to 1 GB more of its own files. Tracks you download are kept until you remove them. Played and downloaded tracks are encrypted with a key held in the operating system's keychain, or, on macOS and where no keychain is available, in a key file only the user can read. Downloads from Subsonic, Jellyfin and Plex servers are the exception and are kept as ordinary audio files. Spotify's files stay encrypted under Spotify's own key. Turning off "Keep played tracks" deletes the played tracks and leaves downloads alone.

## Logs

Tafla may write diagnostic logs locally on the user's device.

These logs are not uploaded to servers run by Tafla or Sonora.

The log keeps the last five runs. It shows what you listened to, since it names the songs Tafla looked up, and it can hold the names of cast devices on your network and the address of your own music server. When you report a bug, copy only the lines from the moment it went wrong rather than the whole file.

Users may choose to share logs manually when reporting bugs or requesting support.

## Changes to this policy

Material changes to this privacy policy will be published in the Tafla source repository.

## Contact

Privacy-related questions may be submitted through the Tafla GitHub repository:

https://github.com/xnexuu/tafla
