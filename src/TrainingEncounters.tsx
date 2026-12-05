import { encounterSprite } from "./encounterSprite";
import "./TrainingEncounters.css";
import HabitatPokemonBrowser from "./HabitatPokemonBrowser";
import {
  canonicalHabitatIds,
  encounterHabitatIds,
  toggleHabitatId,
} from "./trainingHabitats";
import {
  Trees,
  Settings,
  Search,
  Minus,
  Plus,
  LockKeyhole,
  Check,
  Dices,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, errorOf } from "./api";
import { ranks, type Catalog, type Species } from "./catalog";
import { sheetValues } from "./sheets";
import SheetEditor from "./SheetEditor";
import type { Campaign } from "./bindings/Campaign";
import type { Action } from "./bindings/Action";
import type { TrainingEncounter } from "./bindings/TrainingEncounter";
import type { CapturePreview } from "./bindings/CapturePreview";
import type { WorkflowRequest } from "./bindings/WorkflowRequest";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
const MAX_ENCOUNTER_SIZE = 200;

type Habitat = {
  habitat_id: string;
  habitat: string;
  description: string;
  pokemon_count: number;
};
function PokemonListSearch({
  label,
  query,
  change,
  count,
  total,
}: {
  label: string;
  query: string;
  change: (value: string) => void;
  count: number;
  total: number;
}) {
  return (
    <div className="training-list-search">
      <input
        type="search"
        aria-label={label}
        placeholder={label}
        value={query}
        onChange={(event) => change(event.target.value)}
      />
      {query.trim() && (
        <span role="status">
          {count ? `${count} of ${total}` : "No matching Pokémon"}
        </span>
      )}
    </div>
  );
}

export function validEncounterSettings(
  settings: {
    trainerId: string;
    habitatId: string;
    habitatIds?: string[];
    rank: string;
    size: number;
    seed: string;
  },
  trainers: readonly { id: string }[],
  habitats: readonly { habitat_id: string }[],
) {
  const selectedIds = settings.habitatIds ?? [settings.habitatId];
  return (
    trainers.some((t) => t.id === settings.trainerId) &&
    selectedIds.length > 0 &&
    selectedIds.every((id) => habitats.some((h) => h.habitat_id === id)) &&
    ranks.includes(settings.rank) &&
    Number.isInteger(settings.size) &&
    settings.size >= 1 &&
    settings.size <= MAX_ENCOUNTER_SIZE &&
    !!settings.seed.trim() &&
    settings.seed.length <= 100
  );
}

export default function TrainingEncounters({
  campaign,
  playerId,
  catalog,
  execute,
  connected,
  busy,
  pull,
}: {
  campaign: Campaign | null;
  playerId: string;
  catalog: Catalog;
  execute: (a: Action) => Promise<boolean>;
  connected: boolean;
  busy: boolean;
  pull: (ids: string[]) => Promise<void>;
}) {
  const [habitats, setHabitats] = useState<Habitat[]>([]),
    [habitatIds, setHabitatIds] = useState<string[]>(["temperate_forest"]);
  const habitat = habitatIds[0] ?? "";
  const [browseHabitat, setBrowseHabitat] = useState<Habitat | null>(null);
  const [rosterQuery, setRosterQuery] = useState("");
  const [captureQuery, setCaptureQuery] = useState("");
  const [habitatQuery, setHabitatQuery] = useState("");
  const [habitatsLoading, setHabitatsLoading] = useState(true);
  const [trainer, setTrainer] = useState(""),
    [rank, setRank] = useState("Rookie"),
    [size, setSize] = useState(5),
    [seed, setSeed] = useState<string>(crypto.randomUUID());
  const [draft, setDraft] = useState<TrainingEncounter | null>(null),
    [saved, setSaved] = useState<TrainingEncounter[]>([]),
    [error, setError] = useState(""),
    [working, setWorking] = useState(false);
  const [query, setQuery] = useState(""),
    [offset, setOffset] = useState(0),
    [pool, setPool] = useState<Awaited<ReturnType<typeof api.encounterPool>>>({
      entries: [],
      total: 0,
    });
  const [captures, setCaptures] = useState<Record<string, CapturePreview>>({}),
    [reward, setReward] = useState<Record<string, number>>({}),
    [reason, setReason] = useState(""),
    [review, setReview] = useState(false),
    [editor, setEditor] = useState<string | null>(null);
  const [awards, setAwards] = useState<
    { request: WorkflowRequest; preview: WorkflowPreview }[]
  >([]);
  const [view, setView] = useState<"setup" | "roster">(
    campaign?.training_encounters.some((e) => e.status === "published")
      ? "roster"
      : "setup",
  );
  const viewHeading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    viewHeading.current?.focus();
  }, [view]);
  const [details, setDetails] = useState<Record<string, Species>>({});
  const gm = campaign?.gm_id === playerId,
    trainers = campaign
      ? sheetValues(campaign.sheets).filter(
          (s) => s.kind === "trainer" && !s.archived,
        )
      : [];
  const published =
    campaign?.training_encounters.filter((e) => e.status === "published") ?? [];
  const selectedEncounter = gm
    ? draft
    : published.find((entry) => entry.id === draft?.id);
  const encounter =
    selectedEncounter ?? published[published.length - 1] ?? null;
  useEffect(() => {
    setRosterQuery("");
    setCaptureQuery("");
  }, [encounter?.id, campaign?.id, playerId]);
  const pending = busy || working;
  const poolHabitatIds = encounter
    ? encounterHabitatIds(encounter)
    : habitatIds;
  const poolHabitatKey = JSON.stringify(poolHabitatIds);
  async function run(f: () => Promise<void>) {
    setWorking(true);
    setError("");
    try {
      await f();
    } catch (e) {
      setError(errorOf(e).message);
    } finally {
      setWorking(false);
    }
  }
  useEffect(() => {
    let cancelled = false;
    setHabitatsLoading(true);
    api
      .encounterHabitats()
      .then((v) => {
        if (!cancelled) setHabitats(v);
      })
      .catch((e) => {
        if (!cancelled) setError(errorOf(e).message);
      })
      .finally(() => {
        if (!cancelled) setHabitatsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [catalog.hash]);
  useEffect(() => {
    let cancelled = false;
    if (gm)
      api
        .encounterDrafts()
        .then((v) => {
          if (!cancelled)
            setSaved(v.filter((e) => e.campaign_id === campaign?.id));
        })
        .catch((e) => {
          if (!cancelled) setError(errorOf(e).message);
        });
    return () => {
      cancelled = true;
    };
  }, [campaign?.id, gm]);
  useEffect(() => {
    setReview(false);
    setAwards([]);
    if (draft?.status === "published") {
      const latest = campaign?.training_encounters.find(
        (e) => e.id === draft.id,
      );
      if (
        !latest ||
        latest.status !== "published" ||
        latest.revision !== draft.revision
      ) {
        setCaptures({});
        setDraft(
          latest?.status === "published" ? structuredClone(latest) : null,
        );
      }
    }
  }, [campaign?.revision]);
  useEffect(() => {
    setDraft(null);
    setCaptures({});
    setReward({});
    setReview(false);
    setTrainer("");
    setView(
      campaign?.training_encounters.some((e) => e.status === "published")
        ? "roster"
        : "setup",
    );
  }, [campaign?.id, gm]);
  useEffect(() => {
    if (trainers[0]) setRank(trainers[0].rank);
  }, [campaign?.id, trainers[0]?.id]);
  useEffect(() => {
    let cancelled = false;
    if (gm && view === "roster" && poolHabitatIds.length)
      api
        .encounterPool(poolHabitatIds[0], query, offset, poolHabitatIds)
        .then((v) => {
          if (!cancelled) setPool(v);
        })
        .catch((e) => {
          if (!cancelled) setError(errorOf(e).message);
        });
    else if (gm) setPool({ entries: [], total: 0 });
    return () => {
      cancelled = true;
    };
  }, [poolHabitatKey, query, offset, gm, view]);
  useEffect(() => {
    let cancelled = false;
    const ids = [
      ...new Set(encounter?.individuals.map((p) => p.species_id) ?? []),
    ];
    Promise.all(
      ids.map(
        async (id) =>
          [id, await api.catalogEntry<Species>("species", id)] as const,
      ),
    )
      .then((v) => {
        if (!cancelled)
          setDetails(
            Object.fromEntries(
              v.filter((x): x is readonly [string, Species] => !!x[1]),
            ),
          );
      })
      .catch((e) => {
        if (!cancelled) setError(errorOf(e).message);
      });
    return () => {
      cancelled = true;
    };
  }, [encounter]);
  if (!campaign)
    return (
      <div className="empty large">
        <h2>Training encounters</h2>
        <p>
          Select a campaign in the Room page. Private preparation works offline;
          reveal and resolution require a room connection.
        </p>
      </div>
    );
  const c = campaign,
    activeTrainer = trainer || trainers[0]?.id || "",
    canResolve =
      !!encounter &&
      published.some(
        (e) => e.id === encounter.id && e.revision === encounter.revision,
      ) &&
      encounter.status === "published";
  const adoption = c.catalog_hash !== catalog.hash;
  const selectedHabitat = habitats.find((h) => h.habitat_id === habitat);
  function habitatLabel(e: TrainingEncounter) {
    return encounterHabitatIds(e)
      .map((id) => habitats.find((h) => h.habitat_id === id)?.habitat ?? id)
      .join(" + ");
  }
  const search = habitatQuery.trim().toLocaleLowerCase();
  const matchesHabitat = (h: Habitat) =>
    `${h.habitat} ${h.description}`.toLocaleLowerCase().includes(search);
  const habitatResults = habitats.filter(matchesHabitat).length;
  const canGenerate =
    !pending &&
    !habitatsLoading &&
    validEncounterSettings(
      {
        trainerId: activeTrainer,
        habitatId: habitat,
        habitatIds,
        rank,
        size,
        seed,
      },
      trainers,
      habitats,
    );
  const setupVisible = gm && (view === "setup" || !encounter);
  const progressStep = setupVisible
    ? 0
    : encounter?.status === "published"
      ? 2
      : 1;
  function change(e: TrainingEncounter) {
    setDraft(e);
    setCaptures({});
    setReview(false);
  }
  async function generate(newSeed = seed) {
    if (!canGenerate) return;
    const e = await api.generateEncounter(
      c.id,
      activeTrainer,
      habitat,
      rank,
      size,
      newSeed,
      canonicalHabitatIds(habitatIds),
    );
    change(e);
    setReward({});
    setReason("");
    setAwards([]);
    setSeed(newSeed);
    setView("roster");
  }
  function openEncounter(e: TrainingEncounter) {
    change(structuredClone(e));
    setHabitatIds(encounterHabitatIds(e));
    setTrainer(e.trainer_id);
    setRank(e.individuals[0]?.rank ?? "Rookie");
    setSize(e.individuals.length);
    setSeed(e.seed);
    setReward({});
    setReason("");
    setOffset(0);
    setQuery("");
    setView("roster");
  }
  async function save() {
    if (!encounter) return;
    await api.saveEncounterDraft(c, encounter);
    setSaved(await api.encounterDrafts());
  }
  function editIndividual(
    id: string,
    patch: Partial<TrainingEncounter["individuals"][number]>,
  ) {
    if (!encounter) return;
    change({
      ...encounter,
      status: "draft",
      individuals: encounter.individuals.map((p) =>
        p.id === id ? { ...p, ...patch } : p,
      ),
    });
  }
  async function replace(id: string, speciesId?: string) {
    if (!encounter) return;
    const old = encounter.individuals.find((p) => p.id === id)!;
    const fresh = await api.generateEncounter(
      c.id,
      encounter.trainer_id,
      encounter.habitat_id,
      old.rank,
      1,
      crypto.randomUUID(),
      encounterHabitatIds(encounter),
    );
    const p = fresh.individuals[0];
    if (speciesId) {
      const sp = await api.catalogEntry<Species>("species", speciesId);
      if (!sp) throw Error("Species unavailable");
      p.species_id = speciesId;
      p.ability =
        [sp.Ability1, sp.Ability2].find((a) =>
          catalog.abilities.some((x) => x.Name === a),
        ) ?? "";
      p.conditions =
        pool.entries.find((s) => s.AppId === speciesId)?.habitat_provenance
          .conditions ?? "";
    }
    editIndividual(id, { ...p, id: old.id });
  }
  async function selectCapture(id: string, trainerId: string) {
    setReview(false);
    if (!encounter) return;
    if (!trainerId) {
      setCaptures((v) => {
        const next = { ...v };
        delete next[id];
        return next;
      });
      return;
    }
    const preview = await api.previewCapture(c, encounter, id, trainerId);
    setCaptures((v) => ({ ...v, [id]: preview }));
  }
  async function prepareReview() {
    if (!encounter) return;
    const fresh: Record<string, CapturePreview> = {};
    for (const [individual, v] of Object.entries(captures)) {
      const p = await api.previewCapture(
        c,
        encounter,
        individual,
        v.request.sheet.trainer_id ?? "",
        v.request,
      );
      if (p.preview.errors.length) throw Error(p.preview.errors.join("; "));
      fresh[individual] = p;
    }
    const planned: typeof awards = [];
    for (const [id, amount] of Object.entries(reward)) {
      if (!Number.isInteger(amount) || amount < 0)
        throw Error("Rewards must be nonnegative whole numbers");
      if (!amount) continue;
      const sheet = c.sheets[id];
      if (!sheet) throw Error("Reward recipient changed");
      const request: WorkflowRequest = {
        operation_id: crypto.randomUUID(),
        expected_revision: sheet.revision,
        trainer_revision: sheet.trainer_id
          ? (c.sheets[sheet.trainer_id]?.revision ?? null)
          : null,
        rules_version: 1,
        catalog_hash: catalog.hash,
        kind: "award",
        sheet,
        move_name: "",
        replacement: "",
        method: "",
        target_species: "",
        amount,
        reason: `Training encounter ${encounter.id}: ${reason}`,
      };
      const preview = await api.previewCampaignWorkflow(c, request);
      if (preview.errors.length) throw Error(preview.errors.join("; "));
      planned.push({ request, preview });
    }
    setCaptures(fresh);
    setAwards(planned);
    setReview(true);
  }
  async function confirm() {
    if (!encounter) return;
    const ok = await execute({
      type: "resolve_training",
      resolution: {
        encounter_id: encounter.id,
        encounter_revision: encounter.revision,
        captures: Object.entries(captures).map(([individual_id, v]) => ({
          individual_id,
          request: v.request,
        })),
        rewards: awards.map((a) => a.request),
        reason,
      },
    });
    if (ok) {
      await api.deleteEncounterDraft(encounter.id);
      setSaved((v) => v.filter((e) => e.id !== encounter.id));
      setDraft(null);
      setCaptures({});
      setReward({});
      setReview(false);
      setReason("");
    }
  }
  const selected = Object.values(captures),
    errors = selected.flatMap((v) => v.preview.errors);
  const rosterTerm = rosterQuery.trim().toLowerCase();
  const captureTerm = captureQuery.trim().toLowerCase();
  const speciesById = new Map(
    catalog.species.map((species) => [species.AppId, species]),
  );
  const rosterRows =
    encounter?.individuals
      .map((p, i) => ({
        p,
        i,
        sp: details[p.species_id] ?? speciesById.get(p.species_id),
      }))
      .filter(({ p, sp }) =>
        (sp?.Name ?? p.species_id).toLowerCase().includes(rosterTerm),
      ) ?? [];
  const visibleCaptures = selected.filter(({ request: { sheet } }) =>
    [sheet.name, speciesById.get(sheet.species_id ?? "")?.Name].some((name) =>
      name?.toLowerCase().includes(captureTerm),
    ),
  );
  const history = c.training_encounters.filter((e) => e.status !== "published");
  return (
    <div className="training-workspace">
      <div className="page-head training-heading">
        <div>
          <span className="eyebrow">
            {c.name} · {gm ? "GAME MASTER" : "PLAYER"}
          </span>
          <h1>
            <span className="training-ball" aria-hidden="true" />
            {gm ? "Encounter generator" : "Training encounters"}{" "}
            <span className="training-slashes" aria-hidden="true">
              //
            </span>
          </h1>
          {encounter && (!gm || view === "roster") && (
            <strong className="training-stage">
              {encounter.status === "draft"
                ? "Private draft · Ready to review and reveal"
                : review
                  ? "Review captures and rewards"
                  : "Published · Awaiting GM outcome"}
            </strong>
          )}
          <p>
            {gm
              ? "Create a private Pokémon roster, then reveal it to your players when ready."
              : "Victory is assumed. The GM confirms captures and Training Point rewards."}
          </p>
        </div>
        {gm && (
          <nav className="training-progress" aria-label="Encounter progress">
            <ol>
              <li
                data-current={progressStep === 0}
                data-complete={progressStep > 0}
              >
                <button
                  disabled={pending}
                  aria-current={progressStep === 0 ? "step" : undefined}
                  onClick={() => setView("setup")}
                >
                  <span>1</span>Setup
                </button>
              </li>
              <li
                data-current={progressStep === 1}
                data-complete={progressStep > 1}
              >
                <button
                  disabled={pending || !encounter}
                  aria-current={progressStep === 1 ? "step" : undefined}
                  onClick={() => setView("roster")}
                >
                  <span>2</span>Private roster
                </button>
              </li>
              <li data-current={progressStep === 2}>
                <span aria-current={progressStep === 2 ? "step" : undefined}>
                  <span>3</span>Reveal
                </span>
              </li>
            </ol>
          </nav>
        )}
      </div>
      {error && (
        <div className="error" role="alert">
          {error}
        </div>
      )}
      {adoption && (
        <div className="notice">
          This campaign uses an earlier catalog. Historical records are
          preserved.
          <button
            disabled={!gm || !connected || pending}
            onClick={() =>
              run(async () => {
                await execute({ type: "adopt_catalog" });
              })
            }
          >
            Adopt installed habitat catalog
          </button>
        </div>
      )}
      {setupVisible && (
        <section
          className="training-preparation"
          aria-labelledby="training-setup-title"
        >
          <div className="training-setup-layout">
            <section
              className="panel training-habitat-picker"
              aria-labelledby="training-setup-title"
            >
              <div className="training-section-heading">
                <Trees aria-hidden="true" />
                <div>
                  <h2 id="training-setup-title" ref={viewHeading} tabIndex={-1}>
                    Choose habitats
                  </h2>
                  <p>Select one or more environments for this encounter.</p>
                </div>
              </div>
              <div className="training-habitat-search">
                <Search size={18} aria-hidden="true" />
                <input
                  type="search"
                  aria-label="Search habitats"
                  placeholder="Search habitats…"
                  disabled={habitatsLoading || pending}
                  value={habitatQuery}
                  onChange={(e) => setHabitatQuery(e.target.value)}
                />
                {habitatQuery && (
                  <button
                    className="icon"
                    disabled={pending}
                    onClick={() => setHabitatQuery("")}
                  >
                    Clear search
                  </button>
                )}
              </div>
              <div
                className="training-selected-habitats"
                aria-label="Selected habitats"
              >
                {habitatIds.map((id) => (
                  <button
                    key={id}
                    disabled={pending}
                    aria-label={`Remove ${habitats.find((h) => h.habitat_id === id)?.habitat ?? id}`}
                    onClick={() => {
                      setHabitatIds((ids) => toggleHabitatId(ids, id));
                      setOffset(0);
                    }}
                  >
                    {habitats.find((h) => h.habitat_id === id)?.habitat ?? id}
                    <span aria-hidden="true"> ×</span>
                  </button>
                ))}
                <span role="status">
                  {habitatIds.length
                    ? `${habitatIds.length} selected`
                    : "Select at least one habitat to generate a roster."}
                </span>
              </div>
              {selectedHabitat && (
                <div className="training-habitat-hero">
                  <img
                    src={`/habitats/${selectedHabitat.habitat_id}.png`}
                    alt=""
                  />
                  <span className="training-habitat-check">
                    <Check size={20} aria-hidden="true" />
                    <span className="sr-only">Selected habitat</span>
                  </span>
                  <div>
                    <h3>{selectedHabitat.habitat}</h3>
                    <p>{selectedHabitat.description}</p>
                  </div>
                </div>
              )}
              <fieldset
                className="training-habitat-options"
                disabled={pending || habitatsLoading}
              >
                <legend className="sr-only">Encounter habitats</legend>
                <div
                  className="training-habitat-gallery"
                  aria-busy={habitatsLoading}
                >
                  {habitats.map((h) => (
                    <div
                      className="training-habitat-option"
                      key={h.habitat_id}
                      hidden={!matchesHabitat(h)}
                    >
                      <label className="training-habitat-select">
                        <input
                          type="checkbox"
                          name="encounter-habitats"
                          value={h.habitat_id}
                          checked={habitatIds.includes(h.habitat_id)}
                          onChange={() => {
                            setHabitatIds((ids) =>
                              toggleHabitatId(ids, h.habitat_id),
                            );
                            setOffset(0);
                          }}
                        />
                        <img
                          src={`/habitats/${h.habitat_id}.png`}
                          alt=""
                          loading="lazy"
                        />
                        <span>
                          <strong>{h.habitat}</strong>
                          <small>{h.description}</small>
                        </span>
                      </label>
                      <button
                        className="training-habitat-browse"
                        disabled={pending}
                        aria-label={`Browse ${h.habitat} Pokémon`}
                        title={`Browse ${h.habitat} Pokémon (${h.pokemon_count})`}
                        aria-haspopup="dialog"
                        onClick={() => setBrowseHabitat(h)}
                      >
                        <Trees size={18} aria-hidden="true" />
                      </button>
                    </div>
                  ))}
                </div>
              </fieldset>
              <p className="training-habitat-results" role="status">
                {habitatsLoading
                  ? "Loading habitats…"
                  : habitats.length === 0
                    ? "No habitats available."
                    : habitatResults === 0
                      ? "No habitats match your search. Clear the search to see all habitats."
                      : `${habitatResults} of ${habitats.length} habitats`}
              </p>
            </section>
            <section
              className="panel training-settings"
              aria-labelledby="training-settings-title"
            >
              <div className="training-section-heading">
                <Settings aria-hidden="true" />
                <div>
                  <h2 id="training-settings-title">Encounter settings</h2>
                  <p>Configure the trainer, rank and group size.</p>
                </div>
              </div>
              <label>
                Primary trainer
                <select
                  disabled={pending}
                  value={activeTrainer}
                  onChange={(e) => {
                    setTrainer(e.target.value);
                    setRank(c.sheets[e.target.value]?.rank ?? "Rookie");
                  }}
                >
                  {!trainers.some((t) => t.id === activeTrainer) && (
                    <option value={activeTrainer}>
                      Choose an active trainer
                    </option>
                  )}
                  {trainers.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name} · {t.rank}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Encounter rank
                <select
                  disabled={pending}
                  value={rank}
                  aria-describedby="training-rank-help"
                  onChange={(e) => setRank(e.target.value)}
                >
                  {ranks.map((r) => (
                    <option key={r}>{r}</option>
                  ))}
                </select>
              </label>
              <p className="training-field-help" id="training-rank-help">
                Species whose native rank is closer to the encounter rank appear
                more often.
              </p>
              <div className="training-group-size">
                <label htmlFor="training-size">Group size</label>
                <div>
                  <div className="training-size-control">
                    <button
                      type="button"
                      aria-label="Decrease group size"
                      disabled={pending || size <= 1}
                      onClick={() =>
                        setSize((v) =>
                          Math.max(
                            1,
                            Math.min(
                              MAX_ENCOUNTER_SIZE,
                              Math.trunc(v || 1) - 1,
                            ),
                          ),
                        )
                      }
                    >
                      <Minus size={19} aria-hidden="true" />
                    </button>
                    <input
                      id="training-size"
                      type="number"
                      min={1}
                      max={MAX_ENCOUNTER_SIZE}
                      step={1}
                      disabled={pending}
                      value={Number.isNaN(size) ? "" : size}
                      aria-describedby="training-size-help"
                      onChange={(e) =>
                        setSize(
                          e.target.value === "" ? NaN : Number(e.target.value),
                        )
                      }
                    />
                    <button
                      type="button"
                      aria-label="Increase group size"
                      disabled={pending || size >= MAX_ENCOUNTER_SIZE}
                      onClick={() =>
                        setSize((v) =>
                          Math.min(
                            MAX_ENCOUNTER_SIZE,
                            Math.max(1, Math.trunc(v || 0) + 1),
                          ),
                        )
                      }
                    >
                      <Plus size={19} aria-hidden="true" />
                    </button>
                  </div>
                  <span id="training-size-help">
                    1–{MAX_ENCOUNTER_SIZE} Pokémon
                  </span>
                </div>
              </div>
              <details className="training-advanced">
                <summary>Advanced · generation seed</summary>
                <label>
                  Generation seed
                  <input
                    maxLength={100}
                    disabled={pending}
                    value={seed}
                    onChange={(e) => setSeed(e.target.value)}
                  />
                </label>
                <button
                  disabled={pending}
                  onClick={() => setSeed(crypto.randomUUID())}
                >
                  <Dices size={16} aria-hidden="true" />
                  New seed
                </button>
              </details>
              <button
                className="training-generate"
                disabled={!canGenerate}
                onClick={() => run(() => generate())}
              >
                Generate private roster
              </button>
              <p className="training-private-note">
                <LockKeyhole size={16} aria-hidden="true" />
                Only the GM sees the roster until reveal.
              </p>
              {encounter && (
                <button
                  className="training-return"
                  disabled={pending}
                  onClick={() => setView("roster")}
                >
                  Return to current roster
                </button>
              )}
            </section>
          </div>
          <details className="panel training-saved">
            <summary>
              Saved encounters ·{" "}
              {saved.filter((e) => e.campaign_id === c.id).length}
            </summary>
            {saved
              .filter((e) => e.campaign_id === c.id)
              .map((e) => (
                <div className="list-row" key={e.id}>
                  <span>
                    Private draft · {habitatLabel(e)} · {e.individuals.length}{" "}
                    Pokémon
                  </span>
                  <button
                    onClick={() => {
                      openEncounter(e);
                    }}
                  >
                    Open
                  </button>
                  <button
                    onClick={() =>
                      run(async () => {
                        await api.deleteEncounterDraft(e.id);
                        setSaved((v) => v.filter((x) => x.id !== e.id));
                      })
                    }
                  >
                    Delete draft
                  </button>
                </div>
              ))}
          </details>
        </section>
      )}
      {published.length > 0 && (!gm || view === "setup" || !encounter) && (
        <div className="panel training-published">
          <h3>Published encounters</h3>
          {published.map((e) => (
            <button
              key={e.id}
              onClick={() => {
                openEncounter(e);
              }}
            >
              {habitatLabel(e)} · {e.individuals.length} Pokémon
            </button>
          ))}
        </div>
      )}
      {!encounter && !gm && (
        <div className="panel training-roster empty">
          <h2>Waiting for a revealed horde</h2>
          <p>The GM will reveal the encounter here when it is ready.</p>
        </div>
      )}
      {encounter && (!gm || view === "roster") && (
        <div className="panel training-roster">
          {gm && (
            <button
              className="training-back"
              disabled={pending}
              onClick={() => setView("setup")}
            >
              Back to setup
            </button>
          )}
          <h2 ref={viewHeading} tabIndex={-1}>
            {encounter.status === "draft"
              ? "Private preparation"
              : "Revealed horde"}
          </h2>
          <p>
            {habitatLabel(encounter)} · {encounter.individuals.length}{" "}
            individuals
          </p>
          {gm && (
            <div className="inline">
              <button disabled={pending} onClick={() => run(save)}>
                Save privately
              </button>
              <button
                className="primary"
                disabled={
                  pending ||
                  !connected ||
                  adoption ||
                  encounter.status !== "draft"
                }
                onClick={() =>
                  run(async () => {
                    if (
                      await execute({ type: "publish_training", encounter })
                    ) {
                      setDraft(null);
                      setCaptures({});
                      setReview(false);
                    }
                  })
                }
              >
                {encounter.status === "published"
                  ? "Revealed to room"
                  : encounter.revision
                    ? "Publish roster update"
                    : "Reveal to room"}
              </button>
              <button
                disabled={
                  pending || encounter.individuals.length >= MAX_ENCOUNTER_SIZE
                }
                onClick={() =>
                  run(async () => {
                    const e = await api.generateEncounter(
                      c.id,
                      encounter.trainer_id,
                      encounter.habitat_id,
                      rank,
                      1,
                      crypto.randomUUID(),
                      encounterHabitatIds(encounter),
                    );
                    change({
                      ...encounter,
                      status: "draft",
                      individuals: [...encounter.individuals, e.individuals[0]],
                    });
                  })
                }
              >
                Add individual
              </button>
            </div>
          )}
          {gm && (
            <details className="training-pool">
              <summary>Habitat replacement pool</summary>
              <div className="inline">
                <input
                  aria-label="Search habitat species"
                  placeholder="Search the selected habitats…"
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setOffset(0);
                  }}
                />
                <button
                  disabled={!offset}
                  onClick={() => setOffset(Math.max(0, offset - 150))}
                >
                  Previous species
                </button>
                <span>
                  {offset + 1}–{Math.min(offset + 150, pool.total)} of{" "}
                  {pool.total}
                </span>
                <button
                  disabled={offset + 150 >= pool.total}
                  onClick={() => setOffset(offset + 150)}
                >
                  Next species
                </button>
              </div>
            </details>
          )}
          <PokemonListSearch
            label="Search roster by Pokémon or form"
            query={rosterQuery}
            change={setRosterQuery}
            count={rosterRows.length}
            total={encounter.individuals.length}
          />
          <div className="training-grid">
            {rosterRows.map(({ p, i, sp }) => {
              const ordinary = details[p.species_id]
                ? [
                    details[p.species_id].Ability1,
                    details[p.species_id].Ability2,
                  ].filter(
                    (a, j, all) =>
                      a &&
                      all.indexOf(a) === j &&
                      catalog.abilities.some((x) => x.Name === a),
                  )
                : [];
              const capture = captures[p.id];
              return (
                <article className="panel training-card" key={p.id}>
                  <div className="training-card-heading">
                    <img
                      className="training-sprite"
                      src={encounterSprite(sp?.Image)}
                      alt=""
                    />
                    <div>
                      <span className="eyebrow">
                        Individual {String(i + 1).padStart(2, "0")}
                      </span>
                      <h3>{sp?.Name ?? p.species_id}</h3>
                      <p>
                        {p.rank}
                        {gm
                          ? ` · ${p.ability || "Ability requires catalog adjudication"}`
                          : ""}
                      </p>
                    </div>
                  </div>
                  {gm &&
                    (details[p.species_id]?.Creation?.unresolved_fields
                      ?.length ?? 0) > 0 && (
                      <p className="notice">
                        Species metadata needs GM adjudication before capture
                        confirmation.
                      </p>
                    )}
                  {p.conditions && (
                    <p className="notice">Habitat condition: {p.conditions}</p>
                  )}
                  {gm && (
                    <>
                      <button
                        disabled={pending}
                        onClick={() => run(() => replace(p.id))}
                      >
                        Reroll individual
                      </button>
                      <details className="training-edit">
                        <summary>Edit individual {i + 1}</summary>
                        <div className="form-grid">
                          <label>
                            Rank
                            <select
                              value={p.rank}
                              onChange={(e) =>
                                editIndividual(p.id, { rank: e.target.value })
                              }
                            >
                              {ranks.map((r) => (
                                <option key={r}>{r}</option>
                              ))}
                            </select>
                          </label>
                          <label>
                            Ordinary ability
                            <select
                              value={p.ability}
                              onChange={(e) =>
                                editIndividual(p.id, {
                                  ability: e.target.value,
                                })
                              }
                            >
                              <option value="">Unresolved</option>
                              {ordinary.map((a) => (
                                <option key={a}>{a}</option>
                              ))}
                            </select>
                          </label>
                          <label>
                            Replace species
                            <select
                              value=""
                              onChange={(e) =>
                                run(() => replace(p.id, e.target.value))
                              }
                            >
                              <option value="">Choose from pool…</option>
                              {pool.entries.map((s) => (
                                <option key={s.AppId} value={s.AppId}>
                                  {s.Name}
                                </option>
                              ))}
                            </select>
                          </label>
                        </div>
                        <div className="inline">
                          <button
                            disabled={
                              pending || encounter.individuals.length === 1
                            }
                            onClick={() =>
                              change({
                                ...encounter,
                                status: "draft",
                                individuals: encounter.individuals.filter(
                                  (x) => x.id !== p.id,
                                ),
                              })
                            }
                          >
                            Remove
                          </button>
                        </div>
                      </details>
                      {canResolve && (
                        <>
                          <label>
                            Capture for
                            <select
                              disabled={pending}
                              value={capture?.request.sheet.trainer_id ?? ""}
                              onChange={(e) =>
                                run(() => selectCapture(p.id, e.target.value))
                              }
                            >
                              <option value="">Not captured</option>
                              {trainers.map((t) => (
                                <option key={t.id} value={t.id}>
                                  {t.name}
                                </option>
                              ))}
                            </select>
                          </label>
                          {capture && (
                            <>
                              <p>
                                HP {capture.preview.sheet.max_hp} ·{" "}
                                {Object.entries(capture.preview.sheet.stats)
                                  .map(([k, v]) => `${k} ${v}`)
                                  .join(" · ")}
                              </p>
                              <p>
                                Moves:{" "}
                                {capture.preview.sheet.moves.join(", ") ||
                                  "None"}
                              </p>
                              {[
                                ...capture.preview.errors,
                                ...capture.preview.approvals,
                                ...capture.preview.warnings,
                              ].map((m, j) => (
                                <p
                                  key={j}
                                  className={
                                    capture.preview.errors.includes(m)
                                      ? "error"
                                      : "notice"
                                  }
                                >
                                  {m}
                                </p>
                              ))}
                              <button onClick={() => setEditor(p.id)}>
                                Adjust captured sheet
                              </button>
                              <button
                                disabled={pending}
                                onClick={() =>
                                  run(async () => {
                                    const edited = {
                                      ...capture.request,
                                      trainer_revision:
                                        c.sheets[
                                          capture.request.sheet.trainer_id!
                                        ]?.revision ?? null,
                                    };
                                    const v = await api.previewCapture(
                                      c,
                                      encounter,
                                      p.id,
                                      edited.sheet.trainer_id!,
                                      edited,
                                    );
                                    setCaptures((x) => ({ ...x, [p.id]: v }));
                                    setReview(false);
                                  })
                                }
                              >
                                Refresh preview
                              </button>
                            </>
                          )}
                        </>
                      )}
                    </>
                  )}
                </article>
              );
            })}
          </div>
          {gm && canResolve && (
            <section
              className="training-resolution"
              aria-label="Encounter outcome"
            >
              <h3>Training Point rewards</h3>
              <p>
                Award participating trainers’ Training Point pools. Owners can
                import the points and distribute them to their Pokémon in
                Library. Awards are manual and recorded against this encounter.
                Leave zero for no award.
              </p>
              {sheetValues(c.sheets)
                .filter((s) => s.kind === "trainer" && !s.archived)
                .map((s) => (
                  <label className="list-row" key={s.id}>
                    {s.name} · Training Point pool
                    <input
                      aria-label={`Training Points for ${s.name}`}
                      type="number"
                      min={0}
                      max={100000}
                      value={reward[s.id] ?? 0}
                      onChange={(e) => {
                        setReward((v) => ({
                          ...v,
                          [s.id]: Number(e.target.value),
                        }));
                        setReview(false);
                      }}
                    />
                  </label>
                ))}
              <label>
                GM outcome / adjudication reason
                <input
                  maxLength={850}
                  value={reason}
                  onChange={(e) => {
                    setReason(e.target.value);
                    setReview(false);
                  }}
                  placeholder="Confirm captures, unresolved catalog details and rewards…"
                />
              </label>
              <div className="inline">
                <button
                  disabled={
                    pending || !connected || !reason.trim() || errors.length > 0
                  }
                  onClick={() => run(prepareReview)}
                >
                  Review outcome
                </button>
                <details>
                  <summary>Manage encounter</summary>
                  <button
                    disabled={pending || !connected || !reason.trim()}
                    onClick={() =>
                      run(async () => {
                        if (
                          await execute({
                            type: "cancel_training",
                            encounter_id: encounter.id,
                            reason,
                          })
                        ) {
                          setDraft(null);
                          setCaptures({});
                        }
                      })
                    }
                  >
                    Cancel encounter
                  </button>
                </details>
              </div>
              {review && (
                <div className="notice training-review">
                  <h3>Confirm assumed victory</h3>
                  <p>
                    {selected.length} captures ·{" "}
                    {awards.reduce(
                      (sum, a) =>
                        sum +
                        (a.preview.sheet.workflow?.training_points ?? 0) -
                        (a.request.sheet.workflow?.training_points ?? 0),
                      0,
                    )}{" "}
                    Training Points
                  </p>
                  {selected.length > 0 && (
                    <PokemonListSearch
                      label="Search captures by Pokémon or form"
                      query={captureQuery}
                      change={setCaptureQuery}
                      count={visibleCaptures.length}
                      total={selected.length}
                    />
                  )}
                  {visibleCaptures.map((v) => (
                    <p key={v.request.sheet.id}>
                      {v.request.sheet.name} →{" "}
                      {c.sheets[v.request.sheet.trainer_id!]?.name} ·{" "}
                      {v.request.sheet.rank}
                    </p>
                  ))}
                  {selected
                    .flatMap((v) => v.preview.approvals)
                    .map((a, i) => (
                      <p key={i}>GM acceptance: {a}</p>
                    ))}
                  {awards.map((a) => (
                    <div key={a.request.sheet.id}>
                      <p>
                        {a.preview.sheet.name}: {a.request.amount} requested →{" "}
                        {(a.preview.sheet.workflow?.training_points ?? 0) -
                          (a.request.sheet.workflow?.training_points ?? 0)}{" "}
                        TP awarded
                      </p>
                      {[...a.preview.warnings, ...a.preview.approvals].map(
                        (message, i) => (
                          <p key={i}>{message}</p>
                        ),
                      )}
                    </div>
                  ))}
                  <p>{reason}</p>
                  <button
                    className="primary"
                    disabled={pending || !connected || errors.length > 0}
                    onClick={() => run(confirm)}
                  >
                    Confirm captures and rewards
                  </button>
                </div>
              )}
            </section>
          )}
        </div>
      )}
      <details className="panel training-history">
        <summary>Completed training encounters · {history.length}</summary>
        {!history.length && <p>No completed encounters yet.</p>}
        {history
          .slice()
          .reverse()
          .map((e) => {
            const owned = Object.values(e.captured).filter(
              (id): id is string => !!id && c.sheets[id]?.owner_id === playerId,
            );
            return (
              <div className="list-row" key={e.id}>
                <div>
                  <strong>
                    {habitatLabel(e)} · {e.status}
                  </strong>
                  <p>
                    Victory{" "}
                    {e.status === "resolved" ? "assumed" : "not resolved"} ·{" "}
                    {Object.keys(e.captured).length} captured ·{" "}
                    {e.individuals.length - Object.keys(e.captured).length} not
                    captured
                  </p>
                  <p>{e.reason}</p>
                  <p>
                    {Object.entries(e.rewards)
                      .map(([id, n]) => `${c.sheets[id]?.name ?? id}: ${n} TP`)
                      .join(" · ")}
                  </p>
                </div>
                {owned.length > 0 && (
                  <button
                    disabled={pending || !connected}
                    onClick={() =>
                      run(() =>
                        pull([
                          ...new Set([
                            ...owned,
                            ...owned
                              .map((id) => c.sheets[id]?.trainer_id)
                              .filter((x): x is string => !!x),
                          ]),
                        ]),
                      )
                    }
                  >
                    Import my captured Pokémon
                  </button>
                )}
              </div>
            );
          })}
      </details>
      {browseHabitat && (
        <HabitatPokemonBrowser
          key={`${catalog.hash}:${browseHabitat.habitat_id}`}
          habitat={browseHabitat}
          catalogHash={catalog.hash}
          close={() => setBrowseHabitat(null)}
        />
      )}
      {editor && encounter && captures[editor] && (
        <SheetEditor
          key={editor}
          catalog={catalog}
          initial={captures[editor].request.sheet}
          trainers={trainers}
          draftRequest={captures[editor].request}
          close={() => setEditor(null)}
          saved={async () => {}}
          previewRequest={async (req) =>
            (
              await api.previewCapture(
                c,
                encounter,
                editor,
                req.sheet.trainer_id ?? "",
                req,
              )
            ).preview
          }
          captureSave={async (req) => {
            const v = await api.previewCapture(
              c,
              encounter,
              editor,
              req.sheet.trainer_id ?? "",
              req,
            );
            if (v.preview.errors.length)
              throw Error(v.preview.errors.join("; "));
            setCaptures((x) => ({ ...x, [editor]: v }));
            setReview(false);
          }}
        />
      )}
    </div>
  );
}
