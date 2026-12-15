export type NoteLink = { kind: string; id: string; label: string };
export type NoteContent = {
  text: string;
  pinned: boolean;
  tags: string;
  session: string;
  place?: string;
  links?: NoteLink[];
};
export function readNote(body: string): NoteContent {
  try {
    const value: unknown = JSON.parse(body);
    if (
      typeof value === "object" &&
      value !== null &&
      "version" in value &&
      value.version === 1 &&
      "text" in value &&
      typeof value.text === "string"
    ) {
      const v = value as Record<string, unknown>;
      return {
        text: value.text,
        pinned: v.pinned === true,
        tags: typeof v.tags === "string" ? v.tags : "",
        session: typeof v.session === "string" ? v.session : "",
        ...(typeof v.place === "string" && v.place ? { place: v.place } : {}),
        ...(Array.isArray(v.links)
          ? {
              links: v.links.filter(
                (link): link is NoteLink =>
                  typeof link === "object" &&
                  link !== null &&
                  [
                    "sheet",
                    "npc",
                    "enemy",
                    "encounter",
                    "note",
                    "handout",
                  ].includes(link.kind) &&
                  typeof link.id === "string" &&
                  typeof link.label === "string",
              ),
            }
          : {}),
      };
    }
  } catch {
    /* Older notes are plain text. */
  }
  return { text: body, pinned: false, tags: "", session: "" };
}
export function writeNote(note: NoteContent): string {
  return JSON.stringify({ version: 1, ...note });
}
