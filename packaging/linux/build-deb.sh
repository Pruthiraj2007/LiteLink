#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.3}"
OUT_DIR="${2:-dist}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BIN_SRC="${REPO_ROOT}/target/release/litelink-desktop"

if [[ ! -f "${BIN_SRC}" ]]; then
  echo "Error: Build release binary first (cargo build --release -p litelink-desktop)"
  exit 1
fi

mkdir -p "${OUT_DIR}"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "${WORK_DIR}"' EXIT

# ---------------------------------------------------------------------------
# 1. Build Debian/Ubuntu .deb with ALL required runtime shared libraries
# ---------------------------------------------------------------------------
PKG_ROOT="${WORK_DIR}/deb"
mkdir -p "${PKG_ROOT}/DEBIAN" \
         "${PKG_ROOT}/usr/bin" \
         "${PKG_ROOT}/usr/lib/systemd/user" \
         "${PKG_ROOT}/usr/share/applications" \
         "${PKG_ROOT}/usr/share/icons/hicolor/256x256/apps" \
         "${PKG_ROOT}/usr/share/doc/litelink"

install -m 755 "${BIN_SRC}" "${PKG_ROOT}/usr/bin/litelink-desktop"
install -m 644 "${SCRIPT_DIR}/litelink.desktop" "${PKG_ROOT}/usr/share/applications/litelink.desktop"
sed 's|^ExecStart=.*|ExecStart=/usr/bin/litelink-desktop --headless|' \
  "${SCRIPT_DIR}/litelink.service" > "${PKG_ROOT}/usr/lib/systemd/user/litelink.service"
chmod 644 "${PKG_ROOT}/usr/lib/systemd/user/litelink.service"
if [[ -f "${REPO_ROOT}/assets/logo-256.png" ]]; then
  install -m 644 "${REPO_ROOT}/assets/logo-256.png" "${PKG_ROOT}/usr/share/icons/hicolor/256x256/apps/litelink.png"
fi
install -m 644 "${REPO_ROOT}/LICENSE" "${PKG_ROOT}/usr/share/doc/litelink/LICENSE"

cat > "${PKG_ROOT}/DEBIAN/postinst" <<'POSTINST'
#!/usr/bin/env bash
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
POSTINST
chmod 755 "${PKG_ROOT}/DEBIAN/postinst"

cat > "${PKG_ROOT}/DEBIAN/control" <<EOF
Package: litelink
Version: ${VERSION}
Section: net
Priority: optional
Architecture: amd64
Maintainer: Pruthiraj Lenka <pruthirajlenka.rion@gmail.com>
Depends: libc6, libgtk-3-0, libglib2.0-0, libayatana-appindicator3-1, libxkbcommon0, libxcb-render0, libxcb-shape0, libxcb-xfixes0, libx11-6
Recommends: libnotify-bin, playerctl, bluez, wl-clipboard | xclip, wtype | ydotool
Homepage: https://github.com/Pruthiraj2007/LiteLink
Description: Ultra-lightweight phone-to-PC ecosystem built in Rust
 Connects Android phones to Linux/Windows desktops with instant QR pairing,
 two-way clipboard sync, live notifications, 64 KB streaming file transfers,
 Bluetooth discovery, Ring PC, fast-charging telemetry, and media controls.
EOF

OUT_DEB="${OUT_DIR}/LiteLink-v${VERSION}-Linux-amd64.deb"
dpkg-deb --build --root-owner-group "${PKG_ROOT}" "${OUT_DEB}"
echo "Built ${OUT_DEB}"

# ---------------------------------------------------------------------------
# 2. Build Portable .tar.gz with install.sh Setup Wizard
# ---------------------------------------------------------------------------
STAGE="${WORK_DIR}/LiteLink-v${VERSION}-Linux-x64"
mkdir -p "${STAGE}"
cp "${BIN_SRC}" "${SCRIPT_DIR}/install.sh" "${SCRIPT_DIR}/litelink.desktop" "${SCRIPT_DIR}/litelink.service" \
   "${REPO_ROOT}/LICENSE" "${REPO_ROOT}/README.md" "${STAGE}/"
chmod 755 "${STAGE}/litelink-desktop" "${STAGE}/install.sh"
if [[ -f "${REPO_ROOT}/assets/logo-256.png" ]]; then
  cp "${REPO_ROOT}/assets/logo-256.png" "${STAGE}/litelink.png"
fi

TAR_OUT="${OUT_DIR}/LiteLink-v${VERSION}-Linux-x64.tar.gz"
tar -czf "${TAR_OUT}" -C "${WORK_DIR}" "LiteLink-v${VERSION}-Linux-x64"
echo "Built ${TAR_OUT}"

# ---------------------------------------------------------------------------
# 3. Build InkMD-style Single-File Self-Extracting Setup Wizard (.run)
# ---------------------------------------------------------------------------
RUN_OUT="${OUT_DIR}/LiteLink-v${VERSION}-Linux-x64-Setup.run"
cat > "${RUN_OUT}" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail

TMP_EXTRACT="$(mktemp -d -t litelink-setup-XXXXXX)"
trap 'rm -rf "${TMP_EXTRACT}"' EXIT

ARCHIVE_LINE="$(awk '/^__LITELINK_ARCHIVE_BELOW__$/ {print NR + 1; exit 0;}' "$0")"
if [[ -z "${ARCHIVE_LINE}" ]]; then
  echo "Corrupt LiteLink installer archive." >&2
  exit 1
fi

tail -n +"${ARCHIVE_LINE}" "$0" | tar -xz -C "${TMP_EXTRACT}"
BUNDLE_DIR="$(find "${TMP_EXTRACT}" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
chmod +x "${BUNDLE_DIR}/install.sh"
exec "${BUNDLE_DIR}/install.sh" "$@"
__LITELINK_ARCHIVE_BELOW__
STUB
cat "${TAR_OUT}" >> "${RUN_OUT}"
chmod 755 "${RUN_OUT}"
echo "Built ${RUN_OUT}"
