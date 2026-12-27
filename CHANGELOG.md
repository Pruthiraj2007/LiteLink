# Changelog

All notable changes to **LiteLink** are documented in this file.

## [v0.4.0] - 2026-12-27

### Added
- **Linux port** with native integrations (`bluetoothctl`, `playerctl`/`pactl`, `notify-send`, `~/.config/autostart/litelink.desktop`, file-lock single instance)
- **Windows & Linux installers and setup wizards:**
  - Windows: Inno Setup 6 GUI wizard (`packaging/windows/LiteLink.iss`) + PowerShell interactive wizard (`packaging/windows/install.ps1`)
  - Linux: Interactive setup wizard (`packaging/linux/install.sh`), `.deb` packager (`packaging/linux/build-deb.sh`), `.desktop` launcher & systemd user service
- **Brand identity & assets:** `assets/logo.svg`, `assets/logo.png`, `assets/icon.ico`, `assets/banner.svg`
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
