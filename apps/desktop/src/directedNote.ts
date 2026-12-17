export type DirectedNote = { version: 1; recipient_id: string; text: string };

export function readDirectedNote(body: string): DirectedNote {
  try {
    const value = JSON.parse(body);
    if (
      value?.version === 1 &&
      typeof value.recipient_id === "string" &&
      typeof value.text === "string"
    )
      return value;
  } catch {
    /* Invalid records remain visibly empty. */
  }
  return { version: 1, recipient_id: "", text: "" };
}
export function writeDirectedNote(note: DirectedNote): string {
  return JSON.stringify({
    version: 1,
    recipient_id: note.recipient_id,
    text: note.text,
  });
}
