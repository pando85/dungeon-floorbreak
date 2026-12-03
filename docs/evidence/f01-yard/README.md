# ENEMY-2 evidence: the yard (Goblin Bomb Bard, Goblin Copper Chopper)

Status: merged, game-feel review pending; owner art review pending (Chopper crash VFX). Nothing here is accepted game feel or accepted art:
the frames are prototype presenter art at native scale, and the owner judges the room in play. Spec:
[floor-01-remaining-enemies.md](../../01-design/floor-01-remaining-enemies.md) (design and keys by Claude Opus, ENEMY-D; executed by Claude Sonnet).
The implementation notes are in [floor01-scene.md](../../03-tech/floor01-scene.md#the-yard-enemy-2).

## Files

| File | What it shows |
| --- | --- |
| `bard.gif` | The Goblin Bomb Bard at 1x (640x360, ticks 250 to 406, 4 ticks per frame, pilot `carl`, `--cf02-seed 5`): the 40-tick tell (frames 7 and 8), the throw (9 and 10) on attack tick 46, the VFX-01 bomb in flight and on the floor, Carl's push kick sending it back (the bomb is then his), and its burst 90 ticks after the throw that fells the Bard (an `Explosion` credited to Carl). |
| `chopper.gif` | The Goblin Copper Chopper at 1x (ticks 610 to 774, 4 ticks per frame, same run): the 48-tick engine tell, the charge with its exhaust puffs and wheel dust, Carl's jump over the ram (the follow-and-jump companion is run over: a game-feel note), the crash into the scrap stack (crash burst, the stack breaking) and the wreck smoke. |
| `scene_yard_640x360.png` | A 640x360 still of the room at tick 330: the goblins, the bomb in the air over Carl and the Bard behind the line. |
| `chop_crash_vfx_contact_sheet_x4.png` | The five crash frames and the ten small cells (exhaust puff, wheel dust, wreck smoke) at 4x. Frame 2 is the ENEMY-D key unchanged; the owner reviews this art. |
| `capture_lines.txt` | One line per clip and still: the window hash, the headless hash of the same last tick (`hash_match=yes`: the art is presentation only) and `passes_byte_identical=yes` (every capture was taken twice and the two outputs compared). |
| `enemy_eval_report.txt` | `cargo run --bin enemy_eval -- --room yard` output: the yard gate rows YE-1 to YE-12 (`ENEMY_EVAL 11/12`, YE-2 is the reported miss, ENEMY-Q33). |
| `run_smoke.txt` | `scripts/f01_run_smoke.sh` on this head: one `RUN_SMOKE n/20` line per room of the 20-room run, the yard as room 10 (`RUN_SMOKE 20/20 ... status=ok`). |
| `SHA256SUMS` | Checksums of every file in this directory. |

Regenerate the clips with `bash scripts/make_f01_yard_evidence.sh` (needs the debug `floor01_scene`, `bash scripts/export_assets.sh`, `xvfb-run`, ImageMagick and Pillow;
every window runs under xvfb with no audio). The crash sheet is `python3 scripts/author_enemy2_vfx.py evidence`.

## Honest notes

- `ENEMY_EVAL 11/12`. YE-2 (`donut_mobile` clears in [1000, 3200]) measures 800: the bot clears faster than the row's floor. It is reported, not tuned around (ENEMY-Q33; the proposed floor is 700, the duo's).
- The Chopper's crash, smoke and dust frames are executed from the ENEMY-D key by rule (route C); the key is frame 2 unchanged. No independent art review has run yet.
- ENEMY-Q12 is recorded only: the Bard's goggles and the pack bomb still read weakly at 1x; key 0 is untouched.
- The clips are short selections of a scripted run, not a full playthrough. The run order is now 20 rooms and `scripts/f01_run_smoke.sh` prints `RUN_SMOKE 20/20 ... status=ok`.
- Nothing is marked accepted: game feel (the Bard's bomb cadence and kick window, the Chopper's tell and jump window, the crash) and the VFX art await the owner.
