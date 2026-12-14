# Gap 5B — Lucky Chant decisions and regression preparation

Baseline: 5A inventory commit `7954580`. Items 1�5 and the ice/Court Change decisions were explicitly confirmed by the user on 2026-12-14. Zero-dice handling, selection/manual-roll exclusions and spent-Chance overlap preserve implementation interpretations and existing conventions; they were not separately user-confirmed. They supersede the corresponding open questions in [5A](LUCKY-CHANT-ROLL-INVENTORY.md); the inventory remains unchanged as the historical source assessment. This batch changes tests and evidence only. Runtime fixes, migration gates and failing regressions land together in 5C.

## Recorded user rulings

1. Each independent logical success check gets one failed-die replacement. A command containing item Chance and native Chance has separate pools; Tri Attack has three; each Flame Burst splash recipient has a separate one-die check. Do not combine pools merely because the server sends one physical vector.
2. Shared damage gets one replacement across the entire shared roll, including any later additional dice. Later suffix draws do not receive additional replacements. Each independent Parental Bond lane remains a separate damage roll; retain existing behavior unless a later explicit ruling changes it.
3. The responsible Pokémon owns delayed, retaliation and hazard rolls. Use its Lucky Chant eligibility, not the command sender or the damaged target. Ownerless hazards get no replacement. Target resistance, Loyalty and survival checks belong to the Pokémon making the check. Help Another belongs to the helper, not the helped ally. If no responsible Pokémon can be identified in saved provenance, keep the exact case visible for GM adjudication rather than guessing an owner.
4. Automatically skip harmful rerolls. In particular do not reroll self-damage, recoil, crash or HP-cost failure faces into damage successes; do not make an adverse environmental Chance check worse for a protected subject. A mixed command may skip its harmful lane while separately rerolling a beneficial outgoing Chance lane. Leech Seed/Liquid Ooze interactions require inspecting actual consequences before classifying a reroll as beneficial. During 5C the user confirmed: skip a draining attack reroll when it could increase later self-damage, unless immunity prevents that harm; apply this to native draining attacks as well as Leech Seed.
5. Protect only the original recipients in range when Lucky Chant is cast. Do not grant the mark automatically to new entrants. Use the existing ally/range targeting convention; do not invent a geometric range. Snapshot concrete recipient IDs, including the user, when the cast succeeds, for whole-scene duration. The exact effect on an inactive responsible source must use the existing deployed/registered policy for that action and be regression-tested; absence from the active side must never transfer the mark to a substitute.
6. Existing range convention is `combat/targeting.rs:245-336`: user is in range; `TurnFlow.ranges[caster]` is the GM-confirmed list, and absence of an entry means unrestricted range. Normal target validity, allied side and rank cap apply. The selected validated cast recipients must be retained across the multi-target queue rather than replaced by the current side membership. This convention is existing source behavior, not an additional user rule that all allies must be auto-selected.
7. Ice is a separate target. Lucky Chant does not suppress critical bonus dice when attacking ice; ordinary critical suppression still applies against protected Pokémon.
8. Court Change transfers Lucky Chant protection to opposing Pokémon in matching slots. This is a new fixed recipient mapping at the time of Court Change, not a lingering permission for future entrants. Slotless, absent, ambiguous or multi-side mappings retain GM adjudication; no automatic grants to later newcomers. Preserve whole-scene duration and provenance in the transferred mark. Do not silently use the old broad side swap for the new semantics.
9. Zero dice get no replacement because there is no unsuccessful face. Random selections with no failed outcome (including unbiased rejection sampling) are outside this success-reroll rule. Unstructured manual rolls remain GM-adjudicated because their Pokémon owner, threshold and pool boundaries are not represented.
10. Preserve the existing single replacement when spent Chance and Lucky Chant overlap; do not add them. Preserve out-of-battle Storyteller discretion. None of these decisions authorizes changing unrelated cards or retrospectively changing old recorded battles.

## Executable regressions landed in 5B

`apps/server/src/combat_tests/lucky_chant_tests.rs`, a child of the existing completion test module, adds four tests through `battle::transition` public actions:

- Ordinary damage compares the protected actor with an unprotected control: all successes, one failure, multiple failures (recover only one), failed replacement, and a 5 as an ordinary success. It checks preview/count agreement and that defender protection does not reroll the attacker's damage.
- Spark's three-die Chance pool compares protected and unprotected public actions: all successes, one failure, multiple failures, failed replacement, and a 5 that fails at the 6-only threshold. The paired damage test makes the mixed threshold distinction concrete.
- Spent Chance plus Lucky Chant reserves exactly one Accuracy replacement; spent Chance alone also reserves one.
- A zero-die Splash effect accepts no faces, reserves no replacement and rejects an unsolicited face. This covers an existing zero-die effect; the currently incorrect zero-die status-check reservation is a separate pending fix.

These tests support already implemented behavior. They do not claim new coverage for missing pools, cast-recipient snapshots, harmful-reroll classification, shared suffixes or Court Change slot mapping.

## Direct missing-path reproduction

A temporary Rust probe built a public `SpecialMove::HelpAnother` for a known allied Tackle user, measured its unprotected count, cast Lucky Chant on the helper, then asserted that the protected count increased by one. `cargo test -p pokeverse-server completion_a56_5b_probe --lib` failed exactly at the expected assertion: actual **9**, required **10**. The baseline pool remained nine; the missing replacement was independently demonstrated through the real action count route. The temporary failing test was removed before this commit, following the plan's requirement to keep the committed suite green and land failing regression cases with their 5C fixes. No current bug was asserted as desired behavior and no ignored test was added.

## Missing-family fixtures for 5C

[20 deterministic vector fixtures](LUCKY-CHANT-5B-REGRESSIONS.json) record public action names, responsible roll owners, pool vectors, replacement faces and required effective results. They are normalized logical vectors, not serialized complete campaigns or passing runtime tests. Each 5C regression must build a valid campaign using the existing family helpers, set attributes to the desired logical pool sizes, then assert counts, effective results, displayed evidence and state through public actions. In particular a listed `expected_reserved_dice` describes only the fixture's listed logical pools; it must not replace actual formulas for adjacent Accuracy/ability lanes.

The fixtures include Help Another, Grudge, Hold Hands, Malignant Chain, ability prechecks, Tri Attack, item/native Chance, recoil/native Chance, Flame Burst, Grapple, Ambush, zero status, survival, contests, ticks, retaliation, Effect Spore trigger versus selection, Quick Draw, harmful costs and ownerless hazards. Apply the full matrix in the fixture header to every changed family, including unprotected control and no adjacent-pool leak. Additional required integration fixtures in 5C are fixed original recipients with explicit out-of-range ally and new entrant controls, returning original recipient behavior, same-roll shared-damage suffixes, matched-slot Court Change plus undefined mapping fallback, critical hits against Pokémon versus ice, field expiry, rollback, persistence/reconnect and duplicate-command retry. The 3v3 scenario is integration evidence only after these families are implemented.

## Implementation constraints carried into 5C

Use one roll plan shared by preview, server count, resolution and displayed evidence; explicitly represent boundaries, thresholds, responsible owner and harmful/beneficial eligibility. Preserve current server randomness and retry behavior. Replacement faces reserved for all-success pools may be discarded, but zero pools must reserve nothing. Do not reuse a discarded replacement in an adjacent pool. New independent replacements can push a valid multi-pool action beyond the current generic 100-face limit (`sequencing::roll_limit`); update validated plan limits with the family rather than silently truncating dice or raising a global unchecked cap.

New recipient identity storage and Court Change mapping must serialize and rollback with battle state. Gate new behavior using the existing engine/block mechanism, preserving older battles' recorded behavior. The old side-scoped A56 implementation remains unchanged in this batch. Do not update the Lucky Chant audit result or aggregate counts until 5D maps every in-scope pool to passing evidence.

## Checks

- Four added public-action tests pass; the focused Lucky Chant filter passes six tests including the two existing direct tests.
- Direct Help Another probe intentionally failed with 9 versus 10, then was removed; it is missing-behavior evidence, not a committed red test.
- Final `cargo test -p pokeverse-server completion_a56 --lib`: 10 passed, 0 failed, 0 ignored (998 filtered).
- `npm.cmd run test:moves:inventory`: 5 passed; 892 cards and 11,833 review units remain unchanged.
- Pending-vector sanity validation: 20 unique IDs, expected reserved counts, matching lane lengths and valid d6 faces. This checks fixture integrity, not runtime conformance.
- `rustfmt --check` on the new test file and scoped staged `git diff --check` pass. Existing incremental-cache and unused-code compiler warnings remain.
- No runtime fixes, source JSON changes, ledger promotion, app build, native acceptance or push in this batch.
