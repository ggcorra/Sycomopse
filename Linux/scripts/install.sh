#!/usr/bin/env bash
# Compila e installa Mouse Control Center per l'utente corrente.
# Installa il binario in ~/.local/bin, la voce di menu, l'icona e la regola udev.
set -euo pipefail

if [ "$(id -u)" -eq 0 ]; then
  echo "Esegui questo script come utente normale, senza sudo." >&2
  echo "Lo script usa sudo solo per la regola udev e il gruppo input." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
APP_DIR="$(cd "$PROJECT_DIR/../razer-controller-rs" && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$APP_DIR/target}"
USER_NAME="${SUDO_USER:-${USER:-$(id -un)}}"
BIN_DIR="$HOME/.local/bin"
BIN_PATH="$BIN_DIR/mouse-control-center"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
UDEV_DEST="/etc/udev/rules.d/99-mouse-control-center.rules"

echo "==> Compilo la versione release..."
(cd "$APP_DIR" && cargo build --release --locked)

echo "==> Installo binario, icona e voce di menu..."
install -Dm755 "$TARGET_DIR/release/mouse-control-center" "$BIN_PATH"
install -Dm644 "$PROJECT_DIR/assets/icon.png" "$ICON_DIR/mouse-control-center.png"
mkdir -p "$DESKTOP_DIR"
sed "s|@BIN@|$BIN_PATH|g" "$PROJECT_DIR/desktop/mouse-control-center.desktop" \
  > "$DESKTOP_DIR/mouse-control-center.desktop"
chmod 644 "$DESKTOP_DIR/mouse-control-center.desktop"
update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

echo "==> Installo la regola udev e i permessi (sudo chiede la password)..."
sudo install -Dm644 "$PROJECT_DIR/udev/99-mouse-control-center.rules" "$UDEV_DEST"
echo "uinput" | sudo tee /etc/modules-load.d/mouse-control-center.conf >/dev/null
sudo modprobe uinput 2>/dev/null || true
sudo udevadm control --reload-rules
sudo udevadm trigger

if ! id -nG "$USER_NAME" | tr ' ' '\n' | grep -qx input; then
  sudo usermod -aG input "$USER_NAME"
  echo "Utente aggiunto al gruppo input."
fi

echo
echo "Installazione completata."
echo "  Avvio: $BIN_PATH"
echo "  Oppure cerca 'Controllo mouse' nel menu applicazioni."
echo "  Se l'utente è stato appena aggiunto al gruppo input, esci e rientra nella sessione."
