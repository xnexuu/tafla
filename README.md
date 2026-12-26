<img src="assets/brand/tafla.png" alt="" width="88">

# Tafla

**English** · [Polski](README.pl.md)

An unofficial music player for Windows, macOS and Linux, written in Rust. It has the layout you know from desktop music apps, panels of clear glass, and a background that takes its colours from the cover of whatever is playing.

It plays **Spotify, YouTube Music, Apple Music, Tidal, Deezer, SoundCloud, Jellyfin, Plex, Subsonic** and the files on your own computer.

**[Download Tafla](https://github.com/xnexuu/tafla/releases/latest)**

<img src="docs/screenshots/tafla.webp" alt="Tafla taking the colours of three album covers, then full screen lyrics">

<img src="docs/screenshots/panels.jpg" alt="The home page in the Panels style, with the library on the left and the playing song on the right">

<table>
<tr>
<td width="50%"><img src="docs/screenshots/capsule.jpg" alt="The home page in the Capsule style, with a floating player"></td>
<td width="50%"><img src="docs/screenshots/fullscreen.jpg" alt="The full screen player with lyrics"></td>
</tr>
<tr>
<td>Capsule style</td>
<td>Full screen with lyrics</td>
</tr>
</table>

<img src="docs/screenshots/statistics.jpg" alt="Listening statistics for a month">

<sub>The albums, artists and numbers in these pictures are made up.</sub>

## What it does

**Look**
- two styles: glass **Panels**, and **Capsule** with a floating player, each in dark and light
- 33 themes, your own accent colour, a theme editor and six icon packs
- bars and panels you arrange yourself, with ready layouts and undo
- a moving background in the colours of the cover, one of six fixed palettes, or your own picture
- a full screen player, a mini player that stays on top, and a visualizer

**Equalizer**
- 10 sliders, plus quick ones for bass, mids and treble, and 12 presets
- a **parametric** equalizer: up to 20 filters of eight kinds, which you drag on a graph over the playing music
- **your headphones**, recognised by name or picked from about 6,000 models, evened out with corrections from AutoEq
- import and export of Equalizer APO text
- your own profiles, a different sound for each output device, and sounds you share as a code
- **Find my sound**: pick between A and B while your music plays, and Tafla works out the rest
- a limiter, an automatic preamp, and a button to compare with the original, just as loud

**Effects**
- speed and pitch, with Sped up and Slowed + reverb in one click
- 8D, reverb, party next door, lo-fi, subwoofer, karaoke, night mode and pump
- a DJ deck: grab the record and scratch the playing song, or sweep a filter over it

**Your music**
- your library, playlists, playlist folders, liked songs and search, straight from your account
- playlists with search, sorting, play counts, who added each song and a filter for repeated songs
- a queue you reorder and save as a playlist, radio from a song, artist or playlist, and smart shuffle
- **all services in one**, off until you turn it on (experimental): Spotify, SoundCloud and YouTube Music in one queue and one search, and playlists kept in Tafla with songs from all of them
- a song Spotify cannot play, looked up on your other services when you ask, and only the same recording counts
- internet radio stations, and music folders and M3U playlists from your computer
- copying a playlist or your liked songs to another service, with every match shown to you first
- offline mode, and downloads from your own servers
- a switch that keeps music marked as made by AI out of the queue and radio

**Lyrics**
- in a side panel, in the middle of the screen or in the mini player, highlighted word by word
- several sources you put in order, and a spelling in Latin letters for other scripts

**Together**
- Spotify Jams, and Sessions where everyone listens on their own service
- what your Spotify friends play, live, and following people on Spotify (experimental)
- moving playback to other devices, with Spotify and with YouTube Music on TVs and speakers

**Statistics**
- your listening by day, week, month, year and all time, counted and kept only on your computer
- a look inside any period, and its top songs as a playlist
- scrobbling to Last.fm, Libre.fm, ListenBrainz, Maloja and teal.fm

**Sound quality**
- lossless and hi-res where the service offers them, for Spotify through its own player, Soloist
- gapless playback, a crossfade between songs or a DJ mix on the beat, even loudness, and output straight to the hardware at the song's own sample rate

**Everyday things**
- your phone as a remote: scan a code and control the music, the queue and your playlists from its browser, over your own Wi-Fi
- Discord status, media keys, your own keyboard shortcuts and quick search from anywhere in Windows
- a sleep timer that fades the music out, starting hidden in the tray, and control from the command line
- automatic updates, on Windows also while Tafla rests in the tray, and a small card when something important happens, such as an outage of a service
- 21 languages

Some of these depend on the service and the system. On macOS and Linux, for example, the equalizer and effects do not reach Spotify played through Soloist.

## Where the music comes from

| Source | What you need |
|---|---|
| Spotify | a Premium account |
| YouTube Music, Apple Music, Tidal, Deezer, SoundCloud | an account there, with a subscription where the service asks for one |
| Jellyfin, Plex, Navidrome and other Subsonic servers | your own server |
| Your own files | nothing, not even an account |

Some features depend on the service. Jams, moving playback between devices and friend activity work with Spotify.

## Install

After installing, pick your service and sign in: **Connect Spotify**, or **Other services** for the rest. You can add more of them later in the settings.

### Windows 10 or 11

1. Download **Tafla-Setup.exe** from the [latest release](https://github.com/xnexuu/tafla/releases/latest) and run it.
2. Windows may warn about an unknown publisher, because the app has no paid signature. Check that the file comes from this repository, then choose **More info → Run anyway**.

### macOS on Apple Silicon

Tafla has no paid Apple signature and Apple has not checked it, so macOS blocks the first launch. You allow this one app, and the protection stays on for everything else.

1. Download **Tafla-macos.dmg** from the [latest release](https://github.com/xnexuu/tafla/releases/latest), open it and drag **Tafla** into **Applications**.
2. Open Tafla from Applications. macOS says it could not verify the app. Click **Done**, not **Move to Trash**.
3. Open **System Settings → Privacy & Security**, scroll down to **Security** and click **Open Anyway** beside Tafla. The button stays there for about an hour after step 2.
4. Confirm with your password. From then on Tafla opens like any other app.

Do this only for a file from this repository. To check the download, run `shasum -a 256 ~/Downloads/Tafla-macos.dmg` in Terminal and compare the result with the line in **SHA256SUMS** on the release page. There is no version for Intel Macs.

### Linux

1. Download **Tafla-x86_64.AppImage**, or **Tafla-aarch64.AppImage** for an ARM computer, from the [latest release](https://github.com/xnexuu/tafla/releases/latest).
2. Allow it to run and start it:

```sh
chmod +x Tafla-x86_64.AppImage
./Tafla-x86_64.AppImage
```

You need a system with glibc 2.35 or newer, such as Ubuntu 22.04 or Debian 12, and a Vulkan driver.

If Tafla says that something is missing, install the package for your system and start Tafla again:

| What it is for | Ubuntu, Debian | Fedora | Arch |
|---|---|---|---|
| Signing in through a browser window | `libwebkit2gtk-4.1-0` | `webkit2gtk4.1` | `webkit2gtk-4.1` |
| Sound through PipeWire | `pipewire-alsa` | `pipewire-alsa` | `pipewire-alsa` |
| Sound through PulseAudio | `libasound2-plugins` | `alsa-plugins-pulseaudio` | `pulseaudio-alsa` |

## If Spotify will not play

For some accounts Spotify requires its own player, Soloist. Tafla tells you when that is the case, and you set it up once:

1. **Download**: the program comes straight from Spotify.
2. **Open Spotify's page**, sign in to the same account, accept the terms and create an API key.
3. **Paste the key**: Tafla does the rest.

The key works like a password, so never show it to anyone. If connecting gets stuck, turn your VPN off for a moment.

On Windows the equalizer works with Soloist too: turn on **Works on Spotify too** on the equalizer page. It is experimental. On macOS and Linux the equalizer only works on files from your computer while Soloist plays Spotify.

On Windows the visualizer draws a wave that follows how loud the music is, on macOS and Linux it stays hidden.

## Apple Music on Windows

Tafla can control the official Apple Music app, which plays lossless and Hi-Res Lossless. You need the app and an Apple Music subscription.

1. In Apple Music, turn on lossless audio under **Settings → Playback**.
2. In Tafla, open **Settings → Sound → External player** and click **Open and connect**.
3. Start a song in Apple Music. Pause, skip and the title show above Tafla's player bar.

The Apple Music app plays the sound itself, so Tafla's equalizer does not change it. This is experimental.

## Two statuses on Discord

If Spotify is connected to your Discord account, Discord shows both "Listening to Spotify" and "Listening to Tafla". Turn the first off in Discord under **User Settings → Connections → Spotify**, or the second in Tafla under **Settings → Integrations → Discord**.

## What it does not have

Music videos, the AI DJ and podcasts. Friend activity is experimental and may not work. You manage your plan and payments on the website of your service.

## Build it yourself

You need [Rust](https://rustup.rs) and a C++ compiler: Visual Studio Build Tools on Windows, Xcode on macOS. [Building Tafla](docs/BUILDING.md) lists the Linux packages and explains how the installers are made.

```sh
cargo run --locked --release --package sonora
```

## Origin and licence

Tafla is based on [Sonora](https://github.com/sonorahq/sonora) and builds on the work of its authors. [Sonora's original readme](docs/SONORA-README.md) is kept here. The code is licensed under [GPL-3.0](COPYING), like the original.

Tafla is not affiliated with or supported by Spotify, any other music service or the authors of Sonora. It is not made for copying music or getting around protection.
