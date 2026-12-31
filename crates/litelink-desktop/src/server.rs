use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path as StdPath, PathBuf};

use anyhow::{Context, Result};
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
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
use crate::state::{
    unix_now, AppState, PairApprovalState, PinVerifyResult, TransferGuard,
    PAIRING_REQUEST_TTL_SECS,
};

const PAIRING_JSON_LIMIT_BYTES: usize = 64 * 1024;
const CLIPBOARD_JSON_LIMIT_BYTES: usize = MAX_CLIPBOARD_BYTES + 4096;
const MAX_WS_MESSAGE_BYTES: usize = MAX_CLIPBOARD_BYTES + 8192;
const WS_PING_INTERVAL_SECS: u64 = 25;
const WS_IDLE_TIMEOUT_SECS: u64 = 75;

pub async fn run_server(state: AppState) -> Result<()> {
    let port = state.config().port;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    let pairing_routes = Router::new()
        .route("/api/pair/qr", post(pair_qr_handler))
        .route("/api/pair/pin", post(pair_pin_handler))
        .route("/api/pair/request", post(pair_request_handler))
        .layer(DefaultBodyLimit::max(PAIRING_JSON_LIMIT_BYTES));

    let clipboard_routes = Router::new()
        .route("/api/clipboard", post(post_clipboard_handler))
        .layer(DefaultBodyLimit::max(CLIPBOARD_JSON_LIMIT_BYTES));

    let upload_routes = Router::new()
        .route("/api/upload", put(upload_file_handler))
        .layer(DefaultBodyLimit::disable());

    let app = Router::new()
        .route("/", get(root_info_handler))
        .route("/api/info", get(root_info_handler))
        .route("/api/internal/show", get(internal_show_handler))
        .route("/api/internal/handoff", post(internal_handoff_handler))
        .route("/api/pair/status/:request_id", get(pair_status_handler))
        .route("/api/status", get(status_handler))
        .route("/api/files", get(list_files_handler))
        .route("/api/files/:id", get(download_file_handler))
        .route("/ws", get(ws_handler))
        .merge(pairing_routes)
        .merge(clipboard_routes)
        .merge(upload_routes)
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

/// Loopback-only endpoint used by the single-instance guard to pop the existing
/// window back up from the system tray when the user relaunches LiteLink.
/// Reports whether the running instance is in `"headless"` or `"gui"` mode.
async fn internal_show_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Response {
    if !addr.ip().is_loopback() {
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
) -> Response {
    if !addr.ip().is_loopback() {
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

async fn root_info_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let cfg = state.config();
    Json(serde_json::json!({
        "service": "litelink",
        "device_name": cfg.device_name,
        "device_id": cfg.device_id,
        "port": cfg.port,
        "protocol_version": PROTOCOL_VERSION,
        "mode": "native-ecosystem"
    }))
}

/// Instant one-tap pairing when the phone scans the PC's QR code.
async fn pair_qr_handler(
    State(state): State<AppState>,
    Json(req): Json<QrPairRequest>,
) -> Response {
    if req.device_id.trim().is_empty() || req.device_name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Missing device details" })),
        )
            .into_response();
    }
    let Some(paired) = state.pair_with_qr_token(
        &req.qr_token,
        req.device_id.trim().to_string(),
        req.device_name.trim().to_string(),
        req.model.trim().to_string(),
        req.platform.trim().to_string(),
    ) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "QR code expired or invalid — click Refresh QR on PC" })),
        )
            .into_response();
    };

    let cfg = state.config();
    if cfg.show_toast_notifications {
        show_windows_toast(
            &format!("Paired with {}", paired.name),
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
            &format!("Paired with {}", paired.name),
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
    Json(req): Json<PairInitRequest>,
) -> Response {
    if req.device_id.trim().is_empty() || req.device_name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Missing device_id or device_name" })),
        )
            .into_response();
    }

    let pending = state.create_pairing_request(
        req.device_id.trim().to_string(),
        req.device_name.trim().to_string(),
        req.model.trim().to_string(),
        req.platform.trim().to_string(),
    );
    let cfg = state.config();

    if cfg.show_toast_notifications {
        show_windows_toast(
            &format!("Pairing request: {}", pending.device_name),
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
) -> Json<PairStatusResponse> {
    let cfg = state.config();
    let resp = state.with_lock(|d| {
        let now = unix_now();
        let expired = d
            .pending_pairings
            .get(&request_id)
            .is_some_and(|p| now.saturating_sub(p.requested_unix) >= PAIRING_REQUEST_TTL_SECS);
        if expired {
            d.pending_pairings.remove(&request_id);
            return PairStatusResponse::NotFound;
        }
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
    Json(resp)
}

async fn status_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if authenticate_header(&state, &headers).is_none() {
        return unauthorized();
    }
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

async fn list_files_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if authenticate_header(&state, &headers).is_none() {
        return unauthorized();
    }
    Json(state.offered_files_list()).into_response()
}

/// Streams a shared file directly from disk to the phone using a constant 64 KB buffer.
async fn download_file_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if authenticate_header(&state, &headers).is_none() {
        return unauthorized();
    }

    let Some((info, path)) = state.lookup_offered_file(&id) else {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    };

    let file = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(_) => return (StatusCode::NOT_FOUND, "File no longer accessible").into_response(),
    };

    let transfer_id = state.begin_transfer(info.name.clone(), "sending", Some(info.size));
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
        .header(header::CONTENT_LENGTH, info.size.to_string())
        .header(header::CONTENT_DISPOSITION, content_disposition)
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Streams an uploaded file directly from the phone into disk using a 64 KB BufWriter.
async fn upload_file_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    body: Body,
) -> Response {
    let Some(device) = authenticate_header(&state, &headers) else {
        return unauthorized();
    };

    let raw_name = query
        .get("name")
        .map(|s| s.as_str())
        .or_else(|| headers.get("x-file-name").and_then(|v| v.to_str().ok()))
        .unwrap_or("upload.bin");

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
    let transfer_id = state.begin_transfer(saved_name.clone(), "receiving", total_bytes);
    let guard = TransferGuard::new(state.clone(), transfer_id);
    let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, file);
    let mut stream = body.into_data_stream();
    let mut written: u64 = 0;

    while let Some(chunk_res) = stream.next().await {
        if guard.is_cancelled() {
            drop(writer);
            let _ = tokio::fs::remove_file(&dest_path).await;
            return (StatusCode::CONFLICT, "Transfer cancelled").into_response();
        }
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(err) => {
                drop(writer);
                let _ = tokio::fs::remove_file(&dest_path).await;
                return (
                    StatusCode::BAD_REQUEST,
                    format!("Upload stream interrupted: {err}"),
                )
                    .into_response();
            }
        };

        if let Err(err) = writer.write_all(&chunk).await {
            drop(writer);
            let _ = tokio::fs::remove_file(&dest_path).await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Disk write error: {err}"),
            )
                .into_response();
        }
        written += chunk.len() as u64;
        guard.update(written);
    }

    if guard.is_cancelled() {
        drop(writer);
        let _ = tokio::fs::remove_file(&dest_path).await;
        return (StatusCode::CONFLICT, "Transfer cancelled").into_response();
    }

    if let Err(err) = writer.flush().await {
        drop(writer);
        let _ = tokio::fs::remove_file(&dest_path).await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Disk flush error: {err}"),
        )
            .into_response();
    }
    guard.finish();

    let info = ReceivedFileInfo {
        name: saved_name.clone(),
        size: written,
        saved_path: dest_path.to_string_lossy().to_string(),
        received_unix: unix_now(),
        from_device: device.name,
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

    (StatusCode::CREATED, Json(info)).into_response()
}

#[derive(serde::Deserialize)]
struct ClipboardPost {
    text: String,
}

async fn post_clipboard_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ClipboardPost>,
) -> Response {
    let Some(device) = authenticate_header(&state, &headers) else {
        return unauthorized();
    };
    apply_incoming_clipboard(&state, payload.text, device.name);
    (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
}

async fn ws_handler(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(device) = authenticate_ws(&state, &headers, &query) else {
        return unauthorized();
    };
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
    let conn_id = state.register_client(&paired, addr.ip().to_string());
    let mut rx = state.subscribe();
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
    let _ = send_json(&mut sender, &crate::power::read_pc_telemetry()).await;
    let initial_media = tokio::task::spawn_blocking(crate::media::read_pc_media_info)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| state.pc_media());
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
            _ = ping_tick.tick() => {
                if last_activity.elapsed() > std::time::Duration::from_secs(WS_IDLE_TIMEOUT_SECS) {
                    break;
                }
                if sender.send(Message::Ping(Vec::new())).await.is_err() {
                    break;
                }
            }
            _ = telemetry_tick.tick() => {
                if send_json(&mut sender, &crate::power::read_pc_telemetry()).await.is_err() {
                    break;
                }
            }
            broadcast_res = rx.recv() => {
                match broadcast_res {
                    Ok(msg) => {
                        if matches!(msg, ServerMessage::Unpaired) {
                            let still_paired = state.with_lock(|d| {
                                d.config.paired_devices.iter().any(|x| {
                                    x.device_id == paired.device_id && x.token == paired.token
                                })
                            });
                            if still_paired {
                                continue;
                            }
                            let _ = send_json(&mut sender, &msg).await;
                            break;
                        }
                        if send_json(&mut sender, &msg).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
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
                                    let source = state.client_name(conn_id);
                                    apply_incoming_clipboard(&state, text, source);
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
                                    state.update_client_telemetry(
                                        conn_id,
                                        DeviceTelemetry {
                                            battery_percent,
                                            is_charging,
                                            charging_speed,
                                            charging_watts,
                                            plugged_type,
                                            temp_c,
                                            wifi_ssid,
                                            ringer_mode,
                                            dnd_enabled,
                                        },
                                    );
                                }
                                ClientMessage::MediaUpdate { title, artist, playing } => {
                                    state.update_client_media(
                                        conn_id,
                                        MediaState { title, artist, playing },
                                    );
                                }
                                ClientMessage::Notification { id, app, package_name, title, body } => {
                                    handle_phone_notification(
                                        &state,
                                        &paired.device_id,
                                        PhoneNotification {
                                            id,
                                            app,
                                            package_name,
                                            title,
                                            body,
                                            timestamp_unix: unix_now(),
                                        },
                                    );
                                }
                                ClientMessage::NotificationRemoved { id } => {
                                    state.dismiss_notification(&id, false);
                                }
                                ClientMessage::RingPc => {
                                    let who = state.client_name(conn_id);
                                    state.push_activity(format!("Ring triggered by {who}"));
                                    trigger_pc_ring();
                                    if state.config().show_toast_notifications {
                                        show_windows_toast(&format!("Ring from {who}"), "Your phone is ringing this PC.");
                                    }
                                }
                                ClientMessage::CancelTransfer { file_name } => {
                                    state.cancel_transfer_by_name(&file_name);
                                }
                                ClientMessage::PcMediaCommand { action } => {
                                    handle_pc_media_command(&action);
                                    if matches!(
                                        action.as_str(),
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
                                    let trimmed: String = message.chars().take(120).collect();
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

fn apply_incoming_clipboard(state: &AppState, text: String, source: String) {
    if text.is_empty() || text.len() > MAX_CLIPBOARD_BYTES {
        return;
    }
    if state.is_same_clipboard(&text) {
        return;
    }
    let char_count = text.chars().count();
    let auto_sync = state.config().auto_sync_clipboard;
    if auto_sync {
        if let Err(err) = write_system_clipboard(&text) {
            let msg = format!("Failed to update PC clipboard from {source}: {err}");
            eprintln!("[litelink] {msg}");
            state.push_activity(msg);
            return;
        }
    }
    if let Some(entry) = state.record_clipboard(text, source.clone()) {
        if auto_sync {
            state.push_activity(format!(
                "Clipboard updated from {source} ({char_count} chars)"
            ));
        } else {
            state.push_activity(format!(
                "Clipboard received from {source} ({char_count} chars, auto-sync paused)"
            ));
        }
        state.broadcast(ServerMessage::ClipboardUpdate {
            text: entry.text,
            source: entry.source,
            timestamp_unix: entry.timestamp_unix,
        });
    }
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
    query: &HashMap<String, String>,
) -> Option<PairedDevice> {
    let candidate = headers
        .get("x-litelink-token")
        .and_then(|v| v.to_str().ok())
        .or_else(|| query.get("token").map(|s| s.as_str()))?;
    state.authenticate_token(candidate)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "Unauthorized" })),
    )
        .into_response()
}
