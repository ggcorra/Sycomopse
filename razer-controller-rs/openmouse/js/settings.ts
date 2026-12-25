// Descrizione generica delle impostazioni scrivibili di un mouse, costruita solo
// da ciò che il driver OpenMouse dichiara: un'impostazione compare se lo stato
// letto ne riporta il valore e il driver ha il metodo per scriverla.
// License: AGPL-3.0-or-later.

import type { MouseLighting, MouseStatus } from "@openmouse/protocol/drivers/mouse-types";
import { RAZER_BUTTON_MAPPINGS, RAZER_TOGGLE_CONTROL_INFO, RAZER_TOGGLE_CONTROLS } from "@openmouse/protocol/razer";
import { EGG_BUTTON_ACTION_OPTIONS } from "@openmouse/protocol/endgame-gear-op1";
import { candidatesForDevice, createCandidateClient } from "./native-hid/brands";
import { readsX11Configuration } from "./native-hid/scan";
import { isQueuedNotProcessedError, withHidOpenLockRetrying } from "./native-hid/hid-open-lock";
import type { HidInterfaceInfo } from "./native-hid/tauri-hid-device";

export type SettingKind = "bool" | "select" | "range" | "color" | "action";
export type SettingValue = boolean | number | string | null;

export interface Setting {
  id: string;
  group: string;
  label: string;
  kind: SettingKind;
  value: SettingValue;
  options?: Array<{ value: number | string; label: string }>;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  writable: boolean;
  note?: string;
}

/** Valori che il mouse non sa rileggere, ricordati per la durata della sessione. */
export type Overlay = Record<string, SettingValue>;

interface Entry {
  spec: Setting;
  write?: (value: any) => Promise<unknown>;
  /** Il dispositivo non rimanda il valore: vale quello scritto. */
  writeOnly?: boolean;
}

const NOTE_WRITE_ONLY = "Il mouse non permette di rileggere questo valore: è mostrato l'ultimo scritto.";
const NOTE_NO_LIMITS = "Il driver non dichiara i limiti: un valore non accettato viene rifiutato.";

const MODI_LUCE: Record<string, string> = {
  Off: "Spento",
  Battery: "Batteria",
  Static: "Fisso",
  Cycling: "Ciclo colori",
  Wave: "Onda",
  Spectrum: "Spettro",
  Reactive: "Reattivo",
  "Breathing random": "Respiro casuale",
  "Breathing single": "Respiro",
  "Breathing dual": "Respiro a due colori",
  Neon: "Neon",
  "Cycling Flash": "Ciclo lampeggiante",
  "YOYO Ball": "Yo-yo",
  "Single Flash": "Lampeggio",
  "Breathing Loop": "Respiro continuo",
  "Static DPI": "Fisso (colore DPI)",
  "Breathing DPI": "Respiro (colore DPI)",
  "Single color flow": "Flusso a un colore",
  Marquee: "Marquee",
  Ring: "Anello",
  Buffer: "Buffer",
  Chase: "Inseguimento",
};

const LOD: Record<string, string> = { Low: "Bassa", Medium: "Media", High: "Alta" };

const opts = (values: readonly (number | string)[], label: (v: any) => string = String) =>
  values.map((value) => ({ value, label: label(value) }));

const isHex = (v: unknown): v is string => typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v);

export function describeSettings(status: MouseStatus, client: any, overlay: Overlay = {}): Entry[] {
  const s = status as any;
  const ui = status.ui ?? {};
  const out: Entry[] = [];
  if (!client || ui.settingsReady === false || ui.receiverOnly) return out;

  const has = (method: string) => typeof client[method] === "function";
  const call = (method: string, ...args: unknown[]) => client[method](...args);
  const ask = <T>(method: string): T | undefined => {
    try {
      return has(method) ? (call(method) as T) : undefined;
    } catch {
      return undefined;
    }
  };
  const known = (v: unknown) => v !== undefined && v !== null;

  const add = (spec: Omit<Setting, "writable"> & { writable?: boolean }, write?: Entry["write"], writeOnly = false) => {
    const writable = spec.writable ?? write !== undefined;
    if (writeOnly && overlay[spec.id] !== undefined) spec.value = overlay[spec.id];
    out.push({ spec: { ...spec, writable }, write: writable ? write : undefined, writeOnly });
  };
  const toggle = (id: string, field: string, method: string, group: string, label: string, note?: string) => {
    if (typeof s[field] !== "boolean" || !has(method)) return;
    add({ id, group, label, kind: "bool", value: s[field], note }, (v) => call(method, v));
  };
  const select = (
    id: string, value: unknown, method: string, group: string, label: string,
    options: Setting["options"], extra: Partial<Setting> = {},
  ) => {
    if (!known(value) || !options?.length || !has(method)) return;
    add({ id, group, label, kind: "select", value: value as SettingValue, options, ...extra }, (v) => call(method, v));
  };
  const range = (
    id: string, value: unknown, method: string, group: string, label: string, extra: Partial<Setting> = {},
  ) => {
    if (typeof value !== "number" || !has(method)) return;
    add({ id, group, label, kind: "range", value, ...extra }, (v) => call(method, v));
  };
  const action = (id: string, method: string, group: string, label: string, note: string) => {
    if (has(method)) add({ id, group, label, kind: "action", value: null, note }, () => call(method));
  };

  // ── DPI ──────────────────────────────────────────────────────────────────
  const editor = ui.dpiStageEditor;
  const stages = status.dpiStages;
  if (stages?.length) {
    const limits = (status as any).dpiLimits as { min: number; max: number; step: number } | undefined;
    const exact = editor?.dpiValues ?? ask<number[]>("getDpiOptions");
    if (editor && editor.countEditable !== false) {
      range("dpiStageCount", stages.length, "setDpiStageCount", "DPI", "Numero di livelli DPI", {
        min: 1, max: editor.maxStages, step: 1,
      });
    }
    select(
      "activeDpiStage", status.activeDpiStage,
      has("setNinjutsoActiveDpiStage") ? "setNinjutsoActiveDpiStage" : "setActiveDpiStage",
      "DPI", "Livello DPI attivo", stages.map((dpi, i) => ({ value: i, label: `Livello ${i + 1} (${dpi})` })),
    );
    stages.forEach((dpi, i) => {
      if (has("setDpiStageValue")) {
        const own = editor?.stageLimits?.[i];
        add(
          {
            id: `dpiStage.${i}`, group: "DPI", label: `DPI livello ${i + 1}`, kind: "range", value: dpi, unit: "DPI",
            min: own?.minDpi ?? editor?.minDpi ?? exact?.[0] ?? limits?.min,
            max: own?.maxDpi ?? editor?.maxDpi ?? exact?.[exact.length - 1] ?? ask<number>("maxDpi") ?? limits?.max,
            step: own?.stepDpi ?? editor?.stepDpi ?? limits?.step,
          },
          (v) => call("setDpiStageValue", i, v),
        );
      }
      const color = status.dpiStageColors?.[i];
      if (color && has("setDpiStageColor")) {
        add(
          { id: `dpiStageColor.${i}`, group: "DPI", label: `Colore livello ${i + 1}`, kind: "color", value: color },
          (v) => call("setDpiStageColor", i, v),
        );
      }
    });
  }

  // ── Sensore ──────────────────────────────────────────────────────────────
  // La frequenza di polling ha già i suoi campi e l'azione `write`.
  const lods = (status.supportedLiftOffDistances ?? ["Low", "Medium", "High"])
    .filter((l) => !(ui.hideLodLow && l === "Low"));
  select("liftOffDistance", status.liftOffDistance, "setLiftOffDistance", "Sensore", "Distanza di sollevamento",
    opts(lods, (l) => LOD[l]));
  const scale = status.liftOffScale;
  if (scale) {
    const mm = scale.millimetresByCode;
    select("liftOffScale", scale.value, "setLiftOffScale", "Sensore", "Altezza di sollevamento",
      Array.from({ length: scale.max - scale.min + 1 }, (_, i) => ({
        value: scale.min + i,
        label: `${(mm?.[i] ?? scale.minMillimetres
          + ((scale.maxMillimetres - scale.minMillimetres) * i) / Math.max(1, scale.max - scale.min)).toFixed(1)} mm`,
      })));
  }
  select("gamingSurfaceMode", status.gamingSurfaceMode, "setGamingSurfaceMode", "Sensore", "Modalità superficie",
    opts(["On", "Off", "Auto"], (v) => ({ On: "Attiva", Off: "Disattivata", Auto: "Automatica" } as any)[v]));
  if (!ui.hideProcessingCard) {
    if (!ui.hideMotionSync) toggle("motionSync", "motionSync", "setMotionSync", "Sensore", "Motion Sync");
    if (!ui.hideAngleSnapping) toggle("angleSnapping", "angleSnapping", "setAngleSnapping", "Sensore", "Correzione angolo (angle snapping)");
    if (!ui.hideRippleControl) toggle("rippleControl", "rippleControl", "setRippleControl", "Sensore", "Controllo ripple");
  }
  range("angleTuning", status.angleTuning, "setAngleTuning", "Sensore", "Rotazione del sensore", {
    min: ui.angleTuningRange?.min ?? -30, max: ui.angleTuningRange?.max ?? 30, step: 1, unit: "°",
  });
  if (status.sensorModeEditable !== false) {
    select("sensorMode", status.sensorMode, "setSensorMode", "Sensore", "Modalità sensore", opts(["Eco", "High", "Ultra"]));
  }
  select("sensorScanningMode", status.sensorScanningMode, "setSensorScanningMode", "Sensore", "Scansione sensore",
    opts(["HIGH", "ACCEL"]));
  select("trackingTrajectory", status.trackingTrajectory, "setTrackingTrajectory", "Sensore", "Traiettoria",
    opts(["Smooth", "Stable"], (v) => (v === "Smooth" ? "Fluida" : "Stabile")));
  toggle("motionJitterFilter", "motionJitterFilter", "setMotionJitterFilter", "Sensore", "Filtro tremolio");
  toggle("turboMode", "turboMode", "setTurboMode", "Sensore", "Turbo (massimi fotogrammi del sensore)");
  toggle("glassMode", "eggGlassMode", "setGlassMode", "Sensore", "Modalità vetro");
  toggle("dynamicSensitivity", "dynamicSensitivityEnabled", "setDynamicSensitivityEnabled", "Sensore", "Accelerazione DPI");
  select("dynamicSensitivityMode", status.dynamicSensitivityMode, "setDynamicSensitivityMode", "Sensore", "Curva di accelerazione",
    opts(["classic", "natural", "jump", "custom"], (v) =>
      ({ classic: "Classica", natural: "Naturale", jump: "A salto", custom: "Personalizzata" } as any)[v]));

  // ── Prestazioni ──────────────────────────────────────────────────────────
  toggle("performanceMode", "performanceMode", "setPerformanceMode", "Prestazioni", "Modalità prestazioni");
  toggle("hyperMode", "hyperMode", "setHyperMode", "Prestazioni", "Hyper mode");
  toggle("longRangeMode", "longRangeMode", "setLongRangeMode", "Prestazioni", "Portata estesa");
  toggle("competitiveMode", "hitscanCompetitiveMode", "setTrackingMode", "Prestazioni", "Modalità competitiva");
  select("powerMode", status.powerMode, "setPowerMode", "Prestazioni", "Profilo energetico", opts(status.powerModes ?? []));
  select("ninjutsoSystemMode", status.ninjutsoSystemMode, "setNinjutsoSystemMode", "Prestazioni", "Modalità di sistema",
    opts(status.ninjutsoSystemModes ?? []));
  select("ninjutsoOpticalEngine", status.ninjutsoOpticalEngine, "setNinjutsoOpticalEngine", "Prestazioni", "Motore ottico",
    opts(["Standard", "Burst"]));
  select("usbSpeed", status.usbSpeed, "setUsbSpeed", "Prestazioni", "Velocità USB", opts(["Full", "High"]));

  // ── Clic ─────────────────────────────────────────────────────────────────
  if (typeof status.debounceMs === "number") {
    const list = ask<number[]>("getDebounceOptions");
    const max = ask<number>("getDebounceMaxMs");
    if (list?.length) {
      select("debounce", status.debounceMs, "setDebounceTime", "Clic", "Debounce", opts(list, (v) => `${v} ms`), { unit: "ms" });
    } else if (max !== 0) {
      range("debounce", status.debounceMs, "setDebounceTime", "Clic", "Debounce", {
        unit: "ms", step: 1, ...(max ? { min: 0, max } : { note: NOTE_NO_LIMITS }),
      });
    }
  }
  toggle("slamclickFilter", "slamclickFilter", "setSlamclickFilter", "Clic", "Filtro slam click");
  toggle("ninjutsoHyperClick", "ninjutsoHyperClick", "setNinjutsoHyperClick", "Clic", "Hyper click");
  select("ninjutsoSlamClick", status.ninjutsoSlamClick, "setNinjutsoSlamClick", "Clic", "Filtro slam click",
    opts(["Low", "Medium", "High"], (l) => LOD[l]));
  for (const [id, side, label] of [["leftSpdtMode", "left", "SPDT sinistro"], ["rightSpdtMode", "right", "SPDT destro"]] as const) {
    if (s[id] && has("setSpdtMode")) {
      add({ id, group: "Clic", label, kind: "select", value: s[id], options: opts(["Off", "GX Safe", "GX Speed"]) },
        (v) => call("setSpdtMode", side, v));
    }
  }
  select("lightforceSwitchMode", status.lightforceSwitchMode, "setLightforceSwitchMode", "Clic", "Interruttori Lightforce",
    opts(["Hybrid", "Optical"], (v) => (v === "Hybrid" ? "Ibrido" : "Ottico")));
  toggle("buttonCombination", "buttonCombination", "setButtonCombination", "Clic", "Combinazioni di tasti sul mouse");

  // ── Tasti magnetici ──────────────────────────────────────────────────────
  const magnetic = status.magneticButtons;
  if (magnetic) {
    magnetic.buttons.forEach((b, i) => {
      const side = i === 0 ? "sinistro" : "destro";
      if (typeof b.triggerPoint === "number" && has("setMagneticTriggerPoint")) {
        add({ id: `magnetic.${i}.triggerPoint`, group: "Tasti magnetici", label: `Punto di attivazione ${side}`,
          kind: "range", value: b.triggerPoint, ...magnetic.triggerPointRange, step: 1 },
          (v) => call("setMagneticTriggerPoint", i, v));
      }
      if (typeof b.releasePoint === "number" && magnetic.releasePointRange && has("setMagneticReleasePoint")) {
        add({ id: `magnetic.${i}.releasePoint`, group: "Tasti magnetici", label: `Punto di rilascio ${side}`, kind: "range",
          value: b.releasePoint, ...magnetic.releasePointRange, step: 1 },
          (v) => call("setMagneticReleasePoint", i, v));
      }
      if (magnetic.rapidTriggerRange && has("setMagneticRapidTrigger") && typeof b.rapidTrigger === "number") {
        const level = b.rapidTrigger;
        const enabled = b.rapidTriggerEnabled ?? true;
        if (magnetic.rapidTriggerSwitch) {
          add({ id: `magnetic.${i}.rapidTriggerEnabled`, group: "Tasti magnetici", label: `Rapid trigger ${side}`,
            kind: "bool", value: enabled }, (v) => call("setMagneticRapidTrigger", i, v, level));
        }
        add({ id: `magnetic.${i}.rapidTrigger`, group: "Tasti magnetici", label: `Sensibilità rapid trigger ${side}`,
          kind: "range", value: level, ...magnetic.rapidTriggerRange, step: 1,
          unit: magnetic.rapidTriggerUnit === "ms" ? "ms" : undefined },
          (v) => call("setMagneticRapidTrigger", i, enabled, v));
      }
      if (magnetic.canChooseSwitchType && b.switchType && has("setMagneticSwitchTypes")) {
        add({ id: `magnetic.${i}.switchType`, group: "Tasti magnetici", label: `Tipo di interruttore ${side}`, kind: "select",
          value: b.switchType, options: [{ value: "magnetic", label: "Magnetico" }, { value: "optical", label: "Ottico" }] },
          (v) => call("setMagneticSwitchTypes", magnetic.buttons.map((other, j) => (j === i ? v : other.switchType ?? "optical"))));
      }
    });
  }

  // ── Rotellina e aptica ───────────────────────────────────────────────────
  select("wheelMode", status.wheelMode, "setWheelMode", "Rotellina", "Modalità rotellina",
    opts(["Ratchet", "Freespin"], (v) => (v === "Ratchet" ? "A scatti" : "Libera")));
  range("smartShiftThreshold", status.smartShiftThreshold, "setSmartShiftThreshold", "Rotellina", "Soglia SmartShift", {
    min: 0, max: 255, step: 1, note: "255 disattiva SmartShift.",
  });
  toggle("hiResScroll", "hiResScroll", "setHiResScroll", "Rotellina", "Scorrimento ad alta risoluzione");
  if (status.supportsInvertScroll !== false) toggle("invertScroll", "invertScroll", "setInvertScroll", "Rotellina", "Inverti scorrimento");
  if (status.supportsThumbWheelInvert !== false) {
    toggle("thumbWheelInverted", "thumbWheelInverted", "setThumbWheelInverted", "Rotellina", "Inverti rotellina laterale");
  }
  toggle("wheelAcceleration", "wheelAcceleration", "setWheelAcceleration", "Rotellina", "Accelerazione rotellina");
  select("scrollDirection", status.scrollDirection, "setScrollDirection", "Rotellina", "Direzione di scorrimento",
    opts(["Forward", "Reverse"], (v) => (v === "Forward" ? "Normale" : "Invertita")));
  select("razerScrollMode", status.razerScrollMode, "setScrollMode", "Rotellina", "Modalità HyperScroll",
    opts(["Tactile", "Free-spin", "Precision tactile"], (v) =>
      ({ Tactile: "A scatti", "Free-spin": "Libera", "Precision tactile": "A scatti di precisione" } as any)[v]));
  toggle("razerScrollAcceleration", "razerScrollAcceleration", "setScrollAcceleration", "Rotellina", "Accelerazione scorrimento");
  toggle("razerSmartReel", "razerScrollSmartReel", "setScrollSmartReel", "Rotellina", "Smart Reel");
  toggle("tournamentScroll", "hitscanTournamentScroll", "setScrollHighPerformance", "Rotellina", "Scorrimento da torneo");
  toggle("hapticEnabled", "hapticEnabled", "setHapticEnabled", "Aptica", "Feedback aptico");
  range("hapticIntensity", status.hapticIntensity, "setHapticIntensity", "Aptica", "Intensità aptica", {
    min: 0, max: 100, step: 1, unit: "%",
  });
  toggle("hapticBatterySaving", "hapticBatterySaving", "setHapticBatterySaving", "Aptica", "Risparmio batteria aptico");
  range("pointerSpeed", status.logitechPointerSpeed, "setPointerSpeed", "Sensore", "Velocità puntatore", {
    min: 0x2e, max: 0x1ff, step: 1, note: "256 = 1,0×",
  });

  // ── Energia ──────────────────────────────────────────────────────────────
  if (typeof status.sleepTimeout === "number" && !ui.hideSleepCard) {
    const list = ask<number[]>("getSleepOptions");
    if (list?.length) {
      select("sleepTimeout", status.sleepTimeout, "setSleepTimeout", "Energia", "Sospensione dopo",
        opts(list, (v) => (v >= 60 && v % 60 === 0 ? `${v / 60} min` : `${v} s`)), { unit: "s", note: ui.sleepNote });
    } else {
      range("sleepTimeout", status.sleepTimeout, "setSleepTimeout", "Energia", "Sospensione dopo", {
        unit: "s", note: ui.sleepNote ?? NOTE_NO_LIMITS,
      });
    }
  }
  range("deepSleepMinutes", status.deepSleepMinutes, "setDeepSleepTimeout", "Energia", "Sospensione profonda dopo", {
    unit: "min", note: NOTE_NO_LIMITS,
  });
  if (typeof status.lowBatteryWarning === "number") {
    const method = has("setLowPowerThreshold") ? "setLowPowerThreshold" : "setLowBatteryWarning";
    const list = ui.powerSettings?.lowBatteryWarnings ?? ask<number[]>("getLowPowerOptions");
    if (list?.length) {
      select("lowBattery", status.lowBatteryWarning, method, "Energia", "Soglia batteria scarica",
        opts(list, (v) => `${v}%`), { unit: "%" });
    } else {
      range("lowBattery", status.lowBatteryWarning, method, "Energia", "Soglia batteria scarica", {
        unit: "%", note: NOTE_NO_LIMITS,
      });
    }
  }

  // ── Illuminazione ────────────────────────────────────────────────────────
  if (has("setLighting")) {
    const zones = status.lightingZones ?? (status.lighting ? [status.lighting] : []);
    zones.forEach((zone, i) => addLighting(zone, i));
  }
  function addLighting(zone: MouseLighting, i: number) {
    // Se i LED sono del sistema (Aura Sync / Dynamic Lighting) non si scrive.
    if (zone.sync === true || !zone.modes?.length) return;
    const prefix = `lighting.${i}`;
    const current: any = { ...zone };
    const cached = !!zone.writeOnly;
    if (cached) {
      for (const key of ["mode", "color", "color2", "speed", "brightness"]) {
        const v = overlay[`${prefix}.${key}`];
        if (v !== undefined) current[key] = v;
      }
    }
    const usable = (list: readonly string[] | undefined) => zone.modes.find((m) => list?.includes(m));
    const write = (key: string, fallback: string | undefined) => (v: unknown) => {
      const next = { ...current, [key]: v };
      next.mode ??= fallback ?? (zone.modes.includes("Static") ? "Static" : zone.modes[0]);
      return call("setLighting", next);
    };
    const group = "Illuminazione";
    const note = cached ? NOTE_WRITE_ONLY : undefined;
    add({ id: `${prefix}.mode`, group, label: `${zone.zone}: effetto`, kind: "select", value: current.mode,
      options: opts(zone.modes, (m) => MODI_LUCE[m] ?? m), note }, write("mode", undefined), cached);
    if (zone.colorModes?.length) {
      add({ id: `${prefix}.color`, group, label: `${zone.zone}: colore`, kind: "color", value: current.color, note },
        write("color", usable(zone.colorModes)), cached);
    }
    if (zone.dualColorModes?.length) {
      add({ id: `${prefix}.color2`, group, label: `${zone.zone}: secondo colore`, kind: "color", value: current.color2, note },
        write("color2", usable(zone.dualColorModes)), cached);
    }
    if (zone.speeds?.length) {
      add({ id: `${prefix}.speed`, group, label: `${zone.zone}: velocità`, kind: "select", value: current.speed,
        options: opts(zone.speeds), note }, write("speed", usable(zone.reactiveModes)), cached);
    }
    if (zone.brightnessLevels?.length) {
      add({ id: `${prefix}.brightness`, group, label: `${zone.zone}: luminosità`, kind: "select",
        value: current.brightness ?? null, options: opts(zone.brightnessLevels, (v) => `${v}%`), unit: "%", note },
        write("brightness", usable(zone.brightnessModes)), cached);
    }
  }

  // Indicatore DPI (LED che mostra il livello attivo).
  const indicator = ui.dpiLighting;
  if (indicator && typeof status.dpiLedMode === "number") {
    const method = has("setDpiLighting") ? "setDpiLighting" : "setDpiLed";
    const now = { mode: status.dpiLedMode, brightness: status.dpiLedBrightness ?? indicator.brightness[0], speed: status.dpiLedSpeed ?? indicator.speed[0] };
    const field = (key: "mode" | "brightness" | "speed", label: string, options: Setting["options"]) => {
      if (!has(method) || !options?.length) return;
      add({ id: `dpiLed.${key}`, group: "Illuminazione", label, kind: "select", value: now[key], options },
        (v) => {
          const next = { ...now, [key]: v };
          return call(method, next.mode, next.brightness, next.speed);
        });
    };
    field("mode", "Indicatore DPI", opts(indicator.modes, (m) => ["Spento", "Fisso", "Respiro"][m]));
    field("brightness", "Indicatore DPI: luminosità", opts(indicator.brightness));
    field("speed", "Indicatore DPI: velocità", opts(indicator.speed));
  }
  if (typeof status.atkDongleLight === "number" || status.atkDongleLight === null) {
    if (has("setDongleLight")) {
      add({ id: "dongleLight", group: "Illuminazione", label: "LED del ricevitore", kind: "select",
        value: status.atkDongleLight ?? null, note: NOTE_WRITE_ONLY,
        options: ["Spento", "Frequenza di polling", "Batteria", "Batteria scarica"].map((label, value) => ({ value, label })) },
        (v) => call("setDongleLight", v), true);
    }
  }
  select("receiverLed", status.incottReceiverLedMode, "setReceiverLed", "Illuminazione", "LED del ricevitore",
    ["Connessione e polling", "Stato batteria", "Avviso batteria"].map((label, value) => ({ value, label })));
  toggle("dongleLed", "dongleLedEnabled", "setDongleLed", "Illuminazione", "LED del ricevitore");

  // ── Profili ──────────────────────────────────────────────────────────────
  if (status.profileCount && status.activeProfile !== null) {
    select("activeProfile", status.activeProfile, "setProfile", "Profili", "Profilo sul mouse",
      Array.from({ length: status.profileCount }, (_, i) => ({
        value: i + 1, label: status.profileNames?.[i] || `Profilo ${i + 1}`,
      })));
  }
  select("deviceMode", status.deviceMode === "Unknown" ? null : status.deviceMode, "setOnboardMode", "Profili", "Controllo",
    opts(["Onboard", "Host"], (v) => (v === "Onboard" ? "Memoria del mouse" : "Computer")));

  // ── Tasti ────────────────────────────────────────────────────────────────
  const razer = s.razerButtonMappings as Record<string, string> | undefined;
  if (razer) {
    for (const [control, value] of Object.entries(razer)) {
      const isToggle = (RAZER_TOGGLE_CONTROLS as readonly string[]).includes(control);
      const method = isToggle ? "setToggleControl" : "setButtonMapping";
      const options = isToggle
        ? opts([(RAZER_TOGGLE_CONTROL_INFO as any)[control].enabledLabel, "Disabled"])
        : opts(status.razerButtonOptions ?? RAZER_BUTTON_MAPPINGS);
      if (has(method)) {
        add({ id: `button.${control}`, group: "Tasti", label: `Tasto ${control}`, kind: "select", value, options },
          (v) => call(method, control, v));
      }
    }
  }
  if (status.buttonMappings && status.buttonOptions && has("setButtonMapping") && !razer) {
    for (const [button, value] of Object.entries(status.buttonMappings)) {
      add({ id: `button.${button}`, group: "Tasti", label: `Tasto ${button}`, kind: "select", value,
        options: opts(status.buttonOptions), writable: !status.fixedButtons?.includes(button) },
        (v) => call("setButtonMapping", button, v));
    }
  }
  const asus = status.asusButtons;
  if (asus && has("setButtonMapping")) {
    const options = [
      { value: "default", label: "Predefinito" },
      { value: "disabled", label: "Disattivato" },
      ...asus.mouseActions.map((a) => ({ value: `mouse:${a}`, label: `Mouse: ${a}` })),
      ...asus.multimediaActions.map((a) => ({ value: `multimedia:${a}`, label: `Multimedia: ${a}` })),
    ];
    for (const button of asus.buttons) {
      add({ id: `button.${button}`, group: "Tasti", label: `Tasto ${button}`, kind: "select", value: null, options,
        note: NOTE_WRITE_ONLY, writable: !asus.fixedButtons.includes(button) },
        (v: string) => {
          const [type, name] = v.split(":");
          return call("setButtonMapping", button, name ? { type, action: name } : { type });
        }, true);
    }
  }
  if (status.eggButtonMappings && has("setButtonMapping")) {
    // Scorciatoie e CPI fisso richiedono parametri che qui non ci sono.
    const simple = EGG_BUTTON_ACTION_OPTIONS.filter((o) => o.key !== "keyboard" && o.key !== "fixed-cpi");
    status.eggButtonMappings.forEach((label, i) => {
      const match = simple.find((o) => o.label === label);
      const options: Array<{ value: string; label: string }> = simple.map((o) => ({ value: o.key, label: o.label }));
      if (!match) options.push({ value: label, label });
      add({ id: `button.${i}`, group: "Tasti", label: `Tasto ${i + 1}`, kind: "select", value: match?.key ?? label, options },
        (key) => {
          if (!simple.some((o) => o.key === key)) return Promise.resolve();
          return call("setButtonMapping", i, { key });
        });
    });
  }

  // ── Ripristino ───────────────────────────────────────────────────────────
  if (status.buttonMappings || asus) {
    action("resetButtonMappings", "resetButtonMappings", "Tasti", "Ripristina i tasti", "Riporta i tasti ai valori di fabbrica.");
  }
  if (status.asusFactoryReset !== false) {
    action("factoryReset", "factoryReset", "Ripristino", "Ripristino di fabbrica",
      "Cancella tutte le impostazioni salvate sul mouse. Chiedi conferma prima.");
  }
  action("resetProfile", "resetProfile", "Ripristino", "Ripristina il profilo",
    "Cancella le impostazioni del profilo attivo. Chiedi conferma prima.");

  return out;
}

export function buildSettings(status: MouseStatus, client: any, overlay: Overlay = {}): Setting[] {
  try {
    return describeSettings(status, client, overlay).map((e) => e.spec);
  } catch (error) {
    // Un driver con uno stato inatteso non deve far fallire il collegamento.
    console.warn(`[settings] ${error instanceof Error ? error.message : String(error)}`);
    return [];
  }
}

/** Rifiuta i valori fuori da ciò che l'impostazione dichiara, prima di scrivere. */
export function validate(spec: Setting, value: unknown): SettingValue {
  const bad = () => new Error(`Valore non valido per «${spec.label}».`);
  switch (spec.kind) {
    case "bool":
      if (typeof value !== "boolean") throw bad();
      return value;
    case "color":
      if (!isHex(value)) throw bad();
      return value.toLowerCase();
    case "select":
      if (!spec.options?.some((o) => o.value === value)) throw bad();
      return value as SettingValue;
    case "range": {
      if (typeof value !== "number" || !Number.isFinite(value)) throw bad();
      if (spec.min !== undefined && value < spec.min) throw bad();
      if (spec.max !== undefined && value > spec.max) throw bad();
      return value;
    }
    case "action":
      if (value !== true) throw bad();
      return true;
  }
}

const OPEN_TIMEOUT_MS = 3000;
const STATUS_TIMEOUT_MS = 120000;
const WRITE_TIMEOUT_MS = 15000;

function withTimeout<T>(promise: Promise<T>, ms: number, label: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`${label}: nessuna risposta dal mouse.`)), ms);
    promise.then(
      (value) => { clearTimeout(timer); resolve(value); },
      (error) => { clearTimeout(timer); reject(error); },
    );
  });
}

export interface WriteResult {
  value: SettingValue;
  status: MouseStatus;
  /** Da ricordare: il mouse non lo rilegge. */
  remember: Overlay;
}

/** Apre il driver che ha risposto a `connect`, scrive e rilegge. */
export async function writeSetting(
  info: HidInterfaceInfo,
  driverName: string | undefined,
  id: string,
  requested: unknown,
  overlay: Overlay,
): Promise<WriteResult> {
  return withHidOpenLockRetrying(info.key, async () => {
    for (const candidate of candidatesForDevice(info)) {
      const client = createCandidateClient(info, candidate) as any;
      if (!client || (driverName && client.constructor.name !== driverName)) continue;
      await withTimeout(client.open(), OPEN_TIMEOUT_MS, "Apertura");
      try {
        // La lettura risolve l'indice sul ricevitore e prepara lo stato del driver.
        const read = (): Promise<MouseStatus> =>
          withTimeout(client.readStatus(readsX11Configuration(info, client) || undefined), STATUS_TIMEOUT_MS, "Lettura");
        const before = await read();
        Object.assign(before, { dpiLimits: dpiLimitsByKey.get(info.key) });
        const entry = describeSettings(before, client, overlay).find((e) => e.spec.id === id);
        if (!entry) throw new Error("Impostazione non disponibile per questo mouse.");
        if (!entry.write) throw new Error(`«${entry.spec.label}» è in sola lettura.`);
        const value = validate(entry.spec, requested);
        let returned: unknown;
        for (let attempt = 0; ; attempt++) {
          try {
            returned = await withTimeout(Promise.resolve(entry.write(value)), WRITE_TIMEOUT_MS, entry.spec.label);
            break;
          } catch (error) {
            if (attempt >= 5 || !isQueuedNotProcessedError(error)) throw error;
            await new Promise((resolve) => setTimeout(resolve, 500));
          }
        }
        if (entry.spec.kind === "action") return { value: true, status: before, remember: {} };
        let after: MouseStatus;
        try {
          after = await read();
        } catch (error) {
          const why = error instanceof Error ? error.message : String(error);
          throw new Error(`Comando inviato ma non confermato: ${why}`);
        }
        const fresh = describeSettings(after, client, {}).find((e) => e.spec.id === id);
        let actual = fresh?.spec.value;
        if (entry.writeOnly) actual = actual ?? value;
        // Scritto ma non più riportato: vale ciò che il driver ha confermato.
        if (actual === undefined || actual === null) {
          actual = typeof returned === typeof value ? (returned as SettingValue) : value;
        }
        return { value: actual, status: after, remember: entry.writeOnly ? { [id]: actual } : {} };
      } finally {
        await client.close().catch(() => undefined);
      }
    }
    throw new Error("Nessun driver per questo mouse: ripeti la ricerca.");
  });
}

/** Limiti DPI calcolati in `connect`, riusati per validare le scritture. */
export const dpiLimitsByKey = new Map<string, { min: number; max: number; step: number }>();
