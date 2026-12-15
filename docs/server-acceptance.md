# Server and client acceptance (batches 3 to 5)

Automated tests cover the server, the room client and the screens' logic
over loopback, including the end-to-end test
`batch_3_acceptance_server_admin_and_clients_end_to_end` in
`apps/server/src/service_tests.rs`: invitation, GM appointment and role
checks, per-player privacy, pairing, live revocation, administration
through the admin socket, and a restart; and
`batch_4_acceptance_characters_live_on_the_server`: characters created on
the server, a tampered local cache changing nothing, awards and a retried
distribution, moving a character in, the battle lock, restart with
history, and the read-only cache offline; and
`batch_5_acceptance_several_desktop_clients`: a GM, two players and a
paired phone on separate installs seeing the same revisions, simultaneous
commands (one accepted, the other refused as stale and retried),
per-player privacy, one device per player, reconnecting through a
restart, read-only saved copies while the server is down, and a removal
deleting only that player's copy. They do not build the applications,
run the native desktop app, or cross a real network.

This checklist covers that remainder. Record each result with the date,
the commit, the machines and anything unexpected. A step not run is "not
run", never "pass".

## Setup

- A Linux machine for the server, and two computers with the desktop app
  (A and B); a third (C) for step 10. For step 7, a build from before the
  client-only change; for step 10.4, an app or server built from another
  commit with a different catalog, engine or protocol.
- One checkout of the commit under test, with `npm run catalog` run.

## 1. Builds

1. `npm run build:server`: `release/server/` holds `pokeverse-server` and
   `catalog.db`. The build compiles no Tauri or frontend code.
2. `npm run build:client` (Windows) and/or `npm run build:client:linux`:
   the installer or packages appear under `target/release/bundle/`, and the
   installed app starts.
3. The server's startup log shows the catalog hash and rules engine. An
   app built from the same commit joins; one built with a different
   catalog or engine is refused: the app names what differs and says to
   update.

## 2. Server on the machine

1. Install as in [the server guide](server.md) (systemd unit or by hand),
   then `create-campaign "Acceptance"` and start it.
2. `ls -l <data-dir>/admin.sock` shows `srw-------` owned by the server's
   user. As that user, `list-campaigns` works **while the server runs**; as
   another user it is refused.
3. Stop the server: the socket is gone and `list-campaigns` still works.

## 3. Local network

1. Run the server with `--listen 0.0.0.0:39231` and allow the port through
   its firewall.
2. On A and B: Room → **Join with an invitation** with
   `ws://SERVER-IP:39231/room` and the token. Both connect; the campaign
   then appears under **My servers** and opens with **Open**, without the
   token.
3. On the server: `assign-gm <CAMPAIGN> <A's player ID>` (IDs and display
   names are in `list-campaigns`). A's toolbar shows GM at once, without
   reconnecting.

## 4. Internet

1. Behind nginx with a Let's Encrypt certificate, join from A with
   `wss://your-domain/room`.
2. A plain `ws://` address for a public host is refused by the app before
   connecting.
3. A self-signed certificate is refused.
4. Behind Cloudflare Tunnel (see [the server guide](server.md)): the app
   built with its default server joins with only the token; the server
   log's `player connected` lines show the players' public addresses, not
   `127.0.0.1`.

## 5. Accounts and devices (desktop)

1. On A: set a display name in **Account & devices**; `list-accounts` shows
   it.
2. On A: **Create pairing code**; on B: **Pair this device** with it. B's
   server card shows the paired note; opening the campaign on B shows A's
   roles and A's characters.
3. On A: sign out B's device while B is in the campaign. B shows "This
   device was signed out…" at once with **Leave room**, the toolbar says
   "Signed out", and B stops reconnecting.
4. `recovery-code <A's player ID>` on the server; redeem it on B; B plays as
   A again.
5. **Forget this server** on B: the card disappears; A's device list still
   shows B until signed out.

## 6. Administration while players are connected

1. `rotate-token`: a new install cannot join with the old token; A and B
   keep reconnecting.
2. `remove-member` for B while B is connected: B shows "You are no longer a
   member…" at once with **Leave room**, the toolbar says "Removed", B
   stops reconnecting, and B's saved copy of the campaign is gone.
3. `backup` while running writes a backup under `<data-dir>/backups/`.
4. `admin-log` lists each action with actor `server-cli`.

## 7. Moving a desktop-hosted campaign

1. With the older build, host a campaign on A with some history.
2. With the new build on A: Room → **Move a campaign to a server** →
   **Export campaign**.
3. On the server: `import-campaign <FILE>` (running or stopped).
4. A joins with the new token from the same install: A is still GM and the
   history (revision) is intact.

## 8. Restart and recovery

1. Restart the server during a session: A and B show "Reconnecting
   (attempt …, next try in … s)", counting down, then reconnect by
   themselves; no accepted action is lost or applied twice.
2. Restore a backup as described in [Backups](server.md#backups) on a copy
   of the data directory; the server starts with the restored state.

## 9. Characters on the server (batch 4)

1. On A (a player) with the campaign open: create a trainer and a Pokémon
   in Library. B (the GM) sees them at once, without reopening anything.
2. On A: an operation that needs the GM (an inventory change) shows **Ask
   the GM**; B accepts it in Room and A's sheet changes at once. B uses
   **Adjust a character** to heal A's Pokémon; it applies at once.
3. B awards Training Points to A's trainer; A distributes some with the
   **Training Point pool**.
4. With a build from before batch 4, create a character on A's computer
   and bring another into the campaign; then update A. In **Characters on
   this computer**: **Finish moving** brings the second one's last local
   change; **Ask the GM to move** sends the first, and B accepts it.
5. History page on A: the trainer's entries say what changed, who made the
   change and when; **Load more** pages back. In a campaign with more than
   100 events, the battle log's **Load older events** reads older ones.
6. Stop the server: A and B show the reconnecting banner, read-only, with
   the revision shown and when the view was last updated; every change is
   disabled. Room → **View a
   saved campaign offline** opens it read-only. Start the server: both
   reconnect by themselves.
7. On the server machine, after updating from a pre-batch-4 data
   directory: `campaigns-pre-split-*.db` and/or `campaigns-pre-battles-*.db`
   copies appear once, and the campaigns open unchanged.

## 10. Desktop clients and offline views (batch 5)

1. With an app built with the default server (`VITE_DEFAULT_SERVER`):
   **Join with an invitation** names the server and asks only for the
   token. **Other server…** takes another address and **Use …** returns
   to the built-in one.
2. A, B and C open the campaign (one as GM). While playing, each makes a
   change in turn: the others see it at once, and the History page shows
   the same latest entry on all three.
3. Stop the server: every machine shows "Reconnecting (attempt …, next try
   in … s)" counting down, and the toolbar says "Reconnecting…". Start it:
   **Try now** reconnects at once; a machine left alone reconnects by
   itself at its next attempt.
4. Replace the server with the incompatible build (or open the app built
   differently): the banner says what differs ("protocol", "catalog" or
   "rules engine") and to update; the toolbar says "Update needed"; the
   server log shows no further attempts from that machine. With the
   matching server back, **Try now** reconnects.
5. On B, pair to A's account and open the campaign while A is in it: B is
   refused ("Room full or player already connected"). After A leaves, B
   opens it and shows A's characters.
6. Room → **View a saved campaign offline** on each machine with the
   server stopped: each shows its own last view, read-only, with when it
   was last updated; private details of other players' characters are
   not there.
7. **Delete saved copy** removes one campaign from the list; **Forget this
   server** removes all of that server's copies.

## Results

| Date | Commit | Machines | Steps | Result | Notes |
| ---- | ------ | -------- | ----- | ------ | ----- |
|      |        |          |       |        |       |
