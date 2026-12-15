# Backlog

**What this page is.** The ordered queue of work, the state of every room, and the few things waiting for the owner. It is short on purpose. Batch logs, question IDs and adopted defaults up to 2026-12-04 are in the [backlog history](backlog-history.md) and are not a queue.

**Rules.** Work the "Now" lanes top down, one work order in flight per lane, and finish it (`agent-passed`) before starting the next ([orchestration](../07-agents/agent-orchestration.md#what-the-orchestrator-works-on)). States are `built`, `agent-passed`, `accepted` ([playability](../07-agents/playability-process.md#1-three-states), [art](../07-agents/art-process.md#1-three-states)). Implementation PRs do not edit this page; the orchestrator updates it after each merge.

**Evidence behind the order:** the [playability audit](audits/2026-12-15-playability-audit.md) and the [art audit](audits/2026-12-15-art-audit.md) of 2026-12-15, and the [debrief of the owner's runs of 2026-12-04](playtests/2026-12-04-debrief.md). In one line each: the floor is three walls (`act1_chase`, `hoarder`, `juicer`: 10 to 12 deaths each) and seventeen corridors; the bosses were won by Donut from range; about 14 of 20 rooms look like the same room and the background outshines the actors.

## Waiting for the owner

At most five items. Each has a recommendation; work that does not depend on the answer continues.

| # | Decision | Recommendation |
| --- | --- | --- |
| 1 | **Mark the rooms** in the [debrief's verdict table](playtests/2026-12-04-debrief.md#owner-verdict-blank-for-the-owner): keep, fix or cut, and the five scores. Also: why was the Boiler relaunched seven times, and why did each run stop where it did? | it takes five minutes and is the first "accepted" data the project will have |
| 2 | **Re-open Carl's sprite?** His 52 px height and run were approved on 2026-11-16; in the game he reads as a slim boy next to the stocky, stubbled concept, and Donut out-shines him ([art audit, defect 6](audits/2026-12-15-art-audit.md)). | yes, at the approved 52 px. ART-METHOD-01 will show you his idle key drawn three ways in the scene; the one you pick decides both the redraw (CARL-PRESENCE-01) and how all sprites are drawn from then on |
| 3 | **Scope of the floor.** Cut or merge the rooms a person crosses in under 25 s without being touched (`ring_split`, `rest_camp`, one troglodyte room, `rest_aftermath`), and switch off the systems no recording shows in use (momentum, sponsors, notoriety, Interact; the cards were taken at every offer and stay). | yes, after the bosses pass (FLOOR-CUT-01); about ten rooms that hold beat twenty that do not |
| 4 | **Room concepts** (draft PR #375, 13 pending image slots). | do not wait for all 13: the art lane starts from the Dry Baths mock-up as the first in-engine target frame; add images whenever you like and they become that room's reference |
| 5 | **Stale draft PRs.** #179, #187, #189, #191, #192 and #194 are design and plan drafts of 2026-11-21, overtaken by what was built since; #239 and #246 are the Floor 2 and Floor 3 bibles. | close the six; keep #239 and #246 parked until Floor 1 is accepted |

## Now: play lane

| # | Work order | For the player | Acceptance (checks, and what must be looked at) | State |
| --- | --- | --- | --- | --- |
| P0 | **DEBRIEF-01** the debrief tool and the 2026-12-04 debrief | the owner's play is evidence | `scripts/playtrace_debrief.py`, its test, the committed debrief | done 2026-12-15 |
| P1 | **COMBAT-CORE-03** Carl's string, damage and a defence | a mash gives a string; heavy moves are worth their time; there is a way to avoid a hit | [combat convention](../01-design/combat-convention.md) C1 to C9, D1 and F1 to F3 hold for every Carl and Donut move; rejected specials and casts cue (C7); replaying the press timing of the owner's Hoarder session gives under 5 % dropped presses; feel check on `act1_shore` and `corral` | not started |
| P2 | **ONE-RULESET-01** bosses use the floor's rules | the buttons do the same thing in the boss rooms | one ruleset value in the manifest; every hero move starts in `juicer` and `bos`; boss goldens re-pinned once (F4) | not started |
| P3 | **HUMAN-PILOT-01** the `novice` pilot and the degenerate-strategy sweep | numbers mean something | the pilot reproduces the deaths of 2026-12-04 within a factor of two in `act1_chase`, `hoarder`, `juicer`, `warren`; the four sweep pilots run every combat room; `bot-only` label on the old numbers | not started |
| P4 | **PARTNER-SAFE-01** the partner never loses the run | the AI partner backs off and can be revived | D5; the partner leaves every tell's area; zero frames inside an active hit area for more than 12 ticks in the four boss and miniboss rooms; feel check on the Hoarder | not started |
| P5 | **BOSS-PASS-01** the Hoarder and the Juicer, with the Juicer arena v2 | a boss is a fight, not a wall; the room is part of it | D2 to D4; novice pilot 60 to 150 s and 1 to 4 deaths; the stand-and-cast pilot is slower and less safe than the designed route (the stack drop, the racks); the bigger Juicer room with room interactions the owner asked for on 2026-12-04 ([location guide, Juicer arena v2](../02-art/floor-01-location-guide.md)); feel check with a death sequence viewed | not started |
| P6 | **OPENING-01** the first three rooms teach the kit | nobody dies ten times in the first room | E3; the chase maims before it kills and shows the pocket; `act1_shore` forces the string and the defence on one slow goblin; a prompt at the first availability of each verb; Escape opens a pause menu with a controls page; novice pilot dies at most once in the chase | not started |
| P7 | **CORRIDORS-01** the rooms that are over in under 25 s | each kept room tests one idea twice | waits for owner decision 3; each kept combat room is 45 to 120 s for the novice pilot; troglodytes show an attack before they die | waiting |

## Now: art lane

| # | Work order | For the player | Acceptance (checks, and what must be looked at) | State |
| --- | --- | --- | --- | --- |
| A0 | **ROOM-SHOTS-01** in-game capture tool and the "before" floor contact sheet | reviews look at the game | `scripts/room_shots.py`, its test, the sheet in `docs/evidence/audit-2026-12-15/art/` | done 2026-12-15 |
| A1 | **ART-METHOD-01** the drawing method bake-off | the sprites get the mass and character of their concepts | Carl's idle key and one goblin key made three ways: (a) the current code rig, (b) drawn by eye in a direct edit, render, look loop on the frame grid, (c) reduced from the approved concept crop to the target height and palette, then cleaned by hand. All three shown in the scene at 1x and 4x next to the concept, with the time each took. The art review scores them blind; the owner picks; the winner becomes the rule in the [art process](../07-agents/art-process.md#3-drawing) and the loop it needs becomes a committed tool. Everything else in this lane uses the winner | not started |
| A2 | **TARGET-FRAME-01** one finished frame, in engine: `hazards` as the Dry Baths | one screen that looks like the game should | captured from the binary with Carl, Donut, a slime, a goblin and the HUD; one or two motivated lights; [art process](../07-agents/art-process.md) S1 to S6 pass (squint image and value report attached; the green slimes must read against the wall behind them); owner checkpoint 1 | not started |
| A3 | **VALUE-PASS-01** actors over background, floor-wide | you can find Carl and the enemies at a glance | fewer torches, a darker and less saturated upper wall and arch windows, a lift or rim on enemy sprites, a position tint on actors; S1 passes in the main fight view of all 20 rooms; before and after floor contact sheets | not started |
| A4 | **HIT-READ-01** hits land | a punch looks and sounds like a punch | S13, S14 and convention F1 to F3: contact sparks for punch, kick and enemy hits, a recoil frame per common enemy, a hurt pose and sound hook for the heroes, a pixel-language danger ring, living and dead rats differ; the hit read passes in strips from three rooms | not started |
| A5 | **CARL-PRESENCE-01** Carl looks like Carl | the hero is the first figure you find | waits for owner decision 2; idle and run keys redrawn by eye toward the concept, then the melee keys with the torso moving (S7 to S10); concept side-by-side at 1x and 4x; owner checkpoint 3 on the idle key | waiting |
| A6 | **ENV-ROOMS-02**, one zone at a time | every room is a place you can name | the existing [work order](../07-agents/env-rooms-02-workorder.md) re-sequenced: a zone goes target frame, first room, owner checkpoint, then its other rooms; each room accepted on in-engine stills and a strip with S1 to S5, not on one final contact sheet; the validator baseline shrinks as a side effect, it is not the goal | not started |
| A7 | **SETPIECE-LIGHT-01** the restaurant, the gym and the arena get their concept light | the set pieces look like their jokes | a clean white, red and yellow restaurant that is the brightest room on the floor; the gym's sign, magenta and working fluorescents; show light in the arena; concept side-by-side | not started |
| A8 | **ANIM-LIFE-01** common enemies move | goblins and llamas have weight and character | goblin idle and walk with upper-body motion and a chunkier silhouette toward the concept; llama shag and head; secondary motion on held boss tells and the missing in-betweens (S9 to S12); motion read from in-game strips | not started |

## State of the rooms

Play state is `built` for all twenty: nothing has passed the feel check and nothing is accepted. "Human" is the owner's first run of 2026-12-04 (first clear, deaths). Art is `built` everywhere; the note says what the art audit saw.

| # | Room | Human, first clear | Reading | Art note | Next |
| ---: | --- | --- | --- | --- | --- |
| 1 | `act1_chase` | 198 s, 10 deaths | wall: instant kills, nothing taught | generic arcade | P6 |
| 2 | `act1_shore` | 55 s, 0 | in band | generic; a beam crosses the lane | P1, P6 |
| 3 | `act1_guild` | 10 s | quiet | works (hearth) | - |
| 4 | `corral` | 32 s, 0 | short | generic | P1 |
| 5 | `rest_refuge` | 27 s | quiet | far from its concept (dim blue, not a bright restaurant) | A7 |
| 6 | `warren` | 68 s, 1 (148 s, 4 on the second run) | in band, then a wall | generic, no burrows; rats unreadable | A4, A6 |
| 7 | `hoarder` | 335 s, 12 | wall: won by Donut at range | generic | P4, P5 |
| 8 | `boiler` | 47 s, 0 (relaunched 7 times) | in band | works | owner question |
| 9 | `dozer` | 13 s, 2 | corridor with instant kills | machine works; floating pipes | P6, A6 |
| 10 | `yard` | 39 s, 0 | short | no scrap in the Scrap Yard | A6 |
| 11 | `hazards` | 49 s, 2 | in band | bare brick; best mock-up exists | A2 |
| 12 | `ring_court` | 26 s, 0 | short, untouched | generic | P7 |
| 13 | `ring_split` | 11 s, 0 | corridor | cavities with no depth | P7 (cut candidate) |
| 14 | `rest_camp` | 11 s | quiet, rests from nothing | generic | P7 (cut candidate) |
| 15 | `trog_run` | 24 s, 0 | corridor: enemies died before attacking | generic | P7 |
| 16 | `trog_strength` | 15 s, 0 | corridor | generic | P7 (cut candidate) |
| 17 | `juicer` | 235 s, 10 | wall: different ruleset, won by Donut | partly a gym; no sign, no magenta | P2, P5, A7 |
| 18 | `rest_aftermath` | 13 s | quiet | generic | P7 (cut candidate) |
| 19 | `mastery` | 28 s, 0 | short for an exam | generic; a beam crosses the lane | P7 |
| 20 | `bos` | never reached by a human | unknown | Carl disappears beside the boss; no show light | P2, A3, A7 |

## Later

Not started before the lanes above are done. A new idea becomes a row here, not a work order.

- **FLOOR-CUT-01** (owner decision 3): the cut itself and moving the late grants (Heavy Fist, the blink) to where at least three rooms reward them.
- **Enemy classes:** bring every enemy to its class row of the [combat convention](../01-design/combat-convention.md#3-enemy-classes) (today each has its own interrupt rule).
- **COMPANION-SPACING-01:** the partner keeps a body-width offset and the played hero sorts on top (art process S6); do it with P4 if it fits.
- **PLAYTRACE-RENDER-01 R2 to R4:** the replay viewer for recorded sessions; useful to let a reviewer watch the owner's actual play.
- **HUD fixture debt** (HUD-DEBT-01 to 07, [history](backlog-history.md)), and a lighter HUD (three panels and a permanent title banner take the top 15 % of the frame).
- **Owner tasks never run:** a real two-pad session, real-hardware frame time, a 1280x800 handheld check.

## Paused

Breadth that waits until Floor 1 is accepted ([depth before breadth](../07-agents/playability-process.md#8-depth-before-breadth)): the rewards follow-ups (EXT-1B, the sponsor cue, the Counterweight headline), new audio hooks, Floors 2 and 3, Mongo, any new enemy, room, verb or meta-system. The individual rows are in the [history](backlog-history.md).
