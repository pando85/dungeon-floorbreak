# Floor 1 remaining enemies: Rat, Scatterer, Brood Guardian, Bomb Bard, Copper Chopper (ENEMY-D)

**Status:** design adopted (orchestrator defaults); owner art review pending. **ENEMY-1 (the `warren`) is implemented**, merged status and game feel pending (executor findings ENEMY-Q26 to Q32 below, answered, adopted or fixed; ENEMY-AD-CORRIDOR answers ENEMY-Q27); **ENEMY-2 (the `yard`) is implemented**, merged status and game feel pending (executor findings ENEMY-Q33 to Q38 below, each a reading used or a reported miss, none tuned around, all adopted by the orchestrator in the PR #355 review (YE-2 floor 700, yard eval 12/12); the Chopper's crash, smoke and dust frames are owner art review pending). Design and keys: Claude Opus (ENEMY-D). Execution: Claude Sonnet in ENEMY-1 (`warren`: Rat, Scatterer, Brood Guardian, egg clutch) and ENEMY-2 (`yard`: Bomb Bard, Copper Chopper, crash VFX). Nothing here is accepted game feel: the owner judges it in play after merge.

This is an **execution spec**. Every number below is the adopted value for the first implementation: an executor puts it in data and does not re-decide it. A number that cannot be met is reported back (an eval row that fails, a box that does not fit the art) and goes back to design; the executor does not tune around it. Every number is still a tuning knob for the owner's game-feel review.

Sources: the art specs and manifests [RAT-01](../02-art/rat-01-spec.md), [SCAT-01](../02-art/scat-01-spec.md), [BROOD-01](../02-art/brood-01-spec.md), [BARD-01](../02-art/bard-01-spec.md), [CHOP-01](../02-art/chop-01-spec.md) and [VFX-01](../02-art/vfx-01-spec.md); the concepts in [floor-01-minor-enemy-concepts.md](../02-art/floor-01-minor-enemy-concepts.md) and [floor-01-enemy-concept-roster.md](../02-art/floor-01-enemy-concept-roster.md); the placements in [floor-01-quiet-setpieces-and-transitions.md](floor-01-quiet-setpieces-and-transitions.md) (slot S1, K12, K14); the death pattern in [species-death-profiles.md](../03-tech/species-death-profiles.md) and [generic-blast-slicer.md](../03-tech/generic-blast-slicer.md); the code contracts of `src/scene_enemy.rs`, `src/encounter.rs`, `src/trog.rs` with `src/combat_scene/trog.rs`, `src/thrown_charge.rs`, `src/blast.rs`, `src/f01_late.rs`, `src/f01_trog.rs` and `assets/levels/f01_late/manifest.json`. Evidence for the keys and the gates: [docs/evidence/enemy-d/](../evidence/enemy-d/README.md).

**Living-horizon fit:** fits [character-progression-horizon.md](character-progression-horizon.md). No new button, verb or unlock. The five enemies make the existing kicks, stomps, jumps, missiles and wall impacts matter in new ways (the "increasing tactical depth" line): low bodies under the punch line ask for feet and timing, a guarded spawner asks for target priority, a lobbed bomb asks for a kick back, a charging vehicle asks for a jump next to a wall.

**Tone:** [antihero-tone.md](antihero-tone.md) holds. These are vermin, a nest and two goblin crews doing a dirty job badly. No heroic set piece; the crash is a wreck, not a stunt. No music mechanics for the Bard (concept guardrail), no explode-on-death for the Scatterer.

## 1. Conventions

- **Ticks:** 60 Hz fixed update. "Tick n" of a state counts from 0 on the state's first tick.
- **Boxes:** pivot-relative, half-open `[x0, x1) x [y0, y1)`, y up from the feet, authored facing **right** (all five sprites face right); mirror x for facing left (`[-x1, -x0)`). The JSON shape is the troglodyte one (`{ "x0", "x1", "y0", "y1" }`, `assets/data/gameplay/enemy_trog_v0.json`). Where a manifest gives frame pixels, this spec has already converted them.
- **Speeds:** px per tick unless marked px/s.
- **Hero bands** (grounded hero, from the feet, half-open): jab `[29,35)`, haymaker `[27,38)`, push kick `[18,28)`, magic missile bolt `[16,22)`, swat `[5,11)` (0 damage), pounce `[0,17)`, and the **stomp**: Down + Physical on the ground, box `[6,26) x [0,10)` in front of the grounded Carl (`q02_stomp_box`). In the air, Down + Physical is the **dive stomp** `[-10,16) x [-14,4)` (`q52_dive_box`) and Physical the **air kick** `[4,30) x [-16,20)` (`q50_air_kick_box`), both from the airborne hero's feet: they reach any enemy whose top they meet from above. Every verb deals 1 damage (swat 0). Hero health 4.
- **Front gap:** the horizontal distance from the enemy's **pivot** to the target hero's **near hurtbox edge** (the edge of the hero's hurtbox closest to the pivot), measured along the enemy's facing; negative when the edge is behind the pivot. Every `*_range_px`, `stop_px`, `keep_*_px` and `throw_*_px` below is a front gap.
- **In-view rule (ENEMY-AD-SEEN):** a new kind may enter `Tell` only on a tick on which its idle hurtbox (`hurt_idle`, mirrored by its facing) lies fully inside the simulation camera's view: `body.left >= ctx.view_x.0 && body.right() <= ctx.view_x.1` (`SlotStepCtx::view_x`, the hashed 640 px scroll camera; the slime's `in_view` precedent in `src/combat_scene/slime.rs`, margin 0). It binds every kind with a tell (`rat`, `swarmer`, `swarm_guard`, `bomb_lobber`, `sidecar_ram`). For the three melee kinds it never blocks in practice (their tell ranges keep the body within 80 px of a hero, and the camera keeps a hero at least 96 px from either view edge); a unit test asserts that. For the Bard and the Chopper it is the gate that keeps a tell from starting off screen; their states say what they do while out of view.
- **Blast on a slot enemy:** the troglodyte rule. A blast in reach deals `profile.boss_damage` (4 for the thrown charge); 0 means immune (`apply_blast` returns `None`). The defeat cause is `SlotBlast::cause()` (Explosion, credited to the charge owner).
- **Engine ids** (ENEMY-Q1): `rat`, `swarmer` (Scatterer), `swarm_guard` (Brood Guardian), `swarm_clutch` (egg clutch, ENEMY-Q14), `bomb_lobber` (Bomb Bard), `sidecar_ram` (Copper Chopper). Display names live in data only (`display_name` in the tuning file), never in code paths. The fan-concept names are the replaceable layer.
- **Tuning files** (new, IP-neutral, pinned with a `TUNING_HASH` like `enemy_trog_v0.json`): `assets/data/gameplay/enemy_swarm_v0.json` (rat, swarmer, swarm_guard, swarm_clutch; ENEMY-1) and `assets/data/gameplay/enemy_yard_v0.json` (bomb_lobber, sidecar_ram; ENEMY-2). Every field named in sections 3 to 8 is a key in those files.
- **Target id blocks** (the TROG `+0x300` and TUSK `+0x500` precedent, offsets from `SLOT_ID_MIN`, plus the roster index or spawn ordinal): `rat` `+0x600`, `swarmer` roster `+0x640`, `swarmer` clutch spawns `+0x680 + 8 * clutch_index + ordinal`, `swarm_guard` `+0x6C0`, `swarm_clutch` `+0x6E0`, `bomb_lobber` `+0x700`, `sidecar_ram` `+0x740`. The executor asserts no overlap with existing blocks in a test.
- **Attack token:** `rat` and `swarmer` take the scene's attack token (`SlotStepCtx::token_free`, `SlotEnemy::holds_token`) to start a tell and release it at the end of recover, so one small biter tells at a time. `swarm_guard`, `bomb_lobber` and `sidecar_ram` ignore the token.
- **Retry:** `on_retry` restores the spawn state of every new kind exactly (positions, HP, timers, clutch spawn count 0).

### 1.1 Reach matrix (grounded verbs against the idle hurtbox)

| Verb | Rat `[0,12)` | Rat lunge `[0,20)` | Scatterer `[3,12)` | Guardian `[8,29)` | Guardian tell `[7,35)` | Clutch `[0,24)` | Bard `[0,35)` | Chopper `[0,40)` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| jab | no | no | no | no | **yes** | no | yes | yes |
| haymaker | no | no | no | yes | yes | no | yes | yes |
| push kick | no | **yes** | no | yes | yes | yes | yes | yes |
| bolt | no | **yes** | no | yes | yes | yes | yes | yes |
| swat (0 dmg) | yes | yes | yes | yes | yes | yes | yes | yes |
| pounce | yes | yes | yes | yes | yes | yes | yes | yes |
| stomp (ground) `[0,10)` | yes | yes | yes | yes | yes | yes | yes | yes |
| air kick, dive stomp (airborne, from above) | yes | yes | yes | yes | yes | yes | yes | yes |

The low row is the point: under the punch line only feet (the ground stomp, the air kick and the dive stomp), pounces and timed counters work. The ground stomp reaches the Guardian only at its 8 to 10 px foot band, which is enough. A unit test per kind asserts every cell of its column against the shipped boxes.

## 2. Roster summary

| Engine id | Display | Room, beat | HP | Move | Tell (ticks) | Hit | Contact | Answer in one line |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `rat` | Dungeon Rat | warren W1, pack of 3 | 1 | 1.5 | 24 | bite 1, 60-tick cooldown | none | stomp or pounce; kick or bolt into the lunge |
| `swarmer` | Scatterer | warren W2, 2 + clutch spawns | 1 | 1.25 (flee 2.0) | 26 | bite 1 | none | stomp, air kick, pounce; break the clutch first |
| `swarm_guard` | Brood Guardian | warren W2 | 6 | 0.75 | 30 (armored) | shove 1 + knock | none | haymaker, kick, bolt from outside the tell; kick it into the bank |
| `swarm_clutch` | egg clutch | warren W2 | 3 | static | none | none | none | three kicks, bolts, stomps or pounces |
| `bomb_lobber` | Bomb Bard | yard Y1 | 3 | 0.75 | 40 | bomb, 90-tick fuse | none | rush and cancel the tell; kick the bomb back |
| `sidecar_ram` | Copper Chopper | yard Y2 | 8 | 3.667 (220 px/s) charge | 48 | ram 2 + knock | none | jump it in front of a wall: the crash wrecks it |

## 3. Rat (`rat`, display "Dungeon Rat")

**Role:** corridor nuisance in packs of 2 or 3; teaches that the punch line has a floor under it (ENEMY-Q2). Art: RAT-01, `assets/source/characters/rat/rat_h18.grid.json`, `assets/manifests/rat-01.json`, frame 64 x 28, pivot (30, 27), 18 px tall.

### 3.1 Data (`enemy_swarm_v0.json`, key `rat`)

| Field | Value | Note |
| --- | --- | --- |
| `display_name` | `"Dungeon Rat"` | data only |
| `hp` | 1 | ENEMY-Q2 |
| `walk_px_tick` | 1.5 | 90 px/s hunt |
| `leash_px` | 256 | from `home` (the roster x); **ENEMY-AD-CORRIDOR:** it applies only while no hero stands in the rat's `corridor` span (sidecar data, below) |
| `stop_px` | 20 | stops this far from the target hero's near edge |
| `tell_range_px` | 30 | front gap at or under which it may tell |
| `tell_ticks` | 24 | frame 9 for 6, frame 10 for 18 |
| `strike_start`, `strike_end` | 26, 29 | bite hitbox ticks of the attack clock (frame 12) |
| `attack_total_ticks` | 36 | tell 24 + smear 2 + impact 4 + snap-back 6 |
| `skitter_px` | 24 | backs off after the bite at `walk_px_tick` |
| `cooldown_ticks` | 60 | from the end of the attack (tick 36) to the next allowed tell (ENEMY-Q2) |
| `bite_damage` | 1 | |
| `knock_vx`, `knock_vy` | 90, 80 | px/s on the bitten hero |
| `swat_stun_ticks` | 30 | a swat flips it (hurt frames), no damage |
| `swat_knock_vx` | 60 | px/s |
| `swat_knock_ticks`, `wall_margin_px` | 12, 16 | the knock lasts the stun's first 12 ticks; a walker stays 16 px inside the walls (data, were code constants) |
| `hitbox` | `[14,27) x [6,15)` | the manifest bite box, frame 12 only |
| `hurt_idle`, `hurt_walk`, `hurt_tell` | `[-14,20) x [0,12)` | manifest `hurtbox_idle_move_tell` |
| `hurt_lunge` | `[-14,24) x [0,20)` | **new**, frames 11 to 13 (ENEMY-Q13) |
| `hurt_stun` | `[-13,5) x [0,21)` | manifest `hurtbox_hurt` |

### 3.2 States

| State | Frames (ticks each) | Exit |
| --- | --- | --- |
| `Idle` | 0, 1, 2 loop (10, 8, 10) | beat trigger fires (roster `trigger_x` plus `delay_ticks`) → `Hunt` |
| `Hunt` | 3 to 8 loop (4 each) | front gap ≤ `tell_range_px`, the target grounded, cooldown done, token free → `Tell`; target beyond `leash_px` from home **and no hero inside the `corridor` span** → `Return` (ENEMY-AD-CORRIDOR) |
| `Tell` | 9 (6), 10 (18) | tick 24 → `Lunge` |
| `Lunge` | 11 (2, body +4 px), 12 (4, body +6 px, bite active ticks 26 to 29 of the attack clock), 13 (6, body -4 px) | tick 36 → `Skitter`; releases the token |
| `Skitter` | 3 to 8 played backwards, facing kept | 24 px covered or a solid met → `Hunt` (cooldown runs from tick 36) |
| `Return` | 3 to 8 loop | at home → `Idle`; a hero back inside the leash, or any hero inside the `corridor` span → `Hunt` |
| `Stun` (swat) | 14 (4), 15 (8), then 15 held to 30 ticks | → `Hunt`, cooldown restarted |
| `Down` | see 3.4 | none; no hurtbox |

Target: the nearest living hero by pivot distance (ties: Carl). One bite per lunge and hero. The lunge moves the body only on its frames (net +6 px); it does not chase.

### 3.3 Reactions

| Stimulus | Reaction |
| --- | --- |
| jab, haymaker | pass over (no overlap at any state) |
| push kick | only in `Lunge` (`hurt_lunge` reaches 18 to 20): defeat, cause Melee |
| bolt | only in `Lunge` (16 to 20): defeat |
| stomp (ground), dive stomp, air kick | defeat (stomp and dive stomp: crush class) |
| pounce | defeat |
| swat | `Stun` 30 ticks, knock 60 px/s away, no damage |
| blast | `boss_damage` ≥ 1: defeat, cause Explosion |
| launched body (`apply_contact`, speed ≥ 120 px/s) | defeat, cause Melee credited to the instigator |
| goblin wall slam nearby | none |

### 3.4 Death

- `DefeatCause` as above; the finish is presentation only.
- Profile row in the new overlay `assets/data/death/species_death_profiles_swarm.json` (schema 2, `add_species`, the troglodyte overlay's shape): `rat`, `body_material` organic, `fallback_finish` `rat_down`, recipes `knockback_down` → `rat_down` for causes `blunt`, `crush`, `shear` at `routine`.
- `rat_down` plays 14 (4), 15 (8), 16 (4), 17 (8), 18 held for a blunt defeat; a crush defeat (stomp or dive stomp) skips to 16, 17, 18.
- **Blast cut** (`assets/data/death/blast_cuts/rat.json`, `wired: generic`, source frame 0 layer `body`, `recolour: "auto"`), rules in source pixels, first match wins: `head` `x [41, null]`; `leg_far` (the tail) `x [null, 14]`; `leg_near` `x [34, 40], y [23, null]`; `torso_lower` `x [15, 27]`; rest `torso_upper`. Then `author_blast_parts.py sheets` writes `rat_exploded` (blast, catastrophic).

### 3.5 Bot answer

Carl: walk at the pack; when a rat's pivot is 8 to 40 px in front of Carl's pivot, ground stomp it (Down + Physical: the box `[6,26)` meets the rat's mirrored `[-20,14)` body up to 46 px). If a rat enters `Lunge` with a front gap of 30 px or less, push kick it. Two rats within 24 px of each other: jump and dive stomp onto the pair. Donut: pounce the nearest rat; swat a rat in `Tell` within 20 px, then pounce it.

## 4. Scatterer (`swarmer`, display "Scatterer")

**Role:** a low 1 HP swarm that breaks and runs (ENEMY-Q3). Art: SCAT-01, `assets/source/characters/scatterer/scat-01.grid.json`, `assets/manifests/scat-01.json`, frame 48 x 32, pivot (24, 31), 15 px tall. **No explode-on-death** in any form: a Scatterer's defeat never spawns a charge, a blast, a hazard or a damage event (unit test).

### 4.1 Data (key `swarmer`)

| Field | Value | Note |
| --- | --- | --- |
| `hp` | 1 | |
| `walk_px_tick` | 1.25 | |
| `flee_px_tick` | 2.0 | |
| `leash_px` | 320 | from the clutch x (spawned) or the roster `home` |
| `separation_px` | 20 | keeps this gap to other swarmers (lower roster index or spawn ordinal holds, the other waits) |
| `tell_range_px` | 26 | front gap |
| `tell_ticks` | 26 | frame 7 for 6, frame 8 for 20 |
| `strike_start`, `strike_end` | 28, 32 | frame 10 (manifest `swing_impact`) |
| `attack_total_ticks` | 47 | tell 26 + dash 2 + impact 5 + recover 14 |
| `cooldown_ticks` | 40 | from tick 47 |
| `bite_damage`, `knock_vx`, `knock_vy` | 1, 90, 80 | |
| `scatter_ticks` | 90 | ENEMY-Q3 |
| `regroup_ticks_max` | 120 | |
| `scatter_blast_extra_px` | 48 | trigger radius = blast `outer_radius` + 48 |
| `scatter_slam_px` | 96 | goblin `WallSlam` or `swarm_guard` wall impact within |
| `scatter_ally_px` | 64 | a `swarmer`, `swarm_guard` or `swarm_clutch` defeat within |
| `spawn_grace_ticks` | 30 | a clutch spawn cannot tell for this long |
| `hitbox` | `[16,24) x [1,7)` | manifest `attack_hitbox` (frame 10 only) |
| `hurt_idle`, `hurt_walk`, `hurt_recover` | `[-15,15) x [3,12)` | manifest `hurtbox` |
| `hurt_tell` | `[-16,15) x [3,16)` | manifest `hurtbox_tell_hold` (frame 8) |
| `swat_stun_ticks`, `swat_knock_vx` | 30, 60 | |
| `swat_knock_ticks`, `wall_margin_px` | 12, 16 | as the rat (data, were code constants) |

### 4.2 States

| State | Frames (ticks) | Exit |
| --- | --- | --- |
| `Idle` | 0, 1, 2 loop (10, 6, 10) | beat trigger → `Hunt` |
| `Emerge` (clutch spawn only) | 3 held 12 ticks at the clutch | → `Hunt` (grace runs 30 ticks from spawn) |
| `Hunt` | 3 to 6 loop (4 each) | front gap ≤ 26, target grounded, cooldown and grace done, token free → `Tell`; beyond leash → `Regroup` |
| `Tell` | 7 (6), 8 (20) | tick 26 → `Strike` |
| `Strike` | 9 (2, dash +4 px), 10 (5, bite ticks 28 to 32), 11 (14) | tick 47 → `Hunt`; token released |
| `Scatter` | 3 to 6 loop at 3 ticks each, facing away from the stimulus | 90 ticks → `Regroup`; a new stimulus restarts the 90; a solid ahead stops the motion but not the timer |
| `Regroup` | 3 to 6 loop | moves toward the clutch x (or `home`) until within 32 px or 120 ticks → `Hunt` |
| `Stun` | 12 held 30 ticks | → `Hunt` |
| `Down` | 13 (4), 14 (8), 15 held | none |

A stimulus during `Tell` or `Strike` before tick 28 cancels the attack and releases the token; after tick 28 the strike finishes first. The flee direction is away from the stimulus x (ties: away from the nearest hero).

### 4.3 Reactions

| Stimulus | Reaction |
| --- | --- |
| jab, haymaker, push kick, bolt | pass over (no overlap) |
| stomp (ground), dive stomp, air kick, pounce | defeat, cause Melee (stomp and dive stomp: crush class) |
| swat | `Stun` 30, knock 60 px/s |
| blast | defeat if in reach (`boss_damage` ≥ 1); every surviving swarmer within `outer_radius + 48` of the centre scatters |
| wall slam | a goblin `CombatEvent::WallSlam` or a `swarm_guard` wall impact (5.3) within 96 px: scatter |
| ally defeat | a `swarmer`, `swarm_guard` or `swarm_clutch` defeat within 64 px: scatter |
| launched body ≥ 120 px/s | defeat, cause Melee to the instigator |

### 4.4 Death

- Profile `swarmer`: organic, fallback `swarmer_down` (frames 13, 14, 15), recipe `knockback_down` for `blunt`, `crush`, `shear` at `routine`.
- **Blast cut** `blast_cuts/swarmer.json` (generic, frame 0, `body`, auto recolour): `leg_near` `y [29, null]`; `head` `x [31, null]`; `torso_lower` `x [null, 19]`; rest `torso_upper`. `swarmer_exploded` is a presentation of somebody else's blast, never the Scatterer's own.

### 4.5 Bot answer

Carl: ground stomp the nearest swarmer when its pivot is 8 to 40 px in front (the stomp box `[6,26) x [0,10)` meets the `[3,12)` body); jump and dive stomp onto two that are within 24 px of each other. Donut: pounce. Both: break the clutch before chasing spawns (section 6).

## 5. Brood Guardian (`swarm_guard`, display "Brood Guardian")

**Role:** the heavy that guards the clutch (ENEMY-Q4). Art: BROOD-01, `assets/source/characters/scatterer/brood/brood-01.grid.json`, `assets/manifests/brood-01.json`, frame 80 x 44, pivot (37, 43), 34 px tall.

### 5.1 Data (key `swarm_guard`)

| Field | Value | Note |
| --- | --- | --- |
| `hp` | 6 | ENEMY-Q4 |
| `walk_px_tick` | 0.75 | |
| `zone_left_px`, `zone_right_px` | per room (`warren`: 1384, 1760) | the guard never leaves the zone (roster `home` is the clutch x) |
| `alert_px` | 192 | a hero within this of the clutch x is a target |
| `priority_px` | 64 | a hero within this of the clutch is always the target |
| `tell_range_px` | 40 | front gap |
| `tell_ticks` | 30 | frame 7 for 6, frame 8 for 24 (art hold 24 kept; frame 7 trimmed from 8 to 6) |
| `dash_ticks`, `impact_ticks`, `recover_ticks` | 3, 6, 18 | frames 9, 10, 11; body dx +3, +6, +3 (manifest `swing_hurtbox_dx`) |
| `strike_start`, `strike_end` | 33, 38 | attack clock |
| `attack_total_ticks` | 57 | |
| `rest_ticks` | 50 | walks back toward home |
| `hurt_ticks` | 12 | frame 12 |
| `shove_damage` | 1 | |
| `knock_vx`, `knock_vy` | 260, 160 | px/s on the shoved hero, away from the clutch |
| `kick_knock_px`, `kick_knock_ticks` | 48, 12 | a push kick outside the armor slides it 4 px per tick |
| `wall_impact_damage` | 1 | the `q11_wall_slam_damage` value, read from `cf02_combat_v0.json` |
| `wall_impact_min_px_s` | 120 | the CF02 q11 threshold; the 240 px/s slide always meets it |
| `hitbox` | `[29,43) x [2,14)` | frame 10 only |
| `hurt_idle`, `hurt_walk`, `hurt_recover`, `hurt_rest`, `hurt_hurt` | `[-23,36) x [8,29)` | manifest `hurtbox` |
| `hurt_tell` | `[-25,35) x [7,35)` | manifest `hurtbox_tell_hold` |
| `hurt_swing` | `hurt_idle` shifted by the dash dx | |

### 5.2 States

| State | Frames (ticks) | Exit |
| --- | --- | --- |
| `Dormant` | 0 held | beat trigger → `Guard` |
| `Guard` | 0, 1, 2 loop (14, 10, 14) within 16 px of home, facing the nearest hero | a target inside `alert_px` → `Approach` |
| `Approach` | 3 to 6 loop (6 each) | front gap ≤ 40 → `Tell`; zone edge reached → holds there facing the target |
| `Tell` (armored) | 7 (6), 8 (24) | tick 30 → `Strike` |
| `Strike` (armored to tick 38) | 9 (3), 10 (6, hitbox ticks 33 to 38), 11 (18) | tick 57 → `Rest` |
| `Rest` | 3 to 6 toward home, then 0 to 2 | 50 ticks → `Guard` |
| `Hurt` | 12 held 12 | → `Guard` (from `Guard`, `Approach`, `Rest`, `Strike` recover ticks 39 to 56) |
| `Slide` | 12 held while sliding 48 px over 12 ticks | → `Hurt` remainder; a solid met → wall impact |
| `Down` | 13 (6), 14 (10), 15 held | none |

**Armor:** in `Tell` and `Strike` ticks 0 to 38 every hit deals its damage with a 4-tick flash and no interruption, no slide and no knock.

### 5.3 Reactions

| Stimulus | Reaction |
| --- | --- |
| jab | only in `Tell` (the raised front reaches 29 to 35): 1 damage, armored |
| haymaker, bolt, stomp (ground, at its 8 to 10 px foot band), dive stomp, air kick, pounce | 1 damage; `Hurt` 12 when not armored |
| push kick | 1 damage; when not armored → `Slide` 48 px away from the kicker. **ENEMY-AD-HURT (orchestrator-adopted):** any fresh hit that lands during the Guardian's `Hurt` cancels a running kick slide (the newest hit wins); the code already behaves so |
| swat | no effect (0 damage, no stun) |
| blast | `boss_damage` (4); `Hurt` when not armored |
| **wall impact** | `Slide` meets a solid face (collision body below) (static solid, solid prop or remnant, closed lock, world bound) → `wall_impact_damage` 1, `ForceTier::Heavy`, slide ends; logs `CombatEvent` act `swarm_guard_wall_impact` (new, append-only) at the contact point, which is a scatter stimulus (4.3) and plays `EnemyWallSlam` |
| goblin wall slam nearby | none |
| launched body | no damage, no flinch |

**Slide collision body:** the Guardian's `hurt_idle` box `[-23,36) x [8,29)` mirrored by its facing, swept along the slide each tick; its leading edge (the edge in the slide direction) meets a solid face when it would cross the face of a solid rect that overlaps the body's y span `[8,29)` (the 48 px banks, any static or prop of 9 px or more, a lock and the world bounds all do). The body stops flush with the face on that tick; the impact point is that face at y 18. The same rule with `hurt_idle` `[-10,9) x [0,35)` is the Bard's knock body (7.4).

`WallSlam` stays goblin-only (`CombatEvent::WallSlam` is unchanged); the slot impact is its own event (ENEMY-Q16).

### 5.4 Death

- Profile `swarm_guard`: organic, fallback `swarm_guard_down` (13, 14, 15), recipe `knockback_down` for `blunt`, `crush`, `shear` at `routine`. Its defeat plays `EnemyDefeatHeavy`.
- **Blast cut** `blast_cuts/swarm_guard.json` (generic, frame 0, `body`, auto recolour): `head` `x [58, null]` (head, mandibles and antennae); `leg_near` `y [35, null]`; `torso_lower` `x [null, 33]`; rest `torso_upper`.

### 5.5 Bot answer

Carl: if the clutch is intact, jump over the guard and kick the clutch (section 6); with the guard between you and the left bank, push kick it into the bank. Otherwise wait outside 44 px until the strike ends (tick 57), then haymaker or kick twice and step back. Donut: bolt it from outside 64 px; never pounce into the tell.

## 6. Egg clutch (`swarm_clutch`)

**Role:** the guarded spawner (ENEMY-Q4, ENEMY-Q14). A slot kind with a roster entry, so `defeat_roster` counts it and hits route through `apply_hit`. Art: the ENEMY-D keys, `assets/source/props/floor01/egg_clutch_keys.grid.json` (frame 48 x 32, pivot (24, 31): intact 27 px tall, 42 px wide; damaged; broken 12 px), executed into a runtime atlas in ENEMY-1 (section 11.1).

### 6.1 Data (key `swarm_clutch`)

| Field | Value | Note |
| --- | --- | --- |
| `hp` | 3 | ENEMY-Q4 |
| `hurt_intact`, `hurt_damaged` | `[-18,18) x [0,24)` | under the jab and haymaker lines; kicks, bolts, stomps and pounces reach it |
| `spawn_period_ticks` | 240 | ENEMY-Q4 |
| `spawn_total_cap` | 6 | ENEMY-Q14; then the clutch is spent (no more spawns, still a target) |
| `spawn_dx_px` | 20 | toward the nearest hero |
| `hit_flash_ticks` | 4 | |
| `break_scatter_radius_px` | 96 | the break's own scatter radius (6.2; data, was a code constant; validated 16 to 512) |

### 6.2 Rules

- **Clock:** starts at the beat trigger. Every 240 ticks the clutch is due; it spawns on the first due tick on which (a) it is not broken, (b) `spawn_total < 6`, and (c) the room's living slot enemies (rats, swarmers, the guard and the clutch itself) number **fewer than `max_living` (4)**. After a spawn the clock restarts from 0. A blocked spawn waits, it never queues a second one.
- **Spawn:** one `swarmer` at clutch x ± 20 (toward the nearest hero), state `Emerge`, id from the spawn block. The clutch plays its spawn twitch (11.1).
- **Damage:** 3 HP. HP 3 shows the intact frame, HP 2 and 1 the damaged frame, HP 0 the break burst and then the broken hold. No hurt state, no knock, no slide.
- **Break:** the clutch is defeated (cause as dealt), its hurtbox goes, the spawns stop for good, and every swarmer within 96 px scatters (ally defeat at 64 px plus the break's own 96 px radius). Spawned swarmers already alive stay alive.
- **Clear:** the room's `defeat_roster` goal additionally requires **no living spawned swarmer** (the executor adds this to the warren goal check, ENEMY-Q14).

### 6.3 Reactions

| Stimulus | Reaction |
| --- | --- |
| jab, haymaker | pass over |
| push kick, bolt, stomp (ground), dive stomp, air kick, pounce | 1 damage |
| swat | no effect |
| blast | `boss_damage` (4): breaks |
| launched body | no effect |

### 6.4 Death

Excluded from the blast slicer (add `swarm_clutch` to `blast_cuts/exclusions.json`: "an egg prop; its broken key is its finish"). Profile `swarm_clutch`: organic, fallback `swarm_clutch_broken`, no recipe. Every defeat plays the break burst and holds the broken frame.

## 7. Bomb Bard (`bomb_lobber`, display "Goblin Bomb Bard")

**Role:** a 3 HP lobber that keeps its distance (ENEMY-Q5). Art: BARD-01, `assets/source/characters/goblin/bard/bard_01.grid.json` (layers `body`, `prop`), `assets/manifests/bard_01.json`, frame 64 x 56, pivot (28, 55), 40 px tall. Bomb art: VFX-01 (`bomb_flight` loop and `burst`), `assets/manifests/vfx-01.json`. **No melee hitbox, no contact damage, no music mechanics, no self-detonation, no chaining.**

### 7.1 Data (`enemy_yard_v0.json`, key `bomb_lobber`)

| Field | Value | Note |
| --- | --- | --- |
| `hp` | 3 | |
| `walk_px_tick`, `retreat_px_tick` | 0.75, 1.0 | |
| `leash_px` | 160 | from `home` |
| `keep_min_px`, `keep_max_px` | 128, 208 | preferred front gap to the nearest hero |
| `throw_min_px`, `throw_max_px` | 64, 240 | it throws only with the target's front gap in this band |
| `retreat_max_ticks` | 60 | too close: retreats this long, then throws anyway |
| `first_throw_delay_ticks` | 30 | after the beat trigger |
| `rest_after_burst_ticks` | 60 | one live bomb per Bard; the next tell waits for the burst plus this |
| `tell_ticks` | 40 | frame 7 for 10, frame 8 for 30 (art hold 20 extended to 30, ENEMY-Q5) |
| `swing_ticks` | 7 | frame 9 (3), frame 10 (4); the bomb spawns on the last tick of frame 10 = attack tick 46 |
| `recover_ticks` | 14 | frame 11 |
| `hurt_ticks` | 12 | frame 12 |
| `spawn_dx`, `spawn_dy` | 25, 35 | manifest `projectile_spawn_px_from_pivot` |
| `bomb_vy_px_s` | 300 | |
| `bomb_vx_min_px_s`, `bomb_vx_max_px_s` | 60, 240 | `vx = clamp(gap / 0.672 s)`: lands on the target's x of tick 46 when in range |
| `bomb_fuse_ticks` | 90 | from the spawn tick (ENEMY-Q5) |
| `bomb_kick_box` | `[-8,8) x [0,28)` | around the bomb point; tall so a standing push kick meets a bomb on the floor |
| `return_vx_px_s`, `return_vy_px_s` | 240, 220 | kick direction = the kicker's facing |
| `knock_vx`, `knock_vy` | 150, 120 | a push kick on the Bard |
| `wall_impact_damage`, `wall_impact_min_px_s` | 1, 120 | as the Guardian (5.3) |
| `hurt_idle`, `hurt_walk`, `hurt_tell`, `hurt_swing`, `hurt_recover` | `[-10,9) x [0,35)` | manifest |
| `hurt_hurt` | `[-13,6) x [0,35)` | manifest |

**Enemy bomb profile** (`BlastProfile`, constructed from the file): `core_radius` 0, `outer_radius` 40, `outer_damage` 0, `llama_outer_damage` 0, `boss_damage` 0, `launch` (0, 0), `los` true, `hero_damage` `AllHeroes`, `hero_hp` 1, `hero_knock` (180, 200), `hero_source` `BOMB_LOBBER_SOURCE = 0x424C` ("BL"), `breaks_structures` false. It hurts heroes only: every enemy, prop and charge ignores it, so it never kills its own side and never chains.

**Returned bomb profile:** `thrown_charge::blast_profile` (the hero charge: core 20, outer 64, `boss_damage` 4, `OwnerReduced`) with `owner = Some(kicker)`, so the credit, the self-damage rule and the kill all belong to the kicker. One return per bomb: a returned bomb cannot be kicked again. The fuse never resets. A returned bomb is never a chain source and never chained (ENEMY-Q17).

### 7.2 States

| State | Frames (ticks) | Exit |
| --- | --- | --- |
| `Idle` | 0, 1, 2 loop (14, 10, 14) | trigger → `Position` |
| `Position` | 3 to 6 loop (5 each) | **in view:** holds the front gap in [128, 208] inside the leash; gap in [64, 240], no live bomb, rest done → `Tell`; gap < 64 → `Retreat`. **Out of view** (1, in-view rule): walks toward the target hero at `walk_px_tick` inside the leash, never tells; at the leash end it holds |
| `Retreat` | 3 to 6 backwards | gap ≥ 64 → `Position`; blocked or 60 ticks → `Tell` if in view, else `Position` |
| `Tell` | 7 (10), 8 (30); entered only in view | tick 40 → `Throw` |
| `Throw` | 9 (3), 10 (4); bomb spawns on attack tick 46 | → `Recover` |
| `Recover` | 11 (14) | → `Position` |
| `Hurt` | 12 (12) | → `Position`; a hurt in `Tell` or `Throw` before tick 46 cancels the throw: **no bomb, no drop** |
| `Down` | 13 (4), 14 (8), 15 held | none; a live bomb keeps its fuse and its owner |

### 7.3 The bomb

- Flight on the `thrown_charge` stick rules (`Stick`, `step_stick`): gravity 1050, no bounce or slide, stops dead on a walking surface, loses `vx` on a wall face, never detonates on contact, hits nothing in flight.
- It is a `BlastCharge` with the enemy profile, `owner: None`, the new append-only owner kind `Enemy { source: BOMB_LOBBER_SOURCE, enemy: <bard id> }`, `detonate_tick = spawn + 90`. Hashed only when present, so every existing charge hashes as before (the Hoarder, Boiler and CP goldens stay byte-identical).
- **Kick return:** a Carl push kick or air kick whose active box overlaps `bomb_kick_box` (flying or landed) sets the owner kind to `Returned { player }`, swaps in the returned profile, sets `vx = facing * 240`, `vy = 220`, `landed = false`. Jab, haymaker, stomp, dive stomp, bolt, swat and pounce do nothing to a bomb.
- Presentation: VFX-01 `bomb_flight` loops in flight and on the floor (the fuse spark); `burst` plays at the detonation centre (`BLAST_CENTRE_DY` as for the hero charge). The burst damage is the profile's, on the detonation tick only.

### 7.4 Reactions

| Stimulus | Reaction |
| --- | --- |
| jab, haymaker, bolt, stomp (ground), dive stomp, air kick, pounce | 1 damage; `Hurt` (cancels a pending throw) |
| push kick | 1 damage, knock (150, 120) away; a solid met at ≥ 120 px/s → wall impact 1 damage (act `bomb_lobber_wall_impact`, `EnemyWallSlam`) |
| swat | 0 damage; cancels `Tell` or `Throw` before tick 46 (→ `Hurt`) |
| blast | `boss_damage`: its own returned bomb (4) kills it; its own unreturned bomb (0) does nothing |
| launched body ≥ 120 px/s | 1 damage, `Hurt`, cause Melee to the instigator |

### 7.5 Death

- Profile `bomb_lobber`: organic, fallback `bomb_lobber_down` (13, 14, 15), recipe `knockback_down` for `blunt`, `crush`, `shear` at `routine`.
- **Blast cut** `blast_cuts/bomb_lobber.json` (generic, frame 0, layers `body` and `prop`, **no rules**: the automatic fallback; an upright 40 px goblin slices cleanly into head, torso and legs), `recolour: "auto"`.

### 7.6 Bot answer

Carl: close in while it tells (40 ticks is enough at a walk from 128 px only with a jump-dash, so the reliable answer is the bomb): stand still until the bomb lands, step to it and push kick it back while the Bard is in front within 160 px, then step out of the 64 px ring. Donut: three bolts from 160 to 240 px; move 48 px off the landed bomb.

## 8. Copper Chopper (`sidecar_ram`, display "Goblin Copper Chopper")

**Role:** an 8 HP lane charger (ENEMY-Q6). Art: CHOP-01, `assets/source/characters/goblin/chopper/chop_01.grid.json` (layers `machine`, `crew`, `weapon`), `assets/manifests/chop-01.json`, frame 112 x 64, pivot (56, 63), body 47 px, length 95 px. **The ram is the only hitbox; the crew is baked in; the club has no box.**

### 8.1 Data (key `sidecar_ram`)

| Field | Value | Note |
| --- | --- | --- |
| `hp` | 8 | |
| `charge_px_tick` | 3.667 | 220 px/s, full speed from the first tick |
| `overshoot_px` | 128 | the charge target = the target hero's x at the last tell tick + 128 in the charge direction |
| `brake_ticks` | 20 | linear to 0 from the target point |
| `turn_ticks` | 8 | |
| `rest_ticks` | 72 | the punish window |
| `first_tell_delay_ticks` | 20 | after the trigger; the in-view rule also applies |
| `creep_px_tick` | 1.0 | out-of-view creep after `Rest` (8.2), no ram box |
| `tell_ticks` | 48 | frame 7 for 8, frame 8 for 40 (art hold 22 extended, ENEMY-Q6) |
| `ram_damage` | 2 | |
| `ram_knock_vx`, `ram_knock_vy` | 300, 220 | px/s, charge direction |
| `ram_box` | `[28,54) x [0,28)` | CHOP-01 spec; active on every `Charge` tick; one hit per hero per charge |
| `hurt` | `[-44,44) x [0,40)` | CHOP-01 spec; every state except `Down` |
| `crash_damage_class` | `Impact` | ENEMY-Q18 |

### 8.2 States

| State | Frames (ticks) | Exit |
| --- | --- | --- |
| `Parked` | 0, 1, 2 loop (12, 8, 12) | trigger + 20 **and** its body `[-44,44)` fully in view → `Tell` (it waits parked while out of view) |
| `Tell` | 7 (8), 8 (40); `Warning` cue on tick 0 | tick 48 → `Charge` (target point locked on tick 47) |
| `Charge` | 3 to 6 loop at 3 ticks each; exhaust puff every 6 ticks, wheel dust every 4 (11.2) | target reached → `Brake`; ram box touches a crash solid → `Crash` |
| `Ram` overlay | on a ram hit: 9 (3), 10 (9) play once over the charge, motion unchanged | back to the charge loop |
| `Brake` | 3 to 6 at 5 ticks each, 20 ticks | → `Turn` |
| `Turn` | 0 held 8, then faces the nearest hero | → `Rest` |
| `Rest` | 0, 1, 2 loop | 72 ticks and in view → `Tell`; 72 ticks and out of view → `Creep` |
| `Creep` | 3 to 6 loop at 6 ticks each, facing the target hero, `creep_px_tick` 1.0, **no ram box** | the first tick its body is fully in view → `Tell`; a crash solid ahead → holds there (no crash at creep speed) |
| `Crash` | 10 (9), 11 (4), 12 (8), 13 (6), 14 (10), 15 held; crash VFX at the contact point | defeated on the crash tick |
| `Down` | 13 (6), 14 (10), 15 held; wreck smoke loop | none |

**Crash solids:** an intact static of kind `solid`, an intact solid-intact prop (partition, drum) **or its remnant**, a closed lock, and the room's left and right world bounds. The Chopper never brakes for a solid: a target past a solid is a crash. A crash wrecks it at any HP: `DefeatCause::Environment { player: Some(target hero), prop: <crash solid id>, class: HazardClass::Impact }`, `ForceTier::Heavy`, cue `HeavyPropCrash` then `EnemyDefeatHeavy`. The crash solid id (`u16`) is the prop index for a prop or its remnant (as every `Environment` cause today), and a sentinel for the others, as new constants in `src/sidecar_ram.rs`: `CRASH_STATIC_BASE = 0xFF00` plus the static's index, `CRASH_LOCK_BASE = 0xFE00` plus the lock's index, `CRASH_WORLD_BOUND = 0xFFFF`; the encounter validator refuses a room with 256 or more statics or locks. A crash into a partition prop also deals the prop's full `break_hits` (it breaks to its remnant, cue `WallBreak`).

The body is not solid and deals no contact damage. Enemies are ignored by the ram. Hits never interrupt a state; every hit shows frames 11 (4) and 12 (8) only in `Rest`, `Turn` and `Parked`, a 4-tick flash elsewhere.

### 8.3 Reactions

| Stimulus | Reaction |
| --- | --- |
| jab, haymaker, push kick, bolt, stomp (ground), dive stomp, air kick, pounce | 1 damage; no knock, no slide (a vehicle) |
| swat | no effect |
| blast | `boss_damage` (4); the Bard's unreturned bomb does nothing |
| jump | the ram box tops out at 28 px: a hero whose feet are at 28 px or higher passes over (test for both heroes) |
| launched body | no effect |
| wall impact | the crash rule above |

### 8.4 Death

- Profile `sidecar_ram`: `body_material` constructed, fallback `sidecar_ram_wreck` (frames 13, 14, 15 plus the wreck smoke loop), recipes `knockback_down` → `sidecar_ram_wreck` for `blunt`, `crush`, `shear`, `blast` at `routine`.
- **Excluded from the blast slicer** (add `sidecar_ram` to `exclusions.json`: "a machine with a baked crew; its wreck is its own art, the Dozer precedent"). A point-blank blast plays the wreck plus the crash VFX burst (ENEMY-Q19).

### 8.5 Bot answer

Carl and Donut: stand 64 to 96 px in front of a solid face (in the yard: the scrap stack's right face at 1248, so x 1312 to 1344) facing the Chopper; during `Charge`, jump on the first tick on which the ram gap (the ram box's front edge to your near hurtbox edge) is **between 16 and 40 px**; never jump above 40 (you land in it) or below 16 (the feet reach 28 px about 4 ticks after take-off, so a later jump is hit); land behind it. The window comes from Carl's jump (440 px/s, gravity 1050: feet above 28 px from about tick 4 to tick 46) against the ram's 3.667 px/tick and its 26 px box plus the hero's width; F-Y6 checks it for Donut. The crash wrecks it. Fallback: hit it 8 times in `Rest` windows; Carl may add one thrown charge (4).

## 9. Room `warren` (ENEMY-1)

Slot S1 between `rest_refuge` and `hoarder` (ENEMY-Q7): the Scatterer introduction the Hoarder room comes "after". Pins `[]`, no grant. Carry (ENEMY-Q10): `rest_refuge`'s `jump_reach_boost` passes through the ledger unchanged; the Hoarder's entry state is unchanged. Rewards eligibility follows REW-C (ENEMY-Q11). **No thrown charge yet** (it is the Hoarder's grant), so warren blasts never happen in the run; the blast rows are unit-tested and combat-lab only.

### 9.1 Manifest and run order

- `assets/levels/f01_late/manifest.json`, `rooms` row `{ "id": "warren", "title": "The Warren", "scene": "f01_warren", "rules": "cf02_rules", "milestone": "greybox" }`; `story_order` row `{ "id": "warren", "kind": "room", "pins": [], "grants": [] }` inserted **after `rest_refuge`, before `hoarder`**.
- `MANIFEST_HASH` re-pinned on purpose. `F01_RUN_ROOMS` default 19. Module `src/f01_warren.rs` on the `src/f01_trog.rs` template (FNV pins of both files, `SMOKE_TICKS` 600, `launch_with`, `combat_for` through `spawn_from_roster`, `data_pins`).

### 9.2 Room file `assets/levels/floor01/f01_warren.room.json` (geometry only)

Schema `floor01-demo-hall-v1`, scenario `F01-WARREN`, act 1, setting `dry-catacomb`, `width` 2048, `height` 660, `floor` 580, `ceiling_px` 228, spawn Carl 112 / Donut 80, `camera_intro` 112, `platforms` `[]`, `props`, `enemies`, `hazards` empty, `goal_x` 2016.

### 9.3 Sidecar `assets/levels/floor01/f01_warren.encounter.json`

| Field | Value |
| --- | --- |
| `story_pin` | none (pins `[]`) |
| `goal` | `defeat_roster` (plus no living clutch spawn, 6.2) |
| `max_living` | 4 |
| `waves` | true (7 entries, at most 4 per beat) |
| `protected_spawn` | `{ x 16, y 484, w 208, h 96 }` |
| `checkpoint` | `{ x 32, y 484, w 48, h 96 }` |
| `exit` | `{ x 1968, y 484, w 64, h 96 }` |
| `locks` | `warren_grate`: solid `{ x 1152, y 352, w 16, h 228 }`, `opens_on` `{ "event": "beat_cleared", "beat": "W1" }` (ENEMY-Q15) |
| `statics` | `left_bank` solid `{ x 1280, y 532, w 64, h 48 }`; `right_bank` solid `{ x 1856, y 532, w 64, h 48 }` |
| `props`, `hazards`, `links`, `vantages` | `[]` |

| Roster id | Kind | x | Beat | trigger_x | delay | Other |
| --- | --- | --- | --- | --- | --- | --- |
| `rat_a` | `rat` | 576 | W1 | 384 | 0 | facing -1, `corridor` [384, 1152] |
| `rat_b` | `rat` | 640 | W1 | 384 | 20 | facing -1, `corridor` [384, 1152] |
| `rat_c` | `rat` | 704 | W1 | 384 | 40 | facing -1, `corridor` [384, 1152] |
| `clutch` | `swarm_clutch` | 1600 | W2 | 1232 | 0 | |
| `guard` | `swarm_guard` | 1520 | W2 | 1232 | 0 | `home` 1600, facing -1 |
| `scat_a` | `swarmer` | 1456 | W2 | 1232 | 15 | `home` 1600 |
| `scat_b` | `swarmer` | 1504 | W2 | 1232 | 30 | `home` 1600 |

**ENEMY-AD-CORRIDOR (answers ENEMY-Q27, orchestrator-adopted).** The W1 rats' leash is anchored to the corridor: each rat carries an optional `corridor` `[x0, x1]` in the sidecar (data, not a code constant; the W1 `trigger_x` to the grate x, here 384 to 1152). While any hero stands inside it, every woken rat keeps hunting and never `Return`s; `leash_px` applies only once every hero has left the span (for example back behind the trigger, or past the grate). Only a rat takes the field (the validator refuses it elsewhere and refuses an empty span). The negative controls are untouched: WE-4 and WE-9 pass as written (`ENEMY_EVAL 11/11`).

### 9.4 Beats

- **W0 approach (x 0 to 384):** nothing sees the spawn.
- **W1 the rat run (x 384 to 1152):** a flat 768 px corridor, three rats staggered 20 ticks apart. Jabs whiff over them; the first stomp is the lesson. The grate closes the corridor until all three are down, so the nest never overlaps the pack (living ≤ 4 at every tick).
- **W2 the nest (x 1280 to 1920):** hop the 48 px left bank into a 512 px pit. The guard stands between the heroes and the clutch; two swarmers come at once; the clutch adds one every 240 ticks while the room has room. Swarmers cannot climb the 48 px banks, so nothing escapes the pit and nothing is unreachable. Breaking the clutch (jump the guard, kick three times) stops the stream; the guard kicked into the left bank takes the extra hit and scatters the swarm.
- **Exit:** hop the right bank to the exit at 1968.

### 9.5 Fixtures

| Id | What | Asserts |
| --- | --- | --- |
| F-W1 | three rats, Carl holding jab | no rat takes damage from the jab in 600 ticks |
| F-W2 | one rat in `Lunge` at 20 px, Carl push kick on lunge tick 25 | the rat is defeated |
| F-W3 | clutch alone, no heroes in reach, 1500 ticks | spawns at 240, 480, 720 while living < 4, never more than 6 in total |
| F-W4 | clutch with 3 living | no spawn until one dies, then on the next due tick |
| F-W5 | clutch broken at tick 300 | no spawn after 300 |
| F-W6 | swarmer next to a defeated swarmer (40 px) | `Scatter` for 90 ticks, then `Regroup` |
| F-W7 | guard 17 px from the left bank, push kick toward it | wall impact: 2 damage in total, impact act logged, swarmers within 96 px scatter |
| F-W8 | swarmer defeat | no charge, blast, hazard or damage event is emitted |
| F-W9 | the full room, `carl_direct` | clears (section 10) |

### 9.6 Audio (AUDIO-02 room table)

ENEMY-1 adds the row `"warren": { "music": "Combat", "ambience": "Ventilation" }` to `assets/audio/floor01/room_audio.json` and moves the room-count test `the_room_audio_table_covers_all_eighteen_run_rooms` in `tests/audio_assets.rs` from 18 to 19 rooms (rename it with the count). Cues, existing only: tell start of the guard → `Warning`; bite or shove on a hero → `EnemyBodyCollision`; enemy hurt and clutch hit → `EnemyHitReaction`; guard wall impact → `EnemyWallSlam`; clutch break → `WallBreak` (placeholder, ENEMY-Q21); guard defeat → `EnemyDefeatHeavy`. Hero verb cues unchanged.

## 10. `enemy_eval` (new headless binary, ENEMY-1 creates it, ENEMY-2 extends it)

Shape: the `trog_eval` gate table (`GateRow { id, name, passes: Option<bool>, detail }`), `HORIZON` 3600 ticks per run, one run per policy and room from the shipped sidecar, deterministic. Output: one line per row and a summary `ENEMY_EVAL n/n`.

**Policies** (ENEMY-Q20; none existed):

- `carl_direct`: Carl alone (Donut absent), driven by the bot answers of sections 3 to 8 in priority order: the nearest live threat in front; in W2 the clutch first; in Y2 the wall lure. Built on `CarlMelee`.
- `donut_mobile`: Donut alone on `MobileCast` plus the Donut bot answers (pounce low targets, bolts at range, 48 px off landed bombs, the wall lure with her jump).
- `duo`: both at once, each on its own policy above.
- Negative controls: `NoInteraction` (walks right and does nothing else) and `HoldAttackTrivial` (holds jab while walking right).

### 10.1 Warren rows

| Row | Target |
| --- | --- |
| WE-1 | `carl_direct` clears; clear tick in [900, 2700]; Carl alive |
| WE-2 | `donut_mobile` clears in [1000, 3000]; Donut alive |
| WE-3 | `duo` clears in [700, 2400] |
| WE-4 | no softlock: in every run, at every tick, each living enemy is on the floor lane inside `[16, width - 16]` and inside its pit or corridor; the clutch spawn total ≤ 6; all five policy runs end either cleared or with every hero defeated, never with a live roster and an idle state for 600 ticks |
| WE-5 | living slot enemies ≤ 4 at every tick of every run |
| WE-6 | clutch spawns ≤ 6 in every run, 0 after its break tick; `carl_direct` breaks it with spawns ≤ 3 |
| WE-7 | no unseen hit: every hero damage from a warren enemy lands ≥ 18 ticks after that attacker's tell start, and the attacker's idle hurtbox was fully inside the 640 px view on the tell's first tick (0 violations) |
| WE-8 | `HoldAttackTrivial` does **not** clear by the horizon (the low profile matters) |
| WE-9 | `NoInteraction` takes ≥ 1 hit (the room threatens) and does not clear |
| WE-10 | damage taken: `carl_direct` ≤ 2, `duo` ≤ 2 per hero |
| WE-11 | `duo` logs ≥ 1 swarmer `Scatter` (the mechanic fires in play) |

### 10.2 Yard rows (ENEMY-2)

| Row | Target |
| --- | --- |
| YE-1 | `carl_direct` clears in [900, 2700]; Carl alive |
| YE-2 | `donut_mobile` clears in [700, 3200]; Donut alive (floor 700, ENEMY-Q33: the warren's 1000 assumed the clutch beat; the yard has none, Donut's fastest clear is about 515 ticks, and 700 matches the duo's floor in YE-3) |
| YE-3 | `duo` clears in [700, 2400] |
| YE-4 | no softlock (as WE-4; the Chopper never leaves Y2 alive: the stack, its remnant and the tank bound the lane) |
| YE-5 | living ≤ 4 at every tick |
| YE-6 | no unseen hit (0 violations): every hero damage from a yard enemy traces to a tell whose first tick had the attacker's idle hurtbox fully inside the 640 px view: a bomb hurts only on its detonation tick, which is ≥ 136 ticks after the Bard's tell start (40 tell + 6 throw + 90 fuse); a ram hit comes ≥ 48 ticks after the Chopper's tell start; a goblin hit ≥ 18 ticks after its tell start |
| YE-7 | `carl_direct` returns ≥ 1 bomb by kick and wrecks the Chopper by a crash |
| YE-8 | no ram hit on a hero whose feet are at ≥ 28 px (0 violations) |
| YE-9 | no Bard bomb damages an enemy, a prop or a charge before a return (0); at most one live bomb per Bard at every tick |
| YE-10 | damage taken: `carl_direct` ≤ 3, `duo` ≤ 3 per hero |
| YE-11 | `NoInteraction` takes ≥ 1 hit and does not clear |
| YE-12 | no `bomb_lobber` or `sidecar_ram` enters `Tell` with its body outside the view (0 in every run); `carl_direct`'s first Chopper tell starts within 120 ticks of Carl passing x 1264 |

Bands are the adopted targets. An executor whose bot misses a band reports the measured value; a design change goes back to Opus.

## 11. Art spec for the execution frames (route C, ENEMY-1 and ENEMY-2)

Keys (ENEMY-D, Claude Opus), in `assets/source/props/floor01/egg_clutch_keys.grid.json` and `assets/source/vfx/chopper/chop_crash_vfx_key.grid.json`, written by `scripts/author_enemyd_keys.py` (deterministic, no image-model raster, no tracing). Palettes: the clutch uses only keys of `scatterer-floor01-v1` (SCAT-01/BROOD-01), the VFX only keys of `chop-floor01-v0` (CHOP-01). Execution adds no colour.

### 11.1 Egg clutch atlas (`floor01_egg_clutch`, 48 x 32, pivot (24, 31))

| # | Tag | Ticks | Pose | Author |
| --- | --- | --- | --- | --- |
| 0 | `intact` | hold | key `egg_clutch_intact` unchanged | key |
| 1 | `intact_hit` | 4 | key 0, every capsule 1 px down (mound unchanged), sheen `h` removed, shell `s` → `y` on the hit side half | Sonnet |
| 2 | `spawn` | 6 | key 0, the front-centre capsule (x 15 to 25) 1 px up, its keel `j` → `y` | Sonnet |
| 3 | `spawn` | 6 | frame 2 with that capsule's top 3 rows split open: a 2 px `a`/`b` slit, outline kept | Sonnet |
| 4 | `damaged` | hold | key `egg_clutch_damaged` unchanged | key |
| 5 | `damaged_hit` | 4 | key 4 treated as frame 1 | Sonnet |
| 6 | `break` | 6 | between keys 4 and 7: the capsules cut at row 17, three 2 to 3 px shell shards (`s`, `y`, `K`) at rows 8 to 14 over the mound, no sheen | Sonnet |
| 7 | `broken` | hold | key `egg_clutch_broken` unchanged | key |

Rules: contact row 31 on every frame; nothing above row 5 (27 px); frames 1 to 3 and 5 keep the 42 px width; frame 6 ≤ 20 px tall; isolated pixels 0; the jab band stays clear (top ≤ 27 px) on every frame.

### 11.2 Chopper VFX (`chop_vfx`, two atlases)

`chop_crash_vfx` 80 x 64, pivot (64, 63) = the crash contact point on the floor at the wall face (mirror for a crash to the left):

| # | Ticks | Pose | Author |
| --- | --- | --- | --- |
| 0 | 2 | flash: the spark star alone at (61, 45), `Y`/`w` core, 6 rays `Y`/`e`/`f`, plus the floor skid | Sonnet |
| 1 | 4 | build: sparks at full reach, dust bank to half width (x 30 to 63), no smoke column | Sonnet |
| 2 | 6 | **key `chop_crash_burst_peak`** unchanged | key |
| 3 | 8 | rise: smoke column 6 px higher and thinner at the base, dust bank settled 2 px, sparks gone, plate and bolt on the floor | Sonnet |
| 4 | 8 | thin: smoke blobs halved with `z` dither, dust only on rows 56 to 63, tread on the floor | Sonnet |

`chop_vfx_small` 32 x 32 cells, pivot (16, 31):

| Tag | Frames | Ticks | Pose | Author |
| --- | --- | --- | --- | --- |
| `exhaust_puff` | 3 | 4 each | a 5, 7, then 9 px `z`/`i` puff drifting 3 px up and back, `k` rim lower right only | Sonnet |
| `wheel_dust` | 3 | 4 each | a low `u`/`t` dust curl from the tyre, 4, 7, then 6 px tall, `w` crest on frame 1 | Sonnet |
| `wreck_smoke` | 4 | 8 each, loop | a thin `z`/`i` column 18 to 24 px tall leaning back, one blob rising per frame | Sonnet |

Rules (both): the key's shading rules hold (dithered light, dark rim only on the shadowed lower right); no pixel right of the wall face except sparks (crash); isolated pixels 0; orphans ≤ 4 per frame advisory.

### 11.3 Key provenance, manifests and gates

- `assets/manifests/floor01_egg_clutch_keys.json` and `assets/manifests/chop_crash_vfx_key.json`: `review_status` `prototype_fixture_unapproved`, `publication_scope` `ART-PUBLICATION-ALL-V1`, license as every fan-concept asset, input references the SCAT-01 and BROOD-01 grids (clutch) and CHOP-01 (VFX). The SHA-256 of each key's pixels is pinned in `tests/test_art_enemyd_keys.py`.
- 1x gates (`docs/evidence/enemy-d/`): the clutch reads as a pod cluster on all four bands (black on grey, white on brick, colour on brick, colour on cold stone); intact and damaged differ by the split capsule and its dark cavity; broken is 12 px and has no sheen; its top (27 px) stays under the jab line. In the nest composition next to Carl, the Guardian and two Scatterers, the clutch reads as the Scatterers' eggs (shared shell colours). The crash key reads as three separate things at 1x (smoke column, dust bank, sparks at the wall) in the yard composition with the Chopper's nose at the wall.

## 12. Room `yard` (ENEMY-2)

Between `dozer` and `hazards` (ENEMY-Q7). Pin `f01_pin_post_pile_boss`, no grant. Carl has the thrown charge here. Act 2, setting `workshop`.

### 12.1 Manifest

`rooms` row `{ "id": "yard", "title": "The Scrap Yard", "scene": "f01_yard", "rules": "cf02_rules", "milestone": "greybox" }`; `story_order` row `{ "id": "yard", "kind": "room", "pins": ["f01_pin_post_pile_boss"], "grants": [] }` **after `dozer`, before `hazards`**. `MANIFEST_HASH` re-pinned; `F01_RUN_ROOMS` 20. Module `src/f01_yard.rs`, same template.

### 12.2 Room file and sidecar

Room `f01_yard.room.json`: scenario `F01-YARD`, `width` 2048, `height` 660, `floor` 580, `ceiling_px` 228, spawn 112 / 80, `platforms` `[]`, `goal_x` 2016.

| Field | Value |
| --- | --- |
| `story_pin` | `f01_pin_post_pile_boss` |
| `goal` | `defeat_roster` |
| `max_living` | 4 (`waves` true: Y1 3, Y2 1) |
| `protected_spawn`, `checkpoint` | as the warren |
| `exit` | `{ x 1968, y 484, w 64, h 96 }` |
| `locks` | `yard_grate`: solid `{ x 1152, y 352, w 16, h 228 }`, opens on `beat_cleared` `Y1` |
| `statics` | `cart` solid `{ x 1024, y 548, w 64, h 32 }`; `tank` solid `{ x 1936, y 548, w 32, h 32 }` |
| `props` | `scrap_stack`, kind `partition`, target `{ x 1216, y 532, w 32, h 48 }`, `solid_intact` true, remnant `{ x 1216, y 564, w 32, h 16 }`, `partition` `{ break_hits 3, shove_min_impulse_px_s 160 }` |

| Roster id | Kind | x | Beat | trigger_x | delay | Other |
| --- | --- | --- | --- | --- | --- | --- |
| `gob_a` | `goblin` | 608 | Y1 | 400 | 0 | |
| `gob_b` | `goblin` | 672 | Y1 | 400 | 20 | |
| `bard_a` | `bomb_lobber` | 928 | Y1 | 448 | 40 | `home` 928, facing -1 |
| `chop_a` | `sidecar_ram` | 1568 | Y2 | 1264 | 0 | facing -1 (body `[1524,1612)`) |

### 12.3 Beats

- **Y0 approach (0 to 400).**
- **Y1 the Bard behind the line (400 to 1152):** two goblins screen the Bard, who lobs over them (its bomb spares them). The cart's 32 px face behind the Bard is a slam wall for goblins and for the Bard itself. Kicking a bomb back over the goblins is the lesson; Donut's bolts outrange the Bard's keep band.
- **Y2 the lane (1184 to 1968):** the grate opens on the scrap stack. The Chopper wakes as the heroes pass 1264 and tells as soon as its body `[1524,1612)` is fully in view: for a solo hero walking right (camera centre 16 px behind the hero, view right edge at hero + 304) that is when the hero reaches about x 1308, 44 px past the trigger and just in front of the stack; in `duo` it is when the heroes' midpoint reaches about 1292. Anyone standing in front of the stack who jumps wrecks it on the first pass. The stack (48 px, stand on it and the ram passes under), its remnant (16 px, still a crash face) and the tank at the far end bound the lane, so it never leaves Y2 alive. Hop the tank to the exit.

### 12.4 Fixtures

| Id | What | Asserts |
| --- | --- | --- |
| F-Y1 | Bard alone, Carl at 160 px, idle | bomb spawns on attack tick 46, lands, detonates on spawn + 90; Carl hurt 1 if within 40 px |
| F-Y2 | Carl push kicks a landed bomb toward the Bard at 120 px | owner kind `Returned { player 0 }`, the Bard is defeated with `Explosion { player: Some(0) }` |
| F-Y3 | a bomb lands between two goblins | both goblins untouched, no chain, no prop damage |
| F-Y4 | Bard hit on tell tick 30 | no bomb ever spawns from that tell |
| F-Y5 | Chopper parked at 1568; Carl walks in and stops at 1312 (64 px in front of the stack); the Chopper tells; Carl jumps at a ram gap of 40 px | Carl unhurt, Chopper wrecked by `Environment { class: Impact }`, stack broken to its remnant |
| F-Y6 | same with Donut | Donut unhurt (her jump clears 28 px) |
| F-Y7 | Chopper charge with no solid before the target | brakes, turns, rests 72 ticks |
| F-Y8 | Chopper hurtbox vs every hero verb | only the ram box ever damages a hero |
| F-Y9 | the full room, `carl_direct` | clears |
| F-Y10 | Chopper parked at 1568, Carl held at 1200 for 600 ticks, then walks right | no `Tell` while Carl is at 1200 (view right edge 1504); `Tell` starts on the first tick the body `[1524,1612)` is inside the view |
| F-Y11 | Bard at 928, Carl held at 400, then at 700 | no `Tell` while its body is out of view; it walks toward Carl inside the leash and tells only once fully in view |
| F-Y12 | Chopper ends a charge with its body out of view (duo, Donut trailing) | `Rest` 72, then `Creep` at 1.0 px/tick without a ram box until in view, then `Tell` |

### 12.5 Audio

ENEMY-2 adds `"yard": { "music": "Combat", "ambience": "Ventilation" }` to `assets/audio/floor01/room_audio.json` and moves the room-count test from 19 to 20 rooms. Bard tell → `Warning`; bomb burst → `BlastDetonation`; Chopper tell → `Warning`; ram hit → `EnemyBodyCollision`; crash → `HeavyPropCrash`; stack broken by a crash → `WallBreak`; Chopper defeat → `EnemyDefeatHeavy`; Bard and goblin wall impacts → `EnemyWallSlam`.

## 13. Execution boundaries

- **ENEMY-1:** sections 1 to 6, 9, 10.1 and 11.1; `src/{rat,swarmer}.rs` (guard and clutch in `swarmer.rs`), `src/combat_scene/{rat,swarmer}.rs`, `scene_enemy.rs` rows `rat`, `swarmer`, `swarm_guard`, `swarm_clutch`, `encounter.rs` roster kinds plus the `beat_cleared` lock event (append-only, unused by every existing sidecar), `enemy_swarm_v0.json`, the death overlay and three cut tables plus the clutch exclusion, the clutch atlas, `combat_lab/descriptor.rs` status, the warren room, `enemy_eval` with the warren rows, PLAYTRACE golden, `RUN_SMOKE 19/19`.
- **ENEMY-2:** sections 7, 8, 10.2, 11.2 and 12; `src/{bomb_lobber,sidecar_ram}.rs`, the append-only owner kind on `BlastCharge` and the bomb hooks in `thrown_charge.rs`, `HazardClass::Impact` (append-only), `encounter.rs` allows the kinds (the "bard rejected" test changes on purpose), `enemy_yard_v0.json`, the cut table and the Chopper exclusion, the VFX atlases, the yard room, `enemy_eval` yard rows, golden, `RUN_SMOKE 20/20`.
- **`src/encounter.rs` validator extension (ENEMY-1 for the warren kinds, ENEMY-2 for the yard kinds):** new `RosterKind` variants (or `Room(EnemyKind)` rows) for `rat`, `swarmer`, `swarm_guard`, `swarm_clutch`, `bomb_lobber`, `sidecar_ram`; the facing match in `validate` (today "a slime needs a facing of 1 or -1" / "only a slime has a facing") accepts an optional facing of 1 or -1 on every new kind except `swarm_clutch` (default 1; any other value is an error); the "only a slime has a home or a linked_pool" rule becomes "home" allowed on `rat`, `swarmer`, `swarm_guard` and `bomb_lobber` (default: the roster x), `linked_pool` still slime-only, both messages reworded to name the kinds; the body rect used by the overlap and bounds checks is each kind's `hurt_idle` mirrored by its facing (the clutch: its 42 x 27 intact rect); a room with 256 or more statics or locks is refused (the crash sentinels, 8.2); the yard's "bard rejected" test changes on purpose in ENEMY-2; `beat_cleared` as in the ENEMY-1 line. Every existing room still validates with byte-identical output.
- **Scene glue in `src/combat_scene/` (ENEMY-1; precedent `src/combat_scene/tuskling.rs`):** a `SwarmYard` struct beside `TuskYard` on the scene (clutch spawn queue, per-clutch spawn and living counts, scatter requests, the spawned ids), mixed into the state hash only when non-empty so every other room hashes unchanged. Clutch spawns are pushed into the slot at runtime (`self.slot.enemies.push(Box::new(..))`, as `tusk_spawn_one` does) with `ids` after the roster's; the living count is counted from `slot.enemies` by kind and clutch link (as `tusklings_live()`), and it is what caps the clutch (section 6.2). Scatter (section 4) is fanned out by the scene, never by an enemy: the scene reads the tick's slot defeat events and the tick's goblin `CombatEvent::WallSlam` events and calls the swarmers' scatter hook for every swarmer within `scatter_radius_px` of the point, in slot order. Swarmer separation (section 4) runs in the scene after all slot steps, over the live swarmers in slot order, so it is order-stable. On retry, next to `self.slot.reset(); self.tusk = TuskYard::default();` in `combat_scene.rs`, the spawned swarmers are removed from the slot (the slot resets to its roster) and `SwarmYard` resets to its default. ENEMY-2 adds no new scene state except the bomb, which lives in `thrown_charge.rs`.
- **Byte-identical in both:** every existing room golden, eval, blast and thrown-charge golden (Hoarder, Boiler, CP fixtures), the Juicer and Ball data.

## 14. Questions

### 14.1 Adopted defaults (orchestrator, plan2)

| Id | Decision |
| --- | --- |
| ENEMY-Q1 | IP-neutral engine ids `rat`, `swarmer`, `swarm_guard`, `bomb_lobber`, `sidecar_ram`; display names in data |
| ENEMY-Q2 | Rat: 1 HP, 1-damage bite on a 60-tick cooldown, low under the punch line; answers kick, stomp or missile; packs of 2 or 3 |
| ENEMY-Q3 | Scatterer: 1 HP; flees 90 ticks on a blast, wall slam or nearby ally death, then regroups; no explode-on-death |
| ENEMY-Q4 | Brood Guardian: 6 HP, 30-tick shove tell; guards a 3-hit clutch that spawns one Scatterer per 240 ticks up to `max_living`; breaking it stops the spawns |
| ENEMY-Q5 | Bomb Bard: 3 HP; one bomb on `thrown_charge`/`BlastCharge`, 40-tick tell, 90-tick fuse; a kick returns it to the kicker's credit; no music mechanics, no self-detonation, no chaining |
| ENEMY-Q6 | Copper Chopper: 8 HP lane charger at 220 px/s, 48-tick tell, ram 2 plus knockback, jumpable, a wall or prop crash wrecks it (environment cause), crew baked in |
| ENEMY-Q7 | Two new rooms: `warren` (S1, after `rest_refuge`, pins `[]`) and `yard` (after `dozer`, pin `f01_pin_post_pile_boss`), no grants |
| ENEMY-Q8 | No Bard in Boiler B3 (K12); rat repeats in later corridors deferred |
| ENEMY-Q9 | Deaths: species profiles plus the generic blast slicer with new cut tables, presentation only |
| ENEMY-Q10 | Warren carry: `rest_refuge`'s grant passes through unchanged; the Hoarder's entry state unchanged |
| ENEMY-Q11 | Warren rewards eligibility follows REW-C |

### 14.2 New (adopted here unless marked open)

| Id | Question | Adopted |
| --- | --- | --- |
| ENEMY-Q12 | **Bard readability at 1x** (in-scene check, `docs/evidence/enemy-d/bard_check_*.png`): the goggles do not read (they merge into a brow band), and the pack bomb is dark on dark, weak on cold stone; the lit bomb of tell frame 8 reads. | **Open, owner art review.** Proposed key 0 edit (not drawn): push the goggles up onto the headwrap as two 3 x 2 lenses with brass `b` rims and one `w` glint each, so they break the head silhouette; enlarge the pack bomb from 7 to 9 px, raise it 3 px above the shoulder line, add a `Q` rim light upper left, a brass `h` fuse cap and a 1 px `K` gap from the pack. Then re-derive the in-betweens through the BARD-01 rig. Gameplay does not wait on it. |
| ENEMY-Q13 | Q2 names kick and missile as rat answers, but the art's 12 px box is under both bands. | A lunge hurtbox `[-14,24) x [0,20)` on frames 11 to 13 (the art rises to 16 to 20 px there): a timed push kick or bolt counters the bite; stomp, air kick, dive and pounce work any time. |
| ENEMY-Q14 | How the clutch exists in code, and is the spawn stream finite? | A slot kind `swarm_clutch` with a roster entry; spawn total capped at 6, then spent; a blocked spawn waits; the room also needs no living spawn to clear. |
| ENEMY-Q15 | Keeping living ≤ 4 when a beat can be skipped. | A new lock event `beat_cleared` (append-only in `encounter.rs`, the lock opens when every roster entry of the named beat is defeated); one grate per room. |
| ENEMY-Q16 | "Wall slam" for slot enemies (`WallSlam` is goblin-only). | Kept goblin-only. The Guardian's and the Bard's knock into a solid at ≥ 120 px/s is a new slot act `*_wall_impact` (1 damage, Heavy, a scatter stimulus); rats and swarmers die to any hit; the Chopper's crash is its own rule. |
| ENEMY-Q17 | Bomb ownership on `BlastCharge` (no owner kind, no kick redirect today). | An append-only owner kind (`Enemy { source, enemy }`, `Returned { player }`), hashed only when present; enemy profile hurts heroes only; returned profile is the hero charge's with the kicker as owner; one return; never a chain link. |
| ENEMY-Q18 | The Chopper crash cause has no fitting `HazardClass`. | Append `HazardClass::Impact` (cause class `crush`, `ForceTier::Heavy`), credited to the charge's target hero. Overshoot 128 px; crash solids as section 8.2. |
| ENEMY-Q19 | Blast cuts for a vehicle and a prop. | Hand cut tables for `rat`, `swarmer`, `swarm_guard`; the automatic fallback for `bomb_lobber`; `sidecar_ram` and `swarm_clutch` excluded (machine and prop; their wreck and broken art are the finishes). |
| ENEMY-Q20 | No `enemy_eval`, no `carl_direct` policy anywhere; `donut_mobile` only in a doc. | ENEMY-1 creates `enemy_eval` with the three policies defined in section 10. |
| ENEMY-Q21 | Audio: no cue fits a clutch break or an enemy tell exactly. | AUDIO-02 is merged: ENEMY-1 and ENEMY-2 each add their room row to `room_audio.json` and bump the room-count test (9.6, 12.5); `WallBreak` for the clutch break and `Warning` for the heavy tells are placeholders; AUDIO-03 owns dedicated cues. |
| ENEMY-Q22 | The warren has no blast source in the run (the thrown charge comes from the Hoarder). | Accepted: blast reactions are unit-tested and combat-lab only in the warren. |
| ENEMY-Q23 | Who screens the Bard in Y1? | Two existing `goblin`s, so the kick return and the goblin wall slam (the cart) meet in one beat; the Bard's bomb spares them. |
| ENEMY-Q24 | Tells longer than the art's tick tables (Guardian 30, Bard 40, Chopper 48 against 32, 30, 30). | The hold frame is held longer (Bard frame 8: 30, Chopper frame 8: 40); the Guardian's frame 7 is trimmed to 6. No frame is redrawn. |
| ENEMY-Q25 | ENEMY-AD-SEEN (review of PR #347): a Bard or a Chopper could start its tell off screen (at the trigger, 1264, the view's right edge is about 1568, and the Chopper's body at 1792 began about 180 px beyond it, so its first tell and charge started unseen). | Adopted: the in-view rule (section 1) on every kind with a tell; `chop_a` moves to 1568; the Bard walks in and the Chopper waits parked or creeps until fully in view; YE-6, YE-12, F-Y5, F-Y10 to F-Y12 check it. |

### 14.3 Executor findings of ENEMY-1 (Claude Sonnet)

The executor implemented the warren half as written. Where the text could not be implemented as written or left a reading open, this table records the reading used and the proposed answer; none of them was tuned around, and each goes back to the design step if the owner or the reviewer disagrees.

| Id | Finding | Reading used / proposed answer |
| --- | --- | --- |
| ENEMY-Q26 | **A pin-less room cannot carry a ledger.** Section 9 gives the warren no pin row and says `rest_refuge`'s grant "passes through the ledger unchanged" (ENEMY-Q10). A story setup that holds and arms nothing is inert: `StoryRuntime::new` returns `None` and a runtime-less room accepts only an empty carried ledger, so the run's `--f01-carry` (the refuge's `jump_reach_boost` receipt) would be refused. | The room keeps `pins: []`, a neutral sidecar label (`f01_pin_warren_entry`) and no grant, and under the Donut program flag its setup holds the one thing the refuge granted (`jump_reach_boost`), so it has a ledger to carry through. The Hoarder's entry is unchanged (a test). Alternative: list `f01_pin_pre_pile_boss` as the warren's pin (it holds exactly that state). **Adopted default (orchestrator).** |
| ENEMY-Q27 | **WE-4 and WE-9 contradicted the rat leash plus the grate.** A hero that walks right and does nothing else stops at the grate (x 1152), 192 px beyond the farthest rat's leash (960): the rats `Return` home, nothing reaches the hero and nothing happens for 600 ticks, so the negative controls took no hit (WE-9) and stalled with a live roster (WE-4). Measured first: `ENEMY_EVAL 9/11`. | **Answered: ENEMY-AD-CORRIDOR (orchestrator-adopted, section 9.3).** The rats' leash is anchored to the corridor span (sidecar data). Measured after: `ENEMY_EVAL 11/11`, the negative controls take hits and do not clear, nothing stalls. |
| ENEMY-Q28 | Section 11.1 puts the break frame's shards at "rows 8 to 14", which is 18 to 24 px over the floor, and also requires frame 6 to be at most 20 px tall. | The height rule wins: the three shards sit at rows 12 to 14 (frame 6 is exactly 20 px). **Adopted default (orchestrator).** |
| ENEMY-Q29 | Section 6.2 and 10.1 say "living slot enemies" without saying whether a dormant roster entry counts: at tick 0 seven are alive, which would break the cap of 4 and WE-5 before anyone acts. | A **woken** living enemy counts (the trigger fired; `Waking` counts, a dormant one does not); the clutch counts once it is live. The cap is checked at every tick of every run (`max_living <= 4`). **Adopted default (orchestrator).** |
| ENEMY-Q30 | **The brief asks for `SCOPED_PIN_KEYS` byte-identical, but a new room's pins need scoping.** A pin that is not listed in `SCOPED_PIN_KEYS` is stamped on every recording, which would break every existing room's golden. The warren's three keys (room, encounter, swarm tuning) must be listed and applied to the warren only. | The array is **appended** (37 to 40 keys; the 37 existing entries and their scoping rules are unchanged, as the earlier room steps did); every existing recording stays byte-identical (the verifier tests pass unchanged). A reviewer who wants the array itself frozen can instead stamp the warren's pins through a warren-only path. **Adopted (orchestrator): the append (37 to 40) stands as a deviation from the brief.** |
| ENEMY-Q31 | **`carl_direct` could not answer a Scatterer bite.** Diagnosis: the bot returned the stomp press (`physical` + `down`) on every tick of the hurt stun, a press that is held through the stun has no fresh edge when the stun ends, so the stomp never started and Carl stood bitten until defeated. | One-line fix in the bot (`swarm_fixtures::carl_direct` returns no input while Carl is hurt); no game or sim code changes, and every pilot that is never hurt (the eval's positive policies) is byte-identical. The Scatterer bite clip (`scatterer-bite.gif`) is captured with the evidence pilot `--warren-pilot bite`: Carl stands idle (no bot) until one bite lands. |
| ENEMY-Q32 | **`REFUGE_GRANT` is hardcoded.** The warren's story setup holds the refuge's grant (`jump_reach_boost`) under the Donut flag through a constant in `src/f01_warren.rs`. | **Adopted, left as is (orchestrator).** Follow-up: read the grant id from the refuge's own data instead of the constant. |

Smaller readings, each data or code detail rather than a decision: the `knockback_down` recipe is the only one the death validator allows for blunt causes, so crush and shear degrade onto it (the same `*_down` finish for all three, section 3.4); the stomp, dive stomp and air kick reach a rat through its hurtbox geometry (no per-verb gate); the guard's `dash_dx_px` moves its hurtbox, not its pivot (the rat's and the swarmer's `dx` move the pivot, as written); `knock` on the guard's shove is away from the clutch column; the Donut missile stun-locks the guard (6 bolts at the 17-tick cast spacing never let it strike in `donut_mobile`; a game-feel question for the owner, not a number changed).

### 14.4 Executor findings of ENEMY-2 (Claude Sonnet)

The executor implemented the yard half as written. Where the text could not be implemented as written or left a reading open, this table records the reading used and the proposed answer; none of them was tuned around, and each goes back to the design step if the owner or the reviewer disagrees.

| Id | Finding | Reading used / proposed answer |
| --- | --- | --- |
| ENEMY-Q33 | **YE-2's floor cannot be met by a bot that does not dawdle.** The row asked `donut_mobile` to clear in [1000, 3200] ticks. The bot clears at tick 800 with no damage (a walk of about 1300 px, bolts at the Bard and one pounce; `carl_direct` clears at 1426 and the duo at 756). The duo's own floor (YE-3) is 700. | **Adopted (orchestrator), PR #355 review: the YE-2 floor is 700.** Rationale: the warren's 1000 assumed the clutch beat; the yard has none; Donut's fastest clear is about 515 ticks; 700 matches the duo. One constant (`band(donut.cleared, 700, 3200)` in `src/enemy_eval/yard.rs`); the yard eval is `ENEMY_EVAL 12/12` and the test is `the_yard_rows_all_hold_12_of_12`. |
| ENEMY-Q34 | **`beat_cleared` knew only slot enemies.** The grate opens on `beat_cleared` `Y1`, whose members are two goblins and the Bard; the ENEMY-1 lock read slot enemies only, so a goblin member would have kept it closed for ever. | The lock's member table takes the room's goblins too: roster entry `r` of kind `goblin` is the fixture's goblin `n` (`n` goblins before it in roster order, the hazard room's rule), read each tick from `Goblin::alive` with no stored flag and no hash term. A beat with goblin and slot members opens when every one is down. Append-only; every existing sidecar is unchanged. **Adopted (orchestrator), PR #355 review.** |
| ENEMY-Q35 | **The Chopper's death row is not expressible as written.** Section 8.4 asks for `knockback_down` to `sidecar_ram_wreck` for `blunt`, `crush`, `shear` and `blast`; the validator allows a knockback recipe for blunt only. | One blunt `knockback_down` recipe and `fallback_finish` `sidecar_ram_wreck`, so crush (the crash), shear and blast reach the same wreck at any force through the fallback. The outcome is the spec's. The same shape serves the Bard (`bomb_lobber_down`). **Adopted (orchestrator), PR #355 review.** |
| ENEMY-Q36 | **Three small readings of section 7.** (a) The bomb's `vx = clamp(gap / 0.672 s)`: the gap is taken from the bomb's spawn point to the target hero's pivot on attack tick 46 (the bomb "lands on the target's x of tick 46"). (b) `knock_vx`, `knock_vy` (150, 120) on a push-kicked Bard: slot enemies are floor-bound, so the knock is a 12-tick horizontal slide at `knock_vx / 60` px per tick (30 px, over the 12-tick flinch) and `knock_vy` is unused; a solid at that speed (150 >= 120) is the wall impact. (c) `Retreat` after 60 ticks or when blocked "throws anyway": it still respects the one live bomb and the rest after a burst (it returns to `Position` when it may not tell). | Adopted as written here; (b) and (c) are the readings a game-feel review is most likely to change. **Adopted (orchestrator), PR #355 review.** |
| ENEMY-Q37 | **Two readings of section 8.** (a) 12.3 says a hero standing on the 48 px stack lets "the ram pass under"; 8.2 makes the stack a crash solid, so the ram crashes into it whatever stands on top. (b) 8.2 lists the crash under `Charge`: a solid met during `Brake` (about 37 px of rolling) stops the Chopper flush with no crash and no damage. | (a) 8.2 wins: no pass-under; the crash is the lesson. (b) Adopted; with the shipped geometry a charge toward any target past the stack crashes before the brake starts. **Adopted (orchestrator), PR #355 review.** |
| ENEMY-Q38 | **F-Y12 is checked in the domain, not as a scripted scene.** A scene fixture needs a duo run where Donut trails off screen after a charge that ends out of view; the shipped room's charge always ends in a crash (the stack) or in view. | `out_of_view_after_a_rest_it_creeps_without_a_ram_box_then_tells_once_in_view` (`src/sidecar_ram/tests.rs`) covers `Rest` 72, `Creep` at 1.0 px per tick without a ram box and the `Tell` on the first in-view tick; F-Y10, F-Y11 and YE-12 cover the scene half. A room that ends a charge out of view would add the fixture. **Adopted (orchestrator), PR #355 review.** |

Smaller readings, each data or code detail rather than a decision: the Bard's `first_throw_delay_ticks` (30) counts from the trigger tick and runs beside the roster delay (40), so it never binds in the shipped room; goblin `trigger_x` and `delay_ticks` are not read (the hazard room's rule); the Bard's wall impact kill is the kicker's `Melee` (heavy by the kick), as the guard's; a hit on a parked Chopper wakes it; the bomb's reserved charge slot is an inert detonated placeholder before it is thrown (`detonate_tick` `u64::MAX`, so the burst presenter draws nothing); the enemy bomb's `HeroHurt` source is `BOMB_LOBBER_SOURCE` (0x424C) and the ram's `0x4348 | roster index << 16`; the scripted Donut companion (the follow-and-jump bot) does not dodge the ram and can be run over in `carl_direct` runs (a game-feel question for the owner, not a number changed).

## 15. Credits

Design, numbers and keys: Claude Opus (ENEMY-D). Execution: Claude Sonnet (ENEMY-1, ENEMY-2). Review: a separate Claude Opus agent per stage. Art publication: owner-reported scope `ART-PUBLICATION-ALL-V1` ([rights-and-release.md](../04-production/rights-and-release.md)); no reuse licence is implied.
