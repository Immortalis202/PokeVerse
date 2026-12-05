import { validDiceAppearance } from "./diceAppearance";
import type { Campaign } from "./bindings/Campaign";
import type { Event } from "./bindings/Event";

export const MAX_ANIMATED_DICE = 24;
export type DicePresentation = Event & { color: string; playerName: string };

// A revision cursor consumes accepted snapshots, never historical log mounts.
export class DiceEventCursor {
  private campaignId = "";
  private revision = -1;
  reset() {
    this.campaignId = "";
    this.revision = -1;
  }
  consume(campaign: Campaign, live: boolean): DicePresentation[] {
    const baseline = this.campaignId !== campaign.id || !live;
    const previous = this.revision;
    if (!baseline && campaign.revision <= previous) return [];
    this.campaignId = campaign.id;
    this.revision = baseline
      ? campaign.revision
      : Math.max(previous, campaign.revision);
    if (baseline) return [];
    const actors = Array.from(
      new Set([
        campaign.host_id || campaign.gm_id,
        ...campaign.events
          .slice()
          .sort((a, b) => a.sequence - b.sequence)
          .map((e) => e.actor_id),
      ]),
    );
    const seen = new Set<string>();
    return campaign.events
      .slice()
      .sort((a, b) => a.sequence - b.sequence)
      .filter(
        (e) =>
          e.sequence > previous &&
          e.sequence <= campaign.revision &&
          e.dice.length > 0,
      )
      .filter((e) => {
        const key = `${e.sequence}:${e.command_id}`;
        if (seen.has(key)) return false;
        seen.add(key);
        return true;
      })
      .filter((e) =>
        e.dice.every((d) => Number.isInteger(d) && d >= 1 && d <= 6),
      )
      .map((e) => ({
        ...e,
        dice: [...e.dice],
        color: validDiceAppearance(e.dice_appearance)
          ? e.dice_appearance.color
          : playerDiceColor(actors.indexOf(e.actor_id)),
        playerName:
          Object.values(campaign.sheets).find(
            (s) => s?.owner_id === e.actor_id && s.kind === "trainer",
          )?.name ||
          (e.actor_id === campaign.gm_id
            ? "GM"
            : `Player ${actors.indexOf(e.actor_id) + 1}`),
      }));
  }
}

// Permanent event-order slots are independent of viewer and room presence.
export function playerDiceColor(slot: number): string {
  const hue = ((Math.max(0, slot) * 137.507764) % 360) / 60;
  const x = 1 - Math.abs((hue % 2) - 1);
  const parts =
    hue < 1
      ? [1, x, 0]
      : hue < 2
        ? [x, 1, 0]
        : hue < 3
          ? [0, 1, x]
          : hue < 4
            ? [0, x, 1]
            : hue < 5
              ? [x, 0, 1]
              : [1, 0, x];
  return (
    "#" +
    parts
      .map((v) =>
        Math.round((v * 0.52 + 0.2) * 255)
          .toString(16)
          .padStart(2, "0"),
      )
      .join("")
  );
}
export function forcedDiceNotation(dice: number[]) {
  if (
    !dice.length ||
    !dice.every((d) => Number.isInteger(d) && d >= 1 && d <= 6)
  )
    throw new Error("Invalid host D6 faces");
  const visible = dice.slice(0, MAX_ANIMATED_DICE);
  return `${visible.length}d6@${visible.join(",")}`;
}

// Renderer results only verify the presentation; they never enter campaign state.
export function rendererFacesMatch(result: unknown, dice: number[]): boolean {
  const sets = (result as { sets?: { rolls?: { value?: unknown }[] }[] } | null)
    ?.sets;
  if (!Array.isArray(sets)) return false;
  const values = sets.flatMap((set) =>
    Array.isArray(set.rolls) ? set.rolls.map((roll) => roll.value) : [],
  );
  const expected = dice.slice(0, MAX_ANIMATED_DICE);
  return (
    values.length === expected.length &&
    values.every((value, i) => value === expected[i])
  );
}
