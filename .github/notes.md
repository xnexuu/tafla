**Your phone is now a remote for Tafla.**

**New**
- **Phone remote**: press the phone button at the top, turn the remote on and scan the code. A page opens in your phone's browser, with nothing to install. See what plays, pause, skip, seek, change the volume, jump around the queue, and open your playlists and liked songs. It works with every service and with your own files.
- **Your picture on the account button**, or the first letter of your name when you have none.

**Good to know about the remote**
- The phone and the computer have to be on the same home network, and Tafla has to be running.
- It is off until you turn it on, and only a phone that scanned the code gets in. The connection is not encrypted, so leave it off on public Wi-Fi. [What it shares](https://github.com/xnexuu/tafla/blob/main/docs/PRIVACY.md#phone-remote)
- If the phone does not connect, let Tafla through the Windows firewall and check that Windows treats your home network as private.

**Changed**
- Tafla goes by its own name in every language and in the services it connects to. Navidrome may list it as a new player.
- The log file is now `tafla.log`.

**Fixed, from Sonora**
- Closing Tafla or the computer while Spotify renews your sign-in no longer signs you out.
- A cleared queue is not filled again by its radio or station, and Undo brings both back.
- A song with a broken file header plays instead of stopping the music.
- Apple Music songs that stopped playing after an earlier play work again.
- Artist pages list albums and singles together, newest first.

An installed Tafla updates itself.

| System | File |
|---|---|
| Windows 10 or 11 | `Tafla-Setup.exe` |
| macOS on Apple Silicon | `Tafla-macos.dmg` |
| Linux x86_64 | `Tafla-x86_64.AppImage` |
| Linux ARM | `Tafla-aarch64.AppImage` |
