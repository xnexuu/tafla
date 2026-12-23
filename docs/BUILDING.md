# Building Tafla

## The app

Install [Rust](https://rustup.rs), which picks up the pinned toolchain by itself, and:

- **Windows:** Visual Studio Build Tools with the C++ tools
- **macOS:** Xcode, because the Metal shaders are compiled during the build
- **Ubuntu or Debian:**

```sh
sudo apt-get install build-essential pkg-config cmake \
  libasound2-dev libfontconfig1-dev libfreetype-dev \
  libx11-dev libxcb1-dev libxcursor-dev libxi-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libdbus-1-dev
```

Then build:

```sh
cargo build --release --locked --package sonora
```

The program is `target/release/tafla`, or `tafla.exe` on Windows.

## The packages

Each script takes the version, the built program and an output folder, and runs on the system it packages for.

| System | Command | Result |
| --- | --- | --- |
| Windows | `bash scripts/build-windows-setup.sh 1.5.0 target/release/tafla.exe dist` | `Tafla-Setup.exe` |
| macOS | `bash scripts/build-macos-dmg.sh 1.5.0 target/release/tafla dist` | `Tafla-macos.dmg` |
| Linux | `bash scripts/build-appimage.sh 1.5.0 target/release/tafla dist` | `Tafla-x86_64.AppImage` or `Tafla-aarch64.AppImage` |

Windows needs [Inno Setup](https://jrsoftware.org/isinfo.php) 6.7 or newer in the 6 series. Linux also needs `patchelf`, `file` and `desktop-file-utils`. An AppImage runs only on systems with the same or a newer glibc than the one it was built on.

The macOS app is signed ad hoc, which Apple Silicon requires before it runs a program at all. It is not notarised, so every downloaded copy has to be allowed once in System Settings.

After a change to `assets/windows/sonora.svg`, run `python scripts/generate-tafla-icons.py` to redraw the macOS and Linux icons.

## On GitHub

**check** runs on every push to `main` that changes more than documentation: formatting, clippy and the tests on Linux, Windows and macOS.

**package** runs only when started by hand under **Actions → package → Run workflow**, with a version such as `1.5.0`. It builds all four packages and one `SHA256SUMS` for them, and keeps them for three days as downloads of that run. With **Attach the files to a draft release** ticked it also puts them on the draft `v1.5.0`, and makes that draft when there is none. It refuses a release that is already published, and a tag that names another commit. Publishing the draft is always done by hand.

The updater in the app finds its package by these exact names and checks it against `SHA256SUMS`, so a release has to carry all five files.
