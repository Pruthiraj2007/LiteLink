use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path as StdPath, PathBuf};
use std::sync::atomic::Ordering;

use anyhow::{Context, Result};
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use litelink_core::config::PairedDevice;
use litelink_core::protocol::{
    ClientMessage, DeviceTelemetry, MediaState, PairInitRequest, PairInitResponse,
    PairStatusResponse, PhoneNotification, QrPairRequest, QrPairResponse, ReceivedFileInfo,
    ServerMessage, StatusResponse,
};
use litelink_core::security::sanitize_filename;
use litelink_core::{MAX_CLIPBOARD_BYTES, PROTOCOL_VERSION, STREAM_BUFFER_BYTES};
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio_util::io::ReaderStream;

use crate::clipboard::write_system_clipboard;
use crate::media::{handle_pc_media_command, trigger_pc_ring};
use crate::notifier::{handle_phone_notification, show_windows_toast};
use crate::security::is_valid_loopback_request;
use crate::state::{
    unix_now, AppState, PairApprovalState, PairRequestResult, PinVerifyResult, QrVerifyResult,
    TransferGuard, PAIRING_REQUEST_TTL_SECS,
};

const PAIRING_JSON_LIMIT_BYTES: usize = 64 * 1024;
const CLIPBOARD_JSON_LIMIT_BYTES: usize = MAX_CLIPBOARD_BYTES + 4096;
const MAX_WS_MESSAGE_BYTES: usize = MAX_CLIPBOARD_BYTES + 8192;
const WS_PING_INTERVAL_SECS: u64 = 25;
const WS_IDLE_TIMEOUT_SECS: u64 = 75;
const MAX_TRANSFER_ID_CHARS: usize = 128;

#[derive(serde::Serialize)]
struct UploadResponse {
    #[serde(flatten)]
    info: ReceivedFileInfo,
    saved_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    transfer_id: Option<String>,
}

pub async fn run_server(state: AppState) -> Result<()> {
    let port = state.config().port;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    let auth_rest = middleware::from_fn_with_state(state.clone(), require_header_auth);
    let auth_ws = middleware::from_fn_with_state(state.clone(), require_ws_auth);

    let pairing_routes = Router::new()
        .route("/api/pair/qr", post(pair_qr_handler))
        .route("/api/pair/pin", post(pair_pin_handler))
        .route("/api/pair/request", post(pair_request_handler))
        .layer(DefaultBodyLimit::max(PAIRING_JSON_LIMIT_BYTES));

    let clipboard_routes = Router::new()
        .route("/api/clipboard", post(post_clipboard_handler))
        .layer(DefaultBodyLimit::max(CLIPBOARD_JSON_LIMIT_BYTES))
        .route_layer(auth_rest.clone());

    let upload_routes = Router::new()
        .route("/api/upload", put(upload_file_handler))
        .layer(DefaultBodyLimit::disable())
        .route_layer(auth_rest.clone());

    let authed_routes = Router::new()
        .route("/api/status", get(status_handler))
        .route("/api/files", get(list_files_handler))
        .route("/api/files/:id", get(download_file_handler))
        .route_layer(auth_rest);

    let ws_routes = Router::new()
        .route("/ws", get(ws_handler))
        .route_layer(auth_ws);

    let app = Router::new()
        .route("/", get(root_info_handler))
        .route("/api/info", get(root_info_handler))
        .route("/api/internal/show", get(internal_show_handler))
        .route("/api/internal/handoff", post(internal_handoff_handler))
        .route("/api/pair/status/:request_id", get(pair_status_handler))
        .merge(pairing_routes)
        .merge(clipboard_routes)
        .merge(upload_routes)
        .merge(authed_routes)
        .merge(ws_routes)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("Failed to bind LiteLink server on {addr}"))?;

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .context("LiteLink HTTP/WebSocket server error")
}

/// Authenticate REST routes strictly via `x-litelink-token` BEFORE body/JSON extractors run.
async fn require_header_auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let Some(device) = authenticate_header(&state, req.headers()) else {
        return unauthorized();
    };
    req.extensions_mut().insert(device);
    next.run(req).await
}

/// Authenticate `/ws` via `x-litelink-token` or `?token=` BEFORE `WebSocketUpgrade` runs.
async fn require_ws_auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let query_token = req
        .uri()
        .query()
        .and_then(|q| extract_query_param(q, "token"));
    let Some(device) = authenticate_ws(&state, req.headers(), query_token.as_deref()) else {
        return unauthorized();
    };
    req.extensions_mut().insert(device);
    next.run(req).await
}

/// Loopback-only endpoint used by the single-instance guard to pop the existing
/// window back up from the system tray when the user relaunches LiteLink.
/// Reports whether the running instance is in `"headless"` or `"gui"` mode.
async fn internal_show_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !addr.ip().is_loopback()
        || !is_valid_loopback_request(&headers, &state.local_ipc_secret())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let is_headless = state.is_headless();
    if !is_headless {
        crate::single_instance::request_show();
    }
    let mode = if is_headless { "headless" } else { "gui" };
    (StatusCode::OK, Json(serde_json::json!({ "mode": mode }))).into_response()
}

/// Loopback-only endpoint used when a GUI launch replaces a running headless instance.
/// Signals the headless main loop to exit with code 0 so systemd `Restart=on-failure`
/// does not respawn it while the GUI acquires the single-instance lock.
async fn internal_handoff_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !addr.ip().is_loopback()
        || !is_valid_loopback_request(&headers, &state.local_ipc_secret())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !state.is_headless() {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "ok": false, "mode": "gui" })),
        )
            .into_response();
    }
    state.trigger_handoff();
    (
        StatusCode::OK,
        Json(serde_json::json!({ "ok": true, "mode": "headless" })),
    )
        .into_response()
}

fn platform_metadata() -> (&'static str, &'static str) {
    if cfg!(target_os = "windows") {
        ("Windows PC", "windows")
    } else if cfg!(target_os = "linux") {
        ("Linux PC", "linux")
    } else if cfg!(target_os = "macos") {
        ("Mac", "macos")
    } else {
        ("Desktop PC", std::env::consts::OS)
    }
}

async fn root_info_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let cfg = state.config();
    let (model, platform) = platform_metadata();
    Json(serde_json::json!({
        "service": "litelink",
        "device_name": cfg.device_name,
        "device_id": cfg.device_id,
        "model": model,
        "platform": platform,
        "port": cfg.port,
        "protocol_version": PROTOCOL_VERSION,
        "mode": "native-ecosystem"
    }))
}

/// Instant one-tap pairing when the phone scans the PC's QR code.
async fn pair_qr_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<QrPairRequest>,
) -> Response {
    if req.device_id.trim().is_empty() || req.device_name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Missing device details" })),
        )
            .into_response();
    }
    let paired = match state.pair_with_qr_token_checked(
        &addr.ip().to_string(),
        &req.qr_token,
        req.device_id.trim().to_string(),
        req.device_name.trim().to_string(),
        req.model.trim().to_string(),
        req.platform.trim().to_string(),
    ) {
        QrVerifyResult::Ok(dev) => dev,
        QrVerifyResult::InvalidOrExpired => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "ok": false, "error": "QR code expired or invalid — click Refresh QR on PC" })),
            )
                .into_response();
        }
        QrVerifyResult::RateLimited { retry_after_secs } => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, retry_after_secs.to_string())],
                Json(serde_json::json!({
                    "ok": false,
                    "error": format!("Too many QR pairing attempts. Try again in {retry_after_secs}s."),
                    "retry_after_secs": retry_after_secs
                })),
            )
                .into_response();
        }
    };

    let cfg = state.config();
    if cfg.show_toast_notifications {
        show_windows_toast(
            &format!("Paired with {}", paired.display_name()),
            "Your phone is now connected to LiteLink.",
        );
    }

    Json(QrPairResponse {
        ok: true,
        token: paired.token,
        pc_name: cfg.device_name,
        pc_device_id: cfg.device_id,
        protocol_version: PROTOCOL_VERSION,
    })
    .into_response()
}

/// Pair a device using the 6-digit Pairing PIN shown on the PC.
async fn pair_pin_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<QrPairRequest>,
) -> Response {
    if req.device_id.trim().is_empty() || req.device_name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Missing device details" })),
        )
            .into_response();
    }
    let paired = match state.pair_with_pin(
        &addr.ip().to_string(),
        &req.qr_token,
        req.device_id.trim().to_string(),
        req.device_name.trim().to_string(),
        req.model.trim().to_string(),
        req.platform.trim().to_string(),
    ) {
        PinVerifyResult::Ok(dev) => dev,
        PinVerifyResult::WrongPin {
            remaining_attempts,
            rotated,
        } => {
            let msg = if rotated {
                "Too many failed attempts — PIN rotated. Check your PC for the new PIN."
            } else {
                "Wrong 6-digit PIN"
            };
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "ok": false,
                    "error": msg,
                    "remaining_attempts": remaining_attempts,
                    "rotated": rotated
                })),
            )
                .into_response();
        }
        PinVerifyResult::RateLimited { retry_after_secs } => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, retry_after_secs.to_string())],
                Json(serde_json::json!({
                    "ok": false,
                    "error": format!("Too many pairing attempts. Try again in {retry_after_secs}s."),
                    "retry_after_secs": retry_after_secs
                })),
            )
                .into_response();
        }
    };
    let cfg = state.config();
    if cfg.show_toast_notifications {
        show_windows_toast(
            &format!("Paired with {}", paired.display_name()),
            "Your phone is now connected to LiteLink.",
        );
    }
    Json(QrPairResponse {
        ok: true,
        token: paired.token,
        pc_name: cfg.device_name,
        pc_device_id: cfg.device_id,
        protocol_version: PROTOCOL_VERSION,
    })
    .into_response()
}

/// Phone initiates one-time pairing. No QR scanning required — PC pops an approval card
/// showing the same 6-digit verification code as the phone.
async fn pair_request_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<PairInitRequest>,
) -> Response {
    if req.device_id.trim().is_empty() || req.device_name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Missing device_id or device_name" })),
        )
            .into_response();
    }

    let pending = match state.create_pairing_request_checked(
        &addr.ip().to_string(),
        req.device_id.trim().to_string(),
        req.device_name.trim().to_string(),
        req.model.trim().to_string(),
        req.platform.trim().to_string(),
    ) {
        PairRequestResult::Created(p) => p,
        PairRequestResult::RateLimited { retry_after_secs } => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, retry_after_secs.to_string())],
                Json(serde_json::json!({
                    "error": format!("Too many pending pairing requests. Try again in {retry_after_secs}s."),
                    "retry_after_secs": retry_after_secs
                })),
            )
                .into_response();
        }
    };
    let cfg = state.config();

    if cfg.show_toast_notifications && state.should_emit_pair_toast(&pending.device_id) {
        let display_name = state
            .paired_display_name(&pending.device_id)
            .unwrap_or_else(|| pending.device_name.clone());
        show_windows_toast(
            &format!("Pairing request: {display_name}"),
            &format!("Open LiteLink to verify code {}", pending.verification_code),
        );
    }

    Json(PairInitResponse {
        request_id: pending.request_id,
        verification_code: pending.verification_code,
        pc_name: cfg.device_name,
        pc_device_id: cfg.device_id,
    })
    .into_response()
}

/// Phone polls briefly until the user clicks Approve or Reject on the PC.
async fn pair_status_handler(
    State(state): State<AppState>,
    Path(request_id): Path<String>,
) -> Response {
    let cfg = state.config();
    let resp = state.with_lock(|d| {
        let now = unix_now();
        d.pending_pairings
            .retain(|_, p| now.saturating_sub(p.requested_unix) < PAIRING_REQUEST_TTL_SECS);
        match d.pending_pairings.get(&request_id) {
            None => PairStatusResponse::NotFound,
            Some(p) => match &p.status {
                PairApprovalState::Pending => PairStatusResponse::Pending {
                    verification_code: p.verification_code.clone(),
                },
                PairApprovalState::Approved { token } => PairStatusResponse::Approved {
                    token: token.clone(),
                    pc_name: cfg.device_name.clone(),
                    pc_device_id: cfg.device_id.clone(),
                    protocol_version: PROTOCOL_VERSION,
                },
                PairApprovalState::Rejected => PairStatusResponse::Rejected,
            },
        }
    });
    let status = if matches!(resp, PairStatusResponse::NotFound) {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::OK
    };
    (status, Json(resp)).into_response()
}

async fn status_handler(State(state): State<AppState>) -> Response {
    let resp = state.with_lock(|d| StatusResponse {
        device_id: d.config.device_id.clone(),
        device_name: d.config.device_name.clone(),
        protocol_version: PROTOCOL_VERSION,
        connected_clients: d.clients.len(),
        shared_file_count: d.offered_files.len(),
        received_file_count: d.received_files.len(),
        auto_sync_clipboard: d.config.auto_sync_clipboard,
    });
    Json(resp).into_response()
}

async fn list_files_handler(State(state): State<AppState>) -> Response {
    Json(state.offered_files_list()).into_response()
}

/// Streams a shared file directly from disk to the phone using a constant 64 KB buffer.
async fn download_file_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some((info, path)) = state.lookup_offered_file(&id) else {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    };

    let lmeta = match tokio::fs::symlink_metadata(&path).await {
        Ok(m) => m,
        Err(_) => return (StatusCode::NOT_FOUND, "File no longer accessible").into_response(),
    };
    if lmeta.file_type().is_symlink() {
        return (StatusCode::FORBIDDEN, "Symlinks are not allowed").into_response();
    }
    if !lmeta.is_file() {
        return (StatusCode::NOT_FOUND, "File no longer accessible").into_response();
    }

    let file = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(_) => return (StatusCode::NOT_FOUND, "File no longer accessible").into_response(),
    };
    let opened_meta = match file.metadata().await {
        Ok(m) if m.is_file() => m,
        _ => return (StatusCode::NOT_FOUND, "File no longer accessible").into_response(),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened_meta.dev() != lmeta.dev() || opened_meta.ino() != lmeta.ino() {
            return (StatusCode::FORBIDDEN, "File changed while opening").into_response();
        }
    }
    let file_size = opened_meta.len();
    let client_transfer_id = extract_transfer_id(&headers, Some(&query)).or_else(|| {
        let fallback = info.id.trim();
        if fallback.is_empty() {
            None
        } else {
            Some(fallback.to_string())
        }
    });

    let (transfer_id, _cancelled, _notify) = state.begin_transfer_detailed(
        info.name.clone(),
        info.name.clone(),
        client_transfer_id,
        "sending",
        Some(file_size),
    );
    let guard = TransferGuard::new(state.clone(), transfer_id);
    let sent_bytes: u64 = 0;
    let stream = ReaderStream::with_capacity(file, STREAM_BUFFER_BYTES);
    let body = Body::from_stream(futures_util::stream::unfold(
        (Box::pin(stream), guard, sent_bytes),
        |(mut inner, guard, mut sent)| async move {
            if guard.is_cancelled() {
                return Some((
                    Err(std::io::Error::new(
                        std::io::ErrorKind::Interrupted,
                        "Transfer cancelled",
                    )),
                    (inner, guard, sent),
                ));
            }
            match inner.next().await {
                Some(item) => {
                    if guard.is_cancelled() {
                        return Some((
                            Err(std::io::Error::new(
                                std::io::ErrorKind::Interrupted,
                                "Transfer cancelled",
                            )),
                            (inner, guard, sent),
                        ));
                    }
                    if let Ok(ref chunk) = item {
                        sent += chunk.len() as u64;
                        guard.update(sent);
                    }
                    Some((item, (inner, guard, sent)))
                }
                None => {
                    guard.finish();
                    None
                }
            }
        },
    ));
    let content_disposition = content_disposition_attachment(&info.name);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, file_size.to_string())
        .header(header::CONTENT_DISPOSITION, content_disposition)
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Streams an uploaded file directly from the phone into disk using a 64 KB BufWriter.
async fn upload_file_handler(
    State(state): State<AppState>,
    Extension(device): Extension<PairedDevice>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    body: Body,
) -> Response {
    let raw_name = query
        .get("name")
        .map(|s| s.as_str())
        .or_else(|| headers.get("x-file-name").and_then(|v| v.to_str().ok()))
        .unwrap_or("upload.bin");
    let original_name = sanitize_filename(raw_name);
    let client_transfer_id = extract_transfer_id(&headers, Some(&query));

    let total_bytes = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let download_dir = PathBuf::from(state.config().download_dir);
    if let Err(err) = tokio::fs::create_dir_all(&download_dir).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Cannot create download directory: {err}"),
        )
            .into_response();
    }

    let (dest_path, std_file) = match create_unique_file_atomic(&download_dir, raw_name) {
        Ok(res) => res,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create destination file: {err}"),
            )
                .into_response();
        }
    };
    let saved_name = dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("upload.bin")
        .to_string();

    let file = tokio::fs::File::from_std(std_file);
    let (transfer_id, cancelled, cancel_notify) = state.begin_transfer_detailed(
        original_name,
        saved_name.clone(),
        client_transfer_id.clone(),
        "receiving",
        total_bytes,
    );
    // Keep `guard` declared BEFORE `writer` so reverse drop order closes the file handle
    // before `TransferGuard::drop` deletes the partial file on abort or future drop.
    let guard = TransferGuard::with_partial_path(state.clone(), transfer_id, dest_path.clone());
    let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, file);
    let mut stream = body.into_data_stream();
    let mut written: u64 = 0;

    loop {
        if cancelled.load(Ordering::Acquire) {
            drop(writer);
            return (StatusCode::CONFLICT, "Transfer cancelled").into_response();
        }
        let next_item = tokio::select! {
            biased;
            _ = cancel_notify.notified() => {
                drop(writer);
                return (StatusCode::CONFLICT, "Transfer cancelled").into_response();
            }
            item = stream.next() => item,
        };
        let Some(chunk_res) = next_item else {
            break;
        };
        if cancelled.load(Ordering::Acquire) {
            drop(writer);
            return (StatusCode::CONFLICT, "Transfer cancelled").into_response();
        }
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(err) => {
                drop(writer);
                return (
                    StatusCode::BAD_REQUEST,
                    format!("Upload stream interrupted: {err}"),
                )
                    .into_response();
            }
        };

        if let Err(err) = writer.write_all(&chunk).await {
            drop(writer);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Disk write error: {err}"),
            )
                .into_response();
        }
        written += chunk.len() as u64;
        guard.update(written);
    }

    if cancelled.load(Ordering::Acquire) {
        drop(writer);
        return (StatusCode::CONFLICT, "Transfer cancelled").into_response();
    }

    if let Err(err) = writer.flush().await {
        drop(writer);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Disk flush error: {err}"),
        )
            .into_response();
    }
    drop(writer);
    guard.finish();

    let from_device = state
        .paired_display_name(&device.device_id)
        .unwrap_or_else(|| device.display_name().to_string());
    let info = ReceivedFileInfo {
        name: saved_name.clone(),
        size: written,
        saved_path: dest_path.to_string_lossy().to_string(),
        received_unix: unix_now(),
        from_device,
    };
    state.record_received_file(info.clone());

    if state.config().show_toast_notifications {
        show_windows_toast(
            &format!("File received from {}", info.from_device),
            &format!(
                "{} ({})",
                saved_name,
                litelink_core::format_bytes(info.size)
            ),
        );
    }

    (
        StatusCode::CREATED,
        Json(UploadResponse {
            info,
            saved_name,
            transfer_id: client_transfer_id,
        }),
    )
        .into_response()
}

#[derive(serde::Deserialize)]
struct ClipboardPost {
    text: String,
}

async fn post_clipboard_handler(
    State(state): State<AppState>,
    Extension(device): Extension<PairedDevice>,
    Json(payload): Json<ClipboardPost>,
) -> Response {
    let display_source = state
        .paired_display_name(&device.device_id)
        .unwrap_or_else(|| device.display_name().to_string());
    let wire_source = device.name;
    apply_incoming_clipboard(
        &state,
        payload.text,
        display_source,
        wire_source,
        None,
        Some(device.device_id),
    )
    .await;
    (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
}

async fn ws_handler(
    State(state): State<AppState>,
    Extension(device): Extension<PairedDevice>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.max_message_size(MAX_WS_MESSAGE_BYTES)
        .max_frame_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_ws_client(state, socket, addr, device))
}

async fn handle_ws_client(
    state: AppState,
    socket: WebSocket,
    addr: SocketAddr,
    paired: PairedDevice,
) {
    let (conn_id, evict_notify) = state.register_client_with_evict(&paired, addr.ip().to_string());
    let mut rx = state.subscribe_events();
    let (mut sender, mut receiver) = socket.split();

    let cfg = state.config();
    let hello = ServerMessage::Hello {
        device_id: cfg.device_id,
        device_name: cfg.device_name,
        protocol_version: PROTOCOL_VERSION,
        auto_sync_clipboard: cfg.auto_sync_clipboard,
    };
    if send_json(&mut sender, &hello).await.is_err() {
        state.unregister_client(conn_id);
        return;
    }

    let snapshot = ServerMessage::SharedFilesSnapshot {
        files: state.offered_files_list(),
    };
    let _ = send_json(&mut sender, &snapshot).await;
    if let Ok(telemetry) = tokio::task::spawn_blocking(crate::power::read_pc_telemetry).await {
        let _ = send_json(&mut sender, &telemetry).await;
    }
    let initial_media = tokio::task::spawn_blocking(crate::media::read_pc_media_info)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let _ = state.set_pc_media_if_changed(initial_media.clone());
    let _ = send_json(
        &mut sender,
        &ServerMessage::PcMediaUpdate {
            title: initial_media.title,
            artist: initial_media.artist,
            app: initial_media.app,
            playing: initial_media.playing,
        },
    )
    .await;

    // Do NOT re-send the old clipboard entry on every WebSocket reconnect;
    // otherwise Android repeatedly pops "LiteLink copied" every 30-60s!
    // New copies on the PC are broadcast live from clipboard.rs.

    let mut telemetry_tick = tokio::time::interval(std::time::Duration::from_secs(20));
    telemetry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut ping_tick =
        tokio::time::interval(std::time::Duration::from_secs(WS_PING_INTERVAL_SECS));
    ping_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_activity = tokio::time::Instant::now();

    loop {
        tokio::select! {
            _ = evict_notify.notified() => {
                break;
            }
            _ = ping_tick.tick() => {
                if last_activity.elapsed() > std::time::Duration::from_secs(WS_IDLE_TIMEOUT_SECS) {
                    break;
                }
                if sender.send(Message::Ping(Vec::new())).await.is_err() {
                    break;
                }
            }
            _ = telemetry_tick.tick() => {
                let Ok(telemetry) = tokio::task::spawn_blocking(crate::power::read_pc_telemetry).await else {
                    continue;
                };
                if send_json(&mut sender, &telemetry).await.is_err() {
                    break;
                }
            }
            broadcast_res = rx.recv() => {
                match broadcast_res {
                    Ok(evt) => {
                        if evt.exclude_conn_id == Some(conn_id) {
                            continue;
                        }
                        if evt.exclude_device_id.as_deref() == Some(paired.device_id.as_str()) {
                            continue;
                        }
                        if matches!(evt.message, ServerMessage::Unpaired) {
                            let still_paired = is_still_paired(&state, &paired);
                            if still_paired {
                                continue;
                            }
                            let _ = send_json(&mut sender, &evt.message).await;
                            break;
                        }
                        if send_json(&mut sender, &evt.message).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        if !is_still_paired(&state, &paired) {
                            let _ = send_json(&mut sender, &ServerMessage::Unpaired).await;
                            break;
                        }
                        continue;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        last_activity = tokio::time::Instant::now();
                        if text.len() > MAX_CLIPBOARD_BYTES + 4096 {
                            continue;
                        }
                        if let Ok(msg) = serde_json::from_str::<ClientMessage>(&text) {
                            match msg {
                                ClientMessage::ClipboardSet { text } => {
                                    let display_source = state.client_name(conn_id);
                                    let wire_source = state.client_reported_name(conn_id);
                                    apply_incoming_clipboard(
                                        &state,
                                        text,
                                        display_source,
                                        wire_source,
                                        Some(conn_id),
                                        Some(paired.device_id.clone()),
                                    )
                                    .await;
                                }
                                ClientMessage::DeviceInfo { name, model, platform } => {
                                    state.update_client_info(conn_id, name, model, platform);
                                }
                                ClientMessage::Telemetry {
                                    battery_percent,
                                    is_charging,
                                    charging_speed,
                                    charging_watts,
                                    plugged_type,
                                    temp_c,
                                    wifi_ssid,
                                    ringer_mode,
                                    dnd_enabled,
                                } => {
                                    let telemetry = sanitize_telemetry(DeviceTelemetry {
                                        battery_percent,
                                        is_charging,
                                        charging_speed,
                                        charging_watts,
                                        plugged_type,
                                        temp_c,
                                        wifi_ssid,
                                        ringer_mode,
                                        dnd_enabled,
                                    });
                                    state.update_client_telemetry(conn_id, telemetry);
                                }
                                ClientMessage::MediaUpdate { title, artist, playing } => {
                                    let media = sanitize_media(MediaState {
                                        title,
                                        artist,
                                        playing,
                                    });
                                    state.update_client_media(conn_id, media);
                                }
                                ClientMessage::Notification { id, app, package_name, title, body } => {
                                    let notif = sanitize_notification(PhoneNotification {
                                        id,
                                        app,
                                        package_name,
                                        title,
                                        body,
                                        timestamp_unix: unix_now(),
                                    });
                                    handle_phone_notification(&state, &paired.device_id, notif);
                                }
                                ClientMessage::NotificationRemoved { id } => {
                                    let clean_id = truncate_chars(id, 128);
                                    state.dismiss_notification(&clean_id, false);
                                }
                                ClientMessage::RingPc => {
                                    let who = state.client_name(conn_id);
                                    state.push_activity(format!("Ring triggered by {who}"));
                                    let _ = tokio::task::spawn_blocking(trigger_pc_ring).await;
                                    if state.config().show_toast_notifications {
                                        show_windows_toast(&format!("Ring from {who}"), "Your phone is ringing this PC.");
                                    }
                                }
                                ClientMessage::CancelTransfer { file_name, transfer_id } => {
                                    let clean_name = truncate_chars(file_name, 256);
                                    let clean_tid = transfer_id
                                        .map(|s| truncate_chars(s, MAX_TRANSFER_ID_CHARS));
                                    state.cancel_transfer_matching(
                                        &clean_name,
                                        clean_tid.as_deref(),
                                    );
                                }
                                ClientMessage::PcMediaCommand { action } => {
                                    let clean_action = truncate_chars(action, 32);
                                    let action_for_cmd = clean_action.clone();
                                    let _ = tokio::task::spawn_blocking(move || {
                                        handle_pc_media_command(&action_for_cmd);
                                    })
                                    .await;
                                    if matches!(
                                        clean_action.as_str(),
                                        "play_pause" | "next" | "prev"
                                    ) {
                                        let st_media = state.clone();
                                        tokio::spawn(async move {
                                            tokio::time::sleep(std::time::Duration::from_millis(
                                                450,
                                            ))
                                            .await;
                                            let info = tokio::task::spawn_blocking(
                                                crate::media::read_pc_media_info,
                                            )
                                            .await
                                            .ok()
                                            .flatten()
                                            .unwrap_or_default();
                                            if let Some(updated) =
                                                st_media.set_pc_media_if_changed(info)
                                            {
                                                st_media.broadcast(ServerMessage::PcMediaUpdate {
                                                    title: updated.title,
                                                    artist: updated.artist,
                                                    app: updated.app,
                                                    playing: updated.playing,
                                                });
                                            }
                                        });
                                    }
                                }
                                ClientMessage::AudioFeedback { ok, message } => {
                                    let trimmed = truncate_chars(message, 120);
                                    if !trimmed.is_empty() {
                                        state.set_audio_feedback(trimmed, ok);
                                    }
                                }
                                ClientMessage::Ping { timestamp_unix } => {
                                    let _ = send_json(&mut sender, &ServerMessage::Pong { timestamp_unix }).await;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Binary(_))) => {
                        last_activity = tokio::time::Instant::now();
                    }
                    Some(Err(_)) => break,
                }
            }
        }
    }

    state.unregister_client(conn_id);
}

fn is_still_paired(state: &AppState, paired: &PairedDevice) -> bool {
    state.with_lock(|d| {
        d.config
            .paired_devices
            .iter()
            .any(|x| x.device_id == paired.device_id && x.token == paired.token)
    })
}

async fn apply_incoming_clipboard(
    state: &AppState,
    text: String,
    display_source: String,
    wire_source: String,
    exclude_conn_id: Option<u64>,
    exclude_device_id: Option<String>,
) {
    if text.is_empty() || text.len() > MAX_CLIPBOARD_BYTES {
        return;
    }
    let char_count = text.chars().count();
    let auto_sync = state.config().auto_sync_clipboard;
    if !auto_sync {
        if state.record_clipboard(text, display_source.clone()).is_some() {
            state.push_activity(format!(
                "Clipboard received from {display_source} ({char_count} chars, auto-sync paused)"
            ));
        }
        return;
    }

    // Record clipboard hash BEFORE writing the system clipboard so the OS watcher
    // suppresses the echo; roll back if the write fails.
    let Some((entry, new_hash, prev_hash)) =
        state.record_clipboard_with_prev_hash(text, display_source.clone())
    else {
        return;
    };

    let text_for_write = entry.text.clone();
    let write_res =
        tokio::task::spawn_blocking(move || write_system_clipboard(&text_for_write)).await;
    match write_res {
        Ok(Ok(())) => {
            state.push_activity(format!(
                "Clipboard updated from {display_source} ({char_count} chars)"
            ));
            state.broadcast_except_origin(
                exclude_conn_id,
                exclude_device_id,
                ServerMessage::ClipboardUpdate {
                    text: entry.text,
                    source: wire_source,
                    timestamp_unix: entry.timestamp_unix,
                },
            );
        }
        Ok(Err(err)) => {
            state.rollback_clipboard_hash(&new_hash, &prev_hash);
            let msg = format!("Failed to update PC clipboard from {display_source}: {err}");
            eprintln!("[litelink] {msg}");
            state.push_activity(msg);
        }
        Err(join_err) => {
            state.rollback_clipboard_hash(&new_hash, &prev_hash);
            let msg = format!("Clipboard write task failed for {display_source}: {join_err}");
            eprintln!("[litelink] {msg}");
            state.push_activity(msg);
        }
    }
}

fn truncate_chars(s: String, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s
    } else {
        s.chars().take(max_chars).collect()
    }
}

fn sanitize_finite_f32(val: Option<f32>, min: f32, max: f32) -> Option<f32> {
    val.filter(|v| v.is_finite()).map(|v| v.clamp(min, max))
}

fn sanitize_telemetry(mut t: DeviceTelemetry) -> DeviceTelemetry {
    t.battery_percent = t.battery_percent.map(|b| b.min(100));
    t.charging_speed = truncate_chars(t.charging_speed, 16);
    t.charging_watts = sanitize_finite_f32(t.charging_watts, 0.0, 500.0);
    t.plugged_type = t.plugged_type.map(|s| truncate_chars(s, 16));
    t.temp_c = sanitize_finite_f32(t.temp_c, -50.0, 150.0);
    t.wifi_ssid = t.wifi_ssid.map(|s| truncate_chars(s, 128));
    t.ringer_mode = t.ringer_mode.map(|s| truncate_chars(s, 16));
    t
}

fn sanitize_media(mut m: MediaState) -> MediaState {
    m.title = truncate_chars(m.title, 256);
    m.artist = truncate_chars(m.artist, 256);
    m
}

fn sanitize_notification(mut n: PhoneNotification) -> PhoneNotification {
    n.id = truncate_chars(n.id, 128);
    n.app = truncate_chars(n.app, 64);
    n.package_name = truncate_chars(n.package_name, 128);
    n.title = truncate_chars(n.title, 256);
    n.body = truncate_chars(n.body, 2048);
    n
}

fn extract_transfer_id(
    headers: &HeaderMap,
    query: Option<&HashMap<String, String>>,
) -> Option<String> {
    headers
        .get("x-transfer-id")
        .and_then(|v| v.to_str().ok())
        .or_else(|| query.and_then(|q| q.get("transfer_id").map(|s| s.as_str())))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_TRANSFER_ID_CHARS).collect())
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return percent_decode(v);
        }
    }
    None
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16)?;
                let lo = (bytes[i + 2] as char).to_digit(16)?;
                out.push(((hi << 4) | lo) as u8);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Atomically allocate a non-colliding file inside `dir` using `create_new(true)`
/// to eliminate TOCTOU races between checking existence and creating the file.
fn create_unique_file_atomic(
    dir: &StdPath,
    raw_name: &str,
) -> std::io::Result<(PathBuf, std::fs::File)> {
    let safe_name = sanitize_filename(raw_name);
    let candidate = dir.join(&safe_name);
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&candidate)
    {
        Ok(file) => return Ok((candidate, file)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }

    let path = StdPath::new(&safe_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("received_file");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();

    for idx in 1..=9999 {
        let next = dir.join(format!("{stem} ({idx}){ext}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&next)
        {
            Ok(file) => return Ok((next, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }

    let fallback = dir.join(format!(
        "{stem}_{}{ext}",
        &litelink_core::config::generate_token()[..8]
    ));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&fallback)?;
    Ok((fallback, file))
}

/// Build an RFC 5987 UTF-8 `Content-Disposition: attachment` header value with an ASCII fallback.
fn content_disposition_attachment(name: &str) -> String {
    let ascii_fallback: String = name
        .chars()
        .map(|c| {
            if c.is_ascii()
                && !matches!(c, '"' | '\\' | '\r' | '\n' | ';')
                && !c.is_ascii_control()
            {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'!' | b'#'
                    | b'$'
                    | b'&'
                    | b'+'
                    | b'-'
                    | b'.'
                    | b'^'
                    | b'_'
                    | b'`'
                    | b'|'
                    | b'~'
            )
        {
            encoded.push(b as char);
        } else {
            encoded.push('%');
            encoded.push_str(&format!("{b:02X}"));
        }
    }
    format!("attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{encoded}")
}

async fn send_json(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    msg: &ServerMessage,
) -> Result<()> {
    let text = serde_json::to_string(msg)?;
    sender.send(Message::Text(text)).await?;
    Ok(())
}

/// Authenticate REST routes strictly via the `x-litelink-token` header.
fn authenticate_header(state: &AppState, headers: &HeaderMap) -> Option<PairedDevice> {
    let candidate = headers
        .get("x-litelink-token")
        .and_then(|v| v.to_str().ok())?;
    state.authenticate_token(candidate)
}

/// Authenticate `/ws` via `x-litelink-token` header with `?token=` query fallback.
fn authenticate_ws(
    state: &AppState,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Option<PairedDevice> {
    let candidate = headers
        .get("x-litelink-token")
        .and_then(|v| v.to_str().ok())
        .or(query_token)?;
    state.authenticate_token(candidate)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "Unauthorized" })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_non_finite_floats_and_bounds_strings() {
        let dirty = DeviceTelemetry {
            battery_percent: Some(250),
            is_charging: true,
            charging_speed: "x".repeat(40),
            charging_watts: Some(f32::INFINITY),
            plugged_type: Some("wireless_super_long".into()),
            temp_c: Some(f32::NAN),
            wifi_ssid: Some("s".repeat(200)),
            ringer_mode: Some("v".repeat(50)),
            dnd_enabled: false,
        };
        let clean = sanitize_telemetry(dirty);
        assert_eq!(clean.battery_percent, Some(100));
        assert_eq!(clean.charging_speed.chars().count(), 16);
        assert_eq!(clean.charging_watts, None);
        assert_eq!(clean.temp_c, None);
        assert_eq!(clean.plugged_type.unwrap().chars().count(), 16);
        assert_eq!(clean.wifi_ssid.unwrap().chars().count(), 128);
        assert_eq!(clean.ringer_mode.unwrap().chars().count(), 16);

        assert_eq!(sanitize_finite_f32(Some(f32::NEG_INFINITY), -50.0, 150.0), None);
        assert_eq!(sanitize_finite_f32(Some(999.0), 0.0, 500.0), Some(500.0));
        assert_eq!(sanitize_finite_f32(Some(-20.0), 0.0, 500.0), Some(0.0));

        let m = sanitize_media(MediaState {
            title: "t".repeat(400),
            artist: "é".repeat(400),
            playing: true,
        });
        assert_eq!(m.title.chars().count(), 256);
        assert_eq!(m.artist.chars().count(), 256);

        let n = sanitize_notification(PhoneNotification {
            id: "i".repeat(300),
            app: "a".repeat(200),
            package_name: "p".repeat(300),
            title: "T".repeat(400),
            body: "B".repeat(3000),
            timestamp_unix: 0,
        });
        assert_eq!(n.id.chars().count(), 128);
        assert_eq!(n.app.chars().count(), 64);
        assert_eq!(n.package_name.chars().count(), 128);
        assert_eq!(n.title.chars().count(), 256);
        assert_eq!(n.body.chars().count(), 2048);
    }

    #[test]
    fn cancel_transfer_serde_backwards_compatible() {
        let legacy: ClientMessage =
            serde_json::from_str(r#"{"type":"cancel_transfer","file_name":"demo.bin"}"#).unwrap();
        match legacy {
            ClientMessage::CancelTransfer {
                file_name,
                transfer_id,
            } => {
                assert_eq!(file_name, "demo.bin");
                assert_eq!(transfer_id, None);
            }
            other => panic!("unexpected {other:?}"),
        }

        let with_id_json = serde_json::to_string(&ServerMessage::CancelTransfer {
            file_name: "demo.bin".into(),
            transfer_id: None,
        })
        .unwrap();
        assert!(!with_id_json.contains("transfer_id"));

        let parsed: ClientMessage = serde_json::from_str(
            r#"{"type":"cancel_transfer","file_name":"demo.bin","transfer_id":"tx-1"}"#,
        )
        .unwrap();
        match parsed {
            ClientMessage::CancelTransfer { transfer_id, .. } => {
                assert_eq!(transfer_id.as_deref(), Some("tx-1"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn extract_query_param_decodes_token() {
        assert_eq!(
            extract_query_param("foo=1&token=abc%2B123&bar=2", "token").as_deref(),
            Some("abc+123")
        );
        assert_eq!(extract_query_param("foo=1", "token"), None);
    }
}
