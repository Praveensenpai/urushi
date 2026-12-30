#!/usr/bin/env bash
set -euo pipefail
IFS=$'\n\t'

readonly REPO="Praveensenpai/urushi"
readonly BIN_NAME="urushi"
readonly APP_NAME="Urushi"
readonly APP_ID="io.github.praveensenpai.urushi"
TMP_DIR=""

if [ -t 2 ]; then
    C_BLUE=$'\033[1;34m' C_YELLOW=$'\033[1;33m' C_RED=$'\033[1;31m' C_GREEN=$'\033[1;32m' C_RESET=$'\033[0m'
else
    C_BLUE="" C_YELLOW="" C_RED="" C_GREEN="" C_RESET=""
fi

log_info() { printf "%s[INFO]%s %s\n" "$C_BLUE" "$C_RESET" "$*" >&2; }
log_warn() { printf "%s[WARN]%s %s\n" "$C_YELLOW" "$C_RESET" "$*" >&2; }
log_error() { printf "%s[ERROR]%s %s\n" "$C_RED" "$C_RESET" "$*" >&2; }
log_ok() { printf "%s[OK]%s %s\n" "$C_GREEN" "$C_RESET" "$*" >&2; }

cleanup() {
    local exit_code=$?
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
    exit "$exit_code"
}
trap cleanup EXIT INT TERM HUP

usage() {
    cat <<'EOF'
Usage: install.sh [OPTIONS]

Install the prebuilt Urushi binary and app launcher entry for your OS and CPU.

Options:
  --dir PATH        Install directory for CLI binary (default: ~/.local/bin)
  --version TAG     Release tag to install, e.g. v0.1.5 (default: latest)
  --with-mpv        Install mpv automatically if missing
  --no-app          Skip creating the macOS .app bundle / Linux .desktop entry
  --dry-run         Print planned actions without making changes
  -h, --help        Show this help message
EOF
}

require_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        log_error "Missing required command: $1"
        exit 1
    fi
}

detect_os() { uname -s | tr '[:upper:]' '[:lower:]'; }

detect_asset() {
    local os="$1" arch
    arch="$(uname -m)"
    if [ "$os" = "darwin" ] && [ "$arch" = "x86_64" ]; then
        if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || printf '0')" = "1" ]; then
            arch="arm64"
        fi
    fi
    case "${os}:${arch}" in
        linux:x86_64 | linux:amd64) printf '%s\n' "urushi-x86_64-linux.tar.gz" ;;
        darwin:arm64 | darwin:aarch64) printf '%s\n' "urushi-macos-arm64.tar.gz" ;;
        darwin:x86_64 | darwin:amd64) printf '%s\n' "urushi-macos-x86_64.tar.gz" ;;
        *)
            log_error "Unsupported platform: ${os} ${arch}"
            log_error "Supported: Linux x86_64, macOS arm64, macOS x86_64"
            exit 1
            ;;
    esac
}

verify_checksum() {
    local dir="$1" sha_file="$2"
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$dir" && sha256sum -c "$sha_file" >&2)
    elif command -v shasum >/dev/null 2>&1; then
        (cd "$dir" && shasum -a 256 -c "$sha_file" >&2)
    else
        log_error "Install sha256sum or shasum to verify the download."
        exit 1
    fi
}

download_and_install() {
    local base_url="$1" asset="$2" install_dir="$3"
    local archive sha_file
    TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/urushi-install.XXXXXXXXXX")"
    archive="${TMP_DIR}/${asset}"
    sha_file="${asset}.sha256"

    log_info "Downloading ${asset}..."
    curl -fSL "${base_url}/${asset}" -o "$archive"
    curl -fSL "${base_url}/${sha_file}" -o "${TMP_DIR}/${sha_file}"

    log_info "Verifying checksum..."
    verify_checksum "$TMP_DIR" "$sha_file"

    log_info "Installing to ${install_dir}/${BIN_NAME}..."
    tar -xzf "$archive" -C "$TMP_DIR"
    mkdir -p "$install_dir"
    install -m 755 "${TMP_DIR}/${BIN_NAME}" "${install_dir}/${BIN_NAME}.new"
    mv "${install_dir}/${BIN_NAME}.new" "${install_dir}/${BIN_NAME}"

    if [ "$(uname -s)" = "Darwin" ] && command -v xattr >/dev/null 2>&1; then
        xattr -d com.apple.quarantine "${install_dir}/${BIN_NAME}" 2>/dev/null || true
    fi
}

install_macos_app() {
    local bin_path="$1" version="$2"
    local app_dir="${HOME}/Applications/${APP_NAME}.app"
    local contents="${app_dir}/Contents"
    local macos_dir="${contents}/MacOS"
    local escaped_bin lsreg bundle_ver

    bundle_ver="${version#v}"
    [ "$bundle_ver" = "latest" ] && bundle_ver="0.0.0"
    escaped_bin="$(printf '%s' "$bin_path" | sed "s/'/'\\\\''/g")"

    mkdir -p "$macos_dir" "${contents}/Resources"
    if [ -f "${TMP_DIR}/urushi.icns" ]; then
        install -m 644 "${TMP_DIR}/urushi.icns" "${contents}/Resources/urushi.icns"
    fi
    cat > "${contents}/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key><string>${APP_NAME}</string>
    <key>CFBundleIconFile</key><string>urushi.icns</string>
    <key>CFBundleIdentifier</key><string>${APP_ID}</string>
    <key>CFBundleExecutable</key><string>${APP_NAME}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${bundle_ver}</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
    cat > "${macos_dir}/${APP_NAME}" <<EOF
#!/bin/sh
export PATH="/opt/homebrew/bin:/usr/local/bin:\$HOME/.local/bin:\${PATH:-/usr/bin:/bin:/usr/sbin:/sbin}"
exec '${escaped_bin}' "\$@"
EOF
    chmod 755 "${macos_dir}/${APP_NAME}"
    command -v xattr >/dev/null 2>&1 && xattr -dr com.apple.quarantine "$app_dir" 2>/dev/null || true
    touch "$app_dir"
    lsreg="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
    if [ -x "$lsreg" ]; then
        "$lsreg" -f "$app_dir" >/dev/null 2>&1 || true
    fi
    log_ok "Registered Spotlight app bundle: ${app_dir}"
}

install_linux_desktop() {
    local bin_path="$1"
    local data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local apps_dir="${data_home}/applications"
    local desktop_file="${apps_dir}/${BIN_NAME}.desktop"

    local icons_dir="${data_home}/icons/hicolor/scalable/apps"
    mkdir -p "$apps_dir"
    if [ -f "${TMP_DIR}/urushi.svg" ]; then
        mkdir -p "$icons_dir"
        install -m 644 "${TMP_DIR}/urushi.svg" "${icons_dir}/${BIN_NAME}.svg"
    fi
    cat > "$desktop_file" <<EOF
[Desktop Entry]
Type=Application
Name=${APP_NAME}
Comment=Bake Anime4K HQ shaders into video files
Icon=${BIN_NAME}
Exec="${bin_path}" %f
Terminal=false
Categories=AudioVideo;Video;
EOF
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps_dir" >/dev/null 2>&1 || true
    log_ok "Registered desktop launcher entry: ${desktop_file}"
}

app_entry_path() {
    local os="$1"
    if [ "$os" = "darwin" ]; then
        printf '%s\n' "${HOME}/Applications/${APP_NAME}.app"
    else
        printf '%s\n' "${XDG_DATA_HOME:-${HOME}/.local/share}/applications/${BIN_NAME}.desktop"
    fi
}

is_interactive() {
    [ -t 2 ] && [ -r /dev/tty ] && [ -w /dev/tty ]
}

confirm_tty() {
    local prompt="$1" reply=""
    printf "%s" "$prompt" >/dev/tty
    IFS= read -r reply </dev/tty || return 1
    case "${reply}" in
        "" | y | Y | yes | YES) return 0 ;;
        *) return 1 ;;
    esac
}

detect_mpv_install() {
    local os="$1"
    if [ "$os" = "darwin" ] && command -v brew >/dev/null 2>&1; then
        printf '%s\n' "brew install mpv"
    elif command -v pacman >/dev/null 2>&1; then
        printf '%s\n' "sudo pacman -S --needed mpv"
    elif command -v apt-get >/dev/null 2>&1; then
        printf '%s\n' "sudo apt-get update && sudo apt-get install -y mpv"
    elif command -v dnf >/dev/null 2>&1; then
        printf '%s\n' "sudo dnf install -y mpv"
    elif command -v zypper >/dev/null 2>&1; then
        printf '%s\n' "sudo zypper install -y mpv"
    fi
}

ensure_mpv() {
    local os="$1" auto_mpv="$2" install_cmd=""
    if command -v mpv >/dev/null 2>&1; then
        log_ok "mpv found: $(command -v mpv)"
        return 0
    fi
    install_cmd="$(detect_mpv_install "$os")"
    if [ -z "$install_cmd" ]; then
        log_warn "mpv not found. Install mpv with your package manager for playback."
        return 0
    fi
    if [ "$auto_mpv" = "1" ] || { is_interactive && confirm_tty "Install mpv now (${install_cmd})? [Y/n] "; }; then
        log_info "Installing mpv..."
        if is_interactive; then
            bash -c "$install_cmd" </dev/tty || log_warn "mpv install failed. Run manually: ${install_cmd}"
        else
            bash -c "$install_cmd" || log_warn "mpv install failed. Run manually: ${install_cmd}"
        fi
    else
        log_warn "mpv not found. Install with: ${install_cmd} (or re-run with --with-mpv)"
    fi
}

shell_profile_path() {
    local shell_name="${SHELL:-sh}"
    shell_name="${shell_name##*/}"
    case "$shell_name" in
        zsh) printf '%s\n' "${HOME}/.zshrc" ;;
        fish) printf '%s\n' "${XDG_CONFIG_HOME:-${HOME}/.config}/fish/config.fish" ;;
        bash) printf '%s\n' "${HOME}/.bashrc" ;;
        *) printf '%s\n' "${HOME}/.profile" ;;
    esac
}

check_path() {
    local install_dir="$1" profile="" line=""
    case ":${PATH:-}:" in
        *":${install_dir}:"*) return 0 ;;
    esac
    profile="$(shell_profile_path)"
    if [ "${profile##*/}" = "config.fish" ]; then
        line="fish_add_path \"${install_dir}\""
    else
        line="export PATH=\"${install_dir}:\$PATH\""
    fi
    log_warn "${install_dir} is not in your PATH."
    if is_interactive && confirm_tty "Add ${install_dir} to ${profile}? [Y/n] "; then
        mkdir -p "$(dirname "$profile")"
        if [ -f "$profile" ] && grep -Fq "$install_dir" "$profile"; then
            log_ok "PATH entry already present in ${profile}. Restart your shell."
        else
            printf '\n%s\n' "$line" >> "$profile"
            log_ok "Added PATH entry to ${profile}. Restart your shell to apply."
        fi
    else
        log_warn "Add to ${profile}: ${line}"
    fi
}

main() {
    local install_dir="${URUSHI_INSTALL_DIR:-${HOME}/.local/bin}"
    local version="latest" dry_run="0" create_app="1" auto_mpv="0"
    local os asset base_url bin_path

    while [ $# -gt 0 ]; do
        case "$1" in
            --dir) [ $# -ge 2 ] || { log_error "--dir requires a path"; exit 1; }; install_dir="$2"; shift 2 ;;
            --version) [ $# -ge 2 ] || { log_error "--version requires a tag"; exit 1; }; version="$2"; shift 2 ;;
            --with-mpv) auto_mpv="1"; shift ;;
            --no-app) create_app="0"; shift ;;
            --dry-run) dry_run="1"; shift ;;
            -h | --help) usage; exit 0 ;;
            *) log_error "Unknown option: $1"; usage >&2; exit 1 ;;
        esac
    done

    require_cmd curl
    require_cmd tar
    require_cmd install

    os="$(detect_os)"
    asset="$(detect_asset "$os")"
    if [ "$version" = "latest" ]; then
        base_url="https://github.com/${REPO}/releases/latest/download"
    else
        base_url="https://github.com/${REPO}/releases/download/${version}"
    fi
    bin_path="${install_dir}/${BIN_NAME}"

    log_info "Detected asset: ${asset}"
    log_info "Source URL: ${base_url}/${asset}"
    log_info "Install path: ${bin_path}"
    [ "$create_app" = "1" ] && log_info "App entry: $(app_entry_path "$os")"
    [ "$auto_mpv" = "1" ] && log_info "mpv install: enabled if missing"

    if [ "$dry_run" = "1" ]; then
        log_ok "Dry run complete (no files changed)."
        exit 0
    fi

    download_and_install "$base_url" "$asset" "$install_dir"
    log_ok "Installed ${BIN_NAME} to ${bin_path}"
    if [ "$create_app" = "1" ]; then
        if [ "$os" = "darwin" ]; then
            install_macos_app "$bin_path" "$version"
        else
            install_linux_desktop "$bin_path"
        fi
    fi
    ensure_mpv "$os" "$auto_mpv"
    check_path "$install_dir"
}

main "$@"
