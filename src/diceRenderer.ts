import { diceForeground } from "./diceAppearance";
import DiceBox from "@3d-dice/dice-box-threejs";
import { forcedDiceNotation, rendererFacesMatch } from "./dicePresentation";
import { diceViewportScale } from "./diceViewport";

// The iframe owns the entire engine realm. Removing it disposes render loops,
// anonymous library resize listeners, WebGL contexts and any stalled simulation.
let started = false;
window.addEventListener("message", async (event) => {
  if (
    event.source !== parent ||
    event.origin !== location.origin ||
    started ||
    event.data?.type !== "pokeverse-dice-start"
  )
    return;
  started = true;
  try {
    const { dice, color } = event.data;
    const notation = forcedDiceNotation(dice);
    if (!/^#[0-9a-f]{6}$/i.test(color)) throw new Error("Invalid dice color");
    const box = new DiceBox("#dice-scene", {
      sounds: false,
      shadows: true,
      theme_texture: "none",
      theme_material: "plastic",
      baseScale: diceViewportScale(window.innerWidth, window.innerHeight),
      theme_customColorset: {
        name: `player-${color}`,
        background: color,
        foreground: diceForeground(color),
        outline: "#111111",
        texture: "none",
        material: "plastic",
      },
    });
    await box.initialize();
    const result = await box.roll(notation);
    if (!rendererFacesMatch(result, dice))
      throw new Error("Renderer faces differed from host");
    parent.postMessage({ type: "pokeverse-dice-complete" }, location.origin);
  } catch {
    parent.postMessage({ type: "pokeverse-dice-failed" }, location.origin);
  }
});
parent.postMessage({ type: "pokeverse-dice-ready" }, location.origin);
