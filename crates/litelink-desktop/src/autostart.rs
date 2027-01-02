//! Cross-platform login autostart (Windows Registry Run key & Linux XDG autostart).

#[cfg(target_os = "windows")]
pub fn set_start_with_windows(enable: bool) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const APP_NAME: &str = "LiteLink";

    if enable {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let cmd_val = format!("\"{}\"", exe.display());
        Command::new("reg")
            .args([
                "add",
                RUN_KEY,
                "/v",
                APP_NAME,
                "/t",
                "REG_SZ",
                "/d",
                &cmd_val,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        Command::new("reg")
            .args(["delete", RUN_KEY, "/v", APP_NAME, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// Escape an executable path for the XDG Desktop Entry `Exec=` key.
/// Follows the freedesktop Desktop Entry Specification quoting rules:
/// quote reserved characters and escape `"`, `` ` ``, `$`, `\` inside quotes,
/// and escape field-code `%` as `%%`.
#[cfg(target_os = "linux")]
fn escape_desktop_exec(path: &str) -> String {
    let field_escaped = path.replace('%', "%%");
    let needs_quotes = field_escaped.chars().any(|c| {
        matches!(
            c,
            ' ' | '\t'
                | '\n'
                | '"'
                | '\''
                | '\\'
                | '>'
                | '<'
                | '~'
                | '|'
                | '&'
                | ';'
                | '$'
                | '*'
                | '?'
                | '#'
                | '('
                | ')'
                | '`'
        )
    });

    if !needs_quotes {
        return field_escaped;
    }

    let mut out = String::with_capacity(field_escaped.len() + 2);
    out.push('"');
    for ch in field_escaped.chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(target_os = "linux")]
pub fn set_start_with_windows(enable: bool) -> bool {
    let Some(base) = directories::BaseDirs::new() else {
        return false;
    };
    let dir = base.config_dir().join("autostart");
    let path = dir.join("litelink.desktop");
    if enable {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        if std::fs::create_dir_all(&dir).is_err() {
            return false;
        }
        let exec_val = escape_desktop_exec(&exe.to_string_lossy());
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=LiteLink\nExec={exec_val}\nIcon=litelink\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(path, content).is_ok()
    } else if path.exists() {
        std::fs::remove_file(path).is_ok()
    } else {
        true
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn set_start_with_windows(_enable: bool) -> bool {
    false
}
