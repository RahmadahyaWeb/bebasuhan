#!/usr/bin/env bash
# Build a Linux x86_64 release archive: binary + public/ + resources/views/ + deploy/.
# On Linux x86_64 it builds natively; elsewhere (macOS) it cross-compiles with cargo-zigbuild.
# Needs once on a Mac: brew install zig && cargo install cargo-zigbuild && rustup target add x86_64-unknown-linux-gnu
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)
TARGET=x86_64-unknown-linux-gnu
# Pin glibc to 2.35 (Ubuntu 22.04) so the binary also runs on Ubuntu 24.04 / Debian 12.
GLIBC=2.35
VERSION=$(git rev-parse --short HEAD 2>/dev/null || date +%Y%m%d%H%M)
NAME="janjiyan-${VERSION}"
OUT="$ROOT/dist"
STAGE="$OUT/$NAME"

if [[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]]; then
    cargo build --release --locked
    BIN="$ROOT/target/release/janjiyan-rust"
else
    command -v cargo-zigbuild >/dev/null || { echo "cargo-zigbuild not found (see header of $0)" >&2; exit 1; }
    command -v zig >/dev/null || { echo "zig not found (see header of $0)" >&2; exit 1; }
    rustup target list --installed | grep -qx "$TARGET" || { echo "rustup target $TARGET missing" >&2; exit 1; }
    cargo zigbuild --release --locked --target "$TARGET.$GLIBC"
    BIN="$ROOT/target/$TARGET/release/janjiyan-rust"
fi

[[ -d node_modules ]] || npm ci
npm run build

rm -rf "$STAGE"
mkdir -p "$STAGE/resources" "$STAGE/deploy"
cp "$BIN" "$STAGE/janjiyan"
cp -R public "$STAGE/public"
rm -f "$STAGE/public/hot"
cp -R resources/views "$STAGE/resources/views"
cp -R deploy/systemd deploy/mysql deploy/Caddyfile deploy/backup.sh deploy/migrate-from-next.sql "$STAGE/deploy/"
cp .env.example "$STAGE/.env.example"
echo "$VERSION" > "$STAGE/VERSION"

# macOS tar otherwise adds ._* AppleDouble files to the archive.
COPYFILE_DISABLE=1 tar -C "$OUT" -czf "$OUT/$NAME.tar.gz" "$NAME"
(cd "$OUT" && shasum -a 256 "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
rm -rf "$STAGE"
echo "Archive: $OUT/$NAME.tar.gz"
