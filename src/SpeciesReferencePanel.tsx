import { useEffect, useState, type ReactNode } from "react";
import { api } from "./api";
import { Sprite, Types } from "./CatalogVisuals";
import { SpeciesCardHeader } from "./SpeciesStatCard";
import type { CompendiumDetail } from "./bindings/CompendiumDetail";
import type { CompendiumReference } from "./bindings/CompendiumReference";

export default function SpeciesReferencePanel({
  entry,
  children,
  hideProfile = false,
}: {
  entry: Record<string, unknown>;
  children: ReactNode;
  hideProfile?: boolean;
}) {
  return (
    <article className="species-sheet-card species-reference-card">
      <SpeciesCardHeader entry={entry} />
      <div
        className={`species-reference-body ${hideProfile ? "species-reference-full" : ""}`}
      >
        {!hideProfile && (
          <aside className="species-reference-profile">
            <div
              className="species-portrait"
              data-habitat={
                [entry.Type1, entry.Type2].includes("Ice") ? "snow" : "field"
              }
            >
              <Sprite entry={entry} trim />
            </div>
            <div className="species-ecology">
              <h3>{String(entry.DexCategory ?? "")}</h3>
              <p>{String(entry.DexDescription ?? "")}</p>
              <small>
                Suggested rank ·{" "}
                {String(entry.RecommendedRank ?? "Not recorded")}
              </small>
            </div>
          </aside>
        )}
        <div className="species-reference-content">{children}</div>
      </div>
    </article>
  );
}

export function SpeciesAbilities({
  references,
  onSelect,
}: {
  references: CompendiumReference[];
  onSelect: (ref: CompendiumReference) => void;
}) {
  const [records, setRecords] = useState<
    Record<string, CompendiumDetail | null>
  >({});
  const [loading, setLoading] = useState(true);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const abilities = references.filter((ref) => ref.kind === "abilities");
  useEffect(() => {
    let cancelled = false;
    setRecords({});
    setLoading(true);
    setFailed(false);
    const ids = [
      ...new Set(
        references
          .filter((ref) => ref.kind === "abilities" && ref.id)
          .map((ref) => ref.id!),
      ),
    ];
    Promise.allSettled(
      ids.map(
        async (id) =>
          [id, await api.compendiumDetail("abilities", id)] as const,
      ),
    ).then((results) => {
      if (cancelled) return;
      setRecords(
        Object.fromEntries(
          results.flatMap((result) =>
            result.status === "fulfilled" ? [result.value] : [],
          ),
        ),
      );
      setFailed(results.some((result) => result.status === "rejected"));
      setLoading(false);
    });
    return () => {
      cancelled = true;
    };
  }, [references, attempt]);
  if (!abilities.length) return <p>No abilities recorded.</p>;
  return (
    <div className="species-ability-cards" aria-busy={loading}>
      {failed && (
        <p role="alert">
          Some ability details could not be loaded.{" "}
          <button onClick={() => setAttempt((value) => value + 1)}>
            Retry
          </button>
        </p>
      )}
      {abilities.map((ref, index) => {
        const record = ref.id ? records[ref.id]?.entry : undefined;
        return (
          <section
            className="species-ability-card"
            key={`${ref.role}-${ref.id ?? ref.name}-${index}`}
          >
            <header>
              <h3>
                {ref.id ? (
                  <button
                    className="reference-link"
                    onClick={() => onSelect(ref)}
                  >
                    {ref.name}
                  </button>
                ) : (
                  ref.name
                )}
              </h3>
              <small>{ref.role} ability</small>
            </header>
            {record ? (
              <>
                <p className="species-ability-description">
                  {String(record.Description || "No description recorded.")}
                </p>
                <h4>Effect</h4>
                <p>{String(record.Effect || "No effect recorded.")}</p>
                <Types entry={record} />
              </>
            ) : (
              <p role={loading ? "status" : undefined}>
                {ref.issue ??
                  (loading
                    ? "Loading ability details…"
                    : "Ability details unavailable.")}
              </p>
            )}
          </section>
        );
      })}
    </div>
  );
}
