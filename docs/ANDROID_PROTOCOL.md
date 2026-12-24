# LiteLink Wire Protocol (v1)

Specification for building the Kotlin Android companion app (or any custom client).

## Discovery (UDP Broadcast)
- Desktop broadcasts JSON every **3 seconds** to `255.255.255.255:47891`:
```json
{
  "app": "litelink",
  "protocol_version": 1,
  "device_name": "MY-PC",
  "port": 47890
}
```

## Authentication
1. **QR Code** encodes: `http://<ip>:<port>/?token=<auth_token>`
2. **Manual PIN Pairing**:
   - `POST /api/pair`
   - Body: `{ "pin": "123456", "device_name": "vivo X200" }`
   - Response (`200 OK`): `{ "ok": true, "token": "<hex>", "device_name": "MY-PC", "protocol_version": 1 }`
3. Pass the token on all subsequent requests using either:
   - Header: `X-LiteLink-Token: <auth_token>` (preferred for native apps)
   - Query param: `?token=<auth_token>` (fallback for browsers/WebSockets)

## REST Endpoints

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/status` | Server name, connected client count, file counts, clipboard toggle |
| `GET` | `/api/files` | JSON array of `SharedFileInfo` currently offered by PC |
| `GET` | `/api/files/:id` | Streams file bytes directly from disk (`application/octet-stream`) |
| `PUT` | `/api/upload?name=<encoded>` | Raw binary body streamed straight to PC `Downloads/LiteLink/` |
| `POST` | `/api/clipboard` | `{ "text": "..." }` fallback if WebSocket isn't open |

## WebSocket (`/ws?token=<auth_token>`)

### Client → Server
- Device metadata (send right after connecting):
  `{ "type": "device_info", "name": "vivo X200", "platform": "android" }`
- Push clipboard text to PC:
  `{ "type": "clipboard_set", "text": "Hello PC" }`
- Forward Android notification (`NotificationListenerService`):
  `{ "type": "notification", "app": "WhatsApp", "title": "Alex", "body": "On my way" }`
- Keepalive ping:
  `{ "type": "ping", "timestamp_unix": 1735050000 }`

### Server → Client
- `{ "type": "hello", "device_name": "...", "protocol_version": 1, "auto_sync_clipboard": true }`
- `{ "type": "clipboard_update", "text": "...", "source": "pc", "timestamp_unix": ... }`
- `{ "type": "shared_files_snapshot", "files": [ ... ] }`
- `{ "type": "file_offered", "file": { "id": "...", "name": "...", "size": 1234, "added_unix": ... } }`
- `{ "type": "file_removed", "id": "..." }`
- `{ "type": "file_received", "file": { "name": "...", "size": 1234, "saved_path": "...", "received_unix": ... } }`
- `{ "type": "pong", "timestamp_unix": ... }`
