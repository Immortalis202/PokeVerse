import { Plus, Search, Users, Swords } from "lucide-react";
import { useEffect, useState } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { Action } from "./bindings/Action";
import type { Sheet } from "./bindings/Sheet";
import { ranks, type Catalog } from "./catalog";
import { api } from "./api";
import { campaignWorkspace } from "./campaignApi";
import { newSheet } from "./sheets";
import SheetEditor from "./SheetEditor";
import PreparedEncounters from "./PreparedEncounters";
import { convertHandoutImage } from "./handoutImages";
import "./CampaignPrep.css";

export type PrepProps = {
  tab: "NPCs" | "Enemies" | "Encounters";
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  connected: boolean;
  execute: (action: Action) => Promise<boolean>;
  onBattle: () => void;
  initialId?: string;
  onOpenRecord?: (kind: string, id: string) => void;
};
type RecordItem = {
  id: string;
  revision: number;
  kind: "npc" | "enemy";
  title: string;
  body: string;
  archived: boolean;
  author_id: string;
};
type Body = {
  sheets: Sheet[];
  description?: string;
  location?: string;
  tags?: string;
  attitude?: string;
  affiliation?: string;
  motivation?: string;
  relationships?: string;
  linkedNotes?: string[] | string;
  portrait?: string;
  type?: "wild" | "group";
  members?: string[];
};
function parse(record: RecordItem): Body {
  try {
    const b = JSON.parse(record.body);
    return { ...b, sheets: Array.isArray(b.sheets) ? b.sheets : [] };
  } catch {
    return { sheets: [] };
  }
}
import { copyPreparedSheets } from "./copyPreparedSheets";
export default function CampaignPrep(props: PrepProps) {
  const { tab, campaign, catalog, playerId, connected } = props;
  const [notes, setNotes] = useState<RecordItem[]>([]);
  const [portrait, setPortrait] = useState<string | undefined>();
  const [records, setRecords] = useState<RecordItem[]>([]);
  const [selected, setSelected] = useState<string | null>(
    props.initialId ?? null,
  );
  const [editor, setEditor] = useState<Sheet | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [query, setQuery] = useState("");
  const [dirty, setDirty] = useState(false);
  const [quantity, setQuantity] = useState(1);
  const [wildRank, setWildRank] = useState("Rookie");
  const [pending, setPending] = useState<{
    fingerprint: string;
    operation_id: string;
  } | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  async function load() {
    if (!connected || tab === "Encounters") return;
    try {
      const result = await campaignWorkspace<{ records: RecordItem[] }>({
        operation: "list",
        campaign_id: campaign.id,
        id: "",
        revision: 0,
        kind: "npc",
        title: "",
        body: "",
        archived: false,
        operation_id: "",
      });
      setNotes(result.records.filter((r) => (r.kind as string) === "note"));
      setRecords(
        result.records.filter((r) => r.kind === "npc" || r.kind === "enemy"),
      );
      setError("");
    } catch (e) {
      setError(String((e as { message?: string })?.message ?? e));
    }
  }
  useEffect(() => {
    void load();
  }, [campaign.id, connected]);
  async function put(record: RecordItem, body = parse(record)) {
    if (!connected) throw Error("Connect to save campaign preparation.");
    setBusy(true);
    try {
      const data = {
        operation: "put" as const,
        campaign_id: campaign.id,
        id: record.id,
        revision: record.revision,
        kind: record.kind,
        title: record.title,
        body: JSON.stringify(body),
        archived: record.archived,
      };
      if (new TextEncoder().encode(data.body).length > 262144)
        throw Error(
          "This preparation exceeds the 256 KiB limit. Reduce the portrait or sheet content.",
        );
      const fingerprint = JSON.stringify(data);
      const operation_id =
        pending?.fingerprint === fingerprint
          ? pending.operation_id
          : crypto.randomUUID();
      setPending({ fingerprint, operation_id });
      await campaignWorkspace({ ...data, operation_id });
      setPending(null);
      await load();
    } catch (e) {
      setError(String((e as { message?: string })?.message ?? e));
      throw e;
    } finally {
      setBusy(false);
    }
  }
  async function create(type: "npc" | "wild" | "group") {
    const trainer = newSheet(playerId, "trainer");
    const sheets =
      type === "npc"
        ? [trainer]
        : type === "wild"
          ? [newSheet(playerId, "pokemon", null)]
          : [];
    const rec: RecordItem = {
      id: crypto.randomUUID(),
      revision: 0,
      kind: type === "npc" ? "npc" : "enemy",
      title:
        type === "npc"
          ? "New NPC"
          : type === "wild"
            ? "New wild Pokémon"
            : "New group",
      body: "",
      archived: false,
      author_id: playerId,
    };
    try {
      await put(rec, {
        sheets,
        ...(type === "npc" ? {} : { type }),
        members: [],
      });
      setSelected(rec.id);
    } catch {
      /* Error displayed above. */
    }
  }
  const record = records.find((r) => r.id === selected);
  const body = record ? parse(record) : null;
  useEffect(() => {
    const value = record ? parse(record).portrait : undefined;
    setPortrait(
      value &&
        /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(value) &&
        value.length <= 160000
        ? value
        : undefined,
    );
  }, [record?.id, record?.revision]);
  const placeholder =
    body?.type === "wild"
      ? {
          ...newSheet(playerId, "trainer"),
          id: `wild-trainer-${record?.id}`,
          name: "Wild Pokémon",
          rank: wildRank,
        }
      : null;
  const syntheticSheets = body
    ? [
        ...body.sheets.map((s) => ({
          ...s,
          owner_id: playerId,
          ...(placeholder && s.kind === "pokemon"
            ? { trainer_id: placeholder.id }
            : {}),
        })),
        ...(placeholder ? [placeholder] : []),
      ]
    : [];
  const synthetic: Campaign = {
    ...campaign,
    sheets: {
      ...campaign.sheets,
      ...Object.fromEntries(
        syntheticSheets
          .filter((s) => s.id !== editor?.id || editor.revision > 0)
          .map((s) => [s.id, s]),
      ),
    },
  };
  if (tab === "Encounters") return <PreparedEncounters {...props} />;
  const kind = tab === "NPCs" ? "npc" : "enemy";
  const rosterCount = records.filter(
    (r) => r.kind === kind && (showArchived || !r.archived),
  ).length;
  return (
    <section
      className="campaign-prep"
      data-unsaved={dirty ? "true" : undefined}
    >
      <header>
        <div className="prep-header-copy">
          <h2>{tab}</h2>
          <p>Private campaign preparation</p>
        </div>
        <div className="prep-header-actions">
          {tab === "NPCs" ? (
            <button
              disabled={!connected || busy || dirty}
              onClick={() => void create("npc")}
            >
              <Plus size={16} aria-hidden="true" /> New NPC
            </button>
          ) : (
            <>
              <button
                disabled={!connected || busy || dirty}
                onClick={() => void create("wild")}
              >
                New wild Pokémon
              </button>
              <button
                disabled={!connected || busy || dirty}
                onClick={() => void create("group")}
              >
                <Plus size={16} aria-hidden="true" /> New group
              </button>
            </>
          )}{" "}
          <label className="checkbox">
            <input
              type="checkbox"
              checked={showArchived}
              onChange={(e) => setShowArchived(e.target.checked)}
            />{" "}
            Show archived
          </label>
        </div>
      </header>
      {!connected && <p>Connect to view and edit preparation.</p>}
      {error && <p role="alert">{error}</p>}
      <div className="campaign-prep-layout">
        <nav aria-label={`${tab} roster`}>
          <div className="prep-roster-heading">
            <span>
              <Users size={17} aria-hidden="true" /> Roster
            </span>
            <small>
              {rosterCount} {rosterCount === 1 ? "record" : "records"}
            </small>
          </div>
          <div className="prep-search">
            <Search size={16} aria-hidden="true" />
            <input
              aria-label="Search preparation"
              placeholder="Search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          {!records.some(
            (r) =>
              r.kind === kind &&
              (showArchived || !r.archived) &&
              `${r.title} ${r.body}`
                .toLowerCase()
                .includes(query.toLowerCase()),
          ) && (
            <p className="prep-empty">
              {query
                ? "No matching records. Try another search."
                : `No ${tab.toLowerCase()} yet. Create one above to get started.`}
            </p>
          )}
          {records
            .filter(
              (r) =>
                r.kind === kind &&
                (showArchived || !r.archived) &&
                `${r.title} ${r.body}`
                  .toLowerCase()
                  .includes(query.toLowerCase()),
            )
            .map((r) => (
              <button
                key={r.id}
                aria-pressed={selected === r.id}
                disabled={dirty || busy}
                onClick={() => setSelected(r.id)}
              >
                <span className="prep-roster-icon">
                  {r.kind === "npc" ? (
                    <Users size={18} />
                  ) : (
                    <Swords size={18} />
                  )}
                </span>
                <span>
                  <strong>{r.title}</strong>
                  <small>
                    {r.archived
                      ? "Archived"
                      : r.kind === "npc"
                        ? "NPC"
                        : parse(r).type === "group"
                          ? "Group"
                          : "Wild Pokémon"}
                  </small>
                </span>
              </button>
            ))}
        </nav>
        {(!record || record.kind !== kind) && (
          <div className="prep-empty-detail">
            <Users size={30} aria-hidden="true" />
            <h3>Select a record</h3>
            <p>
              Choose an entry from the roster or create a new one to prepare its
              details and battle sheets.
            </p>
          </div>
        )}
        {record && body && record.kind === kind && (
          <div
            className="campaign-prep-detail"
            key={`${record.id}:${record.revision}`}
          >
            <div className="prep-detail-heading">
              <div>
                <small>PRIVATE PREPARATION</small>
                <h3>{record.title}</h3>
              </div>
              <span>{record.archived ? "Archived" : "Ready to edit"}</span>
            </div>
            <form
              onChange={() => setDirty(true)}
              onReset={() => {
                setDirty(false);
                setPortrait(
                  body.portrait &&
                    /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(
                      body.portrait,
                    ) &&
                    body.portrait.length <= 160000
                    ? body.portrait
                    : undefined,
                );
              }}
              onSubmit={(event) => {
                event.preventDefault();
                if (busy || record.archived || !connected) return;
                const data = new FormData(event.currentTarget);
                const title = String(data.get("title") ?? "").trim();
                if (!title) {
                  setError("Enter a title.");
                  return;
                }
                void put(
                  { ...record, title },
                  {
                    ...body,
                    description: String(data.get("description") ?? ""),
                    ...(record.kind === "npc"
                      ? {
                          location: String(data.get("location") ?? ""),
                          tags: String(data.get("tags") ?? ""),
                          attitude: String(data.get("attitude") ?? ""),
                          affiliation: String(data.get("affiliation") ?? ""),
                          motivation: String(data.get("motivation") ?? ""),
                          relationships: String(
                            data.get("relationships") ?? "",
                          ),
                          linkedNotes: data.getAll("linkedNotes").map(String),
                          portrait,
                        }
                      : {}),
                  },
                )
                  .then(() => setDirty(false))
                  .catch(() => {});
              }}
            >
              <label>
                Title
                <input name="title" defaultValue={record.title} required />
              </label>
              <label>
                Private description
                <textarea
                  name="description"
                  defaultValue={body.description ?? ""}
                />
              </label>
              {record.kind === "npc" &&
                (
                  [
                    "location",
                    "tags",
                    "attitude",
                    "affiliation",
                    "motivation",
                    "relationships",
                  ] as const
                ).map((field) => (
                  <label key={field}>
                    {field[0].toUpperCase() + field.slice(1)}
                    <input name={field} defaultValue={body[field] ?? ""} />
                  </label>
                ))}
              {record.kind === "npc" && (
                <>
                  <fieldset>
                    <legend>Portrait</legend>
                    {portrait && (
                      <img
                        className="campaign-prep-portrait"
                        src={portrait}
                        alt={`${record.title} portrait`}
                      />
                    )}
                    <label>
                      Choose image
                      <input
                        type="file"
                        accept="image/png,image/jpeg,image/webp"
                        disabled={record.archived || busy}
                        onChange={(e) => {
                          const file = e.currentTarget.files?.[0];
                          if (file) {
                            setBusy(true);
                            void convertHandoutImage(file)
                              .then((value) => {
                                setPortrait(value);
                                setDirty(true);
                              })
                              .catch((err) => setError(String(err)))
                              .finally(() => setBusy(false));
                          }
                          e.currentTarget.value = "";
                        }}
                      />
                    </label>
                    {portrait && (
                      <button
                        type="button"
                        onClick={() => {
                          setPortrait(undefined);
                          setDirty(true);
                        }}
                      >
                        Remove portrait
                      </button>
                    )}
                  </fieldset>
                  <fieldset>
                    <legend>Linked notes</legend>
                    {notes.length === 0 && <p>No notes available.</p>}
                    {(Array.isArray(body.linkedNotes)
                      ? body.linkedNotes
                      : (body.linkedNotes ?? "")
                          .split(",")
                          .map((id) => id.trim())
                    )
                      .filter(
                        (id) => id && !notes.some((note) => note.id === id),
                      )
                      .map((id) => (
                        <label key={id}>
                          <input
                            type="checkbox"
                            name="linkedNotes"
                            value={id}
                            defaultChecked
                          />{" "}
                          Unavailable note ({id})
                        </label>
                      ))}
                    {notes.map((note) => (
                      <label key={note.id}>
                        <input
                          type="checkbox"
                          name="linkedNotes"
                          value={note.id}
                          defaultChecked={(Array.isArray(body.linkedNotes)
                            ? body.linkedNotes
                            : (body.linkedNotes ?? "")
                                .split(",")
                                .map((id) => id.trim())
                          ).includes(note.id)}
                        />{" "}
                        {note.title}
                        {note.archived ? " (archived)" : ""}
                        {props.onOpenRecord && (
                          <button
                            type="button"
                            onClick={() =>
                              props.onOpenRecord?.("note", note.id)
                            }
                          >
                            Open
                          </button>
                        )}
                      </label>
                    ))}
                  </fieldset>
                </>
              )}
              <button
                type="submit"
                disabled={busy || !connected || record.archived}
              >
                Save details
              </button>
              {dirty && (
                <button type="reset" disabled={busy}>
                  Discard changes
                </button>
              )}
            </form>
            <button
              disabled={busy || !connected || dirty}
              onClick={() =>
                void put({ ...record, archived: !record.archived }).catch(
                  () => {},
                )
              }
            >
              {record.archived ? "Restore" : "Archive"}
            </button>
            <button
              disabled={busy || !connected || dirty}
              onClick={() => {
                const sheets = copyPreparedSheets(body.sheets, playerId);
                const copy = {
                  ...record,
                  id: crypto.randomUUID(),
                  revision: 0,
                  title: `${record.title} copy`,
                  archived: false,
                };
                void put(copy, { ...body, sheets })
                  .then(() => setSelected(copy.id))
                  .catch(() => {});
              }}
            >
              Duplicate
            </button>
            {body.type === "group" ? (
              <fieldset>
                <legend>Group members</legend>
                {records
                  .filter(
                    (r) =>
                      r.id !== record.id &&
                      !r.archived &&
                      (r.kind === "npc" || parse(r).type === "wild"),
                  )
                  .map((r) => (
                    <label key={r.id}>
                      <input
                        type="checkbox"
                        disabled={dirty || busy}
                        checked={body.members?.includes(r.id) ?? false}
                        onChange={(e) => {
                          const members = new Set(body.members ?? []);
                          if (e.target.checked) members.add(r.id);
                          else members.delete(r.id);
                          void put(record, {
                            ...body,
                            members: [...members],
                          }).catch(() => {});
                        }}
                      />
                      {r.title}
                    </label>
                  ))}
              </fieldset>
            ) : (
              <>
                <h3>Battle sheets</h3>
                {body.type === "wild" && (
                  <label>
                    Starting wild rank
                    <select
                      value={wildRank}
                      onChange={(e) => setWildRank(e.target.value)}
                    >
                      {ranks.map((rank) => (
                        <option key={rank} value={rank}>
                          {rank}
                        </option>
                      ))}
                    </select>
                  </label>
                )}
                {body.sheets.map((s) => (
                  <div key={s.id}>
                    <span>
                      {s.name ||
                        (s.kind === "trainer"
                          ? "Unnamed trainer"
                          : "Unnamed Pokémon")}
                    </span>{" "}
                    <span>
                      {" "}
                      {s.workflow &&
                      ["strict", "exception"].includes(s.workflow.status)
                        ? "Ready for battle"
                        : `Incomplete: ${[!s.species_id && s.kind === "pokemon" ? "species" : "", !s.ability && s.kind === "pokemon" ? "ability" : "", s.moves.length === 0 && s.kind === "pokemon" ? "moves" : "", "finish battle sheet"].filter(Boolean).join(", ")}`}
                    </span>
                    <button
                      disabled={record.archived || dirty || busy}
                      onClick={() => setEditor(s)}
                    >
                      Edit
                    </button>
                    {s.kind === "pokemon" &&
                      (body.type !== "wild" || body.sheets.length > 1) && (
                        <button
                          disabled={record.archived || dirty || busy}
                          onClick={() =>
                            void put(record, {
                              ...body,
                              sheets: body.sheets.filter(
                                (sheet) => sheet.id !== s.id,
                              ),
                            }).catch(() => {})
                          }
                        >
                          Remove
                        </button>
                      )}
                  </div>
                ))}
                {body.type === "wild" &&
                  body.sheets.length > 0 &&
                  body.sheets.length < 32 && (
                    <>
                      <label>
                        Additional wild opponents
                        <input
                          type="number"
                          min={1}
                          max={32 - body.sheets.length}
                          value={quantity}
                          onChange={(e) => setQuantity(Number(e.target.value))}
                        />
                      </label>
                      <button
                        disabled={
                          record.archived ||
                          dirty ||
                          busy ||
                          !Number.isInteger(quantity) ||
                          quantity < 1 ||
                          quantity + body.sheets.length > 32
                        }
                        onClick={() => {
                          const copies = Array.from(
                            { length: quantity },
                            () =>
                              copyPreparedSheets([body.sheets[0]], playerId)[0],
                          );
                          void put(record, {
                            ...body,
                            sheets: [...body.sheets, ...copies],
                          })
                            .then(() => setQuantity(1))
                            .catch(() => {});
                        }}
                      >
                        Copy first wild opponent × {quantity}
                      </button>
                    </>
                  )}
                {record.kind === "npc" && (
                  <button
                    disabled={record.archived || dirty || busy}
                    onClick={() => {
                      const trainer = body.sheets.find(
                        (s) => s.kind === "trainer",
                      );
                      if (trainer)
                        setEditor(newSheet(playerId, "pokemon", trainer.id));
                    }}
                  >
                    Add Pokémon
                  </button>
                )}
              </>
            )}
          </div>
        )}
      </div>
      {editor && record && body && (
        <SheetEditor
          initial={{
            ...editor,
            ...(!editor.revision && editor.workflow
              ? {
                  workflow: {
                    ...editor.workflow,
                    profile: campaign.rules_profile,
                  },
                }
              : {}),
            owner_id: playerId,
            ...(placeholder && editor.kind === "pokemon"
              ? { trainer_id: placeholder.id }
              : {}),
          }}
          catalog={catalog}
          trainers={syntheticSheets.filter((s) => s.kind === "trainer")}
          close={() => setEditor(null)}
          saved={async () => {
            setEditor(null);
          }}
          previewRequest={(request) =>
            api.previewCampaignWorkflow(synthetic, request)
          }
          campaign={{
            offline: !connected,
            gmOwn: true,
            commit: async (request) => {
              const preview = await api.previewCampaignWorkflow(
                synthetic,
                request,
              );
              if (preview.errors.length) throw Error(preview.errors.join("; "));
              const sheet = {
                ...preview.sheet,
                owner_id: playerId,
                revision: request.expected_revision + 1,
                ...(placeholder ? { trainer_id: null } : {}),
              };
              await put(record, {
                ...body,
                sheets: [
                  ...body.sheets.filter((s) => s.id !== sheet.id),
                  sheet,
                ],
              });
            },
            propose: async () => {
              throw Error("Private preparation does not use proposals.");
            },
          }}
        />
      )}
    </section>
  );
}
