// Prove sull'API con le tastiere simulate. Ogni scrittura viene verificata
// dopo una riconnessione, cioè con un driver nuovo che rilegge dal simulatore.

import test from "node:test";
import assert from "node:assert/strict";
import { BOARDS, connect, reconnect, sent, sim, write } from "./helpers.mjs";

// Le tastiere VIA/Vial senza layout ricevono prima la definizione.
for (const [board, value] of [["via-senza-definizione", { rows: 5, cols: 15 }], ["vial", { fromKeyboard: true }]]) {
  test(`${board}: definizione`, async () => {
    assert.equal((await connect(board)).definition.needed, true);
    const reply = await write(board, "setDefinition", value);
    assert.equal(reply.snapshot.definition.needed, false);
    assert.ok(reply.snapshot.layout.keys.length > 0);
    assert.ok((await reconnect(board)).layout.keys.length > 0);
  });
}

const clone = (v) => JSON.parse(JSON.stringify(v));
const act = (action) => {
  const { label: _label, ...rest } = action ?? {};
  return rest;
};
const remappable = (s, layer) =>
  s.layout.keys.filter((k) => k.slot >= 0 && !(layer !== "base" && k.fnLocked) && k.label !== "↺" && k.label !== "↻");

const close = (a, b, tolerance, what) =>
  assert.ok(Math.abs(a - b) <= tolerance + 1e-9, `${what}: atteso ${b}, letto ${a} (tolleranza ${tolerance})`);

/** Un valore valido diverso da quello attuale. */
function other(s) {
  if (s.kind === "bool") return !s.value;
  if (s.kind === "select") return (s.options.find((o) => o.value !== s.value) ?? s.options[0]).value;
  if (s.kind === "color") return s.value === "#00ffff" ? "#ff0000" : "#00ffff";
  const mid = s.step === 1 ? Math.floor((s.min + s.max) / 2) : Math.round(((s.min + s.max) / 2) * 100) / 100;
  return mid === s.value ? s.min : mid;
}

for (const board of BOARDS) {
  test(`${board}: fotografia coerente`, async () => {
    const s = await connect(board);
    assert.deepEqual(clone(s), s);
    assert.deepEqual(s.readErrors, {});
    assert.equal(s.macroError, null);
    assert.equal(s.rgbError, null);
    for (const layer of s.layers) {
      assert.ok(Array.isArray(s.kindsByLayer[layer]));
      assert.ok(Array.isArray(s.specialByLayer[layer]));
      assert.ok(s.layerLabels[layer]);
    }
    assert.equal(new Set(s.settings.map((x) => x.id)).size, s.settings.length, "id duplicati");
    for (const x of s.settings) {
      assert.ok(["bool", "select", "range", "color", "action"].includes(x.kind), x.id);
      if (x.kind === "select" && x.value !== null)
        assert.ok(x.options.some((o) => o.value === x.value), `${x.id}: ${x.value} non è tra le opzioni`);
    }
    if (s.magnetic) {
      assert.ok(!s.magnetic.error, s.magnetic.error);
      const slots = new Set(s.layout.keys.map((k) => String(k.slot)));
      assert.ok(Object.keys(s.magnetic.slots).length > 0, "nessun tasto magnetico");
      for (const [slot, m] of Object.entries(s.magnetic.slots)) {
        assert.ok(slots.has(slot), `slot ${slot} fuori dal layout`);
        assert.ok(m.actuationMm >= 0);
      }
    }
    for (const part of [s.perKeyRgb, s.lightZones, s.advancedKeys?.vial]) assert.ok(!part?.error, part?.error);
  });

  test(`${board}: rimappa un tasto su ogni livello`, async (t) => {
    const s = await connect(board);
    const writable = s.layers.filter((l) => s.caps[l === "base" ? "keymap" : "fnLayer"].write);
    if (!writable.length) return t.skip("mappa tasti in sola lettura o assente");
    const wanted = {};
    for (const [i, layer] of writable.entries()) {
      const keys = remappable(s, layer);
      const key = keys[(3 + i) % keys.length];
      const action = { kind: "keyboard", usage: 0x68 + i, modifiers: 0 };
      const reply = await write(board, "setKeymap", { layer, slots: { [key.slot]: action } });
      assert.equal(reply.ok, true);
      wanted[layer] = { slot: key.slot, action };
    }
    const after = await reconnect(board);
    for (const [layer, { slot, action }] of Object.entries(wanted))
      assert.deepEqual(act(after.keymaps[layer].slots[slot]), action, `livello ${layer}`);
  });

  test(`${board}: cambia ogni impostazione modificabile`, async (t) => {
    const first = await connect(board);
    const ids = first.settings.filter((x) => x.writable && x.kind !== "action" && x.id !== "profile").map((x) => x.id);
    if (!ids.length) return t.skip("nessuna impostazione modificabile");
    const failures = [];
    for (const id of ids) {
      const before = (await reconnect(board)).settings.find((x) => x.id === id);
      if (!before || before.visible === false) continue;
      const value = other(before);
      if (value === before.value) continue;
      const packets = sent(board);
      try {
        await write(board, "setSetting", { id, value });
        assert.ok(sent(board) > packets, "nessun pacchetto inviato");
        const now = (await reconnect(board)).settings.find((x) => x.id === id);
        assert.deepEqual(now?.value, value);
      } catch (error) {
        failures.push(`${id} (${before.value} -> ${value}): ${error.message.split("\n")[0]}`);
      }
    }
    assert.deepEqual(failures, []);
  });

  test(`${board}: attuazione e Rapid Trigger`, async (t) => {
    const s = await connect(board);
    if (!s.magnetic) return t.skip("senza tasti magnetici");
    if (!s.magnetic.writable) return t.skip(s.magnetic.blockedReason);
    const { travel, unit } = s.magnetic;
    // La scala 0–255 dei driver non cade esattamente sui decimali.
    const tol = Math.max(travel.step, unit === "mm" ? 0.02 : 1);
    const slots = Object.entries(s.magnetic.slots).filter(([, m]) => !m.locked).map(([k]) => k);
    const [one, two] = slots;
    const snapStep = (x) => Math.round((Math.round(x / travel.step) * travel.step) * 100) / 100;
    const a = snapStep(travel.min + (travel.max - travel.min) * 0.6);
    const b = snapStep(travel.min + (travel.max - travel.min) * 0.3);
    const rt = snapStep(Math.max(travel.rtMin, travel.rtMax * 0.2));

    await write(board, "setMagnetic", { slots: { [one]: { actuationMm: a } } });
    let now = (await reconnect(board)).magnetic.slots;
    close(now[one].actuationMm, a, tol, "attuazione di un tasto");
    assert.deepEqual(now[two], s.magnetic.slots[two], "l'altro tasto non doveva cambiare");

    await write(board, "setMagnetic", { slots: { [one]: { rtPressMm: rt, rtReleaseMm: rt } } });
    now = (await reconnect(board)).magnetic.slots;
    assert.equal(now[one].rapidTrigger, true);
    close(now[one].rtPressMm, rt, tol, "RT pressione");
    close(now[one].rtReleaseMm, rt, tol, "RT rilascio");
    close(now[one].actuationMm, a, tol, "attuazione conservata");

    await write(board, "setMagnetic", { all: { actuationMm: b, rapidTrigger: true, rtPressMm: rt, rtReleaseMm: rt } });
    now = (await reconnect(board)).magnetic.slots;
    for (const slot of slots) {
      close(now[slot].actuationMm, b, tol, `tutti: attuazione ${slot}`);
      close(now[slot].rtPressMm, rt, tol, `tutti: RT ${slot}`);
    }

    await write(board, "setMagnetic", { all: { rapidTrigger: false } });
    now = (await reconnect(board)).magnetic.slots;
    for (const slot of slots) assert.equal(now[slot].rapidTrigger, false, `RT spento ${slot}`);

    if (s.magnetic.supports.continuous) {
      await write(board, "setMagnetic", { slots: { [one]: { rtPressMm: rt, rtReleaseMm: rt, continuous: true } } });
      assert.equal((await reconnect(board)).magnetic.slots[one].continuous, true);
    } else {
      await assert.rejects(write(board, "setMagnetic", { slots: { [one]: { rapidTrigger: true, continuous: true } } }), /continuo/);
    }
    await assert.rejects(write(board, "setMagnetic", { slots: { [one]: { actuationMm: travel.max + 1 } } }), /fuori intervallo/);
    await assert.rejects(write(board, "setMagnetic", { slots: { 9999: { actuationMm: a } } }), /non ha un interruttore/);
    if (s.magnetic.supports.deadZones) {
      await write(board, "setMagnetic", { global: { pressDeadMm: 0.2, releaseDeadMm: 0.3 } });
      const global = (await reconnect(board)).magnetic.global;
      close(global.pressDeadMm, 0.2, 0.01, "zona morta superiore");
      close(global.releaseDeadMm, 0.3, 0.01, "zona morta inferiore");
    }
    if (s.magnetic.supports.switchAxis) await write(board, "setMagnetic", { switchAxis: { axis: 2, slots: [Number(one)] } });
  });

  test(`${board}: tasti avanzati`, async (t) => {
    const s = await connect(board);
    const adv = s.advancedKeys;
    if (!adv) return t.skip("nessun tasto avanzato");
    const [A, D] = [0x04, 0x07];
    if (adv.socd?.writable) {
      const packets = sent(board);
      await write(board, "setAdvancedKeys", { socd: [{ keyA: A, keyB: D, mode: "neutral" }] });
      assert.ok(sent(board) > packets);
      if (adv.socd.readable) {
        let now = await reconnect(board);
        assert.deepEqual(now.advancedKeys.socd.pairs, [{ a: A, b: D, mode: "neutral" }]);
        await write(board, "setAdvancedKeys", { socd: [{ keyA: A, keyB: D, mode: "off" }] });
        now = await reconnect(board);
        assert.deepEqual(now.advancedKeys.socd.pairs, []);
      } else {
        assert.deepEqual([...sim(board).lastSocd.slice(0, 1)], [1]);
      }
    }
    const usageSlot = (u) => s.layout.keys.find((k) => k.usage === u).slot;
    const viaKeymap = async (kind, action) => {
      if (adv[kind]?.via !== "keymap" || !adv[kind].writable) return;
      const slot = usageSlot(0x16);
      await write(board, "setKeymap", { layer: "base", slots: { [slot]: action } });
      const got = act((await reconnect(board)).keymaps.base.slots[slot]);
      if (kind === "dks") {
        assert.equal(got.kind, "dynamic");
        assert.deepEqual(got.keys, action.keys);
        got.depths.forEach((d, i) => close(d, action.depths[i], 0.11, "profondità DKS"));
      } else assert.deepEqual(got, action);
    };
    await viaKeymap("dks", {
      kind: "dynamic",
      depths: [0.6, 2.4, 2.4, 0.6],
      keys: [{ usage: 0x04, stages: ["tap", "none", "none", "tap"] }],
    });
    await viaKeymap("modTap", { kind: "tap-hold", tap: 0x04, hold: 0xe0, ms: 200 });
    await viaKeymap("toggle", { kind: "key-toggle", usage: 0x05 });
    if (adv.dks?.via === "command") {
      const key = 0x1a;
      await write(board, "setAdvancedKeys", {
        dks: [{ key, keys: [4, 5, 6, 7], triggers: [1, 2, 3, 4], act1Mm: 1, act2Mm: 2 }],
        modTap: [{ key, tap: 4, hold: 5, ms: 200 }],
        toggle: [{ key, usage: 6 }],
      });
      // Comandi senza rilettura: si controlla quello che il simulatore ha ricevuto.
      assert.equal(sim(board).lastDks[1], key);
      assert.equal(sim(board).lastMt[1], key);
      assert.equal(sim(board).lastTgl[1], key);
    }
    if (adv.vial?.writable) {
      const k = (usage) => ({ kind: "keyboard", usage, modifiers: 0 });
      const none = { kind: "disabled" };
      const tapDance = { index: 0, onTap: k(4), onHold: k(5), onDoubleTap: k(6), onTapHold: none, tappingTerm: 180 };
      const combo = { index: 1, input: [k(4), k(5), none, none], output: k(6) };
      await write(board, "setAdvancedKeys", { tapDance: [tapDance], combos: [combo] });
      const vial = (await reconnect(board)).advancedKeys.vial;
      assert.deepEqual(act(vial.tapDance[0].onHold), k(5));
      assert.equal(vial.tapDance[0].tappingTerm, 180);
      assert.deepEqual(act(vial.combos[1].output), k(6));
    }
  });

  test(`${board}: illuminazione, RGB per tasto e zone`, async (t) => {
    const s = await connect(board);
    let done = false;
    if (s.caps.rgb.write && s.rgbCatalog) {
      const effect = s.rgbCatalog.effects.find((e) => e.controls.color && e.id !== s.rgbCatalog.customEffect);
      if (effect) {
        const base = s.rgb ?? { colorful: false, brightness: 0, speed: 0, direction: "left" };
        const config = {
          ...base,
          effect: effect.id,
          color: { r: 255, g: 0, b: 0 },
          colorful: false,
          brightness: s.rgbCatalog.brightness.max,
          speed: s.rgbCatalog.speed.max,
        };
        const packets = sent(board);
        await write(board, "setRgb", config);
        assert.ok(sent(board) > packets);
        if (s.caps.rgb.read === "device") {
          const now = (await reconnect(board)).rgb;
          assert.equal(now.effect, effect.id);
          if (effect.controls.brightness) assert.equal(now.brightness, config.brightness);
        }
        done = true;
      }
    }
    if (s.perKeyRgb?.writable) {
      const led = s.perKeyRgb.keys[2].light;
      // La tavolozza di alcuni firmware è limitata: si usa il rosso pieno.
      await write(board, "setPerKeyRgb", { colors: { [led]: "#ff0000" } });
      assert.deepEqual((await reconnect(board)).perKeyRgb.colors[led], { r: 255, g: 0, b: 0 });
      await write(board, "setPerKeyRgb", { all: "#0000ff" });
      const colors = (await reconnect(board)).perKeyRgb.colors;
      for (const k of s.perKeyRgb.keys) assert.deepEqual(colors[k.light], { r: 0, g: 0, b: 255 }, `LED ${k.light}`);
      done = true;
    }
    if (s.lightZones?.writable && s.lightZones.zones.length) {
      const id = s.lightZones.zones[0].id;
      await write(board, "setLightZones", { zones: [{ id, color: "#00ff00" }] });
      assert.deepEqual((await reconnect(board)).lightZones.zones[0].color, { r: 0, g: 255, b: 0 });
      done = true;
    }
    if (!done) t.skip("nessuna illuminazione scrivibile");
  });

  test(`${board}: macro`, async (t) => {
    const s = await connect(board);
    if (!s.caps.macros.write) return t.skip("senza macro");
    const events = [
      { type: "key", usage: 4, down: true },
      { type: "delay", ms: Math.max(20, s.macroLimits.minDelayMs) },
      { type: "key", usage: 4, down: false },
    ];
    await write(board, "setMacros", { macros: [{ index: 0, events }] });
    if (s.caps.macros.read !== "device") return;
    const now = (await reconnect(board)).macros;
    const got = now.find((m) => m.index === 0)?.events;
    // Il formato ROYUAN conserva un'attesa minima anche dopo l'ultimo evento.
    if (got.length === events.length + 1 && got.at(-1).type === "delay") got.pop();
    assert.deepEqual(got, events);
  });

  test(`${board}: forma dei tasti, modello, backup e ripristino`, async (t) => {
    const s = await connect(board);
    let done = false;
    if (s.keyShapes) {
      const next = s.keyShapes.options.find((o) => o.id !== s.keyShapes.current);
      await write(board, "setKeyShape", { id: next.id });
      assert.equal((await reconnect(board)).keyShapes.current, next.id);
      done = true;
    }
    if (s.modelChoices) {
      const id = s.modelChoices.options[0].id;
      await write(board, "chooseModel", { id });
      assert.equal((await reconnect(board)).modelChoices.chosen, id);
      await write(board, "chooseModel", { id: null });
      done = true;
    }
    const layer = "base";
    const keymap = s.caps.keymap.write;
    const magneticWrite = !!s.magnetic?.writable;
    if (keymap || magneticWrite) {
      const { backup } = await write(board, "backup", {});
      let slot, before, magnetic;
      if (keymap) {
        const now = await connect(board);
        slot = remappable(now, layer)[1].slot;
        before = now.keymaps[layer]?.slots[slot];
        await write(board, "setKeymap", { layer, slots: { [slot]: { kind: "keyboard", usage: 0x73, modifiers: 0 } } });
      }
      if (magneticWrite) {
        magnetic = (await connect(board)).magnetic.slots;
        await write(board, "setMagnetic", { all: { actuationMm: s.magnetic.travel.min } });
        assert.notDeepEqual((await reconnect(board)).magnetic.slots, magnetic);
      }
      const reply = await write(board, "restore", { backup: clone(backup) });
      assert.equal(reply.ok, true, JSON.stringify(reply.sections));
      const after = await reconnect(board);
      if (keymap && s.caps.keymap.read === "device")
        assert.deepEqual(act(after.keymaps[layer].slots[slot] ?? { kind: "default" }), act(before ?? { kind: "default" }));
      if (magnetic) assert.deepEqual(after.magnetic.slots, magnetic);
      done = true;
    }
    if (!done) t.skip("niente da provare");
  });

  test(`${board}: manopola, profili, orologio, ripristino`, async () => {
    const s = await connect(board);
    if (s.encoder?.writable) {
      const clockwise = { kind: "keyboard", usage: 0x52, modifiers: 0 };
      await write(board, "setEncoder", { layer: "base", clockwise });
      const slot = s.encoder.knobs[0].clockwise;
      assert.deepEqual(act((await reconnect(board)).keymaps.base.slots[slot]), clockwise);
    }
    if (s.profiles?.writable) {
      const reply = await write(board, "setProfile", { index: 2 });
      assert.equal(reply.snapshot.profiles.active, 2);
      assert.equal((await reconnect(board)).profiles.active, 2);
      await write(board, "setProfile", { index: 0 });
    }
    if (s.clock.writable) {
      const packets = sent(board);
      await write(board, "syncClock", {});
      assert.ok(sent(board) > packets);
    }
    for (const scope of s.restoreScopes) {
      const layer = scope === "keymap" ? "base" : "fn";
      let slot;
      if ((scope === "keymap" || scope === "fnLayer") && s.caps.keymap.read === "device") {
        slot = remappable(s, layer)[2].slot;
        await write(board, "setKeymap", { layer, slots: { [slot]: { kind: "keyboard", usage: 0x72, modifiers: 0 } } });
      }
      const reply = await write(board, "restoreDefaults", { scope });
      assert.equal(reply.ok, true, scope);
      if (slot !== undefined) assert.notEqual(reply.snapshot.keymaps[layer].slots[slot]?.usage, 0x72, scope);
    }
    if (!s.restoreScopes.length) await assert.rejects(write(board, "restoreDefaults", { scope: "keymap" }));
    await assert.rejects(write(board, "calibrate", {}), /calibrazione/);
    await assert.rejects(write(board, "boh", {}), /non supportata/);
  });
}

test("madlions: i blocchi arrivano alla tastiera senza annullarsi a vicenda", async () => {
  const board = "madlions-mad68";
  await reconnect(board);
  await write(board, "setSetting", { id: "winLock", value: true });
  await write(board, "setSetting", { id: "gameMode", value: true });
  assert.equal(sim(board).winLock, true);
  assert.equal(sim(board).gameMode, true);
  await reconnect(board);
  await write(board, "setSetting", { id: "gameMode", value: false });
  assert.equal(sim(board).winLock, true);
  assert.equal(sim(board).gameMode, false);
});

test("funzioni bloccate: restano bloccate con il motivo", async () => {
  const s = await connect("drunkdeer-a75");
  const slot = s.layout.keys[3].slot;
  await assert.rejects(
    write("drunkdeer-a75", "setKeymap", { layer: "base", slots: { [slot]: { kind: "disabled" } } }),
    /bloccata|non supportata|sconosciuto/,
  );
  await connect("hmk");
  await assert.rejects(write("hmk", "setProfile", { index: 1 }), /Profilo/);
});

test("setKeymap: l'intera mappa rimandata dall'app viene accettata", async () => {
  for (const board of ["sonix-ak820", "sonix-ak980", "royuan-fun60", "keychron-he", "hmk", "bytech-f75", "hub-f87s"]) {
    const s = await connect(board);
    const reply = await write(board, "setKeymap", { layer: "base", slots: s.keymaps.base.slots });
    assert.equal(reply.ok, true, board);
  }
});
