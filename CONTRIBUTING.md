# Contributing to LiteLink

Thank you for contributing to **LiteLink**! Bug reports, feature ideas, documentation improvements, and pull requests are all welcome.

---

## Ground Rules

- **Keep RAM and binary size low.** Avoid heavy runtimes (Electron, Chromium, WebView2) and unbounded in-memory file buffering. Stream files with fixed buffers (`STREAM_BUFFER_BYTES = 64 KB`).
- **Keep Windows, Linux, and Android in sync.** Protocol changes belong in `crates/litelink-core/src/protocol.rs` and must be updated in [docs/ANDROID_PROTOCOL.md](docs/ANDROID_PROTOCOL.md).
- **Follow the Code of Conduct.** Review [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before participating.

---

## Development Setup

### Desktop (Rust — Windows & Linux)

1. Install Rust via [rustup.rs](https://rustup.rs/).
2. On **Linux (Debian/Ubuntu)**, install system dependencies for `egui`, Wayland/X11 clipboard, and system tray:
   ```bash
   sudo apt install -y build-essential pkg-config libgtk-3-dev libxcb-render0-dev \
     libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev \
     libssl-dev libdbus-1-dev libayatana-appindicator3-dev libnotify-bin
   ```
3. Build, test, and run locally:
   ```bash
   cargo check --workspace --all-targets
   cargo test --workspace
   cargo run -p litelink-desktop
   ```
4. Check formatting and lints before opening a PR:
   ```bash
   cargo fmt --check
   cargo clippy --workspace --all-targets
   ```

### Android (Kotlin + Jetpack Compose)

1. Open `android/` in **Android Studio**, or build with Gradle `8.10.2` via `.github/workflows/android-apk.yml`.
2. JDK `17`, `compileSdk = 35`, and `targetSdk = 35` are configured in `android/app/build.gradle.kts`.
3. Install onto a physical device with `adb install -r <apk>`.

> [!NOTE]
> Release APK builds require valid signing credentials in `android/key.properties` (or `ANDROID_KEYSTORE_*` GitHub Actions secrets). Silent fallback to debug signing is intentionally disabled.

---

## Pull Request Workflow

1. Fork the repository and create a branch from `main` (e.g. `feat/tls-pairing` or `fix/tray-focus`).
2. Keep pull requests focused and minimal.
3. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, `ci:`, `chore:`).
4. Ensure `cargo check --workspace --all-targets` and `cargo test --workspace` pass with **0 warnings**.
5. For UI changes, include screenshots for both **Dark** and **Light** themes.

---

## Reporting Bugs

Open a GitHub issue with:

- Operating system and version (Windows / Linux distro + X11 or Wayland / Android version & device model)
- LiteLink version (e.g. `v1.0.6`)
- Exact steps to reproduce
- Relevant logs (`logcat` on Android, terminal/systemd output on Desktop)
