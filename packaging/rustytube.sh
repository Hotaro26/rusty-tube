#!/usr/bin/env bash
set -euo pipefail

REPO="Hotaro26/rusty-tube"
API_URL="https://api.github.com/repos/${REPO}/releases/latest"

# Colors
RED='\033[0;31m'
BRED='\033[1;31m'
GREEN='\033[0;32m'
BGREEN='\033[1;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
WHITE='\033[1;37m'
BOLD='\033[1m'
DIM='\033[2m'
RESET='\033[0m'

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}" in
  Linux)
    PLATFORM_NAME="Linux (${ARCH})"
    INSTALL_TARGET="${HOME}/.local/bin/youtube-gpui"
    ;;
  Darwin)
    PLATFORM_NAME="macOS (${ARCH})"
    INSTALL_TARGET="/Applications/RustyTube.app"
    ;;
  *)
    echo -e "${RED}Unsupported OS: ${OS}. On Windows, run rustytube.ps1 in PowerShell.${RESET}" >&2
    exit 1
    ;;
esac

if ! command -v curl >/dev/null 2>&1; then
  echo -e "${RED}Error: curl is required.${RESET}" >&2
  exit 1
fi

is_installed() {
  if [[ "${OS}" == "Linux" ]]; then
    [[ -x "${INSTALL_TARGET}" ]]
  else
    [[ -d "${INSTALL_TARGET}" ]]
  fi
}

show_cursor() {
  printf '\033[?25h' >/dev/tty 2>/dev/null || true
}

hide_cursor() {
  printf '\033[?25l' >/dev/tty 2>/dev/null || true
}

cleanup_global() {
  show_cursor
}
trap cleanup_global EXIT INT TERM

draw_header() {
  local animate="${1:-1}"
  clear 2>/dev/null || true
  local left_braces=(
    '   ╭─'
    '   │ '
    '  ─┤ '
    '   │ '
    '   ╰─'
    '     '
  )
  local play_icon=(
    '  █▄     '
    '  ███▄   '
    '  ██Ⓡ██  '
    '  ███▀   '
    '  █▀     '
    '         '
  )
  local right_braces=(
    '─╮  '
    ' │  '
    ' ├─ '
    ' │  '
    '─╯  '
    '    '
  )
  local banner=(
    '  ____            _       _____      _          '
    ' |  _ \ _   _ ___| |_ _  |_   _|   _| |__   ___ '
    ' | |_) | | | / __| __| | | | || | | | '\''_ \ / _ \'
    ' |  _ <| |_| \__ \ |_| |_| | || |_| | |_) |  __/'
    ' |_| \_\\__,_|___/\__|\__, |_| \__,_|_.__/ \___|'
    '                      |___/                     '
  )
  printf '\n'
  for i in "${!banner[@]}"; do
    printf '%b%s%b%b%s%b%b%s%b%b%s%b\n' \
      "${WHITE}" "${left_braces[$i]}" "${RESET}" \
      "${BRED}" "${play_icon[$i]}" "${RESET}" \
      "${WHITE}" "${right_braces[$i]}" "${RESET}" \
      "${BRED}" "${banner[$i]}" "${RESET}"
    [[ "$animate" -eq 1 ]] && sleep 0.06 2>/dev/null || true
  done

  local status_badge
  if is_installed; then
    status_badge="${BGREEN}● Installed${RESET} ${DIM}(${INSTALL_TARGET})${RESET}"
  else
    status_badge="${DIM}○ Not installed${RESET}"
  fi

  echo -e "  ${WHITE}Developer:${RESET} Hotaro26  ${DIM}•  https://github.com/${REPO}${RESET}"
  echo -e "  ${DIM}Desktop Installer • ${PLATFORM_NAME} • ${RESET}${status_badge}"
  echo ""
}

draw_options() {
  local selected="$1"
  local options=("Install RustyTube" "Update RustyTube" "Uninstall RustyTube" "Exit")
  local hints=("Download & install latest" "Upgrade existing app" "Remove app & shortcuts" "Quit installer")
  local inner_w=54
  printf '  %b╭────────────────────────────────────────────────────────╮%b\033[K\n' "${DIM}" "${RESET}"
  for i in "${!options[@]}"; do
    local num=$((i + 1))
    local row pad
    if [[ "$i" -eq "$selected" ]]; then
      row="❯ ${num}) ${options[$i]}  - ${hints[$i]}"
      pad=$((inner_w - ${#row}))
      (( pad < 0 )) && pad=0
      printf '  %b│%b %b%s%b%*s %b│%b\033[K\n' "${DIM}" "${RESET}" "${BRED}" "${row}" "${RESET}" "${pad}" "" "${DIM}" "${RESET}"
    else
      row="  ${num}) ${options[$i]}"
      pad=$((inner_w - ${#row}))
      (( pad < 0 )) && pad=0
      printf '  %b│%b %b%s%b%*s %b│%b\033[K\n' "${DIM}" "${RESET}" "${DIM}" "${row}" "${RESET}" "${pad}" "" "${DIM}" "${RESET}"
    fi
  done
  printf '  %b╰────────────────────────────────────────────────────────╯%b\033[K\n' "${DIM}" "${RESET}"
  printf '  %b↑/↓ or 1-4 to select • Enter to confirm • q to quit%b\033[K\n' "${DIM}" "${RESET}"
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
  restore_tty() {
    show_cursor
    [[ -n "${old_tty:-}" ]] && stty "${old_tty}" </dev/tty 2>/dev/null || true
  }
  trap restore_tty RETURN INT TERM

  hide_cursor
  draw_header 1 >/dev/tty
  draw_options "$selected" >/dev/tty

  local menu_lines=$((count + 3))
  while true; do
    IFS= read -rsn1 key </dev/tty || break
    local redraw=0
    case "$key" in
      $'\x1b')
        IFS= read -rsn2 -t 0.1 rest </dev/tty || true
        case "$rest" in
          "[A"|"OA") selected=$(( (selected - 1 + count) % count )); redraw=1 ;;
          "[B"|"OB") selected=$(( (selected + 1) % count )); redraw=1 ;;
        esac
        ;;
      k|K) selected=$(( (selected - 1 + count) % count )); redraw=1 ;;
      j|J) selected=$(( (selected + 1) % count )); redraw=1 ;;
      1) echo "1"; return ;;
      2) echo "2"; return ;;
      3) echo "3"; return ;;
      4|q|Q) echo "4"; return ;;
      "") echo "$((selected + 1))"; return ;;
    esac
    if [[ "$redraw" -eq 1 ]]; then
      printf '\033[%dA' "$menu_lines" >/dev/tty
      draw_options "$selected" >/dev/tty
    fi
  done
  echo "$((selected + 1))"
}

# Interactive horizontal [ Yes ] [ No ] selector with arrow keys
confirm_toggle() {
  local title="$1"
  local yes_label="${2:-Yes}"
  local no_label="${3:-No}"
  local choice=0

  if [[ ! -r /dev/tty ]]; then
    return 0
  fi

  local old_tty
  old_tty="$(stty -g </dev/tty 2>/dev/null || true)"
  restore_confirm_tty() {
    show_cursor
    [[ -n "${old_tty:-}" ]] && stty "${old_tty}" </dev/tty 2>/dev/null || true
  }
  trap restore_confirm_tty RETURN INT TERM

  hide_cursor
  draw_toggle_line() {
    local c="$1"
    printf '\r\033[K  %b  ' "${WHITE}${title}${RESET}" >/dev/tty
    if [[ "$c" -eq 0 ]]; then
      printf '\033[42;30;1m  ✓ %s  \033[0m  %b' "$yes_label" "${DIM}[ ${no_label} ]${RESET}" >/dev/tty
    else
      printf '%b  \033[41;37;1m  ✕ %s  \033[0m' "${DIM}[ ${yes_label} ]${RESET}" "$no_label" >/dev/tty
    fi
  }

  draw_toggle_line "$choice"
  while true; do
    IFS= read -rsn1 key </dev/tty || break
    case "$key" in
      $'\x1b')
        IFS= read -rsn2 -t 0.1 rest </dev/tty || true
        case "$rest" in
          "[C"|"OC"|"[D"|"OD") choice=$((1 - choice)); draw_toggle_line "$choice" ;;
        esac
        ;;
      h|H|l|L) choice=$((1 - choice)); draw_toggle_line "$choice" ;;
      y|Y) echo "" >/dev/tty; return 0 ;;
      n|N|q|Q) echo "" >/dev/tty; return 1 ;;
      "") echo "" >/dev/tty; return "$choice" ;;
    esac
  done
  echo "" >/dev/tty
  return 1
}

run_with_spinner() {
  local label="$1"
  shift
  local frames=("⠋" "⠙" "⠹" "⠸" "⠼" "⠴" "⠦" "⠧" "⠇" "⠏")
  local out_file
  out_file="$(mktemp)"

  hide_cursor
  "$@" >"${out_file}" 2>&1 &
  local pid=$!
  local idx=0
  while kill -0 "$pid" 2>/dev/null; do
    printf '\r\033[K  %b %s' "${CYAN}${frames[$idx]}${RESET}" "$label" >/dev/tty
    idx=$(( (idx + 1) % ${#frames[@]} ))
    sleep 0.08
  done
  wait "$pid"
  local rc=$?
  if [[ "$rc" -eq 0 ]]; then
    printf '\r\033[K  %b %s\n' "${BGREEN}✓${RESET}" "$label" >/dev/tty
  else
    printf '\r\033[K  %b %s\n' "${BRED}✕${RESET}" "$label" >/dev/tty
    cat "${out_file}" >&2
  fi
  rm -f "${out_file}"
  show_cursor
  return "$rc"
}

fetch_release_json() {
  curl -fsSL -H "User-Agent: RustyTube-Installer" "${API_URL}"
}

extract_tag_name() {
  echo "$1" | grep -oE '"tag_name":[[:space:]]*"[^"]+"' | head -n1 | sed -E 's/.*"([^"]+)"$/\1/'
}

extract_asset_url() {
  local json="$1"
  local pattern="$2"
  echo "${json}" \
    | grep -oE '"browser_download_url":[[:space:]]*"[^"]+"' \
    | sed -E 's/.*"([^"]+)"$/\1/' \
    | grep -E "${pattern}" \
    | head -n1
}

ensure_local_bin_on_path() {
  local bin_dir="${HOME}/.local/bin"
  if [[ ":${PATH}:" == *":${bin_dir}:"* ]]; then
    return 0
  fi
  local rc_file=""
  if [[ -n "${ZSH_VERSION:-}" ]] || [[ "${SHELL:-}" == */zsh ]]; then
    rc_file="${HOME}/.zshrc"
  else
    rc_file="${HOME}/.bashrc"
  fi
  if [[ -n "${rc_file}" ]] && ! grep -qs '\.local/bin' "${rc_file}" 2>/dev/null; then
    printf '\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "${rc_file}"
    echo -e "  ${DIM}Added ~/.local/bin to PATH in ${rc_file}${RESET}"
  fi
}

draw_info_box() {
  local inner_w=54
  local arg max_len=0
  for arg in "$@"; do
    local plain="${arg#*|}"
    (( ${#plain} > max_len )) && max_len=${#plain}
  done
  (( max_len > inner_w )) && inner_w=$max_len

  local border=""
  local k
  for ((k = 0; k < inner_w + 2; k++)); do border+="─"; done

  printf '  %b╭%s╮%b\n' "${DIM}" "${border}" "${RESET}"
  for arg in "$@"; do
    local label="${arg%%|*}"
    local val="${arg#*|}"
    local plain_len=$(( ${#label} + ${#val} ))
    local pad=$(( inner_w - plain_len ))
    (( pad < 0 )) && pad=0
    local val_color="${RESET}"
    if [[ "$label" == "Version: "* ]]; then
      val_color="${BGREEN}"
    fi
    printf '  %b│%b %b%s%b%b%s%b%*s %b│%b\n' \
      "${DIM}" "${RESET}" \
      "${WHITE}" "${label}" "${RESET}" \
      "${val_color}" "${val}" "${RESET}" \
      "${pad}" "" \
      "${DIM}" "${RESET}"
  done
  printf '  %b╰%s╯%b\n' "${DIM}" "${border}" "${RESET}"
}

do_install_or_update() {
  local mode="$1"
  local tmp_dir
  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "${tmp_dir}"' RETURN

  echo ""
  local rel_json_file="${tmp_dir}/release.json"
  run_with_spinner "Checking latest RustyTube release..." bash -c "curl -fsSL -H 'User-Agent: RustyTube-Installer' '${API_URL}' > '${rel_json_file}'"
  local rel_json version url
  rel_json="$(cat "${rel_json_file}")"
  version="$(extract_tag_name "${rel_json}")"

  if [[ "${OS}" == "Linux" ]]; then
    url="$(extract_asset_url "${rel_json}" 'rustytube-linux-x86_64\.tar\.gz$')"
  elif [[ "${ARCH}" == "arm64" || "${ARCH}" == "aarch64" ]]; then
    url="$(extract_asset_url "${rel_json}" 'rustytube-macos-arm64\.zip$')"
  else
    url="$(extract_asset_url "${rel_json}" 'rustytube-macos-x86_64\.zip$')"
  fi

  if [[ -z "${url}" ]]; then
    echo -e "  ${RED}Could not find release asset for ${PLATFORM_NAME} at ${API_URL}.${RESET}" >&2
    exit 1
  fi

  echo ""
  draw_info_box \
    "Action:  |${mode} RustyTube" \
    "Version: |${version:-latest}" \
    "Target:  |${INSTALL_TARGET}"
  echo ""

  local mode_lower
  mode_lower="$(printf '%s' "${mode}" | tr '[:upper:]' '[:lower:]')"
  if ! confirm_toggle "Proceed with ${mode_lower}?" "Confirm" "Cancel"; then
    echo -e "  ${DIM}Cancelled.${RESET}"
    exit 0
  fi

  echo ""
  echo -e "  ${CYAN}Downloading RustyTube ${version:-latest}...${RESET}"
  if [[ "${OS}" == "Linux" ]]; then
    curl -fL --progress-bar "${url}" -o "${tmp_dir}/rustytube.tar.gz"
    run_with_spinner "Extracting archive..." tar -xzf "${tmp_dir}/rustytube.tar.gz" -C "${tmp_dir}"
    local stage_dir
    stage_dir="$(find "${tmp_dir}" -maxdepth 2 -type f -name 'install.sh' -exec dirname {} \; | head -n1)"
    if [[ -z "${stage_dir}" ]]; then
      echo -e "  ${RED}Extracted archive is missing install.sh.${RESET}" >&2
      exit 1
    fi
    echo -e "  ${CYAN}Running installer & checking dependencies...${RESET}"
    bash "${stage_dir}/install.sh"
    if [[ -f "${stage_dir}/uninstall.sh" ]]; then
      mkdir -p "${HOME}/.local/share/rustytube"
      install -m 755 "${stage_dir}/uninstall.sh" "${HOME}/.local/share/rustytube/uninstall.sh"
    fi
    ensure_local_bin_on_path
    echo ""
    echo -e "  ${BGREEN}✓ RustyTube ${version} installed cleanly to ${INSTALL_TARGET}${RESET}"
    echo ""
    if confirm_toggle "Launch RustyTube now?" "Launch" "Done"; then
      nohup "${INSTALL_TARGET}" >/dev/null 2>&1 &
    fi
  else
    curl -fL --progress-bar "${url}" -o "${tmp_dir}/rustytube.zip"
    run_with_spinner "Extracting RustyTube.app..." ditto -xk "${tmp_dir}/rustytube.zip" "${tmp_dir}/extracted"
    local stage_dir
    stage_dir="$(find "${tmp_dir}/extracted" -maxdepth 2 -type f -name 'install.sh' -exec dirname {} \; | head -n1)"
    if [[ -n "${stage_dir}" ]]; then
      bash "${stage_dir}/install.sh"
    else
      local app_src
      app_src="$(find "${tmp_dir}/extracted" -maxdepth 3 -type d -name 'RustyTube.app' | head -n1)"
      if [[ -z "${app_src}" ]]; then
        echo -e "  ${RED}Extracted archive is missing RustyTube.app.${RESET}" >&2
        exit 1
      fi
      xattr -dr com.apple.quarantine "${app_src}" 2>/dev/null || true
      rm -rf "/Applications/RustyTube.app"
      cp -R "${app_src}" "/Applications/RustyTube.app"
      xattr -dr com.apple.quarantine "/Applications/RustyTube.app" 2>/dev/null || true
    fi
    ensure_local_bin_on_path
    echo ""
    echo -e "  ${BGREEN}✓ RustyTube ${version} installed cleanly to ${INSTALL_TARGET}${RESET}"
    echo ""
    if confirm_toggle "Launch RustyTube now?" "Launch" "Done"; then
      open "${INSTALL_TARGET}"
    fi
  fi
}

do_uninstall() {
  echo ""
  draw_info_box \
    "Action: |Uninstall RustyTube" \
    "Target: |${INSTALL_TARGET}"
  echo ""

  if ! confirm_toggle "Remove RustyTube from this system?" "Uninstall" "Cancel"; then
    echo -e "  ${DIM}Cancelled.${RESET}"
    exit 0
  fi

  echo ""
  if [[ "${OS}" == "Linux" ]]; then
    run_with_spinner "Removing RustyTube files..." bash -c '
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
        command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${HOME}/.local/share/applications" || true
        command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" || true
      fi
    '
  else
    if [[ -d "${INSTALL_TARGET}" ]]; then
      if [[ -w "/Applications" ]]; then
        run_with_spinner "Removing ${INSTALL_TARGET}..." rm -rf "${INSTALL_TARGET}"
      else
        sudo rm -rf "${INSTALL_TARGET}"
      fi
    fi
  fi
  echo -e "  ${BGREEN}✓ RustyTube uninstalled.${RESET}"
}

ACTION="$(choose_action)"
case "${ACTION}" in
  1) do_install_or_update "Install" ;;
  2)
    if ! is_installed; then
      echo ""
      echo -e "  ${YELLOW}RustyTube is not installed yet (${INSTALL_TARGET}).${RESET}"
      echo ""
      if confirm_toggle "Would you like to install RustyTube instead?" "Install" "Cancel"; then
        do_install_or_update "Install"
      fi
    else
      do_install_or_update "Update"
    fi
    ;;
  3)
    if ! is_installed; then
      echo ""
      echo -e "  ${YELLOW}RustyTube is not installed on this system.${RESET}"
      exit 0
    fi
    do_uninstall
    ;;
  4) echo "  Cancelled."; exit 0 ;;
esac
