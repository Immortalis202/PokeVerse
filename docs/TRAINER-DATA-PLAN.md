# Gap 4 — Trainer money, appearance and dice

Planning baseline `a703bb4`. These are proposed product decisions. Each numbered batch should include its own tests and commit. The rules audit can proceed independently.

## What a player should see

| Feature | Recommended behavior | Decision to confirm |
| --- | --- | --- |
| Money | Campaign balance visible to owner and GM. GM records income, spending and corrections with a reason. | Should players be able to spend directly? Start with GM control. |
| Portrait | Device-only by default. Allow an owner to share a portrait with campaign members explicitly and revoke it. | Is campaign sharing wanted, or only private backup and transfer? |
| Regional background | Keep the local choice and include it in a personal appearance export. | If consistency across devices matters, sync the region ID privately. |
| Trainer dice | Keep quick local rolls. Offer an explicit campaign roll when connected, visible to campaign members and recorded in the campaign log. | Should any shared rolls be restricted to the GM and roller? |

## Delivery order

### 4A — Make current behavior clear

In TrainerProfile, TrainerBanner, TrainerPortrait, TrainerDice and Settings, replace the ambiguous money dash with “Balance not recorded” while no balance exists. Label local rolls before rolling and in the recap. State which appearance choices stay on this device and what each backup covers. Check a new trainer, an older sheet, an offline campaign and a connected player at 960×650 and 1920×1080.

### 4B — Add the campaign wallet

Add a server-owned balance keyed to the campaign and trainer. Keep an unset balance distinct from a recorded zero. Use bounded whole units, reject negative balances and stale writes, and require a reason and a unique operation ID. Use the existing command and receipt flow. Protect money from sheet edits, imports and trainer duplication. Include authorized balance changes in history and server backups. Filter snapshots, patches, history and event text consistently.

Reuse the amounts in `crates/core/src/combat/scene_ops.rs` and the end-battle processing in `combat.rs`. Offer the GM a review of pending rewards with a single credit per battle and trainer. Preserve a durable source ID before battle data is discarded. Do not parse log text or backfill old receipts that may have been paid manually. Define how rollback cancels unpaid awards and how a GM reverses a settled payment with an auditable correction.

Test an opening balance, expense, correction, unauthorized edit, overlapping GM actions, retry after reconnect, server restart and backup restore. Exercise Pay Day across multiple hits and Make It Rain across repeated targets. Confirm the preview, credited amount and history agree, including after retry.

### 4C — Make appearance portable

Keep existing IndexedDB portraits and localStorage canvas selections readable. Provide a versioned personal export/import for image bytes, fit/crop, position and region. Preview the destination trainer before import because copied trainers have new IDs. Validate size, image type, dimensions and allowed region before replacing anything. Test round-trip to a fresh profile, wrong trainer, corrupt files, removal and storage failure.

If sharing is selected, add upload, removal and permission checks separately. Keep image bytes out of routine campaign patches. Store a versioned reference and fetch the image only for authorized viewers. Include shared images in a tested server restore and invalidate cached access after revocation. Explain that previously downloaded copies cannot be recalled. Never publish existing portraits automatically.

### 4D — Add recorded trainer rolls

The current `Action::Roll` in `crates/core/src/battle.rs` requires a ready combatant. Add a distinct trainer check that works outside battle. Send trainer ID, revision and selected attribute/social/skill keys. Validate ownership, duplicates, custom skills and pool bounds on the server. Derive values from the accepted sheet and use the server dice and receipt path. Reuse DiceOverlay and DiceResults, including individual faces and sum. Show the authoritative result once, including on the initiating device. Do not spend a battle action or silently switch a failed campaign roll to local.

Test combined pools, zero dice, forged or stale selections, reconnect and duplicate delivery. Verify with two simulated players that local rolls leave no campaign event and shared rolls produce exactly one matching event. Inspect whether showing the breakdown exposes hidden stats before choosing the event payload.

## Completion

For each batch run focused Rust tests where server behavior changes, regenerate affected bindings and review protocol compatibility, then run desktop TypeScript, Vitest and relevant browser regressions. Record native multi-device and restore checks separately. No app packaging is required by this plan. A local-only appearance policy can close this gap if clearly labeled and supported by the agreed backup path.
