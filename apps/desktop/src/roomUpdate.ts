import type { Campaign } from "./bindings/Campaign";

// Snapshot messages are the client's authoritative state after resync. Other
// delayed results may not replace a newer view of the same campaign.
export function roomUpdate(
  current: Campaign | null,
  next: Campaign,
  authoritative: boolean,
) {
  const different = !current || current.id !== next.id;
  return {
    accept: different || authoritative || next.revision >= current.revision,
    resetDice: different || (authoritative && next.revision < current.revision),
  };
}
