// Sorgente delle tastiere reali: enumera le interfacce HID tramite il host Rust
// e le trasforma in gruppi per i protocolli OpenKey.

import { invoke } from "../../openmouse/js/shims/tauri-core";
import {
  interfaceLabel,
  transportHintFromIdentity,
  type HidCollection,
  type HidDeviceGroup,
  type HidInterfaceInfo,
  type HidReportInfo,
  type HidTransport,
} from "@openkey/hid";
import type { Device, DeviceSource } from "./api";
import { message } from "./util";

interface RustHidInfo {
  key: string;
  vendorId: number;
  productId: number;
  productString: string;
  manufacturerString: string;
  collections?: unknown[];
}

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

export const rustSource: DeviceSource = {
  requireKeyboardUsage: true,
  async scan(): Promise<Device[]> {
    const raw = await invoke<RustHidInfo[]>("hid_list_interfaces", { vendorIds: [] });
    return (raw ?? []).map((info) => ({
      key: info.key,
      vendorId: info.vendorId,
      productId: info.productId,
      productName: (info.productString || info.manufacturerString || "Tastiera").trim(),
      manufacturer: (info.manufacturerString || "").trim(),
      collections: collectionsOf(info),
      group: () => groupFor(info),
    }));
  },
};
