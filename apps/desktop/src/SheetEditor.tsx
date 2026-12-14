import { useEffect, useRef, useState } from "react";
import type { PokemonGender } from "./bindings/PokemonGender";
import type { Sheet } from "./bindings/Sheet";
import type { WorkflowRequest } from "./bindings/WorkflowRequest";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
import type { AppError } from "./bindings/AppError";
import type { Catalog, Species, CatalogEntry } from "./catalog";
import { attributes, ranks, isOrdinaryEvolution } from "./catalog";
import { api, errorOf } from "./api";
import { newBuild } from "./sheets";
const steps = [
  "Identity",
  "Attributes",
  "Socials",
  "Skills",
  "Abilities",
  "Moves",
  "Review",
];
const operations = [
  "describe",
  "allocate",
  "rank_up",
  "learn",
  "forget",
  "retrain",
  "prepare_evolution",
  "evolve",
  "ability",
  "award",
  "bond",
  "resources",
  "inventory",
  "equip",
  "unequip",
  "exception",
];
const labels: Record<string, string> = {
  describe: "Name and notes",
  allocate: "Spend unallocated points",
  rank_up: "Rank up",
  learn: "Learn or replace a move",
  forget: "Forget a move / resolve evolution capacity",
  retrain: "Retrain allocations",
  prepare_evolution: "Prepare evolution",
  evolve: "Complete evolution",
  ability: "Select or request an ability",
  award: "Training Point award / correction",
  bond: "Happiness / Loyalty",
  resources: "Healing / Will / conditions",
  inventory: "Inventory grant / correction",
  equip: "Equip an owned item",
  unequip: "Put a held item away",
  exception: "GM-reviewed rebuild / rule exception",
};
import { skills } from "./skills";
/** What the GM applies directly to any campaign character (the server's
 * `creation::GM_ADJUSTMENTS`); players propose these instead. */
export const gmAdjustments = ["award", "inventory", "resources", "bond"];
/** How a campaign character is saved: the server applies the change, or
 * the GM receives it as a proposal when it needs their approval. */
export type CampaignSave = {
  commit: (request: WorkflowRequest) => Promise<void>;
  propose: (request: WorkflowRequest) => Promise<void>;
  /** Not connected to the campaign: changes cannot be saved. */
  offline: boolean;
  /** Retained command: only the original command may be retried. */
  pending?: boolean;
  /** The GM adjusts this character directly, as its approver: only
   * `gmAdjustments` are offered and they apply at once. */
  adjust?: (request: WorkflowRequest) => Promise<void>;
  /** The GM's own character (an opponent): the GM approves its changes
   * directly instead of asking. */
  gmOwn?: boolean;
};

export default function SheetEditor({
  initial,
  catalog,
  trainers,
  close,
  saved,
  draftRequest,
  previewRequest,
  captureSave,
  campaign,
  readOnly,
  onError,
}: {
  initial: Sheet;
  catalog: Catalog;
  trainers: Sheet[];
  close: () => void;
  saved: () => Promise<void>;
  /** Starts from this request (a capture being edited). */
  draftRequest?: WorkflowRequest | null;
  previewRequest?: (request: WorkflowRequest) => Promise<WorkflowPreview>;
  captureSave?: (request: WorkflowRequest) => Promise<void>;
  /** A campaign character: saved on the server. */
  campaign?: CampaignSave;
  /** Shown instead of saving: the character cannot change here. */
  readOnly?: string;
  /** Keep rejected writes visible even after this editor is dismissed. */
  onError?: (error: AppError) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const mounted = useRef(false);
  const submitting = useRef(false);
  useEffect(() => {
    mounted.current = true;
    const previous =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    const element = dialog.current;
    element?.showModal();
    return () => {
      mounted.current = false;
      element?.close();
      if (previous?.isConnected) previous.focus();
    };
  }, []);
  const gmAdjust = !!campaign?.adjust;
  const [request, setRequest] = useState<WorkflowRequest>(
    () =>
      draftRequest ?? {
        operation_id: crypto.randomUUID(),
        expected_revision: initial.revision,
        trainer_revision:
          trainers.find((t) => t.id === initial.trainer_id)?.revision ?? null,
        rules_version: 1,
        catalog_hash: catalog.hash,
        kind: gmAdjust
          ? "award"
          : initial.revision
            ? initial.workflow?.status === "strict"
              ? "describe"
              : "review"
            : "create",
        sheet: {
          ...structuredClone(initial),
          rank:
            !initial.revision && initial.kind === "pokemon"
              ? (trainers.find((t) => t.id === initial.trainer_id)?.rank ??
                initial.rank)
              : initial.rank,
          workflow: initial.workflow ?? newBuild(),
        },
        move_name: "",
        replacement: "",
        method: "ordinary",
        target_species: "",
        amount: 0,
        reason: gmAdjust
          ? "GM adjustment"
          : initial.revision
            ? "Character update"
            : "Character created",
      },
  );
  const [step, setStep] = useState(0);
  const [checked, setChecked] = useState<{
    request: WorkflowRequest;
    preview: WorkflowPreview | null;
  } | null>(null);
  const pending = checked?.request !== request;
  const preview = pending ? null : checked.preview;
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [extra, setExtra] = useState("");
  const [item, setItem] = useState("");
  const [moveSearch, setMoveSearch] = useState("");
  const sheet = request.sheet;
  const moveNames = new Map(
    catalog.moves.map((m) => [
      m.Name,
      new Set([m.Name, ...(m.LegacyNames ?? [])]),
    ]),
  );
  const sameMove = (stored: string, name: string) =>
    moveNames.get(name)?.has(stored) ?? stored === name;
  const build = sheet.workflow ?? newBuild();
  const [speciesDetail, setSpeciesDetail] = useState<Species | null>(null);
  const [abilityDetail, setAbilityDetail] = useState<CatalogEntry | null>(null);
  const species =
    speciesDetail?.AppId === sheet.species_id ? speciesDetail : null;
  useEffect(() => {
    let cancelled = false;
    setSpeciesDetail(null);
    if (sheet.species_id)
      api
        .catalogEntry<Species>("species", sheet.species_id)
        .then((value) => {
          if (!cancelled) setSpeciesDetail(value);
        })
        .catch((e) => {
          if (!cancelled) setError(errorOf(e).message);
        });
    return () => {
      cancelled = true;
    };
  }, [sheet.species_id]);
  useEffect(() => {
    let cancelled = false;
    setAbilityDetail(null);
    const entry = catalog.abilities.find((a) => a.Name === sheet.ability);
    if (entry)
      api
        .catalogEntry<CatalogEntry>("abilities", entry.AppId)
        .then((value) => {
          if (!cancelled) setAbilityDetail(value);
        })
        .catch((e) => {
          if (!cancelled) setError(errorOf(e).message);
        });
    return () => {
      cancelled = true;
    };
  }, [sheet.ability, catalog]);
  const creation = ["create", "review", "exception"].includes(request.kind);
  const allocation = creation || ["allocate", "retrain"].includes(request.kind);
  const change = (patch: Partial<WorkflowRequest>) =>
    setRequest((r) => ({ ...r, ...patch }));
  const edit = (patch: Partial<Sheet>) =>
    setRequest((r) => ({ ...r, sheet: { ...r.sheet, ...patch } }));
  const editBuild = (patch: Partial<typeof build>) =>
    edit({ workflow: { ...build, ...patch } });
  useEffect(() => {
    let cancelled = false;
    const timer = setTimeout(
      () =>
        (previewRequest ?? api.previewWorkflow)(request)
          .then((preview) => {
            if (!cancelled) {
              setChecked({ request, preview });
              setError("");
            }
          })
          .catch((e) => {
            if (!cancelled) {
              setChecked({ request, preview: null });
              setError(errorOf(e).message);
            }
          }),
      250,
    );
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [request, previewRequest]);
  async function submit() {
    if (
      submitting.current ||
      readOnly ||
      campaign?.offline ||
      campaign?.pending
    )
      return;
    submitting.current = true;
    setBusy(true);
    setError("");
    try {
      if (captureSave) await captureSave(request);
      else if (campaign?.adjust) await campaign.adjust(request);
      else if (campaign)
        await (needsGm ? campaign.propose : campaign.commit)(request);
      else throw new Error("This character cannot change here.");
      await saved();
      if (mounted.current) close();
    } catch (e) {
      const error = errorOf(e);
      onError?.(error);
      if (mounted.current) setError(error.message);
    } finally {
      submitting.current = false;
      if (mounted.current) setBusy(false);
    }
  }
  const number = (
    label: string,
    value: number,
    onChange: (n: number) => void,
    min = 0,
    max = 999,
  ) => (
    <label key={label}>
      {label}
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </label>
  );
  const visible = creation ? steps[step] : "Operation";
  const budget = (pool: "Attributes" | "Socials" | "Skills") => {
    const remaining = preview?.remaining[pool];
    return (
      <p
        className={
          remaining != null && remaining < 0 ? "warning-text" : "muted"
        }
      >
        {remaining == null
          ? pending
            ? "Updating point budget…"
            : "Point budget unavailable."
          : remaining < 0
            ? `${Math.abs(remaining)} ${remaining === -1 ? "point" : "points"} over budget`
            : `${remaining} ${remaining === 1 ? "point" : "points"} remaining`}
      </p>
    );
  };
  // The GM approves their own characters' changes and direct adjustments.
  const asGm = gmAdjust || !!campaign?.gmOwn;
  const needsGm = !!campaign && !asGm && !!preview?.approvals.length;
  const applyLabel = captureSave
    ? "Keep validated capture"
    : gmAdjust || (asGm && !!preview?.approvals.length)
      ? "Apply as GM"
      : needsGm
        ? "Ask the GM"
        : request.kind === "create"
          ? sheet.kind === "pokemon"
            ? "Create Pokémon"
            : "Create trainer"
          : request.kind === "review"
            ? "Finalize sheet review"
            : "Apply progression";
  return (
    <dialog
      className="workflow-dialog"
      ref={dialog}
      role="dialog"
      aria-modal="true"
      aria-label="Character workflow"
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key !== "Tab") return;
        const nodes = [
          ...event.currentTarget.querySelectorAll<HTMLElement>(
            "button, input, select, textarea, a[href], [tabindex]",
          ),
        ].filter(
          (node) =>
            node.tabIndex >= 0 &&
            !node.matches(":disabled") &&
            node.getClientRects().length > 0,
        );
        const first = nodes[0],
          last = nodes.at(-1);
        if (!first || !last) {
          event.preventDefault();
          event.currentTarget.focus();
        } else if (
          event.shiftKey &&
          (document.activeElement === first ||
            document.activeElement === event.currentTarget)
        ) {
          event.preventDefault();
          last.focus();
        } else if (
          !event.shiftKey &&
          (document.activeElement === last ||
            document.activeElement === event.currentTarget)
        ) {
          event.preventDefault();
          first.focus();
        }
      }}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <div className="modal editor">
        <div className="modal-head">
          <div>
            <span className="eyebrow">
              {gmAdjust
                ? "GM ADJUSTMENT"
                : readOnly
                  ? "ON THIS COMPUTER · READ-ONLY"
                  : "CREATION & PROGRESSION"}
            </span>
            <h2>{initial.revision ? sheet.name : `Create ${sheet.kind}`}</h2>
          </div>
          <button autoFocus onClick={close}>
            Close
          </button>
        </div>
        {creation && (
          <div className="tabs">
            {steps.map((s, i) => (
              <button
                key={s}
                className={step === i ? "active" : ""}
                onClick={() => setStep(i)}
              >
                {i + 1}. {s}
              </button>
            ))}
          </div>
        )}
        <div className="editor-body">
          {error && (
            <div className="error" role="alert">
              {error}
            </div>
          )}
          {!!initial.revision && (
            <label>
              Operation
              <select
                value={request.kind}
                onChange={(e) => {
                  change({
                    kind: e.target.value,
                    operation_id: crypto.randomUUID(),
                    sheet: {
                      ...structuredClone(initial),
                      workflow: initial.workflow ?? newBuild(),
                    },
                    move_name: "",
                    replacement: "",
                    target_species: "",
                    amount: 0,
                  });
                  setStep(0);
                }}
              >
                {!gmAdjust && initial.workflow?.status !== "strict" && (
                  <option value="review">Review legacy sheet</option>
                )}
                {operations
                  .filter(
                    (k) =>
                      (initial.kind === "pokemon" ||
                        !["equip", "unequip"].includes(k)) &&
                      (!gmAdjust || gmAdjustments.includes(k)),
                  )
                  .map((k) => (
                    <option key={k} value={k}>
                      {k === "award" && initial.kind === "pokemon" && !gmAdjust
                        ? "Legacy Pok�mon balance correction (GM)"
                        : labels[k]}
                    </option>
                  ))}
              </select>
            </label>
          )}
          {(visible === "Identity" || request.kind === "describe") && (
            <div className="form-grid">
              <label>
                Name
                <input
                  value={sheet.name}
                  maxLength={200}
                  onChange={(e) => edit({ name: e.target.value })}
                />
              </label>
              {sheet.kind === "pokemon" && (
                <label>
                  Gender
                  <select
                    value={sheet.gender ?? ""}
                    onChange={(e) =>
                      edit({
                        gender: (e.target.value || undefined) as
                          PokemonGender | undefined,
                      })
                    }
                  >
                    <option value="">Unspecified</option>
                    <option value="male">Male</option>
                    <option value="female">Female</option>
                    <option value="genderless">Genderless</option>
                  </select>
                </label>
              )}
              {creation && (
                <>
                  {sheet.kind === "trainer" ? (
                    <label>
                      Age group
                      <select
                        value={build.age}
                        onChange={(e) => editBuild({ age: e.target.value })}
                      >
                        {["Child", "Teen", "Adult", "Senior"].map((a) => (
                          <option key={a}>{a}</option>
                        ))}
                      </select>
                    </label>
                  ) : (
                    <>
                      <label>
                        Trainer
                        <select
                          disabled={!!captureSave}
                          value={sheet.trainer_id ?? ""}
                          onChange={(e) => {
                            const t = trainers.find(
                              (t) => t.id === e.target.value,
                            );
                            change({
                              trainer_revision: t?.revision ?? null,
                              sheet: {
                                ...sheet,
                                trainer_id: t?.id ?? null,
                                rank:
                                  build.origin === "starter"
                                    ? (t?.rank ?? sheet.rank)
                                    : sheet.rank,
                              },
                            });
                          }}
                        >
                          <option value="">Select trainer</option>
                          {trainers.map((t) => (
                            <option key={t.id} value={t.id}>
                              {t.name} · {t.rank}
                            </option>
                          ))}
                        </select>
                      </label>
                      <label>
                        Origin
                        <select
                          disabled={!!captureSave}
                          value={build.origin}
                          onChange={(e) =>
                            editBuild({ origin: e.target.value })
                          }
                        >
                          {[
                            "starter",
                            "captured",
                            "narrative",
                            "opponent",
                            "legacy",
                          ].map((o) => (
                            <option key={o}>{o}</option>
                          ))}
                        </select>
                      </label>
                      <label>
                        Species / form
                        <select
                          disabled={!!captureSave}
                          value={sheet.species_id ?? ""}
                          onChange={(e) => {
                            const s = catalog.species.find(
                              (s) => s.AppId === e.target.value,
                            );
                            if (s)
                              edit({
                                species_id: s.AppId,
                                name: sheet.name || s.Name,
                                ability: s.Ability1,
                                workflow: {
                                  ...build,
                                  available_abilities: [
                                    s.Ability1,
                                    s.Ability2,
                                  ].filter(Boolean),
                                },
                              });
                          }}
                        >
                          <option value="">Select species</option>
                          {catalog.species.map((s) => (
                            <option key={s.AppId} value={s.AppId}>
                              {s.Name}
                            </option>
                          ))}
                        </select>
                      </label>
                    </>
                  )}
                  <label>
                    Rank
                    <select
                      value={sheet.rank}
                      disabled={
                        !!captureSave ||
                        (sheet.kind === "pokemon" && build.origin === "starter")
                      }
                      onChange={(e) => edit({ rank: e.target.value })}
                    >
                      {ranks.map((r) => (
                        <option key={r}>{r}</option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Defense rules
                    <select
                      disabled={!!captureSave}
                      value={build.profile.defenses}
                      onChange={(e) =>
                        editBuild({
                          profile: {
                            ...build.profile,
                            defenses: e.target.value,
                          },
                        })
                      }
                    >
                      <option value="split">
                        Vitality DEF / Insight S.DEF
                      </option>
                      <option value="vitality">
                        Vitality for both defenses
                      </option>
                    </select>
                  </label>
                  <label>
                    HP rule
                    <select
                      disabled={!!captureSave}
                      value={build.profile.hp}
                      onChange={(e) =>
                        editBuild({
                          profile: { ...build.profile, hp: e.target.value },
                        })
                      }
                    >
                      <option value="vitality">Base HP + Vitality</option>
                      <option value="highest_limit">
                        Base HP + attribute with higher species limit
                      </option>
                    </select>
                  </label>
                </>
              )}
              <label>
                Nature
                <select
                  value={sheet.nature}
                  onChange={(e) => edit({ nature: e.target.value })}
                  disabled={!creation}
                >
                  <option value="">Select nature</option>
                  {catalog.natures.map((n) => (
                    <option key={n.Name}>{n.Name}</option>
                  ))}
                </select>
              </label>
              <label>
                Notes
                <textarea
                  value={sheet.notes}
                  maxLength={20000}
                  onChange={(e) => edit({ notes: e.target.value })}
                />
              </label>
            </div>
          )}
          {(visible === "Attributes" || (!creation && allocation)) && (
            <>
              <h3>Attribute allocations</h3>
              {budget("Attributes")}
              <p>
                Enter allocated points, not total scores. Species baselines and
                ability modifiers are calculated separately.
              </p>
              <div className="form-grid">
                {attributes
                  .filter((a) => sheet.kind === "pokemon" || a !== "Special")
                  .map((a) => (
                    <label key={a}>
                      {a}
                      <small>
                        Base{" "}
                        {preview?.baselines[a] ?? String(species?.[a] ?? 1)} ·
                        Modifier {preview?.modifiers[a] ?? 0} · Effective{" "}
                        {preview?.sheet.stats[a] ?? "—"}
                      </small>
                      <input
                        type="number"
                        min={0}
                        max={14}
                        value={build.allocations[a] ?? 0}
                        onChange={(e) =>
                          editBuild({
                            allocations: {
                              ...build.allocations,
                              [a]: Number(e.target.value),
                            },
                          })
                        }
                      />
                    </label>
                  ))}
              </div>
            </>
          )}
          {(visible === "Socials" || (!creation && allocation)) && (
            <>
              <h3>Social allocations</h3>
              {budget("Socials")}
              <div className="form-grid">
                {["Tough", "Cool", "Beauty", "Cute", "Clever"].map((a) =>
                  number(
                    a,
                    build.socials[a] ?? 0,
                    (n) => editBuild({ socials: { ...build.socials, [a]: n } }),
                    0,
                    6,
                  ),
                )}
              </div>
            </>
          )}
          {(visible === "Skills" || (!creation && allocation)) && (
            <>
              <h3>Skills</h3>
              {budget("Skills")}
              <div className="form-grid">
                {[...new Set([...skills, ...Object.keys(sheet.skills)])]
                  .filter(
                    (k) =>
                      sheet.kind === "trainer" ||
                      !["Empathy", "Throw", "Weapons"].includes(k),
                  )
                  .map((k) =>
                    number(
                      k,
                      sheet.skills[k] ?? 0,
                      (n) => edit({ skills: { ...sheet.skills, [k]: n } }),
                      0,
                      5,
                    ),
                  )}
              </div>
              <div className="inline">
                <input
                  placeholder="Extra skill name (GM authorization)"
                  value={extra}
                  onChange={(e) => setExtra(e.target.value)}
                />
                <button
                  onClick={() => {
                    if (extra.trim()) {
                      edit({ skills: { ...sheet.skills, [extra.trim()]: 0 } });
                      setExtra("");
                    }
                  }}
                >
                  Add extra skill
                </button>
              </div>
            </>
          )}
          {(visible === "Abilities" || request.kind === "ability") &&
            sheet.kind === "pokemon" && (
              <>
                <h3>Abilities</h3>
                <p>
                  Ordinary abilities are available outside battle. Choose one
                  for combat. Hidden and exceptional abilities require GM
                  acceptance.
                </p>
                <label>
                  Selected battle ability
                  <select
                    disabled={!!captureSave}
                    value={sheet.ability}
                    onChange={(e) => edit({ ability: e.target.value })}
                  >
                    <option value="">Select ability</option>
                    {[
                      ...new Set([
                        ...build.available_abilities,
                        species?.Ability1,
                        species?.Ability2,
                        species?.HiddenAbility,
                        ...catalog.abilities.map((a) => a.Name),
                      ]),
                    ]
                      .filter((a): a is string => !!a)
                      .map((a) => (
                        <option key={a}>{a}</option>
                      ))}
                  </select>
                </label>
                <p>{abilityDetail?.Effect}</p>
                {creation && !captureSave && (
                  <button
                    onClick={() =>
                      editBuild({
                        available_abilities: [
                          ...new Set([
                            ...build.available_abilities,
                            sheet.ability,
                          ]),
                        ].filter(Boolean),
                      })
                    }
                  >
                    Include selected exceptional ability in request
                  </button>
                )}
              </>
            )}
          {visible === "Moves" && sheet.kind === "pokemon" && (
            <>
              <h3>Starting moves</h3>
              <p>
                Eligibility and capacity are checked by Rust. Higher-rank moves
                remain visible with their requirements.
              </p>
              {species?.LearnsetRule && (
                <>
                  <p>
                    Mew can learn any catalog move at Ace rank or higher. Normal
                    learning costs and capacity apply.
                  </p>
                  <label>
                    Search starting moves
                    <input
                      value={moveSearch}
                      onChange={(e) => setMoveSearch(e.target.value)}
                      placeholder="Move name"
                      type="search"
                    />
                  </label>
                </>
              )}
              {(species?.Moves ?? [])
                .filter(
                  (m) =>
                    !species?.LearnsetRule ||
                    m.Name.toLowerCase().includes(moveSearch.toLowerCase()),
                )
                .map((m) => (
                  <label className="checkbox" key={m.Name}>
                    <input
                      type="checkbox"
                      checked={sheet.moves.some((n) => sameMove(n, m.Name))}
                      onChange={(e) =>
                        edit({
                          moves: e.target.checked
                            ? [...sheet.moves, m.Name]
                            : sheet.moves.filter((n) => !sameMove(n, m.Name)),
                        })
                      }
                    />
                    {m.Name} · {m.Learned}
                  </label>
                ))}
            </>
          )}
          {request.kind === "learn" && (
            <div className="form-grid">
              <label>
                Learning method
                <select
                  value={request.method}
                  onChange={(e) => change({ method: e.target.value })}
                >
                  {[
                    "ordinary",
                    "pre_evolution",
                    "tm",
                    "tr",
                    "overrank",
                    "tutor",
                  ].map((m) => (
                    <option key={m}>{m}</option>
                  ))}
                </select>
              </label>
              <label>
                Move
                <select
                  value={request.move_name}
                  onChange={(e) => change({ move_name: e.target.value })}
                >
                  <option value="">Select move</option>
                  {catalog.moves.map((m) => (
                    <option key={m.AppId} value={m.Name}>
                      {m.Name} ·{" "}
                      {species?.Moves.find((n) => n.Name === m.Name)?.Learned ??
                        "special method required"}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Forget / replace
                <select
                  value={request.replacement}
                  onChange={(e) => change({ replacement: e.target.value })}
                >
                  <option value="">No replacement</option>
                  {sheet.moves.map((m) => (
                    <option key={m}>{m}</option>
                  ))}
                </select>
              </label>
              {["tm", "tr"].includes(request.method) && (
                <label>
                  Owned TM/TR item
                  <select
                    value={request.target_species}
                    onChange={(e) => change({ target_species: e.target.value })}
                  >
                    <option value="">Select item</option>
                    {Object.entries(sheet.inventory)
                      .filter(([, v]) => (v ?? 0) > 0)
                      .map(([i]) => (
                        <option key={i}>{i}</option>
                      ))}
                  </select>
                </label>
              )}
              {(request.method === "tutor" || !species?.Creation?.stage) &&
                number("Proposed tutor cost", request.amount, (n) =>
                  change({ amount: n }),
                )}
            </div>
          )}
          {request.kind === "forget" && (
            <label>
              Move to forget
              <select
                value={request.move_name}
                onChange={(e) => change({ move_name: e.target.value })}
              >
                <option value="">Select learned move</option>
                {sheet.moves.map((m) => (
                  <option key={m}>{m}</option>
                ))}
              </select>
              <small>
                Recorded in forgotten moves. Learning it again uses the
                applicable cost.
              </small>
            </label>
          )}
          {["prepare_evolution", "evolve"].includes(request.kind) && (
            <>
              <label>
                Direct evolution
                <select
                  value={request.target_species}
                  onChange={(e) => change({ target_species: e.target.value })}
                >
                  <option value="">Select evolution</option>
                  {(species?.Evolutions ?? [])
                    .filter((e) => e.To)
                    .filter((e) => {
                      const target = catalog.species.find(
                        (s) => s.Name === e.To,
                      );
                      return (
                        !!species &&
                        !!target &&
                        isOrdinaryEvolution(species, target, e)
                      );
                    })
                    .map((e) => catalog.species.find((s) => s.Name === e.To))
                    .filter((s): s is NonNullable<typeof s> => !!s)
                    .map((s) => (
                      <option key={s.AppId} value={s.AppId}>
                        {s.Name}
                      </option>
                    ))}
                </select>
              </label>
              <p>
                Prepared target: {build.evolution_ready ?? "none"}. Completion
                requires GM confirmation of the scene. Gender and known moves
                are checked. Other special requirements are guidance for you and
                the GM; evolution does not consume inventory items.
              </p>
              {number(
                "Proposed cost for missing narrative metadata",
                request.amount,
                (n) => change({ amount: n }),
              )}
            </>
          )}
          {request.kind === "award" &&
            number(
              "Training Point award / correction",
              request.amount,
              (n) => change({ amount: n }),
              -100000,
              100000,
            )}
          {request.kind === "bond" && (
            <div className="form-grid">
              {number(
                "Happiness",
                build.happiness,
                (n) => editBuild({ happiness: n }),
                0,
                5,
              )}
              {number(
                "Loyalty",
                build.loyalty,
                (n) => editBuild({ loyalty: n }),
                0,
                5,
              )}
            </div>
          )}
          {request.kind === "resources" && (
            <div className="form-grid">
              {number("Current HP", sheet.hp, (n) => edit({ hp: n }))}
              {number("Current Will", build.will, (n) =>
                editBuild({ will: n }),
              )}
              <label>
                Conditions
                <input
                  value={sheet.conditions.join(", ")}
                  onChange={(e) =>
                    edit({
                      conditions: e.target.value
                        .split(",")
                        .map((c) => c.trim())
                        .filter(Boolean),
                    })
                  }
                />
              </label>
            </div>
          )}
          {["equip", "unequip"].includes(request.kind) && (
            <>
              <p>
                Prepare equipment between battles. Battle item effects are not
                active in this build.
              </p>
              <label>
                {request.kind === "equip"
                  ? "Owned item to equip"
                  : "Held item to put away"}
                <select
                  value={request.move_name}
                  onChange={(e) => change({ move_name: e.target.value })}
                >
                  <option value="">Choose an item</option>
                  {request.kind === "equip" ? (
                    <>
                      {Object.entries(sheet.inventory)
                        .filter(([, quantity]) => (quantity ?? 0) > 0)
                        .map(([name, quantity]) => (
                          <option key={`bulk:${name}`} value={name}>
                            {name} ({quantity} available)
                          </option>
                        ))}
                      {(sheet.stored_items ?? []).map((unit) => (
                        <option key={unit.id} value={unit.id}>
                          {unit.name} — stored
                          {unit.uses > 0 ? `, recorded usage ${unit.uses}` : ""}
                        </option>
                      ))}
                    </>
                  ) : (
                    (sheet.held_items ?? []).map((unit) => (
                      <option key={unit.id} value={unit.id}>
                        {unit.name}
                        {unit.uses > 0 ? ` — recorded usage ${unit.uses}` : ""}
                      </option>
                    ))
                  )}
                </select>
              </label>
              <p>
                Currently held:{" "}
                {(sheet.held_items ?? []).map((unit) => unit.name).join(", ") ||
                  "None"}
                .
              </p>
            </>
          )}
          {request.kind === "inventory" && (
            <>
              <div className="inline">
                <select value={item} onChange={(e) => setItem(e.target.value)}>
                  <option value="">Select item</option>
                  {catalog.items.map((i) => (
                    <option key={i.Name}>{i.Name}</option>
                  ))}
                </select>
                <button
                  onClick={() => {
                    if (item)
                      edit({
                        inventory: {
                          ...sheet.inventory,
                          [item]: (sheet.inventory[item] ?? 0) + 1,
                        },
                      });
                  }}
                >
                  Add
                </button>
              </div>
              <div className="form-grid">
                {Object.entries(sheet.inventory).map(([i, v]) =>
                  number(
                    i,
                    v ?? 0,
                    (n) => edit({ inventory: { ...sheet.inventory, [i]: n } }),
                    0,
                    100000,
                  ),
                )}
              </div>
            </>
          )}
          <label>
            Reason / narrative source
            <input
              maxLength={1000}
              value={request.reason}
              onChange={(e) => change({ reason: e.target.value })}
            />
          </label>
          <div className="workflow-review">
            <h3>Rules preview</h3>
            {pending && <p role="status">Checking current edits…</p>}
            {preview && (
              <>
                <div className="counter-row">
                  {Object.entries(preview.remaining).map(([k, v]) => (
                    <span key={k}>
                      {k} remaining <b>{v}</b>
                    </span>
                  ))}
                </div>
                <p>
                  Cost: <strong>{preview.cost} TP</strong> · Remaining TP:{" "}
                  <strong>
                    {preview.sheet.workflow?.training_points ?? 0}
                  </strong>{" "}
                  · HP {preview.sheet.hp}/{preview.sheet.max_hp} · Will{" "}
                  {preview.sheet.workflow?.will}/
                  {preview.sheet.workflow?.max_will}
                </p>
                <p>
                  {Object.entries(preview.derived)
                    .map(([k, v]) => `${k}: ${v}`)
                    .join(" · ")}
                </p>
                {!!preview.errors.length && (
                  <div className="error" role="alert">
                    {preview.errors.map((e, i) => (
                      <p key={i}>{e}</p>
                    ))}
                  </div>
                )}
                {!!preview.approvals.length && (
                  <div className="notice">
                    <strong>
                      {asGm
                        ? "You approve this change as the GM"
                        : "This change needs the GM's acceptance"}
                    </strong>
                    {preview.approvals.map((e, i) => (
                      <p key={i}>{e}</p>
                    ))}
                  </div>
                )}
                {preview.warnings.map((e, i) => (
                  <p className="muted" key={i}>
                    {e}
                  </p>
                ))}
              </>
            )}
          </div>
        </div>
        {readOnly ? (
          <p className="notice">{readOnly}</p>
        ) : campaign?.offline ? (
          <p className="notice">
            Reconnect to the campaign to save changes; offline, characters are
            read-only.
          </p>
        ) : (
          needsGm && (
            <p className="muted">
              This change needs the GM&apos;s approval. Ask the GM sends it to
              them; it applies once they accept.
            </p>
          )
        )}
        {(busy || campaign?.pending) && (
          <p role="status" className="notice">
            Waiting for server confirmation. You can close this editor safely;
            if confirmation is lost, use Retry original action before submitting
            another change.
          </p>
        )}
        <div className="modal-foot inline between">
          {creation && (
            <div className="inline">
              <button disabled={step === 0} onClick={() => setStep(step - 1)}>
                Back
              </button>
              <button
                disabled={step === steps.length - 1}
                onClick={() => setStep(step + 1)}
              >
                Next
              </button>
            </div>
          )}
          <div className="inline">
            {captureSave && (
              <button disabled={busy} onClick={() => submit()}>
                Keep capture edits
              </button>
            )}
            {!readOnly && (
              <button
                className="primary"
                disabled={
                  busy ||
                  pending ||
                  !preview ||
                  !!preview.errors.length ||
                  !!campaign?.offline ||
                  !!campaign?.pending ||
                  (creation && visible !== "Review")
                }
                onClick={() => submit()}
              >
                {applyLabel}
              </button>
            )}
          </div>
        </div>
      </div>
    </dialog>
  );
}
