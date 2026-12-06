import { expect, it } from "vitest";
import { loadEvolutionFamily } from "./evolutionFamily";
import type { CompendiumDetail } from "./bindings/CompendiumDetail";
import type { CompendiumReference } from "./bindings/CompendiumReference";
const ref = (
  id: string | null,
  role: string,
  requirements = {},
): CompendiumReference => ({
  kind: "species",
  id,
  role,
  name: id ?? "Ambiguous",
  summary: { AppId: id, Name: id },
  requirements,
  issue: id ? null : "Ambiguous name",
});
const detail = (
  id: string,
  references: CompendiumReference[],
): CompendiumDetail => ({
  kind: "species",
  entry: { AppId: id, Name: id },
  references,
  warnings: [],
});
it("loads ancestors, sibling branches and exact form IDs from a final evolution", async () => {
  const entries = {
    root: detail("root", [
      ref("middle", "Evolution", {
        To: "middle",
        Kind: "Level",
        Speed: "Medium",
      }),
      ref("sibling", "Evolution", { Item: "Stone" }),
    ]),
    middle: detail("middle", [
      ref("root", "Pre-evolution", {
        From: "root",
        Kind: "Level",
        Speed: "Medium",
      }),
      ref("final", "Evolution"),
    ]),
    final: detail("final", [
      ref("middle", "Pre-evolution"),
      ref("mega-final", "Evolution", { Kind: "Form", Item: "Venusaurite" }),
    ]),
    sibling: detail("sibling", []),
    "mega-final": detail("mega-final", [
      ref("final", "Pre-evolution", { Kind: "Form", Item: "Venusaurite" }),
    ]),
  };
  const family = await loadEvolutionFamily(
    entries.final,
    async (id) => entries[id as keyof typeof entries],
  );
  expect([...family.nodes.keys()].sort()).toEqual(Object.keys(entries).sort());
  expect(
    family.edges.find((edge) => edge.from === "root" && edge.to === "middle")
      ?.variants,
  ).toEqual([{ Kind: "Level", Speed: "Medium" }]);
  expect(
    family.edges.find((edge) => edge.to === "mega-final")?.variants,
  ).toEqual([{ Kind: "Form", Item: "Venusaurite" }]);
});
it("preserves requirement variants and unknown fields and terminates cycles without guessing missing identities", async () => {
  const a = detail("a", [
    ref("b", "Evolution", { Game: "A", Unusual: "kept" }),
    ref(null, "Evolution"),
    ref("gone", "Evolution"),
  ]);
  const b = detail("b", [
    ref("a", "Pre-evolution", { Game: "B" }),
    ref("a", "Evolution"),
  ]);
  let calls = 0;
  const family = await loadEvolutionFamily(a, async (id) => {
    calls++;
    return id === "b" ? b : null;
  });
  expect(calls).toBe(2);
  expect(
    family.edges.find((edge) => edge.from === "a" && edge.to === "b")?.variants,
  ).toEqual([{ Game: "A", Unusual: "kept" }, { Game: "B" }]);
  expect(family.unresolved).toHaveLength(1);
  expect(family.nodes.has("Ambiguous")).toBe(false);
  expect(family.warnings).toHaveLength(1);
});
it("stops loading when cancelled", async () => {
  let calls = 0;
  await loadEvolutionFamily(
    detail("a", [ref("b", "Evolution")]),
    async () => {
      calls++;
      return null;
    },
    () => true,
  );
  expect(calls).toBe(0);
});
