# Test strategy — reproducible AI-only development

## Hierarchy

1. **Unit:** materials, damage, inventory, cooldowns, actions, movement math, reachability.
2. **Deterministic integration:** fixture level + seed + timestamped normalized input commands -> state/grid hashes + events.
3. **Headless simulation:** run fixed ticks without window/audio; assert no panic, no softlock and bounded resource counts.
4. **Rendered visual:** same seed/camera/test scene -> screenshot, atlas-contact-sheet and reference comparison. Note that pixel diffs need tolerances and review; strict GPU bit-for-bit reproducibility is not assumed.
5. **Human feel:** gamepad on Linux/Steam Deck, movement, coop camera, readability, humor; cannot be replaced by unit tests.

## Scenario format

See `examples/scenario.example.json` for proposed fields. Every gameplay PR affecting a mechanic should include a new fixture or update an existing one. The scenario runner is **not implemented yet**. Agents must not claim it exists.

## Determinism contract

Fixed `tick_rate_hz`, explicit RNG seed, stable iteration of damage events, no particle-generated gameplay damage, no wall-clock decisions. Record game version, content version, scenario ID, state hashes, and failed assertions. Use event IDs to deduplicate repeated explosion triggers.

## Performance methodology

Measure on development Linux and a Steam Deck-class machine (device name and build profile in report); capture mean, p95/p99 frame time, spikes during terrain rebuild, memory and number of colliders. Frame-rate target 60, not evidence. Always compare the previous known-good build using the same fixture/map/seed.

The floor 01 scene has a tick-locked probe (`floor01_scene --fixture <name> --perf-from-tick <tick> --perf-frames <n>`, driven by `scripts/measure_death_e1.py`) that prints GPU pass time, CPU time of the fixture tick, resident memory and entity counts, so a run covers the same ticks whatever the frame time. Under Xvfb the wall-clock frame interval is bound by the virtual display and only shows missed frames; see [DEATH-E1](../evidence/death-e/README.md) for what it does and does not show.

## Visual CI

Run CLI export, asset contracts, spritesheet contact sheets, optional xvfb/virtual-display gameplay capture and screenshot analysis. Upload CI artifacts for PR review. If no renderer available in CI, run headless tests and mark the render job skipped with an explicit reason. Human review is required for any player-visible quality-of-feel change.

## Acceptance and evidence template

```text
Work order: WORK-###
Commit / branch:
Platform / GPU / resolution:
Tool versions:
Commands run:
Unit/integration results:
Replay seed / fixture:
Visual evidence path or URL:
Performance deltas (if relevant):
Known issues:
Human playtest requested? yes/no
```

## Room layout validator (ENVR-01)

`cargo test --lib room_layout_rules` composes the 20 rooms of the Floor 1 run the way the game does and checks the twelve layout rules of the [location guide](../02-art/floor-01-location-guide.md) (section 4) against `docs/evidence/envr-01/baseline_violations.txt`: it fails on a new violation and on a baseline line that no longer happens, so the baseline only shrinks (a re-layout slice regenerates it with `ENVR_UPDATE_BASELINE=1`). Each rule has a planted-violation unit test in `src/env_layout_tests.rs`. The pixel half of LR-7 is `scripts/check_room_apertures.py` (tests: `tests/test_art_envr01_apertures.py`), run over the composed layouts the Rust test dumps with `ENVR_DUMP_DIR=<dir>`; `bash scripts/check_room_layout.sh` runs both. Presentation only: no hash, golden or recording depends on it.

## Minimum checks before any code merges

`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, asset validation, map/scenario validation, generated artifact preview. Until game crates exist, repository CI intentionally runs **documentation-only validation**.

## Campaign save tests (CAMPAIGN-SAVE-01, ADR-0013)

A campaign save is a transport for the relaunch carries, never a simulation input, so its tests are about transport and isolation:

- `cargo test --lib campaign_save` covers the schema, the committed v1 examples (`assets/data/gameplay/campaign_save_fixtures/`), refusal of newer versions, damaged files, atomic writes and the one backup, the floor transition property test (`rwd_stage_to_floor_reset`) and a save file free of paths, user names and host names. Every test uses a private temporary directory.
- `cargo test --test campaign_save_cli` runs the real binary: `continue_parity` (every listed room reaches the same state hash and report by relaunch and by `--continue` through a slot file), that scripted runs leave the default directory empty, and the refusal paths of `--continue`. The data home is redirected to a scratch directory and `FLOORBREAK_SAVE` is removed from the child's environment, so only the program's own rules protect it.
- `cargo test --bin floor01_scene save_never_written_by_scripted_runs` asserts that only a plain live `--f01-run` can write.
- `python3 -m unittest tests/test_scripts_no_save.py` asserts that every script that launches the game exports `FLOORBREAK_SAVE=off` and passes `--no-save`.

Never point a test or an evidence run at `$XDG_DATA_HOME` or `$HOME/.local/share`; use a temporary `--save-dir`.
