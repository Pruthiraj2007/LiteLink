## LiteLink v1.0.4 — Window Restore & Tray Wakeup Fix

Patch release fixing the issue where **LiteLink stayed hidden in the background** when clicking the tray icon or relaunching the app on **Windows and Linux**.

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's Fixed in v1.0.4
- **Instant Window Restore (Windows & Linux):** Relaunching LiteLink or clicking **Open LiteLink** / left-clicking the tray icon now immediately wakes the hidden event loop (`Visible(true)`, `Minimized(false)`, `Focus`, `request_repaint()`) and calls Win32 `ShowWindow(SW_RESTORE)` + `SetForegroundWindow` on Windows.
- **Responsive Tray Menus (Linux):** Keeps a lightweight `500 ms` tick while hidden so GTK tray events never freeze.
- **Instant Tray Quit:** Clicking **Quit LiteLink** from the system tray wakes and closes cleanly even when hidden.
- **Android Compatibility:** Version bumped to `1.0.4` (`versionCode = 5`) with the same permanent release signing key for seamless in-place updates.

---

### Which File Should I Download?

| Platform | Recommended File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.4-Windows-x64-Setup.exe` | Standard setup wizard with optional firewall rule & autostart |
| **Windows Portable** | `LiteLink-v1.0.4-Windows-x64-Portable.zip` | No installer needed (includes `install.ps1`) |
| **Windows Standalone** | `LiteLink-v1.0.4-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.4-Linux-x64-Setup.run` | Interactive setup wizard with `ldd` compatibility check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.4-Linux-amd64.deb` | Includes desktop launcher & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.4-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Most Modern Phones)** | `LiteLink-v1.0.4-Android-arm64-v8a.apk` | Smallest signed release APK (~1.5 MB) |
| **Android (All Devices)** | `LiteLink-v1.0.4-Android-Universal.apk` | Universal signed release APK |

---

### Verify Your Download (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.4-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
