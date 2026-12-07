// Design IDs are an explicit catalog so future designs can add their own renderer.
export const diceDesigns = [{ id: "classic", label: "Classic" }] as const;
export type DiceAppearance = {
  color: string;
  design: (typeof diceDesigns)[number]["id"];
};
const key = (playerId: string) => `pokeverse:dice-appearance:${playerId}`;
const sessionPreferences = new Map<string, DiceAppearance | null>();
export function validDiceAppearance(value: unknown): value is DiceAppearance {
  const appearance = value as DiceAppearance | null;
  return (
    !!appearance &&
    /^#[0-9a-f]{6}$/i.test(appearance.color) &&
    diceDesigns.some((design) => design.id === appearance.design)
  );
}
export function readDiceAppearance(playerId: string): DiceAppearance | null {
  if (sessionPreferences.has(playerId))
    return sessionPreferences.get(playerId)!;
  try {
    const value: unknown = JSON.parse(
      localStorage.getItem(key(playerId)) ?? "null",
    );
    return validDiceAppearance(value) ? { ...value } : null;
  } catch {
    return null;
  }
}
export function saveDiceAppearance(
  playerId: string,
  value: DiceAppearance | null,
) {
  if (value !== null && !validDiceAppearance(value)) return;
  sessionPreferences.set(playerId, value ? { ...value } : null);
  try {
    if (value) localStorage.setItem(key(playerId), JSON.stringify(value));
    else localStorage.removeItem(key(playerId));
  } catch {
    /* The preference still applies to rolls in this window. */
  }
}

export function diceForeground(color: string): string {
  const rgb = [1, 3, 5]
    .map((offset) => parseInt(color.slice(offset, offset + 2), 16) / 255)
    .map((channel) =>
      channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4,
    );
  return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722 > 0.179
    ? "#111111"
    : "#ffffff";
}
