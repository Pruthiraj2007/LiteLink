#!/usr/bin/env bash
set -euo pipefail

APP_NAME="LiteLink"
BIN_NAME="litelink-desktop"
PREFIX="${HOME}/.local"
BIN_DIR="${PREFIX}/bin"
ICON_DIR="${PREFIX}/share/icons/hicolor/256x256/apps"
APP_DIR="${PREFIX}/share/applications"
AUTOSTART_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/autostart"
SYSTEMD_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

banner() {
  echo ""
  echo "  ============================================="
  echo "     LiteLink Setup Wizard  (Linux x64)"
  echo "  ============================================="
  echo ""
}

if [[ "${1:-}" == "--uninstall" ]]; then
  banner
  echo "Removing LiteLink..."
  pkill -x "${BIN_NAME}" >/dev/null 2>&1 || true
  systemctl --user disable --now litelink.service >/dev/null 2>&1 || true
  rm -f "${BIN_DIR}/${BIN_NAME}" \
        "${ICON_DIR}/litelink.png" \
        "${APP_DIR}/litelink.desktop" \
        "${AUTOSTART_DIR}/litelink.desktop" \
        "${SYSTEMD_DIR}/litelink.service"
  echo "LiteLink has been uninstalled."
  exit 0
fi

banner
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." 2>/dev/null && pwd || echo "${SCRIPT_DIR}")"

BIN_SRC=""
for candidate in \
  "${SCRIPT_DIR}/${BIN_NAME}" \
  "${REPO_ROOT}/target/release/${BIN_NAME}"; do
  if [[ -f "${candidate}" ]]; then
    BIN_SRC="${candidate}"
    break
  fi
done

if [[ -z "${BIN_SRC}" ]]; then
  echo "Error: ${BIN_NAME} not found. Build it first with:"
  echo "  cargo build --release -p litelink-desktop"
  exit 1
fi

AUTOSTART="y"
HEADLESS_SVC="n"
if [[ -t 0 && "${1:-}" != "--yes" ]]; then
  read -r -p "Enable LiteLink autostart on login? [Y/n] " AUTOSTART
  AUTOSTART="${AUTOSTART:-y}"
  read -r -p "Install systemd user service for headless background sync? [y/N] " HEADLESS_SVC
  HEADLESS_SVC="${HEADLESS_SVC:-n}"
fi

echo "[1/4] Stopping any running LiteLink instance..."
pkill -x "${BIN_NAME}" >/dev/null 2>&1 || true

echo "[2/4] Installing binary & icon to ${PREFIX}..."
mkdir -p "${BIN_DIR}" "${ICON_DIR}" "${APP_DIR}"
install -m 755 "${BIN_SRC}" "${BIN_DIR}/${BIN_NAME}"
if [[ -f "${SCRIPT_DIR}/litelink.png" ]]; then
  install -m 644 "${SCRIPT_DIR}/litelink.png" "${ICON_DIR}/litelink.png"
elif [[ -f "${REPO_ROOT}/assets/logo-256.png" ]]; then
  install -m 644 "${REPO_ROOT}/assets/logo-256.png" "${ICON_DIR}/litelink.png"
fi

echo "[3/4] Installing desktop launcher..."
sed "s|Exec=litelink-desktop|Exec=${BIN_DIR}/${BIN_NAME}|" \
  "${SCRIPT_DIR}/litelink.desktop" > "${APP_DIR}/litelink.desktop"
chmod 644 "${APP_DIR}/litelink.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APP_DIR}" || true

echo "[4/4] Configuring optional startup..."
if [[ "${AUTOSTART}" =~ ^[Yy]$ ]]; then
  mkdir -p "${AUTOSTART_DIR}"
  cp "${APP_DIR}/litelink.desktop" "${AUTOSTART_DIR}/litelink.desktop"
fi
if [[ "${HEADLESS_SVC}" =~ ^[Yy]$ ]]; then
  mkdir -p "${SYSTEMD_DIR}"
  cp "${SCRIPT_DIR}/litelink.service" "${SYSTEMD_DIR}/litelink.service"
  systemctl --user daemon-reload || true
  systemctl --user enable --now litelink.service || true
fi

echo ""
echo "LiteLink installed successfully!"
echo "  Binary:    ${BIN_DIR}/${BIN_NAME}"
echo "  Launcher:  ${APP_DIR}/litelink.desktop"
echo "  Uninstall: ${SCRIPT_DIR}/install.sh --uninstall"
echo ""
echo "Tip (optional tools for full Linux integration):"
echo "  playerctl (media control)  •  libnotify-bin (notifications)  •  bluez (Bluetooth)"
echo ""
