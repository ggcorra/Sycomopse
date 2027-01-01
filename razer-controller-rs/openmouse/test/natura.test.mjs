// Prova `classify` sui due bundle dell'app, con un host HID finto.
import assert from "node:assert/strict";
import { test } from "node:test";
import fs from "node:fs/promises";
import vm from "node:vm";

const report = (reportId, byte) => ({ reportId, items: [{ reportSize: 8, reportCount: byte }] });
const col = (usagePage, usage, r = {}) => ({
  usagePage, usage, children: [], inputReports: [], outputReports: [], featureReports: [], ...r,
});
const MOUSE = col(1, 2, { inputReports: [report(2, 8)] });
const TASTI = col(1, 6, { inputReports: [report(1, 8)] });
const TASTI_SPIE = col(1, 6, { inputReports: [report(1, 8)], outputReports: [report(1, 1)] });
const HIDPP = [
  col(0xff00, 1, { inputReports: [report(0x10, 6)], outputReports: [report(0x10, 6)] }),
  col(0xff00, 2, { inputReports: [report(0x11, 19)], outputReports: [report(0x11, 19)] }),
];
const ROYUAN = col(0xffff, 2, { featureReports: [report(0, 64)] });

const dev = (vendorId, productId, productString, collections, hidpp) => ({
  info: {
    key: [vendorId, productId].map((n) => n.toString(16).padStart(4, "0")).join(":"),
    vendorId, productId, productString, manufacturerString: "", collections, connectionToken: "a",
  },
  hidpp,
});

let presenti = [];
let inviati = 0;
globalThis.__host = {
  platform: "windows",
  sleep: (ms) => new Promise((r) => setTimeout(r, ms)),
  log: () => {},
  async invoke(command, json) {
    if (command === "hid_list_interfaces") {
      const { vendorIds } = JSON.parse(json);
      return JSON.stringify(presenti.map((d) => d.info).filter((i) => !vendorIds.length || vendorIds.includes(i.vendorId)));
    }
    if (command === "hid_send_report") {
      inviati++;
      const a = JSON.parse(json);
      const d = presenti.find((p) => p.info.vendorId === a.vendorId && p.info.productId === a.productId);
      const r = d.hidpp?.(a.data, a.reportId);
      if (r) setTimeout(() => globalThis.__dispatch("hid-input-report", JSON.stringify({ key: d.info.key, ...r })), 1);
    }
    return "";
  },
};
for (const file of ["../dist/bundle.js", "../../openkey/dist/bundle.js"]) {
  vm.runInThisContext(await fs.readFile(new URL(file, import.meta.url), "utf8"));
}

const riempi = (bytes, n) => [...bytes, ...Array(n - bytes.length).fill(0)];

/** Ricevitore Lightspeed: slot → [tipo HID++ 1.0, tipo HID++ 2.0, nome o null se dorme]. */
function ricevitore(slots) {
  return (d) => {
    const [indice, feature, indirizzo, p0] = d;
    if (indice === 0xff && feature === 0x83) {
      const s = slots[p0 - 0x20 + 1];
      return s
        ? { reportId: 0x11, data: riempi([0xff, 0x83, 0xb5, p0, 0, 0, 0x40, 0x99, 0, 0, s[0]], 19) }
        : { reportId: 0x10, data: [0xff, 0x8f, 0x83, 0xb5, 0x03, 0] };
    }
    const s = slots[indice];
    return s?.[2] ? dispositivo(indice, s[1], s[2])(d) : null;
  };
}

function dispositivo(indice, tipo, nome) {
  return ([i, feature, indirizzo, p0]) => {
    if (i !== indice) return null;
    const r = (bytes) => ({ reportId: 0x11, data: riempi([i, feature, indirizzo, ...bytes], 19) });
    if (feature === 0) return r([3]);
    const funzione = indirizzo >> 4;
    if (funzione === 0) return r([nome.length]);
    if (funzione === 2) return r([tipo]);
    return r([...Buffer.from(nome).subarray(p0, p0 + 16)]);
  };
}

async function classifica(...devices) {
  presenti = devices;
  return JSON.parse(await globalThis.__api.classify());
}

test("il ricevitore Logitech con un mouse è solo quel mouse, con il suo nome", async () => {
  const d = dev(0x046d, 0xc54d, "USB Receiver", [MOUSE, TASTI_SPIE, ...HIDPP],
    ricevitore({ 1: [2, 3, "PRO X2 SUPERSTRIKE"] }));
  assert.deepEqual(await classifica(d), {
    "046d:c54d": { mouse: true, tastiera: false, nome: "PRO X2 SUPERSTRIKE" },
  });
  // La risposta resta valida: una nuova ricerca non disturba il mouse.
  const prima = inviati;
  await classifica(d);
  assert.equal(inviati, prima);
});

test("il ricevitore Logitech con una tastiera è solo una tastiera", async () => {
  const r = await classifica(dev(0x046d, 0xc547, "USB Receiver", [MOUSE, TASTI_SPIE, ...HIDPP],
    ricevitore({ 1: [1, 0, "G915 X"] })));
  assert.equal(r["046d:c547"].mouse, false);
  assert.equal(r["046d:c547"].tastiera, true);
});

test("un mouse che dorme resta un mouse e dà il nome alla ricerca dopo", async () => {
  const slots = { 1: [2, 3, null] };
  const d = dev(0x046d, 0xc539, "USB Receiver", [MOUSE, TASTI_SPIE, ...HIDPP], ricevitore(slots));
  assert.deepEqual((await classifica(d))["046d:c539"], { mouse: true, tastiera: false, nome: null });
  slots[1][2] = "G502";
  assert.equal((await classifica(d))["046d:c539"].nome, "G502");
});

test("i dispositivi Logitech via cavo rispondono da soli", async () => {
  const r = await classifica(
    dev(0x046d, 0xc0a8, "PRO X2 SUPERSTRIKE", [MOUSE, TASTI_SPIE, ...HIDPP], dispositivo(0xff, 3, "PRO X2 SUPERSTRIKE")),
    dev(0x046d, 0xc355, "G915 X", [TASTI_SPIE, MOUSE, ...HIDPP], dispositivo(0xff, 0, "G915 X")),
  );
  assert.equal(r["046d:c0a8"].mouse && !r["046d:c0a8"].tastiera, true);
  assert.equal(r["046d:c355"].tastiera && !r["046d:c355"].mouse, true);
});

test("la G84 HE è solo una tastiera, anche se il descrittore non è leggibile", async () => {
  for (const tasti of [TASTI_SPIE, col(1, 6)]) {
    const r = await classifica(dev(0x3151, 0x502c, "G84 HE", [MOUSE, tasti, ROYUAN]));
    assert.deepEqual(r["3151:502c"], { mouse: false, tastiera: true, nome: null });
  }
});

test("un mouse sullo stesso canale ROYUAN resta un mouse", async () => {
  const r = await classifica(
    dev(0x3151, 0x503d, "WG14P", [MOUSE, TASTI, ROYUAN]), // senza spie
    dev(0x3151, 0x5555, "Gaming Mouse", [MOUSE, TASTI_SPIE, ROYUAN]), // dal nome
  );
  assert.equal(r["3151:503d"].mouse && !r["3151:503d"].tastiera, true);
  assert.equal(r["3151:5555"].mouse && !r["3151:5555"].tastiera, true);
});

test("nessun dispositivo è mai sia mouse sia tastiera, salvo un ricevitore con entrambi", async () => {
  const r = await classifica(dev(0x046d, 0xc52b, "USB Receiver", [MOUSE, TASTI_SPIE, ...HIDPP],
    ricevitore({ 1: [2, 3, "MX Master 3"], 2: [1, 0, "MX Keys"] })));
  assert.deepEqual(r["046d:c52b"], { mouse: true, tastiera: true, nome: "MX Master 3" });
});
