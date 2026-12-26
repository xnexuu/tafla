# Announcements

Tafla can show a short message from the project, for example that Spotify has an outage. The code is in `crates/state/src/announcements`.

## When Tafla asks

`GET https://tafla.pages.dev/v1/announcement` shortly after start and then every 10 minutes, with `If-None-Match` once it has an `ETag`. `Announcements::check_now` asks right away, at most once in 2 minutes. With "Show announcements" off in the settings, nothing is requested.

The request carries the user agent of the update check and nothing about the person using the app.

## What the server answers

Status 200 with a JSON object, or 304 for a matching `If-None-Match`. No announcement is `{}`. A 404 also means no announcement.

```json
{
  "id": "spotify-2026-12-24",
  "kind": "outage",
  "until": "2026-12-24T18:00:00Z",
  "provider": "spotify",
  "min_version": null,
  "max_version": null,
  "update_below": null,
  "title": { "pl": "Spotify ma awarię", "en": "Spotify is having an outage" },
  "text": {
    "pl": "Piosenki mogą się nie uruchamiać. To nie wina Tafli.",
    "en": "Songs may not start. This is not Tafla's fault."
  },
  "link": null
}
```

| Field | Meaning |
| --- | --- |
| `id` | Required. Closing the card hides this `id` for good, so use a new one for a new message. |
| `kind` | `outage` or `info`. Anything else is `info`. |
| `until` | Required, RFC 3339. An announcement that is past it is ignored. The longest meant is 7 days; the app accepts up to 8, so a slow clock does not lose one, and ignores anything further ahead. |
| `provider` | Optional. Shown only to people with a stored account of that provider, such as `spotify`. |
| `min_version`, `max_version` | Optional, inclusive, written as `1.10.0`. An unreadable one drops the announcement. |
| `update_below` | Optional, written as `1.13.0`: the lowest good version. It makes the announcement an important update, shown only to copies below it. An unreadable one drops the announcement. |
| `title` | Required, by language. The app's language, else `en`, else whatever exists. |
| `text` | Optional, by language, chosen the same way. |
| `link` | Optional. Only `https://github.com/xnexuu/tafla` and pages under it, or `https://tafla.pages.dev`, at most 300 characters. |

Unknown fields are ignored.

An announcement held back by `provider` or the versions is kept and judged again, for example after signing in. The `ETag` of an answer the app refused is not kept, so the next request gets it in full. The app adds no cache of its own.

## Important updates

An announcement with `update_below` is drawn as its own card: the heading "Zaktualizuj Taflę" from the app's own words, the announcement's `text` as the reason and one button, "Zaktualizuj teraz". The `title` and the `link` of the answer are not shown. A nightly counts as the release it is built on, so `1.13.0-nightly.20261224` is not below `1.13.0`.

The button does what the update card does and nothing else: it looks on GitHub, downloads the newest release there unless it is already downloaded, checks it against the release's `SHA256SUMS` and installs it. When GitHub cannot be reached, it installs the update that is ready. A copy from a package manager gets the usual card that leads to the release notes. Nothing in the announcement says where an update comes from, and the app never updates, restarts or stops playback because of one.

Closing the card hides it until Tafla is started again. The choice is kept in memory only, so the `id` is not added to the closed announcements.

Versions released before this card do not know the field. They read the same answer as a plain `info` announcement, so the panel also sends a `title`, a `link` to the releases page and a `max_version` just below the lowest good version, which keeps the card away from copies that are already good.

## Limits

The answer may be at most 16 KB, a title 80 characters and a text 280. Control characters and bidirectional overrides are removed and everything is drawn as plain text.

An announcement on screen stays through a failed check: no network, another status, an oversize body or broken JSON. It goes away when the server answers `{}` or 404, or when it ends.
