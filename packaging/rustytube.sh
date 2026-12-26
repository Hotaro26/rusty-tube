#!/usr/bin/env bash
set -euo pipefail

REPO="Hotaro26/rusty-tube"
API_URL="https://api.github.com/repos/${REPO}/releases/latest"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
BOLD='\033[1m'
DIM='\033[2m'
RESET='\033[0m'

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}" in
  Linux)  PLATFORM_NAME="Linux (${ARCH})" ;;
  Darwin) PLATFORM_NAME="macOS (${ARCH})" ;;
  *)
    echo -e "${RED}Unsupported OS: ${OS}. On Windows, run rustytube.ps1 in PowerShell.${RESET}" >&2
    exit 1
    ;;
esac

if ! command -v curl >/dev/null 2>&1; then
  echo -e "${RED}Error: curl is required.${RESET}" >&2
  exit 1
fi

draw_menu() {
  local selected="$1"
  local options=("Install RustyTube" "Update RustyTube" "Uninstall RustyTube" "Exit")
  clear 2>/dev/null || true
  echo -e "${RED}${BOLD}"
  echo "  ____            _       _____      _          "
  echo " |  _ \\ _   _ ___| |_ _  |_   _|   _| |__   ___ "
  echo " | |_) | | | / __| __| | | | || | | | '_ \\ / _ \\"
  echo " |  _ <| |_| \\__ \\ |_| |_| | || |_| | |_) |  __/"
  echo " |_| \\_\\\\__,_|___/\\__|\\__, |_| \\__,_|_.__/ \\___|"
  echo "                      |___/                     "
  echo -e "${RESET}${DIM}  Desktop Installer • ${PLATFORM_NAME}${RESET}"
  echo ""
  echo -e "  ${BOLD}Use ↑/↓ (or 1-4) and press Enter:${RESET}"
  echo ""
  for i in "${!options[@]}"; do
    local num=$((i + 1))
    if [[ "$i" -eq "$selected" ]]; then
      echo -e "  ${RED}${BOLD}❯ ${num}) ${options[$i]}${RESET}"
    else
      echo -e "    ${DIM}${num}) ${options[$i]}${RESET}"
    fi
  done
  echo ""
}

choose_action() {
  local selected=0
  local count=4

  if [[ ! -r /dev/tty ]]; then
    echo "1"
    return
  fi

  local old_tty
  old_tty="$(stty -g </dev/tty 2>/dev/null || true)"
  trap '[[ -n "${old_tty:-}" ]] && stty "${old_tty}" </dev/tty 2>/dev/null || true' RETURN

  while true; do
    draw_menu "$selected" >/dev/tty
    IFS= read -rsn1 key </dev/tty || break
    case "$key" in
      $'\x1b')
        IFS= read -rsn2 -t 0.1 rest </dev/tty || true
        case "$rest" in
          "[A"|"OA") selected=$(( (selected - 1 + count) % count )) ;;
          "[B"|"OB") selected=$(( (selected + 1) % count )) ;;
        esac
        ;;
      k|K) selected=$(( (selected - 1 + count) % count )) ;;
      j|J) selected=$(( (selected + 1) % count )) ;;
      1) echo "1"; return ;;
      2) echo "2"; return ;;
      3) echo "3"; return ;;
      4|q|Q) echo "4"; return ;;
      "") echo "$((selected + 1))"; return ;;
    esac
  done
  echo "$((selected + 1))"
}

fetch_asset_url() {
  local pattern="$1"
  local json
  json="$(curl -fsSL -H "User-Agent: RustyTube-Installer" "${API_URL}")"
  echo "${json}" \
    | grep -oE '"browser_download_url":[[:space:]]*"[^"]+"' \
    | sed -E 's/.*"([^"]+)"$/\1/' \
    | grep -E "${pattern}" \
    | head -n1
}

do_install_or_update() {
  local mode="$1"
  local tmp_dir
  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "${tmp_dir}"' RETURN

  echo -e "${CYAN}Fetching latest RustyTube release...${RESET}"
  if [[ "${OS}" == "Linux" ]]; then
    local url
    url="$(fetch_asset_url 'rustytube-linux-x86_64\.tar\.gz$')"
    if [[ -z "${url}" ]]; then
      echo -e "${RED}Could not find Linux release asset at ${API_URL}.${RESET}" >&2
      exit 1
    fi
    echo -e "${CYAN}${mode}ing from ${url}...${RESET}"
    curl -fL --progress-bar "${url}" -o "${tmp_dir}/rustytube.tar.gz"
    tar -xzf "${tmp_dir}/rustytube.tar.gz" -C "${tmp_dir}"
    local stage_dir
    stage_dir="$(find "${tmp_dir}" -maxdepth 2 -type f -name 'install.sh' -exec dirname {} \; | head -n1)"
    if [[ -z "${stage_dir}" ]]; then
      echo -e "${RED}Extracted archive is missing install.sh.${RESET}" >&2
      exit 1
    fi
    bash "${stage_dir}/install.sh"
    if [[ -f "${stage_dir}/uninstall.sh" ]]; then
      mkdir -p "${HOME}/.local/share/rustytube"
      install -m 755 "${stage_dir}/uninstall.sh" "${HOME}/.local/share/rustytube/uninstall.sh"
    fi
    echo -e "${GREEN}${BOLD}✓ RustyTube ${mode,,}ed successfully!${RESET}"
  elif [[ "${OS}" == "Darwin" ]]; then
    local url
    url="$(fetch_asset_url 'rustytube-macos-arm64\.zip$')"
    if [[ -z "${url}" ]]; then
      echo -e "${RED}Could not find macOS release asset at ${API_URL}.${RESET}" >&2
      exit 1
    fi
    echo -e "${CYAN}${mode}ing from ${url}...${RESET}"
    curl -fL --progress-bar "${url}" -o "${tmp_dir}/rustytube.zip"
    ditto -xk "${tmp_dir}/rustytube.zip" "${tmp_dir}/extracted"
    local stage_dir
    stage_dir="$(find "${tmp_dir}/extracted" -maxdepth 2 -type f -name 'install.sh' -exec dirname {} \; | head -n1)"
    if [[ -n "${stage_dir}" ]]; then
      bash "${stage_dir}/install.sh"
    else
      local app_src
      app_src="$(find "${tmp_dir}/extracted" -maxdepth 3 -type d -name 'RustyTube.app' | head -n1)"
      if [[ -z "${app_src}" ]]; then
        echo -e "${RED}Extracted archive is missing RustyTube.app.${RESET}" >&2
        exit 1
      fi
      xattr -dr com.apple.quarantine "${app_src}" 2>/dev/null || true
      rm -rf "/Applications/RustyTube.app"
      cp -R "${app_src}" "/Applications/RustyTube.app"
      xattr -dr com.apple.quarantine "/Applications/RustyTube.app" 2>/dev/null || true
    fi
    echo -e "${GREEN}${BOLD}✓ RustyTube ${mode,,}ed to /Applications/RustyTube.app!${RESET}"
  fi
}

do_uninstall() {
  echo -e "${YELLOW}Uninstalling RustyTube...${RESET}"
  if [[ "${OS}" == "Linux" ]]; then
    if [[ -x "${HOME}/.local/share/rustytube/uninstall.sh" ]]; then
      bash "${HOME}/.local/share/rustytube/uninstall.sh"
    else
      rm -f \
        "${HOME}/.local/bin/youtube-gpui" \
        "${HOME}/.local/share/applications/com.hotaro26.rustytube.desktop" \
        "${HOME}/.local/share/icons/hicolor/512x512/apps/com.hotaro26.rustytube.png" \
        "${HOME}/.local/share/icons/hicolor/scalable/apps/com.hotaro26.rustytube.svg" \
        "${HOME}/.local/share/rustytube/update.sh" \
        "${HOME}/.local/share/rustytube/uninstall.sh"
      if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "${HOME}/.local/share/applications" || true
      fi
      if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" || true
      fi
      echo "Uninstalled RustyTube from ${HOME}/.local"
    fi
  elif [[ "${OS}" == "Darwin" ]]; then
    local app_dst="/Applications/RustyTube.app"
    if [[ -d "${app_dst}" ]]; then
      if [[ -w "/Applications" ]]; then
        rm -rf "${app_dst}"
      else
        sudo rm -rf "${app_dst}"
      fi
      echo "Removed ${app_dst}"
    else
      echo "RustyTube.app is not installed in /Applications."
    fi
  fi
  echo -e "${GREEN}${BOLD}✓ Uninstall complete.${RESET}"
}

ACTION="$(choose_action)"
case "${ACTION}" in
  1) do_install_or_update "Install" ;;
  2) do_install_or_update "Update" ;;
  3) do_uninstall ;;
  4) echo "Cancelled."; exit 0 ;;
esac
