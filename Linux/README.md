# Mouse Control Center per Linux

Versione Linux dell'app Mouse Control Center (Rust + egui). Funziona su X11 e Wayland.

Il codice sorgente è unico per Windows e Linux e sta in
[`../razer-controller-rs`](../razer-controller-rs); le parti specifiche di Linux
sono nei file `linux.rs` di `src/hook`, `src/input`, `src/recorder` e
`src/tray`. Questa cartella contiene solo il pacchetto: script, voce di menu,
icona e regola udev.

## Funzioni

- **Scelta del dispositivo** all'avvio e **tastiere supportate da OpenKey** (tasti, magnetici, macro, luci, impostazioni, backup).
- **Audio e cuffie**: equalizzatore e surround 7.1 virtuale con PipeWire, funzioni delle cuffie supportate.
- **Illuminazione** di tutte le periferiche tramite OpenRGB.
- **Connessione ai mouse OpenMouse** tramite HID (hidapi): DPI, polling rate, batteria, foto del modello.
- **Tasti magnetici** per i mouse che li supportano: punto di attuazione, rapid trigger e durezza click/aptica (Logitech PRO X2/X3 SUPERSTRIKE HITS), modo meccanico/TMR, punto di attuazione e rapid trigger (Finalmouse Starlight X TMR).
- **Rimappatura dei 5 tasti standard** (sinistro, destro, rotellina, indietro, avanti) con hook evdev e mouse virtuale uinput:
  clic del mouse, scorciatoia da tastiera, ripetizione continua, macro, cambio profilo DPI.
- **Scorciatoie globali** F6 (clic automatico), F7 (profilo successivo), F9 (registra macro), F10 (riproduci macro).
- **Registratore macro** per mouse e tastiera, con spostamenti relativi del puntatore (funzionano anche su Wayland).
- **Clic automatico** e **riproduttore macro** tramite tastiera e mouse virtuali uinput.
- **Profili** e configurazione salvata in `~/.config/mouse-control-center/settings.json`.
  Il formato JSON è lo stesso della versione Windows: puoi copiare il file `settings.json` esistente.

I tasti extra dei mouse (per esempio il tasto DPI sotto il mouse) restano quelli gestiti dal software del produttore, come nella versione Windows.

## Requisiti

- Linux con kernel con `uinput` e `evdev` (tutte le distribuzioni desktop moderne).
- Rust stabile recente e un compilatore C (`gcc` o `clang`) per compilare il progetto.
- `curl` per scaricare le foto dei mouse (se manca, l'app funziona lo stesso senza foto).
- Librerie grafiche runtime per X11 o Wayland (di solito già presenti).
- Facoltativi: PipeWire 1.0 o successivo (equalizzatore e surround) e OpenRGB con il server attivo (illuminazione).

Esempio Debian/Ubuntu:

```bash
sudo apt install build-essential curl libgl1 libx11-6 libxkbcommon-x11-0 libwayland-client0
```

## Compilare ed eseguire

```bash
./scripts/build.sh
../razer-controller-rs/target/release/mouse-control-center
```

Oppure direttamente:

```bash
cd ../razer-controller-rs
cargo run --release --locked
```

## Creare il pacchetto

```bash
./scripts/package.sh
```

Crea `dist/Mouse-Control-Center-Linux.tar.gz`, lo stesso archivio allegato alle
release di GitHub.

## Installare per l'utente corrente

```bash
./scripts/install.sh
```

Lo script:

1. compila la versione release;
2. installa il binario in `~/.local/bin/mouse-control-center`;
3. installa icona e voce di menu (`Controllo mouse`);
4. installa la regola udev `99-mouse-control-center.rules` in `/etc/udev/rules.d/`;
5. aggiunge l'utente al gruppo `input`.

Serve la password di `sudo` per i passi 4 e 5. Se l'utente viene aggiunto al gruppo `input`, esci e rientra nella sessione.

## Disinstallare tutto

```bash
./scripts/uninstall.sh
```

Lo script rimuove binario, icona, voce di menu, impostazioni, profili, macro,
cache delle foto, regola udev, configurazione di sistema e toglie l'utente dal
gruppo `input`. Serve la password di `sudo`.

La regola udev dà accesso a:

- `/dev/uinput` (mouse e tastiera virtuali);
- `/dev/input/event*` (lettura di mouse e tastiere fisici);
- `/dev/hidraw*` (comunicazione HID OpenMouse per DPI, polling e batteria).

Senza questi permessi la pagina Tasti mostra **Rimappatura non attiva** e l'app resta utilizzabile solo come configurazione.

## Uso senza installazione

Se non vuoi installare la regola udev, puoi avviare l'app con i permessi adatti (per esempio come root in una sessione grafica) oppure aggiungere il tuo utente ai gruppi `input` e concedere l'accesso a `/dev/uinput` con una regola udev equivalente.

## Note

- **Wayland e spostamenti assoluti**: Wayland non permette di portare il puntatore a coordinate assolute. Le macro registrate su Linux usano spostamenti relativi e funzionano ovunque. I passi `mouse_move` assoluti (per esempio macro importate da Windows) funzionano solo su X11; su Wayland puro vengono ignorati.
- **Icona nell'area di notifica** (StatusNotifierItem): clic sinistro o voce **Apri** mostra la finestra, **Chiudi** termina il processo. Serve un desktop compatibile: KDE Plasma, XFCE, Cinnamon, MATE, LXQt, Budgie oppure GNOME con l'estensione AppIndicator/KStatusNotifierItem. Senza supporto l'icona non compare e la X chiude normalmente l'app.
  - Su **X11** la X nasconde la finestra nell'area di notifica e l'app continua a funzionare.
  - Su **Wayland nativo** winit non permette di nascondere e ripristinare la finestra: la X chiude l'app e l'icona resta disponibile finché la finestra è aperta. Per avere il comportamento "X = area di notifica" anche su un desktop Wayland con XWayland, avvia con `MOUSE_CONTROL_CENTER_BACKEND=x11 mouse-control-center`. Su Wayland il clic sull'icona non può portare la finestra in primo piano (limite del compositor).
- **Tasti non rimappabili dall'app**: i tasti fisici in più (DPI sotto il mouse, tilt, ecc.) non passano dal hook, come sulla versione Windows. Su Linux il software del produttore spesso non esiste: quei tasti restano quelli impostati nel firmware del mouse.
- **Registrazione mentre l'hook è attivo**: il registratore riceve i tasti fisici dal hook e registra i pulsanti fisici premuti. Gli spostamenti sono registrati come delta relativi.

## Verifica su un PC Linux reale

1. **Permessi**: `id -nG | grep -qw input` e `ls -l /dev/uinput /dev/input/event* /dev/hidraw*`. L'utente deve poter leggere e scrivere questi nodi (oppure avere l'ACL di `uaccess`).
2. **Avvio**: lancia `mouse-control-center` da terminale e guarda i messaggi `[Hook]` e `[Tray]`. Nella pagina **Tasti** non deve comparire **Rimappatura non attiva**.
3. **HID**: collega un mouse OpenMouse e verifica foto, DPI, polling e batteria. Cambia DPI e polling, riavvia l'app e controlla che i valori restino. Per trovare il nodo HID: `ls -l /dev/hidraw*` e `cat /sys/class/hidraw/hidrawN/device/uevent` (cerca `HID_NAME`/`HID_ID`); `/dev/hidrawN` deve essere accessibile all'utente. Se DPI/polling non rispondono, leggi le righe `[Dispositivo]` nel terminale.
4. **Rimappatura**: imposta un tasto laterale su una scorciatoia (per esempio `ctrl+c`), prova in un editor di testo e controlla che l'azione originale (indietro/avanti) non parta. Prova anche un rimappaggio su altro pulsante, la ripetizione continua tenendo premuto il tasto e il cambio profilo DPI.
5. **Macro**: in **Macro** premi **Registra**, esegui clic, tasti e spostamenti, ferma con **F9** o **Ferma**, salva e riproduci con **F10** o **Riproduci**. Verifica che il puntatore si muova (anche su Wayland) e che **F10** fermi la riproduzione. Prova il clic automatico con **F6**.
6. **Uscita pulita**: usa **Chiudi** dal menu dell'icona (o la X su Wayland) e verifica che il tasto laterale torni all'azione predefinita e che il mouse non resti premuto. Dopo l'uscita `sudo evtest /dev/input/eventN` deve vedere di nuovo il mouse fisico.

## Test

```bash
cd ../razer-controller-rs
cargo test --locked
cargo clippy --all-targets --locked
```
