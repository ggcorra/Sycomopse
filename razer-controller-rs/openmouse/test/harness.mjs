// Compila i sorgenti TypeScript con esbuild (come build.mjs) per provarli in Node.
import { build } from "esbuild";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");

export async function load() {
  const info = { key: "1532:0001", vendorId: 0x1532, productId: 1, productString: "Finto",
    manufacturerString: "", collections: [], connectionToken: "a" };
  globalThis.__host = {
    platform: "linux",
    sleep: (ms) => new Promise((r) => setTimeout(r, ms)),
    log: () => {},
    async invoke(command) {
      return command === "hid_list_interfaces" ? JSON.stringify([info]) : "";
    },
  };
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), "openmouse-test-"));
  const outfile = path.join(dir, "harness.mjs");
  await build({
    stdin: {
      contents: `import "./entry"; export * from "./settings"; export { fake } from "./native-hid/brands";`,
      resolveDir: path.join(root, "js"),
      loader: "ts",
    },
    outfile,
    bundle: true,
    format: "esm",
    platform: "neutral",
    mainFields: ["module", "main"],
    conditions: ["import"],
    logLevel: "error",
    plugins: [{
      name: "finti",
      setup(b) {
        b.onResolve({ filter: /(^|\/)brands$/ }, () => ({ path: path.join(root, "test/fake-brands.mjs") }));
      },
    }],
    alias: {
      "@tauri-apps/api/core": path.join(root, "js/shims/tauri-core.ts"),
      "@tauri-apps/api/event": path.join(root, "js/shims/tauri-event.ts"),
    },
  });
  const module = await import(pathToFileURL(outfile).href);
  await fs.rm(dir, { recursive: true, force: true });
  return { ...module, api: globalThis.__api, info };
}
