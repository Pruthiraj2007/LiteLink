# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.4.x` | Yes |
| `0.3.x` | Security fixes only |
| `< 0.3.0` | No |

## Security Architecture

LiteLink is built for **trusted local Wi-Fi networks** with defense-in-depth protections:

- **Per-device persistent authentication:** Each paired phone receives a unique cryptographically random **192-bit token** (`config.json`). Every `/api/*` endpoint (except discovery `/api/info` and pairing handshakes) and `/ws` requires a valid token checked with **constant-time comparison** (`constant_time_eq`).
- **Rotatable QR pairing token:** Clicking **Refresh QR** invalidates the previous QR secret immediately. Unpairing a device revokes its token and disconnects its WebSocket session.
- **Path-traversal & filename hardening:** Uploaded filenames are sanitized (`sanitize_filename`) to strip directory separators, control characters, invalid Windows characters, and reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1–9`, `LPT1–9`), and never overwrite existing files (`unique_destination_path`).
- **Loopback-only window focus endpoint:** `/api/internal/show` strictly rejects non-loopback callers (`403 Forbidden`).
- **Bounded memory caps:** Clipboard payloads are capped at `512 KB`, and file uploads/downloads stream with a constant `64 KB` buffer to prevent memory exhaustion on large files.
- **Zero telemetry / zero cloud:** All data travels directly between your own devices over your local network.

## Known Limitations (v0.4.x)

- Traffic between your phone and PC currently uses **plain HTTP/WS** on your local Wi-Fi network. **Use LiteLink only on trusted private networks.** Self-signed TLS (HTTPS/WSS) with certificate fingerprint pinning inside the QR code is planned on [docs/ROADMAP.md](docs/ROADMAP.md).
- Debug Android builds generated in CI use ephemeral debug signing keys; do not distribute unsigned debug APKs publicly.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, email **pruthirajlenka.rion@gmail.com** with:
- A clear description of the issue and affected version
- Steps to reproduce or proof of concept
- Potential impact

You will receive an acknowledgment within **72 hours**, and a fix or mitigation plan will be coordinated privately before public disclosure.
