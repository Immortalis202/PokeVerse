# Campaign workspace for the GM

Design proposal · 15 December 2026 · Baseline [GM workflow review](GM-WORKFLOW-REVIEW.md) at ce98479. The walkthrough below describes the target experience.

## Implementation status

Protocol 122 requires updating the client and server together. Campaign preparation, private notebooks and published entries live in the server campaign database. Existing campaigns get the workspace tables on first use. Backup and restore include these records. Editing requires a connection. Keep the editor open to preserve unsent changes.

- **Today** links to pinned notes, prepared encounters, the last completed battle and the latest published battle recap. Party includes stats, resources, trainer profiles, history and targeted adjustments. Requests shows the proposed result beside the current sheet, warnings and a separate reason for each decision.
- **NPCs and Enemies** support portraits, affiliations, relationships, motivations, linked notes, team editing and wild copies. Reviewed sheets still receive final server validation at launch.
- **Encounters** supports reusable templates and one-off wild opponents. Choose a rank, quantity and exact form, then complete the sheet in the existing editor. Edit each copy independently or save it as a template. A preparation stores a private title, objectives, linked note, instructions, suggested rewards, lineup and field. Only the optional public title goes into the party log. Review the opening lineup and any changed sheets before launch.
- **Manage battle** shows pinned GM notes and accepts quick private notes. Prepared battles show a confirmation with pending actions and consequences before ending. Player resources persist. NPC and wild sheets reset. Open the finished run to award participating trainers once each. Room awards remain independent.
- **Recaps** start as unpublished GM Handouts. The draft uses the public title and round count. Add the outcome and next steps, then explicitly publish. Older runs without that metadata start with a generic draft. Runs record participants, completion and credits. They do not store a replay.
- **Private notes** support tags, session labels, places, pins and links to campaign records. The inline Markdown preview accepts bold, emphasis and code. Only selected text enters a new handout preview.
- **Journal** separates GM Handouts from Player Journal. Handouts support text, image preview and unpublished drafts under Archived or withdrawn. Local images and NPC portraits are converted to JPEG with a maximum long edge of 640 pixels to fit the current workspace record limit. Personal notes are author-only. Sharing creates an independent party copy. The author can withdraw it and the GM can hide it.

The paired-device and narrow-window walkthrough below remains outstanding. The existing Training workflow stays separate. Automatic generation of a complete legal wild build and post-battle captures are outside this implementation.

## An evening at the flooded pass

Before the session, the GM creates Mara, a ranger with two Pokémon. They add a private note about why she has blocked the pass, prepare a wild ambush and save a possible duel with Mara. Neither encounter appears in the players’ roster.

During play, the party persuades Mara to help. The GM moves her to the party’s side in the ambush, leaves the duel unused and opens Battle with the selected teams and weather filled in. The unrevealed reserve and the reason Mara blocked the pass stay private. The GM can open the pinned note during initiative without leaving Battle.

Afterward, the GM records the outcome, awards each participating trainer once and publishes a short GM handout about the reopened pass. Next week, Mara still has her squad and history. The GM can run the ambush again with fresh wild opponents.

## Navigation and daily use

Add **Campaign** to the sidebar for the appointed GM. Open on **Today**, with the last session recap, pinned notes, prepared encounters, party condition and pending requests. Resume an active battle first. Provide quick actions for a new NPC, wild opponent, encounter and note. Keep the current campaign name and GM role visible. Everyone gets **Journal** with two tabs, **GM Handouts** and **Player Journal**. The GM can publish handouts from Campaign.

| View | What the GM can do |
| --- | --- |
| Party | Browse by player → trainer → squad. Inspect the existing profile, bag, moves, resources and history. Open a correction or award with the target already selected. Review requests with changes, warnings and a reason per decision. |
| NPCs | Start with a name and short description. Add portrait, location, affiliation, tags, motivation, relationships and linked notes as needed. Add a battle sheet and Pokémon only when useful. |
| Enemies | Find hostile NPCs, reusable wild Pokémon and groups. Filter by species, rank, tag or location. Add a group to an encounter or create an independent copy. |
| Encounters | Prepare a fight, review participants, launch it, inspect prior runs or duplicate the setup. Keep a shortcut to Training encounters for assumed victories and captures. |
| Notes | Search private notes by title, text, tag, session or linked record. Pin today's notes and capture a quick thought during combat. |
| GM Handouts | Draft and preview what players will see. Publish clues, letters, maps with captions or session recaps to the party. |

Room continues to handle joining, devices and connectivity. Reuse its approval and reward actions in Campaign. History remains the record of accepted changes. At narrow widths use a list followed by a detail view with Back restoring filters and scroll. At wide widths keep the list beside the selected record.

## Creating and reusing opponents

**Enemy is a role in a scene.** A rival can later be an ally without a second sheet. An NPC may have a default attitude for browsing. Each encounter independently assigns sides and starters. GM-created records belong to the campaign and remain available after GM reassignment. They stay separate from the GM’s personal Library.

- For a recurring trainer, reuse the trainer editor and roster controls. Add Pokémon by species and exact form, choose rank, ability, moves, stats, equipment and current resources. Allow incomplete drafts. Show battle eligibility and missing choices beside each member.
- For a one-off opponent, begin with species, form, rank and quantity. Suggest a legal build using the existing creation rules where possible. Show unresolved choices and let the GM edit each individual. Save as a template only on request.
- A group can reference several trainers and wild templates. Each wild instance gets its own identity, resources and item units. Damage to one cannot change its siblings or the template. Copying a trainer creates fresh identities and omits past rewards, private notes and history by default.
- Archive records instead of breaking old links. If a prepared fight references an archived record, show what needs replacing. Never silently substitute a different form or trainer.

## Prepared encounters

**Draft → Ready → In battle → Completed** applies to a single run. Reuse the preparation through **Run again**, which creates a new run with its own results and reward record. A GM can shelve an unused draft or return it to editing. An active run follows Battle’s existing recovery and end rules.

1. Give the scene a private title and optional player-facing title. Choose the party now or leave open slots. Add NPC squads, individual enemies or groups. Set sides, starters, reserves, active slots, time, terrain, weather and other supported effects.
2. Link private instructions, objectives and suggested rewards. These are reminders for the GM. Show a player preview for the initial battlefield, including exactly which names and portraits are visible.
3. **Review and start** refreshes live sheets, compares revisions and highlights changed HP, conditions, moves, equipment, missing participants or incompatible rules. Block invalid starts with a link to the affected entry. Changing a participant after review requires another preview. Preparing a scene never locks player sheets.
4. Confirm once to start through the existing battle engine. Validate again on the server and create the run and battle together. A failed launch leaves the preparation intact. Retrying the same launch returns the same battle. Only one battle can be active.
5. The GM controls NPC and wild turns, reactions and replacements. Players control their own combatants. Reveal opponents on deployment. Keep undeployed identities, plans, unused teams and private sheet details hidden. Record only information actually revealed in the player-facing battle record.
6. Before ending, show pending decisions and consequences. Preserve existing player HP and condition writeback. **Reset recurring NPC teams after every battle.** Each run starts from the saved pre-battle build. Discard battle damage, conditions, spent Will, item use and temporary changes on completion. Preserve the NPC, team composition, deliberate edits outside combat and run history. Do not duplicate transferred items into permanent player inventories. Require an explicit GM grant for permanent loot. A reconnect or rollback during combat never resets the team. Keep the finished run linked to its preparation. Award TP through existing trainer pools, track recipients and amounts already applied, and offer a recap draft. Finishing never automatically publishes notes or grants suggested rewards.

Training encounters keep their current assumed-victory resolution. A future **Use as battle draft** action could copy selected wild individuals into an independent preparation. It must grant no captures or rewards during the copy. Post-battle capture rules need a separate decision.
## Private GM notes and two journal tabs

Notes are GM-only by default. Give each note a title, Markdown body, tags, pins and links to sessions, characters, places and encounters. Show saving, saved, disconnected and conflict states. Autosave while connected. Preserve unsent edits in memory during a disconnect and offer comparison on reconnect. Warn before discarding unsaved edits. Allow recovery of archived notes.

### GM Handouts

Only the GM publishes here. Everyone in the campaign can read published handouts. Support text first, then explicit image uploads with a player preview for maps and props. Use **Draft handout** to open a separate editor. Start blank or copy only selected text. Never include a private note title, hidden links, embedded records, attachments or backlinks automatically. A GM can write a recap in advance, preview the public text and publish it later. Editing the original note never changes a published entry. Mark edited entries and allow withdrawal from the live feed. Copies already seen or saved by readers cannot be recalled.

### Player Journal

Each player writes their own session notes, theories and reminders. **My notes** and **Shared with party** are filters within this tab. The proposed default keeps personal drafts visible only to their author, including when the GM inspects that player’s character. Store them by campaign and account so they follow the player across paired devices. Keep the existing trainer biography and character journal intact.

**Share a copy** opens a preview with author, session, title and selected text. Only confirmation creates a party entry. Later personal edits stay private. The author can edit or withdraw their shared copy. The GM can hide a shared entry without editing the author’s words. Other players can read it. Search and links respect these audiences. A new GM inherits campaign preparation and handouts, never someone else’s personal notebook.

For example, the GM publishes a ranger’s letter in Handouts. A player privately writes “Mara may be lying” and shares only “Meet at the bridge at dusk” in Player Journal. The party sees the letter and meeting time. The theory remains private.

## Server and privacy design

- Store GM preparation separately from ordinary campaign snapshots. Fetch summaries and details on demand with server checks for campaign membership and current GM role on every read and write. Use stable IDs, revisions and retry-safe commands. Private typing should not invalidate player battle commands or generate public history events.
- Keep GM preparation out of ordinary offline caches, pending-command storage, logs and player search. For the first release, require a connection to open private prep. On GM reassignment, close private views, clear in-memory drafts and deny further private reads on the former GM’s devices. The incoming GM inherits saved preparation. Existing local training drafts stay device-specific. Verify paired account identity for both paths.
- Include saved preparation, NPCs, handouts, personal and shared journal entries and run results in server backup and restore. Support campaigns with no preparation yet. Check schema compatibility explicitly before rollout and version changed protocol contracts. Personal privacy applies to in-app access. Server operators with database or backup access can read stored data. Preserve existing battle history and historical engine behavior.
- [Battle start and end](../crates/core/src/battle.rs) currently read campaign sheets and write back by sheet ID. Use isolated run participants for opponents with explicit links to persistent NPCs. Keep player references live until launch. Snapshot combat inputs at launch and lock conflicting NPC edits until the run ends. Write back player changes once. Discard NPC runtime state while preserving the finished record. Never add private source sheets to the public roster.
- [Team registration](../crates/core/src/teams.rs) requires a same-owner trainer. Add explicit wild participation with separate switching eligibility. Until wild team rules are decided, support wild starters without trainer switches. Preserve existing trainer checks for registered squads. Verify move, equipment and reaction paths that look up a sheet by ID.
- [Privacy filters](../crates/core/src/privacy.rs) and [room reads](../apps/server/src/room.rs) must cover launch, snapshots, patches, portrait lookups, history pages, rollback, finished battles, reconnect and role changes. Use role-based GM control so a former GM retains no authority through combatant ownership. Keep information already seen distinct from current state after rollback.

## Delivery order and acceptance

Each batch gets its own checks and commit. The first usable milestone is a private GM notebook and both journal tabs, followed by playable prepared encounters.

| Batch | Demonstration required before moving on |
| --- | --- |
| 1. Campaign and private notes | GM opens Today, writes and pins a note, reconnects and finds it. Another player cannot discover its title, ID or contents. Reassigning the GM transfers access. Verify server backup and restore. |
| 2. Journal | Publish a GM handout and share part of a player note. Verify another player and the GM cannot read the private original through direct reads, search, history or cached views. Check edit, withdrawal and paired devices. |
| 3. Party and NPCs | Inspect a player’s full squad, review a change with warnings, create a private NPC with two Pokémon, duplicate and archive it. Verify ownership and independent item identities. |
| 4. Enemies and preparation | Create a mixed group, place the same NPC on different sides in two drafts, preview deployment and detect an invalidated roster. Preparation stays hidden and leaves player resources untouched. |
| 5. Battle integration | Launch, retry, switch, resolve reactions, roll back, reconnect, change GM and finish. Demonstrate hidden reserves and correct resource writeback. Run existing combat and multiplayer regressions. |
| 6. Session close | Retry an award after losing acknowledgement, confirm one credit, publish a recap and run the same preparation again. Check fresh wild resources and reset NPC teams. |

For native acceptance, walk through the flooded pass with a GM, two players and a paired GM installation, including a reconnect and a narrow desktop window. Record results separately from automated loopback tests. This walkthrough has not been run.
