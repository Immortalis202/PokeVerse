import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Check, ChevronLeft, ChevronRight } from "lucide-react";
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
}: {
  catalog: Catalog;
  name: string;
  entry?: MoveSummary;
  selected: boolean;
  onSelect: (name: string, opener: HTMLButtonElement) => void;
  opensDialog: boolean;
}) {
  const descriptionId = useId();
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
      aria-label={name}
      aria-pressed={opensDialog ? undefined : selected}
      aria-haspopup={opensDialog ? "dialog" : undefined}
      aria-describedby={descriptionId}
      onClick={(event) => onSelect(name, event.currentTarget)}
    >
      <span className="move-card-heading">
        <strong>{name}</strong>
        {selected && <Check size={15} aria-hidden="true" />}
      </span>
      <span className="move-card-body" id={descriptionId}>
        {entry && (
          <span className="move-card-tags">
            <span>{entry.Type}</span>
            <span>{entry.Category}</span>
          </span>
        )}
        {move ? (
          <>
            <span className="move-card-stats">
              <span>
                <b>Accuracy</b> {accuracy || "—"}
              </span>
              <span>
                <b>Damage</b> {damage || "—"}
              </span>
              <span>
                <b>Target</b> {move.Target || "—"}
              </span>
            </span>
            {move.Effect && (
              <span className="move-card-effect">
                <b>Effect</b> {move.Effect}
              </span>
            )}
            {move.Description && (
              <span className="move-card-flavor">{move.Description}</span>
            )}
          </>
        ) : (
          <span className="move-card-description">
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
  id?: string;
  scrollHand?: boolean;
  opensDialog?: boolean;
};

function MoveCardHand({ children }: { children: ReactNode[] }) {
  const handId = useId();
  const hand = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ previous: false, next: false });
  useEffect(() => {
    const viewport = hand.current;
    if (!viewport) return;
    const update = () => {
      const previous = viewport.scrollLeft > 1;
      const next =
        viewport.scrollLeft + viewport.clientWidth < viewport.scrollWidth - 1;
      setEdges((current) =>
        current.previous === previous && current.next === next
          ? current
          : { previous, next },
      );
    };
    update();
    viewport.addEventListener("scroll", update);
    const observer = new ResizeObserver(update);
    observer.observe(viewport);
    return () => {
      viewport.removeEventListener("scroll", update);
      observer.disconnect();
    };
  }, [children.length]);
  function scroll(direction: number) {
    const viewport = hand.current;
    const cardWidth =
      viewport?.firstElementChild?.getBoundingClientRect().width;
    if (!viewport || !cardWidth) return;
    const gap = parseFloat(getComputedStyle(viewport).columnGap) || 0;
    viewport.scrollBy({ left: direction * (cardWidth + gap) });
  }
  return (
    <>
      {(edges.previous || edges.next) && (
        <div className="move-hand-controls">
          <button
            type="button"
            aria-label="Previous moves"
            aria-controls={handId}
            aria-disabled={!edges.previous}
            onClick={() => edges.previous && scroll(-1)}
          >
            <ChevronLeft size={16} aria-hidden="true" />
          </button>
          <button
            type="button"
            aria-label="Next moves"
            aria-controls={handId}
            aria-disabled={!edges.next}
            onClick={() => edges.next && scroll(1)}
          >
            <ChevronRight size={16} aria-hidden="true" />
          </button>
        </div>
      )}
      <div id={handId} ref={hand} className="move-card-grid move-card-hand">
        {children}
      </div>
    </>
  );
}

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
  id,
  scrollHand = false,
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
      />
    );
  }
  const knownCards = known.map((name) => card(name));
  return (
    <fieldset
      className="move-picker"
      disabled={disabled}
      id={id}
      tabIndex={id ? -1 : undefined}
    >
      <legend>{label}</legend>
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
        scrollHand ? (
          <MoveCardHand>{knownCards}</MoveCardHand>
        ) : (
          <div className="move-card-grid">{knownCards}</div>
        )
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
