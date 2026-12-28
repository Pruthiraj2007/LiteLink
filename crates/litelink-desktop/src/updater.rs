//! InkMD-inspired in-app GitHub Releases updater with SHA256SUMS.txt verification.
//! Uses system `curl` (preinstalled on Windows 10/11 & Linux) to add zero binary bloat.

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const REPO_LATEST_API: &str = "https://api.github.com/repos/Pruthiraj2007/LiteLink/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/Pruthiraj2007/LiteLink/releases/latest";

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
}

impl Default for UpdaterHandle {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(UpdateState::Idle)),
        }
    }
}

impl UpdaterHandle {
    pub fn state(&self) -> UpdateState {
        self.inner.lock().unwrap().clone()
    }

    fn set(&self, next: UpdateState) {
        *self.inner.lock().unwrap() = next;
    }

    pub fn check_in_background(&self) {
        let this = self.clone();
        this.set(UpdateState::Checking);
        std::thread::Builder::new()
            .name("litelink-updater".to_string())
            .spawn(move || match fetch_latest_release() {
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
            })
            .ok();
    }

    pub fn download_and_verify(&self, asset_name: String, url: String, checksums_url: Option<String>) {
        let this = self.clone();
        this.set(UpdateState::Downloading {
            asset_name: asset_name.clone(),
            stage: "Downloading installer over HTTPS…".to_string(),
        });
        std::thread::Builder::new()
            .name("litelink-update-dl".to_string())
            .spawn(move || {
                let target_dir = std::env::temp_dir().join("litelink-updates");
                let _ = std::fs::create_dir_all(&target_dir);
                let safe_name = litelink_core::security::sanitize_filename(&asset_name);
                let dest = target_dir.join(&safe_name);

                if !url.starts_with("https://github.com/") && !url.starts_with("https://objects.githubusercontent.com/") {
                    this.set(UpdateState::Error("Refused non-GitHub HTTPS update URL.".to_string()));
                    return;
                }

                let mut cmd = Command::new(curl_bin());
                cmd.args(["-fSL", "--connect-timeout", "10", "--max-time", "180", "--retry", "2", "-o"])
                    .arg(&dest)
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
                        this.set(UpdateState::Error(format!("Failed to run curl: {e}")));
                        return;
                    }
                }

                let mut verified = false;
                if let Some(sum_url) = checksums_url {
                    this.set(UpdateState::Downloading {
                        asset_name: asset_name.clone(),
                        stage: "Verifying SHA-256 checksum…".to_string(),
                    });
                    if let Ok(sums_text) = fetch_text(&sum_url) {
                        if let Some(expected) = parse_expected_sha256(&sums_text, &asset_name) {
                            match compute_file_sha256(&dest) {
                                Ok(actual) if actual.eq_ignore_ascii_case(&expected) => {
                                    verified = true;
                                }
                                Ok(_) => {
                                    let _ = std::fs::remove_file(&dest);
                                    this.set(UpdateState::Error(
                                        "SHA-256 checksum mismatch! Download was discarded for safety.".to_string(),
                                    ));
                                    return;
                                }
                                Err(e) => {
                                    this.set(UpdateState::Error(format!("Checksum read error: {e}")));
                                    return;
                                }
                            }
                        }
                    }
                }

                #[cfg(target_os = "linux")]
                if safe_name.ends_with(".run") {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(meta) = std::fs::metadata(&dest) {
                        let mut perms = meta.permissions();
                        perms.set_mode(0o755);
                        let _ = std::fs::set_permissions(&dest, perms);
                    }
                }

                this.set(UpdateState::ReadyToInstall {
                    asset_name,
                    path: dest,
                    verified,
                });
            })
            .ok();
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

fn fetch_text(url: &str) -> Result<String, String> {
    let mut cmd = Command::new(curl_bin());
    cmd.args([
        "-fsSL",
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
        url,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.is_empty() {
            return Err(format!(
                "Could not reach GitHub Releases (curl exit {}).",
                out.status
            ));
        }
        return Err(format!("GitHub Releases error: {stderr}"));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("Invalid UTF-8 response: {e}"))
}

fn fetch_latest_release() -> Result<GhRelease, String> {
    let raw = fetch_text(REPO_LATEST_API)?;
    serde_json::from_str::<GhRelease>(&raw).map_err(|e| format!("Invalid release JSON: {e}"))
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
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".deb")))
            .or_else(|| assets.iter().find(|a| a.name.contains("Linux") && a.name.ends_with(".tar.gz")))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = assets;
        None
    }
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|p| p.trim().parse::<u32>().unwrap_or(0))
            .collect()
    };
    let l = parse(latest);
    let c = parse(current);
    for i in 0..3 {
        let lv = l.get(i).copied().unwrap_or(0);
        let cv = c.get(i).copied().unwrap_or(0);
        if lv != cv {
            return lv > cv;
        }
    }
    false
}

fn parse_expected_sha256(sums: &str, asset_name: &str) -> Option<String> {
    for line in sums.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1].trim_start_matches('*') == asset_name {
            return Some(parts[0].to_string());
        }
    }
    None
}

fn compute_file_sha256(path: &PathBuf) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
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
        assert!(!is_newer_version("0.4.0", "0.4.0"));
        assert!(!is_newer_version("0.3.9", "0.4.0"));
    }

    #[test]
    fn parses_sha256sums_line() {
        let sums = "deadbeef1234  LiteLink-v0.5.0-Windows-x64-Setup.exe\n";
        assert_eq!(
            parse_expected_sha256(sums, "LiteLink-v0.5.0-Windows-x64-Setup.exe"),
            Some("deadbeef1234".to_string())
        );
    }
}
