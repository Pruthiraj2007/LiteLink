#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.10}"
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

cat > "${PKG_ROOT}/DEBIAN/prerm" <<'PRERM'
#!/usr/bin/env bash
set -e

stop_user_service() {
  local action="$1"
  command -v systemctl >/dev/null 2>&1 || return 0
  if [ "$(id -u)" -ne 0 ]; then
    systemctl --user stop litelink.service >/dev/null 2>&1 || true
    if [ "${action}" = "remove" ]; then
      systemctl --user disable litelink.service >/dev/null 2>&1 || true
    fi
    return 0
  fi
  for runtime_dir in /run/user/*; do
    [ -S "${runtime_dir}/bus" ] || continue
    local uid user_name
    uid="$(basename "${runtime_dir}")"
    case "${uid}" in
      ''|*[!0-9]*) continue ;;
    esac
    user_name="$(id -un "${uid}" 2>/dev/null || true)"
    [ -n "${user_name}" ] || continue
    if command -v runuser >/dev/null 2>&1; then
      runuser -u "${user_name}" -- env \
        "XDG_RUNTIME_DIR=${runtime_dir}" \
        "DBUS_SESSION_BUS_ADDRESS=unix:path=${runtime_dir}/bus" \
        systemctl --user stop litelink.service >/dev/null 2>&1 || true
      if [ "${action}" = "remove" ]; then
        runuser -u "${user_name}" -- env \
          "XDG_RUNTIME_DIR=${runtime_dir}" \
          "DBUS_SESSION_BUS_ADDRESS=unix:path=${runtime_dir}/bus" \
          systemctl --user disable litelink.service >/dev/null 2>&1 || true
      fi
    elif command -v su >/dev/null 2>&1; then
      su -s /bin/sh "${user_name}" -c \
        "XDG_RUNTIME_DIR='${runtime_dir}' DBUS_SESSION_BUS_ADDRESS='unix:path=${runtime_dir}/bus' systemctl --user stop litelink.service" \
        >/dev/null 2>&1 || true
      if [ "${action}" = "remove" ]; then
        su -s /bin/sh "${user_name}" -c \
          "XDG_RUNTIME_DIR='${runtime_dir}' DBUS_SESSION_BUS_ADDRESS='unix:path=${runtime_dir}/bus' systemctl --user disable litelink.service" \
          >/dev/null 2>&1 || true
      fi
    fi
  done
}

stop_process() {
  # Linux /proc/<pid>/comm is truncated to 15 chars ("litelink-deskto").
  local comm_name="litelink-deskto"
  if command -v pkill >/dev/null 2>&1; then
    pkill -x "${comm_name}" >/dev/null 2>&1 || true
  fi
  if command -v pgrep >/dev/null 2>&1; then
    local waited=0
    while pgrep -x "${comm_name}" >/dev/null 2>&1 && [ "${waited}" -lt 20 ]; do
      sleep 0.1
      waited=$((waited + 1))
    done
    if pgrep -x "${comm_name}" >/dev/null 2>&1; then
      pkill -9 -x "${comm_name}" >/dev/null 2>&1 || true
    fi
  fi
}

case "${1:-}" in
  remove|upgrade|deconfigure)
    stop_user_service "${1}"
    stop_process
    ;;
esac
PRERM
chmod 755 "${PKG_ROOT}/DEBIAN/prerm"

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

cat > "${PKG_ROOT}/DEBIAN/postrm" <<'POSTRM'
#!/usr/bin/env bash
set -e
case "${1:-}" in
  remove|purge)
    if command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
      gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
    fi
    if command -v systemctl >/dev/null 2>&1 && [ "$(id -u)" -eq 0 ]; then
      for runtime_dir in /run/user/*; do
        [ -S "${runtime_dir}/bus" ] || continue
        uid="$(basename "${runtime_dir}")"
        case "${uid}" in
          ''|*[!0-9]*) continue ;;
        esac
        user_name="$(id -un "${uid}" 2>/dev/null || true)"
        [ -n "${user_name}" ] || continue
        if command -v runuser >/dev/null 2>&1; then
          runuser -u "${user_name}" -- env \
            "XDG_RUNTIME_DIR=${runtime_dir}" \
            "DBUS_SESSION_BUS_ADDRESS=unix:path=${runtime_dir}/bus" \
            systemctl --user daemon-reload >/dev/null 2>&1 || true
        elif command -v su >/dev/null 2>&1; then
          su -s /bin/sh "${user_name}" -c \
            "XDG_RUNTIME_DIR='${runtime_dir}' DBUS_SESSION_BUS_ADDRESS='unix:path=${runtime_dir}/bus' systemctl --user daemon-reload" \
            >/dev/null 2>&1 || true
        fi
      done
    fi
    ;;
esac
POSTRM
chmod 755 "${PKG_ROOT}/DEBIAN/postrm"

cat > "${PKG_ROOT}/DEBIAN/control" <<EOF
Package: litelink
Version: ${VERSION}
Section: net
Priority: optional
Architecture: amd64
Maintainer: Pruthiraj Lenka <pruthirajlenka.rion@gmail.com>
Depends: libc6, libgtk-3-0, libglib2.0-0, libayatana-appindicator3-1, libxkbcommon0, libxcb-render0, libxcb-shape0, libxcb-xfixes0, libx11-6, libwayland-client0
Recommends: libnotify-bin, playerctl, bluez, wl-clipboard | xclip, wtype | ydotool
Homepage: https://github.com/Pruthiraj2007/LiteLink
Description: Ultra-lightweight phone-to-PC ecosystem built in Rust
 Connects Android phones to Linux/Windows desktops with instant QR pairing,
 two-way clipboard sync, live notifications, 64 KB streaming file transfers,
 Bluetooth discovery, Ring PC, fast-charging telemetry, and media controls.
EOF

OUT_DEB="${OUT_DIR}/LiteLink-v${VERSION}-Linux-amd64.deb"
if command -v dpkg-deb >/dev/null 2>&1; then
  dpkg-deb --build --root-owner-group "${PKG_ROOT}" "${OUT_DEB}"
else
  DEB_STAGE="${WORK_DIR}/deb-ar"
  mkdir -p "${DEB_STAGE}"
  printf '2.0\n' > "${DEB_STAGE}/debian-binary"
  tar --owner=0 --group=0 --numeric-owner -czf "${DEB_STAGE}/control.tar.gz" -C "${PKG_ROOT}/DEBIAN" .
  tar --owner=0 --group=0 --numeric-owner -czf "${DEB_STAGE}/data.tar.gz" -C "${PKG_ROOT}" --exclude='./DEBIAN' .
  rm -f "${OUT_DEB}"
  (cd "${DEB_STAGE}" && ar rcs "${DEB_STAGE}/pkg.deb" debian-binary control.tar.gz data.tar.gz)
  mv "${DEB_STAGE}/pkg.deb" "${OUT_DEB}"
fi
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
