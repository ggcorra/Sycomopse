# Razer Viper V3 HyperSpeed - Controller Desktop (Rust)

Applicazione desktop per Windows 11 per il controllo del mouse **Razer Viper V3 HyperSpeed** (collegamento wireless 2.4 GHz tramite dongle USB HyperSpeed).

Scritta in Rust con GUI `egui`/`eframe`, comunicazione HID con `hidapi` e input nativo Win32.

---

## Struttura del progetto

```
razer-controller-rs/
├── Cargo.toml                  # Pacchetto razer-viper-controller 2.0.0
├── Cargo.lock
├── settings.json               # Profili, rimappatura e macro dell'utente
├── installa.ps1                # Compila, installa e crea la voce nel menu Start
├── disinstalla.ps1             # Rimuove app e collegamento
├── assets/
│   ├── app_icon.ico            # Icona del collegamento
│   └── fonts/                  # IBM Plex Sans e JetBrains Mono (licenza OFL)
├── dist/                       # Eseguibile gia' compilato
└── src/
    ├── main.rs                 # Avvio dell'app
    ├── app.rs                  # Stato dell'app e finestra principale
    ├── protocol.rs             # Pacchetti Razer da 91 byte e checksum CRC
    ├── device.rs               # Comunicazione HID Feature Report
    ├── hook.rs                 # Hook WH_MOUSE_LL e SendInput
    ├── input.rs                # Iniezione input
    ├── engine.rs               # Autoclicker e riproduzione macro
    ├── recorder.rs             # Registrazione di macro
    ├── events.rs               # Comandi e eventi tra UI e thread del dispositivo
    ├── settings.rs             # Lettura e scrittura di settings.json
    ├── ui/
    │   ├── theme.rs            # Token del tema e famiglie di font
    │   ├── shell.rs            # Rail, stage, inspector e status strip
    │   ├── canvas.rs           # Disegno del mouse con i pin numerati
    │   ├── controls.rs         # Campi, interruttori e righe selezionabili
    │   └── widgets/            # Pulsanti, slider, segmenti, LED e righe
    └── views/                  # Pagine e finestre modali
```

---

## Compilazione

Richiede Windows 11 e Rust stabile:

```powershell
cd razer-controller-rs
cargo run --release
```

L'eseguibile e' in `razer-controller-rs\target\release\razer-viper-controller.exe`.
Una copia gia' compilata e' in `razer-controller-rs\dist\Razer-Viper-V3-Controller.exe`.

Verifiche:

```powershell
cargo check --all-targets
cargo test
```

---

## Installazione nel menu Start

```powershell
cd razer-controller-rs
powershell -ExecutionPolicy Bypass -File .\installa.ps1
```

Lo script compila la versione release (se serve), copia app, icona e `settings.json` in `%LOCALAPPDATA%\Programs\RazerController` e crea il collegamento **Razer Viper V3 Controller**.
Dopo questo passaggio, digita `Razer` nella ricerca di Windows per aprire l'app.

Per rimuovere app e collegamento:

```powershell
powershell -ExecutionPolicy Bypass -File .\disinstalla.ps1
```

---

## Protocollo hardware

Il mouse comunica tramite il dongle USB HyperSpeed 2.4 GHz:

- **Vendor ID (VID)**: `0x1532` (Razer Inc.)
- **Product ID (PID)**: `0x00B8` (Razer Viper V3 HyperSpeed)

### Struttura del Feature Report (90 byte, Report ID `0x00` anteposto)

Ogni scambio usa `hid_send_feature_report` / `hid_get_feature_report`, per 91 byte totali:

1. **Byte 0**: `Status` (`0x00` in invio, `0x02` in risposta indica successo).
2. **Byte 1**: `Transaction ID`.
3. **Byte 2-3**: `Remaining Packets` (Big Endian).
4. **Byte 4**: `Protocol Type`.
5. **Byte 5**: `Data Size`.
6. **Byte 6**: `Command Class`.
7. **Byte 7**: `Command ID`.
8. **Byte 8-87**: `Arguments` (fino a 80 byte).
9. **Byte 88**: `CRC` (XOR dal byte 2 al byte 87).
10. **Byte 89**: riserva (`0x00`).

### Comandi supportati

- **Batteria**: classe `0x07`, comando `0x80`. Il valore `0..255` diventa percentuale con `round(val / 255.0 * 100)`.
- **Ricarica**: classe `0x07`, comando `0x84`. Ritorna `1` se in carica.
- **Lettura DPI**: classe `0x04`, comando `0x85`. Assi X e Y su due byte ciascuno.
- **Scrittura DPI**: classe `0x04`, comando `0x05`.
- **Lettura polling rate**: classe `0x00`, comando `0x85`. Divisore `0x01` = 1000 Hz, `0x02` = 500 Hz, `0x08` = 125 Hz.
- **Scrittura polling rate**: classe `0x00`, comando `0x05`. L'app rilegge subito il valore dal mouse per confermarlo.

---

## Funzioni hardware e funzioni software

| Funzione | Livello | Dettagli |
| :--- | :--- | :--- |
| **DPI** | Hardware | Scritto nei registri del sensore Razer Focus Pro 30K. |
| **Polling rate** | Hardware | Solo 125, 500 e 1000 Hz. Il Viper V3 HyperSpeed non supporta 250 Hz. |
| **Batteria e ricarica** | Hardware | Lettura dello stato del mouse. |
| **Rimappatura tasti** | Software | Hook `WH_MOUSE_LL`: il click originale viene soppresso e ne viene generato uno nuovo. |
| **Autoclicker e macro** | Software | Thread in background con tempi ad alta risoluzione. |

Il mouse non salva rimappatura e macro nella memoria interna: questi dati restano in `settings.json`.

---

## Salvataggio automatico

Non c'e' un pulsante di conferma. Ogni modifica fa subito tre cose:

1. **DPI e polling**: vanno al mouse appena cambi il valore.
2. **Rimappatura, macro e autoclicker**: cambiano subito il comportamento.
3. **Tutto**: viene scritto in `settings.json` nello stesso momento.

Quando l'app parte e il mouse si collega, l'app riapplica DPI e polling salvati. Se spegni e riaccendi il PC, i valori tornano da soli.
Se il mouse non e' collegato, la modifica resta in `settings.json` e parte alla connessione successiva.

---

## Scorciatoie globali

Funzionano anche quando l'app e' in background:

- **`F6`**: attiva o disattiva l'autoclicker.
- **`F7`**: passa al profilo successivo.
- **`F9`**: avvia o ferma la registrazione di una macro.
- **`F10`**: avvia o interrompe la riproduzione della macro.

---

## Limiti noti

1. **Razer Synapse**: se e' aperto, puo' bloccare l'accesso HID. Chiudilo prima di usare l'app.
2. **Giochi con anti-cheat**: possono bloccare `SendInput` e gli hook. Avvia l'app come amministratore.
3. **Batteria**: il polling a 1000 Hz consuma la pila AA piu' in fretta di 500 Hz o 125 Hz.
4. **Standby del mouse**: quando il mouse dorme, il livello batteria puo' non rispondere fino al primo movimento.
5. **Area di notifica**: la X manda l'app nell'area di notifica e la rimappatura continua a funzionare. Il menu dell'icona ha "Apri" e "Chiudi": "Chiudi" ferma autoclicker, macro, hook e processo.
