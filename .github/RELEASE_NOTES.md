## LiteLink v1.0.14 — Paired Device Renaming, Transfer Cancel, Minimal Notification Hub & 5 Battery Designs

Patch release adding custom paired device nicknames, instant bidirectional file transfer cancellation, a streamlined Android Notification Center Control Hub with always-visible buttons, and 5 selectable PC battery indicator designs.

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's New in v1.0.14

- **Paired Device Renaming (Desktop & Android):** Give paired devices custom local nicknames with 1-tap **Reset** from **Connect** or **Settings** — survives remote device info updates and re-pairs without dropping your WebSocket.
- **Bidirectional File Transfer Cancellation (Desktop & Android):** Stop active uploads or downloads instantly from **Home**, **Files**, the Desktop **status strip**, or the Android **Notification Shade**; cancels the peer side and deletes partial files automatically.
- **Minimal Android Notification Center Hub:** Shows only your **PC name + PC battery indicator** when idle (no phone battery, no clipboard preview, no duplicate app name). Action buttons (**Push Clip**, **Send File**, **Ring PC** when connected; **Reconnect**, **Connect**, **Refresh** when offline; **Pair PC** when unpaired; **Cancel** during transfers) are always visible, alongside an automatic **PC Media Controls** card (**Prev / Play-Pause / Next**).
- **5 Selectable PC Battery Designs (Android):** Pick **Airy Bar**, **Circular Ring**, **Fuel Cells**, **Battery Icon**, or **Fill-Sweep Pill** with live previews in **Settings → Appearance** — updates both **Home** and the **Notification Shade** immediately (auto-adapting to dark/light themes).
- **Android Beta Variant & Polish:** Added side-by-side `beta` buildType (`dev.litelink.android.beta`), missing `mute` support in `NotificationMirrorService.tryControlActiveMedia`, and dynamic `BuildConfig.APPLICATION_ID` in the Android 16 ADB helper.
- **Android In-Place Update Compatibility:** Bumped to `1.0.14` (`versionCode = 15`), signed with the permanent LiteLink release keystore.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.14-Windows-x64-Setup.exe` | Standard setup wizard with firewall profile choice & autostart |
| **Windows Portable** | `LiteLink-v1.0.14-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.14-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.14-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.14-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.14-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.14-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.14-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.14-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
