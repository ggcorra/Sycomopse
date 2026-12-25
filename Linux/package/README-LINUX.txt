Mouse Control Center per Linux (x86_64)
=======================================

Versione @VERSION@. App per X11 e Wayland con driver OpenMouse, rimappatura tasti,
macro, clic automatico, tasti magnetici, tastiere supportate da OpenKey, cuffie, audio e illuminazione.

Contenuto dell'archivio
-----------------------
- mouse-control-center        binario precompilato per Linux x86_64
- install.sh                  installa l'app per l'utente corrente
- uninstall.sh                rimuove app, impostazioni e regola udev
- assets/icon.png             icona dell'app
- desktop/                    voce di menu
- udev/                       regola per /dev/uinput, /dev/input/event* e /dev/hidraw*

Requisiti
---------
- Linux x86_64 con X11 o Wayland, con kernel che supporta uinput ed evdev
  (tutte le distribuzioni desktop moderne).
- Librerie grafiche runtime per X11 o Wayland (di solito già presenti).
- curl per scaricare le foto dei mouse (se manca, l'app funziona lo stesso).
- Per esempio su Debian/Ubuntu: sudo apt install curl libgl1 libx11-6 libxkbcommon-x11-0 libwayland-client0
  (su altre distribuzioni: le librerie equivalenti).
- Facoltativi: PipeWire 1.0 o successivo per equalizzatore e surround 7.1;
  OpenRGB con il server attivo per l'illuminazione di tutte le periferiche.

Installazione
-------------
1. Apri un terminale nella cartella estratta.
2. Esegui:

   ./install.sh

   Lo script copia il binario in ~/.local/bin, crea la voce di menu
   "Controllo mouse", installa icona e regola udev e aggiunge l'utente
   al gruppo input. Chiede la password di sudo solo per i passi di sistema.
3. Se l'utente viene aggiunto al gruppo input, esci e rientra nella sessione.
4. Avvia l'app dal menu applicazioni o con:

   ~/.local/bin/mouse-control-center

Disinstallazione
----------------
Nella stessa cartella:

   ./uninstall.sh

Rimuove binario, icona, voce di menu, impostazioni, profili, macro, cache,
regola udev e gruppo input. Chiede la password di sudo.

Note
----
- Su Wayland nativo la X chiude l'app; per avere "X = area di notifica" avvia con
  MOUSE_CONTROL_CENTER_BACKEND=x11 mouse-control-center.
- Senza la regola udev l'app parte ma la rimappatura tasti non è attiva.
- Licenza AGPL-3.0-or-later. Codice sorgente: https://github.com/ggcorra/Sycomopse
