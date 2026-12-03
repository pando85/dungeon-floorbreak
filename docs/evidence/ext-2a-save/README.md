# EXT-2a evidence: CAMPAIGN-SAVE-01 core (ADR-0013)

Status: merged status is recorded in the PR; ADR-0013 is proposed and adopted by the orchestrator; owner game-feel review pending (the resume flow).

Regenerate with `scripts/make_ext2a_evidence.sh` (headless and silent: Xvfb, audio off, `--no-save`, a temporary save directory; nothing touches the owner's data directory).

| File | What it shows |
| --- | --- |
| `continue_parity.txt` | `continue_parity`: for each of the 20 listed rooms, the state hash after the smoke's 600 scripted ticks is identical (and so is the whole room report) when the room is launched by `relaunch_argv` and by `--continue` from a save written at that boundary. The last line is the count (`20/20 agree`). |
| `live_style_continue.txt` | A live-style save sequence through the binary's own save functions (the first write of a new run, a later write of the same run, a second new run that moves the slot to the single `slot0.prev.json` backup), then `floor01_scene --scene f01_late --f01-run --continue --save-dir <temporary directory>` in a real window under Xvfb. Paths are never printed. A live window run cannot clear a room by itself in a script (a scripted run never writes a save, by design), so the saves are written by the same pure functions the live run calls at its save points. |
| `SHA256SUMS` | Checksums of the files above. |

The committed example saves are not copied here: they are `assets/data/gameplay/campaign_save_fixtures/v1_room_entry.json`, `v1_floor_complete.json` and `v1_unknown_rewards_version.json` (the unit test `the_committed_example_saves_are_current` pins their exact text).

Not shown here, covered by tests: refusal of a newer, damaged or unresolvable slot (`tests/campaign_save_cli.rs`), the floor transition property test (`rwd_stage_to_floor_reset`), scripted runs leaving the default save directory empty, and `FLOORBREAK_SAVE=off` plus `--no-save` in every script (`tests/test_scripts_no_save.py`).
