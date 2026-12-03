# EXT-1B part 1 evidence: the COMPANION 01E report (the never against factual comparison)

Status: merged; **D-KILL owner decision pending**. Nothing here is accepted game feel: these are scripted-policy baselines on six small goblin layouts, not human skill, difficulty or fun. The execution spec is [f01-extras-workorder.md](../../07-agents/f01-extras-workorder.md) section 3.2 and EXT-Q45 to EXT-Q47 (design by Claude Opus; executed by Claude Sonnet); the harness is the EXT-1A `party_solo` env ([evidence](../ext-1a/README.md)).

## Files

| File | What it shows |
| --- | --- |
| [`D-KILL-REPORT.md`](D-KILL-REPORT.md) | The owner's report: what `never` and `factual` each change, in plain numbers, the mechanical recommendation and what the rule cannot see. Read this first. |
| `companion_01e.txt` | The full report of the 3456-episode grid of EXT-Q07 (6 arms x 2 seats x 6 layouts x 3 policies x 16 seeds, all `cf02_rules` on): the arm table per arm and seat, pooled and by policy, the D-KILL criteria with every value and bound for the decision reading and two informational readings, the `empty_press` check (EXT-Q10) and the attribution invariants. |
| `companion_01e.json`, `companion_01e_arms.csv` | The same numbers, machine-readable (`companion-01e-report/1`) and as one CSV row per arm, seat and policy. |
| `companion_01e_timing.txt` | CPU profile of the companion layer (mean, p99 and max microseconds per active tick, per arm). Wall clock of one run on a loaded machine: **not reproducible**, no gate. |
| `throughput.txt` | `autoplay benchmark --mode party_solo` in release, 100 episodes x 15 repeats, seats Carl and Donut with `cf02_rules` on (the EXT-Q44 setting), with both EXT-Q44 gates printed per arm. Machine-specific. |
| `SHA256SUMS` | Checksums of every file in this directory. |

## Reproduce

`bash scripts/make_ext1b_evidence.sh` (needs `cargo build --locked --release --bin autoplay`; headless, no window and no sound). It runs `autoplay companion-report` twice and refuses to continue unless `companion_01e.txt`, `.json` and `_arms.csv` are byte-identical between the two runs. `autoplay companion-report --quick --out DIR` is the 4-seed variant for the local check list (about 2 seconds).

## Honest notes

- The decision reading reads the **Carl seat** (EXT-Q45): section 3.2 says "pools both seats" and the batch-21 note says Carl in the seat. The both-seat pooled reading is printed beside it as informational and recommends the same.
- The simulation has no RNG; `approach_and_attack` and `reactive_survivor` repeat one trajectory per layout, so the 16 seeds add nothing for them. The report prints the distinct-trajectory counts.
- The CPU timing wraps `CombatState::companion_inputs` (the director step plus the nav, regroup and autonomy layers that feed it), because the bare director step has no seam (EXT-Q47). An occasional 0.2 ms maximum is scheduler noise on a shared machine.
- The EXT-Q44 raw-ratio gate is tight for the cheapest arm: `follow_and_jump_bot` with seat Donut measured 0.67 to 0.73 over four 15-repeat runs on a loaded machine, and one noisy 5-repeat run read 0.51. Raw sim and env are timed in separate passes, so a busy machine moves the ratio; use `--repeat 15`.
- No GIF is part of this stage: a statistics report has no scene to film, and the window cannot render `cf02_rules` on (EXT-Q42).
