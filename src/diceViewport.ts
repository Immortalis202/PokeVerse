// DiceBox sizes its world and camera from the iframe dimensions, keeping this
// scale close to CSS pixels. Bound the dice size so a full-screen arena stays
// readable on desktop without overwhelming a small viewport.
export function diceViewportScale(width: number, height: number): number {
  return Math.max(38, Math.min(80, Math.min(width, height) * 0.085)) * 1.5;
}
