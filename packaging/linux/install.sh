#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Check runtime dependencies (libmpv + vulkan/gtk) and install if missing
has_libmpv() {
  if command -v ldconfig >/dev/null 2>&1 && ldconfig -p 2>/dev/null | grep -q 'libmpv\.so'; then
    return 0
  fi
  if command -v pkg-config >/dev/null 2>&1 && pkg-config --exists mpv 2>/dev/null; then
    return 0
  fi
  return 1
}

if ! has_libmpv; then
  echo "libmpv not found. Attempting to install runtime dependencies..."
  if command -v apt-get >/dev/null 2>&1; then
    sudo apt-get update
    sudo apt-get install -y libmpv2 libvulkan1 libgtk-3-0 libwebkit2gtk-4.1-0 || \
      sudo apt-get install -y mpv libmpv1 libvulkan1 libgtk-3-0
  elif command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y mpv-libs vulkan-loader gtk3
  elif command -v pacman >/dev/null 2>&1; then
    sudo pacman -S --needed --noconfirm mpv vulkan-icd-loader gtk3
  elif command -v zypper >/dev/null 2>&1; then
    sudo zypper install -y libmpv2 libvulkan1 gtk3
  else
    echo "Warning: Please install libmpv (mpv) and Vulkan/GTK3 via your package manager." >&2
  fi
fi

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

if ! command -v yt-dlp >/dev/null 2>&1 && [[ ! -x "${HOME}/.local/bin/yt-dlp" ]]; then
  echo "yt-dlp not found. Installing yt-dlp to ${HOME}/.local/bin/yt-dlp..."
  if command -v curl >/dev/null 2>&1; then
    curl -fL "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux" -o "${HOME}/.local/bin/yt-dlp" && chmod +x "${HOME}/.local/bin/yt-dlp" || \
      echo "Warning: Failed to download yt-dlp; fallback playback/download will remain optional." >&2
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "${HOME}/.local/bin/yt-dlp" "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux" && chmod +x "${HOME}/.local/bin/yt-dlp" || \
      echo "Warning: Failed to download yt-dlp; fallback playback/download will remain optional." >&2
  fi
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" || true
fi

echo "Installed RustyTube to ${HOME}/.local/bin/youtube-gpui"
