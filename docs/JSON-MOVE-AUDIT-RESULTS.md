# JSON Move Audit Results

## Status and scope

The JSON-only semantic audit is complete for all 892 move source identities. It compares the actual source JSON and SHA256 to the application catalog, runtime paths, public action handling, tests, and mechanically relevant `Description` text. No PDFs, PDF pages, printed-review fields, or historical PDF claims were used as audit evidence. The existing semantic-completion ledger and closure gate were not changed; the ledger remains conservative with zero whole-card semantic certifications.

Baseline audit: `3d12e36f669f595046703f0a248040f14d615729`. The current results incorporate the 18 November move rulings. The per-card artifact preserves original findings and records follow-ups separately. Supplied move JSON was not changed.

## Reproducible totals

`rules/move-json-audit.json` has one result per source identity. Its `review_state` distinguishes completed review from unfinished review; every result below has `review_state: reviewed`.

| Result | Cards |
| --- | ---: |
| Verified within agreed scope | 828 |
| Gap | 1 |
| Deferred | 2 |
| Excluded | 44 |
| Unresolved | 17 |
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

## Remaining implementation gaps

- **Lucky Chant** — The follow-up adds one failed-die reroll to damage, the remaining status checks, Lunar Dance healing, and supported added-effect Chance pools. Accuracy and reactions already supported it. Other effect-specific pools still need review before the JSON's “all rolls” wording can be marked complete.

## Deferred

- **Tera Blast and Tera Starstorm** — Tera-Type behavior waits for Terastallization. Tera Starstorm keeps its separate random target retyping.

## Reviewed unresolved judgments

- **Belly Drum** — JSON Effect says half the user’s HP; `AddedEffects.FixedDamage` says `MaxHpPercentage: 0.5`, while runtime follows the current-HP prose interpretation.
- **Bide** — The wording says damage received by “the Target” although the move targets the foe. Runtime requires a GM-recorded User-or-Target damage basis outside the user’s house ruling; the two-hit and no-Evasion/no-Clash behavior is implemented.
- **Giga Drain** — JSON Effect says the user restores HP, while `AddedEffects.Heal.Target` is `Targets`; runtime heals the user.
- **Milk Drink and Soft Boiled** — In-battle Basic Heal is supported. JSON also permits out-of-battle ally use but supplies no amount/timing, and the app exposes encounter healing only. This remains a specific scope ambiguity; missing UI alone is not recorded as a gap.
- **Mist** — JSON protects against reductions to Attributes or Traits. The focused test establishes Attribute protection; the supported Trait-reduction interactions are not resolved by the current runtime path.

Eleven catalog departures await a ruling or source correction. The per-card audit records the exact values and override provenance. Bleakwind Storm and Snap Trap were originally counted as verified even though their records flagged these departures; their labels are now consistent with the findings.

| Move | App override compared with JSON |
| --- | --- |
| Bleakwind Storm | Accuracy reduction changes from 2 to −2, consistent with the prose saying Low Accuracy 2. |
| Blizzard | Removes unconditional Never Miss. |
| Double Slap | Drops Double Action while retaining Successive Actions. |
| Follow Me | Uses Reaction 5 instead of Reaction 4. |
| Magic Coat | Targets self instead of the foe’s battlefield. |
| Matcha Gotcha | Adds Projectile Move. |
| Shadow Force | Adds Ignore Defenses. |
| Snap Trap | Drops Ongoing Damage; the prose describes blocking only. |
| Substitute | Drops Switcher Move. |
| Triple Arrows | Drops High Critical. |
| Triple Axel | Changes AccuracyReduction from 1 to 0. |

## Exclusions

The 38 whole-card exclusions are the Max/Dynamax/Z-move cards and Sappy Seed, under the existing exclusions. Six additional cards have excluded results because their applicable clause is lethal wounds: Fissure, Guillotine, Horn Drill, Sheer Cold, Slash, and Stabilize An Ally. For the four fixed-damage attacks, remaining-HP damage is implemented; the additional lethal-wound consequence is outside scope. Stabilize An Ally’s lethal-wound treatment is likewise outside scope. Excluded clauses do not certify unrelated mechanics.

Discretionary narrative or physical-world outcomes remain clause-level exclusions, not automatic application gaps. Reviewed examples include Surf sea travel; Cut/Strength/Teleport; Aqua Cutter, Drill Run, Shadow Sneak; and Dig/Dive/Fly travel prose. Battle mechanics on those cards were reviewed separately. The existing exclusions for automatic Will recovery and discretionary GM decisions remain in force.

## Validation

- `npm run test:moves:inventory` — passed after artifact completion: 892 source identities and 11,833 review units; all 5 inventory tests passed.
- Source SHA256/name identity validation — all 892 move records matched files under `Pokerole-Data/v3.0/Moves/` and the existing whole-card ledger.
- Earlier `npm test` — frontend suite passed (21 files, 94 tests); 58/59 Node checks passed. The unrelated catalog review fingerprint check failed at `scripts/catalog-review.check.mjs:126` (expected `9abd9a78cfaa697f03b0ea365a43d98c91dcf3d06cee7d11c2cf1afaf26228ea`, actual `dca222851d389c3cc1640f1a857732df7681e10c2d0b67d9029f10e653243fcc`).
- Earlier `cargo test --manifest-path src-tauri/Cargo.toml --lib` — 1,039 passed, 31 failed, 1 ignored. Every reported failure was a reconnect/network test unable to bind a socket under the Windows environment (`os error 10013`, access forbidden by socket permissions); no move behavior test was reported as failing. These environment failures do not establish acceptance of those network scenarios.

The baseline audit did not package, run Clippy, perform native/network acceptance, or push. Follow-up gameplay fixes are listed above.
