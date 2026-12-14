# Battlefield moves (MOVE-A56)

Original A56 adoption: engine 0.91.0-core. Current app 0.102.0 / engine 0.94.0-core / protocol 117. Older encounters retain their saved blocks; cards stay manual where A56 was not adopted. The completed Lucky Chant behavior below is adopted by new battles through the saved `lucky_all_rolls` flag; absent flags preserve the historical side-wide behavior.

**Fire Pledge.** For 4 rounds (not restarted while active), every grounded combatant on the battlefield, including later entrants, takes the round-end ongoing roll of 2 Fire-type dice, ignoring defenses, through the existing tick controls. Combatants immune to Ground (not grounded) are unaffected.

**Water Pledge.** For 4 rounds, every Chance pool on the battlefield gains 2 dice, exactly where Serene Grace adds its dice.

**Grass Pledge.** Lowers the Dexterity of those it affects by 1 and installs a non-stacking entry hazard on the foes' side: grounded entrants lose 1 Dexterity, like Sticky Web.

**Mist.** For 4 rounds on the user's side, other combatants cannot reduce Attributes; earlier reductions stay. Screen Cleaner removes it. Trait reductions (such as Accuracy losses) are not blocked.

**Lucky Chant.** For the whole scene, protect the user and original validated allies in range when the cast succeeds; later entrants, substitutions and later range changes do not acquire protection. One failed die of each independent success pool may be rerolled, using its own success threshold (ordinary pools 4+, Chance pools six only). This includes damage/healing, status/Loyalty/resistance checks, helper contributions, ability triggers, recurring effects and field contests/checks where the responsible Pokémon owns the roll. Independent item/native/compound Chance pools remain separate; Effect Spore's random outcome face is not part of its trigger pool. A shared damage roll uses at most one actual replacement, including later additional dice; unused all-success reserves are discarded, and no future result is stored. Spent Chance and Lucky Chant do not add.

Automatically skip a reroll that could increase self-damage, including later recoil or Liquid Ooze damage, unless existing immunity prevents that harm. Ownerless hazards get no replacement. Zero dice, fixed effects, reused outcomes and random selections with no failed face create no replacement; unstructured manual rolls remain with the GM. Critical hits grant no bonus dice against protected Pokémon; ice is a separate target and keeps its critical bonus. Narrative fortune, spirits/curses and outside-battle effects remain at Storyteller discretion.

**Court Change.** Swaps side-scoped battlefield rules and entry hazards (force fields, Tailwind, Safeguard, Mist, Spikes and similar), preserving remaining duration. New Lucky Chant marks transfer to opposing Pokémon in matching slots, retaining fixed recipient identities and whole-scene duration; they do not become automatic side-wide protection for future entrants. Slotless, absent, ambiguous or multi-side mappings require GM adjudication. Battle-wide effects stay. Historical encounters retain their saved side-swap behavior.

Verification: 36 passing A56 public-action tests; [current 71-row evidence map](LUCKY-CHANT-5D-EVIDENCE.json) and [implementation/compatibility evidence](LUCKY-CHANT-5C-IMPLEMENTATION.md). The JSON audit is verified within agreed scope; whole-card semantic certification remains separate and incomplete.
