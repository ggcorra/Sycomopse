#!/usr/bin/env bash
# Installa Mouse Control Center per Linux dalla versione precompilata.
# Installa il binario in ~/.local/bin, la voce di menu, l'icona e la regola udev.
set -euo pipefail

if [ "$(id -u)" -eq 0 ]; then
  echo "Esegui questo script come utente normale, senza sudo." >&2
  echo "Lo script usa sudo solo per la regola udev e il gruppo input." >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
USER_NAME="${SUDO_USER:-${USER:-$(id -un)}}"
BIN_DIR="$HOME/.local/bin"
BIN_PATH="$BIN_DIR/mouse-control-center"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
UDEV_DEST="/etc/udev/rules.d/99-mouse-control-center.rules"

if [ ! -x "$SCRIPT_DIR/mouse-control-center" ]; then
  echo "File mouse-control-center mancante nella cartella dello script." >&2
  exit 1
fi

echo "==> Installo binario, icona e voce di menu..."
install -Dm755 "$SCRIPT_DIR/mouse-control-center" "$BIN_PATH"
install -Dm644 "$SCRIPT_DIR/assets/icon.png" "$ICON_DIR/mouse-control-center.png"
mkdir -p "$DESKTOP_DIR"
sed "s|@BIN@|$BIN_PATH|g" "$SCRIPT_DIR/desktop/mouse-control-center.desktop" \
  > "$DESKTOP_DIR/mouse-control-center.desktop"
chmod 644 "$DESKTOP_DIR/mouse-control-center.desktop"
update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

echo "==> Installo la regola udev e i permessi (sudo chiede la password)..."
sudo install -Dm644 "$SCRIPT_DIR/udev/99-mouse-control-center.rules" "$UDEV_DEST"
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
echo "  Per rimuovere tutto: ./uninstall.sh"
