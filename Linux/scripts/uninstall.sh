#!/usr/bin/env bash
# Rimuove Mouse Control Center per l'utente corrente: binario, icona, menu,
# impostazioni, profili, macro, cache, regola udev e gruppo input.
set -euo pipefail

if [ "$(id -u)" -eq 0 ]; then
  echo "Esegui questo script come utente normale, senza sudo." >&2
  echo "Lo script usa sudo solo per la regola udev e il gruppo input." >&2
  exit 1
fi

USER_NAME="${SUDO_USER:-${USER:-$(id -un)}}"
BIN_PATH="$HOME/.local/bin/mouse-control-center"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/mouse-control-center"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/mouse-control-center"
UDEV_DEST="/etc/udev/rules.d/99-mouse-control-center.rules"
MODULES_DEST="/etc/modules-load.d/mouse-control-center.conf"

pkill -x mouse-control-center 2>/dev/null || true

rm -f "$BIN_PATH" \
  "$DESKTOP_DIR/mouse-control-center.desktop" \
  "$ICON_DIR/mouse-control-center.png"
rm -rf "$CONFIG_DIR" "$CACHE_DIR"
update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

echo "==> Rimuovo regola udev e configurazione di sistema (sudo chiede la password)..."
sudo rm -f "$UDEV_DEST" "$MODULES_DEST"
sudo udevadm control --reload-rules
sudo udevadm trigger

if id -nG "$USER_NAME" | tr ' ' '\n' | grep -qx input; then
  sudo gpasswd -d "$USER_NAME" input >/dev/null
  echo "Utente rimosso dal gruppo input."
fi

echo
echo "Disinstallazione completata: rimossi app, impostazioni, profili, macro e cache."
echo "Se l'utente è stato rimosso dal gruppo input, esci e rientra nella sessione."
