# Gap 5C â€” Lucky Chant independent success pools

Implements the [5B decisions](LUCKY-CHANT-5B-DECISIONS.md) against the unchanged [5A JSON sources](LUCKY-CHANT-5A-SOURCES.json). The JSON audit result and aggregate counts are deliberately unchanged; 5D remains separate.

## Behavior and compatibility

`combat/lucky_rolls.rs` builds explicit, non-overlapping success-pool ranges with their threshold and responsible PokÃ©mon. Preview and server count use the same plan that execution validates. Replacement faces are appended to the physical action vector, then applied to one failed face in each eligible pool; original base-vector shape is preserved for existing resolvers. Selection faces are excluded. Both raw physical faces and the conversion to effective base faces are available in the event/history description, so a displayed raw sum is never presented as the success total.

The new saved `MoveCompletionState.lucky_all_rolls` flag is initialized for new battles adopting block A59 or later. Missing serialized flags default to false, so existing encounters retain their original side-wide behavior, counts and effect selection. Adoption is based on the numbered saved block, not equality with the current ENGINE constant, and does not silently turn off at the next engine release. Real `StartBattle` activation and old deserialization/side-mark behavior have executable regressions. Protocol **117** rejects older clients that would compute different counts; generated MoveCompletionState bindings and the desktop fixture include the new saved fields. The internal execution guard is neither serialized nor exported.

New casts store validated original recipient IDs as combatant scopes, including the user. Changes in range, later entrants and substitutions do not grant new marks. Existing GM-confirmed range and rank-limit rules remain in force. Whole-scene protection survives a round boundary and stops providing benefits after battle ends. Court Change maps current protected PokÃ©mon to opponents in matching slots; missing, ambiguous, inactive or slotless mappings require a visible GM ruling. Legacy side-swapping behavior is retained for old encounters. Critical suppression remains defender-based for PokÃ©mon; ice retains its separate critical bonus.

Ordinary Accuracy/reaction/check hooks retain their existing non-additive spent-Chance behavior. Modern zero-die checks reserve nothing. New independent plans cover damage, both Parental Bond lanes, Loyalty prechecks, effect-specific and compound Chance, item/native Chance separation, recipient-owned resistance, helper contributions, recurring Loyalty, responsible-source ongoing/retaliation/hazard rolls and field survival/contests. Self-damage/HP-cost/recoil/crash and ownerless adverse hazards are skipped. The user additionally confirmed that native draining damage must skip a reroll if it could increase later Liquid Ooze self-damage, unless immunity prevents that harm. The same condition is applied to outgoing damage that enlarges native or Life Orb recoil; existing immunity predicates are shared with resolution. Independent outgoing Chance lanes can still reroll. Leech Seed with Liquid Ooze is skipped when the responsible source would actually take the reversed damage; existing indirect-damage immunity is shared with resolution, so an immune source retains its beneficial reroll. Powder now records its caster, so its delayed explosion uses responsible-source protection rather than the victim's mark.

Shared damage records only whether the one actual replacement was spent, separately for independent Parental Bond lanes. If an initial prefix has no failure, its unused reserve is discarded; a later suffix may reserve a fresh face until the one actual replacement is used. No future face is saved in campaign state or leaked through snapshots. A failed replacement still consumes the one reroll. The derived action cap allows at most one extra face per nonempty disjoint pool; the exact plan still determines the count and validates boundaries.


Additional unchanged JSON consulted for the confirmed self-damage edge:
- `Pokerole-Data/v3.0/Moves/Giga Drain.json`, SHA-256 `904b989522981fbc7816853298c776dea1c1f1ea6a9b9bcd243352945b8e9602`; Single Target. The User restores HP equal to half the damage dealt, rounded down.
- `Pokerole-Data/v3.0/Abilities/Liquid Ooze.json`, SHA-256 `b9946a71b13b94c73bb89b18e0014db08d737936eb3ed0c03ab497d3e76ade94`; If this Pokemon is hit by a Move that would asborb it's vital energy (Leech Seed, Mega Drain, Dream Eater, Drain Punch, etc.) it will deal damage to the foe instead of healing
- `Pokerole-Data/v3.0/Items/Life Orb.json`, SHA-256 `9ba93472b0a39848d06d39573850ad6d83e989fcbc912922652fb74cde3a3b13`; A cursed item that promises power. Add the Recoil effect and 2 Extra dice to the damage pool of Physical and Special Moves.

## Executable evidence

The 20 normalized vectors prepared in [5B](LUCKY-CHANT-5B-REGRESSIONS.json) now map to public-action family tests. Their illustrative pool sizes remain separate from the actual formula counts built by the executable fixtures. The tests exercise:

- Ordinary damage and 6-only Chance failure matrices, including a 5, all-success discard, one/multiple failures and failed replacement.
- Helper versus beneficiary ownership; target-owned Hold Hands, Grapple and Ambush; Grudge/Malignant Loyalty; separate ability Loyalty and Accuracy lanes; Parental Bond and successive actions.
- Tri Attack's three independent Chance pools, completion accuracy/stat Chance, special native Chance, item/native separation, Flame Burst's separate splash recipients, and recoil plus native Chance without rerolling harmful recoil.
- Survival and drowning, per-contender weather pools, Effect Spore trigger prefix versus random selection suffix, Quick Draw, Gulp Missile, responsible-source Leech Seed and retaliation, ownerless hazards, Powder provenance and valid-outcome selection exclusion.
- Actual new-battle adoption, fixed recipients/range, switching and old side marks, matched-slot Court Change and manual fallback, critical hits against ice, scene duration, historical serialization and shared prefix/suffix replacement consumption.
- Actual `room::Host` exact physical count consumption, effective-history evidence, persisted reload, duplicate receipt retry before and after rollback, and restoration of the pre-action battle state.

No new ignored regression was added. Existing whole-card certification limitations remain; these tests prove the listed routes and roll boundaries, not all unrelated clauses of every named card.

## 3v3 harness and stack evidence

The unchanged HEAD baseline `e730b46` was temporarily materialized for the eight modified Rust source/test files and run with the same default-stack engine filter. It also aborted with `STATUS_STACK_OVERFLOW` (`0xc00000fd`). A `finally` block restored the exact working bytes. The issue therefore predated this implementation. The harness retains large expected/actual campaign snapshots across nested async script steps; heap-boxing those scripted futures changes storage, not actions, assertions, retries, deadlines or server semantics. No `RUST_MIN_STACK` override or enlarged test-thread stack is used. The new saved fields live behind the existing `Box<MoveCompletionState>` in TurnFlow, so they do not enlarge inline Campaign/TurnFlow or the scripted driver layout. Production dispatch was also moved outside the large legacy transition frame and unprotected battles bypass the Lucky execution frame. Ordinary protected public-action tests and actual Host tests run on the default test-thread stack.

## Validation

- `cargo test --workspace --lib`: **1,197 passed** (core 156, protocol 16, server 1,025), **0 failed**, four existing ignored tests. Default stack; final server suite completed in 103.19 seconds.
- `cargo test -p pokeverse-server completion_a56 --lib`: **31 passed**, none ignored. This batch adds 21 tests beyond the 5B baseline.
- `cargo test -p pokeverse-server scenario_3v3 --lib`: **5 passed**, one existing ignored metrics test; unchanged engine/WebSocket actions, assertions and timeouts. The final full suite includes these scenarios again.
- Desktop `tsc --noEmit` passes; BattleView and DiceResults Vitest checks pass **45/45**.
- `npm.cmd run test:moves:inventory`: **5 passed**, 892 cards and 11,833 review units unchanged.
- Source evidence check: 54 unchanged hashes (51 move snapshots plus the three additional edge-case JSON sources), 51 exact copied move clauses, and 20 fixture-to-test mappings pass.
- Scoped Rust formatting and staged whitespace checks pass. Generated-only changes to unrelated bindings are restored; only the new MoveCompletionState fields and its fixture are retained. Existing hardlink fallback and unused/dead-code warnings remain.

No app binaries/installers/distribution builds, PDF review, native visual acceptance, physical networking acceptance, push or audit promotion were performed. The UI continues to show every physical face; the event description explains effective pool replacements. Native presentation remains the user's acceptance check. Lucky Chant's audit remains open for the separate 5D evidence/recount batch.
