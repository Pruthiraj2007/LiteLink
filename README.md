<div align="center">

<a href="https://pruthiraj2007.github.io/LiteLink/">
  <img src="assets/logo.svg" alt="LiteLink Logo" width="96" height="96" />
</a>

# LiteLink

**Ultra-Lightweight, Native Phone-to-PC Ecosystem for Windows, Linux, and Android.**  
Built by **[Pruthiraj Lenka](https://github.com/Pruthiraj2007)** with **Rust**, **Tokio**, **Axum**, **egui**, and **Kotlin Jetpack Compose**.

<p>
  <a href="https://pruthiraj2007.github.io/LiteLink/">🌐 Download Site</a> •
  <a href="https://github.com/Pruthiraj2007/LiteLink/releases/latest">📦 Download Installers</a> •
  <a href="#-why-litelink">⚡ Benchmarks</a> •
  <a href="#-key-capabilities">✨ Features</a> •
  <a href="#-architecture">⚙️ Architecture</a> •
  <a href="#-quick-start--build">🚀 Quick Start</a>
</p>

<!-- Core Tech Stack -->
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org)
[![Tokio](https://img.shields.io/badge/Tokio-Async-000000?style=for-the-badge&logo=tokio&logoColor=white)](https://tokio.rs)
[![Axum](https://img.shields.io/badge/Axum-0.7-1D56C9?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/tokio-rs/axum)
[![egui](https://img.shields.io/badge/egui-0.29-2563EB?style=for-the-badge)](https://www.egui.rs)
[![Kotlin](https://img.shields.io/badge/Kotlin-2.0-7F52FF?style=for-the-badge&logo=kotlin&logoColor=white)](https://kotlinlang.org)
[![Jetpack Compose](https://img.shields.io/badge/Jetpack%20Compose-M3-4285F4?style=for-the-badge&logo=jetpackcompose&logoColor=white)](https://developer.android.com/compose)

<!-- Project Health & Release Metadata -->
[![Download Site](https://img.shields.io/badge/Website-LiteLink-1D56C9?style=for-the-badge&logo=githubpages&logoColor=white)](https://pruthiraj2007.github.io/LiteLink/)
[![Android APK CI](https://img.shields.io/github/actions/workflow/status/Pruthiraj2007/LiteLink/android-apk.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=Android%20APK)](https://github.com/Pruthiraj2007/LiteLink/actions/workflows/android-apk.yml)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/Pruthiraj2007/LiteLink/desktop-release.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=Desktop%20CI)](https://github.com/Pruthiraj2007/LiteLink/actions/workflows/desktop-release.yml)
[![Release](https://img.shields.io/github/v/release/Pruthiraj2007/LiteLink?style=for-the-badge&color=success&logo=github)](https://github.com/Pruthiraj2007/LiteLink/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-E07A2B?style=for-the-badge)](LICENSE)
[![Stars](https://img.shields.io/github/stars/Pruthiraj2007/LiteLink?style=for-the-badge&color=FFD700&logo=star)](https://github.com/Pruthiraj2007/LiteLink/stargazers)
[![Forks](https://img.shields.io/github/forks/Pruthiraj2007/LiteLink?style=for-the-badge&color=E91E63&logo=git)](https://github.com/Pruthiraj2007/LiteLink/network/members)
[![Last Commit](https://img.shields.io/github/last-commit/Pruthiraj2007/LiteLink?style=for-the-badge&color=1D56C9&logo=git)](https://github.com/Pruthiraj2007/LiteLink/commits/main)
[![Code of Conduct](https://img.shields.io/badge/Code%20of%20Conduct-2.1-4baaaa?style=for-the-badge)](CODE_OF_CONDUCT.md)
[![Contributing](https://img.shields.io/badge/PRs-Welcome-brightgreen?style=for-the-badge&logo=github)](CONTRIBUTING.md)
[![Security Policy](https://img.shields.io/badge/Security-Policy-D14836?style=for-the-badge&logo=shield&logoColor=white)](SECURITY.md)

<br />

<img src="https://count.getloli.com/@LiteLink?theme=3d-num&darkmode=1" alt="LiteLink Visitor Counter" />

<br />

<img src="assets/banner.svg" alt="LiteLink Banner" width="100%" />

</div>

---

> [!TIP]
> **Own Your Ecosystem — Zero Bloat, Zero Cloud, Zero Telemetry**  
> Everything flows directly between your phone and PC over your local Wi-Fi network. No Electron, no WebView2, no accounts, no cloud relay. Files stream straight between disk and socket with a **constant 64 KB buffer** — even multi-gigabyte transfers barely move the RAM meter.

---

## 💻 Platforms & Installers

LiteLink **v1.0.6** ships first-class **Windows**, **Linux**, and **Android** builds from a single unified repository. Every downloadable binary is published with cryptographic **`SHA256SUMS.txt`** verification on [GitHub Releases](https://github.com/Pruthiraj2007/LiteLink/releases/latest).

| Platform | Package / Distribution | Native Integrations | Download / Access |
| :--- | :--- | :--- | :--- |
| **Windows (x64)** | Inno Setup 6 GUI Wizard (`LiteLink-v1.0.6-Windows-x64-Setup.exe`), Portable `.zip`, Standalone `.exe` | System tray, Windows Toasts, Bluetooth (`bthprops.cpl`), global media keys (`user32.dll`), single-instance mutex, Registry autostart, clean forced uninstall | [Windows Setup (.exe) & Portable](https://github.com/Pruthiraj2007/LiteLink/releases/latest) |
| **Linux (x64)** | Universal Setup Wizard (`LiteLink-v1.0.6-Linux-x64-Setup.run`), `.deb`, `.tar.gz`, systemd user service | Native Wayland clipboard (`wayland-data-control`) & X11, `notify-send`, `bluetoothctl`, `playerctl` / `pactl` / `amixer`, XDG autostart, headless → GUI handoff | [Linux Setup (.run / .deb / .tar.gz)](https://github.com/Pruthiraj2007/LiteLink/releases/latest) |
| **Android (8.0+)** | Signed split APKs: `LiteLink-v1.0.6-Android-arm64-v8a.apk` (recommended) & `Universal` | Compose Material 3 UI, ZXing QR scanner, `WifiManager.MulticastLock`, active Wi-Fi subnet scan, `NotificationListenerService`, Share Sheet streaming, cross-platform desktop discovery | [Android APKs](https://github.com/Pruthiraj2007/LiteLink/releases/latest) |

> [!NOTE]
> **Android sideloading (Google Play Protect):** Because APKs are downloaded directly from GitHub Releases, Play Protect may show an *"Unsafe app blocked"* warning for newly signed keys. Verify the hash with `SHA256SUMS.txt`, then tap **More details → Install anyway** (or run `adb install LiteLink-v1.0.6-Android-arm64-v8a.apk`).

---

## ⚡ Why LiteLink?

Most phone-to-PC suites ship heavy Electron, Chromium, WebView2, or .NET runtimes that quietly chew through **300–800+ MB of RAM** at idle. LiteLink is compiled natively in **Rust**:

| App | Binary Size | Idle Private RAM | File Streaming | Cloud / Account |
| :--- | :---: | :---: | :---: | :---: |
| **LiteLink (Headless)** | **`0.95 MB`** | **`1.99 MB`** | **64 KB buffer** | **None (local LAN)** |
| **LiteLink (Desktop GUI)** | **`3.99 MB`** | **`~43 MB`** | **64 KB buffer** | **None (local LAN)** |
| vivo Office Kit | ~180–300 MB | ~300–600+ MB | Buffered | vivo Account |
| Windows Phone Link | ~150+ MB | ~350–800+ MB | Buffered | Microsoft Account |

---

## ✨ Key Capabilities

| Area | Capabilities Included |
| :--- | :--- |
| **3 Pairing Flows** | Instant **QR code** scan (`POST /api/pair/qr`), **6-digit Pair PIN** (`POST /api/pair/pin`), and **auto-discovery** via UDP broadcast (`:47891`) + active Wi-Fi subnet probe (`GET /api/info`) with approval prompt. |
| **Cross-Platform Discovery** | Android automatically discovers **Windows, Linux, and macOS** desktops and updates saved PC IPs on DHCP changes. |
| **Clean Exit & Headless Handoff** | Closing the window exits completely by default (`close_to_tray = false`). On Linux, launching the GUI while `litelink.service` (`--headless`) runs gracefully hands off the port via loopback `POST /api/internal/handoff`. |
| **7 Curated Color Themes** | **Midnight Dark**, **Daylight Light**, **AMOLED Black**, **Ocean Blue**, **Nord Frost**, **Forest Emerald**, and **Sunset Ember** synced across Desktop and Android. |
| **Live Notification Mirroring** | Android alerts mirror as native Windows Toasts or Linux `notify-send` popups with **two-way dismissal**, **per-app mute**, `EXTRA_BIG_TEXT` / `EXTRA_TEXT_LINES` support, and automatic listener rebind. |
| **Two-Way Clipboard Sync** | Native **Wayland (`wayland-data-control`) / X11** and Windows clipboard sync with SHA-256 echo-loop suppression and explicit phone → PC push to avoid Android background prompts. |
| **64 KB Streaming Transfers** | Drag & drop onto the PC window, auto-sync via watched **`Outbox/`** folder, or send from Android's **Share Sheet** with live upload & download progress bars. |
| **PC Media Remote & Ring** | Control playback & system volume (`Prev`, `Play/Pause`, `Next`, `Vol-`, `Mute`, `Vol+`) plus audible **Ring Phone** & **Ring PC**. |
| **SHA-256 Verified Updater** | Checks GitHub Releases over HTTPS and strictly verifies digests against `SHA256SUMS.txt` before allowing installation. |

---

## ⚙️ Architecture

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

## 🚀 Quick Start & Build

<table width="100%">
  <tr>
    <td width="50%" valign="top">

### Windows
```powershell
# Interactive Setup Wizard
powershell -ExecutionPolicy Bypass -File packaging\windows\install.ps1

# Uninstall cleanly
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Programs\LiteLink\install.ps1" -Uninstall

# Build from source (Rust 1.75+)
cargo test --workspace
cargo build --release -p litelink-desktop
```

</td>
    <td width="50%" valign="top">

### Linux (Arch / Omarchy / Debian / Fedora)
```bash
# Universal prebuilt installer
chmod +x LiteLink-v1.0.6-Linux-x64-Setup.run
./LiteLink-v1.0.6-Linux-x64-Setup.run

# Uninstall cleanly (stops litelink.service)
~/.local/share/litelink/install.sh --uninstall

# Build all Linux packages (.deb, .tar.gz, .run)
cargo build --release -p litelink-desktop
./packaging/linux/build-deb.sh 1.0.6 dist
```

</td>
  </tr>
</table>

> [!TIP]
> **Linux firewall (`ufw`):** Allow LiteLink's local LAN ports so your phone can discover and pair with your PC:
> ```bash
> sudo ufw allow 47890/tcp comment "LiteLink Sync"
> sudo ufw allow 47891/udp comment "LiteLink Discovery"
> ```

### Headless Server Mode (`~2 MB` private RAM)
```bash
cargo build --release -p litelink-desktop --no-default-features
./target/release/litelink-desktop --headless
```

### Android Companion App
Open `android/` in **Android Studio**, or download the signed APKs from [GitHub Releases](https://github.com/Pruthiraj2007/LiteLink/releases/latest). On **Windows**, switch your Wi-Fi network profile from **Public → Private** for best LAN discovery.

---

## 🔐 Security & Checksums

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.6-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

LiteLink enforces **per-device 192-bit tokens** (constant-time comparison), **rotatable QR tokens**, **rate-limited 6-digit PINs**, **filename sanitization**, **512 KB clipboard caps**, and **loopback-only** `/api/internal/show` and `/api/internal/handoff` endpoints. Read our full defenses in [SECURITY.md](SECURITY.md).

---

## 📁 Project Structure

```text
LiteLink/
├── .github/workflows/                 # Android APK, Desktop Release & GitHub Pages CI
├── assets/                            # Unified SVG/PNG/ICO brand assets & banner
├── site/                              # Zero-dependency GitHub Pages download site
├── crates/
│   ├── litelink-core/                 # Shared protocol, config, security & sanitizer
│   └── litelink-desktop/              # Cross-platform Rust desktop app (Windows + Linux)
├── android/                           # Kotlin + Jetpack Compose companion app
├── packaging/
│   ├── windows/                       # Inno Setup 6 wizard (LiteLink.iss) & install.ps1
│   └── linux/                         # install.sh, build-deb.sh, .desktop & systemd unit
├── docs/
│   ├── ANDROID_PROTOCOL.md            # Complete wire protocol specification
│   └── ROADMAP.md                     # Future milestones
├── CHANGELOG.md
├── CODE_OF_CONDUCT.md
├── CONTRIBUTING.md
├── LICENSE                            # MIT License
└── SECURITY.md
```

---

## ⭐ Star History

<div align="center">
  <a href="https://www.star-history.com/#Pruthiraj2007/LiteLink&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=Pruthiraj2007/LiteLink&type=Date&theme=dark" />
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=Pruthiraj2007/LiteLink&type=Date" />
      <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=Pruthiraj2007/LiteLink&type=Date" />
    </picture>
  </a>
</div>

---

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
