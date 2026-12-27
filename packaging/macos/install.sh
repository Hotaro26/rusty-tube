#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_SRC="${SCRIPT_DIR}/RustyTube.app"
APP_DST="/Applications/RustyTube.app"

if [[ ! -d "${APP_SRC}" ]]; then
  echo "Error: RustyTube.app not found in ${SCRIPT_DIR}" >&2
  exit 1
fi

# Check if libmpv is bundled inside the app or available via Homebrew
HAS_BUNDLED_MPV=false
if compgen -G "${APP_SRC}/Contents/Frameworks/libmpv*.dylib" > /dev/null; then
  HAS_BUNDLED_MPV=true
fi

ensure_brew_on_path() {
  if command -v brew >/dev/null 2>&1; then
    return 0
  fi
  if [[ -x "/opt/homebrew/bin/brew" ]]; then
    eval "$(/opt/homebrew/bin/brew shellenv)"
    return 0
  fi
  if [[ -x "/usr/local/bin/brew" ]]; then
    eval "$(/usr/local/bin/brew shellenv)"
    return 0
  fi
  return 1
}

if [[ "${HAS_BUNDLED_MPV}" == "false" ]]; then
  if ! ensure_brew_on_path; then
    echo "Homebrew is required to install mpv (libmpv was not bundled). Installing Homebrew..."
    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
    ensure_brew_on_path || true
  fi
  if ! brew list mpv >/dev/null 2>&1; then
    echo "Installing mpv via Homebrew..."
    brew install mpv
  fi
fi

echo "Clearing macOS quarantine attribute..."
xattr -dr com.apple.quarantine "${APP_SRC}" 2>/dev/null || true

echo "Installing RustyTube.app to ${APP_DST}..."
if [[ -w "/Applications" ]]; then
  rm -rf "${APP_DST}"
  cp -R "${APP_SRC}" "${APP_DST}"
else
  sudo rm -rf "${APP_DST}"
  sudo cp -R "${APP_SRC}" "${APP_DST}"
fi
xattr -dr com.apple.quarantine "${APP_DST}" 2>/dev/null || true

if ! command -v yt-dlp >/dev/null 2>&1 && [[ ! -x "${HOME}/.local/bin/yt-dlp" ]]; then
  echo "yt-dlp not found. Installing yt-dlp..."
  if ensure_brew_on_path; then
    brew install yt-dlp || true
  else
    mkdir -p "${HOME}/.local/bin"
    curl -fL "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos" -o "${HOME}/.local/bin/yt-dlp" && chmod +x "${HOME}/.local/bin/yt-dlp" || \
      echo "Warning: Failed to download yt-dlp; fallback playback/download will remain optional." >&2
  fi
fi

echo "Installed RustyTube to ${APP_DST}"
