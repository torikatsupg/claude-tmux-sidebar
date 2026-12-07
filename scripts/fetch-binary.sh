#!/usr/bin/env bash
# Installs bin/claude-tmux-sidebar for this checkout's version: the release binary when there is one
# (checked against its published SHA-256 and its SSH signature, scripts/allowed_signers), otherwise a local
# `cargo build` when the release has no binary for this platform. A binary that fails the check is never
# installed, and is not replaced by a build. Does nothing when the right version is already installed.
#   scripts/fetch-binary.sh          install if missing or outdated
#   scripts/fetch-binary.sh --build  build from source (development)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly ROOT
readonly REPO_URL="https://github.com/torikatsupg/claude-tmux-sidebar"
readonly NAME="claude-tmux-sidebar"
# Only where the files come from can be overridden (for tests); the key they must be signed with cannot.
readonly RELEASE_URL="${CTS_RELEASE_URL:-$REPO_URL/releases/download}"
readonly ALLOWED_SIGNERS="$ROOT/scripts/allowed_signers"
readonly SIGNER="claude-tmux-sidebar-release"
readonly SIGNATURE_NAMESPACE="claude-tmux-sidebar-release"
readonly BIN="$ROOT/bin/$NAME"
readonly LOCK="$ROOT/bin/.fetch.lock"
readonly LOCK_WAIT_SECONDS=300

version() {
    sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -n 1
}

installed() { # version
    [ -x "$BIN" ] && [ "$("$BIN" --version 2>/dev/null)" = "$NAME $1" ]
}

target() {
    case "$(uname -s)/$(uname -m)" in
    Darwin/arm64) echo aarch64-apple-darwin ;;
    Darwin/x86_64) echo x86_64-apple-darwin ;;
    Linux/x86_64) echo x86_64-unknown-linux-musl ;;
    Linux/aarch64 | Linux/arm64) echo aarch64-unknown-linux-musl ;;
    *) return 1 ;;
    esac
}

sha256() { # file
    if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

# Moves a finished binary into place atomically, so running sidebars and hooks never see half a file.
place() { # file
    chmod 755 "$1" && mv -f "$1" "$BIN"
}

report() { # message
    echo "$1" >&2
    [ -n "${TMUX:-}" ] && tmux display-message "$1"
    return 0
}

# Checks a downloaded binary against its SHA-256 and the SSH signature made with the release key, and
# that it is this version: the signature covers only the contents, so an older signed binary put under
# this version's URL would otherwise pass. Prints the reason and fails when any of them does not hold.
verify() { # file url version
    local sig expected reason=""
    sig=$(mktemp "$BIN.XXXXXX")
    if ! expected=$(curl -fsSL --retry 2 "$2.sha256"); then
        reason="could not download $2.sha256"
    elif [ "$(sha256 "$1")" != "${expected%% *}" ]; then
        reason="its SHA-256 does not match $2.sha256"
    elif ! command -v ssh-keygen >/dev/null; then
        reason="ssh-keygen is not installed"
    elif ! curl -fsSL --retry 2 -o "$sig" "$2.sig"; then
        reason="could not download $2.sig"
    elif ! ssh-keygen -Y verify -f "$ALLOWED_SIGNERS" -I "$SIGNER" -n "$SIGNATURE_NAMESPACE" -s "$sig" <"$1" >/dev/null 2>&1; then
        reason="its signature does not verify (needs ssh-keygen from OpenSSH 8.1 or later)"
    elif [ "$("$1" --version 2>/dev/null)" != "$NAME $3" ]; then
        reason="it is not the $NAME $3 binary (the signature is genuine, but the binary reports another version)"
    fi
    rm -f "$sig"
    [ -z "$reason" ] || {
        echo "$reason"
        return 1
    }
}

# Returns 0 when the release binary is installed, 1 when there is none to download (the caller builds
# one instead) and 2 when one was downloaded but cannot be trusted (the caller stops).
download() { # version
    local target url tmp reason
    target=$(target) || return 1
    command -v curl >/dev/null || return 1
    url="$RELEASE_URL/v$1/$NAME-$target"
    tmp=$(mktemp "$BIN.XXXXXX")
    if ! curl -fsSL --retry 2 -o "$tmp" "$url" || ! chmod 755 "$tmp"; then
        rm -f "$tmp"
        return 1
    fi
    if ! reason=$(verify "$tmp" "$url" "$1"); then
        rm -f "$tmp"
        report "$NAME: not installing the v$1 binary: $reason"
        return 2
    fi
    place "$tmp"
}

build() {
    local tmp
    command -v cargo >/dev/null || return 1
    cargo build --release --locked --quiet --manifest-path "$ROOT/Cargo.toml" || return 1
    tmp=$(mktemp "$BIN.XXXXXX")
    cp "$ROOT/target/release/$NAME" "$tmp" && place "$tmp"
}

# tmux and Claude Code start several installs at once; one runs, the others wait for it.
lock() {
    local waited=0 holder
    until mkdir "$LOCK" 2>/dev/null; do
        holder=$(cat "$LOCK/pid" 2>/dev/null || true)
        if [ -n "$holder" ] && ! kill -0 "$holder" 2>/dev/null; then
            rm -rf "$LOCK" # left behind by an install that was killed
            continue
        fi
        [ "$waited" -ge "$LOCK_WAIT_SECONDS" ] && return 1
        sleep 1
        waited=$((waited + 1))
    done
    echo $$ >"$LOCK/pid"
    trap 'rm -rf "$LOCK"' EXIT
}

fail() { # version
    report "$NAME: no prebuilt binary for v$1 on this platform, and no cargo to build one"
    return 1
}

main() {
    local -r mode="${1:-}"
    local version
    version=$(version)
    [ "$mode" != --build ] && installed "$version" && return 0
    lock
    if [ "$mode" = --build ]; then
        build
        return
    fi
    installed "$version" && return 0 # installed by another process while this one waited
    local status=0
    download "$version" || status=$?
    case "$status" in
    0) ;;
    2) return 1 ;; # a binary that failed verification is never replaced by a local build
    *) build || fail "$version" ;;
    esac
}

main "$@"
