## LiteLink v1.0.9 — Soft-Depth / Airy Bento UI & Live PC Media Info

Patch release bringing the **Soft-Depth / Airy Bento** design refresh, **live PC now-playing media metadata** on Android, and **hardened PC-to-phone volume controls** across Windows, Linux, and Android (automatically picked up by the in-app updater).

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's New & Fixed in v1.0.9

- **Soft-Depth / Airy Bento Theme (Desktop & Android):**
  - Updated **Daylight (Light)** and **Midnight (Dark)** palettes to the exact Stitch `DESIGN.md` / Bento Variant 1 tokens (`#F3F3FD` canvas, `#FFFFFF` cards & rail, `#C3C6D6` hairline edges, `#003FA3` / `#1D56C9` Cobalt accents, `#974900` / `#FFDBC7` warm Amber telemetry).
  - Switched fresh installs to **Daylight Light** by default *(all 7 studio themes remain available in Settings)* with a new 1-tap **Sun/Moon toggle** on both Desktop and Android.
  - Added the compact `104px` icon-over-label desktop navigation rail, rounded-full pill buttons, soft ambient Light-mode card elevation, and airy Bento layout across Home.
- **Live PC Media Name, App & Play/Pause Sync (Desktop → Android):**
  - Added `ServerMessage::PcMediaUpdate` with a native Windows SMTC reader (`windows 0.58` crate — zero PowerShell spawns) and Linux `playerctl` parser, polling **only while a phone is connected**.
  - Android's player card now shows the **track title**, **artist**, **source app badge** (e.g., Spotify, YMusic, Chrome, VLC), and live **Play/Pause** icon.
- **Hardened Android Remote Volume Control:**
  - Dispatches audio commands on the main thread, scales steps for OEMs with >30 volume steps, checks `isVolumeFixed` and `isStreamMute`, adds `adjustStreamVolume` ↔ `setStreamVolume` verification fallback, and surfaces exact status/error logs in **Recent Activity**.
  - *Note for Android 16 devices (e.g., OriginOS 6):* Android's Background Audio Hardening sets `CONTROL_AUDIO` to `foreground` by default, so OS-level background volume restrictions are now logged clearly rather than failing silently.
- **Android In-Place Update Compatibility:** Bumped to `1.0.9` (`versionCode = 10`) and signed with the permanent LiteLink release keystore.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.9-Windows-x64-Setup.exe` | Standard setup wizard with firewall profile choice & autostart |
| **Windows Portable** | `LiteLink-v1.0.9-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.9-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.9-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.9-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.9-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.9-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.9-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.9-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
