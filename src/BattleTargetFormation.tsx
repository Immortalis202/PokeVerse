import BattlefieldFormation from "./BattlefieldFormation";
import type { BattleTargeting } from "./battleTargeting";
import type { Campaign } from "./bindings/Campaign";
import type { Catalog } from "./catalog";

type Props = {
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  targeting: BattleTargeting;
  selectedIds: string[];
  groupName: string;
  disabled: boolean;
  requiresGm: boolean;
  onToggle: (id: string) => void;
};

export default function BattleTargetFormation({
  campaign,
  catalog,
  playerId,
  targeting,
  selectedIds,
  groupName,
  disabled,
  requiresGm,
  onToggle,
}: Props) {
  const { mode, label, options, requiredTargetId, maxTargets } = targeting;
  const manual = !requiresGm && (mode === "single" || mode === "multiple");
  const eligibleIds = new Set(options.map((target) => target.id));
  const formation = (
    <BattlefieldFormation
      campaign={campaign}
      catalog={catalog}
      playerId={playerId}
      selectableReserves={manual || mode === "self" ? eligibleIds : undefined}
      targetChoice={(p) => {
        const checked = selectedIds.includes(p.id);
        if (!manual) {
          return mode === "self" && checked ? { state: "Selected" } : undefined;
        }
        if (!eligibleIds.has(p.id)) return { state: "Unavailable" };
        const required = p.id === requiredTargetId;
        const limitReached =
          !checked &&
          maxTargets !== undefined &&
          selectedIds.length >= maxTargets;
        return {
          control: {
            type: mode === "single" ? "radio" : "checkbox",
            name: groupName,
            checked,
            disabled: required || limitReached,
            onChange: () => onToggle(p.id),
          },
          state: required
            ? "Required"
            : limitReached
              ? "Target limit reached"
              : undefined,
        };
      }}
    />
  );

  if (!manual) return formation;
  return (
    <fieldset className="battle-target-options" disabled={disabled}>
      <legend>
        {label || (mode === "single" ? "Choose a target" : "Choose targets")}
      </legend>
      {options.length === 0 && <p>No eligible Pokémon.</p>}
      {formation}
    </fieldset>
  );
}
