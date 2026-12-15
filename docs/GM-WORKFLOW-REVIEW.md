# GM session workflow review

The [Campaign workspace plan](GM-CAMPAIGN-PLAN.md) covers the missing GM preparation tools, NPC teams, prepared battles, private notes, GM Handouts and Player Journal.

Source review: 15 December 2026, after integrating `origin/main` at `7cd0faf` with the local trainer work. This describes the current code. Native desktop use and a real multi-machine session have not been tested in this review.

## Session walkthrough

| Stage | Current GM path | Review focus |
| --- | --- | --- |
| Setup | The server administrator creates a campaign, shares its invitation and appoints a joined player as GM. The GM opens it from Room as a client. | Is server administration a separate person's job, or does the GM also need a convenient setup checklist? |
| Characters | Players create trainers and Pokemon in Library while connected. Room contains the campaign roster, progression proposals, TP awards and direct GM adjustments. | Can the GM inspect an entire player's trainer and squad easily before approving or correcting it? |
| Training encounters | Choose campaign trainers, habitats, rank and horde size; generate and edit a private draft; reveal; confirm captures and trainer-pool TP awards with a reason; resolve or cancel. | Can the GM prepare privately, reveal at the right moment and finish captures without losing context? Victory is assumed; this flow does not start combat. |
| Battle | In Battle, configure the environment and participants/teams, then start the encounter. The active battle guides actions, reactions and damage; GM controls provide corrections and rollback. | Check setup time, visibility of the next action, manual rulings and recovery. Ending a battle is final. |
| Rewards | Room awards TP to a trainer; training encounters can include awards in resolution. Players distribute trainer-pool TP to their Pokemon in Library. | Keep the distinction between awarding the trainer and allocating to Pokemon clear. |
| Close and recover | History shows accepted character changes and recorded trainer rolls. The desktop retains permitted read-only campaign views offline. Server backups and restoration belong to the server administrator. | Can the GM tell what saved, what awaits acknowledgement and which recovery action is available? |

## Findings to review first

1. **Paired GM devices appear to fail training draft saves and capture previews.** App derives the active player from `campaignPlayers`, allowing a paired installation to act as the GM account. The Tauri `save_encounter_draft` and `preview_capture` commands compare the campaign GM against `store.player_id`, the installation's original identity. When those IDs differ, the shell returns a permission error. Generation itself has no such check, so a draft may appear preparable before saving fails. Source: [desktop commands](../apps/desktop/src-tauri/src/lib.rs), [active identity and campaign roster](../apps/desktop/src/App.tsx). Confirm in native acceptance; no fix included in this review.
2. **The GM lacks a direct full-profile route from the campaign roster.** Library filters characters by the active account's ownership. Room lists every campaign character, with trainer portraits and owner/GM wallet controls, but the main inspection route for another player's sheet is the separate “Adjust as GM” selector. That editor offers award, inventory, resources and bond adjustments. This is a workflow limitation to discuss, not evidence that the underlying character data is absent. Source: [App](../apps/desktop/src/App.tsx), [SheetEditor](../apps/desktop/src/SheetEditor.tsx).
3. **Approval review shows the proposed result without a before/after comparison.** The panel lists the request reason, revisions, resulting cost/resources/stats/moves/inventory, errors and required approvals. It does not render `preview.warnings`. A busy GM must reconstruct what changed and cannot see advisory warnings in that panel. Source: [WorkflowRoom](../apps/desktop/src/WorkflowRoom.tsx).

Review these stages in order with one representative player, trainer and Pokemon. Record actual desktop observations separately from this source assessment. The existing [manual acceptance checklist](server-acceptance.md) covers connection, role changes, retained commands and recovery.

## Integration notes

The incoming branch removes the desktop character library, Sync and character move requests. Accepted characters live only in campaigns; saved views are read-only offline. The previous “Copy trainer and squad” UI used the removed move-request action, so it is unavailable after this integration. The local trainer profiles, Pokemon details, server equipment transfers, squad ordering, notes drafts, portraits, backgrounds, balances and roll visibility remain integrated. The browser sample uses temporary preview sheets, separate from desktop storage.

Protocol 121 identifies the combined message/action contract. Client and server must use matching protocol versions.

## Validation of the integration

TypeScript checking, 225 desktop tests, 61 Node checks and 1,189 Rust library tests passed; four Rust tests were ignored. The Windows reconnect acceptance helper allows up to 20 seconds for status changes, accounting for an in-flight refused TCP connection during restart. Production retry timing is unchanged. Generated account-device timestamps are explicitly typed as JSON numbers in TypeScript. No app packages were built and no native or physical-network acceptance was run.
