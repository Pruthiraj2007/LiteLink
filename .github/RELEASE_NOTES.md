## LiteLink v1.0.6 — Cross-Platform Stability, Uninstall & Android Fixes

Maintenance release fixing critical bugs across **Android**, **Linux**, and **Windows**.

---

### What's Fixed in v1.0.6

#### Android
1. **Fixed instant launch crash on API 26+:** Replaced `painterResource(id = R.mipmap.ic_launcher)` (`<adaptive-icon>`, unsupported by Compose `painterResource`) with a rounded gradient `Box` and untinted `R.drawable.ic_launcher_foreground` vector.
2. **Fixed Linux & macOS discovery:** Accepted all desktop platforms (`platform != "android" && platform != "ios"`) instead of filtering strictly for `"windows"`.
3. **Fixed stale paired state & pairing timeout:** Added `pairedPcInitialized` so unpairing and `401` revocations clear UI state immediately; handled `"not_found"` responses immediately instead of waiting 90 seconds.
4. **Hardened Android 14/15 foreground service:** Guarded `startForeground` / `startForegroundService` against `SecurityException` and `ForegroundServiceStartNotAllowedException`, added `stopForeground` in `onTimeout`, and guarded nullable notification extras and media-key dispatch.

#### Linux
5. **Fixed headless → GUI lock conflict:** Launching `litelink-desktop` while `litelink.service` (`--headless`) runs now gracefully hands off via loopback `POST /api/internal/handoff` (`GET /api/internal/show` reports `{"mode":"gui"|"headless"}`) instead of silently exiting `0`.
6. **Fixed uninstall & upgrade (`install.sh` & `build-deb.sh`):** Fixed the 15-character Linux `comm` limit bug (`pkill -x "litelink-desktop"` never matched `litelink-deskto`), stopped `litelink.service` before replacing binaries, added `daemon-reload` / `reset-failed`, and added `DEBIAN/prerm` + `postrm` with `libwayland-client0` in `Depends:`.
7. **Fixed default hostname:** Reads `/etc/hostname` and `/proc/sys/kernel/hostname` on Linux instead of defaulting to `"Windows-PC"`.
8. **Enabled Wayland clipboard & expanded terminal list:** Enabled `arboard`'s `wayland-data-control` feature on Linux, removed the unsafe `unwrap()`, added `foot`, `ghostty`, `wezterm`, and `xfce4-terminal` to the updater, and cleared the unused `InstanceGuard` warning.

#### Windows
9. **Fixed uninstall leaving background processes & autostart behind:** Added forced `taskkill.exe /F /T /IM litelink-desktop.exe` before install/uninstall, unconditional deletion of `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\LiteLink` (even when enabled in-app), `[UninstallDelete]` for `{app}`, and a 2-second exit-wait loop in `install.ps1`.

#### Docs & CI
10. Rewrote and unified all Markdown documentation for `v1.0.6` and updated `.github/workflows/android-apk.yml` to fail clearly when release signing secrets are missing.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.6-Windows-x64-Setup.exe` | Standard setup wizard with optional firewall rule & autostart |
| **Windows Portable** | `LiteLink-v1.0.6-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.6-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.6-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.6-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.6-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.6-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.6-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.6-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
