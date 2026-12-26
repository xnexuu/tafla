# gpui_renderer_wgpu, patched

GPUI's wgpu renderer, changed to give back the memory of glyphs no longer used. Only Linux builds it.

It comes from `crates/gpui_renderer_wgpu` of <https://github.com/sonorahq/gpui> at revision
`863918372b0be02a0034968acaaf3ae2c1238dd0`, under Apache-2.0 (`LICENSE`, `NOTICE`). The root
`Cargo.toml` points Cargo to this folder with a `[patch]`, next to the one for
`gpui_renderer_d3d11`.

## What differs from upstream

- `src/glyphs.rs` (new) and `src/wgpu_atlas.rs` give back the memory of glyphs no frame uses any
  more once the glyphs and icons of a window take over 48 MB. Upstream keeps every glyph until the
  window's scale changes, and animated text such as lyrics asks for new sizes and places without
  end. The app is told through `on_crowded_glyphs`, draws its windows anew and calls `renew_glyphs`.
  From that frame on every glyph goes to new textures. The old ones stay three seconds longer, for
  surfaces that fade out and are painted from earlier frames, and are then dropped between two
  frames. Without the callback nothing is dropped. This is what `gpui_renderer_d3d11` does on
  Windows, and `src/glyphs.rs` is the same but for its clock.
- `src/wgpu_renderer.rs` drops them before it draws a frame, and in `release_idle_targets` once a
  window rests.
- `src/glyph_tests.rs` (new) checks that text looks the same while glyphs are dropped.
- `Cargo.toml` states what upstream inherits from its workspace. The benchmark and what only tests
  need are left out.
- `LICENSE` is the file upstream's link points to, and `NOTICE` is upstream's.

## Moving to a new GPUI revision

The `rev` of `gpui`, `gpui_platform` and this crate must be the same, or Cargo ignores the patch or
builds GPUI twice.

1. Take the change out of this folder's history as a patch against the old revision.
2. Replace `src/`, `LICENSE` and `NOTICE` with those of the new revision.
3. Apply the patch, and compare `Cargo.toml` with upstream's and its workspace's.
4. Update the `rev`s and the revision in this file, then run `cargo update -p gpui` and check that
   `cargo tree -d` lists no GPUI crate.

## Tests

The tests read fonts and a fixture of other GPUI crates, so they run in a checkout of the revision
above, on Linux with a Vulkan driver such as lavapipe. Copy `src/` over its
`crates/gpui_renderer_wgpu/src` and run `cargo test -p gpui_renderer_wgpu` there.
