import { encounterSprite } from "./encounterSprite";
import { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { api, errorOf } from "./api";
import {
  createHabitatPageCache,
  HABITAT_PAGE_SIZE,
  habitatVirtualWindow,
  type HabitatPokemonPage,
} from "./habitatPokemonPages";

const cache = createHabitatPageCache((habitat, offset, limit, query) =>
  api.encounterPool(habitat, query, offset, undefined, limit),
);

export default function HabitatPokemonBrowser({
  habitat,
  catalogHash,
  close,
}: {
  habitat: { habitat_id: string; habitat: string };
  catalogHash: string;
  close: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setQuery(input.trim().toLowerCase()), 160);
    return () => clearTimeout(timer);
  }, [input]);
  useEffect(() => {
    const opener =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    const modal = dialog.current;
    if (modal && !modal.open) modal.showModal();
    return () => {
      modal?.close();
      opener?.focus();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      className="habitat-pokemon-dialog"
      aria-labelledby="habitat-pokemon-title"
      aria-describedby="habitat-pokemon-help"
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <header>
        <div>
          <h2 id="habitat-pokemon-title">{habitat.habitat} Pokémon</h2>
          <p id="habitat-pokemon-help">
            Browse the full habitat pool. Scroll to see every species and form.
          </p>
        </div>
        <button
          className="icon"
          aria-label="Close habitat Pokémon"
          onClick={close}
        >
          <X size={20} aria-hidden="true" />
        </button>
      </header>
      <input
        type="search"
        autoFocus
        className="habitat-pokemon-search"
        aria-label="Search Pokémon in this habitat"
        placeholder="Search by Pokémon or form name…"
        value={input}
        maxLength={50}
        onChange={(event) => setInput(event.target.value)}
      />
      <HabitatResults
        key={query}
        habitat={habitat}
        catalogHash={catalogHash}
        query={query}
      />
    </dialog>
  );
}

function HabitatResults({
  habitat,
  catalogHash,
  query,
}: {
  habitat: { habitat_id: string; habitat: string };
  catalogHash: string;
  query: string;
}) {
  const viewport = useRef<HTMLDivElement>(null);
  const [dimensions, setDimensions] = useState({
    columns: 4,
    height: 400,
    scrollTop: 0,
  });
  const [pages, setPages] = useState<Record<number, HabitatPokemonPage>>({});
  const [errors, setErrors] = useState<Record<number, string>>({});
  const [retry, setRetry] = useState(0);
  const [total, setTotal] = useState<number | null>(null);
  const window = habitatVirtualWindow(
    dimensions.scrollTop,
    dimensions.height,
    dimensions.columns,
    total ?? HABITAT_PAGE_SIZE,
  );
  const firstPage =
    Math.floor(window.start / HABITAT_PAGE_SIZE) * HABITAT_PAGE_SIZE;
  const lastPage =
    Math.floor(Math.max(window.start, window.end - 1) / HABITAT_PAGE_SIZE) *
    HABITAT_PAGE_SIZE;
  useEffect(() => {
    const element = viewport.current;
    const measure = () => {
      if (element)
        setDimensions((old) => ({
          ...old,
          columns: Math.max(2, Math.floor(element.clientWidth / 124)),
          height: element.clientHeight,
        }));
    };
    measure();
    const observer = new ResizeObserver(measure);
    if (element) observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, []);
  useEffect(() => {
    let cancelled = false;
    for (
      let offset = firstPage;
      offset <= lastPage;
      offset += HABITAT_PAGE_SIZE
    ) {
      if (pages[offset] || errors[offset]) continue;
      cache
        .get(catalogHash, habitat.habitat_id, offset, query)
        .then((page) => {
          if (cancelled) return;
          setPages((old) => {
            const next = { ...old, [offset]: page };
            const keys = Object.keys(next)
              .map(Number)
              .sort((a, b) => Math.abs(a - offset) - Math.abs(b - offset));
            for (const key of keys.slice(12)) delete next[key];
            return next;
          });
          setTotal(page.total);
        })
        .catch((error) => {
          if (!cancelled)
            setErrors((old) => ({ ...old, [offset]: errorOf(error).message }));
        });
    }
    return () => {
      cancelled = true;
    };
  }, [catalogHash, habitat.habitat_id, firstPage, lastPage, retry, query]);
  const failures = Object.values(errors);
  return (
    <>
      <p className="habitat-pokemon-count" role="status">
        {total === null
          ? "Loading habitat Pokémon..."
          : query
            ? `${total} matching Pokémon`
            : `${total} Pokémon in this habitat`}
      </p>
      {failures.length > 0 && (
        <div className="error" role="alert">
          <p>{failures[0]}</p>
          <button
            onClick={() => {
              setErrors({});
              setRetry((old) => old + 1);
            }}
          >
            Retry loading Pokémon
          </button>
        </div>
      )}
      <div
        ref={viewport}
        className="habitat-pokemon-viewport"
        tabIndex={0}
        role="region"
        aria-label="Habitat Pokémon list"
        onScroll={(event) => {
          const scrollTop = event.currentTarget.scrollTop;
          setDimensions((old) => ({ ...old, scrollTop }));
        }}
      >
        {total === 0 ? (
          <p className="empty">
            {query
              ? "No Pokémon match your search."
              : "No Pokémon are listed for this habitat."}
          </p>
        ) : (
          <ul
            className="habitat-pokemon-window"
            aria-label={`${habitat.habitat} species`}
            style={{ height: window.height }}
          >
            {Array.from(
              { length: Math.max(0, window.end - window.start) },
              (_, visibleIndex) => {
                const index = window.start + visibleIndex;
                const pageOffset =
                  Math.floor(index / HABITAT_PAGE_SIZE) * HABITAT_PAGE_SIZE;
                const pokemon = pages[pageOffset]?.entries[index - pageOffset];
                return (
                  <li
                    key={index}
                    aria-posinset={index + 1}
                    aria-setsize={total ?? -1}
                    style={{
                      width: `${100 / dimensions.columns}%`,
                      left: `${((index % dimensions.columns) * 100) / dimensions.columns}%`,
                      top:
                        Math.floor(index / dimensions.columns) *
                        window.rowHeight,
                      height: window.rowHeight,
                    }}
                  >
                    {pokemon ? (
                      <div>
                        <img
                          src={encounterSprite(pokemon.Image)}
                          alt=""
                          loading="lazy"
                        />
                        <strong>{pokemon.Name}</strong>
                      </div>
                    ) : (
                      <div className="habitat-pokemon-placeholder">
                        <span>
                          {errors[pageOffset] ? "Unavailable" : "Loading..."}
                        </span>
                      </div>
                    )}
                  </li>
                );
              },
            )}
          </ul>
        )}
      </div>
    </>
  );
}
