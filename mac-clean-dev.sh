#!/usr/bin/env bash
# -----------------------------------------------------------------------------
# 🍏 Mac Dev Cleaner — Safe Edition 🧹
# -----------------------------------------------------------------------------
# Version: 0.1.0 (initial)
# Repo   : https://github.com/pradip-osp/mac-dev-cleaner
#
# ✅ Pretty interactive menu + logo
# ✅ Safe-by-default (does NOT touch Docker)
# ✅ Risky actions are OPTIONAL + double-confirmed
# ✅ Shows free space BEFORE/AFTER each action
#
# Run:
#   bash mac-dev-cleaner.sh
# -----------------------------------------------------------------------------

set -euo pipefail

# --- Colors ---
if [ -t 1 ]; then
  GREEN="\033[0;32m"; YELLOW="\033[0;33m"; RED="\033[0;31m"; BLUE="\033[0;34m"
  CYAN="\033[0;36m"; MAGENTA="\033[0;35m"; NC="\033[0m"; BOLD="\033[1m"; FAINT="\033[2m"
else
  GREEN=""; YELLOW=""; RED=""; BLUE=""; CYAN=""; MAGENTA=""; NC=""; BOLD=""; FAINT=""
fi

SCRIPT_VERSION="0.1.0"
BRAND_NAME="Mac Dev Cleaner"
REPO_URL="https://github.com/pradip-osp/mac-dev-cleaner"

# --- Logo ---
print_logo() {
  echo -e "${CYAN}${BOLD}"
  cat << "EOF"
███╗   ███╗ █████╗  ██████╗    ██████╗ ███████╗██╗   ██╗
████╗ ████║██╔══██╗██╔════╝    ██╔══██╗██╔════╝██║   ██║
██╔████╔██║███████║██║         ██║  ██║█████╗  ██║   ██║
██║╚██╔╝██║██╔══██║██║         ██║  ██║██╔══╝  ╚██╗ ██╔╝
██║ ╚═╝ ██║██║  ██║╚██████╗    ██████╔╝███████╗ ╚████╔╝
╚═╝     ╚═╝╚═╝  ╚═╝ ╚═════╝    ╚═════╝ ╚══════╝  ╚═══╝
 ██████╗██╗     ███████╗ █████╗ ███╗   ██╗███████╗██████╗
██╔════╝██║     ██╔════╝██╔══██╗████╗  ██║██╔════╝██╔══██╗
██║     ██║     █████╗  ███████║██╔██╗ ██║█████╗  ██████╔╝
██║     ██║     ██╔══╝  ██╔══██║██║╚██╗██║██╔══╝  ██╔══██╗
╚██████╗███████╗███████╗██║  ██║██║ ╚████║███████╗██║  ██║
 ╚═════╝╚══════╝╚══════╝╚═╝  ╚═╝╚═╝  ╚═══╝╚══════╝╚═╝  ╚═╝
EOF
  echo -e "${NC}"
}

# --- Helpers ---
term_cols() { tput cols 2>/dev/null || echo 80; }
print_line() { local c="${1:-─}"; printf "%$(term_cols)s\n" "" | tr " " "$c"; }

print_section() {
  echo -e "${BLUE}${BOLD}➤ $1${NC}"
  print_line "─"
}

print_item() {
  local icon="$1"; local color="$2"; local msg="$3"
  echo -e "${color}${icon} ${msg}${NC}"
}

pause() { read -r -p "Press Enter to continue..." _; }

free_space_human() { df -h / | awk 'NR==2 {print $4}'; }
disk_line() { echo -e "${MAGENTA}${BOLD}Free Space:${NC} ${GREEN}$(free_space_human)${NC}"; }

need_sudo_once() {
  if sudo -n true 2>/dev/null; then return 0; fi
  echo -e "${YELLOW}This action requires administrator privileges (sudo).${NC}"
  sudo -v
}

confirm_yes() {
  local prompt="$1"
  echo -e "${YELLOW}${prompt}${NC}"
  read -r -p "Type YES to confirm: " ans
  [[ "$ans" == "YES" ]]
}

rm_glob() {
  local pattern="$1"
  shopt -s nullglob dotglob
  local matches=( $pattern )
  shopt -u nullglob dotglob

  if (( ${#matches[@]} == 0 )); then
    print_item "ℹ️" "${FAINT}" "Skip (missing): $pattern"
    return 0
  fi

  for p in "${matches[@]}"; do
    print_item "✓" "${GREEN}" "Deleting: $p"
    rm -rf "$p" 2>/dev/null || true
  done
}

# -----------------------------------------------------------------------------
# SAFE ACTIONS
# -----------------------------------------------------------------------------
action_node_caches() {
  print_section "Node caches (npm / yarn / pnpm)"
  disk_line

  if command -v npm >/dev/null 2>&1; then
    print_item "✓" "${GREEN}" "npm cache clean --force"
    npm cache clean --force >/dev/null 2>&1 || true
  else
    print_item "✕" "${YELLOW}" "npm not found. Skipping."
  fi

  if command -v yarn >/dev/null 2>&1; then
    print_item "✓" "${GREEN}" "yarn cache clean"
    yarn cache clean >/dev/null 2>&1 || true
  else
    print_item "✕" "${YELLOW}" "yarn not found. Skipping."
  fi

  if command -v pnpm >/dev/null 2>&1; then
    print_item "✓" "${GREEN}" "pnpm store prune"
    pnpm store prune >/dev/null 2>&1 || true
  else
    print_item "✕" "${YELLOW}" "pnpm not found. Skipping."
  fi

  rm_glob "$HOME/.npm"
  rm_glob "$HOME/.cache/npm"
  rm_glob "$HOME/.yarn/cache"
  rm_glob "$HOME/Library/Caches/Yarn"
  rm_glob "$HOME/.pnpm-store"
  rm_glob "$HOME/Library/Caches/pnpm"
  rm_glob "$HOME/.node-gyp"
  rm_glob "$HOME/Library/Caches/node-gyp"

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_android_studio_gradle() {
  print_section "Android Studio + Gradle caches (safe)"
  disk_line

  if [ -d "$HOME/.gradle" ]; then
    print_item "✓" "${GREEN}" "Cleaning Gradle caches/daemon/native/wrapper dists..."
    rm_glob "$HOME/.gradle/caches"
    rm_glob "$HOME/.gradle/daemon"
    rm_glob "$HOME/.gradle/native"
    rm_glob "$HOME/.gradle/wrapper/dists"
  else
    print_item "✕" "${YELLOW}" "Gradle directory not found. Skipping Gradle."
  fi

  print_item "✓" "${GREEN}" "Cleaning Android Studio caches/logs (Google/JetBrains)..."
  rm_glob "$HOME/Library/Caches/Google/AndroidStudio*"
  rm_glob "$HOME/Library/Logs/Google/AndroidStudio*"
  rm_glob "$HOME/Library/Caches/JetBrains/AndroidStudio*"
  rm_glob "$HOME/Library/Logs/JetBrains/AndroidStudio*"
  rm_glob "$HOME/Library/Application Support/Google/AndroidStudio*/caches"
  rm_glob "$HOME/Library/Application Support/Google/AndroidStudio*/system/caches"
  rm_glob "$HOME/Library/Application Support/Google/AndroidStudio*/system/tmp"
  rm_glob "$HOME/Library/Application Support/Google/AndroidStudio*/system/log"

  rm_glob "$HOME/.android/build-cache"
  rm_glob "$HOME/.android/cache"

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_homebrew_safe() {
  print_section "Homebrew cleanup (unused deps + old versions)"
  disk_line

  if command -v brew >/dev/null 2>&1; then
    print_item "✓" "${GREEN}" "brew update"
    brew update >/dev/null 2>&1 || true

    print_item "✓" "${GREEN}" "brew autoremove (unused deps)"
    brew autoremove >/dev/null 2>&1 || true

    print_item "✓" "${GREEN}" "brew cleanup -s (old versions + cache)"
    brew cleanup -s >/dev/null 2>&1 || true
  else
    print_item "✕" "${YELLOW}" "Homebrew not found. Skipping."
  fi

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_macos_user_caches() {
  print_section "macOS user caches/logs (safe)"
  disk_line

  rm_glob "$HOME/Library/Caches/*"
  rm_glob "$HOME/Library/Logs/*"

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

# -----------------------------------------------------------------------------
# OPTIONAL / BIG ACTIONS (double-confirm)
# -----------------------------------------------------------------------------
action_ios_simulators_big() {
  print_section "iOS Simulator cleanup (BIG / optional)"
  disk_line

  echo -e "${YELLOW}Can free 10–40GB+ if you have many iOS runtimes.${NC}"
  echo -e "${YELLOW}You may need to re-download runtimes in Xcode.${NC}"
  echo ""

  if ! confirm_yes "Proceed with iOS Simulator cleanup?"; then
    print_item "ℹ️" "${YELLOW}" "Skipped."
    return 0
  fi

  need_sudo_once

  if command -v xcrun >/dev/null 2>&1; then
    print_item "✓" "${GREEN}" "xcrun simctl delete unavailable"
    xcrun simctl delete unavailable >/dev/null 2>&1 || true
  fi

  rm_glob "$HOME/Library/Developer/CoreSimulator/Devices"
  rm_glob "$HOME/Library/Developer/CoreSimulator/Caches"

  print_item "✓" "${GREEN}" "Removing CoreSimulator Images/Caches (system-wide)..."
  sudo rm -rf "/Library/Developer/CoreSimulator/Images" "/Library/Developer/CoreSimulator/Caches" 2>/dev/null || true
  sudo rm -rf "/System/Volumes/Data/Library/Developer/CoreSimulator/Images" "/System/Volumes/Data/Library/Developer/CoreSimulator/Caches" 2>/dev/null || true

  print_item "✅" "${GREEN}" "Done. Xcode → Settings/Preferences → Platforms to reinstall runtimes if needed."
  disk_line
}

action_ai_caches_optional() {
  print_section "AI tool caches (Codeium / Windsurf / Gemini) (optional)"
  disk_line

  echo -e "${YELLOW}Caches regenerate; may sign you out or re-download indexes/models.${NC}"
  echo ""

  if ! confirm_yes "Proceed with AI caches cleanup?"; then
    print_item "ℹ️" "${YELLOW}" "Skipped."
    return 0
  fi

  rm_glob "$HOME/.codeium/windsurf/database"
  rm_glob "$HOME/.codeium/cache"
  rm_glob "$HOME/.codeium/logs"
  rm_glob "$HOME/.windsurf"
  rm_glob "$HOME/Library/Application Support/Windsurf*"
  rm_glob "$HOME/Library/Caches/Windsurf*"

  rm_glob "$HOME/.gemini"
  rm_glob "$HOME/Library/Caches/*Gemini*"
  rm_glob "$HOME/Library/Application Support/*Gemini*"

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_android_avd_big() {
  print_section "Android emulators (AVDs) cleanup (optional / BIG)"
  disk_line

  echo -e "${YELLOW}Deletes emulator devices + snapshots under ~/.android/avd.${NC}"
  echo ""

  if ! confirm_yes "Proceed with Android AVD cleanup?"; then
    print_item "ℹ️" "${YELLOW}" "Skipped."
    return 0
  fi

  rm_glob "$HOME/.android/avd"
  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_android_sdk_extras_big() {
  print_section "Android SDK extras cleanup (optional / BIG)"
  disk_line

  local SDK="$HOME/Library/Android/sdk"
  if [ ! -d "$SDK" ]; then
    print_item "✕" "${YELLOW}" "Android SDK not found at $SDK. Skipping."
    return 0
  fi

  echo -e "${YELLOW}This may break builds until reinstalled via SDK Manager.${NC}"
  echo -e "${YELLOW}Targets: system-images, build-tools, platforms${NC}"
  echo ""

  if ! confirm_yes "Proceed with Android SDK extras cleanup?"; then
    print_item "ℹ️" "${YELLOW}" "Skipped."
    return 0
  fi

  rm_glob "$SDK/system-images"
  rm_glob "$SDK/build-tools"
  rm_glob "$SDK/platforms"

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_node_modules_optional() {
  print_section "node_modules cleanup (optional)"
  disk_line

  echo -e "${YELLOW}Deletes node_modules under a folder you choose.${NC}"
  echo -e "${YELLOW}You will need to reinstall dependencies later.${NC}"
  echo ""

  read -r -p "Enter absolute path to scan (e.g. /Users/$USER/projects): " SCAN_PATH
  if [ -z "${SCAN_PATH:-}" ] || [ ! -d "$SCAN_PATH" ]; then
    print_item "✕" "${YELLOW}" "Path not found. Skipping."
    return 0
  fi

  if ! confirm_yes "Delete ALL node_modules under: $SCAN_PATH ?"; then
    print_item "ℹ️" "${YELLOW}" "Skipped."
    return 0
  fi

  print_item "✓" "${GREEN}" "Deleting node_modules under: $SCAN_PATH"
  find "$SCAN_PATH" -type d -name node_modules -prune -exec rm -rf {} + 2>/dev/null || true

  print_item "✅" "${GREEN}" "Done."
  disk_line
}

action_big_file_scan() {
  print_section "Large file detector (> N GB) (NO deletion)"
  disk_line

  read -r -p "Minimum size in GB (default 1): " MIN_GB
  MIN_GB="${MIN_GB:-1}"

  print_item "🔎" "${CYAN}" "Scanning for files > ${MIN_GB}GB (may take time). Ctrl+C to stop."
  need_sudo_once
  sudo find / -type f -size +"${MIN_GB}"G 2>/dev/null \
    | while read -r f; do
        sudo /bin/ls -lh "$f" 2>/dev/null | awk '{print $5 "\t" $9}'
      done | sort -hr | head -200

  print_item "✅" "${GREEN}" "Scan complete (top 200 shown)."
  pause
}

# --- All-in-one ---
action_all_safe() {
  print_section "Run ALL SAFE cleanups"
  action_node_caches
  action_android_studio_gradle
  action_homebrew_safe
  action_macos_user_caches
  print_item "✅" "${GREEN}" "All SAFE cleanups completed."
}

action_all_big_no_docker() {
  print_section "Run ALL (SAFE + BIG OPTIONAL) — NO Docker"
  action_all_safe
  action_ios_simulators_big
  action_ai_caches_optional
  action_android_avd_big
  action_android_sdk_extras_big
  print_item "✅" "${GREEN}" "All selected BIG cleanups completed."
}

# --- Menu ---
display_menu() {
  clear
  print_logo
  echo -e "${FAINT}  ${BRAND_NAME}  |  v${SCRIPT_VERSION}  |  ${REPO_URL}${NC}"
  disk_line
  echo ""
  print_section "Menu"
  echo -e "${RED} 0.${NC} ${BOLD}Exit${NC}"
  echo -e "${GREEN} 1.${NC} Run ALL SAFE cleanups (recommended)"
  echo -e "${GREEN} 2.${NC} Node caches (npm/yarn/pnpm)"
  echo -e "${GREEN} 3.${NC} Android Studio + Gradle caches"
  echo -e "${GREEN} 4.${NC} Homebrew cleanup (unused deps + old versions)"
  echo -e "${GREEN} 5.${NC} macOS user caches/logs (safe)"
  echo -e "${YELLOW} 6.${NC} iOS Simulator cleanup (BIG)  ${FAINT}(optional)${NC}"
  echo -e "${YELLOW} 7.${NC} AI caches (Codeium/Windsurf/Gemini)  ${FAINT}(optional)${NC}"
  echo -e "${YELLOW} 8.${NC} Android AVD cleanup (emulators)  ${FAINT}(optional)${NC}"
  echo -e "${YELLOW} 9.${NC} Android SDK extras cleanup (BIG)  ${FAINT}(optional)${NC}"
  echo -e "${YELLOW}10.${NC} node_modules cleanup (choose folder)  ${FAINT}(optional)${NC}"
  echo -e "${CYAN}11.${NC} Large file detector (> N GB)  ${FAINT}(no deletion)${NC}"
  echo -e "${MAGENTA}12.${NC} Run ALL (SAFE + BIG OPTIONAL) — NO Docker"
  echo ""
  echo -ne "→ Enter your choice (0-12): ${NC}"
}

main_loop() {
  clear
  echo -e "${GREEN}${BOLD}🍏 ${BRAND_NAME}${NC}"
  echo "Deletes development caches to free disk space."
  echo -e "${YELLOW}Tip:${NC} Close Xcode/Android Studio/VSCode before running."
  echo -e "${YELLOW}Note:${NC} Docker is NOT touched."
  echo ""
  read -r -p "Start ${BRAND_NAME}? (y/N): " ok
  if [[ "$ok" != "y" && "$ok" != "Y" ]]; then
    echo "Cancelled."
    exit 0
  fi

  while true; do
    display_menu
    read -r choice
    echo ""

    local before="$(free_space_human)"
    case "$choice" in
      0) print_item "👋" "${GREEN}" "Goodbye!"; exit 0 ;;
      1) action_all_safe ;;
      2) action_node_caches ;;
      3) action_android_studio_gradle ;;
      4) action_homebrew_safe ;;
      5) action_macos_user_caches ;;
      6) action_ios_simulators_big ;;
      7) action_ai_caches_optional ;;
      8) action_android_avd_big ;;
      9) action_android_sdk_extras_big ;;
      10) action_node_modules_optional ;;
      11) action_big_file_scan ;;
      12) action_all_big_no_docker ;;
      *) print_item "✕" "${RED}" "Invalid choice. Please select 0-12." ;;
    esac

    local after="$(free_space_human)"
    echo ""
    print_line "─"
    echo -e "${BLUE}${BOLD}Disk space before:${NC} ${before}"
    echo -e "${BLUE}${BOLD}Disk space after :${NC} ${after}"
    print_line "─"
    echo ""
    pause
  done
}

main_loop