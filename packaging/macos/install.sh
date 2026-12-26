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

if [[ "${HAS_BUNDLED_MPV}" == "false" ]]; then
  if ! command -v brew >/dev/null 2>&1; then
    echo "Homebrew is required to install mpv (libmpv was not bundled). Installing Homebrew..."
    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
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

echo "Installed RustyTube to ${APP_DST}"
