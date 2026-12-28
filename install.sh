#!/usr/bin/env bash
set -euo pipefail
IFS=$'\n\t'

readonly REPO="Praveensenpai/urushi"
readonly BIN_NAME="urushi"
TMP_DIR=""

if [ -t 2 ]; then
    C_BLUE=$'\033[1;34m'
    C_YELLOW=$'\033[1;33m'
    C_RED=$'\033[1;31m'
    C_GREEN=$'\033[1;32m'
    C_RESET=$'\033[0m'
else
    C_BLUE=""
    C_YELLOW=""
    C_RED=""
    C_GREEN=""
    C_RESET=""
fi

log_info() { printf "%s[INFO]%s %s\n" "$C_BLUE" "$C_RESET" "$*" >&2; }
log_warn() { printf "%s[WARN]%s %s\n" "$C_YELLOW" "$C_RESET" "$*" >&2; }
log_error() { printf "%s[ERROR]%s %s\n" "$C_RED" "$C_RESET" "$*" >&2; }
log_ok() { printf "%s[OK]%s %s\n" "$C_GREEN" "$C_RESET" "$*" >&2; }

usage() {
    cat <<'EOF'
Usage: install.sh [OPTIONS]

Install the prebuilt Urushi binary for your OS and CPU architecture.

Options:
  --dir PATH        Install directory (default: ~/.local/bin)
  --version TAG     Release tag to install, e.g. v0.1.5 (default: latest)
  --dry-run         Print what would be downloaded and installed without making changes
  -h, --help        Show this help message
EOF
}

require_cmd() {
    local cmd="$1"
    if ! command -v "$cmd" >/dev/null 2>&1; then
        log_error "Missing required command: $cmd"
        exit 1
    fi
}

detect_asset() {
    local os arch
    os="$(uname -s | tr '[:upper:]' '[:lower:]')"
    arch="$(uname -m)"

    if [ "$os" = "darwin" ] && [ "$arch" = "x86_64" ]; then
        if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || printf '0')" = "1" ]; then
            arch="arm64"
        fi
    fi

    case "${os}:${arch}" in
        linux:x86_64 | linux:amd64)
            printf '%s\n' "urushi-x86_64-linux.tar.gz"
            ;;
        darwin:arm64 | darwin:aarch64)
            printf '%s\n' "urushi-macos-arm64.tar.gz"
            ;;
        darwin:x86_64 | darwin:amd64)
            printf '%s\n' "urushi-macos-x86_64.tar.gz"
            ;;
        *)
            log_error "Unsupported platform: ${os} ${arch}"
            log_error "Supported: Linux x86_64, macOS arm64, macOS x86_64"
            exit 1
            ;;
    esac
}

verify_checksum() {
    local dir="$1"
    local sha_file="$2"
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$dir" && sha256sum -c "$sha_file" >&2)
    elif command -v shasum >/dev/null 2>&1; then
        (cd "$dir" && shasum -a 256 -c "$sha_file" >&2)
    else
        log_warn "Neither sha256sum nor shasum found; skipping checksum verification."
    fi
}

cleanup() {
    local exit_code=$?
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
    exit "$exit_code"
}
trap cleanup EXIT INT TERM HUP

download_and_install() {
    local base_url="$1"
    local asset="$2"
    local install_dir="$3"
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

check_path() {
    local install_dir="$1"
    case ":${PATH:-}:" in
        *":${install_dir}:"*) ;;
        *)
            log_warn "${install_dir} is not in your PATH."
            log_warn "Add this line to your shell profile: export PATH=\"${install_dir}:\$PATH\""
            ;;
    esac
}

main() {
    local install_dir="${URUSHI_INSTALL_DIR:-${HOME}/.local/bin}"
    local version="latest"
    local dry_run="0"
    local asset base_url

    while [ $# -gt 0 ]; do
        case "$1" in
            --dir)
                [ $# -ge 2 ] || { log_error "--dir requires a path"; exit 1; }
                install_dir="$2"
                shift 2
                ;;
            --version)
                [ $# -ge 2 ] || { log_error "--version requires a tag"; exit 1; }
                version="$2"
                shift 2
                ;;
            --dry-run)
                dry_run="1"
                shift
                ;;
            -h | --help)
                usage
                exit 0
                ;;
            *)
                log_error "Unknown option: $1"
                usage >&2
                exit 1
                ;;
        esac
    done

    require_cmd curl
    require_cmd tar
    require_cmd install

    asset="$(detect_asset)"
    if [ "$version" = "latest" ]; then
        base_url="https://github.com/${REPO}/releases/latest/download"
    else
        base_url="https://github.com/${REPO}/releases/download/${version}"
    fi

    log_info "Detected asset: ${asset}"
    log_info "Source URL: ${base_url}/${asset}"
    log_info "Install path: ${install_dir}/${BIN_NAME}"

    if [ "$dry_run" = "1" ]; then
        log_ok "Dry run complete (no files changed)."
        exit 0
    fi

    download_and_install "$base_url" "$asset" "$install_dir"
    log_ok "Installed ${BIN_NAME} to ${install_dir}/${BIN_NAME}"
    check_path "$install_dir"
}

main "$@"
