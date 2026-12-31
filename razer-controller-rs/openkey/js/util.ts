// Funzioni di utilità condivise dall'API tastiere.

import { writeDecision, type Capabilities, type FeatureId, type KeyboardDriver } from "@openkey/core";

export function message(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

export async function attempt<T>(
  work: () => Promise<T> | T,
): Promise<{ ok: boolean; value?: T; error?: string }> {
  try {
    return { ok: true, value: await work() };
  } catch (error) {
    return { ok: false, error: message(error) };
  }
}

export function safe<T>(work: () => T, fallback: T): T {
  try {
    return work();
  } catch {
    return fallback;
  }
}

/** Errore di validazione: il testo è già in italiano e va mostrato così com'è. */
export class InputError extends Error {}

export function fail(text: string): never {
  throw new InputError(text);
}

/** Motivo per cui la funzione non è scrivibile, o null se si può scrivere. */
export function blockedReason(caps: Capabilities, feature: FeatureId): string | null {
  const support = caps[feature];
  if (!support) return "Funzione non offerta da questa tastiera.";
  // Il bundle apre i driver con le scritture sperimentali consentite (come in connect).
  const decision = writeDecision(support, { simulated: false, experimentalEnabled: true });
  if (decision.kind !== "blocked") return null;
  return support.blockedReason ?? support.note ?? "La tastiera non permette di modificare questa funzione.";
}

export function canWrite(caps: Capabilities, feature: FeatureId): boolean {
  return blockedReason(caps, feature) === null;
}

export function requireWrite(caps: Capabilities, feature: FeatureId, what: string): void {
  const reason = blockedReason(caps, feature);
  if (reason !== null) fail(`${what}: modifica bloccata. ${reason}`);
}

export function readable(caps: Capabilities, feature: FeatureId): boolean {
  return (caps[feature]?.read ?? "none") !== "none";
}

export function available(caps: Capabilities, feature: FeatureId): boolean {
  return readable(caps, feature) || !!caps[feature]?.write;
}

/** Accesso ai metodi opzionali delle famiglie (come fa l'interfaccia di OpenKey). */
export type Extras = KeyboardDriver & Record<string, any>;

export function int(value: unknown, min: number, max: number, what: string): number {
  const n = typeof value === "string" && value.trim() !== "" ? Number(value) : value;
  if (typeof n !== "number" || !Number.isInteger(n) || n < min || n > max)
    fail(`${what}: serve un numero intero tra ${min} e ${max}.`);
  return n as number;
}

export function bool(value: unknown, what: string): boolean {
  if (typeof value !== "boolean") fail(`${what}: serve vero o falso.`);
  return value as boolean;
}

export function color(value: unknown, what: string): { r: number; g: number; b: number } {
  if (typeof value === "string") {
    const m = /^#?([0-9a-f]{6})$/i.exec(value.trim());
    if (m) {
      const n = parseInt(m[1]!, 16);
      return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
    }
  } else if (value && typeof value === "object") {
    const c = value as Record<string, unknown>;
    return {
      r: int(c.r, 0, 255, what),
      g: int(c.g, 0, 255, what),
      b: int(c.b, 0, 255, what),
    };
  }
  return fail(`${what}: colore non valido (usa "#rrggbb" o {r,g,b}).`);
}

export const hex = (c: { r: number; g: number; b: number }): string =>
  `#${[c.r, c.g, c.b].map((v) => (v & 255).toString(16).padStart(2, "0")).join("")}`;
