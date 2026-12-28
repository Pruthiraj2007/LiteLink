## LiteLink v1.0.3 — Full Ecosystem Polish, Website & Stability Update

Welcome to **LiteLink v1.0.3**, the latest stable release for **Windows, Linux, and Android**! Connect your phone and PC over local Wi-Fi — **no cloud servers, no accounts, ultra-low memory**.

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### Which File Should I Download?

| Platform | Recommended File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.3-Windows-x64-Setup.exe` | Standard setup wizard with optional firewall rule & autostart |
| **Windows Portable** | `LiteLink-v1.0.3-Windows-x64-Portable.zip` | No installer needed (includes `install.ps1`) |
| **Windows Standalone** | `LiteLink-v1.0.3-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.3-Linux-x64-Setup.run` | Interactive setup wizard with `ldd` compatibility check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.3-Linux-amd64.deb` | Includes desktop launcher & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.3-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Most Modern Phones)** | `LiteLink-v1.0.3-Android-arm64-v8a.apk` | Smallest signed release APK (~1.5 MB) |
| **Android (All Devices)** | `LiteLink-v1.0.3-Android-Universal.apk` | Universal signed release APK |

> **Android Play Protect Note:** Because LiteLink is downloaded directly from GitHub instead of the Play Store, Android may display an *"Unrecognized developer"* prompt. Tap **More details → Install anyway** (or use `adb install -r`). All APKs are permanently signed with the same release keystore so updates install smoothly in-place.

---

### What's New in v1.0.3

- **All-New Download Website:** Live OS auto-detection, Dark/Light theme, direct release downloads, copyable SHA-256 verification, and Play Protect setup guide.
- **Rock-Solid Connections & Reconnect:**
  - Android stays connected with the screen off using managed `WifiLock`, WebSocket keepalive pings, backoff reconnect, and a one-tap **Battery Optimization Exemption** setting.
  - Automatic DHCP IP recovery when your PC's Wi-Fi IP changes, plus instant disconnect on unpair.
  - Reopening LiteLink while it runs in the tray reliably restores the main window on both Windows and Linux.
- **Two-Way Clipboard Sync (Windows, Linux/Wayland & Android):**
  - Persistent clipboard owner thread fixes Linux Wayland/X11 losing pasted text immediately.
  - Automatic foreground clipboard sync on Android, **Send Clipboard to PC** button, and Share Sheet text support.
- **Polished UI/UX & Media Controls:**
  - Crisp **vector icon buttons** with tooltips for the Desktop Media Player.
  - Redesigned **Files** view with file-type badges, real progress bars, truncated filenames with tooltips, and `Open` / `Open Folder` buttons.
  - Crisp integer-scaled QR code with white quiet zone on both Dark & Light themes, pinned sidebar, `← Home` navigation, and **Muted Apps** Unmute list in Settings.
  - Adaptive Android launcher icon, readable light-theme status bar icons, and Android 13+ Restricted Settings guidance.
- **Security & Verified Updates:**
  - Cryptographically random 6-digit pairing PIN with TTL, constant-time comparison, and rate limiting.
  - Fail-closed SHA-256 verified in-app updater (strict 64-char hex, HTTPS-only redirects) and atomic `config.json` saves with backup.
  - Android 10+ `MediaStore.Downloads` saving and Android 15 foreground service timeout compliance.

---

### Verify Your Download (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.3-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
