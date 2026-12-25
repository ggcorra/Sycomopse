// Il decompressore che in QuickJS sostituisce DecompressionStream (driver hmk).

import test from "node:test";
import assert from "node:assert/strict";
import { deflateSync, gzipSync } from "node:zlib";
import { randomBytes } from "node:crypto";
import { build } from "esbuild";

const out = await build({ entryPoints: [new URL("../js/gunzip.ts", import.meta.url).pathname], format: "esm", write: false });
const { inflateGzip } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("gunzip: blocchi fissi, dinamici e non compressi", () => {
  const samples = [
    Buffer.from(""),
    Buffer.from("abcabcabcabc"),
    Buffer.from(JSON.stringify(Array.from({ length: 3000 }, (_, i) => ({ key: i, x: i % 17 })))),
    randomBytes(70000),
  ];
  for (const sample of samples)
    for (const level of [0, 1, 9])
      assert.deepEqual(Buffer.from(inflateGzip(gzipSync(sample, { level }))), sample);
  assert.throws(() => inflateGzip(deflateSync(Buffer.from("x"))), /gzip/);
});
