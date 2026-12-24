// Entry del bundle QuickJS con i protocolli tastiere OpenKey
// (@openkey/keyboard-protocol, vendored in packages/). Espone un'API
// JSON-in/JSON-out a Rust: listDevices, connect, write, disconnect.
//
// Derivato da OpenKey (https://github.com/BakulBd/OpenKey), licenza MIT.

import "../../openmouse/js/globals";
import { invoke } from "../../openmouse/js/shims/tauri-core";
import { createDefaultRegistry, openDriver } from "@openkey/protocols";
import {
  interfaceLabel,
  transportHintFromIdentity,
  type HidCollection,
  type HidDeviceGroup,
  type HidInterfaceInfo,
  type HidReportInfo,
  type HidTransport,
} from "@openkey/hid";
import {
  FEATURES,
  MemoryStateStore,
  PacketLog,
  keycodeCatalog,
  type KeyboardDriver,
  type KeyAction,
  type KeyboardLayout,
  type LayerId,
  type Macro,
  type RgbConfig,
} from "@openkey/core";
import type { ProtocolRegistry } from "@openkey/protocols";

interface RustHidInfo {
  key: string;
  vendorId: number;
  productId: number;
  productString: string;
  manufacturerString: string;
  collections?: unknown[];
}

interface Session {
  key: string;
  group: HidDeviceGroup;
  driver: KeyboardDriver;
  protocol: string;
  protocolName: string;
  manifest: unknown;
}

const registry: ProtocolRegistry = createDefaultRegistry();
const sessions = new Map<string, Session>();
const lastInfo = new Map<string, RustHidInfo>();

// Protocolli per mouse: i mouse sono gestiti da OpenMouse.
const MOUSE_PROTOCOLS = new Set(["yjx-mouse", "aj179-mouse"]);

function reportList(list: unknown): HidReportInfo[] {
  if (!Array.isArray(list)) return [];
  return list.map((raw) => {
    const r = raw as { reportId?: number; items?: { reportSize?: number; reportCount?: number }[] };
    const bits = (r.items ?? []).reduce(
      (total, item) => total + (item.reportSize ?? 0) * (item.reportCount ?? 0),
      0,
    );
    return { reportId: r.reportId ?? 0, size: Math.ceil(bits / 8) };
  });
}

function collection(raw: any): HidCollection {
  const out: HidCollection = {
    usagePage: raw.usagePage ?? 0,
    usage: raw.usage ?? 0,
    inputReports: reportList(raw.inputReports),
    outputReports: reportList(raw.outputReports),
    featureReports: reportList(raw.featureReports),
  };
  const children = flattenChildren(raw.children);
  if (children.length) out.children = children;
  return out;
}

function flattenChildren(list: unknown): HidCollection[] {
  if (!Array.isArray(list)) return [];
  return list.flatMap((raw: any) => {
    const own = collection(raw);
    return [own, ...(own.children ?? [])];
  });
}

function collectionsOf(raw: RustHidInfo): HidCollection[] {
  return (raw.collections ?? []).map((c) => collection(c));
}

function hasKeyboardUsage(cols: HidCollection[]): boolean {
  const check = (c: HidCollection): boolean =>
    (c.usagePage === 0x01 && (c.usage === 0x06 || c.usage === 0x07)) ||
    (c.children ?? []).some(check);
  return cols.some(check);
}

// ---------------------------------------------------------------------------
// Trasporto HID: usa i comandi `hid_*` del host Rust (openmouse-hid).
// ---------------------------------------------------------------------------

interface InputQueue {
  items: Uint8Array[];
  waiters: { resolve: (value: Uint8Array | null) => void; timer: ReturnType<typeof setTimeout> }[];
}

const queues = new Map<string, InputQueue>();

function queueFor(key: string): InputQueue {
  let queue = queues.get(key);
  if (!queue) {
    queue = { items: [], waiters: [] };
    queues.set(key, queue);
  }
  return queue;
}

function pushInput(key: string, data: number[]): void {
  const queue = queueFor(key);
  const bytes = Uint8Array.from(data ?? []);
  const waiter = queue.waiters.shift();
  if (waiter) {
    clearTimeout(waiter.timer);
    waiter.resolve(bytes);
    return;
  }
  queue.items.push(bytes);
  if (queue.items.length > 256) queue.items.shift();
}

function nextInput(key: string, timeoutMs: number): Promise<Uint8Array | null> {
  const queue = queueFor(key);
  const item = queue.items.shift();
  if (item) return Promise.resolve(item);
  return new Promise((resolve) => {
    const entry = {
      resolve,
      timer: setTimeout(() => {
        const index = queue.waiters.indexOf(entry);
        if (index >= 0) queue.waiters.splice(index, 1);
        resolve(null);
      }, Math.max(1, timeoutMs)),
    };
    queue.waiters.push(entry);
  });
}

function clearInput(key: string): void {
  const queue = queueFor(key);
  queue.items.length = 0;
}

function cancelInput(key: string): void {
  const queue = queueFor(key);
  queue.items.length = 0;
  for (const waiter of queue.waiters.splice(0)) {
    clearTimeout(waiter.timer);
    waiter.resolve(null);
  }
}

// Inoltra i report di input al listener del mouse (bundle OpenMouse) senza
// perdere il suo dispatch.
const previousDispatch = (globalThis as any).__dispatch;
(globalThis as any).__dispatch = (event: string, payloadJson: string) => {
  if (event === "hid-input-report") {
    try {
      const payload = JSON.parse(payloadJson) as { key: string; data: number[] };
      pushInput(payload.key, payload.data);
    } catch {
      // ignora payload non validi
    }
  }
  if (typeof previousDispatch === "function") previousDispatch(event, payloadJson);
};

class OkTransport implements HidTransport {
  readonly info: HidInterfaceInfo;
  readonly label: string;
  opened = false;

  constructor(
    private readonly raw: RustHidInfo,
    info: HidInterfaceInfo,
  ) {
    this.info = info;
    this.label = interfaceLabel(info);
  }

  async open(): Promise<void> {
    if (this.opened) return;
    await invoke("hid_open", { vendorId: this.raw.vendorId, productId: this.raw.productId });
    this.opened = true;
  }

  async close(): Promise<void> {
    if (!this.opened) return;
    this.opened = false;
    cancelInput(this.raw.key);
    await invoke("hid_close", { vendorId: this.raw.vendorId, productId: this.raw.productId }).catch(
      () => undefined,
    );
  }

  async sendOutputReport(reportId: number, data: Uint8Array): Promise<void> {
    try {
      await invoke("hid_send_report", {
        vendorId: this.raw.vendorId,
        productId: this.raw.productId,
        reportId,
        data: Array.from(data),
      });
    } catch (error) {
      throw new Error(`Invio report fallito su ${this.label}: ${message(error)}`);
    }
  }

  async sendFeatureReport(reportId: number, data: Uint8Array): Promise<void> {
    try {
      await invoke("hid_send_feature_report", {
        vendorId: this.raw.vendorId,
        productId: this.raw.productId,
        reportId,
        data: Array.from(data),
      });
    } catch (error) {
      throw new Error(`Invio feature report fallito su ${this.label}: ${message(error)}`);
    }
  }

  async receiveFeatureReport(reportId: number, length: number): Promise<Uint8Array> {
    try {
      const bytes = await invoke<number[]>("hid_get_feature_report", {
        vendorId: this.raw.vendorId,
        productId: this.raw.productId,
        reportId,
        length: Math.max(length, 64),
      });
      return Uint8Array.from(bytes ?? []);
    } catch (error) {
      throw new Error(`Lettura feature report fallita su ${this.label}: ${message(error)}`);
    }
  }

  readInputReport(timeoutMs: number): Promise<Uint8Array | null> {
    return nextInput(this.raw.key, timeoutMs);
  }

  drainInput(): void {
    clearInput(this.raw.key);
  }
}

function groupFor(raw: RustHidInfo): HidDeviceGroup {
  const cols = collectionsOf(raw);
  const info: HidInterfaceInfo = { collections: cols, sizesKnown: true };
  const productName =
    (raw.productString || raw.manufacturerString || `Tastiera ${raw.key}`).trim() ||
    `Tastiera ${raw.key}`;
  return {
    key: raw.key,
    identity: {
      vendorId: raw.vendorId,
      productId: raw.productId,
      productName,
      ...(raw.manufacturerString ? { manufacturer: raw.manufacturerString } : {}),
    },
    interfaces: [info],
    backend: "webhid",
    transportHint: transportHintFromIdentity(raw.vendorId, raw.productId, productName, [info]),
    async openInterface(iface: HidInterfaceInfo): Promise<HidTransport> {
      if (iface !== info) throw new Error("Interfaccia sconosciuta per questo dispositivo.");
      const transport = new OkTransport(raw, info);
      await transport.open();
      return transport;
    },
  };
}

function message(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

async function scan(): Promise<RustHidInfo[]> {
  const raw = await invoke<RustHidInfo[]>("hid_list_interfaces", { vendorIds: [] });
  lastInfo.clear();
  for (const info of raw ?? []) lastInfo.set(info.key, info);
  return raw ?? [];
}

async function deviceList(): Promise<unknown[]> {
  const raw = await scan();
  const out: unknown[] = [];
  for (const info of raw) {
    const cols = collectionsOf(info);
    if (!hasKeyboardUsage(cols)) continue; // niente cuffie, mouse, altoparlanti
    const group = groupFor(info);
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
      key: info.key,
      vendorId: info.vendorId,
      productId: info.productId,
      productName: (info.productString || info.manufacturerString || "Tastiera").trim(),
      manufacturer: (info.manufacturerString || "").trim(),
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

async function snapshot(key: string): Promise<Record<string, unknown>> {
  const session = sessions.get(key);
  if (!session) throw new Error("Tastiera non connessa.");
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

  let info: unknown = null;
  try {
    info = await driver.getDeviceInfo();
  } catch {
    // il nome resta quello USB
  }

  let layout: KeyboardLayout | null = null;
  try {
    layout = driver.getLayout();
  } catch {
    layout = null;
  }

  let layers: LayerId[] = ["base"];
  try {
    layers = [...driver.getLayerIds()];
  } catch {
    layers = ["base"];
  }

  let kinds: string[] = ["default", "keyboard"];
  try {
    kinds = [...driver.getKeyActionKinds(layers[0])];
  } catch {
    // default
  }

  let special: unknown[] = [];
  try {
    special = [...driver.getSpecialActions(layers[0])];
  } catch {
    special = [];
  }

  const keymaps: Record<string, unknown> = {};
  for (const layer of layers) {
    const km = await attempt(() => driver.getKeymap(layer));
    if (km.ok && km.value) keymaps[layer] = km.value;
  }

  let macroLimits: unknown = null;
  let macros: unknown = null;
  let macroError: string | null = null;
  const macroCap = caps.macros;
  if (macroCap && (macroCap.read !== "none" || macroCap.write)) {
    try {
      macroLimits = driver.getMacroLimits();
    } catch {
      macroLimits = null;
    }
    const read = await attempt(() => driver.getMacros());
    if (read.ok) macros = read.value;
    else macroError = read.error ?? null;
  }

  let rgbCatalog: unknown = null;
  let rgb: RgbConfig | null = null;
  let rgbError: string | null = null;
  try {
    rgbCatalog = driver.getRgbEffects();
  } catch {
    rgbCatalog = null;
  }
  const rgbCap = caps.rgb;
  if (rgbCap && rgbCap.read !== "none") {
    const read = await attempt(() => driver.getRgbConfig());
    if (read.ok) rgb = read.value ?? null;
    else rgbError = read.error ?? null;
  }

  let battery: unknown = null;
  let batteryError: string | null = null;
  const batteryCap = caps.battery;
  if (batteryCap && batteryCap.read !== "none") {
    const read = await attempt(() => driver.getBattery());
    if (read.ok) battery = read.value ?? null;
    else batteryError = read.error ?? null;
  }

  let polling: number | null = null;
  let pollingError: string | null = null;
  const pollingCap = caps.pollingRate;
  if (pollingCap && pollingCap.read !== "none") {
    const read = await attempt(() => driver.getPollingRate());
    if (read.ok) polling = read.value ?? null;
    else pollingError = read.error ?? null;
  }

  return {
    key,
    connected: true,
    protocol: { id: session.protocol, name: session.protocolName, manifest: session.manifest },
    info,
    transport: (info as { transport?: string } | null)?.transport ?? session.group.transportHint,
    caps: capsOut,
    layout,
    layers,
    kinds,
    special,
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
    catalog: keycodeCatalog().map((entry) => ({
      id: entry.id,
      name: entry.name,
      group: entry.group,
      action: entry.action,
      aliases: entry.aliases,
    })),
  };
}

async function attempt<T>(
  work: () => Promise<T>,
): Promise<{ ok: boolean; value?: T; error?: string }> {
  try {
    return { ok: true, value: await work() };
  } catch (error) {
    return { ok: false, error: message(error) };
  }
}

async function connect(key: string): Promise<Record<string, unknown>> {
  let info = lastInfo.get(key);
  if (!info) {
    const raw = await scan();
    info = raw.find((entry) => entry.key === key);
  }
  if (!info) throw new Error("Tastiera non trovata. Ricontrolla il collegamento.");
  await disconnect(key);
  const group = groupFor(info);
  const log = new PacketLog();
  const first = await registry.detect(group, { level: "descriptor", log });
  const applicable = first.candidates
    .filter((c) => c.match.applicable && !MOUSE_PROTOCOLS.has(c.protocol.id))
    .map((c) => c.protocol.id);
  if (applicable.length === 0) {
    throw new Error("Questa tastiera non usa un protocollo tastiera supportato.");
  }
  const detection = await registry.detect(group, { level: "handshake", log, consent: applicable });
  const selected = detection.selected;
  if (!selected || !selected.identification || selected.identification !== "identified") {
    const notes = detection.notes?.length ? ` ${detection.notes[detection.notes.length - 1]}` : "";
    throw new Error(`Protocollo non confermato dalla tastiera.${notes}`);
  }
  if (MOUSE_PROTOCOLS.has(selected.protocolId)) {
    throw new Error("Questo dispositivo è un mouse: usalo dalla scheda mouse.");
  }
  const def = registry.get(selected.protocolId);
  if (!def) throw new Error("Protocollo tastiera non trovato nel registro.");
  const opened = await openDriver(group, detection, {
    registry,
    log,
    store: new MemoryStateStore(),
    consent: applicable,
    allowExperimental: true,
  });
  sessions.set(key, {
    key,
    group,
    driver: opened.driver,
    protocol: selected.protocolId,
    protocolName: def.name,
    manifest: def.manifest,
  });
  return snapshot(key);
}

async function write(argsJson: string): Promise<Record<string, unknown>> {
  const { key, action, value } = JSON.parse(argsJson) as {
    key: string;
    action: string;
    value?: any;
  };
  const session = sessions.get(key);
  if (!session) throw new Error("Tastiera non connessa.");
  const driver = session.driver;

  if (action === "setKeymap") {
    const payload = value as { layer: LayerId; slots: Record<string, KeyAction> };
    await driver.setKeymap({
      layer: payload.layer ?? "base",
      slots: payload.slots ?? {},
      provenance: "device",
    });
  } else if (action === "setMacros") {
    const macros = (value as { macros: Macro[] }).macros ?? [];
    await driver.setMacros(macros);
  } else if (action === "setRgb") {
    await driver.setRgbConfig(value as RgbConfig);
  } else if (action === "setPolling") {
    const hz = Number(value);
    if (!Number.isFinite(hz) || hz <= 0) throw new Error("Frequenza non valida.");
    await driver.setPollingRate(hz);
  } else if (action === "battery") {
    const battery = await driver.getBattery();
    return { ok: true, battery };
  } else if (action === "polling") {
    const polling = await driver.getPollingRate();
    return { ok: true, polling };
  } else if (action === "deviceInfo") {
    const info = await driver.getDeviceInfo();
    return { ok: true, info };
  } else {
    throw new Error(`Azione tastiera non supportata: ${action}`);
  }
  return { ok: true };
}

(globalThis as any).__okapi = {
  async listDevices(): Promise<string> {
    return JSON.stringify(await deviceList());
  },
  async connect(key: string): Promise<string> {
    return JSON.stringify(await connect(key));
  },
  async write(argsJson: string): Promise<string> {
    return JSON.stringify(await write(argsJson));
  },
  async disconnect(key: string): Promise<string> {
    await disconnect(key);
    return JSON.stringify({ ok: true });
  },
  async keys(): Promise<string> {
    return JSON.stringify(
      keycodeCatalog().map((entry) => ({
        id: entry.id,
        name: entry.name,
        group: entry.group,
        action: entry.action,
        aliases: entry.aliases,
      })),
    );
  },
  async protocols(): Promise<string> {
    return JSON.stringify(registry.list().map((p) => ({ id: p.id, name: p.name, status: p.manifest.status })));
  },
};
