<div align="center">

<a href="https://github.com/SahooShuvranshu/LiteLink">
  <img src="assets/logo.svg" alt="LiteLink Logo" width="104" height="104" />
</a>

# LiteLink

**Ultra-lightweight, native phone-to-PC ecosystem for Windows, Linux, and Android.**

A fast, low-RAM alternative to **vivo Office Kit** and **Windows Phone Link** built with **Rust**, **egui**, **Axum**, **Tokio**, and **Kotlin Jetpack Compose**.

<p>
  <a href="https://github.com/SahooShuvranshu/LiteLink/releases/latest">Releases</a> ·
  <a href="#platforms--installers">Platforms</a> ·
  <a href="#why-litelink">Benchmarks</a> ·
  <a href="#key-features">Features</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#quick-start--build">Quick Start</a>
</p>

[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org)
[![Tokio](https://img.shields.io/badge/Tokio-Async-000000?style=for-the-badge&logo=tokio&logoColor=white)](https://tokio.rs)
[![egui](https://img.shields.io/badge/egui-0.29-2563EB?style=for-the-badge)](https://www.egui.rs)
[![Kotlin](https://img.shields.io/badge/Kotlin-2.0-7F52FF?style=for-the-badge&logo=kotlin&logoColor=white)](https://kotlinlang.org)
[![Jetpack Compose](https://img.shields.io/badge/Jetpack%20Compose-M3-4285F4?style=for-the-badge&logo=jetpackcompose&logoColor=white)](https://developer.android.com/compose)
[![License: MIT](https://img.shields.io/badge/License-MIT-E07A2B?style=for-the-badge)](LICENSE)

[![Android APK CI](https://img.shields.io/github/actions/workflow/status/SahooShuvranshu/LiteLink/android-apk.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=Android%20APK)](https://github.com/SahooShuvranshu/LiteLink/actions/workflows/android-apk.yml)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/SahooShuvranshu/LiteLink/desktop-release.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=Desktop%20CI)](https://github.com/SahooShuvranshu/LiteLink/actions/workflows/desktop-release.yml)
[![Release](https://img.shields.io/github/v/release/SahooShuvranshu/LiteLink?style=for-the-badge&color=success&logo=github)](https://github.com/SahooShuvranshu/LiteLink/releases/latest)
[![Last Commit](https://img.shields.io/github/last-commit/SahooShuvranshu/LiteLink?style=for-the-badge&color=1D56C9&logo=git)](https://github.com/SahooShuvranshu/LiteLink/commits/main)

<br />

<img src="assets/banner.svg" alt="LiteLink Banner" width="100%" />

</div>

---

> [!TIP]
> **Local-first, zero bloat, zero cloud.**  
> All traffic moves directly between your phone and PC over local Wi-Fi — no Electron, no WebView2, no accounts, and no telemetry. Files stream straight between disk and socket with a **constant 64 KB buffer**.

---

## Why LiteLink?

Most phone-to-PC suites bundle Electron, Chromium, WebView2, or .NET runtimes that consume **300–800+ MB of RAM** at idle. LiteLink is compiled natively in **Rust**:

| Application | Binary Size | Idle Private RAM | File Streaming | Cloud / Account |
| :--- | :---: | :---: | :---: | :---: |
| **LiteLink (Headless)** | **`0.95 MB`** | **`1.99 MB`** | **64 KB buffer** | **None (local LAN)** |
| **LiteLink (Desktop GUI)** | **`3.99 MB`** | **`~43 MB`** | **64 KB buffer** | **None (local LAN)** |
| vivo Office Kit | ~180–300 MB | ~300–600+ MB | Buffered | vivo Account |
| Windows Phone Link | ~150+ MB | ~350–800+ MB | Buffered | Microsoft Account |

---

## Platforms & Installers

LiteLink **v1.0.6** ships **Windows**, **Linux**, and **Android** builds from one repository. Grab prebuilt installers and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/SahooShuvranshu/LiteLink/releases/latest).

| Platform | Artifacts | Native Integrations |
| :--- | :--- | :--- |
| **Windows (x64)** | `LiteLink-v1.0.6-Windows-x64-Setup.exe`, `LiteLink-v1.0.6-Windows-x64-Portable.zip`, `LiteLink-v1.0.6-Windows-x64.exe` | System tray, Windows Toasts, Bluetooth (`bthprops.cpl`), global media keys (`user32.dll`), single-instance mutex, Registry autostart, clean uninstall |
| **Linux (x64)** | `LiteLink-v1.0.6-Linux-x64-Setup.run`, `LiteLink-v1.0.6-Linux-amd64.deb`, `LiteLink-v1.0.6-Linux-x64.tar.gz` | Native Wayland clipboard (`wayland-data-control`) & X11, `notify-send`, `bluetoothctl`, `playerctl` / `pactl` / `amixer`, XDG autostart, systemd user service with headless → GUI handoff |
| **Android (8.0+)** | `LiteLink-v1.0.6-Android-arm64-v8a.apk` (recommended), `LiteLink-v1.0.6-Android-Universal.apk` | Compose Material 3 UI, ZXing QR scanner, `WifiManager.MulticastLock`, active Wi-Fi subnet scan, `NotificationListenerService`, Share Sheet streaming, cross-platform desktop discovery |

> [!NOTE]
> **Android sideloading (Google Play Protect):** Direct GitHub APKs may trigger *"Unsafe app blocked"* for newly signed keys. Verify the hash against `SHA256SUMS.txt`, then tap **More details → Install anyway** (or run `adb install LiteLink-v1.0.6-Android-arm64-v8a.apk`).

---

## Key Features

- **3 Pairing Flows:** Instant **QR code** scan (`POST /api/pair/qr`), **6-digit PIN** (`POST /api/pair/pin`), and **auto-discovery** via UDP broadcast (`:47891`) + active Wi-Fi subnet probe (`GET /api/info`) with approval prompt.
- **Cross-Platform Discovery:** Android discovers **Windows, Linux, and macOS** desktops automatically and updates saved PC IPs on DHCP changes.
- **Clean Exit & Headless Handoff:** Closing the window exits completely by default (`close_to_tray = false`). On Linux, launching the GUI while `litelink.service` (`--headless`) runs gracefully hands off the port instead of silently exiting.
- **7 Curated Themes:** Midnight Dark, Daylight Light, AMOLED Black, Ocean Blue, Nord Frost, Forest Emerald, and Sunset Ember on Desktop and Android.
- **Live Notification Mirroring:** Android notifications appear as native Windows Toasts or Linux `notify-send` alerts with two-way dismissal, per-app mute, and automatic listener rebind.
- **Two-Way Clipboard Sync:** Native Wayland/X11 + Windows clipboard sync with SHA-256 echo-loop suppression and explicit phone → PC push to avoid Android background prompts.
- **64 KB Streaming File Transfers:** Drag and drop onto the PC window, auto-send via watched `Outbox/`, or share from Android's Share Sheet with live progress bars.
- **PC Media Remote & Ring:** Control playback and system volume (`Prev`, `Play/Pause`, `Next`, `Vol-`, `Mute`, `Vol+`), plus audible **Ring Phone** / **Ring PC**.
- **SHA-256 Verified Updater:** Checks GitHub Releases over HTTPS and verifies `SHA256SUMS.txt` before allowing installation.

---

## Architecture

```mermaid
flowchart LR
    subgraph Android["Android Companion (Kotlin + Compose)"]
        A1["QR / PIN Pairing"]
        A2["LiteLinkService (Foreground WS)"]
        A3["NotificationMirrorService"]
        A4["DiscoveryClient (UDP + Subnet Probe)"]
    end

    subgraph Desktop["Windows / Linux Desktop (Rust)"]
        D1["Axum HTTP + WebSocket (:47890)"]
        D2["UDP Discovery (:47891) + Bluetooth"]
        D3["egui 7-Theme Hub + System Tray"]
        D4["64 KB Streaming Disk I/O + Outbox Watch"]
        D5["Media Keys • Ring • Clipboard • Toasts"]
    end

    A1 -->|"POST /api/pair/qr | /pin"| D1
    A4 <-->|"UDP + GET /api/info"| D2
    A2 <-->|"Persistent WS + 192-bit Token"| D1
    A3 -->|"Notifications & Dismissals"| D1
    D1 <--> D3
    D1 <--> D4
    D1 <--> D5
```

---

## Quick Start & Build

### Windows

```powershell
# Interactive Setup Wizard (shortcuts, autostart, clean uninstall)
powershell -ExecutionPolicy Bypass -File packaging\windows\install.ps1

# Uninstall cleanly
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Programs\LiteLink\install.ps1" -Uninstall

# Build from source (Rust 1.75+)
cargo test --workspace
cargo build --release -p litelink-desktop
```

### Linux (Arch / Omarchy / Debian / Ubuntu / Fedora)

```bash
# Universal installer (recommended for Arch / Omarchy / Wayland / any distro)
chmod +x LiteLink-v1.0.6-Linux-x64-Setup.run
./LiteLink-v1.0.6-Linux-x64-Setup.run

# Uninstall cleanly (stops litelink.service & background process)
~/.local/share/litelink/install.sh --uninstall
```

Build from source on Debian/Ubuntu:

```bash
sudo apt install -y build-essential pkg-config libgtk-3-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev \
  libssl-dev libdbus-1-dev libayatana-appindicator3-dev libnotify-bin

cargo build --release -p litelink-desktop
chmod +x packaging/linux/install.sh packaging/linux/build-deb.sh
./packaging/linux/install.sh

# Optional: build a .deb package
./packaging/linux/build-deb.sh 1.0.6 dist
sudo dpkg -i dist/LiteLink-v1.0.6-Linux-amd64.deb
```

### Headless Server Mode (`~2 MB` private RAM)

```bash
cargo build --release -p litelink-desktop --no-default-features
./target/release/litelink-desktop --headless
```

### Verify Checksums

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.6-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

### Android Companion App

Open `android/` in **Android Studio**, or download the signed APKs from [GitHub Releases](https://github.com/SahooShuvranshu/LiteLink/releases/latest). On **Windows**, set your Wi-Fi network profile to **Private** for reliable LAN discovery.

---

## Security

LiteLink enforces **per-device 192-bit tokens** (constant-time comparison), **rotatable QR tokens**, **rate-limited 6-digit PINs**, **filename sanitization**, **512 KB clipboard caps**, and **loopback-only** `/api/internal/show` and `/api/internal/handoff` endpoints. Traffic currently uses plain HTTP/WS — **use on trusted local Wi-Fi networks only**. See [SECURITY.md](SECURITY.md) for details.

---

## Project Structure

```text
LiteLink/
├── .github/workflows/
│   ├── android-apk.yml          # Signed Android APK release builder
│   ├── desktop-release.yml      # Windows & Linux release builder + SHA256SUMS
│   └── pages.yml                # GitHub Pages download site deployer
├── assets/                      # Unified SVG/PNG/ICO brand assets
├── site/                        # Zero-dependency GitHub Pages download site
├── crates/
│   ├── litelink-core/           # Shared protocol, config, security & sanitizer
│   └── litelink-desktop/        # Cross-platform Rust desktop app (Windows + Linux)
├── android/                     # Kotlin + Jetpack Compose companion app
├── packaging/
│   ├── windows/                 # Inno Setup 6 wizard (LiteLink.iss) & install.ps1
│   └── linux/                   # install.sh, build-deb.sh, .desktop & systemd unit
├── docs/
│   ├── ANDROID_PROTOCOL.md      # Complete wire protocol specification
│   └── ROADMAP.md               # Planned milestones
├── CHANGELOG.md
├── CODE_OF_CONDUCT.md
├── CONTRIBUTING.md
├── LICENSE                      # MIT License
└── SECURITY.md
```

---

## Credits & License

Originally created by [Pruthiraj Lenka](https://github.com/Pruthiraj2007) ([`Pruthiraj2007/LiteLink`](https://github.com/Pruthiraj2007/LiteLink)). Maintained in this fork by [Shuvransu Sekhar Sahoo](https://github.com/SahooShuvranshu).

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

<div align="center">
  <a href="LICENSE">MIT License</a> ·
  <a href="CODE_OF_CONDUCT.md">Code of Conduct</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="SECURITY.md">Security Policy</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://github.com/SahooShuvranshu/LiteLink/releases">Releases</a>
</div>
