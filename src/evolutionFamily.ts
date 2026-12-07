import type { CompendiumDetail } from "./bindings/CompendiumDetail";
import type { CompendiumReference } from "./bindings/CompendiumReference";
export type EvolutionEdge = {
  from: string;
  to: string;
  variants: Record<string, unknown>[];
};
export type EvolutionFamily = {
  nodes: Map<string, Record<string, unknown>>;
  edges: EvolutionEdge[];
  unresolved: CompendiumReference[];
  warnings: string[];
};
export function requirementFields(requirements: Record<string, unknown>) {
  return Object.fromEntries(
    Object.entries(requirements).filter(
      ([key, value]) =>
        !["From", "To"].includes(key) && value !== null && value !== "",
    ),
  );
}
const signature = (value: Record<string, unknown>) =>
  JSON.stringify(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)));
export async function loadEvolutionFamily(
  seed: CompendiumDetail,
  load: (id: string) => Promise<CompendiumDetail | null>,
  cancelled = () => false,
): Promise<EvolutionFamily> {
  const family: EvolutionFamily = {
    nodes: new Map(),
    edges: [],
    unresolved: [],
    warnings: [],
  };
  const seedId = String(seed.entry.AppId ?? "");
  const queue = [seedId];
  const visited = new Set<string>();
  const details = new Map([[seedId, seed]]);
  while (queue.length && !cancelled()) {
    const id = queue.shift()!;
    if (visited.has(id)) continue;
    visited.add(id);
    let detail = details.get(id);
    if (!detail) {
      try {
        detail = (await load(id)) ?? undefined;
      } catch {
        family.warnings.push(
          `Could not load evolution details for ${family.nodes.get(id)?.Name ?? id}.`,
        );
      }
    }
    if (!detail) {
      if (!family.warnings.length)
        family.warnings.push(
          `Evolution details unavailable for ${family.nodes.get(id)?.Name ?? id}.`,
        );
      continue;
    }
    family.nodes.set(id, detail.entry);
    for (const ref of detail.references.filter(
      (ref) =>
        ref.kind === "species" &&
        ["Evolution", "Pre-evolution"].includes(ref.role),
    )) {
      if (!ref.id) {
        family.unresolved.push(ref);
        continue;
      }
      if (!family.nodes.has(ref.id))
        family.nodes.set(
          ref.id,
          ref.summary ?? { Name: ref.name, AppId: ref.id },
        );
      const from = ref.role === "Pre-evolution" ? ref.id : id;
      const to = ref.role === "Pre-evolution" ? id : ref.id;
      let edge = family.edges.find(
        (edge) => edge.from === from && edge.to === to,
      );
      if (!edge) {
        edge = { from, to, variants: [] };
        family.edges.push(edge);
      }
      const requirements = requirementFields(ref.requirements);
      if (
        !edge.variants.some(
          (variant) => signature(variant) === signature(requirements),
        )
      )
        edge.variants.push(requirements);
      if (!visited.has(ref.id)) queue.push(ref.id);
    }
  }
  return family;
}
