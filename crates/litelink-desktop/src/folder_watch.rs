use std::path::PathBuf;
use std::time::Duration;

use crate::state::AppState;

/// Watches the configured `Outbox` folder for newly added files and automatically
/// pushes them to all connected phones (`auto_send = true`) with zero RAM buffering.
pub async fn run_outbox_watcher(state: AppState) {
    // Seed existing files so restarting LiteLink doesn't re-send old files.
    let initial_dir = PathBuf::from(state.config().outbox_dir);
    if let Ok(mut rd) = tokio::fs::read_dir(&initial_dir).await {
        while let Ok(Some(entry)) = rd.next_entry().await {
            if let Ok(ft) = entry.file_type().await {
                if ft.is_file() {
                    let p = entry.path();
                    state.with_lock(|d| {
                        d.watched_outbox_seen.insert(p);
                    });
                }
            }
        }
    }

    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;

        let cfg = state.config();
        if !cfg.watch_outbox_folder {
            continue;
        }
        let dir = PathBuf::from(cfg.outbox_dir);
        let Ok(mut rd) = tokio::fs::read_dir(&dir).await else {
            continue;
        };

        while let Ok(Some(entry)) = rd.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            if !ft.is_file() {
                continue;
            }
            let path = entry.path();
            let already_seen = state.with_lock(|d| d.watched_outbox_seen.contains(&path));
            if already_seen {
                continue;
            }
            // Wait briefly so large copies finish settling before offering.
            let Ok(meta) = tokio::fs::metadata(&path).await else {
                continue;
            };
            if meta.len() == 0 {
                continue;
            }

            state.with_lock(|d| {
                d.watched_outbox_seen.insert(path.clone());
            });
            let _ = state.offer_file(path, true);
        }
    }
}
