## LiteLink v1.0.10 — UI Polish & Android 16 Audio Control Fixes

Patch release fixing Desktop & Android UI layout/consistency bugs and improving PC-to-phone media/volume routing with live feedback (picked up automatically by the in-app updater).

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's Fixed in v1.0.10

- **Desktop UI Fixes & Airy Bento Polish:**
  - Full-height `104px` left navigation rail spanning cleanly top-to-bottom beside the workspace.
  - Pixel-centered `84×56` vector nav tiles with crisp hover highlights and corner pending badge.
  - Larger default window (`1120×720`, min `860×580`) with equal-height Bento rows (`Hero`/`Media` and `Transfer`/`Clipboard`/`Notifications`).
  - All 6 Media Remote buttons stay on **one single row** with live phone volume status feedback directly inside the card.
  - Notifications card uses a spacious 3-line layout so titles/bodies are never squeezed, plus rounded-full pill progress bars, rounded mini buttons, dashed dropzone borders, unified Soft-Depth shadows on every tab, and clearer Light-mode input contrast.
- **Android UI Fixes & Full Consistency:**
  - Unified **Connect, Files, Settings, and About** with `AiryCard` borders/elevation, rounded-full pill buttons, and Cobalt `FilterChip` tabs matching Home.
  - Removed the confusing duplicate phone battery line from the PC Hero card, fixed `Online` pill clipping on long PC names, added `40.dp` tactile top-bar buttons with ellipsis protection, and tuned Media Remote button sizing (`40.dp` / `46.dp`) for narrower phones.
- **Audio & Media Control Improvements:**
  - Added active `MediaSession` / `MediaController` control fallback via `NotificationListenerService` for play/pause, skip, and volume commands.
  - Added `ClientMessage::AudioFeedback` so the PC immediately shows the phone's real volume status (`Phone volume up: 5/15`) or OS restriction reason.
  - Added a transparent **Background Volume Control (Android 16+)** card in Android **Settings → Sync** with a 1-tap **Copy ADB Command** button for devices enforcing `CONTROL_AUDIO: foreground`.
- **Android In-Place Update Compatibility:** Bumped to `1.0.10` (`versionCode = 11`), signed with the permanent LiteLink release keystore.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.10-Windows-x64-Setup.exe` | Standard setup wizard with firewall profile choice & autostart |
| **Windows Portable** | `LiteLink-v1.0.10-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.10-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.10-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.10-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.10-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.10-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.10-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.10-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
