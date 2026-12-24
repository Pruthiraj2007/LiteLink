use std::process::Command;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "LiteLink";

/// Toggle automatic startup with Windows using the per-user Run registry key (no admin needed).
pub fn set_start_with_windows(enable: bool) -> bool {
    if enable {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let cmd_val = format!("\"{}\"", exe.display());
        Command::new("reg")
            .args(["add", RUN_KEY, "/v", APP_NAME, "/t", "REG_SZ", "/d", &cmd_val, "/f"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        Command::new("reg")
            .args(["delete", RUN_KEY, "/v", APP_NAME, "/f"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}
