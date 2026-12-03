# EXT-1A evidence: the `party_solo` harness (AUTOPLAY 02a-C and 02a-D)

Status: merged; D-KILL comparison data ready for EXT-1B. Nothing here is accepted game feel: these are scripted-policy baselines on a
two-goblin corridor, not human skill, difficulty or fun. The execution spec is
[f01-extras-workorder.md](../../07-agents/f01-extras-workorder.md) section 3.1 (design by Claude Opus; executed by Claude Sonnet); the harness
is described in [the AUTOPLAY spec](../../03-tech/autoplay-01-automated-gameplay-evaluation.md#11-autoplay-02a--solo-party-env-one-policy-seat-companion-active).

## Files

| File | What it shows |
| --- | --- |
| `party_eval_<arm>_<seat>.txt` (12) | One `autoplay eval --mode party_solo --cf02-rules on --seeds 0..3` summary per arm (the six companion ids) and seat (Carl, Donut): 72 episodes each (6 layouts, 3 policies, 4 seeds), the scenario table, the pooled arm table and the attribution invariants. |
| `party_compare_4seeds.txt` | `autoplay compare` over the 12 runs: the arm table of the 01E report (success and defeat rate, mean clear ticks, seat kill share, companion direct and indirect kills, assists each way, steals per 100 defeats, glances, seat `HeroHurt`, companion presses per minute, regroups), pooled and by policy. |
| `grid16_invariants.txt` | The attribution invariants on the full 16-seed grid of EXT-Q07 (6 arms x 2 seats x 6 layouts x 3 policies x 16 seeds = 3456 episodes, all under `cf02_rules` on): `kills_direct` of the companion is 0 under both `never` arms, `boss_ai_kills` is 0, `cine_companion_moments` is 0 and the companion is never defeated. |
| `carl_cf02_free.gif`, `donut_cf02_free.gif` | The two GIFs at 1x (640x360, 2 ticks per frame, game speed) of `ap2a_two_goblins_biscuit` with `cf02_free`, policy `approach_and_attack`, seat Carl and seat Donut, rendered in the real Bevy scene under xvfb from an `autoplay-episode/2` artifact (`floor01_scene --autoplay-replay`). |
| `capture_lines.txt` | One `EXT1A_CLIP` line per GIF: the window hash against the headless hash of the same tick (`hash_match=yes`), the headless hash of the last tick against the artifact's own final checkpoint (`artifact_match=yes`) and `passes_byte_identical=yes` (every clip was captured twice and the two GIFs compared). |
| `throughput.txt` | `autoplay benchmark --mode party_solo` in release: party `env_step` against the layout-matched `solo` env and against the bare party sim it wraps. |
| `SHA256SUMS` | Checksums of every file in this directory. |

Regenerate with `bash scripts/make_ext1a_evidence.sh` (needs the debug `autoplay` and `floor01_scene`, `bash scripts/export_assets.sh`, `xvfb-run`,
ImageMagick and Pillow; every window runs under xvfb with no audio). The throughput file is the release-mode run of
`autoplay benchmark --mode party_solo --seat carl --cf02-rules on|off` and `--seat donut --cf02-rules on`.

## Honest notes

- **The throughput target is not met.** The spec asks for release `party_solo` at least 50% of the `solo` env steps per second. Measured on a loaded
  16-core machine the ratio to solo is 0.35 for `follow_and_jump_bot` and 0.13 to 0.28 for the AI arms (`cf02_rules` on; 0.56 and 0.12 to 0.31 off).
  The harness itself is not the cause: the env keeps 0.69 to 0.96 of the bare `PartyFixtureSim::step_slots` it wraps; the party step is the game's own
  heavier path (two heroes, the follower or companion AI, the nav graph). Raised as EXT-Q44 with a proposed reading of the gate; no shared game code was
  optimized.
- **The GIFs show `cf02_rules` off.** The window's combat builder has no `with_cf02()` path for a party fixture, so the viewer renders the pinned
  `cf02_rules = false` construction (and refuses a cf02-on artifact); every `party_eval` arm runs with it on (EXT-Q05). Raised as EXT-Q42.
- The simulation has no RNG: the reset seed only seeds `random_legal`, so the two other policies repeat one trajectory per scenario (the `distinct`
  column). The rates are baselines, not independent samples.
- With seat Donut and a companion Carl, `cf02_assist`, `cf02_free` and `cf02_free_never` hold AI Carl passive by design (CF02-Q13), so those rows are
  within a few ticks of the follow-and-jump bot's; the `companion_v0_*` sets make AI Carl active.
- `companion_v0_never` with seat Donut logs hundreds of policy glances: AI Carl's lethal hits are glances on every refire. That is a count of the
  rule firing, not of kills.
- Nothing here picks D-KILL. The mechanical recommendation rule and its report are EXT-1B.
