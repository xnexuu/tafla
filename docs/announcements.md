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
| `title` | Required, by language. The app's language, else `en`, else whatever exists. |
| `text` | Optional, by language, chosen the same way. |
| `link` | Optional. Only `https://github.com/xnexuu/tafla` and pages under it, or `https://tafla.pages.dev`, at most 300 characters. |

Unknown fields are ignored.

An announcement held back by `provider` or the versions is kept and judged again, for example after signing in. The `ETag` of an answer the app refused is not kept, so the next request gets it in full. The app adds no cache of its own.

## Limits

The answer may be at most 16 KB, a title 80 characters and a text 280. Control characters and bidirectional overrides are removed and everything is drawn as plain text.

An announcement on screen stays through a failed check: no network, another status, an oversize body or broken JSON. It goes away when the server answers `{}` or 404, or when it ends.
