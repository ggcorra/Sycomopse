// Copia di sicurezza prima della prima scrittura, con il backup di OpenKey più
// le parti che quel formato non copre (tasti magnetici, menu, zone, profilo).

import { collectBackup, planRestore, restoreBackup, validateBackup, type Backup } from "@openkey/core";
import { hasMagnetic, readGlobal } from "./magnetic";
import { profilesState, setSetting, settingsList } from "./settings";
import { attempt, available, canWrite, fail, message, type Extras } from "./util";

export interface FullBackup extends Backup {
  extras?: {
    actuations?: unknown[];
    globalDb?: Record<string, unknown>;
    socd?: { a: number; b: number; mode: string }[];
    settings?: Record<string, unknown>;
    lightZones?: { id: string; color: { r: number; g: number; b: number } }[];
    errors?: string[];
  };
}

export async function makeBackup(driver: Extras): Promise<FullBackup> {
  const caps = driver.getCapabilities();
  const backup = (await collectBackup(driver, "Mouse Control Center")) as FullBackup;
  const extras: NonNullable<FullBackup["extras"]> = {};
  const take = async (name: string, work: () => Promise<void>) => {
    const r = await attempt(work);
    if (!r.ok) (extras.errors ??= []).push(`${name}: ${r.error}`);
  };
  if (hasMagnetic(driver, caps) && (caps.actuation.read !== "none" || driver.analogTravel))
    await take("tasti magnetici", async () => {
      extras.actuations = await driver.getActuations();
      if ((await readGlobal(driver, caps))?.pressDeadMm !== undefined) extras.globalDb = await driver.getGlobalDb();
    });
  if (typeof driver.getSocdPairs === "function" && driver.socdPairs !== false)
    await take("SOCD", async () => {
      extras.socd = await driver.getSocdPairs();
    });
  await take("impostazioni", async () => {
    const list = await settingsList(driver, caps);
    extras.settings = Object.fromEntries(
      list
        .filter((s) => s.writable && s.kind !== "action" && s.value !== null)
        .map((s) => [s.id, s.value]),
    );
  });
  if (available(caps, "lightZones"))
    await take("zone luminose", async () => {
      extras.lightZones = await driver.getLightZones();
    });
  backup.extras = extras;
  return backup;
}

export async function applyBackup(
  driver: Extras,
  raw: unknown,
  allowOtherModel: boolean,
): Promise<{ sections: { section: string; outcome: string; error?: string }[]; warnings: string[] }> {
  const checked = validateBackup(raw);
  if (!checked.ok) fail(`Backup non valido: ${checked.errors.join("; ")}`);
  const backup = checked.backup!;
  const extras = ((raw as FullBackup).extras ?? (backup.unknown.extras as FullBackup["extras"])) || {};
  const caps = driver.getCapabilities();
  const info = await driver.getDeviceInfo();
  const plan = planRestore(backup, info, caps, { allowOtherModel });
  if (!plan.compatible) fail(`Backup incompatibile con questa tastiera: ${plan.blocked.join(" ")}`);
  const sameModel = backup.device.profileId === info.profileId || allowOtherModel;
  const sections: { section: string; outcome: string; error?: string }[] = [];
  const run = async (section: string, work: () => Promise<unknown>) => {
    try {
      await work();
      sections.push({ section, outcome: "OK" });
    } catch (error) {
      sections.push({ section, outcome: "FAILED", error: message(error) });
    }
  };

  // Il profilo va scelto prima: tutto il resto si scrive in quello attivo.
  const wanted = extras.settings?.profile;
  if (wanted !== undefined && (await profilesState(driver, caps))?.writable)
    await run("profile", () => setSetting(driver, caps, "profile", wanted));

  for (const r of await restoreBackup(driver, backup, plan)) {
    const error = (r.result as { error?: unknown }).error;
    sections.push({ section: r.section, outcome: r.result.outcome, ...(error ? { error: message(error) } : {}) });
  }
  if (sameModel && extras.actuations && canWrite(caps, "actuation"))
    await run("magnetic", async () => {
      const now = (await driver.getActuations()) as unknown[];
      const changes: Record<number, unknown> = {};
      (extras.actuations as any[]).forEach((a, i) => {
        if (a && !a.locked && JSON.stringify(a) !== JSON.stringify(now[i])) changes[i] = a;
      });
      if (Object.keys(changes).length) await driver.setActuations(changes);
      if (extras.globalDb) await driver.setGlobalDb(extras.globalDb);
    });
  if (sameModel && extras.socd && canWrite(caps, "actuation"))
    await run("socd", async () => {
      const now = await driver.getSocdPairs();
      const id = (p: { a: number; b: number; mode: string }) => `${p.a}-${p.b}-${p.mode}`;
      const keep = new Set(extras.socd!.map(id));
      for (const p of now) if (!keep.has(id(p))) await driver.setSocdPair(p.a, p.b, "off");
      const have = new Set(now.map(id));
      for (const p of extras.socd!) if (!have.has(id(p))) await driver.setSocdPair(p.a, p.b, p.mode);
    });
  if (extras.lightZones && canWrite(caps, "lightZones"))
    await run("lightZones", () => driver.setLightZones(extras.lightZones!));
  if (extras.settings)
    await run("settingsList", async () => {
      const failed: string[] = [];
      for (const [id, value] of Object.entries(extras.settings!)) {
        if (id === "profile") continue;
        const current = (await settingsList(driver, caps)).find((s) => s.id === id);
        if (!current?.writable || current.value === value) continue;
        try {
          await setSetting(driver, caps, id, value);
        } catch (error) {
          failed.push(`${id}: ${message(error)}`);
        }
      }
      if (failed.length) throw new Error(failed.join("; "));
    });
  return { sections, warnings: [...checked.warnings, ...plan.warnings] };
}
