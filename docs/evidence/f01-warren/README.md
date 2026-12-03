# ENEMY-1 evidence: the warren (Rat, Scatterer, Brood Guardian, egg clutch)

Status: merged, game-feel review pending; owner art review pending (egg clutch). Nothing here is accepted game feel or accepted art:
the frames are prototype presenter art at native scale, and the owner judges the room in play. Spec:
[floor-01-remaining-enemies.md](../../01-design/floor-01-remaining-enemies.md) (design and keys by Claude Opus, ENEMY-D; executed by Claude Sonnet;
independent review by Claude Opus). The implementation notes are in [floor01-scene.md](../../03-tech/floor01-scene.md#the-warren-enemy-1).

## Files

| File | What it shows |
| --- | --- |
| `rat-bite.gif` | The first Rat at 1x (640x360, ticks 150 to 249, 3 ticks per frame): it has woken (the bait pilot holds still), the tell (head down), the lunge that bites Carl (his health bar drops by one), the stomp that defeats it. |
| `scatterer-scatter.gif` | The Scatterer at 1x (ticks 640 to 763): its tell, the defeat by Carl's stomp, the second Scatterer scattering and then regrouping (the defeat-contagion rule). Its bite is shown by the fixtures F-W6 and the swarmer unit tests, not by this clip. |
| `guard-armor.gif` | The Brood Guardian at 1x (ticks 740 to 1010, 6 ticks per frame): the tell, Carl backing off from the armored strike window and jabbing the tell, the defeat. |
| `scene_warren_640x360.png` | A 640x360 still of the room at tick 140: the grate, the three woken rats coming down the corridor, Carl and Donut. |
| `egg_clutch_contact_sheet_x4.png` | The eight egg clutch frames (idle, the spawn pulse, the damaged states, the break and the broken remnant) at 4x on white. The owner reviews this art. |
| `capture_lines.txt` | One line per clip and still: the window hash, the headless hash of the same last tick (`hash_match=yes`: the art is presentation only) and `passes_byte_identical=yes` (every capture was taken twice and the two outputs compared). |
| `enemy_eval_report.txt` | `cargo run --bin enemy_eval` output: the warren gate rows WE-1 to WE-11 (`ENEMY_EVAL 9/11`, see below). |
| `run_smoke.txt` | `scripts/f01_run_smoke.sh` on this head: one `RUN_SMOKE n/19` line per room of the 19-room run, the warren as room 6 (`RUN_SMOKE 19/19 ... status=ok`). |
| `SHA256SUMS` | Checksums of every file in this directory. |

Regenerate the clips with `bash scripts/make_f01_warren_evidence.sh` (needs the debug `floor01_scene`, `bash scripts/export_assets.sh`, `xvfb-run`,
ImageMagick and Pillow). The clips use the evidence pilot `--warren-pilot bait` (`swarm_fixtures::Pilot::Bait`): Carl lets the first rat bite him once
(the only thing it adds to `carl_direct`) and then plays the room as `carl_direct` does. `--warren-pilot carl` and `donut` play the room without it.

## Honest notes

- `ENEMY_EVAL 9/11`: WE-4 (no softlock) and WE-9 (no interaction takes a hit) fail on the spec as written. A hero who only walks right stops at the grate
  (x 1152), 192 px beyond the farthest rat's leash (960), so nothing reaches him and the room stalls. This is the finding ENEMY-Q27 (spec section 14.3), not
  tuned around; the proposed fix (anchor the rats' leash to the corridor) is a design decision for the orchestrator.
- The clips are short selections of a scripted run, not a full playthrough. The run order is now 19 rooms and `scripts/f01_run_smoke.sh` prints
  `RUN_SMOKE 19/19 ... status=ok`.
- Nothing is marked accepted: game feel (the rat's cadence, the Scatterer's contagion, the Guardian's armor window, the clutch cap of 4 woken enemies) and the egg-clutch art
  await the owner.
