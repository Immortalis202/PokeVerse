import {
  createContext,
  useContext,
  useEffect,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import type { Sheet } from "./bindings/Sheet";

export type NotesDraft = {
  original: Sheet;
  sheet: Sheet;
  saving: boolean;
  error: string;
};

export function notesDraftKey(campaignId: string | null, trainer: Sheet) {
  return JSON.stringify([campaignId, trainer.owner_id, trainer.id]);
}

/** Window-only drafts. Never serialize private journal content to browser storage. */
export function createNotesDraftStore() {
  const drafts = new Map<string, NotesDraft>();
  const listeners = new Set<() => void>();
  return {
    get: (key: string) => drafts.get(key),
    hasDrafts: () => drafts.size > 0,
    set(key: string, value: NotesDraft | undefined) {
      if (value) drafts.set(key, value);
      else drafts.delete(key);
      listeners.forEach((listener) => listener());
    },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
const NotesDrafts = createContext<ReturnType<
  typeof createNotesDraftStore
> | null>(null);

export function NotesDraftProvider({ children }: { children: ReactNode }) {
  const [store] = useState(createNotesDraftStore);
  useEffect(() => {
    function beforeUnload(event: BeforeUnloadEvent) {
      if (store.hasDrafts()) event.preventDefault();
    }
    window.addEventListener("beforeunload", beforeUnload);
    return () => window.removeEventListener("beforeunload", beforeUnload);
  }, [store]);
  return <NotesDrafts.Provider value={store}>{children}</NotesDrafts.Provider>;
}

export function useNotesDraft(key: string) {
  const shared = useContext(NotesDrafts);
  const [local] = useState(createNotesDraftStore);
  const store = shared ?? local;
  const draft = useSyncExternalStore(
    store.subscribe,
    () => store.get(key),
    () => store.get(key),
  );
  return [
    draft,
    (next: NotesDraft | undefined) => store.set(key, next),
  ] as const;
}
