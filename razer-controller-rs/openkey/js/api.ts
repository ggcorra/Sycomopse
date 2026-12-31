// API JSON delle tastiere, indipendente da dove arrivano i dispositivi (HID
// reale in entry.ts, simulatori in entry-sim.ts).

import { createDefaultRegistry, openDriver, via, type ProtocolRegistry } from "@openkey/protocols";
import type { HidCollection, HidDeviceGroup } from "@openkey/hid";
import {
  FEATURES,
  PacketLog,
  keycodeCatalog,
  type Capabilities,
  type KeyAction,
  type KeyboardLayout,
  type LayerId,
  type Macro,
  type RgbConfig,
} from "@openkey/core";
import {
  advancedState,
  encoderState,
  perKeyState,
  setAdvancedKeys,
  setEncoder,
  setLightZones,
  setPerKeyRgb,
  zonesState,
} from "./advanced";
import { applyBackup, makeBackup, type FullBackup } from "./backup";
import { magneticState, setMagnetic } from "./magnetic";
import { profilesState, restore, restoreScopes, setSetting, settingsList } from "./settings";
import { createStore } from "./store";
import {
  InputError,
  attempt,
  available,
  blockedReason,
  canWrite,
  color,
  fail,
  int,
  message,
  requireWrite,
  safe,
  type Extras,
} from "./util";

export interface Device {
  key: string;
  vendorId: number;
  productId: number;
  productName: string;
  manufacturer: string;
  collections: HidCollection[];
  group(): HidDeviceGroup;
}

export interface DeviceSource {
  /** I dispositivi HID veri vanno filtrati sull'uso "tastiera", i simulatori no. */
  requireKeyboardUsage: boolean;
  scan(): Promise<Device[]>;
}

interface Session {
  key: string;
  group: HidDeviceGroup;
  driver: Extras;
  protocol: string;
  protocolName: string;
  manifest: unknown;
}

// Protocolli per mouse: i mouse sono gestiti da OpenMouse.
const MOUSE_PROTOCOLS = new Set(["yjx-mouse", "aj179-mouse"]);

/** Azioni che cambiano la tastiera: prima della prima si salva un backup. */
const WRITES = new Set([
  "setKeymap",
  "setMacros",
  "setRgb",
  "setPolling",
  "setSetting",
  "setMagnetic",
  "setAdvancedKeys",
  "setPerKeyRgb",
  "setLightZones",
  "setEncoder",
  "setProfile",
  "restoreDefaults",
  "restore",
]);

function hasKeyboardUsage(cols: HidCollection[]): boolean {
  const check = (c: HidCollection): boolean =>
    (c.usagePage === 0x01 && (c.usage === 0x06 || c.usage === 0x07)) || (c.children ?? []).some(check);
  return cols.some(check);
}

function catalogOut() {
  return keycodeCatalog().map((entry) => ({
    id: entry.id,
    name: entry.name,
    group: entry.group,
    action: entry.action,
    aliases: entry.aliases,
  }));
}

export function createApi(source: DeviceSource) {
  const registry: ProtocolRegistry = createDefaultRegistry();
  const store = createStore();
  const sessions = new Map<string, Session>();
  const backups = new Map<string, FullBackup>();
  const lastDevices = new Map<string, Device>();

  async function scan(): Promise<Device[]> {
    const found = await source.scan();
    lastDevices.clear();
    for (const d of found) lastDevices.set(d.key, d);
    return found;
  }

  async function deviceList(): Promise<unknown[]> {
    const out: unknown[] = [];
    for (const device of await scan()) {
      // niente cuffie, mouse, altoparlanti
      if (source.requireKeyboardUsage && !hasKeyboardUsage(device.collections)) continue;
      const group = device.group();
      let detection;
      try {
        detection = await registry.detect(group, { level: "descriptor" });
      } catch {
        continue;
      }
      const candidates = detection.candidates
        .filter((c) => c.match.applicable && !MOUSE_PROTOCOLS.has(c.protocol.id))
        .map((c) => ({
          id: c.protocol.id,
          name: c.protocol.name,
          score: c.match.score,
          status: registry.get(c.protocol.id)?.manifest.status ?? "unknown",
        }))
        .sort((a, b) => b.score - a.score);
      if (candidates.length === 0) continue;
      out.push({
        key: device.key,
        vendorId: device.vendorId,
        productId: device.productId,
        productName: device.productName,
        manufacturer: device.manufacturer,
        transportHint: group.transportHint,
        catalog: detection.catalog
          ? { brand: detection.catalog.brand, model: detection.catalog.model, status: detection.catalog.status }
          : null,
        candidates,
      });
    }
    return out;
  }

  async function disconnect(key: string): Promise<void> {
    const session = sessions.get(key);
    if (!session) return;
    sessions.delete(key);
    await session.driver.disconnect().catch(() => undefined);
  }

  function sessionOf(key: string): Session {
    const session = sessions.get(key);
    if (!session) throw new Error("Tastiera non connessa.");
    return session;
  }

  async function open(key: string): Promise<void> {
    let device = lastDevices.get(key);
    if (!device) device = (await scan()).find((entry) => entry.key === key);
    if (!device) throw new Error("Tastiera non trovata. Ricontrolla il collegamento.");
    await disconnect(key);
    const group = device.group();
    const log = new PacketLog();
    const first = await registry.detect(group, { level: "descriptor", log });
    const applicable = first.candidates
      .filter((c) => c.match.applicable && !MOUSE_PROTOCOLS.has(c.protocol.id))
      .map((c) => c.protocol.id);
    if (applicable.length === 0) throw new Error("Questa tastiera non usa un protocollo tastiera supportato.");
    const detection = await registry.detect(group, { level: "handshake", log, consent: applicable });
    const selected = detection.selected;
    if (!selected || !selected.identification || selected.identification !== "identified") {
      const notes = detection.notes?.length ? ` ${detection.notes[detection.notes.length - 1]}` : "";
      throw new Error(`Protocollo non confermato dalla tastiera.${notes}`);
    }
    if (MOUSE_PROTOCOLS.has(selected.protocolId))
      throw new Error("Questo dispositivo è un mouse: usalo dalla scheda mouse.");
    const def = registry.get(selected.protocolId);
    if (!def) throw new Error("Protocollo tastiera non trovato nel registro.");
    const opened = await openDriver(group, detection, {
      registry,
      log,
      store,
      consent: applicable,
      allowExperimental: true,
    });
    sessions.set(key, {
      key,
      group,
      driver: opened.driver as Extras,
      protocol: selected.protocolId,
      protocolName: def.name,
      manifest: def.manifest,
    });
  }

  function layersOf(driver: Extras) {
    const layers = safe<LayerId[]>(() => [...driver.getLayerIds()], ["base"]);
    const kindsByLayer: Record<string, string[]> = {};
    const specialByLayer: Record<string, unknown[]> = {};
    const layerLabels: Record<string, string> = {};
    for (const layer of layers) {
      kindsByLayer[layer] = safe(() => [...driver.getKeyActionKinds(layer)], ["default", "keyboard"]);
      specialByLayer[layer] = safe(() => [...driver.getSpecialActions(layer)], []);
      layerLabels[layer] =
        safe(() => driver.getLayerLabel(layer), undefined) ??
        (layer === "base" ? "Base" : layer === "fn" ? "Fn" : `Livello ${layer.slice(5)}`);
    }
    return { layers, kindsByLayer, specialByLayer, layerLabels };
  }

  async function snapshot(key: string): Promise<Record<string, unknown>> {
    const session = sessionOf(key);
    const driver = session.driver;
    const caps = driver.getCapabilities();
    const capsOut: Record<string, unknown> = {};
    for (const feature of FEATURES) {
      const support = caps[feature];
      if (!support) continue;
      capsOut[feature] = {
        status: support.status,
        read: support.read,
        write: support.write,
        available: support.read !== "none" || support.write,
        blockedReason: support.blockedReason ?? null,
        value: support.value ?? null,
        note: support.note ?? null,
      };
    }

    // Errori di lettura delle sezioni nuove: la UI li mostra invece di nasconderli.
    const readErrors: Record<string, string> = {};
    const section = async <T>(name: string, work: () => Promise<T> | T): Promise<T | null> => {
      const r = await attempt(work);
      if (r.ok) return r.value ?? null;
      readErrors[name] = r.error!;
      return null;
    };

    // il nome resta quello USB se l'informazione non si legge
    const info = (await attempt(() => driver.getDeviceInfo())).value ?? null;
    const layout = safe<KeyboardLayout | null>(() => driver.getLayout(), null);
    const { layers, kindsByLayer, specialByLayer, layerLabels } = layersOf(driver);

    const keymaps: Record<string, unknown> = {};
    for (const layer of layers) {
      const km = await attempt(() => driver.getKeymap(layer));
      if (km.ok && km.value) keymaps[layer] = km.value;
      // Senza definizione VIA non c'è ancora nulla da leggere: lo dice `definition`.
      else if (km.error && !driver.needsDefinition && available(caps, layer === "base" ? "keymap" : "fnLayer"))
        readErrors[`keymap.${layer}`] = km.error;
    }

    let macroLimits: unknown = null;
    let macros: unknown = null;
    let macroError: string | null = null;
    if (available(caps, "macros")) {
      macroLimits = safe<unknown>(() => driver.getMacroLimits(), null);
      const read = await attempt(() => driver.getMacros());
      if (read.ok) macros = read.value;
      else macroError = read.error ?? null;
    }

    const rgbCatalog = safe<unknown>(() => driver.getRgbEffects(), null);
    let rgb: RgbConfig | null = null;
    let rgbError: string | null = null;
    if (caps.rgb && caps.rgb.read !== "none") {
      const read = await attempt(() => driver.getRgbConfig());
      if (read.ok) rgb = read.value ?? null;
      else rgbError = read.error ?? null;
    }

    let battery: unknown = null;
    let batteryError: string | null = null;
    if (caps.battery && caps.battery.read !== "none") {
      const read = await attempt(() => driver.getBattery());
      if (read.ok) battery = read.value ?? null;
      else batteryError = read.error ?? null;
    }

    let polling: number | null = null;
    let pollingError: string | null = null;
    if (caps.pollingRate && caps.pollingRate.read !== "none") {
      const read = await attempt(() => driver.getPollingRate());
      if (read.ok) polling = read.value ?? null;
      else pollingError = read.error ?? null;
    }

    const magnetic = await section("magnetic", () => magneticState(driver, caps));
    const settings = (await section("settings", () => settingsList(driver, caps))) ?? [];
    const advancedKeys = await section("advancedKeys", () => advancedState(driver, caps, kindsByLayer));
    const perKeyRgb = await section("perKeyRgb", () => perKeyState(driver, caps));
    const lightZones = await section("lightZones", () => zonesState(driver, caps));
    const encoder = await section("encoder", () => encoderState(driver, caps));
    const profiles = await section("profiles", () => profilesState(driver, caps));

    const shapes = safe<readonly { id: string; shape: string }[]>(() => driver.getKeyShapes?.() ?? [], []);
    const choices = (info as any)?.modelChoices ?? ((info as any)?.profileChoice ? [(info as any).profileChoice] : []);
    const scopes = safe(() => restoreScopes(driver, caps), []);

    return {
      key,
      connected: true,
      protocol: { id: session.protocol, name: session.protocolName, manifest: session.manifest },
      info,
      transport: (info as { transport?: string } | null)?.transport ?? session.group.transportHint,
      caps: capsOut,
      layout,
      layers,
      kinds: kindsByLayer[layers[0]!] ?? ["default", "keyboard"],
      special: specialByLayer[layers[0]!] ?? [],
      kindsByLayer,
      specialByLayer,
      layerLabels,
      initialLayer: driver.initialLayer ?? "base",
      keymaps,
      macros,
      macroLimits,
      macroError,
      rgb,
      rgbCatalog,
      rgbError,
      battery,
      batteryError,
      polling,
      pollingError,
      settings,
      magnetic,
      advancedKeys,
      perKeyRgb,
      lightZones,
      encoder,
      profiles,
      keyShapes: shapes.length ? { current: driver.keyShape ?? null, options: shapes } : null,
      modelChoices: choices.length ? { chosen: (info as any)?.chosenModel ?? null, options: choices } : null,
      clock: { writable: canWrite(caps, "tftClock") },
      restoreScopes: scopes,
      calibration: {
        supported: false,
        blockedReason:
          caps.calibration?.note ??
          caps.calibration?.blockedReason ??
          "Nessun driver offre la calibrazione: usa il software del produttore o la combinazione della tastiera.",
      },
      definition:
        typeof driver.useGrid === "function"
          ? { needed: !!driver.needsDefinition, loaded: !driver.needsDefinition }
          : null,
      backupAvailable: backups.has(key),
      readErrors,
      catalog: catalogOut(),
    };
  }

  /** Lo stato dopo una scrittura, senza il catalogo (non cambia mai). */
  async function fresh(key: string): Promise<Record<string, unknown>> {
    const { catalog: _catalog, ...rest } = await snapshot(key);
    return rest;
  }

  async function writeKeymap(driver: Extras, layer: LayerId, slots: Record<string, KeyAction>): Promise<void> {
    const caps: Capabilities = driver.getCapabilities();
    const { layers, kindsByLayer } = layersOf(driver);
    if (!layers.includes(layer)) fail(`Livello sconosciuto: ${layer}.`);
    requireWrite(caps, layer === "base" ? "keymap" : "fnLayer", "Mappa tasti");
    // L'app rimanda l'intera mappa del livello: si controllano solo i tasti che
    // cambiano, quelli letti dalla tastiera passano così come sono.
    const now = ((await attempt(() => driver.getKeymap(layer))).value?.slots ?? {}) as Record<string, KeyAction>;
    const known = new Set(driver.getLayout().keys.map((k) => k.slot));
    for (const [slot, action] of Object.entries(slots)) {
      const kind = (action as KeyAction | undefined)?.kind;
      if (!kind) fail(`Tasto ${slot}: azione mancante.`);
      // "default" e "raw" rimettono o conservano ciò che la tastiera aveva.
      if (kind === "default" || kind === "raw" || JSON.stringify(now[slot]) === JSON.stringify(action)) continue;
      if (!known.has(Number(slot))) fail(`Tasto ${slot}: non presente su questa tastiera.`);
      if (!kindsByLayer[layer]!.includes(kind))
        fail(`Tasto ${slot}: l'azione "${kind}" non è supportata sul livello ${layer}.`);
    }
    await driver.setKeymap({ layer, slots: slots as Record<number, KeyAction>, provenance: "device" });
  }

  async function perform(session: Session, action: string, value: any): Promise<Record<string, unknown>> {
    const { driver, key } = session;
    const caps = driver.getCapabilities();
    const keymapAfter = async (layer: LayerId) => (await attempt(() => driver.getKeymap(layer))).value ?? null;

    switch (action) {
      case "setKeymap": {
        const layer = (value?.layer ?? "base") as LayerId;
        await writeKeymap(driver, layer, value?.slots ?? {});
        return { keymap: await keymapAfter(layer) };
      }
      case "setMacros": {
        requireWrite(caps, "macros", "Macro");
        // I limiti li controlla il driver, come prima.
        await driver.setMacros((value?.macros ?? []) as Macro[]);
        return { macros: (await attempt(() => driver.getMacros())).value ?? null };
      }
      case "setRgb": {
        requireWrite(caps, "rgb", "Illuminazione");
        const config = value as RgbConfig;
        const catalog = driver.getRgbEffects();
        const ids = [...catalog.effects.map((e) => e.id), catalog.offEffect, catalog.customEffect];
        if (!ids.includes(config?.effect)) fail("Effetto di illuminazione non offerto da questa tastiera.");
        color(config.color, "Colore");
        const controls = catalog.effects.find((e) => e.id === config.effect)?.controls;
        for (const [name, range, label] of [
          ["brightness", catalog.brightness, "Luminosità"],
          ["speed", catalog.speed, "Velocità"],
        ] as const) {
          const n = config[name];
          if (controls?.[name] && !(n >= range.min && n <= range.max))
            fail(`${label}: fuori intervallo (${range.min}–${range.max}).`);
        }
        await driver.setRgbConfig(config);
        return { rgb: (await attempt(() => driver.getRgbConfig())).value ?? null };
      }
      case "setPolling": {
        const hz = Number(value);
        if (!Number.isFinite(hz) || hz <= 0) throw new InputError("Frequenza non valida.");
        requireWrite(caps, "pollingRate", "Frequenza di polling");
        await driver.setPollingRate(hz);
        return { polling: (await attempt(() => driver.getPollingRate())).value ?? null };
      }
      case "battery":
        return { battery: await driver.getBattery() };
      case "polling":
        return { polling: await driver.getPollingRate() };
      case "deviceInfo":
        return { info: await driver.getDeviceInfo() };
      case "setSetting": {
        const id = String(value?.id ?? "");
        await setSetting(driver, caps, id, value?.value);
        // Profilo e ripristino cambiano tutto: si rilegge l'intera tastiera.
        if (id === "profile" || id.startsWith("restore.")) return { snapshot: await fresh(key) };
        return {
          settings: await settingsList(driver, caps),
          polling: (await attempt(() => driver.getPollingRate())).value ?? null,
        };
      }
      case "setMagnetic":
        await setMagnetic(driver, caps, value);
        return { magnetic: await magneticState(driver, caps) };
      case "setAdvancedKeys": {
        await setAdvancedKeys(driver, caps, value);
        const { kindsByLayer } = layersOf(driver);
        return {
          advancedKeys: await advancedState(driver, caps, kindsByLayer),
          keymap: await keymapAfter("base"),
          magnetic: await magneticState(driver, caps),
        };
      }
      case "setPerKeyRgb":
        await setPerKeyRgb(driver, caps, value);
        return {
          perKeyRgb: await perKeyState(driver, caps),
          rgb: (await attempt(() => driver.getRgbConfig())).value ?? null,
        };
      case "setLightZones":
        await setLightZones(driver, caps, value);
        return { lightZones: await zonesState(driver, caps) };
      case "setEncoder":
        await setEncoder(driver, caps, value, (layer, slots) => writeKeymap(driver, layer, slots));
        return { encoder: encoderState(driver, caps), keymap: await keymapAfter(value?.layer ?? "base") };
      case "setProfile": {
        requireWrite(caps, "profiles", "Profilo");
        if (typeof driver.setProfile !== "function") fail("Il profilo si cambia dalla tastiera.");
        await driver.setProfile(int(value?.index, 0, 3, "Profilo"));
        return { snapshot: await fresh(key) };
      }
      case "restoreDefaults":
        await restore(driver, caps, String(value?.scope ?? ""));
        return { snapshot: await fresh(key) };
      case "syncClock": {
        requireWrite(caps, "tftClock", "Orologio");
        const date = value?.iso ? new Date(value.iso) : new Date();
        if (Number.isNaN(date.getTime())) fail("Data non valida.");
        await driver.syncClock(date);
        return {};
      }
      // Forma dei tasti e modello non inviano nulla alla tastiera: li ricorda l'app.
      case "setKeyShape": {
        const shapes = driver.getKeyShapes?.() ?? [];
        if (!shapes.some((s) => s.id === value?.id)) fail("Forma dei tasti non disponibile per questa tastiera.");
        await driver.setKeyShape!(value.id);
        return { snapshot: await fresh(key) };
      }
      case "chooseModel": {
        const info = await driver.getDeviceInfo();
        const id = value?.id ?? null;
        if (typeof driver.chooseModel === "function" && info.modelChoices?.length) {
          if (id !== null && !info.modelChoices.some((c) => c.id === id)) fail("Modello non in elenco.");
          await driver.chooseModel(id);
        } else if (typeof driver.confirmProfile === "function" && info.profileChoice) {
          if (info.profileChoice.id !== id) fail("Modello non in elenco.");
          driver.confirmProfile(id);
        } else fail("Questa tastiera non richiede di scegliere il modello.");
        return { snapshot: await fresh(key) };
      }
      case "setDefinition": {
        if (typeof driver.useGrid !== "function") fail("Le definizioni servono solo alle tastiere VIA.");
        if (value?.fromKeyboard) await driver.setDefinition(await driver.readVialDefinition());
        else if (typeof value?.json === "string") {
          const def = via.parseDefinition(value.json);
          if (def.vendorId !== session.group.identity.vendorId || def.productId !== session.group.identity.productId)
            fail("La definizione è di un'altra tastiera (VID/PID diversi).");
          await driver.setDefinition(def);
        } else await driver.useGrid(int(value?.rows, 1, 32, "Righe"), int(value?.cols, 1, 32, "Colonne"));
        // La definizione vale dalla connessione successiva.
        await open(key);
        return { snapshot: await fresh(key) };
      }
      case "calibrate":
        return fail("Nessun driver offre la calibrazione: non è disponibile.");
      case "backup": {
        const backup = await makeBackup(driver);
        if (!backups.has(key)) backups.set(key, backup);
        return { backup, original: backups.get(key) };
      }
      case "restore": {
        const raw = value?.backup ?? backups.get(key);
        if (!raw) fail("Nessun backup disponibile.");
        const report = await applyBackup(driver, raw, !!value?.allowOtherModel);
        const failed = report.sections.filter((s) => !["OK", "VERIFIED", "SENT_UNVERIFIED", "UNCHANGED"].includes(s.outcome));
        return { ok: failed.length === 0, ...report, snapshot: await fresh(key) };
      }
      default:
        throw new InputError(`Azione tastiera non supportata: ${action}`);
    }
  }

  async function write(argsJson: string): Promise<Record<string, unknown>> {
    const { key, action, value } = JSON.parse(argsJson) as { key: string; action: string; value?: any };
    const session = sessionOf(key);
    let backupWarning: string | undefined;
    if (WRITES.has(action) && !backups.has(key)) {
      const made = await attempt(() => makeBackup(session.driver));
      if (made.ok) backups.set(key, made.value!);
      else backupWarning = `Backup non riuscito: ${made.error}`;
    }
    try {
      const result = await perform(session, action, value);
      return { ok: true, ...result, ...(backupWarning ? { backupWarning } : {}) };
    } catch (error) {
      if (error instanceof InputError) throw error;
      const name = (error as Error)?.name;
      const reason = blockedReason(session.driver.getCapabilities(), "keymap");
      const prefix =
        name === "ReadbackMismatchError"
          ? "La tastiera non ha mantenuto la modifica"
          : name === "UnsupportedFeatureError"
            ? "Funzione non supportata da questa tastiera"
            : "Operazione non riuscita";
      // Il motivo del blocco spiega l'errore meglio del messaggio del driver.
      const extra = action === "setKeymap" && reason ? ` ${reason}` : "";
      throw new Error(`${prefix}: ${message(error)}${extra}`);
    }
  }

  return {
    async listDevices(): Promise<string> {
      return JSON.stringify(await deviceList());
    },
    async connect(key: string): Promise<string> {
      await open(key);
      return JSON.stringify(await snapshot(key));
    },
    async write(argsJson: string): Promise<string> {
      return JSON.stringify(await write(argsJson));
    },
    async disconnect(key: string): Promise<string> {
      await disconnect(key);
      return JSON.stringify({ ok: true });
    },
    async keys(): Promise<string> {
      return JSON.stringify(catalogOut());
    },
    async protocols(): Promise<string> {
      return JSON.stringify(registry.list().map((p) => ({ id: p.id, name: p.name, status: p.manifest.status })));
    },
  };
}
