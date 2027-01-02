# Changelog

All notable changes to **LiteLink** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [v1.0.14] - 2027-01-02

### Added
- **Paired Device Renaming (Desktop & Android):** Assign persistent local nicknames (`custom_name` / `display_name`) with 1-tap **Reset** on Desktop (**Connect** & **Settings**) and Android (**Connect**). Nicknames survive remote updates and re-pairs without disconnecting the WebSocket.
- **Bidirectional File Transfer Cancellation (Desktop & Android):** Added `CancelTransfer` protocol messages (with optional `transfer_id` & `X-Transfer-Id` header) and **Cancel** buttons on Desktop (**bottom status strip**, **Home**, **Files**) and Android (**Home**, **Files**, and **Notification Shade**). Aborts active 64 KB HTTP streams immediately and deletes partial files on disk.
- **Minimal Android Notification Center Hub:** Clean ongoing status showing only the **PC name + PC battery indicator** when idle — no phone battery, no clipboard clutter, and no duplicate app name. Always-visible contextual action buttons (**Push Clip**, **Send File**, **Ring PC** when connected; **Reconnect**, **Connect**, **Refresh** when offline; **Pair PC** when unpaired; **Cancel** during transfers), plus an automatic **PC Media Controls** card (**Prev / Play-Pause / Next**) toggleable in **Settings → Notifications**.
- **5 Selectable PC Battery Designs (Android):** Choose between **Airy Bar**, **Circular Ring**, **Fuel Cells**, **Battery Icon**, and **Fill-Sweep Pill** with live 60% previews in **Settings → Appearance** — updates both the **Home** hero card and the **Android notification shade** (`Bitmap` gauge adapting to dark/light themes) immediately.
- **Side-by-Side Android Beta Build Variant:** Added `beta` buildType (`dev.litelink.android.beta`, label **LiteLink Beta**) and optional `workflow_dispatch` `build_type` input in `.github/workflows/android-apk.yml`.
- **Windows Install & Save Location Pickers:** Set `DisableDirPage=no` in `LiteLink.iss`, added `-InstallDir` + interactive prompt in `install.ps1`, and added **Change…** folder pickers for **Downloads** & **Outbox** in Desktop **Settings → Transfers** (safely re-seeding `folder_watch` on change).

### Fixed
- **Security & Firewall Hardening:** Program-scoped Windows Firewall rules (`program=litelink-desktop.exe`) with `Public` Wi-Fi warnings and `Domain` profile support, loopback IPC CSRF secret (`x-litelink-local-secret`) for `/api/internal/*`, auth checks before Axum body/WS extractors, rate limiting/caps on `/api/pair/request` & `/api/pair/qr`, Linux `0600` `config.json`, `0700` updater cache dir with symlink refusal & launch-time SHA-256 re-verification, and `android/key.properties` in `.gitignore`.
- **Transfers, Runtime & Sync Reliability:** Partial upload cleanup in `TransferGuard::drop`, `tokio::select!` upload cancel, Android per-transfer `ConcurrentHashMap`, `streamingFileBody` `isOneShot`, API 26–28 `WRITE_EXTERNAL_STORAGE` + legacy partial cleanup, offloaded blocking clipboard/media/power calls off Tokio, single-flight `ring_pc` & Bluetooth scans, sole `LiteLinkService` ownership of `DiscoveryClient.listenLoop`, `probePc` URL validation, clipboard echo/local-only copy fixes, `SendInput` migration, and Windows headless→GUI handoff.
- **UI, Accessibility & Notification Fixes:** Fixed Android Changelog version clipping, OriginOS `AUTOGROUP_SUMMARY` collapse, live `"Granted"` permission display, mirrored service alert & duplicate title filtering (`LL-40`), orphaned media notification cleanup (`LL-42`), Windows UIA roles/labels, WCAG ≥4.5:1 contrast across all 7 desktop themes, Bento/narrow-window overflows, `"Pull Phone Clip"` label, idle repaint spin, `Unpair`/`Clear` confirm dialogs, and light/dark splash styles.
- Added missing **`mute`** (`ADJUST_TOGGLE_MUTE`) handling inside `NotificationMirrorService.tryControlActiveMedia`.
- Settings → Sync ADB command now uses `BuildConfig.APPLICATION_ID` dynamically and uses PowerShell-safe syntax.

---

## [v1.0.13] - 2026-12-30

### Fixed
- **Windows firewall detector false-positive (`app_info.rs`):** Program-scoped firewall rules now only count as OK when their executable path matches the running `litelink-desktop.exe` (preventing stale rules for old `target\release` or `OneDrive\Desktop` builds from masking a blocked app). `Fix Firewall (Admin)` now keeps `profile=private,public` so switching between home Wi-Fi and hotspot/`Public` profiles stays connected.
- **Wrong About repository links (`app_info.rs`):** Updated `REPO_URL` and `ISSUES_URL` from `Pruthiraj-Lenka/LiteLink` to `Pruthiraj2007/LiteLink`.
- **WebSocket reconnect & Wi-Fi discovery (`state.rs`, `ui/mod.rs`, `discovery.rs`, `DiscoveryClient.kt`, `LiteLinkService.kt`):**
  - Desktop now evicts stale half-open WebSocket entries for the same `device_id` on reconnect and deterministically picks the newest active session.
  - Desktop UDP beacon now reuses the cached LAN IP instead of re-enumerating adapters every 2.5s, and active subnet probe TCP timeout widened from `220ms` to `500ms`.
  - Android now starts `DiscoveryClient.listenLoop` inside `LiteLinkService` (guarded by `AtomicBoolean` so only one UDP `47891` socket binds) so background/screen-off mode still tracks PC DHCP IP changes.
- **Desktop Connect & Files polish (`connect.rs`, `files.rs`):** Added `Paired`/`Online` badges on Desktop `Nearby on Wi-Fi`, clarified `"Phone request code:"` with a tooltip pointing to `Pair PIN`, widened the `Manual IP` input, and matched the Files dropzone to the dashed Bento border.

---

## [v1.0.12] - 2026-12-30

### Fixed
- **Android CI / Compose build fix:** Removed the unsupported `drawStopIndicator` argument from the indeterminate `LinearProgressIndicator` overload in `Components.kt` (Material 3 `1.3.x` only accepts it on determinate progress bars) so `v1.0.12` ships all `v1.0.11` live-verified Android pixel fixes alongside the signed Windows and Linux builds.

---

## [v1.0.11] - 2026-12-30

### Fixed
- **Android pixel polish verified live on vivo V2502 (`1080×2392`):**
  - Moved the `Online`/`Offline` pill onto line 2 beside the IP address so long PC names (`DESKTOP-7EKBMKJ`) render in full with zero truncation and zero pill wrapping.
  - Replaced near-identical Material `VolumeDown`/`VolumeUp` glyphs with unmistakable `VolumeMute + −` / `VolumeMute + +` step icons.
  - Removed the Material 3 gap and stop dot from progress bars (`PC` battery, `Phone` battery, and transfer cards) for smooth pill bars matching Stitch.
  - Marked already-paired PCs under `Nearby PCs on Wi-Fi` with a `Paired`/`Saved` badge instead of a duplicate `Pair` button, and improved the scanning spinner visibility.
  - Added a crisp white outer ring around the active theme swatch circle in `Settings > Appearance`.

---

## [v1.0.10] - 2026-12-30

### Fixed
- **Desktop UI layout polish (`mod.rs`, `home.rs`, `theme.rs`, `files.rs`, `main.rs`):**
  - Declared the `104px` left navigation rail before the bottom status strip so the rail spans cleanly top-to-bottom.
  - Replaced manual horizontal centering in `draw_nav_item` with exact vector-painted `84×56` tiles (centered icon, label, and corner badge).
  - Bumped default window size to `1120×720` (`860×580` min), matched Row 1 (`Hero`/`Media`) and Row 2 (`Transfer`/`Clipboard`/`Notifications`) heights, guaranteed all 6 Media Remote buttons sit on one row, gave Notifications full-width stacked layout (`App + time`, `title/body`, `Mute/Dismiss`), replaced boxy `small_button` and `ProgressBar` widgets with rounded-full `pill_small_btn` & `pill_progress_bar`, added dashed dropzone borders, unified Soft-Depth shadows across all tabs, and improved `TextEdit` contrast.
- **Android UI consistency & layout fixes (`HomeScreen.kt`, `MainActivity.kt`, `ConnectScreen.kt`, `FilesScreen.kt`, `AboutScreen.kt`, `SettingsScreen.kt`, `SettingsSections.kt`):**
  - Removed duplicate phone battery line from the PC Hero card (Hero shows PC details; Phone Battery has its own card) and prevented long PC names from pushing the `Online` badge off-screen.
  - Sized top bar action buttons to `40.dp` with ellipsis protection on title/subtitle, sized media buttons to `40.dp` (`46.dp` primary) for narrow screens, capped app badge width, and unified **all** screens to `AiryCard` + rounded-full pill buttons + Cobalt `FilterChip` tabs.
- **Android volume & media routing (`NotificationMirrorService.kt`, `LiteLinkService.kt`, `protocol.rs`, `server.rs`):**
  - Added active `MediaSession` / `MediaController` control fallback via `NotificationListenerService` (`tryControlActiveMedia`) for play/pause/skip and volume.
  - Added `ClientMessage::AudioFeedback` so the PC immediately displays the phone's real volume status or Android 16 restriction message inside the Media Remote card.
  - Added a transparent **Background Volume Control (Android 16+)** helper in Android **Settings → Sync** with a 1-tap **Copy ADB Command** button for devices enforcing `CONTROL_AUDIO: foreground`.

---

## [v1.0.9] - 2026-12-30

### Changed
- **Soft-Depth / Airy Bento UI (Desktop & Android):** Updated Light (`Daylight`) and Dark (`Midnight`) palettes to exact Stitch `DESIGN.md` / `Bento Variant 1` tokens, switched default theme for fresh installs to Light (`#F3F3FD` canvas, `#FFFFFF` cards & rail, `#C3C6D6` hairline edges, `#003FA3` / `#1D56C9` Cobalt accents, `#974900` / `#FFDBC7` warm Amber telemetry), added soft ambient Light-mode card shadows, rounded-full pill controls, compact `104px` icon-over-label desktop navigation rail, and a 1-tap Sun/Moon theme toggle on both platforms.

### Added
- **PC Now-Playing Metadata Sync (`ServerMessage::PcMediaUpdate`):** Desktop now reads the active media session natively (Windows `GlobalSystemMediaTransportControlsSessionManager` via cached `windows 0.58` crate — zero PowerShell spawns; Linux `playerctl`) only while a phone is connected and pushes track title, artist, source app (e.g., `Spotify`, `YMusic`, `Chrome`, `VLC`), and live play/pause state to the Android player card.

### Fixed
- **Android Remote Volume Control (`LiteLinkService.kt`):** Dispatched media/volume actions on the main looper, scaled volume steps for OEMs with >30 steps (e.g., 150-step scales on vivo/Xiaomi/Samsung), checked `isVolumeFixed` and `isStreamMute`, added automatic `adjustStreamVolume` ↔ `setStreamVolume` verification fallback for background calls, and logged volume outcomes to Recent Activity (note: Android 16 Background Audio Hardening sets `CONTROL_AUDIO` to `foreground` by default on devices like vivo OriginOS 6, so volume logs clearly surface OS blocks when minimized).

---

## [v1.0.8] - 2026-12-29

### Added
- **Windows & Linux Firewall Helper:** Non-blocking background firewall check detecting active `Public` vs `Private` Wi-Fi profiles and missing `TCP 47890` / `UDP 47891` rules, with a 1-click **Fix Firewall (Admin)** UAC prompt on Windows (optional switch to `Private`) and `pkexec` **Allow Ports** + copyable command fallback on Linux.
- **Installer Firewall Profile Choice:** Added `firewall_private`, `firewall_any`, and `firewall_none` options in `packaging/windows/LiteLink.iss` and active `Public` profile warnings in `packaging/windows/install.ps1`.

---

## [v1.0.7] - 2026-12-28

### Added
- **InkMD-inspired modular UI/UX overhaul (Desktop & Android):** Split monolithic `gui.rs` (2,641 lines) and `MainActivity.kt` (1,590 lines) into clean feature modules (`onboarding/`, `home/`, `connect/`, `files/`, `settings/`, `about/`, `core/`).
- **Branded Splash Screens & 4-Step Welcome Onboarding:** Native Android 12+ `SplashScreen` API (`core-splashscreen:1.0.1`) + animated Compose/egui splash, interactive onboarding (Overview → Live 7-Theme Swatches → Firewall/Permissions → Pair First Device), and **Replay Welcome Tour** in About.
- **Tabbed Settings & Dedicated About View:** Cleanly separated `Appearance`, `Connection`/`Device`, `Notifications`, `Transfers`/`Sync`, `Updates`, and offline `Changelog` views on both platforms.
- **End-to-End Android Device Rename:** Custom phone name persisted in `Prefs`, editable with Reset-to-model, and live-synced to the paired PC over WebSocket (`device_info`).
- **Android Quick Settings Tile:** One-tap `QuickClipboardTile` (`TileService`) to push clipboard straight to the paired PC (API 29+ guarded `Tile.subtitle`).
- **Desktop Smart Firewall Check & Global Drop Overlay:** Auto-detects active Linux `ufw`/`firewalld` (no `sudo`) with 1-click copy command, plus full-window drag-and-drop overlay.

### Fixed
- **Desktop ANR / `"Unknown is not responding"` (Linux & Windows):** Moved `detect_lan_ip()` off the 250ms UI frame loop into a cached 15s background Tokio task, added `.with_app_id("LiteLink")` for Wayland/Hyprland window matching, and capped `pump_tray_events()` to 8 iterations/frame.
- **QR Code Pairing & Scanning:** Crisp pure-white 4-module quiet zone with HiDPI integer pixel scaling on Desktop, loud `127.0.0.1` warning instead of unusable QR, dual URI support (`litelink://pair?...` and `http(s)://ip:port/?token=...`), **Paste QR Link** fallback, and clear M3 Snackbar errors on Android.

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
