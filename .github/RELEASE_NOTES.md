## LiteLink v1.0.0 — Fast, Lightweight Phone-to-PC Ecosystem

Welcome to **LiteLink v1.0.0**, our first stable release for **Windows, Linux, and Android**! LiteLink connects your Android phone to your PC over local Wi-Fi — with **zero cloud servers, zero accounts, and a tiny memory footprint**.

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### Which File Should I Download?

| Platform | Recommended File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.0-Windows-x64-Setup.exe` | Standard setup wizard with optional firewall rule & autostart |
| **Windows Portable** | `LiteLink-v1.0.0-Windows-x64-Portable.zip` | No installer needed (includes `install.ps1`) |
| **Windows Standalone** | `LiteLink-v1.0.0-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.0-Linux-x64-Setup.run` | Interactive setup wizard with `ldd` compatibility check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.0-Linux-amd64.deb` | Includes desktop launcher & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.0-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Most Modern Phones)** | `LiteLink-v1.0.0-Android-arm64-v8a.apk` | Smallest signed release APK (~1.5 MB) |
| **Android (All Devices)** | `LiteLink-v1.0.0-Android-Universal.apk` | Universal signed release APK |

> **Note for Android users (Google Play Protect):** Because LiteLink is distributed directly from GitHub instead of the Google Play Store, Android may show an *"Unrecognized developer"* warning. Tap **More details → Install anyway** to install normally (or install via `adb install -r`). Every APK is permanently signed with the same release key so future updates install smoothly in-place.

---

### What's New & Fixed in v1.0.0

- **All-New Download Website:** Live OS auto-detection, Dark/Light theme, direct release downloads, copyable SHA-256 verification, and Play Protect setup guide at `pruthiraj2007.github.io/LiteLink`.
- **Rock-Solid Connections & Reconnect:**
  - Android stays connected when the screen turns off with managed `WifiLock`, WebSocket keepalive pings, resilient backoff reconnect, and a one-tap **Battery Optimization Exemption** setting.
  - Automatic DHCP IP recovery when your PC's Wi-Fi IP changes, plus instant clean disconnect on unpair.
  - Reopening LiteLink while it runs in the background/tray reliably restores the main window on both Windows and Linux.
- **Two-Way Clipboard Sync (Windows, Linux/Wayland & Android):**
  - Fixed Linux Wayland/X11 losing clipboard ownership immediately after copying from Android.
  - Added automatic foreground clipboard sync on Android, a prominent **Send Clipboard to PC** button, and Share Sheet text support.
- **Polished UI/UX & Media Controls:**
  - Desktop media player now uses crisp **vector icon buttons** with tooltips instead of text labels.
  - Redesigned **Files** view with file-type badges, real upload/download progress bars, middle-ellipsis filenames with hover tooltips, and `Open` / `Open Folder` buttons.
  - Crisp integer-scaled QR code with clean white quiet zone on both Dark & Light themes, plus a pinned sidebar and `← Home` navigation.
  - **Muted Apps** management list in Settings, Android 13+ Restricted Settings guidance, adaptive Android launcher icon, and readable light-theme status bar icons.
- **Linux Compatibility (Arch / Omarchy / Wayland):**
  - Completely removed the hard `libxdo.so.3` dependency — runs cleanly on rolling-release distros shipping `libxdo.so.4` and Wayland desktops.
  - Added an `ldd` preflight check to `Setup.run` with distro-specific install hints.
- **Stronger Security & Verified Updates:**
  - Cryptographically random 6-digit pairing PINs with TTL, constant-time comparison, and rate limiting.
  - Fail-closed SHA-256 verified in-app GitHub Releases updater with HTTPS-only redirects and strict 64-character hex validation.
  - Atomic `config.json` saves with automatic backup, Android 10+ `MediaStore.Downloads` saving, and Android 15 foreground service timeout compliance.

---

### Verify Your Download (SHA-256)

Every release includes `SHA256SUMS.txt`. To verify:

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.0-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

Future bug fixes will ship cleanly as patch releases (`v1.0.1`, `v1.0.2`, …).
