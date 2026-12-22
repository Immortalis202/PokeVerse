import {
  copyFileSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  renameSync,
  rmSync,
  statSync,
} from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { catalogDb, repo } from "./paths.mjs";

// Refuse links in every existing component, including the output files. This
// avoids following a junction or replacing a link to user-owned data.
function noLinks(p) {
  const absolute = path.resolve(p);
  const parsed = path.parse(absolute);
  let current = parsed.root;
  for (const part of absolute
    .slice(parsed.root.length)
    .split(path.sep)
    .filter(Boolean)) {
    current = path.join(current, part);
    try {
      if (lstatSync(current).isSymbolicLink())
        throw new Error(`Link in packaging path: ${current}`);
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
  }
}

export function packageServer({
  binary,
  catalog,
  out,
  beforeInstall = () => {},
}) {
  const names = [path.basename(binary), "catalog.db"];
  if (new Set(names).size !== 2) throw new Error("Package filenames collide");
  for (const source of [binary, catalog]) {
    noLinks(source);
    if (!statSync(source).isFile())
      throw new Error(`Not a regular file: ${source}`);
  }
  noLinks(out);
  mkdirSync(out, { recursive: true });
  for (const name of names) {
    const destination = path.join(out, name);
    noLinks(destination);
    try {
      if (!lstatSync(destination).isFile())
        throw new Error(`Not a regular file: ${destination}`);
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
  }
  // Staging is inside the destination volume so renames do not cross devices.
  const stage = mkdtempSync(path.join(out, ".server-package-"));
  const installed = [];
  const backedUp = [];
  let preserveStage = false;
  try {
    for (let i = 0; i < names.length; i++)
      copyFileSync([binary, catalog][i], path.join(stage, names[i]));
    beforeInstall();
    for (const name of names) {
      const target = path.join(out, name);
      noLinks(target);
      try {
        if (!lstatSync(target).isFile())
          throw new Error("Not a regular file: " + target);
        renameSync(target, path.join(stage, `${name}.backup`));
        backedUp.push(name);
      } catch (error) {
        if (error.code !== "ENOENT") throw error;
      }
      renameSync(path.join(stage, name), target);
      installed.push(name);
    }
  } catch (error) {
    try {
      for (const name of installed.reverse()) rmSync(path.join(out, name));
      for (const name of backedUp.reverse())
        renameSync(path.join(stage, `${name}.backup`), path.join(out, name));
    } catch (rollbackError) {
      preserveStage = true;
      throw new AggregateError(
        [error, rollbackError],
        `Packaging failed; recovery files retained in ${stage}`,
      );
    }
    throw error;
  } finally {
    if (!preserveStage) rmSync(stage, { recursive: true, force: true });
  }
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const exe = process.platform === "win32" ? ".exe" : "";
  const out = path.join(repo, "release/server");
  packageServer({
    binary: path.join(repo, "target/release", `pokeverse-server${exe}`),
    catalog: catalogDb,
    out,
  });
  console.log(
    `Server release in ${path.relative(repo, out)}: pokeverse-server${exe}, catalog.db`,
  );
  console.log(
    "Start it with --catalog pointing at that catalog.db (see docs/server.md).",
  );
}
