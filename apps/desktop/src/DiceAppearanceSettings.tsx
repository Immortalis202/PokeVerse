import { useState } from "react";
import {
  diceDesigns,
  readDiceAppearance,
  saveDiceAppearance,
  type DiceAppearance,
} from "./diceAppearance";
export default function DiceAppearanceSettings({
  playerId,
}: {
  playerId: string;
}) {
  const [appearance, setAppearance] = useState(() =>
    readDiceAppearance(playerId),
  );
  const update = (next: DiceAppearance | null) => {
    setAppearance(next);
    saveDiceAppearance(playerId, next);
  };
  return (
    <section className="panel" aria-labelledby="dice-appearance-heading">
      <h2 id="dice-appearance-heading">Dice appearance</h2>
      <p>
        Choose your dice color. Saved on this device and shared with everyone
        when you roll.
      </p>
      <label>
        Color mode
        <select
          value={appearance ? "custom" : "automatic"}
          onChange={(event) =>
            update(
              event.target.value === "automatic"
                ? null
                : { color: "#547de0", design: "classic" },
            )
          }
        >
          <option value="automatic">Automatic player color</option>
          <option value="custom">Custom color</option>
        </select>
      </label>
      {appearance && (
        <label>
          Dice color
          <input
            type="color"
            value={appearance.color}
            onChange={(event) =>
              update({ ...appearance, color: event.target.value })
            }
          />
          <span>{appearance.color}</span>
        </label>
      )}
      <label>
        Design
        <select
          value={appearance?.design ?? "classic"}
          onChange={(event) => {
            const design = diceDesigns.find(
              (design) => design.id === event.target.value,
            );
            if (design && appearance)
              update({ ...appearance, design: design.id });
          }}
        >
          {diceDesigns.map((design) => (
            <option key={design.id} value={design.id}>
              {design.label}
            </option>
          ))}
        </select>
      </label>
    </section>
  );
}
