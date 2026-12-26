#!/usr/bin/env bash
set -euo pipefail

APP_DST="/Applications/RustyTube.app"

if [[ -d "${APP_DST}" ]]; then
  if [[ -w "/Applications" ]]; then
    rm -rf "${APP_DST}"
  else
    sudo rm -rf "${APP_DST}"
  fi
fi

echo "Uninstalled RustyTube from ${APP_DST}"
echo "User settings/cookies (if any) remain in ${HOME}/Library/Application Support/youtube-gpui"
