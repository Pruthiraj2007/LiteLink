#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.4.0}"
OUT_DIR="${2:-dist}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BIN_SRC="${REPO_ROOT}/target/release/litelink-desktop"

if [[ ! -f "${BIN_SRC}" ]]; then
  echo "Error: Build release binary first (cargo build --release -p litelink-desktop)"
  exit 1
fi

PKG_ROOT="$(mktemp -d)"
trap 'rm -rf "${PKG_ROOT}"' EXIT

mkdir -p "${PKG_ROOT}/DEBIAN" \
         "${PKG_ROOT}/usr/bin" \
         "${PKG_ROOT}/usr/share/applications" \
         "${PKG_ROOT}/usr/share/icons/hicolor/256x256/apps" \
         "${PKG_ROOT}/usr/share/doc/litelink" \
         "${OUT_DIR}"

install -m 755 "${BIN_SRC}" "${PKG_ROOT}/usr/bin/litelink-desktop"
install -m 644 "${SCRIPT_DIR}/litelink.desktop" "${PKG_ROOT}/usr/share/applications/litelink.desktop"
if [[ -f "${REPO_ROOT}/assets/logo-256.png" ]]; then
  install -m 644 "${REPO_ROOT}/assets/logo-256.png" "${PKG_ROOT}/usr/share/icons/hicolor/256x256/apps/litelink.png"
fi
install -m 644 "${REPO_ROOT}/LICENSE" "${PKG_ROOT}/usr/share/doc/litelink/LICENSE"

cat > "${PKG_ROOT}/DEBIAN/control" <<EOF
Package: litelink
Version: ${VERSION}
Section: net
Priority: optional
Architecture: amd64
Maintainer: Pruthiraj Lenka <pruthirajlenka.rion@gmail.com>
Depends: libc6, libgtk-3-0 | libglib2.0-0
Recommends: libnotify-bin, playerctl, bluez, libayatana-appindicator3-1
Homepage: https://github.com/Pruthiraj2007/LiteLink
Description: Ultra-lightweight phone-to-PC ecosystem built in Rust
 Connects Android phones to Linux/Windows desktops with instant QR pairing,
 two-way clipboard sync, live notifications, 64 KB streaming file transfers,
 Bluetooth discovery, Ring PC, and PC Media Remote.
EOF

OUT_DEB="${OUT_DIR}/litelink_${VERSION}_amd64.deb"
dpkg-deb --build --root-owner-group "${PKG_ROOT}" "${OUT_DEB}"
echo "Built ${OUT_DEB}"
