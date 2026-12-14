import { useCharacterSession } from "./characterSession";
import type { ChangeEvent, FormEvent } from "react";
import { notesDraftKey, useNotesDraft } from "./notesDrafts";
import {
  BookOpen,
  Check,
  Compass,
  Heart,
  IdCard,
  Pencil,
  ScanFace,
  X,
} from "lucide-react";
import { desktop, errorOf } from "./api";
import type { Sheet } from "./bindings/Sheet";
import type { TrainerBio } from "./bindings/TrainerBio";
import "./TrainerNotes.css";

const emptyBio: TrainerBio = {
  middle_name: "",
  surname: "",
  nickname: "",
  pronouns: "",
  age: "",
  birthday: "",
  height: "",
  weight: "",
  hair: "",
  eyes: "",
  appearance: "",
  hometown: "",
  region: "",
  occupation: "",
  affiliation: "",
  personality: "",
  goals: "",
  bonds: "",
  flaws: "",
  backstory: "",
};
type Field = keyof TrainerBio | "name" | "notes";
type Props = { trainer: Sheet; onSaved: (sheet: Sheet) => Promise<void> };
export default function TrainerNotes({ trainer, onSaved }: Props) {
  const { campaign, send, readOnly } = useCharacterSession();
  const [draft, setDraft] = useNotesDraft(
    notesDraftKey(campaign?.id ?? null, trainer),
  );
  const original = draft?.original;
  const saving = draft?.saving ?? false;
  const error = draft?.error ?? "";
  const setError = (error: string) => {
    if (draft) setDraft({ ...draft, error });
  };
  const editing = !!original;
  const source = draft?.sheet ?? trainer;
  const bio = source.trainer_bio ?? emptyBio;
  const values = { ...bio, name: source.name, notes: source.notes };
  const stale = original && original.revision !== trainer.revision;
  function field(key: Field, label: string, placeholder = "", lines = 0) {
    const value = values[key];
    const props = {
      name: key,
      "aria-label": label,
      value,
      onChange: (
        event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>,
      ) => {
        if (!draft || saving) return;
        const value = event.target.value;
        setDraft({
          ...draft,
          sheet:
            key === "name" || key === "notes"
              ? { ...source, [key]: value }
              : { ...source, trainer_bio: { ...bio, [key]: value } },
        });
      },
      placeholder,
      disabled: saving,
    };
    if (!editing)
      return (
        <div className={lines ? "bio-wide" : ""}>
          <dt>{label}</dt>
          <dd className={!value ? "muted" : ""}>
            {value || (key === "notes" ? "No character notes yet." : "—")}
          </dd>
        </div>
      );
    return (
      <label className={lines ? "bio-wide" : ""}>
        {label}
        {lines ? (
          <textarea
            {...props}
            rows={lines}
            maxLength={key === "notes" ? 20000 : 4000}
          />
        ) : (
          <input {...props} required={key === "name"} maxLength={200} />
        )}
      </label>
    );
  }
  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (readOnly || !original || saving || stale) return;
    const data = new FormData(event.currentTarget);
    const name = String(data.get("name") ?? "").trim();
    const notes = String(data.get("notes") ?? "");
    const next = { ...emptyBio };
    for (const key of Object.keys(next) as (keyof TrainerBio)[])
      next[key] = String(data.get(key) ?? "").trim();
    if (!name) {
      setError("Enter a trainer name.");
      return;
    }
    const bytes = (value: string) => new TextEncoder().encode(value).length;
    if (
      bytes(name) > 200 ||
      bytes(notes) > 20000 ||
      bytes(JSON.stringify(next)) > 20000
    ) {
      setError(
        "Shorten the name, biography or journal before saving. Names allow 200 bytes, and the biography and journal each allow 20,000 bytes.",
      );
      return;
    }
    const sheet = {
      ...original,
      name,
      notes,
      trainer_bio: Object.values(next).some(Boolean) ? next : undefined,
    };
    setDraft({ ...draft!, saving: true, error: "" });
    try {
      const saved = desktop
        ? (
            await send!({
              type: "edit_sheet",
              sheet,
              reason: "Edited trainer character sheet",
            })
          ).sheets[sheet.id]!
        : { ...sheet, revision: original.revision + 1 };
      await onSaved(saved);
      setDraft(undefined);
    } catch (e) {
      setDraft({ ...draft!, saving: false, error: errorOf(e).message });
    }
  }
  const Fields = editing ? "div" : "dl";
  return (
    <form className="trainer-notes" onSubmit={save}>
      <header className="bio-header">
        <h3>Character sheet</h3>
        {editing ? (
          <div className="bio-actions">
            <button
              type="button"
              disabled={saving}
              onClick={() => {
                setDraft(undefined);
              }}
            >
              <X size={15} />
              Cancel
            </button>
            <button
              type="submit"
              className="primary"
              disabled={readOnly || saving || !!stale}
            >
              <Check size={15} />
              {saving ? "Saving…" : "Save changes"}
            </button>
          </div>
        ) : (
          <button
            disabled={readOnly}
            key="edit"
            type="button"
            onClick={() =>
              setDraft({
                original: structuredClone(trainer),
                sheet: structuredClone(trainer),
                saving: false,
                error: "",
              })
            }
          >
            <Pencil size={14} />
            Edit sheet
          </button>
        )}
        {(error || stale) && (
          <p role="alert">
            {stale
              ? "This trainer changed. Cancel and reopen the sheet to edit the latest version."
              : error}
          </p>
        )}
      </header>
      {editing && (
        <p className="muted" role="status">
          Draft kept in this window until saved or canceled.
        </p>
      )}
      <div className="bio-grid" key={editing ? "editing" : "reading"}>
        <section className="panel">
          <h3>
            <IdCard />
            Identity
          </h3>
          <Fields className="bio-fields">
            {field("name", "Name", "Name shown on the trainer banner")}
            {field("middle_name", "Middle name")}
            {field("surname", "Surname")}
            {field("nickname", "Nickname")}
            {field("pronouns", "Pronouns")}
            {field("birthday", "Birthday", "Day and month")}
            {field("age", "Age", "Years")}
            {editing ? (
              <div className="bio-group">
                Age group<strong>{source.workflow?.age || "—"}</strong>
              </div>
            ) : (
              <div>
                <dt>Age group</dt>
                <dd>{source.workflow?.age || "—"}</dd>
              </div>
            )}
          </Fields>
        </section>
        <section className="panel">
          <h3>
            <ScanFace />
            Appearance
          </h3>
          <Fields className="bio-fields">
            {field("height", "Height", "e.g. 165 cm")}
            {field("weight", "Weight", "e.g. 55 kg")}
            {field("hair", "Hair")}
            {field("eyes", "Eyes")}
            {field(
              "appearance",
              "Distinctive features",
              "Clothing, markings, accessories…",
              3,
            )}
          </Fields>
        </section>
        <section className="panel">
          <h3>
            <Compass />
            Background
          </h3>
          <Fields className="bio-fields">
            {field("hometown", "Hometown")}
            {field("region", "Region")}
            {field("occupation", "Occupation")}
            {field("affiliation", "Affiliation", "Team, guild or academy")}
            {field("backstory", "Backstory", "Where did the journey begin?", 5)}
          </Fields>
        </section>
        <section className="panel">
          <h3>
            <Heart />
            Roleplaying
          </h3>
          <Fields className="bio-fields">
            {field(
              "personality",
              "Personality",
              "Traits, ideals and habits",
              2,
            )}
            {field("goals", "Goals", "What drives this trainer?", 2)}
            {field("bonds", "Bonds", "Family, friends and rivals", 2)}
            {field(
              "flaws",
              "Flaws and fears",
              "What holds this trainer back?",
              2,
            )}
          </Fields>
        </section>
        <section className="panel bio-wide">
          <h3>
            <BookOpen />
            Journal
          </h3>
          <Fields className="bio-fields">
            {field(
              "notes",
              "Character notes",
              "Session notes, discoveries and reminders…",
              6,
            )}
          </Fields>
        </section>
      </div>
    </form>
  );
}
