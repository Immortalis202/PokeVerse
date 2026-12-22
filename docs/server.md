# Headless server

`pokeverse-server` hosts any number of campaigns on one port with no
desktop window. Players connect from the desktop app with **Join room**,
using the server address and a campaign's join token. The server keeps
running when the GM closes their app.

The server speaks plain WebSocket and listens on loopback by default. For
internet access, put a TLS reverse proxy in front of it; players then join
with `wss://your-domain/room`. The desktop app refuses plain `ws://` for
anything except local-network addresses. See
[Internet deployment](#internet-deployment-nginx--lets-encrypt).

The [authoritative server migration](AUTHORITATIVE-SERVER-MIGRATION.md)
delivers the standalone server, device accounts, server-local administration
and campaign-owned characters, progression, inventories and history. The
desktop app is a client; official changes require the server. Google sign-in
and remote administration remain deferred; see [Current limits](#current-limits).

## Build and run

```sh
npm run build:server
# release/server/pokeverse-server and release/server/catalog.db
```

`build:server` generates the catalog, builds only the server (no desktop
app, Tauri or frontend) and collects the binary with the catalog it needs
in `release/server/`; copy that folder to the server machine. Without Node,
`cargo build --release -p pokeverse-server` builds just the binary
(`target/release/pokeverse-server`), and the catalog comes from a checkout
where `npm run catalog` ran (`resources/catalog.db`). The server needs the
same catalog the desktop app bundles. Players
must use the same **protocol, catalog and rules engine** as the server,
otherwise the handshake is refused with a `version` error. Their application
version may differ; the server logs it on every connection.

```sh
export POKEVERSE_DATA_DIR=/var/lib/pokeverse
export POKEVERSE_CATALOG=/opt/pokeverse/catalog.db
pokeverse-server create-campaign "Official"
pokeverse-server create-campaign "Testing"
pokeverse-server list-campaigns
pokeverse-server serve --trusted-proxy 127.0.0.1
```

| Option                          | Environment                 | Default           |
| ------------------------------- | --------------------------- | ----------------- |
| `--data-dir <DIR>`              | `POKEVERSE_DATA_DIR`        | `pokeverse-data`  |
| `--catalog <FILE>`              | `POKEVERSE_CATALOG`         | `catalog.db`      |
| `--listen <ADDR:PORT>`          | `POKEVERSE_LISTEN`          | `127.0.0.1:39231` |
| `--trusted-proxy <IP>`          | `POKEVERSE_TRUSTED_PROXIES` | none              |
| `--backup-interval-minutes <N>` | none                        | `360` (0 = off)   |
| `--keep-backups <N>`            | none                        | `28`              |

Logging uses `RUST_LOG` (default `info`). Startup logs each hosted campaign,
the listen address, trusted proxies, catalog hash and engine. The server
also logs every connection and refusal with the client address, and every
accepted command (campaign, revision, actor, command ID). Ctrl-C or SIGTERM
disconnects players, stops the listener and releases the data directory.
Accepted commands are already committed to SQLite before players receive an
acknowledgement, so a shutdown loses no accepted command.

## Internet deployment (nginx + Let's Encrypt)

The intended setup is a home server reached through a domain name and
dynamic DNS. nginx terminates TLS with a Let's Encrypt certificate and
forwards `/room` to `pokeverse-server` on loopback.

```text
player ──wss://pokeverse.example.com/room──▶ router :443 ──▶ nginx (TLS)
                                                    └─▶ http://127.0.0.1:39231/room
```

1. **DNS.** Point `pokeverse.example.com` at your home address and keep it
   updated with your dynamic DNS client (`ddclient`, your registrar's
   updater or the router's built-in DDNS).
2. **Router.** Forward TCP 443 to the nginx machine. Forward TCP 80 only if
   you use HTTP-01 certificate renewal. **Never forward 39231.**
3. **Certificate.** `certbot --nginx -d pokeverse.example.com` (HTTP-01 needs
   port 80 reachable). If your ISP blocks port 80, use a DNS-01 plugin for
   your registrar instead. certbot's timer renews the certificate.
4. **nginx site:**

   ```nginx
   map $http_upgrade $connection_upgrade {
       default upgrade;
       ''      close;
   }

   server {
       listen 443 ssl;
       server_name pokeverse.example.com;
       ssl_certificate     /etc/letsencrypt/live/pokeverse.example.com/fullchain.pem;
       ssl_certificate_key /etc/letsencrypt/live/pokeverse.example.com/privkey.pem;

       location = /room {
           proxy_pass http://127.0.0.1:39231;
           proxy_http_version 1.1;
           proxy_set_header Upgrade $http_upgrade;
           proxy_set_header Connection $connection_upgrade;
           proxy_set_header Host $host;
           # Overwrite rather than append: clients cannot inject addresses.
           proxy_set_header X-Forwarded-For $remote_addr;
           proxy_read_timeout 120s;
           proxy_send_timeout 120s;
       }

       # Tabletop images. nginx accepts 1 MB bodies by default; the server
       # takes uploads up to 25 MB.
       location /assets/ {
           proxy_pass http://127.0.0.1:39231;
           proxy_set_header Host $host;
           proxy_set_header X-Forwarded-For $remote_addr;
           client_max_body_size 26m;
       }

       location / {
           return 404;
       }
   }
   ```

   The server pings every 20 seconds, so a 120-second proxy timeout never
   cuts off an idle player. Without the `/assets/` block the tabletop
   cannot load or upload images.

5. **Run the server** with `--trusted-proxy 127.0.0.1` so that limits and
   logs use the real client address from `X-Forwarded-For`. If nginx runs
   on another machine, listen on this machine's LAN address, trust the nginx
   machine's IP, and firewall port 39231 so only that IP can reach it.
6. **Players** join with `wss://pokeverse.example.com/room` and the
   campaign's join token. The app checks the certificate against the public
   Web PKI roots, so a self-signed certificate is refused.

Example systemd unit (`/etc/systemd/system/pokeverse.service`):

```ini
[Unit]
Description=PokeVerse server
After=network-online.target
Wants=network-online.target

[Service]
User=pokeverse
Environment=POKEVERSE_DATA_DIR=/var/lib/pokeverse
Environment=POKEVERSE_CATALOG=/opt/pokeverse/catalog.db
Environment=POKEVERSE_LISTEN=127.0.0.1:39231
Environment=POKEVERSE_TRUSTED_PROXIES=127.0.0.1
ExecStart=/opt/pokeverse/pokeverse-server serve
Restart=on-failure
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
ReadWritePaths=/var/lib/pokeverse

[Install]
WantedBy=multi-user.target
```

To run administration commands, use the same user and environment; the
server keeps running:
`sudo -u pokeverse env POKEVERSE_DATA_DIR=/var/lib/pokeverse POKEVERSE_CATALOG=/opt/pokeverse/catalog.db /opt/pokeverse/pokeverse-server list-campaigns`.
See [Administration](#administration).

## Internet deployment (Cloudflare Tunnel)

An alternative to nginx: `cloudflared` opens an outbound tunnel to
Cloudflare, which serves `wss://pokeverse.immortalis.com/room` with its own
certificate. No router port forwarding, certificate or dynamic DNS is
needed, and the server listens only on the machine itself.

```text
player ──wss://pokeverse.immortalis.com/room──▶ Cloudflare ──tunnel──▶ cloudflared
                                                            └─▶ http://127.0.0.1:39231/room
```

1. **Tunnel.** With the domain on Cloudflare: `cloudflared tunnel login`,
   `cloudflared tunnel create pokeverse`, then
   `cloudflared tunnel route dns pokeverse pokeverse.immortalis.com`.
   Commands can differ between `cloudflared` versions; Cloudflare's tunnel
   documentation is the reference.
2. **Route** the hostname to the server in `/etc/cloudflared/config.yml`,
   and run `cloudflared` as a service (`cloudflared service install`):

   ```yaml
   tunnel: <TUNNEL-ID>
   credentials-file: /etc/cloudflared/<TUNNEL-ID>.json
   ingress:
     - hostname: pokeverse.immortalis.com
       service: http://127.0.0.1:39231
     - service: http_status:404
   ```

3. **Server.** Keep it on loopback and tell it where clients' addresses
   come from, so that the per-address limits (failed sign-ins, connections,
   commands) apply to each player rather than to the tunnel:

   ```sh
   pokeverse-server --listen 127.0.0.1:39231 \
     --trusted-proxy 127.0.0.1 --client-ip-header CF-Connecting-IP
   ```

   (or `POKEVERSE_TRUSTED_PROXIES=127.0.0.1` and
   `POKEVERSE_CLIENT_IP_HEADER=CF-Connecting-IP` in the systemd unit). If
   `cloudflared` reaches the server over IPv6, trust `::1` as well.

4. **Check** after the first players join: the server log's
   `player connected` lines must show their public addresses, not
   `127.0.0.1`. If they show `127.0.0.1`, the limits would treat every
   player as one, and one player's mistakes could lock everyone out: fix
   the two options above before inviting anyone else.
5. **WebSockets** are on by default in Cloudflare (Network settings). The
   app's 20-second heartbeat keeps connections well inside Cloudflare's
   idle timeout of about 100 seconds.
6. **Tabletop images** (`/assets/…`) go through the same tunnel with no
   change. Their URLs carry no file extension and responses are marked
   `Cache-Control: private`, so Cloudflare does not cache them: every
   download is checked against the player's sign-in. Uploads (at most
   25 MB) are within Cloudflare's request size limit.

The desktop app is built with this server as its own
(`VITE_DEFAULT_SERVER` in `apps/desktop/.env`), so players only enter a
campaign's join token, or a pairing code. Give players only this address,
and use it at home too: the app keeps sign-ins and saved campaigns per
address, so the same server under a local IP counts as another server.

## Campaign setup

1. `create-campaign <NAME>` prints the campaign ID and join token. The
   campaign is hosted by the server's own identity, never by a player.
2. Each player, including the future GM, joins once from the desktop app
   with the server address and that token.
3. Run `list-campaigns` to see the members' player IDs (and display
   names), then `assign-gm <CAMPAIGN> <PLAYER>`. The appointment is stored
   as an ordinary host command in campaign history, and connected players
   see it at once.

Each campaign keeps its own tokens, members, GM and history. Joining one
campaign gives no access to another.

## Administration

Administration happens on the server machine only: the app has no admin
screens, and the server refuses administration requests from player
connections. Every command except `serve` works whether or not the server
is running:

- **Server running:** the command goes through the server's admin socket,
  `<data-dir>/admin.sock`, and takes effect at once. New campaigns are
  hosted immediately, a rotated token stops admitting new
  players, connected players see a new GM, and removed members and revoked
  devices are disconnected. Only the server's own user can open the socket
  (permissions 0600), so run commands as that user (`sudo -u pokeverse …`).
  The administration log records the actor as `server-cli`.
- **Server stopped:** the command takes the data directory's lock and runs
  the same logic in-process.
- On Windows there is no admin socket, so commands need the server stopped
  there; while it runs they are refused with `locked`.

## Managing access

A join token works like an invitation link: whoever has it can enroll as a
new player until the campaign reaches 32 members.

- **Token leaked or the group is complete:** run `rotate-token <CAMPAIGN>`.
  Existing members keep reconnecting with the token they already saved, but
  nobody new can enroll with it. New players need the new token. `list-campaigns` shows how many retired
  tokens remain members-only.
- **Removing a player:** run `remove-member <CAMPAIGN> <PLAYER>`. That ends
  their membership; their characters stay in the campaign. Run
  `rotate-token` as well if they still know the current token, otherwise
  they could join again with it. (Their app stops reconnecting on its own
  when it is told it was removed.) Appoint another GM before
  removing the current GM.

Built-in limits, per listener:

| Limit                               | Value                             |
| ----------------------------------- | --------------------------------- |
| Time to complete a handshake        | 5 s                               |
| Handshakes in progress              | 64                                |
| Open connections per client address | 24                                |
| Failed handshakes before a lockout  | 10 per address, locked for 10 min |
| Simultaneous players per campaign   | 8                                 |
| Members per campaign                | 32                                |
| Commands per connection             | bursts of 20, then 5 per second   |
| Message size                        | 512 KiB                           |

A failed handshake means a wrong token, a wrong or missing credential, a
malformed message or a timeout. Version mismatches and full rooms are not
counted, so an outdated app cannot lock out a household. A refused
connection receives HTTP 429. A command over the rate limit is refused with
`rate_limited` and **not** applied; retry the same command ID.

## Accounts and administrators

The server keeps an account for every player who has joined one of its
campaigns, together with the devices that prove they are that player. An
account's ID is the player ID shown in `list-campaigns`.

- **One sign-in per device.** The first time an install joins a campaign on
  the server, it becomes a device of a new account. Its saved credential
  then signs in to every campaign of that account. Joining another campaign
  still needs that campaign's token (the invitation), but adds no device.
- **More devices by pairing.** A signed-in device creates a pairing code
  (`XXXX-XXXX`, valid for ten minutes, single use). Redeeming it on another
  install adds that install to the same account and player. Creating a new
  code cancels the previous one. In the app: Room page, the server's card,
  Account & devices to create a code; Pair this device to enter it.
- **Signing out a device.** A player can revoke their own devices except
  the last one. A revoked device is disconnected at once and cannot sign in
  again; pair it again to restore it. For a lost device, an administrator
  can run `revoke-device <DEVICE>` (device IDs are in `list-accounts`).
- **Display names.** Players can set a name for their account from the
  app (up to 40 characters). `list-campaigns` and `list-accounts` show it
  next to the player ID.
- **No identity without its device.** A join token admits a new player
  only. Someone who knows an existing player's ID but not their device
  credential cannot join as them.

A **recovery code** is a pairing code that an administrator issues for a
player who lost every device. It lasts 24 hours.

Account commands (see [Administration](#administration)):

- `list-accounts` shows each account with its campaigns, its devices (with
  last-seen or revoked times) and whether it is a server admin.
- `revoke-device <DEVICE>` signs out any device, including an account's
  last one.
- `recovery-code <PLAYER>` prints a 24-hour pairing code for the player's
  new device.
- `grant-admin <PLAYER>` and `revoke-admin <PLAYER>` record server
  administrators. The player must have joined at least once. The role
  grants nothing remotely; it is kept for server-local tooling.
- `admin-log` shows the latest 50 administration entries. Every
  `create-campaign`, `assign-gm`, `rotate-token`,
  `remove-member`, `grant-admin`, `revoke-admin`, `revoke-device` and
  `recovery-code` is recorded with time, actor, target and details. The actor is `server-cli`.
  Device pairings and revocations made by players are recorded too, with
  the player as the actor.

Server schema upgrades and compatibility checks are described in
[schema migrations](schema-migrations.md). Preserve the matching databases and
backups before upgrading.

## Backups

The server writes a backup every `--backup-interval-minutes` to
`<data-dir>/backups/<id>/` (both databases and referenced tabletop images). It keeps the
newest `--keep-backups` and deletes older generated backups. Other folders
in `backups/` are never deleted. `backup` writes one immediately. Copy the
backups off the machine regularly (for example with `restic` or `rsync`):
they sit on the same disk as the live data.

To restore, stop the server and run `restore-backup <ID>`, where the ID
is the backup's folder name under `<data-dir>/backups/` (`backup` prints
its path):

```sh
sudo systemctl stop pokeverse
sudo -u pokeverse pokeverse-server restore-backup 903d59e9-52fa-4478-99cb-0c9b9e3aa2be
sudo systemctl start pokeverse
```

It refuses to run while the server does, and refuses a backup that is not
this server's (another identity), is damaged, or was written at another
schema. It first writes a safety backup of the current state, then
replaces both databases and records the restore in `admin-log`. Players
reconnect by themselves to the restored state, and their saved offline
copies go back with it. Anything accepted after the backup is lost: a
player who resends such a command applies it again.

To restore a backup copied back from another machine, put its folder
under `<data-dir>/backups/` first; its folder name is the ID.

For a new host, stop the old server after the final backup and copy the complete
backup folder to the new machine. Install a compatible server and catalog, then run:

```sh
pokeverse-server import-backup /path/to/backup --data-dir /path/to/new-data --catalog /path/to/catalog.db
```

The destination must not exist; its parent must exist. Import validates and stages
both databases and referenced tabletop images, preserving the server identity,
campaigns, accounts and device credentials. Start the new server using that data
directory and update its address or DNS. Do not run both hosts against the same
campaigns. Same-server `restore-backup` still requires a matching identity.

New backups include referenced images and a versioned database integrity manifest. Older backups may rely on the original
`assets/` directory: keep them under the original data directory's `backups/`
with its assets available when importing, or use a newer complete backup.
Missing or corrupt images cause import to fail. Keep off-machine copies; backup
retention deletes old generated backups. Allow disk space for the source, staged
copy, and retained backups. See [schema upgrades](schema-migrations.md) and
[server packaging](server-packaging.md).

## Operations

**Updating the server.**

1. `backup`, and copy it off the machine.
2. Stop the server, replace `pokeverse-server` and `catalog.db` with the
   new build's, and start it.
3. If the release changed the protocol, the catalog or the rules engine,
   every player must install the matching app: until then their app says
   "Update needed" and names what differs, and stops retrying. **Try
   now** reconnects once they have updated. Releases that change only the
   app or only the server's administration need no coordinated update.
4. A data directory from an earlier development build is refused at
   start ("written by an earlier development build"): start with a new
   data directory. A newer server's data directory is refused by an older
   server; restore a backup made before the update to go back.

**When something goes wrong.**

| Situation                               | What to do                                                                                                                                                                                  |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A player lost every device              | `recovery-code <PLAYER>`, redeemed on the new device like a pairing code.                                                                                                                   |
| A device was lost or stolen             | `revoke-device <DEVICE>` (from `list-accounts`), or the player signs it out from another device. Its saved copies are deleted when it next connects.                                        |
| A join token leaked                     | `rotate-token <CAMPAIGN>`: members keep reconnecting; share the new token with new players only.                                                                                            |
| Someone must leave a campaign           | `remove-member <CAMPAIGN> <PLAYER>`, and `rotate-token` if they still know the token.                                                                                                       |
| Accepted changes must be undone         | Battle steps: the GM's rollback in the app. Anything else: `restore-backup` to a backup from before (later changes are lost).                                                               |
| A player cannot connect                 | Look for their address in `room handshake refused` or `connection refused` lines (below).                                                                                                   |
| The disk fills up                       | Lower `--keep-backups`, copy older backups off the machine, and check the log's size (journald rotates it).                                                                                 |
| The server must move to another machine | `backup`, copy the complete backup to the new machine, then use `import-backup` with a new data directory. |

**Reading the log** (`journalctl -u pokeverse`):

- `player connected` / `player disconnected`: campaign, player, device,
  client address and app build.
- `command accepted`: campaign, revision, actor and command ID; every
  change to a campaign appears here.
- `room handshake refused` with a code: `version` (app and server
  differ), `authentication` (wrong token or credential), `format` or
  `timeout` (these three count towards the address lockout), `revoked`, `not_member`, `room_full`
  (the player is already connected from another device, or still from a
  dropped connection the server has not noticed yet).
- `connection refused` (`rate_limited`): the address is locked out after
  too many failed handshakes, or has too many connections open.
- `backup written`, `administration`, `device paired`, `device revoked`,
  `recovery code issued`: administration and account changes, also in
  `admin-log`.

## Acceptance

Before relying on a release, run the manual
[server and client acceptance](server-acceptance.md) checklist: builds,
installation, local-network and internet joins, devices, live
administration, recovery, and several desktop clients with their
connection states and offline views. Automated tests, including one
acceptance test per batch, cover the rest over loopback.

## Current limits

- Players and the server must share the protocol number, catalog and
  rules engine. The application version may differ, so interface-only
  updates need no coordinated upgrade. Releases that change rules or the
  protocol still require everyone to update together. A mismatched app is
  told which of the three differs, stops retrying and shows "Update
  needed" until its user presses **Try now**.
- Administration is command-line only on the server machine; a TUI can use
  the same admin socket later. On Windows it needs the server stopped.
  Google sign-in is deferred.
- An install paired to another account plays as that account in the
  server's campaigns.
- An install remembers its sign-in per server address. Joining the same
  server under a different address needs pairing, or a token of a campaign
  it already joined.
- One player can be connected to a campaign from only one device at a
  time; another device of the same account is refused with `room_full`.
  After a connection drops without closing (a laptop losing its network),
  the same player may be refused until the server notices the old
  connection is gone; the app keeps retrying meanwhile.
- Characters live on the server inside each campaign, and every change to
  them is a validated command.
- The app is read-only offline: it shows the last saved view of each
  campaign, with when it was last updated.
