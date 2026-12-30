## LiteLink v1.0.13 — Cross-Device Connectivity & Windows Bug Fixes

Combined Windows + Android reliability release fixing firewall detection, stale WebSocket sessions, background DHCP IP discovery, and Desktop UI polish.

🌐 **Download Website:** https://pruthiraj2007.github.io/LiteLink/

---

### What's Fixed in v1.0.13

- **Windows Firewall Helper:** `detect_windows_firewall` now validates program-scoped rules against the running `litelink-desktop.exe` path so stale rules from old builds cannot mask a blocked app; `Fix Firewall (Admin)` keeps `profile=private,public` so switching between home Wi-Fi and hotspot/`Public` profiles continues working.
- **Desktop Reconnect Stability:** Evicts stale half-open WebSocket entries for the same `device_id` on reconnect and selects the newest connection deterministically.
- **Wi-Fi Discovery Reliability:** Widened Desktop subnet probe TCP connect timeout from `220ms` to `500ms`, reused cached LAN IP in UDP beacons, and started Android's `DiscoveryClient.listenLoop` inside `LiteLinkService` (guarded against duplicate sockets) so background mode tracks PC DHCP IP changes.
- **Desktop Connect, Files & About Polish:** Added `Paired`/`Online` badges under **Nearby on Wi-Fi**, clarified **Phone request code** with a tooltip pointing to **Pair PIN**, widened the **Manual IP** field, unified the Files dashed dropzone border, and fixed **About** links to `Pruthiraj2007/LiteLink`.
- **Android In-Place Update Compatibility:** Bumped to `1.0.13` (`versionCode = 14`), signed with the permanent LiteLink release keystore.

---

### Download Artifacts

| Platform | File | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `LiteLink-v1.0.13-Windows-x64-Setup.exe` | Standard setup wizard with firewall profile choice & autostart |
| **Windows Portable** | `LiteLink-v1.0.13-Windows-x64-Portable.zip` | Portable bundle with `install.ps1` |
| **Windows Standalone** | `LiteLink-v1.0.13-Windows-x64.exe` | Single executable binary |
| **Linux (Any Distro / Arch / Wayland)** | `LiteLink-v1.0.13-Linux-x64-Setup.run` | Interactive wizard with `ldd` check |
| **Linux (Debian / Ubuntu / Mint)** | `LiteLink-v1.0.13-Linux-amd64.deb` | Includes launcher, `prerm`/`postrm` & systemd user service |
| **Linux Portable** | `LiteLink-v1.0.13-Linux-x64.tar.gz` | Archive with `install.sh` |
| **Android (Modern Phones)** | `LiteLink-v1.0.13-Android-arm64-v8a.apk` | Signed release APK (`arm64-v8a`) |
| **Android (Universal)** | `LiteLink-v1.0.13-Android-Universal.apk` | Universal signed release APK |

---

### Verify Checksums (SHA-256)

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash .\LiteLink-v1.0.13-Windows-x64-Setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```
