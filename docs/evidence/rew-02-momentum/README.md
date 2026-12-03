# REW-02 momentum: A/B evidence and the REW-09A report

Real Bevy captures (not a mock-up) and the AUTOPLAY seed-set report of the two momentum effects, `RM-CARL-01` (the next 2 landed eligible kicks, +12 percent launch impulse, cap 200 px/s) and `RM-DONUT-01` (+6 hold ticks on the Q38 pounce, cap 26 ticks). Numbers are adopted defaults for the owner's game-feel review, not approved balance. Regenerate with `bash scripts/make_rew02_evidence.sh` (needs the exported atlases, `xvfb-run`, Pillow).

## The A/B GIF

`rew02_ab_kick_impulse.gif` (last frame: `rew02_ab_kick_impulse_last.png`): the same fixture and seed, `--party-fixture cf02_jab_over_lying` (Carl's push kick launches a goblin), in a real window twice. Top: `--no-rewards` (the legacy kick, 170 px/s, the goblin comes to rest at x=491.7). Bottom: `--rewards-probe` (rewards on, both heroes start with the momentum buff, so the same kick is 190.4 px/s and the goblin rests at x=500.7, 9 px farther; it lands 5.8 px farther at tick 43). The dashed line marks where the off-run goblin rests. The damage is the same (1) in both.

The probe flag only forces the grant at tick 0 (a natural grant needs a 350-point, two-category chain); it is QA only, fixture runs only and never recorded. Each window's final `COMBAT_STATE` hash equals the headless run's of the same tick (`hash_match=yes` in `capture_lines.txt`), so the presentation is read-only. The rewards-off run prints no `REWARD_STATE` line and is the exact pre-reward state (the same hash as before this PR).

## The REW-09A report

`report/rewards_report.txt` and `report/rewards_report.json` (`target/rewards_report/` when run by hand): 16 seeds (the `--cf02-seed` temperament draws) by 8 policies on the real CF02 microarena, each played with the rewards off and on, plus three primed probe rows (both heroes start with a forced buff, so the buff's own effect is measured on every seed). Policies read the player's view only (`ObservationV2` projected to v1 plus the non-privileged reward cue); the diagnostics are read after the episode.

What it says on this build (honest, small numbers):

- **No duplicate payout anywhere** (0 in every row) and the anti-farm bots never pay beyond the per-scope cap: the jab-only multi-hit loop never reaches two categories (0 grants), the kick loop (36 plain launches) never grants.
- **Natural grants come at the end of an encounter**: 13 of 13 cleared runs of `approach_and_attack` earn one grant, but only 2 buffed kicks follow (a kick launches a living goblin only a few times per room), so the clear time is identical (503 ticks mean, off and on). The momentum is rarely spent in this arena: a REW-09B tuning question (window, charges, or when a grant lands).
- **The primed probe shows the effect when it is spent**: `buff_chaser+primed` (the baseline bot that kicks instead of jabbing while its own buff is live) throws 13 buffed kicks and gets +76 wall slams per 1000 buffed kicks over its plain kicks, but clears 8 of 16 runs against 13 of 16 with the rewards off. That drop comes from the bot's own behaviour, not from the buff: a control in the review, a fake cue on the same ticks with the rewards off, clears 9 of 16, and the failures are timeouts (the bot kicks goblins away and walks after them), not defeats. It is **not** a tuning signal for the momentum numbers.
- Not measured here: category entropy over many encounters, modifier pick skew (REW-04 has no picks), the AI-synergy rows (COMPANION-AI 01E and AUTOPLAY-02a) and every game-feel question. A human gamepad verdict is still required.

## The momentum notice (REW-AD-CUE) and the rewards-on golden

`rew02_momentum_chip.png`: the presentation-only chip of design doc section 10 under the buffed hero's plate (`KICK BOOST X2`, then `X1` after a kick; `POUNCE BOOST` for Donut), in the plate's own ink, brass and amber and the 5 px Silkscreen caps (no new art), flashing once when the buff starts (skipped under reduced motion; white ink in high contrast). The scene only reads the buff for it: no sim hash changes, and the window hash equals the headless hash for both runs (`capture_lines.txt`). The player-view observation of REW-09A now says what exists: the chip shows the uses left; the 8 s window left is known from the rules.

`rewards_on_golden.txt`: the one committed rewards-on golden, the `COMBAT_STATE` and `REWARD_STATE` lines of `--party-fixture cf02_jab_over_lying --rewards-probe` (grants=2, kicks=1). `scripts/ci_floor01_combat.sh headless` runs it twice and diffs it; `scripts/f01_run_smoke.sh` asserts `REWARD_STATE v1 ... rewards=on` for every room.

`SHA256SUMS` lists every file here.
