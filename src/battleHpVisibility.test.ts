import { describe, expect, it } from "vitest";
import { battleEventDescription, canViewBattleHp } from "./battleHpVisibility";

describe("battle HP visibility", () => {
  it("uses owner or GM identity rather than team membership", () => {
    const campaign = { gm_id: "gm" };
    expect(canViewBattleHp(campaign, "owner", { owner_id: "owner" })).toBe(
      true,
    );
    expect(canViewBattleHp(campaign, "gm", { owner_id: "owner" })).toBe(true);
    expect(canViewBattleHp(campaign, "teammate", { owner_id: "owner" })).toBe(
      false,
    );
  });
  it("removes every target's absolute HP transition while preserving damage and signed deltas", () => {
    const event =
      "A: 3 damage, HP 12 → 9. B: 2 damage, HP 7 -> 5. GM resolved: HP -2; healing HP +3";
    expect(battleEventDescription(event, false)).toBe(
      "A: 3 damage, HP updated. B: 2 damage, HP updated. GM resolved: HP -2; healing HP +3",
    );
    expect(battleEventDescription(event, true)).toBe(event);
  });
});
