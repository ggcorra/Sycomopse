# Mouse Control Center (Rust)

Applicazione desktop per Windows 11 per il controllo dei mouse supportati da
**OpenMouse**, delle tastiere supportate da **OpenKey**, delle cuffie e
dell'illuminazione: DPI, frequenza di polling, batteria, rimappatura tasti,
tasti magnetici, macro, equalizzatore, surround 7.1 e luci. Mostra la foto del
modello collegato.

All'avvio si sceglie il dispositivo da configurare, in stile Logitech: schede
per mouse, tastiere, cuffie e illuminazione, con stato di connessione e batteria.

Scritta in Rust con GUI `egui`/`eframe`; i driver dei mouse vengono dal bundle
JavaScript di `@openmouse/protocol` e quelli delle tastiere dal bundle di
OpenKey, eseguiti in QuickJS, con trasporto HID tramite `openmouse-hid`
(hidapi). L'input nativo usa Win32 su Windows ed evdev/uinput su Linux.

> **Versione Linux:** i sorgenti sono gli stessi (`razer-controller-rs/`), con
> le parti specifiche di sistema nei moduli `windows.rs`/`linux.rs`. La cartella
> [`Linux/`](Linux/README.md) contiene solo il pacchetto: script di
> installazione, voce di menu, icona e regola udev.

Sito web: **<https://ggcorra.github.io/Sycomopse/>** (download, schermate, elenco mouse).

## Novità (2.5.1)

- **Dispositivi**: ogni periferica compare una volta sola, come mouse o come
  tastiera. Il ricevitore wireless non si vede più: al suo posto c'è il mouse o
  la tastiera che collega.
- **Foto nelle schede**: la scelta del dispositivo mostra la foto del modello
  (mouse, cuffie e tastiere Epomaker) invece dell'icona. La cuffia collegata
  compare con il suo nome.
- **Foto dei mouse** controllate e migliorate: DeathAdder V3, MX Master 4, G502
  LIGHTSPEED e la famiglia PRO X SUPERLIGHT, ora distinta per forma.
- La ricerca automatica del mouse non prova più i suoi driver sulle tastiere.

## Novità (2.5.0)

> Le funzioni nuove per tastiere, cuffie e luci sono **sperimentali**: provate
> con simulazioni, non ancora su dispositivi reali.

- **Tastiere**: rimappatura su tutti i livelli, tasti magnetici (attuazione,
  rapid trigger), SOCD, DKS e tap/hold, macro, luci per tasto, impostazioni del
  firmware e backup. Ogni modello mostra solo ciò che il suo driver permette.
- **Audio e cuffie**: equalizzatore e surround 7.1 virtuale per qualsiasi
  cuffia; sidetone, riduzione del rumore, spegnimento automatico e altre
  funzioni per i modelli supportati.
- **Illuminazione**: colori ed effetti di tutte le periferiche riconosciute da
  OpenRGB, insieme a mouse, tastiera e cuffie collegati all'app.
- **Mouse**: pagina **Avanzate** con le impostazioni offerte dal driver.

## Novità (2.4.1)

- **Pacchetto Linux nelle release**: l'aggiornamento automatico su Linux usa la
  release di GitHub e non si ripete più a ogni avvio.
- **Macro su Windows**: se si fermano a metà, i tasti premuti vengono rilasciati.
- **Impostazioni**: copia di backup, usata se `settings.json` è corrotto.

## Novità (2.4.0)

- **Scelta del dispositivo**: all'avvio l'app mostra una griglia di schede per
  mouse e tastiere, con nome, marca, collegamento e batteria. Le cuffie non
  compaiono.
- **Tastiere con OpenKey**: macro, assegnazione e riassegnazione tasti,
  scorciatoie e combinazioni, frequenza di polling, LED e batteria per i
  modelli wireless o Bluetooth.
- **Installer multilingua** (2.3.1): inglese, italiano, tedesco, francese,
  spagnolo e portoghese, con scelta della lingua all'avvio.

---

## Struttura del progetto

```
razer-controller-rs/
├── Cargo.toml                  # Pacchetto mouse-control-center 2.5.1
├── Cargo.lock
├── settings.json               # Profili, rimappatura e macro dell'utente
├── installer/
│   └── MouseControlCenter.iss  # Script Inno Setup per l'installer Windows
├── installa.ps1                # Compila, installa e crea la voce nel menu Start
├── disinstalla.ps1             # Rimuove app e collegamento
├── assets/
│   ├── app_icon.ico            # Icona del collegamento
│   └── fonts/                  # IBM Plex Sans e JetBrains Mono (licenza OFL)
├── dist/                       # Output della build (installer ed eseguibile)
├── openmouse/                  # Bundle JS dei driver OpenMouse
│   ├── js/                     # entry.ts, shim e adapter HID
│   └── dist/bundle.js          # Bundle generato (incluso nel binario)
├── openkey/                    # Libreria OpenKey per le tastiere (MIT)
│   ├── packages/               # core, hid, devices, protocols, tft
│   ├── devices/                # Profili dei modelli di tastiera
│   ├── js/                     # entry.ts e stub
│   └── dist/bundle.js          # Bundle generato (incluso nel binario)
├── crates/
│   ├── cuffie/                 # Funzioni delle cuffie (da HeadsetControl, GPL-3.0)
│   ├── audio/                  # Equalizzatore e surround: PipeWire o Equalizer APO
│   └── luci/                   # Client OpenRGB ed effetti
├── vendor/openmouse-hid/       # Trasporto HID di OpenMouse (AGPL-3.0)
└── src/
    ├── main.rs                 # Avvio dell'app
    ├── app.rs                  # Stato dell'app, worker hardware e finestra
    ├── openmouse.rs            # Runtime QuickJS, comandi HID, foto modelli
    ├── keyboard.rs             # Worker tastiere e comandi OpenKey
    ├── device.rs               # Connessione e comandi verso i mouse
    ├── impostazioni.rs         # Pannello generico per le impostazioni dei driver
    ├── protocol.rs             # Vecchi pacchetti Razer e checksum CRC (non usati)
    ├── hook/                   # Rimappatura: WH_MOUSE_LL (Windows), evdev (Linux)
    ├── input/                  # Iniezione input: SendInput o uinput
    ├── tray/                   # Icona nell'area di notifica
    ├── engine.rs               # Autoclicker e riproduzione macro
    ├── recorder/               # Registrazione di macro
    ├── events.rs               # Comandi e eventi tra UI e thread del dispositivo
    ├── settings.rs             # Lettura e scrittura di settings.json
    ├── ui/                     # Tema, shell, vetrina del mouse e widget
    └── views/                  # Pagine e finestre modali: mouse, tastiera, cuffie, luci
```

---

## Compilazione

Richiede Rust stabile su Windows 11 o Linux (per Linux vedi
[`Linux/README.md`](Linux/README.md)). I bundle JS sono gia' inclusi; per
rigenerarli dopo modifiche a `openmouse/` o `openkey/` serve Node.js:

```bash
cd razer-controller-rs/openmouse
npm install
npm run build

cd ../openkey
npm install
npm run build
```

Poi:

```powershell
cd razer-controller-rs
cargo run --release
```

L'eseguibile e' in `razer-controller-rs\target\release\mouse-control-center.exe`.

Verifiche:

```powershell
cargo check --all-targets
cargo test
```

---

## Installazione

Dalla pagina delle release di GitHub scarica **Mouse-Control-Center-Setup.exe**
e avvialo (oppure usa il sito: <https://ggcorra.github.io/Sycomopse/>). L'installer:

- chiede la lingua all'avvio (inglese, italiano, tedesco, francese, spagnolo,
  portoghese);
- non richiede permessi di amministratore;
- installa in `%LOCALAPPDATA%\Programs\MouseControlCenter`;
- crea il collegamento **Mouse Control Center** nel menu Start (e, se vuoi, sul desktop);
- crea la voce **Disinstalla Mouse Control Center** nel menu Start e in **App e funzionalità**;
- conserva `settings.json` durante gli aggiornamenti.

Per disinstallare tutto (app, impostazioni, profili, macro, cache delle foto e
collegamenti) usa **Disinstalla Mouse Control Center** nel menu Start oppure
**App e funzionalità** di Windows. Anche `unins000.exe` nella cartella di
installazione elimina tutti i dati.

La release include anche **Mouse-Control-Center.exe**, la versione portabile.

Per compilare l'installer a mano serve Inno Setup 6:

```powershell
cd razer-controller-rs
cargo build --release
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" .\installer\MouseControlCenter.iss
```

L'installer esce in `dist\Mouse-Control-Center-Setup.exe`. Il workflow
`.github/workflows/release.yml` compila e prova l'app su Windows e Linux e
allega alla release installer, versione portabile e pacchetto Linux. Il tag viene
dalla versione, che deve essere uguale in `razer-controller-rs/Cargo.toml` e
`installer/MouseControlCenter.iss`.

In alternativa, per lo sviluppo:

```powershell
cd razer-controller-rs
powershell -ExecutionPolicy Bypass -File .\installa.ps1
```

Lo script copia app, icona e `settings.json` in
`%LOCALAPPDATA%\Programs\MouseControlCenter` e crea il collegamento
**Mouse Control Center**.

Per rimuovere l'installazione di sviluppo e tutti i dati (anche la cartella
storica `RazerController`):

```powershell
powershell -ExecutionPolicy Bypass -File .\disinstalla.ps1
```

---

## Mouse supportati e foto

L'elenco completo dei mouse supportati, diviso per marca, e' in
[MOUSE_SUPPORTATI.md](MOUSE_SUPPORTATI.md).

L'app usa i driver di **OpenMouse**: all'avvio elenca le interfacce HID
riconosciute, prova i driver associati e usa il primo che risponde. Nella UI
mostra nome, marca, driver, VID/PID, limiti DPI e frequenze di polling letti dal
mouse. Rimappatura tasti, macro e autoclicker restano funzioni software.

La foto del modello viene risolta con la mappa di OpenMouse
(`device-images.ts`), scaricata da `https://img.openmouse.app/<file>` al primo
uso e salvata nella cache locale (`%LOCALAPPDATA%\MouseControlCenter\device-art`).
Per le tastiere con un nome di modello l'app cerca quel nome nel negozio
`epomaker.com` e usa la foto del prodotto solo se il nome coincide. Al negozio
arriva solo il nome del modello.
Le foto delle cuffie (`src/foto_cuffie.rs`) e di alcuni mouse arrivano dai siti
di Logitech, SteelSeries, HyperX e Razer.
Se la foto o la rete non sono disponibili, resta la sagoma generica.

Il trasporto HID e' `openmouse-hid` sia su Windows sia su Linux.

Scrittura hardware disponibile: **DPI**, **frequenza di polling** e **tasti
magnetici** (punto di attuazione, rapid trigger e durezza click per i mouse
Logitech HITS e Finalmouse Starlight X TMR; i valori supportati dipendono dal
driver del modello). Batteria e stato vengono letti dal driver se il mouse li
riporta.

---

## Tastiere, cuffie e luci

- **Tastiere**: le modifiche a tasti, macro e luci restano in bozza finché non
  premi **Applica alla tastiera**. Prima della prima modifica l'app conserva lo
  stato originale; dalla pagina **Backup** puoi salvarlo su file e ripristinarlo.
  Le tastiere VIA senza definizione incorporata richiedono il file JSON del
  produttore.
- **Equalizzatore e surround 7.1**: su Windows serve
  [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), attivato
  sull'uscita usata; su Linux serve PipeWire 1.0 o successivo. Il surround su
  Windows richiede un'uscita configurata a 7.1 canali. Dolby Atmos e DTS sono
  proprietari e non sono inclusi.
- **Illuminazione**: serve [OpenRGB](https://openrgb.org) in esecuzione con il
  server attivo. Mouse, tastiera e cuffie collegati all'app funzionano anche
  senza.

---

## Salvataggio automatico

Per il mouse non c'e' un pulsante di conferma. Ogni modifica fa subito due cose:

1. **DPI e polling**: vanno al mouse appena cambi il valore.
2. **Rimappatura, macro e autoclicker**: cambiano subito il comportamento e
   vengono scritti in `settings.json`.

Alla connessione l'app legge dal mouse i valori attuali (DPI, polling,
batteria) e non sovrascrive i valori salvati. Se il mouse non e' collegato, la
modifica resta in `settings.json` e viene inviata quando selezioni il profilo o
cambi il valore con il mouse collegato.

---

## Scorciatoie globali

Funzionano anche quando l'app e' in background:

- **`F6`**: attiva o disattiva l'autoclicker.
- **`F7`**: passa al profilo successivo.
- **`F9`**: avvia o ferma la registrazione di una macro.
- **`F10`**: avvia o interrompe la riproduzione della macro.

---

## Limiti noti

1. **Software proprietario del mouse**: se e' aperto (Synapse, G HUB, ecc.),
   puo' bloccare l'accesso HID. Chiudilo prima di usare l'app.
2. **Giochi con anti-cheat**: possono bloccare `SendInput` e gli hook. Avvia
   l'app come amministratore.
3. **Batteria**: il polling piu' alto consuma la pila piu' in fretta.
4. **Standby del mouse**: quando il mouse dorme, il livello batteria puo' non
   rispondere fino al primo movimento.
5. **Area di notifica**: la X manda l'app nell'area di notifica e la
   rimappatura continua a funzionare. Il menu dell'icona ha "Apri" e "Chiudi":
   "Chiudi" ferma autoclicker, macro, hook e processo.
6. **Foto**: al primo uso di un modello serve la connessione a internet.

---

## Licenza e attribuzione

Questo progetto include codice e driver di
[OpenMouse](https://github.com/OpenMouse-Project/openmouse)
(`openmouse/js`, `openmouse/dist/bundle.js`, `vendor/openmouse-hid` e
`src/openmouse.rs`, derivato da OpenMouse Desktop), Copyright OpenMouse Project,
licenza **AGPL-3.0-or-later**.

Include anche [OpenKey](https://github.com/BakulBd/OpenKey) per le tastiere
(`openkey/`, commit in `openkey/UPSTREAM_COMMIT.txt`), Copyright OpenKey,
licenza **MIT** (vedi `openkey/LICENSE`).

Il modulo cuffie (`crates/cuffie`) deriva da
[HeadsetControl](https://github.com/Sapd/HeadsetControl), licenza
**GPL-3.0** (vedi `crates/cuffie/LICENSE`). Il modulo luci
(`crates/luci`) parla con il server di
[OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB), programma separato non
incluso.

Di conseguenza il progetto e' distribuito con licenza **AGPL-3.0-or-later**:
vedi [LICENSE](LICENSE).
