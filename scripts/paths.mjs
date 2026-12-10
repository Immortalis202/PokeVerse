// Repository locations shared by the build and check scripts, so they move
// together. Paths are relative to the repository root unless noted.
import path from "node:path";

export const repo = path.resolve(import.meta.dirname, "..");
/** The desktop client: React UI, its public assets and the Tauri shell. */
export const DESKTOP = "apps/desktop";
export const PUBLIC = "apps/desktop/public";
export const DESKTOP_SRC = "apps/desktop/src";
/** Generated catalog shared by both applications (not tracked). */
export const RESOURCES = "resources";
export const CATALOG_DB = "resources/catalog.db";
/** Absolute path of the generated catalog, whatever the working directory. */
export const catalogDb = path.join(repo, CATALOG_DB);
