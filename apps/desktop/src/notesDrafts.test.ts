import { describe, expect, it } from "vitest";
import {
  createNotesDraftStore,
  notesDraftKey,
  type NotesDraft,
} from "./notesDrafts";
import { newSheet } from "./sheets";

describe("window Notes drafts", () => {
  it("isolates campaign, trainer, owner and window while retaining the original revision", () => {
    const trainer = {
      ...newSheet("owner", "trainer"),
      id: "same-id",
      revision: 3,
    };
    const key = notesDraftKey("campaign-a", trainer);
    const draft: NotesDraft = {
      original: structuredClone(trainer),
      sheet: { ...trainer, notes: "Private unsaved journal" },
      saving: false,
      error: "",
    };
    const store = createNotesDraftStore();
    store.set(key, draft);
    expect(store.get(notesDraftKey("campaign-b", trainer))).toBeUndefined();
    expect(store.get(notesDraftKey(null, trainer))).toBeUndefined();
    expect(
      store.get(notesDraftKey("campaign-a", { ...trainer, id: "other" })),
    ).toBeUndefined();
    expect(
      store.get(notesDraftKey("campaign-a", { ...trainer, owner_id: "other" })),
    ).toBeUndefined();
    expect(createNotesDraftStore().get(key)).toBeUndefined();
    trainer.revision = 4;
    expect(store.get(key)?.original.revision).toBe(3);
    expect(store.get(key)?.sheet.notes).toBe("Private unsaved journal");
  });

  it("settles a pending old-character request without removing another character's draft", () => {
    const trainer = newSheet("owner", "trainer");
    const first = notesDraftKey("campaign", trainer);
    const second = notesDraftKey("campaign", { ...trainer, id: "second" });
    const store = createNotesDraftStore();
    const draft: NotesDraft = {
      original: trainer,
      sheet: trainer,
      saving: true,
      error: "",
    };
    store.set(first, draft);
    store.set(second, {
      ...draft,
      saving: false,
      sheet: { ...trainer, notes: "Second journal" },
    });
    expect(store.get(first)?.saving).toBe(true);
    store.set(first, undefined);
    expect(store.get(first)).toBeUndefined();
    expect(store.get(second)?.sheet.notes).toBe("Second journal");
    expect(store.hasDrafts()).toBe(true);
    store.set(second, undefined);
    expect(store.hasDrafts()).toBe(false);
  });
});
