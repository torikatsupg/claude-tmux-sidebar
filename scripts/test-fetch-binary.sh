#!/usr/bin/env bash
# Runs scripts/fetch-binary.sh against a throwaway release (file:// URLs, a throwaway key) and checks
# that only a correctly signed binary is installed. The key pair, the release and the copy of the
# checkout live in a temporary directory; the real scripts/allowed_signers is not touched.
#   scripts/test-fetch-binary.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly ROOT
readonly NAME="claude-tmux-sidebar"
readonly NAMESPACE="claude-tmux-sidebar-release"
readonly TARGETS=(aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl)

for tool in curl ssh-keygen; do
    command -v "$tool" >/dev/null || {
        echo "test-fetch-binary.sh needs $tool" >&2
        exit 1
    }
done
command -v sha256sum >/dev/null || command -v shasum >/dev/null || {
    echo "test-fetch-binary.sh needs sha256sum or shasum" >&2
    exit 1
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

check() { # description, command...
    local -r description="$1"
    shift
    if "$@"; then
        echo "ok   $description"
    else
        echo "FAIL $description"
        failures=$((failures + 1))
    fi
}

keygen() { # file
    ssh-keygen -q -t ed25519 -N "" -C "$NAMESPACE" -f "$1"
}

# A copy of the checkout holding only what fetch-binary.sh reads, with the test key as the signer.
make_checkout() { # dir
    mkdir -p "$1/scripts" "$1/bin"
    cp "$ROOT/scripts/fetch-binary.sh" "$1/scripts/"
    printf 'version = "9.9.9"\n' >"$1/Cargo.toml"
    printf '%s namespaces="%s" %s\n' "$NAMESPACE" "$NAMESPACE" "$(cut -d ' ' -f 1,2 "$work/good.pub")" \
        >"$1/scripts/allowed_signers"
}

checksum() { # file in the current directory
    if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi
}

# Writes the release files of every target under v9.9.9: the binary (which reports the given version),
# its .sha256 and a .sig made with the given key.
make_release() { # dir, key, content, reported version
    local target file
    mkdir -p "$1/v9.9.9"
    for target in "${TARGETS[@]}"; do
        file="$1/v9.9.9/$NAME-$target"
        printf '#!/bin/sh\necho "%s %s"\n%s\n' "$NAME" "${4:-9.9.9}" "$3" >"$file"
        (cd "$1/v9.9.9" && checksum "$NAME-$target" >"$NAME-$target.sha256")
        ssh-keygen -q -Y sign -f "$2" -n "$NAMESPACE" "$file"
    done
}

# A cargo that records it was called and leaves a binary behind.
make_fake_cargo() { # dir
    mkdir -p "$1"
    cat >"$1/cargo" <<EOF
#!/bin/sh
touch "$work/cargo-called"
mkdir -p "$2/target/release"
printf '#!/bin/sh\necho "$NAME 9.9.9 (built)"\n' >"$2/target/release/$NAME"
EOF
    chmod 755 "$1/cargo"
}

# Runs fetch-binary.sh in a fresh checkout copy against a release; sets out, status and checkout.
run() { # release dir
    checkout="$work/checkout"
    rm -rf "$checkout" "$work/cargo-called"
    make_checkout "$checkout"
    make_fake_cargo "$work/fakebin" "$checkout"
    status=0
    out=$(env -u TMUX PATH="$work/fakebin:$PATH" CTS_RELEASE_URL="file://$1" "$checkout/scripts/fetch-binary.sh" 2>&1) || status=$?
}

not() { ! "$@"; }
installed() { [ -x "$checkout/bin/$NAME" ]; }
built() { [ -e "$work/cargo-called" ]; }
stopped() { [ "$status" -ne 0 ] && ! installed && ! built; }
mentions() { [[ "$out" == *"$1"* ]]; }
leftovers() { [ -n "$(find "$checkout/bin" -name "$NAME.*" -o -name '.fetch.lock' | head -n 1)" ]; }

keygen "$work/good"
keygen "$work/other"

echo "correct signature"
make_release "$work/good-release" "$work/good" "# original"
run "$work/good-release"
check "exits 0" [ "$status" -eq 0 ]
check "installs the binary" installed
check "does not build" not built
check "the installed binary runs" [ "$("$checkout/bin/$NAME" --version)" = "$NAME 9.9.9" ]

echo "tampered binary (signature and checksum are of the original; the checksum is made to match)"
cp -R "$work/good-release" "$work/tampered-release"
for target in "${TARGETS[@]}"; do
    printf '# tampered\n' >>"$work/tampered-release/v9.9.9/$NAME-$target"
    (cd "$work/tampered-release/v9.9.9" && checksum "$NAME-$target" >"$NAME-$target.sha256")
done
run "$work/tampered-release"
check "stops without installing or building" stopped
check "says the signature does not verify" mentions "signature does not verify"
check "leaves no temporary files" not leftovers

echo "signature made with another key"
make_release "$work/other-release" "$work/other" "# original"
run "$work/other-release"
check "stops without installing or building" stopped
check "says the signature does not verify" mentions "signature does not verify"

echo "no .sig"
cp -R "$work/good-release" "$work/nosig-release"
rm -f "$work"/nosig-release/v9.9.9/*.sig
run "$work/nosig-release"
check "stops without installing or building" stopped
check "says the .sig could not be downloaded" mentions ".sig"

echo "signature of another binary"
cp -R "$work/good-release" "$work/swapped-release"
for target in "${TARGETS[@]}"; do
    cp "$work/other-release/v9.9.9/$NAME-$target.sig" "$work/swapped-release/v9.9.9/$NAME-$target.sig"
done
run "$work/swapped-release"
check "stops without installing or building" stopped

echo "genuine signed binary of another version, placed under this version's URL (downgrade)"
make_release "$work/old-release" "$work/good" "# original" "9.9.8"
run "$work/old-release"
check "stops without installing or building" stopped
check "says it is not this version" mentions "not the $NAME 9.9.9 binary"
check "leaves no temporary files" not leftovers

echo "no binary in the release"
mkdir -p "$work/empty-release/v9.9.9"
run "$work/empty-release"
check "builds instead" built
check "installs the built binary" installed
check "exits 0" [ "$status" -eq 0 ]

echo "no ssh-keygen"
# A PATH of only the tools fetch-binary.sh needs, without ssh-keygen.
mkdir -p "$work/nossh"
for tool in bash env sed head cat cut mktemp mv rm chmod mkdir uname curl shasum sha256sum tmux kill sleep dirname touch printf cp; do
    path=$(command -v "$tool" 2>/dev/null || true)
    case "$path" in /*) ln -sf "$path" "$work/nossh/$tool" ;; esac
done
checkout="$work/checkout"
rm -rf "$checkout" "$work/cargo-called"
make_checkout "$checkout"
make_fake_cargo "$work/nossh" "$checkout"
status=0
out=$(env -u TMUX PATH="$work/nossh" CTS_RELEASE_URL="file://$work/good-release" "$checkout/scripts/fetch-binary.sh" 2>&1) || status=$?
check "stops without installing or building" stopped
check "says ssh-keygen is missing" mentions "ssh-keygen is not installed"

echo
if [ "$failures" -ne 0 ]; then
    echo "$failures check(s) failed"
    exit 1
fi
echo "all checks passed"
