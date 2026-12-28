## LiteLink v1.0.8 — Windows & Linux Firewall Helper

Patch release delivering the **Windows & Linux Firewall Helper** through the in-app updater (bumps version from `v1.0.7` so existing installs automatically detect this update).

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's New & Fixed in v1.0.8

- **Windows Firewall Helper (Non-Blocking):** Automatically checks `TCP 47890` / `UDP 47891` inbound rules and whether your active Wi-Fi profile is marked **`Public`** (which previously blocked LiteLink on home Wi-Fi while working on Linux or hotspots).
- **1-Click `"Fix Firewall (Admin)"` Button:** Appears directly on Home, Connect, Settings, and Onboarding whenever rules are missing or blocked — runs a single standard UAC prompt with an optional checkbox to switch home Wi-Fi to `Private`, then immediately re-checks status.
- **Improved Windows Installers (`Setup.exe` & `install.ps1`):** Choose between **Private networks only** (default) or **Private & Public networks** during install, with clear warnings when your active Wi-Fi is `Public`.
- **Linux Firewall Action (`ufw` / `firewalld`):** Adds a background `pkexec` **`"Allow Ports"`** button alongside the copyable `sudo` command fallback.
- **Zero-Warning Clean Build:** All 16 workspace unit tests pass with 0 compiler warnings.
- **Android Compatibility:** Version bumped to `1.0.8` (`versionCode = 9`) signed with the same permanent release keystore for seamless in-place updates.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.8-Windows-x64-Setup.exe` | Standard setup wizard with firewall profile choice & autostart |
| **Windows Portable** | `LiteLink-v1.0.8-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.8-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.8-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.8-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.8-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.8-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.8-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.8-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
