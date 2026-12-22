import { test } from "node:test";
import assert from "node:assert/strict";
import {
  mkdtempSync,
  mkdirSync,
  writeFileSync,
  readFileSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import { packageServer } from "./build-server.mjs";

function fixture(t) {
  const root = mkdtempSync(path.join(os.tmpdir(), "pv-package-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const out = path.join(root, "release", "server");
  mkdirSync(path.join(out, "pokeverse-data"), { recursive: true });
  const binary = path.join(root, "pokeverse-server.exe");
  const catalog = path.join(root, "source.db");
  writeFileSync(binary, "new binary");
  writeFileSync(catalog, "new catalog");
  writeFileSync(path.join(out, "pokeverse-server.exe"), "old binary");
  writeFileSync(path.join(out, "catalog.db"), "old catalog");
  writeFileSync(path.join(out, "pokeverse-data", "world.db"), "irreplaceable");
  writeFileSync(path.join(out, "notes.txt"), "keep");
  return { root, out, binary, catalog };
}
const read = (p) => readFileSync(p, "utf8");
test("updates only package files, including repeated runs", (t) => {
  const f = fixture(t);
  packageServer(f);
  packageServer(f);
  assert.equal(read(path.join(f.out, "pokeverse-server.exe")), "new binary");
  assert.equal(read(path.join(f.out, "catalog.db")), "new catalog");
  assert.equal(
    read(path.join(f.out, "pokeverse-data", "world.db")),
    "irreplaceable",
  );
  assert.equal(read(path.join(f.out, "notes.txt")), "keep");
});
test("missing source does not change existing output", (t) => {
  const f = fixture(t);
  rmSync(f.catalog);
  assert.throws(() => packageServer(f));
  assert.equal(read(path.join(f.out, "pokeverse-server.exe")), "old binary");
  assert.equal(read(path.join(f.out, "catalog.db")), "old catalog");
});
test("failed second install restores first file", (t) => {
  const f = fixture(t);
  assert.throws(() =>
    packageServer({
      ...f,
      beforeInstall() {
        rmSync(path.join(f.out, "catalog.db"));
        mkdirSync(path.join(f.out, "catalog.db"));
      },
    }),
  );
  assert.equal(read(path.join(f.out, "pokeverse-server.exe")), "old binary");
  assert.equal(
    read(path.join(f.out, "pokeverse-data", "world.db")),
    "irreplaceable",
  );
});
test("rejects linked destinations", (t) => {
  const f = fixture(t);
  const target = path.join(f.root, "outside");
  writeFileSync(target, "outside");
  rmSync(path.join(f.out, "catalog.db"));
  try {
    symlinkSync(target, path.join(f.out, "catalog.db"));
  } catch (error) {
    if (["EPERM", "EACCES"].includes(error.code))
      return t.skip("Symlink creation unavailable");
    throw error;
  }
  assert.throws(() => packageServer(f), /Link/);
  assert.equal(read(target), "outside");
});
