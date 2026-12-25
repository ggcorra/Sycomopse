# API delle tastiere (`globalThis.__okapi`)

Tutte le funzioni sono asincrone e restituiscono una **stringa JSON**. In caso di errore la
promise è rifiutata con un messaggio da mostrare all'utente.

| Funzione | Argomento | Risposta |
|---|---|---|
| `listDevices()` | — | `[{key,vendorId,productId,productName,manufacturer,transportHint,catalog,candidates}]` |
| `connect(key)` | chiave | fotografia (vedi sotto) |
| `write(argsJson)` | `{"key","action","value"}` | `{"ok":true, …}` |
| `disconnect(key)` | chiave | `{"ok":true}` |
| `keys()` / `protocols()` | — | catalogo dei codici / elenco dei protocolli |

Fotografie vere di tastiere simulate: `test/fixtures/*.json` (con `catalog: []`).

## Fotografia

Campi già presenti (invariati): `key, connected, protocol, info, transport, caps, layout, layers,
kinds, special, keymaps, macros, macroLimits, macroError, rgb, rgbCatalog, rgbError, battery,
batteryError, polling, pollingError, catalog`. `kinds`/`special` valgono per il primo livello.

`caps.<funzione>` = `{status, read:"device"|"mirror"|"none", write, available, blockedReason, value, note}`.
`read:"mirror"` significa che la tastiera non rilegge: il valore è l'ultimo scritto dall'app.
I testi `note`, `value`, `blockedReason` di `caps` vengono dai driver e sono in inglese.

Nuovi campi (una sezione non supportata è `null`):

| Campo | Contenuto |
|---|---|
| `kindsByLayer` | `{"base":["default","keyboard",…],"fn":[…]}` |
| `specialByLayer` | `{"base":[{code,label}],…}` |
| `layerLabels` | `{"base":"Base","fn":"Fn","layer2":"Livello 2"}` |
| `initialLayer` | livello da mostrare all'apertura |
| `settings` | impostazioni scalari, vedi sotto |
| `magnetic` | tasti magnetici |
| `advancedKeys` | SOCD, DKS, mod-tap, toggle, voci Vial |
| `perKeyRgb` | `{writable, source, blockedReason, keys:[{slot,light,label}], colors:{"<led>":{r,g,b}}, error}` |
| `lightZones` | `{writable, source, zones:[{id,name,color:{r,g,b}}], error}` |
| `encoder` | `{writable, status, value, note, blockedReason, knobs:[{counterClockwise,clockwise,press}]}` (slot; `press` può essere `null`) |
| `profiles` | `{active (da 0), count, writable, note}` |
| `keyShapes` | `{current, options:[{id,shape:"ansi"|"iso"}]}` |
| `modelChoices` | `{chosen, options:[{id,model}]}` |
| `clock` | `{writable}` |
| `restoreScopes` | sottoinsieme di `["keymap","fnLayer","macros","lighting"]` |
| `calibration` | `{supported:false, blockedReason}` (nessun driver la offre) |
| `definition` | solo VIA/Vial: `{needed, loaded}`. Se `needed`, usare `setDefinition` |
| `backupAvailable` | c'è un backup della sessione |
| `readErrors` | `{"<sezione>":"errore"}`: letture fallite, da mostrare |

### `settings`

```json
{"id":"pollingRate","group":"Prestazioni","label":"Frequenza di polling","kind":"select",
 "value":1000,"options":[{"value":1000,"label":"1000 Hz"}],"unit":"Hz","writable":true}
```

- `kind`: `bool` (`value` true/false), `select` (`value` numero tra `options`), `range`
  (`min,max,step,unit`), `color` (`"#rrggbb"`), `action` (`value:null`, si esegue con `setSetting`).
- `value: null` = sconosciuto (la tastiera non lo dice e l'app non l'ha mai scritto).
- Facoltativi: `options, min, max, step, unit, note, visible`. `visible:false` = da nascondere
  (menu VIA condizionali).
- La UI deve disegnare qualsiasi voce senza conoscerne l'`id`. Id possibili: `pollingRate`,
  `sleepTime`, `keyResponse`, `winLock`, `altTabLock`, `altF4Lock`, `gameMode`, `osMode`, `profile`,
  `deadZonePress`, `deadZoneRelease`, `globalActuation`, `syncClock`, `restore.<ambito>`,
  `qmk.<campo>[.<bit>]`, `menu.<token>`.

### `magnetic`

```json
{"unit":"mm","travel":{"min":0.1,"max":3.4,"step":0.02,"rtMin":0.02,"rtMax":1.7},
 "supports":{"actuation":true,"rapidTrigger":true,"separateRelease":true,"continuous":true,
             "perKey":true,"switchAxis":false,"deadZones":true,"globalActuation":false},
 "writable":true,"readable":true,"blockedReason":null,"note":"…","profile":null,
 "global":{"actuationMm":null,"pressDeadMm":0,"releaseDeadMm":0,"deadZoneMin":0,"deadZoneMax":0.5,"writable":true},
 "slots":{"16":{"actuationMm":1.8,"rapidTrigger":false,"rtPressMm":0,"rtReleaseMm":0,
                "continuous":false,"locked":false,"mode":"normal"}}}
```

- Le chiavi di `slots` sono gli `slot` di `layout.keys`. `mode`: `normal`, `rapidTrigger`, `locked`
  (il tasto ha una funzione che l'app non sovrascrive: non modificabile).
- `unit:"percent"` (famiglia hmk): la tastiera non dice la corsa in mm; tutti i campi `…Mm`
  sono percentuali della corsa (1–100).
- `global` è `null` se non ci sono zone morte; `switchAxes:[{value,label}]` c'è solo con
  `supports.switchAxis`. `error` compare se la lettura dei tasti fallisce.
- I valori letti possono differire di un passo da quelli chiesti (i driver usano una scala
  0–255): **mostrare sempre quelli restituiti**. Es. su madlions 1,50 può tornare 1,51.

### `advancedKeys`

```json
{"socd":{"writable":true,"readable":true,"modes":["last-input","neutral","key-a","key-b","off"],
         "pairs":[{"a":4,"b":7,"mode":"neutral"}],"error":null},
 "dks":{"via":"keymap","writable":true,"readable":true,"layers":["base"],"maxKeys":4,"maxMm":3.4},
 "modTap":{"via":"keymap","writable":true,"readable":true,"layers":["base"]},
 "toggle":{"via":"keymap","writable":true,"readable":true,"layers":["base"]},
 "vial":null}
```

- `a`, `b`, `keyA`, `keyB` sono codici HID (pagina 0x07), non slot.
- `via:"keymap"`: si assegna con `setKeymap` (azioni `dynamic`, `tap-hold`, `key-toggle`).
- `via:"command"` (sparklink): si usa `setAdvancedKeys`; non si rilegge (`readable:false`,
  `pairs:null`).
- `vial`: `{writable, counts:{tapDance,combos,keyOverrides,…}, tapDance:[{index,onTap,onHold,
  onDoubleTap,onTapHold,tappingTerm}], combos:[{index,input:[4 azioni],output}],
  keyOverrides:[{index,trigger,replacement,layers,triggerMods,negativeModMask,suppressedMods,options}]}`
  dove i tasti sono azioni `KeyAction`.

### Azioni dei tasti (`KeyAction`)

`{"kind":"default"}`, `{"kind":"disabled"}`, `{"kind":"keyboard","usage":4,"modifiers":0}`
(bit 0 LCtrl … bit 7 RWin), `{"kind":"consumer","usage":205}`, `{"kind":"system","usage":130}`,
`{"kind":"mouse","action":"left"}`, `{"kind":"macro","index":0,"mode":"once","repeat":1}`,
`{"kind":"layer","layer":1,"mode":"momentary"}`, `{"kind":"tap-hold","tap":4,"hold":224,"ms":200}`,
`{"kind":"key-toggle","usage":5}`,
`{"kind":"dynamic","depths":[0.6,2.4,2.4,0.6],"keys":[{"usage":4,"stages":["tap","none","none","tap"]}]}`,
`{"kind":"special","code":1,"label":"…"}` (da `specialByLayer`), `{"kind":"raw","bytes":[…]}`
(letta dalla tastiera: si può solo conservare).

## `write`

Valgono per tutte le azioni:

- Gli errori sono in italiano (il dettaglio del driver può essere in inglese). Una funzione
  bloccata risponde `…: modifica bloccata. <motivo>`.
- Dopo la scrittura si rilegge e si restituisce lo stato vero.
- Prima della **prima** scrittura l'app salva un backup della tastiera (può richiedere qualche
  secondo). Se non riesce, la risposta contiene `backupWarning`. Il backup resta in memoria del
  processo: per conservarlo su disco usare `backup`.
- "fotografia" nelle risposte = `snapshot`, uguale a `connect` ma senza `catalog`.

| `action` | `value` (esempio) | Risposta oltre a `ok` |
|---|---|---|
| `setKeymap` | `{"layer":"fn","slots":{"16":{"kind":"keyboard","usage":4,"modifiers":0}}}` | `keymap` |
| `setMacros` | `{"macros":[{"index":0,"events":[{"type":"key","usage":4,"down":true},{"type":"delay","ms":20},{"type":"key","usage":4,"down":false}]}]}` | `macros` |
| `setRgb` | `{"effect":1,"color":{"r":255,"g":0,"b":0},"colorful":false,"brightness":4,"speed":2,"direction":"left"}` | `rgb` |
| `setPolling` | `1000` | `polling` |
| `battery` / `polling` / `deviceInfo` | — | `battery` / `polling` / `info` |
| `setSetting` | `{"id":"winLock","value":true}` | `settings`, `polling` (per `profile` e `restore.*`: `snapshot`) |
| `setMagnetic` | vedi sotto | `magnetic` |
| `setAdvancedKeys` | vedi sotto | `advancedKeys`, `keymap` (base), `magnetic` |
| `setPerKeyRgb` | `{"all":"#000000","colors":{"16":"#ff0000"}}` | `perKeyRgb`, `rgb` |
| `setLightZones` | `{"zones":[{"id":"light-box","color":"#00ff00"}]}` | `lightZones` |
| `setEncoder` | `{"index":0,"layer":"base","clockwise":{"kind":"consumer","usage":233},"counterClockwise":{"kind":"consumer","usage":234}}` | `encoder`, `keymap` |
| `setProfile` | `{"index":2}` | `snapshot` |
| `restoreDefaults` | `{"scope":"keymap"}` | `snapshot` |
| `syncClock` | `{}` o `{"iso":"2026-12-25T10:00:00Z"}` | — |
| `setKeyShape` | `{"id":"f75-iso"}` (non invia nulla) | `snapshot` |
| `chooseModel` | `{"id":"…"}` o `{"id":null}` (non invia nulla) | `snapshot` |
| `setDefinition` | `{"fromKeyboard":true}` (Vial), `{"rows":6,"cols":16}`, `{"json":"<definizione VIA>"}` | `snapshot` |
| `backup` | — | `backup` (stato attuale), `original` (quello di inizio sessione) |
| `restore` | `{}` (usa l'originale) o `{"backup":{…},"allowOtherModel":false}` | `ok` (false se una sezione fallisce), `sections:[{section,outcome,error}]`, `warnings`, `snapshot` |
| `calibrate` | — | sempre errore: nessun driver la offre |

`setKeymap`: si può mandare l'intera mappa del livello; si controllano solo i tasti diversi da
quelli attuali. `setRgb` e `setPerKeyRgb`: su alcune tastiere la scrittura per tasto passa anche
all'effetto "personalizzato".

`outcome` di `restore`: `OK`, `VERIFIED`, `SENT_UNVERIFIED` (non rileggibile) sono riusciti;
`FAILED`, `MISMATCH`, `REJECTED` no. Le immagini degli schermi non si salvano.

### `setMagnetic`

Tutte le parti sono facoltative; i campi non indicati restano come sono.

```json
{"all":{"actuationMm":1.5},
 "slots":{"16":{"actuationMm":0.8,"rapidTrigger":true,"rtPressMm":0.2,"rtReleaseMm":0.3,"continuous":false}},
 "global":{"pressDeadMm":0.2,"releaseDeadMm":0.2,"actuationMm":2.0},
 "switchAxis":{"slots":[16],"axis":2}}
```

`all` si applica a tutti i tasti non bloccati, poi `slots` lo sovrascrive. Indicare una distanza
RT lo accende; `rapidTrigger:false` lo spegne. `switchAxis` senza `slots` = tutti i tasti.

### `setAdvancedKeys`

```json
{"socd":[{"keyA":4,"keyB":7,"mode":"last-input"}],
 "dks":[{"key":26,"keys":[4,5,0,0],"triggers":[1,2,0,0],"act1Mm":1.0,"act2Mm":2.5}],
 "modTap":[{"key":26,"tap":4,"hold":224,"ms":200}],
 "toggle":[{"key":26,"usage":6,"ms":200}],
 "tapDance":[{"index":0,"onTap":{"kind":"keyboard","usage":4,"modifiers":0},"onHold":{"kind":"disabled"},"onDoubleTap":{"kind":"disabled"},"onTapHold":{"kind":"disabled"},"tappingTerm":200}],
 "combos":[],"keyOverrides":[]}
```

`dks`, `modTap`, `toggle` solo con `via:"command"` (i `triggers` sono byte del firmware
SparkLink, passati così come sono). `tapDance`, `combos`, `keyOverrides` solo su Vial.

## Prove

`npm run build:sim` crea `dist/bundle-sim.js` (stessa API, tastiere simulate; non va nell'app);
`npm test` lo ricostruisce ed esegue `test/`. `node test/make-fixtures.mjs` rigenera le fotografie.
