# LiteLink Roadmap

## v1 — Core Bridge (Scaffolded)
- [x] Cargo workspace (`litelink-core` + `litelink-desktop`)
- [x] LAN server (`axum` HTTP + WebSocket on port `47890`)
- [x] UDP LAN discovery beacon (port `47891`)
- [x] QR code + 6-digit PIN pairing with constant-time token verification
- [x] Two-way clipboard sync with SHA-256 echo-loop suppression
- [x] Zero-buffer chunked file streaming (64 KB buffer) both directions
- [x] Embedded mobile web client (no Android app needed to test)
- [x] Native `egui` UI with drag-and-drop file sharing + `--headless` CLI mode

## v2 — Security & Windows Polish
- [ ] Self-signed TLS (HTTPS/WSS) with cert fingerprint pinned in QR code
- [ ] Native Windows toast notifications (`winrt-notification`) for incoming phone alerts
- [ ] System tray icon (`tray-icon`) — hide window to tray to drop idle RAM even further
- [ ] Optional auto-start on Windows login
- [ ] Image clipboard sync (copy screenshot on PC → paste on phone)

## v3 — Android Companion App (Kotlin)
- [ ] Minimal Kotlin Android app using the protocol in `docs/ANDROID_PROTOCOL.md`
- [ ] Auto-discover PC via UDP port `47891`
- [ ] Mirror Android notifications (`NotificationListenerService`) → PC
- [ ] Background share-sheet target ("Share to PC via LiteLink")
- [ ] Quick Settings tile for instant clipboard push (works around Android 10+ background clipboard restrictions)

## v4 — Screen Mirroring (vivo Office Kit-style)
- [ ] Integrate `scrcpy-server` over ADB (USB or Wi-Fi wireless debugging)
- [ ] Hardware-accelerated H.264 decode & ultra-low-latency control window
- [ ] File drag-and-drop directly onto mirrored phone screen
