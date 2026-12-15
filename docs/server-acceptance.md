# Server and client acceptance (batches 3 to 7)

Automated tests cover the server, the room client and the screens' logic
over loopback, including the end-to-end test
`batch_3_acceptance_server_admin_and_clients_end_to_end` in
`apps/server/src/service_tests.rs`: invitation, GM appointment and role
checks, per-player privacy, pairing, live revocation, administration
through the admin socket, and a restart; and
`batch_4_acceptance_characters_live_on_the_server`: characters created on
the server, a tampered local cache changing nothing, awards and a retried
distribution, a second player's character, the battle lock, restart with
history, and the read-only cache offline; and
`batch_5_acceptance_several_desktop_clients`: a GM, two players and a
paired phone on separate installs seeing the same revisions, simultaneous
commands (one accepted, the other refused as stale and retried),
per-player privacy, one device per player, reconnecting through a
restart, read-only saved copies while the server is down, and a removal
deleting only that player's copy; and
`batch_7_acceptance_complete_workflow`: a stale proposal, a dropped
acknowledgement, a role change while everyone is connected, battle
rollback seen by every client, private views on fresh connections, and a
backup restored during a session with saved copies following it back.
They do not build the applications, run the native desktop app, or cross
a real network.

This checklist covers that remainder. Record each result with the date,
the commit, the machines and anything unexpected. A step not run is "not
run", never "pass".

## Setup

- A Linux machine for the server, and two computers with the desktop app
  (A and B); a third (C) for step 10. For step 10.4, an app or server
  built from another commit with a different catalog, engine or protocol.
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

## 7. Fresh data

1. A new server data directory and a new app install hold only
   `library.db` and `campaigns.db` (plus SQLite's `-wal`/`-shm` files): no
   `*-pre-*.db` copies.
2. Starting the server on a data directory from before accounts (batch 3),
   or the app with a `library.db` from before batch 5, is refused with a
   message naming what to delete or replace.

## 8. Restart and recovery

1. Restart the server during a session: A and B show "Reconnecting
   (attempt …, next try in … s)", counting down, then reconnect by
   themselves; no accepted action is lost or applied twice.
2. Restore a backup with `restore-backup` as described in
   [Backups](server.md#backups), on a copy of the data directory: it is
   refused while the server runs, and the server then starts with the
   restored state. `admin-log` shows the restore.

## 9. Characters on the server (batch 4)

1. On A (a player) with the campaign open: create a trainer and a Pokémon
   in Library. B (the GM) sees them at once, without reopening anything.
2. On A: an operation that needs the GM (an inventory change) shows **Ask
   the GM**; B accepts it in Room and A's sheet changes at once. B uses
   **Adjust a character** to heal A's Pokémon; it applies at once.
3. B awards Training Points to A's trainer; A distributes some with the
   **Training Point pool**.
4. History page on A: the trainer's entries say what changed, who made the
   change and when; **Load more** pages back. In a campaign with more than
   100 events, the battle log's **Load older events** reads older ones.
5. Stop the server: A and B show the reconnecting banner, read-only, with
   the revision shown and when the view was last updated; every change is
   disabled. Room → **View a
   saved campaign offline** opens it read-only. Start the server: both
   reconnect by themselves.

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

## 11. Complete workflow (batch 7)

With a GM on A and players on B and C, during one session:

1. A player asks the GM for a change (for example points), then edits
   that character before the GM decides: the GM's acceptance is refused
   ("Character revision changed"); asked again, it is accepted.
2. Pull B's network cable (or turn off its Wi-Fi) right after B sends a
   change, before it is confirmed. Reconnect: B's retained action shows
   **Retry original action**; retrying it does not apply it twice (the
   GM's History shows it once).
3. `assign-gm` another player while everyone is connected: the GM badges
   and GM-only controls move at once, and the former GM no longer sees
   other players' private details.
4. In a battle, a player acts and the GM rolls the step back: every
   machine shows the rolled-back battle. Ending the battle is final.
5. `backup`, make a few more changes, stop the server, `restore-backup`
   it and start the server: every machine reconnects to the backup's
   state, and **View a saved campaign offline** shows that state too.

## Results

Record where each run happened in **Network**: loopback (one machine),
LAN, private VPN (for example Tailscale), or internet (Cloudflare Tunnel
or nginx). Automated loopback tests are not results here.

| Date | Commit | Network | Machines | Steps | Result | Notes |
| ---- | ------ | ------- | -------- | ----- | ------ | ----- |
|      |        |         |          |       |        |       |
