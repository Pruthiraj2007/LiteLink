# Contributing to LiteLink

Thank you for your interest in contributing to **LiteLink**! Every bug report, feature idea, UI improvement, documentation fix, and pull request helps make LiteLink faster and lighter for everyone.

## Ground Rules

- **Keep RAM and binary size low.** Avoid heavy runtimes (Electron, Chromium, WebView2) and unbounded in-memory file buffering. Stream files with fixed buffers (`STREAM_BUFFER_BYTES = 64 KB`).
- **Keep Windows, Linux, and Android in sync.** Protocol changes belong in `crates/litelink-core/src/protocol.rs` and should be documented in `docs/ANDROID_PROTOCOL.md`.
- **Follow the Code of Conduct.** Please read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before participating.

## Development Setup

### Desktop (Rust — Windows & Linux)

1. Install Rust via [rustup.rs](https://rustup.rs/).
2. On **Linux (Debian/Ubuntu)**, install system dependencies for `egui`, tray icon, and clipboard:
   ```bash
   sudo apt install -y build-essential pkg-config libgtk-3-dev libxcb-render0-dev \
     libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev \
     libssl-dev libdbus-1-dev libayatana-appindicator3-dev libnotify-bin
   ```
3. Run tests and launch locally:
   ```bash
   cargo test --workspace
   cargo run -p litelink-desktop
   ```
4. Check formatting and lints before committing:
   ```bash
   cargo fmt --check
   cargo clippy --workspace --all-targets
   ```

### Android (Kotlin + Jetpack Compose)

1. Open `android/` in **Android Studio** (or build via GitHub Actions workflow `.github/workflows/android-apk.yml`).
2. JDK 17 and Android SDK 35 are configured in `android/app/build.gradle.kts`.
3. To test on a physical device over Wi-Fi, enable **Wireless debugging** and run `adb install -r`.

## Pull Request Workflow

1. Fork the repository and create a branch from `main` (e.g. `feat/tls-pairing` or `fix/tray-focus`).
2. Keep pull requests focused and concise.
3. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `ci:`, `chore:`).
4. Ensure `cargo test --workspace` passes and release builds remain warning-free.
5. For UI changes, attach screenshots for **both Dark and Light themes**.

## Reporting Bugs

Please open a GitHub issue with:
- OS version (Windows / Linux distro / Android version & phone model)
- LiteLink version (`v0.4.0`, etc.)
- Steps to reproduce and any relevant logs (`logcat` on Android or debug console output on Desktop)
