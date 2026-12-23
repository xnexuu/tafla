<img src="assets/brand/tafla.png" alt="" width="88">

# Tafla

**English** · [Polski](README.pl.md)

An unofficial music player for Windows, written in Rust. It has the layout you know from desktop music apps, panels of clear glass, and a background that takes its colours from the cover of whatever is playing.

**[Download Tafla-Setup.exe](https://github.com/xnexuu/tafla/releases/latest)**

## What it does

- your library, playlists, liked songs and search, straight from your account
- two styles: glass **Panels**, and **Capsule** with a floating player, each in dark and light
- a background in the colours of the cover, or one of six fixed palettes
- playlists with search, who added each song, who takes part, and a filter for repeated songs
- listening statistics, counted and kept only on your computer
- moving playback between devices, and listening together in a Jam
- lyrics in a side panel or in the middle of the screen, highlighted word by word
- an equalizer with 10 sliders, presets and your own profiles
- lossless quality through Soloist, Spotify's own player
- Discord status, a mini player and automatic updates

## Install

1. Download **Tafla-Setup.exe** from the [latest release](https://github.com/xnexuu/tafla/releases/latest) and run it.
2. Windows may warn about an unknown publisher, because the app has no paid signature. Check that the file comes from this repository, then choose **More info → Run anyway**.
3. Click **Connect Spotify** and sign in on Spotify's own page in your browser.

You need Windows 10 or 11 and a **Spotify Premium** account.

## If music will not play

For some accounts Spotify requires its own player, Soloist. Tafla tells you when that is the case, and you set it up once:

1. **Download**: the program comes straight from Spotify.
2. **Open Spotify's page**, sign in to the same account, accept the terms and create an API key.
3. **Paste the key**: Tafla does the rest.

The key works like a password, so never show it to anyone. If connecting gets stuck, turn your VPN off for a moment.

With Soloist, the equalizer does not work on music from Spotify, only on files from your computer. On Windows the visualizer draws a wave that follows how loud the music is, on macOS and Linux it stays hidden.

## Two statuses on Discord

If Spotify is connected to your Discord account, Discord shows both "Listening to Spotify" and "Listening to Tafla". Turn the first off in Discord under **User Settings → Connections → Spotify**, or the second in Tafla under **Settings → Integrations → Discord**.

## What it does not have

Music videos, the AI DJ and podcasts. Friend activity is experimental and may not work. You manage your plan and payments on Spotify's website.

## Build it yourself

You need [Rust](https://rustup.rs) and Visual Studio Build Tools with the C++ tools.

```powershell
cargo run --locked --release --package sonora
```

## Origin and licence

Tafla is a fork of [Sonora](https://github.com/sonorahq/sonora) and builds on the work of its authors. [Sonora's original readme](docs/SONORA-README.md) is kept here. The code is licensed under [GPL-3.0](COPYING), like the original.

Tafla is not affiliated with or supported by Spotify or the authors of Sonora. It is not made for copying music or getting around protection.
