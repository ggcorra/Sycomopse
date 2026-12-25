import assert from "node:assert/strict";
import { test } from "node:test";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { load } from "./harness.mjs";

const m = await load();
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");

/** Driver simulato: i setter modificano lo stato che `readStatus` rimanda. */
function driver(name, status, setters) {
  const state = { status: { batteryPercent: 50, batteryState: "Discharging", dpi: 800, pollingRateHz: 1000,
    activeProfile: null, liftOffDistance: null, firmware: [], name, ...status }, calls: [] };
  const Client = { [name]: class {
    async open() {}
    async close() {}
    async readStatus() { return structuredClone(state.status); }
  } }[name];
  for (const [method, apply] of Object.entries(setters)) {
    Client.prototype[method] = async function (...args) {
      state.calls.push([method, ...args]);
      return apply.call(this, state.status, ...args);
    };
  }
  return { Client, state };
}

async function connected(brand, { Client }) {
  m.fake.brand = brand;
  m.fake.create = () => new Client();
  await m.api.listCandidates();
  const reply = JSON.parse(await m.api.connect(m.info.key));
  return { reply, byId: Object.fromEntries(reply.settings.map((s) => [s.id, s])) };
}

const set = async (id, value) => JSON.parse(await m.api.setSetting(JSON.stringify({ key: m.info.key, id, value })));

test("Pulsar: DPI, sensore, energia; il valore è quello riletto", async () => {
  const d = driver("PulsarHidClient", {
    brand: "Pulsar", dpiStages: [400, 800, 1600], activeDpiStage: 1, motionSync: false, debounceMs: 4,
    sleepTimeout: 60, liftOffDistance: "Low",
    ui: { dpiStageEditor: { maxStages: 4, minDpi: 50, maxDpi: 26000, stepDpi: 50 } },
  }, {
    setDpiStageValue: (s, i, dpi) => (s.dpiStages[i] = Math.round(dpi / 50) * 50),
    setActiveDpiStage: (s, i) => (s.activeDpiStage = i),
    setMotionSync: (s, on) => (s.motionSync = on),
    setDebounceTime: (s, ms) => (s.debounceMs = ms),
    setSleepTimeout: (s, v) => (s.sleepTimeout = v),
    setLiftOffDistance: (s, v) => (s.liftOffDistance = v),
  });
  d.Client.prototype.getSleepOptions = () => [30, 60, 300];
  d.Client.prototype.getDebounceMaxMs = () => 15;
  const { reply, byId } = await connected("Pulsar", d);
  assert.equal(reply.status.dpi, 800);
  assert.equal(reply.client, undefined);
  assert.deepEqual(byId.sleepTimeout.options.map((o) => o.label), ["30 s", "1 min", "5 min"]);
  assert.equal(byId.debounce.max, 15);
  assert.equal(byId.angleSnapping, undefined, "senza stato né metodo non compare");
  assert.equal(await set("dpiStage.0", 420), 400);
  assert.equal(await set("motionSync", true), true);
  assert.equal(await set("activeDpiStage", 2), 2);
  assert.equal(await set("liftOffDistance", "High"), "High");
  const before = d.state.calls.length;
  await assert.rejects(set("debounce", 99), /non valido/);
  await assert.rejects(set("sleepTimeout", 45), /non valido/);
  await assert.rejects(set("motionSync", "sì"), /non valido/);
  await assert.rejects(set("inesistente", 1), /non disponibile/);
  assert.equal(d.state.calls.length, before, "i valori rifiutati non raggiungono il mouse");
});

test("Razer: illuminazione di sola scrittura ricordata, tasti", async () => {
  const zone = () => ({ zone: "Logo", modes: ["Off", "Static", "Spectrum"], mode: null, color: null, color2: null,
    colorModes: ["Static"], dualColorModes: [], reactiveModes: [], speeds: [], speed: null,
    brightness: null, brightnessLevels: [0, 50, 100], writeOnly: true });
  // Come il driver vero: la cache vive nell'istanza, non nel mouse.
  const d = driver("RazerHidClient", {
    brand: "Razer", razerButtonMappings: { mouse4: "Mouse Button 4", scrollUp: "Scroll Up" },
  }, {
    setLighting(_, next) { this.cache = next; return next; },
    setButtonMapping: (s, control, v) => (s.razerButtonMappings[control] = v),
    setToggleControl: (s, control, v) => (s.razerButtonMappings[control] = v),
  });
  d.Client.prototype.readStatus = async function () {
    return { ...structuredClone(d.state.status), lighting: this.cache ?? zone() };
  };
  const { byId } = await connected("Razer", d);
  assert.equal(byId["lighting.0.mode"].value, null);
  assert.deepEqual(byId["button.scrollUp"].options.map((o) => o.value), ["Scroll Up", "Disabled"]);
  assert.equal(await set("lighting.0.color", "#FF0000"), "#ff0000");
  assert.equal(d.state.calls.at(-1)[1].mode, "Static");
  assert.equal(await set("lighting.0.brightness", 50), 50);
  assert.equal(d.state.calls.at(-1)[1].color, "#ff0000", "il colore scritto prima non va perso");
  const reply = JSON.parse(await m.api.connect(m.info.key));
  const logo = reply.settings.find((s) => s.id === "lighting.0.color");
  assert.equal(logo.value, "#ff0000");
  assert.match(logo.note, /rileggere/);
  assert.equal(await set("button.mouse4", "Disabled"), "Disabled");
  assert.equal(await set("button.scrollUp", "Disabled"), "Disabled");
  assert.equal(d.state.calls.at(-1)[0], "setToggleControl");
});

test("Logitech: SmartShift, due zone, profilo e sola lettura dei tasti fissi", async () => {
  const zone = (name) => ({ zone: name, modes: ["Off", "Static"], mode: "Static", color: "#00ff00", color2: null,
    colorModes: ["Static"], dualColorModes: [], reactiveModes: [], speeds: [], speed: null });
  const d = driver("LogitechHidppClient", {
    brand: "Logitech", smartShiftThreshold: 20, wheelMode: "Ratchet", deviceMode: "Onboard",
    lightingZones: [zone("Logo"), zone("DPI")], profileCount: 3, activeProfile: 1,
    buttonMappings: { Back: "Back", Left: "Left Click" }, buttonOptions: ["Back", "Left Click"], fixedButtons: ["Left"],
  }, {
    setSmartShiftThreshold: (s, v) => (s.smartShiftThreshold = v),
    setWheelMode: (s, v) => (s.wheelMode = v),
    setOnboardMode: (s, v) => (s.deviceMode = v),
    setLighting: (s, next) => { s.lightingZones = s.lightingZones.map((z) => (z.zone === next.zone ? next : z)); },
    setProfile: (s, v) => (s.activeProfile = v),
    setButtonMapping: (s, b, v) => (s.buttonMappings[b] = v),
  });
  const { byId } = await connected("Logitech", d);
  assert.equal(byId["button.Left"].writable, false);
  await assert.rejects(set("button.Left", "Back"), /sola lettura/);
  assert.equal(await set("smartShiftThreshold", 255), 255);
  assert.equal(await set("lighting.1.color", "#0000ff"), "#0000ff");
  assert.equal(d.state.status.lightingZones[0].color, "#00ff00");
  assert.equal(await set("activeProfile", 3), 3);
  assert.equal(await set("deviceMode", "Host"), "Host");
});

test("tasti magnetici, azioni e driver senza configurazione", async () => {
  const d = driver("LamzuHidClient", {
    brand: "Lamzu",
    magneticButtons: {
      buttons: [0, 1].map(() => ({ switchType: "magnetic", triggerPoint: 5, rapidTrigger: 2, rapidTriggerEnabled: false })),
      triggerPointRange: { min: 1, max: 10 }, rapidTriggerRange: { min: 1, max: 5 }, rapidTriggerUnit: "level",
      rapidTriggerSwitch: true, canChooseSwitchType: true, calibration: "calibrated", liveDepth: false,
    },
  }, {
    setMagneticTriggerPoint: (s, i, v) => (s.magneticButtons.buttons[i].triggerPoint = v),
    setMagneticRapidTrigger: (s, i, on, v) => {
      Object.assign(s.magneticButtons.buttons[i], { rapidTriggerEnabled: on, rapidTrigger: v });
    },
    setMagneticSwitchTypes: (s, types) => types.forEach((t, i) => (s.magneticButtons.buttons[i].switchType = t)),
    factoryReset: () => {},
  });
  await connected("Lamzu", d);
  assert.equal(await set("magnetic.1.triggerPoint", 8), 8);
  assert.equal(await set("magnetic.0.rapidTriggerEnabled", true), true);
  assert.equal(await set("magnetic.0.switchType", "optical"), "optical");
  assert.equal(await set("factoryReset", true), true);
  assert.equal(d.state.calls.at(-1)[0], "factoryReset");

  const limited = driver("PulsarHidClient", { brand: "Pulsar", motionSync: true, ui: { settingsReady: false } },
    { setMotionSync: () => true });
  assert.deepEqual((await connected("Pulsar", limited)).reply.settings, []);
});

test("ogni metodo usato esiste davvero in un driver della libreria", async () => {
  const source = await fs.readFile(path.join(root, "js/settings.ts"), "utf8");
  const names = new Set(source.match(/(?<=")(set|reset|factory)[A-Z]\w+(?=")/g).concat("factoryReset"));
  names.delete("setSetting");
  const lib = path.join(root, "node_modules/@openmouse/protocol/dist/drivers");
  let code = "";
  for (const file of await fs.readdir(lib, { recursive: true })) {
    if (file.endsWith(".js")) code += await fs.readFile(path.join(lib, file), "utf8");
  }
  const missing = [...names].filter((n) => !new RegExp(`\\b${n}\\b\\s*(\\(|=|:)`).test(code));
  assert.deepEqual(missing, []);
});
