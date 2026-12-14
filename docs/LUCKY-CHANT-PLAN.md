# Gap 5 — Lucky Chant and JSON move coverage

Planning baseline `a703bb4`. Recounting `rules/move-json-audit.json` gives 845 verified, 1 gap, 2 deferred, 44 excluded and 0 unresolved across 892 source identities. Lucky Chant is the gap. The separate `rules/move-card-completion.json` ledger has zero whole-card certifications. Keep those measures separate.

Use [Lucky Chant.json](<../../Pokerole-Data/v3.0/Moves/Lucky Chant.json>), relevant move JSON and recorded group rulings. Keep source files unchanged. PDF review is separate. Run checks and commit each batch before starting the next.

## 5A — Inventory every roll path

Trace server dice generation in `apps/server/src/room.rs`, `rules::dice_count`, combat previews, execution and any secondary draws. Start with `combat/field_ops.rs`, `combat.rs` (`lucky_effect_pool`), `combat/sequencing.rs` and existing A56 tests. Search beyond functions already calling Lucky Chant. Record one row per distinct pool, including zero-dice and mixed actions.

| Required column | What to capture |
| --- | --- |
| Source | Move path/hash, clause or existing ruling, public action and implementation location |
| Roll | Who rolls, who benefits, when the field is active, pool boundaries and success condition |
| Coverage | Preview count, server count, resolution, displayed result, fixture and status |
| Status | Covered, missing, outside scope with reason, or requires a ruling |

Recheck accuracy, reactions, damage, status checks, Lunar Dance and added-effect Chance rolls. Inspect healing, recoil, multi-hit and multi-target effects, item or ability triggers, recurring effects, contests and selection rolls. These are candidates for review. A random selection with no failed face needs a different rationale from a success pool.

## 5B — Settle ambiguous cases and add regressions

Use the JSON clause allowing one unsuccessful die to be rerolled from all the targets' rolls. Preserve existing behavior where supported. Document any decisions still needed before implementing ambiguous cases.

- If one command contains several independent checks, identify each logical roll. Distinguish shared damage from separate targets' rolls and separate item effects from native Chance effects.
- Establish who owns a roll when the acting Pokémon, target and beneficiary differ. Confirm user and allies in range, duration, switching and critical bonus suppression.
- Keep the existing single reroll when spent Chance and Lucky Chant overlap unless a ruling changes it. Check forced versus optional use if rerolling can worsen an outcome. Preserve Storyteller discretion outside battle.

Write deterministic fixtures with the missing behavior demonstrated, ideally through public actions. Include an unprotected control, all successes, one failure, multiple failures, failed replacement, zero dice and mixed thresholds. A 5 succeeds in an ordinary 4+ pool but fails in a 6-only Chance pool. Verify no reroll leaks into an adjacent pool. Keep the committed test suite green by landing failing regression cases with their fixes in 5C if necessary.

## 5C — Implement proven missing cases

Group changes by roll family. Share eligibility, ranges, thresholds and replacement counts between preview and execution. Preserve the existing server randomness and retry model. Ensure dice consumed, results shown and history match. Keep older saved battles on their recorded behavior through the existing engine or block compatibility mechanism. When unresolved semantics remain, record the exact affected path and leave the gap open.

Run focused A56 and affected family tests, then integration cases for protected versus unprotected allies, multiple recipients, critical hits, field expiry, rollback, persistence and retry. Check the displayed recap if the returned dice change. Use the existing headless 3v3 scenario where relevant.

## 5D — Recount and publish evidence

Recheck the source hashes and map every in-scope pool to passing evidence before changing Lucky Chant's result. Update its record, follow-up evidence, aggregate counts and [JSON audit report](JSON-MOVE-AUDIT-RESULTS.md). Preserve original findings and all other card decisions. Recount by source identity and assert that only the intended result changed.

The target is **846 verified, 0 gaps, 2 deferred, 44 excluded, 0 unresolved**. Keep Tera Blast and Tera Starstorm deferred pending Terastallization. Run `npm.cmd run test:moves:inventory` for ledger integrity and record `npm.cmd run test:moves:closure` separately. The latter is expected to remain open while the whole-card ledger lacks certification. Never weaken the gate or promote cards based solely on a successful route.

## Separate follow-up if whole-card certification is wanted

Map existing JSON evidence to the individual clauses of each unchanged source identity. Review missing evidence in the ledger's existing batches, including compound effects and exclusions, and run the closure gate after every required clause has a supported decision. Estimate that work from the unmatched clauses after mapping. Do not count this project or deferred Tera behavior as additional Lucky Chant fixes.

## Completion record — 14 December 2026

5A inventory `7954580`, 5B decisions/fixtures `e730b46`, and 5C implementation `48c982d` are complete. 5D publishes the [71-row disposition map](LUCKY-CHANT-5D-EVIDENCE.json), verifies all 892 unchanged source identities and asserts that only Lucky Chant's result changed. Final agreed-scope totals: **846 verified, 0 gaps, 2 deferred, 44 excluded, 0 unresolved**. Original findings and all other card decisions remain intact.

The 5D A56 suite passes **36/36** (five additional verification-only fixtures, no runtime changes). Inventory integrity passes **5/5**, with 892 cards and 11,833 review units. The separately run closure gate exits **1** because the unchanged whole-card ledger is still `semantic-review-in-progress`, with **zero whole-card certifications**. The closure gate was not relaxed. Native visual/physical-network acceptance, packaging and pushing are outside this completion claim.
