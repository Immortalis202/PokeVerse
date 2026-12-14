# Desktop UI review results

Review date: 2026-12-14. Recommendation: **fix the draft-loss issue before group use, then complete native/server acceptance**. No P0 involving accepted-state loss, duplicate rewards, unauthorized writes or private-information exposure was demonstrated. This review does not certify those risks absent: real server and native multi-player acceptance remains unverified.

## Baseline and methods

Started on local `main` at `b7788652cc0eeec75f7d3354ba5460f210a2ddb0`. `git merge-base --is-ancestor 05868ff HEAD` exited 0. No tracked changes existed; numerous unrelated untracked audit files were left untouched. During review another batch advanced HEAD to `a476f5351508047ba62f37a5222bbe886f18ea46`. Later rendered checks and final automated checks use that commit. Its changes include server terminology in App and battle controls; the finding sources below (TrainerNotes, TrainerProfile, TrainerBag, api.errorOf, SheetEditor, CatalogView) are unchanged between those commits. The report commit contains only this document and review evidence.

Read AGENTS.md, UI-REVIEW-PLAN.md and server-acceptance.md. No builds, packaging, Clippy, native app launches, live accounts, real saves or backups were used. Browser contexts were fresh, headless Edge profiles with synthetic Ria/library data. Actual CSS viewports were 960×650, 1280×850 and 1920×1080 at device scale factor 1. Screenshot height may exceed viewport height where a full-page capture was used; measured dimensions are in fixture-results.json.

| Verification | Initial b778865 | Final a476f53 |
| --- | --- | --- |
| `node_modules/.bin/tsc.cmd --noEmit -p apps/desktop` | pass, exit 0 | pass, exit 0 |
| `node_modules/.bin/vitest.cmd run --config apps/desktop/vite.config.ts` | pass, 46 files / 211 tests | pass, 46 files / 211 tests |
| Vite preview with generated catalog | pass, ready on 1420 | rendered checks used 1421 |

Sandbox-launched Vite was inaccessible to the external browser; a loopback-only Vite instance and isolated headless Edge outside the process sandbox resolved access. The in-app browser also timed out on localhost. These are environment limitations, not product findings. Final evidence excludes failed exploratory locator runs.

Methods: **preview** means the real App browser sandbox; **fixture** means real React components and app styles, with explicitly simulated responses; **source** means inspected implementation; **tests** means the command above. Fixture balances, error responses and battle stages cannot prove authoritative rules, persistence, real reconnect or privacy enforcement.

## Prioritized findings

### UI-01 — P1: navigating away silently loses a Notes draft

- Role/state: owner editing biography or journal, Library open; reproduced in preview at 960×650. Campaign exposure follows the same component lifetime in source.
- Reproduce: Notes → Edit sheet → enter an unsaved journal marker → Compendium → Library → Notes. Also changing the selected trainer remounts TrainerProfile by its key.
- Expected: retain the draft per character, or ask whether to discard before navigation.
- Observed: the editor is closed and the marker disappears without warning. Switching Overview ↔ Notes alone preserves the draft. Save and explicit Cancel work.
- Impact: lengthy unsaved session notes can be lost during ordinary reference lookup. This is draft loss, not a demonstrated loss of an accepted server change.
- Evidence: [returned Notes screen](ui-review-evidence/F01-notes-draft-lost.png), [before input](ui-review-evidence/F01-notes-draft-before.png), [draft results](ui-review-evidence/draft-results.json); the reproduction is in the preview/check sequence described below. The earlier saved state is [here](ui-review-evidence/02-notes-saved-960.png).
- Likely source: App.tsx conditionally mounts Library and keys TrainerProfile by campaign/trainer; TrainerNotes.tsx keeps the original only in component state and edits in uncontrolled inputs.
- Fix: preserve drafts keyed by campaign/trainer or introduce a dirty-state navigation guard, including trainer and campaign switches.
- Retest: enter a long journal, switch page and trainer, return, reject a stale save, reconnect, then explicitly save/cancel. Confirm each character retains its own draft and no campaign write occurs before save.

### UI-02 — P2: held-item picker offers no pending progress or dismissal

- Role/state: owner, held-item picker open, a transfer awaiting acknowledgment.
- Reproduce in fixture: `screen=held`; Response=delay; Manage held items → select Potion → Give Potion → Escape. Delay is 4.5 seconds.
- Expected: explicit pending status, one request, and a way to leave the picker while the pending command stays protected. Offline state should have a usable Close control.
- Observed: Give/Return/Close are disabled; Escape is prevented while busy; no Saving/Waiting status appears. A response eventually releases it. Disconnecting an idle open picker disables Close, although Escape still dismisses it. These are distinct states; the offline dialog is not completely trapped.
- Impact: a slow/unavailable server appears frozen and mouse-only users lack dismissal while offline. No duplicate command was observed in the fixture (one request).
- Evidence: [pending after Escape](ui-review-evidence/F06-held-pending-escape.png), [offline open](ui-review-evidence/F07-held-offline-open.png), [fixture results](ui-review-evidence/fixture-results.json).
- Likely source: TrainerBag.tsx HeldItemPicker disables Close for `busy || readOnly`, prevents dialog cancel for busy, and has no busy status element.
- Fix: keep dismissal available without canceling the pending operation; show a status message and retain command recovery in App. Close should not be a campaign write.
- Retest: delay, disconnect before and after submission, close via button/Escape, reconnect and retry the original command. Verify a single settled transfer and history event on the real server.

### UI-03 — P2: ordinary JavaScript errors can produce silent failures

- Role/state: any editor using errorOf; directly reproduced with Notes and a rejected Promise containing `new Error(...)`.
- Reproduce: fixture `screen=notes`; Response=js-error; Edit sheet → alter journal → Save changes.
- Expected: the rejection message appears in an alert and the draft remains available.
- Observed: draft remains, saving finishes, but no alert is rendered. Structured server-shaped errors do show their message and preserve input; they are not the failing case.
- Impact: local validation/fetch exceptions can fail without a recovery explanation. Source examples include Error throws in bag.ts and catalogCall.
- Evidence: [silent rejected editor](ui-review-evidence/F10-js-error-silent.png), [extra results](ui-review-evidence/extra-results.json); compare [structured rejection](ui-review-evidence/F04-notes-rejected.png).
- Likely source: api.ts errorOf spreads an Error object; Error.message is non-enumerable, so the returned object lacks message. TrainerNotes then sets an undefined error.
- Fix: explicitly copy/stringify message and preserve structured code/conflicts; add focused coverage for Error, structured AppError and string values.
- Retest: trigger each error shape in notes, held items, TP and battle; verify readable message and retained user input.

### UI-04 — P2: SheetEditor lacks keyboard modal behavior

- Role/state: owner opening Edit profile from the local read-only library.
- Reproduce: Library → Edit profile → Escape. Inspect focus after opening.
- Expected: focus enters the dialog; Escape closes it; closing returns focus to the launcher. Keyboard focus stays inside a modal.
- Observed: Escape leaves the dialog open; focus remains on the underlying launcher. The visible Close button works. Source renders a role=dialog div without initial-focus, focus trapping or Escape handling.
- Impact: keyboard users can navigate the background while an apparent modal is open. Contrast: canvas/held-item native dialogs dismiss with Escape and return focus; roster action menus also return focus.
- Evidence: [read-only workflow](ui-review-evidence/01-sheet-editor-readonly.png), [editor results](ui-review-evidence/editor-results.json).
- Likely source: SheetEditor.tsx overlay/modal structure.
- Fix: use the shared accessible dialog behavior or native dialog with a labeled title, focus trap, Escape and focus restoration.
- Retest: keyboard-only creation/editing at all three viewports, including a rejected save and open read-only workflow; verify Close and Escape independently.

### UI-05 — P2: Compendium navigation resets reference context

- Role/state: any reader, Compendium search Pikachu, following Static and returning.
- Reproduce: search Pikachu → Static → Back (search retained) → Library → Compendium.
- Expected: retain query, selected entry and useful scroll when temporarily checking a character.
- Observed: linked-entry Back returns correctly with Pikachu query; changing top-level page recreates the Compendium and clears the query/selection.
- Impact: users repeat lookups during play; workaround is to finish the reference task before changing pages.
- Evidence: [linked entry](ui-review-evidence/08-compendium-linked.png), [search screen](ui-review-evidence/08-compendium-search.png), preview-results-3.json.
- Likely source: App.tsx conditionally mounts CatalogView; its query/location/history are local state.
- Fix: retain view state above page mounting or preserve the component while inactive.
- Retest: linked entries, Back, page changes, filters and list/detail scroll with long move lists at each width.

## Scenario matrix

A row's pass applies only to the named scope. Any omitted server outcome remains unverified.

| ID | Role / connection / viewport | Method and outcome | Evidence and remaining gap |
| --- | --- | --- | --- |
| 01 | Local owner, before joining; 960 | pass: Library identifies copies on this computer; Room explains invitation/server/token. Fixture blank Notes Name focuses the invalid required field and sends zero requests. | [Library](ui-review-evidence/01-library-960.png), [Room](ui-review-evidence/01-room-960.png), [required field](ui-review-evidence/01-required-name.png). **Unverified**: real join, empty campaign selection, create trainer/Pokémon and accepted sheets; browser connection/creation intentionally cannot establish these. |
| 02 | Owner, preview; 960 | pass: saved biography/journal and Cancel; tab-only draft retention; portrait says saved on this device; canvas and combined Strength 2 + Athletic 2 local 4d6 roll open. fail: UI-01. | [portrait](ui-review-evidence/02-portrait-960.png), [canvas](ui-review-evidence/02-canvas-960.png), [dice](ui-review-evidence/02-local-dice-overlay.png). Library control remains enabled under dice; actual full keyboard reachability during animation unverified. Other-role journal visibility unverified: no live second session or privacy fixture for this sheet. |
| 03 | Owner, preview/fixture; 960,1280,1920 | pass: filtered Squirtle/Abra swap exchanges full slots 6/7 after clearing filter; give Potion, exchange Antidote, return to bag complete in preview; picker Escape returns focus. Archived fixture swap is disabled; action menu Escape returns focus. | [swapped roster](ui-review-evidence/03-roster-swapped-960.png), [detail](ui-review-evidence/03-pokemon-960.png), [archived](ui-review-evidence/03-archived-roster.png). Fixture transfer rejection keeps picker and displays alert. **Unverified**: exact persisted counts across two real sheets, trainer-copy proposal, pending approval/acceptance/rejection and GM review. No copy server fixture was executed. |
| 04 | GM/owner responses simulated; 960 | pass: pool fixture begins trainer=30/Pokémon=0, review shows 20/10, commit settles 20/10 once. Real preview Starly 30→15 pays 15 for Rookie→Standard; next promotion costs 25 against 15 and disables save. | [pool review](ui-review-evidence/04-pool-review-960.png), [accepted](ui-review-evidence/04-pool-accepted.png), [settled rank-up](ui-review-evidence/04-rank-up-preview.png), [unaffordable](ui-review-evidence/04-rank-up-unaffordable.png). **Unverified**: real GM award, spend/history persistence, quick-vs-SheetEditor authoritative parity, history pagination retaining character. Only quick editor's settled browser calculation was exercised. |
| 05 | Owner/GM/observer, simulated battle; 960 and larger | pass: real NextAction displays initiative, incoming Tackle, owner Evade/Pass, GM waiting for damage/effects, Judgment ruling and observer waiting. Rejected reaction remains available with readable error. | [reaction](ui-review-evidence/05-battle-reaction-960.png), [observer](ui-review-evidence/05-battle-observer-960.png), fixture-results.json. **Unverified**: one actual complete turn, declaration/targeting/accuracy, dice-log agreement, log scrolling and opponent HP/equipment visibility in rendered full BattleView. Stages were supplied, not produced by the engine. |
| 06 | Owner/GM/observer, simulated advanced states; 960 | pass within NextAction: API preview rejects clash, so it is absent; Judgment names GM; switching fixture queue to empty removes incoming reaction controls. Automated battle tests pass. | [Judgment](ui-review-evidence/05-battle-judgment-960.png). **Unverified**: full 3v3, multi-target interactive response, fainted replacement, real GM rollback and stale choice removal throughout all panels. Fixture has several combatants/slots but is not a completed 3v3 battle. |
| 07 | GM and player, connected/offline flags simulated; 960 | pass: player empty campaign waits for reveal; GM generates 200, no-match filter hides cards yet publish command retains the full roster; capture two Pokémon to Maya/second trainer; review shows 2 captures + 40 TP; capture filter preserves totals and reward rows. Victory assumption is explicit. | [private filtered](ui-review-evidence/07-private-filtered-200.png), [revealed](ui-review-evidence/07-revealed-200.png), [outcome](ui-review-evidence/07-outcome-review.png), encounter-results.json. **Unverified**: real publication privacy and accepted rewards/pools on server; fixture only records commands. Encounter review layouts at 1280/1920 and full offline private preparation were not repeated. |
| 08 | Local reader/settings, preview; 960,1280,1920 | pass: search/link/Back, six theme selections apply their expected IDs; settings labels theme local and dice color local/shared on roll; restore has replacement checkbox and disabled confirmation without backup. fail: UI-05. | [settings](ui-review-evidence/08-settings-960.png), preview-results-3.json. **Unverified**: export contents, native file dialogs and restoration. Stopped before destructive confirmation. Settings dialogs beyond inline restore form were not exercised. |

## Four failure checks at each checkpoint

| Check | Notes | TP distribution | Held-item picker | Battle reaction |
| --- | --- | --- | --- | --- |
| 1. Delayed confirmation / second submission | pass fixture: Saving… disabled, one request | pass fixture: Confirm disabled, one request, settled 20/10 | fail UI-02 for progress/dismissal; Give disabled and one request | pass fixture: Pass disabled while execute pending; no server action-count proof |
| 2. Remote change / stale save | pass fixture: draft retained, Save disabled, cancel/reopen latest advice; concurrent current value not shown side by side | pass fixture: review invalidated, amount retained; stale server rejection not separately exercised | pass structured rejection: picker retained and alert; actual concurrent sheet-update trigger unverified | pass structured rejection: error and response controls retained; a real competing reaction unverified |
| 3. Disconnect open / after send / retry | pass offline edit disabled and disconnected rejection retains draft; open-edit disconnect + current-value reconciliation unverified | pass offline notice and blocked review; disconnect after commit/retry not executed | offline-open Close disabled but Escape works; pending cannot dismiss; rejected input recoverable | pass offline disables Pass; owner wording still visible; real disconnect after submission unverified |
| 4. Direct saved snapshot versus loss versus legacy library | source/tests distinguish read-only saved view from connection loss and retain last-update notice; preview legacy view inspected; direct saved snapshot unverified | fixture offline Review disabled with explanation; actual saved campaign unverified | fixture offline trigger disabled; actual saved campaign unverified | fixture offline campaign write disabled; actual saved campaign unverified |

App.tsx source stores an unacknowledged Command in localStorage, disables new actions through pending handling, and Retry original action submits the retained object to api.command. This supports intended ID reuse, **not a rendered or server proof**. Neither settled duplicate history nor post-ack balances after a real disconnect were verified. offline.ts and offline tests provide last-updated/read-only wording; CharacterSession derives desktop write access from availability of send. GM encounter drafts use local preparation APIs, distinct from publish/reward campaign commands; an actual offline preparation session remains unverified.

## Layout and accessibility coverage

- Fixture measurements for Notes, roster (long nickname and archived companion), held dialog and NextAction: all three requested CSS viewports, Dark Violet and Catppuccin Latte, document scrollWidth equals viewport width. This establishes no horizontal document overflow in those fixtures, not full-screen native acceptance. [Latte Notes](ui-review-evidence/layout-notes-latte-960.png), [Latte held](ui-review-evidence/layout-held-latte-960.png), fixture-results.json.
- Preview trainer toolbar/Pokémon detail captured at 960 and larger; larger preview captures include the current profile state and do not replace a full route at each breakpoint. Full dense BattleView/log, Pokémon SheetEditor, encounter review and settings dialogs were not repeated across every viewport; these remain unverified.
- All six themes applied expected theme IDs in a fresh preview. Violet/Latte received component layout checks; other themes received settings spot checks, not contrast certification.
- Required Name focuses correctly, native canvas/held dialogs return focus after Escape, and roster-menu Escape returns focus. SheetEditor fails UI-04. Complete keyboard-only navigation, systematic visible-focus/contrast review and screen-reader testing remain unverified.
- Status cues include explicit Saving…, read-only text, structured error alerts, point balances and waiting-actor text beyond color. Held pending feedback fails UI-02. Local dice was rolled and the Library control remained enabled; this does not prove all underlying controls were physically clickable throughout WebGL animation.

## Reproduction files

Evidence scripts use the existing Playwright runtime at `C:/Users/lmale/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright`, Edge channel `msedge`, fresh contexts and 127.0.0.1:1421. They are audit artifacts, not application code. The component fixture uses real components/styles, including compendium-navigation.css; the synthetic toolbar and Requests counter are harness-only. Battle/encounter fixture definitions were adapted from the existing component tests. Responses include 4.5s delay, accepted, protocol-shaped rejection, disconnected rejection, offline flag, remote revision update and JavaScript Error. Battle stage switches are deliberately synthetic.

From repository root, copy `component-fixture.tsx`, `battle-fixture.tsx`, `encounter-fixture.tsx` from this evidence directory to `apps/desktop/src/.ui-audit.tsx`, `.ui-audit-battle.tsx`, `.ui-audit-enc.tsx`. Create `apps/desktop/.ui-audit.html` containing `<div id="root"></div><script type="module" src="/src/.ui-audit.tsx"></script>`. Start Vite with the plan command, changing port to 1421 to match the scripts. Run `node docs/ui-review-evidence/fixture-check.cjs`, `preview-check.cjs`, `extra-check.cjs`, `encounter-check.cjs` `editor-check.cjs` and `draft-check.cjs` from repository root. Remove only those four temporary harness files afterwards. UI-01's shortest manual reproduction is above; preview-check records linked-reference retention and the broader route. JSON files record the final successful checks; screenshot filenames connect observations to findings. Browser preview edits are session-only. Fixture commit responses update React state and do not execute server rules or create authoritative history.

## First proposed fix batch and acceptance remaining

First batch: UI-01 draft preservation/navigation guard, then UI-03 reliable error text. Both directly affect recovering a user's work. Add tests for navigation between trainers/campaigns and error shapes; verify no premature writes. Commit this as one bounded batch. Next batch: shared accessible dialog behavior for UI-02/UI-04. Schedule UI-05 separately.

Before a real group session, run server-acceptance.md on the actual native clients and server: create trainer/Pokémon in an empty campaign; GM copy/inventory approval and refusal; 30 TP award, distribute 10 and spend with history once; a complete 1v1 and 3v3 turn with second-player privacy; private encounter reveal/rewards; disconnect during each checkpoint, reconnect and original-command retry with exactly one settled change; direct saved offline snapshot and permitted local GM preparation; history pagination; real backup/export/restore on a disposable copy. Native desktop persistence, installation, physical LAN/Internet, firewall/TLS, server restart and account revocation are explicitly not run here. The applicable AGENTS default leaves native testing and packaging to the user.

Design preferences/unconfirmed concerns: no personal visual redesign is proposed. Notes are not labeled private, so cross-role journal visibility requires an explicit product rule and a live privacy check before classifying it as a leak. Settings backup text should be checked against server backup responsibilities; no server recovery claim is certified by this review.

## Final verification

After removing all four temporary application-tree harness files on a476f5351508047ba62f37a5222bbe886f18ea46: TypeScript passed (exit 0); Vitest passed (46 files / 211 tests, 4.24 seconds). No product changes were made by this review.

## Follow-up batch 1 — UI-01 and UI-03

Implemented window-only Notes drafts scoped by current viewer, campaign, trainer owner and trainer ID. Page/trainer/campaign navigation retains fields, errors and pending-save state; viewer changes reset the draft store. Save and Cancel clear only the matching draft. A retained original revision continues to block stale saves; users can explicitly cancel/reopen the latest sheet. Reload/close requests a browser unload confirmation while drafts exist. Drafts are not written to localStorage, IndexedDB or the server before Save. Native desktop close behavior remains unverified.

errorOf now copies message explicitly, including non-enumerable Error.message, while preserving structured code/conflicts for original-command recovery. The UI-02/UI-04/UI-05 changes remain for later batches.

Verification: TypeScript pass; focused tests 3 files/8 tests; full Vitest 48 files/216 tests; isolated headless Edge browser regression pass at 960×650. The browser check exercises real App navigation/cancel and real TrainerNotes fixtures for trainer/campaign/viewer isolation, stale/rejected saves, pending completion after navigation and unload protection. Run Vite on port 1421, then `node scripts/ui-notes-browser.check.cjs` with Playwright available as `playwright` or the module path in PLAYWRIGHT_MODULE. The script creates and removes two temporary harness files and uses fresh synthetic contexts. These checks do not establish native/server persistence or physical networking.

## Follow-up batch 2 — UI-02 and UI-04

Held-item pickers now show pending/offline status and permit Close/Escape throughout. Closing does not cancel the retained campaign command. A synchronous transfer guard and campaign-pending state block repeat writes after close/reopen or component remount; archived restrictions remain. Rejections arriving after dismissal remain visible outside the picker and when reopened. App also surfaces server-command failures globally after the originating component is gone.

SheetEditor now uses a native modal dialog, initial Close-button focus, visible-control Tab wrapping, Escape dismissal and launcher focus restoration. Pending workflow writes are blocked after reopening; completion from a dismissed instance cannot close a newer editor. Error callbacks retain late rejections in App and encounter capture callers. Original App command IDs, persisted pending commands and Retry original action are unchanged.

Verification: TypeScript pass; focused existing editor/equipment tests 2 files/8 tests; full Vitest 48 files/216 tests; batch 1 Notes browser regression pass. `scripts/ui-dialogs-browser.check.cjs` passes actual preview App focus/Escape and synthetic held pending/offline/reopen/remount/rejection/timeout-retry checks, plus editable/read-only workflow focus, background inertness and bounds at 960×650, 1280×850 and 1920×1080. It also checks late rejection after dismissal and old completion while a newer dialog remains open. Run with Vite on port 1421 and Playwright installed or supplied through PLAYWRIGHT_MODULE. The fixture retry reuses its recorded transfer operation ID and settles once; actual server deduplication/reconnect and native WebView keyboard acceptance remain unverified. UI-05 remains for batch 3.

## Follow-up batch 3 — UI-05

The Compendium now mounts on first visit and stays mounted, accessibly hidden, while other pages are open. Search/category/type filters, selected reference, learnset tab/query and related-entry Back history remain in memory. Independent list/detail scroll positions are restored on return, and browser scroll anchoring is disabled in these controlled panes to prevent asynchronous move-card expansion from shifting the restored position. A catalog fingerprint change resets the mounted view so old references are not reused against a new catalog. Reload/restart persistence is not provided.

Verification: TypeScript pass; full Vitest 48 files/216 tests; the previous Notes and dialog browser regressions pass. `scripts/ui-compendium-browser.check.cjs` passes against the actual preview App/catalog at 960×650, 1280×850 and 1920×1080 with fresh profiles. It covers lazy first mount, inactive accessibility visibility, query/category/type filter, selected details, learnset tab/query, related-entry Back after a page switch, independently scrolled detail/list panes, no-results retention and no extra search request on navigation. Start Vite on port 1421 and supply Playwright as the installed module or via PLAYWRIGHT_MODULE. No native WebView, device restart, physical network, changed-fingerprint runtime simulation or sub-900px mobile route was tested.

All five review findings now have follow-up implementations in the three ordered batches. The outstanding native/server acceptance evidence listed above remains required before declaring the group session ready.
