#!/usr/bin/env bash
set -euo pipefail

APP_NAME="LiteLink"
BIN_NAME="litelink-desktop"
PREFIX="${HOME}/.local"
BIN_DIR="${PREFIX}/bin"
ICON_DIR="${PREFIX}/share/icons/hicolor/256x256/apps"
APP_DIR="${PREFIX}/share/applications"
INSTALLER_DIR="${PREFIX}/share/litelink"
AUTOSTART_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/autostart"
SYSTEMD_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

DO_UNINSTALL=0
ASSUME_YES=0
FORCE=0

for arg in "$@"; do
  case "${arg}" in
    --uninstall)
      DO_UNINSTALL=1
      ;;
    --yes|-y)
      ASSUME_YES=1
      ;;
    --force)
      FORCE=1
      ;;
    --help|-h)
      echo "Usage: $(basename "$0") [--yes] [--force] [--uninstall]"
      exit 0
      ;;
    *)
      echo "Unknown option: ${arg}" >&2
      echo "Usage: $(basename "$0") [--yes] [--force] [--uninstall]" >&2
      exit 1
      ;;
  esac
done

banner() {
  echo ""
  echo "  ============================================="
  echo "     LiteLink Setup Wizard  (Linux x64)"
  echo "  ============================================="
  echo ""
}

if [[ "${DO_UNINSTALL}" -eq 1 ]]; then
  banner
  echo "Removing LiteLink..."
  pkill -x "${BIN_NAME}" >/dev/null 2>&1 || true
  systemctl --user disable --now litelink.service >/dev/null 2>&1 || true
  rm -f "${BIN_DIR}/${BIN_NAME}" \
        "${ICON_DIR}/litelink.png" \
        "${APP_DIR}/litelink.desktop" \
        "${AUTOSTART_DIR}/litelink.desktop" \
        "${SYSTEMD_DIR}/litelink.service" \
        "${INSTALLER_DIR}/install.sh"
  rmdir "${INSTALLER_DIR}" >/dev/null 2>&1 || true
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APP_DIR}" || true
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
if [[ -t 0 && "${ASSUME_YES}" -eq 0 ]]; then
  read -r -p "Enable LiteLink autostart on login? [Y/n] " AUTOSTART
  AUTOSTART="${AUTOSTART:-y}"
  read -r -p "Install systemd user service for headless background sync? [y/N] " HEADLESS_SVC
  HEADLESS_SVC="${HEADLESS_SVC:-n}"
fi

# Avoid running both GUI autostart and headless systemd service simultaneously
if [[ "${HEADLESS_SVC}" =~ ^[Yy]$ ]]; then
  AUTOSTART="n"
fi

echo "[1/5] Checking system library compatibility..."
if command -v ldd >/dev/null 2>&1; then
  MISSING_LIBS="$(ldd "${BIN_SRC}" 2>/dev/null | awk '/not found/ {print $1}' | sort -u || true)"
  if [[ -n "${MISSING_LIBS}" ]]; then
    echo ""
    echo "Warning: missing shared libraries required by litelink-desktop:"
    echo "${MISSING_LIBS}" | sed 's/^/  - /'
    echo ""
    echo "Install them for your distro, then re-run this installer:"
    echo "  Arch / Omarchy:  sudo pacman -S gtk3 libayatana-appindicator libxkbcommon libxcb"
    echo "  Debian / Ubuntu: sudo apt install libgtk-3-0 libayatana-appindicator3-1 libxkbcommon0 libxcb-render0 libxcb-shape0 libxcb-xfixes0"
    echo "  Fedora:          sudo dnf install gtk3 libayatana-appindicator-gtk3 libxkbcommon libxcb"
    echo ""
    if [[ "${FORCE}" -eq 0 ]]; then
      if [[ -t 0 && "${ASSUME_YES}" -eq 0 ]]; then
        read -r -p "Continue installing anyway? [y/N] " CONT
        if [[ ! "${CONT:-n}" =~ ^[Yy]$ ]]; then
          exit 1
        fi
      else
        exit 1
      fi
    fi
  fi
fi

echo "[2/5] Stopping any running LiteLink instance..."
pkill -x "${BIN_NAME}" >/dev/null 2>&1 || true

echo "[3/5] Installing binary & icon to ${PREFIX}..."
mkdir -p "${BIN_DIR}" "${ICON_DIR}" "${APP_DIR}" "${INSTALLER_DIR}"
install -m 755 "${BIN_SRC}" "${BIN_DIR}/${BIN_NAME}"
if [[ -f "${SCRIPT_DIR}/litelink.png" ]]; then
  install -m 644 "${SCRIPT_DIR}/litelink.png" "${ICON_DIR}/litelink.png"
elif [[ -f "${REPO_ROOT}/assets/logo-256.png" ]]; then
  install -m 644 "${REPO_ROOT}/assets/logo-256.png" "${ICON_DIR}/litelink.png"
fi
if [[ "${SCRIPT_DIR}/install.sh" != "${INSTALLER_DIR}/install.sh" ]]; then
  install -m 755 "${SCRIPT_DIR}/install.sh" "${INSTALLER_DIR}/install.sh"
fi

echo "[4/5] Installing desktop launcher..."
ESCAPED_EXEC="$(printf '%s\n' "${BIN_DIR}/${BIN_NAME}" | sed 's/[&|\\]/\\&/g')"
sed "s|Exec=litelink-desktop|Exec=${ESCAPED_EXEC}|" \
  "${SCRIPT_DIR}/litelink.desktop" > "${APP_DIR}/litelink.desktop"
chmod 644 "${APP_DIR}/litelink.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APP_DIR}" || true

echo "[5/5] Configuring optional startup..."
if [[ "${HEADLESS_SVC}" =~ ^[Yy]$ ]]; then
  rm -f "${AUTOSTART_DIR}/litelink.desktop"
  mkdir -p "${SYSTEMD_DIR}"
  cp "${SCRIPT_DIR}/litelink.service" "${SYSTEMD_DIR}/litelink.service"
  systemctl --user daemon-reload || true
  systemctl --user enable --now litelink.service || true
elif [[ "${AUTOSTART}" =~ ^[Yy]$ ]]; then
  mkdir -p "${AUTOSTART_DIR}"
  cp "${APP_DIR}/litelink.desktop" "${AUTOSTART_DIR}/litelink.desktop"
fi

echo ""
echo "LiteLink installed successfully!"
echo "  Binary:    ${BIN_DIR}/${BIN_NAME}"
echo "  Launcher:  ${APP_DIR}/litelink.desktop"
echo "  Uninstall: ${INSTALLER_DIR}/install.sh --uninstall"
echo ""
echo "Tip (optional tools for full Linux / Wayland integration):"
echo "  playerctl (media control)  •  libnotify-bin (notifications)  •  bluez (Bluetooth)"
echo "  Wayland: wl-clipboard (clipboard)  •  wtype / ydotool (optional input automation)"
echo ""
