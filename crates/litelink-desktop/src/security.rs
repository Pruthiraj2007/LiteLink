//! Desktop-only security helpers for loopback IPC CSRF protection and
//! restrictive Unix file permissions.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use axum::http::{header, HeaderMap};
use litelink_core::config::generate_token;
use litelink_core::security::constant_time_eq;

/// Header required on loopback-only internal endpoints (`/api/internal/*`).
pub const LOCAL_IPC_SECRET_HEADER: &str = "x-litelink-local-secret";

const LOCAL_IPC_SECRET_HEX_LEN: usize = 32;

/// Returns the user-private path storing the current instance's loopback IPC secret.
///
/// On Unix, prefers `$XDG_RUNTIME_DIR` (if present and owned/directory), falling back
/// to the per-user config dir (`~/.config/litelink/ipc.secret`). Never uses world-writable `/tmp`.
pub fn local_ipc_secret_path() -> PathBuf {
    #[cfg(unix)]
    {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            let dir = PathBuf::from(runtime_dir);
            if !dir.as_os_str().is_empty()
                && std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir())
            {
                return dir.join("litelink-ipc.secret");
            }
        }
    }
    if let Some(proj) = directories::ProjectDirs::from("dev", "litelink", "LiteLink") {
        proj.config_dir().join("ipc.secret")
    } else {
        PathBuf::from(".litelink").join("ipc.secret")
    }
}

/// Generate a fresh 32-hex-char per-launch loopback IPC secret and persist it atomically
/// with owner-only permissions (`0600` on Unix). Never logs or prints the secret.
pub fn init_local_ipc_secret() -> Result<String> {
    let secret = generate_token()[..LOCAL_IPC_SECRET_HEX_LEN].to_string();
    let path = local_ipc_secret_path();
    write_local_ipc_secret_to(&path, &secret)?;
    Ok(secret)
}

fn write_local_ipc_secret_to(path: &Path, secret: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create IPC secret dir {}", parent.display()))?;
    }

    let tmp_name = format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("ipc.secret"),
        &generate_token()[..12]
    );
    let tmp_path = path.with_file_name(tmp_name);

    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp_path)
            .with_context(|| format!("Failed to create temp IPC secret {}", tmp_path.display()))?;
        file.write_all(secret.as_bytes())
            .with_context(|| format!("Failed to write temp IPC secret {}", tmp_path.display()))?;
        file.sync_all()
            .with_context(|| format!("Failed to sync temp IPC secret {}", tmp_path.display()))?;
    }

    #[cfg(unix)]
    {
        let _ = ensure_unix_mode_0600(&tmp_path);
    }

    // Remove a pre-existing symlink at the target before replacing it atomically.
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        let _ = std::fs::remove_file(path);
    }

    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!(
                "Failed to atomically install IPC secret at {}",
                path.display()
            )
        });
    }

    #[cfg(unix)]
    {
        let _ = ensure_unix_mode_0600(path);
    }
    Ok(())
}

/// Read the active instance's 32-hex-char loopback IPC secret, refusing symlinks.
#[allow(dead_code)]
pub fn read_local_ipc_secret() -> Option<String> {
    read_local_ipc_secret_from(&local_ipc_secret_path())
}

#[allow(dead_code)]
fn read_local_ipc_secret_from(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.len() == LOCAL_IPC_SECRET_HEX_LEN && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Remove the IPC secret file on clean shutdown only if it still holds `expected`,
/// preventing a handing-off instance from deleting a newly started instance's secret.
pub fn cleanup_local_ipc_secret(expected: &str) {
    cleanup_local_ipc_secret_at(&local_ipc_secret_path(), expected);
}

fn cleanup_local_ipc_secret_at(path: &Path, expected: &str) {
    if expected.is_empty() {
        return;
    }
    if let Some(current) = read_local_ipc_secret_from(path) {
        if constant_time_eq(&current, expected) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Restrict `path` to owner read/write (`0600`) on Unix platforms.
#[cfg(unix)]
pub fn ensure_unix_mode_0600(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let perms = std::fs::Permissions::from_mode(0o600);
    std::fs::set_permissions(path, perms)
}

#[cfg(not(unix))]
pub fn ensure_unix_mode_0600(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Returns `true` if `host_header` unambiguously refers to a loopback host
/// (`127.0.0.1`, `localhost`, or `[::1]`) with an optional valid numeric port.
pub fn is_loopback_host(host_header: &str) -> bool {
    let trimmed = host_header.trim();
    if trimmed.is_empty() {
        return false;
    }
    let host = if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((ip, tail)) = rest.split_once(']') else {
            return false;
        };
        if !tail.is_empty() {
            let Some(port_str) = tail.strip_prefix(':') else {
                return false;
            };
            if port_str.is_empty() || port_str.parse::<u16>().is_err() {
                return false;
            }
        }
        ip
    } else if let Some((h, port_str)) = trimmed.rsplit_once(':') {
        // Reject unbracketed IPv6 ambiguity unless it is literally `::1`.
        if h.contains(':') {
            return trimmed == "::1";
        }
        if port_str.is_empty() || port_str.parse::<u16>().is_err() {
            return false;
        }
        h
    } else {
        trimmed
    };

    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

/// Validate a loopback-only internal request against browser CSRF and unauthorized local callers.
///
/// Rejects:
/// - missing or non-loopback `Host`
/// - any `Origin` header (browsers attach `Origin` on cross-origin and custom-header fetches)
/// - any `Sec-Fetch-Site` header (blocks `cross-site`, `same-site`, and browser requests)
/// - missing or mismatched `x-litelink-local-secret` (constant-time check)
pub fn is_valid_loopback_request(headers: &HeaderMap, expected_secret: &str) -> bool {
    if expected_secret.len() != LOCAL_IPC_SECRET_HEX_LEN {
        return false;
    }
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    if !is_loopback_host(host) {
        return false;
    }
    if headers.contains_key(header::ORIGIN) {
        return false;
    }
    if headers.contains_key("sec-fetch-site") {
        return false;
    }
    let Some(provided) = headers
        .get(LOCAL_IPC_SECRET_HEADER)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    constant_time_eq(provided.trim(), expected_secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn make_headers(host: &str, secret: Option<&str>) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_str(host).unwrap());
        if let Some(s) = secret {
            h.insert(LOCAL_IPC_SECRET_HEADER, HeaderValue::from_str(s).unwrap());
        }
        h
    }

    #[test]
    fn loopback_host_validation() {
        assert!(is_loopback_host("127.0.0.1:47890"));
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost:47890"));
        assert!(is_loopback_host("LOCALHOST"));
        assert!(is_loopback_host("[::1]:47890"));
        assert!(is_loopback_host("[::1]"));
        assert!(is_loopback_host("::1"));

        assert!(!is_loopback_host(""));
        assert!(!is_loopback_host("evil.example:47890"));
        assert!(!is_loopback_host("127.0.0.1.evil.example:47890"));
        assert!(!is_loopback_host("localhost.evil.com"));
        assert!(!is_loopback_host("127.0.0.1:notaport"));
        assert!(!is_loopback_host("[::1]bad"));
        assert!(!is_loopback_host("192.168.1.5:47890"));
    }

    #[test]
    fn loopback_csrf_rejects_foreign_origin_sec_fetch_host_and_bad_secret() {
        let secret = "0123456789abcdef0123456789abcdef";

        // Valid internal request passes.
        assert!(is_valid_loopback_request(
            &make_headers("127.0.0.1:47890", Some(secret)),
            secret
        ));

        // Empty expected secret fails closed.
        assert!(!is_valid_loopback_request(
            &make_headers("127.0.0.1:47890", Some("")),
            ""
        ));

        // Missing or wrong secret rejected.
        assert!(!is_valid_loopback_request(
            &make_headers("127.0.0.1:47890", None),
            secret
        ));
        assert!(!is_valid_loopback_request(
            &make_headers("127.0.0.1:47890", Some("fedcba9876543210fedcba9876543210")),
            secret
        ));

        // Foreign Origin rejected even with valid secret.
        let mut with_origin = make_headers("127.0.0.1:47890", Some(secret));
        with_origin.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example"),
        );
        assert!(!is_valid_loopback_request(&with_origin, secret));

        // Sec-Fetch-Site rejected even with valid secret.
        for val in ["cross-site", "same-site", "same-origin"] {
            let mut with_sfs = make_headers("127.0.0.1:47890", Some(secret));
            with_sfs.insert("sec-fetch-site", HeaderValue::from_static(val));
            assert!(!is_valid_loopback_request(&with_sfs, secret));
        }

        // Non-loopback Host rejected even with valid secret.
        assert!(!is_valid_loopback_request(
            &make_headers("evil.example:47890", Some(secret)),
            secret
        ));

        // Missing Host rejected even with valid secret.
        let mut no_host = HeaderMap::new();
        no_host.insert(LOCAL_IPC_SECRET_HEADER, HeaderValue::from_str(secret).unwrap());
        assert!(!is_valid_loopback_request(&no_host, secret));
    }

    #[test]
    fn ipc_secret_write_read_and_safe_cleanup() {
        let dir = std::env::temp_dir().join(format!(
            "litelink_ipc_sec_test_{}_{}",
            std::process::id(),
            generate_token()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ipc.secret");
        let s1 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let s2 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

        write_local_ipc_secret_to(&path, s1).unwrap();
        assert_eq!(read_local_ipc_secret_from(&path).as_deref(), Some(s1));

        // Cleanup with wrong secret must leave the file intact.
        cleanup_local_ipc_secret_at(&path, s2);
        assert_eq!(read_local_ipc_secret_from(&path).as_deref(), Some(s1));

        // Overwrite with s2 and verify old s1 cleanup does not delete s2.
        write_local_ipc_secret_to(&path, s2).unwrap();
        cleanup_local_ipc_secret_at(&path, s1);
        assert_eq!(read_local_ipc_secret_from(&path).as_deref(), Some(s2));

        // Matching cleanup removes it.
        cleanup_local_ipc_secret_at(&path, s2);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
