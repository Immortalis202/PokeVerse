# PokeVerse desktop UI review for Sol 6.1

Review the merged desktop app from the perspective of a player and a GM preparing for their first shared session. Decide whether the group can play without losing changes, revealing private information or needing someone to explain the next action. Produce findings and a prioritized fix list. Leave implementation for follow-up batches.

## Establish the baseline

- Start on local main containing merge `05868ff` (protocol 116). Record the actual commit and tracked changes. Run `git merge-base --is-ancestor 05868ff HEAD` before reviewing. A checkout of remote main alone may lack the trainer UI. If the merge is absent, identify the available checkout containing it before proceeding.
- Read `AGENTS.md`. Use the current components under `apps/desktop/src`. The November UI handoff describes an earlier layout. Follow [server acceptance](server-acceptance.md) for the current character model.
- Run `node_modules/.bin/tsc.cmd --noEmit -p apps/desktop` and `node_modules/.bin/vitest.cmd run --config apps/desktop/vite.config.ts` from the repository root. Record outcomes separately from screen observations.
- For rendered checks use `node_modules/.bin/vite.cmd --config apps/desktop/vite.config.ts --host 127.0.0.1 --port 1420` with the generated catalog present. The browser preview supplies Ria and a sample library. Browser edits can be temporary. It cannot establish desktop persistence, server authorization or reconnect behavior.
- For inaccessible states use an isolated temporary browser harness with the real components, app styles and fixtures based on existing tests. Simulate delayed, accepted, rejected and disconnected responses. Record how to reproduce the fixtures. Use synthetic data and a fresh browser profile. Leave real saves, accounts and backups untouched. Follow repository defaults for native testing and packaging.

## Review in this order

Start at 960×650. Carry the same trainer through the scenarios where possible. Prepare a GM, an owner, a second player, a trainer with at least seven Pokémon, an archived companion, a long nickname, a held item and a spare bag item. Include an empty campaign and a saved offline view. Treat each risk below as a question to test.

| ID | Exercise | What to look for |
| --- | --- | --- |
| 01 | Open Library before joining, join from Room, select a campaign, create a trainer and add a Pokémon. Try a missing required value. | Is the first action obvious? Can the user tell which character belongs to which campaign, find the invalid field, correct it and see the accepted sheet? |
| 02 | Edit biography and journal. Change trainer, return, then open a portrait, canvas and combined skill roll. | Check save and cancel, draft loss on navigation, and the distinction between device preferences, local rolls and campaign changes. Check whether private content appears in another role's view. |
| 03 | Filter the roster and swap slots six and seven. Clear filters. Give, exchange and return a held item. Request a trainer copy and inspect GM review. | Check full team order, item counts on both sheets, pending approval versus an accepted copy, and feedback after rejection. Try an archived companion. |
| 04 | Award 30 TP as GM, distribute 10 from a zero starting balance, inspect both balances and spend points. Try an unaffordable rank-up. Open History. | Expect 20 and 10 before spending. Compare the quick editor with SheetEditor for costs, blockers and resulting values. Verify that history identifies each accepted change once and older pages retain the chosen character. |
| 05 | Run one trainer-versus-GM turn from initiative through targeting, accuracy, reaction or pass, damage, effects and handoff. Watch as the other player. | At every transition record what just happened, who acts next and which visible control advances play. Check dice and log agreement, inaccessible targets, waiting text and opponent HP or equipment privacy. |
| 06 | Stress battle with 3v3, a multi-target response, an ineligible reaction, a pending choice such as Judgment, a fainted replacement and GM rollback. | Can each role find its available actions without searching unrelated panels? Check that a rejected action leaves a recoverable selection and that stale choices disappear after rollback. |
| 07 | Prepare a private training encounter, filter a large roster, reveal it, assign captures to two trainers and issue rewards. | Compare GM and player views before and after reveal. Check that filtering preserves recipients and totals, rewards go to trainer pools, and assumed victory is clear. |
| 08 | Search the Compendium, follow linked entries, go back, then switch pages. Inspect themes, dice settings, export and restore prompts. | Check selection, scroll and filters. Record which navigation resets are disruptive. Check whether Settings clearly distinguishes local data from server data. Stop before destructive confirmation. |

## Repeat at failure points

Use the notes editor, TP distribution, held-item picker and a battle reaction as checkpoints. Compare these states side by side.

1. Delay confirmation and try submitting twice. Check for visible progress and duplicate requests.
2. Change the sheet from a second session while the first editor is open. Reject the stale save. Check that the user can recover their input and see the current value.
3. Disconnect with a dialog open, then separately after sending a command but before acknowledgement. Check the last-updated notice, disabled campaign writes, ability to dismiss dialogs and the retry path. Verify that retry reuses the pending command ID. Check the settled balance or action count and history for duplicates.
4. Open an offline snapshot directly. Compare it with connection loss and the legacy local library. Distinguish permitted local actions, including GM encounter preparation, from official campaign writes.

Use `App.tsx`, `characterSession.ts`, `offline.ts` and the relevant screen tests to trace discrepancies. If only a fixture returned the expected state, report the UI response and leave real server persistence unverified.

## Layout and accessibility

Repeat the critical route at 1280×850 and 1920×1080, covering the trainer toolbar, Pokémon detail and editor, battle reaction and log, encounter review and settings dialogs. Check actual CSS viewport dimensions at 100% zoom. Use long content, keyboard-only navigation, visible focus, Escape and focus return, readable disabled reasons and status cues beyond color. Check the densest screens in Dark Violet and Catppuccin Latte, then spot-check the other theme choices. Verify that the dice overlay leaves underlying controls reachable.

## Deliverables and completion

Write `docs/UI-REVIEW-RESULTS.md` and link supporting screenshots or short recordings by finding ID. Include the tested commit, commands, fixture setup and a matrix with scenario, role, connection state, viewport, evidence method and outcome. Use pass, fail or unverified. Distinguish browser preview, simulated interaction, source inspection and automated tests. List native desktop and physical network checks separately for the user.

For each finding give the affected role, starting state, shortest reproduction, expected and observed behavior, impact, evidence, likely source location, suggested fix and a retest. Group repeated symptoms with the same cause. Label unconfirmed concerns and design preferences separately.

| Priority | Decision |
| --- | --- |
| P0 | Block play for data loss, duplicated rewards, unauthorized changes or private information exposure. |
| P1 | Fix before group use when a required action is blocked, misleading or has no clear recovery. |
| P2 | Schedule a usability fix when the task can be completed with a workaround. |
| P3 | Optional polish with no material effect on play. |

Finish with a readiness recommendation, the first proposed fix batch and the outstanding evidence needed for a real session. Account for all eight scenarios and all four failure checks, including explicit reasons for any unverified cells. Commit only the report and relevant evidence. Keep application changes out of the review commit.
