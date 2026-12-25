// Tasti magnetici: ogni famiglia parla in 0–255 (o in passi propri); qui si
// converte in millimetri reali e si valida, usando le scale dei driver.

import { travelScale, type Capabilities, type KeyTravel, type KeyboardLayout } from "@openkey/core";
import { attempt, available, blockedReason, bool, canWrite, fail, readable, requireWrite, type Extras } from "./util";

/** Posizione come la scambiano i driver. */
interface Raw {
  actuationPoint: number;
  rtDown: number;
  rtUp: number;
  continuous: boolean;
  locked?: boolean;
}

export interface Scale {
  /** "percent" quando la tastiera non dichiara la corsa in millimetri. */
  unit: "mm" | "percent";
  min: number;
  max: number;
  step: number;
  rtMin: number;
  rtMax: number;
  toUser(v: number): number;
  toRaw(x: number): number;
}

const round2 = (n: number) => Math.round(n * 100) / 100;

/** Driver con la scala 0–255 su una corsa di `full` millimetri. */
function fullScale(full: number, min: number, max: number, rtMin: number): Scale {
  return {
    unit: "mm",
    min,
    max,
    step: 0.02,
    rtMin,
    rtMax: max,
    toUser: (v) => (v > 0 ? round2((v * full) / 255) : 0),
    toRaw: (mm) => Math.max(1, Math.min(255, Math.round((mm * 255) / full))),
  };
}

export function scaleOf(driver: Extras): Scale {
  const travel = driver.travelMm as KeyTravel | undefined;
  if (travel) {
    const s = travelScale(travel);
    return {
      unit: "mm",
      min: s.mm(s.min),
      max: s.mm(s.max),
      step: travel.step,
      rtMin: s.mm(1),
      rtMax: s.mm(s.rtMax),
      toUser: (v) => (v > 0 ? s.mm(s.toStep(v)) : 0),
      toRaw: (mm) => s.fromStep(Math.round(mm / travel.step)),
    };
  }
  const he = driver.analogTravel as
    | { min: number; max: number; toStep(v: number): number; fromStep(n: number): number }
    | undefined;
  if (he) {
    // Keychron HE: decimi di millimetro.
    return {
      unit: "mm",
      min: he.min / 10,
      max: he.max / 10,
      step: 0.1,
      rtMin: 0.1,
      rtMax: 3.9,
      toUser: (v) => (v > 0 ? he.toStep(v) / 10 : 0),
      toRaw: (mm) => he.fromStep(Math.round(mm * 10)),
    };
  }
  switch (driver.protocolId) {
    case "drunkdeer":
      return fullScale(4, 0.1, 4, 0.1);
    case "madlions":
      return fullScale(4, 0.06, 3.4, 0.06);
    case "sparklink":
      return fullScale(4, driver.minTravelMm, driver.maxTravelMm, Math.max(0.02, driver.precisionMm));
    case "by-tech-v3":
      return fullScale(4, 0.1, 4, 0.02);
    default:
      // hmk e altri: la corsa dello switch non è dichiarata, quindi percentuale.
      return {
        unit: "percent",
        min: 1,
        max: 100,
        step: 1,
        rtMin: 1,
        rtMax: 100,
        toUser: (v) => (v > 0 ? Math.max(1, Math.round(v / 2.55)) : 0),
        toRaw: (p) => Math.max(1, Math.min(255, Math.round(p * 2.55))),
      };
  }
}

/** La tastiera ha davvero interruttori magnetici gestiti dal driver. */
export function hasMagnetic(driver: Extras, caps: Capabilities): boolean {
  return typeof driver.getActuations === "function" && (available(caps, "actuation") || !!driver.analogTravel);
}

/** Protocolli il cui driver scrive il Rapid Trigger continuo. */
const continuousRt = (driver: Extras) => !!driver.continuousRt;

interface Entry {
  slot: number;
  label: string;
  raw: Raw;
}

async function entries(driver: Extras): Promise<{ all: Raw[]; keys: Entry[] }> {
  const all = (await driver.getActuations()) as Raw[];
  const layout: KeyboardLayout = driver.getLayout();
  const keys = layout.keys
    .filter((k) => k.slot >= 0 && all[k.slot] !== undefined)
    .map((k) => ({ slot: k.slot, label: k.label, raw: all[k.slot]! }));
  return { all, keys };
}

/** Zone morte e attuazione globale, dove il driver le offre. */
export async function readGlobal(driver: Extras, caps: Capabilities): Promise<Record<string, unknown> | null> {
  if (typeof driver.getGlobalDb !== "function") return null;
  // sonix-aa55 dichiara l'intervallo solo se la tastiera ha le zone morte.
  if ("deadZoneRangeMm" in driver && !driver.deadZoneRangeMm) return null;
  const read = await attempt(() => driver.getGlobalDb());
  if (!read.ok || !read.value) return { error: read.error ?? null, writable: false };
  const db = read.value as { globalTouchTravelMm: number; pressDeadMm: number; releaseDeadMm: number };
  const range = (driver.deadZoneRangeMm as { min: number; max: number } | undefined) ?? { min: 0, max: 1 };
  return {
    // Solo sparklink ha anche un punto di attuazione globale.
    actuationMm: driver.protocolId === "sparklink" ? round2(db.globalTouchTravelMm) : null,
    pressDeadMm: round2(db.pressDeadMm),
    releaseDeadMm: round2(db.releaseDeadMm),
    deadZoneMin: range.min,
    deadZoneMax: range.max,
    writable: canWrite(caps, "actuation"),
  };
}

export async function magneticState(
  driver: Extras,
  caps: Capabilities,
): Promise<Record<string, unknown> | null> {
  if (!hasMagnetic(driver, caps)) return null;
  const scale = scaleOf(driver);
  const writable = canWrite(caps, "actuation");
  const base: Record<string, unknown> = {
    unit: scale.unit,
    travel: { min: scale.min, max: scale.max, step: scale.step, rtMin: scale.rtMin, rtMax: scale.rtMax },
    supports: {
      actuation: writable,
      rapidTrigger: canWrite(caps, "rapidTrigger"),
      separateRelease: true,
      continuous: continuousRt(driver),
      perKey: true,
      // Keychron HE accetta solo la coppia pressione+rilascio.
      switchAxis: typeof driver.setSwitchAxis === "function" && writable,
      deadZones: false,
      globalActuation: false,
    },
    writable,
    readable: readable(caps, "actuation"),
    blockedReason: blockedReason(caps, "actuation"),
    note: caps.actuation?.note ?? null,
    profile: driver.analogProfile ?? null,
    global: null,
    slots: {},
  };
  const global = await readGlobal(driver, caps);
  base.global = global;
  const supports = base.supports as Record<string, boolean>;
  supports.deadZones = !!global && global.pressDeadMm !== undefined;
  supports.globalActuation = !!global && typeof global.actuationMm === "number";
  if (supports.switchAxis) base.switchAxes = SWITCH_AXES;

  const read = await attempt(() => entries(driver));
  if (!read.ok) {
    base.error = read.error;
    return base;
  }
  const slots: Record<string, unknown> = {};
  for (const { slot, raw } of read.value!.keys) slots[slot] = slotOut(scale, raw);
  base.slots = slots;
  return base;
}

/** Profili switch dell'interfaccia OpenKey (solo sparklink li scrive). */
export const SWITCH_AXES = [
  { value: 0, label: "Magnetico standard (4,0 mm)" },
  { value: 1, label: "RK / SparkLink (3,5 mm)" },
  { value: 2, label: "Gateron Jade / Pro (3,5 mm)" },
  { value: 3, label: "Lekker / Gateron Amber (4,0 mm)" },
  { value: 4, label: "Profilo basso (3,3 mm)" },
];

function slotOut(scale: Scale, raw: Raw) {
  const rt = raw.rtDown > 0 || raw.rtUp > 0;
  return {
    actuationMm: scale.toUser(raw.actuationPoint),
    rapidTrigger: rt,
    rtPressMm: scale.toUser(raw.rtDown),
    rtReleaseMm: scale.toUser(raw.rtUp || raw.rtDown),
    continuous: !!raw.continuous,
    locked: !!raw.locked,
    mode: raw.locked ? "locked" : rt ? "rapidTrigger" : "normal",
  };
}

export interface SlotPatch {
  actuationMm?: number;
  rapidTrigger?: boolean;
  rtPressMm?: number;
  rtReleaseMm?: number;
  continuous?: boolean;
}

const FIELDS = ["actuationMm", "rapidTrigger", "rtPressMm", "rtReleaseMm", "continuous"];

function distance(scale: Scale, value: unknown, min: number, max: number, what: string): number {
  const n = Number(value);
  const unit = scale.unit === "mm" ? "mm" : "%";
  if (typeof value !== "number" || !Number.isFinite(n) || n < min - 1e-6 || n > max + 1e-6)
    fail(`${what}: valore fuori intervallo (${min}–${max} ${unit}).`);
  return scale.toRaw(n);
}

function apply(driver: Extras, caps: Capabilities, scale: Scale, now: Raw, patch: SlotPatch): Raw {
  for (const k of Object.keys(patch)) if (!FIELDS.includes(k)) fail(`Campo magnetico sconosciuto: ${k}.`);
  const next: Raw = { ...now };
  if (patch.actuationMm !== undefined && patch.actuationMm !== scale.toUser(now.actuationPoint))
    next.actuationPoint = distance(scale, patch.actuationMm, scale.min, scale.max, "Punto di attuazione");
  const rtTouched =
    patch.rapidTrigger !== undefined || patch.rtPressMm !== undefined || patch.rtReleaseMm !== undefined;
  if (rtTouched) {
    requireWrite(caps, "rapidTrigger", "Rapid Trigger");
    const wasOn = now.rtDown > 0 || now.rtUp > 0;
    const on =
      patch.rapidTrigger !== undefined
        ? bool(patch.rapidTrigger, "Rapid Trigger")
        : wasOn || patch.rtPressMm !== undefined || patch.rtReleaseMm !== undefined;
    if (!on) {
      next.rtDown = 0;
      next.rtUp = 0;
      next.continuous = false;
    } else {
      const initial = scale.toRaw(Math.min(scale.rtMax, scale.unit === "mm" ? 0.3 : 8));
      const value = (mm: number | undefined, current: number, fallback: number, what: string) => {
        if (mm === undefined) return current || fallback;
        if (current && mm === scale.toUser(current)) return current;
        return distance(scale, mm, scale.rtMin, scale.rtMax, what);
      };
      next.rtDown = value(patch.rtPressMm, now.rtDown, initial, "Rapid Trigger (pressione)");
      next.rtUp = value(patch.rtReleaseMm, now.rtUp, next.rtDown, "Rapid Trigger (rilascio)");
    }
  }
  if (patch.continuous !== undefined) {
    const c = bool(patch.continuous, "Rapid Trigger continuo");
    if (c && !continuousRt(driver)) fail("Questa tastiera non ha il Rapid Trigger continuo.");
    if (c && !next.rtDown) fail("Il Rapid Trigger continuo richiede il Rapid Trigger attivo.");
    next.continuous = c;
  }
  return next;
}

export interface MagneticRequest {
  slots?: Record<string, SlotPatch>;
  all?: SlotPatch;
  global?: { actuationMm?: number; pressDeadMm?: number; releaseDeadMm?: number };
  switchAxis?: { slots?: number[]; axis: number };
}

export async function setMagnetic(driver: Extras, caps: Capabilities, request: MagneticRequest): Promise<void> {
  if (!hasMagnetic(driver, caps)) fail("Questa tastiera non ha tasti magnetici configurabili.");
  requireWrite(caps, "actuation", "Tasti magnetici");
  const scale = scaleOf(driver);
  if (!request || (!request.slots && !request.all && !request.global && !request.switchAxis))
    fail("setMagnetic: indica almeno uno tra slots, all, global e switchAxis.");

  if (request.global) await setGlobal(driver, caps, scale, request.global);

  if (request.slots || request.all) {
    const { keys } = await entries(driver);
    const bySlot = new Map(keys.map((k) => [k.slot, k]));
    const patches = new Map<number, SlotPatch>();
    if (request.all) for (const k of keys) if (!k.raw.locked) patches.set(k.slot, request.all);
    for (const [name, patch] of Object.entries(request.slots ?? {})) {
      const slot = Number(name);
      const key = bySlot.get(slot);
      if (!key) fail(`Tasto ${name}: non ha un interruttore magnetico.`);
      if (key!.raw.locked) fail(`Tasto ${key!.label}: ha una funzione che l'app non può sovrascrivere.`);
      patches.set(slot, { ...patches.get(slot), ...patch });
    }
    const changes: Record<number, Raw> = {};
    for (const [slot, patch] of patches) {
      const now = bySlot.get(slot)!.raw;
      const next = apply(driver, caps, scale, now, patch);
      if (JSON.stringify(next) !== JSON.stringify(now)) changes[slot] = next;
    }
    if (Object.keys(changes).length) await driver.setActuations(changes);
  }

  if (request.switchAxis) {
    if (typeof driver.setSwitchAxis !== "function") fail("Questa tastiera non permette di scegliere il tipo di switch.");
    const axis = Number(request.switchAxis.axis);
    if (!SWITCH_AXES.some((a) => a.value === axis)) fail("Tipo di switch sconosciuto.");
    const all = driver.getLayout().keys.map((k) => k.slot).filter((s) => s > 0);
    const slots = request.switchAxis.slots ?? all;
    for (const s of slots) if (!all.includes(s)) fail(`Tasto ${s}: non presente.`);
    await driver.setSwitchAxis(slots, axis);
  }
}

export async function setGlobal(
  driver: Extras,
  caps: Capabilities,
  scale: Scale,
  patch: { actuationMm?: number; pressDeadMm?: number; releaseDeadMm?: number },
): Promise<void> {
  requireWrite(caps, "actuation", "Impostazioni magnetiche globali");
  const now = await readGlobal(driver, caps);
  if (!now || now.pressDeadMm === undefined) fail("Questa tastiera non ha zone morte o attuazione globale.");
  const db = await driver.getGlobalDb();
  const next = { ...db };
  const zone = (v: unknown, what: string) => {
    const n = Number(v);
    const min = now!.deadZoneMin as number;
    const max = now!.deadZoneMax as number;
    if (typeof v !== "number" || !(n >= min && n <= max)) fail(`${what}: valore fuori intervallo (${min}–${max} mm).`);
    return n;
  };
  if (patch.pressDeadMm !== undefined) next.pressDeadMm = zone(patch.pressDeadMm, "Zona morta superiore");
  if (patch.releaseDeadMm !== undefined) next.releaseDeadMm = zone(patch.releaseDeadMm, "Zona morta inferiore");
  if (patch.actuationMm !== undefined) {
    if (typeof now!.actuationMm !== "number") fail("Questa tastiera non ha un punto di attuazione globale.");
    const n = Number(patch.actuationMm);
    if (!(n >= scale.min && n <= scale.max)) fail(`Attuazione globale: fuori intervallo (${scale.min}–${scale.max} mm).`);
    next.globalTouchTravelMm = n;
  }
  await driver.setGlobalDb(next);
}
