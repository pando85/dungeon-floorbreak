# ENV-FINISH-ELEMENTAL: scalded and dissolved finishes

Status: design keys, in-betweens, six atlases, manifests, validators, presenter wiring and evidence executed (Claude Sonnet); **on by default** (ELEM-Q1 answered); independent art review pending; owner art review pending; game-feel review pending once merged.

Answers ENVF-Q1 of [ENV-FINISH-A](../03-tech/env-finish-a.md). Today a lethal steam or acid hit plays the ordinary knockback and down (the species' `down` frames plus blood, ENVF-AD3). This spec gives those two causes their own finishes: a steam kill **scalds** the body (`burned`) and an acid kill **dissolves** it into a residue pool (`dissolved`).

Read with: [GOB-02 death spec](gob-02-death-spec.md), [GOB-02B](gob-02b-death-spec.md), [LLAMA-02 death spec](llama-02-death-spec.md), [CF02 acting spec](cf02-acting-spec.md) (the slammed-sheet precedent), [species death profiles](../03-tech/species-death-profiles.md), [antihero tone](../01-design/antihero-tone.md).

## 1. Scope

| Species | Burned | Dissolved | Notes |
| --- | --- | --- | --- |
| `goblin` variant A | own art (keys here) | own art (keys here) | |
| `goblin` variant B | derived from A | derived from A | A body, weapon, gore, steam and acid pixels plus the GOB-01 B `accessory` layer moved with the head, as GOB-02B does (bandana on the accessory layer only, never touching gore). |
| `llama` | own art (keys here) | own art (keys here) | The gland's `molten` layer stays the species signature. |
| every other species | fallback | fallback | `goblin_engineer`, `trog_pygmy`, `trog_basher`, `trog_virtuoso`, `skeleton_mock`, `slime_mock`, `slime`, `rolling_brute`, `tuskling`, `brute_boss`, `pile_boss`: no recipe of the new classes, so the ladder degrades to `Blunt` and each plays exactly the finish it plays today (section 8). `slime_mock` has no blunt recipe and keeps its species fallback. |

Out of scope: audio, HUD finish notices (ELEM-Q3), new hazard rules, any simulation change.

## 2. Keys (committed design)

Sources: `assets/source/characters/goblin/elemental_keys/` and `assets/source/characters/llama/elemental_keys/`, written by `scripts/author_elemental_keys.py` (`--check` verifies the committed grids). Every key is derived from an approved frame; nothing is redrawn from scratch.

| Grid | Frame | Tag | Derived from | What it shows |
| --- | --- | --- | --- | --- |
| `goblin_a_burned_keys` | 0 | `scald_kneel` | GOB-01 frame 24 (kneel on the club) | Skin boiled one ramp step paler, eyes cooked white (`e` to `w`), white blister beads, raw patches (gore), steam wrapped round the knees, five wisps off head, shoulder and arm. |
| `goblin_a_burned_keys` | 1 | `scalded_remains` | GOB-01 frame 25 (corpse) | The corpse boiled pale and blistered, raw patches (gore), five wisps rising. The pineapple club lies where it fell. |
| `goblin_a_dissolved_keys` | 0 | `dissolve_slump` | GOB-01 frame 22 (down) | The down pose 2 px into a bubbling pool; the acid creeps up the body (a 2 px waterline band), shin, cheek and rib bone showing through holes, drips, blood clouding the pool (gore). |
| `goblin_a_dissolved_keys` | 1 | `dissolved_residue` | GOB-01 frame 25 (corpse), parts | A residue pool with a low mound, the skull, three bowed ribs, a rag scrap and skin shreds. The pineapple club stays where the slump key (GD1) holds it, sunk to the pool surface (ELEM-AD10). |
| `llama_burned_keys` | 0 | `scald_rear` | LLAMA-01 frame 11 (hurt, reared) | The coat sodden (light fur one step darker), bald sloughed patches (body) with raw skin and weeping (gore), the gland venting a hot dribble (molten), a steam puff from the mouth, a steam bank round the legs, wisps. |
| `llama_burned_keys` | 1 | `scalded_remains` | LLAMA-01 frame 14 (down) | Down, sodden and sloughed, the gland drained into a crusting dribble at the mouth (molten), five wisps rising. |
| `llama_dissolved_keys` | 0 | `dissolve_slump` | LLAMA-01 frame 14 (down) | Down in a pool, waterline band, a rib cage hole, a neck vertebra, the gland hissing in the acid (molten), bubbles, blood in the pool (gore). |
| `llama_dissolved_keys` | 1 | `dissolved_residue` | LLAMA-01 frame 14, parts | A residue pool with a mound, four bowed ribs, a spine run, the skull, a wool tuft and the gland's cooling crust (molten). |

Contact sheet: [`elemental_keys_x4.png`](../evidence/env-finish-elemental/keys/elemental_keys_x4.png) (layout in the [evidence README](../evidence/env-finish-elemental/keys/README.md)).

**Tone.** The finishes stay grim slapstick, not body horror: a goblin that wandered into a steam vent comes out boiled like a vegetable, a llama in acid leaves a tidy pile of ribs and a sulking ember, and the goblin's pineapple club survives the acid that ate its owner. No screaming faces, no exposed organs, no lingering on suffering.

## 3. Canvas, pivots, layers

| Atlas | Canvas | Pivot (contact row) | Layers, bottom to top |
| --- | --- | --- | --- |
| `goblin_{a,b}_burned_h36` | 64 x 56 | (28, 55) | `body`, `weapon`, (`accessory` on B), `gore`, `steam` |
| `goblin_{a,b}_dissolved_h36` | 64 x 56 | (28, 55) | `body`, `weapon`, (`accessory` on B), `acid`, `gore` |
| `llama_burned_h64` | 96 x 72 | (44, 71) | `body`, `gore`, `molten`, `steam` |
| `llama_dissolved_h64` | 96 x 72 | (44, 71) | `body`, `acid`, `gore`, `molten` |

Canvas and pivot equal GOB-02 / LLAMA-02, so the presenter places the sheet exactly where the death poses go today. Layer rules:

- `body` (+ `weapon`, + `accessory`) is a **closed, outlined, bloodless sprite** on every frame, as in GOB-02 and LLAMA-02. `gore` is an overlay: the layers under it stay complete (the keys are built that way and lint clean with gore hidden).
- Every other pair of layers is disjoint: a pixel of `steam` or `acid` is not also on `body`.
- `steam`, `acid` and `molten` are **always shown** (`always_shown_layers`): they are the cause feedback, not blood (LLAMA-02 gate ruling 2 for `molten`).
- In the dissolved atlases `acid` sits under `gore`, so the blood clouding the pool is hidden at preset 1 and the pool shows whole beneath it.

## 4. Palettes

At most 20 colours per atlas, every one from an approved palette. Keys used by the committed grids:

| Atlas | Keys | Sources |
| --- | --- | --- |
| goblin burned (20) | `K s m l r t u w o R y F G H V v B P ; /` | GOB-02 death palette minus `a` (the pallor shifts it to `s`) and `x` (remapped to `r` rag_dark on the club, like the CF02 slammed sheet, which has no `x`), plus `;` steam_0 `#9c9cae` and `/` steam_1 `#c6c8d4` from DOZ-01 `dozer_smoke` |
| goblin dissolved (A 19, B 20) | A: `K a s m l t u v w F G H V B P $ & ' (`; B adds `R` (the headband) | GOB-02 death palette subset plus `$` acid_0_deep `#0d3034`, `&` acid_2_mid `#197a7e`, `'` acid_3_light `#2eb2a8`, `(` acid_4_lit `#78e2d4` (accent) from HZB-AD1 `dfx_acid` |
| llama burned (18) | `K a s m l p h T t o g r R O B P ; /` | LLAMA-02 death palette subset plus the two steam keys |
| llama dissolved (18) | `K a s m l L p T e r R O B P $ & ' (` | LLAMA-02 death palette subset plus the four acid keys |

Accent keys (exempt from the orphan rule): `w` (goblin), `T`, `e` (llama), `P`, `(`. Bones use the approved tooth or eye white (`w` goblin, `e` and `L` llama) with the species outline. Steam uses only `;` and `/` (no `*` steam_2): the wisps must not read as white sparks at 1x.

## 5. Frames and timing

Ticks at 60 Hz. **K** = frozen key (pixel-identical to the committed key grid; frozen-keys fixture). **I** = in-between the execution draws from the neighbouring approved frames and keys. Wisp drift and bubble frames change only the `steam` or `acid` layer.

**Goblin burned** (`goblin_{a,b}_burned_h36`, 8 frames)

| # | Tag | Role | Content | Ticks |
| --- | --- | --- | --- | --- |
| 0 | `scald_contact` | I | GOB-01 frame 16 (hurt) with the steam bank engulfing the legs and the first pallor (skin `m` to `l` only on the face and hands) | 6 |
| 1 | `scald_contact` | I | between 16 and 24: knees buckling, full pallor, eyes turning (`e` and `w` mixed); the club let go and moved about half of the way to its planted place in key 0 | 6 |
| 2 | `scald_contact` | K | key 0 `scald_kneel` | 12 |
| 3 | `scald_contact` | I | between 24 and 25: toppling sideways off the club | 6 |
| 4 | `scalded_remains` | K | key 1 | hold |
| 5, 6 | `scalded_steam` | I | key 1 with the five wisps drifted (wisp phase +2 and +4, same columns) | 12 each, looped |
| 7 | `scalded_cooled` | I | key 1 with an empty `steam` layer | hold |

**Goblin dissolved** (`goblin_{a,b}_dissolved_h36`, 10 frames)

| # | Tag | Role | Content | Ticks |
| --- | --- | --- | --- | --- |
| 0 | `dissolve_sink` | I | GOB-01 frame 16 (hurt) with an acid splash at the feet and a 20 px pool | 6 |
| 1 | `dissolve_sink` | I | GOB-01 frame 20 (down, first) in a 40 px pool, waterline band at the feet; the club is the slump key's (frame 22) | 8 |
| 2 | `dissolve_sink` | I | GOB-01 frame 21 settling into the pool | 8 |
| 3 | `dissolve_sink` | K | key 0 `dissolve_slump` | 12 |
| 4 | `dissolve_sink` | I | melt mid: the body 2 px lower, the band 4 px, skull and two ribs through | 12 |
| 5 | `dissolve_sink` | I | melt late: a mound with the skull, ribs and the rag above the surface | 12 |
| 6 | `dissolved_residue` | K | key 1 | hold |
| 7, 8 | `dissolved_bubbles` | I | key 1 with bubbles and glints moved (`acid` layer only) | 16 each, looped |
| 9 | `dissolved_settled` | I | key 1 with no bubbles and one glint | hold |

**Llama burned** (`llama_burned_h64`, 7 frames)

| # | Tag | Role | Content | Ticks |
| --- | --- | --- | --- | --- |
| 0 | `scald_contact` | K | key 0 `scald_rear` | 12 |
| 1 | `scald_contact` | I | LLAMA-01 frame 12 sodden and sloughed, the dribble falling | 8 |
| 2 | `scald_contact` | I | LLAMA-01 frame 13 likewise, steam bank thinning | 8 |
| 3 | `scalded_remains` | K | key 1 | hold |
| 4, 5 | `scalded_steam` | I | key 1 with drifted wisps | 12 each, looped |
| 6 | `scalded_cooled` | I | key 1 with an empty `steam` layer (the molten crust stays) | hold |

**Llama dissolved** (`llama_dissolved_h64`, 9 frames)

| # | Tag | Role | Content | Ticks |
| --- | --- | --- | --- | --- |
| 0 | `dissolve_sink` | I | LLAMA-01 frame 11 with a splash under the hooves and a 30 px pool | 6 |
| 1 | `dissolve_sink` | I | LLAMA-01 frame 13 into a 70 px pool, band at the legs | 8 |
| 2 | `dissolve_sink` | K | key 0 `dissolve_slump` | 12 |
| 3 | `dissolve_sink` | I | melt mid: band 4 px, the rib hole widened, the head lower | 12 |
| 4 | `dissolve_sink` | I | melt late: mound, ribs and spine above the surface, the skull | 12 |
| 5 | `dissolved_residue` | K | key 1 | hold |
| 6, 7 | `dissolved_bubbles` | I | key 1 with bubbles moved | 16 each, looped |
| 8 | `dissolved_settled` | I | key 1, quiet surface | hold |

Loop lengths: the steam loop runs 150 ticks after the remains key lands, then `scalded_cooled` holds; the bubble loop runs 240 ticks, then `dissolved_settled` holds. Both numbers are presentation data in the manifest (ELEM-AD6).

Rules for every in-between: the contact row stays on the pivot row (the body never floats or sinks below row 55 / 71: sinking is drawn by the acid covering the body, not by moving the sprite down), the outline is closed with gore hidden, no orphan or isolated pixels, no new colours.

## 6. How the finish replaces the down frames

- The finish is a **pose override**, like `Crushed`: from the defeat tick the presenter draws the elemental sheet at the body's position and facing, and the scene's own enemy sprite (the `down` frames) is suppressed for that body. A lethal environment hit already leaves the body in place (`crush()`, no knockback), so the sheet starts where the enemy stood.
- The knockback blood script does **not** run (no drops, no splats): the elemental frames carry their own gore. The dissolved finish may spawn at most two small acid-tinted floor decals at the pool edge only if the execution needs them for contact with uneven floors (presets 2 to 4; ELEM-Q4).
- No launched parts or gibs: the club stays on the sheet (`weapon` layer). The goblin's pineapple club is never dissolved.
- The held last frame (`scalded_cooled`, `dissolved_settled`) is the corpse until the room's corpse cleanup, exactly as the down corpse is today.

## 7. Gore presets and reduced motion

| Preset | Burned | Dissolved |
| --- | --- | --- |
| 4 Full, 3 Medium | all layers | all layers |
| 2 Reduced | `gore` muted with the GOB-02 / LLAMA-02 remap (`R`, `P`, `b` to `B`); the llama's raw `g` patches stay (skin, not blood) | blood in the pool muted the same way |
| 1 Off | `gore` hidden: pale blistered goblin with white eyes; sodden llama with bald dark patches; steam and molten stay | `gore` hidden: the pool, bones and residue stay; no blood |

Preset 1 keeps every silhouette and the cause read: steam is still steam, the pool still eats the body. Bones are not gore (they are the dissolve's read) and stay at preset 1, as LLAMA-02 keeps silhouettes; at 1x they are small and bloodless.

**Reduced motion** (`HudSettings::reduced_motion`): the steam and bubble loops do not play; the remains key jumps straight to `scalded_cooled` / `dissolved_settled` after its first hold of 12 ticks. The sink frames still play (they are the death, not ambient motion). Presentation only.

## 8. Code contract

Presentation only. No simulation type, event, hash, golden, replay or `MANIFEST_HASH` (`0xe93d_fd1c_84ba_336d`) changes; `species_death_profiles.json` stays byte-identical; the window hash equals the headless hash.

1. `CauseClass` gains `Scald` and `Dissolve` (serde `scald`, `dissolve`).
2. `CauseClass::ladder`: `Environment { class: Steam }` becomes `[Scald, Blunt]`, `Environment { class: Acid }` becomes `[Dissolve, Blunt]`. Every other cause keeps its ladder. `excluded_kinds` is unchanged (steam and acid still never play `Slammed`).
3. `RecipeKind` gains `Burned` and `Dissolved`; `Recipe::required_class`: `Burned` needs `Scald`, `Dissolved` needs `Dissolve`. Neither has a force minimum (any lethal steam or acid hit scalds or dissolves; `min_force` `routine`).
4. A new overlay `assets/data/death/species_death_profiles_elemental.json` (schema 2, `recipes_first` only) gives `goblin` the recipes `{ kind: burned, finish: goblin_burned, causes: [scald], min_force: routine }` and `{ kind: dissolved, finish: goblin_dissolved, causes: [dissolve], min_force: routine }`, and `llama` the same with `llama_burned` and `llama_dissolved`. It is merged in front of whatever profile set the presenter uses (global, cf02, cf02 + trogs): one cached set per combination, as `with_trogs` does.
5. Selection order (unchanged algorithm): walk the ladder; for each class the first matching, non-excluded recipe in file order wins; else the species fallback; else the generic fallback. So a goblin or llama in a presenter with the elemental overlay plays `burned` / `dissolved` (`degraded` false); every other species, and every presenter without the overlay, falls to the `Blunt` rung and plays exactly today's finish with `degraded` true.
6. `death_present::Finish` gains `Burned` and `Dissolved`; `Finish::from_id` maps `goblin_burned` and `llama_burned` to `Burned`, `goblin_dissolved` and `llama_dissolved` to `Dissolved`. The scripts play the section 5 tags for the death's variant (goblin A, goblin B, llama) and suppress the scene sprite as in section 6.
7. Gating (changed by the owner rule "everything on main, on by default", ELEM-Q1): `DeathPresenter::with_elemental(arts)` loads the six atlases and switches the profiles to the overlaid set. `floor01_scene` calls it **by default**; the presentation flag `--no-elemental-finishes` is the off switch. With it every frame drawn is what it was before this change (steam and acid kills play the ordinary knockback and down).
8. Evidence lab: `--death-lab-elemental burned|dissolved` plays that finish for every goblin and llama defeat, like `--death-lab-trog`, so a deterministic pilot that kills with a jab can show both finishes.

Ladder rows after the change (the ENV-FINISH-A table, extended):

| Hazard class | Ladder | Excluded |
| --- | --- | --- |
| `FallingMass`, `Slide`, `Wheel` | `[Crush, Blunt]` | none |
| `Blast` | `[Blast, Blunt]` | none |
| `Steam` | `[Scald, Blunt]` | `Slammed` |
| `Acid` | `[Dissolve, Blunt]` | `Slammed` |

## 9. Acceptance targets

| ID | Target |
| --- | --- |
| ELEM-AT1 | At 1x on the Floor 1 background, a reviewer who has not read this spec names the steam death as "boiled / scalded" and the acid death as "melted / dissolved" from the remains frames alone, next to the routine corpse. |
| ELEM-AT2 | Every frame of the six atlases lints clean: 0 orphan and 0 isolated pixels with all layers, and again with `gore` hidden; at most 20 colours per atlas; canvas margin `[1, 0, 1, 0]`. |
| ELEM-AT3 | The committed keys are frozen: the frames marked K in section 5 are pixel-identical to the key grids (frozen-keys fixture), on every layer. |
| ELEM-AT4 | With `gore` hidden, `body` (+ `weapon`, + `accessory`) is a closed, outlined sprite on every frame, and no `B`, `P` or `b` pixel is drawn. |
| ELEM-AT5 | The contact row of every frame is the pivot row; the sheet starts at the body's position on the defeat tick, with no pop (the first frame's bbox overlaps the last drawn enemy frame's bbox by at least 80 %). |
| ELEM-AT6 | `steam`, `acid` and `molten` are drawn at every preset; the preset 2 remap touches only `gore`. |
| ELEM-AT7 | Unit tests: the two new ladders; `required_class` rejects a `burned` recipe listing another class (and the reverse); a goblin and a llama select `burned` / `dissolved` through the overlay at every force; every other species, and the profiles without the overlay, select exactly the finish of today for steam and acid (same id, `degraded` true); `excluded_kinds` still blocks `Slammed`. |
| ELEM-AT8 | With `--no-elemental-finishes` the presenter draws byte-identical frames to today in an existing pilot (a capture comparison or a presenter-state test). |
| ELEM-AT9 | Reduced motion skips the steam and bubble loops and lands on the cooled or settled frame; a test pins it. |
| ELEM-AT10 | No golden, replay hash, eval log or `MANIFEST_HASH` changes; `cargo test` passes with the updated `heavy_acid_and_steam_never_select_a_slammed_finish` (now: never `Slammed`; goblin and llama play `Burned` / `Dissolved` with the overlay and `KnockbackDown` without it). |

## 10. Adopted defaults

| ID | Default | Why |
| --- | --- | --- |
| ELEM-AD1 | Scope is goblin (A, B derived) and llama; every other species falls back to its blunt finish through the ladder. | The two species with approved death sets and with steam and acid rooms. |
| ELEM-AD2 | Burned key poses: the goblin kneels on its club (GOB-01 24) then lies as the corpse (25); the llama rears (LLAMA-01 11) then lies down (14). | Reuses the approved acting; the scald reads from colour and steam, not a new pose. |
| ELEM-AD3 | Dissolved keys stay on the pivot row: the sink is drawn by the acid covering the body, not by moving the sprite. | Keeps the contact row rule and the presenter placement of every other finish. |
| ELEM-AD4 | Steam, acid and molten are always-shown layers; bones are not gore and stay at preset 1. | Cause feedback must survive preset 1 (LLAMA-02 ruling 2 precedent). |
| ELEM-AD5 | The goblin burned atlas remaps `x` wood_dark to `r` rag_dark to stay at 20 colours; the llama's raw patches go on `gore` over bald `s`/`p` patches on `body`, so preset 1 shows no red. | Colour budget; bloodless preset 1. |
| ELEM-AD6 | Steam loop 150 ticks, bubble loop 240 ticks, then a still frame; reduced motion skips both loops. | Ambient motion ends before the room's next fight beat. |
| ELEM-AD7 | No blood script, parts or gibs for these finishes; the pineapple club survives the acid. | The finish is the sheet; the club gag is the tone. |
| ELEM-AD8 | **On by default**; `--no-elemental-finishes` is the off switch (orchestrator override of the original default-off, owner rule "everything on main, on by default"). | The owner reviews game feel after merge and can switch it off or change values in a follow-up. |
| ELEM-AD9 | `goblin_engineer` and the troglodytes fall back (no derived art in this order). | Keeps the order small; a later order can derive them from these keys. |
| ELEM-AD10 | The club never moves in the dissolve: the pineapple club of both goblin dissolved sheets stays at the slump key's position and pixels (GOB-01 frame 22, x 44 to 56) from frame 1 to the residue, never drifting (the 46 to 44 drift of frame 20 is gone) and never reappearing whole; it sinks only where the rising acid covers it, so the residue pool is as wide as the slump's (x 3 to 62) and the club shows only above its surface (design decision of the orchestrator after the independent review). | Review finding: the club jumped from x 46 to 44 and came back whole beside the pool. |

## 11. Open questions

| ID | Question | Size |
| --- | --- | --- |
| ELEM-Q1 | Turn the finishes on by default? | answered: on by default (owner rule "everything on main, on by default"); the off switch is `--no-elemental-finishes` |
| ELEM-Q2 | Derive Engineer (pot and wrench) and troglodyte elemental sets from these keys? | M |
| ELEM-Q3 | Give `Burned` and `Dissolved` their own finish notice headline (AUDFIN `DefeatFinish`) and audience reaction? | S |
| ELEM-Q4 | Does the dissolved pool need floor decals at the edge to sit on uneven floor tiles, or is the sheet's pool enough? | S |
| ELEM-Q5 | Should preset 1 also hide the bones of the dissolved remains (a pool and a mound only)? | S |

## 12. Execution checklist (done)

1. Draw the in-betweens of section 5 from the approved frames and the keys (extend `scripts/author_elemental_keys.py` or add `scripts/author_elemental_finish.py`); copy the keys pixel for pixel. Derive goblin B from A plus the GOB-01 B `accessory` layer (GOB-02B rules).
2. Write the six atlases under `assets/source/characters/goblin/death/` and `assets/source/characters/llama/death/` (`goblin_{a,b}_burned_h36`, `goblin_{a,b}_dissolved_h36`, `llama_burned_h64`, `llama_dissolved_h64`), each with its `.pixelart.json` (tags, `max_colors` 20, orphans and isolated 0, `canvas_margin` `[1, 0, 1, 0]`, `unique_frames`, `holes`, bbox rules, `frozen_keys` fixture `tests/fixtures/elemental_keys.json`), `.ase` via `scripts/export_assets.sh`, manifests in `assets/manifests/` with tick rows, `always_shown_layers` and the loop lengths.
3. Add the provenance rows and checksums to the death-art manifests and READMEs the other death sets use; run `python3 scripts/validate_assets.py`, `python3 -m scripts.pixelart validate` on each set, and the art unittests (add `tests/test_art_elemental_finish.py`: layer rules, preset 1 closure, palette, frozen keys, `--check` of the author script).
4. Rust: section 8 items 1 to 8, the overlay JSON, the `Finish` variants and scripts, `with_elemental`, the two flags. Update `heavy_acid_and_steam_never_select_a_slammed_finish` and `env_finish_a_ladders_for_all_six_hazard_classes`; add the ELEM-AT7 to AT10 tests. Update `docs/03-tech/env-finish-a.md` (close ENVF-Q1) and `docs/03-tech/species-death-profiles.md`.
5. Evidence in `docs/evidence/env-finish-elemental/`: a 4x contact sheet of every frame at presets 4, 2 and 1; GIFs of the four finishes at 1x and 3x; in-scene stills at gameplay scale from a deterministic pilot with `--death-lab-elemental burned` and `dissolved` (boiler room for steam, hazards room for acid if a pilot reaches them; otherwise the lab flag on an existing goblin and llama pilot); `SHA256SUMS`.
6. Full local check list on the final head: `cargo fmt --check`, `cargo clippy`, `cargo test`, `python3 scripts/check_docs.py`, `python3 scripts/validate_assets.py`, art unittests.

## 13. Execution record

Executed by Claude Sonnet (`scripts/author_elemental_finish.py all|contact [--check]`, `scripts/make_elemental_finish_evidence.sh`); all of section 12 is done. Deviations and adopted defaults of the execution, for the review:

- **Frozen-key fixtures** are four files, one per kind (`tests/fixtures/elemental_{goblin,llama}_{burned,dissolved}_keys.json`), not one: the key frames differ per sheet. Variant B shares variant A's digests over A's layers.
- **Frame 0 of the burned goblin** drops the darkest skin key `a` to `s` outside the face (the burned palette has no `a`, section 4); the face takes the one-step ramp. Frame 1 shows one `e` pixel (a yellow iris half cooked) inside the 20 colours.
- **Margin**: GOB-01 frame 16's club leaf sits on column 0, so the three frames derived from it (burned 0 and 1, dissolved 0) are moved one column right (`canvas_margin` `[1, 0, 1, 0]`).
- **Goblin B dissolved** has no missing-tooth `o` (the dissolved palette is at 20 colours with the headband `R`); on the residue frames the headband lies across the skull.
- **Holes**: the toolkit rule runs at connectivity 8 with an explicit allowlist of the sealed pockets that are inherited from approved frames (GOB-01 16 and 23, the llama's legs under the new pool) or sit inside a frozen key (the steam banks of `scald_kneel` and `scald_rear`); every entry carries its reason. Small sealed pockets (4 px or less) the folds of an in-between left are closed.
- **Closure (ELEM-AT4)** is tested as: with gore hidden, every gore pixel lies over a drawn pixel of another layer (the sprite is complete without it, silhouettes equal at presets 1 to 4), no `P` or `b` is drawn and `B` only as the B headband. The approved source frames themselves have non-`K` rim pixels, so a strict `K` rim rule would fail them.
- **Evidence stills** use the lab flag (no pilot reaches a real steam or acid kill): `docs/evidence/env-finish-elemental/README.md`.
- **ELEM-AD10, the club never moves in the dissolve** (review fix). In both goblin dissolved sheets the pineapple club is GOB-01 frame 22's club (x 44 to 56) on frames 1 to 9, cut only where the acid covers it: frames 1 to 3 show it as the slump key does, frames 4 to 9 sunk to the pool surface (rows 47 to 50, 33 px). The residue key (GD2) was re-keyed to that club and its pool widened to the slump's x 3 to 62 so no club pixel reappears beside it; the key grid, the frozen-key fixture and the evidence were regenerated. Frame 0 keeps the club in the hand (frame 16), the only jump.
- **Burned frame 1 buckle** (review fix): the 5 px shift is replaced by the knees buckling with the club let go and moved half of the way to its planted position in key 0 (9 columns and 4 rows of the squashed frame 16 club pixels, no new colour).
- **Evidence GIFs** (section 12, item 5): the four finishes at 1x and 3x, `docs/evidence/env-finish-elemental/gif_*`, written by `python3 scripts/author_elemental_finish.py gifs`.
