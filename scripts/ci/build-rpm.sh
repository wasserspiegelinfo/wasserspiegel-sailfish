#!/bin/bash
# Build (and optionally sign) the Sailfish RPM inside the SDK platform container.
# Mounts: /src (read-only checkout), /artifacts (Rust library + cxx headers),
# /out (writable RPM output directory).
set -euo pipefail

RELEASE="${SFOS_RELEASE:-5.1.0.11}"
ARCH="${SFOS_ARCH:-aarch64}"
SRC_DIR="${SRC_DIR:-/src}"
ARTIFACTS_DIR="${ARTIFACTS_DIR:-/artifacts}"
OUT_DIR="${OUT_DIR:-/out}"
TARGET="SailfishOS-${RELEASE}-${ARCH}"
WORK="/home/mersdk/ws-build"

rm -rf "$WORK"
mkdir -p "$WORK"
cp -a "$SRC_DIR/." "$WORK"/
rm -rf "$WORK/.git" "$WORK/RPMS" "$WORK/.sfdk" "$WORK/rust/target" "$WORK/rust/include"
mkdir -p "$WORK/rust/target/aarch64-unknown-linux-gnu/release"
cp "$ARTIFACTS_DIR/libwasserspiegel_core.a" \
   "$WORK/rust/target/aarch64-unknown-linux-gnu/release/"
cp -a "$ARTIFACTS_DIR/include" "$WORK/rust/include"

cd "$WORK"
mb2 -t "$TARGET" build

if [[ -n "${SIGNING_KEY:-}" ]]; then
    export GNUPGHOME
    GNUPGHOME="$(mktemp -d)"
    chmod 700 "$GNUPGHOME"
    printf '%s\n' "$SIGNING_KEY" | gpg2 --batch --import >/dev/null 2>&1
    key_id="$(gpg2 --batch --with-colons --list-secret-keys \
        | awk -F: '/^sec:/ {print $5; exit}')"
    if [[ -z "$key_id" ]]; then
        echo "error: signing key import failed" >&2
        exit 1
    fi
    for rpm_file in RPMS/*.rpm; do
        rpmsign --addsign --define "_gpg_name ${key_id}" "$rpm_file" >/dev/null
        signature_info="$(rpm -Kv "$rpm_file" 2>&1 || true)"
        if ! grep -q 'Header V3 RSA' <<<"$signature_info"; then
            echo "error: signing failed for $rpm_file" >&2
            exit 1
        fi
    done
fi

mkdir -p "$OUT_DIR"
cp RPMS/*.rpm "$OUT_DIR/"
ls -la "$OUT_DIR"
