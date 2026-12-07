import { useState } from "react";
import { Backpack } from "lucide-react";
import sprites from "./item-sprites.json";

const itemSprites: Record<string, { src: string; source: string }> = sprites;

export default function ItemSprite({ name }: { name: string }) {
  const sprite = itemSprites[name];
  const [failed, setFailed] = useState<string>();
  return sprite && failed !== sprite.src ? (
    <img
      className="compendium-item-icon"
      src={sprite.src}
      alt=""
      aria-hidden="true"
      onError={() => setFailed(sprite.src)}
    />
  ) : (
    <Backpack className="compendium-item-icon" aria-hidden="true" />
  );
}
