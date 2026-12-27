use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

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
use litelink_core::security::unique_destination_path;
use litelink_core::{MAX_CLIPBOARD_BYTES, PROTOCOL_VERSION, STREAM_BUFFER_BYTES};
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio_util::io::ReaderStream;

use crate::clipboard::write_system_clipboard;
use crate::media::{handle_pc_media_command, trigger_pc_ring};
use crate::notifier::{handle_phone_notification, show_windows_toast};
use crate::state::{unix_now, AppState, PairApprovalState};

pub async fn run_server(state: AppState) -> Result<()> {
    let port = state.config().port;
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    let app = Router::new()
        .route("/", get(root_info_handler))
        .route("/api/info", get(root_info_handler))
        .route("/api/internal/show", get(internal_show_handler))
        .route("/api/pair/qr", post(pair_qr_handler))
        .route("/api/pair/pin", post(pair_pin_handler))
        .route("/api/pair/request", post(pair_request_handler))
        .route("/api/pair/status/:request_id", get(pair_status_handler))
        .route("/api/status", get(status_handler))
        .route("/api/files", get(list_files_handler))
        .route("/api/files/:id", get(download_file_handler))
        .route("/api/upload", put(upload_file_handler))
        .route("/api/clipboard", post(post_clipboard_handler))
        .route("/ws", get(ws_handler))
        .layer(DefaultBodyLimit::disable())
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
async fn internal_show_handler(ConnectInfo(addr): ConnectInfo<SocketAddr>) -> StatusCode {
    if !addr.ip().is_loopback() {
        return StatusCode::FORBIDDEN;
    }
    crate::single_instance::request_show();
    StatusCode::OK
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
    Json(req): Json<QrPairRequest>,
) -> Response {
    let expected = state.generate_or_get_pin();
    let candidate = req.qr_token.trim().replace(' ', "");
    if candidate != expected {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Wrong 6-digit PIN" })),
        )
            .into_response();
    }
    let qr_token = state.config().qr_pair_token;
    let Some(paired) = state.pair_with_qr_token(
        &qr_token,
        req.device_id.trim().to_string(),
        req.device_name.trim().to_string(),
        req.model.trim().to_string(),
        req.platform.trim().to_string(),
    ) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Pairing failed" })),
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
    let resp = state.with_lock(|d| match d.pending_pairings.get(&request_id) {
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
    });
    Json(resp)
}

async fn status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if authenticate(&state, &headers, &query).is_none() {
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

async fn list_files_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if authenticate(&state, &headers, &query).is_none() {
        return unauthorized();
    }
    Json(state.offered_files_list()).into_response()
}

/// Streams a shared file directly from disk to the phone using a constant 64 KB buffer.
async fn download_file_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if authenticate(&state, &headers, &query).is_none() {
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
    let stream_state = state.clone();
    let mut sent_bytes: u64 = 0;
    let stream = ReaderStream::with_capacity(file, STREAM_BUFFER_BYTES).map(move |chunk_res| {
        if let Ok(ref chunk) = chunk_res {
            sent_bytes += chunk.len() as u64;
            stream_state.update_transfer(transfer_id, sent_bytes);
        }
        chunk_res
    });
    let cleanup_state = state.clone();
    let body = Body::from_stream(futures_util::stream::unfold(
        (Box::pin(stream), Some(cleanup_state), transfer_id),
        |(mut inner, st, tid)| async move {
            match inner.next().await {
                Some(item) => Some((item, (inner, st, tid))),
                None => {
                    if let Some(s) = st {
                        s.finish_transfer(tid);
                    }
                    None
                }
            }
        },
    ));
    let safe_disposition = info.name.replace(['"', '\r', '\n'], "_");

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, info.size.to_string())
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{safe_disposition}\""),
        )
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
    let Some(device) = authenticate(&state, &headers, &query) else {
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

    let dest_path = unique_destination_path(&download_dir, raw_name);
    let saved_name = dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("upload.bin")
        .to_string();

    let file = match tokio::fs::File::create(&dest_path).await {
        Ok(f) => f,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create destination file: {err}"),
            )
                .into_response();
        }
    };

    let transfer_id = state.begin_transfer(saved_name.clone(), "receiving", total_bytes);
    let mut writer = BufWriter::with_capacity(STREAM_BUFFER_BYTES, file);
    let mut stream = body.into_data_stream();
    let mut written: u64 = 0;

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(err) => {
                state.finish_transfer(transfer_id);
                let _ = tokio::fs::remove_file(&dest_path).await;
                return (
                    StatusCode::BAD_REQUEST,
                    format!("Upload stream interrupted: {err}"),
                )
                    .into_response();
            }
        };

        if let Err(err) = writer.write_all(&chunk).await {
            state.finish_transfer(transfer_id);
            let _ = tokio::fs::remove_file(&dest_path).await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Disk write error: {err}"),
            )
                .into_response();
        }
        written += chunk.len() as u64;
        state.update_transfer(transfer_id, written);
    }

    if let Err(err) = writer.flush().await {
        state.finish_transfer(transfer_id);
        let _ = tokio::fs::remove_file(&dest_path).await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Disk flush error: {err}"),
        )
            .into_response();
    }
    state.finish_transfer(transfer_id);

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
    Query(query): Query<HashMap<String, String>>,
    Json(payload): Json<ClipboardPost>,
) -> Response {
    let Some(device) = authenticate(&state, &headers, &query) else {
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
    let Some(device) = authenticate(&state, &headers, &query) else {
        return unauthorized();
    };
    ws.on_upgrade(move |socket| handle_ws_client(state, socket, addr, device))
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

    let latest_clip = state.with_lock(|d| d.clipboard_history.front().cloned());
    if let Some(entry) = latest_clip {
        let _ = send_json(
            &mut sender,
            &ServerMessage::ClipboardUpdate {
                text: entry.text,
                source: entry.source,
                timestamp_unix: entry.timestamp_unix,
            },
        )
        .await;
    }

    let mut telemetry_tick = tokio::time::interval(std::time::Duration::from_secs(20));
    telemetry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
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
                                d.config.paired_devices.iter().any(|x| x.device_id == paired.device_id)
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
                                ClientMessage::PcMediaCommand { action } => {
                                    handle_pc_media_command(&action);
                                }
                                ClientMessage::Ping { timestamp_unix } => {
                                    let _ = send_json(&mut sender, &ServerMessage::Pong { timestamp_unix }).await;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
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
    if let Some(entry) = state.record_clipboard(text, source) {
        if state.config().auto_sync_clipboard {
            if let Err(err) = write_system_clipboard(&entry.text) {
                eprintln!("[litelink] Failed to update PC clipboard: {err}");
            }
        }
        state.broadcast(ServerMessage::ClipboardUpdate {
            text: entry.text,
            source: entry.source,
            timestamp_unix: entry.timestamp_unix,
        });
    }
}

async fn send_json(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    msg: &ServerMessage,
) -> Result<()> {
    let text = serde_json::to_string(msg)?;
    sender.send(Message::Text(text)).await?;
    Ok(())
}

fn authenticate(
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
