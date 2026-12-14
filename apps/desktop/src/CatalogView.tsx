import SpeciesReferencePanel, {
  SpeciesAbilities,
} from "./SpeciesReferencePanel";
import { MoveCard } from "./MoveCards";
import ItemSprite from "./ItemSprite";
import AbilityPokemonList from "./AbilityPokemonList";
import { pokemonTypeVisual } from "./pokemonTypeVisuals";
import type { MoveSummary } from "./catalog";
import VirtualCatalogList from "./VirtualCatalogList";
import SpeciesStatCard from "./SpeciesStatCard";
import CatalogEntryCard from "./CatalogEntryCard";
import { Sprite, Types, catalogCategoryVisuals } from "./CatalogVisuals";
import { learnsetGroups } from "./compendium";
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import {
  ArrowLeft,
  Search,
  SlidersHorizontal,
  CircleDot,
  Swords,
  Sparkles,
} from "lucide-react";
import { api, errorOf } from "./api";
import {
  ranks,
  type Catalog,
  type CatalogKind,
  type CatalogSummary,
} from "./catalog";
import type { CompendiumDetail } from "./bindings/CompendiumDetail";
import type { CompendiumReference } from "./bindings/CompendiumReference";
import "./compendium-navigation.css";
const categories: [CatalogKind, string][] = [
  ["species", "Pokémon"],
  ["moves", "Moves"],
  ["abilities", "Abilities"],
  ["items", "Items"],
  ["natures", "Natures"],
];
const tabs = ["Stats", "Abilities", "Learnset"] as const;
type Tab = (typeof tabs)[number];
type Location = { kind: CatalogKind; id: string; tab: Tab; scroll: number };
function text(value: unknown): string {
  return value === undefined || value === null || value === ""
    ? "—"
    : typeof value === "object"
      ? Object.entries(value)
          .map(([key, item]) => `${key}: ${text(item)}`)
          .join("\n")
      : String(value);
}
export default function CatalogView({
  catalog,
  active = true,
}: {
  catalog: Catalog;
  active?: boolean;
}) {
  const [category, setCategory] = useState<CatalogKind>("species");
  const [query, setQuery] = useState("");
  const [type, setType] = useState("");
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [moveQuery, setMoveQuery] = useState("");
  const [list, setList] = useState<CatalogSummary[]>([]);
  const [total, setTotal] = useState(0);
  const [listLoading, setListLoading] = useState(true);
  const [listError, setListError] = useState("");
  const [location, setLocation] = useState<Location | null>(null);
  const [history, setHistory] = useState<Location[]>([]);
  const [detail, setDetail] = useState<CompendiumDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState("");
  const [showDetail, setShowDetail] = useState(false);
  const listPane = useRef<HTMLDivElement>(null);
  const detailPane = useRef<HTMLDivElement>(null);
  const restoreScroll = useRef(0);
  const pageScroll = useRef({ list: 0, detail: 0 });
  useLayoutEffect(() => {
    if (!active) return;
    if (listPane.current) listPane.current.scrollTop = pageScroll.current.list;
    if (detailPane.current)
      detailPane.current.scrollTop = pageScroll.current.detail;
  }, [active]);
  const listReturn = useRef<{
    button: HTMLButtonElement;
    scroll: number;
  } | null>(null);
  const detailHeading = useRef<HTMLElement>(null);
  useEffect(() => {
    setMoveQuery("");
  }, [location?.kind, location?.id]);
  useEffect(() => {
    if (!window.matchMedia("(max-width: 899px)").matches || !listReturn.current)
      return;
    if (showDetail) {
      detailHeading.current?.focus({ preventScroll: true });
      detailHeading.current?.scrollIntoView({ block: "start" });
    } else {
      const { button, scroll } = listReturn.current;
      button.focus();
      if (listPane.current) listPane.current.scrollTop = scroll;
      if (detailPane.current)
        detailPane.current.scrollTop = restoreScroll.current;
      listReturn.current = null;
    }
  }, [showDetail]);
  function fresh(kind: CatalogKind, id: string) {
    pageScroll.current.detail = 0;
    setHistory([]);
    if (detailPane.current) detailPane.current.scrollTop = 0;
    restoreScroll.current = 0;
    setLocation({ kind, id, tab: "Stats", scroll: 0 });
  }
  function filters(change: () => void) {
    pageScroll.current = { list: 0, detail: 0 };
    listReturn.current = null;
    setShowDetail(false);
    change();
    setHistory([]);
    setLocation(null);
    setDetail(null);
  }
  useEffect(() => {
    let cancelled = false;
    setListLoading(true);
    setListError("");
    setList([]);
    setLocation(null);
    setHistory([]);
    const timer = setTimeout(() => {
      api
        .searchCatalog(category, query, type, 0)
        .then(async (page) => {
          const pages = await Promise.all(
            Array.from(
              { length: Math.ceil(page.total / 150) - 1 },
              (_, index) =>
                api.searchCatalog(category, query, type, (index + 1) * 150),
            ),
          );
          if (cancelled) return;
          setList([...page.entries, ...pages.flatMap((part) => part.entries)]);
          setTotal(page.total);
          if (listPane.current) listPane.current.scrollTop = 0;
          if (page.entries[0]) fresh(category, page.entries[0].AppId);
        })
        .catch((e) => {
          if (!cancelled) setListError(errorOf(e).message);
        })
        .finally(() => {
          if (!cancelled) setListLoading(false);
        });
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [category, query, type]);
  useEffect(() => {
    let cancelled = false;
    setDetail(null);
    setDetailError("");
    if (!location) {
      setDetailLoading(false);
      return;
    }
    setDetailLoading(true);
    api
      .compendiumDetail(location.kind, location.id)
      .then((value) => {
        if (!cancelled) {
          setDetail(value);
          if (!value) setDetailError("This catalog entry is unavailable.");
        }
      })
      .catch((e) => {
        if (!cancelled) setDetailError(errorOf(e).message);
      })
      .finally(() => {
        if (!cancelled) setDetailLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [location?.kind, location?.id]);
  useEffect(() => {
    if (active && detail && detailPane.current)
      detailPane.current.scrollTop = restoreScroll.current;
  }, [detail]);
  function related(ref: CompendiumReference) {
    if (!ref.id || !location) return;
    setHistory((h) => [
      ...h,
      { ...location, scroll: detailPane.current?.scrollTop ?? 0 },
    ]);
    restoreScroll.current = 0;
    pageScroll.current.detail = 0;
    setLocation({
      kind: ref.kind as CatalogKind,
      id: ref.id,
      tab: "Stats",
      scroll: 0,
    });
  }
  function back() {
    const previous = history.at(-1);
    if (!previous) return;
    restoreScroll.current = previous.scroll;
    pageScroll.current.detail = previous.scroll;
    setHistory((h) => h.slice(0, -1));
    setLocation(previous);
  }
  function reference(ref: CompendiumReference, index: number) {
    return (
      <div className="reference-row" key={`${ref.role}-${ref.name}-${index}`}>
        {ref.kind === "species" && (
          <Sprite entry={ref.summary ?? { Name: ref.name }} />
        )}
        <div>
          {ref.id ? (
            <button className="reference-link" onClick={() => related(ref)}>
              {ref.name}
            </button>
          ) : (
            <strong>{ref.name}</strong>
          )}
          {ref.kind === "moves" && (
            <small>
              {text(ref.summary?.Type)} · {text(ref.summary?.Category)}
            </small>
          )}
          {ref.kind === "abilities" && <small>{ref.role} ability</small>}
          {ref.kind === "species" && (
            <>
              <small>{ref.role}</small>
              <dl className="requirement-list">
                {Object.entries(ref.requirements)
                  .filter(([k]) => k !== "From" && k !== "To")
                  .map(([k, v]) => (
                    <div key={k}>
                      <dt>{k}</dt>
                      <dd>{text(v)}</dd>
                    </div>
                  ))}
              </dl>
            </>
          )}
          {ref.issue && (
            <small className="warning-text">
              {ref.issue}: {ref.name}
            </small>
          )}
        </div>
      </div>
    );
  }
  const listSelection = history[0] ?? location;
  const entry = detail?.entry;
  const moveGroups = learnsetGroups(detail?.references ?? [])
    .map((group) => ({
      ...group,
      moves: group.moves.filter((move) =>
        move.name.toLowerCase().includes(moveQuery.trim().toLowerCase()),
      ),
    }))
    .filter((group) => group.moves.length > 0);
  const activeTab = location?.tab ?? "Stats";
  return (
    <section className="compendium" hidden={!active}>
      <header className="compendium-heading">
        <div>
          <h1>
            <CircleDot aria-hidden="true" /> Compendium{" "}
            <span aria-hidden="true">//</span>
          </h1>
          <p>
            Offline reference · {catalog.species.length.toLocaleString()}{" "}
            species and forms · Pokerole {catalog.edition}
          </p>
        </div>
        <nav
          className="compendium-categories"
          aria-label="Compendium categories"
        >
          {categories.map(([kind, label]) => (
            <button
              key={kind}
              aria-pressed={category === kind}
              className={category === kind ? "selected" : ""}
              onClick={() =>
                category !== kind &&
                filters(() => {
                  setCategory(kind);
                  setType("");
                })
              }
            >
              {label}
            </button>
          ))}
        </nav>
      </header>
      <div className="compendium-workspace" data-show-detail={showDetail}>
        <section className="compendium-list-panel" aria-label="Catalog list">
          <div className="compendium-filters">
            <label className="search">
              <Search size={16} />
              <input
                aria-label="Search compendium"
                value={query}
                placeholder={
                  category === "species"
                    ? "Name or Pokédex number"
                    : "Search by name"
                }
                onChange={(e) => filters(() => setQuery(e.target.value))}
              />
            </label>
            <div className="compendium-list-summary">
              <span>{total.toLocaleString()} entries</span>
              {(category === "species" || category === "moves") && (
                <button
                  aria-expanded={filtersOpen}
                  aria-controls="compendium-type-filter"
                  onClick={() => setFiltersOpen((open) => !open)}
                >
                  <SlidersHorizontal size={19} /> Filters
                  {type ? ` · ${type}` : ""}
                </button>
              )}
            </div>
            {filtersOpen &&
              (category === "species" || category === "moves") && (
                <select
                  id="compendium-type-filter"
                  aria-label="Filter by type"
                  value={type}
                  onChange={(e) => filters(() => setType(e.target.value))}
                >
                  <option value="">All types</option>
                  {[
                    ...new Set(
                      [
                        ...catalog.species.flatMap((s) => [s.Type1, s.Type2]),
                        ...catalog.moves.map((m) => m.Type),
                      ].filter(Boolean),
                    ),
                  ]
                    .sort()
                    .map((t) => (
                      <option key={t}>{t}</option>
                    ))}
                </select>
              )}
          </div>
          <div
            className="compendium-list compendium-virtual-scroll"
            ref={listPane}
            onScroll={(event) => {
              if (active)
                pageScroll.current.list = event.currentTarget.scrollTop;
            }}
            aria-busy={listLoading}
          >
            {listLoading ? (
              <p role="status">Loading catalog…</p>
            ) : listError ? (
              <p role="alert">{listError}</p>
            ) : !list.length ? (
              <p role="status">No entries match these filters.</p>
            ) : (
              <VirtualCatalogList
                entries={list}
                species={category === "species"}
                scrollRef={listPane}
                renderEntry={(item) => {
                  const e = item as unknown as Record<string, unknown>;
                  const visual =
                    category !== "moves" && category !== "species"
                      ? catalogCategoryVisuals[category]
                      : undefined;
                  const CategoryIcon = visual?.icon ?? CircleDot;
                  return (
                    <button
                      key={item.AppId}
                      aria-label={
                        category === "species"
                          ? `${item.Name}, Pokédex #${text(e.DexID)}`
                          : undefined
                      }
                      title={item.Name}
                      style={
                        category !== "species"
                          ? ({
                              "--move-type-color":
                                visual?.color ??
                                pokemonTypeVisual(String(e.Type ?? ""))
                                  ?.color ??
                                "#d8dbe8",
                            } as CSSProperties)
                          : undefined
                      }
                      className={`compendium-card ${category === "species" ? "compendium-species-tile" : "compendium-reference-tile"} ${listSelection?.kind === category && listSelection.id === item.AppId ? "selected" : ""}`}
                      onClick={(event) => {
                        listReturn.current = {
                          button: event.currentTarget,
                          scroll: listPane.current?.scrollTop ?? 0,
                        };
                        fresh(category, item.AppId);
                        setShowDetail(true);
                      }}
                      aria-pressed={
                        listSelection?.kind === category &&
                        listSelection.id === item.AppId
                      }
                    >
                      {category === "species" ? (
                        <>
                          <Sprite entry={e} />
                          <span className="compendium-tile-number">
                            #{text(e.DexID)}
                          </span>
                        </>
                      ) : category === "moves" ? (
                        <span className="compendium-move-row">
                          <strong>{item.Name}</strong>
                          <Types entry={e} />
                          <span className="compendium-move-categories">
                            {text(e.Category)
                              .split("/")
                              .map((category) => (
                                <span
                                  className="compendium-move-category"
                                  key={category}
                                >
                                  {category === "Physical" ? (
                                    <Swords aria-hidden="true" />
                                  ) : category === "Special" ? (
                                    <CircleDot aria-hidden="true" />
                                  ) : (
                                    <Sparkles aria-hidden="true" />
                                  )}
                                  {category}
                                </span>
                              ))}
                          </span>
                        </span>
                      ) : (
                        <span className="compendium-move-row">
                          {category === "items" && (
                            <ItemSprite name={item.Name} />
                          )}
                          <strong>{item.Name}</strong>
                          <span className="compendium-move-category">
                            <CategoryIcon aria-hidden="true" />
                            {visual?.label}
                          </span>
                        </span>
                      )}
                    </button>
                  );
                }}
              />
            )}
          </div>
        </section>
        <section
          className="compendium-detail-panel"
          aria-label="Catalog details"
          tabIndex={-1}
          ref={detailHeading}
        >
          <div className="compendium-detail-toolbar">
            <button
              className="compendium-results-back"
              onClick={() => setShowDetail(false)}
            >
              <ArrowLeft size={16} /> Results
            </button>
            <button
              hidden={!history.length}
              disabled={!history.length}
              onClick={back}
            >
              <ArrowLeft size={16} /> Back
            </button>
          </div>
          <div
            className="compendium-detail"
            ref={detailPane}
            onScroll={(event) => {
              if (active)
                pageScroll.current.detail = event.currentTarget.scrollTop;
            }}
            aria-busy={detailLoading}
          >
            {detailLoading ? (
              <p role="status">Loading details…</p>
            ) : detailError ? (
              <p role="alert">{detailError}</p>
            ) : !entry ? (
              <p>Select an entry to view its details.</p>
            ) : (
              <>
                {detail.kind === "species" ? (
                  <>
                    <div
                      className="compendium-detail-tabs"
                      role="tablist"
                      aria-label="Pokémon details"
                    >
                      {tabs.map((tab, i) => (
                        <button
                          role="tab"
                          id={`species-tab-${i}`}
                          aria-controls="species-tabpanel"
                          aria-selected={activeTab === tab}
                          tabIndex={activeTab === tab ? 0 : -1}
                          key={tab}
                          onClick={() => {
                            if (location) setLocation({ ...location, tab });
                            if (detailPane.current)
                              detailPane.current.scrollTop = 0;
                          }}
                          onKeyDown={(event) => {
                            const index =
                              event.key === "ArrowRight"
                                ? (i + 1) % tabs.length
                                : event.key === "ArrowLeft"
                                  ? (i + tabs.length - 1) % tabs.length
                                  : event.key === "Home"
                                    ? 0
                                    : event.key === "End"
                                      ? tabs.length - 1
                                      : -1;
                            if (index >= 0 && location) {
                              event.preventDefault();
                              setLocation({ ...location, tab: tabs[index] });
                              if (detailPane.current)
                                detailPane.current.scrollTop = 0;
                              document
                                .getElementById(`species-tab-${index}`)
                                ?.focus();
                            }
                          }}
                        >
                          {tab}
                        </button>
                      ))}
                    </div>
                    <div
                      role="tabpanel"
                      id="species-tabpanel"
                      aria-labelledby={`species-tab-${tabs.indexOf(activeTab)}`}
                      tabIndex={0}
                    >
                      {activeTab === "Stats" && (
                        <SpeciesStatCard
                          entry={entry}
                          detail={detail}
                          references={detail.references}
                          onSelect={related}
                        />
                      )}
                      {activeTab === "Abilities" && (
                        <SpeciesReferencePanel entry={entry}>
                          <SpeciesAbilities
                            references={detail.references}
                            onSelect={related}
                          />
                        </SpeciesReferencePanel>
                      )}
                      {activeTab === "Learnset" && (
                        <SpeciesReferencePanel entry={entry} hideProfile>
                          <label className="learnset-search">
                            <Search size={16} aria-hidden="true" />
                            <input
                              aria-label="Search learnset moves"
                              placeholder="Search moves…"
                              value={moveQuery}
                              onChange={(event) =>
                                setMoveQuery(event.target.value)
                              }
                            />
                          </label>
                          {moveGroups.map((group) => (
                            <section
                              className="learnset-group"
                              key={group.method}
                            >
                              <h3>
                                {ranks.includes(group.method) && (
                                  <img
                                    className="learnset-rank-ball"
                                    src={`/rank-balls/${group.method.toLowerCase()}.png`}
                                    alt=""
                                    aria-hidden="true"
                                  />
                                )}
                                {ranks.includes(group.method)
                                  ? group.method
                                  : `Learning method: ${group.method}`}
                              </h3>
                              <div className="compendium-learnset-moves">
                                {group.moves.map((ref, index) => (
                                  <MoveCard
                                    key={`${ref.id ?? ref.name}-${index}`}
                                    catalog={catalog}
                                    name={ref.name}
                                    entry={
                                      ref.id
                                        ? (catalog.moves.find(
                                            (move) => move.AppId === ref.id,
                                          ) as MoveSummary | undefined)
                                        : undefined
                                    }
                                    selected={false}
                                    opensDialog={false}
                                    initialHighlight={false}
                                    showPower
                                    onSelect={() => ref.id && related(ref)}
                                  />
                                ))}
                              </div>
                            </section>
                          ))}
                          {!detail.references.some(
                            (r) => r.kind === "moves",
                          ) && <p>No moves recorded.</p>}
                          {!!moveQuery.trim() &&
                            moveGroups.length === 0 &&
                            detail.references.some(
                              (ref) => ref.kind === "moves",
                            ) && (
                              <p role="status">No moves match this search.</p>
                            )}
                        </SpeciesReferencePanel>
                      )}
                    </div>
                  </>
                ) : (
                  <>
                    <CatalogEntryCard
                      kind={detail.kind as Exclude<CatalogKind, "species">}
                      entry={entry}
                    />
                    {detail.kind === "abilities" && (
                      <AbilityPokemonList
                        key={location?.id}
                        references={detail.references}
                        onSelect={related}
                      />
                    )}
                  </>
                )}
              </>
            )}
          </div>
        </section>
      </div>
    </section>
  );
}
