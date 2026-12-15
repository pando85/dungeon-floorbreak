# Backlog

**What this page is.** The ordered queue of work, the state of every room, and the few things waiting for the owner. It is short on purpose. Batch logs, question IDs and adopted defaults up to 2026-12-04 are in the [backlog history](backlog-history.md) and are not a queue.

**Rules.** Work the "Now" lanes top down, one work order in flight per lane; a row in state `waiting` does not hold its lane, each lane keeps one agent slot and the play lane has the third ([orchestration](../07-agents/agent-orchestration.md#what-the-orchestrator-works-on)). A work order is done when the checklist lines it owns pass and it is merged; a room is `built`, `agent-passed` or `accepted` ([playability](../07-agents/playability-process.md#1-three-states), [art](../07-agents/art-process.md#1-three-states)). Implementation PRs do not edit this page; the orchestrator updates it after each merge. Convention rule IDs (`CC-...`) are in the [combat convention](../01-design/combat-convention.md); standards `S1` to `S14` are in the [art process](../07-agents/art-process.md#4-standards).

**Evidence behind the order:** the [playability audit](audits/2026-12-15-playability-audit.md) and the [art audit](audits/2026-12-15-art-audit.md) of 2026-12-15, and the [debrief of the owner's runs of 2026-12-04](playtests/2026-12-04-debrief.md). In one line each: the first run had three walls (`act1_chase`, `hoarder`, `juicer`: 10 to 12 deaths each), while eight of the other combat rooms were short or over in under 25 s; the bosses were won by Donut from range; about 14 of 20 rooms look like the same room and the background outshines the actors.

## Waiting for the owner

At most five open decisions, each with a recommendation; work that does not depend on the answer continues. (Playtest questions and art checkpoints are separate channels with their own caps, see the [playability process, section 6](../07-agents/playability-process.md#6-what-agents-decide-and-what-the-owner-decides).)

| # | Decision | Recommendation |
| --- | --- | --- |
| 1 | **Mark the rooms you remember** in the [debrief's verdict table](playtests/2026-12-04-debrief.md#owner-verdict-blank-for-the-owner): keep, fix or cut, and one set of five scores for the session. Two questions only you can answer: why the Boiler was launched seven times, and why each run stopped where it did. | optional for rooms you do not remember; a verdict applies to the build you played, so the rooms the play lane changes are judged again at the next playtest |
| 2 | **Re-open Carl's sprite?** His 52 px height was approved on 2026-11-16 and his run on 2026-11-17; in the game he reads as a slim boy next to the stocky concept, and Donut out-shines him ([art audit, defect 6](audits/2026-12-15-art-audit.md)). | yes, at the approved 52 px. ART-METHOD-01 shows his idle key drawn by different methods in the scene; your pick decides the redraw (CARL-PRESENCE-01) and how sprites are drawn from then on. Until you pick, work follows the method the blind review scored highest |
| 3 | **Scope of the floor.** (a) Cut or merge rooms that hold nothing: `ring_split` (11 s), one troglodyte room (15 to 24 s, the enemies died before attacking) and the two rests that rest from nothing (`rest_camp`, `rest_aftermath`). (b) Switch off systems the recordings do not show in use: momentum (never granted), sponsors and notoriety (one grant and three feats, none visibly noticed), Interact (never pressed). Cards: a card was taken at all 12 offers, 10 of them one-card panels, so that is a confirm, not a choice. | (a) yes, after the bosses pass (FLOOR-CUT-01). (b) yes for momentum, sponsors, notoriety and Interact; switching rewards off amends ADR-0012, and the PR carries the amendment. Keep the cards but fix the one-card panel |
| 4 | **A defence, and a partner who can be revived.** Two rules of the [combat convention](../01-design/combat-convention.md) touch things you decided: CC-C8 adds a defensive option on the existing buttons (no dodge button, the controller contract stands), CC-D5 would make a partner at 0 HP downed and revivable instead of a party defeat (your decision D1). | CC-C8: yes. CC-D5: play both in the next playtest (an A/B switch); D1 stays the default until you pick |
| 5 | **Stale draft PRs.** #179, #187, #189, #191, #192 and #194 are design and plan drafts of 2026-11-21, overtaken by what was built since; #239 and #246 are the Floor 2 and Floor 3 bibles; #375 holds the 13 pending room-concept slots. | close the six; keep #239 and #246 parked until Floor 1 is accepted; add room images to #375 whenever you like: each becomes that room's reference, and the art lane does not wait for them (our reading of your "fix the art designs" of 2026-12-15; say so if you meant it to wait) |

## Now: play lane

"Owns" lists the feel-check lines ([playability process, section 5](../07-agents/playability-process.md#5-the-agent-feel-check)) and convention rules the row must turn to "yes"; other open lines of a room are recorded, not blocking.

| # | Work order | For the player | Owns, and what must be looked at | State |
| --- | --- | --- | --- | --- |
| P0 | **DEBRIEF-01** the debrief tool and the 2026-12-04 debrief | the owner's play is evidence | `scripts/playtrace_debrief.py`, its test, the committed debrief | done 2026-12-15 |
| P1 | **HUMAN-PILOT-01** the `novice` pilot and the degenerate-strategy sweep | numbers mean something | a recorded pilot run that `scripts/playtrace_debrief.py` can read (today it reads human sessions only), and the tool bands a room on the launch that cleared it (today `dozer` is banded on a 13 s launch that was quit); first, because it must be calibrated on the game the owner played: the pilot reproduces the first-run deaths of 2026-12-04 within a factor of two in `act1_chase`, `hoarder`, `juicer` and `warren`; the four sweep pilots run every combat room; a way to capture a death sequence; the old pilot numbers labelled `bot-only` | not started |
| P2 | **COMBAT-CORE-03** Carl's string, damage and a defensive option | a mash gives a string; heavy moves are worth their time; there is a way to avoid a hit | CC-C1 to CC-C9, CC-D1 for every Carl and Donut move; the rejected-press cue (CC-C7); the debrief tool's dropped-press rate, refused presses excluded, under 5 % for the novice pilot's mashing; feel check on `act1_shore` and `corral` for the lines "frame data meets the convention" and "a rejected press cues" | not started |
| P3 | **ONE-RULESET-01** bosses use the floor's rules | the buttons do the same thing in the boss rooms | CC-F4: one ruleset value in the manifest; every hero move starts in `juicer` and `bos`; boss goldens re-pinned once | not started |
| P4 | **PARTNER-SAFE-01** the partner never loses the run | the AI partner backs off (and can be revived, if the A/B of decision 4 goes that way) | the feel-check line "the partner leaves the area of a tell", and "no actor inside another" for the partner (with COMPANION-SPACING-01); CC-D5 behind an A/B switch for the next playtest (owner decision 4; D1 stays the default); zero frames inside an active hit area for more than 12 ticks in the four boss and miniboss rooms; looked at on the Hoarder | not started |
| P5 | **BOSS-PASS-01** the Hoarder and the Juicer, with the Juicer arena v2 | a boss is a fight, not a wall; the room is part of it | CC-D2 to CC-D4 and CC-E2 for both bosses (the Juicer's 24-tick second pound included); novice pilot 60 to 150 s and 1 to 4 deaths; the stand-and-cast pilot is slower and less safe than the designed route (the stack drop, the racks); the bigger Juicer room with room interactions the owner asked for on 2026-12-04 ([location guide, Juicer arena v2](../02-art/floor-01-location-guide.md)), whose art follows the art process: the v2 fight view is the gym zone's target frame (owner checkpoint 1); a death sequence viewed | not started |
| P6 | **OPENING-01** the first three rooms teach the kit | nobody dies ten times in the first room | CC-E3; the chase maims before it kills and shows the pocket; `act1_shore` forces the string and the defensive option on one slow goblin; a prompt at the first availability of each verb; Escape opens a pause menu with a controls page; novice pilot dies at most once in the chase | not started |
| P7 | **CORRIDORS-01** the rooms that are over in under 25 s | each kept room tests one idea twice | each kept combat room is 45 to 120 s for the novice pilot; troglodytes show an attack before they die | waiting (owner decision 3) |
| P8 | **ROOM-PASS-01** every kept room through the whole feel check | the floor holds from start to end | each room, in run order, until every line is "yes" (`act1_guild` and `boiler` included): this is what turns rooms `agent-passed`; enemies brought to their class row (convention section 3) as their rooms pass | not started |

## Now: art lane

| # | Work order | For the player | Owns, and what must be looked at | State |
| --- | --- | --- | --- | --- |
| A0 | **ROOM-SHOTS-01** in-game capture tool and the "before" floor contact sheet | reviews look at the game | `scripts/room_shots.py`, its test, the sheet in `docs/evidence/audit-2026-12-15/art/` | done 2026-12-15 |
| A1 | **ART-METHOD-01** the drawing method bake-off | the sprites get the mass and character of their concepts | Carl's idle key and one goblin key by each method: (a) the current code rig, (b) drawn by eye in a direct edit, render, look loop on the frame grid, (c) reduced from the approved concept crop to the target height and palette, then cleaned by hand (source file, SHA-256 and reduction steps recorded in provenance). Shown in the scene at 1x and 4x next to the concept, with the effort each took; scored blind by the art review; the best-scored method is used until the owner picks (decision 2); its loop becomes a committed tool | in progress |
| A2 | **TARGET-FRAME-01** one finished frame, in engine: `hazards` as the Dry Baths | one screen that looks like the game should | captured from the binary with Carl, Donut, a slime, a goblin and the HUD; one or two motivated lights; S1 to S5 (squint image attached; the green slimes must read against the wall behind them); from the existing mock-up, or from the owner's concept image if slot R07 of #375 is filled by then; owner checkpoint 1 | not started |
| A3 | **VALUE-PASS-01** actors over background, floor-wide | you can find Carl and the enemies at a glance | fewer torches, a darker and less saturated upper wall and arch windows, a lift or rim on enemy sprites, a position tint on actors; S1 by the squint image in the main fight view of all 20 rooms, checked by eye room by room (a tint on Carl alone does not pass); before and after floor contact sheets. This re-opens the owner-approved ENV-01 torch spacing and the lighting balance of the ADR-0007 look-dev frame: the owner sees it on the TARGET-FRAME-01 frame first | not started |
| A4 | **HIT-READ-01** hits land | a punch looks and sounds like a punch | the feel-check line "every hit has a contact effect, a reaction and a sound hook"; S13, S14, CC-F1 to CC-F3: contact sparks for punch, kick and enemy hits, a recoil frame per common enemy, a hurt pose and sound hook for the heroes, a pixel-language danger ring, living and dead rats differ; the hit read passes in strips from three rooms | not started |
| A5 | **CARL-PRESENCE-01** Carl looks like Carl | the hero is the first figure you find | idle and run keys redrawn toward the concept with the A1 method, then the melee keys with the torso moving (S7 to S10); concept side-by-side at 1x and 4x; owner checkpoint 3 on the idle key (decision 2) | waiting (A1) |
| A6 | **ENV-ROOMS-02**, one zone at a time | every room is a place you can name | the existing [work order](../07-agents/env-rooms-02-workorder.md) re-sequenced: a zone goes target frame, first room, owner checkpoint, then its other rooms; each room passes S1 to S6 on in-engine stills and a strip, not on one final contact sheet; the validator baseline shrinks as a side effect, it is not the goal; a room's reference is the owner's concept image where #375 has one, else the atlas concept and the location guide | not started |
| A7 | **SETPIECE-LIGHT-01** the restaurant and the arena get their concept light | the set pieces look like their jokes | a clean white, red and yellow restaurant that is the brightest room on the floor; show light in the arena; concept side-by-side (the gym is done with P5) | not started |
| A8 | **ANIM-LIFE-01** common enemies move | goblins and llamas have weight and character | goblin idle and walk with upper-body motion and a chunkier silhouette toward the concept; llama shag and head; secondary motion on held boss tells and the missing in-betweens (S9 to S12); motion read from in-game strips | not started |

## State of the rooms

State is `built` for all twenty: nothing has passed the feel check and nothing is accepted. "Human" is the owner's first run of 2026-12-04 (first clear, deaths). Art is `built` everywhere; the note says what the art audit saw.

| # | Room | Human, first clear | Reading | Art note | Next |
| ---: | --- | --- | --- | --- | --- |
| 1 | `act1_chase` | 198 s, 10 deaths | wall: instant kills, nothing taught | generic arcade | P6 |
| 2 | `act1_shore` | 55 s, 0 | in band | generic; a beam crosses the lane | P2, P6 |
| 3 | `act1_guild` | 10 s | quiet | works (hearth) | P8 |
| 4 | `corral` | 32 s, 0 | short | generic | P2 |
| 5 | `rest_refuge` | 27 s | quiet | far from its concept (dim blue, not a bright restaurant) | A7 |
| 6 | `warren` | 68 s, 1 (148 s, 4 on the second run) | in band, then a wall | generic, no burrows; rats unreadable | A4, A6 |
| 7 | `hoarder` | 335 s, 12 | wall: won by Donut at range | generic | P4, P5 |
| 8 | `boiler` | 47 s, 0 (launched 7 times) | in band | works | P8, owner question |
| 9 | `dozer` | 79 s over three launches, 2 deaths (first launch 13 s) | instant kills in a short room | machine works; floating pipes | P6, A6 |
| 10 | `yard` | 39 s, 0 | short | no scrap in the Scrap Yard | A6 |
| 11 | `hazards` | 49 s, 2 | in band | bare brick; best mock-up exists | A2 |
| 12 | `ring_court` | 26 s, 0 | short, untouched | generic | P7 |
| 13 | `ring_split` | 11 s, 0 | corridor | cavities with no depth | P7 (cut candidate) |
| 14 | `rest_camp` | 11 s | quiet, rests from nothing | generic | P7 (cut candidate) |
| 15 | `trog_run` | 24 s, 0 | corridor: enemies died before attacking | generic | P7 |
| 16 | `trog_strength` | 15 s, 0 | corridor | generic | P7 (cut candidate) |
| 17 | `juicer` | 235 s, 10 | wall: different ruleset, won by Donut | partly a gym; no sign, no magenta | P3, P5 |
| 18 | `rest_aftermath` | 13 s | quiet | generic | P7 (cut candidate) |
| 19 | `mastery` | 28 s, 0 | short for an exam | generic; a beam crosses the lane | P7 |
| 20 | `bos` | never reached by a human | unknown | Carl disappears beside the boss; no show light | P3, A3, A7 |

## Later

Not started before the lanes above are done, unless a "Now" row names it. A new idea becomes a row here, not a work order.

- **FLOOR-CUT-01** (owner decision 3): the cut itself, moving the late grants (Heavy Fist, the blink) to where at least three rooms reward them, and the ADR-0012 amendment for any reward system switched off.
- **COMPANION-SPACING-01:** the partner keeps a body-width offset and the played hero sorts on top (S6); named by P4.
- **Measures:** a per-actor mask export for an exact value report, and a tell-contrast measure for CC-E5; until they exist both are judged by eye.
- **PLAYTRACE-RENDER-01 R2 to R4:** the replay viewer for recorded sessions, so a reviewer can watch the owner's actual play.
- **HUD fixture debt** (HUD-DEBT-01 to 07, [history](backlog-history.md)), and a lighter HUD (three panels and a permanent title banner take the top 15 % of the frame).
- **Owner lore reviews still open:** the sponsor and Counterweight drafts, and the zone names and "before the dungeon" lines of the [location guide](../02-art/floor-01-location-guide.md) (A6 draws rooms from those names; canon is the owner's).
- **Owner tasks never run:** a real two-pad session, real-hardware frame time, a 1280x800 handheld check.

## Paused

Breadth that waits until Floor 1 is accepted ([depth before breadth](../07-agents/playability-process.md#8-depth-before-breadth)): the rewards follow-ups (EXT-1B, the sponsor cue, the Counterweight headline), new audio hooks, Floors 2 and 3, Mongo, any new enemy, room, verb or meta-system. The individual rows are in the [history](backlog-history.md).
