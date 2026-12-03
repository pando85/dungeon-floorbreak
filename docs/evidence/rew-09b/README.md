# REW-09B: the automated reward tuning pass

The automated half of REW-09B ([work order](../../07-agents/rewards-01-workorder.md), the REW-09B section): the full 20-room Floor 1 run with the rewards **disabled** and at **two named intensities**, on scripted 1P and 2P policies and on the arena bots, over a fixed seed set. The human half (fun, motivation, perception, fairness, the length of the stage choice) is the [owner verdict packet](../../04-production/f01-playtest-ready-01.md) and is **not** answered here; the AI-synergy rows wait for EXT-1B part 2 and are listed under "not measured" in the report. Every number is an adopted default for the owner's game-feel review, not approved balance. Nothing here is accepted.

Regenerate with `bash scripts/make_rew09b_evidence.sh` (headless and silent: no window, no sound, no display; it plays the pass twice and refuses to write unless the two reports are byte-identical). By hand: `cargo build --bin autoplay --bin floor01_scene`, then `autoplay rewards-tuning --jobs 8 --out DIR` (`--quick` is one seed). Files: `rewards_tuning.txt` (the tables), `rewards_tuning.json` (the same, machine-readable), `SHA256SUMS`.

## What was played

- **The 20 rooms**, in the order of `assets/levels/f01_late/manifest.json`, on the **real game binary** (`floor01_scene --headless-floor01-smoke`, one process per room, the reward carry chained room to room exactly as a floor run chains it, the first card taken at each offer unless a condition says otherwise). The pilots are the committed room pilots; they play a fixed plan and **never read a reward cue**, so a difference between two conditions is the effect of the reward on a fixed plan, not a reward-chasing player.
- **Two policies:** `carl_1p` (Carl-led, Donut the autonomous partner) and `duo_2p` (the second hero leading, or a two-player script where one exists: the Boiler's `direct:2p`, Donut by swap in the hazards, a Donut-led corral, warren, yard, aftermath and Juicer; else the 1P pilot).
- **Nine conditions** (data: `assets/data/gameplay/rewards_tuning_pass_v0.json`): `off` (the disabled control, `--no-rewards`); `standard` (the shipped numbers); `standard_skip` (no card ever taken); `standard_rf01`, `standard_rf03`, `standard_rf05` (the player who keeps that card); `bold` (the strongest values the validators allow, `rewards_profiles_v0.json`); and `standard_primed` and `bold_primed` (both heroes start every room with a live buff: the most a player can bring to a fight, a stress probe).
- **Eight seeds** (0..7): the pilot's own seed in the aligned rooms, `--cf02-seed` in the others. Many rooms are seed-invariant (the same exit tick on every seed); the report says so by repeating the number.
- **The arena bots** of REW-09A (16 seeds) under both profiles, the anti-farm loops among them, and a **sweep of the momentum threshold** (12 values) on the arena bots.
- New QA surface, all headless-only: `floor01_scene --rewards-profile standard|bold`, `--rewards-pick first|skip|RF-xx`, `--rewards-probe` on a floor-run room, and the `REWARD_PROFILE` and `REWARD_DIAG` lines; nothing prints without them, so every other run prints what it printed before. A pilot and `--cf02-seed` now work with `--f01-run` under `--headless-floor01-smoke` (a headless run relaunches nothing).

## Headline findings (the first lines of `rewards_tuning.txt`, ACCEPTANCE, are the verdicts)

| Question | Evidence | Verdict |
| --- | --- | --- |
| **Grind and passivity** (REW-AD-PASS-3) | The summed room time of a full run with the rewards on is 99 to 100 percent of the disabled control in every policy and condition (worst room: the mastery arena, +4 percent, +49 ticks at standard, +7 percent at bold). The `idle` bot earns nothing; `buff_chaser` clears 13 of 16 with and without; its primed probe clears 8 of 16 against 13 because the bot throws goblins away and walks after them (the REW-09A confound, not a tuning signal). | No grind or passivity |
| **Exploit loops** (REW-AD-PASS-1, 2, 6) | 0 duplicate payouts in every room run and arena episode, at both profiles. At the shipped numbers the jab loop and the kick loop earn **0** grants in 16 episodes; at bold (threshold 250, cooldown 600) the jab loop earns 1 per episode at most, inside the bold ceiling. No room run grants past 2 heroes x the per-scope cap x its scopes. | No exploit loop |
| **Boss overpower** (REW-AD-PASS-4) | The time to kill the Juicer (3334 ticks mean) and the Ball (1935) is **100 percent** of the disabled control in every condition. **This is not a strong result:** with both heroes primed, no pilot spends a buff in a boss fight (the buff spends only on a living goblin, never on a boss), so a boss cannot be made weaker by it. The report lists this under "not measured". | Not overpowered; not exercised |
| **Clear time, deaths, card picks** | All 160 room runs per condition clear. Deaths never rise with the rewards on; **RF-05 LAST SECOND PATCH** removes them (1P: 2 deaths over 160 room runs with no reward, 0 with it, all in the mastery arena; 2P: 7 to 6). RF-01 and RF-03 never fire in a scripted run (0 wall dances, 0 feline holds): their effect size is unmeasured. | Safe |
| **Award frequency** | At the shipped numbers the scripted pilots earn **0** momentum grants in 8 x 20 room runs (a 350-point, two-category chain is rare in a fixed plan); at bold, 18 (1P). The arena approach bot earns one in 13 of 16 episodes. Primed, no room spends a buff (0 of 20 rooms for the 1P pilot): the pilots rarely kick a living goblin or pounce. | Reported; cannot be tuned without a human |
| **Card choice** (REW-Q11) | With 3 supported cards and a team cap of 2, a player who takes a card at every offer sees 3 cards at the first offer, 2 at the second and **1 from the third on**: the choice collapses after two rooms. | Open: owner |

## The one number checked closely: the momentum threshold

The arena sweep (table `SWEEPS` in the report) is the before/after evidence for **REW-AD-PASS-THRESHOLD**. The jab loop (a multi-hit loop of one move) earns a grant in 9 of 16 episodes at a threshold of 340 and in **0 of 16 from 345**; the shipped value is 350. The approach bot earns in the same 13 of 16 episodes from 340 to 425 and drops to 5 of 16 at 450. So the old value is inside the safe window (345 to 425) but only 5 points from the loop's yield, and a window up to 425 would have allowed 400 for margin.

**Decision: nothing is retuned.** No acceptance row fails at the shipped values or at the strongest ones the validators allow, so there is no evidence of grind, passivity, an exploit or a boss problem; the loop's grant is one 8 s kick buff of +12 percent per hero per scope, so even a reopened loop would be harmless; and raising the threshold to 400 would re-target the evaluator fixtures (every chain in the reward tests is built to cross 350), move `TUNING_HASH`, the committed rewards-on golden and `reward_style_state_v1`, and clash with the sponsor work editing `src/rewards/` in parallel, all before the owner has played the default. **REW-AD-PASS-THRESHOLD (proposed, not adopted): threshold 350 to 400** if the owner wants margin; the evidence supports it at no earnability cost. The regression test `the_committed_report_holds_every_row_and_defends_the_shipped_threshold` pins the window: it fails if the plan or the shipped threshold leave what this report measured.

## Open findings recorded for the owner

- **REW-Q11:** the card offer shrinks to one card (above). Options: build RF-02 and RF-04, let a held card re-enter the offer, or raise the team cap.
- **REW-Q12:** the buff spends only on goblins: the warren (rats, Scatterers), the yard (Bard, Chopper), the troglodytes and the Tusklings never take it, so the momentum chip can never matter there. Extending the kick and pounce effects to the new species is design work, not tuning.
- The room pilots do not exercise RF-01 and RF-03 or any buff; a reward-chasing run needs a human or a new pilot (the AI rows of EXT-1B part 2 may add one).

## Hashes and goldens

With the rewards off nothing changed: no golden, eval log, `MANIFEST_HASH`, `TABLE_HASH` or `SCOPED_PIN_KEYS` moved, and `rewards_v0.json` is untouched (so `TUNING_HASH`, the `tuning=` field of the rewards-on golden and `reward_style_state_v1` are the ones of #359). The new flags print nothing unless given.

`SHA256SUMS` lists every file here.
