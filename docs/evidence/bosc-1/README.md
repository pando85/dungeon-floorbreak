# BOSC-1 evidence

Evidence for [the BOS-C arena spec](../../01-design/floor-01-bos-c-arena.md): the Ball of Swine's wide arena (room 20, `--scene f01_late --f01-room bos`). Everything here is **game-feel review pending**; nothing is accepted.

All renders are real Bevy window frames under a private virtual display (`xvfb-run`, no audio; the script unsets `DISPLAY` and `WAYLAND_DISPLAY` and never touches a real display). Regenerate with `bash scripts/make_bosc1_evidence.sh` (needs the debug `floor01_scene`, `bash scripts/export_assets.sh`, xvfb, flock, ffmpeg).

## GIFs

| GIF | Pilot | Scene ticks | What is in frame |
| --- | --- | --- | --- |
| `gate_hit_{640,960}.gif` | `bos_gate` (`gate_timed`: Carl and the follower bot start in the right alcove, Carl times the floor lever) | 620..737 | the lever pulled on tick 636 as the Ball tells a roll across the gate, the 42-tick shake and dust, the panel coming down, the swept hit on tick 686 (the Ball loses 3 HP and stops in the gate stun, the gate reverses the same tick) |
| `support_{640,960}.gif` | `bos_weight` (two kicks on the outer support from the left alcove) | 460..522 | the second kick, the support breaking and toppling into the niche, the chain weight falling on the stunned Ball (`support_state broken` on tick 473, `rack_landed crushed=1` on tick 509) |
| `e0_{640,960}.gif` | `bos` | 20..137 | the gate closes on tick 36, E0 runs 90 ticks with the Ball dormant and the heroes unable to act; the camera pans to the Ball, holds and pans back |
| `e6_{640,960}.gif` | `bos` | 1950..2184 | the last hit on tick 1971, the heap, the hero wall gone, the stairwell landing shown, the heroes walking to it |

`_640` is the 640 px rest width (`--scale 2`, a 1280x720 output: the automatic camera rests at 640 there); `_960` is the 960 px rest width (`--scale 3`, 1920x1080: the whole arena in view). At 960 the edge arrow never shows; at 640 it shows only when the presentation view has drifted from the Ball.

## Hash equality (`capture_lines.txt`)

One `BOSC1_GIF` line per GIF: each is captured **twice** (two full window passes; the frame PNGs are byte-identical, `passes_byte_identical=yes`) and the window's final `COMBAT_STATE` hash equals the headless run's of the same tick (`window_hash` = `headless_hash`, `hash_match=yes`, 8 of 8). The gate, the support, the intro pan, the stairwell and the edge arrow are presentation only: the Auto camera and the presenter read the sim and never feed it.

## Other files

| File | Content |
| --- | --- |
| `bos_eval/report.txt`, `summary.json` | the `bos_eval` run on this head (policy_version 2): **every row passes**, G-0..G-16, and the process exits 0; the measured values of G-8..G-16 are on the lines under each row |
| `bos_eval_q11/` | the same with BOS-Q11 on |
| `bos_eval_stdout.txt` | the console output of the first run |
| `pins_diff.txt` | the byte-identical pins: the diff against `origin/main` of `brute_boss_f01.json`, `story_unlock.rs` (`TABLE_HASH`), `f01_late.rs` (`MANIFEST_HASH`, `SCOPED_PIN_KEYS`), the manifest and the Juicer's arena is empty |
| `SHA256SUMS` | the checksums of every file here |

## BOSC-1 results by spec section

- **F19w, F21..F25, F27..F31, F36..F38** are boss-level, tick-exact tests in `src/boss/wide.rs` (F22 hits on tick 63 = trigger + 62, movement tick 20, pivot 559.33; F31 tells on tick 21 at pivot 580; F37 tells at 580 (380 mirrored), run 388; F38 walk-out 470 to 400); **F1 (wide half), F20, F26 (as G-14), F32..F35** are rig-level in `src/ball_fixtures/wide.rs` (F34 is F13 on the stairwell landing at 928..960).
- **G-8** (`no_gate`): defeated 1950 ticks after the gate closed (band 1800..7200), 5 rolls, the longest travel 412 (limit 504), every tell with the body in the 640 frame, `unseen_incidents` 0.
- **G-14** (`bypass`): Donut 24 and 23 ticks, Carl 26 and 26 per 80 px crossing (limits 25 and 27).
- **G-9, G-11, G-15, G-16** pass (G-15 is report only).
- **G-10** (`gate_timed`): defeated 2218 ticks after the gate closed, 3 gate hits, credit Carl 12 (the lever lands on the tell of a crossing roll); **G-12** (`duo_coop`): defeated at 2478, 3 latch hits (each trigger 10 ticks into the tell), credit Carl 6 and Donut 9, support broken; **G-13** (`donut_mobile`): defeated at 2401, 4 latch hits, Donut's credit 12. No row is `UNMET`: the device rows pass like the others (BOSC-Q23 is resolved by the pilots and the follower bot's keep-clear rule, see the spec).

## Changed pins (legitimate)

- the `bos` room replay (the PLAYTRACE round trip of `playtrace::tests_f01_late`) is recorded in the test, not a committed number; it replays identically on the wide room;
- `bos_eval` logs: `policy_version` 2, G-0 clears at tick 2099 (the committed BOS-A report says 2083 on the 640 room), the right-alcove columns of G-2, G-3 and G-7 move by +320;
- the Ball's fixture hashes (the wide room's geometry) and the Ball sim hash; `--room-pilot bos` ends at hash `383fab9703ce5c7e` at tick 3000 and the run smoke prints the room's hash (both computed, not pinned);
- the BOS-A staging (F4..F10, F8b, F17, F19) is unchanged: it runs on `ball_bos_a()` (no new block, the 640 arena values) on the 640 room.
