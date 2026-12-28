# LiteLink Roadmap

## Phase 1 — Core Bridge (Shipped)

- [x] Cargo workspace (`litelink-core` + `litelink-desktop`)
- [x] LAN server (`axum` HTTP + WebSocket on `:47890`)
- [x] UDP discovery beacon (`:47891`) + active Wi-Fi subnet probe (`GET /api/info`)
- [x] QR code, 6-digit PIN, and request/approval pairing with constant-time 192-bit tokens
- [x] Two-way clipboard sync with SHA-256 echo-loop suppression
- [x] Constant 64 KB streaming file transfers with progress bars
- [x] Native `egui` desktop hub (7 themes) with drag-and-drop, watched `Outbox/`, and `--headless` mode

---

## Phase 2 — Cross-Platform Polish & Reliability (Shipped in v1.0.x)

- [x] Native Windows Toast & Linux `notify-send` alerts with two-way dismissal and per-app mute
- [x] System tray icon, clean exit by default, and optional close-to-tray
- [x] Login autostart on Windows & Linux
- [x] Linux headless → GUI handoff (`POST /api/internal/handoff`) and 15-char `comm` safe uninstall
- [x] Native Wayland clipboard support (`arboard` `wayland-data-control`) and Linux hostname detection
- [x] Windows Inno Setup forced process shutdown + unconditional `Run` key cleanup
- [x] Windows `.exe`, Linux `.run`/`.deb`/`.tar.gz`, and signed split Android APKs
- [x] SHA-256 verified updater and GitHub Pages download site (`site/`)

---

## Phase 3 — Android Companion App (Shipped in v1.0.x)

- [x] Kotlin + Jetpack Compose Material 3 companion app (7 themes)
- [x] Cross-platform UDP discovery (Windows, Linux, macOS) + active subnet scan
- [x] Notification mirroring (`NotificationListenerService`) with auto-rebind
- [x] Share Sheet streaming, PC Media Remote, Ring Phone / Ring PC
- [x] Android 14/15 foreground service safety guards & instant `not_found` pairing exit

---

## Phase 4 — Next Milestones (Planned)

- [ ] Replace `tray-icon` / `libayatana-appindicator` on Linux with native D-Bus `ksni` (`StatusNotifierItem`)
- [ ] Self-signed TLS (HTTPS/WSS) with certificate fingerprint pinned in QR code
- [ ] Image clipboard sync (screenshot on PC → paste on phone)
- [ ] Quick Settings tile for one-tap clipboard push on Android 10+
- [ ] `scrcpy-server` screen mirroring over USB / wireless ADB
