## LiteLink v1.0.5 — Logo Unity, Laptop PIN, 7 Themes, Volume & Clipboard Fixes

Patch release addressing all 9 reported issues across **Windows, Linux, and Android**!

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's Fixed & Added in v1.0.5

1. **Closes Cleanly (Windows, Linux & Android):** Closing the app now exits completely by default (`close_to_tray = false`). Optional **Keep running in system tray / background** toggles remain available in Settings, plus a **Quit LiteLink Completely** button on Desktop.
2. **One Unified Logo Everywhere:** Android's adaptive icon, in-app header, Windows `.exe`, Linux launcher, and website now all use the exact same blue squircle + interlocking link + warm amber dot emblem (`assets/logo.svg`).
3. **Fixed Phone Volume Controls from PC:** Uses explicit `setStreamVolume(..., FLAG_SHOW_UI)` with saved-volume mute/unmute tracking so Volume Up, Volume Down, and Mute work reliably on vivo, Samsung, Xiaomi, Pixel, and other OEM ROMs.
4. **Improved QR Pairing:** Trims/validates QR fields, extends timeout to 10s, and shows exact connection error reasons (timeout, refused, invalid token, Windows Public Wi-Fi tip).
5. **Laptop-Generated PIN → Phone Fixed:** Added **`POST /api/pair/pin`** and a new **Enter Laptop's 6-Digit PIN** card in Android's **Connect** tab so both pairing directions work seamlessly.
6. **7 Curated Themes (Desktop & Android):** Choose between **Midnight Dark**, **Daylight Light**, **AMOLED Black**, **Ocean Blue**, **Nord Frost**, **Forest Emerald**, and **Sunset Ember** in Settings.
7. **Home Page Refresh Button (All Platforms):** One tap checks connection health, re-scans Wi-Fi/Bluetooth, refreshes LAN IP, and verifies Notification Access binding.
8. **Notification Panel Improvements:** Added `EXTRA_BIG_TEXT` / `EXTRA_TEXT_LINES` extraction, automatic `requestRebind()` recovery when Android drops the listener, and **Send Test Notification / Alert** buttons.
9. **Fixed Repeated "Copied" Toast on Phone:** Stopped the PC from re-sending old clipboard text on every reconnect, deduplicated `setPrimaryClip` on Android, and switched phone → PC sync to the explicit **Send Clipboard to PC** button so no unwanted background prompts appear.

---

### Which File Should I Download?

| Platform | Recommended File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.5-Windows-x64-Setup.exe` | Standard setup wizard with optional firewall rule & autostart |
| **Windows Portable** | `LiteLink-v1.0.5-Windows-x64-Portable.zip` | No installer needed (includes `install.ps1`) |
| **Windows Standalone** | `LiteLink-v1.0.5-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.5-Linux-x64-Setup.run` | Interactive setup wizard with `ldd` compatibility check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.5-Linux-amd64.deb` | Includes desktop launcher & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.5-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Most Modern Phones)** | `LiteLink-v1.0.5-Android-arm64-v8a.apk` | Smallest signed release APK (~1.5 MB) |
| **Android (All Devices)** | `LiteLink-v1.0.5-Android-Universal.apk` | Universal signed release APK |

---

### Verify Your Download (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.5-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
