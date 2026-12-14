# JSON Move Audit Results

## Status and scope

The JSON-only semantic audit is complete for all 892 move source identities. It compares the actual source JSON and SHA256 to the application catalog, runtime paths, public action handling, tests, and mechanically relevant `Description` text. No PDFs, PDF pages, printed-review fields, or historical PDF claims were used as audit evidence. The existing semantic-completion ledger and closure gate were not changed; the ledger remains conservative with zero whole-card semantic certifications.

Baseline audit: `3d12e36f669f595046703f0a248040f14d615729`. The current results incorporate the 18 November move rulings and the 14 December Lucky Chant follow-up (implementation `48c982d`). The per-card artifact preserves original findings and records follow-ups separately. Supplied move JSON was not changed.

## Reproducible totals

`rules/move-json-audit.json` has one result per source identity. Its `review_state` distinguishes completed review from unfinished review; every result below has `review_state: reviewed`.

| Result | Cards |
| --- | ---: |
| Verified within agreed scope | 846 |
| Gap | 0 |
| Deferred | 2 |
| Excluded | 44 |
| Unresolved | 0 |
| **Total** | **892** |

Review state: **892 reviewed, 0 not reviewed**. Unresolved results represent individually reviewed, specific conflicts or targeting ambiguities, not pending work. The JSON artifact retains the source path/hash, complete card fields, implementation references, test evidence, and per-card findings.

## Resolved since the baseline

- **Burn Up and Double Shock** — Matching Physical and Special moves have Power 0 for the scene, including after switching and retyping.
- **Chilly Reception** — The user ruled that learning or forgetting this move does not change Cool. Weather and switching remain in scope.
- **Fling** — The user ruled that post-battle item recovery is outside scope. Fling still consumes the held item.
- **Floral Healing, Lunar Blessing, Rest, and Swallow** — The user ruled that these Complete Heals bypass the 5 HP limit and the per-round healing cap. Floral Healing only gets Complete Heal on Grassy Terrain; its ordinary Basic Heal remains capped. Healing prevention and unrecoverable damage still apply.
- **Aromatherapy, Heal Bell, Jungle Healing, Sparkly Swirl, Crafty Shield, Mat Block, Quick Guard, and Wide Guard** — Include the user and living, available allies one slot away on the same side. Encounters without assigned slots include all living, available allies. Sparkly Swirl applies this rule to its cure recipients; its attack targeting is separate.

- **Lunar Dance** — The user faints. Roll its remaining HP in dice; each success heals the chosen next ally by 1 HP. A revived reserve takes the user's slot and action count. A fainted ally that gains no HP remains fainted.
- **Run Away (Move)** — Successful use ends a team fight immediately with no opposing contest. Slotless encounters cannot be ended this way.
- **Sonic Boom** — One typeless damage bypasses defenses, Force Fields, shields, Cover, range, decoys, and damage-preventing abilities.
- **Speed Swap** — Swaps only base Dexterity; applied changes stay with their Pokémon. No damage bonus.
- **Teatime** — Affected Pokémon eat held berries and berries in their linked trainers' bags, without berry effects.
- **Techno Blast** — The GM saves Normal, Fire, Ice, Water, or Electric before the cast. Power stays 5 and ordinary defenses apply. No Drive items are required.

## JSON implementation gaps

None remain within the agreed JSON-only scope. **Lucky Chant** is verified after Gap 5A–5D: the [71-row evidence map](LUCKY-CHANT-5D-EVIDENCE.json) accounts for independent success pools, shared damage, actual thresholds and responsible owners, fixed original recipients, critical suppression, historical compatibility, harmfulness/immunity, and explicit manual/selection/no-roll dispositions. Five verification-only fixtures extend the A56 suite to 36 passing tests; runtime remains unchanged from `48c982d`. Original findings and per-unit pending states are preserved in the per-card artifact, with the resolution appended separately. This does not certify the whole card in the separate semantic-completion ledger.

## Deferred

- **Tera Blast and Tera Starstorm** — Tera-Type behavior waits for Terastallization. Tera Starstorm keeps its separate random target retyping.

## Final rules decisions

| Move | Agreed behavior |
| --- | --- |
| Lucky Chant | One failed die per independent success pool at its actual threshold; one actual replacement across shared damage, including later suffixes. Responsible Pokémon owns the roll. Skip possible increased self-damage unless immunity prevents it. Protect fixed original cast recipients for the scene; Court Change transfers to opposing matching slots, with undefined mapping left to the GM. No critical suppression against ice. Selection/no-roll and unstructured manual cases retain their explicit scope decisions. |
| Belly Drum | Rolls half maximum HP, rounded down, as self-damage dice. Cannot be used if the worst possible roll could faint the user. |
| Bide | Records damage taken by the Pokémon using Bide, without a GM basis choice. |
| Giga Drain | Heals the user. |
| Milk Drink, Soft Boiled | Keep the current battle healing; no out-of-battle automation is required. |
| Mist | Keep existing Attribute protection; no additional Trait protection is required. |
| Bleakwind Storm | Low Accuracy 2. |
| Blizzard | Never Miss in Snow or Hail only. |
| Double Slap | Successive Actions, without Double Action. |
| Follow Me | Reaction 5. |
| Magic Coat | Targets self to reflect eligible incoming effects. |
| Matcha Gotcha | Projectile Move. |
| Shadow Force | Ignore Defenses. |
| Snap Trap | Blocks without ongoing damage. |
| Substitute | No Switcher Move. |
| Triple Arrows | Has High Critical on its own hits and keeps the scene bonus when all three land. |
| Triple Axel | Triple Action: base values, then +1 damage die/−1 Accuracy success, then +2 damage dice/−2 Accuracy successes. |

## Exclusions

The 38 whole-card exclusions are the Max/Dynamax/Z-move cards and Sappy Seed, under the existing exclusions. Six additional cards have excluded results because their applicable clause is lethal wounds: Fissure, Guillotine, Horn Drill, Sheer Cold, Slash, and Stabilize An Ally. For the four fixed-damage attacks, remaining-HP damage is implemented; the additional lethal-wound consequence is outside scope. Stabilize An Ally’s lethal-wound treatment is likewise outside scope. Excluded clauses do not certify unrelated mechanics.

Discretionary narrative or physical-world outcomes remain clause-level exclusions, not automatic application gaps. Reviewed examples include Surf sea travel; Cut/Strength/Teleport; Aqua Cutter, Drill Run, Shadow Sneak; and Dig/Dive/Fly travel prose. Battle mechanics on those cards were reviewed separately. The existing exclusions for automatic Will recovery and discretionary GM decisions remain in force.

## Gap 5D validation (14 December 2026)

- `node scripts/lucky-chant-5d.check.mjs` — passed: all 892 raw source hashes/names and source fields match (using the audit's existing empty-object normalization); 891 other per-card records are identical to `48c982d`; only Lucky Chant changed from gap to verified. Counts are **846 verified, 0 gaps, 2 deferred, 44 excluded, 0 unresolved**.
- `cargo test -p pokeverse-server completion_a56 --lib` — **36 passed, 0 failed, 0 ignored**. The unchanged 5C runtime also has a passing full-workspace run (1,197 tests; four pre-existing ignored) and default-stack engine/WebSocket 3v3 evidence; 5D adds tests and audit evidence, without runtime changes.
- `npm.cmd run test:moves:inventory` — passed: **892 cards, 11,833 review units; 5/5 tests**.
- `npm.cmd run test:moves:closure` — **expected exit 1**, separately recorded: `Whole-card semantic review remains incomplete`, actual state `semantic-review-in-progress`, expected `complete`. The whole-card ledger is unchanged and still has **zero whole-card certifications**. No closure assertion was weakened.
- All 71 roll-inventory rows have an explicit current disposition; direct Lucky regressions and shared inspected adapters with passing family tests are distinguished. The [5D evidence](LUCKY-CHANT-5D-EVIDENCE.json) includes runtime fingerprints and test references. Tera Blast/Tera Starstorm remain deferred. No source JSON was edited.

This verification does not establish native visual or physical-network acceptance and did not build app packages, use PDFs, run Clippy or push.

## Earlier validation (preserved)

- `npm run test:moves:inventory` — passed after artifact completion: 892 source identities and 11,833 review units; all 5 inventory tests passed.
- Source SHA256/name identity validation — all 892 move records matched files under `Pokerole-Data/v3.0/Moves/` and the existing whole-card ledger.
- Earlier `npm test` — frontend suite passed (21 files, 94 tests); 58/59 Node checks passed. The unrelated catalog review fingerprint check failed at `scripts/catalog-review.check.mjs:126` (expected `9abd9a78cfaa697f03b0ea365a43d98c91dcf3d06cee7d11c2cf1afaf26228ea`, actual `dca222851d389c3cc1640f1a857732df7681e10c2d0b67d9029f10e653243fcc`).
- Earlier `cargo test --manifest-path src-tauri/Cargo.toml --lib` — 1,039 passed, 31 failed, 1 ignored. Every reported failure was a reconnect/network test unable to bind a socket under the Windows environment (`os error 10013`, access forbidden by socket permissions); no move behavior test was reported as failing. These environment failures do not establish acceptance of those network scenarios.

The baseline audit did not package, run Clippy, perform native/network acceptance, or push. Follow-up gameplay fixes are listed above.
