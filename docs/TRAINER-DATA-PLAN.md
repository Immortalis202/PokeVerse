# Gap 4 — Trainer money, appearance and dice

Planning baseline `a703bb4`. Product decisions confirmed 14 December 2026. Each numbered batch should include its own tests and commit. The rules audit can proceed independently.

## Agreed behavior

| Feature | Who can see it | How it changes |
| --- | --- | --- |
| Balance and transaction history | Trainer owner and GM only | Owners edit their own balance. GM can edit any trainer's balance. Pay Day and Make It Rain retain manual receipts. |
| Portrait | Everyone in the campaign by default | Sync across devices. Automatically import an existing local image if the campaign has no portrait for that trainer. |
| Regional background | Owner across devices and GM | Sync the owner's region selection privately. Other players see a default backdrop. |
| Campaign roll (default when connected) | Everyone in the campaign | Server rolls and records the result. |
| Secret roll | Roller and GM only | Server rolls and restricts both the live result and recorded history. |
| Local roll | This device only | Explicit private option, no campaign record. |

## Implementation and verification

The trainer data changes used protocol 122. The combined trainer, campaign and tabletop integration uses protocol 123. Upgrade both client and server together. Older campaigns start with no recorded balances or synced appearance. Server database backups include wallets, portraits, regional settings and recorded rolls. Tabletop map and token images require a separate asset backup. Device-only preferences and local rolls are outside that backup.

- Open the wallet on the trainer profile or Room roster. The owner and GM can set a whole balance from 0 to 999,999,999 with a reason. The wallet shows the previous changes. Battle rewards still require manual entry.
- The owner’s first connection imports existing local appearance when missing. A removal marker prevents reimport after deletion. The server stores a resized portrait (at most 80,000 pixels) and sends it on demand, so a fresh image load requires a connection.
- Campaign and Secret checks use the server sheet revision. The history view shows the trainer, audience, faces and sum. Pool labels and individual ratings stay out of the event. Other players receive a generic activity marker for secret checks to keep history positions stable. Local checks stay on the device.
- Server tests cover wallet and appearance recovery, validation, retries, filtered histories, snapshots and patches. The headless browser check in `scripts/ui-trainer-data.check.cjs` uses synthetic data and mocked transport. Native multi-device testing, including first connection from two existing installations and a live restore, remains outstanding.

## Delivery order

### 4A — Make current behavior clear

In TrainerProfile, TrainerBanner, TrainerPortrait, TrainerDice and Settings, replace the ambiguous money dash with “Balance not recorded” while no balance exists. Label local rolls before rolling and in the recap. State which appearance choices stay on this device and what each backup covers. Check a new trainer, an older sheet, an offline campaign and a connected player at 960×650 and 1920×1080.

### 4B — Add the campaign wallet

Add a server-owned balance keyed to the campaign and trainer. Keep an unset balance distinct from a recorded zero. Use bounded whole units, reject negative balances and stale writes, and require a reason and a unique operation ID. Use the existing command and receipt flow. Protect money from sheet edits, imports and trainer duplication. Include authorized balance changes in history and server backups. Filter snapshots, patches, history and event text consistently.

Keep the existing Pay Day and Make It Rain calculations and manual end-battle receipt in `crates/core/src/combat/scene_ops.rs` and `combat.rs`. Never credit the wallet from battle events. An owner or GM records the amount manually. Show recent transactions to both editors to help avoid double entry.

Test owner and GM edits, unauthorized reads and writes by a second player, simultaneous edits, retries, restart and restore. Verify a battle receipt alone leaves the wallet unchanged. An explicit adjustment should create one private history entry.

### 4C — Sync appearance

Read existing IndexedDB portraits and localStorage canvas selections. On owner connection, validate trainer ownership and use an atomic create-if-absent upload for an existing local portrait. Preserve crop, fit and position. Never overwrite an existing campaign image. Remember intentional deletion to prevent another device from resurrecting an old image. Test concurrent first connections, offline retries, removal and invalid image data.

Validate file type, decoded dimensions, size and region ID. Store a versioned image reference outside routine campaign patches and check campaign membership on fetch. Keep region data separate from the public portrait. Include images and region settings in server backup and restore checks. Verify with two owner devices, GM and another player that only the owner and GM receive the region, including in history and cached views.

### 4D — Add recorded trainer rolls

The current `Action::Roll` in `crates/core/src/battle.rs` requires a ready combatant. Add a distinct trainer check that works outside battle. Send trainer ID, revision and selected attribute/social/skill keys. Validate ownership, duplicates, custom skills and pool bounds on the server. Derive values from the accepted sheet and use the server dice and receipt path. Reuse DiceOverlay and DiceResults, including individual faces and sum. Show the authoritative result once to each permitted viewer. Label the audience before rolling and in the recap. Do not spend a battle action or silently switch a failed campaign roll to local.

Test combined pools, zero dice, forged or stale selections, reconnect and duplicate delivery. Verify with the roller, GM and another player that local rolls leave no campaign event, shared rolls produce exactly one matching event and secret results reach only the roller and GM in snapshots, patches, dice overlays, retries and history. Inspect whether showing the breakdown exposes hidden stats before choosing the event payload.

## Completion

For each batch run focused Rust tests where server behavior changes, regenerate affected bindings and review protocol compatibility, then run desktop TypeScript, Vitest and relevant browser regressions. Record native multi-device and restore checks separately. No app packaging is required by this plan.
