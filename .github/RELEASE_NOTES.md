## LiteLink v1.0.7 — InkMD-Inspired UI/UX Overhaul, Live Rename, QR & ANR Fixes

Major UI/UX and reliability release across **Desktop (Windows & Linux)** and **Android**!

---

### What's New & Fixed in v1.0.7

1. **Branded Splash Screens & 4-Step Welcome Onboarding (All Platforms):** Native Android 12+ `SplashScreen` + smooth animated Compose/egui splash, followed by an interactive 4-step tour (Welcome → Live 7-Theme Swatches → Firewall/Permissions → Pair First Device). Replay anytime from **About LiteLink**.
2. **Modular InkMD-Style Architecture:** Split monolithic `gui.rs` and `MainActivity.kt` into clean feature views with **zero duplicate controls** — Bento Home dashboard, Connect, Files & Clipboard, tabbed **Settings** (`Appearance`, `Connection`/`Device`, `Notifications`, `Transfers`/`Sync`, `Updates`, `Changelog`), and a dedicated **About LiteLink** view.
3. **End-to-End Android Device Rename:** Rename your phone in **Settings → Device** (or Onboarding) with Reset-to-model; updates the paired PC live over WebSocket (`device_info`) without re-pairing.
4. **Fixed `"Application not responding"` / `"Unknown is not responding"`:** Cached `lan_ip()` on a 15s background task (removed blocking `detect_lan_ip()` from the 250ms UI loop), set Wayland `.with_app_id("LiteLink")`, and bounded GTK tray event pumping.
5. **Fixed QR Code Pairing & Scanning:** Pure-white 4-module quiet zone + HiDPI integer module scaling on Desktop, loopback IP warning, dual URI parsing (`litelink://pair?...` & `http(s)://ip:port/?token=...`), **Paste QR Link** fallback, and clear M3 Snackbar error reporting on Android.
6. **Android Quick Settings Tile & Haptics:** New 1-tap `QuickClipboardTile` to push clipboard to your paired PC, plus subtle haptics and global Desktop drag-and-drop overlay.
7. **Smart Windows & Linux Firewall Helper (Updated):** Non-blocking background check detects missing `TCP 47890` / `UDP 47891` rules and `Public` home Wi-Fi profiles on Windows with a **1-click `"Fix Firewall (Admin)"`** button (optional switch to `Private` + installer choice for `Private` vs `Private & Public`), plus `pkexec` **`"Allow Ports"`** on Linux (`ufw`/`firewalld`) alongside the copyable `sudo` command.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.7-Windows-x64-Setup.exe` | Standard setup wizard with optional firewall rule & autostart |
| **Windows Portable** | `LiteLink-v1.0.7-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.7-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.7-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.7-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.7-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.7-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.7-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.7-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
