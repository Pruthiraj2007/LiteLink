# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `1.0.x` | Yes |
| `0.5.x` | Security fixes only |
| `< 0.5.0` | No |

---

## Security Architecture

LiteLink is built for **trusted local Wi-Fi networks** with defense-in-depth protections:

- **Per-device persistent authentication:** Each paired phone receives a unique cryptographically random **192-bit token** stored in `config.json`. Authenticated `/api/*` endpoints and `/ws` verify tokens with **constant-time comparison** (`constant_time_eq`).
- **Hardened pairing & PIN flows:** QR tokens are rotatable, 6-digit PINs are cryptographically generated with TTL, per-IP/global rate limiting, and lockout/rotation on repeated failures or success. Pending pairing requests expire after `300s`.
- **Path-traversal & filename hardening:** Uploaded filenames are sanitized (`sanitize_filename`) to strip directory separators, control characters, invalid Windows characters, and reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1–9`, `LPT1–9`), and never overwrite existing files (`unique_destination_path`).
- **Loopback-only control endpoints:** `/api/internal/show` and `/api/internal/handoff` strictly reject non-loopback callers (`403 Forbidden`). `/api/internal/handoff` only acts when the running process is in `--headless` mode (`409 Conflict` for GUI instances).
- **Scoped body limits & constant streaming:** Pairing JSON is capped at `64 KB`, clipboard payloads at `512 KB`, and file uploads/downloads stream with a constant `64 KB` buffer.
- **Release integrity:** Desktop updater verifies `SHA256SUMS.txt` over HTTPS before launching any downloaded installer; Android release APKs require explicit signing keys.
- **Zero telemetry / zero cloud:** All data travels directly between your own devices over local Wi-Fi.

---

## Known Limitations

- Traffic between your phone and PC currently uses **plain HTTP/WS** on local Wi-Fi. **Use LiteLink only on trusted private networks.** Self-signed TLS (HTTPS/WSS) with QR fingerprint pinning is planned in [docs/ROADMAP.md](docs/ROADMAP.md).

---

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, email **pruthirajlenka.rion@gmail.com** with:

- A clear description of the issue and affected version
- Steps to reproduce or proof of concept
- Potential impact

You will receive an acknowledgment within **72 hours**, and a fix or mitigation plan will be coordinated privately before public disclosure.
