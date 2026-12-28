//! InkMD-inspired in-app GitHub Releases updater with strict SHA256SUMS.txt verification.
//! Uses system `curl` (preinstalled on Windows 10/11 & Linux) to add zero binary bloat.

use std::path::{Path, PathBuf};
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
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn set(&self, next: UpdateState) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = next;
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

    pub fn download_and_verify(
        &self,
        asset_name: String,
        url: String,
        checksums_url: Option<String>,
    ) {
        let this = self.clone();
        this.set(UpdateState::Downloading {
            asset_name: asset_name.clone(),
            stage: "Downloading installer over HTTPS…".to_string(),
        });
        std::thread::Builder::new()
            .name("litelink-update-dl".to_string())
            .spawn(move || {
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

                let target_dir = std::env::temp_dir().join("litelink-updates");
                if let Err(e) = std::fs::create_dir_all(&target_dir) {
                    this.set(UpdateState::Error(format!(
                        "Could not create temp update folder: {e}"
                    )));
                    return;
                }
                let safe_name = litelink_core::security::sanitize_filename(&asset_name);
                let dest = target_dir.join(&safe_name);

                let mut cmd = Command::new(curl_bin());
                cmd.args([
                    "-fSL",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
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

                if !actual.eq_ignore_ascii_case(&expected) {
                    let _ = std::fs::remove_file(&dest);
                    this.set(UpdateState::Error(
                        "SHA-256 checksum mismatch! Download was discarded for safety.".to_string(),
                    ));
                    return;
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
                    verified: true,
                });
            })
            .ok();
    }
}

/// Launch a downloaded installer cleanly for the current OS.
/// Returns `Ok(None)` if launched directly, `Ok(Some(note))` if a fallback folder was opened,
/// or `Err(msg)` if launching failed.
pub fn launch_installer(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Err(format!("Installer not found: {}", path.display()));
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
        Ok(None)
    }

    #[cfg(target_os = "linux")]
    {
        let is_run = path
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
                cmd.args(*args).arg(path);
                if cmd.spawn().is_ok() {
                    return Ok(None);
                }
            }
            if let Some(parent) = path.parent() {
                if Command::new("xdg-open").arg(parent).spawn().is_ok() {
                    return Ok(Some(format!(
                        "No terminal emulator found; opened {}. Run ./{} in a terminal.",
                        parent.display(),
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("installer.run")
                    )));
                }
            }
            return Err(format!(
                "No terminal emulator found to launch {}. Please run it manually from a terminal.",
                path.display()
            ));
        }
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open installer: {e}"))?;
        Ok(None)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Err(format!("Unsupported platform for launching {}", path.display()))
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
    }
}
