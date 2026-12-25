// Bundles js/entry.ts and the vendored OpenKey packages into dist/bundle.js
// for the embedded QuickJS runtime. Run with `npm install && npm run build`.
import { build } from "esbuild";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const pkg = (name, file) => path.join(here, "packages", name, "src", file);

// `--sim` costruisce dist/bundle-sim.js: stessa API, tastiere simulate.
const sim = process.argv.includes("--sim");

await build({
  entryPoints: [path.join(here, sim ? "js/entry-sim.ts" : "js/entry.ts")],
  outfile: path.join(here, sim ? "dist/bundle-sim.js" : "dist/bundle.js"),
  bundle: true,
  format: "iife",
  target: "es2020",
  platform: "neutral",
  mainFields: ["module", "main"],
  conditions: ["import"],
  minifyWhitespace: true,
  minifySyntax: true,
  minifyIdentifiers: true,
  keepNames: true,
  legalComments: "none",
  loader: { ".json": "json" },
  plugins: [
    {
      name: "openkey-alias",
      setup(b) {
        b.onResolve({ filter: /^@openkey\/tft$/ }, () => ({ path: pkg("tft", "index.ts") }));
        b.onResolve({ filter: /^@openkey\/core$/ }, () => ({ path: pkg("core", "index.ts") }));
        b.onResolve({ filter: /^@openkey\/hid$/ }, () => ({ path: pkg("hid", "index.ts") }));
        b.onResolve({ filter: /^@openkey\/protocols$/ }, () => ({ path: pkg("protocols", "index.ts") }));
        b.onResolve({ filter: /^@openkey\/devices$/ }, () => ({ path: pkg("devices", "index.ts") }));
        b.onResolve({ filter: /^@openkey\/devices\/(.+)$/ }, (args) => ({
          path: pkg("devices", `${args.path.slice("@openkey/devices/".length)}.ts`),
        }));
        b.onResolve({ filter: /^gifuct-js$/ }, () => ({ path: path.join(here, "js/gifuct-stub.ts") }));
      },
    },
  ],
  logLevel: "warning",
});
