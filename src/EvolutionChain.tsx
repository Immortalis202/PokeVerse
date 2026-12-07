import { useEffect, useState } from "react";
import { api } from "./api";
import { Sprite } from "./CatalogVisuals";
import type { CompendiumDetail } from "./bindings/CompendiumDetail";
import type { CompendiumReference } from "./bindings/CompendiumReference";
import { loadEvolutionFamily, type EvolutionFamily } from "./evolutionFamily";
import "./evolution-chain.css";
const cache = new Map<string, Promise<CompendiumDetail | null>>();
function load(id: string) {
  if (!cache.has(id))
    cache.set(
      id,
      api.compendiumDetail("species", id).catch((error) => {
        cache.delete(id);
        throw error;
      }),
    );
  return cache.get(id)!;
}
const display = (value: unknown): string =>
  typeof value === "object" && value !== null
    ? JSON.stringify(value)
    : String(value);
export default function EvolutionChain({
  detail,
  onSelect,
  compact = false,
}: {
  detail: CompendiumDetail;
  onSelect: (ref: CompendiumReference) => void;
  compact?: boolean;
}) {
  const [family, setFamily] = useState<EvolutionFamily | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let cancelled = false;
    setFamily(null);
    setError("");
    loadEvolutionFamily(detail, load, () => cancelled)
      .then((value) => {
        if (!cancelled) setFamily(value);
      })
      .catch(() => {
        if (!cancelled) setError("Evolution family could not be loaded.");
      });
    return () => {
      cancelled = true;
    };
  }, [detail]);
  if (error) return <p role="alert">{error}</p>;
  if (!family) return <p role="status">Loading evolution family…</p>;
  const current = String(detail.entry.AppId ?? "");
  const covered = new Set<string>();
  function branch(id: string, path: Set<string>): React.ReactNode {
    const entry = family!.nodes.get(id)!;
    covered.add(id);
    const cycle = path.has(id);
    const nextPath = new Set([...path, id]);
    const outgoing = cycle
      ? []
      : family!.edges.filter((edge) => edge.from === id);
    return (
      <div className="evolution-branch" key={id}>
        <button
          className={`evolution-node ${id === current ? "current" : ""}`}
          aria-current={id === current ? "true" : undefined}
          onClick={() =>
            onSelect({
              kind: "species",
              name: String(entry.Name),
              role: "Evolution family",
              id,
              summary: entry,
              requirements: {},
              issue: null,
            })
          }
        >
          <Sprite entry={entry} />
          <strong>{String(entry.Name)}</strong>
          <small>#{String(entry.DexID ?? "—")}</small>
        </button>
        {cycle && (
          <small className="warning-text">
            Cycle in recorded evolution data
          </small>
        )}
        {!!outgoing.length && (
          <div className="evolution-children">
            {outgoing.map((edge) => (
              <div className="evolution-route" key={edge.to}>
                <div className="evolution-connector">
                  <span className="evolution-arrow" aria-label="evolves to">
                    ⟶
                  </span>
                  <div className="evolution-requirements">
                    {edge.variants.map((variant, index) => (
                      <div key={index}>
                        {index > 0 && <small>Also recorded</small>}
                        {Object.keys(variant).length ? (
                          Object.entries(variant).map(([key, value]) => (
                            <span key={key}>
                              <b>{key}:</b> {display(value)}
                            </span>
                          ))
                        ) : (
                          <span>Requirements not recorded</span>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
                {branch(edge.to, nextPath)}
              </div>
            ))}
          </div>
        )}
      </div>
    );
  }
  const roots = [...family.nodes.keys()].filter(
    (id) => !family.edges.some((edge) => edge.to === id),
  );
  const trees = roots.map((id) => branch(id, new Set()));
  for (const id of family.nodes.keys())
    if (!covered.has(id)) trees.push(branch(id, new Set()));
  return (
    <section
      className={`evolution-chain ${compact ? "compact" : ""}`}
      aria-label="Evolution family"
    >
      <div className="evolution-scroll" tabIndex={0}>
        {trees}
      </div>
      {!family.edges.length && <p className="muted">No evolutions recorded.</p>}
      {family.unresolved.map((ref, index) => (
        <p className="warning-text" key={index}>
          {ref.role}: {ref.name} — {ref.issue ?? "Unresolved reference"}
          {Object.entries(ref.requirements).map(([key, value]) => (
            <span className="evolution-unresolved-field" key={key}>
              {key}: {display(value)}
            </span>
          ))}
        </p>
      ))}
      {family.warnings.map((warning) => (
        <p className="warning-text" key={warning}>
          {warning}
        </p>
      ))}
    </section>
  );
}
