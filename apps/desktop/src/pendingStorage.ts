import type { Command } from "./bindings/Command";

export function readPending(storage: Storage, cid: string): Command | null {
  const raw = storage.getItem(`pending:${cid}`);
  if (raw === null) return null;
  const value: unknown = JSON.parse(raw);
  const command = value as Command | null;
  if (
    !command ||
    typeof command !== "object" ||
    typeof command.id !== "string" ||
    !command.id ||
    !Number.isSafeInteger(command.expected_revision) ||
    command.expected_revision < 0 ||
    !command.action ||
    typeof command.action !== "object" ||
    typeof command.action.type !== "string" ||
    !command.action.type
  )
    throw new Error("The retained action is corrupt.");
  // Prepared battles have never been retained across app restarts.
  if (command.action.type === "start_prepared_battle") {
    storage.removeItem(`pending:${cid}`);
    return null;
  }
  return command;
}

export function writePending(
  storage: Storage,
  cid: string,
  command: Command | null,
) {
  if (command && command.action.type !== "start_prepared_battle")
    storage.setItem(`pending:${cid}`, JSON.stringify(command));
  else storage.removeItem(`pending:${cid}`);
}
