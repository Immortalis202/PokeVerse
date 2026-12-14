// Read-only Gap 5D proof: one JSON-audit result changed; source and ledger intact.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const baseline = "48c982d";
const read = (p) => readFileSync(resolve(root, p));
const json = (p) => JSON.parse(read(p).toString("utf8"));
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const normalized = (bytes) => bytes.toString("utf8").replace(/\r\n/g, "\n");
const prior = (p) =>
  execFileSync("git", ["show", `${baseline}:${p}`], {
    cwd: root,
    maxBuffer: 64 * 1024 * 1024,
  });
const path = "rules/move-json-audit.json";
const old = JSON.parse(prior(path).toString("utf8"));
const now = json(path);
const expected = {
  verified: 846,
  gap: 0,
  deferred: 2,
  excluded: 44,
  unresolved: 0,
};
assert.equal(now.moves.length, 892);
assert.equal(new Set(now.moves.map((r) => r.source)).size, 892);
const counts = Object.fromEntries(Object.keys(expected).map((k) => [k, 0]));
const previous = new Map(old.moves.map((r) => [r.source, r]));
const changed = [];
for (const row of now.moves) {
  assert.ok(row.result in counts, row.source);
  counts[row.result]++;
  assert.ok(row.source.startsWith("Pokerole-Data/v3.0/Moves/"));
  const bytes = readFileSync(resolve(root, "..", row.source));
  assert.equal(hash(bytes), row.sha256, row.source);
  const source = JSON.parse(bytes.toString("utf8"));
  assert.equal(source.Name, row.name, row.source);
  for (const [field, value] of Object.entries(row.json)) {
    // The historical audit represents an absent metadata object as {}.
    const actual =
      source[field] ??
      (["Attributes", "AddedEffects"].includes(field) ? {} : undefined);
    assert.deepEqual(actual, value, `${row.source} ${field}`);
  }
  const before = previous.get(row.source);
  assert.ok(before, row.source);
  if (before.result !== row.result) changed.push(row.name);
  if (row.name !== "Lucky Chant") assert.deepEqual(row, before, row.source);
  else {
    assert.equal(before.result, "gap");
    assert.equal(row.result, "verified");
    const allowed = new Set([
      "result",
      "implementation_refs",
      "test_evidence",
      "follow_up",
    ]);
    for (const key of Object.keys(before))
      if (!allowed.has(key)) {
        assert.deepEqual(row[key], before[key], `Lucky Chant original ${key}`);
      }
    assert.deepEqual(
      row.implementation_refs.slice(0, before.implementation_refs.length),
      before.implementation_refs,
    );
    assert.deepEqual(
      row.test_evidence.slice(0, before.test_evidence.length),
      before.test_evidence,
    );
    assert.equal(row.follow_up.commit, baseline);
  }
}
assert.deepEqual(changed, ["Lucky Chant"]);
assert.deepEqual(counts, expected);
assert.deepEqual(now.counts, expected);
for (const key of Object.keys(old))
  if (!["moves", "counts", "follow_up_through"].includes(key)) {
    assert.deepEqual(now[key], old[key], key);
  }
for (const name of ["Tera Blast", "Tera Starstorm"]) {
  assert.equal(now.moves.find((r) => r.name === name).result, "deferred");
}
const ledgerPath = "rules/move-card-completion.json";
assert.equal(
  normalized(read(ledgerPath)),
  normalized(prior(ledgerPath)),
  "whole-card ledger unchanged",
);
const ledger = json(ledgerPath);
assert.equal(ledger.state, "semantic-review-in-progress");
assert.equal(ledger.moves.filter((r) => r.semantic_review_complete).length, 0);
const evidence = json("docs/LUCKY-CHANT-5D-EVIDENCE.json");
assert.equal(
  hash(normalized(read(evidence.inventory))),
  evidence.inventory_sha256,
);
const names = normalized(read(evidence.inventory))
  .split("\n")
  .filter(
    (line) =>
      line.startsWith("| ") &&
      !line.startsWith("| Pool") &&
      !line.startsWith("| ---"),
  )
  .map((line) => line.split("|")[1].trim());
assert.equal(names.length, 71);
assert.equal(evidence.rows.length, names.length);
const statuses = {};
for (const [i, row] of evidence.rows.entries()) {
  assert.equal(row.inventory_row, i + 1);
  assert.equal(row.pool, names[i]);
  assert.ok(
    [
      "covered",
      "covered-by-harmful-skip-ruling",
      "outside-success-reroll-scope",
      "gm-adjudicated",
    ].includes(row.status),
  );
  assert.ok(row.rationale);
  if (row.status.startsWith("covered")) assert.ok(row.tests.length, row.pool);
  for (const test of row.tests) {
    assert.ok(
      normalized(read(test.file)).includes(`fn ${test.test}(`),
      test.test,
    );
  }
  statuses[row.status] = (statuses[row.status] || 0) + 1;
}
assert.deepEqual(statuses, evidence.status_counts);
for (const [p, digest] of Object.entries(evidence.runtime_fingerprints)) {
  assert.equal(hash(normalized(read(p))), digest, `runtime drift: ${p}`);
  assert.equal(
    normalized(read(p)),
    normalized(prior(p)),
    `runtime changed after 5C: ${p}`,
  );
}
console.log(
  "PASS: 892 raw source hashes, names and JSON fields; 891 other audit records unchanged.",
);
console.log(
  "PASS: Lucky Chant alone gap -> verified; 846 verified / 0 gaps / 2 deferred / 44 excluded / 0 unresolved.",
);
console.log(
  "PASS: 71 inventory dispositions, referenced test definitions and unchanged 5C runtime fingerprints.",
);
console.log(
  "PASS: whole-card ledger unchanged; 0 certifications; closure intentionally remains incomplete.",
);
