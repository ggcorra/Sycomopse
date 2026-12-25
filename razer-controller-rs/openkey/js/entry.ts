// Entry del bundle QuickJS con i protocolli tastiere OpenKey
// (@openkey/keyboard-protocol, vendored in packages/). Espone un'API
// JSON-in/JSON-out a Rust: listDevices, connect, write, disconnect.
// Il contratto è descritto in API.md.
//
// Derivato da OpenKey (https://github.com/BakulBd/OpenKey), licenza MIT.

import "../../openmouse/js/globals";
import "./gunzip";
import { createApi } from "./api";
import { rustSource } from "./rust-source";

(globalThis as any).__okapi = createApi(rustSource);
