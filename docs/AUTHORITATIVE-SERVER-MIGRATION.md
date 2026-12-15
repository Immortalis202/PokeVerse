# Authoritative server migration

Planning baseline: 8 December 2026. **The migration is complete** (14
December 2026): batches 1 to 7 are done, 3d (Google sign-in) is deferred,
and the manual acceptance checklist has not been run yet. See
[Current state](#current-state) and [Progress](#progress).

## Objective

Run PokeVerse as a separate, headless Rust server with multiple independent
clients. The server is the sole authority for official characters, progression,
inventories, rewards, campaigns, battles, permissions, and accepted history.
Clients retain offline reference material and permitted cached views.

The GM connects as an authenticated client. The server continues running when
the GM closes the application. Server administration and campaign GM permissions
are separate roles.

## Repository and branch decision

Use the existing repository, `git@github.com:Immortalis202/PokeVerse.git`, on
`feat/authoritative-server`. Keep the server, shared engine, protocol, and clients
in one repository initially, with separate packages and executable targets.

This preserves Git history and allows each migration batch to update the engine,
protocol, clients, and tests atomically. Separate executables do not require
separate repositories. A second repository would add coordination and shared
package distribution work during the period when these boundaries change most.

Consider extracting a repository later only if components need independent
maintainers, access controls, or release ownership. Preserve history if doing so.
No new GitHub repository or remote is required for this plan.

### Branch scope (decided 9 December 2026)

`feat/authoritative-server` carries the **server** work only: batches 1–3
(core extraction, standalone server, internet readiness, identities, sign-in
and remote administration), plus making the desktop app a client of it and
the two-application layout (see [Target structure](#target-structure)). It
merges into `main` once batch 3 passes its acceptance step (3g).

**The campaign document is frozen on this branch.** Discarding finished
battles was its last change. From here, the branch touches only a campaign's
outer details (ID, name, members, GM, tokens), never what the campaign holds
or how commands change it. Because the protocol number must already match,
the later redesign only needs a protocol bump; nothing here has to stay
backward compatible with it.

The campaign redesign gets its own branch after the merge:

- Server-side character, progression and point-transfer writes (batch 4),
  replacing the local library plus sync merge.
- The battle as its own document, with its own revision and subscriptions
  (stage 2 below).
- History paging.
- Importing desktop-hosted campaigns (batch 6), which waits for the final
  campaign shape.

## Verified starting point

Historical: the code as it was before the migration began. For today's
state, see [Current state](#current-state).

Source inspected on 7 December, with version constants rechecked on 8 December:
application `0.102.0`, engine `0.94.0-core`, protocol `104`, database schema `4`.
Some existing README and backlog version summaries are stale; use source
constants when establishing the implementation baseline.

| Area                    | Existing implementation                                                                                 | Migration implication                                                              |
| ----------------------- | ------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Campaign commands       | `src-tauri/src/room.rs`: host validation, dice, revision checks, transactional saves, command receipts  | Reuse the authority pipeline                                                       |
| Rules                   | `battle.rs`, `combat.rs`, `combat/`, `creation.rs`, `points.rs`, `rules.rs`, `teams.rs`, `encounter.rs` | Extract reusable Rust modules without changing mechanics                           |
| Transport               | Axum WebSocket `/room`, reconnect credentials, snapshots                                                | Existing transport is a starting point for the standalone service                  |
| Privacy                 | `src-tauri/src/privacy.rs` and command authorization                                                    | Preserve filtering on every server response and event                              |
| Storage                 | `src-tauri/src/store.rs`: local `library.db`, `campaigns.db`, local player identity                     | Separate authoritative storage from per-client cache and identity                  |
| Local writes            | Tauri commands commit sheets, workflows, and point transfers locally                                    | Route official writes through server validation                                    |
| Offline synchronization | `src-tauri/src/sync.rs` and store/battle integration reconcile local and campaign edits                 | Replace independent official edits with drafts/proposals or read-only cached views |
| Frontend                | `src/api.ts` uses Tauri invocation; `src/App.tsx` listens to Tauri room events                          | Introduce a transport-independent client API and subscriptions                     |
| Browser                 | Development catalog API exists; full application operations require Tauri                               | A complete web client still requires implementation                                |
| Startup                 | `src-tauri/src/lib.rs` initializes Tauri resources and local application storage                        | Add server startup independent of the desktop runtime                              |
| Compatibility           | Handshake requires matching build, protocol, catalog, and engine                                        | Define API compatibility separately from client application version                |

The store currently combines local player state and hosting state. The host
identity also has special privileges and cannot join as a remote player.
Extracting a server executable alone does not resolve these assumptions.

Existing source includes engine and localhost WebSocket scenario tests covering
receipts, reconnect, rollback, and ownership. Tests were not run for this planning
document. Native and physical LAN/private-VPN acceptance remain separate work.

## Target structure

Layout in place since 10 December 2026: **one repository, two
applications** that share code but are built and versioned separately.

```text
apps/
  server/              pokeverse-server: headless host, authority, accounts (v0.1.0)
  desktop/             the client: React UI (src/, public/), Tauri shell (src-tauri/) (v0.102.0)
crates/
  core/                Domain types, rules, transitions, validation, local store
  protocol/            Wire messages, compatibility constants
  client/              Room client: joining, live views, reconnects, accounts
rules/                 Rules data compiled into core
resources/             Generated catalog shared by both apps (npm run catalog; untracked)
scripts/               Catalog generation, audits, build helpers (paths.mjs)
target/                Build output for both apps (untracked)
```

- `npm run build:server` builds only the server and collects it with the
  catalog in `release/server/`; `npm run build:client` builds only the
  desktop app (Tauri). Neither compiles the other application: the server
  does not depend on Tauri or the client crate, the desktop app does not
  depend on the server crate.
- Each application has its own version (`apps/server/Cargo.toml`;
  `apps/desktop/src-tauri/Cargo.toml` with `tauri.conf.json` and
  `package.json`). Shared crates use the workspace version. They interoperate
  through the protocol, catalog and engine, not their version numbers. The
  client reports the shared crates' version as its build in `Hello`.
- A browser client (`apps/web`) or shared UI packages remain possible later.
  Decided 13 December 2026: not in batch 5. A browser client would need the
  server to serve the interface and the catalog over HTTP, check connection
  origins and answer previews itself, plus a second network client in
  TypeScript and browser-stored device credentials, for a reduced app. It
  becomes worthwhile only if players need to play without installing the app
  (for example on devices without a desktop build).
- Separate repositories were considered and not chosen: both applications
  must use the identical rules engine and protocol, so a split would need a
  third repository for the shared crates and coordinated releases for every
  rule change. `git subtree split` can still extract an application with
  its history if ownership or access ever needs to differ.

Avoid moving every file at once. Establish package boundaries first; defer
cosmetic directory moves until they make the migration easier to review.

Keep Rust as the canonical implementation of game rules. Clients may calculate
provisional previews using shared code where practical or request server
previews; every accepted mutation is recalculated and authorized on the server.
An offline view does not require bundling the entire rules engine in every client.

Start with one server process and persistent local storage. SQLite can remain
the starting database; this plan does not require a database replacement or
microservices. Explicitly decide whether the first release serves one active
campaign or multiple active campaigns before designing routing and session state.

## Offline contract

Required: offline reference browsing and viewing previously synchronized data.
Offline official mutations are never accepted locally.

| Activity                                        | Disconnected behavior                                                 |
| ----------------------------------------------- | --------------------------------------------------------------------- |
| Catalog and sprites                             | Available from locally stored, versioned resources                    |
| Characters and campaign history                 | Last permitted server snapshot, with last-sync status                 |
| GM/private information                          | Cache only what that authenticated user was permitted to receive      |
| Character, progression, encounter preparation   | Read-only; every change requires the server                           |
| GM encounter drafts                             | Private notes on that computer, editable; publishing needs the server |
| Point spending, rewards, official sheet changes | Require server acceptance                                             |
| Battles and dice                                | Require the server; animations display confirmed results              |
| Reconnect                                       | Authenticate, refresh permitted state, then resolve pending proposals |

Decided (11 December 2026): **no offline editing.** Cached official data is
read-only; there are no offline drafts. Never present a local preview as
official or overwrite a newer official sheet.

Do not automatically replay time-sensitive battle commands after reconnect.
Check receipt/status and current state first. Preserve command IDs when retrying
an uncertain command so a lost acknowledgement cannot duplicate its effects.

A disconnected cache can reflect previously granted permissions. Apply cache
refresh/purge rules on logout, account changes, and observed permission changes;
do not promise immediate remote revocation while a device is offline.

## Implementation batches

Complete and commit one batch at a time. Preserve existing behavior during
extraction; introduce authority changes explicitly in later batches.

1. **Extract the core and protocol.** Remove Tauri dependencies from reusable
   domain modules. Preserve engine versions, catalog provenance, deterministic
   test hooks, historical gates, serialization, and existing tests. Acceptance:
   core tests run without desktop startup and the desktop adapter still works.
2. **Add the standalone server.** Configure data directory, catalog location,
   listen address, port, shutdown, logging, and backups. Acceptance: a headless
   test starts the service, commits a command, restarts, and reloads the result.
3. **Establish server identities and roles.** Support one player on multiple
   devices; separate service administration, campaign membership, ownership, and
   GM permissions. Replace assumptions about the local host player. Acceptance:
   an authorized remote GM can administer a campaign and unauthorized clients
   cannot impersonate users or access private state.
4. **Centralize all official writes.** Cover character creation and editing,
   progression, trainer/Pokemon point transfers, inventory, captures, rewards,
   and campaign/battle operations. Ensure linked operations stay atomic.
   Acceptance: modifying a client database cannot modify official server state;
   each accepted operation is authorized, validated, persistent, and retry-safe.
5. **Adapt clients and offline views.** Desktop only (decided 13 December
   2026): implement authenticated cache partitioning, connection status, and
   explicit stale/offline states. Acceptance: desktop clients on several
   machines observe the same accepted revisions, and permitted cached views
   remain usable without a connection. A browser client is not part of this
   batch; it may become a later batch of its own (see below).
6. **Remove what exists only for older data.** Redefined 14 December
   2026: the app is still in development and there is no data from
   earlier versions to migrate. Instead of importing campaigns and
   libraries, remove the paths that carried them: Sync, move requests,
   the local character library, desktop-hosted campaign export and
   import, saved views from before batch 5, and the database upgrade
   steps. Acceptance: fresh installs and servers create only the current
   schema; databases from earlier development builds are refused clearly;
   the batch 3 to 5 acceptance tests pass with characters created only in
   campaigns.
7. **Verify the complete workflow and document operations.** Test separate
   clients, server restart, dropped acknowledgements, stale proposals, role
   changes, private snapshots, rollback, and backup restoration. Record actual
   native/LAN/private-VPN results separately from automated loopback tests.

## Progress

### Batch 1: core and protocol extraction (complete)

The Rust code is now a Cargo workspace rooted at the repository. Mechanics,
versions and wire formats are unchanged.

| Crate                       | Contents                                                                                                                                               | Runtime dependencies                                        |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------- |
| `crates/pokeverse-core`     | `model`, `catalog` (+ compendium), `rules`, `creation`, `points`, `teams`, `encounter`, `battle`, `combat/`, `privacy`, `diagnostics`, `sync`, `store` | serde, rusqlite, uuid, sha2, ts-rs; no Tauri, Tokio or Axum |
| `crates/pokeverse-protocol` | `PROTOCOL`, `Command`, `RoomCommand`, `Hello`, `ServerMessage`, `RoomInfo`, `JoinRequest`                                                              | core, serde, ts-rs                                          |
| `crates/pokeverse-server`   | Library only: `room` (authority pipeline, receipts, WebSocket host/client) and the engine/room integration test suites                                 | core, protocol, Tokio, Axum, tungstenite                    |
| `src-tauri` (`pokeverse`)   | Tauri commands, window events, profile lock and app startup; embeds `pokeverse-server` for LAN hosting                                                 | Tauri plus the three crates                                 |

Notes for later batches:

- `store` and `sync` stay in core for now because the desktop library and the
  room host share them. Batches 3–4 split authoritative storage from the
  per-client cache.
- The existing scenario tests drive the engine through `room` over loopback
  WebSocket, so they live in `pokeverse-server`. Core keeps its own unit tests.
- Test-only hooks in core (`Catalog::bundled`, `Catalog::replace_for_test`,
  `Store::open`, `combat::audit_effect_route`) are compiled with
  `#[cfg(any(test, feature = "test-support"))]`. Only the server's
  dev-dependency enables `test-support`, so release builds still exclude them.
  The deterministic room dice hook remains `#[cfg(test)]` inside the server.
- Core items that were `pub(crate)` became `pub` so the server tests can reach
  them across the crate boundary. Narrow this API once the server has a stable
  surface.
- All crates share `workspace.package.version`, because the room handshake
  compares `CARGO_PKG_VERSION`. Bump the version in the root `Cargo.toml`
  (plus `package.json` and `src-tauri/tauri.conf.json`).
- `.cargo/config.toml` keeps the build output in `src-tauri/target`, so
  bundle paths and existing caches are unchanged.
- TypeScript bindings still generate into `src/bindings/`. Their content
  matches the previous output exactly.

Verification (Linux, 8 December 2026): with a 64 MiB test stack, the full
workspace suite gave the same per-test results before and after the move:
1,076 passed, 10 failed, 2 ignored. The only change was the module path of the
five moved protocol binding-export tests. The ten failures are habitat encounter
tests that need the external `outputs/habitat-review` data, which is a stub on
this machine. With the default stack, the debug build overflows in the 3v3
scenarios both before and after the move. No app package was built, and the
desktop app was not launched.

### Batch 2: standalone server (complete)

Decision (8 December 2026): the server hosts **multiple active campaigns**
from the first release, for example an official campaign and a private test
campaign.

- One listener serves every campaign at `/room`. The existing handshake
  already carries the campaign's room token, so `room::Rooms` routes each
  connection by token. Wire format and protocol number are unchanged, and
  current desktop clients join with **Join room**. Compatibility is checked
  before the token, so a mismatched build still gets the `version` error.
- `room::open_host`, `room::serve` and `room::room_token` are reusable. The
  desktop `room::start` is now a one-campaign registry with the same API.
  The hostable-engine list moved from the Tauri shell to
  `room::check_hostable`; the list itself is unchanged.
- `service::DataDir` takes an exclusive OS lock on `<data-dir>/server.lock`
  and opens the catalog and store. The store's own identity hosts the
  server's campaigns, so no player is the host.
- `service::Service` hosts every hostable campaign owned by the server,
  writes periodic backups with retention, and shuts down gracefully.
- The `pokeverse-server` binary provides `serve`, `create-campaign`,
  `list-campaigns`, `assign-gm` and `backup`. Options come from flags or
  environment variables, and logging uses `tracing` with `RUST_LOG`. See
  [the server guide](server.md).
- Administration is offline: admin commands need the data-directory lock.
  A GM is appointed by `assign-gm` after the player has joined once. Batch 3
  replaces this with authenticated remote roles.

Acceptance tests (`crates/pokeverse-server/src/service_tests.rs`):

- Two campaigns are served on one listener; one player joins both; an
  unknown token is refused; a second instance is refused by the lock.
- Offline GM appointment validates membership. After a restart the saved
  credential still admits the player, a GM command is accepted, and after
  another restart it reloads with its event while the other campaign is
  untouched.
- A command retried with the same ID after a restart is not applied twice.
- Backups are written and pruned to the retention limit without touching
  folders that were not generated.

The full workspace suite passed 1,080 tests with the same 10 habitat-data
failures as batch 1. The debug binary was smoke-tested on Linux: admin
commands, serving two campaigns, lock refusal while serving and SIGTERM
shutdown. A real desktop client was not connected to it, and LAN/VPN use was
not tested.

### Batch 2b: internet readiness (complete)

Deployment decision (8 December 2026): a home server reached through a
purchased domain with dynamic DNS. nginx terminates TLS with a Let's
Encrypt certificate and forwards `/room` to `pokeverse-server` on loopback.
Changes, one per assessment item:

1. **Encryption.** Joins accept `wss://` through rustls with the Web PKI
   roots (`ring` backend). Plain `ws://` is refused unless the host is
   loopback, a private, CGNAT or link-local address, or a local name
   (`localhost`, single label, `.local`, `.lan`, `.home.arpa`,
   `.internal`). The server's default listen address is now
   `127.0.0.1:39231`, and it warns when it listens more widely without a
   trusted proxy. Desktop LAN hosting is unchanged.
2. **Invites.** `rotate-token` issues a new join token. Earlier tokens
   (table `retired_tokens`) admit existing members only. `remove-member`
   revokes a credential and refuses to remove the GM. Campaigns stop
   enrolling at 32 members; this also applies to desktop-hosted rooms.
3. **Floods.** `room::Policy` sets a 5 s handshake timeout, at most 64
   handshakes in progress and 24 connections per client address. Ten
   failed handshakes per address in 10 minutes cause a lockout; version
   mismatches and full rooms are not counted. Connections are refused with
   HTTP 429. Each connection may send bursts of 20 commands, refilled at 5
   per second; rate-limited commands are not applied and retry safely
   under the same ID. The client address comes from `X-Forwarded-For` only
   when the peer is a configured `--trusted-proxy`. Connections and
   refusals are logged with that address.
4. **Isolation.** `Store::campaign(id)` loads only the campaign a command
   or snapshot needs.

Item 5 (exact build matching) is resolved by batch 3a.

Tests in `service_tests.rs` cover:

- the address rules and trusted-proxy address resolution;
- rotated tokens (old token reconnects a member, refuses a newcomer, new
  token enrolls), which survive a restart;
- member removal and GM protection;
- the member limit;
- failure lockout, with version mismatches exempt;
- the per-address connection cap and the handshake timeout;
- command rate limiting with a safe retry.

The full workspace suite passed 1,088 tests with the same 10 habitat-data
failures. In a one-off check, `wss://` completed a TLS handshake with a
public server (example.com answered HTTP 404) and rejected an untrusted
certificate (`self-signed.badssl.com`: `UnknownIssuer`). nginx, the router,
dynamic DNS and Let's Encrypt have not been tested; they need acceptance on
the real homelab.

### Batch 3: identities, sign-in and administration (complete; 3d deferred)

Decisions (9 December 2026):

- **Identity model.** A person's `player_id` stays the identity throughout
  the engine (ownership, GM checks, privacy). Accounts let several devices
  prove they own that `player_id`, so campaign data needs no rewrite.
- **Sign-in:** Google only for now, through OpenID Connect handled by the
  server (authorization code flow, a confidential client whose secret stays
  on the server, redirect `https://<domain>/auth/callback`). The app opens
  the system browser and collects the result with a one-time login request.
  Identities are keyed by issuer and subject, never by email.
- **Invite required.** A Google sign-in creates an account only together
  with a valid invite (a campaign join token or an admin invite).
- **Pairing codes stay** as a second way to add a device, alongside
  admin-issued recovery codes.

Steps, each its own commit:

| Step | Scope                                                                                                                                 |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------- |
| 3a   | Version compatibility: protocol, catalog and engine must match; the application build is informational (complete)                     |
| 3b   | Server accounts, devices, Google identities, admins and audit log; existing per-campaign credentials become device credentials        |
| 3c   | Device sign-in, pairing codes, revocation with immediate disconnect, campaign list per account; protocol bump (complete)              |
| 3d   | Google OpenID Connect routes (`/auth/start`, `/auth/callback`), invite gating, login-attempt limits (deferred, see below)             |
| 3e   | Remote administration for server admins (campaigns, tokens, GMs, members, accounts, recovery codes) with an audit log (complete)      |
| 3f   | Desktop, player screens only: signed-in servers and their campaigns, joining, pairing, devices, display names (complete)              |
| 3g   | Acceptance: end-to-end test (two devices on one account, revocation, role checks, privacy, restart) and a manual checklist (complete) |

**3d deferred (9 December 2026).** Google sign-in waits until a Google
OAuth client exists for the server's domain. Nothing else depends on it:
join tokens, device credentials and pairing (3c) cover enrollment and new
devices, and 3e–3g proceed without it. No placeholder routes or buttons are
added. The `identities` table from 3b stays reserved for it, and adding it
later is a protocol bump.

**3a outcome.** `check_compatible` now requires matching `PROTOCOL`,
catalog hash and `ENGINE`; `build_version` is only logged. The rule for
`PROTOCOL` is documented at its definition: bump it for any change to what
crosses a room, and bump `ENGINE` for rule changes, as the project already
does. A test confirms that another application build is admitted and that a
protocol, engine or catalog mismatch is still refused. This resolves item 5
of the public internet assessment.

**3b outcome.**

- **Schema.** `crates/pokeverse-server/src/accounts.rs` versions the
  server's tables in `campaigns.db` through `server_meta`, schema 1:
  `accounts`, `devices`, `identities` (ready for Google in 3d),
  `server_admins`, `admin_log`, and `retired_tokens`, which moved here from
  2b. The tables sit in the same file so enrollment is one transaction and
  existing backups include them. Only `DataDir::open` creates them;
  desktop LAN rooms never do.
- **Upgrade.** Existing members become accounts. Each member credential hash
  is copied into a device named "Joined <campaign>". The upgrade runs once.
  A data directory written by a newer schema is refused.
- **Enrollment.** On servers (hosts opened with `accounts = true`),
  `members`, the account and the device are inserted in one transaction.
  Reconnecting updates the device's last-seen time. Authentication is
  otherwise unchanged: it still checks the per-campaign `members`
  credential. 3c switches it to device credentials.
- **Administration.** `list-accounts`, `grant-admin`, `revoke-admin` and
  `admin-log` were added. `create-campaign`, `assign-gm`, `rotate-token` and
  `remove-member` now write audit entries with actor `server-cli`.
- **Tests (7 new).**
  - The upgrade copies hashes without duplicating them on reopen.
  - A newer schema is refused.
  - A player enrolled before the upgrade reconnects, and their device is
    marked seen.
  - Enrollment creates all three records, or none when the device write
    fails.
  - Admin grant and revoke are validated, and the audit log keeps order and
    details.
  - Desktop LAN rooms never get the tables.

**3c outcome (protocol 106).**

- **Device sign-in.** On servers, the `Hello` credential is a device
  credential. It proves the account (`accounts::sign_in`), and the account's
  membership admits it to a campaign. The per-campaign `members` hash is no
  longer checked on servers; desktop LAN rooms still use it. A signed-in
  device joins another campaign with that campaign's token, without
  becoming a new device.
- **Impersonation closed.** Before 3c, anyone who knew a player ID and a
  join token could enroll in another campaign under that ID, and 3b then
  added a device to that player's account. A handshake without a credential
  is now refused when the player ID already has an account.
- **Campaign IDs as routes.** `Hello.campaign_id` (with an empty token)
  reaches a campaign the account already belongs to. It never enrolls
  anyone, so tokens are only invitations now.
- **Account requests.** `Hello.request` asks for something instead of
  joining a campaign. The server answers on the same connection and closes
  it: `Session` (the account, its campaigns with a GM flag, and its devices),
  `CreatePairingCode`, `RedeemPairingCode` and `RevokeDevice`. Desktop LAN
  rooms refuse them with `unsupported`.
- **Pairing codes.** A code has eight characters from a 32-symbol alphabet
  and is shown as `XXXX-XXXX`; typing ignores case, dashes and spaces. It
  lasts ten minutes and is single-use. Each account has at most one unused
  code, and only its hash is stored (schema 2, table `pairing_codes`).
  Redeeming needs no credential. A wrong or expired code counts towards the
  address lockout like any failed sign-in.
- **Revocation.** `RevokeDevice` revokes a device of the caller's own
  account. It refuses the last active device, so players cannot lock
  themselves out. The CLI's `revoke-device` may revoke any device. A
  revoked device's open connections receive a `revoked` error and close at
  once. Its later attempts are refused with `revoked`, which does not
  count towards the lockout. The desktop client stops reconnecting when it
  sees `revoked`.
- **Audit log.** Pairing (actor: the player) and revocation (actor: the
  player or `server-cli`) are recorded.
- **Client.** `room::join` saves a per-address server session (account
  player ID plus device credential) in the library metadata when a
  `Welcome` carries a `device_id`. Later joins on that address sign in with
  it, so a paired install acts as the account's player there.
  `room::account` sends account requests; redeeming a pairing code replaces
  the address's session. The interface does not use either yet (3f).
- **Tests (7 new).**
  - One device signs in to two campaigns.
  - Campaign-ID routing needs membership and a credential.
  - Impersonation is refused.
  - Pairing: replacing, relaxed typing, single use, expiry and name
    validation.
  - Live revocation: an immediate close, refusals that do not count, a
    foreign device, the last device.
  - A desktop client gives up after it is revoked.
  - CLI revocation and the audit log.
  - LAN rooms refuse account requests.

Known limits after 3c:

- A server session is keyed by the exact address string. Joining the same
  server under another address needs a known campaign's token, or pairing.
- One player still has at most one live connection per campaign, so two
  devices of the same account cannot open the same campaign at once.
- The desktop interface uses its install's own player ID to decide "my
  characters". A paired install acts as the account's player on the server,
  but its local library is still its own (batch 4).

**3e outcome (protocol 107).**

- **One administration path.** `admin::Authority` holds the server's
  campaign operations: create, rotate token, assign GM, remove member and
  overview. Each records its actor. The command-line tool calls it as
  `server-cli`, and remote administrators as their player ID. `DataDir`
  only adds the data-directory lock.
- **Remote requests.** `AccountRequest::Admin` carries an `AdminRequest`
  from a signed-in device whose account is a server administrator; others
  get `permission`. The requests are `Overview` (campaigns with tokens,
  retired-token count, GM, members and a hosted flag; accounts with
  devices; the latest 50 log entries), `CreateCampaign`, `RotateToken`,
  `AssignGm`, `RemoveMember`, `GrantAdmin`, `RevokeAdmin`, `RevokeDevice`
  and `CreateRecoveryCode`. Every change replies with a fresh overview,
  except recovery codes, which reply with a `PairingCode`.
- **Live effects.**
  - A created campaign is hosted at once.
  - A rotated token is rerouted at once: the old token stays as a
    members-only route.
  - A GM appointment goes through the live host, so connected players
    receive it.
  - A removed member is disconnected with `removed`.
  - A revoked device is disconnected with `revoked`, including an account's
    last device.
- **Safeguards.** Remote administrators cannot revoke the last
  administrator. The first administrator is still granted on the server
  machine (`grant-admin`).
- **Recovery codes.** These are pairing codes issued by an administrator
  for a player who lost every device. They last 24 hours, replace the
  account's unused code and are redeemed like any pairing code. The
  command-line tool has `recovery-code <PLAYER>`.
- **Membership refusals.** A valid device whose account is not a member
  (for example after removal, or with a retired token) is refused with
  `not_member`, which does not count towards the address lockout. The
  desktop client stops reconnecting on `revoked`, `removed` and
  `not_member`. Previously a kicked client reconnected with the still-valid
  current token and silently rejoined.
- **Graceful close.** The server sent a farewell error and dropped the
  socket at once. When the client still had unread data in flight (for
  example its first heartbeat), the kernel reset the connection and the
  client lost the error. The server now releases the player's slot, sends
  a close frame and reads until the client's close arrives (at most two
  seconds). This also applies to shutdown and to account replies.
- **Tests (4 new).**
  - Remote overview, creation, rotation, GM appointment seen by a connected
    player, removal with an immediate close and `not_member` afterwards,
    and actors in the log.
  - A removed desktop client stops reconnecting.
  - Revoking a last device, a recovery code redeemed on a new install, the
    last-administrator safeguard, and the log.
  - Recovery codes from the command-line tool.
  - The removed-member test now expects `not_member`.

**Administration stays on the server (decided 9 December 2026).** The
desktop app gets player screens only. Managing the server (campaigns,
tokens, GMs, members, accounts, recovery codes) is done on the server
machine, through the CLI or a future TUI. Consequences:

- The public listener no longer accepts administration requests (protocol
  108). The 3e logic with live effects stays as `Rooms::administer`.
- **Local admin channel (done, 10 December 2026).** `apps/server/src/local.rs`
  serves `<data-dir>/admin.sock` (Unix, permissions 0600): one
  `AdminEnvelope` JSON line in (actor `server-<tool>` plus an
  `AdminRequest`), one `AdminResponse` line out, applied by
  `Rooms::administer` on the running server. Every CLI admin command goes
  through it when the server runs, and otherwise runs the same requests
  in-process on the data directory (`local::administer`, `local::offline`,
  sharing `service::host_all`). `import-campaign` and `backup` became admin
  requests too; create and import reply with the new campaign. The socket
  is removed on shutdown and a stale one replaced on start. The
  last-administrator safeguard is gone: with local-only administration
  there is nothing to lock out. Windows has no socket, so administration
  there needs the server stopped. A TUI can use the same socket.
- The server-administrator role (`grant-admin`) currently grants nothing
  remotely. It stays recorded for that local tooling.

**3f scope and decisions (9 December 2026).**

- **Acting identity.** The app saves which player it acted as in each
  campaign. The campaign screens (Room, Battle, roster, toolbar) and
  cached offline views use that player; the Library keeps the install's
  own ID. A paired install therefore plays as the account's player. Its
  own local characters cannot be brought into server campaigns (the server
  accepts characters only from their owner); the screen says so until
  batch 4.
- **App commands.** `list_servers`, `forget_server` (local only),
  `server_account` (player requests only) and `join_room` by campaign ID.
  The reconnect status carries a reason when access ends (`revoked`,
  `removed`, `not_member`).
- **Display names** (protocol 109). Players set one from the app. It is
  stored on the account and shown by `list-campaigns` and `list-accounts`.
- **Room page.** A card per signed-in server: its campaigns with an Open
  button, and "Account & devices" (name, devices, pairing code, revoke,
  forget this server). The page also keeps joining with an invitation,
  pairing this device, LAN hosting and opening offline.
- **Not in 3f:** admin screens, Google sign-in (deferred) and campaign
  changes.

**3f outcome (protocol 109).**

- **Room page.** "My servers" shows a card per signed-in server (from
  `list_servers`). Each card asks the server for the account (`Session`)
  and lists its campaigns with the GM role and an **Open** button
  (`open_server_campaign`, no token). "Account & devices" covers the
  display name, the devices (this device marked; others can be signed out
  after a second click, never the last active one), a pairing code with a
  countdown and copy button, and forgetting the server on this install
  (also two clicks, explaining that the device stays valid). "Pair this
  device" redeems a code and warns when it switches this install's
  account on that server. The LAN host and invitation panels stay, with
  wording updated for servers.
- **Acting identity.** `me` (from `campaign_players`, else the install's
  ID) replaces the install's ID in the toolbar roles, the campaign header,
  the roster, HP visibility, workflows, training encounters, battle and GM
  rewards. New sheets, dice preferences and LAN hosting keep the install's
  own ID. On a paired install, "Bring your sheets" is replaced by an
  explanation.
- **Withdrawn access.** When reconnecting stops (`revoked`, `removed`,
  `not_member`), the connection notice explains why and what to do
  instead of "Host unavailable".
- **Code.** `src/ServerAccess.tsx` (presentational `ServerCard` and
  `PairDevice`, plus a container doing the account requests) and small
  `App.tsx`, `api.ts` and stylesheet changes. Admin data types are not
  exported to the app.
- **Tests (9 new, vitest static render).** Campaign list and GM role,
  "this device" and sign-out availability, the last device kept, the
  paired-identity note, the pairing code countdown and expiry, guidance for
  a signed-out device, the pairing form, and the withdrawn-access messages.
- **Known limits.** On a paired install, the outcome-pull buttons in
  workflows and training encounters do nothing for the account's
  characters: pulling only imports sheets the install owns. A server card
  reloads its account when the Room page opens or on Refresh, not live.
  Native-app and real-network checks are manual.

**The desktop app is a client only (decided 10 December 2026).** The
server is a separate program and the only host; the app connects to it and
hosts nothing.

- `pokeverse-client` holds the client half of the old `room` module
  (joining, the patch-applying view, reconnects, account requests,
  sessions). The app depends on core, protocol and client, never on
  `pokeverse-server`.
- The app no longer creates or hosts campaigns, lists members or appoints
  GMs: `host_room`, `create_campaign`, `room_members`, the host session,
  the "Host on this computer" panel and the GM picker are gone. Campaigns
  are created, and GMs appointed, on the server.
- A local-network game means running `pokeverse-server` on a computer on
  that network, the GM's included.
- The single-campaign host without accounts survives only as the server
  test suite's loopback harness (`room::start`, test builds only).
  Converting those tests to the headless service is optional follow-up.
- Campaigns already hosted from a desktop app stay viewable offline. The
  app exports them to a file, and `pokeverse-server import-campaign`
  brings them to a server (pulled forward from batch 6).
- Characters still live in each install's library until batch 4, so the
  app is client-only for campaigns now, and for characters after batch 4.

**3g outcome (batch 3 complete).**

- **End-to-end test.** `batch_3_acceptance_server_admin_and_clients_end_to_end`
  (`apps/server/src/service_tests.rs`) runs the final shape over loopback:
  - A running headless server, administered through the admin socket
    (actor `server-cli`): create a campaign, appoint the GM.
  - Three installs accept the invitation through `pokeverse-client`.
  - Role checks: a player's GM-only command is refused with `permission`;
    the GM's is accepted.
  - Privacy: a player's trainer equipment reaches the owner and the owner's
    paired laptop, never another player.
  - Revocation: signing out the laptop disconnects it, and it stops
    reconnecting.
  - Restart: the campaign, GM and trainer reload, the revoked device stays
    refused, and the log lists exactly the four administrative actions.
  - Stable over five consecutive runs of the service suite.
- **Already covered by earlier steps:** upgrading pre-account credentials
  (3b), pairing edge cases (3c), the admin channel (local admin socket),
  campaign import, and the screens (3f). The fake identity provider is
  dropped with Google sign-in (3d, deferred).
- **Manual checklist.** [Server and client acceptance](server-acceptance.md)
  covers what tests cannot: the two builds, server installation and the
  admin socket's permissions, local-network and internet joins (TLS
  refusals included), the desktop account and device screens, live
  administration with connected players, moving a desktop-hosted campaign,
  restart and backup restore. No result is recorded yet.

### Campaign updates as patches (protocol 105, complete)

Before this change, every accepted command rewrote the campaign and sent the
**whole** privacy-filtered campaign to every connection. The commander even
received it twice, once as `Accepted` and once as the broadcast `Snapshot`.
Size grows with history, so long campaigns would get steadily slower.

- **Server.** Each connection remembers the view it last received and sends
  an RFC 6902 JSON Patch to the next view (`ServerMessage::Patch`). It falls
  back to `Snapshot` when a patch would not be smaller. A command's result
  goes to its sender as one patch followed by `Acknowledged`; the later
  broadcast of the same revision is skipped. Patches are computed between
  two views of the same player, so they cannot carry data that player may
  not see.
- **Diff.** `pokeverse_protocol::diff` handles capped histories: when a list
  drops its oldest entries (battle rollback checkpoints are capped at 20),
  the lists are aligned on the first surviving entry instead of being
  rewritten position by position.
- **Client.** `room::join` applies patches to its copy and checks base and
  resulting revisions. It still hands full `Snapshot`/`Accepted` messages to
  the interface, so the frontend did not change. On any mismatch it
  reconnects and starts again from a fresh `Welcome`. Pending commands then
  fail as "disconnected" and are safe to retry with the same ID.
- **Measured** on the full 3v3 gym battle over WebSocket (276 updates, with
  campaigns up to 779 KB): 8.0 MB sent instead of 148 MB, 19 times less;
  about 29 KB per update and at most 67 KB.
- **Tests.**
  - Every existing room, privacy, reconnect and 3v3 WebSocket test now runs
    through patches.
  - A wire-level test checks that the sender gets a patch then an
    acknowledgement with no duplicate.
  - Another player's patches rebuild exactly their private view, and are
    under a third of a snapshot.
  - Protocol unit tests cover diff round trips (including pointer escaping
    and capped histories), the snapshot fallback and resync errors.

Decision (9 December 2026): **finished battles are not kept.**

- **During a battle,** rollback works as before: up to 20 checkpoints.
- **When no battle is active after a command** (any way a battle ends,
  including inside Run Away or Hold Hands), `battle::transition` discards
  the rollback checkpoints and `finished_battles`. Ending a battle can
  therefore no longer be rolled back.
- **The just-ended battle** stays readable in `battle` until the next one
  starts, so end-of-battle results remain visible.
- **Existing archives** disappear with a campaign's next accepted command.
- **Engine version:** not bumped. No rule outcome changes; only retention
  and the "undo the end" option do.
- **Tests:** the tests that rolled back an ended battle or read the archive
  now assert that ending is final and read the ended battle from `battle`;
  their end-of-battle persistence checks are unchanged.

The full separation of the battle from the campaign is planned in stage 2
below.

Follow-ups, not yet done. All three change the campaign document, so they
belong to the campaign branch after the merge (see
[Branch scope](#branch-scope-decided-9-december-2026)):

- **Battle as its own document (stage 2, with batch 4).** The active battle
  is about 21 KB; the campaign carried it plus up to 20 full checkpoint
  copies and history. A battle should be its own record with its own
  revision. Its inputs would be the participating trainers and Pokémon
  (snapshots of their sheets), the field and GM rulings. Its output, at the
  end, would be resource changes written back to the sheets. Battle
  commands would then not touch the campaign, and players would subscribe
  only to battles they take part in. About 770 engine functions take the
  whole `Campaign`, and combat reads campaign sheets in about 100 places,
  so this belongs with batch 4, which moves sheet writes to the server.
- **Rollback checkpoints.** Most remaining bytes are new rollback
  checkpoints: each command saves a full copy of the battle (about 21 KB),
  which the client already holds. An RFC 6902 `copy` from the existing
  battle would remove most of that, but needs care with operation order.
- **History paging.** A `Welcome` (and every reconnect) still sends the full
  history. Long campaigns need it paged: recent events and battles first,
  older ones on request. That changes how the interface reads history, so
  it belongs with the client work in batch 5.

### Batch 4: characters on the server (complete)

Branch `feat/server-characters`, from `main` after batches 1–3. It merges
into `main` only once batch 4 is coherent (after 4d at the earliest): in
between, characters exist both on the server and in local libraries. With
4g complete, batch 4 is coherent and the branch can merge.

Decisions (11 December 2026):

- **Characters belong to a campaign.** A trainer and its Pokémon live on
  the server inside one campaign, owned by a player. Using a character in
  another campaign means copying it, as today.
- **No offline editing.** Every change is an operation the server accepts;
  see [Offline contract](#offline-contract).
- **Offline, the app is read-only.** The compendium and the last-seen
  campaigns and characters stay viewable; every change needs the server.
- **GM opponents are campaign characters owned by the GM,** with the same
  privacy rules as player characters.
- **Existing local characters.** Characters already in a campaign: the
  server's copy becomes official; players do one last "Bring your sheets"
  first, to include offline progress. Characters only on a computer: the
  app offers a one-time "Move to campaign" for each.
- **Storage stays SQLite,** but the campaign stops being one JSON document
  rewritten on every command. It is split into records with their own
  lifecycles, keeping JSON for the rule-heavy structures (sheets, battles),
  which the engine already reads through serde with compatibility rules:

  | Table                | One row per               | Contents                                         |
  | -------------------- | ------------------------- | ------------------------------------------------ |
  | `characters`         | trainer or Pokémon        | campaign, owner, revision, sheet (JSON)          |
  | `character_ops`      | accepted character change | progression and point history                    |
  | `campaigns`          | campaign                  | name, GM, rules profile, pins, proposals (small) |
  | `battles`            | battle                    | campaign, own revision, battle state (JSON)      |
  | `battle_checkpoints` | rollback step             | capped at 20, deleted when the battle ends       |
  | `events`             | accepted command          | append-only history, paged to clients            |
  | existing tables      |                           | receipts, members, tokens, accounts, admin log   |

  The server moves to one database file with versioned migrations, like
  the account schema.

- **Engine interface.** About 770 engine functions take the whole
  `Campaign`. At first the server assembles that view from the tables,
  runs the engine unchanged, and writes the changed rows back. The
  interface narrows step by step, the battle first.

Steps, each its own commit:

| Step | Scope                                                                                                                                              |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| 4a   | Storage split: characters and events leave the campaign document for their own tables; the engine still sees one assembled campaign (done)         |
| 4b   | Character creation, editing and progression as server operations in a campaign; the Library page reads the player's characters per campaign (done) |
| 4c   | Point transfers, inventory, captures and rewards on the server; linked operations atomic (done)                                                    |
| 4d   | Sync and merge removed ("Bring your sheets", pulling outcomes, baselines); final sync and "Move to campaign"; GM opponents as GM characters (done) |
| 4e   | The battle as its own record and revision, with its checkpoints (done)                                                                             |
| 4f   | History paging (done)                                                                                                                              |
| 4g   | Offline read-only behaviour, acceptance tests and docs (done)                                                                                      |

**4a outcome (storage split).**

- **Schema 5 of `campaigns.db`** (`crates/core/src/store.rs`). Each
  campaign's characters live in `characters(campaign_id, id, owner_id,
revision, data)` and its history in `events(campaign_id, position,
sequence, data)`. The campaign row keeps everything else, with empty
  `sheets` and `events`. `position` orders history even where old data
  repeats a sequence number.
- **Migration.** Existing campaigns are split once, in one transaction,
  after a `campaigns-pre-split-*.db` backup. Restoring an older backup
  splits it the same way. The migration runs wherever a `Store` opens:
  servers, and desktop installs holding campaigns they hosted before.
- **Same API for the engine.** `campaign(id)` and `campaigns()` reassemble
  complete campaigns, so the engine, the protocol, the desktop app and the
  tests see no difference. `put_campaign` writes every row (creation,
  import, tests). `campaign_headers()` lists campaigns without characters
  or history; server listings and startup use it.
- **Commands write only what changed.** `save_campaign_change(previous,
next)`, in the transaction that records the command's receipt, writes the
  campaign row, the characters that changed, appeared or disappeared, and
  the appended events. Before, the whole campaign was rewritten. The
  battle and its rollback checkpoints still travel in the campaign row
  until 4e.
- **Tests (3 new).**
  - Rows reassemble exactly, and the campaign row carries neither
    characters nor history.
  - A version-4 database is split once, after a backup, and reopening
    neither splits nor backs up again.
  - A command touching one character writes exactly three rows (campaign,
    character, event); removed characters and a rewritten history
    reassemble correctly.
  - The old-backup restore test now expects schema 5.
  - The 3v3 WebSocket scenarios, restart and acceptance tests pass on the
    split storage.

**4b outcome (protocol 110).**

- **Server.** `Action::CommitWorkflow` applies creation and progression to
  the campaign's sheet through `creation::apply`, the same path as the
  local commit:
  - Only the owner acts on a character; GM opponents are characters the GM
    owns. Kind and owner are immutable.
  - A Pokémon needs its owner's active trainer in the campaign.
  - The result must use the campaign's rules profile and pass the catalog.
  - Characters in an active battle are locked (`battle_locked`).
  - Changes that need the GM are refused with `approval_required` and go
    through `ProposeWorkflow` / `ApproveWorkflow`.

  `Action::EditSheet` changes narrative fields only (name, notes,
  archiving, squad order) without using the 200-entry workflow ledger. The
  interface does not use it yet. Accepted changes, and accepted GM
  proposals, are recorded per character in `character_ops`, read by
  `store::character_history`.

- **Real time.** These are ordinary campaign commands on the WebSocket:
  retries are idempotent by command ID, stale views are refused, and every
  connected client receives the change at once, privacy-filtered. A test
  shows a player's new trainer reaching the GM's open connection.
- **Desktop.**
  - With a campaign open, the Library page shows the campaign's characters
    you own (for the GM, including opponents), labelled as saved on the
    server.
  - New trainer, new Pokémon and edits open the sheet editor in campaign
    mode: it previews against the campaign, saves through
    `commit_workflow`, and when the GM must approve, its button becomes
    **Ask the GM** and sends a proposal.
  - Without a connection, the editor and the create buttons are disabled
    (read-only).
  - Drafts, copying a trainer and the Training Point pool are hidden for
    campaign characters. Without a campaign, the page still shows this
    computer's library ("On this computer") until 4d.
- **Tests.**
  - Server: creating a trainer, a Pokémon and a GM opponent; progression;
    the approval path; ownership, foreign or missing trainers, stale
    revisions and the battle lock; narrative edits and their refusals;
    history recorded once despite a retried command; the live update to
    the GM.
  - Frontend: the editor's campaign mode (no drafts, read-only offline).
- **Not yet.** Point transfers, inventory, captures and rewards (4c);
  removing sync and the local library (4d); showing a character's history
  (4f).

**4c outcome (protocol 111).**

Decisions (11 December 2026): the GM can change characters directly; giving
items outside battle is not added here; history covers out-of-battle
commands only.

- **Point transfers.** `Action::TransferPoints` distributes Training
  Points from the actor's trainer pool to one of its Pokémon on the server,
  through the same `points::apply` as the local pool:
  - Only the owner of both acts, and the Pokémon must be that trainer's.
  - Revisions (`stale`), the balance (`insufficient_points`), reused
    operation IDs (`duplicate`) and the campaign's rules profile are
    checked.
  - Characters in an active battle are locked.
  - No GM approval: the points were accepted when the GM awarded them.
- **GM adjustments.** `Action::GmAdjust` lets the GM apply, as approver,
  the operations a player would propose (`creation::GM_ADJUSTMENTS`):
  Training Point awards and corrections (Pokémon included), inventory,
  healing, Will and conditions, Happiness and Loyalty. It works on any
  character of the campaign, records the GM and the reason in the ledger,
  and is refused for players (`permission`), other operations
  (`validation`) and characters in battle.
- **Inventory, captures and rewards** were already server commands:
  inventory changes through a proposal or a GM adjustment, equip and
  unequip through `CommitWorkflow`, captures and encounter rewards through
  `ResolveTraining`, trainer rewards through `Reward`.
- **Atomic.** Every command is one transaction: the changed character
  rows, the event, its history and its receipt. A transfer's two sheets,
  and a resolution's captures and rewards, are stored together or not at
  all.
- **History.** `Action::records_character_history` lists the commands
  whose character changes go to `character_ops`: creation and
  progression, narrative edits, accepted proposals, transfers, GM
  adjustments, rewards, training resolutions and Sync (until 4d). Battle
  commands are not recorded (4e). `xp_cost` is positive when a balance
  went down: a transfer records +N on the trainer and −N on the Pokémon.
- **Desktop.**
  - The Library page's Training Point pool works for campaign
    characters. It previews against the campaign
    (`preview_campaign_point_transfer`), sends `transfer_points`, and is
    disabled offline.
  - On the campaign page, the GM's rewards panel has **Adjust a
    character**. It opens the sheet editor in GM mode on any character,
    offering only the GM operations, with **Apply as GM**.
- **Tests.**
  - Server: transfers and their refusals (ownership, another player's
    Pokémon, unknown character, balance, stale, duplicate, battle lock);
    GM adjustments and their refusals.
  - Storage: a chain of commands over a room (creation, GM award,
    transfer, retried transfer, reward, refused transfer) with exact
    histories and costs, nothing written by the refused one, and both
    sides of the transfer reloaded after a restart.
  - Live: the GM's award and the player's transfer travel over the
    WebSocket, and the GM's open view receives both balances.
  - Frontend: the pool in campaign mode, and the editor's GM mode.
  - Not covered locally: history of `ResolveTraining` captures, because
    the local catalog lacks habitat data and encounters cannot be
    published (the 10 known encounter failures).
- **Not yet.**
  - Giving items between a trainer and its Pokémon outside battle: still
    an inventory change on each sheet. A conserved hand-over like point
    transfers is a possible follow-up.
  - The 200-entry ledger cap: every transfer and adjustment adds an
    entry, and a long campaign will reach it. With history in
    `character_ops`, decide in 4d whether the in-sheet ledger can be cut
    down.

**4d decisions (11 December 2026).**

- **Moving characters in:** the GM accepts every move, as one request for a
  trainer and its squad (or Pokémon for a trainer already in the
  campaign). The server never trusts a client's sheet on its own.
- **The local library** becomes read-only legacy: view, Move to campaign,
  export and backups.
- **Sync** is narrowed now to final changes for characters already in a
  campaign, and deleted (with merging, baselines and memberships) at the
  batch 6 cutover.
- **Copying a character to another campaign** is a later step, reusing
  the move request.
- Pokémon without a trainer (wild opponents) are not added: the GM uses
  an opponent trainer.

4d is done in two commits: the server (4d-1), then the desktop (4d-2).

**4d-1 outcome (server, protocol 112).**

- **Move requests.** `Action::ProposeMove { move_id, sheets, reason }`
  stores a request in the new `Campaign.moves` (its own list: the
  50-proposal cap and single-sheet proposals are unchanged; at most 50
  pending moves of 1–100 sheets).
  - Every sheet is re-owned to the sender, so a paired install's own
    characters move as the account's player.
  - IDs must be new to the campaign and to other pending requests, and
    each Pokémon needs its trainer in the request or already the
    sender's in the campaign. The catalog validates every sheet.
  - Only the sender and the GM see a request, even when the campaign has
    no private battle information (requests carry whole sheets).
- **Resolving.** `Action::ResolveMove { move_id, accept, reason }`, GM
  only, rechecks the request against the current campaign. On accept the
  sheets join as they are, with revision 1. A sheet built for another
  rules profile or rules version arrives marked for review (the
  legacy-review path, with the GM). Each joined sheet starts its history
  in `character_ops`. A rejection adds nothing. A rejection is allowed
  before the GM adopts a new catalog, like rejecting a proposal.
- **Final changes only.** `Action::Sync` refuses characters not yet in
  the campaign (`use_move`). It still merges final changes into
  characters already there, with their baselines.
- **GM opponents.** When the GM changes a character the GM owns,
  `CommitWorkflow` applies it with the GM as approver: an Expert rival or
  an opponent-origin Pokémon no longer needs a proposal to the GM
  themselves. Players are unchanged.
- **Tests.**
  - A move accepted (re-owned, revision 1, unchanged builds, progressing
    afterwards) or rejected; who sees requests; refusals (GM only,
    reused request ID, already waiting, already in the campaign, Pokémon
    without its trainer, empty, invalid sheet, another player's trainer);
    a Pokémon following its trainer later.
  - Another rules profile arrives for review.
  - `use_move` for new sheets in Sync.
  - The GM's Expert rival and opponent Pokémon, while a player's Expert
    trainer still needs approval.
  - History starts at acceptance, not at the request.
  - Tests that brought new characters through Sync now move them (the
    batch 3 acceptance test over WebSocket, player then GM), create them
    with `CommitWorkflow`, or seed them directly.

**4d-2 outcome (desktop).**

- **This computer's library is read-only.** Without a campaign the
  Library page shows its characters as read-only copies, each with where
  it stands: on this computer only, in a campaign to finish moving, or
  moved. Creating, editing, drafts, copying and the local point pool are
  gone; the sheet editor opens these characters read-only. Exporting,
  importing a library file and backups remain.
- **Characters on this computer** replaces "Bring your sheets" on the
  campaign page:
  - **Already in this campaign:** **Finish moving** brings the last local
    changes once (the narrowed Sync, with the conflict choices when
    needed), then records the characters as moved. On a paired install,
    whose copies the server would refuse, it keeps the campaign's
    version.
  - **Not in a campaign yet:** select characters and **Ask the GM to move
    them**; a Pokémon brings its trainer unless the trainer is already
    there.
  - **Waiting for the GM** and **in other campaigns** (finish there) are
    listed too.
  - Characters the GM accepts are recorded as moved automatically.
- **Moved** is a new local table, `moved(sheet_id, campaign_id,
moved_at)`, created if missing when the library opens. Nothing is
  deleted: the copies stay for backups and restores. `local_characters`
  reports each character's campaign, whether it changed since that
  campaign last saw it (ignoring revisions), and where it moved.
- **GM review.** The room's workflow panel lists move requests with each
  sheet's rank, HP, Training Points, ability, attributes, skills, moves
  and inventory, and **Accept into the campaign** or **Reject** with the
  GM's reason. A player sees their own requests as waiting.
- **The GM's own characters** save with **Apply as GM** instead of asking.
- **Removed from the app:** pulling campaign outcomes and accepted
  results, importing captures into the library (captures are already
  campaign characters), submitting local drafts, and the commands
  `save_sheet`, local `commit_workflow`, the workflow drafts,
  `preview_point_transfer`, `commit_point_transfer` and
  `accept_campaign`. `preview_workflow` stays: it only reads.
- **Kept until the batch 6 cutover:** the core library's local writes
  (`commit_workflow`, `save`, `commit_point_transfer`, drafts,
  `accept_campaign`). The app no longer calls them; tests of the
  final-changes path use them to build the libraries old installs have.
  They go with Sync, merging, baselines and memberships.
- **Tests.**
  - Store: a brought character is unchanged until edited, is recorded as
    moved, keeps its copy and status after reopening; unknown characters
    are refused.
  - Frontend: where each character stands for the open campaign; the
    panel's sections, labels and the paired-install note; the GM's move
    review and the player's waiting request; the read-only editor; the
    GM's own characters; the point pool now campaign-only.

**4e decisions (12 December 2026).**

- Commands stay ordered by the campaign revision; the battle's own
  revision is stored and shown, ready for later use.
- Everyone in the campaign keeps seeing the battle (spectating).
- Client views carry a rollback summary instead of the checkpoints.
- The engine keeps reading the assembled campaign. Making the battle read
  sheet snapshots and write results back only at the end changes rule
  code (bags, forms, ability inheritance mid-battle), so it is a later
  batch, after 4g, with its own engine version.

Decided (13 December 2026): **a battle works on its own copies and writes
its results back once, when it ends.**

- **At the start** the battle copies its combatants and the bags they may
  draw from.
- **During the fight** HP, Will, conditions and items (consumed, flung,
  lost, capture balls) change only in the battle's copies; campaign
  sheets stay untouched. Rollback works within the battle, so its steps
  no longer save sheet resources.
- **At the end** each Pokémon receives its HP, Will and lasting conditions
  (temporary ones such as Confusion, Flinch, Disable and In Love are
  dropped, as today), and each trainer's bag loses the items actually
  used.
- To confirm when that batch is planned (recommended): used items are
  written back as amounts to subtract, not as a replaced bag, so
  inventory the GM grants during the fight survives; Pokémon in the fight
  stay locked until it ends, as today, while trainers' bags may still
  change.

4e is done in two commits: storage (4e-1), then lean views (4e-2).

**4e-1 outcome (storage, protocol 113).**

- **Schema 6 of `campaigns.db`.** The current or just-ended battle lives
  in `battles(campaign_id, id, revision, active, data)`, its rollback
  checkpoints in `battle_checkpoints(campaign_id, position,
event_sequence, data)` (at most 20, gone when the battle ends). The
  campaign row no longer carries `battle`, `battle_undo` or
  `finished_battles`. Existing databases move once, in one transaction,
  after a `campaigns-pre-battles-*.db` backup; older ones go from schema
  4 straight to 6.
- **The engine still sees one campaign.** `campaign(id)` reassembles it
  from its row, characters, history, battle and checkpoints.
  `save_campaign_change` writes the battle row only when the battle
  changed, and the checkpoints that changed: one in and the oldest out per
  step, the newest when the engine adjusts it, the last one on rollback,
  all of them when the battle ends. Checkpoints are matched by step; an
  unexpected order rewrites them all.
- **The battle's own revision** is `Campaign.battle_revision` (not a field
  of `Battle`): `battle::transition` raises it by one whenever the battle
  changes, rollbacks included, since a rollback restores the battle's
  content but must not take its revision back. It is stored in the
  battle's row. It is part of the campaign snapshot, hence the protocol
  bump.
- **Measured** on the full 3v3 gym battle (92 commands, engine driver,
  `measure_3v3_traffic_and_storage`, run with `--ignored`): about 483 KB
  stored per command before (the whole row, battle and checkpoints
  included), about 51 KB since (the small row, the battle and one new
  checkpoint). Wire traffic is unchanged by 4e-1: about 108 KB per
  command across four connections, at most 39 KB per update.
- **Tests.**
  - The battle and checkpoints reassemble exactly from their own rows;
    the campaign row holds neither.
  - A schema 5 database moves its battles once, after one backup.
  - Exact writes per change: a battle step writes 5 rows (row, battle,
    one checkpoint out, one in, one event); adjusting the newest
    checkpoint 2; a rollback 3; ending deletes the checkpoints; an
    unexpected order is rewritten correctly.
  - The battle revision through start, steps, rollback and end, unchanged
    by an unrelated command.
  - The schema tests (version 4 split, old backup restore) expect 6.

**4e-2 outcome (lean battle views, protocol 114).**

- **No checkpoints on the wire.** Every view a client receives, the GM's
  included, carries `rollback: Option<RollbackStep { event_sequence,
description, steps }>` instead of the checkpoints, which stay on the
  server: each is a full copy of the battle and of the participants'
  resources. `privacy::for_player` builds the summary; the server never
  stores one. Everyone in the campaign still sees the battle.
- **Desktop.** The battle tools read the summary for the step count and
  the next rollback. Their stale note that ending a battle can be undone
  now says ending is final.
- **Measured** on the full 3v3 gym battle (92 commands, four
  connections): about 10 MB of updates before (about 108 KB per command,
  at most 39 KB per update), about 839 KB since (about 9 KB per command,
  at most 25 KB per update): twelve times less. This replaces the planned
  RFC 6902 `copy` of checkpoints.
- **Tests.**
  - Views for the GM and a player carry the summary and no checkpoints,
    none without steps, and the stored campaign never keeps one.
  - A player's view received over the connection carries the summary,
    and the GM rolls back the step it names.
  - Room tests that rolled back from a client's view now use the
    summary; the GM's view equals the whole campaign with the summary in
    place of the checkpoints.
  - The five 3v3 scenarios compare every client view over WebSocket with
    the engine's.
  - Frontend: the battle tools with and without a step to roll back.

**4f decisions (13 December 2026).** Views carry the 100 most recent
history events (the battle log's page). The server loads only those to
apply a command. A character's history is readable by its owner and the
GM only. 4f is done in two commits: server and protocol (4f-1), then the
desktop (4f-2).

**4f-1 outcome (server, protocol 115).**

- **A recent window.** Every view, the `Welcome` and reconnects included,
  carries the 100 most recent events (`RECENT_EVENTS`) and
  `history_start`, the position of the first one in the whole history.
  A single field replaces the planned `HistoryWindow { first_position,
total }`: the window is always the tail, so the total is `history_start`
  plus the events carried. Patches drop the oldest event and add the new
  one.
- **Commands load only the window.** `store::campaign_recent` reads the
  campaign with its recent events; the room applies commands to it and
  welcomes connections with it. `save_campaign_change` appends at
  `history_start` plus the events loaded. Writing a whole campaign from a
  windowed one, or rewriting history it did not load, is refused instead
  of losing data. Exports, imports, administration and
  `Host::snapshot` still read the whole history.
- **Reads on the room connection.** A client may send
  `RoomRead { request_id, read }` instead of a command. It is answered
  only to that connection, counts against the same rate limit and
  changes nothing:
  - `History { before, limit }` (1–200) →
    `ServerMessage::History { events, first_position, total }`, for
    every member.
  - `CharacterHistory { sheet_id, before, limit }` (1–100) →
    `ServerMessage::CharacterHistory { entries, more }`, newest first,
    each entry with its actor, time and paging cursor. Only the owner
    and the GM; anyone else, or an unknown character for a player, gets
    `ReadFailed` with `permission`.
- **Client.** `Remote::reader` sends reads and matches replies by request
  ID; pending reads fail as disconnected when the connection drops. The
  app gains `campaign_history` and `character_history` commands.
- **Measured** on a 5,000-event campaign (`measure_long_history`, run with
  `--ignored`): the `Welcome` goes from about 767 KB to about 22 KB, and
  loading the campaign for a command from about 2.6 ms to about 0.1 ms.
- **Tests.**
  - The window in storage and in views; a command on a 250-event campaign
    appends at the right position and keeps the older history intact;
    whole writes and history rewrites from a window are refused.
  - Paging edges: newest, middle and oldest pages, before the start,
    past the end, and the read limits.
  - Character history paged newest first for its owner, readable by the
    GM, refused to other players and for unknown characters.
  - Over a real connection: joining sends the window (and the cache keeps
    it), the client reads the older page, and another player's character
    history is refused.

**4f-2 outcome (desktop).**

- **Battle log.** Pages within the recent window work as before. On the
  oldest page, **Load older events** reads the previous 100 from the
  server and shows them. Pages already read stay joined to the window as
  new events push old ones out of it; after a long reconnect, if the two
  no longer meet, they are dropped and can be read again. Offline the
  button is disabled with "Older history needs a connection".
- **History page.** With a campaign open it shows **Character history**:
  pick one of your characters (every character for the GM) and read its
  entries newest first, 25 at a time with **Load more**. Each entry gives
  the change's description, what changed (name, species, rank,
  attributes, skills, moves learned or forgotten, ability, Training
  Points, HP, Will, conditions, items, archiving, notes), who made it
  (you, the GM or another player), when, and the revision. It needs a
  connection. Without a campaign the page shows this computer's old
  journal, read-only.
- **The dice animation** keeps working on the recent events.
- **Code.** `history.ts` (joining older pages to the moving window,
  adding pages, summarizing a change), `CharacterHistory.tsx`, and the
  battle log's `olderEvents` loader passed through the battle view.
- **Tests (frontend).** Older pages follow the window and are dropped on
  a gap; pages are added in front; change summaries, including a new
  character and a change with nothing visible; the character list for a
  player and for the GM; the offline note.

**4g decisions (13 December 2026).** The GM's encounter drafts stay
private notes on that computer, editable offline: they never change the
campaign, and publishing, resolving and cancelling go through the server.
Saved campaigns stay viewable offline, read-only, with when they were last
updated. 4g is done in three commits: offline behaviour (4g-1), the batch
4 acceptance test (4g-2) and the docs (4g-3).

**4g-1 outcome (offline read-only, desktop).**

- **Wording.** "Open campaign offline" is now "View a saved campaign
  offline", listing each saved campaign with when it was last updated.
  The toolbar says "Offline · read-only" instead of "Preparing offline".
  Without a connection the banner always shows, on every page: "Offline:
  read-only, last updated …. Reconnect to make changes." when a saved
  campaign was opened offline, or the connection message followed by
  "Read-only until reconnected; last updated …" after losing the server.
- **Last updated.** The local cache records when each campaign view was
  saved (`campaign_cache.cached_at`, added when missing; older rows read as
  unknown). `campaign_cache_times` lists the times; the app reads them
  again when the connection drops.
- **Audit.** Every control that sends a command was already disabled
  without a connection (Library, sheet editor, point pool, Characters on
  this computer, workflow room, rewards and GM adjustments, training
  encounters, battle); no change was needed.
- **Restoring older backups.** Library tables added without a schema
  version (`moved` from 4d, `cached_at` now) are recreated after a backup
  restore as well as on opening. Restoring a backup from before 4d
  previously left the library without its `moved` table.
- **Tests.** The offline notices and last-updated wording; the toolbar
  label; cache times recorded, with an older library gaining the column;
  an old backup restored with the later tables usable.

**4g-2 outcome (batch 4 acceptance test).**

`batch_4_acceptance_characters_live_on_the_server` runs the batch 4
criterion end to end against a real server over WebSockets, with three
installs:

1. The administrator creates a campaign; a GM and two players join; the
   GM is appointed.
2. A player creates a trainer and a Pokémon on the server; the GM's open
   view receives them live.
3. **Tampering.** The player inflates Training Points and Strength in its
   local cache, then reconnects: the server's view comes back and replaces
   the cache. Sending the forged sheet is refused as a narrative edit
   (`workflow_required`), as final changes (`provenance`) and as a move
   (`duplicate`). The history does not grow and the GM's view is
   unchanged.
4. The GM awards 30 Training Points; the player distributes 10, and the
   same command retried applies once.
5. The other player moves a character in; the GM accepts it and it
   belongs to that player.
6. A battle starts: the fighting Pokémon cannot change
   (`battle_locked`); once it ends, the change goes through.
7. After a restart, characters, balances and names are there; the
   campaign history has one event per revision, and the trainer's history
   has exactly its three changes (created, award, distribution; the retry
   is not recorded twice).
8. With the server stopped, the player still reads the last saved view,
   and opening the campaign fails.

It passed five runs in a row, as did the batch 3 acceptance test.

**4g-3 outcome (docs).**

- **README:** the first session now starts from the server (run, join,
  appoint the GM, then create characters in the campaign), describes GM
  approvals and **Adjust a character**, distributing points, GM opponents
  as the GM's own characters, moving characters from earlier versions,
  read-only offline views and history paging. The rollback, storage and
  architecture passages describe the current behaviour: ending a battle
  is final, clients see only the next rollback step, the server is
  read-only when unreachable, and commands persist only the rows they
  changed.
- **Training Points** and **training encounters:** the workflows run on
  the server; captures join the campaign at once; the GM's drafts are
  private notes on that computer. Old validation notes are kept, marked
  historical.
- **Server guide:** campaign storage upgrades (schema 5 and 6, with their
  backup copies) and current limits (characters on the server, paired
  installs, read-only offline).
- **Remaining work:** the overview and the native checks no longer
  mention offline progression or reconciliation.
- **Server acceptance:** the batch 4 automated test, and a native and
  real-network checklist (section 9) for characters, GM approvals and
  adjustments, points, moving earlier characters, history, offline views
  and the storage upgrade. It has not been run.
- **This plan:** the offline contract lists GM encounter drafts; batch 4
  is complete and the branch can merge into `main`.

**Batch 4 is complete.** Batch 4's acceptance criterion (modifying a
client database cannot modify official server state; each accepted
operation is authorized, validated, persistent and retry-safe) is covered
automatically by `batch_4_acceptance_characters_live_on_the_server`.
Native, real-network and pre-batch-4 upgrade checks are listed in the
server acceptance checklist and remain to be run.

### Batch 5: clients and offline views (complete, desktop only)

Branch `feat/desktop-offline`, started from `feat/server-characters` after
batch 4.

Decisions (13 December 2026):

- **Desktop only;** a browser client is not part of this batch (see
  [Target structure](#target-structure)).
- **When access ends, saved views are deleted,** not hidden: forgetting a
  server, being signed out, being removed from a campaign, or pairing to
  another account on that server.
- **Saved views from before batch 5** are assigned once to the server whose
  signed-in account is the campaign's recorded player, when exactly one
  matches; the others stay "server unknown", can be deleted by hand, and
  are assigned when opened again.
- **A server the app cannot talk to** (protocol, catalog or engine
  mismatch) stops the retries, with a message to update the app and a
  "Try now".
- **No shared client interface** in the frontend: with one client it adds
  indirection for little gain.
- **The server is reached through one address** (14 December 2026):
  `wss://pokeverse.immortalis.com/room`, behind Cloudflare Tunnel. The
  desktop app is built with it as its default, changeable under "Other
  server…" for local testing. With the address coming from configuration,
  normalizing typed addresses is not needed.

Steps, each its own commit:

| Step | Scope                                                                               |
| ---- | ----------------------------------------------------------------------------------- |
| 5a   | Saved views per account, deleted when access ends (done)                            |
| 5b   | Built-in server address; client addresses behind Cloudflare Tunnel (done)           |
| 5c   | One connection state: reconnecting with retry times, withdrawn, incompatible (done) |
| 5d   | Acceptance test with several desktop clients, and docs (done)                       |

**5a outcome (saved views per account).**

- **Where each view came from.** `campaign_cache` gains `server` and
  `player_id` (added when missing, also after restoring older backups).
  The client records the server address and player it connected with each
  time it saves a view (`Store::save_view`); an older view never replaces
  a newer one.
- **What is listed.** `saved_campaigns` (replacing `campaign_cache_times`)
  and the campaign list show only views whose server sign-in still exists
  with the same player, views of rooms without accounts saved as this
  install, and views whose server is not known yet. Campaigns this
  computer hosted are listed as before.
- **Deleting** (`Store::clear_saved`, returning the campaigns deleted):
  - Forget this server: every view from it.
  - Signed out (`revoked`), detected while connected, when reconnecting,
    when opening a campaign or on an account request: that player's
    views from the server.
  - Removed (`removed`, `not_member`): that campaign's view.
  - Pairing to another account: the previous account's views from that
    server.
  - **Delete saved copy** (new): one view.
  - The deleted campaigns travel in the `room-status` event; the app
    reloads its lists, drops retained commands of campaigns no longer
    saved (`pending:<id>`), and leaves a campaign viewed offline whose
    copy is gone.
- **Older views** are assigned once at startup (`assign_saved_servers`,
  marked `saved_servers_v1`).
- **Interface.** The Room page's saved-campaign list shows each copy's
  server (or "Server unknown") and last update, with **View offline** and
  **Delete saved copy** (confirmed by a second click). Forget this server
  says it also deletes the server's saved campaigns.
- **Tests.**
  - Store: views record server and player; an older view does not replace
    a newer one; each deleting scope deletes exactly its views.
  - Listing and assignment: only current sign-ins' views (and
    account-less rooms saved as this install, and unknown ones) are
    listed; assignment with one, several or no matches, once; forgetting
    a server deletes its views.
  - Real server: a removed client loses that campaign's view, a signed-out
    device loses its account's views (and the event names them), pairing
    deletes the previous account's views and later views are saved as the
    new account.
  - Frontend: the saved-campaign list (server, unknown server, hosted,
    deletion) and dropping retained commands.

**5b outcome (built-in server address).**

- **Desktop.** The build setting `VITE_DEFAULT_SERVER` (in
  `apps/desktop/.env`, overridable when building) names the app's server,
  `wss://pokeverse.immortalis.com/room`. Joining and pairing show it by
  name and ask only for the join token or pairing code; **Other server…**
  takes another address and **Use pokeverse.immortalis.com** returns to it.
  My servers shows the built-in server even before this computer signs in
  to it. A build with no default asks for an address as before.
- **Server.** `--client-ip-header <NAME>` (`POKEVERSE_CLIENT_IP_HEADER`)
  reads the client's address from a header a trusted proxy sets, before
  `X-Forwarded-For`; Cloudflare Tunnel uses `CF-Connecting-IP`. It is read
  only from `--trusted-proxy` peers, and an unreadable value falls back to
  `X-Forwarded-For`. The startup log names the header.
- **Docs.** The server guide's new "Cloudflare Tunnel" section: tunnel
  and ingress configuration, the server's loopback listen address and
  proxy options, checking that the log shows players' public addresses,
  WebSocket and idle-timeout notes, and keeping to one address. The README
  and the server acceptance checklist follow.
- **Tests.** The client address from `CF-Connecting-IP` from a trusted
  proxy, ignored from others, and falling back when unreadable; the
  address field with the built-in server, another server and no built-in
  server; server names.

**5c outcome (one connection state).**

Decisions (14 December 2026): the server names what differs; **Try now**
while reconnecting attempts at once but keeps the growing wait; a
handshake from another protocol is answered as a version mismatch.

- **Client state.** The Rust client reports a `RoomStatus` (protocol
  crate, exported to TypeScript; not sent over the network): a
  `ConnectionState` — `connecting` (set by the app while joining or
  opening), `connected`, `reconnecting { attempt, retry_at }` (Unix
  milliseconds), `withdrawn { code }` and `incompatible { differs }` — with
  a message and the campaigns whose saved views a withdrawal deleted.
- **Reconnecting.** Unchanged schedule, 2 s doubling to 30 s
  (`client::Retry`; tests use milliseconds through `join_with` and
  `open_with`). `revoked`, `removed` and `not_member` end the client, as
  before (`removed` on reconnect now too). `version` stops it: it waits
  for **Try now** (`Remote::retry`, the desktop command `retry_room`),
  then attempts once; a server that answers otherwise puts it back on
  the usual schedule. Try now does nothing while connected or attempting.
- **Server.** A refused handshake lists the parts that differ in the
  error's `conflicts` (`protocol`, `catalog`, `engine`) and gives both
  sides' protocol and engine in its message. A handshake this server
  cannot read that carries another `protocol` is refused with `version`
  instead of `format`, so it no longer counts towards the address lockout.
- **App.** One `connection` state (plus "viewing a saved campaign
  offline") replaces `connected`, `connectionMessage` and `roomEnded`;
  `connected` is derived from it for the controls that need a connection.
  The new `ConnectionBanner` shows, for example, "Reconnecting (attempt 3,
  next try in 8 s). Read-only, showing revision 412, last updated …"
  with a live countdown and **Try now**; withdrawn access with **Leave
  room**; an incompatible server names what differs, says to update the
  app (or the server, if the app is current) and offers **Try now**. The
  toolbar says Connected, Connecting…, Reconnecting…, Signed out, Removed,
  Update needed or Offline · read-only. Retained commands keep their own
  notice; retrying them still needs a connection.
- **Tests.**
  - Real server: attempts are numbered with increasing start times while
    the server is down, and the client is connected again once it
    restarts on the same address; an incompatible server (another
    catalog) stops the attempts, Try now makes exactly one, and with the
    real server back Try now reconnects; Try now connects before a 60 s
    wait; a member removed (and the token rotated) while away is
    `withdrawn` with `not_member` and their saved view cleared; the
    revoked and removed tests check the `withdrawn` state.
  - Server: every differing part is named; handshakes of another protocol
    (readable or not) get `version`, malformed ones of this protocol
    `format`.
  - Frontend: notices, labels and actions for every state, the countdown
    and older servers that do not say what differs.

**5d decisions (14 December 2026).** One device per player stays: the
test checks the refusal and the server guide lists it as a limit; lifting
it would be a step of its own. 5d is done in two commits: the acceptance
test (5d-1) and the docs (5d-2).

**5d-1 outcome (batch 5 acceptance test).**

`batch_5_acceptance_several_desktop_clients` runs the batch 5 criterion
end to end against a real server over WebSockets, with a GM, two players
(Alice and Bob) and Alice's paired phone, each its own install:

1. The campaign is created, the three join and the GM is appointed;
   Alice pairs her phone. Each install opens the campaign and reports
   `connected`.
2. Alice and Bob create a trainer from the same revision at once: one is
   accepted, the other refused as `stale`, then accepted when retried on
   the new revision.
3. The GM awards Alice's trainer. Every install reaches the same
   revision with the same characters; the points show for the GM and
   Alice, and each trainer's private equipment only for its owner.
4. Alice's phone is refused with `room_full` while her laptop is
   connected, and opens the campaign as Alice once the laptop leaves.
5. The server restarts: every install reports `reconnecting`, then
   `connected` at the same revision (nothing applied twice), and the next
   command reaches everyone.
6. With the server stopped, each install's listed saved copy is at the
   last revision, Bob's without Alice's private details, and opening the
   campaign fails.
7. Back online, Bob is removed while connected: he reports `withdrawn`
   (`removed`) with the campaign cleared, and his copy is gone while the
   GM's and Alice's stay.

Incompatible servers, Try now, sign-out and pairing deletions and the
built-in address are left to the 5a–5c tests. It passed five runs in a
row, as did the batch 3 and 4 acceptance tests.

**5d-2 outcome (docs).**

- **Server acceptance:** covers batches 3 to 5 and names the new test.
  Steps changed by 5c now describe the reconnecting banner, **Leave
  room**, the "Signed out" and "Removed" labels and a removal deleting
  the saved copy. New section 10 (desktop clients and offline views) for
  real machines: the built-in server address, the same changes on three
  machines, the reconnecting countdown and **Try now**, an incompatible
  build ("Update needed"), the one-device refusal, offline copies, and
  deleting copies. It has not been run.
- **Server guide:** current limits say how a mismatched app behaves and
  that a dropped connection can briefly block the same player's
  reconnect; the acceptance section mentions several desktop clients.
- **README:** the offline paragraph describes the reconnecting banner,
  **Try now**, "Update needed" and **Delete saved copy**.

**Batch 5 is complete.** Its acceptance criterion (desktop clients on
several machines observe the same accepted revisions, and permitted
cached views remain usable without a connection) is covered over loopback
by `batch_5_acceptance_several_desktop_clients`. Real machines, the
packaged app and the internet path are in the server acceptance checklist
(sections 8–10) and remain to be run. A browser client is not part of
this batch.

### Batch 6: remove what exists only for older data (complete)

Branch `feat/no-legacy-data`, from `feat/desktop-offline`.

Decisions (14 December 2026):

- **No data to migrate:** the app is in development. Everything that
  exists only for earlier versions' data goes; nothing is imported.
- **Removed:** Sync and move requests, the local character library (with
  its writes, previews, JSON import and export), exporting and importing
  desktop-hosted campaigns, assigning saved views from before batch 5, and
  every database upgrade step.
- **Kept:** local backups (they hold sign-ins, saved views and the GM's
  encounter drafts); the rules engine's historical versions; the rooms
  without accounts used by the server test harness; serde defaults for
  older JSON; the `host_id` fallback; the rules' legacy review texts.
- **`verify_sync`** stays as a test-only replay check.
- **Databases from earlier development builds** are refused with a
  message naming the file to delete; restoring accepts only current
  backups. Today's schema versions stay current, so the latest
  development builds' databases keep working (see 6d).
- **The desktop's empty `campaigns.db`** stays for now; splitting the
  store into server and desktop halves is a separate change.

Steps, each its own commit:

| Step | Scope                                                               |
| ---- | ------------------------------------------------------------------- |
| 6a   | Sync and move requests (done)                                       |
| 6b   | The local character library; the install's identity (done)          |
| 6c   | Desktop-hosted campaigns and saved views from before batch 5 (done) |
| 6d   | One current schema per database; older databases refused (done)     |
| 6e   | Docs (done)                                                         |

**6a outcome (Sync and move requests).**

- **Removed:** the `sync`, `propose_move` and `resolve_move` actions,
  their handlers and the move check (`battle.rs`), pending moves on the
  campaign (`Campaign.moves`, `CharacterMove`), `SyncSheet`,
  `Store::sync_payload` and the desktop's `prepare_sync`; in the app, the
  Characters on this computer panel, finishing moves, the GM's move
  review and the conflict pickers of the error banner (only Sync produced
  `conflict`; a version refusal would have shown them too). An empty
  roster says to create your trainer in Library. Protocol 116.
- **Kept until 6b:** the merge (`sync.rs`) and point-transfer checks that
  `accept_campaign` still uses. `verify_sync` is now test-only, as the
  replay check of the rules tests.
- **Tests.** Deleted: the move tests, the offline progression test, and
  the Sync parts of the point and encounter tests (the capture test is
  renamed `separate_host_and_gm_capture_reward_and_reconnect`). Rewritten:
  batch 3 step 4 and batch 4 step 5 create characters in the campaign;
  batch 4 step 3 checks a player cannot award points to themselves
  instead of the Sync and move refusals; the battle lock is checked with a
  narrative edit.

**6b outcome (the local character library).**

- **Removed (core):** `Store::library`, `local_characters`, `mark_moved`,
  `sheet`, `preview_workflow`, the local writes (`commit_workflow`,
  `save`, workflow drafts, `accept_campaign`), `import_library`, the
  library point transfer and its chain checks (`points.rs` keeps only
  the server's `apply`), the merge (`sync.rs`), and the `Library`,
  `LocalCharacter` and `SaveRequest` types. The tables stay until 6d.
- **Desktop:** `install_player_id` replaces `get_library`; the
  library's commands (`preview_workflow`, `local_characters`,
  `mark_moved`, `export_library`, `import_library`) are gone.
- **App:** the install's identity is a string (`installId`). Without an
  open campaign, Library and History say to open one; the offline
  journal, the read-only sheet editor, its local preview and the Settings
  panel "Personal library" are gone. The editor opens only in a campaign
  and always previews against it. The backup panel says what backups now
  hold: identity, sign-ins, saved views and encounter drafts. The unused
  `cloneTrainer` is removed.
- **Tests.** Deleted: the local save, commit, draft, transfer, import,
  merge and reconciliation tests, the library migration test and the old
  backup restore test (6d removes what they covered). The backup tests now
  check a saved campaign view. The rules tests keep `verify_sync` without
  their merge steps.

**6c outcome (desktop-hosted campaigns, saved views from before batch 5).**

- **Removed:** `Store::export_hosted_campaign` and `transfer.rs`; the
  server's `import-campaign` (CLI, `AdminRequest::ImportCampaign`, the
  authority and data-directory methods); the desktop's `export_campaign`,
  and `list_campaigns` listing campaigns this computer hosted;
  `assign_saved_servers`, `Store::assign_saved_view`, `cache_campaign`
  and `cache_times`; in the app, "Move a campaign to a server", "Server
  unknown" and "Hosted on this computer".
- **Saved views always record their origin:** `SavedCampaign.server` and
  `player_id` are plain strings, `save_view` takes both, and
  `available_campaigns` returns saved views only. Rows without an origin
  are skipped (see 6d).
- **Tests.** Deleted: moving a desktop-hosted campaign (and the import
  step of the admin socket test). Rewritten without views of unknown
  origin: saved views by scope, the visible list, and when views were
  saved.

**6d decision (14 December 2026).** Today's schema versions stay
current (`library.db` 4, `campaigns.db` 6, server accounts 2): the
databases of the latest development builds already have the final shape,
apart from unused tables left in `library.db`, and keep working. Deleting
a server's `library.db` would change the server's identity, which every
campaign records as its host, so refusing them would cost a server its
campaigns.

**6d outcome (one current schema per database).**

- **Store.** `Store::open(directory)` (replacing `open_with_catalog`,
  whose catalog only served the experience conversion) creates each
  database at its version with one schema: `library.db` holds
  `metadata`, `credentials`, `encounter_drafts` and `campaign_cache`;
  `campaigns.db` the campaign tables. A database at another version is
  refused naming the file: an earlier development build's ("delete it to
  start fresh"), one with tables but no version, or a newer version's. A
  `library.db` whose saved views do not record their origin (before
  batch 5) counts as an earlier build's. Removed: the upgrade steps
  (experience to Training Points, encounters, teams, the schema 5 and 6
  splits, columns added without a version) and their `pre-*` backup
  copies, which every new data directory used to write six of.
- **Restoring** accepts only backups at the current versions and runs no
  upgrade afterwards.
- **Server accounts.** `accounts::ensure_schema` (was `migrate`) creates
  the tables at version 2 in one step; a data directory with members but
  no accounts, or at version 1, is refused ("start the server with a new
  data directory"). The `members` to accounts conversion is gone.
- **Tests.** Deleted: the upgrade tests (schema 4 and 5 splits, members
  to accounts, players enrolled before accounts, the team upgrade). Kept
  without their upgrade parts: old battles defaulting to active, and
  encounter drafts persisting. New: a fresh store has exactly the current
  tables and writes no other files; databases at other versions (earlier,
  unversioned, without saved-view origins, newer) are refused naming the
  file; backups at another version are not restored; a fresh server data
  directory starts at the current account schema, and one with members
  but no accounts is refused.

**6e outcome (docs).**

- **README:** characters live in campaigns and each install keeps its
  sign-ins and saved copies; the paragraph on characters from earlier
  versions, the experience conversion, library export and import, and
  the Sync note are gone; storage says what `library.db` holds and that
  databases from earlier development builds are refused.
- **Server guide:** "Moving a campaign from a desktop app" and
  `import-campaign` are gone; the upgrade paragraphs become "created at
  the current schema; earlier development builds' data directories are
  refused"; the limits no longer mention earlier characters or imports.
- **Server acceptance:** §7 is now "Fresh data" (no `*-pre-*` copies;
  earlier development builds' databases refused); the steps for moving
  pre-batch-4 characters and the pre-batch-4 storage upgrade are gone.
- **Training Points, training encounters:** the finishing-moves note and
  the schema upgrade notes are gone.

**Batch 6 is complete.** Fresh installs and servers create only the
current schema (`fresh_databases_have_only_the_current_schema_and_no_upgrade_copies`,
`a_fresh_data_directory_has_the_current_account_schema`); databases from
earlier development builds are refused naming the file
(`databases_of_other_versions_are_refused_naming_the_file`,
`a_data_directory_from_before_accounts_is_refused`); and the batch 3 to 5
acceptance tests pass with characters created only in campaigns. Batch 7
(verifying the complete workflow and documenting operations) is next.

### Batch 7: complete workflow and operations (complete)

Branch `feat/workflow-acceptance`, from `feat/no-legacy-data`.

Decisions (14 December 2026):

- **Server backups are restored with a command,** `restore-backup <ID>`
  (server stopped), which checks the backup and keeps a safety copy,
  instead of copying files by hand.
- **A full campaign view from the server replaces the saved copy**
  whatever its revision: after a server restore, saved copies follow the
  server back. Live updates within a connection still never replace a
  newer copy.

Steps, each its own commit:

| Step | Scope                                                                    |
| ---- | ------------------------------------------------------------------------ |
| 7a   | `restore-backup` on the server (done)                                    |
| 7b   | Complete-workflow acceptance test; saved copies follow the server (done) |
| 7c   | Operations runbook, acceptance checklist, closing the migration (done)   |

The restore command comes first (7a), since the acceptance test (7b)
restores a backup during a session.

**7a outcome (`restore-backup`).**

- **Command.** `pokeverse-server restore-backup <ID>`, where the ID is a
  folder name under `<data-dir>/backups/` (`backup` prints its path). It
  runs only on a stopped server: a running one holds the data directory's
  lock, and the command then says to stop it first. It is not an admin
  socket request.
- **Checks and effect** (`DataDir::restore_backup`, using the store's
  restore): a generated backup ID inside the backups folder, the same
  server identity, an intact database at the current schema. A safety
  backup of the current state is written first; both databases are then
  replaced through SQLite's backup interface, so no `-wal` or `-shm`
  files are left to mix states. The account schema is checked again and
  the restore is recorded in the administration log (`restore_backup`).
- **Tests.** On a server data directory: an unknown ID is refused; the
  restore brings back the backup's campaigns with the server's identity
  and accounts, logs itself and leaves a safety backup; the restarted
  server hosts the campaign and its player opens it. While a server runs,
  the data directory cannot be opened (`locked`). Tried once by hand with
  the CLI: unknown ID, refusal while serving, restore and log entry.

**7b outcome (complete-workflow acceptance test).**

- **Saved copies follow the server.** `Store::replace_view` saves the
  full view the server sends on connecting and reconnecting, whatever the
  saved copy's revision; `save_view` keeps refusing older views for live
  updates. Without this, after a server restored a backup, each app kept
  the newer, discarded state as its offline copy.
- **`batch_7_acceptance_complete_workflow`**, on the real server with a
  GM and two players (Alice and Bob):
  1. They join; the players create trainers and Alice a Pokémon.
  2. **Stale proposal:** Alice asks the GM for points, then changes the
     trainer; the GM's acceptance is refused as `stale` ("Character
     revision changed; reopen the operation"). Asked again, it
     is accepted.
  3. **Dropped acknowledgement:** Bob's command reaches the server over a
     connection that closes before the reply; resent with the same ID
     after reconnecting, it returns the same revision, applied once.
  4. **Role change** while everyone is connected: Bob becomes GM, his GM
     adjustment goes through, the former GM's is refused (`permission`);
     each view follows (the new GM sees Alice's private equipment, the
     former one no longer does), and the role is handed back.
  5. **Rollback:** the GM starts a battle, Alice rolls initiative, her
     fighting Pokémon is locked (`battle_locked`); the GM rolls the step
     back and every client receives the rolled-back battle; ending it is
     final and the Pokémon can change again.
  6. **Private views** hold on a fresh connection too.
  7. **Backup and restore:** the server backs up, the session goes on,
     and `restore-backup` restores it on the stopped server. Everyone
     reconnects to the backup's revision and every saved copy follows it
     back; a command sent after the backup is unknown to the restored
     server, so resending it applies it again.

  It passed five runs in a row with the batch 3 to 5 acceptance tests.
  With the old saving it fails at step 7. A store test checks that
  `replace_view` replaces a newer copy and `save_view` does not.

**7c outcome (operations and closing).**

- **Server guide:** Backups restore with `restore-backup` (stop, restore,
  start; what it refuses; restoring a backup copied back from another
  machine). A new **Operations** section covers updating the server and
  the apps together when the protocol, catalog or engine change, a table
  of incidents (lost devices, leaked tokens, removing someone, undoing
  accepted changes, connection problems, disk space, moving the server)
  and how to read the log lines and refusal codes.
- **Server acceptance:** covers batches 3 to 7 and names the batch 7
  test; restoring in §8 uses `restore-backup`; new §11 "Complete
  workflow" repeats the batch 7 steps on real machines; the results table
  has a **Network** column (loopback, LAN, private VPN, internet), so
  real-network results stay separate from automated loopback tests.
- **`windows-lan-acceptance.md`** is marked historical, superseded by the
  server acceptance checklist.
- **This plan:** the header says the migration is complete; the starting
  point is marked historical; the starter prompt is replaced by
  [Current state](#current-state).

**Batch 7 is complete,** and with it the migration. Its automated part is
`batch_7_acceptance_complete_workflow` with `restoring_a_backup_brings_back_its_state_on_a_stopped_server`;
native, real-network and packaged-app results belong in the server
acceptance checklist's results table, and none has been recorded yet.

**After batch 7: stale workflow operations.** A creation, progression,
GM adjustment or approved proposal whose character changed since it was
prepared was refused with code `validation`, like any rule error.
`creation::apply` now checks the revision first and refuses it as
`stale`, the code commands on a changed campaign already use; the preview
still lists the same message for the editor. Tests: the proposal unit
test and the batch 7 acceptance test check the code.

**After batch 7: dice color on paired installs.** The dice appearance is
saved per install under its own player ID (Settings, and campaign rolls,
use it). The trainer's local dice roller looked it up by the trainer's
owner, which on a paired install is the account, so it fell back to the
default color. The roller now takes the install's ID
(`TrainerProfile`'s `diceAppearanceId`, `localRollColor`).

**After batch 7: a refused database at startup.** When the desktop app
could not open its catalog or a database (one from an earlier
development build, say), its setup failed and the app exited without a
window: release builds have no console, so the message was lost. Setup
now records the problem (`StartupProblem`), the window opens, and the
app asks `startup_problem` before anything else and shows the message
with what to do (`StartupProblem.tsx`): for `library.db`, that deleting
it signs this computer out of its servers and loses its saved copies and
the GM's encounter drafts, while campaigns and characters stay on the
servers. Nothing is deleted or moved by the app.

## Public internet assessment

Decision (8 December 2026): the server will be reached over the **public
internet**, not a LAN or private VPN. Assessed against the code after
batch 2: **not safe to expose yet.** Required changes, in order:

1. **No encryption (blocker).** Room tokens, reconnect credentials and
   GM-private state travel in cleartext. The build contains no TLS library,
   and `room::join` rejects any address that is not `ws://…/room`. Required:
   `wss://` on the client (rustls with web PKI roots) and TLS on the server,
   either at a reverse proxy or built in. Plain `ws://` stays available only
   for desktop LAN hosting and loopback tests.
2. **The join token is a permanent open invitation (blocker).** Anyone who
   obtains a token can join as a new player at any time. Every new identity
   adds a permanent member row, with no cap. Tokens cannot be rotated and
   members cannot be removed. Required now: token rotation, member removal
   and a member cap. Batch 3 replaces shared tokens with per-player invites
   and accounts.
3. **No flood resistance (blocker).** Unauthenticated connections are
   unlimited, and each may wait 10 s for a handshake. There are no per-IP
   limits and no command rate limit, and the server never sees or logs
   client addresses. Required: cap pending handshakes, shorten the
   handshake timeout, add per-address connection/handshake limits and a
   per-connection command rate limit, and log refusals with the client
   address (trusting `X-Forwarded-For` only from a configured proxy).
4. **Cross-campaign interference.** Every command and snapshot deserializes
   **all** stored campaigns under one global store lock. A busy or abused
   test campaign therefore slows the official one, and the cost grows with
   history. Required: load the one campaign by ID.
5. **Exact build matching.** Every player must update at the same moment as
   the server. This is not a security risk, but it is impractical across
   the internet; prioritize separating protocol compatibility from the
   application build.

Already adequate: tokens (UUIDv4, 122 random bits) and credentials (two
UUIDv4) cannot be brute-forced, and credentials are stored as hashes. The
token travels in the first message, not the URL, so proxies do not log it.
There is no cookie or ambient authentication, so cross-site WebSocket
hijacking does not apply. Every command is re-validated and every outgoing
message is filtered per player. Messages are capped at 512 KiB and
campaigns at 8 simultaneous players. Administration is offline CLI only,
so there is no remote admin surface; keep it that way until batch 3 adds
authenticated roles.

Operations: expose only TCP 443, bind the server to loopback behind the
TLS proxy, run it as an unprivileged service, copy backups off the machine
(they currently sit on the same disk), and keep the OS and proxy updated.

Items 1–4 become **batch 2b (internet readiness)** and must ship before the
server is exposed. Batch 3 then builds per-player invites and multi-device
accounts on top of that encrypted, rate-limited transport.

## API and deployment decisions before implementation

- Confirm whether offline editing is needed or read-only offline views suffice.
- Choose the first supported clients: adapting desktop first limits simultaneous
  changes; web support must be an explicit deliverable if required immediately.
- ~~Decide single-campaign versus multiple-campaign operation for the first
  release.~~ Decided: multiple campaigns (batch 2).
- Define player enrollment, authentication, session revocation, and recovery
  across devices. The current room token/reconnect mechanism is not by itself a
  complete multi-device identity design.
- Define API/protocol compatibility separately from UI build numbers, retaining
  explicit engine/catalog requirements and historical campaign handling.
- ~~Choose private LAN/VPN deployment or public access.~~ Decided: public
  internet; see [Public internet assessment](#public-internet-assessment).
- Define authoritative backup/restore ownership and how clients refresh caches
  after a restore without resubmitting operations against the wrong history.

## Constraints and completion evidence

- Preserve existing rule exclusions, user rulings, privacy boundaries, and
  historical engine behavior. This migration does not expand rules coverage.
- Do not infer native, physical-network, or packaged-app acceptance from unit
  tests or browser mocks.
- Follow `AGENTS.md`: relevant automated checks and a commit per completed
  implementation batch; no app packages, installers, WSL builds, or Clippy unless
  explicitly requested.
- No implementation, data migration, remote creation, or deployment is completed
  by adding this document.

## Current state

As of 14 December 2026 (application 0.102.0, engine `0.94.0-core`,
protocol 116, schemas: `library.db` 4, `campaigns.db` 6, server
accounts 2):

- **Server** (`apps/server`, `pokeverse-server`): the only authority for
  campaigns, characters, progression, rewards, battles and permissions.
  Accounts and devices, server-local administration, backups and
  `restore-backup`; see the [server guide](server.md).
- **Desktop app** (`apps/desktop`): a client only. It joins and opens
  campaigns on a server (built-in address
  `wss://pokeverse.immortalis.com/room`), shows one connection state,
  and keeps read-only saved copies per account. Characters live only in
  campaigns.
- **Automated evidence:** the core and server suites, with one
  acceptance test per batch (3, 4, 5 and 7) over loopback WebSockets.
- **Not yet done:** the manual
  [server and client acceptance](server-acceptance.md) checklist (native
  app, real networks, packaged builds); Google sign-in (3d); a browser
  client; more than one device per player at a time.
- **Branches:** batch 4 is merged into `main`; batches 5, 6 and 7 are on
  stacked branches (`feat/desktop-offline`, `feat/no-legacy-data`,
  `feat/workflow-acceptance`) awaiting review.
