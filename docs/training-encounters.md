# Training encounters (0.6.0)

Use **Room** to connect to a campaign, then open **Training encounters**. The appointed GM prepares and resolves encounters; the server validates and persists every command.

1. Choose a campaign trainer, one or more habitats, rank and size (1–200; default five at the trainer's rank). The tree button on each habitat thumbnail opens its list of eligible Pokémon and forms. Browsing preserves your habitat selection. Generate a mixed horde from the combined pool. A species accepted in several selected habitats enters the draw once. The selection applies to the whole roster, so an individual roll may come from any selected habitat. Each species uses its catalog RecommendedRank. Each rank step away from the encounter rank halves its draw weight. All accepted habitat species remain eligible, and repeated species are separate individuals.
2. Change individual ranks or ordinary abilities, replace species from the habitat pool, reroll, add or remove individuals. **Save privately** preserves the roster on this installation. It does not publish anything.
3. **Reveal to room** publishes the roster. Edits afterward remain private until **Publish roster update**. Players see species, sprites, ranks and habitat conditions; capture previews remain on the GM client.
4. Choose a recipient trainer for each captured individual. Rust generates a balanced sheet and eligible initial moves. **Adjust captured sheet** opens the creation editor for allocations, socials, skills and moves. Species, rank and ability remain tied to the roster; change those in the roster and publish an update first.
5. Enter manual Training Point awards for participating campaign trainers' pools. Zero means no award. Owners then distribute points to their Pokémon in Library. Record a GM reason, **Review outcome**, then **Confirm captures and rewards**. The review displays Rust validation, catalog adjudications and resource changes.
6. Victory is assumed. Captures, rewards and history are committed together. Captured Pokémon join the campaign as their owners' characters and appear in their Library at once.

No battle is opened. Capture dice, balls, combat, automatic reward formulas and automated training sessions are outside this feature. Higher-rank captures are permitted; the rules preview displays disobedience warnings. A GM-confirmed manual award uses the entered amount; the application does not apply an automatic reward formula.

## Offline and reconnect behavior

The GM's saved rosters are private notes on that computer: **Save privately** works offline, and Room → **View a saved campaign offline** reopens the campaign read-only, with when it was last updated, to prepare them. Revealing, updating, resolving and cancelling always need the server. An installation must have joined that campaign at least once to have its saved view.

Published preparation is stored on the host and available to a replacement GM. Capture selections, allocation edits and reward review are transient until confirmation; saved private preparation preserves the roster. Reopening a published encounter allows fresh capture previews. Resolved and cancelled encounters cannot be overwritten or resolved again.

## Catalog and storage

The build reads `../outputs/habitat-review/habitat-list.csv` and `pokemon-habitats-review.csv`. Only accepted `habitat_ids` enter pools. Review decisions, conditional notes, pending assignments and exclusions remain in SQLite provenance. Contradictory accepted rows fail the build. No historical type suggestions or additional rarity weights are applied, and source CSVs are not rewritten.

Catalog compatibility includes habitat data. Existing campaigns may open a room with a changed installed catalog, but shared changes require the appointed GM's **Adopt installed habitat catalog** step. Finish old battles, cancel incompatible published preparations and reject stale proposals first. Prior records remain unchanged. All clients require application 0.7.0, protocol 9 and the same catalog.

Encounter storage introduced schema 3; registered battle teams advance both databases to schema 4. Before these changes, consistent `*-pre-encounters-*.db` and `*-pre-teams-*.db` copies are created. Restoration accepts same-identity schema 2–4 backups; older backups are migrated after restoration. Private rosters and remote campaign caches live in `library.db`; accepted outcomes and command receipts live in `campaigns.db`.

## Validation

Automated checks cover exact CSV/SQLite equivalence, CSV quoting and contradictory decisions, deterministic generation, size limits, separate identities, all eight ranks, permanent ability modifiers, higher-rank warnings, invalid edits, mixed capture recipients, GM replacement, stale previews, restart, backups, atomic failures and duplicate commands. A Windows Rust integration test runs a real host and separate GM client through adoption, publication, capture/reward resolution, reconnect, repeated imports and offline progression.

Native GUI acceptance checklist for two isolated installations: appoint the other client GM; save and reopen private preparation while disconnected; reveal and explicitly update the roster; select mixed capture recipients; edit allocations and moves; inspect final rewards/adjudications; confirm; check the captures appear in their owners' Library at once. Verify no battle was opened and no unpublished roster or sheet preview appeared on the player installation.
