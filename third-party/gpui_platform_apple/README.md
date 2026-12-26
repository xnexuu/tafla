# gpui_platform_apple, patched

GPUI's Metal renderer, text system and Apple services, changed to give back the memory of glyphs
no longer used. Only macOS builds it.

It comes from `crates/gpui_platform_apple` of <https://github.com/sonorahq/gpui> at revision
`863918372b0be02a0034968acaaf3ae2c1238dd0`, under Apache-2.0 (`LICENSE`, `NOTICE`). The root
`Cargo.toml` points Cargo to this folder with a `[patch]`. Every other GPUI crate but the
Direct3D 11 renderer still comes from that revision.

## What differs from upstream

- `build.rs` asks the root of this repository where GPUI's sources are, since they are not in a
  folder beside this one.
- `src/metal_renderer.rs` includes the test fixture from `third-party/gpui_renderer_d3d11`.
- `Cargo.toml` states what upstream inherits from its workspace.
- `LICENSE` is the file upstream's link points to, and `NOTICE` is upstream's.
