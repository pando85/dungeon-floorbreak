# Species death profiles and the defeat event (DEATH-B)

**Status:** implemented as headless domain code and data; **schema 2 since DEATH-D** (cause-class ladders, the `shear` and `blast` classes, the `decapitated` and `exploded` kinds, the llama profile; see [Schema 2 (DEATH-D)](#schema-2-death-d)). The Bevy renderer draws the finishes through the DEATH-C cosmetic presenter (draft PR stacked on this one; see [DEATH-C in the floor 01 scene doc](floor01-scene.md#death-c-cosmetic-death-presenter-and-gore-pool)), which only reads the selected finish id. Not game-feel reviewed. Design source: the monster death-system proposal (`monster-death-system-proposal.md`, merged to `main` with PR #83), sections A to E and "PR B".

## The authoritative defeat event

`CombatEvent::EnemyDefeated` stays the one defeat event (there is no `MonsterDefeated`). It is emitted exactly once per alive -> dead transition by the simulation (a lethal melee hit in `resolve_strike`, the block landing in `step_shore`); never by particles or audio.

| Field | Meaning |
| --- | --- |
| `tick`, `target` | Attempt-local tick and the domain enemy index (not a Bevy `Entity`). |
| `cause` | `DefeatCause::Melee`, `ShoreBlock { player }` (the player who broke the shore), and since DEATH-D `ShoreBlockEdge { player }` (the block's edge across an upright goblin's neck) and `Explosion { charge, player, point_blank }` (an authored QA blast charge). |
| `force` | `ForceTier`: `Routine`, `Heavy` or `Catastrophic`. A melee defeat is `Heavy` when the lethal move launches (the push kick), else `Routine`; the block and its edge are `Catastrophic`; a point blank blast is `Catastrophic`, a blast ring kill `Heavy`. |
| `instigator` | The player whose action is behind the defeat. Melee: the attacker. Block: the player who last hit the target while it lived (a kick that put it under the block), `None` if nobody did. The lethal event stays the block; the earlier actor is kept. |

There is **no gore, intensity or finish field** and none can reach the simulation: the gore preset (default 4 = full; 1 to 3 reduced and accessibility, owner decision 2026-11-18) is presentation-only. `species` is not in the event either: the caller knows it from the target id, and keeping it out leaves the hash alone.

### Replay hash and log format

No existing golden hash changed. The event hash is unchanged for every earlier fixture (the headless script diffs all of them):

* `force` is **not mixed**: it is a pure function of already-hashed data (the move id of the `Hit` on the same tick, or the constant block tier). Guard: the only constructor is `CombatEvent::enemy_defeated`, which derives the tier (a caller cannot pass one), `DefeatCause::derived_forces` lists, by exhaustive match, the tiers each cause may record, `mix_into` `debug_assert`s it, and a test checks every fixture. **Rule:** a new cause whose force is not derivable from hashed data must mix `force`, as a documented hash migration.
* `instigator` is mixed only when the cause does not imply it (implied: Carl's slot for melee, nobody for a block), so a kick followed by a block crush hashes differently from a block alone.
* `Goblin::hit_by` (the source of a block's instigator) is mixed into the goblin state hash only for a player other than slot 0, so a future second player's hit never hashes like Carl's, while every 1P hash is unchanged.
* The `COMBAT_EVENT` line adds ` force=heavy` and ` instigator=N` only when not implied. The one earlier committed log that changed text is `cp01_kick` (its lethal second kick is now `force=heavy`); its `COMBAT_STATE` hash is the same (`docs/evidence/cp01-feel/headless_cp01_kick.txt` and `SHA256SUMS` updated).
* New committed fixture `cp03_kick_block`: a real kick launches the goblin into the shore footprint and the block lands on it (event ended `cause=shore_block credit_player=0 instigator=0` when it was added; after INSTIGATOR-WINDOW the goblin has recovered before the block and the event carries no instigator), final hash after the migration is in `docs/evidence/cp01-feel/headless_cp03_kick_block.txt`.

### Rulings (independent review of PR #94, owner sign-off pending)

* **Instigator window.** Implemented by INSTIGATOR-WINDOW. `Goblin::hit_by` and `Llama::hit_by` (the last hitter, read by the defeat notices and by the audience's environmental bonus and assist award) are cleared when the target returns to `Neutral`: the end of `Hurt`, the end of `Downed` (the get-up) and the Engineer's bonk/recover. A kicked goblin that is still flying or still lying keeps its instigator, so a kick into the block footprint while it is `Launched` or `Downed` still credits the kicker, and `flight_credit()` (a flight slam) is unchanged. `launch_by` already cleared when its flight ends and is untouched. It is deterministic and needs no tuning constant. A goblin pushed into the footprint by a D-03 contact still gets no instigator (contact is not a `Hit`); whether contact chains carry credit stays an owner decision. This was a documented hash migration: the goblin and llama hash mix `hit_by` for players other than slot 0, and the `COMBAT_EVENT` text gains or loses ` instigator=N`. Consequence: the committed `cp03_kick_block` chain (the goblin gets up at about tick 80, the block lands at tick 179) now ends with no instigator; the kick-while-lying case is pinned by `d04_a_kick_into_the_block_while_downed_keeps_the_kicker`.
  * **Species covered:** the goblin (including the Engineer, a goblin kind) and the llama (including the CORRAL llama).
  * **Species skipped, no consumer-read attempt-long last hitter:** the trogs, the pile boss, the Ball and the ENEMY-SLOT Tusklings keep no last-hitter field (a slot defeat is credited from the lethal hit or blast itself). `TrogStep` bait credit, `JamNotice.credit` and the pile boss `credit` name the hero the enemy is currently targeting and are re-chosen on every target pick, not a stale hit record.
  * **INSTIG-Q1:** `Goblin::step` does not clear `hit_by` on the plain `Attack` to `Neutral` return or on the morale tell abort, since `Hurt` interrupts an attack and `hit_by` is only set by a hit. Revisit if a non-interrupting hit (a guarded glance) is ever allowed to stamp `hit_by`.
  * **INSTIG-Q2:** the committed `cp03_kick_block` fixture no longer demonstrates the kicker kept (the goblin recovers first); a fixture whose block lands while the goblin is still `Downed` needs the shore broken before the kick, which the current stationary 2 health goblin cannot do (a jab first makes the kick lethal). Left to a future fixture.
* **Deferred fields.** `species` stays out of the event for good (it is resolved from the target id, which keeps the event IP-neutral and the hash unchanged). There is no `event_id`: (attempt, tick, target) is unique by the once-per-transition rule, and DEATH-C seeds presentation from `hash(run_seed, attempt, tick, target)` outside the domain. `hit_direction` and `impact_position` are deferred to DEATH-C, to be added only if derived from hashed state (attacker facing, the target body at the defeat tick, "down" for the block) and left unmixed under the same rule as `force`.
* **Rebase.** After #79 merges, rebase this PR onto `main`, retarget the base, keep main's backlog rows and re-insert the DEATH-B row, and rerun CI.

## Death profile data

`assets/data/death/species_death_profiles.json`, embedded with `include_str!`, parsed by `death::DeathProfiles` (`src/death.rs`, Bevy-free). Schema version 2 (`death::SCHEMA_VERSION`; the JSON example below shows the original schema-1 shape, see [Schema 2](#schema-2-death-d) for the current one); unknown fields are rejected, so a `gore` field cannot be added by accident.

```json
{
  "schema_version": 1,  // schema-1 example; the shipped file says 2
  "generic_fallback_finish": "generic_collapse",
  "species": [
    {
      "id": "goblin",
      "body_material": "organic",
      "fallback_finish": "goblin_knockback_down",
      "recipes": [
        { "kind": "crushed", "finish": "goblin_crushed", "causes": ["crush"], "min_force": "routine" }
      ]
    }
  ]
}
```

* `id`: IP-neutral species key; fan-concept names stay replaceable data.
* `body_material`: `organic`, `skeletal`, `gelatinous` or `constructed`.
* `recipes`: tried **in file order, first match wins**, so a species lists rarer, harder finishes first. A recipe matches when its `causes` contain the event's cause class (`blunt` for melee, `crush` for the block) and the event's `force` is at least `min_force`. `kind` is `knockback_down`, `crushed` or `slammed`; `finish` is the id the presentation layer draws.
* `fallback_finish`: played when no recipe matches. An unknown species plays `generic_collapse`. Selection is total: it never fails and never invents a head or other part a species lacks.

Shipped profiles of the global file (as of 2026-11-28: `goblin`, `llama`, `skeleton_mock`, `slime_mock`, `brute_boss`; the Engineer, the Hoarder and the troglodytes come from the overlays below). Original text: `goblin` (real, GOB-01), `llama` (real, LLAMA-01 and LLAMA-02-DEATH: `llama_crushed` for the falling block, `llama_slammed` for a lethal `heavy` blunt hit (recipe kind `slammed`, owner decision 2026-11-19: the slam rule) and `llama_down` for any other blunt hit and as the fallback, listed in that order so the first match wins), and two mock fixtures with no artwork, `skeleton_mock` (heavy blunt scatters, crush is a flat pile) and `slime_mock` (crush spreads; no knockback recipe, so a blunt defeat uses its fallback `slime_puddle`).

`DeathProfiles::select(species, cause, force)` and `select_for_event(species, &event)` return a `FinishSelection { finish, kind, fallback }`. They are pure: derived from the event, stored nowhere, hashed nowhere. Finish ids are not asserted to have art yet; DEATH-C maps them to poses and parts.

## Tests

`src/death.rs` (selection table over species, cause and force; no heavy finish for a routine hit; fallbacks; validation rejects bad version, duplicate ids, empty fallback, unknown tier and extra fields) and `src/combat_scene.rs` (kick then block credits the block and keeps the kicker (a unit test and the committed `cp03_kick_block` fixture); a second player's hit hashes differently; the force constructor and allowed set; defeat once per target in every fixture; force derivation; hash words; same replay gives the same finish and hash).

## Schema 2 (DEATH-D)

The profile file is **schema version 2**; version 1 is rejected (never half-read). The rest of this page describes schema 1 and still holds, with these changes. Design: [DEATH-D finishes spec](death-d-finishes-spec.md) sections 2 and 3.

* **Cause classes and ladders.** `CauseClass` gains `shear` and `blast`. A cause maps to an **ordered ladder** of classes (`CauseClass::ladder`, an exhaustive match, so a new cause must decide): `Melee` is `[blunt]`, `ShoreBlock` is `[crush]`, `ShoreBlockEdge` is `[shear, crush]`, `Explosion` is `[blast, blunt]`. `select` walks the ladder: for each class in order, the first recipe in file order whose `causes` contain the class and whose `min_force` is not above the event's force wins; no match falls to the species fallback, then the generic one. For `Melee` and `ShoreBlock` the ladder has one class, so every DEATH-B result is unchanged.
* **`FinishSelection.degraded`** is true when the match came from a class after the first (a shear played as a crush, a blast as a thrown knockback); `fallback` keeps its meaning (no recipe matched).
* **Recipe kinds** gain `decapitated` (only `shear`) and `exploded` (only `blast`). Validation: each kind lists only its own class (`crushed` only `crush`, `knockback_down` only `blunt`), and `decapitated` and `exploded` need `min_force` of at least `heavy`. No data file can make a punch (any `Melee` defeat, at any force) decapitate or explode; the cross-class fallback is the ladder's job.
* **Shipped profiles:** `goblin` and `llama` (a decapitation, an explosion, a crush and a knockback recipe each; every llama finish id has presenter art since LLAMA-DEATH-WIRE: crush, slam and down by DEMO-01 PR B, decapitation and explosion by LLAMA-DEATH-WIRE), and the unchanged mocks `skeleton_mock` and `slime_mock`, which have no shear or blast recipe and so exercise the ladders.

| Species | Cause | Force | Finish | degraded | fallback |
| --- | --- | --- | --- | --- | --- |
| goblin | `Melee` | routine / heavy | `goblin_knockback_down` | no | no |
| goblin | `ShoreBlock` | catastrophic | `goblin_crushed` | no | no |
| goblin | `ShoreBlockEdge` | catastrophic | `goblin_decapitated` | no | no |
| goblin | `Explosion` point blank | catastrophic | `goblin_exploded` | no | no |
| goblin | `Explosion` ring | heavy | `goblin_knockback_down` | yes | no |
| skeleton_mock | `ShoreBlockEdge` | catastrophic | `skeleton_flat_pile` | yes | no |
| skeleton_mock | `Explosion` (either) | catastrophic / heavy | `skeleton_scatter` | yes | no |
| slime_mock | `ShoreBlockEdge` | catastrophic | `slime_spread` (no head: never a decapitation) | yes | no |
| slime_mock | `Explosion` | any | `slime_puddle` | no | yes |
| unknown | any | any | `generic_collapse` | no | yes |

The llama rows equal the goblin rows with `llama_*` ids. `src/death.rs` pins every row of the spec's table, a property test over the built-in profiles (no `Melee` defeat at any force selects a decapitation or an explosion for any species; a species without such a recipe never gets one), and the schema 2 validation rules.

### Hash words of the new causes

`EnemyDefeated` mixes `3, tick, target` and then, per cause: `ShoreBlockEdge` `0x4544_4745` ("EDGE") and the player; `Explosion` `0x424c_5354` ("BLST"), the charge, the owner (0, or player + 1) and `point_blank`. `force` is still not mixed (it is derived: `Catastrophic` for the edge and the point blank blast, `Heavy` for the ring; `derived_forces` and the `debug_assert` cover both). The new event `Blast { tick, charge }` mixes `14, tick, charge`. Charge state is mixed into the state hash only for a fixture that has charges, so all 13 older fixture hashes and logs are unchanged. Log lines: `cause=shore_block_edge credit_player=0` and `cause=explosion charge=0[ credit_player=0][ point_blank]`.

## cf02 overlay (CF02-D, Q21, Q36)

`assets/data/death/species_death_profiles_cf02.json` (embedded, schema version 2, `deny_unknown_fields`) is the **cf02-only** profile overlay of COMBAT-FUN-02. Each entry names a species of the global file and lists `recipes_first`: recipes placed **in front of** that species' own (first match wins), then the merged profiles are validated again with the same rules as a global file. An overlay of another schema version, of an unknown species, with no recipe or with an unknown field is rejected, never half-read. `DeathProfiles::cf02()` is the merged set; the global `DeathProfiles::builtin()` and the pinned tests `selection_table_by_species_cause_and_force` and `selection_table_death_d_every_row` are unchanged.

| Species | Overlay row | Effect |
| --- | --- | --- |
| `goblin` | `{ "kind": "slammed", "finish": "goblin_slammed", "causes": ["blunt"], "min_force": "heavy" }` | a heavy (or catastrophic) blunt defeat is the slammed finish; a routine blunt kill keeps `goblin_knockback_down`; crush, shear and blast rows are unchanged |

**`slime` and `rolling_brute` (AUDFIN-AD4, AUDFIN-AD5; HAZ-Q16, BOS-ART-AD4).** Two species rows appended to the global file (existing rows untouched): the real slime and the Ball of Swine. Every recipe and the fallback select the species' own `down` (`slime_down`, `ball_down`), which `Finish::from_id` maps to `NoArt`: the generic presenter adds nothing and the room's own presenter draws the existing `down` frames. Neither species falls to `generic_collapse` any more. A test pins every cause and force.

**`pile_boss` (FA-Q23, HRD sheet section 10).** The overlay's `add_species` also carries the Hoarder (the global file stays byte-identical): the five recipes and the fallback all select `pile_boss_down`, which `Finish::from_id` maps to `NoArt`. The generic presenter therefore draws nothing for her (no gibs, no dismemberment, no blood: "a ruined person, not a target for spectacle"); her own presenter (`hoarder_art`) draws HOARD-01's `down` frames 13 to 15. She is not CINE-eligible. A test pins every cause and force.

**`goblin_engineer` (ENG-02).** The overlay's `add_species` also carries the Engineer: five recipes in file order, `engineer_slammed` (blunt, heavy), `engineer_exploded` (blast, catastrophic), `engineer_decapitated` (shear, heavy), `engineer_crushed` (crush, routine) and `engineer_knockback_down` (blunt, routine, the fallback). The global file stays byte-identical.

## Troglodyte overlay (TROG-FX-01)

`assets/data/death/species_death_profiles_trog.json` (embedded, schema version 2, `death::DeathProfiles::with_trogs`, `src/death.rs`) adds one profile per troglodyte kind in front of whichever profiles the presenter has (the global file and the cf02 overlay stay byte-identical). Spec: [TROG-FX-01](../02-art/trog-fx-01-spec.md). Presentation only: the finish is chosen from the defeat event and stored nowhere authoritative.

| Species | Cause class | Min force | Finish | Notes |
| --- | --- | --- | --- | --- |
| `trog_pygmy` | blast | catastrophic | `trog_pygmy_exploded` | a point blank blast |
| `trog_pygmy` | blunt | routine | `trog_pygmy_down` (also the fallback) | a ring blast, a kick and a jab degrade to this row |
| `trog_basher` | blast | catastrophic | `trog_basher_exploded` | |
| `trog_basher` | blunt | routine | `trog_basher_down` (also the fallback) | |
| `trog_virtuoso` | blast | catastrophic | `trog_virtuoso_exploded` | |
| `trog_virtuoso` | blunt | routine | `trog_virtuoso_down` (also the fallback) | |

Crush, shear and the shore block have no troglodyte recipe because no troglodyte room has such a cause, so they take the fallback.

GENERIC-BLAST-SLICER: any species can get an `exploded` row from a cut table alone; the generated overlay `species_death_profiles_blast.json` (the Tuskling and, since ENEMY-1, the warren's rat, swarmer and Brood Guardian, whose own rows are in `species_death_profiles_swarm.json`; since ENEMY-2 the yard's Bomb Bard, whose own row is in `species_death_profiles_yard.json` together with the Chopper's wreck row) and the exclusions are in [generic-blast-slicer.md](generic-blast-slicer.md).

A heavy ring blast (`Explosion { point_blank: false }`, force heavy) has no blast recipe and degrades along its ladder to the blunt class, so under the overlay it also selects `goblin_slammed` (degraded, played as the flung pose). That is the one non-melee row the overlay changes; a test pins it.

**Pose from events (presentation only).** The profile says "slammed"; `death::slam_pose_for(events, target)` picks one of three poses from the events of the defeat's own tick: a `WallSlam` of that goblin gives `WallCrumple`, else a `Hit` of `Stomp` or `DiveStomp` on it gives `Stomped`, else `Flung` (the lethal kick). The pose is stored nowhere authoritative and mixed into no hash.

**Gore baselines (Q22, Q43; `gore::Cf02GoreBudget`, read only when `cf02_rules` and `q36_gore_budget` are on).** At preset 4 a stomped goblin throws 6 gib quarters (5 gibs from the 3-gib set) and never separates a part; a wall crumple 4 quarters (3 gibs) and one arm on the wall side at once; a flung body 6 quarters and one arm as it lands. Presets 1 to 3 scale by the existing preset ratio (`quarters * gib_quarters / 4`, parts rounded up while the preset keeps anything; the manifest's preset filter still decides which part ids fly): preset 3 draws 2 gibs for a stomp (the bone is preset 4 only), presets 1 and 2 draw none and are identical to the legacy kick. Q22 (preset 4 only, any heavy or catastrophic finish): the crush's three gibs and the explosion's ten become five and fifteen (6 quarters, the set repeating), and the decapitation separates one arm. A routine blunt kill (`knockback_down`) at preset 4 adds one **transient** blood spray: six drops that leave no decal or stain and are removed 24 presenter ticks later (`q43_routine_spray_ticks`). Drop quarters and the corpse, decal and pool caps are unchanged.

**Impact hold (Q21).** `DeathPresenter::slammed_poses()` yields a `SlamView { target, pose, .. }` (which pose, where, how faded). The impact clock has one source (CF02-FU-I FU7): the acting selector's `SlamArtInput::dead_age` (the `acting_slammed=` field of `COMBAT_ANIM_STATE`), which shows the impact frame for the first `q21_slammed_impact_hold_ticks` (8) ticks and starts after a Q72 taunt hold; the presenter's earlier copy of it (`rest`, `age`, counted from the defeat) was read by nothing that draws and is gone. CF02-I draws the goblin slammed sheets ([CF02-I acting integration](floor01-scene.md#cf02-i-acting-integration)): the sprite of a slammed finish is the impact frame for the hold and then the rest frame, chosen from `slam_pose_of` and the goblin's own state (a flung body keeps the GOB-01 knockback flight until it lands); without the `cf02_rules` overlay the GOB-01 sprites and only the legacy gore remain.

Wiring: `DeathPresenter::with_cf02(&Cf02Tuning)` in `build_scene` of `floor01_scene` when `CombatState::cf02()` is set (`--cf02` and every `cf02_*` fixture). Without it the presenter reads the global profiles and legacy counts exactly.

## Elemental overlay (ENV-FINISH-ELEMENTAL)

`assets/data/death/species_death_profiles_elemental.json` (embedded, schema version 2, `death::DeathProfiles::with_elemental(cf02, trogs)`, one cached set per combination) puts a `burned` recipe (cause class `scald`) and a `dissolved` recipe (class `dissolve`) in front of the `goblin` and `llama` recipes, with no force minimum. `CauseClass` gains `Scald` and `Dissolve`, `RecipeKind` gains `Burned` and `Dissolved` (each lists only its own class), and the ladders of a steam and an acid hazard become `[scald, blunt]` and `[dissolve, blunt]`; `excluded_kinds` still blocks `slammed`. Every other species has no recipe of the new classes, so it plays the blunt finish it played before (now reached on the second rung, so `degraded` is true; nothing outside `src/death.rs` reads it). The global, cf02 and troglodyte files are byte-identical. The presenter reads the overlay when it has the six sheets (`DeathPresenter::with_elemental`, on by default in `floor01_scene`, off with `--no-elemental-finishes`). Spec: [env-finish-elemental-spec.md](../02-art/env-finish-elemental-spec.md).
