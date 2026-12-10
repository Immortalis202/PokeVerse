# Server and client acceptance (batch 3)

Automated tests cover the server, the room client and the screens' logic
over loopback, including the end-to-end test
`batch_3_acceptance_server_admin_and_clients_end_to_end` in
`apps/server/src/service_tests.rs`: invitation, GM appointment and role
checks, per-player privacy, pairing, live revocation, administration
through the admin socket, and a restart. They do not build the
applications, run the native desktop app, or cross a real network.

This checklist covers that remainder. Record each result with the date,
the commit, the machines and anything unexpected. A step not run is "not
run", never "pass".

## Setup

- A Linux machine for the server, and two computers with the desktop app
  (A and B). For step 7, a build from before the client-only change.
- One checkout of the commit under test, with `npm run catalog` run.

## 1. Builds

1. `npm run build:server`: `release/server/` holds `pokeverse-server` and
   `catalog.db`. The build compiles no Tauri or frontend code.
2. `npm run build:client` (Windows) and/or `npm run build:client:linux`:
   the installer or packages appear under `target/release/bundle/`, and the
   installed app starts.
3. The server's startup log shows the catalog hash and rules engine. An
   app built from the same commit joins; one built with a different
   catalog or engine is refused with a `version` error.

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

## 5. Accounts and devices (desktop)

1. On A: set a display name in **Account & devices**; `list-accounts` shows
   it.
2. On A: **Create pairing code**; on B: **Pair this device** with it. B's
   server card shows the paired note; opening the campaign on B shows A's
   roles, and "Bring your sheets" is replaced by the explanation.
3. On A: sign out B's device while B is in the campaign. B shows "This
   device was signed out…" at once and stops reconnecting.
4. `recovery-code <A's player ID>` on the server; redeem it on B; B plays as
   A again.
5. **Forget this server** on B: the card disappears; A's device list still
   shows B until signed out.

## 6. Administration while players are connected

1. `rotate-token`: a new install cannot join with the old token; A and B
   keep reconnecting.
2. `remove-member` for B while B is connected: B shows "You are no longer a
   member…" at once and stops reconnecting.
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

1. Restart the server during a session: A and B show the server as
   unavailable, then reconnect by themselves; no accepted action is lost
   or applied twice.
2. Restore a backup as described in [Backups](server.md#backups) on a copy
   of the data directory; the server starts with the restored state.

## Results

| Date | Commit | Machines | Steps | Result | Notes |
| ---- | ------ | -------- | ----- | ------ | ----- |
|      |        |          |       |        |       |
