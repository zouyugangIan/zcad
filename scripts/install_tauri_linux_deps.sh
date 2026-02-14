#!/usr/bin/env bash
set -euo pipefail

SCRIPT_NAME=$(basename "$0")
DRY_RUN=0
DISTRO_OVERRIDE=""

usage() {
  cat <<USAGE
$SCRIPT_NAME - Install Linux system dependencies for Tauri v2 desktop shell

Usage:
  bash scripts/install_tauri_linux_deps.sh [options]

Options:
  --dry-run            Print commands without executing them
  --distro <name>      Override distro detection: debian|fedora|arch|opensuse
  -h, --help           Show this help

Examples:
  bash scripts/install_tauri_linux_deps.sh --dry-run
  bash scripts/install_tauri_linux_deps.sh
USAGE
}

log() {
  printf '[tauri-deps] %s\n' "$1"
}

fail() {
  printf '[tauri-deps] ERROR: %s\n' "$1" >&2
  exit 1
}

command_exists() {
  command -v "$1" >/dev/null 2>&1
}

run_cmd() {
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '[dry-run] %s\n' "$*"
    return 0
  fi

  "$@"
}

declare -a SUDO=()
resolve_sudo() {
  if [[ "$EUID" -eq 0 ]]; then
    SUDO=()
    return 0
  fi

  if command_exists sudo; then
    SUDO=(sudo)
    return 0
  fi

  fail "sudo not found and current user is not root"
}

resolve_distro() {
  if [[ -n "$DISTRO_OVERRIDE" ]]; then
    echo "$DISTRO_OVERRIDE"
    return 0
  fi

  [[ -f /etc/os-release ]] || fail "cannot detect distro (missing /etc/os-release)"

  # shellcheck source=/dev/null
  source /etc/os-release
  local id="${ID:-}"
  local like="${ID_LIKE:-}"

  case "$id" in
    ubuntu|debian|linuxmint|pop|zorin)
      echo "debian"
      return 0
      ;;
    fedora|rhel|centos|rocky|almalinux)
      echo "fedora"
      return 0
      ;;
    arch|manjaro|endeavouros)
      echo "arch"
      return 0
      ;;
    opensuse*|sles)
      echo "opensuse"
      return 0
      ;;
  esac

  if [[ "$like" == *debian* ]]; then
    echo "debian"
  elif [[ "$like" == *fedora* || "$like" == *rhel* ]]; then
    echo "fedora"
  elif [[ "$like" == *arch* ]]; then
    echo "arch"
  elif [[ "$like" == *suse* ]]; then
    echo "opensuse"
  else
    fail "unsupported distro id=$id like=$like (use --distro override)"
  fi
}

apt_has_package() {
  local package_name="$1"
  apt-cache show "$package_name" >/dev/null 2>&1
}

dnf_has_package() {
  local package_name="$1"
  dnf -q list --available "$package_name" >/dev/null 2>&1
}

install_debian() {
  command_exists apt-get || fail "apt-get not found"

  local -a packages=(
    build-essential
    curl
    wget
    file
    pkg-config
    libssl-dev
    libglib2.0-dev
    libgtk-3-dev
    libgdk-pixbuf-2.0-dev
    libatk1.0-dev
    libayatana-appindicator3-dev
    librsvg2-dev
    patchelf
  )

  if apt_has_package libwebkit2gtk-4.1-dev; then
    packages+=(
      libwebkit2gtk-4.1-dev
      libjavascriptcoregtk-4.1-dev
      libsoup-3.0-dev
    )
  else
    packages+=(
      libwebkit2gtk-4.0-dev
      libjavascriptcoregtk-4.0-dev
      libsoup2.4-dev
    )
  fi

  run_cmd "${SUDO[@]}" apt-get update
  run_cmd "${SUDO[@]}" apt-get install -y "${packages[@]}"
}

install_fedora() {
  command_exists dnf || fail "dnf not found"

  local -a packages=(
    gcc
    gcc-c++
    make
    curl
    wget
    file
    pkgconf-pkg-config
    openssl-devel
    glib2-devel
    gtk3-devel
    gdk-pixbuf2-devel
    atk-devel
    librsvg2-devel
    libappindicator-gtk3-devel
  )

  if dnf_has_package webkit2gtk4.1-devel; then
    packages+=(
      webkit2gtk4.1-devel
      javascriptcoregtk4.1-devel
      libsoup3-devel
    )
  else
    packages+=(
      webkit2gtk3-devel
      javascriptcoregtk3-devel
      libsoup-devel
    )
  fi

  run_cmd "${SUDO[@]}" dnf install -y "${packages[@]}"
}

install_arch() {
  command_exists pacman || fail "pacman not found"

  local -a packages=(
    base-devel
    curl
    wget
    file
    pkgconf
    openssl
    glib2
    gtk3
    gdk-pixbuf2
    atk
    librsvg
    libappindicator-gtk3
    webkit2gtk
  )

  run_cmd "${SUDO[@]}" pacman -Syu --needed --noconfirm "${packages[@]}"
}

install_opensuse() {
  command_exists zypper || fail "zypper not found"

  local -a packages=(
    gcc
    gcc-c++
    make
    curl
    wget
    file
    pkgconf-pkg-config
    libopenssl-devel
    glib2-devel
    gtk3-devel
    gdk-pixbuf-devel
    atk-devel
    librsvg-devel
    libappindicator3-devel
    webkit2gtk3-devel
  )

  run_cmd "${SUDO[@]}" zypper --non-interactive install "${packages[@]}"
}

verify_pkg_config() {
  if ! command_exists pkg-config; then
    log "pkg-config not found; skip verification"
    return 0
  fi

  local -a must_have=(gdk-3.0 atk)
  local found_webkit=0

  for mod in "${must_have[@]}"; do
    if pkg-config --exists "$mod"; then
      log "verified pkg-config module: $mod"
    else
      fail "missing pkg-config module: $mod"
    fi
  done

  for mod in webkit2gtk-4.1 webkit2gtk-4.0; do
    if pkg-config --exists "$mod"; then
      log "verified pkg-config module: $mod"
      found_webkit=1
      break
    fi
  done

  if [[ "$found_webkit" -ne 1 ]]; then
    fail "missing pkg-config module: webkit2gtk-4.1 or webkit2gtk-4.0"
  fi
}

main() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --dry-run)
        DRY_RUN=1
        shift
        ;;
      --distro)
        [[ $# -ge 2 ]] || fail "--distro requires a value"
        DISTRO_OVERRIDE="$2"
        shift 2
        ;;
      -h|--help)
        usage
        exit 0
        ;;
      *)
        fail "unknown option: $1"
        ;;
    esac
  done

  resolve_sudo
  local distro
  distro=$(resolve_distro)
  log "detected distro profile: $distro"

  case "$distro" in
    debian)
      install_debian
      ;;
    fedora)
      install_fedora
      ;;
    arch)
      install_arch
      ;;
    opensuse)
      install_opensuse
      ;;
    *)
      fail "unsupported distro profile: $distro"
      ;;
  esac

  if [[ "$DRY_RUN" -eq 0 ]]; then
    verify_pkg_config
    log "done. next: cargo check --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml"
  else
    log "dry-run completed"
  fi
}

main "$@"
