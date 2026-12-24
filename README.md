# LiteLink — Lightweight Synchronized Ecosystem

A native, low-RAM **Rust + Kotlin** alternative to **vivo Office Kit** and **Windows Phone Link** — built for **real background synchronization**, not QR-code browser pages.

## How the Ecosystem Works

1. **Zero-Scan Auto-Discovery (UDP port `47891`)** — Your PC and Android phone automatically detect each other on the same Wi-Fi network.
2. **One-Time Pairing Approval** — Tap your PC in the Android app → verify the matching 6-digit code → click **Approve & Pair** on Windows. After that, both devices **auto-reconnect silently forever**.
3. **Live Synchronized Features:**
   - **Notifications:** Android notifications mirror instantly as **native Windows Toast notifications**, with two-way dismissal and per-app mute.
   - **Clipboard Sync:** Continuous two-way clipboard sync with SHA-256 echo-loop suppression.
   - **Files & Auto-Sync Folder:** Zero-buffer **64 KB streaming** both ways, drag-and-drop onto the PC window, watched `Downloads\LiteLink\Outbox` folder, and native Android **Share Sheet** target (`Share → LiteLink`).
   - **Live Device Hub:** Real-time battery %, charging state, **Ring My Phone**, and **Media Controls** (Play/Pause/Next/Prev/Vol).
   - **System Tray & Autostart:** Closes cleanly to the Windows tray and optionally launches with Windows.

## Project Layout

```text
LiteLink/
├── crates/
│   ├── litelink-core/          # Shared ecosystem protocol, device registry & security guards
│   └── litelink-desktop/       # Native Windows Rust app (egui hub, tray icon, toasts, folder watch)
├── android/                    # Native Kotlin + Jetpack Compose Android companion app
│   └── app/src/main/java/dev/litelink/android/
│       ├── MainActivity.kt               # Auto-discovery UI, 6-digit pairing & live dashboard
│       ├── LiteLinkService.kt            # Background WebSocket sync, battery, media, ring, downloads
│       ├── NotificationMirrorService.kt  # Live notification mirror + two-way dismiss
│       ├── DiscoveryClient.kt            # UDP LAN discovery (send + listen)
│       ├── ShareReceiverActivity.kt      # Native Android Share Sheet streaming uploader
│       └── Prefs.kt                      # Persistent paired PC credentials
└── docs/
    ├── ANDROID_PROTOCOL.md
    └── ROADMAP.md
```

## Build & Run

### Windows Desktop App (Rust)

```powershell
# Run tests
cargo test --workspace

# Build optimized native GUI binary (release profile: opt-level="z", LTO, stripped)
cargo build --release -p litelink-desktop

# Launch the GUI app
.\target\release\litelink-desktop.exe

# Or run background service headless (no GUI window)
.\target\release\litelink-desktop.exe --headless
```

### Android Companion App (Kotlin)

Open `D:\projects\LiteLink\android` in **Android Studio**, connect your vivo/iQOO phone via USB (or build an APK), and run it on your device. On first launch:
1. Grant **Notification Access** so phone alerts mirror to Windows.
2. Tap your PC under **Nearby PCs on Wi-Fi** and approve the matching 6-digit code on Windows.
