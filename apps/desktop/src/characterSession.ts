import { createContext, useContext } from "react";
import { desktop } from "./api";
import type { Campaign } from "./bindings/Campaign";
import type { Action } from "./bindings/Action";

export type SendCharacterAction = (action: Action) => Promise<Campaign>;
export const CharacterSession = createContext<{
  campaign: Campaign | null;
  send?: SendCharacterAction;
}>({ campaign: null });
export function useCharacterSession() {
  const { campaign, send } = useContext(CharacterSession);
  return { campaign, send, readOnly: desktop && !send };
}
