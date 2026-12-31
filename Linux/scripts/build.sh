#!/usr/bin/env bash
# Compila il binario release dai sorgenti comuni in ../razer-controller-rs.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../../razer-controller-rs"
cargo build --release --locked
echo "Binario: ${CARGO_TARGET_DIR:-$(pwd)/target}/release/mouse-control-center"
