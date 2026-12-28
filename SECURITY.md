<div align="center">

<img src="assets/logo.svg" alt="LiteLink Logo" width="84" height="84" />

# Security Policy

**Local-First Isolation • Verifiable Releases • Zero Cloud Relay**

[![License: MIT](https://img.shields.io/badge/License-MIT-E07A2B?style=for-the-badge)](LICENSE)
[![Security Contact](https://img.shields.io/badge/Report%20Vulnerability-pruthirajlenka.rion%40gmail.com-D14836?style=for-the-badge&logo=gmail&logoColor=white)](mailto:pruthirajlenka.rion@gmail.com)

</div>

---

## Supported Versions

Active security patches are delivered for the current stable release branch:

| Version | Status | Coverage |
| :---: | :--- | :--- |
| **v1.0.x** | Active Support | Security fixes, updater & dependency hardening |
| **v0.5.x** | Security Fixes Only | Critical fixes only |
| **< v0.5.0** | Unsupported | End of life |

---

## Reporting a Vulnerability

If you discover a security vulnerability in **LiteLink**, please report it responsibly:

1. **Do not** disclose the issue publicly in GitHub issues, pull requests, or social media prior to remediation.
2. Email a reproducible report to **[pruthirajlenka.rion@gmail.com](mailto:pruthirajlenka.rion@gmail.com)** including:
   - Affected surface (`litelink-core`, `litelink-desktop`, `android/`, installer scripts, or release packaging)
   - Reproduction steps or a minimal proof of concept
   - Assessed impact (e.g., token bypass, path traversal, updater tampering)

You will receive an acknowledgment within **72 hours**, and a fix or mitigation plan will be coordinated privately before public disclosure.

---

## Security Architecture & Defenses

### 1. Local-First Authentication
- **Per-Device 192-bit Tokens**: Each paired phone receives a unique cryptographically random token stored in `config.json`. Authenticated `/api/*` endpoints and `/ws` verify tokens with **constant-time comparison** (`constant_time_eq`).
- **Rotatable QR & Rate-Limited PINs**: QR secrets rotate on demand; 6-digit PINs enforce TTL, per-IP/global rate limits, and lockout/rotation on repeated failures or success. Pending pairing requests expire after `300s`.

### 2. File & Memory Hardening
- **Path-Traversal Protection**: Uploaded filenames pass `sanitize_filename` (stripping separators, control characters, forbidden Windows characters, and reserved device names) and never overwrite existing files (`unique_destination_path`).
- **Bounded Resources**: Pairing JSON is capped at `64 KB`, clipboard text at `512 KB`, and file uploads/downloads stream with a constant `64 KB` buffer.

### 3. Loopback-Only Control Endpoints
- `/api/internal/show` and `/api/internal/handoff` strictly reject non-loopback callers (`403 Forbidden`).
- `/api/internal/handoff` only stops `--headless` instances (`409 Conflict` for GUI processes).

### 4. Cryptographically Verified Releases
- Desktop updater validates HTTPS GitHub origins and enforces exact **SHA-256 verification against `SHA256SUMS.txt`** before launching any downloaded installer.
- Android release APKs require explicit signing credentials in `android/key.properties` (or `ANDROID_KEYSTORE_*` CI secrets); silent debug fallback is disabled.

### 5. Known Limitations
- Traffic between phone and PC currently uses **plain HTTP/WS** on local Wi-Fi. **Use LiteLink only on trusted private networks.** Self-signed TLS (HTTPS/WSS) with QR fingerprint pinning is planned on [docs/ROADMAP.md](docs/ROADMAP.md).

---

<div align="center">
  <p><strong>Built by <a href="https://github.com/Pruthiraj2007">Pruthiraj Lenka</a></strong></p>
  <p>
    <a href="README.md">README</a> •
    <a href="CONTRIBUTING.md">Contributing</a> •
    <a href="LICENSE">MIT License</a>
  </p>
</div>
