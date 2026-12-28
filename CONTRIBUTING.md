# Contributing to LiteLink

Thank you for helping improve **LiteLink** by **[Pruthiraj Lenka](https://github.com/Pruthiraj2007)**.

---

## Repository Layout

| Path | Purpose |
| :--- | :--- |
| `crates/litelink-core/` | Shared wire protocol, config schema, security helpers & filename sanitizer |
| `crates/litelink-desktop/` | Cross-platform Rust desktop app (Windows + Linux, `egui`, `axum`, `tokio`) |
| `android/` | Kotlin + Jetpack Compose Material 3 companion app |
| `packaging/windows/` | Inno Setup 6 GUI wizard (`LiteLink.iss`) & PowerShell wizard (`install.ps1`) |
| `packaging/linux/` | `install.sh`, `build-deb.sh` (with `ar`+`tar` fallback), `.desktop` & systemd unit |
| `docs/` | Wire protocol specification & roadmap |
| `assets/` | Unified brand SVG/PNG/ICO assets & banner |
| `site/` | Zero-dependency GitHub Pages download site |
| `.github/workflows/` | Automated Android APK, Desktop Release & GitHub Pages workflows |

---

## Local Development Workflow

### Desktop (`crates/litelink-desktop`)

```bash
# Linux (Debian/Ubuntu) build dependencies
sudo apt install -y build-essential pkg-config libgtk-3-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev \
  libssl-dev libdbus-1-dev libayatana-appindicator3-dev libnotify-bin

# Check, test, and run
cargo check --workspace --all-targets
cargo test --workspace
cargo run -p litelink-desktop
```

When modifying Linux packaging scripts (`packaging/linux/*.sh`), verify shell syntax and local staging:

```bash
bash -n packaging/linux/install.sh packaging/linux/build-deb.sh
cargo build --release -p litelink-desktop
./packaging/linux/build-deb.sh 1.0.6 dist
```

### Android (`android/`)

1. Open `android/` in **Android Studio**, or build with Gradle `8.10.2` via `.github/workflows/android-apk.yml`.
2. JDK `17`, `compileSdk = 35`, and `targetSdk = 35` are configured in `android/app/build.gradle.kts`.
3. Install onto a physical device with `adb install -r <apk>`.

> [!NOTE]
> Release APK builds require valid signing credentials in `android/key.properties` (or `ANDROID_KEYSTORE_*` GitHub Actions secrets). Silent fallback to debug signing is intentionally disabled.

---

## Contribution Guidelines

- **Keep RAM & Binary Size Low**: Avoid heavy runtimes (Electron, Chromium, WebView2) and stream files with fixed `64 KB` buffers (`STREAM_BUFFER_BYTES`).
- **Keep All Platforms in Sync**: Protocol changes belong in `crates/litelink-core/src/protocol.rs` and must be documented in [docs/ANDROID_PROTOCOL.md](docs/ANDROID_PROTOCOL.md).
- **No Leaked Secrets**: Never commit `key.properties`, `.jks`/`.keystore` files, `config.json`, or tokens.
- **Conventional Commits**: Use `feat:`, `fix:`, `docs:`, `ci:`, or `chore:`.
- **Clean Builds**: Ensure `cargo check --workspace --all-targets` and `cargo test --workspace` pass with **0 warnings**, and follow [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- **UI Screenshots**: Attach both **Dark** and **Light** screenshots for visual changes.

---

<div align="center">
  <p><strong>Built by <a href="https://github.com/Pruthiraj2007">Pruthiraj Lenka</a></strong></p>
  <p>
    <a href="README.md">README</a> •
    <a href="SECURITY.md">Security Policy</a> •
    <a href="CODE_OF_CONDUCT.md">Code of Conduct</a> •
    <a href="LICENSE">MIT License</a>
  </p>
</div>
