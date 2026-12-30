## LiteLink v1.0.12 — Live-Verified Android Pixel Polish & Sync Reliability

Patch release shipping all pixel-level fixes verified directly on **vivo V2502 (Android 16 / OriginOS 6, `1080×2392`)** on top of the `v1.0.10` Soft-Depth / Airy Bento overhaul and `MediaController` audio fallback. *(Supersedes unpublished `v1.0.11`, fixing an indeterminate `LinearProgressIndicator` Compose compile error.)*

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's Fixed in v1.0.12

- **Android Build Fix:** Removed unsupported `drawStopIndicator` from the indeterminate `LinearProgressIndicator` overload in `Components.kt` (Material 3 `1.3.x`).
- **PC Hero Card:** Moved the `Online` / `Offline` pill next to `IP:port` so long PC names (`DESKTOP-7EKBMKJ`) display in full without truncation or badge wrapping.
- **Unmistakable Volume Buttons:** Replaced near-identical Material `VolumeDown` / `VolumeUp` glyphs with crisp speaker **`−`** / **`+`** step icons.
- **Smooth Pill Progress Bars:** Removed the Material 3 gap and stop dot from PC battery, Phone battery, and transfer progress bars so they match the clean Stitch rounded-pill aesthetic.
- **Connect Tab Polish:** Already-paired PCs under **Nearby PCs on Wi-Fi** now show a **`Paired`** / **`Saved`** badge instead of a duplicate `Pair` button, and the scanning spinner is clearly visible.
- **Settings Swatch Ring:** Added a crisp outer ring to the selected theme swatch circle in **Settings → Appearance**.
- **Android In-Place Update Compatibility:** Bumped to `1.0.12` (`versionCode = 13`), signed with the permanent LiteLink release keystore.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.12-Windows-x64-Setup.exe` | Standard setup wizard with firewall profile choice & autostart |
| **Windows Portable** | `LiteLink-v1.0.12-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.12-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.12-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.12-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.12-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.12-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.12-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.12-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
