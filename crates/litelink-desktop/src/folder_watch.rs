use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::state::{AppState, OfferedFileRecord};

#[derive(Debug, Clone, Copy)]
struct FileTrack {
    size: u64,
    mtime: Option<SystemTime>,
    stable_ticks: u8,
    offered: bool,
}

fn collect_offered_ids_for_paths(offered: &[OfferedFileRecord], paths: &[PathBuf]) -> Vec<String> {
    offered
        .iter()
        .filter(|r| paths.iter().any(|p| p == &r.path))
        .map(|r| r.info.id.clone())
        .collect()
}

fn offered_ids_for_path(state: &AppState, path: &Path) -> Vec<String> {
    let target = [path.to_path_buf()];
    state.with_lock(|d| collect_offered_ids_for_paths(&d.offered_files, &target))
}

fn remove_offered_for_paths(state: &AppState, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let ids: Vec<String> = state.with_lock(|d| collect_offered_ids_for_paths(&d.offered_files, paths));
    for id in ids {
        state.remove_offered_file(&id);
    }
}

fn replace_offered_file(state: &AppState, path: PathBuf) {
    for old_id in offered_ids_for_path(state, &path) {
        state.remove_offered_file(&old_id);
    }
    let _ = state.offer_file(path, true);
}

async fn seed_outbox_dir(dir: &Path, state: &AppState, tracked: &mut HashMap<PathBuf, FileTrack>) {
    tracked.clear();
    if let Ok(mut rd) = tokio::fs::read_dir(dir).await {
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
}

/// Watches the configured `Outbox` folder for newly added files and automatically
/// pushes them to all connected phones (`auto_send = true`) with zero RAM buffering.
/// Tracks `(size, mtime)` per file (including 0-byte files once stable), offers only
/// after 2 consecutive identical ticks, replaces existing entries on overwrite without
/// duplicating, and prunes deleted files from `offered_files`.
pub async fn run_outbox_watcher(state: AppState) {
    let mut tracked: HashMap<PathBuf, FileTrack> = HashMap::new();

    // Seed existing files so restarting LiteLink doesn't re-send old files.
    let mut current_dir = PathBuf::from(state.config().outbox_dir);
    seed_outbox_dir(&current_dir, &state, &mut tracked).await;

    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;

        let cfg = state.config();
        let dir = PathBuf::from(cfg.outbox_dir);
        if dir != current_dir {
            current_dir = dir.clone();
            seed_outbox_dir(&current_dir, &state, &mut tracked).await;
            continue;
        }
        if !cfg.watch_outbox_folder {
            continue;
        }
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
                        replace_offered_file(&state, path);
                    }
                }
            }
        }

        // Prune deleted files from local tracker, seen set, and offered_files.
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
            remove_offered_for_paths(&state, &removed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use litelink_core::protocol::SharedFileInfo;

    #[test]
    fn selects_deleted_and_overwritten_offered_ids_without_touching_others() {
        let p_target = PathBuf::from("outbox/empty.txt");
        let p_other = PathBuf::from("outbox/keep.txt");
        let offered = vec![
            OfferedFileRecord {
                info: SharedFileInfo {
                    id: "old-id-1".to_string(),
                    name: "empty.txt".to_string(),
                    size: 0,
                    added_unix: 1,
                    auto_send: true,
                },
                path: p_target.clone(),
            },
            OfferedFileRecord {
                info: SharedFileInfo {
                    id: "old-id-2".to_string(),
                    name: "empty.txt".to_string(),
                    size: 12,
                    added_unix: 2,
                    auto_send: true,
                },
                path: p_target.clone(),
            },
            OfferedFileRecord {
                info: SharedFileInfo {
                    id: "keep-id".to_string(),
                    name: "keep.txt".to_string(),
                    size: 5,
                    added_unix: 3,
                    auto_send: true,
                },
                path: p_other,
            },
        ];

        assert_eq!(
            collect_offered_ids_for_paths(&offered, &[p_target]),
            vec!["old-id-1".to_string(), "old-id-2".to_string()]
        );
        assert!(collect_offered_ids_for_paths(&offered, &[PathBuf::from("outbox/missing.txt")]).is_empty());
    }
}
