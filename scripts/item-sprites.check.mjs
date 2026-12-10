import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DESKTOP_SRC, PUBLIC } from "./paths.mjs";

const root = new URL("../", import.meta.url);
const sprites = JSON.parse(
  readFileSync(new URL(`${DESKTOP_SRC}/item-sprites.json`, root)),
);
const coverage = JSON.parse(
  readFileSync(new URL(`${PUBLIC}/compendium/items/coverage.json`, root)),
);

test("every mapped item sprite is bundled as a PNG with a source file page", () => {
  assert.equal(Object.keys(sprites).length, coverage.matched);
  assert.equal(coverage.matched + coverage.missing.length, coverage.total);
  assert.match(sprites.Abomasite.source, /Bag_Abomasite_Champs_Sprite/);
  for (const sprite of Object.values(sprites)) {
    assert.match(sprite.src, /^\/compendium\/items\/[a-z0-9-]+\.png$/);
    assert.match(
      sprite.source,
      /^https:\/\/archives\.bulbagarden\.net\/wiki\/File:/,
    );
    const bytes = readFileSync(new URL(`public${sprite.src}`, root));
    assert.equal(
      bytes.subarray(0, 8).toString("hex"),
      "89504e470d0a1a0a",
      sprite.src,
    );
  }
});
