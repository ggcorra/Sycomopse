// Impostazioni scalari in una forma unica, così l'interfaccia le disegna tutte
// senza conoscere la famiglia:
// { id, group, label, kind, value, options?, min?, max?, step?, unit?, writable, note? }

import { UnsupportedFeatureError, type Capabilities, type FeatureId, type SystemSettings } from "@openkey/core";
import { via } from "@openkey/protocols";
import { createStore } from "./store";
import { readGlobal, scaleOf, setGlobal, hasMagnetic } from "./magnetic";
import {
  attempt,
  available,
  blockedReason,
  bool,
  canWrite,
  color,
  fail,
  hex,
  int,
  readable,
  requireWrite,
  safe,
  type Extras,
} from "./util";

export interface Setting {
  id: string;
  group: string;
  label: string;
  kind: "bool" | "select" | "range" | "color" | "action";
  value: unknown;
  options?: { value: number; label: string }[];
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  writable: boolean;
  note?: string;
  /** false: il firmware nasconde il controllo con i valori attuali. */
  visible?: boolean;
}

export const RESTORE_SCOPES = ["keymap", "fnLayer", "macros", "lighting"] as const;
export type RestoreScope = (typeof RESTORE_SCOPES)[number];

/** Ambiti che ogni driver sa davvero ripristinare (dal suo restoreDefaults). */
const SCOPES: Record<string, readonly RestoreScope[]> = {
  "sonix-aa55": ["keymap", "fnLayer", "macros"],
  "sonix-feature": ["keymap", "fnLayer", "macros", "lighting"],
  "by-tech-v3": ["keymap", "fnLayer", "lighting"],
  winbond: ["keymap", "fnLayer"],
  "hub-aa55": ["keymap", "fnLayer", "macros"],
  "rk-classic": ["keymap"],
};

export function restoreScopes(driver: Extras, caps: Capabilities): RestoreScope[] {
  if (!canWrite(caps, "factoryDefaults")) return [];
  const layers = safe(() => driver.getLayerIds() as readonly string[], []);
  const needed: Record<RestoreScope, boolean> = {
    keymap: canWrite(caps, "keymap"),
    fnLayer: canWrite(caps, "fnLayer") && layers.includes("fn"),
    macros: canWrite(caps, "macros"),
    lighting: canWrite(caps, "rgb"),
  };
  return (SCOPES[driver.protocolId] ?? []).filter((s) => needed[s]);
}

const SCOPE_LABEL: Record<RestoreScope, string> = {
  keymap: "Ripristina i tasti di fabbrica",
  fnLayer: "Ripristina il livello Fn di fabbrica",
  macros: "Cancella le macro",
  lighting: "Ripristina l'illuminazione di fabbrica",
};

const MIRROR = "La tastiera non rilegge questo valore: è quello scritto per ultimo dall'app.";

/** Testi dei driver (in inglese) tradotti per i menu a tendina. */
function italian(label: string): string {
  return label
    .replace(/^Never$/, "Mai")
    .replace(/^1 minute$/, "1 minuto")
    .replace(/(\d+) minutes$/, "$1 minuti")
    .replace(/^Level (\d+)$/, "Livello $1");
}

const BOOLS: { id: string; field: keyof SystemSettings; feature: FeatureId; label: string }[] = [
  { id: "winLock", field: "disableWinKey", feature: "winLock", label: "Blocca il tasto Windows" },
  { id: "altTabLock", field: "disableAltTab", feature: "altLocks", label: "Blocca Alt+Tab" },
  { id: "altF4Lock", field: "disableAltF4", feature: "altLocks", label: "Blocca Alt+F4" },
  { id: "gameMode", field: "gameMode", feature: "gameMode", label: "Modalità gioco" },
];

const SELECTS = [
  { id: "sleepTime", field: "sleepTime", feature: "sleep", label: "Sospensione", group: "Energia" },
  { id: "keyResponse", field: "keyResponseTime", feature: "keyResponse", label: "Debounce / risposta dei tasti", group: "Prestazioni" },
] as const;

/**
 * madlions risponde a getSystemSettings con ciò che ha in memoria il driver
 * (sempre "no" dopo la connessione), anche se dichiara la lettura dal
 * dispositivo: qui conta solo quello scritto dall'app.
 */
const UNREADABLE_LOCKS = new Set(["madlions"]);
const mirror = createStore();
const mirrorKey = async (driver: Extras, id: string) =>
  `lock/${(await driver.getDeviceInfo()).profileId}/${id}`;

/** Solo questi driver scrivono il selettore Windows/Mac. */
const OS_MODE = new Set(["drunkdeer", "by-tech-v3"]);

interface Profiles {
  active: number;
  count: number;
  writable: boolean;
  note: string | null;
}

export async function profilesState(driver: Extras, caps: Capabilities): Promise<Profiles | null> {
  if (typeof driver.getProfile === "function" && available(caps, "profiles")) {
    const read = await attempt(() => driver.getProfile());
    if (read.ok)
      return { active: read.value as number, count: 4, writable: canWrite(caps, "profiles"), note: null };
    return null;
  }
  const note = caps.profiles?.note ?? caps.profiles?.blockedReason ?? "Il profilo si cambia dalla tastiera.";
  if (driver.analogProfile !== undefined)
    return { active: driver.analogProfile - 1, count: 3, writable: false, note };
  if (driver.protocolId === "hmk")
    return { active: driver.profile, count: driver.meta?.numProfiles ?? 1, writable: false, note };
  return null;
}

async function systemSettings(driver: Extras): Promise<{ value: SystemSettings; ok: boolean; error?: string }> {
  const read = await attempt(() => driver.getSystemSettings());
  return { value: (read.value as SystemSettings) ?? {}, ok: read.ok, error: read.error };
}

export async function settingsList(driver: Extras, caps: Capabilities): Promise<Setting[]> {
  const out: Setting[] = [];
  const schema = safe(() => driver.getSettingsSchema(), {});
  const system = await systemSettings(driver);
  const current = system.value;
  const noteFor = (feature: FeatureId) =>
    !canWrite(caps, feature)
      ? (blockedReason(caps, feature) ?? undefined)
      : caps[feature]?.read === "mirror"
        ? MIRROR
        : undefined;
  const push = (s: Setting) => out.push(Object.fromEntries(Object.entries(s).filter(([, v]) => v !== undefined)) as unknown as Setting);

  // Frequenza di polling.
  if (available(caps, "pollingRate")) {
    const read = readable(caps, "pollingRate") ? await attempt(() => driver.getPollingRate()) : null;
    const value = read?.ok ? read.value : (current.pollingRateHz ?? null);
    const options = (schema.pollingRateHz ?? []).map((o) => ({ value: o.value, label: o.label }));
    push({
      id: "pollingRate",
      group: "Prestazioni",
      label: "Frequenza di polling",
      kind: "select",
      value,
      options: options.length ? options : value === null ? [] : [{ value: value as number, label: `${value} Hz` }],
      unit: "Hz",
      writable: canWrite(caps, "pollingRate") && options.length > 0,
      note: noteFor("pollingRate"),
    });
  }

  for (const def of SELECTS) {
    const options = schema[def.field];
    if (!options?.length || !available(caps, def.feature)) continue;
    push({
      id: def.id,
      group: def.group,
      label: def.label,
      kind: "select",
      value: current[def.field] ?? null,
      options: options.map((o) => ({ value: o.value, label: italian(o.label) })),
      writable: canWrite(caps, def.feature),
      note: noteFor(def.feature),
    });
  }

  for (const def of BOOLS) {
    if (!available(caps, def.feature)) continue;
    let value = current[def.field] as boolean | undefined;
    if (value === undefined && def.id === "gameMode") value = (await attempt(() => driver.getGameMode())).value as boolean;
    const unreadable = UNREADABLE_LOCKS.has(driver.protocolId);
    if (unreadable) value = await mirror.get<boolean>(await mirrorKey(driver, def.id));
    push({
      id: def.id,
      group: "Blocchi",
      label: def.label,
      kind: "bool",
      value: value ?? null,
      writable: canWrite(caps, def.feature),
      note: unreadable ? MIRROR : noteFor(def.feature),
    });
  }

  if (current.fnSwitch !== undefined && OS_MODE.has(driver.protocolId)) {
    push({
      id: "osMode",
      group: "Sistema",
      label: "Modalità sistema operativo",
      kind: "select",
      value: current.fnSwitch ? 1 : 0,
      options: [
        { value: 0, label: "Windows" },
        { value: 1, label: "Mac" },
      ],
      writable: true,
    });
  }

  const profiles = await profilesState(driver, caps);
  if (profiles) {
    push({
      id: "profile",
      group: "Profili",
      label: "Profilo attivo",
      kind: "select",
      value: profiles.active,
      options: Array.from({ length: profiles.count }, (_, i) => ({ value: i, label: `Profilo ${i + 1}` })),
      writable: profiles.writable,
      note: profiles.note ?? undefined,
    });
  }

  if (hasMagnetic(driver, caps)) {
    const global = await readGlobal(driver, caps);
    if (global && global.pressDeadMm !== undefined) {
      const zone = (id: string, label: string, value: unknown) =>
        push({
          id,
          group: "Tasti magnetici",
          label,
          kind: "range",
          value,
          min: global.deadZoneMin as number,
          max: global.deadZoneMax as number,
          step: 0.01,
          unit: "mm",
          writable: global.writable as boolean,
        });
      zone("deadZonePress", "Zona morta superiore", global.pressDeadMm);
      zone("deadZoneRelease", "Zona morta inferiore", global.releaseDeadMm);
      if (typeof global.actuationMm === "number") {
        const scale = scaleOf(driver);
        push({
          id: "globalActuation",
          group: "Tasti magnetici",
          label: "Punto di attuazione globale",
          kind: "range",
          value: global.actuationMm,
          min: scale.min,
          max: scale.max,
          step: scale.step,
          unit: "mm",
          writable: global.writable as boolean,
        });
      }
    }
  }

  await firmwareSettings(driver, caps, push);
  await menuSettings(driver, caps, push);

  if (canWrite(caps, "tftClock")) {
    push({ id: "syncClock", group: "Sistema", label: "Sincronizza l'orologio", kind: "action", value: null, writable: true });
  }
  for (const scope of restoreScopes(driver, caps)) {
    push({ id: `restore.${scope}`, group: "Ripristino", label: SCOPE_LABEL[scope], kind: "action", value: null, writable: true });
  }
  return out;
}

/** Impostazioni QMK di Vial. */
async function firmwareSettings(driver: Extras, caps: Capabilities, push: (s: Setting) => void): Promise<void> {
  if (typeof driver.qmkSettingFields !== "function" || !available(caps, "firmwareSettings")) return;
  const fields = safe(() => driver.qmkSettingFields() as via.QmkSettingField[], []);
  if (!fields.length) return;
  const values = ((await attempt(() => driver.readQmkSettings())).value ?? {}) as Record<number, number>;
  const writable = canWrite(caps, "firmwareSettings");
  for (const f of fields) {
    const raw = values[f.id];
    const isFlag = f.bit !== undefined;
    push({
      id: isFlag ? `qmk.${f.id}.${f.bit}` : `qmk.${f.id}`,
      group: "Firmware (QMK)",
      label: f.label,
      kind: isFlag ? "bool" : "range",
      value: raw === undefined ? null : isFlag ? ((raw >> f.bit!) & 1) === 1 : raw,
      ...(isFlag
        ? {}
        : { min: f.min ?? 0, max: f.max ?? (f.width > 1 ? 65535 : 255), step: 1, unit: f.unit }),
      writable: writable && raw !== undefined,
    });
  }
}

interface MenuEntry {
  menu: string;
  control: via.MenuControl;
}

function menuControls(driver: Extras): MenuEntry[] {
  if (typeof driver.getMenus !== "function") return [];
  const menus = safe(() => driver.getMenus() as via.CustomMenu[], []);
  const seen = new Set<string>();
  const out: MenuEntry[] = [];
  for (const m of menus)
    for (const section of m.sections)
      for (const c of section.controls) {
        if (!c.token || !c.command || seen.has(c.token)) continue;
        seen.add(c.token);
        out.push({ menu: m.label, control: c });
      }
  return out;
}

function hsvHex([h = 0, s = 0]: readonly number[]): string {
  const hue = (h / 255) * 6;
  const sat = s / 255;
  const x = 1 - Math.abs((hue % 2) - 1);
  const [r, g, b] = ([[1, x, 0], [x, 1, 0], [0, 1, x], [0, x, 1], [x, 0, 1], [1, 0, x]] as const)[Math.floor(hue) % 6]!;
  const mix = (v: number) => Math.round((1 - sat + v * sat) * 255);
  return hex({ r: mix(r), g: mix(g), b: mix(b) });
}

/** Tonalità e saturazione (0–255) di un colore: la luminosità non è nel controllo VIA. */
function hueSat(value: unknown): [number, number] {
  const { r, g, b } = color(value, "Colore");
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  let h = 0;
  if (d) h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [Math.round((h / 6) * 255) & 255, max ? Math.round((d / max) * 255) : 0];
}

/** Menu personalizzati della definizione VIA. */
async function menuSettings(driver: Extras, caps: Capabilities, push: (s: Setting) => void): Promise<void> {
  const controls = menuControls(driver);
  if (!controls.length || !available(caps, "customMenus")) return;
  const values = ((await attempt(() => driver.readMenuValues())).value ?? {}) as Record<string, number[]>;
  const numbers: Record<string, number> = {};
  for (const { control: c } of controls) {
    const v = values[c.token!];
    if (v) numbers[c.token!] = via.controlNumber(c, v);
  }
  const writable = canWrite(caps, "customMenus");
  for (const { menu, control: c } of controls) {
    const raw = values[c.token!];
    const base = {
      id: `menu.${c.token}`,
      group: menu,
      label: c.label,
      writable: writable && (!!raw || c.type === "button"),
      visible: via.evalShowIf(c.showIf, numbers),
      unit: c.unit,
    };
    if (c.type === "button") push({ ...base, kind: "action", value: null });
    else if (c.type === "toggle") push({ ...base, kind: "bool", value: raw ? numbers[c.token!] === 1 : null });
    else if (c.type === "dropdown")
      push({
        ...base,
        kind: "select",
        value: raw ? numbers[c.token!] : null,
        options: (c.choices ?? []).map(([label, value]) => ({ value, label })),
      });
    else if (c.type === "color") push({ ...base, kind: "color", value: raw ? hsvHex(raw) : null });
    else {
      const [min, max] = c.range ?? [0, c.bytes > 1 ? 65535 : 255];
      push({ ...base, kind: "range", value: raw ? numbers[c.token!] : null, min, max, step: 1 });
    }
  }
}

export async function setSystem(driver: Extras, patch: Partial<SystemSettings>): Promise<void> {
  const current = (await systemSettings(driver)).value;
  await driver.setSystemSettings({ ...current, ...patch });
}

/** Esegue la modifica di una impostazione dell'elenco. */
export async function setSetting(driver: Extras, caps: Capabilities, id: string, value: unknown): Promise<void> {
  const item = (await settingsList(driver, caps)).find((s) => s.id === id);
  if (!item) fail(`Impostazione sconosciuta: ${id}.`);
  const s = item!;
  if (!s.writable) fail(`${s.label}: non si può modificare.${s.note ? ` ${s.note}` : ""}`);

  if (s.kind === "select") {
    const n = int(value, -0x80000000, 0x7fffffff, s.label);
    if (!s.options!.some((o) => o.value === n)) fail(`${s.label}: valore ${n} non offerto da questa tastiera.`);
    value = n;
  } else if (s.kind === "bool") value = bool(value, s.label);
  else if (s.kind === "range") {
    const n = Number(value);
    if (typeof value !== "number" || !(n >= s.min! && n <= s.max!))
      fail(`${s.label}: valore fuori intervallo (${s.min}–${s.max}).`);
    if (s.step === 1) int(n, s.min!, s.max!, s.label);
  }

  if (id === "syncClock") return driver.syncClock(new Date());
  if (id.startsWith("restore.")) return restore(driver, caps, id.slice(8));
  if (id === "profile") {
    requireWrite(caps, "profiles", "Profilo");
    return driver.setProfile(value as number);
  }
  if (id === "pollingRate") {
    try {
      return await driver.setPollingRate(value as number);
    } catch (error) {
      if (!(error instanceof UnsupportedFeatureError)) throw error;
      return setSystem(driver, { pollingRateHz: value as number });
    }
  }
  if (id === "sleepTime") return setSystem(driver, { sleepTime: value as number });
  if (id === "keyResponse") return setSystem(driver, { keyResponseTime: value as number });
  if (id === "osMode") return setSystem(driver, { fnSwitch: value as number });
  const lock = BOOLS.find((b) => b.id === id);
  if (lock) {
    if (!UNREADABLE_LOCKS.has(driver.protocolId)) return setSystem(driver, { [lock.field]: value as boolean });
    // Si manda solo il campo cambiato: la "lettura" del driver azzererebbe l'altro.
    await driver.setSystemSettings({ [lock.field]: value as boolean });
    return mirror.set(await mirrorKey(driver, lock.id), value);
  }
  const zones: Record<string, string> = {
    deadZonePress: "pressDeadMm",
    deadZoneRelease: "releaseDeadMm",
    globalActuation: "actuationMm",
  };
  if (zones[id]) return setGlobal(driver, caps, scaleOf(driver), { [zones[id]!]: value as number });
  if (id.startsWith("qmk.")) {
    const [, field, bit] = id.split(".");
    const n = Number(field);
    let next = value as number;
    if (bit !== undefined) {
      const current = ((await driver.readQmkSettings()) as Record<number, number>)[n] ?? 0;
      next = value ? current | (1 << Number(bit)) : current & ~(1 << Number(bit));
    }
    return driver.writeQmkSettings({ [n]: next });
  }
  if (id.startsWith("menu.")) {
    const entry = menuControls(driver).find((m) => `menu.${m.control.token}` === id)!;
    const c = entry.control;
    let data: number[];
    if (c.type === "button") data = via.controlBytes(c, 1);
    else if (c.type === "color") data = hueSat(value);
    else data = via.controlBytes(c, Number(value));
    return driver.writeMenuValues({ [c.token!]: data });
  }
  fail(`Impostazione senza scrittura: ${id}.`);
}

export async function restore(driver: Extras, caps: Capabilities, scope: string): Promise<void> {
  requireWrite(caps, "factoryDefaults", "Ripristino di fabbrica");
  const scopes = restoreScopes(driver, caps);
  if (!scopes.includes(scope as RestoreScope))
    fail(`Ripristino "${scope}" non disponibile. Disponibili: ${scopes.join(", ") || "nessuno"}.`);
  await driver.restoreDefaults(scope as RestoreScope);
}
