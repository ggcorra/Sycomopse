// Bundle di prova (dist/bundle-sim.js): stessa API di entry.ts, ma le tastiere
// sono i simulatori di OpenKey. Non entra nel bundle dell'app.

import "./sim-globals";
import "./gunzip";
import { loadRoyuanBoard, royuanName, RoyuanSimulator } from "../packages/protocols/src/families/royuan/index";
import {
  byTech,
  byTechV3,
  drunkDeer,
  hmk,
  hubAa55,
  madlions,
  sonixAa55,
  sonixFeature,
  sparkLink,
  via,
  winbond,
} from "@openkey/protocols";
import { VIA_PROFILES } from "@openkey/devices/catalog";
import { createApi, type Device, type DeviceSource } from "./api";

type Build = () => Promise<any> | any;

async function royuan(id: number, productId: number) {
  const board = (await loadRoyuanBoard(id))!;
  return RoyuanSimulator.of(board, { vendorId: 0x3151, productId, productName: royuanName(board) });
}

const BOARDS: Record<string, Build> = {
  "drunkdeer-a75": () => new drunkDeer.DrunkDeerSimulator(),
  "madlions-mad68": () => new madlions.MadlionsSimulator(),
  hmk: () => new hmk.HmkSimulator(),
  "royuan-fun60": () => royuan(2305, 0x502f),
  "royuan-x68he": () => royuan(2270, 0x502d),
  "royuan-rt100": () => royuan(1379, 0x4015),
  "sparklink-rk-c87": () => new sparkLink.SparkLinkSimulator(),
  "bytech3-cool68": () => new byTechV3.ByTechV3Simulator(),
  "winbond-ak820-max-he": () => new winbond.WinbondSimulator(winbond.NACODEX_IDENTITY),
  "winbond-mk870": () => new winbond.WinbondSimulator(),
  // Senza definizione: l'app deve prima chiederne una (setDefinition).
  "via-senza-definizione": () => new via.ViaSimulator({ encoders: 1 }),
  "via-qmk": () => via.ViaSimulator.forProfile(VIA_PROFILES.find((v) => !v.magnetic)!),
  vial: () =>
    new via.ViaSimulator({
      identity: { vendorId: 0xfeed, productId: 0x6061, productName: "OpenKey Vial demo 60%" },
      vial: {
        definition: via.VIAL_DEMO_DEFINITION,
        settings: { 7: [2, 200], 21: [4, 0], 3: [1, 0], 4: [2, 175], 2: [2, 50] },
        tapDance: 4,
        combos: 4,
        keyOverrides: 2,
      },
      encoders: 1,
      custom: via.VIAL_DEMO_CUSTOM(),
    }),
  "keychron-he": () => {
    const p = VIA_PROFILES.find((v) => v.magnetic && /keychron/i.test(v.name) && v.name.includes("Q1"))
      ?? VIA_PROFILES.find((v) => v.magnetic)!;
    return new via.ViaSimulator({
      identity: { vendorId: p.vendorId, productId: p.productId, productName: p.name },
      he: { profile: 0, defaultLayer: 0 },
      rows: p.rows,
      cols: p.cols,
      layers: p.layers.length,
    });
  },
  "sonix-ak680-he": () =>
    new sonixAa55.SonixAa55Simulator(
      { vendorId: 0x0c45, productId: 0x80b4, productName: "AJAZZ AK680 MAX" },
      { major: 1, minor: 9 },
      { hallEffect: true, rtPrecision: 1 },
    ),
  "sonix-ak980": () =>
    new sonixAa55.SonixAa55Simulator(
      { vendorId: 0x0c45, productId: 0x8803, productName: "AJAZZ AK980 V2 PRO" },
      { major: 1, minor: 9 },
      { frameVersion: 1 },
    ),
  "sonix-ak820": () => new sonixFeature.SonixFeatureSimulator(),
  // AULA F75: stesso firmware per ANSI e ISO, quindi la forma dei tasti si sceglie.
  "bytech-f75": async () => {
    const [keys] = await byTech.aulaTables(["f75-fn59"]);
    return new byTech.ByTechSimulator({
      modelCode: Uint8Array.from([0x03, 0, 0, 0, 0, 0xcd]),
      page: byTech.F75_PAGE,
      aula: keys!,
    });
  },
  // Nome USB generico: l'utente può indicare il modello.
  "sonix-generica": () =>
    new sonixFeature.SonixFeatureSimulator({ vendorId: 0x0c45, productId: 0x8009, productName: "USB KEYBOARD" }),
  "hub-f87s": () => new hubAa55.HubSimulator(),
};

const sims = new Map<string, any>();

async function simulator(key: string): Promise<any> {
  let sim = sims.get(key);
  if (!sim) {
    sim = await BOARDS[key]!();
    sims.set(key, sim);
  }
  return sim;
}

const simSource: DeviceSource = {
  requireKeyboardUsage: false,
  async scan(): Promise<Device[]> {
    const out: Device[] = [];
    for (const key of Object.keys(BOARDS)) {
      const sim = await simulator(key);
      const group = sim.device.group();
      out.push({
        key,
        vendorId: group.identity.vendorId,
        productId: group.identity.productId,
        productName: group.identity.productName,
        manufacturer: group.identity.manufacturer ?? "",
        collections: [],
        group: () => ({ ...sim.device.group(), key }),
      });
    }
    return out;
  },
};

// `sim` serve ai test per guardare lo stato interno del simulatore.
(globalThis as any).__okapi = Object.assign(createApi(simSource), { sim: (key: string) => sims.get(key) });
