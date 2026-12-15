import { useState } from "react";
import { Dices, X } from "lucide-react";
import type { Sheet } from "./bindings/Sheet";
import { attributes } from "./catalog";
import { skills } from "./skills";
import DiceOverlay from "./DiceOverlay";
import DiceResults from "./DiceResults";
import { readDiceAppearance } from "./diceAppearance";
import type { DicePresentation } from "./dicePresentation";
import "./TrainerDice.css";
import { errorOf } from "./api";
import { useCharacterSession } from "./characterSession";

/** The color of a local trainer roll: this install's dice appearance
 * (saved under its own player ID, `appearanceId`), whoever owns the
 * trainer. On a paired install the trainer belongs to the account. */
export function localRollColor(appearanceId: string) {
  return readDiceAppearance(appearanceId)?.color ?? "#9184d9";
}

export default function TrainerDice({
  trainer,
  appearanceId,
}: {
  trainer: Sheet;
  /** This install's player ID, under which its dice appearance is saved. */
  appearanceId: string;
}) {
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);
  const [rolls, setRolls] = useState<DicePresentation[]>([]);
  const [last, setLast] = useState<DicePresentation>();
  const { campaign, send, pending } = useCharacterSession();
  const [audience, setAudience] = useState(campaign ? "campaign" : "local");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const recorded = campaign?.events
    .slice()
    .reverse()
    .find((e) => e.trainer_roll?.trainer_id === trainer.id);
  const local = audience === "local";
  const groups = [
    {
      name: "Attributes",
      values: attributes.map((name) => ({
        name,
        value: trainer.stats[name] ?? 0,
      })),
    },
    {
      name: "Socials",
      values: ["Tough", "Cool", "Beauty", "Cute", "Clever"].map((name) => ({
        name,
        value: trainer.workflow?.socials[name] ?? 0,
      })),
    },
    {
      name: "Skills",
      values: [...new Set([...skills, ...Object.keys(trainer.skills)])].map(
        (name) => ({ name, value: trainer.skills[name] ?? 0 }),
      ),
    },
  ];
  const choices = groups.flatMap((group) =>
    group.values.map((item) => ({
      ...item,
      key: group.name + ":" + item.name,
    })),
  );
  const picked = choices.filter((item) => selected.includes(item.key));
  const total = picked.reduce(
    (sum, item) => sum + Math.max(0, Math.floor(item.value)),
    0,
  );
  async function roll() {
    if (total < 1 || total > 100) return;
    setError("");
    if (!local) {
      if (!send || pending || saving) return;
      setSaving(true);
      try {
        // App consumes the accepted event once, including retries and live updates.
        await send({
          type: "trainer_roll",
          trainer_id: trainer.id,
          revision: trainer.revision,
          keys: picked.filter((item) => item.value > 0).map((item) => item.key),
          secret: audience === "secret",
        });
        setOpen(false);
      } catch (e) {
        setError(errorOf(e).message);
      } finally {
        setSaving(false);
      }
      return;
    }
    const dice: number[] = [];
    while (dice.length < total) {
      const sample = crypto.getRandomValues(new Uint8Array(1))[0];
      if (sample < 252) dice.push((sample % 6) + 1);
    }
    const result: DicePresentation = {
      sequence: 0,
      command_id: crypto.randomUUID(),
      actor_id: trainer.owner_id,
      playerName: trainer.name,
      description:
        "Local · " +
        picked.map((item) => item.name + " " + item.value).join(" + "),
      dice,
      color: localRollColor(appearanceId),
    };
    setLast(result);
    setRolls([result]);
    setOpen(false);
  }
  return (
    <div className="trainer-dice">
      <DiceOverlay
        rolls={rolls}
        dismiss={() => setRolls([])}
        label="Local trainer dice roll"
      />
      {open && (
        <section
          id="trainer-dice-panel"
          className="trainer-dice-panel"
          aria-label="Trainer dice pool"
        >
          <header>
            <h3>Trainer check</h3>
            <button aria-label="Close dice pool" onClick={() => setOpen(false)}>
              <X size={16} />
            </button>
          </header>
          {campaign && (
            <label>
              Roll audience
              <select
                disabled={saving}
                value={audience}
                onChange={(e) => {
                  setAudience(e.target.value);
                  setError("");
                }}
              >
                <option value="campaign">Campaign · everyone</option>
                <option value="secret">Secret · you and the GM</option>
                <option value="local">Local · only you</option>
              </select>
            </label>
          )}
          <p className="muted">
            {local
              ? "Only on this device. No campaign record."
              : trainer.archived
                ? "Archived trainers can only roll locally."
                : pending
                  ? "Waiting for server confirmation."
                  : !send
                    ? "Connect to roll in the campaign or choose Local."
                    : "Recorded in campaign history. Only the dice and total are shared."}
          </p>
          {error && <p role="alert">{error}</p>}
          <div className="trainer-dice-options">
            {groups.map((group) => (
              <fieldset key={group.name}>
                <legend>{group.name}</legend>
                {group.values.map((item) => {
                  const key = group.name + ":" + item.name;
                  return (
                    <label key={key}>
                      <input
                        type="checkbox"
                        disabled={saving || item.value <= 0}
                        checked={selected.includes(key)}
                        onChange={(e) =>
                          setSelected(
                            e.target.checked
                              ? [...selected, key]
                              : selected.filter((value) => value !== key),
                          )
                        }
                      />
                      <span>{item.name}</span>
                      <strong>{item.value}</strong>
                    </label>
                  );
                })}
              </fieldset>
            ))}
          </div>
          <p className="trainer-dice-formula" aria-live="polite">
            {picked.length
              ? picked.map((item) => item.name + " " + item.value).join(" + ")
              : "Select ratings to build your pool."}
          </p>
          <button
            className="primary"
            disabled={
              !total ||
              total > 100 ||
              rolls.length > 0 ||
              saving ||
              (!local && (!send || pending || trainer.archived))
            }
            onClick={roll}
          >
            Roll {total}d6
          </button>
          {total > 100 && <p role="alert">Use a pool of at most 100 dice.</p>}
          {recorded && (
            <details>
              <summary>
                Last recorded roll ·{" "}
                {recorded.trainer_roll?.secret ? "You and GM" : "Campaign"}
              </summary>
              <DiceResults dice={recorded.dice} />
            </details>
          )}
          {last && (
            <details>
              <summary>Last local roll · {last.dice.length}d6</summary>
              <p>{last.description}</p>
              <DiceResults dice={last.dice} />
            </details>
          )}
        </section>
      )}
      <button
        className="trainer-dice-launch"
        aria-label="Open trainer dice pool"
        aria-expanded={open}
        aria-controls="trainer-dice-panel"
        onClick={() => setOpen(!open)}
      >
        <Dices size={24} />
        <span>Roll dice</span>
      </button>
    </div>
  );
}
