import { describe, expect, it } from "vitest";
import {
  battleEventDescription,
  battleHpDraft,
  canViewBattleHp,
} from "./battleHpVisibility";

describe("battle HP visibility", () => {
  it("uses ownership for every viewer including the GM", () => {
    const campaign = { gm_id: "gm" };
    expect(canViewBattleHp(campaign, "owner", { owner_id: "owner" })).toBe(
      true,
    );
    expect(canViewBattleHp(campaign, "gm", { owner_id: "owner" })).toBe(false);
    expect(canViewBattleHp(campaign, "teammate", { owner_id: "owner" })).toBe(
      false,
    );
  });
  it("leaves correction defaults blank for unowned current and maximum HP, including GM", () => {
    const campaign = { gm_id: "gm" };
    const subject = { owner_id: "owner", hp: 7, max_hp: 17 };
    for (const field of ["hp", "max_hp"] as const) {
      expect(battleHpDraft(campaign, "gm", subject, field)).toBe("");
      expect(battleHpDraft(campaign, "teammate", subject, field)).toBe("");
      expect(battleHpDraft(campaign, "owner", subject, field)).toBe(
        subject[field],
      );
    }
  });
  it("removes every target's absolute HP transition while preserving damage and signed deltas", () => {
    const event =
      "A: 3 damage, HP 12 → 9. B: 2 damage, HP 7 -> 5. GM resolved: HP -2; healing HP +3";
    expect(battleEventDescription(event)).toBe(
      "A: 3 damage, HP updated. B: 2 damage, HP updated. GM resolved: HP -2; healing HP +3",
    );
  });
});
