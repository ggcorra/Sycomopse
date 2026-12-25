// Rigenera test/fixtures/*.json (fotografie di tastiere simulate, senza il
// catalogo dei codici, che è uguale per tutte): npm run build:sim && node test/make-fixtures.mjs

import { writeFileSync } from "node:fs";
import { connect, disconnect, write } from "./helpers.mjs";

for (const board of ["drunkdeer-a75", "royuan-fun60", "sonix-ak680-he", "keychron-he", "sparklink-rk-c87", "sonix-ak980", "vial"]) {
  let snapshot = await connect(board);
  if (snapshot.definition?.needed) {
    await write(board, "setDefinition", { fromKeyboard: true });
    snapshot = await connect(board);
  }
  snapshot.catalog = [];
  writeFileSync(new URL(`./fixtures/${board}.json`, import.meta.url), JSON.stringify(snapshot) + "\n");
  await disconnect(board);
}
