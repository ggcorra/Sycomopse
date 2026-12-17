// Entry for the QuickJS bundle embedded in the Rust app.
// Derived from OpenMouse Desktop (gpui/js/entry.ts) and @openmouse/protocol.
// Copyright the OpenMouse Project. License: AGPL-3.0-or-later.
//
// Exposes a small JSON-in/JSON-out API to Rust:
//   listCandidates, connect, connectBattery, deviceImage, write (dpi/pollingRate).

import "./globals";
import { connectToInterface, listCandidateInterfaces, type CandidateInterface } from "./native-hid/scan";
import { deviceImageCandidates } from "./native-hid/device-images";
import * as genericWrite from "./native-hid/write";
import { deviceCapabilities, dpiBounds } from "./native-hid/write";
import * as logitechWrite from "./native-hid/logitech-actions";
import { razerSessionScope, syncRazerSessions } from "./razer-session";

let lastList = new Map<string, CandidateInterface>();
const lastStatus = new Map<string, any>();
const lastBrand = new Map<string, string>();

async function resolveCandidate(key: string): Promise<CandidateInterface> {
  const cached = lastList.get(key);
  if (cached) return cached;
  await (globalThis as any).__api.listCandidates();
  const refreshed = lastList.get(key);
  if (refreshed) return refreshed;
  throw new Error(`Interfaccia ${key} non trovata: ripeti la ricerca.`);
}

async function connect(argsJson: string, batteryOnly: boolean): Promise<string> {
  const candidate = await resolveCandidate(argsJson);
  const device = await connectToInterface(
    candidate.info,
    batteryOnly ? { configuration: false } : undefined,
  );
  const caps = deviceCapabilities(candidate.info);
  const brand = device.brand;
  const razer = brand === "Razer";
  const attackShark = brand === "Attack Shark";
  const bounds = dpiBounds(device.status, caps, {
    min: attackShark ? 50 : razer ? 100 : 100,
    max: attackShark ? 22000 : razer ? 8500 : 30000,
    step: attackShark ? 50 : razer ? 100 : 50,
  });
  Object.assign(device.status, { dpiLimits: bounds, driverName: device.driver });
  lastStatus.set(argsJson, device.status);
  lastBrand.set(argsJson, brand);
  return JSON.stringify(device);
}

(globalThis as any).__api = {
  /** Every connected HID interface at least one OpenMouse driver claims. */
  async listCandidates(): Promise<string> {
    const candidates = await listCandidateInterfaces();
    lastList = new Map(candidates.map((candidate) => [candidate.info.key, candidate]));
    syncRazerSessions(
      candidates.map((candidate) =>
        razerSessionScope(candidate.info.key, candidate.info.connectionToken),
      ),
    );
    return JSON.stringify(candidates);
  },

  /** Product photo candidates for a device, best first. */
  async deviceImage(argsJson: string): Promise<string> {
    const [key, name] = JSON.parse(argsJson) as [string, string];
    const candidates = deviceImageCandidates(key, name);
    const primary = candidates[0];
    return JSON.stringify({
      filename: primary.filename,
      url: primary.url,
      fallbacks: candidates.slice(1),
    });
  },

  /** Opens one listed interface, finds the driver that answers and reads it once. */
  async connect(key: string): Promise<string> {
    return connect(key, false);
  },

  /** Same status read with the background battery-poll shortcut. */
  async connectBattery(key: string): Promise<string> {
    return connect(key, true);
  },

  /** Writes DPI or polling rate and resolves to the value the mouse applied. */
  async write(argsJson: string): Promise<string> {
    const { key, action, value } = JSON.parse(argsJson) as {
      key: string;
      brand?: string;
      action: string;
      value: any;
    };
    const candidate = await resolveCandidate(key);
    const brand = lastBrand.get(key) ?? candidate.brands[0] ?? "";
    const writer = brand === "Logitech" ? logitechWrite : genericWrite;
    const status = lastStatus.get(key);
    if (action === "dpi") {
      const dpi = Math.round(Number(value));
      const applied = await writer.setDpi(candidate.info, dpi);
      const confirmed = typeof applied === "number" ? applied : dpi;
      if (status) status.dpi = confirmed;
      return JSON.stringify(confirmed);
    }
    if (action === "pollingRate") {
      const rate = Number(value);
      const applied = await writer.setPollingRate(candidate.info, rate);
      const confirmed = typeof applied === "number" ? applied : rate;
      if (status) status.pollingRateHz = confirmed;
      return JSON.stringify(confirmed);
    }
    if (action === "analogButton") {
      if (brand !== "Logitech") throw new Error("Questo mouse non supporta i tasti magnetici Logitech.");
      const payload = value as {
        button: number;
        tuning: logitechWrite.AnalogButtonTuning;
        buttons: logitechWrite.AnalogButtonTuning[];
      };
      const buttons = payload.buttons.map((button, index) => ({ button: index, ...button }));
      const applied = await logitechWrite.setAnalogButtonTuning(
        candidate.info,
        payload.button,
        payload.tuning,
        buttons,
      );
      const tuningState = status?.analogButtonTuning;
      if (tuningState && Array.isArray(tuningState.buttons) && tuningState.buttons[payload.button]) {
        tuningState.buttons[payload.button] = applied;
      }
      return JSON.stringify(applied);
    }
    if (action === "clickMode") {
      const payload = value as {
        left: number;
        right: number;
        releaseL: number;
        releaseR: number;
        intentL?: number | null;
        intentR?: number | null;
      };
      const hasIntent = payload.intentL != null && payload.intentR != null;
      await genericWrite.setClickMode(
        candidate.info,
        payload.left,
        payload.right,
        payload.releaseL,
        payload.releaseR,
        hasIntent ? payload.intentL! : undefined,
        hasIntent ? payload.intentR! : undefined,
      );
      if (status) {
        status.finalmouseClickModeL = payload.left;
        status.finalmouseClickModeR = payload.right;
        status.finalmouseClickReleaseL = payload.releaseL;
        status.finalmouseClickReleaseR = payload.releaseR;
        if (hasIntent) {
          status.finalmouseClickIntentL = payload.intentL;
          status.finalmouseClickIntentR = payload.intentR;
        }
      }
      return JSON.stringify(payload);
    }
    if (action === "tmrActuation") {
      const payload = value as { leftMm: number; rightMm: number; rtL: number; rtR: number };
      await genericWrite.setTmrActuation(
        candidate.info,
        payload.leftMm,
        payload.rightMm,
        payload.rtL,
        payload.rtR,
      );
      if (status) {
        status.finalmouseTmrThrL = Math.round(payload.leftMm * 100);
        status.finalmouseTmrThrR = Math.round(payload.rightMm * 100);
        status.finalmouseTmrHystL = payload.rtL;
        status.finalmouseTmrHystR = payload.rtR;
      }
      return JSON.stringify(payload);
    }
    throw new Error(`Azione non supportata: ${action}`);
  },
};
