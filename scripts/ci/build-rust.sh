#!/bin/bash
# Cross-compile the Rust core inside the Sailfish SDK platform container.
# Mounts: /src (read-only checkout), /artifacts (writable output directory).
set -euo pipefail

RELEASE="${SFOS_RELEASE:-5.1.0.11}"
ARCH="${SFOS_ARCH:-aarch64}"
SRC_DIR="${SRC_DIR:-/src}"
ARTIFACTS_DIR="${ARTIFACTS_DIR:-/artifacts}"
TARGET="SailfishOS-${RELEASE}-${ARCH}"
TOOLING="SailfishOS-${RELEASE}"
TOOLING_BIN="/srv/mer/toolings/${TOOLING}/usr/bin"
CROSS="/srv/mer/toolings/${TOOLING}/opt/cross/bin"
SYSROOT="/srv/mer/targets/${TARGET}"

# Docker strips loopback DNS from the generated resolv.conf; use the runner's
# resolver, reachable because the container shares the host network.
if [ -f /host-resolv.conf ]; then
    sudo sh -c 'cat /host-resolv.conf > /etc/resolv.conf'
fi

# The SDK container userspace is 32-bit and ships libatomic in /opt/cross/lib;
# its host g++ lives in the tooling tree. Avoid network package installs.
if [ ! -e /usr/lib/libatomic.so.1 ]; then
    sudo cp -L /opt/cross/lib/libatomic.so.1 /usr/lib/libatomic.so.1
    sudo ldconfig
fi
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --no-modify-path >/dev/null
fi
rustup toolchain install stable-i686-unknown-linux-gnu --profile minimal --force-non-host >/dev/null
export RUSTUP_TOOLCHAIN=stable-i686-unknown-linux-gnu
rustup target add aarch64-unknown-linux-gnu >/dev/null
export PATH="$HOME/.cargo/bin:${TOOLING_BIN}:$PATH"

mkdir -p "$HOME/cross-tools/bin"
ln -sf "$CROSS/aarch64-meego-linux-gnu-as" "$HOME/cross-tools/as"
ln -sf "$CROSS/aarch64-meego-linux-gnu-ld" "$HOME/cross-tools/ld"
cat > "$HOME/cross-tools/bin/aarch64-meego-linux-gnu-gcc" <<WRAP
#!/bin/sh
exec $CROSS/aarch64-meego-linux-gnu-gcc --sysroot=$SYSROOT -B$HOME/cross-tools "\$@"
WRAP
cat > "$HOME/cross-tools/bin/aarch64-meego-linux-gnu-g++" <<WRAP
#!/bin/sh
exec $CROSS/aarch64-meego-linux-gnu-g++ --sysroot=$SYSROOT -B$HOME/cross-tools "\$@"
WRAP
chmod +x "$HOME/cross-tools/bin/"*

export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$HOME/cross-tools/bin/aarch64-meego-linux-gnu-g++"
export CC_aarch64_unknown_linux_gnu="$HOME/cross-tools/bin/aarch64-meego-linux-gnu-gcc"
export CXX_aarch64_unknown_linux_gnu="$HOME/cross-tools/bin/aarch64-meego-linux-gnu-g++"
export AR_aarch64_unknown_linux_gnu="$CROSS/aarch64-meego-linux-gnu-ar"

WORK=/tmp/ws-rust
rm -rf "$WORK"
mkdir -p "$WORK"
cp -a "$SRC_DIR/rust/." "$WORK"/
rm -rf "$WORK/target" "$WORK/include"
cd "$WORK"
cargo build --release --target aarch64-unknown-linux-gnu

mkdir -p "$ARTIFACTS_DIR"
cp target/aarch64-unknown-linux-gnu/release/libwasserspiegel_core.a "$ARTIFACTS_DIR/"
rm -rf "$ARTIFACTS_DIR/include" 2>/dev/null || true
cp -a include "$ARTIFACTS_DIR/"
ls -la "$ARTIFACTS_DIR" "$ARTIFACTS_DIR/include"
