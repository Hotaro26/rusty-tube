<p align="center">
  <img src="assets/rustytube-logo.svg" alt="RustyTube Logo" width="110" />
</p>

<h1 align="center">RustyTube</h1>

<p align="center">
  A native desktop YouTube client built in Rust with <code>gpui-kit</code>, <code>innertube-rs</code>, and <code>libmpv</code>.
</p>

<p align="center">
  <img src="assets/preview.png" alt="RustyTube Home Feed Preview" width="100%" />
</p>

---

## Get Started

Download the latest prebuilt binary for **Linux**, **Windows**, or **macOS** from [GitHub Releases](https://github.com/Hotaro26/rusty-tube/releases/latest):

### Linux (`x86_64`)
- **Debian / Ubuntu (`.deb`)**: Download `rustytube_<version>_amd64.deb` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest) and install with:
  ```bash
  sudo apt install ./rustytube_*_amd64.deb
  ```
- **Tarball (`.tar.gz`)**:
  1. Download `rustytube-linux-x86_64.tar.gz` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest).
  2. Ensure `libmpv` (`mpv` / `libmpv2`) is installed on your system.
  3. Extract and install (or run `./youtube-gpui` directly):
     ```bash
     tar -xzf rustytube-linux-x86_64.tar.gz
     cd rustytube-linux-x86_64
     ./install.sh
     ```
  4. To uninstall later, run `./uninstall.sh` from the extracted folder (or remove `~/.local/bin/youtube-gpui`, `~/.local/share/applications/com.hotaro26.rustytube.desktop`, and the `~/.local/share/icons/hicolor/*/apps/com.hotaro26.rustytube.*` files).

### Windows (`x86_64`)
1. Download `rustytube-windows-x86_64.zip` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest).
2. Extract the archive (it already bundles `libmpv-2.dll`) and launch `youtube-gpui.exe`.

### macOS (`Intel / x86_64` — also runs on Apple Silicon via Rosetta 2)
1. Download `rustytube-macos-x86_64.zip` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest).
2. Install `mpv` via Homebrew (`brew install mpv`), unzip, and move `RustyTube.app` to `/Applications`.

## Overview

RustyTube (`youtube-gpui`) is a lightweight, hardware-accelerated desktop YouTube client written in Rust. Instead of embedding a browser engine for the UI, it renders its interface natively on the GPU using GPUI (`gpui-kit`), fetches feeds and stream metadata directly through YouTube's InnerTube API (`innertube-rs`), and decodes video and audio using `libmpv`.

## Features

- **Home Feed, Categories, and Infinite Scroll**: Loads server-provided category chips, personalized feeds when signed in, Trending fallback, and continuation-based endless scrolling with skeleton loading placeholders.
- **Quick Search (`Ctrl+K`) and Voice Search**: Global debounced live search modal accessible from anywhere, plus top-bar search and local microphone recording (`whisper-cli` / `vosk-transcriber` if installed on `PATH`).
- **Native `libmpv` Video Player**:
  - Software render-context (`bgra`) frame delivery into GPUI `RenderImage` surfaces.
  - Separate HD video and audio stream pairing (up to `2160p` / `1080p60` when available) with seek preservation on quality switches.
  - `default > app language` audio track priority and selectable audio tracks.
  - `json3` subtitle/caption parsing and live timed overlay rendering.
  - Configurable **Player UI Background** in Settings: **Solid** (theme colors, default) or **Glass**.
  - Dot-free seek and volume bars, playback speed selector, theater mode, and fullscreen mode.
- **Draggable Miniplayer**: Exiting a watch page or switching window focus while playing drops the stream into a draggable `340px` miniplayer with playback controls.
- **Account Sign-In and Notifications**: WebKit2GTK login flow that persists session cookies (`~/.config/youtube-gpui/cookies.txt`) and loads account avatars, unseen counts, and a spring-animated Notifications right sidebar.
- **Navigation and Motion**:
  - Back/forward navigation history via two-finger horizontal touchpad swipe with edge arrow indicator (`swipe_cue`), mouse navigation buttons, or `Alt+Left` / `Alt+Right`.
  - Spring-animated collapsible sidebar, notifications drawer, quick search modal, and state-change icon spring pop animations.
  - Adjustable UI scale and light/dark theme support in Settings.

## How It Works

```text
src/
├── main.rs              App bootstrap, embedded SVG asset loader, Tokio runtime, window setup
├── auth/mod.rs          WebKit2GTK login window and cookie/avatar persistence
├── youtube/mod.rs       InnerTube client (home feed, chips, continuations, search, watch streams,
│                        audio tracks, json3 captions, channel avatars, notifications)
├── player/mod.rs        libmpv FFI wrapper, render context, BGRA frame buffer, audio-add sync
└── app/
    ├── mod.rs           YouTubeApp state, navigation history, header, sidebars, settings, quick search, miniplayer
    ├── cards.rs         Logo, grid video cards, compact rows, avatars, skeleton loaders
    ├── watch.rs         Watch page layout, player viewport, controls, settings popup, metadata, comments
    └── swipe_cue.rs     Two-finger swipe tracker, edge arrow cue, and icon spring pop helper
```

### Data & Playback Pipeline

1. **API Layer (`src/youtube/mod.rs`)**: `YouTubeService` wraps `innertube-rs` (with optional persisted cookies for authenticated requests) and executes blocking/async fetches on a dedicated Tokio runtime via `cx.background_spawn`. Watch stream extraction pairs adaptive video/audio formats and selects the default or app-language audio track.
2. **Player Layer (`src/player/mod.rs`)**: `MpvPlayer` initializes `libmpv` with a custom software render context (`MPV_RENDER_API_TYPE_SW`). Video frames are rendered into an offscreen BGRA buffer, converted into `gpui::RenderImage`, and polled by the UI task. Separate audio tracks are attached on `MPV_EVENT_FILE_LOADED` via `audio-add`.
3. **UI Layer (`src/app/`)**: Built on `gpui-kit` (`1.1.0`), using `Entity<T>` reactive state, `gpui_kit::base::spring` for layout transitions, keyed window state for icon spring pops, and GPU-composited custom elements for the seek bar, volume bar, and swipe cue.

## Keyboard & Gesture Shortcuts

| Input | Action |
| :--- | :--- |
| `Ctrl+K` | Open / close Quick Search |
| `Ctrl+R` | Refresh homepage feed |
| `Esc` | Close Quick Search or exit fullscreen |
| `Alt+Left` / `Alt+Right` | Navigate back / forward |
| Two-finger horizontal swipe | Navigate back / forward with edge cue |
| `Space` / `K` | Play / Pause |
| `J` / `L` | Seek backward / forward 10s |
| `Left` / `Right` | Seek backward / forward 5s |
| `Up` / `Down` | Volume up / down 5% |
| `0`–`9` | Jump to 0%–90% of video duration |
| `M` | Toggle mute |
| `C` | Toggle captions |
| `T` | Toggle theater mode |
| `F` | Toggle fullscreen |
| `I` | Minimize to miniplayer |
| `<` / `>` | Decrease / increase playback speed |

## Prerequisites

- Rust toolchain (Edition 2024)
- `libmpv` development libraries (`mpv` / `libmpv-dev`)
- WebKit2GTK (`webkit2gtk-4.1` / `gtk3`) for in-app YouTube sign-in
- Optional: `whisper-cli` or `vosk-transcriber` on `PATH` for local voice search transcription

## Building & Running

```bash
# Run in development mode
cargo run

# Run unit tests
cargo test
```
