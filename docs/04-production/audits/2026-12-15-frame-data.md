# Frame data and numbers audit, 2026-12-15 (code and data only, no runs)

Appendix of [the playability audit](2026-12-15-playability-audit.md). Read at head `af8fa686`.

Tick rate: 60 Hz fixed (`src/prototype.rs:10`, `src/bin/floor01_scene.rs:6298`). All ticks below are 1/60 s. Paths relative to the repo root. "(inferred)" marks anything derived by arithmetic or by reading around, not a literal value.

## 1. Hero verbs

### Movement (both heroes)

| Item | Value | Source |
| --- | --- | --- |
| Carl run speed | 185 px/s, **no acceleration or deceleration** (`hero.vx = move_x * run_speed` every tick) | `src/prototype.rs:16`, `:498` |
| Donut run speed | 207 px/s | `assets/data/gameplay/hero_agility_v0.json` `dm_q01_run_speed` |
| Jump | Carl 440 px/s, Donut 500 (547 with Light Feet); gravity 1050. Apex about 92 / 119 / 142 px, air time about 50 / 57 / 62 ticks (inferred) | `src/prototype.rs:17-18`, `hero_agility_v0.json`, `donut_prog_v0.json` `dpq14` |
| Variable jump height | **None** (no jump-release cut anywhere in `step_hero_motion`) | `src/prototype.rs:461-500` |
| Jump buffer / coyote | 7 ticks / 6 ticks | `src/prototype.rs:19-20` |
| Air control | Full, instant (same `vx` rule in the air); turn-around is instant | `src/prototype.rs:498-505` |
| Attack press buffer | 8 ticks under `cf02_rules` (6 legacy); age does not advance in hit-stop | `cf02_combat_v0.json` `q46_move_buffer_ticks`, `src/combat.rs:546`, `src/input_buffer.rs:16-28` |
| Grounded attack lock | Any running grounded Carl move zeroes `move_x` and strips jump for its whole length | `src/combat_scene.rs:2109-2118` |
| Swap (solo) | 12-tick cooldown under cf02 (20 legacy), 6-tick buffer, blocked while hurt, eased pan 2..12 px/tick | `src/party.rs:276-282`, `:326-345` |

### Carl

| Move | Startup / active / recovery (total) | Dmg | Hit-stop | Reaction on a goblin | Box (px ahead x above feet) | Source |
| --- | --- | --- | --- | --- | --- | --- |
| Jab | 3 / 2 / 9 (14) | 1 | 3 | stagger 10, push 75 px/s (about 3 px) | 16..22 x 29..35 (6 x 6 px) | `src/combat.rs:255`, `src/feel.rs:33` |
| Haymaker (jab press at jab ticks 3..13, starts at 7+) | 5 / 3 / 14 (22), 4 px step | 1 | 5 | stagger 18, 80/60 px/s (about 12 px), camera kick 2 px | 16..22 x 27..38 | `src/combat.rs:284`, `src/feel.rs:43` |
| Push kick | 13 / 4 / 19 (36) | 1 | 8 | launch 170/150 (48 px flight), then down 18 (40 under cf02 `q04_downed_ticks`) + getup 22; kick 2 px | 15..22 x 18..28 | `src/combat.rs:310`, `src/feel.rs:98-114` |
| Follow kick (Physical at jab ticks 3..13 after a jab that **hit**) | 9 / 4 / 19 (32) | 1 | 8 | as push kick | as push kick | `cf02_combat_v0.json` `q05_*`, `src/combat.rs:468` |
| Stomp (Down + Physical, grounded) | 9 / 3 / 14 (26), 6 px step | 1 | 6 (+3 lethal) | standing target: stagger 10, no knock; lying target box -18..18 x 0..20 | 6..26 x 0..10 | `cf02_combat_v0.json` `q02_*`, `q03_lying_box` |
| Air kick (Physical in air) | 5 / 6 / 10, 1 per airtime, landing recovery 4 | 1 | 5 | stagger 14, push 90; relaunch 150/130 once per launch | 4..30 x -16..20 | `q50_*`, `q51_*`, `q56_*` |
| Dive stomp (Down + Physical in air) | tuck 6, plunge -480 px/s, max 30 active; whiff landing 10, hit landing 0; bounce 240 | 1 (max 2 per airtime) | 6 (+3 lethal), kick 2 px | none (stagger 0) | -10..16 x -14..4 | `q52_*`, `q53_*`, `q56_*` |
| Bail-out hop (Jump in recovery of a grounded move, cancel C3) | hop 150/260, **0 i-frames**, landing 4 | - | - | - | - | `q54_*`, `src/input_buffer.rs:440-452` |
| Dynamite (after the Hoarder) | 70-tick throw; release t38, stick spawns t41, jump ignored and melee dropped until t50; fuse 150; recharge 420 (7 s); 1 live | lethal in 20 px core; 1 in 64 px ring with launch 200/220; boss 4; self 1 (+55 i-frames) | - | - | - | `assets/data/gameplay/carl_prog_v0.json` `cpq14..cpq25` |
| Reinforced fist (after the Juicer) | same timing | same damage | haymaker +1 | jab stagger 16, haymaker 28; haymaker pierces committed swings; 2x poise on bosses | - | `carl_prog_v0.json` `cpq38..cpq42` |
| Interact (R1/E) | press edge; reach 14..32 px, snap to 17 px; only the guild has targets | - | - | - | - | playtest packet row 3; `src/interact.rs` (not read in depth) |

Cancel routes (closed list of 6, `src/input_buffer.rs:500-538`): C1 jab -> haymaker (Primary, ticks 3..13, hit or whiff); C2 jab -> follow kick (Physical, only on hit, not with Down or back held); C3 any grounded Carl move -> bail-out hop (Jump, recovery only, refused in hit-stop); C4 air kick that hit -> dive (Down + Physical, recovery); C5 dive bounce -> air kick; C6 Donut swat/pounce -> hop (Jump, recovery). A press before a window opens is buffered and can only start a **fresh** move, never the cancel (`src/input_buffer.rs:26-28`). No cancel out of startup, no cancel from haymaker/kick/stomp into another attack, no dash, no block.

### Donut

| Move | Timing | Dmg | Hit-stop | Notes | Source |
| --- | --- | --- | --- | --- | --- |
| Swat | 4 / 3 / 7 (14); chain swat at tick 10; walk capped 60 px/s during it; jump cancels from tick 7 | **0** | attacker 2, target 0 | stagger 10, push 60 (1.5 px); cancels a tell; rat/scatterer stun 30 | `src/donut_moves.rs:40-68`, `src/feel.rs:64`, `enemy_swarm_v0.json` |
| Pounce | crouch 10, flight about 14 (launch 180/130, max 20 airborne), pin 2, recovery 18 (about 44); input locked until touchdown + 8 | 1 | 4 | stagger 14; holds a lying goblin 20 ticks (`q38_hold_ticks`, once per down) | `src/donut_moves.rs:73-93`, `:115-123` |
| Magic Missile (from the guild) | cast 16 ticks, bolt out on tick 4, 360 px/s, range 240, refire 16 | 1 | target only 2 | mana 8, cost 1, regen 1 per 40 ticks after a 30-tick delay; stagger 10 | `companion_magic_v0.json`, `src/combat.rs:383`, `src/feel.rs:85` |
| Blink / Puddle Jumper (after the Juicer) | windup 6, recovery 6, up to 112 px | - | - | 2 mana, **540-tick (9 s) cooldown** | `donut_prog_v0.json` `dpq22..dpq25` |
| Light Feet (after the refuge) | passive: jump 500 -> 547 | - | - | reach about 128 px ledges | `donut_prog_v0.json` `dpq14`, `dpq18` |
| Reflex evade | **automatic, not an input**; armed at attempt start, rearm 720 ticks (12 s); only 5 listed sources (goblin swing, Engineer ram, llama glob, slime lunge, trog blows); never the llama rush, bosses, blasts, acid | - | - | - | `hero_agility_v0.json`, `src/agility.rs:255-278`, `enemy_llama_rush_v0.json` `crlq18_rush_evadable:false`, `enemy_pile_boss_v0.json` `hrdq20_evade_class:"never"` |

## 2. Hero defence

| Item | Value | Source |
| --- | --- | --- |
| HP | 4 each (Carl and Donut) | `src/combat.rs:43`, `src/party.rs:695` |
| I-frames after a hit | 55 ticks (0.92 s) | `src/combat.rs:45`, `src/party.rs:328` |
| Loss of control on hit | 18 ticks hurt + 4 hit-stop (7 on the defeating hit); presses ignored while hurt (not buffered) | `src/feel.rs:203-207`, `src/input_buffer.rs` `classify_press` |
| Player dodge / block / parry | **None.** Defence is walking, jumping, the C3 hop (0 i-frames) and, late, the 9 s blink. Donut's evade is passive | see above |
| Party defeat | **Either hero at 0 HP**, including an AI-driven partner | `src/party.rs:416-420` |
| Retry | 50 ticks (0.83 s) after the defeating hit, back at the checkpoint with full health; dead enemies stay dead, living ones reset | `src/feel.rs:213`, `src/combat_scene.rs:1443-1515`, `:2208-2216` |
| Healing | None in a room. Only the card `LAST SECOND PATCH` (+1 HP once per room at 1 HP). Each room is a relaunch, so health does not carry (inferred: `src/f01_run.rs` has no health field) | `assets/data/gameplay/rewards_v0.json:151` |
| 2-damage sources against 4 HP | Juicer pound 2, Hoarder swipe 2, Chopper ram 2, Ball siege debris 2; Dozer wheel 255 (instant) | boss JSONs, `enemy_pile_boss_v0.json` `hrdq09_damage`, `enemy_yard_v0.json`, `enemy_dozer_v0.json` `dzq04` |

## 3. Hit feedback

| Hit | Hit-stop | Camera kick | Other |
| --- | --- | --- | --- |
| Jab / swat / missile | 3 / 2 (attacker only) / 2 (target only) | 0 | white flash 3 ticks on every hit (`src/feel.rs:162`) |
| Haymaker / push kick / stomp / dive | 5 / 8 / 6 / 6 | 2 px, fades over 8 ticks | lethal: +3 hit-stop, +1 px kick, launch 160/210 (kick 240/220 under cf02) |
| Goblin-on-goblin contact (bowling) | 4 | 0 | knockdown mode under cf02; **contact damage 0** (`q12_contact_damage`), wall slam 1 |
| Hero hurt / defeated | 4 / 7 | - | knockdown 120/160 on defeat |

Largest camera kick anywhere in melee is 3 px on a 640 x 360 view. There is no screen shake value, only the directional kick (`src/feel.rs:157-163`).

Audio (`docs/03-tech/audio.md:61-99`, `src/audio.rs:249-290`): every swing plays one cue (`PlayerKickSwing` on `MoveStarted`, hit or miss); hits and heavy defeats are hooked. **Silent:** hero hurt (except from the Hoarder or a Tuskling), hero defeat, restart/respawn, the death finishes (exploded, burned, dissolved), steam hiss and acid sizzle, the shutter warning, ring waves, capability grants, the room-clear panel, the Bard's fuse, the Chopper's engine (AUD3-Q2, Q3), and **any blast in the two boss rooms** (the cue overlay is cf02-only, AUD2-Q5).

## 4. Enemies

Hero damage is 1 per hit for every melee move, so HP equals hits to kill.

| Enemy | HP | Attack: tell / active / recover | Dmg | Speed | Armour and interrupts | Source |
| --- | --- | --- | --- | --- | --- | --- |
| Common goblin (brawler, coward, show-off bag) | 2 | tell 24, smear 24..26, hit 26..30, recover to 50; cooldown 40 (enraged 24); max 2 attackers, tells 12 ticks apart | 1 | walk 62 px/s (enraged 81, panic 78) | armoured during smear + impact (damage but no stagger); any hit in the tell cancels it | `src/feel.rs:168-198`, `cf02_combat_v0.json` `q57..q72` |
| Bad Llama (spit) | 3 | tell 36, glob 150 px/s, range 320; cooldown 90 | 1 | walk 40 | stagger 18; kick pushes, never launches | `src/feel.rs:223-262` |
| Llama rush (corral) | 3 | tell 32, 240 px/s for 24 ticks (96 px), recover 40, bonk 60 | 1 | - | not reflex-evadable; reinforced haymaker pierces | `enemy_llama_rush_v0.json` |
| Engineer | 3 | rear 8 + point 24 (32), launch 3, ram 240 px/s for 20 ticks, recover 40; cooldown 60 | 1 | walk 40 | daze 48 and 1 self-damage on a wall | `enemy_engineer_v0.json` |
| Hoarder (boss) | 30 | swipe: tell 8 + 26 (34), hit 6, recover 48, dmg 2; shove: tell 40, 3 px/tick up to 48 ticks, recover 48, dmg 1 | 2 / 1 | walk 45 | poise 4 hits in 120 ticks -> 12-tick flinch, then 60 immune; J-B stack drop 6 dmg and 150 ticks exposed | `enemy_pile_boss_v0.json` |
| Dozer (revenge, opening) | no HP | cruise 160, catch-up 185 (= Carl's run speed), mercy 150; opening charge tell 36 at 240 px/s | wheel 255 (instant kill) | - | brace with 2 jabs / 1 dynamite / 2 missiles | `enemy_dozer_v0.json`, `enemy_dozer_opening_v0.json` |
| Rat | 1 | tell 24, hit 26..29, total 36; cooldown 60 | 1 | 90 px/s | under the punch line: jab and haymaker miss | `enemy_swarm_v0.json` |
| Scatterer | 1 | tell 26, hit 28..32, total 47; cooldown 40 | 1 | 75 (flee 120) | scatters 90 ticks on blasts and slams | `enemy_swarm_v0.json` |
| Brood Guardian | 6 | tell 30, dash 3, hit 33..38, total 57; rest 50 | 1 (knock 260) | 45 | tell is armoured; +1 dmg on a wall slide | `enemy_swarm_v0.json` |
| Egg clutch | 3 | spawns a Scatterer every 240 ticks, cap 6 | - | - | - | `enemy_swarm_v0.json` |
| Bomb Bard | 3 | tell 40, swing 7, recover 14; bomb flight about 40 ticks, fuse 90, radius 40 | 1 (heroes only) | 45 (retreat 60), keeps 128..208 px | hit before release cancels; bomb kick box 16 x 28 px | `enemy_yard_v0.json` |
| Copper Chopper | 8 | tell 48, charge 220 px/s, brake 20, rest 72 | **2**, knock 300 | - | crash into the stack wrecks it at any HP | `enemy_yard_v0.json` |
| Slime | 3 | tell 6 + 24 (30), launch 2, hit 6, recover 20; cooldown 48 | 1 (also body contact) | creep 30 | kick slides it 24 px, no launch | `enemy_slime_v0.json` |
| Rot Sticker | - | 24-tick warning, blast radius 48, hurts all heroes, no defuse | 1 | 60 | a hit provokes it | `enemy_rot_sticker_v0.json` |
| Trog Pygmy | 2 | tell 24, hit 27..34 (leap 64..160 px), recover 14, rest 40 | 1 | 60 | - | `enemy_trog_v0.json` |
| Trog Basher | 4 | tell 36, hit 39..46, recover 20, rest 30 | 1 (knock 220) | 30 | interrupt only in the first 18 ticks, 120-tick budget; bolts never interrupt | `enemy_trog_v0.json`, TROG-AD10 |
| Trog Virtuoso | 3 | tell 30, hit 32..37 at 56..77 px, y 36..46, recover 18, rest 36 | 1 | 45 | bolts never interrupt; cannot hit a grounded Donut (TROG-Q13) | `enemy_trog_v0.json` |
| Juicer (boss) | 36, phases at 24 / 12 | pound: tell 36, hit 6, recover 24, dmg 2; charge: tell 40/36/30, 300 px/s, dmg 1, crash stun 90/75/60; double pound second tell 24; shockwave from phase 2; roar 60 | 2 / 1 | walk 72 | super armour in tell/strike/charge; poise 4 in 120 -> flinch 14; rack 4 dmg + pin 90; dynamite 4 | `assets/data/bosses/brute_boss_f01.json` |
| Ball of Swine (boss) | 24, phases 16 / 8 | roll: tell 36, 260 px/s, dmg 1, crash stun 66 and **3 self-damage**; shove/pound: tell 30, recover 30, dmg 1; siege debris 2; drop gate 3 dmg + 66 stun | 1 / 2 | walk 60 | same poise rule | `assets/data/bosses/ball_boss_f01.json` |
| Tuskling | 2 | tell 8 + 20 (28), lunge 3, hit 6, recover 14; cooldown 60 | 1 (inferred from divisor) | goblin walk x 1.2 | max 3 alive, 5 per attempt | `ball_boss_f01.json` `tusklings`, `src/tuskling.rs:44-53` |

Room rosters read from the encounter sidecars (parse of `kind` rows, so inferred as complete): shore 2 goblins; corral 2 goblins + 3 llamas; warren 3 rats + guard + clutch + 2 Scatterers; boiler 3 goblins + Engineer; dozer machine + 2 goblins; yard 2 goblins + Bard + Chopper; hazards 2 slimes + 2 goblins (+ stickers); ring_court 2 goblins in 2048 px; ring_split 2 goblins; trog_run 3 troglodytes in 2304 px.

Tell check: no attack has a tell under 18 ticks; the shortest are 24 (goblin, rat, Pygmy, Rot Sticker warning, Juicer second pound). A fairness floor exists only as per-enemy keys (`hrdq38_min_tell 24`, boss `fairness.min_tell 24`, `trogq02_tell_gap_ticks 24`), not as one global rule.

## 5. Camera

| Item | Value | Source |
| --- | --- | --- |
| Model | integer-pixel horizontal scroll, lead point ahead of the hero, deadzone, speed cap, clamp to layout | `src/scroll_camera.rs:1-13` |
| Look-ahead | 24 px in the facing direction (3.75 % of a 640 px view) | `src/scroll_camera.rs:9` |
| Deadzone | +/- 40 px | `src/scroll_camera.rs:11` |
| Max speed | 4 px/tick = 240 px/s (no smoothing curve, a hard cap) | `src/scroll_camera.rs:13` |
| Swap handover | eased pan: ramps 2, 4, 6 .. 12 px/tick, arrival `ceil(remaining/4)` (cf02); legacy constant 8 px/tick | `src/party.rs:279-297`, `:337` |
| 2P | midpoint, 96 px edge margin, max separation view - 192 px | `src/party.rs:333-335` |
| Impact kick | 2..3 px, 8-tick linear fade, direction of the knockback | `src/feel.rs:157-163` |
| View | 640 x 360 virtual | `src/camera.rs:3-4` |

Juicer charge (300 px/s) and Ball roll (260 px/s) exceed the 240 px/s camera cap; the arenas are 640 px (Juicer) and 960 px (Ball), so the Ball can outrun the scroll (inferred; the roll guard `max_run_px 480` and "not outside the 640 frame" rule exist to cover it).

## 6. Designer red flags, ranked

1. **The two boss fights run a different, smaller moveset.** `juicer` and `bos` are `RoomRules::Boss`, not `cf02_rules` (`assets/levels/f01_late/manifest.json`; `src/bin/floor01_scene.rs:16555` asserts `!juicer.cf02.rules`; plan K17 in `docs/07-agents/f01-playtest-integration-plan.md:97`: "CF02 rules have never run in boss_scene"). So the stomp, follow kick, air kick, dive, the six cancels and the 8-tick buffer that the player used for 16 rooms are gone at the two climaxes, and blasts are silent there (`docs/03-tech/audio.md:98`). The Ball's own data lists `follow_kick` and `air_kick` as support-breaking moves (`ball_boss_f01.json` `outer_support.moves`) that the room's rules cannot start (inferred from the rules flag, not run).
2. **No player-triggered defensive verb.** No dodge, block or parry; the C3 hop has `q54_bailout_iframes: 0`; Donut's evade is passive on a 12 s rearm and excludes the rush, bosses and blasts; the blink has a 9 s cooldown and arrives after room 17. The owner asked for "más opciones de esquiva" (more dodge options) on 2026-11-20. With HP 4 and four 2-damage sources, defence is positioning only.
3. **Every hit does 1 damage, and fodder has 1 to 3 HP while bosses have 24 to 36.** A common goblin (HP 2, `src/combat.rs:41`) dies to one jab -> haymaker string (about 12 ticks to the second hit) before its 24-tick tell can finish; the jab (startup 3) always beats any tell. There is no reason to pick the haymaker, kick or stomp for damage, and no damage scaling to reward commitment (haymaker 22 ticks and push kick 36 ticks do the same 1 as the 14-tick jab). The Juicer needs 36 such hits or dynamite (4 per 7 s).
4. **Donut's kit is lopsided.** Swat does 0 damage (`src/donut_moves.rs:52`); in Act I rooms she is "swat only", so a player on Donut cannot kill. After the guild, the missile is 1 damage per 16 ticks at 240 px range against Carl's 2 damage per about 37 ticks at 34 px reach: the safest and fastest option is to stand still and cast (the packet already records a stationary caster beating the Ball and the 515-tick yard clear).
5. **Commitment without reward on the slow moves.** Grounded moves root Carl completely and strip jump (`src/combat_scene.rs:2109-2118`); the push kick is 36 ticks, the stomp 26, the dynamite throw locks melee and jump for 50 ticks. None cancels into another attack, and a press made before a cancel window is downgraded to a fresh move (`src/input_buffer.rs:26-28`), which will read as dropped inputs when mashing.
6. **Carl is out-ranged by the basic goblin.** Punch and kick boxes end 22 px ahead (effective centre reach about 34 px with the 12 px enemy half-width, inferred); the goblin swing box is 8..30 px (`src/feel.rs:188-189`) against a 12 px hero half-width, about 42 px. The jab box is 6 x 6 px.
7. **Party defeat on either hero at 0 HP** (`src/party.rs:418`) makes the AI partner a liability: its mistakes end the player's attempt. The backlog already notes the companion "takes most of the run's HeroHurt events" in the Juicer room.
8. **Movement has no weight or expression.** Instant full speed and stop, instant turn, full air control, fixed jump height (no short hop). It is responsive, but there is nothing to master, and the Dozer's catch-up speed equals Carl's run speed (185) with cruise only 25 px/s slower.
9. **Feedback is quiet.** Hit-stop tops out at 8 (+3 lethal), kick at 2 to 3 px, no shake; hero hurt and defeat have no sound; goblin-on-goblin contact does 0 damage (`q12_contact_damage`), which matches the owner's 1/5 for enemy-on-enemy impact.
10. **Rewards and special rules apply to goblins only.** The momentum buff, launch, bowling, keep-down card and pounce hold work on common goblins; llamas, slimes, guardians, troglodytes and bosses are staggered or pushed instead (`src/feel.rs:235-238`, `enemy_slime_v0.json` `hazq12`, REW-Q13). Each verb's meaning changes per species with no visible cue.
11. **No shared enemy convention.** Each enemy has its own JSON, key scheme and question-ID prefix (`q27_`, `crlq`, `engq`, `hrdq`, `hazq`, `dzq`, `trogq`, plain keys for swarm, yard and bosses), its own interrupt rule (cancel on any hit; armoured tell; 18-tick window with a 120-tick budget; bolts never; poise 4), and its own fairness key. Goblin constants are Rust consts in `src/feel.rs` while the cf02 overrides of the same goblin live in JSON.
12. **Knob and flag count.** About 2,000 leaf values across 22 files in `assets/data/gameplay/` (companion AI alone about 400, cf02 243) plus two boss files; the game binary parses about 93 to 101 distinct `--flags` (`src/bin/floor01_scene.rs`, 17k+ lines); `cf02_combat_v0.json` still ships `"cf02_rules": false` as its file default while every non-boss room forces it on.
13. Minor: hurt presses are ignored, not buffered (`classify_press`), so the first press after an 18-tick flinch is lost; the Rot Sticker's 24-tick warning with a 48 px radius is not escapable from inside a push kick or throw (inferred); rooms are thin (2 goblins in a 2048 px court).

## What is solid

- Deterministic 60 Hz data-driven frame data with startup/active/recovery for every move, hit-stop inside the replay, and tests pinning the values.
- Tells are consistently readable in length: nothing under 24 ticks, attack tokens cap simultaneous goblin attackers at 2 with 12-tick spacing, boss data carries `min_tell` and `min_punish` floors.
- Jump buffer 7, coyote 6, attack buffer 8 that pauses in hit-stop, same-tick jump priority: sound platformer-input hygiene.
- Retry is fast (0.83 s, full health, dead enemies stay dead) and i-frames are generous (0.92 s).
- Jab timing (3/2/9) and the jab -> haymaker / jab -> follow-kick confirm routes are a reasonable core string; lethal hits get extra hit-stop and a bigger launch.
- The integer-pixel camera with deadzone and eased swap pan is technically clean.
