#![cfg_attr(all(not(debug_assertions), feature = "gui"), windows_subsystem = "windows")]

mod autostart;
mod bluetooth;
mod clipboard;
mod discovery;
mod folder_watch;
#[cfg(feature = "gui")]
mod gui;
mod media;
mod notifier;
mod power;
mod security;
mod server;
mod single_instance;
mod state;
#[cfg(feature = "gui")]
mod tray;
#[cfg(feature = "gui")]
mod ui;
mod updater;

use anyhow::Result;
use state::AppState;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let force_headless = args.iter().any(|a| a == "--headless");
    let is_headless = !cfg!(feature = "gui") || force_headless;

    let state = AppState::load_or_init()?;
    state.set_headless(is_headless);
    let port = state.config().port;

    // Enforce a single running desktop instance: if LiteLink is already open
    // in the system tray, focus it instead of spawning duplicate processes
    // that conflict on port 47890 and mismatch QR tokens. If a headless service
    // is running and the user launches the GUI, hand off gracefully.
    let _instance_guard = match single_instance::acquire_or_focus(port, is_headless) {
        Some(guard) => guard,
        None => return Ok(()),
    };

    // Only initialize and publish the per-launch loopback IPC secret AFTER winning
    // the single-instance lock so a secondary launch never overwrites the running secret.
    struct IpcSecretGuard(String);
    impl Drop for IpcSecretGuard {
        fn drop(&mut self) {
            security::cleanup_local_ipc_secret(&self.0);
        }
    }
    let _ipc_secret_guard = IpcSecretGuard(state.init_local_ipc_secret()?);

    clipboard::spawn_clipboard_watcher(state.clone());
    bluetooth::spawn_bluetooth_watcher(state.clone());

    // Compact 2-worker Tokio runtime keeps resident memory very low.
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let server_state = state.clone();
    rt.spawn(async move {
        if let Err(err) = server::run_server(server_state.clone()).await {
            let msg = format!("Server failed to start: {err}");
            eprintln!("[litelink] {msg}: {err:?}");
            server_state.push_activity(format!("ERROR: {msg}"));
            log_startup_error(&format!("{msg}\n{err:?}"));
            notifier::show_windows_toast("LiteLink server error", &msg);
        }
    });

    let beacon_state = state.clone();
    rt.spawn(async move {
        discovery::run_discovery_beacon(beacon_state).await;
    });

    let listener_state = state.clone();
    rt.spawn(async move {
        discovery::run_discovery_listener(listener_state).await;
    });

    let outbox_state = state.clone();
    rt.spawn(async move {
        folder_watch::run_outbox_watcher(outbox_state).await;
    });

    let ip_state = state.clone();
    rt.spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        loop {
            interval.tick().await;
            let st = ip_state.clone();
            let _ = tokio::task::spawn_blocking(move || {
                st.refresh_lan_ip();
            })
            .await;
        }
    });

    // Zero-overhead PC media session broadcaster (only polls while a phone is connected).
    let media_state = state.clone();
    rt.spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if !media_state.has_connected_clients() {
                continue;
            }
            let info = tokio::task::spawn_blocking(media::read_pc_media_info)
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
            if let Some(updated) = media_state.set_pc_media_if_changed(info) {
                media_state.broadcast(litelink_core::protocol::ServerMessage::PcMediaUpdate {
                    title: updated.title,
                    artist: updated.artist,
                    app: updated.app,
                    playing: updated.playing,
                });
            }
        }
    });

    #[cfg(feature = "gui")]
    if !force_headless {
        let tray = tray::TrayHandle::init(state.clone());
        let tray_signals = tray.as_ref().map(|t| t.signals.clone());

        let app_icon = eframe::egui::IconData {
            rgba: include_bytes!("../../../assets/logo-32.rgba").to_vec(),
            width: 32,
            height: 32,
        };
        let options = eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_app_id("LiteLink")
                .with_inner_size([1120.0, 720.0])
                .with_min_inner_size([860.0, 580.0])
                .with_title("LiteLink")
                .with_icon(app_icon),
            ..Default::default()
        };
        let app_state = state.clone();
        let rt_handle = rt.handle().clone();
        eframe::run_native(
            "LiteLink",
            options,
            Box::new(move |cc| {
                Ok(Box::new(gui::LiteLinkApp::new(
                    cc,
                    app_state,
                    tray_signals,
                    rt_handle,
                )))
            }),
        )
        .map_err(|e| anyhow::anyhow!("GUI error: {e}"))?;
        drop(tray);
        return Ok(());
    }

    let cfg = state.config();
    println!(
        "LiteLink v{} service running on {} (port {}, UDP discovery {})",
        env!("CARGO_PKG_VERSION"),
        cfg.device_name,
        cfg.port,
        litelink_core::DISCOVERY_PORT
    );
    rt.block_on(async {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = state.wait_for_handoff() => {
                println!("LiteLink headless instance handing off to GUI.");
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }
    });
    drop(rt);
    Ok(())
}

/// Append fatal startup/bind errors to a log file in the config directory so
/// failures remain diagnosable even under `windows_subsystem = "windows"`.
fn log_startup_error(message: &str) {
    if let Some(proj) = directories::ProjectDirs::from("dev", "litelink", "LiteLink") {
        let dir = proj.config_dir();
        let _ = std::fs::create_dir_all(dir);
        let log_path = dir.join("litelink.log");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            use std::io::Write;
            let _ = writeln!(file, "[{}] {message}", state::unix_now());
        }
    }
}
