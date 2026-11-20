export const themes = [
  { id: "violet", label: "Dark Violet" },
  { id: "green", label: "Dark Green" },
  { id: "latte", label: "Catppuccin Latte (light)" },
  { id: "frappe", label: "Catppuccin Frappé" },
  { id: "macchiato", label: "Catppuccin Macchiato" },
  { id: "mocha", label: "Catppuccin Mocha" },
] as const;

export type Theme = (typeof themes)[number]["id"];
const key = "pokeverse:theme";

export function readTheme(): Theme {
  let selected = globalThis.document?.documentElement.dataset.theme;
  try {
    selected ??= localStorage.getItem(key) ?? undefined;
  } catch {
    // An unavailable preference store should not stop the app from opening.
  }
  return themes.find(({ id }) => id === selected)?.id ?? "violet";
}

export function applyTheme(theme: Theme) {
  document.documentElement.dataset.theme = theme;
}

export function saveTheme(theme: Theme) {
  applyTheme(theme);
  try {
    localStorage.setItem(key, theme);
  } catch {
    // The theme still applies to this window when storage is unavailable.
  }
}
