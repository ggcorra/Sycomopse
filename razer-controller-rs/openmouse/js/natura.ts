// Decide che cos'è davvero ogni dispositivo collegato: mouse, tastiera o
// ricevitore che ne porta uno o entrambi.
//
// Serve perché le due librerie guardano solo se "un driver potrebbe parlare con
// questa interfaccia": molti mouse espongono anche una tastiera (per le macro),
// molte tastiere anche un mouse, e lo stesso canale HID è usato da entrambi.

import {
  isPointingKind,
  readLogitechReceiverPairings,
} from "@openmouse/protocol/drivers/logitech/receiver-pairing";
import { LOGITECH_RECEIVER_PRODUCT_IDS } from "@openmouse/protocol/drivers/vendors";
import { candidatesForDevice } from "./native-hid/brands";
import { withHidOpenLock } from "./native-hid/hid-open-lock";
import { TauriHidDevice, type HidInterfaceInfo } from "./native-hid/tauri-hid-device";

export interface Natura {
  mouse: boolean;
  tastiera: boolean;
  /** Nome letto dal dispositivo dietro al ricevitore, se ha risposto. */
  nome: string | null;
}

const LOGITECH = 0x046d;
const RICEVITORI = new Set(LOGITECH_RECEIVER_PRODUCT_IDS);
const SHORT = 0x10;
const LONG = 0x11;
const SOFTWARE_ID = 0x0b;
const ATTESA_MS = 400;
const DEVICE_NAME = 0x0005;
/** Un codice prodotto che nessun driver elenca. */
const PRODOTTO_IGNOTO = 0xfffe;

const NOME_TASTIERA = /\b(keyboard|keypad|numpad|tastiera|tkl)\b/i;
const NOME_MOUSE = /\b(mouse|mice|trackball|superlight|superstrike)\b/i;

type Collezione = HidInterfaceInfo["collections"][number];

function tutte(list: readonly Collezione[] = []): Collezione[] {
  return list.flatMap((c) => [c, ...tutte(c.children as Collezione[])]);
}

/** Il driver del mouse elenca proprio questo modello, non tutta la marca. */
function modelloNoto(info: HidInterfaceInfo): boolean {
  const generici = new Set(
    candidatesForDevice({ ...info, productId: PRODOTTO_IGNOTO }).map((c) => c.brand),
  );
  return candidatesForDevice(info).some((c) => !generici.has(c.brand));
}

/** Scelta quando sia un driver mouse sia uno tastiera accettano il dispositivo. */
export function scegli(info: HidInterfaceInfo): "mouse" | "tastiera" {
  const nome = info.productString ?? "";
  if (NOME_TASTIERA.test(nome)) return "tastiera";
  if (NOME_MOUSE.test(nome) || modelloNoto(info)) return "mouse";
  const collezioni = tutte(info.collections);
  const tasti = collezioni.filter((c) => c.usagePage === 1 && c.usage === 6);
  const puntatore = collezioni.some((c) => c.usagePage === 1 && c.usage === 2);
  // Le tastiere hanno le spie (Bloc Maiusc) come report di uscita; la finta
  // tastiera di un mouse no. Se il descrittore non è leggibile non prova nulla.
  const letta = tasti.some((c) => (c.inputReports ?? []).length > 0);
  const spie = tasti.some((c) => (c.outputReports ?? []).length > 0);
  return puntatore && letta && !spie ? "mouse" : "tastiera";
}

/** Chiede tipo e nome a un dispositivo HID++ 2.0; `null` se non risponde. */
async function chiedi(device: TauriHidDevice, indice: number): Promise<{ tipo: number; nome: string | null } | null> {
  const pagine = tutte(device.collections as Collezione[]);
  const corto = pagine.some((c) => c.usagePage === 0xff00 && c.usage === 1);
  const lungo = pagine.some((c) => c.usagePage === 0xff43 || (c.usagePage === 0xff00 && c.usage === 2));
  const invia = (feature: number, funzione: number, parametri: number[], usaLungo = false) =>
    new Promise<Uint8Array>((resolve, reject) => {
      const id = lungo && (usaLungo || !corto) ? LONG : SHORT;
      const corpo = new Uint8Array(id === LONG ? 19 : 6);
      const indirizzo = (funzione << 4) | SOFTWARE_ID;
      corpo.set([indice, feature, indirizzo, ...parametri]);
      const fine = (errore: Error | null, dati?: Uint8Array) => {
        clearTimeout(timer);
        device.removeEventListener("inputreport", ascolta);
        if (errore) reject(errore);
        else resolve(dati!);
      };
      const ascolta = (event: HIDInputReportEvent) => {
        const r = new Uint8Array(event.data.buffer, event.data.byteOffset, event.data.byteLength);
        if (r[0] !== indice) return;
        if ((r[1] === 0x8f || r[1] === 0xff) && r[2] === feature && r[3] === indirizzo) {
          fine(new Error(`HID++ ${r[4]}`));
        } else if (r[1] === feature && r[2] === indirizzo) {
          fine(null, r.slice(3));
        }
      };
      const timer = setTimeout(() => fine(new Error("nessuna risposta")), ATTESA_MS);
      device.addEventListener("inputreport", ascolta);
      device.sendReport(id, corpo).catch((e) => fine(e instanceof Error ? e : new Error(String(e))));
    });

  try {
    const feature = (await invia(0, 0, [DEVICE_NAME >> 8, DEVICE_NAME & 0xff]))[0] ?? 0;
    if (!feature) return null;
    const tipo = (await invia(feature, 2, []))[0] ?? 0xff;
    let nome: string | null = null;
    try {
      const lunghezza = Math.min((await invia(feature, 0, []))[0] ?? 0, 64);
      const lettere: number[] = [];
      while (lettere.length < lunghezza) {
        const pezzo = await invia(feature, 1, [lettere.length], true);
        if (pezzo.length === 0) break;
        lettere.push(...pezzo.subarray(0, lunghezza - lettere.length));
      }
      nome = new TextDecoder().decode(Uint8Array.from(lettere)).replace(/\0/g, "").trim() || null;
    } catch {
      // Il tipo basta: il nome arriverà al collegamento.
    }
    return { tipo, nome };
  } catch {
    return null;
  }
}

const MOUSE_HIDPP = new Set([3, 4, 5]); // mouse, touchpad, trackball
const TASTIERE_HIDPP = new Set([0, 2]); // tastiera, tastierino

async function logitech(info: HidInterfaceInfo): Promise<Natura | null> {
  const canale = tutte(info.collections).some((c) => c.usagePage === 0xff00 || c.usagePage === 0xff43);
  if (!canale) return null;
  const device = new TauriHidDevice(info);
  try {
    const ricevitore = RICEVITORI.has(info.productId);
    const abbinati = ricevitore ? await readLogitechReceiverPairings([device]) : null;
    await device.open();
    if (abbinati) {
      const mouse = abbinati.filter((p) => isPointingKind(p.kind));
      const tastiera = abbinati.some((p) => p.kind === "keyboard" || p.kind === "numpad");
      if (mouse.length > 0 || tastiera) {
        let nome: string | null = null;
        for (const p of mouse) nome ??= (await chiedi(device, p.slot))?.nome ?? null;
        return { mouse: mouse.length > 0, tastiera, nome };
      }
    }
    for (const indice of ricevitore ? [1, 0xff] : [0xff, 1]) {
      const risposta = await chiedi(device, indice);
      if (!risposta) continue;
      const mouse = MOUSE_HIDPP.has(risposta.tipo);
      const tastiera = TASTIERE_HIDPP.has(risposta.tipo);
      if (mouse || tastiera) return { mouse, tastiera, nome: risposta.nome };
    }
  } catch {
    // Non apribile: si decide dal descrittore.
  } finally {
    await device.close().catch(() => undefined);
  }
  return null;
}

/** Risposte dei dispositivi Logitech, valide finché restano collegati. */
const risposte = new Map<string, { token: string; natura: Natura }>();

export async function classifica(
  mouse: ReadonlyMap<string, HidInterfaceInfo>,
  tastiere: ReadonlySet<string>,
  tutti: readonly HidInterfaceInfo[],
): Promise<Record<string, Natura>> {
  const out: Record<string, Natura> = {};
  for (const info of tutti) {
    const { key } = info;
    const daMouse = mouse.has(key);
    const daTastiera = tastiere.has(key);
    if (!daMouse && !daTastiera) continue;
    if (info.vendorId === LOGITECH) {
      const token = info.connectionToken ?? "";
      const nota = risposte.get(key);
      let natura = nota?.token === token ? nota.natura : null;
      // Un mouse che dormiva può rispondere con il nome alla ricerca dopo.
      if (!natura || (natura.mouse && !natura.tastiera && !natura.nome)) {
        natura = (await withHidOpenLock(key, () => logitech(info))) ?? natura;
        if (natura) risposte.set(key, { token, natura });
      }
      if (natura) {
        out[key] = { ...natura, mouse: natura.mouse && daMouse, tastiera: natura.tastiera && daTastiera };
        continue;
      }
    }
    const nome = info.productString ?? "";
    const tipo = daMouse && daTastiera
      ? scegli(info)
      : daMouse
        ? (NOME_TASTIERA.test(nome) ? null : "mouse")
        : (NOME_MOUSE.test(nome) ? null : "tastiera");
    out[key] = { mouse: tipo === "mouse", tastiera: tipo === "tastiera", nome: null };
  }
  return out;
}
