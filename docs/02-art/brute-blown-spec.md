# BRUTE-BLOWN: the dynamite finish of the Floor 1 boss, design spec

**Status:** design, pixels and execution (section 11 done); independent review pending; owner art and game-feel review after that.

Inputs:

- [Floor 1 boss design](floor-01-boss-design.md), section 5: the `brute_boss` finishes `brute_ko_timber` and `brute_crushed`, and the explosive row this spec fills.
- [GOB-02 death spec](gob-02-death-spec.md): the parts schema, the gore keys `R`, `B`, `P`, the preset derivation and the cosmetic spawner this finish reuses.
- [Monster death system proposal](../03-tech/monster-death-system-proposal.md) and the Death Lab reference at intensity 4 (`tools/art-references/death-lab/`).
- [Antihero tone](../01-design/antihero-tone.md), [art direction](art-direction.md), [pixel-art pipeline](../07-agents/pixel-art-pipeline.md).

Rights: original pixel work drawn by a deterministic script (`scripts/author_brute_blown.py`) that renders the approved JUICE-01 rig (`scripts/author_juice01.py`) part by part, on the JUICE-01 palette plus the GOB-02 gore keys. Published under the owner-reported `ART-PUBLICATION-ALL-V1` scope ([rights and release](../04-production/rights-and-release.md)). No traced, ripped or third-party pixels. The fan-concept name stays in the replaceable layer; engine and data names are IP-neutral (`brute_boss`, `brute_blown`, `BRUTE`).

## 1. Scope and tone

`brute_blown` is the finish when Carl's dynamite kills `brute_boss`. Today the profile has no blast recipe, so a dynamite kill degrades along its ladder to the blunt row and plays `brute_ko_timber`.

The tone is brutal and practical, not heroic. A cheap stick of mining dynamite does what Carl could not do with his fists: the upper body of the gym brute comes apart at the waist chain and the legs stand for half a second before they fold backward. There is no slow motion, no cinematic pause, no hero pose and no cut-away. Play continues at once. The camera only flinches, the way a person flinches at a blast. The pieces are heavy and fall like meat, not like confetti: they flop, they do not bounce around the room.

## 2. Data contract (presentation only)

**Recipe row**, appended to the `brute_boss` profile in `assets/data/death/species_death_profiles.json`:

```json
{ "kind": "exploded", "finish": "brute_blown", "causes": ["blast"], "min_force": "heavy" }
```

- **Why `heavy`, not `catastrophic` (BBLOWN-AD1):** a lethal boss blast is logged with `explosion(false)` in `src/combat_scene/thrown.rs` (CP-Q25: the boss is never a point-blank target). `DefeatCause::default_force` maps a non-point-blank explosion to `Heavy`, and `derived_forces` allows only `Heavy`. A `catastrophic` row would therefore never match a real boss kill. The schema validation already accepts `exploded` at `heavy` (it rejects only `routine`). The brief's "blast, catastrophic" is met in look, not in force tier; making the boss blast catastrophic would be a sim and hash change (BBLOWN-Q1).
- **Ladder:** `CauseClass::ladder(Explosion)` is blast, then blunt. A blast at `heavy` now selects `brute_blown`. If the row is removed or fails to load, the ladder falls to the blunt row and plays `brute_ko_timber`; the profile `fallback_finish` stays `brute_ko_timber`. An environmental blast (`HazardClass::Blast`, heavy) uses the same ladder and also plays `brute_blown`; no Floor 1 boss room has a drum today.
- **Unchanged rows:** melee at any force still plays `brute_ko_timber`; a rack crush still plays `brute_crushed`.
- **Presentation only:** recipe selection is not stored in the simulation state or mixed into a replay hash (`src/death.rs` header). The finish adds no event, no tick, no RNG draw in the sim and no collision. The sim hash, every golden and `MANIFEST_HASH` `0xe93d_fd1c_84ba_336d` stay unchanged. The window hash equals the headless hash for a dynamite boss kill at presets 1 and 4. Parts, gibs, drops, kicks and the rack shudder are cosmetic and use the presenter's own seeded RNG.

## 3. Parts (`brute_blown_parts`, variant `BRUTE`)

Cell 64x64, pivot (32, 32), layers `body` and `gore`, facing right; mirror `x' = 64 - x` around the cell pivot. 13 frames in `assets/source/enemies/brute_boss_f01/brute_blown_parts.grid.json`, manifest `assets/manifests/brute_blown_parts.json`.

The six body parts are rendered from the JUICE-01 rig at `idle` 0 one group at a time, without the occluders of the other groups, so each part is whole where the body hid it. The trunk is torn along a jagged cut at design height 47 (the waist chain) and split again at height 69 into the hump and the gut. Every joint and cut face carries a wound: a core of `R`, a ring of `B` with every third pixel `R`, one wet `P` highlight.

| Id | Frame | Size (px) | Pixels (gore) | Frame-0 origin | Class, mass, spin, settle, bounce, ttl | Presets |
| --- | --- | --- | --- | --- | --- | --- |
| `head` | 0 | 50x34 | 921 (23) | (82, 52) | wound, medium, fast, roll, 0.3, keep; swaps to `head_dead` on first contact; trails `decal_smear` | 2, 3, 4 |
| `hump` | 1 | 48x32 | 915 (154) | (72, 51) | wound, heavy, slow, flop, 0.15, keep | 2, 3, 4 |
| `gut` | 2 | 49x26 | 1020 (155) | (73, 76) | wound, heavy, slow, flop, 0.15, keep | 4 |
| `arm_near` | 3 | 45x57 | 1247 (148) | (89, 77) | wound, heavy, slow, flop, 0.2, long | 4 |
| `fist_near` | 4 | 31x34 | 696 (5) | (105, 105) | wound, heavy, slow, flop, 0.2, keep | 2, 3, 4 |
| `fist_far` | 5 | 55x51 | 1092 (78) | (105, 83) | wound, heavy, slow, flop, 0.2, long | 3, 4 |
| `head_dead` | 6 | 50x34 | as `head` | (82, 52) | the `dead` face (crossed eye, slack tongue); same flags as `head` | 2, 3, 4 |
| `gib_flesh_a` | 7 | 10x7 | gore | none | gib, light, fast, bounce, 0.45, short | 3, 4 |
| `gib_flesh_b` | 8 | 6x5 | gore | none | gib, light, fast, bounce, 0.45, short | 3, 4 |
| `gib_boil` | 9 | 9x7 | gore | none | gib, light, fast, bounce, 0.4, short | 3, 4 |
| `gib_bone` | 10 | 11x5 | `w` bone | none | gib, light, fast, clatter, 0.4, short | 4 |
| `gib_links` | 11 | 13x6 | iron | none | clean, light, fast, clatter, 0.4, long (two rings and a broken link of the waist chain) | 2, 3, 4 |
| `drop_blood` | 12 | 3x4 | gore | none | blood, light, none, static, 0, short; `on_contact` `decal_splat_s` | 2, 3, 4 |

The frame-0 origin is the top-left of the part's bounding box in the 160x136 JUICE-01 frame at `idle` 0; the presenter spawns each part there so the break-up starts as the standing body. Wound, gib and blood parts stain `decal_splat_s` on contact.

**Re-tile check (BBLOWN-AT2):** the six body parts drawn at their origins over `blown_stand` (body layer) differ from `idle` 0 in 14 pixels, all on the torn seams. The pixels hidden in `idle` 0 (the far arm behind the trunk, the hump behind the head) are drawn and stay hidden in the re-tile by draw order: `fist_far`, `gut`, `hump`, `head`, `arm_near`, `fist_near`.

## 4. Remnant (`brute_blown_pose`)

Canvas 160x136, pivot (72, 135) (the JUICE-01 frame and pivot), facing right, mirror `x' = W - x` around the pivot column. Five frames, tag `blown`, in `assets/source/enemies/brute_boss_f01/brute_blown_pose.grid.json`, manifest `assets/manifests/brute_blown_pose.json`. The remnant is the pelvis, the loincloth and both legs, drawn with the JUICE-01 rig rules without occluders. The skin above the cut is removed; the waist chain snaps at the cut, so no chain pixel floats past the wound (BBLOWN-AD10). The cut face carries the rim, a second sparse `R` row and an 8 px spine stub (`w` with a `B` edge).

| Index | Name | Ticks (60 Hz) | Pose | Gore | Stump anchor |
| --- | --- | --- | --- | --- | --- |
| 0 | `blown_stand` | 6 | `idle` 0 legs, feet planted | a gout up from the cut | (68, 88) |
| 1 | `blown_sag` | 18 | knees give 3 px | drips down the hips | (68, 91) |
| 2 | `blown_buckle` | 8 | knees give 10 px, the pelvis tips back 14 degrees | long drips | (65, 97) |
| 3 | `blown_fall` | 6 | halfway to the floor, the cut tilts 52 degrees | long drips | (52, 110) |
| 4 | `blown_remnant` | hold | on its back, legs up and bent over the hips, the cut at 90 degrees facing the floor behind | the spill from the cut onto the floor | (39, 123) |

The four timed frames sum to 38 ticks. `floor_impact_frame` is 4, so the floor impact is at X+38. The `stump` anchor is the centre of the cut face in each frame; the presenter uses it for the pool and the spatter origin.

## 5. Palette

- **Parts atlas, 20 keys:** `K d s m l H I w e t T o q b v i j R B P`. The JUICE-01 skin, hair, eye, fang, mouth, boil, vein and iron keys, plus the GOB-02 gore keys `R` red_mid `#b8322e`, `B` blood_dark `#6e1a22`, `P` blood_wet `#e2434b`. No new hex.
- **Pose atlas, 16 keys:** `K d s m l c C w q b v i j R B P` (the loincloth keys `c`, `C` instead of the head keys).
- Gore pixels live only on the `gore` layer. The `body` layer has no `R`, `B`, `P`.

## 6. Staging at preset 4 (X is the defeat tick)

1. **X: the break-up.** The JUICE-01 sprite is hidden (presets 2 to 4). The remnant plays from `blown_stand` at the boss pivot. The six body parts spawn at their frame-0 origins (mirrored with the facing).
2. **Launch rule.** The blast point is `I` = boss pivot + (clamp(charge x - pivot x, -24, 24), 70 px up). Each part flies radially away from `I` at 160 to 300 px/s times its mass factor (heavy 0.7, medium 1.0), plus an upward bias of 60 to 120 px/s. Gibs leave at 20 to 160 degrees and 180 to 340 px/s, drops at 15 to 165 degrees and 140 to 300 px/s. Gravity is the presenter's `KNOCK_GRAVITY` 1050 px/s². No extra boss speed scale (BBLOWN-AD4). A part rests at its own height (half its short side minus 2 px, the head 9 px) and snaps to its long side.
3. **X: the burst and the flinch.** The VFX-01 dynamite burst plays at the charge at every preset (it is the explosion, not gore). The camera kicks 6 px away from the charge and returns over 10 ticks (BBLOWN-AD5).
4. **X: the racks.** Every hanging plate rack in the room plays `rack_shudder` (frames `(t / 3) % 2`) for 12 ticks, the same overlay the pound uses (BBLOWN-AD6). A rack that is already landed does not move.
5. **X+6 to X+38: the legs.** `blown_sag` 18 ticks, `blown_buckle` 8, `blown_fall` 6.
6. **X+38: the floor impact.** `blown_remnant` holds. `floor_dust` at the remnant hips, a 3 px downward camera kick over 8 ticks, and `boil_spatter` from the stump anchor at preset 4.
7. **X+44:** `blood_pool` under the stump (the existing `gore_full` gate, the same 6-tick lag as `brute_ko_timber`).
8. **Draw order.** Parts that have settled draw behind the remnant; flying parts draw in front (BBLOWN-AD9). The head swaps to `head_dead` on its first floor contact and rolls.
9. **Rest.** The remnant and the kept parts stay, without collision or damage, like the other boss corpses. `short` gibs and drops fade on the GOB-02 ttl.

## 7. Presets 1 to 3 (data only)

| Preset | Body parts | Gibs and drops | Gore layer | Other |
| --- | --- | --- | --- | --- |
| 4 | all six | `gib_flesh_a` 3, `gib_flesh_b` 3, `gib_boil` 3, `gib_bone` 2, `gib_links` 2; `drop_blood` 12 | full | pool, boil spatter, decals |
| 3 | `head`, `hump`, `fist_near`, `fist_far` | `gib_flesh_a` 2, `gib_flesh_b` 2, `gib_boil` 2, `gib_links` 2; drops 6 | full | one pool, no boil spatter |
| 2 | `head`, `hump`, `fist_near` | `gib_links` 2; drops 3 | muted: `R` and `P` draw as `B` | no pool, no spatter |
| 1 | none | none | hidden | no break-up: the `brute_ko_timber` staging plus the VFX-01 burst, the rack shudder and both camera kicks (BBLOWN-AD2) |

At presets 2 and 3 the omitted body parts are not spawned; the remnant still plays, so the boss never simply vanishes.

**Low mode.** If the boss is down when the blast kills it (`crash_stun` or pinned), the remnant starts at `blown_remnant`, the floor-impact events (dust, kick, spatter, pool lag) start at X, and `I` is lowered by 30 px.

**Rack interaction.** If a landed rack shows the `rack_landed_boss` frame (the boss under the plates), it swaps to the plain `rack_landed` frame at X, because the boss body is gone.

## 8. Acceptance targets (BBLOWN-AT)

- **AT1:** a dynamite kill of `brute_boss` (preset 4) selects `brute_blown` with kind `exploded`; melee at any force still selects `brute_ko_timber`, a rack crush still `brute_crushed`.
- **AT2:** the six body parts at their origins over `blown_stand` (body layer) differ from JUICE-01 `idle` 0 in at most 14 pixels.
- **AT3:** both atlases pass `python3 -m scripts.pixelart validate` (palette at most 20 keys in the parts atlas and 16 in the pose atlas, no isolated pixels, unique frames, transparent background) and `sheets --check` reports the sheets up to date.
- **AT4:** every manifest part row matches the GOB-02 parts schema (class, mass, spin, settle, bounce, ttl, presets) and the loader accepts both manifests for the variant `BRUTE`.
- **AT5:** the sim hash, the goldens and `MANIFEST_HASH` `0xe93d_fd1c_84ba_336d` are unchanged; for a dynamite boss kill the window hash equals the headless hash at presets 1 and 4.
- **AT6:** at preset 4 the legs stand 38 ticks and hit the floor at X+38 with dust and the downward kick; the pool appears at X+44.
- **AT7:** preset 1 shows no part, gib, drop or gore pixel; preset 2 shows no `R` or `P` pixel.
- **AT8:** at gameplay scale (1x) the remnant, the head and both fists read as the boss's body, not as debris (owner review on the stills).

## 9. Adopted defaults (BBLOWN-AD)

- **AD1:** the recipe uses `min_force` `heavy`, because the boss blast is always heavy (CP-Q25); no sim change.
- **AD2:** presets 1 to 3 per section 7; preset 1 keeps the burst, the kicks and the rack shudder because none of them is gore.
- **AD3:** the legs stand, sag, buckle and fall backward with the feet planted; they never walk, kneel or crawl.
- **AD4:** no boss speed scale; the heavy mass factor 0.7 alone keeps the big pieces low and slow.
- **AD5:** both camera kicks are presentation only, short and small (6 px over 10 ticks, 3 px over 8 ticks); no slow motion, no hit stop.
- **AD6:** hanging racks reuse the `rack_shudder` overlay for 12 ticks.
- **AD7:** the manifests ship in this PR with the pixels; the loader wiring follows in execution.
- **AD8:** the presenter caps the part cell per variant: 64x64 for `BRUTE` (the goblin cap of 28x28 stays for the goblin).
- **AD9:** settled parts draw behind the remnant so the pile never hides the legs. Bevy z, relative to the actors' plane: flying pieces +0.082 (in front of the boss' front layer at +0.075, whose effects add at most 0.004, and under Carl at +0.1), settled pieces -0.35 (over the boss pool's floor band at -0.4 and the ordinary debris band, under the remnant at +0.06 and the preset 4 burst over the debris at -0.30); the pool slot bias of these pieces is 0.00002 a slot, so the bands hold for every slot.
- **AD10:** the waist chain snaps at the cut; its loose links fly as `gib_links`.

## 10. Open questions (BBLOWN-Q)

- **Q1:** should a point-blank or adjacent boss blast become catastrophic? That is a sim and replay-hash migration (a `derived_forces` change) and contradicts the CP-Q25 comment "a boss is not exploded" for the sim. Not done here.
- **Q2:** should the two camera kicks wait for the planned comfort toggle (DEATH-COMFORT, HUD-DEBT-08), or ship always on like the Confirm kick?
- **Q3:** game feel: are 38 ticks of standing legs too long or too short at full speed?
- **Q4:** should `head_dead` roll (current) or flop and stop?
- **Q5:** should the blast also paint a wall spatter on the nearest gym mirror bay?
- **Q6:** the existing `floor_dust` burst is 120 px wide and hides most of the remnant for a few frames at X+38; keep it, or use a smaller dust for this finish?
- **Q7:** the Juicer's frozen KNOCKOUT! notice still shows over a blown boss; should a blown finish show a different notice? Default: keep KNOCKOUT!.
- **Q8:** confirm the 6 px flinch in the real `bos` / `juicer` room; the fixture may clamp it at the room edge.

## 11. Execution checklist (done)

1. **Done.** Profile row: the section 2 recipe is in `brute_boss` in `assets/data/death/species_death_profiles.json`.
2. **Done.** `src/death.rs` tests: `the_brute_boss_falls_like_a_felled_tree_or_is_crushed_under_the_rack` no longer says "no recipe yet"; `the_brute_boss_blast_plays_brute_blown_and_everything_else_is_unchanged` asserts a blast at heavy and catastrophic force (and an environmental blast) selects `brute_blown` in the builtin, cf02 and troglodyte profile sets, melee, the block and the rack keep their rows, and a blast below heavy falls to the blunt row. The existing table and overlay tests stay green.
3. **Done.** `src/death_present.rs`: `Finish::from_id("brute_blown")` is `Exploded`, played with the new death set `BRUTE_VARIANT` and its own `BRUTE_EXPLOSION_TABLES` (section 7 counts; no rag, no floor pool, no wall spatter, no cf02 gib scaling; gibs 180 to 340 px/s, drops 15 to 165 degrees at 140 to 300 px/s). The blast point is the charge offset clamped to 24 px, 70 px up (30 px lower when the boss was down). Preset 1, or a run without the boss set, plays the `brute_ko_timber` staging exactly as before. No finish-notice headline is added for the boss. The part cap of 64 x 64 is pinned by a test (AD8).
4. **Done.** `src/gore.rs`: `BRUTE_POSES_MANIFEST`, `BRUTE_PARTS_MANIFEST`, `BRUTE_VARIANT` (after the troglodytes) and `DeathArt::load_brute`; `DeathPresenter::with_brute`.
5. **Done, in `src/boss_art.rs`** (the boss art is where the body is drawn): the new sheet `SheetId::Blown` (the remnant atlas, read with its ticks and `stump` anchors from the pose manifest) replaces the body at presets 2 to 4 (its texture is the presenter's pose sheet composed for the gore preset, so preset 2 shows no `R` or `P` pixel on the remnant, not the full-gore export), `rack_shudder` plays on hanging racks for 12 ticks at every preset, and `floor_dust`, `boil_spatter` and `blood_pool` start at X+38, X+38 and X+44 (preset 4), X+38 and X+44 (preset 3, no spatter), X+38 (preset 2, dust only); the low mode (a crash stun or a crushing rack landing in the event log of the current attempt: only events after the last `Restart` count) starts the remnant on the floor and the effects at X. The pool and the spatter are placed at the `stump` anchor. A landed rack already shows the plain `rack_landed` frame for a blast kill, because the boss is not pinned by the rack.
6. **Done.** Camera kicks: `BossBlown::camera_kick` (6 px away from the charge over 10 ticks at X, 3 px down over 8 ticks at X+38), applied in `presentation_view` of `floor01_scene`, outside the simulation; the downward kick moves the view down and is clamped to the room. Both kicks play at every preset (BBLOWN-AD2). BBLOWN-Q2 stays as adopted: always on, no comfort toggle yet.
7. **Done.** Tests: `tests/test_art_brute_blown.py` and the Rust tests (`death.rs`, `death_present.rs` `brute_*`, `boss_art.rs`) for AT1, AT2, AT4, AT6 and AT7. AT5: the window hash equals the headless hash in the evidence lines.
8. **Done.** Manifests and checksums: both manifests are exported by the manifest-driven `scripts/export_assets.sh` and checked by `scripts/validate_assets.py`; the evidence checksums are in `docs/evidence/brute-blown/SHA256SUMS` and `docs/evidence/brute-blown/design/SHA256SUMS`.
9. **Done, reduced scope** (adopted default): window stills at preset 4 at X+1, X+8, X+38 and X+150 and at preset 1 at X+38, 1x only, from the new deterministic fixture `carl_prog_dyn_boss_blown` (the `carl_prog_dyn_boss` throw on a boss with 4 HP left), with the window and headless hashes and a byte-identical double capture, in `docs/evidence/brute-blown/`. Presets 2 and 3 stills and the x3 renders are not produced; those presets are covered by the presenter tests.

## 12. Files

- `scripts/author_brute_blown.py`: the generator (`sheets [--check]`, `evidence`).
- `assets/source/enemies/brute_boss_f01/brute_blown_parts.{grid.json,ase,pixelart.json}` and `brute_blown_pose.{grid.json,ase,pixelart.json}`.
- `assets/manifests/brute_blown_parts.json`, `assets/manifests/brute_blown_pose.json`.
- `tests/test_art_brute_blown.py`, `docs/evidence/brute-blown/` (the presenter stills, `capture_lines.txt`, `SHA256SUMS`) and the fixture `carl_prog_dyn_boss_blown`.
- `docs/evidence/brute-blown/design/`: the x4 contact sheet of the parts and the remnant, the x2 timing strip, [README](../evidence/brute-blown/design/README.md) and `SHA256SUMS`.

## 13. Horizon fit

Presentation only. No move, ability, damage, progression or co-op rule changes; the dynamite stays Carl's thrown stick with its CP-Q25 boss damage. It fits the [character progression horizon](../01-design/character-progression-horizon.md): a cheap tool, used at the right moment, does what raw strength could not.
