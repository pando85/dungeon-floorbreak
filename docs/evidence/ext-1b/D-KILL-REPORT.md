# D-KILL report for the owner: should the AI companion be allowed to land kills?

Status: mechanical recommendation only, **owner D-KILL decision pending**. Nothing changed in the game: `cf02_free` keeps `factual` and `companion_v0` keeps `never` until you answer (ADR-0009, O2a and O2b). Every number below comes from [`companion_01e.txt`](companion_01e.txt) (the full report) and is reproducible with `bash scripts/make_ext1b_evidence.sh`. These are scripted-policy baselines on six small goblin layouts: they say nothing about human skill, difficulty or fun.

## The question in one paragraph

Under **`never`** the AI companion's blow that would kill an enemy is turned into a harmless "glance": the enemy flinches and you always take the finish. Under **`factual`** the AI may land the killing blow, and the kill is credited to whoever really did it (the kill and the audience credit are always factual, in both modes). Indirect kills such as a launched enemy dying on a hazard are never suppressed in either mode.

## What the rule says

The rule (EXT-Q08) recommends `factual` only if, for **both** profile families (`cf02_free` against `cf02_free_never`, and `companion_v0_factual` against `companion_v0_never`), all four hold: (a) factual clears at least as often as never, minus 2 points; (b) at most 5 steals per 100 defeats (the AI finishing an enemy you had just hurt); (c) you take at least 50% of the kills; (d) factual clears no more than 5% slower. It reads the **Carl seat** (you play Carl, the AI plays Donut), on the policies `approach_and_attack` and `reactive_survivor`, 6 layouts x 16 seeds = 192 episodes per arm (EXT-Q45).

**Mechanical recommendation: `factual`** (both pairs pass all four criteria).

| Pair, Carl seat | Clear rate | Mean clear time | You take the kills | Steals per 100 | AI killing blows | Glances (turned into a flinch) |
| --- | --- | --- | --- | --- | --- | --- |
| `cf02_free` (factual) | 100% | 134 ticks | 90% (288 of 320) | 0.0 | 32 | 48 |
| `cf02_free_never` | 100% | 139 ticks | 100% | 0.0 | 0 | 80 |
| `companion_v0_factual` | 100% | 344 ticks | 100% | 0.0 | 0 | 0 |
| `companion_v0_never` | 100% | 344 ticks | 100% | 0.0 | 0 | 0 |

In plain terms: with the free-roaming AI (`cf02_free`), `factual` lets Donut finish 32 of 320 enemies (10%) and clears 5 ticks (about 0.08 s) faster; `never` turns those 32 blows into flinches. 32 of the 192 paired runs end in a different state, none changes its outcome, and the other 160 are identical. With the follower-style AI (`companion_v0`) the choice changes nothing measurable in this reading: Donut never lands a killing blow at all, 48 of 192 runs differ in small ways (the AI presses 10.5 times a minute instead of 7.8) and the clear time is the same to the tick.

## What the rule cannot see (read before deciding)

1. **The decision reading is a tie at the ceiling, not a win.** In plain numbers: every arm clears **192 of 192 episodes (100%)** in the decision reading, so criterion (a) (bar: 98%) compares 100% with 100% and could only fail if `factual` made a run fail that `never` never fails. Criterion (d) is a race between 134 and 139 ticks for `cf02_free` (about 0.08 s, against a bar of 146) and 344.3 against 344.3 for `companion_v0` (bar 361.6). Criterion (b) reads 0.0 steals per 100 against a bar of 5, and (c) reads 90% (`cf02_free`) and 100% (`companion_v0`) against a bar of 50%. So all four criteria pass with room to spare because the six layouts are too easy for these two policies to fail, not because `factual` was tested under pressure. "Factual is safe" is what the numbers show, not "factual is better". Once the ceiling is gone (the informational readings below: the Donut seat, or `random_legal` in the seat) the arms do separate. Also, the simulation has no randomness and two of the three policies are deterministic, so 192 episodes per arm are only **12 distinct trajectories** (see the `distinct` lines of the report).
2. **A passive or noisy player lets the AI take over under `factual`.** The rule leaves out `random_legal` (it is noise), but with it included (Carl seat, all three policies, informational) `cf02_free` clears 92.4% against 91.3% and 200 against 268 ticks (25% faster), and you are hurt less (0.16 against 0.26 `HeroHurt` per episode), but you take only 71% of the kills, and on `random_legal` alone Donut lands 99 killing blows and you take 28% of the kills. Criterion (c) passes on the pooled number; if "the human gets the finish" is a feel goal, that is the number to look at.
3. **With Donut seated, `never` hurts the human in `companion_v0`.** AI Carl is active in that family. Both seats pooled (the spec's literal reading, informational, EXT-Q45), `companion_v0_factual` clears 100% against 79.2% for `never`: under `never` AI Carl's lethal hits become glances over and over (1040 glances on `reactive_survivor` alone) and a Donut player clears only 33% of those runs, while under `factual` AI Carl lands 224 killing blows and the Donut player takes 50% and 10% of the kills on the two policies (10 steals per 100 on `reactive_survivor`). Pooled, that reading also recommends `factual`.
4. **Scripted bots are not people.** Whether an AI that finishes enemies feels like help or like theft is the owner's call.

## Other numbers the 01E task asked for

- **`empty_press` after the biscuit (EXT-Q10): 0.** Across all 3456 episodes, including the two biscuit layouts, no AI-started press ended in a rejected cast. No route to Swat was needed; nothing was changed.
- **Invariants:** `boss_ai_kills` = 0, `cine_companion_moments` = 0, the companion is never defeated, and under both `never` arms the companion's direct kills are 0, in all 12 arm and seat cells.
- **CPU cost of the AI** (no gate, [`companion_01e_timing.txt`](companion_01e_timing.txt), wall clock on a loaded machine): the whole companion layer costs about 1 microsecond per tick on average (0.6 to 1.3) and under 5 microseconds at the 99th tick percentile, against a 16,667 microsecond frame at 60 Hz.
- **Throughput gate (EXT-Q44):** all 12 arm and seat cells pass: the env reaches 0.71 to 0.94 of the raw party sim (gate 0.65) and 290k to 1.03M ticks/s in release (floor 200k). See [`throughput.txt`](throughput.txt).

## Not covered here

No ordered comparison and no order metrics (deferred with 01D, EXT-Q03); no AI Carl push kick and no predicted-indirect-kill penalty (EXT-Q09, proposed for the AI Carl `brawler` work order); the reward and AI-synergy rows are EXT-1B part 2 and live in the `ai_synergy` section of the rewards report ([the part 2 section of the evidence README](README.md#ext-1b-part-2-the-rew-09b-ai-synergy-rows)).
