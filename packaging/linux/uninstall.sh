#!/usr/bin/env bash
set -euo pipefail

rm -f \
  "${HOME}/.local/bin/youtube-gpui" \
  "${HOME}/.local/share/applications/com.hotaro26.rustytube.desktop" \
  "${HOME}/.local/share/icons/hicolor/512x512/apps/com.hotaro26.rustytube.png" \
  "${HOME}/.local/share/icons/hicolor/scalable/apps/com.hotaro26.rustytube.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${HOME}/.local/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" || true
fi

echo "Uninstalled RustyTube from ${HOME}/.local"
echo "User settings/cookies (if any) remain in ${HOME}/.config/youtube-gpui"
