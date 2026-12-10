import { useState } from "react";
import { readTheme, saveTheme, themes } from "./theme";

export default function ThemeSettings() {
  const [theme, setTheme] = useState(readTheme);

  return (
    <section className="panel" aria-labelledby="appearance-heading">
      <h2 id="appearance-heading">Appearance</h2>
      <p>
        Change the colors for your workspace. This setting is saved on this
        device.
      </p>
      <label>
        Theme
        <select
          value={theme}
          onChange={(event) => {
            const next = themes.find(({ id }) => id === event.target.value);
            if (!next) return;
            setTheme(next.id);
            saveTheme(next.id);
          }}
        >
          {themes.map(({ id, label }) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </select>
      </label>
    </section>
  );
}
