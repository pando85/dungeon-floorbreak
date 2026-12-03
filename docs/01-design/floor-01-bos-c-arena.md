# BOS-C: the Ball of Swine's wide arena, execution spec

**Status:** design adopted (orchestrator defaults); owner art review pending. Nothing here is accepted; game feel is the owner's call after play. This is the BOSC-D stage: a spec that BOSC-ART (pixels) and BOSC-1 (sim, wiring, goldens) execute **without design decisions of their own**. Where a number may still move in execution, this spec names the range and the evidence that decides it.

Sources and authority:
- the #192 draft `floor-01-ball-of-swine-finale-encounter.md` (branch `design/f01-ball-of-swine-finale`), sections 2, 3, 6, 7 and 8. It is credited here, adapted to the merged BOS-A and BOS-B sim, and **not** edited or merged;
- [the BOS plan](floor-01-bos-integration.md) (sections 10 and 12 named BOS-C as the wide-arena follow-up), [BOS-B](floor-01-bos-b-tusklings.md) and [the BOS-ART spec](../02-art/bos-art-spec.md);
- [ADR-0007](../05-decisions/ADR-0007-rendering-resolution-lighting.md) (integer rest widths, no fractional zoom), [the controller contract](mvp-controller-contract.md) and [the antihero tone](antihero-tone.md).

Conventions: x is in room layout px (the room's left edge is 0). Heights are px **above the walking line** (y up), the way the boss data already writes boxes (`body.standing.y = [0, 124]`). Ticks are 60 Hz sim ticks. Every number below is data in `assets/data/bosses/ball_boss_f01.json` (section 10) or in the new room file; none is a code constant.

## 1. The fight in one paragraph

The Ball of Swine gets the room it was drawn for: a 960 px hall with a long dry lane, a heavy timber-and-iron **drop gate** hung over the centre, the existing **chain weight** at the left held by a rotten **outer support**, and two pairs of **reliefs** (stone steps and arch-top ledges) on the flanks. The direct fight still works with no device at all (bait the roll into an arch, punish the stun). The devices are optional and cooperative: Carl kicks the support out or punches the floor lever in the right alcove; Donut climbs to an arch-top ledge and bolts a latch arm. A gate that comes down on the rolling Ball hurts it, stops it and shakes Tusklings loose; a gate that is already down is only a wall. Nothing kills a hero by surprise: no charge (siege rolls included) starts while its target cannot reach a refuge, over a run longer than 480 px, or with the Ball outside the fairness frame; a Ball that is too far or out of frame walks in first.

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
| Presentation (`src/scene_camera.rs`) | Add the Ball room to `f01_room_scene()` Auto, with the Ball's body box as one more interest. Auto rests at **960** at 1920x1080 and 3840x2160 (the whole arena in view), at **640** at 1280x800, 1280x720 and 2560x1440 (exact integer scales, ADR-0007). The edge arrow (section 4.3, an extra cue only) is drawn here | no |
| Sim (`BossCtx`) | `view_x: (f32, f32)`, the hashed 640 px scroll camera's view this tick, as the troglodyte and dozer contexts already carry | yes |

The sim never reads the display width, so the window hash equals the headless hash at every output. No fractional zoom and no view wider than 960 is needed: the escape guard (4.2) and the frame rule (4.3) make every charge fair inside the 640 fairness frame. **ESC-6 does not trigger.**

## 4. Roll travel and charge fairness

### 4.1 Travel

The roll is unchanged (`charge`: 260 px/s = 4.333 px/tick, tell 36, ram box x 0..64, crash rebound 24 over 8 ticks, stun 66, self damage 3). Definitions:

- `front0 = x + facing * 64` (the ram box's front at the tell start).
- **The Ball's extent**: its ram box plus its body box, `[x - 64, x + 60]` facing left and `[x - 60, x + 64]` facing right. It overlaps the gate column 464..496 for pivots 404 < x < 560 facing left and 400 < x < 556 facing right.
- **The gate band**: pivots 400..560, the column widened by the ram box's 64 px on each side (derived from `drop_gate.x` and `charge.box.x[1]`; no new field). A Ball with its pivot outside the band never touches the column.
- `face`: the face the roll will stop at, read at the tell start: the boss wall ahead (128 or 832), or the drop gate's near face (496 rolling left, 464 rolling right) when the gate is **Down** between the Ball and the wall (5.4).
- `run = |face - front0|`; the roll's travel is `run + rebound` (24).
- `crash_pivot = face - facing * (64 + 24)`: 216 (left wall), 744 (right wall), 584 (rolling left into the Down gate), 376 (rolling right into it).

New rules (`roll_guard`). They apply to **every** charge, the neutral bait charge and the **siege roll** alike (BOSC-AD-SIEGE); the siege no longer bypasses them.

1. **Max run.** No tell while `run > max_run_px` (480). Facing left that means `x <= 672` for a roll into the left wall; facing right `x >= 288` for the right wall.
2. **Walk-in.** A Ball that wants to charge (the neutral rule: cooldown 0, `|gap| >= min_target_px` 128, `run_room >= min_room_px` 96; or the siege's commit at `after_ticks` 120) but fails rule 1, the frame rule (4.3) or the escape guard (4.2) does not tell. It walks toward its target (the siege: toward the alcove side) at `walk_px_s` (60 px/s = 1 px/tick), pounding if a pound comes in range (the existing priority), and tells on the **first tick** on which the neutral conditions, rule 1, 4.2 and 4.3 all hold. The siege counter holds at `after_ticks` during the walk-in (it does not restart the 60-tick warning); a hero stepping out cancels the siege as today (F9). The walk clamp (rule 4) applies to the walk-in.
3. **Run-up.** After a crash, the Ball's recentre target (BOS-AD34, F19) is `centre_x - crash_facing * runup_back_px` (96), at the siege recentre speed (3.0 px/tick): it backs off to the side away from the wall it just hit, so the next charge at that wall has a 320+ px run. After a left crash (pivot 216) it walks to 576 (120 ticks; from 576 the run left is 384); after a right crash (744) to 384 (120 ticks; run right 384). With no target the Ball still walks to `centre_x` 480 (unchanged).
4. **Walk clamp.** While the gate is `Warning`, `Descending`, `Down`, or `Ascending` with its bottom below 124, no walk, recentre or walk-in target lies inside the gate band 400..560: targets are clamped to the band edge on the Ball's side (400 when the pivot is below 480, else 560). A Ball already inside the band when the gate enters `Warning` walks out by the nearest edge (pivot below 480: to 400). If it is still inside when the gate's bottom would pass its top, it is not hit (5.3: only a rolling Ball is hit). So the Ball cannot idle under a falling gate.
5. **`min_room_px` and the Down gate.** `run_room = (crash_pivot - x) * facing`, with `crash_pivot` from the face above, so a Down gate ahead shortens the room (rolling left from 704 at the Down gate: `run_room` 704 - 584 = 120). A target **behind** the gate (the gate column lies between the Ball's pivot and the target's pivot) while the gate is `Down` or `Ascending` below 124 is **not charge-eligible**: the Ball turns to the gate, holds at the band edge on its side and pounds if a hero comes in pound range; the siege counter neither counts nor resets while the gate blocks the alcove side. If the other hero is on the Ball's side and eligible, the existing target rule picks that hero. When the gate rises past 124 the normal rules resume.
6. **Ascending panel.** No tell starts toward the column while the gate is `Ascending` with its bottom below 124 (between the Ball and the face); the Ball waits, at most 23 ticks (60 px at 2.667 px/tick).

### 4.2 The escape guard (no charge a hero cannot escape)

Evaluated at the tell start for every hero whose pivot lies between `front0` and `face` (the heroes the roll can hit):

- `refuge_x = face + facing * refuge_gap_px` (18): the first pivot past the face (the alcove's `bot_flee` line, or under the down gate).
- `hero_ticks = |hero_x - refuge_x| / escape_run_px_per_tick` (3.0, below Carl's 3.083 run).
- `ball_ticks = tell + |face - front0| / (speed_px_s / 60)` (the tell is always the phase tell, 36).
- The charge may start only if `ball_ticks - hero_ticks >= min_escape_ticks` (24) for every such hero. Otherwise the Ball walks in (4.1 rule 2) or pounds.

Derived (for review, not to be coded): with the 36-tick tell, `margin = 30 + d/3 - 0.1026 * run`, where `d = |hero_x - front0|`. The smallest `d` that allows a charge is about 80 px at run 320, 105 at run 400 and 130 at run 480. A hero in an alcove or past the face is never in the lane and never blocks a charge, so a siege roll at alcove campers is never blocked by this guard. If the gate comes Down during the roll, the roll stops earlier than the face the guard used (5.4): shorter travel only, never a hero the guard did not check.

### 4.3 The fairness frame (BOSC-Q2, BOSC-AD-SEEN)

**A roll tell may start only on a tick when the Ball's body box `[x - 60, x + 60]` lies fully inside `view_x`** (the hashed 640 scroll camera). Otherwise the Ball does not tell; it walks in (4.1 rule 2). There is no longer-tell substitute and no offscreen tell: every roll is wound up in frame, as #192 section 6 requires.

Worked example (G-8, spawn 704, heroes at the left so `view_x` is 0..640): the body is fully in only for `x <= 580`, so the first roll is told from pivot 580 or nearer, after a walk-in of at least 124 ticks; from 580 `front0` is 516, the run to the left wall 388 and the travel 412. Mirrored with the heroes at the right (`view_x` 320..960): `x >= 380`, run right at most 388.

**The edge arrow** is a presentation-only extra cue, never a replacement for the frame rule. It is drawn while the Ball is in a tell or a roll and its body box is not fully inside the **presentation** view (which can differ from the hashed 640 frame by the Auto interest margins): a plain brass chevron on that screen edge, no text. At the 960 rest widths the whole arena is in view, so the arrow never shows there; at the 640 rest it shows only when the presentation view has drifted from the Ball. No sim event feeds it (it reads the Ball's position and state from the frame snapshot).

**Unseen charge** (the metric `unseen_incidents`, target 0 everywhere): a roll contact that damages a hero when the Ball's body overlapped `view_x` by 64 px or more for fewer than 18 ticks before the contact. A tell that starts out of frame cannot happen by construction; the metric guards against a camera that leaves the Ball during the tell or the roll.

## 5. The drop gate

### 5.1 Shape

A column at x 464..496 (32 px, the key's width). Its **bottom** is the only moving number: 144 raised (10 px over the Ball's 134 px visual, 20 over its 124 px body), 64 down (12 px over a 52 px hero: the **hero bypass**; the Ball's 124 px body cannot pass). The panel is 160 px tall, so down it reaches exactly the ceiling (224) and raised its top 80 px sits hidden in the housing above the ceiling.

While its bottom is at or above 124 the gate does not touch the Ball. For heroes the gate is a solid block from its bottom to the ceiling at every state (`sync_arena_solids` keeps the block in step with the bottom, with its own tag, distinct from the entry gate's); a jumping hero bumps the shoe, a walking hero passes under it.

### 5.2 State machine

| State | Ticks | Bottom | Exits |
|---|---|---|---|
| `Raised` | until triggered | 144 | a trigger (5.4) while armed: `Warning` |
| `Warning` | `warning_ticks` 42 | 144 | timer: `Descending`. Presentation: the panel shakes 1 px, dust trickles, a chain-rattle cue |
| `Descending` | `move_ticks` 30 (nominal) | 144 to 64, linear, (144-64)/30 = 2.667 px/tick | bottom reaches 64: `Down`. A swept hit (5.3): `Ascending`. A non-rolling Ball in the column at the crossing (5.3): `Ascending`, no hit. Hero pause past `max_pause_ticks`: `Ascending` |
| `Down` | `down_ticks` 150 | 64 | timer: `Ascending`. The timer pauses while the gate is the `face` of a committed roll (5.4) |
| `Ascending` | up to `move_ticks` 30 | back up to 144 at 2.667 px/tick from wherever it is | bottom reaches 144: `Raised`, disarmed for `rearm_ticks` 120 |

- A full cycle from trigger to `Raised` is 42 + 30 + 150 + 30 = **252 ticks**, at most **312** with the longest hero pause. It re-arms 120 ticks later (trigger to re-armed: 372 to 432).
- **Hero pause:** on a `Descending` tick, if the next bottom would overlap any hero box, the gate holds that tick instead. Paused ticks add up within one descent; the `max_pause_ticks`-th (60th) paused tick aborts to `Ascending`. The swept hit (5.3) is checked on a paused tick too, against the bottom where it holds. The gate never damages, pushes or pins a hero. A standing hero (52) never pauses it (64 is the lowest bottom); only a hero jumping under the column can.
- On the Ball's defeat the gate goes to `Ascending` (if it is not raised) and stays raised; the triggers go inert.
- Restart resets the gate to `Raised`, armed.

### 5.3 The swept hit (BOSC-AD-GATE)

**While `Descending`, the gate is never a wall for the roll.** The roll does not stop at the column; it is checked against it every tick.

On each `Descending` tick, with `b'` the bottom after this tick's move: if `b' < ball_top` (the top of the Ball's body box: 124) and the Ball's **extent** (ram box plus body box, 4.1) overlaps 464..496, then:

- **the Ball is in its roll** (`ChargeRoll`): the gate **hits**:
  - `impact_damage` 3 to the Ball, as a `BossHurt` credited to the player whose trigger started the cycle, cause `gate` (`defeated_cause_gate` when it is the killing blow; BOSC-Q11: the gate may kill, like the rack);
  - **the roll ends in the gate stun**: `hit_stun_ticks` 66 where the Ball is, no rebound, no `crash.self_damage` (the 3 HP impact is the whole cost);
  - a qualifying impact for Tuskling detachment (BOSB-AD2 gains "gate hit"; same caps and budget; no detach on a killing blow, the Tusklings cower);
  - the gate reverses to `Ascending` from where it is, the same tick. One hit per cycle.
- **any other Ball state** (walking, idle, pounding, telling, stunned): no hit and no damage; the gate aborts to `Ascending` the same tick (`GateState`), and the cycle re-arms normally. With the walk clamp (4.1 rule 4) this only happens when a trigger catches the Ball deep in the band. It removes any way to farm the gate on an idle Ball.

**The hit window.** Tick conventions: a trigger on tick `T` puts movement tick `k` (1..30) on `T + 42 + k`; a tell starting on tick `S` puts roll tick `r` (1..) on `S + 36 + r`. The bottom after movement tick `k` is `144 - 2.667 k`, below 124 from `k = 8` (122.7) to `k = 30` (64): **the hit window is movement ticks 8..30, trigger-relative ticks 50..72** (23 ticks). A Ball rolling at 4.333 px/tick keeps its extent over the column for **36 roll ticks** (156 px of pivot travel).

**Worked example (F22).** The Ball tells at pivot 672 facing left and the lever is triggered on the tell's first tick (`T = S`). Its extent reaches the column (pivot below 560) on roll tick 26 (672 - 26 x 4.333 = 559.3), which is `T + 62`, **movement tick 20** (bottom 90.7): a hit. The Ball stops in the stun at pivot 559.3, HP -3.

**What hits** (for the `gate_timed` pilot and review): let `t_enter` be the ticks from the trigger until the Ball's extent first overlaps the column. The extent overlaps trigger-relative ticks `t_enter .. t_enter + 35`, so a hit needs `15 <= t_enter <= 72`. Triggered at the tell start, `t_enter = 36 + r_enter`, so every roll whose extent reaches the column within 36 roll ticks is hit (facing left: tell pivots below 716; facing right: above 244). Max run already caps wall rolls across the column at tell pivots 405..672 (left) and 288..555 (right), so **every roll across the column that the guards allow is hit when the trigger lands on its tell start**, and from the far end of that range (672 or 288) a trigger from 10 ticks before the tell start to 11 ticks into the roll still hits. Triggered later, the window closes once the Ball's extent leaves the column before tick 50. Triggered earlier (`t_enter > 72`), the gate is already `Down` when the Ball arrives: a wall crash, no damage (5.4). BOSC-1 pins the exact edges to the tick in F22/F23 (the fractional position decides the ±1 tick).

### 5.4 The down gate as a wall, and the triggers

- **Wall:** **only `Down`** is a wall. A roll whose extent reaches the column while the gate is `Down` crashes at the gate face with **no damage**: crash, rebound 24, stun 66, `crash.self_damage` **not** applied (it counts as a crash for Tuskling detachment, BOSB-AD2). Rolling left: `crash_pivot = 496 + 64 + 24 = 584`; rolling right: `464 - 88 = 376`. Both are outside the gate band.
- **Down holds for a roll:** a `Down` gate that is the `face` of a committed roll (read at the tell start, 4.1) holds `Down` until that roll ends (its timer pauses; the longest roll is 36 + 480 / 4.333 = 147 ticks), so a roll never meets a rising panel it planned to stop at.
- **Ascending:** above 124 it does not touch the Ball. Below 124 a rolling Ball can only meet it after a hero-pause abort (the gate went `Descending` to `Ascending` without reaching `Down`): that contact is handled exactly as a `Down` contact (crash at the gate face, no damage). Nothing else can put a rolling Ball against a rising panel: a hit stuns the Ball, a `Down` that faces a roll holds, no tell starts toward an `Ascending` panel below 124 (4.1 rule 6), and a gate that reaches `Down` during a roll started earlier stays `Down` 150 ticks, longer than any roll.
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

- Neither hero reaches L2 or L4 from the floor (152 > 138). The arches have no collider (BOS-AD14), so the lintel is not a platform: L2 and L4 are reached only from L1 and L3.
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
| `gate_timed` | Carl in the right alcove starts a lever punch so that its active box lands while the predicted `t_enter` (5.3) is in 15..72, aiming at 40 (in practice: on the first tick of any tell whose roll crosses the column, minus the punch's startup) |
| `gate_missed` | as `gate_timed` but the lever lands 60 ticks after the tell start, past the window for every roll the guards allow (the extent has left the column, or leaves it before trigger-relative tick 50) |
| `duo_coop` | two players: Carl kicks the support out early, then baits and uses the floor lever; Donut climbs L3 to L4 (or L1 to L2) and bolts a latch on Carl's cue |
| `donut_mobile` | solo Donut: bolts the Ball from the floor between rolls, refuges in the alcoves, climbs to L2 or L4 to bolt a latch when the Ball rolls toward the gate; Carl is the follower bot |
| `bypass` | each hero walks under the down gate both ways once (4 crossings), triggered by Carl's lever with the Ball parked away |
| `shove_loop` | report only (BOSC-Q7): Carl stays in contact with the Ball's flank to provoke the body shove repeatedly |
| `latch_camp` | stationary: Donut stays on L2 and bolts the latch whenever armed; Carl idles in the left alcove |

Pilot details measured in BOSC-1 (PR #354 review, all rows pass):

- Carl's pilots (`gate_*`, `duo_coop`) go out to fight a Tuskling within 120 px unless a roll or a pound is on, keep the lever only for the tells that cross the gate, and step out of the alcove to punish any other crash like `no_gate`.
- Donut's cue is one function for both ledges, mirrored: she casts while the Ball is 86 px (29 ticks of its 3 px/tick walk) short of the run-up point (384 facing right for L4, 576 facing left for L2). The bolt flies about 41 ticks, so the trigger lands about 10 ticks into the tell (G-12 measures exactly 10).
- `donut_mobile` spends the stun climbing to L4 when the arm is armed and the Ball faces right, else bolting the stunned Ball from the floor (paced, with 5 charges kept back for the latch and the Tusklings); she steps out of the right zone before the siege commits unless she is climbing to the cue. Her mana (8 charges, about one back per 60 ticks) is the pacing limit.
- `duo_coop` casts only on the cue (never merely because the arm is armed).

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

Changed values in existing blocks: `arena.right_wall_x` 832, `arena.centre_x` 480, `arena.boss_spawn_x` 704, `arena.hero_right_wall_x` 928, `bot_flee.right_in` 850. The `reliefs` must match the room file's platforms (a load-time check). New events: `GateTriggered { by, device }`, `GateState { state }`, `GateHit { by }`, `SupportState { state }`; new defeat cause `gate`.

## 11. Acceptance: fixtures and `bos_eval`

### 11.0 Migration of F1..F19

`ball_bos_a()` (`src/boss.rs`) clones `ball()`, so the new blocks would leak into the BOS-A staging. BOSC-1 extends it: besides today's changes (no Tusklings, no bot flee, no fact, no crash self-damage) it sets `wide_arena`, `roll_guard`, `drop_gate`, `outer_support`, `reliefs`, `intro` and `outro` to `None` and restores the 640 arena values (`right_wall_x` 512, `centre_x` 320, `boss_spawn_x` 448, `hero_right_wall_x` 608). With `wide_arena` `None` the Ball's room is the 640 room it uses today, so the BOS-A data **omits every new block** and the BOS-A staging (`staged`: F4..F10, F8b, F17, F19) keeps its positions (Ball 448, alcove edges 110 and 530), its rules (no guard, no gate, `rack.strut_hits` 3, recentre to `centre_x` 320, no intro) and its pins byte-identical.

The fixtures on `ball()` move to the wide room, with these new pins:

| Fixture | Change |
|---|---|
| F1 | `hero_right_wall()` 928 (was 608); also asserts the new blocks are present, `wide_arena.width_px` matches the room file, the reliefs match its platforms; the Juicer checks are unchanged |
| F3, F11, F15 | the solo clear on the wide room: band **1800..7200** (BOSC-Q9; F11's 1200..6000 is retired); the pilot's right-alcove constants move by +320 (alcove 850..916, the step-out line 530 becomes 850) |
| F7 (BOSB variant, `staged_b`) | same staging values (Ball 448 facing left, Carl 100, Donut 320); the run is 256, the body 388..508 is in `view_x` 0..640, so the roll and the punish count are unchanged in kind; the hash pin moves |
| F12 | a party defeat restarts the whole encounter, and additionally: the gate `Raised` and armed, the support `Intact`, E0 skipped |
| F13, F14, F16 | the hero wall at 928 opens 90 ticks after defeat; the exit is L0 928..960 (E6); still no grant |
| F18 | the `bos` PLAYTRACE round trip on the wide room: identical replay; the `bos` golden is re-recorded once (section 16), the Juicer replay goldens stay unchanged |
| new F19w | the wide-room recentre (4.1 rule 3): after a left crash (pivot 216) the Ball walks to 576 in 120 ticks; after a right crash (744) to 384 in 120 ticks; the next roll follows from there (run 384) |

`staged_b` and every wide-room staging run E0 out first (a Jump on intro tick 12) before placing the heroes, so no fixture spends its ticks in the intro. The chain weight's footprint (169..249) and the left crash pivot (216) do not move.

### 11.1 Fixtures F20..F38 (`src/ball_fixtures.rs`)

| Id | Scenario | Numeric target |
|---|---|---|
| F20 | Geometry and reach witness (`encounter_physics::World::witness`) | room 960 x 600; Carl and Donut reach L1 and L3 from the floor and L2/L4 from L1/L3; neither reaches L2/L4 from the floor; every alcove pivot in 28..110 and 850..916 is standable |
| F21 | Gate cycle, no Ball near | Warning 42, Descending 30, Down 150, Ascending 30 ticks exactly; re-armed 120 ticks after `Raised`; a trigger during the cycle or rearm emits nothing |
| F22 | Swept hit: Ball told at pivot 672 facing left, lever triggered on the tell's first tick | exactly one hit, on **movement tick 20** (trigger + 62, bottom 90.7), Ball pivot 559.3; the roll ends: Ball HP -3, stun 66 with no rebound and no crash self-damage; the gate goes `Ascending` the same tick; Tuskling detach as for a crash. Edges: told at 672, a trigger 10 ticks before the tell start or 11 ticks into the roll still hits (±1 tick pinned by BOSC-1) |
| F23 | Misses | late: told at 672, trigger 48 ticks after the tell start: the extent has left the column by trigger-relative tick 49, no hit, the gate completes to `Down`. Early: trigger 11 ticks before the tell start: the extent arrives on trigger-relative tick 73 with the gate `Down`: a wall crash at 584, no damage (F25) |
| F24 | Heroes under the gate | a standing hero under the column: no pause, no contact; a hero jumping under it: the gate pauses; held there, it aborts to `Ascending` after 60 paused ticks; hero damage 0 in every case. After that abort, a roll reaching the column while the bottom is still below 124 crashes at the gate face with no damage |
| F25 | Down gate as a wall | a left roll into the `Down` gate crashes at pivot 584 (a right roll at 376), rebound 24, stun 66, **Ball HP unchanged**; the gate's down timer pauses until the roll ends when the gate was the roll's face at the tell start |
| F26 | Bypass | each hero crosses under the down gate (pivot 440 to 520 and back) at its plain run speed: Carl in **at most 27 ticks** per 80 px crossing (80 / 3.083 = 26), Donut in **at most 25** (80 / 3.45 = 24); no bump, no pause |
| F27 | Latches | a bolt from L2 hits the left latch and from L4 the right latch; a bolt from a floor jump at apex hits neither |
| F28 | Floor lever | one melee hit triggers; a second hit of the same move instance and a bolt do nothing |
| F29 | Outer support | 2 kicks break it (Damaged after 1); 5 jabs leave it Intact; one blast breaks it at once; the weight lands once for 4 HP |
| F30 | Escape guard | at run 400, a hero at `d` 104 blocks the charge and at `d` 106 does not; at run 481 no charge at any `d`; a hero in an alcove never blocks |
| F31 | Fairness frame | body fully in `view_x`: the tell starts (36); body 1 px outside: no tell that tick, the Ball walks in 1 px/tick and tells on the first tick it is fully in; there is no offscreen tell and no offscreen event |
| F32 | Reliefs and siege | a hero on L2 is unreachable and is struck by the left siege debris; a bolt from L2 never hits the Ball's body |
| F33 | E0 | 90 ticks with no hero motion and the Ball dormant; a Jump at intro tick 11 is ignored, at 12 ends it; a restart skips it |
| F34 | E6 | the hero wall opens 90 ticks after defeat; a hero reaching 928..960 exits; `f01_ball_defeated` written once; no grant |
| F35 | Restart determinism | restarting during Warning, Descending, support Damaged and E0, twice each: identical state hashes and event logs; gate `Raised` armed, support Intact, no duplicate damage or detach |
| F36 | Gate killing blow | Ball at 3 HP, gate hit: defeated, cause `gate`, credited to the trigger's player; no detach; live Tusklings cower |
| F37 | Siege under the guards | Ball at spawn 704 facing left, Carl in the left alcove (80), Donut on L1, `view_x` 0..640: the siege warns at 60 and reaches its commit at 120; the Ball then walks in from 704 and tells at pivot **580** (124 walk-in ticks, the first pivot with the body fully in frame; max run alone would allow 672); run 388, travel 412. Mirrored at the right (`view_x` 320..960): tells at 380. No siege roll in the fixture runs more than 480 |
| F38 | Walk clamp and the Down gate | (a) the lever is triggered with the Ball walking at pivot 470: it walks out by 400 in 70 ticks, is still inside at movement tick 8 (trigger + 50): no hit, no damage, the gate aborts to `Ascending`; (b) the same at pivot 420: it is at 400 by trigger + 20, the gate completes to `Down`, and the Ball never enters 400..560 until the bottom is back above 124; (c) gate `Down`, Ball at 700, the only target at the left alcove: no tell, the Ball walks toward the target and holds at 560 facing the gate, the siege counter does not move; when the gate rises past 124 the siege resumes from where its counter stood |

### 11.2 `bos_eval` rows G-8..G-16

G-0..G-7 keep their rules on the wide room (the right-alcove positions move by +320: alcove range 850..916, G-2 Donut 880 and Carl 900, G-3 Carl 900, G-7 pivots 910, 880, 860) and must still pass. G-0's clear band becomes BOSC-Q9's. Every new row also requires `unseen_incidents` = 0 and the hold of `HOLD_TICKS` (7200) after the gate closes.

| Row | Policy | Pass |
|---|---|---|
| G-8 | `no_gate` | from spawn 704: defeated with clear in 1800..7200; `gate_hits` 0; **every** charge's travel, siege rolls included, at most 504 (run at most 480); every tell starts with the body fully in `view_x`; at least 40 % of charges travel 320 or more. Expected shape: the first roll is told at pivot 580 or nearer after a walk-in from 704 (run 388, travel 412, F37); later rolls come from the run-up points 576 and 384 (run 384, travel 408) |
| G-9 | `gate_early` | legal termination (defeat or the hold); gate damage to heroes 0; every cycle trigger-to-`Raised` at most 312 ticks |
| G-10 | `gate_timed` | defeated in 1800..7200 with `gate_hits` at least 2 (reachable: every guard-allowed roll across the column is in the 5.3 window when triggered at its tell start) |
| G-11 | `gate_missed` | `gate_hits` 0; legal termination; gate damage to heroes 0 |
| G-12 | `duo_coop` | defeated in 1800..7200; Carl's and Donut's boss-damage credit at least 4 each; support broken |
| G-13 | `donut_mobile` | defeated in 1800..7200; at least 1 latch-triggered gate hit (the bolt must land while `t_enter` is in 15..72, a 58-tick window); Donut's credit at least 3 |
| G-14 | `bypass` | 4 crossings of 80 px (440 to 520 and back, each hero), Carl's each at most 27 ticks and Donut's at most 25; gate damage 0 |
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
| `bosc_support_damaged` | 24 x 216 | 1 | the key with the split opened to 3 px through the rotten stretch with 2 px pale fresh-wood lips on both sides (the lightest step of the wood ramp), the sprung band's right half dropped 4 more px, the post leaned 2 px right above it (BOSC-AD-DAMAGE) |
| `bosc_support_topple` | 48 x 216 | 2 | the upper post snapping at the rot and tipping back into the dark niche, 4 ticks each, played on the break; pivot at the footing's bottom-left. Frame 0 is an integer shear and crop of the damaged post, frame 1 the same shear and crop further over and one step darker; no row is dropped or resampled |
| `bosc_support_broken` | 24 x 216 | 1 | the footing and the bottom 20 px stump with splintered ends; the rest of the column is empty (the toppled post is lost in the niche's dark) |
| `bosc_relief_step` | 28 x 8 | 1 | L1, L3: a worn stone step on the kit's `stone` ramp; mirrored for L3 |
| `bosc_relief_ledge` | 56 x 16 | 1 | L2, L4: an arch-top ledge on the lintel, `stone_cold` cap row, `stone` body |
| `bosc_stairwell` | 32 x 124 | 1 | L0 at 928..960: a stair going down behind the right wall: the threshold slab on the contact row, then treads that start at the threshold and step up the screen, narrower and darker, into black (closes BOS-ART-Q3: a dedicated stair replaces the open door for the Ball) |
| `bosc_roll_dust` | 32 x 16 | 4 | a low dust trail behind the rolling Ball, 2 holds per frame, spawned every 8 ticks while rolling (closes BOS-ART-Q4's trail; the impact ripple stays the generic one) |
| `bosc_edge_arrow` | 16 x 24 | 2 (on, off) | the extra-cue chevron of 4.3 in `brass`, blinking at 8 ticks; shown only while the Ball tells or rolls with its body outside the presentation view (never at the 960 rest) |

Placements on the 960 room (walking line y 520, so every BOS-ART layout y moves by +100): every BOS-ART placement on the left half keeps its x; the right arch moves from 488 to 808 and 856 (+320) with its lintel at 800..864; the torches go to (164, 410) and (780, 410) on the lane-facing faces of the outer piers (BOSC-AD-TORCH); the right UV tube to (892, 362); the gate column and housing are centred on 480, the housing spanning 384..576 at 192..224 over the floor. The housing and the reliefs L0..L4 are placed only by the `bosc_presenter` block (it mirrors L3 and L4); `room_dressing.bos_wide` holds the rest. The tie chain runs from the support's ring (x 72, 210 px over the floor) to the weight's shackle and must clear 204 px over L2 (a hero's head there). BOS-ART-Q2 is closed by the drop gate (no decorative pig carvings).

## 13. Questions

### 13.1 Adopted defaults

| Id | Adopted | Where |
|---|---|---|
| BOSC-Q1 | 960 px arena, not 1200; Auto rests at exact 960 or 640; travel 320..480 fits; no ADR-0007 change | 2, 3, 4.1 |
| BOSC-Q2 | The sim fairness frame is the hashed 640 scroll camera; a roll tell starts only with the Ball's body fully inside it, otherwise the Ball walks in (BOSC-AD-SEEN). The edge arrow is an extra presentation cue, never a substitute (#192 section 6) | 3, 4.3 |
| BOSC-Q3 | Warning 42, movement 30, impact 3 HP only on a swept hit of a rolling Ball, never harms heroes (pauses on them), a hero bypass under the gate's shoe | 5 |
| BOSC-AD-GATE | While `Descending` the gate is not a wall for the roll; a column overlapping the rolling Ball's ram or body range on a tick when the bottom passes below 124 is a hit: 3 HP, the roll ends in the gate stun (66). Only `Down` is a wall: a roll into it crashes with no damage (pivots 584 and 376). Hit window movement ticks 8..30; F22 hits on tick 20 | 5.3, 5.4 |
| BOSC-AD-SIEGE | `roll_guard` (max run 480, the escape guard, the frame rule) applies to siege rolls too; a Ball whose target is out of range or out of frame walks in at 1 px/tick, then tells (from spawn 704: tells at 580 after 124 ticks, run 388) | 4.1, 4.3 |
| BOSC-AD-SEEN | No substitute tell for an unseen Ball: the 24-tick offscreen bonus and its event are removed; a tell may start only inside the 640 fairness frame | 4.3 |
| BOSC-Q4 | One optional outer support, 2 kicks or a blast, drops the chain weight once for 4 HP | 7 |
| BOSC-Q5 | L0..L4 static; L2 and L4 let Donut reach a latch; no new verb; Carl uses the floor lever | 5.4, 6 |
| BOSC-Q6 | E0 90-tick skippable intro; E6 player-controlled walk to the stairwell, no unlock | 8 |
| BOSC-Q7 | No shove cap built; report-only `shove_loop` row | G-15 |
| BOSC-Q8 | The Ball stays 128 px; it cannot be jumped, the gate and alcoves are the answer | 4, 5 |
| BOSC-AD-TORCH | No torch pixel inside any relief's standing box (a hero's 52 px above L0..L4's top: L2 and L4 x 96..152 and 808..864, y 316..368 in room px) or in the floor lane (y 468..520). The torches move from the lintels to the lane-facing faces of the outer piers (cx 152 and 808), one tile under the lintel: (164, 410) and (780, 410), 16 x 56, bottom 466; their pools to (60, 326) and (676, 326). The BOS-ART copper run stays at x 32: L1 (x 30..58) is drawn in front of it (the steps are `prop` pieces drawn over the `prop` layer), so the pipe never covers L1 | art 12.2 |
| BOSC-AD-DAMAGE | A damaged support reads at 1x: the split opens to 3 px with 2 px pale lips on each side (the lightest wood step), the band's right half drops 4 more px, and the kick zone's mean luma differs from the intact key's by at least 8 levels (measured 15.6) | art 12.2 |
| BOSC-AD-STRUCK | A struck latch arm holds its tipped frame for 12 ticks | art 12.2 |
| BOSC-Q9 | 3..5 min for a human; bot clear band 1800..7200 ticks; F11's 1200..6000 is retired by BOSC-1 | 11 |

### 13.2 New questions (adopted defaults in brackets; the owner may change them after play)

- **BOSC-Q10:** should the levers use Interact (R1/RB, the contract's device button) instead of a hit? [no: a hit, so no new verb in a boss fight; revisit if playtesters try Interact first]
- **BOSC-Q11:** may the gate deal the killing blow? [yes, credited like the rack crush]
- **BOSC-Q12:** the L0..L4 numbering. #192 named horizontal zones (L0 entry, L1 left relief, L2 lane, L3 right relief, L4 exit); BOSC-Q5 names platforms with L2 and L4 as Donut's posts. [this spec's numbering: L0 the stairwell landing, L1/L3 the steps, L2/L4 the arch-top ledges; #192's zones map to: entry gate, left alcove with L1/L2, the lane with the gate, right alcove with L3/L4, the stairwell]
- **BOSC-Q13:** is 20 px of headroom on L2/L4 too cramped (a hero can only hop)? [keep; raising the ceiling would move the girder, the weight's hang and the BOS-ART placements]
- **BOSC-Q14:** the run-up back-off after a crash (`runup_back_px` 96) is new Ball behaviour. Does it read as "backing up for a run" or as retreating? [keep; tune in 64..160]
- **BOSC-Q15:** the outer support stays at the left (the existing strut and weight) rather than #192's right-side "noncritical structure". [left: it reuses the merged rack fall and pin; the right side has the floor lever]
- **BOSC-Q16:** the support key's kick zone (the split and the sprung band at 20..52 px) could read more clearly at 1x, and its footing uses the warm `stone` ramp, which pulls the eye at the floor. [BOSC-ART raises the split's contrast one ramp step and moves the footing to `stone_cold` with `mortar` joints when it draws `bosc_support_damaged`, re-pinning the key; the 1x silhouette gate must still pass] **Executed by BOSC-ART** (the split's lit lip, the stretch one ramp step darker, the cool footing with mortar joints; the silhouette is identical, so the gate still passes): [evidence](../evidence/bosc-art/README.md).
- **BOSC-Q17:** the topple's direction. [left, into the niche side, with the footing in the right half of the 48 px piece (placed 24 px left of the support); a right tip would hit the arch and L2]
- **BOSC-Q18:** the gate impact's "two 1 px splinters off each stile" cannot leave the 32 px column. [four 1 px chips knocked out of the stiles; the presenter may spawn a generic debris effect]
- **BOSC-Q19:** the stairwell before the exit is released. [`bosc_stairwell` shows when the exit is released (the BOS-ART rule); before that the bay is closed (the composite evidence draws a flat stand-in; BOSC-1 draws the closed bay)]. The `bosc_edge_arrow` stays in the kit (spec 3 and 4.3 keep the arrow as an extra cue; BOSC-AD-SEEN removed only the 24-tick offscreen tell bonus), so it has a presenter `y` of 446
- **BOSC-Q20:** the floor lever and the struck latch arm read thin at 1x. [left as drawn; the owner's play decides whether they need a heavier handle or arm]
- **BOSC-Q21:** mirroring L3 and L4 flips their upper-left light to the upper right. [left as mirrored; a hand-drawn mirrored pair is the alternative]
- **BOSC-Q22 (walking line):** the spec says walking line y 520, but the composer snaps a floor to `16 n + 4`, so the real line is 516 (room `floor` 516, layout height 608). [adopted (orchestrator), PR #354 review: every BOSC-ART placement and the `bosc_presenter` numbers are shifted by `walk_y - 520` at load (`ball_kit::wide_dressing`, `bosc_art::draws`); the art data and its tests are untouched. The composer's torches, pools and timber door are removed in code (`WIDE_REMOVE`), because the contract's `remove` is pinned empty]
- **BOSC-Q23 (device rows):** G-10, G-12 and G-13 pass like every other row; there is no `UNMET` state. [adopted (orchestrator), PR #354 review: the pilots follow section 9 (Carl fights the Tusklings that come for him and steps out of the alcove to punish a crash, Donut bolts on a cue, paced by her mana, and the follower bot keeps out of the Ball's pound range): `bos_eval` exits non-zero when any row fails. The follower bot rule is shipped companion behaviour in the BOS-C arena only (`BossThreat::Crowd`, supplied only by a boss with a `wide_arena`): a bot within the pound's far range plus 40 px of the Ball retreats to the alcove on its own side of it (`bot_flee`), instead of parking beside it to be shoved again and again (BOSC-Q7). Every other room is byte-identical]
- **BOSC-Q24 (reliefs):** the room parser snaps `platforms` to 16 px tiles (min 32 wide, 32 thick) and the composer draws deck tiles for them, so the 28 x 8 and 56 x 16 reliefs cannot be room platforms. [adopted (orchestrator), PR #354 review: `platforms` is empty, the reliefs are solids built from `reliefs` data in `boss_scene::arena()`, and F1 checks the solids against the data]
- **BOSC-Q25 (F37 walk-in length):** F37 and G-8 read "124 walk-in ticks from 704", but with the existing no-target growl walk toward the centre the Ball is at 644 when the siege commits, so the walk-in is 64 ticks. [adopted (orchestrator), PR #354 review: keep the growl walk; the tell pivot 580 (380 mirrored), run 388 and travel 412 are exact and tested]
- **BOSC-Q26 (device triggers):** Donut's swat and pounce are target-resolved, not box-resolved, so only Carl's melee boxes and Donut's bolts trigger devices. [adopted (orchestrator), PR #354 review: the lever answers to Carl's melee, the latches to a bolt or Carl's melee]
- **BOSC-Q27 (gate kill cause):** the gate's killing blow needs a defeat cause. [adopted (orchestrator), PR #354 review: `DefeatCause::DropHazard { rack: 2 }` (a drop hazard like the racks), not a new variant, so cine, audience and death selection need no new arm; `defeated_cause_gate` is the exact flag]
- **BOSC-Q28 (G-14 "parked away"):** how the Ball is parked for the bypass row. [adopted (orchestrator), PR #354 review: the Ball is placed at 250 and held 255 ticks by one setup write when the gate fight starts; the crossings are 24 and 23 ticks for Donut and 26 and 26 for Carl]

## 14. Living-horizon review

Compared with [the progression horizon](character-progression-horizon.md): the gate, the support and the reliefs are terrain-and-machinery interactions driven by established verbs (Carl's kicks and punches, Donut's bolt and jump), with asymmetric roles that a solo player with the follower bot can still complete, and no device is required to win (G-8). That is the guide's Floor 01 direction ("one rewarding environmental kill", "never require two humans for a critical gate"). The design still fits; the guide is not changed. This is not approval to build anything the guide lists beyond this fight.

## 15. Credits

The arena's shape (a long central lane, a suspended central gate with a real bypass, protected reliefs on both flanks, one optional weak outer support, a protected exit), the gate's state names, the travel band 320..480, the HP and impact ranges and the BSW-01..20 test list come from the #192 draft. This spec adapts them to the merged BOS-A/BOS-B sim and to 960 px; #192 stays an unmerged draft and is not edited.

## 16. Execution boundaries

- **BOSC-ART** (presentation only): section 12. No hash or golden changes.
- **BOSC-1**: sections 2..11, including the migration of 11.0. Note: `src/boss_scene.rs` removes the 640 kit's end walls only at x 0 and x 624 (`r.x == 624`, line 89). BOSC-1 generalises the right one to `room width - 16` (944 in the wide room) so the stairwell landing L0 is open; on the 640 rooms that is still 624, so they stay byte-identical. Legitimately changed: the `bos` PLAYTRACE golden, the `bos_eval` logs, the geometry-dependent Ball fixture hashes and the Ball sim hash. Byte-identical: `brute_boss_f01.json` and the Juicer goldens, `TABLE_HASH`, `SCOPED_PIN_KEYS`, CP-03, every other room, `MANIFEST_HASH` `0xe93d_fd1c_84ba_336d` (the room id `bos` does not change). Evidence: GIFs of a gate hit, the support break, E0 and E6 at the 640 and 960 rest widths.
- A target of section 11 that the data cannot meet inside the stated ranges goes back to design; it is not retuned silently.
