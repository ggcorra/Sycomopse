# Runtime OpenMouse

Questo pacchetto contiene il bundle JavaScript dei driver di
[OpenMouse](https://github.com/OpenMouse-Project/openmouse) usato dall'app
Rust tramite QuickJS.

- `package.json` / `build.mjs`: compilano `js/entry.ts` in `dist/bundle.js`.
- `js/`: copia adattata dei file di OpenMouse Desktop, più `entry.ts` che
  espone `globalThis.__api` (lista interfacce, connessione, foto, scrittura
  DPI/frequenza).
- `../vendor/openmouse-hid`: crate HID di OpenMouse Desktop (AGPL-3.0-or-later)
  usato su Windows.

Per rigenerare il bundle:

```bash
npm install
npm run build
```

Copyright OpenMouse Project. Licenza AGPL-3.0-or-later (vedi `../../LICENSE`).
