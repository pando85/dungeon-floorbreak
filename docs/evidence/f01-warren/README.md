# ENEMY-1 evidence: the warren (Rat, Scatterer, Brood Guardian, egg clutch)

Status: merged, game-feel review pending; owner art review pending (egg clutch). Nothing here is accepted game feel or accepted art:
the frames are prototype presenter art at native scale, and the owner judges the room in play. Spec:
[floor-01-remaining-enemies.md](../../01-design/floor-01-remaining-enemies.md) (design and keys by Claude Opus, ENEMY-D; executed by Claude Sonnet).
The implementation notes are in [floor01-scene.md](../../03-tech/floor01-scene.md#the-warren-enemy-1).

## Files

| File | What it shows |
| --- | --- |
| `rat-bite.gif` | The first Rat at 1x (640x360, ticks 150 to 249, 3 ticks per frame): it has woken (the bait pilot holds still), the tell (head down), the lunge that bites Carl (his health bar drops by one), the stomp that defeats it. |
| `scatterer-bite.gif` | The Scatterer's bite at 1x (ticks 630 to 726, pilot `bite`): its tell, the bite on an idle Carl (no bot; his health bar drops) and the stomp that defeats it. |
| `scatterer-scatter.gif` | The Scatterer at 1x (ticks 630 to 753, pilot `bait`): its tell, the defeat by Carl's stomp, the second Scatterer scattering and then regrouping (the defeat-contagion rule). |
| `guard-armor.gif` | The Brood Guardian at 1x (ticks 725 to 995, 6 ticks per frame, pilot `bait`): the tell, Carl backing off from the armored strike window and jabbing the tell, the defeat. |
| `guard-wall-impact.gif` | The Guardian's wall impact at 1x (ticks 4 to 50, pilot `wall`): the F-W7 geometry (the Guardian at rest 17 px from the left bank, a Scatterer near the wall, Carl 61 px from it), one push kick slams it into the bank for the kick's and the impact's damage and the near Scatterer scatters. This is the fixture setup, not a played route. |
| `clutch-spawn.gif` | The egg clutch spawning at 1x (ticks 812 to 862, pilot `bait`): the spawn twitch and the split-open top, and the Scatterer that climbs out (spawn frames 2 and 3). |
| `clutch-break.gif` | The egg clutch breaking at 1x (ticks 1085 to 1135, pilot `bait`): the last hit and the break (frames 5 and 6), then the broken remnant. |
| `scene_warren_640x360.png` | A 640x360 still of the room at tick 140: the grate, the three woken rats coming down the corridor, Carl and Donut. |
| `egg_clutch_contact_sheet_x4.png` | The eight egg clutch frames (idle, the spawn pulse, the damaged states, the break and the broken remnant) at 4x on white. The owner reviews this art. |
| `capture_lines.txt` | One line per clip and still: the window hash, the headless hash of the same last tick (`hash_match=yes`: the art is presentation only) and `passes_byte_identical=yes` (every capture was taken twice and the two outputs compared). |
| `enemy_eval_report.txt` | `cargo run --bin enemy_eval` output: the warren gate rows WE-1 to WE-11 (`ENEMY_EVAL 11/11`). |
| `run_smoke.txt` | `scripts/f01_run_smoke.sh` on this head: one `RUN_SMOKE n/19` line per room of the 19-room run, the warren as room 6 (`RUN_SMOKE 19/19 ... status=ok`). |
| `SHA256SUMS` | Checksums of every file in this directory. |

Regenerate the clips with `bash scripts/make_f01_warren_evidence.sh` (needs the debug `floor01_scene`, `bash scripts/export_assets.sh`, `xvfb-run`,
ImageMagick and Pillow). The clips use three evidence pilots: `--warren-pilot bait` (`swarm_fixtures::Pilot::Bait`: Carl lets the first rat bite him once, then plays the room as `carl_direct` does) and `--warren-pilot bite` (`Pilot::Bite`: as `bait`, but Carl also stands idle, no bot, until one Scatterer bite lands). and `--warren-pilot wall` (`Pilot::Wall`: the F-W7 setup of `wall_setup`, then one push kick). `--warren-pilot carl` and `donut` play the room without them.

## Honest notes

- `ENEMY_EVAL 11/11`. The first run was 9/11: WE-4 and WE-9 failed because a hero who only walked right stopped at the grate beyond the rats' leash and nothing reached him (ENEMY-Q27). The orchestrator's answer, ENEMY-AD-CORRIDOR, anchors the rats' leash to the corridor (sidecar data); the negative controls are untouched and now take hits without stalling.
- `carl_direct` could not answer a Scatterer bite: it held the stomp press through the hurt stun, so the stomp never had a fresh edge (ENEMY-Q31, a one-line fix in the bot, spec section 14.3).
- The clips are short selections of a scripted run, not a full playthrough. The run order is now 19 rooms and `scripts/f01_run_smoke.sh` prints
  `RUN_SMOKE 19/19 ... status=ok`.
- Nothing is marked accepted: game feel (the rat's cadence, the Scatterer's contagion, the Guardian's armor window, the clutch cap of 4 woken enemies) and the egg-clutch art
  await the owner.
