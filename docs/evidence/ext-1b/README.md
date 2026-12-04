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

Status: **merged, game-feel review pending; REW-Q10 open.** Nothing here is accepted balance: scripted seat policies on six small goblin layouts, with the rewards at the shipped numbers and at REW-D's `bold` stress profile. Spec: [f01-extras-workorder.md](../../07-agents/f01-extras-workorder.md) section 3.3 and EXT-Q11, EXT-Q24, EXT-Q44; readings taken: EXT-AD-DRIVER and EXT-Q58 to EXT-Q61 (PR #365) and EXT-Q64 and EXT-Q65 (the follow-up, this directory's regenerated files). Design by Claude Opus (#353); executed by Claude Sonnet; review by Claude Opus.

**What runs.** `rewards_report --ai-synergy` plays the AI-synergy grid on the `party_solo` env: arms `cf02_free` and `cf02_free_never`, both seats, the six combat layouts, five seat policies (`approach_and_attack`, `reactive_survivor`, the seeded `jittered_approach`, and REW-09A's `jab_farm` and `kick_farm`), seeds 0..15, each with the rewards `off` and under both REW-D intensities (`standard`, `bold`), all under `cf02_rules`: 5760 episodes. A **swap configuration** adds 3840 more (the human starts as Carl or as Donut and swaps to the other hero at a seeded tick, so the first hero is companion-driven mid-chain; both arms, six layouts, five policies, rewards on under `standard` and `bold`; its seats are `carl>donut` and `donut>carl`). **The headline is the effective sample: 3442 distinct trajectories in 9600 episodes.** The scripted policies still replay one trajectory per layout whatever the seed (the env seed does not reach the sim); the seeded policy and the swap configuration are what give the seeds an effect (EXT-Q58, EXT-Q65). The `party_solo` config takes `rewards: off|on|<intensity id>` (default `off`). The env reads the reward diagnostics only as privileged accessors for the report: ObservationV2 and the policy reward are bit-for-bit the same with the rewards on until the first momentum grant changes the world, and a source scan pins that nothing in the observation or reward code names a reward type. The report's existing sections keep their bytes (the committed REW-09A policy rows are unchanged; only the one `not_measured` line the section answers is dropped when the section is present).

**EXT-AD-DRIVER.** The momentum evaluator checks who drives the hero at grant time: a chain that completes while its hero is companion-driven grants nothing, and `driver_refused` counts it. This holds in the real solo game (a swap mid-chain), not only in the grid. The grant counters below count grants that went through, so they can fire only if that rule is bypassed.

**How to read the hard gates** (first lines of `rewards_ai_synergy_report.txt`; a failed gate fails the PR and makes `rewards_report` exit 3), read over **every rewards-on episode** (7680 of the 9600):

| Gate | Value | Rule | What it means |
| --- | --- | --- | --- |
| `ai_only_momentum_grants` | 0 | = 0 | No grant came from a chain with no human points (an AI-only chain). |
| `duplicate_payouts` | 0 | = 0 | No hero was paid twice in one scope. |
| `team_grants_per_defeated_target_max` | 1 | <= 1 | At most one grant (both heroes together) was set off by the facts of one target; 1 means grants happened and none doubled (`rwd_ai_assist_no_double_pay`). |
| `momentum_grants_to_companion_driven_hero` | 0 | = 0 | Credit stays factual: no grant went to the hero the AI drives. |
| `notoriety_points_for_companion_source` | 0 | = 0 | No `Companion`-source fact counted a notoriety point (the real EXT-3 counter, the EXT-Q24 rule, with the broadcast set live). |

**What the gates can and cannot show.** The grid exercises the human side (294 grants, 6796 notoriety points counted for the human hero) and companion facts, companion finishes and swaps (2798 swapped episodes), but **the evaluator never made a companion-driven hero eligible in the grid, so the driver rule refused 0 eligibilities here**: the scripted seat policies do not build chains worth finishing in the short swap window. The `0` of `momentum_grants_to_companion_driven_hero` and `ai_only_momentum_grants` is therefore the rule holding on a grid that never tests it. Each counter is proven able to fire at the runtime level instead, by planted violations that switch the driver rule off in a test: a companion-only chain with `min_human_points` 0, a mid-chain swap under `bold`, and an actor and a helper crossing on one fact (the `a_planted_*` tests in `src/rewards/runtime.rs`); with the rule on, the same streams show the refusal. The `duplicate_payouts` and notoriety-for-a-companion counters are fed by rules that reject their own violation (the evaluator's once-per-scope flag, `Notoriety::count_fact`'s source test, both with their own tests), so they are regression guards, not exercised paths.

**How to read the targets** (reported; a miss is a finding for the orchestrator, not a retune): 40 of 40 rows are met. The rows are seat success, seat passivity and companion share for each of 2 arms x 2 seats x 2 intensities (24 rows), plus anti-farm for each of 2 bots x 2 arms x 2 seats x 2 intensities (16 rows).

| Target | Result |
| --- | --- |
| Seat success with rewards on >= off minus 5 points | Met in every row, and **identical** to off (the rewards changed no outcome): Carl seat 100.0% in both arms, Donut seat 53.1%. |
| Seat passivity on <= off plus 5 points | Met, identical to off: Carl seat 27.5% (`cf02_free`) and 27.8% (`cf02_free_never`), Donut seat 42.2%. |
| Companion share of style points <= 50% under `cf02_free` | Met: 26.2% with Carl seated (the companion is Donut), **0.0%** with Donut seated (AI Carl stays passive in these sets). |
| Anti-farm | Met in every row, **like for like** (EXT-Q64): a farm bot is read against the best play policy of the same cell (arm, seat, intensity), in grants per reward scope. At `bold` with Carl seated the best play policy earns 0.333 grants per scope and `kick_farm` 0.166 (`jab_farm` 0.000); at `standard` 0.031 against 0.000. |

**Findings for the orchestrator.**

1. **The PR #365 `kick_farm` "misses" were a measurement artefact.** That version compared grants per minute against the REW-09A arena baseline: the party grid's clears take about 182 ticks on six small layouts with a companion, the arena's episodes run 1800 ticks on another layout, so a per-minute rate rewards the shorter episode. Read per scope against the best play policy of the same cell, `kick_farm` earns less than the play policies. The old comparison stays in the report as an informational owner note (kick_farm at `bold`: 1.643 grants per minute in the grid against 0.000 in the arena; 0.083 per scope against 0.000). `bold` is not retuned.
2. **REW-Q10 data:** 102 facts (over all rewards-on cells) were a **companion finish with a human helper**, which is the case REW-Q10 asks about (does an AI finisher credit its human helper?). The helper earns no notoriety point from them under EXT-Q24 until the owner answers. 152 facts were scored by a companion-driven actor (the companion's 26.2% share with Carl seated is helper share plus these finishes).
3. **The effective sample is 3442 distinct trajectories, not 9600.** The scripted policies replay one trajectory per layout whatever the seed; the seeded `jittered_approach` and the swap configuration give the seeds an effect (EXT-Q65).
4. **Throughput (EXT-Q44, rewards on, release, 100 episodes x 15 repeats, [`throughput_rewards_on.txt`](throughput_rewards_on.txt))**: every gate passes for all six arms and both seats: the env reaches 0.72 to 0.93 of the raw party sim (gate 0.65, like with like, both sides with the rewards on) and 329k to 1.13M ticks/s (floor 200k). The AI-synergy grid itself ran 9600 episodes (2.6 million ticks) in about 2 seconds on 4 threads, the farm baseline included ([`rewards_ai_synergy_timing.txt`](rewards_ai_synergy_timing.txt), wall clock, not reproducible).

**Reproduce.** `bash scripts/make_ext1b_ai_evidence.sh` (needs `cargo build --locked --release --bin autoplay --bin rewards_report`; headless, no window, no sound, no save). It runs the full report twice and refuses to continue unless the two are byte-identical, checks that the REW-09A part did not move, and rewrites `SHA256SUMS`. `rewards_report --ai-synergy --ai-quick` (seeds 0..3) is the quick variant; `.github/workflows/autoplay-tools.yml` runs it and `autoplay companion-report --quick` on every autoplay or rewards change and checks the gates and the grid size from the JSON.

**Not here.** The 20-room run with an AI partner (the REW-D "room rows", EXT-Q58), any human verdict (fun, motivation, fairness), a grid that exercises the driver refusal on its own, and any retune.
