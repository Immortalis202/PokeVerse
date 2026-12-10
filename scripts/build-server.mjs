// Collects a server release, after `cargo build --release -p pokeverse-server`
// and `npm run catalog`, into release/server/: the binary and the catalog it
// must be started with. Copy that folder to the server machine.
import { copyFileSync, existsSync, mkdirSync, rmSync } from "node:fs";
import path from "node:path";
import { catalogDb, repo } from "./paths.mjs";

const exe = process.platform === "win32" ? ".exe" : "";
const binary = path.join(repo, "target/release", `pokeverse-server${exe}`);
for (const file of [binary, catalogDb])
  if (!existsSync(file))
    throw new Error(`Missing ${file}; run npm run build:server`);
const out = path.join(repo, "release/server");
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
copyFileSync(binary, path.join(out, `pokeverse-server${exe}`));
copyFileSync(catalogDb, path.join(out, "catalog.db"));
console.log(`Server release in ${path.relative(repo, out)}:`);
console.log(`  pokeverse-server${exe}  catalog.db`);
console.log(
  "Start it with --catalog pointing at that catalog.db (see docs/server.md).",
);
