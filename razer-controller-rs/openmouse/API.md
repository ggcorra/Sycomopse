# API del bundle (`globalThis.__api`)

Tutte le funzioni ricevono una stringa e risolvono in una stringa JSON. Gli errori
sono eccezioni con un messaggio.

| Funzione | Argomento | Risposta |
| --- | --- | --- |
| `listCandidates` | — | elenco delle interfacce |
| `classify` | — | `{"vvvv:pppp": {mouse, tastiera, nome}}`: che cos'è davvero ogni dispositivo. Interroga i ricevitori Logitech e usa `__okapi.listDevices` |
| `connect` | `key` (es. `"1532:00a5"`) | `{key, brand, status, driver, settings}` |
| `connectBattery` | `key` | come `connect`, **senza** `settings` |
| `deviceImage` | `["key","nome"]` | `{filename, url, fallbacks}` |
| `write` | `{"key","action","value"}` (`dpi`, `pollingRate`, `analogButton`, `clickMode`, `tmrActuation`) | valore applicato |
| `setSetting` | `{"key","id","value"}` | valore riletto |

## `settings`

```json
{
  "key": "1532:00a5",
  "brand": "Razer",
  "driver": "RazerHidClient",
  "status": { "...": "invariato" },
  "settings": [
    {
      "id": "motionSync", "group": "Sensore", "label": "Motion Sync",
      "kind": "bool", "value": false, "writable": true
    },
    {
      "id": "sleepTimeout", "group": "Energia", "label": "Sospensione dopo",
      "kind": "select", "value": 300, "unit": "s", "writable": true,
      "options": [{ "value": 60, "label": "1 min" }, { "value": 300, "label": "5 min" }]
    },
    {
      "id": "dpiStage.0", "group": "DPI", "label": "DPI livello 1",
      "kind": "range", "value": 400, "min": 100, "max": 30000, "step": 50,
      "unit": "DPI", "writable": true
    },
    {
      "id": "lighting.0.color", "group": "Illuminazione", "label": "Logo: colore",
      "kind": "color", "value": null, "writable": true,
      "note": "Il mouse non permette di rileggere questo valore: è mostrato l'ultimo scritto."
    },
    {
      "id": "factoryReset", "group": "Ripristino", "label": "Ripristino di fabbrica",
      "kind": "action", "value": null, "writable": true,
      "note": "Cancella tutte le impostazioni salvate sul mouse. Chiedi conferma prima."
    }
  ]
}
```

| Campo | Tipo | Note |
| --- | --- | --- |
| `id` | stringa | stabile per lo stesso mouse |
| `group` | stringa | `DPI`, `Sensore`, `Prestazioni`, `Clic`, `Tasti magnetici`, `Rotellina`, `Aptica`, `Energia`, `Illuminazione`, `Profili`, `Tasti`, `Ripristino` |
| `label` | stringa | italiano |
| `kind` | `bool` \| `select` \| `range` \| `color` \| `action` | |
| `value` | booleano, numero, stringa o `null` | `null` = sconosciuto (sola scrittura) o `action` |
| `options` | `[{value,label}]` | solo `select`; `value` va rimandato con lo stesso tipo |
| `min`, `max`, `step` | numeri, facoltativi | solo `range`; se assenti il driver non li dichiara |
| `unit` | stringa, facoltativa | |
| `writable` | booleano | `false` = da mostrare disabilitato |
| `note` | stringa, facoltativa | |

`settings` è vuoto se il driver non permette di configurare quel collegamento.
La frequenza di polling e il DPI singolo restano nell'azione `write`.

## `setSetting`

Richiesta: `{"key":"1532:00a5","id":"lighting.0.color","value":"#ff0000"}`
Risposta: `"#ff0000"`

* `bool`: `true`/`false`; `color`: `"#rrggbb"`; `range`: numero; `select`: il
  `value` di un'opzione; `action`: sempre `true`.
* Il valore è controllato prima di scrivere; dopo la scrittura lo stato è
  riletto e si restituisce quello del mouse (può essere arrotondato).
* Cambiare un'impostazione può cambiarne altre (numero di livelli, profilo):
  richiamare `connect` per aggiornare l'elenco.
* Serve un `connect` precedente sulla stessa `key`.

## Identificativi

`dpiStageCount`, `activeDpiStage`, `dpiStage.N`, `dpiStageColor.N` ·
`liftOffDistance`, `liftOffScale`, `gamingSurfaceMode`, `motionSync`,
`angleSnapping`, `rippleControl`, `angleTuning`, `sensorMode`,
`sensorScanningMode`, `trackingTrajectory`, `motionJitterFilter`, `turboMode`,
`glassMode`, `dynamicSensitivity`, `dynamicSensitivityMode`, `pointerSpeed` ·
`performanceMode`, `hyperMode`, `longRangeMode`, `competitiveMode`, `powerMode`,
`ninjutsoSystemMode`, `ninjutsoOpticalEngine`, `usbSpeed` · `debounce`,
`slamclickFilter`, `ninjutsoHyperClick`, `ninjutsoSlamClick`, `leftSpdtMode`,
`rightSpdtMode`, `lightforceSwitchMode`, `buttonCombination` ·
`magnetic.N.triggerPoint|releasePoint|rapidTriggerEnabled|rapidTrigger|switchType`
(0 sinistro, 1 destro) · `wheelMode`, `smartShiftThreshold`, `hiResScroll`,
`invertScroll`, `thumbWheelInverted`, `wheelAcceleration`, `scrollDirection`,
`razerScrollMode`, `razerScrollAcceleration`, `razerSmartReel`,
`tournamentScroll` · `hapticEnabled`, `hapticIntensity`, `hapticBatterySaving` ·
`sleepTimeout`, `deepSleepMinutes`, `lowBattery` ·
`lighting.N.mode|color|color2|speed|brightness`,
`dpiLed.mode|brightness|speed`, `dongleLight`, `receiverLed`, `dongleLed` ·
`activeProfile`, `deviceMode` · `button.<nome o indice>`,
`resetButtonMappings`, `factoryReset`, `resetProfile`.

## Limiti

* Non esposti: rimappatura Logitech HID++ (si legge a richiesta, non nello
  stato), macro, calibrazione dei tasti magnetici, nome del dispositivo,
  curve di accelerazione, funzioni del ricevitore Keychron e LunaFury.
* Provato solo con driver simulati (`npm test`), non su hardware.
