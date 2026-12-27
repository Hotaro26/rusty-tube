<p align="center">
  <img src="assets/rustytube-app-icon.svg" width="180" height="180" alt="RustyTube Logo" />
</p>

<h1 align="center">RustyTube</h1>

<p align="center">
  <strong>Native GPU-Accelerated Desktop YouTube Client in Rust</strong>
</p>

<p align="center">
  <a href="https://github.com/Hotaro26/rusty-tube/releases"><img src="https://img.shields.io/github/v/release/Hotaro26/rusty-tube?color=E55B2B&style=flat-square" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20%7C%20macOS-222222?style=flat-square" alt="Platforms" />
  <img src="https://img.shields.io/badge/Rust-Edition%202024-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust Edition 2024" />
  <img src="https://img.shields.io/badge/UI-gpui--kit-4285F4?style=flat-square" alt="gpui-kit" />
  <img src="https://img.shields.io/badge/Player-libmpv-8E44AD?style=flat-square" alt="libmpv" />
</p>

<p align="center">
  <a href="#preview">Preview</a> &bull;
  <a href="#architecture">Architecture</a> &bull;
  <a href="#core-capabilities">Capabilities</a> &bull;
  <a href="#get-started">Get Started</a> &bull;
  <a href="#keyboard--gesture-shortcuts">Shortcuts</a> &bull;
  <a href="#technical-specifications">Specifications</a> &bull;
  <a href="#acknowledgments">Acknowledgments</a>
</p>

---

**RustyTube** (`youtube-gpui`) is a lightweight, native desktop YouTube client built in Rust. Instead of embedding a heavy web browser for the interface, RustyTube renders its entire UI on the GPU with **GPUI** (`gpui-kit`), communicates directly with YouTube's **InnerTube API** (`innertube-rs`), and decodes video, audio, and live HLS streams via **`libmpv`**.

> [!IMPORTANT]
> **Built for native desktop speed and zero browser bloat.**
> Every feed card, player control, spring transition, and custom overlay is rendered directly in Rust without Electron or CEF.

---

## Preview

<p align="center">
  <img src="assets/preview.gif" alt="RustyTube App Preview" width="100%" />
</p>

---

## Get Started

### Quick Interactive Installer (Install / Update / Uninstall)

Paste into your terminal to interactively install, update, or uninstall RustyTube:

* **Linux & macOS (`bash` / `zsh`)**:
  ```bash
  bash -c "$(curl -sSL https://raw.githubusercontent.com/Hotaro26/rusty-tube/main/packaging/rustytube.sh)"
  ```

* **Windows (`PowerShell`)**:
  ```powershell
  irm https://raw.githubusercontent.com/Hotaro26/rusty-tube/main/packaging/rustytube.ps1 | iex
  ```

Or download the latest prebuilt binary manually for **Linux**, **Windows**, or **macOS** from [GitHub Releases](https://github.com/Hotaro26/rusty-tube/releases/latest).

<details open>
<summary><b>Linux (Ubuntu / Debian <code>.deb</code> &amp; Portable <code>.tar.gz</code>)</b></summary>
<br />

* **Debian / Ubuntu (`.deb`)**:
  Download `rustytube_<version>_amd64.deb` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest) and install:
  ```bash
  sudo apt install ./rustytube_*_amd64.deb
  ```

* **Portable Tarball (`.tar.gz`)**:
  1. Download `rustytube-linux-x86_64.tar.gz` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest).
  2. Extract and run `./install.sh` (checks for `libmpv` / runtime dependencies, installs them if missing, and installs RustyTube to `~/.local`):
     ```bash
     tar -xzf rustytube-linux-x86_64.tar.gz
     cd rustytube-linux-x86_64
     ./install.sh
     ```
  3. To uninstall later, run `./uninstall.sh` from the extracted folder.

</details>

<details>
<summary><b>Windows (<code>x86_64</code> <code>.zip</code>)</b></summary>
<br />

1. Download `rustytube-windows-x86_64.zip` from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest).
2. Extract the archive (it bundles `libmpv-2.dll` alongside `youtube-gpui.exe`).
3. Double-click `install.bat` (or run `.\install.ps1` in PowerShell) to check the VC++ Redistributable, install RustyTube to `%LOCALAPPDATA%\RustyTube`, and create Start Menu & Desktop shortcuts — or launch `youtube-gpui.exe` directly.
4. To uninstall later, double-click `uninstall.bat` (or run `.\uninstall.ps1`).

</details>

<details>
<summary><b>macOS (<code>arm64</code> Apple Silicon &amp; <code>x86_64</code> Intel <code>.zip</code>)</b></summary>
<br />

1. Download `rustytube-macos-arm64.zip` (Apple Silicon) or `rustytube-macos-x86_64.zip` (Intel) from the [latest release](https://github.com/Hotaro26/rusty-tube/releases/latest) and unzip it.
2. Run `./install.sh` inside the extracted folder (verifies `libmpv` &amp; `yt-dlp`, clears macOS Gatekeeper quarantine, and installs `RustyTube.app` to `/Applications`):
   ```bash
   cd rustytube-macos-*
   ./install.sh
   ```
3. To uninstall later, run `./uninstall.sh` from the extracted folder.

</details>

<details>
<summary><b>Building from Source</b></summary>
<br />

**Prerequisites**:
* Rust toolchain (Edition 2024)
* `libmpv` development libraries (`mpv` / `libmpv-dev`)
* WebKit2GTK (`webkit2gtk-4.1` / `gtk3`) for in-app YouTube sign-in
* Optional: `whisper-cli` or `vosk-transcriber` on `PATH` for voice search

```bash
# Run in development mode
cargo run

# Run unit tests
cargo test
```

</details>

---

## Architecture

RustyTube separates API resolution, hardware/software media decoding, and GPU UI rendering across four focused modules:

| Layer | Module | Mechanism | Responsibilities |
| :---: | :--- | :--- | :--- |
| **1** | **InnerTube Service** | `src/youtube/mod.rs` | &bull; Authenticated & anonymous InnerTube sessions<br />&bull; Home feeds, search, channels, playlists, watch streams, captions |
| **2** | **Media Engine** | `src/player/mod.rs` | &bull; `libmpv` software render context (`bgra` &rarr; `RenderImage`)<br />&bull; Local byte-range HTTP proxy, HLS live playback, audio-sync gating |
| **3** | **Auth & Persistence** | `src/auth/mod.rs` | &bull; WebKit2GTK YouTube sign-in & multi-account switching<br />&bull; Cookie, cached avatar, settings, and download metadata storage |
| **4** | **GPUI Interface** | `src/app/` | &bull; Reactive `YouTubeApp` state, watch layout, downloads manager<br />&bull; Spring animations, quick search, miniplayer, swipe navigation |

```text
src/
├── main.rs              App bootstrap, embedded SVG asset loader, Tokio runtime, window setup
├── auth/mod.rs          WebKit2GTK sign-in flow, multi-account store, cookie & avatar cache
├── youtube/mod.rs       InnerTube client (home, channels, playlists, streams, HLS live, captions)
├── player/mod.rs        libmpv FFI wrapper, render context, BGRA frame buffer, local HTTP proxy
└── app/
    ├── mod.rs           YouTubeApp state, navigation history, sidebars, channels, settings, miniplayer
    ├── cards.rs         Logo, grid video cards, compact rows, avatars, LIVE badges, skeleton loaders
    ├── watch.rs         Watch page, player viewport, controls, YouTube loading ring, metadata, comments
    ├── downloads.rs     Download modal, pause/resume downloader, local media library & playback
    └── swipe_cue.rs     Two-finger swipe tracker, edge arrow cue, and icon spring pop helper
```

---

## Core Capabilities

### 1. Personalized Feeds, Channels & Infinite Scroll
* **Fresh Randomized Home Feed**: Fetches fresh recommendations and continuation pages from your logged-in YouTube account on launch and refresh (`Ctrl+R`), with server-provided category chips and endless scrolling.
* **YouTube-Style Channel Pages**: Clicking any channel avatar on the home feed or watch page opens its dedicated Channel screen featuring its banner, avatar, handle, subscriber/video counts, expandable description, Subscribe toggle, and infinite-scroll Videos grid.
* **Playlists & History**: Browse your logged-in account playlists with cached thumbnails, save or create playlists directly from the Watch bar or right-click context menu, and revisit session watch history.

### 2. Native `libmpv` Player & Live Stream Support
* **Fast-Start Stream Playback**: Resolves playable streams immediately while metadata, comments, and Up Next load in parallel, rendering live video frames as soon as they decode.
* **Audio-Sync Protection**: Keeps audio muted until decoded video frames and healthy buffer-ahead are ready, preventing audio from playing ahead of buffered video or during seeks.
* **HLS Live Streams & `LIVE` Indicators**: Resolves `.m3u8` HLS manifests for active live broadcasts (`IOS` / `VISIONOS` / `WEB` fallback) and displays red `LIVE` badges on Home Feed, Up Next, and player controls.
* **Quality, Speed, Audio & Subtitles**: Selectable resolutions (with adaptive Auto quality cooldown), `default > app language` audio track selection, playback speed controls, live `json3` captions with customizable font size/background/position, theater mode, and fullscreen.

### 3. Downloads & Offline Library
* **Quality & Track Selection**: Download videos with selectable video quality, audio track, and optional subtitle inclusion.
* **Pause / Resume & Persistent Queue**: Pause ongoing downloads, resume them across app restarts, track active download counts via the sidebar badge, and play or delete downloaded media right from the Downloads screen.

### 4. Draggable & Resizable Miniplayer
* **Seamless Continuity**: Navigating away from a playing video drops it into a floating, resizable miniplayer with play/pause, seek, expand, and close controls.
* **Edge Snapping**: Releasing a drag smoothly snaps the miniplayer to the nearest horizontal edge so it stays out of the center.

### 5. Search, Voice Input & Motion Polish
* **Quick Search (`Ctrl+K`)**: Debounced live search modal accessible from anywhere, with configurable Solid, Translucent, or Blurred appearance.
* **Local Voice Search**: Optional microphone recording with local speech transcription (`whisper-cli` / `vosk-transcriber` on `PATH`).
* **Spring Animations & Gestures**: Smooth collapsible sidebar (with **Attached** left-edge or **Detached** centered style), notifications drawer, two-finger touchpad back/forward swipe with edge cue, and adjustable UI scale.

> [!TIP]
> **Power User Navigation:** Use `Ctrl+K` from any screen to jump straight to a video via Quick Search, or `Ctrl+R` to refresh your homepage recommendations with unseen videos prioritized at the top.

---

## Keyboard & Gesture Shortcuts

| Input | Action |
| :--- | :--- |
| `Ctrl+K` | Open / close Quick Search |
| `Ctrl+R` | Refresh homepage feed |
| `Esc` | Close Quick Search, modals, or exit fullscreen |
| `Alt+Left` / `Alt+Right` | Navigate back / forward |
| Two-finger horizontal swipe | Navigate back / forward with edge cue |
| `Space` / `K` | Play / Pause |
| `J` / `L` | Seek backward / forward 10s |
| `Left` / `Right` | Seek backward / forward 5s |
| `Up` / `Down` | Volume up / down 5% |
| `0`&ndash;`9` | Jump to 0%&ndash;90% of video duration |
| `M` | Toggle mute |
| `C` | Toggle captions |
| `T` | Toggle theater mode |
| `F` | Toggle fullscreen |
| `I` | Minimize to / expand from miniplayer |
| `<` / `>` | Decrease / increase playback speed |

---

## Technical Specifications

| Category | Technology | Details |
| :--- | :--- | :--- |
| **Language & Concurrency** | Rust (Edition 2024) & Tokio | Dedicated async runtime, `cx.background_spawn`, lock-free playback epochs |
| **UI Framework** | `gpui` & `gpui-kit` | GPU-composited desktop UI, spring physics, custom canvas elements |
| **YouTube API** | `innertube-rs` (`0.14.1`) | Direct InnerTube browse, next, search, channel, playlist, and stream resolution |
| **Media Playback** | `libmpv` (`libmpv-sys`) | Software BGRA render context, HLS live manifests, `audio-add` synchronization |
| **Authentication** | WebKit2GTK | In-app cookie capture, multi-account switching, local avatar caching |
| **Distribution** | GitHub Actions | Automated `.deb`, `.tar.gz`, Windows `.zip`, and macOS `.app` `.zip` releases |

---

## Acknowledgments

* **gpui-kit & GPUI** &mdash; Native GPU UI framework &amp; component library
* **Sonora (`sonorahq/gpui`)** &mdash; Backdrop blur shader, swipe cue &amp; motion design
* **innertube-rs** &mdash; YouTube InnerTube API &amp; stream extraction
* **libmpv &amp; FFmpeg** &mdash; Hardware video/audio decoding &amp; stream muxing
* **whisper-rs &amp; whisper.cpp** &mdash; Offline on-device voice search transcription
* **Raihana** &mdash; Testing RustyTube on macOS and reporting bugs

---

## Donate

You can support RustyTube development through [buy me a coffee](https://buymeacoffee.com/oi.hotaro)

<a href="https://buymeacoffee.com/oi.hotaro">
  <img src="https://github.com/user-attachments/assets/f62638ee-9ad9-42c6-b275-a620b4cabe25" width="128" />
</a>

<!--
## Star History

<p align="center">
  <a href="https://www.star-history.com/?repos=hotaro26%2Frusty-tube&type=date&legend=top-left">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=hotaro26/rusty-tube&type=date&theme=dark&legend=top-left" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=hotaro26/rusty-tube&type=date&legend=top-left" />
      <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=hotaro26/rusty-tube&type=date&legend=top-left" />
    </picture>
  </a>
</p>
-->
