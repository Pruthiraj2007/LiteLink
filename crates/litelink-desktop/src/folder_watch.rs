use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use crate::state::AppState;

#[derive(Debug, Clone, Copy)]
struct FileTrack {
    size: u64,
    mtime: Option<SystemTime>,
    stable_ticks: u8,
    offered: bool,
}

/// Watches the configured `Outbox` folder for newly added files and automatically
/// pushes them to all connected phones (`auto_send = true`) with zero RAM buffering.
/// Tracks `(size, mtime)` per file, offers only after 2 consecutive identical ticks,
/// and prunes deleted files.
pub async fn run_outbox_watcher(state: AppState) {
    let mut tracked: HashMap<PathBuf, FileTrack> = HashMap::new();

    // Seed existing files so restarting LiteLink doesn't re-send old files.
    let initial_dir = PathBuf::from(state.config().outbox_dir);
    if let Ok(mut rd) = tokio::fs::read_dir(&initial_dir).await {
        while let Ok(Some(entry)) = rd.next_entry().await {
            if let Ok(ft) = entry.file_type().await {
                if ft.is_file() {
                    let p = entry.path();
                    if let Ok(meta) = tokio::fs::metadata(&p).await {
                        tracked.insert(
                            p.clone(),
                            FileTrack {
                                size: meta.len(),
                                mtime: meta.modified().ok(),
                                stable_ticks: 2,
                                offered: true,
                            },
                        );
                        state.with_lock(|d| {
                            d.watched_outbox_seen.insert(p);
                        });
                    }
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

        let mut present: HashSet<PathBuf> = HashSet::new();

        while let Ok(Some(entry)) = rd.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            if !ft.is_file() {
                continue;
            }
            let path = entry.path();
            present.insert(path.clone());

            let Ok(meta) = tokio::fs::metadata(&path).await else {
                continue;
            };
            let size = meta.len();
            if size == 0 {
                continue;
            }
            let mtime = meta.modified().ok();

            match tracked.get_mut(&path) {
                None => {
                    tracked.insert(
                        path,
                        FileTrack {
                            size,
                            mtime,
                            stable_ticks: 0,
                            offered: false,
                        },
                    );
                }
                Some(entry_track) => {
                    if entry_track.size != size || entry_track.mtime != mtime {
                        // File changed (still copying or overwritten): reset stability counter.
                        entry_track.size = size;
                        entry_track.mtime = mtime;
                        entry_track.stable_ticks = 0;
                        entry_track.offered = false;
                        continue;
                    }

                    if entry_track.offered {
                        continue;
                    }

                    entry_track.stable_ticks = entry_track.stable_ticks.saturating_add(1);
                    if entry_track.stable_ticks >= 2 {
                        entry_track.offered = true;
                        state.with_lock(|d| {
                            d.watched_outbox_seen.insert(path.clone());
                        });
                        let _ = state.offer_file(path, true);
                    }
                }
            }
        }

        // Prune deleted files from both local tracker and shared state set.
        let removed: Vec<PathBuf> = tracked
            .keys()
            .filter(|p| !present.contains(*p))
            .cloned()
            .collect();
        if !removed.is_empty() {
            for p in &removed {
                tracked.remove(p);
            }
            state.with_lock(|d| {
                for p in &removed {
                    d.watched_outbox_seen.remove(p);
                }
            });
        }
    }
}
