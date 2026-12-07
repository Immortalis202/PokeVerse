# PokeVerse UI audit and rebuild handoff

Baseline: `1a77f32`, 20 November 2026. The rebuild should make PokeVerse feel like a shared tabletop companion: each person can see what happened, who acts next, and which controls they need. Build one complete battle flow in the new theme first, then carry its patterns across the app. This is a source audit; visual layout and interaction still need checking in the running app.

## Current screens and priorities

| Area | Source and findings | Rebuild direction |
| --- | --- | --- |
| **Battle — first** | [BattleView](../src/BattleView.tsx) renders the new [Next up panel](../src/BattleNextAction.tsx), then many feature-specific sections before the combatant board and move form. [CoreBattleFlow](../src/CoreBattleFlow.tsx) and the main view still expose parallel action controls. The panel already previews reaction legality, jumps to move selection, and handles damage, effects and round advancement. | Put board, next action, and move composer together. Move advanced controls to contextual sections reachable from the relevant state. Keep the log close without giving it the same visual weight as the current action. |
| **Shell and room** | [WorkspaceChrome](../src/WorkspaceChrome.tsx) has the rail and room-role indicators; [App](../src/App.tsx) owns page selection, room setup and the top-level action handler. Room combines connection, synchronization and [GM review](../src/WorkflowRoom.tsx). | Show connection and the current room persistently. Make Host and Join clear entry points. Separate connection setup from approvals and offline imports. Keep host, GM, and ownership distinct. |
| **Library and sheet editor** | Library is rendered inside App; [SheetEditor](../src/SheetEditor.tsx) combines allocations, skills, abilities, starting moves and a rules preview. | Group the form into meaningful steps with a persistent budget and review summary. Keep invalid allocations, pending validation, and saved versus submitted state distinct. |
| **Compendium** | [CatalogView](../src/CatalogView.tsx) already has categories, search, type filtering and a list/detail layout. [CatalogVisuals](../src/CatalogVisuals.tsx) renders catalog imagery. | Retain this information architecture. Apply new tokens and improve list-to-detail transitions on narrow windows. Preserve search state and back navigation. |
| **Training encounters** | [TrainingEncounters](../src/TrainingEncounters.tsx) contains private preparation, publication, assumed victory, captures and reward distribution. | Surface the encounter stage and the next action. Keep private drafts and published content visibly distinct. Group captures and rewards under one review step. |
| **History and Settings** | Both are rendered in App. Battle also contains a log and collapsible GM recovery controls. | Use one event-row pattern across battle and history. Give routine settings and destructive recovery actions different visual weight. |

## Theme direction

Use the existing dark violet palette as a starting point for a friendly **trainer field journal**: ink surfaces, lavender actions, warm paper accents, and local Pokémon sprites. This is a proposed direction, not a requirement to reproduce a game UI. Define semantic tokens for surfaces, text, borders, action, success, warning, danger, spacing, radius and type. [style.css](../src/style.css) already has root tokens, focus styles, breakpoints and reduced-motion rules. Extend those before replacing one-off styles. Keep text and controls readable in dense screens; use labels and icons as well as color for HP, status, side and turn. Use bundled assets; keep offline operation.

## First implementation slice

1. **Board and turn header.** Show the two teams as rows where the encounter gives them slots. Preserve the saved slot order and leave empty positions visible. Label reserves separately. Show HP, conditions, active Pokémon, round and turn without needing to open a sheet.
2. **One action workspace.** Start with the existing Next up panel. Put move and target selection beside the board; preselect the acting Pokémon for its owner. After accuracy, switch to an explicit waiting view for other players and show the defender’s available actions. Keep Pass distinct. Next show damage, effect resolution and turn handoff. Use plain labels such as “Waiting for Gengar’s trainer.” Show a concise outcome and link to the full log and dice.
3. **Advanced and unusual states.** Provide a path to existing multi-target, copy, charge, field, ability, item, replacement and GM ruling controls. Open the relevant section from the pending state; don't make players hunt through a generic settings drawer. Keep damage modifiers and rollback secondary. Recover gracefully from rejected or stale actions without clearing valid input or looking as if the action succeeded.

## Contracts and acceptance

- Keep Rust/Tauri authoritative. Reuse [api.ts](../src/api.ts), the generated action types, and App’s existing execute path. Use previews for legality where supported and let the host revalidate commits. Treat missing previews or specialized pending states as reasons to link to the existing controls, not to infer legality or change rules.
- Preserve GM/host/player permissions, movement and targeting rules, hidden equipment and private ability information, event receipts, rollback, and saved campaign compatibility. Do not expose private data in shared summaries. Preserve controls for older supported flows until there is an equivalent.
- Check one trainer-versus-GM battle from initiative through next round. Also exercise an ineligible reaction, a reaction pass, multi-target damage, a pending choice such as Judgment, GM override, and a rejected or stale action. Verify the waiting view for a player who cannot act.
- Check keyboard flow, visible focus, readable status text, long names and no horizontal clipping at 960×650, 1280×850 and 1920×1080. Run TypeScript and Vitest; [BattleView.test.tsx](../src/BattleView.test.tsx) already covers role visibility and the Next up stages. Native and multiplayer acceptance are separate.

**Paste into the implementation chat:** Read this handoff and inspect the current worktree. Implement the battle slice first: semantic theme tokens, board, and the declaration-to-resolution workspace. Keep the existing mechanics and advanced controls working. Show a reviewable result and report which roles, states and window sizes you checked before expanding the theme to other screens.
