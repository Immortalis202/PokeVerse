# Headless server

`pokeverse-server` hosts any number of campaigns on one port with no
desktop window. Players connect from the desktop app with **Join room**,
using the server address and a campaign's join token. The server keeps
running when the GM closes their app.

This is batch 2 of the [authoritative server migration](AUTHORITATIVE-SERVER-MIGRATION.md).
Identities, remote administration and server-side character writes are
later batches; see [Current limits](#current-limits).

## Build and run

```sh
cargo build --release -p pokeverse-server
# binary: src-tauri/target/release/pokeverse-server
```

The server needs the same `catalog.db` that the desktop build bundles
(`npm run catalog` writes it to `src-tauri/resources/catalog.db`). Players
must run the **same application version**, catalog and rules engine as the
server; otherwise the handshake is refused with a `version` error.

```sh
export POKEVERSE_DATA_DIR=/srv/pokeverse
export POKEVERSE_CATALOG=/srv/pokeverse/catalog.db
pokeverse-server create-campaign "Official"
pokeverse-server create-campaign "Testing"
pokeverse-server list-campaigns
pokeverse-server serve --listen 0.0.0.0:39231
```

| Option                          | Environment          | Default          |
| ------------------------------- | -------------------- | ---------------- |
| `--data-dir <DIR>`              | `POKEVERSE_DATA_DIR` | `pokeverse-data` |
| `--catalog <FILE>`              | `POKEVERSE_CATALOG`  | `catalog.db`     |
| `--listen <ADDR:PORT>`          | `POKEVERSE_LISTEN`   | `0.0.0.0:39231`  |
| `--backup-interval-minutes <N>` | none                 | `360` (0 = off)  |
| `--keep-backups <N>`            | none                 | `28`             |

Logging uses `RUST_LOG` (default `info`). Startup logs each hosted campaign,
the listen address, catalog hash and engine. It also logs connections and
every accepted command (campaign, revision, actor, command ID). Ctrl-C or
SIGTERM disconnects players, stops the listener and releases the data
directory. Accepted commands are already committed to SQLite before players
receive an acknowledgement, so a shutdown loses no accepted command.

## Campaign setup

1. `create-campaign <NAME>` prints the campaign ID and join token. The
   campaign is hosted by the server's own identity, never by a player.
2. Each player, including the future GM, joins once from the desktop app at
   `ws://<server>:39231/room` with that token.
3. Stop the server and run `list-campaigns` to see the members' player IDs,
   then `assign-gm <CAMPAIGN> <PLAYER>`. The appointment is stored as an
   ordinary host command in campaign history.
4. Start the server again. Players reconnect with their saved credential,
   and the GM now administers the campaign from their desktop app.

Each campaign keeps its own token, members, GM and history. Joining one
campaign gives no access to another. A campaign allows up to 8 simultaneous
players.

Administration commands (`create-campaign`, `list-campaigns`, `assign-gm`,
`backup`) take the same exclusive lock on the data directory as `serve`, so
they refuse to run while the server is running.

## Backups

The server writes a backup every `--backup-interval-minutes` to
`<data-dir>/backups/<id>/` (`library.db`, `campaigns.db`). It keeps the
newest `--keep-backups` and deletes older generated backups. Other folders
in `backups/` are never deleted. `backup` writes one immediately. To restore,
stop the server, keep a copy of the current files, copy the backup's two
files over the ones in the data directory, and delete any leftover
`library.db-wal`, `library.db-shm`, `campaigns.db-wal` and `campaigns.db-shm`
beside them.

## Current limits

- Plain WebSocket only. Do not expose it to the public internet until batch 2b
  (TLS, invite control, rate limits) ships; see the
  [public internet assessment](AUTHORITATIVE-SERVER-MIGRATION.md#public-internet-assessment).
- Administration is offline and command-line only. Remote server
  administration and multi-device player identities are batch 3.
- Characters, progression and point transfers are still committed in each
  player's local library and synchronized into campaigns as before. Batch 4
  moves those writes to the server.
- Campaigns hosted from a desktop app are not imported. Data migration is
  batch 6.
