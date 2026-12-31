// Tasti avanzati (SOCD, DKS, mod-tap, toggle, voci Vial), RGB per tasto,
// zone luminose e manopola.

import type { Capabilities, KeyAction, LayerId, PerKeyRgb } from "@openkey/core";
import {
  attempt,
  available,
  blockedReason,
  canWrite,
  color,
  fail,
  int,
  readable,
  requireWrite,
  safe,
  type Extras,
} from "./util";

const SOCD_MODES = ["last-input", "neutral", "key-a", "key-b"] as const;

/** Livelli che accettano un certo tipo di azione. */
function layersWith(kindsByLayer: Record<string, string[]>, kind: string): string[] {
  return Object.keys(kindsByLayer).filter((l) => kindsByLayer[l]!.includes(kind));
}

function socdSupport(driver: Extras, caps: Capabilities) {
  if (typeof driver.setSocdPair !== "function" || driver.socdPairs === false) return null;
  const readablePairs = typeof driver.getSocdPairs === "function";
  return {
    writable: canWrite(caps, "actuation") && canWrite(caps, "keymap"),
    readable: readablePairs,
    // Senza lettura il driver non sa togliere una coppia.
    modes: readablePairs ? [...SOCD_MODES, "off"] : [...SOCD_MODES],
  };
}

const vialCounts = (driver: Extras) =>
  (driver.vialFeatures?.counts as { tapDance: number; combos: number; keyOverrides: number } | undefined) ?? null;

export async function advancedState(
  driver: Extras,
  caps: Capabilities,
  kindsByLayer: Record<string, string[]>,
): Promise<Record<string, unknown> | null> {
  const socd = socdSupport(driver, caps);
  const counts = vialCounts(driver);
  const action = (kind: string, command: string) => {
    const layers = layersWith(kindsByLayer, kind);
    if (layers.length) return { via: "keymap", writable: canWrite(caps, "keymap"), readable: readable(caps, "keymap"), layers };
    if (typeof driver[command] === "function")
      return { via: "command", writable: canWrite(caps, "actuation"), readable: false, layers: ["base"] };
    return null;
  };
  const dks = action("dynamic", "setDks");
  const modTap = action("tap-hold", "setModTap");
  const toggle = action("key-toggle", "setToggleKey");
  const vial = counts && available(caps, "advancedKeys") && counts.tapDance + counts.combos + counts.keyOverrides > 0;
  if (!socd && !dks && !modTap && !toggle && !vial) return null;

  const out: Record<string, unknown> = {
    socd: null,
    dks: dks ? { ...dks, maxKeys: 4, maxMm: driver.dynamicKeyMm ?? driver.maxTravelMm ?? null } : null,
    modTap,
    toggle,
    vial: null,
  };
  if (socd) {
    let pairs: unknown = null;
    let error: string | null = null;
    if (socd.readable) {
      const read = await attempt(() => driver.getSocdPairs());
      if (read.ok) pairs = read.value;
      else error = read.error ?? null;
    }
    out.socd = { ...socd, pairs, error };
  }
  if (vial) {
    const key = (code: number) => driver.decodeKey(code) as KeyAction;
    const read = await attempt(async () => ({
      tapDance: ((await driver.readTapDances()) as any[]).map((t, index) => ({
        index,
        onTap: key(t.onTap),
        onHold: key(t.onHold),
        onDoubleTap: key(t.onDoubleTap),
        onTapHold: key(t.onTapHold),
        tappingTerm: t.tappingTerm,
      })),
      combos: ((await driver.readCombos()) as any[]).map((c, index) => ({
        index,
        input: c.input.map(key),
        output: key(c.output),
      })),
      keyOverrides: ((await driver.readKeyOverrides()) as any[]).map((o, index) => ({
        index,
        ...o,
        trigger: key(o.trigger),
        replacement: key(o.replacement),
      })),
    }));
    out.vial = {
      writable: canWrite(caps, "advancedKeys"),
      counts,
      ...(read.ok ? read.value : { error: read.error }),
    };
  }
  return out;
}

export interface AdvancedRequest {
  socd?: { keyA: number; keyB: number; mode: string }[];
  dks?: { key: number; keys: number[]; triggers: number[]; act1Mm: number; act2Mm: number }[];
  modTap?: { key: number; tap: number; hold: number; ms?: number }[];
  toggle?: { key: number; usage: number; ms?: number }[];
  tapDance?: any[];
  combos?: any[];
  keyOverrides?: any[];
}

export async function setAdvancedKeys(driver: Extras, caps: Capabilities, request: AdvancedRequest): Promise<void> {
  const parts = ["socd", "dks", "modTap", "toggle", "tapDance", "combos", "keyOverrides"] as const;
  if (!request || !parts.some((p) => Array.isArray(request[p])))
    fail(`setAdvancedKeys: indica almeno uno tra ${parts.join(", ")}.`);
  const usages = new Set(driver.getLayout().keys.map((k) => k.usage));
  const key = (u: unknown) => {
    const n = int(u, 1, 255, "Tasto (codice HID)");
    if (!usages.has(n)) fail(`Tasto HID ${n}: questa tastiera non lo ha.`);
    return n;
  };

  if (request.socd) {
    const support = socdSupport(driver, caps);
    if (!support) fail("Questa tastiera non ha coppie SOCD.");
    requireWrite(caps, "actuation", "SOCD");
    requireWrite(caps, "keymap", "SOCD");
    for (const p of request.socd) {
      if (!support!.modes.includes(p.mode as any)) fail(`Modalità SOCD non valida: ${p.mode}.`);
      const [a, b] = [key(p.keyA), key(p.keyB)];
      if (a === b) fail("Una coppia SOCD richiede due tasti diversi.");
      await driver.setSocdPair(a, b, p.mode);
    }
  }

  const command = (name: string, what: string) => {
    if (typeof driver[name] !== "function")
      fail(`${what}: su questa tastiera si assegna dalla mappa tasti (setKeymap) o non è supportato.`);
    requireWrite(caps, "actuation", what);
  };
  for (const d of request.dks ?? []) {
    command("setDks", "DKS");
    if (d.keys?.length !== 4 || d.triggers?.length !== 4) fail("DKS: servono 4 tasti e 4 trigger.");
    for (const mm of [d.act1Mm, d.act2Mm])
      if (!(mm >= driver.minTravelMm && mm <= driver.maxTravelMm))
        fail(`DKS: profondità fuori intervallo (${driver.minTravelMm}–${driver.maxTravelMm} mm).`);
    await driver.setDks(key(d.key), {
      keys: d.keys.map((u) => int(u, 0, 255, "DKS tasto")),
      triggers: d.triggers.map((t) => int(t, 0, 255, "DKS trigger")),
      act1Mm: d.act1Mm,
      act2Mm: d.act2Mm,
    });
  }
  for (const m of request.modTap ?? []) {
    command("setModTap", "Mod-tap");
    await driver.setModTap(key(m.key), int(m.tap, 1, 255, "Tocco"), int(m.hold, 1, 255, "Pressione"), int(m.ms ?? 200, 50, 2500, "Tempo (ms)"));
  }
  for (const t of request.toggle ?? []) {
    command("setToggleKey", "Toggle");
    await driver.setToggleKey(key(t.key), int(t.usage, 1, 255, "Tasto alternato"), int(t.ms ?? 200, 50, 2500, "Tempo (ms)"));
  }

  const counts = vialCounts(driver);
  const encode = (a: unknown) => driver.encodeKey(a as KeyAction) as number;
  const entries = async (
    list: any[] | undefined,
    kind: "tapDance" | "combo" | "keyOverride",
    max: number,
    build: (e: any) => unknown,
  ) => {
    for (const e of list ?? []) {
      requireWrite(caps, "advancedKeys", "Voci Vial");
      const index = int(e.index, 0, max - 1, "Indice voce");
      await driver.writeVialEntry(kind, index, build(e));
    }
  };
  if ((request.tapDance || request.combos || request.keyOverrides) && !counts)
    fail("Tap dance, combo e key override esistono solo sulle tastiere Vial.");
  await entries(request.tapDance, "tapDance", counts?.tapDance ?? 0, (e) => ({
    onTap: encode(e.onTap),
    onHold: encode(e.onHold),
    onDoubleTap: encode(e.onDoubleTap),
    onTapHold: encode(e.onTapHold),
    tappingTerm: int(e.tappingTerm, 0, 10000, "Tempo di tocco"),
  }));
  await entries(request.combos, "combo", counts?.combos ?? 0, (e) => {
    if (e.input?.length !== 4) fail("Combo: servono 4 ingressi (disabled per quelli liberi).");
    return { input: e.input.map(encode), output: encode(e.output) };
  });
  await entries(request.keyOverrides, "keyOverride", counts?.keyOverrides ?? 0, (e) => ({
    trigger: encode(e.trigger),
    replacement: encode(e.replacement),
    layers: int(e.layers, 0, 65535, "Livelli"),
    triggerMods: int(e.triggerMods, 0, 255, "Modificatori"),
    negativeModMask: int(e.negativeModMask, 0, 255, "Modificatori esclusi"),
    suppressedMods: int(e.suppressedMods, 0, 255, "Modificatori soppressi"),
    options: int(e.options, 0, 255, "Opzioni"),
  }));
}

// --- RGB per tasto e zone ---------------------------------------------------

export async function perKeyState(driver: Extras, caps: Capabilities): Promise<Record<string, unknown> | null> {
  if (!available(caps, "perKeyRgb")) return null;
  const keys = driver
    .getLayout()
    .keys.filter((k) => k.light !== null)
    .map((k) => ({ slot: k.slot, light: k.light, label: k.label }));
  let colors: PerKeyRgb = {};
  let error: string | null = null;
  if (readable(caps, "perKeyRgb")) {
    const read = await attempt(() => driver.getPerKeyRgb());
    if (read.ok) colors = read.value!;
    else error = read.error ?? null;
  }
  return {
    writable: canWrite(caps, "perKeyRgb"),
    source: caps.perKeyRgb.read,
    blockedReason: blockedReason(caps, "perKeyRgb"),
    keys,
    colors,
    error,
  };
}

/** `colors` per indice LED, `all` per tutti i tasti; gli altri restano come sono. */
export async function setPerKeyRgb(
  driver: Extras,
  caps: Capabilities,
  request: { colors?: Record<string, unknown>; all?: unknown },
): Promise<void> {
  requireWrite(caps, "perKeyRgb", "RGB per tasto");
  if (!request || (request.colors === undefined && request.all === undefined))
    fail("setPerKeyRgb: indica colors o all.");
  const lights = driver.getLayout().keys.flatMap((k) => (k.light === null ? [] : [k.light]));
  const known = new Set(lights);
  const current = readable(caps, "perKeyRgb")
    ? (((await attempt(() => driver.getPerKeyRgb())).value ?? {}) as PerKeyRgb)
    : {};
  const next: PerKeyRgb = { ...current };
  if (request.all !== undefined) {
    const c = color(request.all, "Colore");
    for (const l of lights) next[l] = c;
  }
  for (const [index, value] of Object.entries(request.colors ?? {})) {
    if (!known.has(Number(index))) fail(`LED ${index}: non esiste su questa tastiera.`);
    next[Number(index)] = color(value, `LED ${index}`);
  }
  await driver.setPerKeyRgb(next);
}

export async function zonesState(driver: Extras, caps: Capabilities): Promise<Record<string, unknown> | null> {
  if (!available(caps, "lightZones")) return null;
  const read = await attempt(() => driver.getLightZones());
  return {
    writable: canWrite(caps, "lightZones"),
    source: caps.lightZones.read,
    zones: read.ok ? read.value : [],
    error: read.ok ? null : read.error,
  };
}

export async function setLightZones(
  driver: Extras,
  caps: Capabilities,
  request: { zones?: { id: string; color: unknown }[] },
): Promise<void> {
  requireWrite(caps, "lightZones", "Zone luminose");
  if (!request?.zones?.length) fail("setLightZones: indica zones.");
  const known = (await driver.getLightZones()).map((z) => z.id);
  const zones = request.zones!.map((z) => {
    if (!known.includes(z.id)) fail(`Zona ${z.id}: non esiste su questa tastiera.`);
    return { id: z.id, color: color(z.color, `Zona ${z.id}`) };
  });
  await driver.setLightZones(zones);
}

// --- Manopola ---------------------------------------------------------------

/** La manopola si rimappa come tasti: ↺, ↻ e l'eventuale pressione fra i due. */
function knobs(driver: Extras) {
  const keys = driver.getLayout().keys;
  return keys
    .filter((k) => k.label === "↺")
    .map((ccw) => {
      const row = keys.filter((k) => Math.abs(k.y - ccw.y) < 0.01 && k.x > ccw.x && k.x <= ccw.x + 2.01);
      const cw = row.find((k) => k.label === "↻");
      const press = cw && row.find((k) => k !== cw && k.x < cw.x);
      return { counterClockwise: ccw.slot, clockwise: cw?.slot ?? null, press: press?.slot ?? null };
    });
}

export function encoderState(driver: Extras, caps: Capabilities): Record<string, unknown> | null {
  const support = caps.encoder;
  if (!support || (support.status === "UNKNOWN" && !support.write) || support.status === "NOT_SUPPORTED") return null;
  const found = safe(() => knobs(driver), []);
  return {
    writable: canWrite(caps, "encoder") && canWrite(caps, "keymap") && found.length > 0,
    status: support.status,
    value: support.value ?? null,
    note: support.note ?? null,
    blockedReason: blockedReason(caps, "encoder"),
    knobs: found,
  };
}

export async function setEncoder(
  driver: Extras,
  caps: Capabilities,
  request: { index?: number; layer?: LayerId; clockwise?: KeyAction; counterClockwise?: KeyAction; press?: KeyAction },
  setKeymap: (layer: LayerId, slots: Record<string, KeyAction>) => Promise<void>,
): Promise<void> {
  requireWrite(caps, "encoder", "Manopola");
  const found = knobs(driver);
  const knob = found[int(request?.index ?? 0, 0, Math.max(0, found.length - 1), "Manopola")];
  if (!knob) fail("Questa tastiera non ha una manopola rimappabile.");
  const slots: Record<string, KeyAction> = {};
  for (const part of ["clockwise", "counterClockwise", "press"] as const) {
    const value = request[part];
    if (value === undefined) continue;
    const slot = knob![part];
    if (slot === null) fail(`La manopola non ha l'azione ${part}.`);
    slots[slot!] = value;
  }
  if (!Object.keys(slots).length) fail("setEncoder: indica clockwise, counterClockwise o press.");
  await setKeymap(request.layer ?? "base", slots);
}
