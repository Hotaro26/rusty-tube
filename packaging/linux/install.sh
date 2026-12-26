#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="${SCRIPT_DIR}/youtube-gpui"
ICON_PNG_SRC="${SCRIPT_DIR}/rustytube-512.png"
ICON_SVG_SRC="${SCRIPT_DIR}/rustytube-app-icon.svg"
DESKTOP_SRC="${SCRIPT_DIR}/com.hotaro26.rustytube.desktop"
UPDATE_SRC="${SCRIPT_DIR}/update.sh"

mkdir -p "${HOME}/.local/bin" \
  "${HOME}/.local/share/applications" \
  "${HOME}/.local/share/rustytube" \
  "${HOME}/.local/share/icons/hicolor/512x512/apps" \
  "${HOME}/.local/share/icons/hicolor/scalable/apps"

if [[ -f "${BIN_SRC}" ]]; then
  install -m 755 "${BIN_SRC}" "${HOME}/.local/bin/youtube-gpui"
fi
if [[ -f "${UPDATE_SRC}" ]]; then
  install -m 755 "${UPDATE_SRC}" "${HOME}/.local/share/rustytube/update.sh"
fi
if [[ -f "${ICON_PNG_SRC}" ]]; then
  install -m 644 "${ICON_PNG_SRC}" "${HOME}/.local/share/icons/hicolor/512x512/apps/com.hotaro26.rustytube.png"
fi
if [[ -f "${ICON_SVG_SRC}" ]]; then
  install -m 644 "${ICON_SVG_SRC}" "${HOME}/.local/share/icons/hicolor/scalable/apps/com.hotaro26.rustytube.svg"
fi
if [[ -f "${DESKTOP_SRC}" ]]; then
  sed "s|^Exec=youtube-gpui$|Exec=${HOME}/.local/bin/youtube-gpui|" "${DESKTOP_SRC}" \
    > "${HOME}/.local/share/applications/com.hotaro26.rustytube.desktop"
  chmod 644 "${HOME}/.local/share/applications/com.hotaro26.rustytube.desktop"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${HOME}/.local/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" || true
fi

echo "Installed RustyTube to ${HOME}/.local/bin/youtube-gpui"
