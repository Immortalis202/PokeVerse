import { useRef } from "react";
import type { CompendiumReference } from "./bindings/CompendiumReference";
import type { SpeciesSummary } from "./catalog";
import { Sprite, Types } from "./CatalogVisuals";
import VirtualCatalogList from "./VirtualCatalogList";

export default function AbilityPokemonList({
  references,
  onSelect,
}: {
  references: CompendiumReference[];
  onSelect: (reference: CompendiumReference) => void;
}) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const pokemon = references.filter(
    (ref) => ref.kind === "species" && ref.id && ref.summary,
  );
  const byId = new Map(pokemon.map((ref) => [ref.id, ref]));
  const entries = pokemon.map(
    (ref) =>
      ({ ...ref.summary, AppId: ref.id, Name: ref.name }) as SpeciesSummary,
  );
  return (
    <section
      className="ability-pokemon-section"
      aria-labelledby="ability-pokemon-heading"
    >
      <header>
        <h3 id="ability-pokemon-heading">Pokémon with this ability</h3>
        <span>{entries.length} species and forms</span>
      </header>
      {entries.length ? (
        <div
          className="ability-pokemon-scroll"
          ref={scrollRef}
          role="region"
          aria-label="Pokémon with this ability"
          tabIndex={0}
        >
          <VirtualCatalogList
            entries={entries}
            species={false}
            compact
            scrollRef={scrollRef}
            renderEntry={(entry) => {
              const ref = byId.get(entry.AppId)!;
              return (
                <button
                  className="ability-pokemon-card"
                  onClick={() => onSelect(ref)}
                >
                <Sprite entry={ref.summary!} trim />
                  <span className="ability-pokemon-name">
                    <strong>{ref.name}</strong>
                    <small>
                      #{String(ref.summary!.DexID)} · {ref.role}
                    </small>
                  </span>
                  <Types entry={ref.summary!} />
                </button>
              );
            }}
          />
        </div>
      ) : (
        <p>No Pokémon recorded with this ability.</p>
      )}
    </section>
  );
}
