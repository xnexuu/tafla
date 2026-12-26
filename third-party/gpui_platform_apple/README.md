# gpui_platform_apple, patched

GPUI's Metal renderer, text system and Apple services, changed to give back the memory of glyphs
no longer used. Only macOS builds it.

It comes from `crates/gpui_platform_apple` of <https://github.com/sonorahq/gpui> at revision
`863918372b0be02a0034968acaaf3ae2c1238dd0`, under Apache-2.0 (`LICENSE`, `NOTICE`). The root
`Cargo.toml` points Cargo to this folder with a `[patch]`.

## What differs from upstream

- `src/metal_atlas.rs` gives back the memory of glyphs no frame uses any more once glyphs and icons
  take over 48 MB, the way `third-party/gpui_renderer_d3d11` does on Windows. Its `README.md` tells
  how. Both build the same `glyphs.rs`, which lives there and decides when.
- `src/metal_renderer.rs` drops the old glyphs with every frame, and three seconds after the last
  one in a window at rest.
- `src/retired_glyph_tests.rs` (new) checks that frames look the same meanwhile.
- `src/gpui_platform_apple.rs` names the two files and hands `on_crowded_glyphs` and `renew_glyphs`
  to the app.
- `build.rs` asks the root of this repository where GPUI's sources are, since they are not in a
  folder beside this one.
- `src/metal_renderer.rs` includes the test fixture from `third-party/gpui_renderer_d3d11`.
- `Cargo.toml` states what upstream inherits from its workspace.
- `LICENSE` is the file upstream's link points to, and `NOTICE` is upstream's.

## Moving to a new GPUI revision

The `rev` of `gpui`, `gpui_platform` and this crate must be the same, or Cargo ignores the patch or
builds GPUI twice.

1. Take the change out of this folder's history as a patch against the old revision.
2. Replace `build.rs`, `src/`, `LICENSE` and `NOTICE` with those of the new revision.
3. Apply the patch, and compare `Cargo.toml` with upstream's and its workspace's.
4. Update the `rev`s and the revision in this file, then run `cargo update -p gpui` and check that
   `cargo tree -d --target aarch64-apple-darwin` lists no GPUI crate.

## Tests

On a Mac, copy the root `Cargo.lock` into this folder, run `cargo test` here and delete the copy.
Without a Metal device the drawing tests are skipped. The tests of the text system need the
`font-kit` feature and fonts that only GPUI's repository has.
