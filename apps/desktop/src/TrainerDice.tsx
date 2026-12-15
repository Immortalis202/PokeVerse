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
  function roll() {
    if (total < 1 || total > 100) return;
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
      description: picked
        .map((item) => item.name + " " + item.value)
        .join(" + "),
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
            <h3>Roll dice</h3>
            <button aria-label="Close dice pool" onClick={() => setOpen(false)}>
              <X size={16} />
            </button>
          </header>
          <p className="muted">
            Combine attributes, socials and skills. Local roll.
          </p>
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
            disabled={!total || total > 100 || rolls.length > 0}
            onClick={roll}
          >
            Roll {total}d6
          </button>
          {total > 100 && <p role="alert">Use a pool of at most 100 dice.</p>}
          {last && (
            <details>
              <summary>Last roll · {last.dice.length}d6</summary>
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
