# Changelog

All notable changes to **LiteLink** are documented in this file.

## [Unreleased]

### Added
- **Zero-dependency GitHub Pages download site** (`site/`): Stitch-matched Dark/Light theme toggle, OS auto-detection (Windows / Linux / Android), live GitHub Releases API lookup with graceful fallback, copyable `SHA256SUMS.txt` verification snippets, and collapsible Google Play Protect sideloading guide
- **Automated GitHub Pages workflow** (`.github/workflows/pages.yml`) and release publishing automation for tagged builds (`v*`)

### Security & Reliability
- Hardened pairing & PIN handling (random cryptographic 6-digit PIN with TTL, constant-time compare, rate limiting & lockout/rotation, 300s pending request TTL)
- Scoped HTTP body size limits (`/api/upload` streaming only; tight JSON limits on pairing & clipboard)
- Atomic `config.json` writes with `.bak` preservation on parse failure
- Leak-safe download transfer tracking (`Drop` guard) and atomic upload destination allocation
- Android reliability improvements (screen-off Wi-Fi lock & WS keepalive, Android 15 FGS `onTimeout()`, main-thread clipboard write, MediaStore Downloads handling, Share Sheet delegating through foreground service)
- Desktop UI & Linux polish (Wayland clipboard owner thread, `playerctl`/`pactl` media handling, icon-based media controls, updated Files & progress UI, explicit SHA-256 verification badge in updater)

### Changed
- Rewrote `docs/ANDROID_PROTOCOL.md` to accurately reflect `server.rs` and `protocol.rs`
- Synced `README.md`, `CHANGELOG.md`, and `docs/ROADMAP.md` with v0.5.0 artifacts and current status

## [v0.5.0] - 2026-12-27

### Added
- **Universal Linux self-extracting installer** (`LiteLink-v0.5.0-Linux-x64-Setup.run`) for Debian, Ubuntu, Fedora, Arch, Omarchy, and custom distros
- **Signed release Android APKs** split into `LiteLink-Android-arm64-v8a.apk` (recommended) and `LiteLink-Android-Universal.apk`
- **SHA-256 verified desktop updater** with GitHub API headers, request timeouts, `CREATE_NO_WINDOW` on Windows, direct APK URL support, and actionable error messages
- **Embedded LiteLink branding** across Windows executable (`icon.ico`), desktop window, system tray, and Android launcher icon
- **Automated `SHA256SUMS.txt`** checksum generation covering all Windows, Linux, and Android artifacts

### Fixed
- Dropped hard `libxdo.so.3` shared library dependency on Linux and added `ldd` installer preflight check
- Fixed Linux tray and `.deb` packaging (`litelink_0.5.0_amd64.deb`)

## [v0.4.0] - 2026-12-27

### Added
- **Linux port** with native integrations (`bluetoothctl`, `playerctl`/`pactl`, `notify-send`, `~/.config/autostart/litelink.desktop`, file-lock single instance)
- **Windows & Linux installers and setup wizards:**
  - Windows: Inno Setup 6 GUI wizard (`packaging/windows/LiteLink.iss`) + PowerShell interactive wizard (`packaging/windows/install.ps1`)
  - Linux: Interactive setup wizard (`packaging/linux/install.sh`), `.deb` packager (`packaging/linux/build-deb.sh`), `.desktop` launcher & systemd user service
- **Brand identity & assets:** `assets/logo.svg`, `assets/logo-256.png`, `assets/icon.ico`, `assets/banner.svg`
- **Community & governance docs:** InkMD-inspired `README.md`, `LICENSE` (MIT), `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`
- **PC Media Remote** on Android (Prev, Play/Pause, Next, Vol-, Mute, Vol+) with `KEYEVENTF_EXTENDEDKEY` + hardware scan codes for reliable Spotify Desktop control
- **Ring PC** audible Windows chime + Toast alert triggered from Android
- **Upload & download progress bars** (`%` + `X MB / Y MB`) on both Windows and Android
- **Single-instance lock** so relaunching LiteLink wakes the existing tray window instead of spawning duplicate processes
- **6-digit Pair PIN** display & manual code input box on Windows (`POST /api/pair/pin`)
- **Automated Multi-OS Release workflow** (`.github/workflows/desktop-release.yml`) building Windows & Linux binaries + `SHA256SUMS.txt`

### Fixed
- Fixed left navigation sidebar overlap caused by `egui::Ui::columns(2)` inside `Layout::bottom_up`
- Added `← Home` back button on desktop sub-pages

## [v0.3.0] - 2026-12-26

### Added
- **Stitch Dark & Light Design System** across Windows and Android with live theme toggle
- **Instant QR code pairing** (`POST /api/pair/qr`) with offline portrait ZXing camera scanner
- **Active Wi-Fi subnet scanner** (`GET /api/info`) + `WifiManager.MulticastLock`
- **4-tab Android Companion UI** (`Home`, `Connect`, `Files`, `Settings`) with Material Rounded icons
- **Hide Windows console window** in release GUI builds (`windows_subsystem = "windows"`)
- **Crisp integer-pixel QR rendering** with ISO 4-module quiet zone

## [v0.2.0] - 2026-12-25

### Added
- **Native Windows Bluetooth discovery** (`bthprops.cpl`, zero extra crates)
- **Persistent paired-device registry** with per-device 192-bit auth tokens
- **System tray icon**, close-to-tray, Windows Toast notifications, and login autostart
- **Watched `Outbox` folder** for automatic file syncing
- **GitHub Actions Android APK workflow** (`.github/workflows/android-apk.yml`)

## [v0.1.0] - 2026-12-25

### Added
- Initial Rust Cargo workspace (`litelink-core` + `litelink-desktop`)
- Constant **64 KB streaming** file upload/download engine
- Two-way clipboard sync with SHA-256 echo-loop suppression
- UDP LAN auto-discovery on port `47891`
- Kotlin + Jetpack Compose Android companion scaffold
