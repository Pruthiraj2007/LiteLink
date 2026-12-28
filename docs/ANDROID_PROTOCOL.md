# LiteLink Wire Protocol (v1)

Complete specification matching `crates/litelink-desktop/src/server.rs` and `crates/litelink-core/src/protocol.rs`.

## Constants & Defaults

| Constant | Value | Notes |
| --- | --- | --- |
| HTTP / WebSocket Port | `47890` | Bound to `0.0.0.0:47890` |
| UDP Discovery Port | `47891` | Broadcast on LAN every 3 seconds |
| `PROTOCOL_VERSION` | `1` | Returned in discovery, pairing, status & `hello` |
| `MAX_CLIPBOARD_BYTES` | `512 KB` | `524,288` bytes cap on clipboard text |
| `STREAM_BUFFER_BYTES` | `64 KB` | Constant disk/network buffer for file streaming |

---

## Discovery

### 1. UDP Broadcast (`255.255.255.255:47891`)
Both desktop and Android broadcast `DiscoveryBeacon` JSON:

```json
{
  "app": "litelink",
  "protocol_version": 1,
  "device_id": "pc-xxxxxxxx",
  "device_name": "MY-PC",
  "model": "Windows PC",
  "platform": "windows",
  "port": 47890
}
```

### 2. Active Subnet Probe (`GET /` or `GET /api/info`)
Unauthenticated endpoint used by active Wi-Fi subnet scanning and manual IP lookup to verify a host is a LiteLink instance:

```json
{
  "service": "litelink",
  "device_name": "MY-PC",
  "device_id": "pc-xxxxxxxx",
  "port": 47890,
  "protocol_version": 1,
  "mode": "native-ecosystem"
}
```

---

## Pairing & Authentication

LiteLink supports **3 pairing flows**. All three issue a persistent per-device **192-bit hex auth token** stored in the paired-device registry and verified in constant time.

> **Security hardening notes:** Pairing JSON bodies are size-limited (`64 KB`). The 6-digit PIN is cryptographically generated with a TTL, constant-time comparison, per-IP/global rate limiting, lockout/rotation on repeated failures or success. Pending pairing requests expire after **300 seconds**.

### Flow A — Instant QR Code Pairing (`POST /api/pair/qr`)
The PC QR code encodes `http://<ip>:<port>/?token=<qr_pair_token>` (or equivalent metadata). After scanning:

- **Request** (`QrPairRequest`):
```json
{
  "qr_token": "<rotatable_qr_token>",
  "device_id": "android-xxxxxxxx",
  "device_name": "vivo X200",
  "model": "V2415",
  "platform": "android"
}
```
- **Response** (`200 OK`, `QrPairResponse`):
```json
{
  "ok": true,
  "token": "<persistent_192bit_token>",
  "pc_name": "MY-PC",
  "pc_device_id": "pc-xxxxxxxx",
  "protocol_version": 1
}
```
- **Error** (`400 Bad Request` / `401 Unauthorized`): `{ "ok": false, "error": "..." }`

### Flow B — 6-Digit Pairing PIN (`POST /api/pair/pin`)
Uses the same `QrPairRequest` / `QrPairResponse` schema, passing the 6-digit PIN shown on the PC in `qr_token` (spaces are stripped).

### Flow C — Request & Approve (`POST /api/pair/request` + `GET /api/pair/status/:request_id`)
1. Phone initiates pairing without scanning a QR code:
   - **Request** (`PairInitRequest`):
   ```json
   {
     "device_id": "android-xxxxxxxx",
     "device_name": "vivo X200",
     "model": "V2415",
     "platform": "android"
   }
   ```
   - **Response** (`200 OK`, `PairInitResponse`):
   ```json
   {
     "request_id": "<uuid>",
     "verification_code": "123456",
     "pc_name": "MY-PC",
     "pc_device_id": "pc-xxxxxxxx"
   }
   ```
2. Phone polls `GET /api/pair/status/:request_id` until resolved (`PairStatusResponse`, tagged by `"status"`):
   - `{ "status": "pending", "verification_code": "123456" }`
   - `{ "status": "approved", "token": "<persistent_token>", "pc_name": "MY-PC", "pc_device_id": "pc-xxxxxxxx", "protocol_version": 1 }`
   - `{ "status": "rejected" }`
   - `{ "status": "not_found" }` (also returned after the 300s TTL expires)

### Passing the Auth Token
- **REST endpoints:** Pass the header `X-LiteLink-Token: <auth_token>`. (Preferred — and strictly required on REST routes after security hardening.)
- **WebSocket (`/ws`):** Pass `X-LiteLink-Token: <auth_token>` header, or `?token=<auth_token>` query parameter fallback.

---

## REST Endpoints

| Method | Path | Auth | Body / Query | Response |
| --- | --- | :---: | --- | --- |
| `GET` | `/` | No | — | Service discovery JSON (`service: "litelink"`) |
| `GET` | `/api/info` | No | — | Same as `GET /` |
| `GET` | `/api/internal/show` | Loopback only | — | `200 OK` (brings tray window to front); `403` for non-loopback |
| `POST` | `/api/pair/qr` | No | `QrPairRequest` | `QrPairResponse` |
| `POST` | `/api/pair/pin` | No | `QrPairRequest` (`qr_token` = 6-digit PIN) | `QrPairResponse` |
| `POST` | `/api/pair/request` | No | `PairInitRequest` | `PairInitResponse` |
| `GET` | `/api/pair/status/:request_id` | No | — | `PairStatusResponse` |
| `GET` | `/api/status` | Yes | — | `StatusResponse` (`device_id`, `device_name`, `protocol_version`, `connected_clients`, `shared_file_count`, `received_file_count`, `auto_sync_clipboard`) |
| `GET` | `/api/files` | Yes | — | `SharedFileInfo[]` (`id`, `name`, `size`, `added_unix`, `auto_send`) |
| `GET` | `/api/files/:id` | Yes | — | Binary stream (`application/octet-stream`, 64 KB buffer, `Content-Length`, RFC 5987 UTF-8 `Content-Disposition`) |
| `PUT` | `/api/upload` | Yes | `?name=<encoded>` or `X-File-Name` header; raw streaming body (no global body limit on this route) | `201 Created` with `ReceivedFileInfo` (`name`, `size`, `saved_path`, `received_unix`, `from_device`) |
| `POST` | `/api/clipboard` | Yes | `{ "text": "..." }` (max `MAX_CLIPBOARD_BYTES`) | `200 OK` `{ "ok": true }` |

---

## WebSocket (`/ws?token=<auth_token>`)

All frames are UTF-8 JSON tagged with `"type"` (`snake_case`). Incoming text frames larger than `MAX_CLIPBOARD_BYTES + 4096` are ignored. The server sends periodic `pc_telemetry` updates (every 20 s) plus protocol keepalive pings/idle timeouts.

### Client → Server (`ClientMessage`)

| `type` | Payload Fields | Purpose |
| --- | --- | --- |
| `device_info` | `name`, `model?`, `platform` | Register/update connected device metadata |
| `clipboard_set` | `text` | Push clipboard text to PC (updates system clipboard & broadcasts if `auto_sync_clipboard` is enabled) |
| `telemetry` | `battery_percent?`, `is_charging?`, `charging_speed?` (`"fast"` \| `"normal"` \| `"none"`), `charging_watts?`, `plugged_type?` (`"ac"` \| `"usb"` \| `"wireless"`), `temp_c?`, `wifi_ssid?`, `ringer_mode?` (`"normal"` \| `"vibrate"` \| `"silent"`), `dnd_enabled?` | Live phone battery, charging & status telemetry |
| `media_update` | `title`, `artist`, `playing` | Current phone media playback metadata |
| `notification` | `id`, `app`, `package_name?`, `title`, `body` | Forward Android notification to PC (respects per-app mute list using `package_name`/`app`) |
| `notification_removed` | `id` | Two-way dismissal when notification is cleared on phone |
| `ring_pc` | *(none)* | Play audible chime & show toast on PC |
| `pc_media_command` | `action` (`"play_pause"` \| `"next"` \| `"prev"` \| `"vol_up"` \| `"vol_down"` \| `"mute"`) | Control PC media playback & system volume |
| `ping` | `timestamp_unix` | Client keepalive ping; server replies with `pong` |

### Server → Client (`ServerMessage`)

| `type` | Payload Fields | Purpose |
| --- | --- | --- |
| `hello` | `device_id`, `device_name`, `protocol_version`, `auto_sync_clipboard` | Sent immediately after WebSocket upgrade |
| `pc_telemetry` | `battery_percent?`, `is_charging`, `on_ac_power` | Sent on connect and every 20 seconds |
| `clipboard_update` | `text`, `source`, `timestamp_unix` | Broadcast when clipboard changes on PC or another paired device |
| `shared_files_snapshot` | `files: SharedFileInfo[]` | Initial snapshot of files currently offered by PC |
| `file_offered` | `file: SharedFileInfo` | New file offered by PC (drag & drop or `Outbox/` watcher) |
| `file_removed` | `id` | Previously offered file was removed |
| `file_received` | `file: ReceivedFileInfo` | Broadcast when an upload completes on PC |
| `dismiss_notification` | `id` | Two-way dismissal when user dismisses notification on PC |
| `ring_phone` | *(none)* | Trigger audible ring & vibration on phone |
| `media_command` | `action` (`"play_pause"` \| `"next"` \| `"prev"` \| `"vol_up"` \| `"vol_down"`) | Control phone media playback from PC |
| `request_clipboard_push` | *(none)* | Ask phone to push its current clipboard (e.g. from foreground/Quick Settings) |
| `unpaired` | *(none)* | Device token was removed on PC; server closes the socket |
| `pong` | `timestamp_unix` | Reply to client `ping` |

---

## Security Notes

- Traffic currently runs over plain **HTTP/WebSocket** on your local LAN — **use on trusted local Wi-Fi networks only**.
- Filenames on `/api/upload` are sanitized against path traversal and allocated safely without overwriting existing files.
- Clipboard history and payloads are bounded (`512 KB` max text, `25` history items) with SHA-256 echo-loop suppression.
- See [../SECURITY.md](../SECURITY.md) for the full security policy and planned self-signed TLS pinning.
