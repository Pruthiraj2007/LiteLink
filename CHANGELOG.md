# Changelog

All notable changes to **LiteLink** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [v1.0.6] - 2026-12-28

### Fixed
- **Android launch crash (API 26+):** Replaced `painterResource(id = R.mipmap.ic_launcher)` (adaptive icon XML unsupported by Compose `painterResource`) with a gradient `Box` and untinted `R.drawable.ic_launcher_foreground` vector in `MainActivity.kt`.
- **Android Linux/macOS UDP discovery:** Accepted all desktop platforms (`platform != "android" && platform != "ios"`) instead of filtering strictly for `"windows"`, and replaced hardcoded `"Windows PC"` fallbacks with `"LiteLink PC"`.
- **Android stale paired state & contract bugs:** Added `pairedPcInitialized` so unpairing and `401` token revocation update the UI immediately; handled `status: "not_found"` immediately during pairing polls instead of waiting 90 seconds.
- **Android 14/15 foreground service safety:** Guarded `startForeground` / `startForegroundService` against `SecurityException` and `ForegroundServiceStartNotAllowedException`, added `stopForeground` in `onTimeout`, and guarded nullable notification extras and media-key calls.
- **Linux headless → GUI handoff:** Added loopback-only `POST /api/internal/handoff` and mode reporting on `GET /api/internal/show` (`{"mode":"gui"|"headless"}`) plus mode tracking in `litelink.lock`, so launching the GUI cleanly hands off from `litelink.service` instead of silently exiting `0`.
- **Linux uninstall & upgrade reliability (`install.sh` & `build-deb.sh`):** Fixed the 15-character Linux `comm` bug (`pkill -x "litelink-desktop"` never matched `litelink-deskto`), stopped `litelink.service` before upgrading, added `systemctl --user daemon-reload` / `reset-failed` on uninstall, and added `DEBIAN/prerm` & `postrm` scripts plus `libwayland-client0` to `Depends:`.
- **Linux default hostname:** Updated `detect_device_name()` to read `/etc/hostname` and `/proc/sys/kernel/hostname` on Linux, falling back to `"Linux-PC"` instead of `"Windows-PC"`.
- **Windows uninstall & background persistence (`LiteLink.iss` & `install.ps1`):** Added forced `taskkill.exe /F /T /IM litelink-desktop.exe` before install/uninstall, unconditional removal of `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\LiteLink` (even when enabled in-app), `[UninstallDelete]` for `{app}`, and a 2-second exit-wait loop in `install.ps1`.
- **Wayland clipboard & terminal list:** Enabled `arboard`'s `wayland-data-control` feature on Linux (removing the unsafe `unwrap()`), added `foot`, `ghostty`, `wezterm`, and `xfce4-terminal` fallbacks to the updater, and removed the unused `InstanceGuard` re-export warning.
- **CI clarity (`.github/workflows/android-apk.yml`):** Replaced the misleading debug-fallback log message with an explicit `::error::` and `exit 1` when release signing secrets are unset.

### Changed
- Rewrote and standardized all Markdown documentation (`README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `docs/ANDROID_PROTOCOL.md`, `docs/ROADMAP.md`, `.github/RELEASE_NOTES.md`) for `v1.0.6`.

---

## [v1.0.5] - 2026-12-28

### Added
- **7 curated themes** across Desktop and Android (Midnight Dark, Daylight Light, AMOLED Black, Ocean Blue, Nord Frost, Forest Emerald, Sunset Ember).
- **Laptop-generated 6-digit PIN → Phone pairing** (`POST /api/pair/pin` and Android Connect card).
- **Home page refresh button** across Desktop and Android.
- **Unified brand logo** across Android adaptive icon, in-app header, Windows `.exe`, Linux launcher, and website.

### Fixed
- Closed cleanly on window exit by default (`close_to_tray = false`) with optional tray/background toggles.
- Fixed phone volume controls (`setStreamVolume` + `FLAG_SHOW_UI` and saved mute/unmute tracking).
- Improved QR pairing validation, timeouts, and error messages.
- Improved notification extraction (`EXTRA_BIG_TEXT`, `EXTRA_TEXT_LINES`) with automatic listener rebind recovery.
- Stopped repeated clipboard copy toasts on reconnect.

---

## [v1.0.4] - 2026-12-27

### Fixed
- Woke hidden `egui` event loop and restored window reliably from system tray or relaunch.

---

## [v1.0.3] - 2026-12-27

### Changed
- Patch release alignment and packaging consistency.

---

## [v1.0.0] - 2026-12-27

### Added
- Unified release artifact naming across Windows, Linux, and Android.
- Zero-dependency GitHub Pages download site (`site/`) and automated release publishing (`desktop-release.yml`, `pages.yml`).
- Hardened pairing/PIN rate limiting, scoped HTTP body limits, atomic `config.json` writes with `.bak` recovery, and leak-safe transfer tracking.

---

## [v0.5.0] - 2026-12-27

### Added
- Universal Linux self-extracting installer (`Setup.run`) and signed split Android APKs (`arm64-v8a` & `Universal`).
- SHA-256 verified desktop updater with `SHA256SUMS.txt` generation.
- Embedded LiteLink icon across Windows, Linux, and Android.

### Fixed
- Dropped hard `libxdo.so.3` dependency on Linux and added `ldd` preflight check.

---

## [v0.4.0] - 2026-12-27

### Added
- Linux port with native integrations (`bluetoothctl`, `playerctl`/`pactl`, `notify-send`, XDG autostart, flock single instance).
- Inno Setup 6 Windows wizard, PowerShell wizard, Linux `install.sh` / `.deb` packager, and systemd user service.
- PC Media Remote, Ring PC, transfer progress bars, 6-digit Pair PIN, and single-instance lock.

---

## [v0.3.0] - 2026-12-26

### Added
- Stitch Dark & Light design system, instant QR pairing with offline ZXing scanner, active Wi-Fi subnet scanner, and 4-tab Android Companion UI.

---

## [v0.2.0] - 2026-12-25

### Added
- Windows Bluetooth discovery (`bthprops.cpl`), persistent paired-device registry, system tray icon, toast notifications, autostart, and watched `Outbox/` folder.

---

## [v0.1.0] - 2026-12-25

### Added
- Initial Rust workspace (`litelink-core` + `litelink-desktop`), 64 KB streaming transfers, clipboard sync, UDP discovery (`:47891`), and Kotlin Compose Android scaffold.
