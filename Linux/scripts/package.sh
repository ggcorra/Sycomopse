#!/usr/bin/env bash
# Compila la versione release e crea dist/Mouse-Control-Center-Linux.tar.gz.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
NAME="Mouse-Control-Center-Linux"
APP_DIR="$(cd ../razer-controller-rs && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$APP_DIR/target}"
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$APP_DIR/Cargo.toml" | head -n 1)"

(cd "$APP_DIR" && cargo build --release --locked)

rm -rf "dist/$NAME" "dist/$NAME.tar.gz"
install -Dm755 "$TARGET_DIR/release/mouse-control-center" "dist/$NAME/mouse-control-center"
install -m755 package/install.sh scripts/uninstall.sh "dist/$NAME/"
install -m644 LICENSE "dist/$NAME/"
install -Dm644 assets/icon.png "dist/$NAME/assets/icon.png"
install -Dm644 desktop/mouse-control-center.desktop "dist/$NAME/desktop/mouse-control-center.desktop"
install -Dm644 udev/99-mouse-control-center.rules "dist/$NAME/udev/99-mouse-control-center.rules"
sed "s/@VERSION@/$VERSION/" package/README-LINUX.txt > "dist/$NAME/README-LINUX.txt"

tar --owner=0 --group=0 --numeric-owner -C dist -czf "dist/$NAME.tar.gz" "$NAME"
echo "Pacchetto $VERSION: $(pwd)/dist/$NAME.tar.gz"
