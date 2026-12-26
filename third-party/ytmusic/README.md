# ytmusic, patched

The YouTube Music client Tafla uses, with a few defects fixed that cannot be reached from outside
the crate.

It comes from <https://github.com/sonorahq/ytmusic-rs> at revision
`f6257099c282ee1f83a2bc8197fd2ceb97126e8e`, under GPL-3.0-or-later (`COPYING`). The root
`Cargo.toml` points Cargo to this folder with a `[patch]`. `examples/` is left out.

## What differs from upstream

- `src/library.rs` keeps no "this video has no song" for a search that failed, which it wrote to
  disk for good. Once the network answers nothing, or after three failures,
  the rest of the list is not searched for.
- `src/client.rs` reads the account's data sync id again a minute after a reading that failed,
  rather than never.
- `src/client.rs` hands the cookies it stores to a `CookieFile` rather than to a path. The app can
  then refuse those of an account that has signed out, and hand back what another client stored.
- `src/client.rs` keeps the status of a refused request in the error, as `Refused`, and reads an
  answer in `read_answer`, which the app's own tests can call.

## Moving to a new revision

1. Take the change out of this folder's history as a patch against the old revision.
2. Replace `Cargo.toml`, `COPYING`, `assets/` and `src/` with those of the new revision and apply
   the patch.
3. Update the `rev` in the root `Cargo.toml` and the revision in this file, then run
   `cargo update -p ytmusic`.

Once upstream has the fixes, drop the `[patch]` and this folder.

## Tests

Cargo runs the tests of workspace members only. To run them, add this folder to `members` and take
`third-party` out of `exclude` in the root `Cargo.toml`, run `cargo test -p ytmusic`, and undo the
edit. They connect to `127.0.0.1` alone.
