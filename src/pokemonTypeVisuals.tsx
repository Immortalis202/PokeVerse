import {
  Bug,
  Droplets,
  Flame,
  Gem,
  Ghost,
  Heart,
  Layers3,
  Leaf,
  Moon,
  Shield,
  Skull,
  Snowflake,
  Swords,
  Wind,
  Zap,
} from "lucide-react";

function NormalTypeIcon() {
  return (
    <svg viewBox="0 0 32 32" className="move-type-normal">
      <path
        d="M16 1 19 11 27 5 22 14 32 16 22 19 27 28 18 22 16 32 13 22 4 28 10 19 0 16 10 13 5 4 13 10Z"
        fill="currentColor"
        stroke="none"
      />
    </svg>
  );
}
function PsychicTypeIcon() {
  return (
    <svg
      viewBox="0 0 32 32"
      className="move-type-psychic"
      fill="none"
      stroke="currentColor"
      strokeWidth="3"
    >
      <circle cx="16" cy="16" r="12" />
      <circle cx="16" cy="16" r="6" />
      <circle cx="16" cy="16" r="1" fill="currentColor" />
    </svg>
  );
}

function DragonIcon() {
  return (
    <svg
      viewBox="0 0 32 32"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinejoin="round"
    >
      <path d="m6 27 3-9-5-5 8 1 3-10 4 7 8-4-3 9 5 5-6 5-6-3-4 5Z" />
      <path d="m19 17 2 1m1 5 5-2M9 18l7 1-3 9" />
    </svg>
  );
}

// Shared type visuals for move cards and battlefield sprites.
export const pokemonTypeVisuals = {
  normal: { icon: NormalTypeIcon, color: "#d8dbe8" },
  fire: { icon: Flame, color: "#fa9060" },
  water: { icon: Droplets, color: "#73bbff" },
  electric: { icon: Zap, color: "#ffd139" },
  grass: { icon: Leaf, color: "#77d59b" },
  ice: { icon: Snowflake, color: "#8de1e8" },
  fighting: { icon: Swords, color: "#ef987c" },
  poison: { icon: Skull, color: "#c990e9" },
  ground: { icon: Layers3, color: "#d4b481" },
  flying: { icon: Wind, color: "#b3c5fa" },
  psychic: { icon: PsychicTypeIcon, color: "#da76f3" },
  bug: { icon: Bug, color: "#b4d576" },
  rock: { icon: Gem, color: "#c8bd90" },
  ghost: { icon: Ghost, color: "#b69bea" },
  dragon: { icon: DragonIcon, color: "#a69bff" },
  dark: { icon: Moon, color: "#b0a4ca" },
  steel: { icon: Shield, color: "#b1cad4" },
  fairy: { icon: Heart, color: "#f5a8d7" },
};

export function pokemonTypeVisual(type: string | undefined) {
  return pokemonTypeVisuals[
    type?.toLowerCase() as keyof typeof pokemonTypeVisuals
  ];
}
