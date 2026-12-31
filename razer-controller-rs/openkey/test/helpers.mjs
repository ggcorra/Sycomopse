// Carica dist/bundle-sim.js (IIFE che definisce globalThis.__okapi) e offre
// chiamate comode con JSON come lo farebbe Rust.

import { readFileSync } from "node:fs";

(0, eval)(readFileSync(new URL("../dist/bundle-sim.js", import.meta.url), "utf8"));
const api = globalThis.__okapi;

export const BOARDS = JSON.parse(await api.listDevices()).map((d) => d.key);
export const listDevices = async () => JSON.parse(await api.listDevices());
export const connect = async (key) => JSON.parse(await api.connect(key));
export const write = async (key, action, value) => JSON.parse(await api.write(JSON.stringify({ key, action, value })));
export const disconnect = async (key) => api.disconnect(key);
/** Riconnessione: un driver nuovo rilegge tutto dal simulatore. */
export const reconnect = async (key) => {
  await disconnect(key);
  return connect(key);
};
export const sim = (key) => api.sim(key);
/** Pacchetti inviati al simulatore (per le scritture che non si rileggono). */
export const sent = (key) => api.sim(key).device.traffic.filter((t) => t.op !== "feature-get").length;
