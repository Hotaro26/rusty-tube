#!/usr/bin/env bash
set -euo pipefail

REPO="Hotaro26/rusty-tube"
API_URL="https://api.github.com/repos/${REPO}/releases/latest"

OS="$(uname -s)"
case "${OS}" in
  Linux)
    ASSET_PATTERN="rustytube-linux-x86_64.tar.gz"
    ;;
  Darwin)
    ASSET_PATTERN="rustytube-macos-arm64.zip"
    ;;
  *)
    echo "Unsupported OS for update.sh: ${OS}" >&2
    exit 1
    ;;
esac

echo "Checking latest release for ${REPO} (${ASSET_PATTERN})..."
RELEASE_JSON="$(curl -fsSL -H "User-Agent: RustyTube-Updater" "${API_URL}")"

LATEST_TAG="$(printf '%s' "${RELEASE_JSON}" | grep -m1 '"tag_name"' | sed -E 's/.*"tag_name"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/')"
DOWNLOAD_URL="$(printf '%s' "${RELEASE_JSON}" | grep -oE "https://[^\"]+/${ASSET_PATTERN}" | head -n1)"

if [[ -z "${DOWNLOAD_URL}" ]]; then
  echo "Could not find ${ASSET_PATTERN} in latest release (${LATEST_TAG:-unknown})." >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

ARCHIVE_PATH="${TMP_DIR}/${ASSET_PATTERN}"
echo "Downloading ${LATEST_TAG} from ${DOWNLOAD_URL}..."
curl -fSL -o "${ARCHIVE_PATH}" "${DOWNLOAD_URL}"

if [[ "${OS}" == "Linux" ]]; then
  tar -xzf "${ARCHIVE_PATH}" -C "${TMP_DIR}"
  STAGE_DIR="$(find "${TMP_DIR}" -maxdepth 1 -type d -name 'rustytube-*' | head -n1)"
  if [[ -z "${STAGE_DIR}" || ! -x "${STAGE_DIR}/install.sh" ]]; then
    echo "Extracted archive missing install.sh" >&2
    exit 1
  fi
  bash "${STAGE_DIR}/install.sh"
  echo "RustyTube updated to ${LATEST_TAG}."
else
  ditto -xk "${ARCHIVE_PATH}" "${TMP_DIR}/extracted"
  APP_SRC="$(find "${TMP_DIR}/extracted" -maxdepth 2 -name 'RustyTube.app' | head -n1)"
  if [[ -z "${APP_SRC}" ]]; then
    echo "Extracted archive missing RustyTube.app" >&2
    exit 1
  fi
  rm -rf "/Applications/RustyTube.app"
  cp -R "${APP_SRC}" "/Applications/RustyTube.app"
  echo "RustyTube updated to ${LATEST_TAG} in /Applications/RustyTube.app."
fi
