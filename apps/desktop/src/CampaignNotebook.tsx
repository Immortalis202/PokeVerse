import { BookOpen, LockKeyhole, Plus, Users } from "lucide-react";
import "./CampaignWorkspace.css";
import "./CampaignNotebook.css";
import type { Campaign } from "./bindings/Campaign";
import {
  convertHandoutImage,
  readHandout,
  writeHandout,
} from "./handoutImages";
import { readDirectedNote, writeDirectedNote } from "./directedNote";
import { readNote, writeNote } from "./campaignNotes";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  campaignWorkspace,
  workspaceList,
  type WorkspaceKind,
  type WorkspaceRecord,
} from "./campaignApi";

type Props = {
  campaignId: string;
  playerId: string;
  connected: boolean;
  mode: "notes" | "handouts" | "journal";
  isGm: boolean;
  campaign?: Campaign;
  initialId?: string;
  onOpenRecord?: (kind: string, id: string) => void;
};
type Draft = {
  id: string;
  revision: number;
  kind: WorkspaceKind;
  title: string;
  body: string;
  archived: boolean;
  author_id: string;
};
const newDraft = (kind: WorkspaceKind, author: string): Draft => ({
  id: crypto.randomUUID(),
  revision: 0,
  kind,
  title: "",
  body: "",
  archived: false,
  author_id: author,
});
const message = (error: unknown) =>
  typeof error === "object" && error !== null && "message" in error
    ? String(error.message)
    : String(error);

export default function CampaignNotebook({
  campaignId,
  playerId,
  connected,
  mode,
  isGm,
  campaign,
  initialId,
  onOpenRecord,
}: Props) {
  const [records, setRecords] = useState<WorkspaceRecord[]>([]);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [journalTab, setJournalTab] = useState<"handout" | "player">("handout");
  const [pendingAction, setPendingAction] = useState<(() => void) | null>(null);
  const [conflict, setConflict] = useState<WorkspaceRecord | null>(null);
  const [filter, setFilter] = useState(
    mode === "journal" ? "handout" : mode === "notes" ? "note" : "handout",
  );
  const [members, setMembers] = useState<string[] | null>(null);
  const [search, setSearch] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [converting, setConverting] = useState(false);
  const [status, setStatus] = useState("");
  const [preview, setPreview] = useState<{
    id: string;
    kind: "handout" | "shared";
    title: string;
    body: string;
    image?: string;
  } | null>(null);
  const lastWrite = useRef<{ key: string; operation_id: string } | null>(null);
  const writeId = (item: Draft) => {
    const key = JSON.stringify(item);
    if (lastWrite.current?.key !== key)
      lastWrite.current = { key, operation_id: crypto.randomUUID() };
    return lastWrite.current.operation_id;
  };
  const bodyRef = useRef<HTMLTextAreaElement>(null);
  const openedInitial = useRef("");
  const [linkChoice, setLinkChoice] = useState("");
  const load = useCallback(async () => {
    if (!connected) return;
    try {
      const result = await workspaceList(campaignId);
      setRecords(result.records);
      setMembers(result.recipient_ids?.filter((id) => id !== playerId) ?? null);
    } catch (e) {
      setStatus(message(e));
    }
  }, [campaignId, connected, playerId]);
  useEffect(() => {
    void load();
    if (!connected) return;
    const timer = window.setInterval(() => void load(), 15000);
    return () => window.clearInterval(timer);
  }, [load, connected]);
  useEffect(() => {
    const key = `${campaignId}:${initialId ?? ""}`;
    if (
      !initialId ||
      openedInitial.current === key ||
      dirty ||
      preview ||
      saving
    )
      return;
    const found = records.find(
      (r) =>
        r.id === initialId &&
        ((mode === "notes" && r.kind === "note") ||
          ((mode === "handouts" || mode === "journal") &&
            r.kind === "handout")),
    );
    if (!found) return;
    openedInitial.current = key;
    setDraft(found);
    setFilter(found.kind);
    setShowArchived(found.archived);
  }, [records, initialId, campaignId, mode, dirty, preview, saving]);
  useEffect(() => {
    const warn = (event: BeforeUnloadEvent) => {
      if (dirty) event.preventDefault();
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);
  const guarded = (action: () => void) => {
    if (dirty || preview || saving || converting)
      setPendingAction(() => action);
    else action();
  };
  const choose = (next: Draft | null) =>
    guarded(() => {
      setConflict(null);
      setDraft(next);
      setDirty(false);
      setStatus("");
    });
  const save = async (item: Draft = draft!) => {
    if (!item || !connected) {
      setStatus("Disconnected. Your edits remain in this window.");
      return;
    }
    if (saving) return;
    if (
      item.kind === "directed" &&
      (!readDirectedNote(item.body).recipient_id ||
        !readDirectedNote(item.body).text.trim())
    ) {
      setStatus("Choose a recipient and enter text before saving.");
      return;
    }
    setSaving(true);
    setStatus("Saving…");
    try {
      const result = await campaignWorkspace({
        operation: "put",
        campaign_id: campaignId,
        ...item,
        operation_id: writeId(item),
      });
      const saved = result.records.find((r) => r.id === item.id);
      if (!saved)
        throw new Error(
          "The server did not return the saved record. Refresh before retrying.",
        );
      setDraft(saved);
      setDirty(false);
      setStatus("Saved");
      await load();
    } catch (e) {
      try {
        const latest = await workspaceList(campaignId);
        setConflict(latest.records.find((r) => r.id === item.id) ?? null);
      } catch {
        /* Keep the local edit. */
      }
      setStatus(
        `Could not save: ${message(e)}. Your edits remain here; refresh and compare before retrying.`,
      );
    } finally {
      setSaving(false);
    }
  };
  useEffect(() => {
    if (
      !dirty ||
      !connected ||
      saving ||
      !draft ||
      !["note", "personal"].includes(draft.kind) ||
      status.startsWith("Could not save")
    )
      return;
    const timer = window.setTimeout(() => {
      void save();
    }, 1200);
    return () => window.clearTimeout(timer);
  }, [dirty, connected, saving, draft, status]);
  const edit = (patch: Partial<Draft>) => {
    setDraft((d) => (d ? { ...d, ...patch } : d));
    setDirty(true);
    setStatus(connected ? "Unsaved changes" : "Disconnected · unsaved changes");
  };
  const list = records.filter(
    (r) =>
      r.kind === filter &&
      (showArchived ? r.archived : !r.archived) &&
      `${r.title}\n${r.kind === "handout" ? readHandout(r.body).text : r.kind === "directed" ? readDirectedNote(r.body).text : r.body}`
        .toLowerCase()
        .includes(search.toLowerCase()),
  );
  const editable =
    draft &&
    (draft.kind === "note" || draft.kind === "directed"
      ? isGm
      : draft.kind === "handout"
        ? isGm
        : draft.author_id === playerId);
  useEffect(() => {
    if (!draft || editable || !connected || saving) return;
    const latest = records.find((r) => r.id === draft.id);
    if (!latest || latest.revision !== draft.revision) setDraft(latest ?? null);
  }, [records, connected, draft, editable, saving]);
  const note = draft?.kind === "note" ? readNote(draft.body) : null;
  const directed =
    draft?.kind === "directed" ? readDirectedNote(draft.body) : null;
  const handout = draft?.kind === "handout" ? readHandout(draft.body) : null;
  const linkOptions = [
    ...records
      .filter(
        (r) =>
          ["npc", "enemy", "encounter", "note", "handout"].includes(r.kind) &&
          r.id !== draft?.id,
      )
      .map((r) => ({ kind: r.kind, id: r.id, label: r.title || "Untitled" })),
    ...Object.values(campaign?.sheets ?? {})
      .filter((sheet) => sheet != null)
      .filter(
        (sheet) => sheet.owner_id !== "campaign:opponent" && !sheet.archived,
      )
      .map((sheet) => ({ kind: "sheet", id: sheet.id, label: sheet.name })),
  ];
  const startCopy = (kind: "handout" | "shared") => {
    if (!draft) return;
    const area = bodyRef.current;
    const selected =
      area && area.selectionEnd > area.selectionStart
        ? (note?.text ?? draft.body).slice(
            area.selectionStart,
            area.selectionEnd,
          )
        : "";
    setPreview({ id: crypto.randomUUID(), kind, title: "", body: selected });
  };
  const publish = async (archive = false) => {
    if (!preview || !connected || saving || converting) return;
    const copy = {
      ...newDraft(preview.kind, playerId),
      id: preview.id,
      title: preview.title,
      body:
        preview.kind === "handout"
          ? writeHandout({ text: preview.body, image: preview.image })
          : preview.body,
      archived: archive,
    };
    setSaving(true);
    try {
      await campaignWorkspace({
        operation: "put",
        campaign_id: campaignId,
        ...copy,
        operation_id: writeId(copy),
      });
      setPreview(null);
      setStatus(archive ? "Draft saved" : "Published");
      await load();
    } catch (e) {
      setStatus(`Could not publish: ${message(e)}. Your preview remains here.`);
    } finally {
      setSaving(false);
    }
  };
  return (
    <section
      className="campaign-notebook"
      data-unsaved={
        dirty || !!preview || saving || converting ? "true" : undefined
      }
    >
      <h2>
        <BookOpen size={22} aria-hidden="true" />
        {mode === "notes"
          ? "Private GM notes"
          : mode === "handouts"
            ? "GM Handouts"
            : "Player Journal"}
      </h2>
      <p className="notebook-audience">
        {mode === "notes"
          ? "Private GM notes and notes addressed to a player"
          : mode === "handouts"
            ? "Party handouts · Manage what players can see"
            : journalTab === "handout"
              ? "Shared by the GM with the party"
              : filter === "directed"
                ? "Private notes from the GM"
                : filter === "personal"
                  ? "Only you can see your notes"
                  : "Shared with the party"}
      </p>
      {!connected && (
        <p role="status">
          Disconnected. Saved entries require a connection; unsaved edits remain
          in this window.
        </p>
      )}
      {mode === "journal" && (
        <>
          <nav aria-label="Journal tabs">
            <button
              aria-pressed={journalTab === "handout"}
              onClick={() =>
                guarded(() => {
                  setJournalTab("handout");
                  setFilter("handout");
                  setDraft(null);
                  setDirty(false);
                })
              }
            >
              GM Handouts
            </button>
            <button
              aria-pressed={journalTab === "player"}
              onClick={() =>
                guarded(() => {
                  setJournalTab("player");
                  setFilter("personal");
                  setDraft(null);
                  setDirty(false);
                })
              }
            >
              Player Journal
            </button>
          </nav>
          {journalTab === "player" && (
            <nav aria-label="Journal filters">
              <button
                aria-pressed={filter === "personal"}
                onClick={() =>
                  guarded(() => {
                    setDraft(null);
                    setDirty(false);
                    setFilter("personal");
                  })
                }
              >
                My notes
              </button>
              <button
                aria-pressed={filter === "directed"}
                onClick={() =>
                  guarded(() => {
                    setDraft(null);
                    setDirty(false);
                    setFilter("directed");
                  })
                }
              >
                From GM
              </button>
              <button
                aria-pressed={filter === "shared"}
                onClick={() =>
                  guarded(() => {
                    setDraft(null);
                    setDirty(false);
                    setFilter("shared");
                  })
                }
              >
                Shared with party
              </button>
            </nav>
          )}
        </>
      )}
      {mode === "notes" && (
        <nav aria-label="GM note filters">
          <button
            aria-pressed={filter === "note"}
            onClick={() =>
              guarded(() => {
                setFilter("note");
                setDraft(null);
                setDirty(false);
              })
            }
          >
            GM only
          </button>
          <button
            aria-pressed={filter === "directed"}
            onClick={() =>
              guarded(() => {
                setFilter("directed");
                setDraft(null);
                setDirty(false);
              })
            }
          >
            To a player
          </button>
        </nav>
      )}
      <div className="notebook-layout">
        <div className="notebook-list">
          <label>
            Search{" "}
            <input value={search} onChange={(e) => setSearch(e.target.value)} />
          </label>
          <label>
            <input
              type="checkbox"
              checked={showArchived}
              onChange={(e) => setShowArchived(e.target.checked)}
            />{" "}
            Archived or withdrawn
          </label>
          {(mode === "notes" ||
            (mode === "journal" && filter === "personal")) && (
            <button
              onClick={() =>
                choose(
                  filter === "directed"
                    ? {
                        ...newDraft("directed", playerId),
                        body: writeDirectedNote({
                          version: 1,
                          recipient_id: "",
                          text: "",
                        }),
                      }
                    : newDraft(filter as WorkspaceKind, playerId),
                )
              }
            >
              <Plus size={16} aria-hidden="true" /> New note
            </button>
          )}
          {(mode === "handouts" ||
            (mode === "journal" && filter === "handout")) &&
            isGm && (
              <button
                onClick={() =>
                  setPreview({
                    id: crypto.randomUUID(),
                    kind: "handout",
                    title: "",
                    body: "",
                  })
                }
              >
                Draft handout
              </button>
            )}
          <ul>
            {list.map((r) => (
              <li key={r.id}>
                <button
                  aria-pressed={draft?.id === r.id}
                  onClick={() => choose(r)}
                >
                  {r.title || "Untitled"}
                  {r.kind === "shared" ? ` · ${r.author_id}` : ""}
                </button>
              </li>
            ))}
          </ul>
          {list.length === 0 && (
            <p className="notebook-empty">
              {search
                ? "No entries match your search."
                : showArchived
                  ? "No archived entries."
                  : "No entries yet."}
            </p>
          )}
        </div>
        {!draft && (
          <div className="notebook-empty notebook-placeholder">
            <strong>Select an entry</strong>
            <p>Choose an entry from the list, or create one to get started.</p>
          </div>
        )}
        {draft && (
          <article className="notebook-editor">
            <p className="notebook-audience notebook-privacy">
              {draft.kind === "note" ||
              draft.kind === "personal" ||
              draft.kind === "directed" ||
              draft.archived ? (
                <LockKeyhole size={14} aria-hidden="true" />
              ) : (
                <Users size={14} aria-hidden="true" />
              )}{" "}
              {draft.kind === "directed"
                ? draft.archived
                  ? "Archived · GM only"
                  : isGm
                    ? "Private · GM and selected player"
                    : "Private · From GM"
                : draft.kind === "note"
                  ? "Private · GM only"
                  : draft.kind === "personal"
                    ? "Private · Only you"
                    : draft.archived
                      ? "Withdrawn · Not visible to the party"
                      : "Shared with the party"}
              {!editable ? " · Read only" : ""}
            </p>
            {directed && isGm && (
              <label>
                Recipient{" "}
                <select
                  value={directed.recipient_id}
                  disabled={draft.revision > 0 || saving}
                  onChange={(e) =>
                    edit({
                      body: writeDirectedNote({
                        ...directed,
                        recipient_id: e.target.value,
                      }),
                    })
                  }
                >
                  <option value="">Choose a player</option>
                  {directed.recipient_id &&
                    !members?.includes(directed.recipient_id) && (
                      <option value={directed.recipient_id}>
                        {directed.recipient_id}
                      </option>
                    )}
                  {(members ?? []).map((id) => (
                    <option key={id} value={id}>
                      {Object.values(campaign?.sheets ?? {})
                        .filter(
                          (s) =>
                            s &&
                            !s.archived &&
                            s.kind === "trainer" &&
                            s.owner_id === id,
                        )
                        .map((s) => s!.name)
                        .join(", ") || id}
                    </option>
                  ))}
                </select>
                {!members?.length && draft.revision === 0 && (
                  <small>
                    {members === null
                      ? "Player list unavailable. Connect to a server that supports directed notes."
                      : "No other players have joined this campaign yet."}
                  </small>
                )}
                {draft.revision > 0 && (
                  <small>Recipient cannot be changed after saving.</small>
                )}
              </label>
            )}
            <label>
              Title{" "}
              <input
                value={draft.title}
                readOnly={!editable || saving}
                onChange={(e) => edit({ title: e.target.value })}
              />
            </label>
            <label>
              Text{" "}
              <textarea
                ref={bodyRef}
                rows={14}
                value={
                  note?.text ?? handout?.text ?? directed?.text ?? draft.body
                }
                readOnly={!editable || saving}
                onChange={(e) =>
                  edit({
                    body: note
                      ? writeNote({ ...note, text: e.target.value })
                      : directed
                        ? writeDirectedNote({
                            ...directed,
                            text: e.target.value,
                          })
                        : handout
                          ? writeHandout({ ...handout, text: e.target.value })
                          : e.target.value,
                  })
                }
              />
            </label>
            {handout?.image && (
              <img
                src={handout.image}
                alt="Handout"
                style={{ maxWidth: "100%" }}
              />
            )}
            {handout && editable && (
              <label>
                Replace image{" "}
                <input
                  type="file"
                  accept="image/png,image/jpeg,image/webp,image/gif"
                  disabled={saving || converting}
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) {
                      setConverting(true);
                      void convertHandoutImage(file)
                        .then((image) => {
                          setDraft((current) =>
                            current && current.id === draft.id
                              ? {
                                  ...current,
                                  body: writeHandout({
                                    ...readHandout(current.body),
                                    image,
                                  }),
                                }
                              : current,
                          );
                          setDirty(true);
                        })
                        .catch((error) => setStatus(message(error)))
                        .finally(() => setConverting(false));
                    }
                    e.target.value = "";
                  }}
                />
              </label>
            )}
            {handout?.image && editable && (
              <button
                onClick={() =>
                  edit({ body: writeHandout({ text: handout.text }) })
                }
              >
                Remove image
              </button>
            )}
            {note && (
              <div aria-label="Markdown preview">
                <strong>Preview</strong>
                {note.text.split("\n").map((line, index) => (
                  <p key={index}>
                    {line
                      .split(/(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`)/g)
                      .map((part, i) =>
                        part.startsWith("**") && part.endsWith("**") ? (
                          <strong key={i}>{part.slice(2, -2)}</strong>
                        ) : part.startsWith("*") && part.endsWith("*") ? (
                          <em key={i}>{part.slice(1, -1)}</em>
                        ) : part.startsWith("`") && part.endsWith("`") ? (
                          <code key={i}>{part.slice(1, -1)}</code>
                        ) : (
                          part
                        ),
                      )}
                  </p>
                ))}
              </div>
            )}
            {note && editable && (
              <div>
                <label>
                  Place{" "}
                  <input
                    value={note.place ?? ""}
                    onChange={(e) =>
                      edit({
                        body: writeNote({ ...note, place: e.target.value }),
                      })
                    }
                  />
                </label>
                <label>
                  Link record{" "}
                  <select
                    value={linkChoice}
                    onChange={(e) => setLinkChoice(e.target.value)}
                  >
                    <option value="">Choose a record</option>
                    {linkOptions.map((link) => (
                      <option
                        key={`${link.kind}:${link.id}`}
                        value={JSON.stringify(link)}
                      >
                        {link.kind}: {link.label}
                      </option>
                    ))}
                  </select>
                </label>
                <button
                  disabled={!linkChoice || saving}
                  onClick={() => {
                    const link = JSON.parse(linkChoice);
                    edit({
                      body: writeNote({
                        ...note,
                        links: [
                          ...(note.links ?? []).filter(
                            (item) =>
                              item.kind !== link.kind || item.id !== link.id,
                          ),
                          link,
                        ],
                      }),
                    });
                    setLinkChoice("");
                  }}
                >
                  Add link
                </button>
                {(note.links ?? []).map((link) => (
                  <div key={`${link.kind}:${link.id}`}>
                    <button
                      onClick={() => onOpenRecord?.(link.kind, link.id)}
                      disabled={!onOpenRecord}
                    >
                      {link.kind}: {link.label}
                    </button>
                    <button
                      disabled={saving}
                      onClick={() =>
                        edit({
                          body: writeNote({
                            ...note,
                            links: note.links?.filter(
                              (item) =>
                                item.kind !== link.kind || item.id !== link.id,
                            ),
                          }),
                        })
                      }
                    >
                      Remove link
                    </button>
                  </div>
                ))}
                <label>
                  <input
                    type="checkbox"
                    disabled={saving}
                    checked={note.pinned}
                    onChange={(e) =>
                      edit({
                        body: writeNote({ ...note, pinned: e.target.checked }),
                      })
                    }
                  />{" "}
                  Pin for Today
                </label>
                <label>
                  Tags{" "}
                  <input
                    disabled={saving}
                    value={note.tags}
                    onChange={(e) =>
                      edit({
                        body: writeNote({ ...note, tags: e.target.value }),
                      })
                    }
                  />
                </label>
                <label>
                  Session{" "}
                  <input
                    disabled={saving}
                    value={note.session}
                    onChange={(e) =>
                      edit({
                        body: writeNote({ ...note, session: e.target.value }),
                      })
                    }
                  />
                </label>
              </div>
            )}
            {editable && (
              <>
                <button
                  disabled={
                    !dirty ||
                    !connected ||
                    saving ||
                    converting ||
                    (!!directed &&
                      (!directed.recipient_id || !directed.text.trim()))
                  }
                  onClick={() => void save()}
                >
                  Save
                </button>
                <button
                  disabled={!connected || dirty || saving || converting}
                  onClick={() =>
                    void save({ ...draft, archived: !draft.archived })
                  }
                >
                  {draft.archived
                    ? draft.kind === "handout"
                      ? "Publish"
                      : "Restore"
                    : draft.kind === "shared" || draft.kind === "handout"
                      ? "Withdraw"
                      : "Archive"}
                </button>
              </>
            )}
            {draft.kind === "shared" &&
              isGm &&
              !editable &&
              !draft.archived && (
                <button
                  disabled={saving || !connected}
                  onClick={() => void save({ ...draft, archived: true })}
                >
                  Hide from party
                </button>
              )}
            {draft.kind === "personal" && editable && (
              <button onClick={() => startCopy("shared")}>
                Share selected text
              </button>
            )}
            {draft.kind === "note" && isGm && (
              <button onClick={() => startCopy("handout")}>
                Draft handout from selected text
              </button>
            )}
          </article>
        )}
      </div>
      {preview && (
        <div
          className="notebook-dialog"
          role="dialog"
          aria-modal="true"
          aria-label="Preview before publishing"
        >
          <h3>
            {preview.kind === "shared" ? "Share a copy" : "Draft handout"}
          </h3>
          <p>
            Only the content shown here will be published
            {preview.kind === "shared" ? ` by ${playerId}` : " to the party"}.
          </p>
          <label>
            Title{" "}
            <input
              value={preview.title}
              onChange={(e) =>
                setPreview({ ...preview, title: e.target.value })
              }
            />
          </label>
          <label>
            Public text{" "}
            <textarea
              rows={10}
              value={preview.body}
              onChange={(e) => setPreview({ ...preview, body: e.target.value })}
            />
          </label>
          {preview.kind === "handout" && (
            <>
              <label>
                Choose image{" "}
                <input
                  type="file"
                  accept="image/png,image/jpeg,image/webp,image/gif"
                  disabled={converting}
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) {
                      setConverting(true);
                      void convertHandoutImage(file)
                        .then((image) =>
                          setPreview((current) =>
                            current && current.id === preview.id
                              ? { ...current, image }
                              : current,
                          ),
                        )
                        .catch((error) => setStatus(message(error)))
                        .finally(() => setConverting(false));
                    }
                    e.target.value = "";
                  }}
                />
              </label>
              {preview.image && (
                <>
                  <img
                    src={preview.image}
                    alt="Player preview"
                    style={{ maxWidth: "100%" }}
                  />
                  <button
                    onClick={() => setPreview({ ...preview, image: undefined })}
                  >
                    Remove image
                  </button>
                </>
              )}
            </>
          )}
          <button
            disabled={!connected || saving || converting}
            onClick={() => void publish(false)}
          >
            Confirm and publish
          </button>
          {preview.kind === "handout" && (
            <button
              disabled={!connected || saving || converting}
              onClick={() => void publish(true)}
            >
              Save draft
            </button>
          )}
          <button
            disabled={saving || converting}
            onClick={() => setPreview(null)}
          >
            Cancel
          </button>
        </div>
      )}
      {conflict && draft && (
        <div role="alert">
          <h3>Saved version changed</h3>
          <p>
            Your edit is still in the editor. Compare it with the server version
            before choosing.
          </p>
          <strong>{conflict.title}</strong>
          <pre>
            {conflict.kind === "note"
              ? readNote(conflict.body).text
              : conflict.kind === "directed"
                ? readDirectedNote(conflict.body).text
                : conflict.body}
          </pre>
          <button
            onClick={() => {
              setDraft({ ...draft, revision: conflict.revision });
              setConflict(null);
              setStatus(
                "Could not save: review your edit, then save to replace the server version.",
              );
            }}
          >
            Keep my edit
          </button>
          <button
            onClick={() => {
              setDraft(conflict);
              setConflict(null);
              setDirty(false);
              setStatus("Loaded server version");
            }}
          >
            Use server version
          </button>
        </div>
      )}
      {pendingAction && (
        <div role="dialog" aria-modal="true">
          <p>Discard unsaved changes?</p>
          <button
            disabled={saving}
            onClick={() => {
              const action = pendingAction;
              setPendingAction(null);
              setPreview(null);
              action();
            }}
          >
            Discard
          </button>
          <button onClick={() => setPendingAction(null)}>Keep editing</button>
        </div>
      )}
      <p role="status">{status}</p>
    </section>
  );
}
