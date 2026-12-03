import type { Campaign } from "./bindings/Campaign";

// HP visibility follows ownership, independently of battlefield side or trainer.
export function canViewBattleHp(
  campaign: Pick<Campaign, "gm_id">,
  playerId: string,
  subject: { owner_id: string },
): boolean {
  return playerId === campaign.gm_id || subject.owner_id === playerId;
}

// Historical events contain prose rather than structured target ownership.
// Keep damage and signed corrections public, but omit absolute HP transitions.
export function battleEventDescription(
  description: string,
  isGm: boolean,
): string {
  if (isGm) return description;
  return description.replace(
    /\bHP\s+[+-]?\d+\s*(?:→|->)\s*[+-]?\d+/gi,
    "HP updated",
  );
}
