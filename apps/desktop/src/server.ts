/** The server this build connects to unless the player picks another
 * (build setting `VITE_DEFAULT_SERVER`, in `apps/desktop/.env`). Empty when
 * a build sets none: then every form asks for an address. */
export const defaultServer: string = (
  import.meta.env.VITE_DEFAULT_SERVER ?? ""
).trim();

/** A server address as people read it: its host, without the scheme and
 * the `/room` path. */
export function serverName(address: string): string {
  return address.replace(/^wss?:\/\//, "").replace(/\/room$/, "");
}
