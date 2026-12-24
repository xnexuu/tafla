# gpui_renderer_d3d11, patched

GPUI's Direct3D 11 renderer, changed to redraw only the part of a window that changed. This
lowers the work the graphics card does. Only Windows builds it.

It comes from `crates/gpui_renderer_d3d11` of <https://github.com/sonorahq/gpui> at revision
`863918372b0be02a0034968acaaf3ae2c1238dd0`, under Apache-2.0 (`LICENSE`, `NOTICE`). The root
`Cargo.toml` points Cargo to this folder with a `[patch]`. Every other GPUI crate still comes from
that revision.

## What differs from upstream

- `src/damage.rs` (new) finds what differs from the frame before.
- `src/directx_renderer.rs`, `src/directx_atlas.rs` and `src/gpui_renderer_d3d11.rs` draw that part
  alone and keep the rest. When there is no memory to keep a frame, it is drawn whole as upstream
  does.
- `src/directx_renderer.rs` also keeps a window see-through when recovery from a lost device needs
  more than one try.
- `src/partial_redraw_tests.rs` (new) checks that such frames match frames drawn whole.
- `Cargo.toml` states what upstream inherits from its workspace.
- `src/backdrop_test_fixture.rs` is a copy of `crates/gpui/src/backdrop_test_fixture.rs`, and
  `src/directx_renderer.rs` includes it from here.
- `LICENSE` is the file upstream's link points to, and `NOTICE` is upstream's.

## Turning it off

Set `GPUI_DISABLE_PARTIAL_REDRAW=1` before starting the app, and every frame is drawn whole.

## Moving to a new GPUI revision

The `rev` of `gpui`, `gpui_platform` and this crate must be the same, or Cargo ignores the patch or
builds GPUI twice.

1. Take the change out of this folder's history as a patch against the old revision.
2. Replace `build.rs`, `src/`, `LICENSE` and `NOTICE` with those of the new revision, copy the test
   fixture again and point its `#[path]` at the copy.
3. Apply the patch, and compare `Cargo.toml` with upstream's and its workspace's.
4. Update the `rev`s and the revision in this file, then run `cargo update -p gpui` and check that
   `cargo tree -d` lists no GPUI crate.

## Tests

Cargo runs the tests of workspace members only. To run them, add this folder to `members` and take
`third-party` out of `exclude` in the root `Cargo.toml`, run
`cargo test -p gpui_renderer_d3d11`, and undo the edit. The tests draw in hidden windows.
