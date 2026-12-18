# PokeVerse v0.34.0

Current build: **0.34.0**, engine **0.27.0-core**, protocol **35**, schema **4**. [Battle items and medicine](docs/battle-item-completion.md); [Partial battle interactions](docs/battle-partial-interactions.md); [Standalone battle abilities](docs/battle-standalone-abilities.md); [private battle information](docs/battle-private-information.md); [battle forms and transformations](docs/battle-transformations.md).

[Selected group rules](docs/battle-group-rules.md) are applied in new current-engine encounters. Version 0.31.1 corrects Mirror Coat as a Late Reaction 5 to an incoming Special move.

New battles automate [Burn and Poison escalation](docs/battle-status-escalation.md) using the selected detailed manual rules. App binaries and packages are built only on explicit request.

Current unfinished features and verification gaps: [remaining work](docs/REMAINING-WORK.md). Milestone 7: [Windows/LAN acceptance kit and manual cases](docs/windows-lan-acceptance.md) (manual acceptance pending).

Windows desktop workspace for Pokerole 3.0. Built with Tauri 2, React/TypeScript, and Rust. Campaigns and their characters live on a PokeVerse server ([server guide](docs/server.md)), which the desktop app connects to as a client; each installation keeps its sign-ins and read-only copies of the campaigns it opened.

The default Nocturne workspace uses RodeoPokemon's dark purple palette, a compact navigation rail and a toolbar with campaign, connection and separate host/GM status. Creation, progression, training encounters and battles retain their existing workflows. Version 0.34.0 uses protocol 35 and retains database schema 4; all room clients must use matching builds.

## Run

Prerequisites: Windows 10/11 x64, Node.js 24+, Rust with the MSVC target, Visual Studio C++ Build Tools, and WebView2.

```powershell
cd Y:\PokeVerse\PokeVerse
npm.cmd ci
npm.cmd run catalog
npm.cmd run desktop
```

The existing `../Pokerole-Data` directory must remain available when generating the catalog. The built application bundles its catalog and sprites and does not need that directory or the internet at runtime. Application-owned supplemental species images are tracked in `assets/species` and verified/copied during catalog generation; image sources and credits are recorded in [the M4-A01 review](docs/M4-A01-SPECIES-ASSETS-CHECKLIST.md).

```powershell
npm.cmd run build:ui      # frontend only: catalog, TypeScript, Vite
npm.cmd test
npm.cmd run test:rust
npm.cmd run build:client  # the desktop app and its Windows installer
npm.cmd run build:server  # the headless server, collected in release/server/
```

The repository holds two applications: `apps/desktop` (the client: React UI in `src/`, Tauri shell in `src-tauri/`) and `apps/server` (the headless server). They share `crates/core` (rules engine), `crates/protocol` and `crates/client`, the `rules/` data and the generated catalog in `resources/`. Each build compiles only its own application.

The Windows NSIS installer is emitted under `target/release/bundle/nsis/`. It is configured to include the offline WebView2 installer; the packaging machine must download that installer on its first build. The installer is unsigned unless you configure signing for distribution.

Linux x86-64: [build, installation and Windows/Linux room connection](docs/linux-build.md).

## First session

1. Run `pokeverse-server` and create the campaign there (`pokeverse-server create-campaign "Name"`), which prints its join token. For a game on your local network, run it on any computer there, the GM's included, with `--listen 0.0.0.0:39231` and allow that port through its firewall; players then use `ws://SERVER-IP:39231/room`. For the internet, put it behind Cloudflare Tunnel or a TLS proxy and use `wss://`; see the [server guide](docs/server.md).
2. Each player uses Room → **Join with an invitation** with the campaign's join token. The app is built with its server's address (`VITE_DEFAULT_SERVER` in `apps/desktop/.env`, currently `wss://pokeverse.immortalis.com/room`); **Other server…** takes another, for local testing. Afterwards the campaign appears under **My servers** and opens without the token.
3. Appoint the GM on the server with `assign-gm` once they have joined. The server validates every action and rolls the dice; the app only displays confirmed results.
4. With the campaign open, create a trainer in Library, then its Pokémon through the guided steps. Defaults are a Rookie teen trainer, matching starter rank, Happiness/Loyalty 2, and zero Training Points. Preview shows baselines, allocations, modifiers, unused points and derived resources. Characters are saved on the server inside the campaign: the GM and your other devices see changes as you make them.
5. Progress through named operations. Rust calculates budgets, prices and resulting sheets, and the server applies them. Changes that need the GM (awards, narrative permissions, inventory, healing, exceptional abilities) become **Ask the GM** requests, accepted or rejected in Room; the GM can also apply them directly with **Adjust a character**. The GM awards Training Points to a trainer's pool; use Library's **Training Point pool** to distribute them one-for-one to that trainer's Pokémon. See [Training Points](docs/training-points.md).
6. In Battle, the GM registers the full Pokémon roster, assigns sides, sets active slots (default three per side), and marks the starters. Reserves remain registered without acting or being targeted. Roll initiative, select a learned move, and use automatic accuracy. After resolving reactions, roll automatic damage; the server computes dice and updates HP. Owners or the GM can switch with their trainer's conscious reserves, including replacements for fainted Pokémon. See [registered battle teams](docs/battle-teams.md).
7. End the battle and issue rewards. Pokémon in a battle cannot change until it ends; their HP, Will and lasting conditions then carry over to their sheets.

GM opponents are the GM's own characters in the campaign: create a trainer and its Pokémon in Library like any player. The GM approves changes to their own characters directly. A character belongs to one campaign.

**Offline, the app is read-only.** If the server drops, a banner shows the reconnect attempts with a countdown and **Try now**; a server running another protocol, catalog or rules engine stops the retries and shows "Update needed", naming what differs. Room → **View a saved campaign offline** shows the last saved view and when it was last updated, and **Delete saved copy** removes one from this computer; the compendium works offline. Every change needs the server. Campaign views carry the most recent 100 events: the battle log loads older ones on request, and the History page reads each character's history from the server.

## Training encounters

Open **Training encounters** after selecting a campaign in Room. The appointed GM privately generates and edits a habitat-based horde, reveals it, then confirms captures and manual Training Point awards. Victory is assumed; this does not start a battle. Captured Pokémon reuse the creation rules and join the campaign as their owners' characters. The GM's drafts are private notes on that computer and can be prepared offline; revealing, resolving and cancelling need the server. Existing campaigns require explicit catalog adoption. See [the workflow and persistence details](docs/training-encounters.md).

## Tabletop

Open **Tabletop** with a campaign open to share a map live with everyone connected. The GM prepares scenes privately (map, grid and tokens from campaign characters, catalog species or uploaded images) and shows one; players drag their own tokens and Alt+click to ping. Hidden tokens and unshown scenes never leave the server, and with fog of war the GM uncovers areas as players discover them: the GM's tokens under fog never reach players, while the party's stay visible. The map is visual only: fights stay in Battle, where a linked token's HP comes from. The tabletop is online only and saves nothing on your computer. Servers behind nginx need its `/assets/` block. See [the tabletop guide](docs/tabletop.md) and [its acceptance checklist](docs/tabletop-acceptance.md).

## Implemented

Headless battle verification: run `npm run test:3v3` for the complete gym encounter and real localhost host/client replay, without launching the desktop app. See [scenario coverage and test isolation](docs/headless-3v3.md).

- Guided trainer/Pokémon creation and legacy review; eight ranks, trainer age bonuses, species baselines/limits, rank allocation totals, skills, socials, Happiness/Loyalty and derived HP/Will/defenses/initiative/move capacity.
- Rank-up, free unused allocations, priced retraining, move learning/replacement/forgetting, pre-evolution recall, over-ranking, TM/TR consumption, evolution preparation and completion, validated and applied by the server. Narrative permissions and awards require campaign-scoped GM approval.
- Ordinary available abilities are distinct from the selected battle ability. Huge Power/Pure Power use permanent modifiers without consuming points; conditional abilities use reviewed battle definitions where supported. Encounter ability and rules profile are frozen.
- All 1,200 species/forms and 892 moves in the supplied v3.0 data, plus abilities, items, natures, and local sprites.
- Catalog validation, persistent progression history, bounded fields, species attribute maxima, move/ability references, and trainer ownership relationships.
- SQLite storage with versioned migrations and backups on the server. Each computer keeps a cache of the campaigns it saw (shown read-only offline), consistent backups and same-identity restoration.
- Host-authoritative persistent campaigns, authenticated reconnect credentials, up to eight remote players, ordered revisions, atomic command receipts, and automatic reconnect with snapshots.
- Characters stored on the server per campaign, with each character's history and the campaign history read in pages; duplicate-command protection for every change.
- Multiplayer manual battles with multiple combatants, targeting, learned-move checks, host d6 rolls, resource changes, conditions, action/reaction tracking, initiative adjustment, GM explanations, and completed battle records.
- Registered Pokémon teams with configurable 1–6 active slots per side, reserves, owner/GM switching, fainted replacements, Trainer Area switching costs, next-round availability, persistent deployments and rollback.
- Unacknowledged room commands retained in the frontend until retried with their original IDs, including after app restart.

## Verified core rules and remaining coverage

The supplied `POKEROLE COREBOOK 3.0 RULING.pdf` and `POKEROLE COREBOOK 3.0 POKEDEX MASTER.pdf` are now the rule references. See [the rule coverage matrix](docs/RULES.md) for page references, implemented formulas, and remaining work. The PDFs are not bundled into the installer.

New campaigns use engine `0.24.0-core`: explicit turns, multi-target attacks with shared damage dice, field-effect records, area Clash, Cover an Ally, Evasion/Clash, Will spending, structured major statuses and reviewed effects. Shared Rust calculations retain ordinary damage, defenses, STAB, critical bonuses and flat type adjustments. Reviewed Champion sheets inherit Master battle bonuses. Legal creation/progression recalculates permanent derived resources while preserving wounds and spent Will.

Existing campaigns retain `0.9.0-core`, `0.8.0-core`, `0.7.0-core`, `0.6.0-core`, `0.5.0-core`, `0.4.0-core`, `0.3.0-core`, `0.2.0-core` or `0.1.0-manual` until the appointed GM upgrades between battles. Previous battle records remain readable. Matching 0.17.0 builds, protocol 18 and catalog hashes are required. This update adds defaulted JSON fields and leaves user database schema 4 unchanged.

**Coverage is explicitly partial.** Reviewed special-move families, weather/terrain/temporary typing and 224 automated or partial ability scopes are supported. Bide's ambiguity, Snatch decoys, persistent Shadow Force recovery debt, transformations and the remaining ability dependencies are explicit. Trainer-target damage, lethal wounds and automatic Will recovery are excluded. See [rule coverage](docs/RULES.md), [special moves](docs/battle-special-moves.md) and [machine-readable coverage](rules/coverage.json). Full catalog verification remains open; field-level review reports are generated under the workspace's `outputs/rule-coverage/`.

## Battle configuration and recovery

Server validation runs automatically; the host player never needs to approve individual commands. Players can roll accuracy for their own Pokémon directly. New core battles enable automatic rule enforcement. The GM can toggle it in Battle → Battle configuration & recovery with an explanation. On enforces the supported fainted/learned-move/repetition/five-action checks, including turn/reaction sequencing. Structured actions are required while automatic validation is enabled. Off permits rule exceptions while keeping ownership, GM permissions, command receipts and numeric bounds. Turning it off does not implement unsupported move effects or formulas.

The GM can roll back the last battle step, repeatedly up to 20 stored steps. Recovery includes rolls, rounds, configuration and combatant adjustments. Original dice, events, command receipts, host and GM identities are retained; rollback is recorded as a new event with a new campaign revision. Retrying an undone command does not reapply it. Ending a battle is final and discards its rollback steps; starting a battle, changing characters, awarding rewards or upgrading rules also clears them. Clients see only the next step and how many remain; the steps themselves stay on the server and survive its restarts.

Battle-only corrections can change attributes, skills and maximum HP, and affect subsequent accuracy and initiative calculations. An empty override map restores sheet scores. Existing GM adjustments cover current HP, conditions, initiative and action/reaction counters. Overrides are reasoned, logged and rollbackable. Ending the battle persists HP (capped to permanent maximum) and conditions, without changing permanent attributes, skills or maximum HP.

Trainer XP remains legacy data; trainer rank advancement requires GM-confirmed achievements. Characters marked for review require guided review and cannot enter strict battles until accepted. Automated training-session earnings remain outside this milestone.

Creation and progression use `crates/core/src/creation.rs` for previews, commits and host replay. Prices come from reviewed manual fixtures in `rules/manual-fixtures.json`. The correction layer in `rules/catalog-corrections.json` compares PDF vector dots and rank icons; `rules/catalog-reviewed.json` records visual reviews. Ambiguous forms, overprinted PDF text, missing references and unresolved prerequisites remain visible and require adjudication. Source files are never rewritten.

## Storage and recovery

Tauri uses the Windows application-data directory for `com.pokeverse.desktop` (normally `%APPDATA%/com.pokeverse.desktop`). It contains `library.db` (this computer's identity, server sign-ins, saved campaign views and the GM's encounter drafts), `campaigns.db`, `backups/`, and a bounded `logs/app.log` with diagnostic codes. Tokens and credentials are not logged.

Use Settings → Create backup before experimenting with real campaign data. Restoration requires leaving the room, an explicit replacement checkbox, and a generated backup from the same player identity. A safety backup is created first.

The host's campaign database owns the accepted battle state. Campaign host ownership is independent from the appointed GM and persists across role changes and restarts. Only the host can appoint an authenticated campaign member as GM, including a member who joined in a prior session, or reclaim the role. Changes take effect immediately, including during a battle. The host is an ordinary player when someone else is GM; battle management and rewards require the current GM. If the server is unreachable, shared play pauses and the app is read-only until it reconnects. Rehost the same campaign at the same address and port to reconnect. Room tokens persist across host restarts. There is no automatic host migration. Older campaigns infer their original host from the old GM field until the first appointment pins the host explicitly.

## Architecture

The Rust code is a Cargo workspace. `crates/core` holds the rules engine, domain model and storage with no Tauri or network runtime; `crates/protocol` holds the room wire messages; `apps/server` holds the authoritative room (validation, persistence, WebSocket transport), the engine/room test suites and the headless `pokeverse-server` binary that hosts several campaigns on one port ([server guide](docs/server.md)); `crates/client` holds the room client (joining, live campaign views, reconnects, account requests); `apps/desktop/src-tauri` is the desktop shell, a client only, that adapts Tauri commands onto core and the client. The app never depends on the server crate. See [the authoritative server migration](docs/AUTHORITATIVE-SERVER-MIGRATION.md).

React calls typed Tauri commands. Rust owns database writes, the rules boundary, the room server, and the remote WebSocket connection. Axum runs the host server on Tokio; a per-store mutex serializes campaign mutations. Each accepted command atomically persists the rows it changed (campaign, characters, battle, rollback steps, history) and its receipt, then sends every connection a privacy-filtered patch. Stale revisions are rejected; retries use the original command ID.

Rust/Serde models generate TypeScript contracts through `ts-rs` during `npm run bindings` or Rust tests. Library and campaign databases are separate. The server keeps each campaign's characters, history, battle and rollback steps in their own rows; views carry the 100 most recent events and older history is read in pages. Each database is created at its schema version in one step; one written by an earlier development build is refused, naming the file to delete. Rooms require the same protocol number, catalog and rules engine; the application version may differ.

Normal installations use a single-instance guard. For isolated portable installations or QA, place a `portable-data` directory beside the executable: that installation stores its databases there. Separate portable directories can run simultaneously; an exclusive Windows file lock prevents two processes opening the same profile. Portable mode needs WebView2 already installed.

Source `DexID` and `_id` values collide in a few entries. The catalog adds stable application IDs combining species `DexID` with `_id`, or other entries' `_id` with name, preserving source fields and every form. Settings exposes the 35 missing learnset/ability references detected in the current source data.

Browser `npm run dev` is a visual preview only; SQLite and room operations require the desktop app. V1 has no cloud accounts, relay, tactical map, automatic updates, or public matchmaking.

Pokerole and Pokémon content remains attributed to the source dataset and its original creators; see `../Pokerole-Data/readme.md` for credits.

Automatic damage currently covers Pokémon targets. Trainer combat damage requires GM adjudication; the engine does not assume humans have a Pokémon type.

Reference catalog storage uses a bundled read-only SQLite database, indexed lookups and on-demand detail loading. See [catalog storage](docs/catalog-storage.md) for schema and compatibility details.

## Offline compendium

Open **Compendium** to browse all 1,200 species/forms, moves, abilities, items and natures. Species have Stats, Abilities, Evolutions and Learnset tabs. Related entries open in the detail pane; Back restores the preceding tab and scroll position while preserving the list, filters and page. Missing or ambiguous exact references remain visible. Recorded requirements and metadata warnings are reference information, not character-specific eligibility. Details are queried from the bundled read-only SQLite catalog; this build keeps protocol 32 and user schema 4.

The Stats tab uses a violet corebook-style species card. Filled dots show the corrected species baseline; outlined dots extend to its species limit. Numeric minimum/maximum labels and accessible score descriptions accompany the dots. These are species reference scores, not allocated character points.

Ability automation, triggers and manual boundaries: [battle abilities](docs/battle-abilities.md).

Special moves in 0.15.0: [reviewed behavior, controls and explicit limits](docs/battle-special-moves.md). Healing/shields, fixed and conditional damage, charge, rampage, successive actions, recharge and recoil use host-authoritative Rust resolution. Protocol 16 and matching builds are required; historical battles keep their engine. Trainer-target damage, lethal wounds and automatic Will recovery are excluded.

Targeting/reactions in 0.16.0: [multi-target responses, redirection and controlled replacements](docs/battle-reactions.md). Reviewed abilities and switcher moves use the host engine; protocol 17 and matching builds are required. Pending owner choices, GM rulings and rollback retain stable encounter identities.

Decoys in 0.17.0: [Substitute, Shed Tail and Snatch](docs/battle-decoys.md). Dynamax, all Max Moves (including Max Guard), and Z-Moves are out of scope and remain reference-only catalog entries.

Contact transfers and campaign-scoped 24-hour inheritance are documented in [battle ability transfers](docs/battle-ability-transfers.md).

[Starting multiplayer battlefield](docs/battle-starting-environment.md): the GM chooses day/night, natural weather, terrain, rooms and arena effects before starting a battle. Wild encounters retain their own preparation.

[Scene ability moves](docs/battle-identity-moves.md): Entrainment, Doodle and Core Enforcer use their source-defined scene effects. Shadow Force cross-encounter recovery work is intentionally not scheduled.
