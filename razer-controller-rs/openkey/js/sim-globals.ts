// Globali minimi per il bundle dei simulatori in QuickJS puro (senza host).
// Sotto Node e nell'app esistono già e non vengono toccati.

const g = globalThis as any;

if (typeof g.setTimeout !== "function") {
  // Orologio virtuale: i simulatori rispondono subito, quindi un timer scade
  // solo quando non c'è altro da fare (dopo qualche giro di microtask).
  const timers = new Map<number, { at: number; fn: (...a: unknown[]) => void; args: unknown[] }>();
  let next = 1;
  let now = 0;
  let scheduled = false;
  const pump = (spins: number) => {
    if (spins > 0) return void Promise.resolve().then(() => pump(spins - 1));
    let first: [number, { at: number; fn: (...a: unknown[]) => void; args: unknown[] }] | undefined;
    for (const e of timers) if (!first || e[1].at < first[1].at) first = e;
    if (!first) return void (scheduled = false);
    timers.delete(first[0]);
    now = first[1].at;
    first[1].fn(...first[1].args);
    pump(50);
  };
  g.setTimeout = (fn: (...a: unknown[]) => void, ms = 0, ...args: unknown[]) => {
    const id = next++;
    timers.set(id, { at: now + ms, fn, args });
    if (!scheduled) {
      scheduled = true;
      pump(50);
    }
    return id;
  };
  g.clearTimeout = (id: number) => void timers.delete(id);
}
g.performance ??= { now: () => Date.now() };
g.queueMicrotask ??= (fn: () => void) => Promise.resolve().then(fn);
g.structuredClone ??= (value: unknown) => JSON.parse(JSON.stringify(value));
g.TextEncoder ??= class {
  encode(input = ""): Uint8Array {
    return Uint8Array.from(unescape(encodeURIComponent(input)), (c) => c.charCodeAt(0));
  }
};
g.TextDecoder ??= class {
  private utf16: boolean;
  constructor(label = "utf-8") {
    this.utf16 = /^utf-?16(le)?$/i.test(label);
  }
  decode(input?: Uint8Array): string {
    if (!input) return "";
    let s = "";
    if (this.utf16) {
      for (let i = 0; i + 1 < input.length; i += 2) s += String.fromCharCode(input[i]! | (input[i + 1]! << 8));
      return s;
    }
    for (const b of input) s += String.fromCharCode(b);
    try {
      return decodeURIComponent(escape(s));
    } catch {
      return s;
    }
  }
};

// I dati di alcuni simulatori sono in base64.
const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
g.atob ??= (text: string): string => {
  let out = "";
  let bits = 0;
  let value = 0;
  for (const c of text) {
    const i = B64.indexOf(c);
    if (i < 0) continue;
    value = ((value << 6) | i) & 0xffffff;
    bits += 6;
    if (bits >= 8) out += String.fromCharCode((value >> (bits -= 8)) & 255);
  }
  return out;
};
