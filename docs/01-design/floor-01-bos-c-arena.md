# BOS-C: the Ball of Swine's wide arena, execution spec

**Status:** design adopted (orchestrator defaults); owner art review pending. Nothing here is accepted; game feel is the owner's call after play. This is the BOSC-D stage: a spec that BOSC-ART (pixels) and BOSC-1 (sim, wiring, goldens) execute **without design decisions of their own**. Where a number may still move in execution, this spec names the range and the evidence that decides it.

Sources and authority:
- the #192 draft `floor-01-ball-of-swine-finale-encounter.md` (branch `design/f01-ball-of-swine-finale`), sections 2, 3, 6, 7 and 8. It is credited here, adapted to the merged BOS-A and BOS-B sim, and **not** edited or merged;
- [the BOS plan](floor-01-bos-integration.md) (sections 10 and 12 named BOS-C as the wide-arena follow-up), [BOS-B](floor-01-bos-b-tusklings.md) and [the BOS-ART spec](../02-art/bos-art-spec.md);
- [ADR-0007](../05-decisions/ADR-0007-rendering-resolution-lighting.md) (integer rest widths, no fractional zoom), [the controller contract](mvp-controller-contract.md) and [the antihero tone](antihero-tone.md).

Conventions: x is in room layout px (the room's left edge is 0). Heights are px **above the walking line** (y up), the way the boss data already writes boxes (`body.standing.y = [0, 124]`). Ticks are 60 Hz sim ticks. Every number below is data in `assets/data/bosses/ball_boss_f01.json` (section 10) or in the new room file; none is a code constant.

## 1. The fight in one paragraph

The Ball of Swine gets the room it was drawn for: a 960 px hall with a long dry lane, a heavy timber-and-iron **drop gate** hung over the centre, the existing **chain weight** at the left held by a rotten **outer support**, and two pairs of **reliefs** (stone steps and arch-top ledges) on the flanks. The direct fight still works with no device at all (bait the roll into an arch, punish the stun). The devices are optional and cooperative: Carl kicks the support out or punches the floor lever in the right alcove; Donut climbs to an arch-top ledge and bolts a latch arm. A gate that comes down on the rolling Ball hurts it, stops it and shakes Tusklings loose. Nothing kills a hero by surprise: no charge starts while its target cannot reach a refuge, and a Ball outside the fairness frame takes longer to wind up and shows an edge arrow.

## 2. Geometry

### 2.1 The room file

A **new** room file, `assets/levels/floor01/ball_arena_wide.room.json`, scenario `BOSS-ARENA-WIDE-F01`. The Juicer keeps `boss01_arena.room.json` (`ARENA_PATH`) byte-identical; the Ball loads its own file through `wide_arena.room_path` (section 10).

| Field | Value | Why |
|---|---|---|
| `width` | 960 | BOSC-Q1 |
| `height` | 600 | the presentation camera can only rest at 960 when the room is at least 540 (16:9) and 600 (16:10) tall |
| floor / walking line | the 640 room's floor and walking line moved down by **+100** (walking line y 520) | the extra height goes above, so the ceiling, arches and weight keep their heights over the floor |
| spawns | `carl` 56, `donut` 24 (unchanged) | |
| `platforms` | the four reliefs of section 6, converted from "height above the walking line" to layout y by the room's own walking line | |

### 2.2 The arena (data, `arena` block, changed values in bold)

| Item | x | Height | Notes |
|---|---|---|---|
| Entry gate solid | 0..28 | full | unchanged (`gate.solid_x` 28, `engage_x` 140, `inside_x`/`regroup_x` 112) |
| Left alcove | hero pivots 28..110 | | unchanged; `bot_flee.left_in` 110 |
| Left boss wall (arch) | `left_wall_x` 128 | lintel top 124 | unchanged; posts at cx 104 and 152, lintel 96..160 |
| Rack strut (the outer support) | 64..80 | 0..64 | unchanged box; new rules in section 7 |
| Chain weight footprint | 169..249 | hangs at 189 | unchanged (`crash_pivot + facing*7`) |
| Ball walk pivots | 192..768 | | `walk_margin_px` 64 |
| Drop gate column | 464..496 | | section 5 |
| Centre | **`centre_x` 480** | | |
| Ball spawn | **`boss_spawn_x` 704**, facing -1 | | |
| Right boss wall (arch) | **`right_wall_x` 832** | lintel top 124 | posts at cx 808 and 856, lintel 800..864 |
| Right alcove | hero pivots **850..916** | | **`bot_flee.right_in` 850** (= 832 + 18) |
| Floor lever | 880..896 | 8..40 | section 5.4 |
| Hero right wall | **`hero_right_wall_x` 928** | full | opens on defeat (unchanged rule) |
| Stairwell landing (L0) | 928..960 | floor | the E6 target, section 8 |
| Ceiling | `ceiling_px` 224 | | unchanged |

The 2P separation limit becomes 448 px (the sim scroll camera is no longer arena-locked once the room is wider than 640); nothing in this spec relies on the heroes being closer.

## 3. The camera and the fairness frame

| Layer | Rule | Hashed |
|---|---|---|
| Presentation (`src/scene_camera.rs`) | Add the Ball room to `f01_room_scene()` Auto, with the Ball's body box as one more interest. Auto rests at **960** at 1920x1080 and 3840x2160 (the whole arena in view), at **640** at 1280x800, 1280x720 and 2560x1440 (exact integer scales, ADR-0007). The edge arrow (section 4.3) is drawn here | no |
| Sim (`BossCtx`) | `view_x: (f32, f32)`, the hashed 640 px scroll camera's view this tick, as the troglodyte and dozer contexts already carry | yes |

The sim never reads the display width, so the window hash equals the headless hash at every output. No fractional zoom and no view wider than 960 is needed: the escape guard (4.2) and the offscreen tell (4.3) make every charge fair inside the 640 fairness frame. **ESC-6 does not trigger.**

## 4. Roll travel and charge fairness

### 4.1 Travel

The roll is unchanged (`charge`: 260 px/s = 4.333 px/tick, tell 36, ram box x 0..64, crash rebound 24 over 8 ticks, stun 66, self damage 3). Definitions:

- `front0 = x + facing * 64` (the ram box's front at the tell start).
- `face`: the face the roll will stop at, read at the tell start: the boss wall ahead (128 or 832), or the drop gate's near face (464 or 496) when the gate is between the Ball and the wall and its bottom is below 124 (Descending past 124, Down, or Ascending below 124).
- `run = |face - front0|`; the roll's travel is `run + rebound` (24).

New rules (`roll_guard`):

1. **Max run.** No charge when `run > max_run_px` (480). The Ball walks and pounds instead.
2. **Run-up.** After a crash, the Ball's recentre target (BOS-AD34, F19) is `centre_x - crash_facing * runup_back_px` (96): it backs off to the side away from the wall it just hit, so the next charge at that wall has a 320+ px run (from 576: run 384). If it walks into the down gate on the way, it holds at the gate until the gate rises.
3. Walk targets are clamped to the Ball's side of the gate column while the gate's bottom is below 124.

### 4.2 The escape guard (no charge a hero cannot escape)

Evaluated at the tell start for every hero whose pivot lies between `front0` and `face` (the heroes the roll can hit):

- `refuge_x = face + facing * refuge_gap_px` (18): the first pivot past the face (the alcove's `bot_flee` line, or under the down gate).
- `hero_ticks = |hero_x - refuge_x| / escape_run_px_per_tick` (3.0, below Carl's 3.083 run).
- `ball_ticks = tell + |face - front0| / (speed_px_s / 60)`, with the tell including any offscreen bonus.
- The charge may start only if `ball_ticks - hero_ticks >= min_escape_ticks` (24) for every such hero. Otherwise the Ball walks and pounds.

Derived (for review, not to be coded): with the 36-tick tell, `margin = 30 + d/3 - 0.1026 * run`, where `d = |hero_x - front0|`. The smallest `d` that allows a charge is about 80 px at run 320, 105 at run 400 and 130 at run 480. A hero in an alcove or past the face is never in the lane and never blocks a charge.

### 4.3 The fairness frame (BOSC-Q2)

At the tell start the sim checks whether the Ball's body box `[x - 60, x + 60]` lies fully inside `view_x`.
- Inside: the tell is the phase tell (36).
- Not inside: the tell is `36 + offscreen_tell_bonus` (24) = 60 ticks, and the sim emits `BossTellOffscreen { side }` on the tell's first tick. The presentation draws an edge arrow on that side of the screen for the whole tell (a plain chevron in the kit's brass, no text).

**Unseen charge** (the metric `unseen_incidents`, target 0 everywhere): a roll contact that damages a hero when either (a) the tell started with the body not fully in `view_x` and without the bonus and its event, or (b) the body overlapped `view_x` by 64 px or more for fewer than 18 ticks before the contact and no `BossTellOffscreen` was emitted for that roll.

## 5. The drop gate

### 5.1 Shape

A column at x 464..496 (32 px, the key's width). Its **bottom** is the only moving number: 144 raised (10 px over the Ball's 134 px visual, 20 over its 124 px body), 64 down (12 px over a 52 px hero: the **hero bypass**; the Ball's 124 px body cannot pass). The panel is 160 px tall, so down it reaches exactly the ceiling (224) and raised its top 80 px sits hidden in the housing above the ceiling.

While its bottom is at or above 124 the gate does not touch the Ball. For heroes the gate is a solid block from its bottom to the ceiling at every state (`sync_arena_solids` keeps the block in step with the bottom, with its own tag, distinct from the entry gate's); a jumping hero bumps the shoe, a walking hero passes under it.

### 5.2 State machine

| State | Ticks | Bottom | Exits |
|---|---|---|---|
| `Raised` | until triggered | 144 | a trigger (5.4) while armed: `Warning` |
| `Warning` | `warning_ticks` 42 | 144 | timer: `Descending`. Presentation: the panel shakes 1 px, dust trickles, a chain-rattle cue |
| `Descending` | `move_ticks` 30 (nominal) | 144 to 64, linear, (144-64)/30 = 2.667 px/tick | bottom reaches 64: `Down`. A swept hit (5.3): `Ascending`. Hero pause past `max_pause_ticks`: `Ascending` |
| `Down` | `down_ticks` 150 | 64 | timer: `Ascending` |
| `Ascending` | up to `move_ticks` 30 | back up to 144 at 2.667 px/tick from wherever it is | bottom reaches 144: `Raised`, disarmed for `rearm_ticks` 120 |

- A full cycle from trigger to `Raised` is 42 + 30 + 150 + 30 = **252 ticks**, at most **312** with the longest hero pause. It re-arms 120 ticks later (trigger to re-armed: 372 to 432).
- **Hero pause:** on a `Descending` tick, if the next bottom would overlap any hero box, the gate holds that tick instead. Paused ticks add up within one descent; past `max_pause_ticks` (60) the gate aborts to `Ascending`. The gate never damages, pushes or pins a hero. A standing hero (52) never pauses it (64 is the lowest bottom); only a hero jumping under the column can.
- On the Ball's defeat the gate goes to `Ascending` (if it is not raised) and stays raised; the triggers go inert.
- Restart resets the gate to `Raised`, armed.

### 5.3 The swept hit

On each `Descending` tick, with `b` the current bottom and `b'` the next one: if `b' < ball_top` (the top of the Ball's current body box: 124 standing, committed or stunned) and the Ball's body box x-range overlaps 464..496, the gate **hits**:

- `impact_damage` 3 to the Ball, as a `BossHurt` credited to the player whose trigger started the cycle, cause `gate` (`defeated_cause_gate` when it is the killing blow; BOSC-Q11 adopted default: the gate may kill, like the rack);
- the Ball enters stun for `hit_stun_ticks` 66 where it is (no rebound);
- a qualifying impact for Tuskling detachment (BOSB-AD2 gains "gate hit"; same caps and budget; no detach on a killing blow, the Tusklings cower);
- the gate reverses to `Ascending` at once. One hit per cycle.

With a 144 start the bottom first passes 124 on movement tick **8** (144 - 8 x 2.667 = 122.7). The hit window is movement ticks 8..30 (23 ticks); a Ball rolling at 4.333 px/tick overlaps the column for 152 / 4.333 = 35 ticks, so a trigger at the Ball's tell start, with its pivot 192 px from the column's centre, lands a hit on movement tick 21 (the body reaches the column 27 roll ticks after the 36-tick tell).

A Ball already in the column with the bottom below its top cannot happen: rule 4.1.3 stops it entering, and a Ball under the gate when it crosses 124 is hit.

### 5.4 The down gate as a wall, and the triggers

- **Wall:** while the bottom is below 124, the column's faces (464 and 496) are boss walls for the roll: the normal crash rule applies (crash, rebound 24, stun 66, `crash.self_damage` 3, never the last HP). Rolling left into the down gate: `crash_pivot = 496 + 64 + 24 = 584`.
- **Floor lever** (Carl's device): world box x 880..896, height 8..40, in the right alcove at the back. Triggered by any **melee** active box (one trigger per move instance). Bolts do not trigger it, so a stationary caster in the alcove cannot cycle the gate by accident. It is reachable from the alcove refuge.
- **Latch arms** (Donut's device): two arms on the gate housing, x 384..464 and 496..576, height 168..192. Triggered by a bolt or a melee box. A bolt from Donut standing on L2 or L4 flies at 171..177 and reaches them (from L2's right end the bolt's 240 px range covers 179..419; from L4's left end, 785..545). From the floor no hero can touch them: Donut's highest bolt from a floor jump tops out at 163 (apex 138 + 19 + 6).
- A trigger while the gate is not `Raised`, or within `rearm_ticks`, does nothing (no event, no cost). A latch or lever hit is a `GateTriggered { by, device }` event; the presentation plays the lever pull or the latch kick.

## 6. Reliefs (BOSC-Q5)

Static platforms (room `platforms`, collidable from above and from the sides). The numbering maps to the #192 zones in BOSC-Q12.

| Id | x | Top | Thickness | Reached from | Role |
|---|---|---|---|---|---|
| L0 | 928..960 | floor | | the floor, after the hero right wall opens | the stairwell landing, E6's target |
| L1 | 30..58 | 72 | 8 | the floor (Carl's apex 92, Donut's 138) | left alcove step; a hero under it still stands (underside 64 > 52) |
| L2 | 96..152 | 152 | 16 | L1 (+80, Carl 92) | left arch-top ledge over the lintel (underside 136 clears the Ball's 134 visual); Donut's latch post |
| L3 | 898..926 | 72 | 8 | the floor | right alcove step, mirror of L1 |
| L4 | 808..864 | 152 | 16 | L3 (+80) | right arch-top ledge, mirror of L2 |

- Neither hero reaches L2 or L4 from the floor (152 > 138). If the lintel is a hero platform, Donut can also climb lintel (124) then L2 (+28); F20 records which routes exist, both are legal.
- **No turret:** a bolt from L2 or L4 flies at 171..177, above the Ball's 124 body, so it can hit latches but not the Ball. Headroom on L2/L4 is 20 px (ceiling 224 minus 204), so a hero there can only hop.
- **Siege:** a hero standing on L1..L4 counts as unreachable, exactly like a hero in the alcove of that side (`relief.side` -1 or +1), and the siege debris of that side also strikes heroes standing on that side's reliefs. Camping on a ledge is answered the way alcove camping is.

## 7. The outer support (BOSC-Q4)

It is the existing left rack strut (box x 64..80, height 0..64, in the left alcove), re-specified when the `outer_support` block is present. It still drops the existing chain weight (fall 36, 4 boss HP, pin 90, the existing rack-crush rules, which may kill), once per attempt.

| State | Condition | Presentation |
|---|---|---|
| `Intact` | 0 hits | `bosc_support_intact` |
| `Damaged` | 1 hit | `bosc_support_damaged`, a creak cue, one 2 px lean frame |
| `Broken` | `hits` (2) reached, or a blast | the rack's `Falling` then `Landed`; `bosc_support_broken` |

- A hit counts only from the moves in `moves`: `push_kick`, `follow_kick`, `air_kick` (one per move instance). Punches, jabs and bolts do nothing (it is a kick job, a "practical strength" beat for Carl).
- A blast (`blast_drop_strut`) counts `blast_hits` (2): it breaks at once.
- `rack.strut_hits` (3, CP-Q41) is ignored while `outer_support` is present; the Juicer, which has no such block, keeps 3.
- Only while the entry gate is closed (the existing `strike_strut_weighted` rule). Restart resets it to `Intact`.

## 8. E0 and E6 (BOSC-Q6)

- **E0, the intro:** when the entry gate closes on the **first** attempt of a run (`first_attempt_only`), the sim runs `intro.ticks` (90): hero inputs are ignored, the Ball stays dormant and no boss timer runs. Any player's Jump press after `skip_after_ticks` (12) ends it at once. The presentation pans 30 ticks to the Ball, holds 30, pans back 30 (`pan_ticks`), at the current rest width. A restart after a party wipe skips E0. The clear time (Q9 band) counts from the entry gate's close, intro included.
- **E6, the exit:** on defeat the existing exit applies (`exit_slide_delay` 90, the hero right wall at 928 opens). The heroes walk under player control (or the follower bot) to L0, the stairwell landing at 928..960, which is the room's exit. No unlock, no grant, no new ledger fact beyond `f01_ball_defeated` (written once). Live Tusklings cower (BOSB-AD9).

## 9. Bot policies

Built the way the BOS-A and BOS-B policies are (`src/ball_fixtures.rs` pilots, legal raw inputs only). All solo rows have the other hero as the live follower bot (M1).

| Policy | Pilot |
|---|---|
| `no_gate` | the BOS-A `carl_bait_punish` pilot on the wide room; never touches a trigger or the support |
| `gate_early` | Carl parks in the right alcove and punches the floor lever the moment the gate is armed, ignoring the Ball; otherwise bait-and-punish from the alcove |
| `gate_timed` | Carl in the right alcove punches the lever on the first tick of a tell that will carry the Ball's body across 464..496 during movement ticks 8..30 (predicted from 4.1 and 5.3) |
| `gate_missed` | as `gate_timed` but triggers 60 ticks late (the Ball has passed) |
| `duo_coop` | two players: Carl kicks the support out early, then baits and uses the floor lever; Donut climbs L3 to L4 (or L1 to L2) and bolts a latch on Carl's cue |
| `donut_mobile` | solo Donut: bolts the Ball from the floor between rolls, refuges in the alcoves, climbs to L2 or L4 to bolt a latch when the Ball rolls toward the gate; Carl is the follower bot |
| `bypass` | each hero walks under the down gate both ways once (4 crossings), triggered by Carl's lever with the Ball parked away |
| `shove_loop` | report only (BOSC-Q7): Carl stays in contact with the Ball's flank to provoke the body shove repeatedly |
| `latch_camp` | stationary: Donut stays on L2 and bolts the latch whenever armed; Carl idles in the left alcove |

## 10. Data fields (`ball_boss_f01.json`)

Every new block is a top-level `Option` with `#[serde(deny_unknown_fields)]`, gated the way `siege`, `tusklings` and `bot_flee` are. The Juicer's `brute_boss_f01.json` gains nothing and stays byte-identical. `BoxData` is the existing `{ "x": [f32; 2], "y": [f32; 2] }`.

```text
wide_arena: Option<WideArenaData>
  room_path: String            "assets/levels/floor01/ball_arena_wide.room.json"
  width_px: f32                960.0     (validated against the room file)

roll_guard: Option<RollGuardData>
  max_run_px: f32              480.0
  escape_run_px_per_tick: f32  3.0
  refuge_gap_px: f32           18.0
  min_escape_ticks: u16        24
  offscreen_tell_bonus: u16    24
  runup_back_px: f32           96.0      (BOSC-1 may tune in 64..160 to meet G-8; record the value)

drop_gate: Option<DropGateData>
  x: [f32; 2]                  [464.0, 496.0]
  raised_bottom_px: f32        144.0
  down_bottom_px: f32          64.0
  warning_ticks: u16           42
  move_ticks: u16              30
  down_ticks: u16              150
  rearm_ticks: u16             120
  max_pause_ticks: u16         60
  impact_damage: u16           3
  hit_stun_ticks: u16          66
  may_kill: bool               true      (BOSC-Q11)
  detach_on_hit: bool          true
  floor_lever: GateTriggerData { box: BoxData {x [880,896], y [8,40]}, by: Vec<String> ["melee"] }
  latches: [GateTriggerData; 2]  [{x [384,464], y [168,192], by ["bolt","melee"]},
                                  {x [496,576], y [168,192], by ["bolt","melee"]}]

outer_support: Option<OuterSupportData>
  hits: u8                     2
  moves: Vec<String>           ["push_kick", "follow_kick", "air_kick"]
  blast_hits: u8               2

reliefs: Option<Vec<ReliefData>>
  id: String                   "L1" | "L2" | "L3" | "L4"
  x: [f32; 2]                  see section 6
  top_px: f32                  72.0 | 152.0
  h_px: f32                    8.0 | 16.0
  side: i8                     -1 (L1, L2) | 1 (L3, L4)   (the siege side)

intro: Option<IntroData>
  ticks: u16                   90
  skip_after_ticks: u16        12
  first_attempt_only: bool     true
  pan_ticks: [u16; 3]          [30, 30, 30]   (presentation reads it; the sim ignores it)

outro: Option<OutroData>
  stairwell_x: [f32; 2]        [928.0, 960.0]
```

Changed values in existing blocks: `arena.right_wall_x` 832, `arena.centre_x` 480, `arena.boss_spawn_x` 704, `arena.hero_right_wall_x` 928, `bot_flee.right_in` 850. The `reliefs` must match the room file's platforms (a load-time check). New events: `BossTellOffscreen { side }`, `GateTriggered { by, device }`, `GateState { state }`, `GateHit { by }`, `SupportState { state }`; new defeat cause `gate`.

## 11. Acceptance: fixtures and `bos_eval`

### 11.1 Fixtures F20..F36 (`src/ball_fixtures.rs`)

| Id | Scenario | Numeric target |
|---|---|---|
| F20 | Geometry and reach witness (`encounter_physics::World::witness`) | room 960 x 600; Carl and Donut reach L1 and L3 from the floor and L2/L4 from L1/L3; neither reaches L2/L4 from the floor; every alcove pivot in 28..110 and 850..916 is standable |
| F21 | Gate cycle, no Ball near | Warning 42, Descending 30, Down 150, Ascending 30 ticks exactly; re-armed 120 ticks after `Raised`; a trigger during the cycle or rearm emits nothing |
| F22 | Swept hit: Ball rolling left from pivot 672 (192 px from the column's centre), trigger at its tell start | exactly one hit, on movement tick 8..30; Ball HP -3, stun 66, gate reverses the same tick; Tuskling detach as a crash |
| F23 | Near miss: the Ball's body ends 1 px clear of 464..496 | no hit, no damage, gate completes to `Down` |
| F24 | Heroes under the gate | a standing hero under the column: no pause, no contact; a hero jumping under it: the gate pauses; held there, it aborts to `Ascending` after 60 paused ticks; hero damage 0 in every case |
| F25 | Down gate as a wall | a left roll into the down gate crashes at pivot 584, stun 66, self damage 3 |
| F26 | Bypass | each hero crosses under the down gate (pivot 440 to 520 and back) in at most 20 ticks per crossing |
| F27 | Latches | a bolt from L2 hits the left latch and from L4 the right latch; a bolt from a floor jump at apex hits neither |
| F28 | Floor lever | one melee hit triggers; a second hit of the same move instance and a bolt do nothing |
| F29 | Outer support | 2 kicks break it (Damaged after 1); 5 jabs leave it Intact; one blast breaks it at once; the weight lands once for 4 HP |
| F30 | Escape guard | at run 400, a hero at `d` 104 blocks the charge and at `d` 106 does not; at run 481 no charge at any `d`; a hero in an alcove never blocks |
| F31 | Fairness frame | body fully in `view_x`: tell 36, no event; 1 px outside: tell 60 and one `BossTellOffscreen` with the right side |
| F32 | Reliefs and siege | a hero on L2 is unreachable and is struck by the left siege debris; a bolt from L2 never hits the Ball's body |
| F33 | E0 | 90 ticks with no hero motion and the Ball dormant; a Jump at intro tick 11 is ignored, at 12 ends it; a restart skips it |
| F34 | E6 | the hero wall opens 90 ticks after defeat; a hero reaching 928..960 exits; `f01_ball_defeated` written once; no grant |
| F35 | Restart determinism | restarting during Warning, Descending, support Damaged and E0, twice each: identical state hashes and event logs; gate `Raised` armed, support Intact, no duplicate damage or detach |
| F36 | Gate killing blow | Ball at 3 HP, gate hit: defeated, cause `gate`, credited to the trigger's player; no detach; live Tusklings cower |

### 11.2 `bos_eval` rows G-8..G-16

G-0..G-7 keep their rules on the wide room (the right-alcove positions move by +320: alcove range 850..916, G-2 Donut 880 and Carl 900, G-3 Carl 900, G-7 pivots 910, 880, 860) and must still pass. G-0's clear band becomes BOSC-Q9's. Every new row also requires `unseen_incidents` = 0 and the hold of `HOLD_TICKS` (7200) after the gate closes.

| Row | Policy | Pass |
|---|---|---|
| G-8 | `no_gate` | defeated with clear in 1800..7200; `gate_hits` 0; every charge's travel at most 504; at least 40 % of charges travel 320 or more |
| G-9 | `gate_early` | legal termination (defeat or the hold); gate damage to heroes 0; every cycle trigger-to-`Raised` at most 312 ticks |
| G-10 | `gate_timed` | defeated in 1800..7200 with `gate_hits` at least 2 |
| G-11 | `gate_missed` | `gate_hits` 0; legal termination; gate damage to heroes 0 |
| G-12 | `duo_coop` | defeated in 1800..7200; Carl's and Donut's boss-damage credit at least 4 each; support broken |
| G-13 | `donut_mobile` | defeated in 1800..7200; at least 1 latch-triggered gate hit; Donut's credit at least 3 |
| G-14 | `bypass` | 4 crossings, each at most 20 ticks; gate damage 0 |
| G-15 | `shove_loop` | report only: shoves, the longest shove chain, party loss, ticks pinned against a wall |
| G-16 | `latch_camp` | the stationary rule of G-1..G-7: the Ball is **not** defeated with a party health loss of 1 or less |

## 12. BOSC-ART: art spec

Palette: `floor01-catacomb-v2` ramps only, and of those only `stone_cold`, `iron`, `brass`, `wood`, `stone`, `mortar` and `lichen` (the BOS props' cool iron and brass plus the catacomb kit's timber, stone and lichen). The SWINE-01 and TUSK-01 palettes stay on their characters; no kit piece borrows from them. No new colour; at most 63 colours per atlas. Light from the upper left. No text, no symbols, no faces, no spikes: plain worn carpentry and iron, in the tone of the rest of Floor 1. Pivots are the top-left (0, 0) of each piece unless named; every piece's bottom row is its contact row.

### 12.1 The keys (committed with this spec)

`scripts/author_bosc_keys.py` writes `assets/source/props/floor01/bosc_keys.{grid.json,ase}` (canvas 32 x 216, 2 frames) and `assets/manifests/floor01_bosc_keys.json`; `tests/test_art_bosc_keys.py` pins them; evidence in [`docs/evidence/bosc-d/`](../evidence/bosc-d/README.md).

| Key | Size | Reads as | Sim tie |
|---|---|---|---|
| `bosc_gate_panel` | 32 x 160 | a heavy plank gate: cool-iron stiles, three timber planks, four riveted iron bands, a blunt chamfered iron shoe (rows 146..159) with a scrape | the column is 32 px; the shoe's bottom row is the gate's `bottom` |
| `bosc_support_intact` | 24 x 216 | a rough timber shore post on a stone footing, an iron band and a ring at the top (the tie), a rotten split stretch with lichen and a sprung band at 20..52 px | the strut box 64..80 x 0..64; the post is drawn at x 60..84 |

Silhouette gate: passed at 1x on mid grey and on brick-dark (see the evidence README).

### 12.2 Frames for BOSC-ART to execute

Execute from the keys, by the same script family (deterministic, hash-noise only, no resampling). New pieces go in `bosc_keys` (renamed to the kit atlas when it grows) or a new `bos-c-kit` manifest; sizes are exact.

| Piece | Size | Frames | Notes |
|---|---|---|---|
| `bosc_gate_panel` | 32 x 160 | 1 | the key; drawn at `bottom`, clipped by the housing above the ceiling |
| `bosc_gate_shake` | 32 x 160 | 2 | Warning: the key offset 1 px left and right on alternate 6-tick holds; the shoe's lit arris dimmed one step |
| `bosc_gate_impact` | 32 x 160 | 1 | the hit: the shoe's bottom 3 rows brightened one step, two 1 px splinters off each stile; held 6 ticks |
| `bosc_gate_dust` | 48 x 16 | 4 | Warning dust from the housing and the landing puff at 64; `mortar` and `stone` greys, 2 holds each |
| `bosc_gate_housing` | 192 x 32 | 1 | x 384..576, the beam the gate hangs in, flush with the ceiling (bottom at 192); iron guides either side of the column |
| `bosc_latch_arm` | 80 x 24 | 2 (idle, struck) | x 384..464 and mirrored for 496..576, height 168..192; idle hangs level; struck tips 4 px down at the outer end; one brass pin each |
| `bosc_floor_lever` | 16 x 40 | 2 (idle, pulled) | x 880..896, a wooden handle in an iron socket; pulled leans 30 degrees toward the gate; idle leans away |
| `bosc_support_intact` | 24 x 216 | 1 | the key |
| `bosc_support_damaged` | 24 x 216 | 1 | the key with the split opened to 2 px through the rotten stretch, the sprung band's right half dropped 2 more px, the post leaned 2 px right above it |
| `bosc_support_topple` | 48 x 216 | 2 | the upper post snapping at the rot and tipping back into the dark niche, 4 ticks each, played on the break; pivot at the footing's bottom-left |
| `bosc_support_broken` | 24 x 216 | 1 | the footing and the bottom 20 px stump with splintered ends; the rest of the column is empty (the toppled post is lost in the niche's dark) |
| `bosc_relief_step` | 28 x 8 | 1 | L1, L3: a worn stone step on the kit's `stone` ramp; mirrored for L3 |
| `bosc_relief_ledge` | 56 x 16 | 1 | L2, L4: an arch-top ledge on the lintel, `stone_cold` cap row, `stone` body |
| `bosc_stairwell` | 32 x 124 | 1 | L0 at 928..960: the first steps of a stair going down behind the right wall, dark at the bottom (closes BOS-ART-Q3: a dedicated stair replaces the open door for the Ball) |
| `bosc_roll_dust` | 32 x 16 | 4 | a low dust trail behind the rolling Ball, 2 holds per frame, spawned every 8 ticks while rolling (closes BOS-ART-Q4's trail; the impact ripple stays the generic one) |
| `bosc_edge_arrow` | 16 x 24 | 2 (on, off) | the offscreen-tell chevron in `brass`, blinking at 8 ticks |

Placements on the 960 room (walking line y 520, so every BOS-ART layout y moves by +100): every BOS-ART placement on the left half keeps its x; the right arch moves from 488 to 808 and 856 (+320) with its lintel at 800..864; the torches go to (122, 340) and (830, 340); the right UV tube to (892, 362); the gate column and housing are centred on 480, the housing spanning 384..576 at 192..224 over the floor. The tie chain runs from the support's ring (x 72, 210 px over the floor) to the weight's shackle and must clear 204 px over L2 (a hero's head there). BOS-ART-Q2 is closed by the drop gate (no decorative pig carvings).

## 13. Questions

### 13.1 Adopted defaults

| Id | Adopted | Where |
|---|---|---|
| BOSC-Q1 | 960 px arena, not 1200; Auto rests at exact 960 or 640; travel 320..480 fits; no ADR-0007 change | 2, 3, 4.1 |
| BOSC-Q2 | The sim fairness frame is the hashed 640 scroll camera; out of frame, the tell grows by 24 with an edge arrow | 3, 4.3 |
| BOSC-Q3 | Warning 42, movement 30, impact 3 HP only on a swept hit, never harms heroes (pauses on them), a hero bypass under the gate's shoe | 5 |
| BOSC-Q4 | One optional outer support, 2 kicks or a blast, drops the chain weight once for 4 HP | 7 |
| BOSC-Q5 | L0..L4 static; L2 and L4 let Donut reach a latch; no new verb; Carl uses the floor lever | 5.4, 6 |
| BOSC-Q6 | E0 90-tick skippable intro; E6 player-controlled walk to the stairwell, no unlock | 8 |
| BOSC-Q7 | No shove cap built; report-only `shove_loop` row | G-15 |
| BOSC-Q8 | The Ball stays 128 px; it cannot be jumped, the gate and alcoves are the answer | 4, 5 |
| BOSC-Q9 | 3..5 min for a human; bot clear band 1800..7200 ticks; F11's 1200..6000 is retired by BOSC-1 | 11 |

### 13.2 New questions (adopted defaults in brackets; the owner may change them after play)

- **BOSC-Q10:** should the levers use Interact (R1/RB, the contract's device button) instead of a hit? [no: a hit, so no new verb in a boss fight; revisit if playtesters try Interact first]
- **BOSC-Q11:** may the gate deal the killing blow? [yes, credited like the rack crush]
- **BOSC-Q12:** the L0..L4 numbering. #192 named horizontal zones (L0 entry, L1 left relief, L2 lane, L3 right relief, L4 exit); BOSC-Q5 names platforms with L2 and L4 as Donut's posts. [this spec's numbering: L0 the stairwell landing, L1/L3 the steps, L2/L4 the arch-top ledges; #192's zones map to: entry gate, left alcove with L1/L2, the lane with the gate, right alcove with L3/L4, the stairwell]
- **BOSC-Q13:** is 20 px of headroom on L2/L4 too cramped (a hero can only hop)? [keep; raising the ceiling would move the girder, the weight's hang and the BOS-ART placements]
- **BOSC-Q14:** the run-up back-off after a crash (`runup_back_px` 96) is new Ball behaviour. Does it read as "backing up for a run" or as retreating? [keep; tune in 64..160]
- **BOSC-Q15:** the outer support stays at the left (the existing strut and weight) rather than #192's right-side "noncritical structure". [left: it reuses the merged rack fall and pin; the right side has the floor lever]

## 14. Living-horizon review

Compared with [the progression horizon](character-progression-horizon.md): the gate, the support and the reliefs are terrain-and-machinery interactions driven by established verbs (Carl's kicks and punches, Donut's bolt and jump), with asymmetric roles that a solo player with the follower bot can still complete, and no device is required to win (G-8). That is the guide's Floor 01 direction ("one rewarding environmental kill", "never require two humans for a critical gate"). The design still fits; the guide is not changed. This is not approval to build anything the guide lists beyond this fight.

## 15. Credits

The arena's shape (a long central lane, a suspended central gate with a real bypass, protected reliefs on both flanks, one optional weak outer support, a protected exit), the gate's state names, the travel band 320..480, the HP and impact ranges and the BSW-01..20 test list come from the #192 draft. This spec adapts them to the merged BOS-A/BOS-B sim and to 960 px; #192 stays an unmerged draft and is not edited.

## 16. Execution boundaries

- **BOSC-ART** (presentation only): section 12. No hash or golden changes.
- **BOSC-1**: sections 2..11. Legitimately changed: the `bos` PLAYTRACE golden, the `bos_eval` logs, the geometry-dependent Ball fixture hashes and the Ball sim hash. Byte-identical: `brute_boss_f01.json` and the Juicer goldens, `TABLE_HASH`, `SCOPED_PIN_KEYS`, CP-03, every other room, `MANIFEST_HASH` `0xe93d_fd1c_84ba_336d` (the room id `bos` does not change). Evidence: GIFs of a gate hit, the support break, E0 and E6 at the 640 and 960 rest widths.
- A target of section 11 that the data cannot meet inside the stated ranges goes back to design; it is not retuned silently.
