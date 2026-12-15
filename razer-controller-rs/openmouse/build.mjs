// Bundles js/entry.ts and @openmouse/protocol into dist/bundle.js for the
// embedded QuickJS runtime. Run with `npm install && npm run build`.
import { build } from "esbuild";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

// At module load the UtechSmart driver builds a button-name map that calls
// redragonButtonCodec().decode() thousands of times. The stock codec does a
// linear scan of every option and every key usage per call, which costs
// seconds in V8 and about a minute in QuickJS. Replace those lookups with
// maps; behaviour is the same (first matching option wins).
const patchRedragonCodec = {
  name: "patch-redragon-codec",
  setup(build) {
    build.onLoad({ filter: /redragon[\\/]holtek\.js$/ }, async (args) => {
      let source = await fs.readFile(args.path, "utf8");
      const replace = (from, to) => {
        if (!source.includes(from)) {
          throw new Error(`holtek.js: blocco da ottimizzare non trovato: ${from.slice(0, 60)}`);
        }
        source = source.replace(from, to);
      };
      replace(
        `    const usage = (key) => KEY_USAGES.find(([name]) => name === key)[1];
    const shortcutName = ([name, modifiers, key]) => \`\${name} (\${keyName(modifiers, usage(key))})\`;
    const options = [
        ...actions.map(([name]) => name),
        ...SHORTCUTS.map(shortcutName),
        ...KEY_USAGES.map(([name]) => \`Key \${name}\`),
    ];
    const pad = (bytes) => [...bytes, 0, 0, 0, 0].slice(0, REDRAGON_BUTTON_LENGTH);
    const encode = (action) => {
        const fixed = actions.find(([name]) => name === action);
        if (fixed)
            return pad(fixed[1]);
        const shortcut = SHORTCUTS.find((entry) => shortcutName(entry) === action);
        if (shortcut)
            return pad([REDRAGON_KEY_ACTION, shortcut[1], usage(shortcut[2])]);
        const key = action.startsWith("Key ") ? KEY_USAGES.find(([name]) => name === action.slice(4)) : undefined;
        if (key)
            return pad([...keyPrefix, key[1]]);
        throw new Error(\`Redragon \${model} button action "\${action}" is not offered.\`);
    };
    const decode = (value) => {
        const bytes = Array.from(value).slice(0, REDRAGON_BUTTON_LENGTH);
        const same = (encoded) => encoded.every((byte, index) => byte === (bytes[index] ?? 0));
        const named = options.find((option) => same(encode(option)));
        if (named)
            return named;`,
        `    const usageByName = new Map(KEY_USAGES);
    const nameByUsage = new Map(KEY_USAGES.map(([name, code]) => [code, name]));
    const shortcutsByName = new Map(SHORTCUTS.map((entry) => [\`\${entry[0]} (\${keyName(entry[1], usageByName.get(entry[2]))})\`, entry]));
    const fixedActions = new Map(actions);
    const options = [
        ...actions.map(([name]) => name),
        ...SHORTCUTS.map(([name, modifiers, key]) => \`\${name} (\${keyName(modifiers, usageByName.get(key))})\`),
        ...KEY_USAGES.map(([name]) => \`Key \${name}\`),
    ];
    const pad = (bytes) => [...bytes, 0, 0, 0, 0].slice(0, REDRAGON_BUTTON_LENGTH);
    const encode = (action) => {
        const fixed = fixedActions.get(action);
        if (fixed)
            return pad(fixed);
        const shortcut = shortcutsByName.get(action);
        if (shortcut)
            return pad([REDRAGON_KEY_ACTION, shortcut[1], usageByName.get(shortcut[2])]);
        if (action.startsWith("Key ")) {
            const code = usageByName.get(action.slice(4));
            if (code !== undefined)
                return pad([...keyPrefix, code]);
        }
        throw new Error(\`Redragon \${model} button action "\${action}" is not offered.\`);
    };
    const encodedOptions = new Map();
    for (const option of options) {
        const bytes = encode(option);
        const key = bytes.join(",");
        if (!encodedOptions.has(key))
            encodedOptions.set(key, option);
    }
    const decode = (value) => {
        const raw = Array.from(value).slice(0, REDRAGON_BUTTON_LENGTH);
        const bytes = [raw[0] ?? 0, raw[1] ?? 0, raw[2] ?? 0, raw[3] ?? 0];
        const named = encodedOptions.get(bytes.join(","));
        if (named !== undefined)
            return named;`,
      );
      replace(
        `        if (bytes[0] === REDRAGON_SINGLE_KEY_ACTION && (bytes[1] ?? 0) === 0 && (bytes[3] ?? 0) === 0) {
            const key = KEY_USAGES.find(([, code]) => code === bytes[2]);
            if (key)
                return \`Key \${key[0]}\`;
        }`,
        `        if (bytes[0] === REDRAGON_SINGLE_KEY_ACTION && bytes[1] === 0 && bytes[3] === 0) {
            const key = nameByUsage.get(bytes[2]);
            if (key !== undefined)
                return \`Key \${key}\`;
        }`,
      );
      return { contents: source, loader: "js" };
    });
  },
};

const here = path.dirname(fileURLToPath(import.meta.url));
await build({
  entryPoints: [path.join(here, "js/entry.ts")],
  outfile: path.join(here, "dist/bundle.js"),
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
  plugins: [patchRedragonCodec],
  alias: {
    "@tauri-apps/api/core": path.join(here, "js/shims/tauri-core.ts"),
    "@tauri-apps/api/event": path.join(here, "js/shims/tauri-event.ts"),
  },
  logLevel: "warning",
});
