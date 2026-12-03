import type { Campaign } from "./bindings/Campaign";

// HP visibility follows ownership, independently of battlefield side or trainer.
export function canViewBattleHp(
  _campaign: Pick<Campaign, "gm_id">,
  playerId: string,
  subject: { owner_id: string },
): boolean {
  return subject.owner_id === playerId;
}

// Correction inputs must not expose hidden HP through a prefilled value.
export function battleHpDraft(
  campaign: Pick<Campaign, "gm_id">,
  playerId: string,
  subject: { owner_id: string; hp: number; max_hp: number },
  field: "hp" | "max_hp",
): number | "" {
  return canViewBattleHp(campaign, playerId, subject) ? subject[field] : "";
}

// Historical events contain prose rather than structured target ownership.
// Keep damage and signed corrections public, but omit absolute HP transitions.
export function battleEventDescription(description: string): string {
  return description.replace(
    /\bHP\s+[+-]?\d+\s*(?:→|->)\s*[+-]?\d+/gi,
    "HP updated",
  );
}
