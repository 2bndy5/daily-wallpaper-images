# Daily Wallpaper Images

Browse and set wallpapers from daily Bing and NASA feeds, plus Windows
Spotlight images.

The application is written in Rust with a Dioxus desktop frontend. Image
metadata, downloads, cache management, notifications, settings, and wallpaper
integration all run in the same process.

## Platform support

| Platform | Status |
| --- | --- |
| Linux | Supported; tested on Ubuntu 24.04 with GNOME |
| Windows | Supported; the wallpaper is applied across desktop monitors |
| macOS | Packages build in CI and require runtime verification |
| Android/iOS | Not supported |

Programmatic wallpaper support depends on the desktop environment. See the
platform support in the [`wallpaper.rs`](https://github.com/2bndy5/wallpaper.rs)
submodule for Linux-specific limitations.

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install)
- Platform webview build prerequisites:
  - Linux: WebKitGTK 4.1, GTK 3, Ayatana AppIndicator, and librsvg development
    packages
  - Windows and macOS: the standard platform development toolchain

The repository includes the wallpaper integration as a git submodule.

## Run from source

```shell
git clone --recurse-submodules https://github.com/2bndy5/daily-wallpaper-images.git
cd daily-wallpaper-images
cargo run -p daily-wallpaper-images-desktop
```

## Build and test

```shell
cargo fmt --all -- --check
cargo test --package hub --package daily-wallpaper-images-desktop
cargo clippy --all-targets --package hub --package daily-wallpaper-images-desktop -- -D warnings
cargo build --release
```

## Package

Install [Dioxus CLI](https://dioxuslabs.com/) 0.7.12, then bundle for the
current host:

```shell
dx bundle --release \
  --package daily-wallpaper-images-desktop \
  --package-types appimage,deb,rpm \
  --out-dir dist/native
```

Use `msi,nsis` on Windows or `macos,dmg` on macOS. CI also creates a zip archive
for each platform.

The application cache is stored in the platform cache directory under
`Daily-Wallpaper-Images`.

## Architecture

- `native/desktop`: Dioxus shell, image viewer, notification UI, and secure
  local-cache protocol
- `native/hub`: image services, actor-based background work, cache, settings,
  notifications, and wallpaper integration
- `native/wallpaper`: platform-specific wallpaper client submodule
