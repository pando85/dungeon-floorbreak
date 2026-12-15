# Playability audit, 2026-12-15 (head `af8fa686`)

Read-only audit. Nothing in the repository was changed. Everything below is marked **observed** (read from code or data, measured from a recording, or seen in a capture I made) or **inferred**.

## Corrections after review (2026-12-15)

The audit text below is kept as written. These numbers were re-measured with the committed tool, [`scripts/playtrace_debrief.py`](../../../scripts/playtrace_debrief.py), against the bands and the press rule of [the playability process](../../07-agents/playability-process.md); where they differ from the text, these are the ones to quote. The regenerated tables are in [the 2026-12-04 debrief](../playtests/2026-12-04-debrief.md).

1. **"Three walls and seventeen corridors" is a figure of speech, not a count.** By the rule's bands, the first run of 12-04 has **3 walls** (`act1_chase` with 10 deaths against a limit of 1, `hoarder` and `juicer` over both their time band and their death limit), **4 corridors** under 25 s (`dozer`, `ring_split`, `trog_run`, `trog_strength`), **4 combat rooms under their time band** (`corral` 32 s, `yard` 39 s, `ring_court` 26 s, `mastery` 28 s), **4 combat rooms in band** (`act1_shore`, `warren`, `boiler`, `hazards`) and 4 quiet rooms; `bos` was never loaded. In the second run `warren` is a wall (148 s, 4 deaths) and `hoarder` is **in the boss band** (101 s, 3 deaths), not a wall. The three walls and the argument built on them stand; "seventeen corridors" should be read as "eight of twelve combat rooms too short, four of them trivially".
2. **Dropped presses, defect 3.** The 29 % (Physical, 185 of 643) and 11 % (Primary, 66 of 592) figures use a 30-tick window and are unchanged at that window. The rule's window is 12 ticks: there Carl's Physical is **57 % unanswered (366 of 643)** and his Primary **25 % (146 of 592)**; no refusal event exists for either, so both rates are the same with refusals excluded. The direction of the finding is unchanged and the size is larger. A press made during a move longer than 12 ticks cannot be answered inside the window, so this figure is mostly the push kick's own length meeting the owner's 12-tick press rhythm (inferred from the frame data, not separated by the tool).
3. **Refused presses are now separated.** Donut's Primary is 39 % unanswered at 12 ticks (141 of 357) and **3 % once refused casts are removed (11 of 357)**: the empty mana track, not dropped input. Carl's Special is 83 % unanswered (136 of 164) and 1 % once cooldown and busy refusals are removed. This supports defect 9 as written (the refusal is recorded, the player gets no cue) and it means the Special and the cast are not input-drop problems.
4. **Defect 9:** `SpecialRejected` on 12-04 is **136** (106 cooldown, 30 busy), not 139; 139 is the count over all 58 sessions. 131 of the 136 are in the Juicer room.
5. **Defect 14:** of the six `boiler` launches that ended with `app_quit`, **four** had no enemy left and two had one enemy alive (the text says each had none). The `dozer` was also relaunched twice.
6. **Times:** the tool counts 198 s for the first chase where the text says 199 s; other times differ by a second or less.

## 0. Verdict

The owner's sentence is accurate. The core is real: deterministic 60 Hz frame data, sound input hygiene (jump buffer 7, coyote 6, attack buffer 8), a decent jab string, no tell under 24 ticks, a 0.83 s retry, strong boss silhouettes and a tone that lands in the notices. The details are weak in a specific, explainable way: **the game was tuned against frame-perfect scripts, and nobody (agent or rule) ever looked at how a human actually plays it.**

The most important finding of this audit is a data source no agent had used. PLAYTRACE records every live session, so the owner's own play is on disk: 58 sessions, 2026-11-21 to 2026-12-04, including two floor runs on 12-04 (the "really good feeling" day). I analysed them. They show a floor made of **three walls and seventeen corridors**:

| Room | Scripted pilot clear | Owner, first run 12-04 | Owner deaths |
| --- | --- | --- | --- |
| 1 `act1_chase` (the first room of the game) | ~23 s | 199 s | **10** (instant kills) |
| 7 `hoarder` | ~23 s, 0 hurts | 335 s | **12** |
| 17 `juicer` | ~58 s | 235 s | **10 party defeats** |
| 12 to 16 (`ring_court`, `ring_split`, `rest_camp`, `trog_run`, `trog_strength`) | 8 to 17 s each | 26, 11, 11, 24, 15 s | 0, and 0 damage taken |
| 20 `bos` (the finale) | 33 to 41 s | **never loaded** | - |

The owner quit both runs before the Ball of Swine (at `mastery` in the first run, at `dozer` in the second). The finale, three work orders deep (BOS-A, BOS-B, BOSC-1, plus two art kits), has never been played by a human.

Behind this section: the recordings in the owner's local PLAYTRACE data directory (never committed), read with [`scripts/playtrace_debrief.py`](../../../scripts/playtrace_debrief.py); the generated tables are in [the 2026-12-04 debrief](../playtests/2026-12-04-debrief.md). Supporting slices: [frame data](2026-12-15-frame-data.md) and [rooms](2026-12-15-rooms.md). The process slice was folded into section (b). Session ids such as `615c62` are the first six characters of a local recording's id. The debrief tool counts ticks slightly differently from the ad-hoc scripts used here (it skips non-tick lines), so its times differ by a second or less.

---

## (a) Playability defects, ranked by player impact

Each entry: where, evidence, what good looks like.

### 1. The first room of the game is an instant-kill trial with no teaching (observed)

- **Where:** `act1_chase`, the Murder Dozer.
- **Evidence:** session `615c62` (the first launch of 12-04): 10 deaths in 199 s. Every death is `WheelHit` at `health_left: 0` from full HP; the wheel does 255 damage (`assets/data/gameplay/enemy_dozer_v0.json` `dzq04`). The owner spent the first 28 s standing still pressing each button to find out what they do, then on `ChargeTell` jabbed and haymakered the machine (ticks 3822 to 3863) and died. The only hint is `GET INTO THE ALCOVE`. The machine's catch-up speed equals Carl's run speed (185 px/s, `framedata.md` section 4). The second run still cost one death.
- **Why the bots missed it:** the `hide` pilot knows the alcove; its 23 s is the number in the packet.
- **Good:** the opening teaches run and jump with a threat that maims before it kills (1 HP per clip, or a first-attempt mercy), a pocket that is the brightest thing on screen, and a first death that visibly shows the answer. Target: a new player clears it in at most 2 attempts.

### 2. Bosses are spongy and lethal at once, and the dominant answer is "swap to Donut and stand still" (observed)

- **Where:** `hoarder` (30 HP), `juicer` (36 HP), by the data also `bos` (24 HP).
- **Evidence:** every melee hit does 1 damage (`src/combat.rs:255-310`); heroes have 4 HP and the Hoarder swipe and Juicer pound do 2 (`enemy_pile_boss_v0.json` `hrdq09_damage`, `brute_boss_f01.json`). So the boss needs 30 to 36 clean hits and the player dies in 2 mistakes; a death resets the boss to full (the recording shows `hp_left: 29` after every re-engage). In `fc0c72` the owner as Carl died 11 times in 140 s, then won by swapping to Donut and firing missiles from outside reach; both Hoarder clears and the Juicer clear were finished by Donut (boss damage in the winning Juicer attempt: Donut 25, Carl 11). The Hoarder's designed payoff, the J-B stack drop (6 damage, 150 ticks exposed), fired **zero times** in the 12-death session and once in the next.
- **Why the bots missed it:** the scorecard row reads "defeat 1233, 0 hurts".
- **Good:** a boss is 45 to 90 s for a first-time human, readable in three attempts, with a designed big-damage route the room makes obvious (the post should beg to be hit) and no safer plain route. Carl's commitment moves must out-damage the jab.

### 3. Carl's slow moves are a trap: the push kick is longer than the tells it is used against (observed)

- **Where:** push kick 13/4/19 = 36 ticks, rooted, no jump (`src/combat.rs:310`, `src/combat_scene.rs:2109-2118`); Hoarder swipe tell 34, Juicer pound tell 36.
- **Evidence:** in the Hoarder timeline the owner starts a kick 11 ticks after the tell appears and is hit while still in recovery, every time. Across the 12-04 sessions **29 % of Carl's kick presses and 11 % of his punch presses produced no move within 30 ticks** (643 and 592 presses); half of all presses come 12 ticks or less after the previous one. The owner mashes, the game drops it. All three moves deal the same 1 damage, so the 36-tick kick is strictly worse than the 14-tick jab for damage. The only cancels are jab into haymaker or follow kick; a press before the window opens becomes a fresh move (`src/input_buffer.rs:26-28`). The follow kick, the combo route added for "missing combos", was used **3 times** in the whole day (jab 248, haymaker 147, push kick 157).
- **Good:** commitment buys something (damage 2, a launch, armour, reach). A mash produces a string, not silence. Recovery of a heavy move is shorter than the shortest tell it is meant to punish, or it has a defensive cancel.

### 4. No defensive verb (observed in data; owner asked for it on 11-20)

- **Evidence:** no dodge, block or parry. The bail-out hop has 0 i-frames (`cf02_combat_v0.json` `q54_bailout_iframes`). Donut's evade is automatic with a 12 s rearm and excludes bosses, the rush and blasts (`src/agility.rs:255-278`). The blink arrives after room 17 with a 9 s cooldown. The 11-20 verdict said "Parece insuficiente las opciones de esquiva" (the dodge options seem insufficient); nothing since added a player-triggered defence.
- **Good:** one defensive input from room 1 (a short hop-back or duck with a few i-frames), taught in room 2, and every boss tell answerable by it.

### 5. The climaxes run a different, smaller ruleset (observed)

- **Where:** `juicer` and `bos` run `boss` rules, not `cf02_rules` (`src/bin/floor01_scene.rs:16555`; the owner's Juicer session manifest has `cf02_rules: false`).
- **Evidence:** stomp, air kick, follow kick, dive, the cancels and the 8-tick buffer disappear at both bosses. In the Juicer session the owner's moves are jab, haymaker, push kick only. The Ball's own data lists `follow_kick` and `air_kick` as support-breaking moves the room cannot start (inferred from the rules flag, not run).
- **Good:** one ruleset for the whole floor. A flag that changes what the buttons do between rooms is a defect, not a configuration.

### 6. The AI partner is a liability and looks broken (observed)

- **Evidence:** party defeat is either hero at 0 HP (`src/party.rs:418`). In the Juicer session Carl took 50 hurts and Donut 51: the same pounds hit both because the partner stands in them. In the Hoarder session, after the owner swapped to Donut, AI Carl stood in the swipe and took **about 70 consecutive hits at 1 HP** over 140 s (one every 121 ticks), kept alive by a guard. A pilot capture shows both heroes standing inside the boss sprite ([still](../../evidence/audit-2026-12-15/play/hoarder_pilot_overlap_1x.png)). Kill credit over the day: Carl 73, Donut 22; the Donut complaint of 11-20 ("no ataca", she does not attack) is fixed, but nothing teaches the partner to get out of a tell.
- **Good:** the partner never loses the run for the player (a downed partner is revived, not a restart), visibly backs off on every tell, and never soaks hits in place.

### 7. Rooms 12 to 16 are five consecutive non-events; the floor has no curve (observed)

- **Evidence:** table in section 0; hero HP 4 resets every room, enemy HP per room is flat at 4 to 15 ([rooms](2026-12-15-rooms.md), section 3), a typical room is two 2-HP goblins and one gimmick in 2000 px. The owner crossed both troglodyte rooms in 24 s and 15 s with 8 and 9 attack presses and no hurt: three new enemy kinds, each with a designed lesson, died before showing an attack (`Trog` events: 16 in the whole day, mostly wakes). `ring_split` and `rest_camp` took 11 s each. `rest_camp` rests the player from nothing.
- **Good:** each combat room is 45 to 120 s of human play and tests one idea twice (introduce, then twist). Quiet rooms follow a peak. The exam room is harder than a mid room.

### 8. Lessons live in the owner packet, not in the game (observed)

- **Evidence:** the HUD teaches three one-word labels (PUNCH, KICK, and the special; `src/hud.rs:234-267`) and three hints. Stomp, air kick, haymaker, bomb return, jumping the Chopper, the brace, the Hoarder post, the Ball's lever, latch and support are described only in `docs/04-production/f01-playtest-ready-01.md` section 4. Warren, first run: the owner stomped 2 times and died once; second run: 37 stomps, 165 kick presses, 4 deaths (he had read the packet, the room was still a fight with the controls). There is no pause menu or controls screen; Escape quits (`src/bin/floor01_scene.rs:8137`). Interact was pressed **0 times** all day.
- **Good:** every verb has a first safe use the room forces, and a prompt the first time it is available. If the owner needs a document to know what a room wants, the room is unfinished.

### 9. Dynamite cooldown and Donut's mana are not legible (observed)

- **Evidence:** `SpecialRejected` 139 times on 12-04, 110 in one Juicer attempt (owner pressing Special through a 7 s recharge, `carl_prog_v0.json` `cpq25`); `CastRejected` 42 times in two 10 s windows of the Hoarder fight (missile presses on an empty mana track). No sound on either.
- **Good:** a rejected press gives an immediate, distinct "not ready" cue (sound, plate shake) and the recharge is visible on the hero, not only in the plate.

### 10. Verbs and systems that do not earn their place (observed in data and in play)

- Dynamite is held for 13 rooms and never required; Heavy Fist, Puddle Jumper and the strap arrive at rooms 17 to 18 of 20 and the owner never reached a room that uses them; the blink lane has no reward; Interact opens a box that grants nothing.
- Momentum, cards, sponsors, notoriety, audience counts, elemental finishes, the blast slicer and the Tuskling stagger are all on by default. The project's own reports say pilots earn no momentum grant in 20 rooms and no pilot spends a buff (packet line 169). Across all 58 recorded sessions there are 6 `WallSlam` and 5 `BodyContact` events, and on 12-04 none at all against 98 kills: the "enemy-on-enemy impact" scored 1/5 on 11-20 is still rare, and contact damage is 0 (`q12_contact_damage`).
- **Good:** a system ships on by default only when a human session shows it firing and being noticed. Otherwise it is off or cut.

### 11. Meaning of a verb changes per species with no cue (observed in data)

- Jab and haymaker pass over rats; the kick launches goblins but only pushes llamas, slimes and guards; bolts never interrupt the Basher or Virtuoso; buffs apply to goblins only ([frame data](2026-12-15-frame-data.md), red flag 10). Interrupt rules differ per enemy (any hit, armoured tell, 18-tick window with budget, poise 4).
- **Good:** two or three enemy classes (light, heavy, armoured) with one visible language each, so a rule learned on one enemy transfers.

### 12. Hit feedback is correct but quiet (observed in a frame-by-frame capture)

- **Evidence:** a frame-by-frame capture of the jab kill ([ticks 58 to 69](../../evidence/audit-2026-12-15/play/corral_jab_kill_ticks_58_69_x1p5.png)): a 3-tick pale flash, 6 ticks of hit-stop, a few red specks, then a good fling. No contact spark, no shake (largest camera kick in melee is 3 px, `src/feel.rs:157-163`), the jab box is 6 x 6 px and the arm about 6 px on screen. Hero hurt and hero defeat have no sound (`docs/03-tech/audio.md:61-99`). The fling and the second goblin's panic pose are good.
- **Good:** a contact spark on every hit, a hurt sound and a clear hurt pose for the hero, stronger stop and kick on heavy hits. I could not hear or feel anything; treat the size of this defect as partly inferred.

### 13. Readability at 1x: small actors on a loud background (observed in captures)

- **Evidence:** 640 x 360 view; heroes and goblins are about 35 px tall, drawn over high-contrast torch-lit brick; the bottom fifth of the frame is empty floor mass. Warren rats are about 8 px tall and grey on grey-brown floor; a live rat and a dead one look alike in [the warren still](../../evidence/audit-2026-12-15/play/warren_rats_1x.png). Donut's bolt passes through Carl. Several tells are already recorded as "faint at 1x" by the project (llama brace, trog shadow, Hoarder stir, Bard). Art is another agent's audit; this is only the part that costs the player hits.
- **Good:** every hostile actor and every tell passes a measured contrast check against the room behind it at 1x.

### 14. Unexplained: the Boiler was cleared seven times in nine minutes (observed, cause unknown)

- The owner cleared `boiler` and the app quit 6 times before the seventh went on to the next room (the first six of seven consecutive launches of the first run, each ending with `exit: app_quit` 3 to 5 s after the last input; see correction 5). Either the room-clear panel or card menu there misleads (Escape quits the app), or a relaunch failed, or he was replaying on purpose. Worth one question to the owner; a pause menu would remove the first cause.

### What is good and should be kept

- Frame data as data, pinned by tests; determinism (window hash equals headless hash).
- Jump buffer, coyote time, attack buffer that pauses in hit-stop; jab 3/2/9.
- No tell under 24 ticks; at most 2 goblins attack at once; boss `min_tell` floors.
- Retry in 0.83 s; room-to-room relaunch measured at about 0.4 s in the owner's sessions (the transition is not a problem).
- Single-idea rooms (refuge door, dozer brace, shutter) are clear designs.
- Boss silhouettes, the kill fling, goblin panic, the notice voice (`MAIN EVENT!`, `WALL WINS!`).
- Agents report honestly ("NOT RUN", "nothing is accepted"); I found no fabricated feel claim.

---

## (b) Root causes in the process

The counts below come from a regex and keyword pass over the docs and the git log, and are approximate. Each cause names the defects it explains.

| # | Cause | Rule or habit responsible | Explains |
| --- | --- | --- | --- |
| C1 | **Tuning and fairness are measured against scripts that read the sim state with zero reaction time.** The bots say so themselves ("None of these is a human skill proxy", `src/autoplay/bots.rs:8`; "A pilot is not a player", `src/room_pilots.rs:11`). Every clear time, fairness gate and difficulty number in the packet comes from them. | No rule requires a human-like pilot or a human trace before a number is called tuned. | 1, 2, 3, 7 (the 23 s vs 199 s and 335 s gaps) |
| C2 | **The owner's recordings were never analysed.** PLAYTRACE has recorded every live session since 11-21; 58 sessions sat unread while agents wrote that no human game-feel session had been run and asked the owner 139+ questions those recordings answer. | Nothing in AGENTS.md or `docs/07-agents/` tells an orchestrator to read the playtrace directory after a playtest. | all of section 0; 9, 10, 14 |
| C3 | **"Game feel is the owner's call" has no floor.** Defects an agent can describe exactly (farm loop, safe spot, 13 s untouched clear, reward nobody earns) become question IDs instead of fixes. 677 adopted-default IDs, 962 question IDs, 296 "game-feel review pending", 0 accepted. | `AGENTS.md:62-63` (merge delegation, design defaults). | 2, 7, 10, 11 |
| C4 | **Acceptance criteria are hashes, bot rows and tick bands; the experience line never blocks.** When a design gate fails it is moved in the same review (yard floor 1000 to 700, ENEMY-Q33; Ball band widened, BOSC-Q9; threshold kept because pilots earn 0 grants). | Work-order templates; orchestrator is reviewer, default-adopter and merger at once. | 7, 10 |
| C5 | **No agent is required to watch play.** Reviews get "at most about 3 images", feel checks go to the medium tier, reviews run targeted tests only. 769 GIFs are committed; reviews check that they were regenerated. | `docs/07-agents/agent-orchestration.md:71, 74, 105, 126`. | 6, 12, 13 (both heroes inside the boss sprite is visible in one sheet) |
| C6 | **No checkable definition of good feel.** The design docs say hit-stop, i-frames, buffering and combo counts are "not established" or "unresolved" (`combat-feel-hybrid-physics.md:35`, `mvp-controller-contract.md:3, 74-75`), so every enemy invents its own tell, interrupt rule and key scheme. | Missing document. | 3, 4, 11, 12 |
| C7 | **Breadth-first autonomy.** "Runs every work order already defined in the repo to completion without asking." After CF02 (11-22 on) about 2 of 128 commits touched core combat; the rest added 17 rooms, about 10 enemy kinds, rewards, cards, sponsors, save, audience. The 11-20 verdict ("do not expand content before satisfying micro-combat") was followed for one day. | `AGENTS.md:64` (speed mode, autonomy). | 2, 5, 7, 10 |
| C8 | **Flags and byte-identical goldens make adding safer than changing.** New behaviour behind a flag passes every gate; retuning an existing move breaks pins. Result: two rulesets on one floor, about 100 CLI flags, about 2,000 tuning values. | Speed-mode clause "flag gating of new behavior, byte-identical goldens". | 5, 3 |
| C9 | **Owner feedback is not captured in a form that closes loops.** The 11-20 goals were never re-scored; the CF02 scorecard is blank; the 12-04 verdict is four sentences with no build, rooms or scores. | No playtest protocol after DEMO-01. | 2, 4, 6 persisted for three weeks |
| C10 | **The owner packet substitutes for in-game teaching.** A 446-line document tells the owner where to stand (x 1312 to 1344) and when to jump. Agents wrote the lesson for the reviewer instead of building it for the player. | Habit; the packet format rewards it. | 1, 8 |

---

## (c) Recommended rules for a new playability process

Written as rules an agent can check. Numbers marked (starting value) are my proposals from the data above, not measured optima.

**R1. Combat convention (one page, binding, replaces "not established").**
- Light attack total at most 16 ticks; heavy at most 30; any move over 20 ticks must deal more damage or grant a stated property (launch, armour, reach) than the light attack.
- Recovery of any hero move is shorter than the shortest tell of an enemy in the same room minus 12 ticks (human reaction), or the move has a defensive cancel.
- Minimum tell on screen: 30 ticks for a 1-damage hit, 42 for anything dealing half the hero's HP or more, no instant kill without a prior non-lethal warning in the same attempt (starting values).
- A buffered press during a move always produces the next string step or a visible refusal; a "press with no move within 12 ticks" rate above 5 % in a human trace is a bug.
- Three enemy classes with one interrupt rule and one tell language each. A new enemy states its class; a new rule needs a convention change, not a local key.
- One ruleset per floor. No room may change what a button does.

**R2. A mechanic's design must state, in at most one page:** the player problem, the single idea, the verb that answers it and where that verb was taught, frame data checked against R1, the expected human clear time and death count for a first attempt, the degenerate strategy the designer tried and how it is closed, and what is cut to make room. A room states its one idea in one sentence; a second idea needs a second room or a cut.

**R3. Human-model pilot (new tool, mandatory for gates).** Every room has a `novice` pilot: 15-tick reaction delay on every tell, 10 % wrong-answer rate, no knowledge of scripted answers until it has died to them once, mashes at 12-tick intervals when adjacent. Gates are read from this pilot, never from the perfect one. Bands (starting values): combat room 45 to 120 s and 0 to 2 deaths; boss 60 to 150 s and 1 to 4 deaths; first room 0 to 1 death; no room under 25 s. Calibrate the pilot against the owner's 12-04 traces until it reproduces their deaths within a factor of two, and re-calibrate after every playtest. (Unsure: how well a simple delay model predicts the owner; the calibration step is what makes it honest.)

**R4. Degenerate-strategy sweep.** Before merge, four fixed pilots run every combat room: stand still and cast, mash one button, corner camp, companion only. If any clears faster or safer than the intended route, the PR fixes it. It is never an owner question.

**R5. The agent feel-check (replaces "about 3 images").** For any PR touching a playable move, enemy or room, a reviewer who did not write it:
1. Watches the room at game speed as a frame sequence of the novice pilot's full attempt, including one death (a contact sheet every 4 ticks through each tell-to-hit and each hero attack; no image cap).
2. Fills a fixed checklist: is the tell visible at 1x against this background (measured contrast of the tell region); are hero and target unoverlapped at the hit frame; is there a contact effect, a hurt reaction and a sound hook on every hit and every hero hurt; does the partner leave the tell; is anything off screen when it starts.
3. Runs the `--debug-combat` overlay on the same sequence and confirms the boxes match the drawn limbs within 4 px.
4. States in one sentence what the player is meant to feel and whether the sequence shows it. "Cannot tell" is a valid answer and blocks merge to default-on.

**R6. Gates do not move in the PR that fails them.** A changed band or threshold is its own PR with the human-trace evidence that justifies it.

**R7. Acceptance bar and default-on rule.** Three states: `built` (behind a switch, off in the owner run), `agent-passed` (R1 to R5 green, on in the owner run), `accepted` (owner verdict recorded). Only `agent-passed` content appears in `--f01-run`. A system that no human trace shows firing within two playtests is switched off or cut.

**R8. What reaches the owner.** At most **5 questions per playtest**, each a binary A/B the owner can feel in under two minutes, each with the agent's recommendation. Everything an agent can decide with R1 to R5 is decided and logged, not asked. The existing question backlog is closed in bulk: answer from the traces where possible, adopt the rest, delete the IDs.

**R9. Playtest preparation.** One page: build SHA, one command, the 5 questions, at most 15 minutes of play. No "where to stand" instructions: if the owner needs one, that room fails R2.

**R10. Playtest recording and debrief.** Within one day of a session an agent reads the PLAYTRACE directory and commits a debrief: per room time, deaths and cause, verb usage, dropped-press rate, rejected specials, systems that fired, where the session ended. The owner adds one line per room (keep, fix, cut) and a 1 to 5 score on the same five axes every time (control, combat depth, fairness, partner, pacing). Scores are tracked across playtests; a mechanic is `accepted` when the owner marks its room keep.

**R11. Depth before breadth.** No new room, enemy or meta-system while any existing one in the run is below `agent-passed`, and none while a boss or the first room is outside its R3 band. The work-in-progress limit is one room at a time through R5.

**R12. Budget.** The top tier is spent on R2 design pages and R5 reviews of playable changes, not rationed away from them. Cheap tiers run pilots and captures.

Unsure: the exact numbers in R1 and R3; whether three enemy classes are enough; whether R11 is too strict for art-only work (it should not apply to art that changes no play).

### What an agent can check without a human, and what it cannot

| Agent can check reliably | Needs the owner's hands |
| --- | --- |
| Frame data against the convention (R1) | Whether a move feels heavy, snappy, satisfying |
| Tell length, on-screen start, contrast at 1x on captured frames | Whether a tell is noticed under pressure |
| Hitbox against drawn limb (overlay) | Controller feel, stick deadzone, rumble |
| Dropped-press rate, rejected-special rate, time to death, verb usage from any recording | Sound mix and timing |
| Human-model pilot clear time and deaths; degenerate strategies | Fun, tone, humour, whether a room is worth keeping |
| Overlap and clutter at the hit frame; partner behaviour in tells | Camera comfort in motion |
| Whether a system ever fires in a human trace | Real two-pad co-op |

---

## (d) First playability work orders, ranked

1. **TRACE-DEBRIEF-01 (small).** Commit a `playtrace debrief` command (or script) that produces the per-room table of section 0 from a session directory, and the debrief of the 12-04 sessions. Acceptance: reproduces the numbers in this report; runs in under a minute; documented as step one after every playtest.
2. **COMBAT-CORE-03: Carl's string, damage and one defence (medium, top-tier design page first).** Heavy hits deal 2; push kick recovery cut or made cancellable; mash produces jab, jab, haymaker, kick; a defensive hop with i-frames from room 1. Acceptance: R1 holds for every Carl move; replaying the owner's recorded inputs for the Hoarder through the new rules gives a dropped-press rate under 5 % (the inputs will desync, use them as a press-timing model); follow-up string used by the novice pilot in every goblin room.
3. **ONE-RULESET-01 (medium).** Bosses run the same rules as the rest of the floor; delete the split. Acceptance: one `rules` value in the manifest; every hero move starts in `juicer` and `bos`; boss goldens re-pinned once.
4. **BOSS-PASS-01: Hoarder and Juicer (medium).** Rebalance to R3 bands with the novice pilot; make the designed big-damage route (stack drop, racks) the obvious and fastest one; boss HP no longer fully resets on a death (or keeps phase); close the stationary-caster route. Acceptance: novice pilot 60 to 150 s and 1 to 4 deaths; stand-and-cast pilot is slower and less safe than the intended route; feel-check R5 passed with the death sequence viewed.
5. **PARTNER-SAFE-01 (medium).** Partner at 0 HP is downed and revivable, not a party defeat; partner leaves every tell's hit area; never stands inside a boss. Acceptance: in the four boss and miniboss rooms the partner takes fewer hurts than the novice pilot; zero frames with the partner's body inside an active hit area for more than 12 ticks.
6. **OPENING-01: the first three rooms teach the kit (medium).** Chase maims before it kills and shows the pocket; shore forces jab string and the new defence on one slow goblin; prompts on first availability of each verb; pause menu with a controls page; rejected-special cue. Acceptance: novice pilot dies at most once in the chase; every verb the floor needs has a forced first use before the room that tests it; Escape opens a menu.
7. **FLOOR-CUT-01: twenty rooms to about ten that each hold (design page, then medium).** Merge or cut `ring_split`, `rest_camp`, one troglodyte room and `rest_aftermath`; give each kept room one idea used twice and an R3-band length; move Heavy Fist and the blink to mid-floor or cut them; switch off momentum, cards, sponsors, notoriety and Interact until a trace shows them firing. Acceptance: no room under 25 s for the novice pilot; every grant has at least three later rooms that reward it; every default-on system fired in the last recorded human run.
8. **READ-PASS-01 (small to medium, with the art audit).** Contact spark, hero hurt pose and sound, stronger heavy-hit stop; tell contrast check as a script over captured frames; rats and other small enemies pass it. Acceptance: the R5 checklist is green in every kept room.

Order rationale: 1 gives the measuring stick; 2 to 5 fix what killed the owner 32 times in one run; 6 and 7 fix what the bots hid; 8 is polish once the fights hold.

---

## (e) What I could not check

- **Anything in motion or in the hands.** I viewed stills and frame sequences (corral overview and a 24-frame jab kill, Hoarder, chase, Juicer, Ball, warren; yard and trog were captured but not viewed). Four small crops are committed under `docs/evidence/audit-2026-12-15/play/`; the rest were scratch files. Timing feel, camera comfort and input latency on a real display are not judged.
- **Sound.** Audio was off by rule; the silent-cue list is from `docs/03-tech/audio.md`, not from listening.
- **The owner's intent in the recordings.** Long idle stretches (about 4 minutes in the first Hoarder session) may be the owner away from the pad; I count deaths and inputs, not attention. Why the Boiler was replayed seven times is unknown.
- **The dropped-press figure** counts presses with no hero move starting within 30 ticks; it includes presses made while hurt or mid-move by design, so it measures how the game answers mashing, not a bug count.
- **Hit rates.** `Hit` events exist only for goblins and llamas; I did not compute whiff rates for other enemies.
- **Rooms the owner never played:** `bos`, and `mastery` only once. All Ball of Swine statements come from data and one pilot capture.
- **Two-pad co-op, Steam Deck, performance:** not run by anyone, including me.
- **The human-model pilot does not exist yet;** the bands in R3 are proposals.
- Counts of IDs, flags and commits come from regex and keyword classification and are approximate; the repo is about 405k lines of Rust in `src` and `tests`, not 610k.
