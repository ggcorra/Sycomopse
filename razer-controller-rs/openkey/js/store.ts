// Memoria locale dei driver (valori "specchio" delle tastiere che non si
// rileggono, modello scelto, forma dei tasti, definizioni VIA). Usa il
// localStorage del runtime quando c'è, così sopravvive alla riconnessione.

import { MemoryStateStore, type StateStore } from "@openkey/core";

const PREFIX = "openkey:";

class WebStateStore implements StateStore {
  constructor(private readonly storage: any) {}
  async get<T>(key: string): Promise<T | undefined> {
    const v = this.storage.getItem(PREFIX + key);
    return v === null || v === undefined ? undefined : (JSON.parse(v) as T);
  }
  async set<T>(key: string, value: T): Promise<void> {
    this.storage.setItem(PREFIX + key, JSON.stringify(value));
  }
  async delete(key: string): Promise<void> {
    this.storage.removeItem(PREFIX + key);
  }
  async keys(prefix = ""): Promise<string[]> {
    const out: string[] = [];
    for (let i = 0; i < this.storage.length; i += 1) {
      const k = this.storage.key(i);
      if (k && k.startsWith(PREFIX + prefix)) out.push(k.slice(PREFIX.length));
    }
    return out;
  }
}

export function createStore(): StateStore {
  const storage = (globalThis as any).__okStorage ?? (globalThis as any).localStorage;
  return storage && typeof storage.getItem === "function" ? new WebStateStore(storage) : new MemoryStateStore();
}
