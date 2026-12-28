# LiteLink Roadmap

## v1 — Core Bridge (Shipped)
- [x] Cargo workspace (`litelink-core` + `litelink-desktop`)
- [x] LAN server (`axum` HTTP + WebSocket on port `47890`)
- [x] UDP LAN discovery beacon (port `47891`) + active Wi-Fi subnet probe (`GET /api/info`)
- [x] QR code + 6-digit PIN + request/approval pairing with constant-time 192-bit token verification
- [x] Two-way clipboard sync with SHA-256 echo-loop suppression
- [x] Zero-buffer chunked file streaming (64 KB buffer) both directions with progress bars
- [x] Native `egui` UI (Stitch Dark/Light) with drag-and-drop, watched `Outbox/`, and `--headless` CLI mode
- [x] Embedded mobile web discovery endpoint (`GET /` & `GET /api/info`)

## v2 — Security, Linux & Desktop Polish (In Progress)
- [x] Native Windows toast notifications for incoming phone alerts (two-way dismissal + per-app mute)
- [x] System tray icon with close-to-tray & single-instance wakeup
- [x] Optional auto-start on Windows & Linux login
- [x] Linux port (`notify-send`, `bluetoothctl`, `playerctl`/`pactl`, X11/Wayland)
- [x] Windows Inno Setup `.exe`, Linux universal `.run`, `.deb`, and `.tar.gz` installers
- [x] SHA-256 verified GitHub Releases auto-updater
- [x] Zero-dependency GitHub Pages download site (`site/`) with OS auto-detection & Play Protect guide
- [ ] Self-signed TLS (HTTPS/WSS) with cert fingerprint pinned in QR code
- [ ] Image clipboard sync (copy screenshot on PC → paste on phone)

## v3 — Android Companion App (Kotlin — Shipped)
- [x] Native Kotlin + Jetpack Compose Android app implementing `docs/ANDROID_PROTOCOL.md`
- [x] Auto-discover PC via UDP port `47891` + active Wi-Fi subnet scan
- [x] Mirror Android notifications (`NotificationListenerService`) → PC
- [x] Background Share Sheet target ("Share to PC via LiteLink")
- [x] PC Media Remote (`Prev`, `Play/Pause`, `Next`, `Vol-`, `Mute`, `Vol+`) + Ring Phone / Ring PC
- [x] Split signed release APKs (`arm64-v8a` & `Universal`)
- [ ] Quick Settings tile for instant clipboard push (works around Android 10+ background clipboard restrictions)

## v4 — Screen Mirroring (Planned)
- [ ] Integrate `scrcpy-server` over ADB (USB or Wi-Fi wireless debugging)
- [ ] Hardware-accelerated H.264 decode & ultra-low-latency control window
- [ ] File drag-and-drop directly onto mirrored phone screen
