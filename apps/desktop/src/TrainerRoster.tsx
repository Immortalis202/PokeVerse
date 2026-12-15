import {
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { Copy, MoreHorizontal, Plus } from "lucide-react";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog } from "./catalog";
import { ranks } from "./catalog";
import { Sprite } from "./CatalogVisuals";
import { pokemonTypeVisual } from "./pokemonTypeVisuals";
import { genderLabel } from "./sheets";
import "./TrainerRoster.css";

export default function TrainerRoster({
  trainer,
  pokemon,
  catalog,
  onPokemon,
  onAdd,
  onCopy,
  onSwap,
  busy,
}: {
  trainer: Sheet;
  pokemon: Sheet[];
  catalog: Catalog;
  onPokemon: (sheet: Sheet) => void;
  onAdd: () => void;
  onCopy?: () => void;
  onSwap: (a: string, b: string) => void;
  busy: boolean;
}) {
  const [search, setSearch] = useState("");
  const [type, setType] = useState("");
  const [rank, setRank] = useState("");
  const [menu, setMenu] = useState<string | null>(null);
  const [menuPosition, setMenuPosition] = useState({ left: 0, top: 0 });
  const menuButton = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    if (!menu) return;
    function closeOutside(event: PointerEvent) {
      if (
        !(event.target instanceof Element) ||
        !event.target.closest(".trainer-roster-menu, .trainer-roster-more")
      )
        setMenu(null);
    }
    function escape(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setMenu(null);
        menuButton.current?.focus();
      }
    }
    function closeOnScroll(event: Event) {
      if (
        !(event.target instanceof Element) ||
        !event.target.closest(".trainer-roster-menu")
      )
        setMenu(null);
    }
    document.addEventListener("pointerdown", closeOutside);
    document.addEventListener("keydown", escape);
    document.addEventListener("scroll", closeOnScroll, true);
    window.addEventListener("resize", closeOnScroll);
    return () => {
      document.removeEventListener("pointerdown", closeOutside);
      document.removeEventListener("keydown", escape);
      document.removeEventListener("scroll", closeOnScroll, true);
      window.removeEventListener("resize", closeOnScroll);
    };
  }, [menu]);
  const [dragged, setDragged] = useState<string | null>(null);
  const [target, setTarget] = useState<string | null>(null);
  const id = useId();
  const editable = !busy && !trainer.archived;
  const live = pokemon.filter((p) => !p.archived);
  const archived = pokemon.filter((p) => p.archived);
  const { speciesById, types } = useMemo(
    () => ({
      speciesById: new Map(catalog.species.map((s) => [s.AppId, s])),
      types: [
        ...new Set(
          catalog.species.flatMap((s) => [s.Type1, s.Type2]).filter(Boolean),
        ),
      ].sort(),
    }),
    [catalog.species],
  );
  const speciesFor = (p: Sheet) => speciesById.get(p.species_id ?? "");
  const term = search.trim().toLocaleLowerCase();
  function matches(p: Sheet) {
    const species = speciesFor(p);
    return (
      (!term ||
        `${p.name} ${species?.Name ?? ""}`
          .toLocaleLowerCase()
          .includes(term)) &&
      (!type || species?.Type1 === type || species?.Type2 === type) &&
      (!rank || p.rank === rank)
    );
  }
  function swap(a: string, b: string) {
    if (
      editable &&
      a !== b &&
      live.some((p) => p.id === a) &&
      live.some((p) => p.id === b)
    )
      onSwap(a, b);
    setMenu(null);
    setDragged(null);
    setTarget(null);
  }
  function panel(title: string, entries: Sheet[], section: string) {
    const shown = entries.filter(matches);
    return (
      <section
        className={`trainer-roster-panel trainer-roster-${section}`}
        aria-labelledby={`${id}-${section}`}
      >
        <header>
          <h3 id={`${id}-${section}`}>{title}</h3>
          <span>
            {section === "active" ? `${entries.length} / 6` : entries.length}
          </span>
        </header>
        <div className="trainer-roster-list">
          {shown.map((p) => {
            const species = speciesFor(p);
            const movable = editable && !p.archived;
            return (
              <div
                key={p.id}
                data-pokemon-id={p.id}
                className={`trainer-roster-row${target === p.id ? " is-drop-target" : ""}${dragged === p.id ? " is-dragging" : ""}`}
                draggable={movable}
                onDragStart={(event) => {
                  if (!movable) {
                    event.preventDefault();
                    return;
                  }
                  event.dataTransfer.setData(
                    "application/x-pokeverse-pokemon",
                    p.id,
                  );
                  event.dataTransfer.effectAllowed = "move";
                  setDragged(p.id);
                }}
                onDragEnd={() => {
                  setDragged(null);
                  setTarget(null);
                }}
                onDragOver={(event) => {
                  if (movable && dragged && dragged !== p.id) {
                    event.preventDefault();
                    event.dataTransfer.dropEffect = "move";
                    setTarget(p.id);
                  }
                }}
                onDragLeave={() =>
                  setTarget((value) => (value === p.id ? null : value))
                }
                onDrop={(event) => {
                  event.preventDefault();
                  if (movable)
                    swap(
                      event.dataTransfer.getData(
                        "application/x-pokeverse-pokemon",
                      ),
                      p.id,
                    );
                }}
              >
                <button
                  type="button"
                  className="trainer-roster-detail"
                  onClick={() => onPokemon(p)}
                  title={`${species?.Name ?? p.name} · #${species?.DexID ?? "—"} · ${genderLabel(p)} · TP ${p.workflow?.training_points ?? p.xp}`}
                >
                  <span className="trainer-roster-art" aria-hidden="true">
                    <Sprite entry={species ?? { Name: p.name }} trim />
                  </span>
                  <span className="trainer-roster-name">
                    <strong>{p.name}</strong>
                    <small>
                      {ranks.includes(p.rank) && (
                        <img
                          src={`/rank-balls/${p.rank.toLowerCase()}.png`}
                          alt=""
                        />
                      )}
                      {p.rank}
                    </small>
                  </span>
                  <span className="trainer-roster-types">
                    {[species?.Type1, species?.Type2]
                      .filter(Boolean)
                      .map((value, i) => (
                        <span
                          key={i}
                          style={
                            {
                              "--roster-type":
                                pokemonTypeVisual(value)?.color ??
                                "var(--muted)",
                            } as CSSProperties
                          }
                        >
                          {value}
                        </span>
                      ))}
                  </span>
                  <span className="trainer-roster-health">
                    <small>
                      {p.hp}/{p.max_hp} HP
                    </small>
                    <progress
                      aria-label={`${p.name} health`}
                      value={Math.max(0, Math.min(p.hp, p.max_hp))}
                      max={Math.max(1, p.max_hp)}
                    />
                  </span>
                </button>
                <div className="trainer-roster-actions">
                  <button
                    type="button"
                    className="trainer-roster-more"
                    aria-label={`Actions for ${p.name}`}
                    aria-expanded={menu === p.id}
                    aria-controls={`${id}-${p.id}-actions`}
                    onClick={(event) => {
                      const rect = event.currentTarget.getBoundingClientRect();
                      menuButton.current = event.currentTarget;
                      setMenuPosition({
                        left: Math.max(
                          8,
                          Math.min(rect.right - 250, window.innerWidth - 258),
                        ),
                        top: Math.max(
                          8,
                          Math.min(rect.bottom + 4, window.innerHeight - 160),
                        ),
                      });
                      setMenu(menu === p.id ? null : p.id);
                    }}
                  >
                    <MoreHorizontal size={20} />
                  </button>
                  {menu === p.id && (
                    <div
                      className="trainer-roster-menu"
                      style={menuPosition}
                      id={`${id}-${p.id}-actions`}
                    >
                      <button
                        type="button"
                        onClick={() => {
                          setMenu(null);
                          onPokemon(p);
                        }}
                      >
                        View Pokémon details
                      </button>
                      <label>
                        Swap with…
                        <select
                          aria-label={`Swap ${p.name} with`}
                          disabled={!movable || live.length < 2}
                          value=""
                          onChange={(event) => swap(p.id, event.target.value)}
                        >
                          <option value="">Choose Pokémon</option>
                          {live
                            .filter((other) => other.id !== p.id)
                            .map((other) => (
                              <option key={other.id} value={other.id}>
                                {other.name} ·{" "}
                                {live.indexOf(other) < 6
                                  ? "Active team"
                                  : "Reserve"}
                              </option>
                            ))}
                        </select>
                      </label>
                    </div>
                  )}
                </div>
              </div>
            );
          })}
          {!shown.length && (
            <p className="trainer-roster-empty">
              {entries.length
                ? "No Pokémon match these filters."
                : section === "active"
                  ? "Your active team is empty. Add a Pokémon to get started."
                  : "No Pokémon in reserve."}
            </p>
          )}
        </div>
      </section>
    );
  }
  return (
    <div className="trainer-roster">
      <div className="trainer-roster-toolbar">
        <input
          type="search"
          aria-label="Search Pokémon"
          placeholder="Search Pokémon…"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
        <select
          aria-label="Filter Pokémon by type"
          value={type}
          onChange={(event) => setType(event.target.value)}
        >
          <option value="">All types</option>
          {types.map((value) => (
            <option key={value}>{value}</option>
          ))}
        </select>
        <select
          aria-label="Filter Pokémon by rank"
          value={rank}
          onChange={(event) => setRank(event.target.value)}
        >
          <option value="">All ranks</option>
          {[...new Set([...ranks, ...pokemon.map((p) => p.rank)])].map(
            (value) => (
              <option key={value}>{value}</option>
            ),
          )}
        </select>
        <button
          type="button"
          className="trainer-roster-add"
          onClick={onAdd}
          disabled={!editable}
        >
          <Plus size={16} />
          Add Pokémon
        </button>
      </div>
      <div className="trainer-roster-columns">
        {panel("Active team", live.slice(0, 6), "active")}
        {panel("Reserve", live.slice(6), "reserve")}
      </div>
      {!!archived.length && panel("Archived Pokémon", archived, "archived")}
      {onCopy && (
        <div className="trainer-roster-footer">
          <button type="button" onClick={onCopy} disabled={busy}>
            <Copy size={14} />
            Copy trainer and squad
          </button>
        </div>
      )}
    </div>
  );
}
