# EXT-1B evidence: part 1, the COMPANION 01E report (the never against factual comparison), and part 2, the REW-09B AI-synergy rows

Status (part 1): merged; **D-KILL owner decision pending**. Part 2 is the last section of this file. Nothing here is accepted game feel: these are scripted-policy baselines on six small goblin layouts, not human skill, difficulty or fun. The execution spec is [f01-extras-workorder.md](../../07-agents/f01-extras-workorder.md) section 3.2 and EXT-Q45 to EXT-Q47 (design by Claude Opus; executed by Claude Sonnet); the harness is the EXT-1A `party_solo` env ([evidence](../ext-1a/README.md)).

## Files

| File | What it shows |
| --- | --- |
| [`D-KILL-REPORT.md`](D-KILL-REPORT.md) | The owner's report: what `never` and `factual` each change, in plain numbers, the mechanical recommendation and what the rule cannot see. Read this first. |
| `companion_01e.txt` | The full report of the 3456-episode grid of EXT-Q07 (6 arms x 2 seats x 6 layouts x 3 policies x 16 seeds, all `cf02_rules` on): the arm table per arm and seat, pooled and by policy, the D-KILL criteria with every value and bound for the decision reading and two informational readings, the `empty_press` check (EXT-Q10) and the attribution invariants. |
| `companion_01e.json`, `companion_01e_arms.csv` | The same numbers, machine-readable (`companion-01e-report/1`) and as one CSV row per arm, seat and policy. |
| `companion_01e_timing.txt` | CPU profile of the companion layer (mean, p99 and max microseconds per active tick, per arm). Wall clock of one run on a loaded machine: **not reproducible**, no gate. |
| `throughput.txt` | `autoplay benchmark --mode party_solo` in release, 100 episodes x 15 repeats, seats Carl and Donut with `cf02_rules` on (the EXT-Q44 setting), with both EXT-Q44 gates printed per arm. Machine-specific. |
| `rewards_ai_synergy_report.txt`, `rewards_ai_synergy_report.json` | Part 2: the rewards report with the new `ai_synergy` section (hard gates, targets, the REW-09A solo baseline, every cell). |
| `rewards_ai_synergy_timing.txt`, `throughput_rewards_on.txt` | Part 2: the grid's wall clock (not reproducible) and the EXT-Q44 throughput gates with the rewards on (machine-specific). |
| `SHA256SUMS` | Checksums of every file in this directory. |

## Reproduce

`bash scripts/make_ext1b_evidence.sh` (needs `cargo build --locked --release --bin autoplay`; headless, no window and no sound). It runs `autoplay companion-report` twice and refuses to continue unless `companion_01e.txt`, `.json` and `_arms.csv` are byte-identical between the two runs. `autoplay companion-report --quick --out DIR` is the 4-seed variant for the local check list (about 2 seconds).

## Honest notes

- The decision reading reads the **Carl seat** (EXT-Q45): section 3.2 says "pools both seats" and the batch-21 note says Carl in the seat. The both-seat pooled reading is printed beside it as informational and recommends the same.
- The simulation has no RNG; `approach_and_attack` and `reactive_survivor` repeat one trajectory per layout, so the 16 seeds add nothing for them. The report prints the distinct-trajectory counts.
- The CPU timing wraps `CombatState::companion_inputs` (the director step plus the nav, regroup and autonomy layers that feed it), because the bare director step has no seam (EXT-Q47). An occasional 0.2 ms maximum is scheduler noise on a shared machine.
- The EXT-Q44 raw-ratio gate is tight for the cheapest arm: `follow_and_jump_bot` with seat Donut measured 0.67 to 0.73 over four 15-repeat runs on a loaded machine, and one noisy 5-repeat run read 0.51. Raw sim and env are timed in separate passes, so a busy machine moves the ratio; use `--repeat 15`.
- No GIF is part of this stage: a statistics report has no scene to film, and the window cannot render `cf02_rules` on (EXT-Q42).

## EXT-1B part 2: the REW-09B AI-synergy rows

Status: **merged, game-feel review pending; REW-Q10 open.** Nothing here is accepted balance: scripted seat policies on six small goblin layouts, with the rewards at the shipped numbers and at REW-D's `bold` stress profile. Spec: [f01-extras-workorder.md](../../07-agents/f01-extras-workorder.md) section 3.3 and EXT-Q11, EXT-Q24, EXT-Q44; readings taken: EXT-Q58 to EXT-Q61 (design by Claude Opus, PR #353; executed by Claude Sonnet; review by Claude Opus).

**What runs.** `rewards_report --ai-synergy` plays 4608 episodes on the `party_solo` env: arms `cf02_free` and `cf02_free_never`, both seats, the six combat layouts, the seat policies `approach_and_attack`, `reactive_survivor`, `jab_farm` and `kick_farm` (REW-09A's loops as seat policies), seeds 0..15, each with the rewards `off` and under both REW-D intensities (`standard`, `bold`), all under `cf02_rules`. The `party_solo` config takes `rewards: off|on|<intensity id>` (default `off`). The env reads the reward diagnostics only as privileged accessors for the report: ObservationV2 and the policy reward are bit-for-bit the same with the rewards on until the first momentum grant changes the world, and a source scan pins that nothing in the observation or reward code names a reward type. The report's existing sections keep their bytes (the committed REW-09A policy rows are unchanged; only the one `not_measured` line the section answers is dropped when the section is present).

**How to read the hard gates** (first lines of `rewards_ai_synergy_report.txt`; a failed gate fails the PR and makes `rewards_report` exit 3): every number must be as printed, read over **every rewards-on episode** (3072 of the 4608):

| Gate | Value | Rule | What it means |
| --- | --- | --- | --- |
| `ai_only_momentum_grants` | 0 | = 0 | No grant came from a chain with no human points (an AI-only chain). |
| `duplicate_payouts` | 0 | = 0 | No hero was paid twice in one scope. |
| `team_grants_per_defeated_target_max` | 1 | <= 1 | At most one grant (both heroes together) was set off by the facts of one target; 1 means grants happened and none doubled (`rwd_ai_assist_no_double_pay`). |
| `momentum_grants_to_companion_driven_hero` | 0 | = 0 | Credit stays factual: no grant ever went to the hero the AI drives. |
| `notoriety_points_for_companion_source` | 0 | = 0 | No `Companion`-source fact counted a notoriety point: this is the real EXT-3 counter (EXT-Q24 rule) with the broadcast set live for the run, so it counts for the human hero and for nobody else (EXT-Q59). |

**How to read the targets** (reported; a miss is a finding for the orchestrator, not a retune): 38 of 40 rows are met. The 40 rows are seat success, seat passivity and companion share for each of 2 arms x 2 seats x 2 intensities (24 rows), plus anti-farm for each of 2 bots x 2 arms x 2 seats x 2 intensities (16 rows).

| Target | Result |
| --- | --- |
| Seat success with rewards on >= off minus 5 points | Met in every row, and **identical** to off (the rewards changed no outcome): Carl seat 100.0% in both arms, Donut seat 41.6%. |
| Seat passivity on <= off plus 5 points | Met, identical to off: Carl seat 32.8% (`cf02_free`) and 33.0% (`cf02_free_never`), Donut seat 45.4%. |
| Companion share of style points <= 50% under `cf02_free` | Met: 25.6% with Carl seated (the companion is Donut), **0.0%** with Donut seated (AI Carl stays passive in these sets, so it scores nothing). |
| Anti-farm: grants per minute <= the REW-09A solo baseline of the same bot | **2 misses, both `kick_farm` at `bold` with Carl seated** (3.249 per minute under `cf02_free`, 3.135 under `cf02_free_never`, against a solo baseline of 0.000). At `standard` every anti-farm row holds (0 grants for both bots); `jab_farm` at `bold` earns 0 against a baseline of 1.375. |

**Findings for the orchestrator.**

1. The only target miss is the kick loop at the stress profile: `kick_farm` earns 16 grants over 96 Carl-seat episodes at `bold` in each arm and none at `standard`. The solo arena baseline at `bold` is 0 grants for the same bot, so with a companion in the layouts the kick loop gets paid where it does not alone. It needs a human look at whether that is the companion's setups (the human finish on a companion setup is counted below) or the layouts; no number is retuned here.
2. **REW-Q10 data:** 1120 facts (over all rewards-on cells) were a human finish on a companion setup. That is the case REW-Q10 asks about (whether an AI setup may credit the human helper); it earns nothing until the owner answers. As the **actor** the AI scored 0 facts in the whole grid: the companion's 25.6% share of style points with Carl seated is all helper share (its setups), never a finishing fact, so no `Companion`-source fact exists to count for notoriety or a grant.
3. **The 16 seeds add nothing.** The env seed does not reach the sim and no seat policy samples, so the 4608 episodes are 288 distinct trajectories (the `traj` column; EXT-Q58). The grid is the specified one; the effective sample is the distinct count.
4. **Throughput (EXT-Q44, rewards on, release, 100 episodes x 15 repeats, [`throughput_rewards_on.txt`](throughput_rewards_on.txt))**: every gate passes for all six arms and both seats: the env reaches 0.70 to 1.44 of the raw party sim (gate 0.65, like with like, both sides with the rewards on; the top value is one noisy pass of the raw sim on a loaded machine, see the note above about separate timing passes) and 277k to 1.04M ticks/s (floor 200k). The AI-synergy grid itself ran 4608 episodes (1.2 million ticks) in about 2 seconds on 4 threads, the farm baseline included ([`rewards_ai_synergy_timing.txt`](rewards_ai_synergy_timing.txt), wall clock, not reproducible).

**Reproduce.** `bash scripts/make_ext1b_ai_evidence.sh` (needs `cargo build --locked --release --bin autoplay --bin rewards_report`; headless, no window, no sound, no save). It runs the full report twice and refuses to continue unless the two are byte-identical, checks that the REW-09A part did not move, and rewrites `SHA256SUMS`. `rewards_report --ai-synergy --ai-quick` (seeds 0..3) is the quick variant; `.github/workflows/autoplay-tools.yml` runs it and `autoplay companion-report --quick` on every autoplay change (the #360 review asked for the 01E quick report in the checks).

**Not here.** The 20-room run with an AI partner (the REW-D "room rows", EXT-Q58), any human verdict (fun, motivation, fairness), any retune.
