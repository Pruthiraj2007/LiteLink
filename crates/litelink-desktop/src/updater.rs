//! InkMD-inspired in-app GitHub Releases updater with strict SHA256SUMS.txt verification.
//! Uses system `curl` (preinstalled on Windows 10/11 & Linux) to add zero binary bloat.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const REPO_LATEST_API: &str = "https://api.github.com/repos/Pruthiraj2007/LiteLink/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/Pruthiraj2007/LiteLink/releases/latest";
const MAX_FETCH_TEXT_BYTES: usize = 512 * 1024;
const MAX_STDERR_BYTES: u64 = 4096;

static VERIFIED_INSTALLERS: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();

fn verified_map() -> &'static Mutex<HashMap<PathBuf, String>> {
    VERIFIED_INSTALLERS.get_or_init(|| Mutex::new(HashMap::new()))
}

struct FlagGuard(Arc<AtomicBool>);

impl Drop for FlagGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate { version: String },
    Available {
        version: String,
        title: String,
        asset_name: String,
        download_url: String,
        checksums_url: Option<String>,
        notes: String,
    },
    Downloading {
        asset_name: String,
        stage: String,
    },
    ReadyToInstall {
        asset_name: String,
        path: PathBuf,
        verified: bool,
    },
    Error(String),
}

#[derive(Clone)]
pub struct UpdaterHandle {
    inner: Arc<Mutex<UpdateState>>,
    checking: Arc<AtomicBool>,
    downloading: Arc<AtomicBool>,
}

impl Default for UpdaterHandle {
    fn default() -> Self {
        let _ = std::thread::Builder::new()
            .name("litelink-update-clean".to_string())
            .spawn(cleanup_stale_updates);
        Self {
            inner: Arc::new(Mutex::new(UpdateState::Idle)),
            checking: Arc::new(AtomicBool::new(false)),
            downloading: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[cfg(unix)]
fn current_euid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() }
}

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        if let Ok(meta) = std::fs::symlink_metadata(dir) {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Refused symlink update cache directory: {}",
                    dir.display()
                ));
            }
            if !meta.is_dir() {
                return Err(format!(
                    "Update cache path is not a directory: {}",
                    dir.display()
                ));
            }
            if meta.uid() != current_euid() {
                return Err(format!(
                    "Update cache directory is not owned by current user: {}",
                    dir.display()
                ));
            }
        } else {
            let mut builder = std::fs::DirBuilder::new();
            builder.recursive(true).mode(0o700);
            builder
                .create(dir)
                .map_err(|e| format!("Could not create update cache folder: {e}"))?;
        }
        let meta = std::fs::symlink_metadata(dir)
            .map_err(|e| format!("Could not inspect update cache folder: {e}"))?;
        if meta.file_type().is_symlink() || !meta.is_dir() || meta.uid() != current_euid() {
            return Err("Update cache directory failed ownership/symlink verification.".to_string());
        }
        if (meta.permissions().mode() & 0o777) != 0o700 {
            let mut perms = meta.permissions();
            perms.set_mode(0o700);
            std::fs::set_permissions(dir, perms)
                .map_err(|e| format!("Could not lock down update cache permissions: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        if let Ok(meta) = std::fs::symlink_metadata(dir) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!(
                    "Refused invalid update cache directory: {}",
                    dir.display()
                ));
            }
        } else {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Could not create update cache folder: {e}"))?;
        }
        Ok(())
    }
}

fn update_cache_dir() -> Result<PathBuf, String> {
    let dir = if cfg!(unix) {
        if let Some(proj) = directories::ProjectDirs::from("dev", "litelink", "LiteLink") {
            proj.cache_dir().join("updates")
        } else if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            PathBuf::from(home)
                .join(".cache")
                .join("litelink")
                .join("updates")
        } else {
            return Err("Cannot determine per-user cache directory for updates.".to_string());
        }
    } else if let Some(local_app_data) =
        std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())
    {
        PathBuf::from(local_app_data)
            .join("litelink")
            .join("updates")
    } else if let Some(proj) = directories::ProjectDirs::from("dev", "litelink", "LiteLink") {
        proj.cache_dir().join("updates")
    } else {
        let user = std::env::var("USERNAME")
            .ok()
            .map(|u| litelink_core::security::sanitize_filename(&u))
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| "user".to_string());
        std::env::temp_dir().join(format!("litelink-updates-{user}"))
    };
    ensure_private_dir(&dir)?;
    Ok(dir)
}

fn refuse_symlink(path: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!("Refused symlink installer path: {}", path.display()));
            }
            if !meta.is_file() {
                return Err(format!("Installer path is not a regular file: {}", path.display()));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Could not inspect installer path: {e}")),
    }
}

fn cleanup_stale_in_dir(dir: &Path, keep: Option<&Path>) {
    let Ok(dir_meta) = std::fs::symlink_metadata(dir) else {
        return;
    };
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        return;
    }
    let keep_canon = keep.and_then(|p| std::fs::canonicalize(p).ok());
    let active_paths: Vec<PathBuf> = verified_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .keys()
        .cloned()
        .collect();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let canon = std::fs::canonicalize(&p).ok();
        if let (Some(ref k), Some(ref c)) = (&keep_canon, &canon) {
            if k == c {
                continue;
            }
        }
        if let Some(ref c) = canon {
            if active_paths.iter().any(|a| a == c) {
                continue;
            }
        }
        let _ = std::fs::remove_file(&p);
    }
}

fn cleanup_stale_updates() {
    if let Ok(dir) = update_cache_dir() {
        cleanup_stale_in_dir(&dir, None);
    }
    // Remove leftover installers from the legacy Windows %TEMP%\litelink-updates folder.
    #[cfg(target_os = "windows")]
    {
        let legacy = std::env::temp_dir().join("litelink-updates");
        cleanup_stale_in_dir(&legacy, None);
        let _ = std::fs::remove_dir(&legacy);
    }
}

fn record_verified_installer(path: &Path, expected_sha256: &str) -> Result<PathBuf, String> {
    let canon = std::fs::canonicalize(path)
        .map_err(|e| format!("Could not resolve installer path: {e}"))?;
    verified_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(canon.clone(), expected_sha256.to_ascii_lowercase());
    Ok(canon)
}

fn verify_installer_before_launch(path: &Path) -> Result<PathBuf, String> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|_| format!("Installer not found: {}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!("Refused non-regular or symlink installer: {}", path.display()));
    }

    let cache_dir = update_cache_dir()?;
    let cache_canon = std::fs::canonicalize(&cache_dir)
        .map_err(|e| format!("Could not resolve update cache folder: {e}"))?;
    let canon = std::fs::canonicalize(path)
        .map_err(|e| format!("Could not resolve installer path: {e}"))?;
    if canon.parent() != Some(cache_canon.as_path()) {
        return Err("Refused installer outside per-user update cache directory.".to_string());
    }

    let expected = verified_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&canon)
        .cloned()
        .ok_or_else(|| {
            "Installer checksum record missing; please re-download the update.".to_string()
        })?;

    let actual = compute_file_sha256(&canon)
        .map_err(|e| format!("Could not re-verify installer checksum: {e}"))?;
    if !litelink_core::security::constant_time_eq(
        &actual.to_ascii_lowercase(),
        &expected.to_ascii_lowercase(),
    ) {
        let _ = std::fs::remove_file(&canon);
        verified_map()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&canon);
        return Err(
            "Installer failed SHA-256 re-verification right before launch and was removed."
                .to_string(),
        );
    }

    Ok(canon)
}

impl UpdaterHandle {
    pub fn state(&self) -> UpdateState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn set(&self, next: UpdateState) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = next;
    }

    pub fn check_in_background(&self) {
        if self
            .checking
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let guard = FlagGuard(self.checking.clone());
        let this = self.clone();
        this.set(UpdateState::Checking);
        if let Err(err) = std::thread::Builder::new()
            .name("litelink-updater".to_string())
            .spawn(move || {
                let _guard = guard;
                match fetch_latest_release() {
                    Ok(rel) => {
                        let current = env!("CARGO_PKG_VERSION");
                        let latest = rel.tag_name.trim_start_matches('v');
                        if !is_newer_version(latest, current) {
                            this.set(UpdateState::UpToDate {
                                version: current.to_string(),
                            });
                            return;
                        }
                        let Some(asset) = pick_platform_asset(&rel.assets) else {
                            this.set(UpdateState::Error(format!(
                                "v{latest} is available, but no installer matched this OS."
                            )));
                            return;
                        };
                        let checksums_url = rel
                            .assets
                            .iter()
                            .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
                            .map(|a| a.browser_download_url.clone());
                        this.set(UpdateState::Available {
                            version: latest.to_string(),
                            title: rel.name,
                            asset_name: asset.name.clone(),
                            download_url: asset.browser_download_url.clone(),
                            checksums_url,
                            notes: rel.body.chars().take(600).collect(),
                        });
                    }
                    Err(err) => this.set(UpdateState::Error(err)),
                }
            })
        {
            self.set(UpdateState::Error(format!(
                "Failed to start update check: {err}"
            )));
        }
    }

    pub fn download_and_verify(
        &self,
        asset_name: String,
        url: String,
        checksums_url: Option<String>,
    ) {
        if self
            .downloading
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let guard = FlagGuard(self.downloading.clone());
        let this = self.clone();
        this.set(UpdateState::Downloading {
            asset_name: asset_name.clone(),
            stage: "Downloading installer over HTTPS…".to_string(),
        });
        if let Err(err) = std::thread::Builder::new()
            .name("litelink-update-dl".to_string())
            .spawn(move || {
                let _guard = guard;
                if !is_allowed_github_url(&url) {
                    this.set(UpdateState::Error(
                        "Refused non-GitHub HTTPS update URL.".to_string(),
                    ));
                    return;
                }

                let Some(sum_url) = checksums_url else {
                    this.set(UpdateState::Error(
                        "Release is missing SHA256SUMS.txt; refusing unverified update."
                            .to_string(),
                    ));
                    return;
                };
                if !is_allowed_github_url(&sum_url) {
                    this.set(UpdateState::Error(
                        "Refused non-GitHub HTTPS checksums URL.".to_string(),
                    ));
                    return;
                }

                let target_dir = match update_cache_dir() {
                    Ok(dir) => dir,
                    Err(e) => {
                        this.set(UpdateState::Error(e));
                        return;
                    }
                };
                cleanup_stale_in_dir(&target_dir, None);

                let safe_name = litelink_core::security::sanitize_filename(&asset_name);
                let dest = target_dir.join(&safe_name);
                if let Err(e) = refuse_symlink(&dest) {
                    this.set(UpdateState::Error(e));
                    return;
                }
                if dest.exists() {
                    let _ = std::fs::remove_file(&dest);
                }

                let mut cmd = Command::new(curl_bin());
                cmd.args([
                    "-fSL",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--max-redirs",
                    "5",
                    "--connect-timeout",
                    "10",
                    "--max-time",
                    "180",
                    "--retry",
                    "2",
                    "-o",
                ])
                .arg(&dest)
                .arg("--")
                .arg(&url);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let out = cmd.output();
                match out {
                    Ok(o) if o.status.success() => {}
                    Ok(o) => {
                        let _ = std::fs::remove_file(&dest);
                        let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        let msg = if stderr.is_empty() {
                            format!("Download failed (exit {}).", o.status)
                        } else {
                            format!("Download failed: {stderr}")
                        };
                        this.set(UpdateState::Error(msg));
                        return;
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&dest);
                        this.set(UpdateState::Error(format!("Failed to run curl: {e}")));
                        return;
                    }
                }

                if let Err(e) = refuse_symlink(&dest) {
                    this.set(UpdateState::Error(e));
                    return;
                }

                this.set(UpdateState::Downloading {
                    asset_name: asset_name.clone(),
                    stage: "Verifying SHA-256 checksum…".to_string(),
                });

                let sums_text = match fetch_text(&sum_url) {
                    Ok(text) => text,
                    Err(e) => {
                        let _ = std::fs::remove_file(&dest);
                        this.set(UpdateState::Error(format!(
                            "Failed to download SHA256SUMS.txt; download discarded for safety: {e}"
                        )));
                        return;
                    }
                };

                let Some(expected) = parse_expected_sha256(&sums_text, &asset_name) else {
                    let _ = std::fs::remove_file(&dest);
                    this.set(UpdateState::Error(format!(
                        "No valid 64-char SHA-256 digest found for {asset_name} in SHA256SUMS.txt; download discarded for safety."
                    )));
                    return;
                };

                let actual = match compute_file_sha256(&dest) {
                    Ok(hash) => hash,
                    Err(e) => {
                        let _ = std::fs::remove_file(&dest);
                        this.set(UpdateState::Error(format!(
                            "Checksum read error; download discarded for safety: {e}"
                        )));
                        return;
                    }
                };

                if !litelink_core::security::constant_time_eq(
                    &actual.to_ascii_lowercase(),
                    &expected.to_ascii_lowercase(),
                ) {
                    let _ = std::fs::remove_file(&dest);
                    this.set(UpdateState::Error(
                        "SHA-256 checksum mismatch! Download was discarded for safety.".to_string(),
                    ));
                    return;
                }

                #[cfg(target_os = "linux")]
                if safe_name.ends_with(".run") {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(meta) = std::fs::symlink_metadata(&dest) {
                        if !meta.file_type().is_symlink() && meta.is_file() {
                            let mut perms = meta.permissions();
                            perms.set_mode(0o700);
                            let _ = std::fs::set_permissions(&dest, perms);
                        }
                    }
                }

                let verified_path = match record_verified_installer(&dest, &expected) {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = std::fs::remove_file(&dest);
                        this.set(UpdateState::Error(e));
                        return;
                    }
                };

                this.set(UpdateState::ReadyToInstall {
                    asset_name,
                    path: verified_path,
                    verified: true,
                });
            })
        {
            self.set(UpdateState::Error(format!(
                "Failed to start update download: {err}"
            )));
        }
    }
}

/// Launch a downloaded installer cleanly for the current OS after re-verifying
/// that it is a regular file inside the per-user update cache and matches its
/// expected SHA-256 digest.
/// Returns `Ok(None)` if launched directly, `Ok(Some(note))` if a fallback folder was opened,
/// or `Err(msg)` if launching failed.
pub fn launch_installer(path: &Path) -> Result<Option<String>, String> {
    let verified_path = verify_installer_before_launch(path)?;

    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use std::os::windows::ffi::OsStrExt;

        let is_exe = verified_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !is_exe {
            return Err(format!(
                "Refused unexpected installer extension: {}",
                verified_path.display()
            ));
        }

        let wide_file: Vec<u16> = verified_path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        if wide_file[..wide_file.len() - 1].contains(&0) {
            return Err("Refused installer path containing NUL byte.".to_string());
        }
        let wide_verb: Vec<u16> = "open\0".encode_utf16().collect();
        let wide_dir: Option<Vec<u16>> = verified_path
            .parent()
            .map(|p| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect());

        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: *mut c_void,
                lp_operation: *const u16,
                lp_file: *const u16,
                lp_parameters: *const u16,
                lp_directory: *const u16,
                n_show_cmd: i32,
            ) -> isize;
        }

        const SW_SHOWNORMAL: i32 = 1;
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                wide_verb.as_ptr(),
                wide_file.as_ptr(),
                std::ptr::null(),
                wide_dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
                SW_SHOWNORMAL,
            )
        };
        if rc <= 32 {
            return Err(format!("Failed to launch installer (ShellExecuteW code {rc})."));
        }
        if let Some(parent) = verified_path.parent() {
            cleanup_stale_in_dir(parent, Some(&verified_path));
        }
        Ok(None)
    }

    #[cfg(target_os = "linux")]
    {
        let is_run = verified_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("run"))
            .unwrap_or(false);
        if is_run {
            let candidates: &[(&str, &[&str])] = &[
                ("x-terminal-emulator", &["-e"]),
                ("gnome-terminal", &["--"]),
                ("konsole", &["-e"]),
                ("kitty", &[]),
                ("alacritty", &["-e"]),
                ("foot", &[]),
                ("ghostty", &["-e"]),
                ("wezterm", &["start", "--"]),
                ("xfce4-terminal", &["-e"]),
            ];
            for (term, args) in candidates {
                let mut cmd = Command::new(term);
                cmd.args(*args).arg(&verified_path);
                if cmd.spawn().is_ok() {
                    if let Some(parent) = verified_path.parent() {
                        cleanup_stale_in_dir(parent, Some(&verified_path));
                    }
                    return Ok(None);
                }
            }
            if let Some(parent) = verified_path.parent() {
                if Command::new("xdg-open").arg(parent).spawn().is_ok() {
                    return Ok(Some(format!(
                        "No terminal emulator found; opened {}. Run ./{} in a terminal.",
                        parent.display(),
                        verified_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("installer.run")
                    )));
                }
            }
            return Err(format!(
                "No terminal emulator found to launch {}. Please run it manually from a terminal.",
                verified_path.display()
            ));
        }
        Command::new("xdg-open")
            .arg(&verified_path)
            .spawn()
            .map_err(|e| format!("Failed to open installer: {e}"))?;
        if let Some(parent) = verified_path.parent() {
            cleanup_stale_in_dir(parent, Some(&verified_path));
        }
        Ok(None)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Err(format!(
            "Unsupported platform for launching {}",
            verified_path.display()
        ))
    }
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn curl_bin() -> &'static str {
    if cfg!(target_os = "windows") { "curl.exe" } else { "curl" }
}

fn is_allowed_github_url(url: &str) -> bool {
    if url.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return false;
    }
    url.starts_with("https://github.com/")
        || url.starts_with("https://objects.githubusercontent.com/")
}

fn fetch_text(url: &str) -> Result<String, String> {
    let mut cmd = Command::new(curl_bin());
    cmd.args([
        "-fsSL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-redirs",
        "5",
        "--max-filesize",
        "524288",
        "--connect-timeout",
        "8",
        "--max-time",
        "20",
        "-H",
        "User-Agent: LiteLink-Updater",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "X-GitHub-Api-Version: 2022-11-28",
        "--",
        url,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;

    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture curl stdout.".to_string())?;
    let mut stderr_pipe = child.stderr.take();

    let body_res = std::thread::scope(|s| {
        let err_handle = s.spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut e) = stderr_pipe {
                let _ = e.take(MAX_STDERR_BYTES).read_to_end(&mut buf);
            }
            buf
        });
        let mut body = Vec::new();
        let read_res = stdout_pipe
            .by_ref()
            .take((MAX_FETCH_TEXT_BYTES + 1) as u64)
            .read_to_end(&mut body);
        if body.len() > MAX_FETCH_TEXT_BYTES {
            let _ = child.kill();
            let _ = child.wait();
            let _ = err_handle.join();
            return Err("Response exceeded 512 KB size limit.".to_string());
        }
        let status = child.wait();
        let err_buf = err_handle.join().unwrap_or_default();
        match (read_res, status) {
            (Ok(_), Ok(st)) if st.success() => Ok(body),
            (_, Ok(st)) => {
                let stderr = String::from_utf8_lossy(&err_buf).trim().to_string();
                if stderr.is_empty() {
                    Err(format!(
                        "Could not reach GitHub Releases (curl exit {st})."
                    ))
                } else {
                    Err(format!("GitHub Releases error: {stderr}"))
                }
            }
            (Err(e), _) => Err(format!("Failed reading response: {e}")),
            (_, Err(e)) => Err(format!("Failed waiting on curl: {e}")),
        }
    });

    let bytes = body_res?;
    String::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8 response: {e}"))
}

fn fetch_latest_release() -> Result<GhRelease, String> {
    let raw = fetch_text(REPO_LATEST_API)?;
    serde_json::from_str::<GhRelease>(&raw).map_err(|e| format!("Invalid release JSON: {e}"))
}

#[cfg(target_os = "linux")]
fn is_debian_like() -> bool {
    Path::new("/usr/bin/dpkg").exists() || Path::new("/etc/debian_version").exists()
}

fn pick_platform_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.contains("Windows") && a.name.ends_with("-Setup.exe"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".exe")))
    }
    #[cfg(target_os = "linux")]
    {
        assets
            .iter()
            .find(|a| a.name.contains("Linux") && a.name.ends_with("-Setup.run"))
            .or_else(|| {
                if is_debian_like() {
                    assets.iter().find(|a| a.name.ends_with(".deb"))
                } else {
                    None
                }
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.contains("Linux") && a.name.ends_with(".tar.gz"))
            })
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = assets;
        None
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedSemVer {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Vec<String>,
}

fn parse_semver(raw: &str) -> ParsedSemVer {
    let trimmed = raw.trim().trim_start_matches('v');
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (without_build, None),
    };
    let mut parts = core.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    let prerelease = match pre {
        Some(p) if !p.is_empty() => p.split('.').map(|s| s.to_string()).collect(),
        _ => Vec::new(),
    };
    ParsedSemVer {
        major,
        minor,
        patch,
        prerelease,
    }
}

fn compare_prerelease(a: &[String], b: &[String]) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }
    for (ai, bi) in a.iter().zip(b.iter()) {
        if ai == bi {
            continue;
        }
        match (ai.parse::<u64>(), bi.parse::<u64>()) {
            (Ok(an), Ok(bn)) => return an.cmp(&bn),
            (Ok(_), Err(_)) => return Ordering::Less,
            (Err(_), Ok(_)) => return Ordering::Greater,
            (Err(_), Err(_)) => return ai.cmp(bi),
        }
    }
    a.len().cmp(&b.len())
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    use std::cmp::Ordering;
    let l = parse_semver(latest);
    let c = parse_semver(current);
    match (l.major, l.minor, l.patch).cmp(&(c.major, c.minor, c.patch)) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => compare_prerelease(&l.prerelease, &c.prerelease) == Ordering::Greater,
    }
}

fn parse_expected_sha256(sums: &str, asset_name: &str) -> Option<String> {
    for line in sums.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1].trim_start_matches('*') == asset_name {
            let digest = parts[0].trim();
            if digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some(digest.to_ascii_lowercase());
            }
            return None;
        }
    }
    None
}

fn compute_file_sha256(path: &Path) -> std::io::Result<String> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "refused symlink or non-regular file",
        ));
    }
    let mut f = std::fs::File::open(path)?;
    let opened_meta = f.metadata()?;
    if !opened_meta.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "opened descriptor is not a regular file",
        ));
    }
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.5.0", "0.4.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(is_newer_version("v0.5.1", "0.5.0"));
        assert!(!is_newer_version("0.4.0", "0.4.0"));
        assert!(!is_newer_version("0.3.9", "0.4.0"));
    }

    #[test]
    fn semver_prerelease_comparison_works() {
        assert!(is_newer_version("0.5.0", "0.5.0-beta.1"));
        assert!(!is_newer_version("0.5.0-beta.1", "0.5.0"));
        assert!(is_newer_version("0.5.0-beta.2", "0.5.0-beta.1"));
        assert!(is_newer_version("0.5.0-beta.10", "0.5.0-beta.2"));
        assert!(is_newer_version("0.5.0-rc.1", "0.5.0-beta.9"));
        assert!(is_newer_version("0.5.0-alpha.1", "0.5.0-alpha"));
        assert!(!is_newer_version("0.5.0+build.123", "0.5.0"));
    }

    #[test]
    fn parses_valid_64_char_sha256sums_line() {
        let valid = "a".repeat(64);
        let sums = format!(
            "0000  other-file.zip\n{valid}  LiteLink-v0.5.0-Windows-x64-Setup.exe\n"
        );
        assert_eq!(
            parse_expected_sha256(&sums, "LiteLink-v0.5.0-Windows-x64-Setup.exe"),
            Some(valid)
        );
    }

    #[test]
    fn rejects_invalid_sha256sums_digest() {
        let short = "deadbeef1234  LiteLink-v0.5.0-Windows-x64-Setup.exe\n";
        assert_eq!(
            parse_expected_sha256(short, "LiteLink-v0.5.0-Windows-x64-Setup.exe"),
            None
        );

        let non_hex = format!("{}z  LiteLink-v0.5.0-Windows-x64-Setup.exe\n", "a".repeat(63));
        assert_eq!(
            parse_expected_sha256(&non_hex, "LiteLink-v0.5.0-Windows-x64-Setup.exe"),
            None
        );

        let too_long = format!("{}  LiteLink-v0.5.0-Windows-x64-Setup.exe\n", "b".repeat(65));
        assert_eq!(
            parse_expected_sha256(&too_long, "LiteLink-v0.5.0-Windows-x64-Setup.exe"),
            None
        );
    }

    #[test]
    fn parses_binary_mode_asterisk_sha256() {
        let valid = "0123456789ABCDEF".repeat(4);
        let sums = format!("{valid} *LiteLink-v0.5.0-Linux-x64-Setup.run\n");
        assert_eq!(
            parse_expected_sha256(&sums, "LiteLink-v0.5.0-Linux-x64-Setup.run"),
            Some(valid.to_ascii_lowercase())
        );
    }

    #[test]
    fn allows_only_github_https_urls() {
        assert!(is_allowed_github_url("https://github.com/Pruthiraj2007/LiteLink/releases/download/v0.5.0/app.exe"));
        assert!(is_allowed_github_url("https://objects.githubusercontent.com/some/path"));
        assert!(!is_allowed_github_url("http://github.com/Pruthiraj2007/LiteLink/releases/download/v0.5.0/app.exe"));
        assert!(!is_allowed_github_url("https://evil.example.com/app.exe"));
        assert!(!is_allowed_github_url("https://github.com/a b"));
    }

    #[test]
    fn cleans_stale_files_and_refuses_untracked_launch() {
        let dir = std::env::temp_dir().join(format!("litelink-upd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stale = dir.join("old.exe");
        let keep = dir.join("keep.exe");
        std::fs::write(&stale, b"stale").unwrap();
        std::fs::write(&keep, b"keep").unwrap();
        cleanup_stale_in_dir(&dir, Some(&keep));
        assert!(!stale.exists());
        assert!(keep.exists());

        assert!(launch_installer(&keep).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_installer_catches_tampering_and_removes_file() {
        let cache = update_cache_dir().unwrap();
        let name = format!("_ll_tamper_test_{}.exe", std::process::id());
        let path = cache.join(name);
        std::fs::write(&path, b"original-bytes").unwrap();
        let digest = compute_file_sha256(&path).unwrap();
        let canon = record_verified_installer(&path, &digest).unwrap();
        assert!(verify_installer_before_launch(&canon).is_ok());

        std::fs::write(&canon, b"tampered-bytes").unwrap();
        assert!(verify_installer_before_launch(&canon).is_err());
        assert!(!canon.exists());
    }
}
