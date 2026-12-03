import { useEffect, useId, useState } from "react";
import type { CSSProperties } from "react";
import {
  Check,
  ChevronRight,
  Circle,
  Crosshair,
  Flame,
  Droplets,
  Leaf,
  Zap,
  Snowflake,
  Mountain,
  Wind,
  Bug,
  Skull,
  Ghost,
  Moon,
  Heart,
  Shield,
  Sparkles,
  Swords,
  Users,
} from "lucide-react";

function NormalTypeIcon() {
  return (
    <svg viewBox="0 0 32 32" className="move-type-normal">
      <path
        d="M16 1 19 11 27 5 22 14 32 16 22 19 27 28 18 22 16 32 13 22 4 28 10 19 0 16 10 13 5 4 13 10Z"
        fill="currentColor"
        stroke="none"
      />
    </svg>
  );
}
function PsychicTypeIcon() {
  return (
    <svg
      viewBox="0 0 32 32"
      className="move-type-psychic"
      fill="none"
      stroke="currentColor"
      strokeWidth="3"
    >
      <circle cx="16" cy="16" r="12" />
      <circle cx="16" cy="16" r="6" />
      <circle cx="16" cy="16" r="1" fill="currentColor" />
    </svg>
  );
}

const moveTypes = {
  electric: { icon: Zap, color: "#ffd139" },
  normal: { icon: NormalTypeIcon, color: "#d8dbe8" },
  psychic: { icon: PsychicTypeIcon, color: "#da76f3" },
  fire: { icon: Flame, color: "#fa9060" },
  water: { icon: Droplets, color: "#73bbff" },
  grass: { icon: Leaf, color: "#77d59b" },
  ice: { icon: Snowflake, color: "#8de1e8" },
  fighting: { icon: Swords, color: "#ef987c" },
  poison: { icon: Skull, color: "#c990e9" },
  ground: { icon: Mountain, color: "#d4b481" },
  flying: { icon: Wind, color: "#b3c5fa" },
  bug: { icon: Bug, color: "#b4d576" },
  rock: { icon: Mountain, color: "#c8bd90" },
  ghost: { icon: Ghost, color: "#b69bea" },
  dragon: { icon: Flame, color: "#a69bff" },
  dark: { icon: Moon, color: "#b0a4ca" },
  steel: { icon: Shield, color: "#b1cad4" },
  fairy: { icon: Heart, color: "#f5a8d7" },
};
import { api, errorOf } from "./api";
import type { Catalog, Move, MoveSummary } from "./catalog";
import "./MoveCards.css";

const catalogPageSize = 8;
const moveDetails = new WeakMap<Catalog, Map<string, Promise<Move | null>>>();

function findMove(catalog: Catalog, name: string) {
  if (!name) return undefined;
  return (
    catalog.moves.find((move) => move.Name === name) ??
    catalog.moves.find((move) => move.LegacyNames?.includes(name))
  );
}

function loadMove(catalog: Catalog, id: string) {
  let entries = moveDetails.get(catalog);
  if (!entries) {
    entries = new Map();
    moveDetails.set(catalog, entries);
  }
  const cached = entries.get(id);
  if (cached) return cached;
  const request = api.catalogEntry<Move>("moves", id);
  entries.set(id, request);
  request.catch(() => entries.delete(id));
  return request;
}

function useMoveDetailById(catalog: Catalog, id: string | undefined) {
  const [result, setResult] = useState<
    | { catalog: Catalog; id: string; move: Move | null; error: string }
    | undefined
  >();
  useEffect(() => {
    if (!id) return;
    let stale = false;
    loadMove(catalog, id).then(
      (move) => {
        if (!stale) setResult({ catalog, id, move, error: "" });
      },
      (error) => {
        if (!stale)
          setResult({ catalog, id, move: null, error: errorOf(error).message });
      },
    );
    return () => {
      stale = true;
    };
  }, [catalog, id]);
  return result?.catalog === catalog && result.id === id ? result : undefined;
}

export function useBattleMoveDetail(catalog: Catalog, name: string) {
  return useMoveDetailById(catalog, findMove(catalog, name)?.AppId)?.move;
}

export function useBattleMoveTarget(catalog: Catalog, name: string) {
  const id = findMove(catalog, name)?.AppId;
  const result = useMoveDetailById(catalog, id);
  return { loading: !!id && !result, move: result?.move };
}

function MoveCard({
  catalog,
  name,
  entry,
  selected,
  onSelect,
  opensDialog,
  initialHighlight,
}: {
  catalog: Catalog;
  name: string;
  entry?: MoveSummary;
  selected: boolean;
  onSelect: (name: string, opener: HTMLButtonElement) => void;
  opensDialog: boolean;
  initialHighlight: boolean;
}) {
  const type = moveTypes[entry?.Type.toLowerCase() as keyof typeof moveTypes];
  const TypeIcon = type?.icon ?? Circle;
  const mechanicsId = useId();
  const tagsId = useId();
  const result = useMoveDetailById(catalog, entry?.AppId);
  const move = result?.move;
  const accuracy = [move?.Accuracy1, move?.Accuracy2]
    .filter(Boolean)
    .join(" + ");
  const damage = [move?.Damage1, move?.Damage2, move?.Power || null]
    .filter(Boolean)
    .join(" + ");
  return (
    <button
      type="button"
      className="move-card"
      data-initial-highlight={initialHighlight || undefined}
      data-selected={selected || undefined}
      style={{ "--move-type-color": type?.color ?? "#d8dbe8" } as CSSProperties}
      aria-label={name}
      aria-pressed={opensDialog ? undefined : selected}
      aria-haspopup={opensDialog ? "dialog" : undefined}
      aria-describedby={entry ? `${tagsId} ${mechanicsId}` : mechanicsId}
      onClick={(event) => onSelect(name, event.currentTarget)}
    >
      <span className="move-card-heading">
        <span className="move-card-medallion" aria-hidden="true">
          <TypeIcon />
        </span>
        <strong>{name}</strong>
        {entry && (
          <span className="move-card-tags" id={tagsId}>
            {[entry.Type, entry.Category].filter(Boolean).join(" · ")}
          </span>
        )}
        {selected && <Check size={15} aria-hidden="true" />}
      </span>
      <span className="move-card-body" id={mechanicsId}>
        {move ? (
          <>
            <span className="move-card-stats">
              <span className="move-card-stat">
                <Crosshair aria-hidden="true" />
                <b>Accuracy</b>
                <span>{accuracy || "\u2014"}</span>
              </span>
              <span className="move-card-stat">
                <Swords aria-hidden="true" />
                <b>Damage</b>
                <span>{damage || "\u2014"}</span>
              </span>
              <span className="move-card-stat">
                <Users aria-hidden="true" />
                <b>Target</b>
                <span>{move.Target || "\u2014"}</span>
              </span>
              <span className="move-card-stat move-card-effect">
                <Sparkles aria-hidden="true" />
                <b>Effect</b>
                <span>{move.Effect || "\u2014"}</span>
              </span>
            </span>
          </>
        ) : (
          <span className="move-card-status">
            {!entry || result
              ? result?.error || "Move details unavailable."
              : "Loading move details…"}
          </span>
        )}
      </span>
    </button>
  );
}

type MoveCardsProps = {
  catalog: Catalog;
  knownMoves: readonly string[];
  value: string;
  onChange: (name: string, opener: HTMLButtonElement) => void;
  disabled?: boolean;
  allowCatalog?: boolean;
  exclude?: string;
  clearLabel?: string;
  emptyLabel?: string;
  label?: string;
  activePokemon?: string;
  id?: string;
  opensDialog?: boolean;
};

export default function MoveCards({
  catalog,
  knownMoves,
  value,
  onChange,
  disabled,
  allowCatalog = false,
  exclude,
  clearLabel,
  emptyLabel = "No moves available.",
  label = "Choose a move",
  activePokemon,
  id,
  opensDialog = false,
}: MoveCardsProps) {
  const [catalogOpen, setCatalogOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const searchId = useId();
  const known = [...new Set(knownMoves)].filter((name) => name !== exclude);
  const selectedOverride =
    allowCatalog && value !== exclude && !known.includes(value)
      ? catalog.moves.find((move) => move.Name === value)
      : undefined;
  const search = query.trim().toLowerCase();
  const results =
    allowCatalog && catalogOpen
      ? catalog.moves.filter(
          (move) =>
            move.Name !== exclude &&
            !known.includes(move.Name) &&
            [
              move.Name,
              move.Type,
              move.Category,
              ...(move.LegacyNames ?? []),
            ].some((field) => field.toLowerCase().includes(search)),
        )
      : [];
  const currentPage = Math.min(
    page,
    Math.max(0, Math.ceil(results.length / catalogPageSize) - 1),
  );
  const start = currentPage * catalogPageSize;
  const visibleResults = results.slice(start, start + catalogPageSize);
  function card(name: string, entry = findMove(catalog, name)) {
    return (
      <MoveCard
        key={name}
        name={name}
        catalog={catalog}
        entry={entry}
        selected={value === name}
        onSelect={onChange}
        opensDialog={opensDialog}
        initialHighlight={!!activePokemon && !value && name === known[0]}
      />
    );
  }
  return (
    <fieldset
      className="move-picker"
      disabled={disabled}
      id={id}
      tabIndex={id ? -1 : undefined}
    >
      <legend>
        {activePokemon ? (
          <span className="move-picker-heading">
            <Zap aria-hidden="true" />
            <strong>{label}</strong>
            <ChevronRight aria-hidden="true" />
            <span className="move-picker-actor">
              {activePokemon} <span>(Active)</span>
            </span>
          </span>
        ) : (
          label
        )}
      </legend>
      {clearLabel && value && (
        <button
          type="button"
          className="move-picker-clear"
          onClick={(event) => onChange("", event.currentTarget)}
        >
          {clearLabel}
        </button>
      )}
      {known.length ? (
        <div className="move-card-grid">{known.map((name) => card(name))}</div>
      ) : (
        <small>{emptyLabel}</small>
      )}
      {selectedOverride && !visibleResults.includes(selectedOverride) && (
        <div className="move-card-grid">
          {card(selectedOverride.Name, selectedOverride)}
        </div>
      )}
      {allowCatalog && (
        <div className="move-catalog">
          <button
            type="button"
            aria-expanded={catalogOpen}
            aria-controls={searchId}
            onClick={() => setCatalogOpen(!catalogOpen)}
          >
            Search catalog for GM override
          </button>
          <div id={searchId} hidden={!catalogOpen}>
            {catalogOpen && (
              <>
                <label>
                  Catalog move search
                  <input
                    type="search"
                    value={query}
                    placeholder="Name, type or category"
                    onChange={(event) => {
                      setQuery(event.target.value);
                      setPage(0);
                    }}
                  />
                </label>
                {results.length ? (
                  <>
                    <div className="move-card-grid">
                      {visibleResults.map((move) => card(move.Name, move))}
                    </div>
                    {results.length > catalogPageSize && (
                      <div className="move-catalog-pages">
                        <button
                          type="button"
                          disabled={!currentPage}
                          onClick={() => setPage(currentPage - 1)}
                        >
                          Previous
                        </button>
                        <small aria-live="polite">
                          {start + 1}–
                          {Math.min(start + catalogPageSize, results.length)} of{" "}
                          {results.length}
                        </small>
                        <button
                          type="button"
                          disabled={start + catalogPageSize >= results.length}
                          onClick={() => setPage(currentPage + 1)}
                        >
                          Next
                        </button>
                      </div>
                    )}
                  </>
                ) : (
                  <small>No catalog moves match your search.</small>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </fieldset>
  );
}
