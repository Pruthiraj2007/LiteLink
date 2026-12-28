use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Constant-time string comparison to avoid timing leaks on tokens and PINs.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Compute lowercase hex SHA-256 hash of a UTF-8 string (used for clipboard echo suppression).
pub fn hash_text(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    hex::encode(digest)
}

/// Sanitize an untrusted uploaded filename so it cannot escape the download directory
/// or use forbidden Windows characters.
pub fn sanitize_filename(raw: &str) -> String {
    // Strip both POSIX and Windows path separators on every platform (handles
    // backslash traversal and trailing backslashes on Linux).
    let base = raw
        .rsplit(['/', '\\'])
        .find(|seg| !seg.is_empty())
        .unwrap_or("received_file");

    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();

    cleaned = cleaned
        .trim_matches(|c: char| c.is_whitespace() || c == '.')
        .to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        cleaned = "received_file".to_string();
    }

    // Guard against Windows reserved device names (CON, PRN, AUX, NUL, COM1-9, LPT1-9)
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let is_reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.starts_with("COM")
            && stem.len() == 4
            && stem.chars().nth(3).is_some_and(|c| c.is_ascii_digit()))
        || (stem.starts_with("LPT")
            && stem.len() == 4
            && stem.chars().nth(3).is_some_and(|c| c.is_ascii_digit()));
    if is_reserved {
        cleaned.insert(0, '_');
    }

    // Keep filename reasonably bounded and re-trim any trailing dot/space created by truncation.
    if cleaned.len() > 180 {
        let mut truncated = String::new();
        for ch in cleaned.chars() {
            if truncated.len() + ch.len_utf8() > 180 {
                break;
            }
            truncated.push(ch);
        }
        cleaned = truncated
            .trim_end_matches(|c: char| c.is_whitespace() || c == '.')
            .to_string();
        if cleaned.is_empty() {
            cleaned = "received_file".to_string();
        }
    }

    cleaned
}

/// Choose a non-colliding file path inside `dir` (appends ` (1)`, ` (2)`, etc. if needed).
pub fn unique_destination_path(dir: &Path, filename: &str) -> PathBuf {
    let safe_name = sanitize_filename(filename);
    let candidate = dir.join(&safe_name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(&safe_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("received_file");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{}", e))
        .unwrap_or_default();

    for idx in 1..=9999 {
        let next = dir.join(format!("{} ({}){}", stem, idx, ext));
        if !next.exists() {
            return next;
        }
    }

    dir.join(format!("{}_{}{}", stem, crate::config::generate_pin(), ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_traversal_and_invalid_chars() {
        assert_eq!(sanitize_filename("../../evil:file?.txt"), "evil_file_.txt");
        assert_eq!(sanitize_filename("..\\..\\evil.txt"), "evil.txt");
        assert_eq!(sanitize_filename("dir\\sub/file.txt\\"), "file.txt");
        assert_eq!(sanitize_filename(".."), "received_file");
        assert_eq!(sanitize_filename("..."), "received_file");
        assert_eq!(sanitize_filename("report.pdf..."), "report.pdf");
        assert_eq!(sanitize_filename("foo. . "), "foo");
        assert_eq!(sanitize_filename("   "), "received_file");
        assert_eq!(sanitize_filename("CON.txt"), "_CON.txt");
        let long = format!("{}.   .txt", "a".repeat(179));
        let sanitized_long = sanitize_filename(&long);
        assert!(sanitized_long.len() <= 180);
        assert!(!sanitized_long.ends_with('.'));
        assert!(!sanitized_long.ends_with(' '));
    }

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq("abc123", "abc123"));
        assert!(!constant_time_eq("abc123", "abc124"));
        assert!(!constant_time_eq("abc", "abcd"));
    }

    #[test]
    fn generated_pin_is_six_digits() {
        for _ in 0..20 {
            let pin = crate::config::generate_pin();
            assert_eq!(pin.len(), 6);
            assert!(pin.bytes().all(|b| b.is_ascii_digit()));
        }
    }
}
