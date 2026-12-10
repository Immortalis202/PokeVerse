import { Sprite } from "./CatalogVisuals";

const portraitTypes = new Set([
  "normal",
  "fire",
  "water",
  "electric",
  "grass",
  "ice",
  "fighting",
  "poison",
  "ground",
  "flying",
  "psychic",
  "bug",
  "rock",
  "ghost",
  "dragon",
  "dark",
  "steel",
  "fairy",
]);

export function speciesBackground(primaryType: unknown): string | undefined {
  if (typeof primaryType !== "string") return undefined;
  const type = primaryType.trim().toLowerCase();
  const normalized = type === "fight" ? "fighting" : type;
  if (!portraitTypes.has(normalized)) return undefined;
  return normalized === "ice"
    ? "/compendium/snowfield.png"
    : `/compendium/types/${normalized}.png`;
}

export default function SpeciesPortrait({
  entry,
}: {
  entry: Record<string, unknown>;
}) {
  const background = speciesBackground(entry.Type1);
  return (
    <div
      className="species-portrait"
      style={
        background
          ? {
              backgroundImage: `url("${background}")`,
              backgroundPosition: "center",
              backgroundSize: "cover",
            }
          : undefined
      }
    >
      <Sprite entry={entry} trim />
    </div>
  );
}
