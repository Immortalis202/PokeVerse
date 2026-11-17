# JSON Move Audit Results

## Status and scope

The JSON-only semantic audit is complete for all 892 move source identities. It compares the actual source JSON and SHA256 to the application catalog, runtime paths, public action handling, tests, and mechanically relevant `Description` text. No PDFs, PDF pages, printed-review fields, or historical PDF claims were used as audit evidence. The existing semantic-completion ledger and closure gate were not changed; the ledger remains conservative with zero whole-card semantic certifications.

Audited repository commit: `3d12e36f669f595046703f0a248040f14d615729`. The tracked worktree was clean at audit start. Existing untracked scratch files were preserved. No gameplay code or supplied move JSON was changed.

## Reproducible totals

`rules/move-json-audit.json` has one result per source identity. Its `review_state` distinguishes completed review from unfinished review; every result below has `review_state: reviewed`.

| Result | Cards |
| --- | ---: |
| Verified | 808 |
| Gap | 17 |
| Excluded | 44 |
| Unresolved | 23 |
| **Total** | **892** |

Review state: **892 reviewed, 0 not reviewed**. Unresolved results represent individually reviewed, specific conflicts or targeting ambiguities, not pending work. The JSON artifact retains the source path/hash, complete card fields, implementation references, test evidence, and per-card findings.

## Confirmed JSON gaps

- **Burn Up and Double Shock** — The audit flagged scene-long Power 0 as incomplete. Ordinary attacks already checked for type removal, but that check disappeared if the user was retyped. The follow-up fix stores Power 0 separately for matching Physical and Special moves, so it persists through switching and retyping. The totals above describe the audited commit.
- **Chilly Reception** — Its Effect includes optional Cool loss on learning and Cool restoration when forgotten. Runtime supports weather/switch behavior only; no move learn/forget score hook exists.
- **Fling** — Description says the item remains in the field for recovery after battle. Runtime consumes a held unit; no post-battle recovery path exists.
- **Floral Healing, Lunar Blessing, Rest, and Swallow** — JSON calls for a Complete Heal (Floral Healing only on Grassy Terrain). The relevant resolver passes `5` to `special::heal`; that routine heals at most the passed amount and does not set HP to max. Other supported cures, stat changes, and healing behavior are recorded separately.
- **Lucky Chant** — JSON allows rerolling an unsuccessful die from all rolls. Runtime reroll paths cover accuracy, checks, and tactics/reactions, but no damage-roll reroll path is wired to Lucky Chant.
- **Lunar Dance** — JSON sets `UserFaints: true`. Runtime reduces the user’s HP by the number of successes rolled but has no generic `UserFaints` handler or explicit assignment that sets HP to zero. Its reserve-recipient path only deploys the recipient when the user happens to faint.
- **Run Away (Move)** — No move handler implements ending the battle with the printed opposing Dexterity + Athletic blocking contest. The only runtime references found are for the distinct Run Away Ability.
- **Sonic Boom** — The one typeless damage and type-chart bypass are implemented. JSON also says to ignore defenses, Force Fields, shields, Cover, out-of-range state, and damage-preventing abilities; ordinary target, shield/cover, and damage-immunity gates still prevent or redirect the hit. A regression confirms a decoy can intercept it.
- **Speed Swap** — Description says damage increases when the user has boosts. Effect/runtime only swap Dexterity; there is no damage bonus or boost predicate.
- **Teatime** — JSON includes berries in Trainers’ bags. Runtime applies to held berries only.
- **Techno Blast** — JSON requires Drive-based type choice, but the supplied item catalog has no Drives, so the prerequisite is not representable.
- **Tera Blast and Tera Starstorm** — JSON requires active Tera-Type behavior for typing, effectiveness, and STAB; the runtime has no Tera state. Tera Starstorm’s separate random target-typing clause is implemented.

## Reviewed unresolved judgments

- **Aromatherapy, Heal Bell, Jungle Healing, and Sparkly Swirl** — Their JSON targets the user/allies in range. Runtime cures all same-side combatants for Aromatherapy/Heal Bell, resolves a selected target for Jungle Healing, and loops over allies for Sparkly Swirl. The encounter has no lane/distance model to define the in-range subset. The findings preserve the supported effects without claiming that every ally is in range.
- **Belly Drum** — JSON Effect says half the user’s HP; `AddedEffects.FixedDamage` says `MaxHpPercentage: 0.5`, while runtime follows the current-HP prose interpretation.
- **Bide** — The wording says damage received by “the Target” although the move targets the foe. Runtime requires a GM-recorded User-or-Target damage basis outside the user’s house ruling; the two-hit and no-Evasion/no-Clash behavior is implemented.
- **Blizzard, Double Slap, Follow Me, Magic Coat, Matcha Gotcha, Shadow Force, Snap Trap, Substitute, Triple Arrows, and Triple Axel** — These have application-owned catalog overrides differing from source JSON. Each card record gives exact differing values and cites `rules/battle-reviewed.json` as provenance and `scripts/catalog-review.mjs` as the override path. Historical printed-source claims were not consulted and do not certify JSON fidelity.
- **Crafty Shield, Mat Block, Quick Guard, and Wide Guard** — Runtime stores shields per combatant; JSON targets allies in range. The encounter lacks a positional distance model to establish the ally subset. No claim is made that all allies are protected.
- **Giga Drain** — JSON Effect says the user restores HP, while `AddedEffects.Heal.Target` is `Targets`; runtime heals the user.
- **Milk Drink and Soft Boiled** — In-battle Basic Heal is supported. JSON also permits out-of-battle ally use but supplies no amount/timing, and the app exposes encounter healing only. This remains a specific scope ambiguity; missing UI alone is not recorded as a gap.
- **Mist** — JSON protects against reductions to Attributes or Traits. The focused test establishes Attribute protection; the supported Trait-reduction interactions are not resolved by the current runtime path.

The 11 catalog departures above remain unresolved pending an explicit ruling or source correction; the JSON-only audit does not judge their historical basis.

## Exclusions

The 38 whole-card exclusions are the Max/Dynamax/Z-move cards and Sappy Seed, under the existing exclusions. Six additional cards have excluded results because their applicable clause is lethal wounds: Fissure, Guillotine, Horn Drill, Sheer Cold, Slash, and Stabilize An Ally. For the four fixed-damage attacks, remaining-HP damage is implemented; the additional lethal-wound consequence is outside scope. Stabilize An Ally’s lethal-wound treatment is likewise outside scope. Excluded clauses do not certify unrelated mechanics.

Discretionary narrative or physical-world outcomes remain clause-level exclusions, not automatic application gaps. Reviewed examples include Surf sea travel; Cut/Strength/Teleport; Aqua Cutter, Drill Run, Shadow Sneak; and Dig/Dive/Fly travel prose. Battle mechanics on those cards were reviewed separately. The existing exclusions for automatic Will recovery and discretionary GM decisions remain in force.

## Validation

- `npm run test:moves:inventory` — passed after artifact completion: 892 source identities and 11,833 review units; all 5 inventory tests passed.
- Source SHA256/name identity validation — all 892 move records matched files under `Pokerole-Data/v3.0/Moves/` and the existing whole-card ledger.
- Earlier `npm test` — frontend suite passed (21 files, 94 tests); 58/59 Node checks passed. The unrelated catalog review fingerprint check failed at `scripts/catalog-review.check.mjs:126` (expected `9abd9a78cfaa697f03b0ea365a43d98c91dcf3d06cee7d11c2cf1afaf26228ea`, actual `dca222851d389c3cc1640f1a857732df7681e10c2d0b67d9029f10e653243fcc`).
- Earlier `cargo test --manifest-path src-tauri/Cargo.toml --lib` — 1,039 passed, 31 failed, 1 ignored. Every reported failure was a reconnect/network test unable to bind a socket under the Windows environment (`os error 10013`, access forbidden by socket permissions); no move behavior test was reported as failing. These environment failures do not establish acceptance of those network scenarios.

No package/build, Clippy, native/network acceptance, gameplay fix, or push was performed.
