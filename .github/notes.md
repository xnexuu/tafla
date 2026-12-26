**About ninety fixes.** We went through all of Tafla looking for faults. These are the ones you may have met:

**Music**
- After a lost connection the song waits and goes on by itself, instead of falling silent for good.
- When a service is busy, Tafla tries the same song again rather than skipping it.
- Offline mode really stays offline now, and keeps your queue.
- Vocals are back in surround files.
- If Spotify's player cannot start, Tafla says why.

**Accounts and services**
- A service that is down when Tafla starts no longer costs you the account you use.
- Your own Subsonic, Jellyfin and Plex servers come back by themselves.
- The Discord status no longer shows the address of your Jellyfin server.

**Playlists, history and statistics**
- Copying playlists asks about songs it is not sure of and lists the ones left out.
- History works offline.
- Clearing the history now says that the statistics go with it.

**Updates and the phone remote**
- An update that did not start well is not installed again by itself.
- Tafla does not restart for an update while it copies a playlist.
- The phone keeps its open playlist and covers when its screen locks.

There is less work in the background, too: fewer reads from disk and fewer requests. [All changes](https://github.com/xnexuu/tafla/blob/main/CHANGELOG.md)

An installed Tafla updates itself.

| System | File |
|---|---|
| Windows 10 or 11 | `Tafla-Setup.exe` |
| macOS on Apple Silicon | `Tafla-macos.dmg` |
| Linux x86_64 | `Tafla-x86_64.AppImage` |
| Linux ARM | `Tafla-aarch64.AppImage` |
