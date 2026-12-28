<div align="center">

<a href="https://github.com/Pruthiraj2007/LiteLink">
  <img src="assets/logo.svg" alt="LiteLink Logo" width="104" height="104" />
</a>

# LiteLink

**Ultra-Lightweight, Native Phone-to-PC Ecosystem for Windows, Linux & Android.**

A fast, low-RAM alternative to **vivo Office Kit** and **Windows Phone Link** built with **Rust**, **egui**, **Axum**, **Tokio**, and **Kotlin Jetpack Compose**.

<p>
  <a href="https://pruthiraj2007.github.io/LiteLink/">🌐 Download Site</a> •
  <a href="https://github.com/Pruthiraj2007/LiteLink/releases/latest">📦 GitHub Releases</a> •
  <a href="#-platforms--installers">💻 Platforms</a> •
  <a href="#-why-litelink">⚡ Benchmarks</a> •
  <a href="#-key-capabilities">✨ Features</a> •
  <a href="#-architecture">⚙️ Architecture</a> •
  <a href="#-quick-start--build">🚀 Quick Start</a>
</p>

<!-- Core Tech Stack -->
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org)
[![Tokio](https://img.shields.io/badge/Tokio-Async-000000?style=for-the-badge&logo=tokio&logoColor=white)](https://tokio.rs)
[![egui](https://img.shields.io/badge/egui-0.29-2563EB?style=for-the-badge)](https://www.egui.rs)
[![Kotlin](https://img.shields.io/badge/Kotlin-2.0-7F52FF?style=for-the-badge&logo=kotlin&logoColor=white)](https://kotlinlang.org)
[![Jetpack Compose](https://img.shields.io/badge/Jetpack%20Compose-M3-4285F4?style=for-the-badge&logo=jetpackcompose&logoColor=white)](https://developer.android.com/compose)
[![Linux & Windows](https://img.shields.io/badge/OS-Windows%20%7C%20Linux%20%7C%20Android-1D56C9?style=for-the-badge)](#platforms--installers)

<!-- Project Health & Release Metadata -->
[![Android APK CI](https://img.shields.io/github/actions/workflow/status/Pruthiraj2007/LiteLink/android-apk.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=Android%20APK)](https://github.com/Pruthiraj2007/LiteLink/actions/workflows/android-apk.yml)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/Pruthiraj2007/LiteLink/desktop-release.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=Desktop%20CI)](https://github.com/Pruthiraj2007/LiteLink/actions/workflows/desktop-release.yml)
[![Release](https://img.shields.io/github/v/release/Pruthiraj2007/LiteLink?style=for-the-badge&color=success&logo=github)](https://github.com/Pruthiraj2007/LiteLink/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-E07A2B?style=for-the-badge)](LICENSE)
[![Last Commit](https://img.shields.io/github/last-commit/Pruthiraj2007/LiteLink?style=for-the-badge&color=1D56C9&logo=git)](https://github.com/Pruthiraj2007/LiteLink/commits/main)

<br />

<img src="assets/banner.svg" alt="LiteLink Banner" width="100%" />

</div>

---

> [!TIP]
> **Own Your Ecosystem — Zero Bloat, Zero Cloud, Zero Telemetry**  
> Everything flows directly between your phone and PC over your local Wi-Fi network. No Electron, no WebView2, no accounts, no cloud relay. Files stream straight between disk and network with a **constant 64 KB buffer** — even multi-gigabyte movies barely move the RAM meter.

---

## ⚡ Why LiteLink?

Most phone-to-PC suites ship heavy Electron/Chromium/WebView2 or .NET runtimes that quietly chew through **300–800+ MB of RAM** in the background. LiteLink is written natively in **Rust** from the ground up:

| App | Binary Size | Idle Private RAM | File Streaming | Cloud / Account |
| :--- | :---: | :---: | :---: | :---: |
| **LiteLink (Headless)** | **`0.95 MB`** | **`1.99 MB`** | **64 KB buffer** | **None (Local LAN)** |
| **LiteLink (Desktop GUI)** | **`3.99 MB`** | **`~43 MB`** | **64 KB buffer** | **None (Local LAN)** |
| vivo Office Kit | ~180–300 MB | ~300–600+ MB | Buffered | vivo Account |
| Windows Phone Link | ~150+ MB | ~350–800+ MB | Buffered | Microsoft Account |

---

## 💻 Platforms & Installers

LiteLink **v0.5.0** ships first-class **Windows**, **Linux**, and **Android** builds from a single unified repository. Download ready-to-use installers from the [LiteLink Download Site](https://pruthiraj2007.github.io/LiteLink/) or [GitHub Releases](https://github.com/Pruthiraj2007/LiteLink/releases/latest) (all releases include `SHA256SUMS.txt`).

| Platform | Package / Installer | Native Integrations |
| :--- | :--- | :--- |
| **Windows (x64)** | Inno Setup 6 GUI Wizard (`LiteLink-v0.5.0-Windows-x64-Setup.exe`), Portable `.zip` (`LiteLink-v0.5.0-Windows-x64-Portable.zip`), Interactive PowerShell Wizard (`install.ps1`) | System tray, native Windows Toasts, Bluetooth (`bthprops.cpl`), global media keys (`user32.dll`), single-instance mutex, Registry autostart |
| **Linux (x64)** | Universal Setup Wizard (`LiteLink-v0.5.0-Linux-x64-Setup.run`), Debian/Ubuntu `.deb` (`litelink_0.5.0_amd64.deb`), Portable `.tar.gz` (`LiteLink-v0.5.0-Linux-x64.tar.gz`), systemd user service | `notify-send`, `bluetoothctl`, `playerctl` / `pactl` / `amixer`, XDG autostart, desktop entry, flock single-instance. **Arch / Omarchy & Wayland:** use `Setup.run` or `.tar.gz`. |
| **Android (8.0+)** | Native Kotlin + Jetpack Compose signed APKs: `LiteLink-Android-arm64-v8a.apk` (recommended) & `LiteLink-Android-Universal.apk` | Offline ZXing QR scanner, `WifiManager.MulticastLock`, active Wi-Fi subnet scan, `NotificationListenerService`, Share Sheet streaming, Foreground sync |

> [!NOTE]
> **Android sideloading (Google Play Protect):** Because LiteLink APKs are downloaded directly from GitHub Releases, Play Protect may show an *"Unsafe app blocked"* warning for newly signed APKs. Verify the hash with `SHA256SUMS.txt`, then tap **More details → Install anyway** (or run `adb install LiteLink-Android-arm64-v8a.apk`).

---

## ✨ Key Capabilities

- **⚡ Instant Pairing (3 ways):** Scan the razor-sharp PC **QR code** from your phone, approve a matching **6-digit Pair PIN**, or auto-discover via **UDP / active Wi-Fi subnet scan** & **Bluetooth**.
- **🎨 Stitch Dark & Light Themes:** Warm Cobalt + Warm Amber design system with live theme toggle on both Desktop and Android.
- **🔔 Live Notification Mirroring:** Android notifications pop up as native Windows Toasts / Linux `notify-send` alerts with **two-way dismissal** and **per-app mute**.
- **📋 Two-Way Clipboard Sync:** Seamless background clipboard sharing with SHA-256 echo-loop suppression.
- **📁 64 KB Streaming File Transfers:** Drag & drop onto the PC window, auto-sync via watched **`Outbox/`** folder, or send from Android's **Share Sheet** — with **live upload & download progress bars** (`%` + `X MB / Y MB`) on **both** devices.
- **🎵 PC Media Remote:** Control **Spotify, YouTube, Chrome, VLC, and system volume** straight from your phone (`Prev`, `Play/Pause`, `Next`, `Vol-`, `Mute`, `Vol+`).
- **📣 Ring Phone & Ring PC:** Find either device instantly with an audible alert chime and visual toast.
- **🔄 SHA-256 Verified Updater:** In-app update check with GitHub Releases integration and SHA-256 integrity verification.
- **🔒 Single-Instance & System Tray:** Minimizes cleanly to the tray; relaunching focuses the existing window instead of spawning duplicates.

---

## ⚙️ Architecture

```mermaid
flowchart LR
    subgraph Android["Android Companion (Kotlin + Compose)"]
        A1["QR Scanner (ZXing)"]
        A2["LiteLinkService (Foreground WS)"]
        A3["NotificationMirrorService"]
        A4["DiscoveryClient (MulticastLock + Subnet Probe)"]
    end

    subgraph Desktop["Windows / Linux Desktop (Rust)"]
        D1["Axum HTTP + WebSocket (:47890)"]
        D2["UDP Discovery (:47891) + Bluetooth"]
        D3["egui Dark/Light Hub + System Tray"]
        D4["64 KB Streaming Disk I/O + Outbox Watch"]
        D5["Media Keys • Ring • Clipboard • Toasts"]
    end

    A1 -->|"POST /api/pair/qr"| D1
    A4 <-->|"UDP + GET /api/info"| D2
    A2 <-->|"Persistent WS + 192-bit Token"| D1
    A3 -->|"Notifications & Dismissals"| D1
    D1 <--> D3
    D1 <--> D4
    D1 <--> D5
```

---

## 🚀 Quick Start & Build

### Windows

```powershell
# Run the interactive Setup Wizard (shortcuts, autostart, clean uninstall)
powershell -ExecutionPolicy Bypass -File packaging\windows\install.ps1

# Or build from source (Rust 1.75+)
cargo test --workspace
cargo build --release -p litelink-desktop
```

### Linux (Debian / Ubuntu / Fedora / Arch / Omarchy)

```bash
# Universal prebuilt installer (recommended for Arch / Omarchy / Wayland / any distro)
chmod +x LiteLink-v0.5.0-Linux-x64-Setup.run
./LiteLink-v0.5.0-Linux-x64-Setup.run

# Or install build dependencies (Debian/Ubuntu) and build from source
sudo apt install -y build-essential pkg-config libgtk-3-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev \
  libssl-dev libdbus-1-dev libayatana-appindicator3-dev libnotify-bin

cargo build --release -p litelink-desktop
chmod +x packaging/linux/install.sh packaging/linux/build-deb.sh
./packaging/linux/install.sh

# Or build a .deb package
./packaging/linux/build-deb.sh 0.5.0 dist
sudo dpkg -i dist/litelink_0.5.0_amd64.deb
```

### Verify Checksums

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

### Headless Server Mode (lowest RAM: `~2 MB` private)

```bash
cargo build --release -p litelink-desktop --no-default-features
./target/release/litelink-desktop --headless
```

### Android Companion App

Open `android/` in **Android Studio**, or download `LiteLink-Android-arm64-v8a.apk` / `LiteLink-Android-Universal.apk` from [GitHub Releases](https://github.com/Pruthiraj2007/LiteLink/releases/latest). On **Windows**, switch your Wi-Fi network profile from **Public → Private** for best LAN discovery.

---

## 🔐 Security

LiteLink enforces **per-device 192-bit tokens** (constant-time verified), **rotatable QR tokens**, **path-traversal filename sanitization**, **bounded 512 KB clipboard caps**, and a **loopback-only** window-focus endpoint. Traffic currently uses plain HTTP/WS — **use on trusted local Wi-Fi networks only**. See [SECURITY.md](SECURITY.md) for the full policy and planned TLS pinning.

---

## 📁 Project Structure

```text
LiteLink/
├── .github/workflows/
│   ├── android-apk.yml          # Automated Kotlin APK builder
│   ├── desktop-release.yml      # Multi-OS Windows & Linux installer builder
│   └── pages.yml                # GitHub Pages landing site deployer
├── assets/
│   ├── logo.svg                 # Vector brand mark (Warm Cobalt + Amber)
│   ├── banner.svg               # README hero banner
│   ├── logo-256.png / logo-512.png
│   └── icon.ico                 # Multi-size Windows icon (16..256px)
├── site/                        # Zero-dependency GitHub Pages download site
├── crates/
│   ├── litelink-core/           # Shared protocol, config, security & sanitizer
│   └── litelink-desktop/        # Cross-platform Rust desktop app (Windows + Linux)
├── android/                     # Kotlin + Jetpack Compose companion app
├── packaging/
│   ├── windows/                 # Inno Setup 6 wizard (LiteLink.iss) & install.ps1
│   └── linux/                   # install.sh wizard, build-deb.sh, .desktop & systemd
├── docs/
│   ├── ANDROID_PROTOCOL.md      # Complete wire protocol specification
│   └── ROADMAP.md               # Future milestones (TLS pinning, scrcpy mirroring)
├── CHANGELOG.md
├── CODE_OF_CONDUCT.md
├── CONTRIBUTING.md
├── LICENSE                      # MIT License
└── SECURITY.md
```

---

## 🤝 Contributing & License

Contributions are warmly welcomed! Read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md) before opening a pull request.

<div align="center">
  <p><strong>Built by <a href="https://github.com/Pruthiraj2007">Pruthiraj Lenka</a></strong></p>
  <p>
    <a href="LICENSE">MIT License</a> •
    <a href="CODE_OF_CONDUCT.md">Code of Conduct</a> •
    <a href="CONTRIBUTING.md">Contributing</a> •
    <a href="SECURITY.md">Security Policy</a> •
    <a href="CHANGELOG.md">Changelog</a> •
    <a href="https://github.com/Pruthiraj2007/LiteLink/releases">Releases</a>
  </p>
</div>
