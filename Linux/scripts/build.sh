#!/usr/bin/env bash
# Compila il binario release nella cartella target/release.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo build --release --locked
echo "Binario: $(pwd)/target/release/mouse-control-center"
