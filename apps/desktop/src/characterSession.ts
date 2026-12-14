import { createContext, useContext } from "react";
import { desktop } from "./api";
import type { Campaign } from "./bindings/Campaign";
import type { Action } from "./bindings/Action";

export type SendCharacterAction = (action: Action) => Promise<Campaign>;
export const CharacterSession = createContext<{
  campaign: Campaign | null;
  send?: SendCharacterAction;
  /** An unacknowledged campaign command must settle before another write. */
  pending?: boolean;
}>({ campaign: null });
export function useCharacterSession() {
  const { campaign, send, pending = false } = useContext(CharacterSession);
  return { campaign, send, pending, readOnly: desktop && !send };
}
