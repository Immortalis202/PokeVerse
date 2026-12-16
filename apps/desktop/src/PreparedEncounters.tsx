import { Plus, Swords, Search } from "lucide-react";
import { useEffect, useState, useRef } from "react";
import {
  readyFor,
  snapshot,
  differences,
  readRun,
  recapDraft,
} from "./encounterReview";
import { encounterSprite } from "./encounterSprite";
import type { PrepProps } from "./CampaignPrep";
import type { Sheet } from "./bindings/Sheet";
import type { Action } from "./bindings/Action";
import type { Campaign } from "./bindings/Campaign";
import { copyPreparedSheets } from "./copyPreparedSheets";
import { api } from "./api";
import { ranks } from "./catalog";
import SheetEditor from "./SheetEditor";
import { newSheet, sheetValues } from "./sheets";
import {
  campaignWorkspace,
  workspaceList,
  type WorkspaceRecord,
} from "./campaignApi";
import BattlefieldSetup, { newEncounterField } from "./BattlefieldSetup";

type Choice = { side: "Players" | "Opponents"; active: boolean };
type Unit = {
  key: string;
  sheet: Sheet;
  label: string;
  source?: WorkspaceRecord;
  trainer?: Sheet;
};
type Scene = {
  sheets?: Sheet[];
  publicTitle?: string;
  objectives?: string;
  noteId?: string;
  baseline?: Record<string, ReturnType<typeof snapshot>>;
  instructions: string;
  slots: number;
  field: ReturnType<typeof newEncounterField>;
  choices: Record<string, Choice>;
  rewards: string;
  revisions: Record<string, number>;
};
const empty = (): Scene => ({
  instructions: "",
  slots: 1,
  field: newEncounterField(),
  choices: {},
  rewards: "",
  revisions: {},
});
function template(r: WorkspaceRecord): {
  sheets: Sheet[];
  members?: string[];
  type?: string;
} {
  try {
    const b = JSON.parse(r.body);
    if (Array.isArray(b.sheets)) return b;
  } catch {}
  return { sheets: [] };
}
export function unitsFor(
  c: Campaign,
  records: WorkspaceRecord[],
  inline: Sheet[] = [],
) {
  const units: Unit[] = sheetValues(c.sheets)
    .filter(
      (s) =>
        s.kind === "pokemon" &&
        !s.archived &&
        s.owner_id !== "campaign:opponent",
    )
    .map((sheet) => ({
      key: sheet.id,
      sheet,
      label: c.sheets[sheet.trainer_id ?? ""]?.name ?? "Party",
    }));
  for (const source of records.filter(
    (r) => !r.archived && ["npc", "enemy"].includes(r.kind),
  )) {
    const { sheets } = template(source);
    for (const sheet of sheets.filter(
      (s) => s.kind === "pokemon" && !s.archived,
    )) {
      units.push({
        key: source.id + "/" + sheet.id,
        sheet,
        label: source.title,
        source,
        trainer: sheets.find(
          (t) => t.id === sheet.trainer_id && t.kind === "trainer",
        ),
      });
    }
  }
  for (const sheet of inline)
    units.push({
      sheet,
      label: "This encounter",
      key: "@wild/" + sheet.id,
      source: {
        id: "@wild",
        kind: "enemy",
        revision: 0,
        body: "",
        title: "This encounter",
        author_id: c.gm_id,
        archived: false,
      },
    });
  return units;
}
export function prepareLaunch(scene: Scene, units: Unit[]) {
  const opponents: Sheet[] = [],
    sheet_ids: string[] = [],
    active_sheet_ids: string[] = [],
    sides: Record<string, string> = {};
  const trainers = new Map<string, string>();
  function copy(s: Sheet, trainer_id: string | null) {
    if (!s.workflow || !["strict", "exception"].includes(s.workflow.status))
      throw Error(
        "Finish the battle sheet for " + (s.name || "the unnamed opponent"),
      );
    const copy = structuredClone(s);
    copy.id = crypto.randomUUID();
    copy.trainer_id = trainer_id;
    copy.owner_id = "campaign:opponent";
    copy.notes = "";
    delete copy.trainer_bio;
    copy.workflow!.ledger = [];
    opponents.push(copy);
    return copy.id;
  }
  for (const [key, choice] of Object.entries(scene.choices)) {
    const u = units.find((v) => v.key === key);
    if (!u) throw Error("Remove or replace missing participants first.");
    let id = u.sheet.id;
    if (u.source) {
      let trainerId = null;
      if (u.sheet.trainer_id) {
        if (!u.trainer) throw Error("Missing trainer for " + u.sheet.name);
        trainerId = trainers.get(u.source.id) ?? copy(u.trainer, null);
        trainers.set(u.source.id, trainerId);
      } else if (!choice.active)
        throw Error("Wild Pokémon must start on the field.");
      id = copy(u.sheet, trainerId);
    }
    if (choice.active && u.sheet.hp <= 0)
      throw Error(u.sheet.name + " has fainted.");
    sheet_ids.push(id);
    sides[id] = choice.side;
    if (choice.active) active_sheet_ids.push(id);
  }
  if (!opponents.length || sheet_ids.length > 32)
    throw Error("Choose a prepared opponent and up to 32 participants.");
  for (const side of ["Players", "Opponents"]) {
    const count = active_sheet_ids.filter((id) => sides[id] === side).length;
    if (count < 1 || count > scene.slots)
      throw Error("Choose 1–" + scene.slots + " starters for " + side + ".");
  }
  return {
    type: "start_prepared_battle" as const,
    source_keys: Object.keys(scene.choices),
    opponents,
    sheet_ids,
    active_sheet_ids,
    sides,
    slots_per_side: scene.slots,
    environment: scene.field,
  };
}
const message = (e: unknown) => String((e as Error)?.message ?? e);
export default function PreparedEncounters({
  campaign,
  connected,
  execute,
  onBattle,
  catalog,
  initialId,
  onOpenRecord,
}: PrepProps) {
  const opened = useRef(false);
  const [records, setRecords] = useState<WorkspaceRecord[]>([]);
  const [scene, setScene] = useState(empty);
  const [title, setTitle] = useState("");
  const [selected, setSelected] = useState<WorkspaceRecord>();
  const [review, setReview] = useState<{
    revision: number;
    action: Extract<Action, { type: "start_prepared_battle" }>;
  }>();
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [query, setQuery] = useState("");
  const [archived, setArchived] = useState(false);
  const pendingSave = useRef<{
    id: string;
    key: string;
    operation_id: string;
  } | null>(null);
  const units = unitsFor(campaign, records, scene.sheets);
  const [wild, setWild] = useState<{
    sheet: Sheet;
    trainer: Sheet;
    quantity: number;
  }>();
  const [rank, setRank] = useState("Rookie");
  const [quantity, setQuantity] = useState(1);
  function editWild(sheet?: Sheet) {
    const trainer = {
      ...newSheet(campaign.gm_id, "trainer"),
      name: "Wild Pokémon",
      rank: sheet?.rank ?? rank,
    };
    const copy = structuredClone(sheet ?? newSheet(campaign.gm_id, "pokemon"));
    copy.revision = 0;
    copy.trainer_id = trainer.id;
    copy.owner_id = campaign.gm_id;
    if (copy.workflow) {
      copy.workflow.profile = campaign.rules_profile;
      copy.workflow.origin = "opponent";
    }
    setWild({ sheet: copy, trainer, quantity: sheet ? 1 : quantity });
  }
  const editingCampaign = wild
    ? {
        ...campaign,
        sheets: { ...campaign.sheets, [wild.trainer.id]: wild.trainer },
      }
    : campaign;
  async function saveTemplate(sheet: Sheet) {
    setBusy(true);
    try {
      const id = crypto.randomUUID();
      const result = await campaignWorkspace({
        campaign_id: campaign.id,
        operation: "put",
        operation_id: id,
        id,
        kind: "enemy",
        title: sheet.name,
        archived: false,
        revision: 0,
        body: JSON.stringify({
          type: "wild",
          sheets: copyPreparedSheets([sheet], campaign.gm_id),
        }),
      });
      setRecords([...records, ...result.records]);
      setStatus("Independent template saved in Enemies.");
    } catch (error) {
      setStatus(message(error));
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    let alive = true;
    if (connected)
      workspaceList(campaign.id)
        .then((r) => {
          if (alive) {
            setRecords(r.records);
            if (initialId && !opened.current) {
              opened.current = true;
              const found = r.records.find(
                (x) => x.kind === "encounter" && x.id === initialId,
              );
              if (found) {
                setArchived(found.archived);
                open(found);
              } else setStatus("The linked encounter is unavailable.");
            }
          }
        })
        .catch((e) => {
          if (alive) setStatus(message(e));
        });
    return () => {
      alive = false;
    };
  }, [campaign.id, connected]);
  function update(changes: Partial<Scene>) {
    setReview(undefined);
    setDirty(true);
    setScene({ ...scene, ...changes });
    setStatus("");
  }
  function open(record?: WorkspaceRecord, duplicate = false, discard = false) {
    if (dirty && !discard)
      return setStatus("Save or discard your changes first.");
    try {
      const next = record ? JSON.parse(record.body) : empty();
      if (!next.choices || !next.field || !next.revisions)
        throw Error("This preparation cannot be read.");
      setScene(next);
      setTitle((record?.title ?? "") + (duplicate ? " (copy)" : ""));
      setSelected(duplicate ? undefined : record);
      setReview(undefined);
      setDirty(duplicate);
      setStatus("");
    } catch (e) {
      setStatus(message(e));
    }
  }
  const revisions = (all: Unit[]) =>
    Object.fromEntries(
      all
        .filter((u) => scene.choices[u.key])
        .map((u) => [u.key, u.source?.revision ?? u.sheet.revision]),
    );
  async function save(archive = false) {
    setBusy(true);
    setReview(undefined);
    try {
      const next = {
        ...scene,
        revisions: revisions(units),
        baseline: Object.fromEntries(
          units
            .filter((u) => scene.choices[u.key])
            .map((u) => [u.key, snapshot(u.sheet)]),
        ),
      };
      if (new TextEncoder().encode(JSON.stringify(next)).length > 262144)
        throw Error(
          "This encounter exceeds 256 KiB. Reduce the number of embedded opponents or save them as templates.",
        );
      const key = JSON.stringify([
        selected?.id,
        selected?.revision,
        next,
        title.trim(),
        archive,
      ]);
      if (pendingSave.current?.key !== key)
        pendingSave.current = {
          key,
          id: selected?.id ?? crypto.randomUUID(),
          operation_id: crypto.randomUUID(),
        };
      const { id, operation_id } = pendingSave.current;
      const { records: result } = await campaignWorkspace({
        campaign_id: campaign.id,
        operation: "put",
        operation_id,
        id,
        revision: selected?.revision ?? 0,
        kind: "encounter",
        title: title.trim(),
        archived: archive,
        body: JSON.stringify(next),
      });
      const saved = result.find((r) => r.id === id);
      if (!saved)
        throw Error("Reopen the list to check whether the encounter saved.");
      setRecords([...records.filter((r) => r.id !== id), saved]);
      pendingSave.current = null;
      setSelected(saved);
      setScene(next);
      setDirty(false);
      setStatus(archive ? "Archived." : "Preparation saved.");
    } catch (e) {
      setStatus(message(e));
    } finally {
      setBusy(false);
    }
  }
  async function start() {
    setBusy(true);
    setStatus("");
    try {
      const latest = (await workspaceList(campaign.id)).records;
      const all = unitsFor(campaign, latest, scene.sheets);
      setRecords(latest);
      if (
        latest.find((r) => r.id === selected?.id)?.revision !==
        selected?.revision
      )
        throw Error("Preparation changed. Reopen it before starting.");
      const changed = all.filter(
        (u) =>
          scene.choices[u.key] &&
          scene.revisions[u.key] !== (u.source?.revision ?? u.sheet.revision),
      );
      if (changed.length) {
        setReview(undefined);
        setDirty(true);
        throw Error(
          "Changed since preparation: " +
            changed.map((u) => u.sheet.name).join(", ") +
            ". Review current sheets and save again.",
        );
      }
      if (!selected) return;
      if (
        all.some(
          (u) =>
            scene.choices[u.key] &&
            (!readyFor(u.sheet, campaign.rules_profile) ||
              (u.trainer && !readyFor(u.trainer, campaign.rules_profile))),
        )
      )
        throw Error(
          "Review all selected sheets against the current campaign rules before starting.",
        );
      const action = {
        ...prepareLaunch(scene, all),
        preparation_id: selected.id,
        preparation_revision: selected.revision,
        reviewed_revision: campaign.revision,
      };
      if (!review || review.revision !== campaign.revision) {
        setReview({ revision: campaign.revision, action });
        return;
      }
      if (await execute(review.action)) onBattle();
    } catch (e) {
      setStatus(message(e));
    } finally {
      setBusy(false);
    }
  }
  if (!connected)
    return (
      <p data-unsaved={dirty ? "true" : undefined}>
        Reconnect to prepare encounters. Unsaved changes remain in this window.
      </p>
    );
  const picked = units.filter((u) => scene.choices[u.key]);
  const runs = records
    .filter((r) => r.kind === "run" && readRun(r).source === selected?.id)
    .sort(
      (a, b) =>
        (readRun(b).startedRevision ?? 0) - (readRun(a).startedRevision ?? 0),
    );
  const live = runs.some((r) => !readRun(r).finished);
  async function draftRecap(record: WorkspaceRecord) {
    setBusy(true);
    try {
      const draft = recapDraft(record);
      const known = records.find((r) => r.id === draft.id);
      if (!known)
        await campaignWorkspace({
          ...draft,
          campaign_id: campaign.id,
          operation: "put",
          operation_id: draft.id,
          revision: 0,
        });
      onOpenRecord?.("handout", draft.id);
    } catch (e) {
      setStatus(message(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="prep-scenes" data-unsaved={dirty ? "true" : undefined}>
      {wild && (
        <SheetEditor
          initial={wild.sheet}
          trainers={[wild.trainer]}
          catalog={catalog}
          close={() => setWild(undefined)}
          saved={async () => setWild(undefined)}
          previewRequest={(req) =>
            api.previewCampaignWorkflow(editingCampaign, req)
          }
          campaign={{
            offline: !connected,
            gmOwn: true,
            propose: async () => {
              throw Error("Private encounters do not use player requests.");
            },
            commit: async (req) => {
              const result = await api.previewCampaignWorkflow(
                editingCampaign,
                req,
              );
              if (result.errors.length) throw Error(result.errors.join("; "));
              const choices = { ...scene.choices };
              const sheets = (scene.sheets ?? []).filter(
                (s) => s.id !== wild.sheet.id,
              );
              for (let i = 0; i < wild.quantity; i++) {
                const copy = structuredClone(result.sheet);
                copy.trainer_id = null;
                copy.id = i === 0 ? wild.sheet.id : crypto.randomUUID();
                for (const item of [
                  ...(copy.held_items ?? []),
                  ...(copy.stored_items ?? []),
                ]) {
                  item.id = crypto.randomUUID();
                  item.origin_sheet_id = copy.id;
                }
                sheets.push(copy);
                choices["@wild/" + copy.id] ??= {
                  side: "Opponents",
                  active: true,
                };
              }
              update({ sheets, choices });
            },
          }}
        />
      )}
      <div className="section-head prep-scenes-head">
        <div>
          <h2>Prepared encounters</h2>
          <p>Build your lineup, set the scene, and review rewards.</p>
        </div>
        <button disabled={busy} onClick={() => open()}>
          <Plus size={16} aria-hidden="true" /> New encounter
        </button>
      </div>
      <div className="panel prep-scene-roster">
        <div className="prep-roster-heading">
          <span>
            <Swords size={17} aria-hidden="true" /> Encounter roster
          </span>
          <small>Select an encounter to edit</small>
        </div>
        <div className="inline">
          <label className="checkbox">
            <input
              type="checkbox"
              checked={archived}
              onChange={(e) => setArchived(e.target.checked)}
            />
            Archived
          </label>
          {records
            .filter((r) => r.kind === "encounter" && r.archived === archived)
            .map((r) => (
              <button
                key={r.id}
                aria-pressed={selected?.id === r.id}
                disabled={busy}
                onClick={() => open(r)}
              >
                {r.title}
              </button>
            ))}
        </div>
      </div>
      <fieldset className="panel" disabled={busy}>
        <div className="form-grid">
          <label>
            Private encounter name
            <input
              maxLength={150}
              value={title}
              onChange={(e) => {
                setTitle(e.target.value);
                update({});
              }}
            />
          </label>
          <label>
            Public battle title (optional, shown in party log)
            <input
              maxLength={150}
              value={scene.publicTitle ?? ""}
              onChange={(e) => update({ publicTitle: e.target.value })}
            />
          </label>
          <label>
            Private objectives
            <textarea
              value={scene.objectives ?? ""}
              onChange={(e) => update({ objectives: e.target.value })}
            />
          </label>
          <label>
            Linked GM note
            <select
              value={scene.noteId ?? ""}
              onChange={(e) => update({ noteId: e.target.value })}
            >
              <option value="">None</option>
              {records
                .filter(
                  (r) =>
                    r.kind === "note" && (!r.archived || r.id === scene.noteId),
                )
                .map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.title}
                    {r.archived ? " (archived)" : ""}
                  </option>
                ))}
            </select>
          </label>
          {scene.noteId && (
            <button onClick={() => onOpenRecord?.("note", scene.noteId!)}>
              Open private note
            </button>
          )}
          <label>
            Active slots per side
            <select
              value={scene.slots}
              onChange={(e) => update({ slots: Number(e.target.value) })}
            >
              {[1, 2, 3, 4, 5, 6].map((n) => (
                <option key={n}>{n}</option>
              ))}
            </select>
          </label>
          <label>
            GM instructions
            <textarea
              value={scene.instructions}
              onChange={(e) => update({ instructions: e.target.value })}
            />
          </label>
          <label>
            Suggested rewards
            <textarea
              value={scene.rewards}
              onChange={(e) => update({ rewards: e.target.value })}
            />
          </label>
        </div>
        <h3>Participants · {picked.length}/32</h3>
        <details>
          <summary>One-off wild opponents</summary>
          <p>
            Choose the species and form on the next screen. These Pokémon stay
            in this preparation unless you save a template.
          </p>
          <div className="inline">
            <label>
              Rank
              <select value={rank} onChange={(e) => setRank(e.target.value)}>
                {ranks.map((r) => (
                  <option key={r}>{r}</option>
                ))}
              </select>
            </label>
            <label>
              Quantity
              <input
                type="number"
                min={1}
                max={32 - picked.length}
                value={quantity}
                onChange={(e) => setQuantity(Number(e.target.value))}
              />
            </label>
            <button
              disabled={
                !Number.isInteger(quantity) ||
                quantity < 1 ||
                quantity + picked.length > 32
              }
              onClick={() => editWild()}
            >
              Choose species and build
            </button>
          </div>
        </details>
        {records
          .filter(
            (r) =>
              !r.archived && r.kind === "enemy" && template(r).type === "group",
          )
          .map((r) => (
            <button
              key={r.id}
              onClick={() => {
                const members = template(r).members ?? [];
                if (
                  !members.length ||
                  members.some((id) => !units.some((u) => u.source?.id === id))
                ) {
                  setStatus("This group has missing or incomplete members.");
                  return;
                }
                const choices = { ...scene.choices };
                for (const u of units)
                  if (u.source && members.includes(u.source.id))
                    choices[u.key] = { side: "Opponents", active: true };
                update({ choices });
              }}
            >
              Add {r.title}
            </button>
          ))}
        <div className="prep-search">
          <Search size={16} aria-hidden="true" />
          <input
            type="search"
            aria-label="Find participants"
            placeholder="Search trainers and Pokémon"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
        {Object.keys(scene.choices)
          .filter((k) => !units.some((u) => u.key === k))
          .map((k) => (
            <button
              key={k}
              onClick={() => {
                const choices = { ...scene.choices };
                delete choices[k];
                update({ choices });
              }}
            >
              Remove unavailable participant
            </button>
          ))}
        {units
          .filter(
            (u) =>
              scene.choices[u.key] ||
              (u.label + " " + u.sheet.name)
                .toLowerCase()
                .includes(query.toLowerCase()),
          )
          .map((u) => {
            const choice = scene.choices[u.key];
            const sprite = encounterSprite(
              catalog.species.find((s) => s.AppId === u.sheet.species_id)
                ?.Image,
            );
            return (
              <div key={u.key} className="list-row prep-participant">
                {sprite ? (
                  <img
                    className="prep-participant-sprite"
                    src={sprite}
                    alt=""
                  />
                ) : (
                  <span className="prep-participant-sprite prep-participant-placeholder">
                    <Swords size={22} aria-hidden="true" />
                  </span>
                )}
                <label className="checkbox">
                  <input
                    type="checkbox"
                    checked={!!choice}
                    onChange={(e) => {
                      const choices = { ...scene.choices };
                      if (!e.target.checked) delete choices[u.key];
                      else
                        choices[u.key] = {
                          side: u.source ? "Opponents" : "Players",
                          active: true,
                        };
                      update({ choices });
                    }}
                  />
                  {u.label} · {u.sheet.name || "Incomplete"} · {u.sheet.rank} ·
                  HP {u.sheet.hp}/{u.sheet.max_hp}
                </label>
                {choice &&
                  scene.revisions[u.key] != null &&
                  scene.revisions[u.key] !==
                    (u.source?.revision ?? u.sheet.revision) && (
                    <p role="status">
                      {differences(scene.baseline?.[u.key], u.sheet).join(
                        " · ",
                      )}
                    </p>
                  )}
                {u.source?.id === "@wild" && (
                  <div className="inline">
                    <button onClick={() => editWild(u.sheet)}>
                      Edit individual
                    </button>
                    <button onClick={() => saveTemplate(u.sheet)}>
                      Save as template
                    </button>
                    <button
                      onClick={() => {
                        const choices = { ...scene.choices };
                        delete choices[u.key];
                        update({
                          choices,
                          sheets: scene.sheets?.filter(
                            (s) => s.id !== u.sheet.id,
                          ),
                        });
                      }}
                    >
                      Remove individual
                    </button>
                  </div>
                )}
                {choice && u.source?.id !== "@wild" && (
                  <button
                    onClick={() =>
                      onOpenRecord?.(
                        u.source?.kind ?? "sheet",
                        u.source?.id ?? u.sheet.id,
                      )
                    }
                  >
                    Inspect {u.sheet.name}
                  </button>
                )}
                {choice && (
                  <div className="inline">
                    <select
                      aria-label={"Side for " + u.sheet.name}
                      value={choice.side}
                      onChange={(e) =>
                        update({
                          choices: {
                            ...scene.choices,
                            [u.key]: {
                              ...choice,
                              side: e.target.value as Choice["side"],
                            },
                          },
                        })
                      }
                    >
                      <option>Players</option>
                      <option>Opponents</option>
                    </select>
                    <label className="checkbox">
                      <input
                        type="checkbox"
                        checked={choice.active}
                        disabled={!u.sheet.trainer_id}
                        onChange={(e) =>
                          update({
                            choices: {
                              ...scene.choices,
                              [u.key]: { ...choice, active: e.target.checked },
                            },
                          })
                        }
                      />
                      Starter
                    </label>
                  </div>
                )}
              </div>
            );
          })}
        <BattlefieldSetup
          value={scene.field}
          disabled={busy}
          onChange={(field) => update({ field })}
        />
        <div className="inline">
          <button disabled={!title.trim()} onClick={() => save(false)}>
            {selected?.archived ? "Restore" : "Save preparation"}
          </button>
          {selected && (
            <>
              <button onClick={() => open(selected, true)}>Duplicate</button>
              {!selected.archived && (
                <button onClick={() => save(true)}>Archive</button>
              )}
            </>
          )}
          <button
            className="primary"
            disabled={
              !selected || dirty || selected.archived || campaign.battle?.active
            }
            onClick={start}
          >
            {review && review.revision === campaign.revision
              ? "Confirm and start battle"
              : live
                ? "In battle"
                : runs.length
                  ? "Run again · review starters"
                  : "Review starters"}
          </button>
        </div>
        {review && review.revision === campaign.revision && (
          <div className="notice">
            <h3>Player preview · {scene.publicTitle || "Opening lineup"}</h3>
            <p>
              {[
                scene.field.night ? "Night" : "Day",
                scene.field.indoors ? "Inside" : "Outside",
                scene.field.weather,
                scene.field.terrain?.kind,
                ...scene.field.effects.map((e) => e.kind),
              ]
                .filter(Boolean)
                .join(" · ")}
            </p>
            <div className="inline">
              {picked
                .filter((u) => scene.choices[u.key].active)
                .map((u) => {
                  const image = encounterSprite(
                    catalog.species.find((s) => s.AppId === u.sheet.species_id)
                      ?.Image,
                  );
                  return (
                    <div key={u.key}>
                      {image && (
                        <img src={image} alt="" width={56} height={56} />
                      )}{" "}
                      {scene.choices[u.key].side} · {u.sheet.name}
                    </div>
                  );
                })}
            </div>
            <p>Opponents reset after battle. Player injuries persist.</p>
          </div>
        )}
        {dirty && (
          <p>
            Save changes to enable review.{" "}
            <button onClick={() => open(selected, false, true)}>
              Discard changes
            </button>
          </p>
        )}
        {status && <p role="status">{status}</p>}
      </fieldset>
      {selected && (
        <section className="panel">
          <h3>Battle history and rewards</h3>
          {runs.length === 0 && <p>No battles yet.</p>}
          {runs.map((r) => {
            const run = readRun(r);
            return (
              <article key={r.id}>
                <h4>
                  {r.title} · {r.id.slice(0, 8)} ·{" "}
                  {run.finished ? "Finished" : "In progress"}
                </h4>
                {run.finished && (
                  <div className="inline">
                    {run.rounds && <span>Ended in round {run.rounds}</span>}
                    <button
                      disabled={busy || dirty}
                      onClick={() => draftRecap(r)}
                    >
                      {records.some((entry) => entry.id === recapDraft(r).id)
                        ? "Open recap"
                        : "Draft recap"}
                    </button>
                  </div>
                )}
                {run.trainers.map((id) => {
                  const trainer = campaign.sheets[id];
                  return (
                    <form
                      className="inline"
                      key={id}
                      onSubmit={async (e) => {
                        e.preventDefault();
                        const data = new FormData(e.currentTarget);
                        setBusy(true);
                        try {
                          const ok = await execute({
                            type: "reward_prepared",
                            run_id: r.id,
                            sheet_id: id,
                            xp: Number(data.get("points")),
                            reason: String(data.get("reason")).trim(),
                          });
                          if (ok) setStatus("Training Points awarded.");
                          setRecords(
                            (await workspaceList(campaign.id)).records,
                          );
                        } catch (err) {
                          setStatus(message(err));
                        } finally {
                          setBusy(false);
                        }
                      }}
                    >
                      <strong>{trainer?.name ?? "Former trainer"}</strong>
                      {run.awards[id] != null ? (
                        <span>Credited · {run.awards[id]} TP</span>
                      ) : (
                        run.finished &&
                        trainer &&
                        !trainer.archived && (
                          <>
                            <label>
                              Training Points
                              <input
                                name="points"
                                required
                                type="number"
                                min={1}
                                max={2147483647}
                              />
                            </label>
                            <label>
                              Public reason
                              <input name="reason" required maxLength={240} />
                            </label>
                            <button
                              type="submit"
                              disabled={busy || campaign.battle?.active}
                            >
                              Award once
                            </button>
                          </>
                        )
                      )}
                    </form>
                  );
                })}
              </article>
            );
          })}
        </section>
      )}
    </section>
  );
}
