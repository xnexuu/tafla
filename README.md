<img src="assets/brand/tafla.png" alt="" width="88">

# Tafla

**English** · [Polski](README.pl.md)

An unofficial music player for Windows, macOS and Linux, written in Rust. It has the layout you know from desktop music apps, panels of clear glass, and a background that takes its colours from the cover of whatever is playing.

It plays **Spotify, YouTube Music, Apple Music, Tidal, Deezer, SoundCloud, Jellyfin, Plex, Subsonic** and the files on your own computer.

**[Download Tafla](https://github.com/xnexuu/tafla/releases/latest)**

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

- your library, playlists, liked songs and search, straight from your account
- two styles: glass **Panels**, and **Capsule** with a floating player, each in dark and light
- 34 themes, your own accent colour, a theme editor, six icon packs and bars you arrange yourself
- a background in the colours of the cover, or one of six fixed palettes
- playlists with search, who added each song, who takes part, and a filter for repeated songs
- listening statistics, counted and kept only on your computer
- moving playback between devices, and listening together in a Jam, with Spotify
- lyrics in a side panel or in the middle of the screen, highlighted word by word
- an equalizer with 10 sliders, presets, your own profiles and sounds you can share as a code
- effects: 8D, reverb, subwoofer, karaoke, night mode and more, plus a DJ deck you can scratch
- lossless quality where the service offers it, for Spotify through its own player, Soloist
- Discord status, a mini player and automatic updates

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

## If Spotify will not play

For some accounts Spotify requires its own player, Soloist. Tafla tells you when that is the case, and you set it up once:

1. **Download**: the program comes straight from Spotify.
2. **Open Spotify's page**, sign in to the same account, accept the terms and create an API key.
3. **Paste the key**: Tafla does the rest.

The key works like a password, so never show it to anyone. If connecting gets stuck, turn your VPN off for a moment.

On Windows the equalizer works with Soloist too: turn on **Equalizer for Spotify** on the equalizer page. It is experimental. On macOS and Linux the equalizer only works on files from your computer while Soloist plays Spotify.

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

Tafla is a fork of [Sonora](https://github.com/sonorahq/sonora) and builds on the work of its authors. [Sonora's original readme](docs/SONORA-README.md) is kept here. The code is licensed under [GPL-3.0](COPYING), like the original.

Tafla is not affiliated with or supported by Spotify, any other music service or the authors of Sonora. It is not made for copying music or getting around protection.
