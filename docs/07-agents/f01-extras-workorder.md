# F01-EXTRAS: status audit and execution specs for the Floor 1 extras (EXT-1..EXT-3)

**Status (EXT-3 implemented):** REW-06 and REW-07 (sections 5 and 6) are implemented, merged status "merged, game-feel review pending (sponsor values); owner lore review pending" once the PR lands; see the EXT-3 implementation notes after the question table. **Original status:** design adopted (orchestrator defaults, owner design-defaults directive of 2026-11-19); **owner lore review pending** for every line of the lore draft (section 6). Design-only: nothing here is implemented. Each value an execution agent needs is fixed below and recorded as an `EXT-Q*` row (section 7). Mechanics merged from these specs stay "merged, game-feel review pending" until the owner plays them.

**Design:** Claude Opus (top tier). **Execution:** Claude Sonnet (medium tier) in EXT-1..EXT-3, each reviewed by an independent top-tier agent (AGENTS.md).

**Read with:** [REWARDS-01 work order](rewards-01-workorder.md) (REW-06, REW-07, CAMPAIGN-SAVE-01 + REW-08, REW-09B), [REWARDS-01 design](../01-design/combat-rewards-and-no-inventory-v1.md), [rewards roadmap](../04-production/rewards-roadmap.md), [ADR-0010](../05-decisions/ADR-0010-combat-first-progression.md), [ADR-0012](../05-decisions/ADR-0012-rewards-on-by-default.md), the new [ADR-0013 draft](../05-decisions/ADR-0013-campaign-save.md), [COMPANION-AI-01 work order](companion-ai-01-workorder.md), [COMPANION-AI-02 design](../03-tech/companion-ai-02-donut-autonomy.md), [ADR-0009](../05-decisions/ADR-0009-companion-ai-authority.md), [AUTOPLAY spec section 11](../03-tech/autoplay-01-automated-gameplay-evaluation.md), [CARL-PROG-01](../03-tech/carl-prog-01-floor01-combat-progression.md), [antihero tone](../01-design/antihero-tone.md), [character horizon](../01-design/character-progression-horizon.md) and [rights and release](../04-production/rights-and-release.md).

**Baseline:** `origin/main` at `53d51ddc` (REW-02, #351). The run order is the manifest order of `assets/levels/f01_late/manifest.json`; this document names rooms by id, never by index, so the planned `yard` room (ENEMY-2) does not change any spec here.

## 1. Status audit

| Item | Status on main (`53d51ddc`) | Superseded by CA2? | Exact remaining scope | Recommendation |
| --- | --- | --- | --- | --- |
| **COMPANION 01D** (four orders Focus/Hold/Regroup/Assist, order HUD, D-CTRL binding) | **Not started.** Only the isolated 01C grammar spike (#130, `src/companion/command_input.rs`) exists; no order reaches a scene. | **No.** CA2 (#198..#278) is no-orders autonomy by design ("commands: 01D, owner D-CTRL"); it removes the *need* for orders in normal Floor 1 play but does not implement them. | Everything in the 01D acceptance: the order state machine wired into the director, the four orders, the order HUD, and the L1 contract (O1, D-CTRL), which only the owner can settle on real pads. | **Defer out of the Floor 1 extras** (EXT-Q01). Not dropped: it stays a COMPANION-AI-01 item, gated on owner D-CTRL. Nothing in EXT-1..3 depends on it. |
| **COMPANION 01E** (combat synergy and evaluation) | **Not started as a stage**, but most of its *behaviour* landed through CA2 and PR-A (#250): positioning inside the camera (CA2-A/B), the human-finisher anti-steal claim set (FA-Q34, `CompanionView::reserved`), the `factual` kill policy inside `cf02_free`, boss play under `fa_q02_boss_play` with the boss-kill glance (CA2-Q35 / FA-Q06), and the CA2 metrics harness `cf02_free_fixtures::autonomy_metrics` (M1..M16). | **Partly.** The behavioural half is superseded by CA2/PR-A. The evaluation half (the `never` vs `factual` comparison on AUTOPLAY-02a, the D-KILL recommendation) and the ordered comparison are not. | (a) A kill-policy selector so one build runs each profile under `never` and `factual`; (b) the `never` vs `factual` comparison on 02a with all arms under `cf02_rules`; (c) kill-attribution metrics (`ai_indirect_kills`, steals, CA-29 CINE check, boss glance check) and the mechanical D-KILL recommendation; (d) the `empty_press` check after the biscuit. The CA-37 AI Carl push kick and the CA-20 predicted-indirect-kill penalty are proposed to move to the AI Carl `brawler` work order (EXT-Q09, on the owner list). The ordered half is deferred with 01D (EXT-Q03). | **Merge the remainder into EXT-1B.** Defer the ordered half with 01D; CA-37/CA-20 leave Floor 1 pending the owner's answer to EXT-Q09. |
| **AUTOPLAY 02a-C** (party metrics, `combat-party-v1` reward, `autoplay-episode/2` replay, eval CLI, evidence) | **Open.** `PARTY_REWARD_PENDING = "pending-02a-c"`, `PartyAutoplayEnv::step` returns no reward, `src/bin/autoplay.rs` rejects `--out` for `party_solo`. | No (CA2 does not touch AUTOPLAY). | Full AP-Q30..AP-Q33 scope plus the eval CLI and evidence (section 3.1). | **Execute in EXT-1A.** |
| **AUTOPLAY 02a-D** (`cf02_assist`, `companion_v0_*`, `CompanionEvent` counts) | **Open, now unblocked.** `COMPANION_IDS = [follow_and_jump_bot]`; the three planned ids return `UnsupportedCompanion`. Conflict 5 (`cf02_rules` rejected in `party_solo`) can be lifted: `PartyFixtureSim::from_parts` with `CombatState::with_cf02()` exists, and `take_companion_events` drains the events. | No. CA2 adds a fourth profile set (`cf02_free`) that 02a-D must also cover. | Registry ids for `cf02_assist`, `companion_v0_never`, `companion_v0_factual`, `cf02_free`, `cf02_free_never`; `cf02_rules = true` in `party_solo`; `CompanionEvent` counts in the party metrics (section 3.1). | **Execute in EXT-1A, grouped with 02a-C.** |
| **AUTOPLAY 02a-E** (optional Python adapter for the party env) | Not started; optional in the AUTOPLAY spec. 01C PPO stays optional (REW-09A). | n/a | The Python bridge for `party_solo`. | **Drop for Floor 1** (EXT-Q02). No EXT stage needs RL; the comparison runs on the native bots. |

## 2. Stage split, order and effort

Two lanes at most (plan section 5). Effort is the estimated size of one Sonnet execution session, including tests and evidence, before review.

| Stage (one PR each) | Content | Deps | Lane | Effort |
| --- | --- | --- | --- | --- |
| **EXT-1A** | AUTOPLAY 02a-C + 02a-D, the kill-policy selector | main as of `53d51ddc` | A | **L** (about 1 day; roughly 1.5k to 2.5k lines with tests) |
| **EXT-1B** | COMPANION 01E remainder (comparison, D-KILL report) + the REW-09B AI-synergy rows | EXT-1A; the AI rows also need REW-D (the intensity profiles and the report harness) | A | **M** (about half a day to 1 day) |
| **EXT-3** (runs first in lane B) | REW-06 + REW-07 + the lore data file | REW-D merged (owner schedule, roadmap section G), which implies REW-B (the REW-03 snapshot, `StageCleared`, `FloorExited`, `--f01-rewards`) and REW-C (the floor-modifier catalogue, cap and replacement prompt) | B | **L** (about 1 to 1.5 days) |
| **EXT-2** (runs second in lane B) | CAMPAIGN-SAVE-01 (ADR-0013 lands with it) + REW-08 | EXT-3 merged (owner schedule: the save after REW-06/07) | B | **M-L** (about 1 day) |
| **EXT-DOCS** | Backlog batch, roadmap ledger rows, playtest packet (owner lore-review list, game-feel list, D-KILL question) | all of the above merged | orchestrator | **S** (1 to 2 hours) |

EXT-Q37 records the order: lane B follows the owner's schedule in roadmap section G, so the sponsors (EXT-3) run first, after REW-D, and the save plus REW-08 (EXT-2) run after them. The stage numbers are labels, not the order. EXT-3 therefore carries its floor-scoped state in the REW-03 snapshot and clears it at `FloorExited` without a save; EXT-2 then adds the save round trip for that state, `cross_floor`, and the save test of the `story_capability` fixture path. EXT-1A can start immediately, in parallel with the REW-B..REW-D lane.

Every EXT stage obeys the common rules: the `rewards=off` pin of fixtures and goldens (ADR-0012, REW-AD-SCRIPTED) keeps every existing golden byte-identical; each new behaviour is gated (rewards switch, profile id or flag) and on by default only where ADR-0012 says so; full local check list before merge (speed mode).

## 3. EXT-1: AUTOPLAY-02a remainder, COMPANION 01E remainder, REW-09B AI rows

### 3.1 EXT-1A: 02a-C and 02a-D

**Goal.** `party_solo` episodes with every companion profile, under `cf02_rules`, producing party metrics, a reward, a `/2` replay and an eval report.

**Files.** `src/autoplay/party/{mod,scenario,env,metrics}.rs` (new `metrics.rs`), `src/autoplay/{config,eval,replay}.rs` (additive), `src/bin/autoplay.rs`, `assets/data/autoplay/reward_profiles_party_v1.json` (new), `src/companion/profile.rs` (the selector), `src/main.rs` or the `--companion` parser (two new names), tests.

**Spec.**

1. **Kill-policy selector (EXT-Q04).** Append two variants to `ProfileSetId`: `CompanionV0Factual` (name `companion_v0_factual`) and `Cf02FreeNever` (name `cf02_free_never`).
   - **Stored at load time.** `ProfileSet::set()` returns `&ProfileSet`, so the derived sets must exist: `ProfileFile` gains a `#[serde(skip)]` field `derived: DerivedSets { companion_v0_factual: ProfileSet, cf02_free_never: ProfileSet }`, filled by `from_json` **after** `validate()` passes, as clones of `companion_v0` and `cf02_free` with only `ca19_kill_policy` overridden (`factual` and `never`). `set()` returns `&self.derived.*` for the two new ids. The derived sets are not re-validated by the rule "an enabled autonomy layer needs the factual kill policy" (`profile.rs`, the `cf02_free` validation): `cf02_free_never` exists to measure exactly that rule's alternative, and a test pins that the JSON's own `cf02_free` still must be `factual`. The profile JSON does not change, so `PROFILE_HASH` and every golden stay.
   - **Identity checks.** Add `ProfileSetId::base(self) -> ProfileSetId` (`Cf02FreeNever -> Cf02Free`, `CompanionV0Factual -> CompanionV0`, others unchanged) plus `is_cf02_free(self)` and `is_companion_v0(self)`. Every identity check on `ProfileSetId::Cf02Free` outside `profile.rs` (37 sites at `53d51ddc`, in `combat_scene/companion.rs`, `companion/{director,engage,autonomy}.rs`, `autoplay/party/scenario.rs`, `playtrace/replay.rs`, `bin/floor01_scene.rs` and the fixture modules; list them with `grep -rn 'ProfileSetId::Cf02Free\b' src`) uses `is_cf02_free()` or `base()`, so `cf02_free_never` gets the whole autonomy layer; the same for the 11 `ProfileSetId::CompanionV0` sites. A `match` that must stay exhaustive matches the new variants explicitly. A test runs one `cf02_free` and one `cf02_free_never` party episode with a non-lethal script and asserts identical hashes (only a lethal AI hit may differ).
   - The run and the `--companion` flag accept the two names (owner A/B play, EXT-Q04); the default stays `cf02_free`.
2. **Registry (EXT-Q06).** `COMPANION_IDS` becomes, in this order: `follow_and_jump_bot`, `cf02_assist`, `companion_v0_never`, `companion_v0_factual`, `cf02_free`, `cf02_free_never`; `PLANNED_COMPANIONS` is removed. `roster_for!` instantiates the six `ap2a_*` layouts per id and pins six initial hashes per new id (30 new pins). `party_tuning_hash` tags: the existing 2 (`Cf02Assist`), 3 (`CompanionV0`), 4 (`Cf02Free`), appended 5 (`CompanionV0Factual`) and 6 (`Cf02FreeNever`). The existing `follow_and_jump_bot` pins stay byte-identical.
3. **`cf02_rules` in `party_solo` (EXT-Q05, resolves conflict 5).** `party_solo` accepts `cf02_rules = true`; the env then builds through `PartyFixtureSim::from_parts` with `CombatState::with_cf02()`. With `false`, construction is unchanged (byte-identical hashes). The header and the report label record the value. The test that asserts `cf02_rules = true` is rejected in `party_solo` is inverted on purpose.
4. **Party metrics (AP-Q30, AP-Q31)** exactly as specified, in `src/autoplay/party/metrics.rs`, `ASSIST_WINDOW_TICKS = 90`. Additive fields for 01E (EXT-Q08), per hero: `kills_direct`, `kills_indirect` (AP-Q30), plus team-level `steals` (a companion-credited **direct** kill of an enemy the seat landed a qualifying contribution on inside the assist window), `glances` (from a **new counter**: no glance log exists at `53d51ddc`. `CombatState` gains a diagnostic `glance_log: Vec<GlanceRecord { tick, hero, target, reason: Policy | Claim | Boss }>`, pushed at each strike site where `Glance::apply`, `apply_boss`, `lands` or `boss_lands` returns 0 damage for a spec with damage > 0; `Glance` itself stays pure. The log is never hashed (a test asserts the state hash is identical with the log cleared every tick) and the party env drains it each tick), `boss_ai_kills` (must be 0), `cine_companion_moments` (CINE moments fed by a companion-credited defeat; must be 0), and `CompanionEvent` counts: `presses`, `chain_presses`, `regroups`, `nav_waits`, `goal_changes`, drained with `take_companion_events` after each env tick (never hashed). `solo` metrics, CSVs and `METRICS_SCHEMA = autoplay-metrics/1` stay byte-identical.
5. **Reward (AP-Q32).** The new data file with `sparse-party-v1` and `combat-party-v1` (default) exactly as AP-Q32; `PARTY_REWARD_PENDING` and the placeholder id are removed.
6. **Replay (AP-Q33).** `autoplay-episode/2` header fields as AP-Q33 plus `cf02_rules`; `solo` keeps `/1` byte-identically.
7. **Eval CLI.** `autoplay eval --mode party_solo --seat carl|donut --companion <id> --cf02-rules on|off --policy <bot> --seeds <a..b> --out <dir>`; `--out` is accepted for `party_solo`. Output: per-episode metrics JSON, one CSV per run, a `party_eval.txt` summary. A `compare` subcommand takes several runs and prints the arm table of section 3.2.
8. **Evidence.** One `party_eval.txt` per arm at 4 seeds, and two short GIFs (seat Carl with `cf02_free`, seat Donut with `cf02_free`) at 1x on `ap2a_two_goblins_biscuit`.

**Numeric acceptance.**

- Determinism: 100% of episodes re-simulate from their `/2` replay to the same final party hash; two runs of the same eval produce byte-identical metrics JSON.
- Parity: every existing `solo` output (`/1` replays, `autoplay-metrics/1`, CSVs, the AUTOPLAY baseline) byte-identical; all `follow_and_jump_bot` roster pins unchanged; the AP-Q35 parity tests pass unchanged.
- Attribution invariants on the full 16-seed grid of section 3.2: `kills_direct` of the companion = 0 under both `never` arms (`companion_v0_never`, `cf02_free_never`; `cf02_assist` and `cf02_free` are `factual` in the data, so they may kill); `boss_ai_kills` = 0 and `cine_companion_moments` = 0 under every arm; the companion is never defeated (AP-Q29).
- Throughput: **superseded by EXT-Q44** (adopted in the PR #357 review). The first target was release-mode `party_solo` at least 50% of the `solo` env steps per second; that gate was miscalibrated. The gate now is: the env reaches at least 0.65 of the raw party sim per arm, plus a release floor of at least 200k ticks/s per arm (from `src/autoplay/bench.rs`, like with like), reported in the PR body.

### 3.2 EXT-1B part 1: the COMPANION 01E remainder

**Goal.** The `never` vs `factual` comparison and a mechanical D-KILL recommendation; the owner still decides D-KILL and D-AUTO after play (ADR-0009, O2a/O2b).

**Grid (EXT-Q07).** Arms: `follow_and_jump_bot`, `cf02_assist`, `companion_v0_never`, `companion_v0_factual`, `cf02_free`, `cf02_free_never`, all with `cf02_rules = true`. Seats: `carl` and `donut`. Scenarios: the six combat layouts of the roster, `ap2a_single_goblin`, `ap2a_single_goblin_far`, `ap2a_two_goblins`, `ap2a_two_goblins_wide`, `ap2a_two_goblins_biscuit` and `ap2a_two_goblins_wide_biscuit` (`ap2a_test_empty` is excluded). Seat policies: `approach_and_attack`, `reactive_survivor`, `random_legal`. Seeds: 0..15. Episodes: 6 x 2 x 6 x 3 x 16 = 3456, the v1 default `max_ticks`. A `--quick` variant (seeds 0..3) runs in the local check list; the full grid is run once for the PR and its summary committed under `docs/evidence/f01-extras/` (text only).

**D-KILL seat note (EXT-1A finding).** The D-KILL comparison runs with Carl in the seat. With Donut seated, AI Carl stays passive, so the kill policy of the companion would never be exercised and the `never` and `factual` arms would look alike. The Donut seat stays in the grid for the other columns, but the D-KILL rule of this section reads the Carl seat.

**Report table** (per arm and seat, pooled over scenarios; the D-KILL rule pools both seats and uses only `approach_and_attack` and `reactive_survivor`): success rate, defeat rate, mean clear ticks, seat kill share, companion `kills_direct`, `kills_indirect` (`ai_indirect_kills`), assists each way, `steals` per 100 defeats, `glances`, seat `HeroHurt` per episode, companion presses per minute, regroups per episode.

**D-KILL recommendation rule (EXT-Q08).** Compare `cf02_free` (factual) with `cf02_free_never`, and `companion_v0_factual` with `companion_v0_never`. Recommend `factual` as the default only if, for **both** pairs: (a) factual success rate >= never success rate minus 2 percentage points; (b) `steals` <= 5 per 100 defeats; (c) seat kill share >= 50%; (d) mean clear ticks factual <= never mean clear ticks times 1.05. Otherwise recommend `never`. The report prints each criterion with its value; the recommendation is advice for the owner's D-KILL, not a default change: `cf02_free` keeps `factual` and `companion_v0` keeps `never` until the owner answers.

**`empty_press` after the biscuit (EXT-Q10).** Verify, do not redesign: across the grid (the biscuit layouts `ap2a_two_goblins_biscuit` and `ap2a_two_goblins_wide_biscuit` are the ones where Donut holds the biscuit), AI-started presses that end in `Mana(CastRejected)` = 0. If the count is not 0, route the AI's primary to Swat through the existing `empty_press: "swat"` route when `unlocked && !can_start_cast`, add a fixture, and report the before/after count.

**Not in this stage (EXT-Q03, EXT-Q09).** No ordered comparison and no order metrics (deferred with 01D); no AI Carl push kick and no predicted-indirect-kill penalty (proposed for the AI Carl `brawler` work order, on the owner list). The 01E report says so in its first lines. CPU profiling: report the director's mean and p99 microseconds per tick on the grid (no gate).

**Acceptance.** The report exists and is reproducible (same numbers twice); all section 3.1 invariants still hold; no golden changes (the selector variants are new ids only).

**Result (EXT-1B part 1; D-KILL owner decision pending).** `autoplay companion-report` runs the grid; the full 3456-episode report, the owner's D-KILL report and the throughput check are in [`docs/evidence/ext-1b/`](../evidence/ext-1b/README.md). The mechanical recommendation of the Carl-seat reading is `factual`, with the caveats of the D-KILL report; `empty_press` after the biscuit needed no change (0 AI dry presses). EXT-Q45 to EXT-Q47 record the readings taken. The reward and AI-synergy rows are part 2 (section 3.3), which has its own seam: the `rewards` switch of the `party_solo` env and the `ai_synergy` section of `rewards_report`.

### 3.3 EXT-1B part 2: the REW-09B AI-synergy rows

**Goal.** The AI rows that REW-D could not run (ESC-5): does a companion farm, dominate or double-pay rewards?

**Spec (EXT-Q11).** Add `rewards: off|on|<intensity id>` to the `party_solo` config (default `off`, REW-AD-SCRIPTED); the intensity ids are REW-D's two profiles. The party env reads `RewardDiagnostics` (privileged, report only) and never feeds reward state into ObservationV2 or the policy reward. Grid: arms `cf02_free` and `cf02_free_never`, seats `carl` and `donut`, the six combat layouts of section 3.2, policies `approach_and_attack`, `reactive_survivor`, plus REW-09A's `jab_farm` and `kick_farm` anti-farm bots on the seat, seeds 0..15, each under `off` and both intensities. Results go into the `rewards_report` output as a new `ai_synergy` section (schema field appended, the existing sections byte-identical).

**Numeric acceptance (hard gates, the PR fails if any is broken).**

- `ai_only_momentum_grants` = 0 (no grant from a chain whose every link was `SourceAuthority::Companion`).
- `duplicate_payouts` = 0 and team grants per defeated target <= 1 (`rwd_ai_assist_no_double_pay`).
- Credit stays factual: no momentum grant is ever credited to a companion-driven hero, and no fact whose `source` is `Companion` earns a notoriety point (EXT-Q24). Whether an AI setup may earn the human helper a notoriety point waits on the owner's REW-Q10 answer; until then it earns none.

**Numeric targets (reported; a miss is a finding for the orchestrator, not a retune in this PR).**

- Seat success rate with rewards on >= off minus 5 percentage points, per arm and seat.
- Seat passivity: share of seat ticks with a neutral action, on <= off plus 5 percentage points.
- Companion share of awarded style points <= 50% under `cf02_free` (the "AI dominates" stop trigger of roadmap section E).
- Anti-farm: `jab_farm` and `kick_farm` momentum grants per minute with rewards on <= the REW-09A solo baseline for the same bot.

**Result (EXT-1B part 2; REW-Q10 open, game feel pending).** `rewards_report --ai-synergy` runs the grid on the `party_solo` env and appends the `ai_synergy` section to the rewards report (the existing sections keep their bytes; with the section only the one `not_measured` line it answers is dropped). `party_solo` takes `rewards: off|on|<intensity id>` (`RewardsMode`, default `off`); the env exposes `reward_diagnostics()` and `synergy_stats()` as privileged accessors and nothing of the rewards reaches ObservationV2 or the policy reward (a bit-for-bit test and a source scan). The farm bots are `FarmBot` seat policies (REW-09A's loops as ActionV1), outside `BOT_IDS`. Evidence, the gates, the targets and the throughput are in [`docs/evidence/ext-1b/`](../evidence/ext-1b/README.md#ext-1b-part-2-the-rew-09b-ai-synergy-rows); EXT-Q58 to EXT-Q61 record the readings taken.

## 4. EXT-2: CAMPAIGN-SAVE-01 and REW-08

### 4.1 CAMPAIGN-SAVE-01

The contract is [ADR-0013](../05-decisions/ADR-0013-campaign-save.md) (proposed, adopted by the orchestrator under the design-defaults directive). This section is its execution checklist.

**Files.** New `src/campaign_save.rs` (pure, Bevy-free: schema types, `to_json`, `from_json`, `migrate`, `cross_floor`, `launch_args`), `src/f01_run.rs` (write at the save points, `--continue`, `--save-dir`, `--no-save`; `relaunch_argv` forwards `--no-save` and `--save-dir`), `src/bin/floor01_scene.rs` (`Args::save_enabled()`), `src/lib.rs` (module), the PLAYTRACE session header (records `campaign_rewards`, section 4.2), every game-launching script (below), `AGENTS.md` and `docs/07-agents/agent-orchestration.md` (the fail-closed shell line), tests, `assets/data/gameplay/campaign_save_fixtures/` (committed example saves, section 4.1 tests).

**Save points (EXT-Q13).** After the room-clear decision of `f01_run::on_exit` picks `NextStep::Room(next)`: position `room_entry` of `next`. After `NextStep::FloorEnd`: position `floor_complete`. Never mid-room, never on death or restart.

**When saves are written (EXT-Q14, ADR-0011's live-input scope).** Only a live-input, non-scripted `--f01-run` session writes. `Args::save_enabled()` is `self.live_input() && !self.no_save && env FLOORBREAK_SAVE != "off"`, where `live_input()` is the existing PLAYTRACE predicate of `src/bin/floor01_scene.rs` (PT-Q12: false for headless, `--replay`, freeze, a scenario, a party fixture, a fixture without `--manual`, the autopilot, `--exit-after-ticks` other than a live room exit, and captures). `--save-dir` only moves the directory; it never makes a scripted run write. Fixtures, autoplay, PLAYTRACE replays, pilots, the smoke and captures never write a save and never read the default directory. Tests exercise file I/O through the pure module with a temporary directory.

**Fail closed everywhere (EXT-Q14).** `--no-save` and `FLOORBREAK_SAVE=off` both disable writing. EXT-2 makes them mandatory outside a human's own play:
- `AGENTS.md` (the agent-shell line) and `docs/07-agents/agent-orchestration.md` ("Fail closed in every shell") gain `FLOORBREAK_SAVE=off` next to `FLOORBREAK_AUDIO=off`, and the orchestrator's brief template carries it;
- every script under `scripts/` that launches a game binary (`grep -lE 'floor01_scene|f01-run' scripts/`: the CI scripts `ci_floor01_*.sh`, every `make_*_evidence.*` and capture script, `replay_session_pinned.sh` and the rest of that list) exports `FLOORBREAK_SAVE=off` at its top and passes `--no-save` to each `floor01_scene` call;
- a test (`tests/test_scripts_no_save.py`) lists those scripts and fails if one lacks `FLOORBREAK_SAVE=off`.

**Location and slot (EXT-Q12).** One slot, `slot0.json`, in `$XDG_DATA_HOME/dungeon-floorbreak/saves/`, falling back to `$HOME/.local/share/dungeon-floorbreak/saves/`; `--save-dir <dir>` overrides. Atomic write: `slot0.json.tmp`, flush and sync, rename. Before the first write of a new run, an existing `slot0.json` is renamed to `slot0.prev.json` (one backup, replaced each new run).

**Resume (EXT-Q15).** `floor01_scene --scene f01_late --f01-run --continue` reads the slot, migrates it, and builds the exact argv that `relaunch_argv` would have built for `position.room` (`--f01-room`, `--f01-carry`, `--f01-rewards`, `--f01-run-tally`, `--f01-audience`, and the stored gameplay flags), then launches as a relaunch does. `--continue` with no slot prints `no campaign save; starting a new run` and starts room 0. `floor_complete` with no next floor shows the existing floor-end panel.

**Gameplay flags (EXT-Q18).** The save stores the allowlist of sim-affecting flags the run was launched with: `--companion <id>`, `--no-rewards`, `campaign_rewards` (section 4.2) and the story-flag switches the run passes. The command line of `--continue` may not change them (a conflicting flag prints a warning and the saved value wins), so a resumed room is the same simulation.

**Tests and numeric acceptance.**

- `save_never_written_by_scripted_runs`: `save_enabled()` is false for each scripted mode listed above, for `--no-save` and for `FLOORBREAK_SAVE=off`, and true only for a plain live `--f01-run`; an integration run of the headless `--f01-run` smoke and of the autopilot with `XDG_DATA_HOME` pointed at an empty temporary directory leaves that directory empty.
- `continue_parity`: for every listed room, the state hash after 600 ticks of a fixed scripted input is identical when the room is launched by `relaunch_argv` and by `--continue` from a save written at that boundary (20 rooms today, 100%; the first draft of this section said 19).
- Every existing golden and fixture byte-identical (no fixture writes or reads a save).
- Migration: the committed `v1_room_entry.json`, `v1_floor_complete.json` and `v1_unknown_rewards_version.json` load; a `version: 99` file is refused and never overwritten by `--continue` (a new run backs it up as `slot0.v99.bak` before writing).
- Corruption: a truncated file, a bad JSON and an unknown capability id each produce a one-line error and no crash; `--continue` then refuses with a message, it never silently starts a new run over the file.
- `rwd_stage_to_floor_reset`: after `cross_floor`, the floor modifiers, momentum, pending sponsor receipts and supplies, notoriety and the audience carry are gone; every ledger capability and receipt remains (property test over 256 random ledgers and floor sections).
- The save file contains no absolute path, user name or host name (test on a written file).

**Result (EXT-2a, PR number in the stage report; merged status below).** The core of this section is implemented; REW-08 (4.2) is EXT-2b. Split adopted as EXT-AD-SPLIT2.
- **Code:** `src/campaign_save.rs` (schema v1, `parse`, `to_json`, `migrate`/`MIGRATIONS` (none yet), `cross_floor`, `launch_args`, `read_slot`, `write_slot`, the XDG directory rule), `src/f01_run.rs` (`RunBoundary` on `RoomFacts`, `--continue` dropped by `relaunch_argv`, the three flag constants), `src/bin/floor01_scene.rs` (`--no-save`, `--save-dir`, `--continue`, `Args::save_enabled_with(env_off)` (the no-argument form of the spec is this with the environment switch read once by `save_env_off()`), the write at the save points, `run_continue`).
- **Floor-scoped fields are table rows.** `FLOOR_FIELDS` has one row per floor-scoped field of `FloorSection` (the reward snapshot, which holds the floor modifiers, the offers and the momentum; the tally; the audience carry). **EXT-3 keeps the sponsor state (pending receipts, supplies, notoriety) inside the rewards snapshot, so it needs no new `FloorSection` member and no `FLOOR_FIELDS` row**: `cross_floor` already drops it with the snapshot. A future floor-scoped value that lives outside the snapshot is one member plus one row, and the `rwd_stage_to_floor_reset` property test (which asserts the row count equals the section's field count) fails until the row exists. **The second of EXT-2a and EXT-3 to merge regenerates the save fixtures** (`CAMPAIGN_SAVE_WRITE_FIXTURES=1 cargo test --lib the_committed_example_saves_are_current`), because the reward snapshot's carry changes with the sponsor state.
- **Fixtures:** `assets/data/gameplay/campaign_save_fixtures/` (`v1_room_entry.json`, `v1_floor_complete.json`, `v1_unknown_rewards_version.json`), generated by the unit test `the_committed_example_saves_are_current` (rewritten only with `CAMPAIGN_SAVE_WRITE_FIXTURES=1`).
- **`continue_parity`** (`tests/campaign_save_cli.rs`): 20 of 20 listed rooms give the same smoke state hash and the same report by `relaunch_argv` and by `--continue` through a real slot file.
- **Fail closed:** `FLOORBREAK_SAVE=off` is exported at the top of every script that names `floor01_scene` or `f01-run` (72 shell and 19 Python scripts, 91 in all) and every shell call of the binary through `"$bin"`, `"$BIN"` or the debug path passes `--no-save` (`tests/test_scripts_no_save.py`, run by the floor01-scene workflow). The one exception is `replay_session_pinned.sh`, which runs an older pinned build that does not know the flag and relies on the environment switch alone.
- **Not in this stage:** `campaign_rewards` is stored in `gameplay_flags` (always `false`) so EXT-2b needs no schema change; its PLAYTRACE header field, its gate and the `TABLE_HASH` re-pin are EXT-2b's. No sponsor field exists yet.

### 4.2 REW-08: one story-earned persistent enhancement

**Pattern.** A named object that improves an existing capability automatically, earned at a fixed story point, stored as one idempotent capability record, surviving floor transitions. No slot, no equip, no sale, no removal, no new input.

**Capability (EXT-Q19).** One new row in `assets/data/gameplay/story_unlocks_v0.json`:

```json
{
  "id": "fist_reinforced_launch",
  "hero": 0,
  "slot": "primary_mod",
  "storage": "ledger",
  "requires": ["fist_reinforced"],
  "enhances": "fist_reinforced",
  "display": "Counterweight strap",
  "cp_q": "EXT-Q19"
}
```

`CapabilityRow` gains the optional `enhances: Option<String>` (`#[serde(default)]`); validation: `enhances` must name a capability of the same hero that is also in `requires`. `SCHEMA_VERSION` stays 1 (additive, defaulted); `TABLE_HASH` is re-pinned. One `notices` row: `{"capability": "fist_reinforced_launch", "text": "COUNTERWEIGHT", "cp_q": "EXT-Q19"}` (13 characters, `NOTICE_MAX_CHARS`). The engine id names the mechanic; the display, notice and blurb are fan-layer text under owner lore review (section 6).

**Mechanic (EXT-Q20).** While the ledger holds `fist_reinforced_launch`, a reinforced haymaker that **pierces a committed attack** (CP-Q40) launches the target instead of staggering it, with the push kick's tuned impulse (`KICK_FEEL` `knock_vx`/`knock_vy`, 100%). The enemy scope is closed:

| Enemy | Committed phase that is pierced | With the record held |
| --- | --- | --- |
| Goblin, Common and Engineer | `committed_swing` (Smear or Impact), the `pierces_commit` path of `Goblin::take_hit_split` and the Engineer's mapping | The landed reaction gets `launch: true` and goes through the existing goblin Launched path (instead of the 28-tick stagger) |
| Tuskling | lunge or strike | `TuskHit.launch = Some((instance, KICK_LAUNCH_VX))` exactly as a push kick builds it, so `Tuskling::hit` records `Kicked`. BOSB-AD8 then applies unchanged: a kicked Tuskling that reaches the Ball of Swine freezes it for 20 ticks with 0 Ball damage. The haymaker deals 1 damage and Tuskling HP is 2, so at full HP the hit is non-lethal and launches; a lethal hit keeps today's death path |
| Llama | none (KC12) | **Unchanged.** A pierced tell keeps `HitReaction::Interrupt` (the stagger, the rush cooldown floor, `LlamaInterrupted`); no launch |
| Every other enemy: trogs, rats, slimes, swarmers, crew, the dozer, the Hoarder, the Juicer, the Ball of Swine, every boss and boss-rules target | — | **Unchanged**; the record is never read for them |

Everything else is unchanged: damage, hit-stop (+1, CP-Q42), the non-pierce haymaker (28-tick stagger), the jab, every kick, the support weight (CP-Q41) and the boss (super armour is never pierced, and the enhancement explicitly never applies to a boss or a boss-rules target). Under `cf02_rules` the launched body produces the existing wall slams and body contacts. Data: two rows appended to `carl_prog_v0.json`, `extq20_pierce_launch: true` and `extq20_pierce_launch_impulse_pct: 100`, `TUNING_HASH` re-pinned.

The combat decision this creates: a haymaker thrown into a wind-up now sends the attacker flying (into a wall or its friends) but gives up the 28-tick stagger and the follow-up jab chain; a haymaker after the swing keeps the stagger. Facing and spacing decide which one Carl wants.

**Gating (EXT-AD-GATE, resolves the review's blocking defect).** Today a trigger's `flag` does not gate arming: `StorySetup::build` arms a trigger when `armed_in` contains the scene and any grant's hero program is on, so a trigger keyed on a reward flag would arm in every fixture where `carl_prog` is on. EXT-2 adds a real gate:

1. `TriggerRow` gains the optional `requires_flag: Option<String>` (`#[serde(default)]`; `deny_unknown_fields` stays). The table gains an optional top-level `gate_flags: [{ "flag", "cp_q" }]` list (`#[serde(default)]`), because `story_flags` rows need a non-empty `heroes` list. Validation: `requires_flag` must name a `gate_flags` row; a gate flag must not also be a `story_flags` row.
2. `build` arms a trigger exactly when `armed_in` contains the scene **and** the hero program is on **and** (`requires_flag` is `None` **or** the enabled flags contain it). Triggers without the field arm exactly as today: the Juicer's `brute_boss_f01_defeated` stays armed for Donut under `donut_prog` alone, and `f01_safe_room_reward_found` stays the one row armed in `RestRefuge`.
3. `SceneKind` gains `RestAftermath` (serde `rest_aftermath`, appended). `f01_rest::story_setup` builds the aftermath room through `donut_prog::story_setup_pin` with `SceneKind::RestAftermath` and its existing pin (today `RestRoom::Camp | RestRoom::Aftermath` both go through `f01_boiler::story_setup`, scene `CfArena`, which arms no trigger); it gains a `campaign: bool` argument that appends `campaign_rewards` to the enabled flags. `rest_camp` stays on `f01_boiler::story_setup`. No existing trigger lists `rest_aftermath` (the table arms only `pile_boss`, `boss` and `rest_refuge`), so the aftermath setup arms only the strap trigger, and only with the gate on; the held capabilities come from the same pin, so the aftermath's held set is unchanged.
4. **`campaign_rewards` is on exactly when rewards are on and the save is enabled** (section 4.1: `Args::save_enabled()`, a live-input, non-scripted `--f01-run` without `--no-save` or `FLOORBREAK_SAVE=off`). `--no-rewards`, `--no-save`, `FLOORBREAK_SAVE=off`, every fixture, pilot, smoke, replay and capture leave it off, so every existing golden stays byte-identical. The PLAYTRACE session header records `campaign_rewards` (appended field) and a replay uses the recorded value, so a live session that earned the strap replays with it.

**Grant point (EXT-Q21).** A zone trigger in `rest_aftermath` (the quiet room after the Juicer, where `fist_reinforced` is already held):

```json
{
  "id": "f01_aftermath_crate_found",
  "kind": "zone",
  "zone": { "hero": 0, "min_x": 900.0, "max_x": 940.0, "min_y": -100000.0, "max_y": 100000.0 },
  "event": null,
  "grants": ["fist_reinforced_launch"],
  "flag": "carl_prog",
  "requires_flag": "campaign_rewards",
  "armed_in": ["rest_aftermath"],
  "cp_q": "EXT-Q21"
}
```

plus the gate flag `{"flag": "campaign_rewards", "cp_q": "EXT-AD-GATE"}` in `gate_flags`. The room's single lane (exit at x 1224) passes the zone. **Exit fallback:** on the room-exit tick, before the carry snapshot is taken, if the trigger is armed and unspent, the scene grants it with source `trigger:f01_aftermath_crate_found:exit` (an AI Carl that was regrouped past the zone still gets it; one receipt either way). The `rest_aftermath` `story_order` row gains the grant `{"capability": "fist_reinforced_launch", "trigger": "f01_aftermath_crate_found"}`; its "grants nothing" status line is updated; `MANIFEST_HASH` re-pinned. **Crate (no new art).** The dressed aftermath room places the existing `ring_crates_b` piece (56x28, already used by the dressed `rest_camp` through the `floor01_ring_camp` atlas) at (896, 532), low in window B3, so the crate sits over the zone. `floor01_aftermath_kit.json` gains the `floor01_ring_camp` atlas reference and a copied piece row (same id and rect) and one placement row. It is static decor, always present (with or without the gate), so the unarmed room looks the same. The kit validator's window rule and torch-clearance tests must pass; the area-camp-01 aftermath stills are regenerated. No route-C key is needed.

**Pins stay unchanged.** The `f01_late_mastery` pin and `Loadout::All` do **not** hold `fist_reinforced_launch`: rows with `enhances` set are campaign records, reachable only through a grant, the run carry or a save. The pin test that counts "every capability" excludes `enhances` rows. So the mastery and bos goldens and every `--f01-loadout all` output stay byte-identical. A new fixture-only pin `ext_enh_held` (scene `f01_late`, holds `fist_reinforced` and `fist_reinforced_launch`) serves the enhancement fixtures; the `ext_enh_*` grant fixtures enable `campaign_rewards` explicitly through a test-only constructor. No existing fixture, pilot or smoke enables it.

**Deliberate re-pins (the only exceptions to byte-identity in EXT-2).**
- `TABLE_HASH` of the story-unlock table: the assert at `src/ball_fixtures.rs:1440` and the PLAYTRACE copy at `src/playtrace/live.rs:175` (new capability row, `enhances`, `requires_flag`, `gate_flags`, the notice and the trigger).
- `MANIFEST_HASH` of the late-run manifest: `src/f01_late.rs:57`, its test, and `src/playtrace/live.rs:371` (the `story_order` grant row).
- The `carl_prog` `TUNING_HASH` (the two `extq20_*` rows).
- The aftermath kit contract (the crate atlas reference, piece and placement) and the regenerated aftermath stills.

Every other hash, golden, fixture output and pin stays byte-identical, and the PR lists each re-pin with its old and new value.

**Tests and numeric acceptance.**

- `ext_enh_pierce_launch_goblin`: a haymaker on goblin attack tick 25 launches the goblin with the push-kick impulse when the record is held; without it the same input staggers for 28 ticks (CP-D's `carl_prog_pierce_goblin` stays byte-identical).
- `ext_enh_pierce_launch_wall`: under `cf02_rules`, the launched goblin hits the wall: exactly one `WallImpact` fact.
- `ext_enh_pierce_launch_tuskling`: a haymaker into a Tuskling lunge with the record held logs `Kicked { launch }`; without it, today's reaction.
- `ext_enh_tuskling_ball`: the launched Tuskling reaching the Ball of Swine freezes it for 20 ticks with 0 Ball damage (BOSB-AD8), with the record; without it, the BOS-B golden is unchanged.
- `ext_enh_llama_unchanged`: a haymaker into a llama tell gives `HitReaction::Interrupt` and the same trace with and without the record.
- `ext_enh_no_boss`: the Juicer's and the Ball of Swine's reactions are identical with and without the record.
- `ext_enh_non_pierce_unchanged`: a haymaker on an idle goblin staggers 28 ticks with the record held.
- `ext_enh_order`: the KR12 story-order test passes with the new grant; no room pin holds the record; a direct launch of any room before `rest_aftermath` never holds it.
- `ext_enh_idempotent`: crossing the zone, restarting, leaving by the exit fallback and continuing from a save each leave exactly 1 receipt for `fist_reinforced_launch`.
- `ext_enh_survives_floor`: after `cross_floor` the record is held.
- `ext_enh_off_no_rewards`: with `--no-rewards`, `campaign_rewards` is off, the strap trigger is unarmed in `rest_aftermath` and nothing is granted.
- `ext_enh_off_no_save`: with rewards on but `--no-save`, `FLOORBREAK_SAVE=off` or any scripted mode, the same.
- `ext_enh_not_in_fixtures`: every existing fixture, pilot, smoke and replay produces no `CapabilityGranted` for `fist_reinforced_launch` and never arms the strap trigger.
- `ext_enh_arming_unchanged`: for every existing trigger, every `SceneKind` and every combination of the existing story flags, the armed set equals today's (a table snapshot taken before the change); this includes `brute_boss_f01_defeated` armed for Donut under `donut_prog` alone and `f01_safe_room_reward_found` in `RestRefuge`. The `rest_aftermath` goldens (`rest_fixtures.rs`) stay byte-identical.
- `ext_enh_requires_flag_validation`: a `requires_flag` naming no gate flag, or a gate flag also listed in `story_flags`, fails validation.
- Run evidence: the smoke is not a live session, so `campaign_rewards` is off there. Instead a pure run-carry test drives the late-run carry from `rest_aftermath` (with `campaign_rewards` on through the test constructor) to `mastery` entry and asserts the record is held, for both seats with `cf02_free`; plus a 1x GIF of the pierce launch from the `ext_enh_held` fixture.

## 5. EXT-3: REW-06 and REW-07 (sponsors)

### 5.1 REW-06: domain-owned notoriety and eligibility

**No numeric audience (EXT-Q23).** Eligibility never reads `AudienceState`, `AudienceView`, `HudRuntime`, a rendered count or `CineAdapter`. Notoriety is computed from the same normalized facts the reward evaluator already produces (`SpectacleFact`, after its dedupe and damping) plus authored story events. The AUDIENCE-01 migration (pure audience scoring, an authoritative projection, digest parity with the observer) is therefore **not** needed and not scheduled; if a later design wants a viewer-count threshold, that migration is its own PR first, with digest parity against the existing observer on every audience fixture.

**Files.** New `src/rewards/notoriety.rs` and `src/rewards/sponsor.rs` (pure), the REW-03 snapshot (`src/rewards/snapshot.rs` from REW-B, version bump with migration), `assets/data/gameplay/rewards_v0.json` (a `sponsors` block, schema 3, `TUNING_HASH` re-pinned), `src/f01_run.rs` (opportunities at stage boundaries), tests.

**Counting rule (EXT-Q24).** A `SpectacleFact` counts one notoriety point for a hero when all hold: its category is not `PlainDefeat`; its awarded points after damping are greater than 0; its `source` is `Human`; the broadcast is live for its room (the room comes after `corral`, `AUDIENCE_UNLOCK_AFTER`); and fewer than 2 facts on the same `target` in the same scope have already counted. Credit goes to the `actor`; a fact whose `source` is not `Human` counts for nobody, so a companion-driven actor never earns a point and its human helper earns none from it either. Whether an AI setup may credit the human helper waits on the owner's REW-Q10 answer (on the owner decision list, section 9). Credit attaches to `HeroId`, never a pad slot.

**Feats (EXT-Q25).** Authored story events count `feat_weight = 4` points for the credited hero, once per floor each: `pile_boss_f01_defeated` and `brute_boss_f01_defeated` (the events of `story_unlocks_v0.json`). An `AnticipationCue`, a viewer spike, a hero defeat, a hurt or any comedic accident counts 0.

**Milestones (EXT-Q25).** Per hero, per floor, each crossed once:

| Id | Points | Distinct counted categories | Receipt |
| --- | --- | --- | --- |
| `n1_noticed` | 8 | 3 | one eligibility receipt for `sponsor_a` |
| `n2_talked_about` | 20 | 4 | one eligibility receipt for `sponsor_b` |

A milestone is checked at `StageCleared` only (never mid-fight). A receipt is `{id, hero, milestone, room, tick}` with `id = fnv1a(floor, hero, milestone)`, so a replay, a restart or a duplicate clear cannot mint a second one.

**Restart and carry (EXT-Q26).** Notoriety and receipts are floor-scoped state in the REW-03 snapshot (version + 1, migration fills them empty) carried on `--f01-rewards`; an attempt restart rolls them back to the room-entry snapshot; `FloorExited` clears them.

**Tests** (REW-06 list): `spn_anticipation_zero`, `spn_humiliation_zero`, `spn_feat_counts_once`, `spn_uncapped_spike_zero` (a scripted audience spike of any size changes no notoriety), `spn_restart_dedupe`, `spn_attention_hero` (which hero's milestone fired, under swap and 2P pad permutation), `spn_ai_only_zero` (a companion-only fact stream never reaches `n1`), `spn_separate_from_momentum` (momentum grants and notoriety points are independent: a stream that earns momentum but no notoriety and the converse). No grant resolves in REW-06; resolution is REW-07, in the same PR.

### 5.2 REW-07: grant resolution

**Opportunities and cooldown (EXT-Q27).** Authored opportunities are the entries of the rest rooms `rest_camp` and `rest_aftermath` (data: `"opportunities": ["rest_camp", "rest_aftermath"]`). `rest_refuge` has none (the broadcast only goes live after `corral`, so no receipt can exist yet). At most one grant per opportunity; at least 3 `StageCleared` combat rooms between two grants (`cooldown_stage_clears = 3`); at most 2 grants per floor for the whole team, in 1P and 2P alike. Delivery happens 60 ticks after the rest room's entry, a room with no enemies, so no grant ever lands during active combat; a pending receipt waits for the next opportunity; receipts still pending at `FloorExited` are dropped and logged.

**Which receipt (EXT-Q28).** When several are pending, the earliest `tick` wins, ties by `HeroId` (Carl first); the others stay pending.

**Categories (EXT-Q29..EXT-Q32).** Each receipt resolves to exactly one result:

| Sponsor | Category | Resolution |
| --- | --- | --- |
| `sponsor_a` | `immediate_supply` | The earning hero's first eligible supply row in order: `sup_quick_fuse` (Carl, requires `special_thrown_charge`), `sup_spark` (Donut, requires `primary_ranged`), else `sup_patch` (either hero). |
| `sponsor_b` | `floor_boon` | The first legitimate, not held, story-allowed floor modifier of the priority list `RF-01`, `RF-03`, `RF-02` (REW-04 ids as REW-C ships them; a row REW-C left disabled is skipped). The boon is resolved on the rest room's **exit panel** (the REW-C card panel family that already offers the stage-clear choice), not mid-room: the CRT notice at delivery announces it, and the panel shows it when the player walks to the exit. If the team holds 2 modifiers, the panel shows REW-C's replacement cards with "keep current" focused; the earning hero's human chooses in 2P; headless and smoke pick "keep current". Keeping current resolves the receipt as `declined` (still its one result). If no modifier is eligible, it falls back to `sponsor_a`'s supply resolution. |
| `sponsor_c` | `story_capability` | Implemented, validated and tested, but **no live row on Floor 1** (EXT-Q32): the only row is the fixture-only `fixture_story_cap` (a generic placeholder capability in a test table), which proves the path calls `UnlockLedger::grant` with source `sponsor:<receipt id>` and is idempotent through the run carry (EXT-2 later adds its save round-trip test). The Floor 1 persistent object reaches the player through the guaranteed story trigger of EXT-2, never through a missable notoriety gate. |

**Supplies (EXT-Q30).** A supply is applied at the start of the next combat room and lasts for that room only; it is carried in the snapshot as `pending_supply {hero, row}`. `sup_patch`: the hero's first damaging hit in that room deals 0 damage but keeps its hurt reaction and knockback (one hit, then gone). `sup_quick_fuse`: Carl's first thrown-charge recharge in that room takes 210 ticks instead of 420 (`cpq19_recharge_ticks`). `sup_spark`: Donut's first Magic Missile in that room costs 0 mana and still respects every story gate. At most one pending supply per hero.

**Co-op attribution and budget (EXT-Q33).** Receipts are per hero; the floor cap of 2 is per team; the 1P and 2P budgets are identical. A supply belongs to the earning hero; a floor boon is team-owned and counts against the REW-04 cap of 2 concurrent modifiers (no separate stack). In solo, the companion never earns a receipt (EXT-Q24), but a supply for the hero the human swapped away from still applies to that hero.

**Presentation (EXT-Q34).** One System CRT notice of 2 lines, each at most 40 characters, from the fan-layer file (section 6): line 1 the sponsor line, line 2 the result (`PATCHED UP`, `SHORT FUSE`, `FREE SPARK`, the modifier name, or `KEPT YOUR OLD TRICKS` for `declined`). No pause and no new HUD element during combat; the only added UI is the floor-boon card set on the existing rest-room exit panel (section 5.2 table). No crate animation in v1. The HUD reads the snapshot only. Validate at 640x360 and 640x400, regular, high contrast and reduced motion.

**Switch (EXT-Q35).** Sponsors follow the rewards switch (ADR-0012): on by default in the run, off with `--no-rewards`, off in fixtures and scripted modes; the story gate (`broadcast_live` after `corral`) is never bypassed.

**Tests and numeric acceptance.**

- `spn_one_result_per_receipt`, `spn_cooldown`, `spn_floor_cap_two` (1P and 2P), `spn_no_grant_in_combat`, `spn_boon_counts_against_cap`, `spn_boon_replacement_keep`, `spn_boon_fallback_supply`, `spn_supply_story_gated` (no `sup_spark` before the biscuit, no `sup_quick_fuse` before the dynamite), `spn_story_cap_fixture_idempotent`, `spn_pending_dropped_at_floor_exit`, `spn_off_switch`.
- Every existing golden byte-identical (rewards pinned off).
- Run numbers from the REW-D harness, 16 seeds, rewards on, reported: grants per floor per policy; the passive and idle policies earn 0 grants; the anti-farm bots earn at most 1 per floor; the scripted style policy earns at least 1 in at least 50% of seeds. The first two are gates; the last is a target (a miss is reported, and the milestone thresholds may then be retuned only within 6..10 points for `n1` and 16..24 for `n2`, recorded in the PR body).
- Screenshots of both notices at 640x360 and 640x400.

## 6. Lore draft (adopted default, owner lore review pending)

**Every name and line in this section is "draft, owner lore review pending".** All of it is original and invented for this project: no franchise names, no quotes, no claim that any of it is book canon. It belongs to the replaceable fan-concept layer: engine data names only the generic ids (`sponsor_a`, `sponsor_b`, `sponsor_c`, `sup_*`, `fist_reinforced_launch`); the names and lines live in one fan-layer file that a release adapter can swap. The names have not been trademark-searched; the owner's lore review covers that.

Tone check against the [antihero rule](../01-design/antihero-tone.md): the sponsors are part of the cruel, trashy show apparatus (rule 4), their gifts are battered and practical (rule 2), and the jokes sit on top of real stakes (rule 5).

| Id | Name | CRT line (at most 40 characters) | Blurb | Review status |
| --- | --- | --- | --- | --- |
| `sponsor_a` | Gutterline Freight & Salvage | `GUTTERLINE FREIGHT: SIGN HERE. OR DON'T.` | A hauling outfit that only turns up after something has been smashed. Its crates arrive dented, late and addressed to somebody else, and it still expects a thank-you on camera. | draft, owner lore review pending |
| `sponsor_b` | Rust Belt Fight Academy | `RUST BELT ACADEMY: LESSON TWO, DUCK.` | A mail-order fighting school whose only instructor has never been photographed standing up. Each sponsored lesson is one trick for one floor, no refunds, and the certificate is printed on a napkin. | draft, owner lore review pending |
| `sponsor_c` | Kettleby Rivet | `KETTLEBY RIVET: IT'LL HOLD. MOSTLY.` | A fastener company that claims to hold the whole dungeon together. Its warranty is void on contact with goblins, fire, water, Tuesdays and the customer. | draft, owner lore review pending |
| `fist_reinforced_launch` | Counterweight strap (notice `COUNTERWEIGHT`) | `KETTLEBY RIVET: IT'LL HOLD. MOSTLY.` then `COUNTERWEIGHT STRAP FITTED` | A crate turns up in the wrecked gym with the wrong name stencilled on the lid. Inside: a greasy leather strap sewn full of lead shot and three bent rivets. Bolted round the gauntlet's wrist, it makes a punch thrown into somebody's wind-up land like a slammed car door. Nobody signs for it. Somebody up there is counting on a highlight. | draft, owner lore review pending |
| `sup_patch` | Patch (result `PATCHED UP`) | sponsor line, then `PATCHED UP` | A roll of tape, a staple gun and a note that says "smile". Good for exactly one bad decision. | draft, owner lore review pending |
| `sup_quick_fuse` | Short fuse (result `SHORT FUSE`) | sponsor line, then `SHORT FUSE` | A coil of fuse cord cut far too short, with a sticker promising it is "probably regulation". | draft, owner lore review pending |
| `sup_spark` | Free spark (result `FREE SPARK`) | sponsor line, then `FREE SPARK` | A tin of something fizzy that tastes like a battery. One spell on the house. | draft, owner lore review pending |
| `declined` | (result `KEPT YOUR OLD TRICKS`) | sponsor line, then `KEPT YOUR OLD TRICKS` | The lesson goes in the bin, unopened. The sponsor will remember that. | draft, owner lore review pending |

The REW-08 object is framed as a `sponsor_c` delivery for flavour only: mechanically it is the guaranteed story trigger of EXT-2 and needs no notoriety.

**Data file (EXT-3 commits it; EXT-2 appends the `fist_reinforced_launch` entry).** `assets/data/fan_layer/sponsors_f01_v0.json`, loaded by the presentation layer only (never hashed, never read by the sim):

```json
{
  "schema_version": 1,
  "layer": "fan_concept",
  "review": "draft, owner lore review pending",
  "provenance": "Original draft text by Claude Opus for docs/07-agents/f01-extras-workorder.md section 6. Not book canon, no franchise names or quotes, not trademark-searched. Replaceable by a release adapter.",
  "entries": [
    { "id": "sponsor_a", "name": "Gutterline Freight & Salvage", "crt_line": "GUTTERLINE FREIGHT: SIGN HERE. OR DON'T.", "review": "draft, owner lore review pending" },
    { "id": "sponsor_b", "name": "Rust Belt Fight Academy", "crt_line": "RUST BELT ACADEMY: LESSON TWO, DUCK.", "review": "draft, owner lore review pending" },
    { "id": "sponsor_c", "name": "Kettleby Rivet", "crt_line": "KETTLEBY RIVET: IT'LL HOLD. MOSTLY.", "review": "draft, owner lore review pending" },
    { "id": "fist_reinforced_launch", "name": "Counterweight strap", "crt_line": "COUNTERWEIGHT STRAP FITTED", "review": "draft, owner lore review pending" },
    { "id": "sup_patch", "name": "Patch", "crt_line": "PATCHED UP", "review": "draft, owner lore review pending" },
    { "id": "sup_quick_fuse", "name": "Short fuse", "crt_line": "SHORT FUSE", "review": "draft, owner lore review pending" },
    { "id": "sup_spark", "name": "Free spark", "crt_line": "FREE SPARK", "review": "draft, owner lore review pending" },
    { "id": "declined", "name": "Declined", "crt_line": "KEPT YOUR OLD TRICKS", "review": "draft, owner lore review pending" }
  ]
}
```

The blurbs stay in this document and in the playtest packet's lore-review list (EXT-DOCS); the game shows only the CRT lines in v1. A test asserts every `crt_line` is at most 40 characters, every entry carries the review marker, and every engine id it names exists in the engine data.

## 7. Questions and adopted values (EXT-Q*)

All are orchestrator-adopted defaults (design-defaults directive); the owner may change any value in a follow-up PR.

| ID | Question | Adopted value (recommended default) |
| --- | --- | --- |
| EXT-Q01 | 01D in the Floor 1 extras? | Deferred: not superseded, needs owner D-CTRL on real pads; stays a COMPANION-AI-01 item |
| EXT-Q02 | 02a-E Python adapter? | Dropped for Floor 1 |
| EXT-Q03 | The ordered half of 01E? | Deferred with 01D (not dropped); 01E reports no-orders numbers only, and the ordered half runs when 01D ships |
| EXT-Q04 | Kill-policy selector shape | Two appended `ProfileSetId` variants (`CompanionV0Factual`, `Cf02FreeNever`) overriding only `ca19_kill_policy`; profile JSON and `PROFILE_HASH` unchanged; both names accepted by `--companion` |
| EXT-Q05 | `cf02_rules` in `party_solo` | Allowed through `from_parts` + `with_cf02()`; all comparison arms run with it on; `false` keeps today's construction |
| EXT-Q06 | 02a companion registry | Six ids in the order of section 3.1; tags 5 and 6 appended |
| EXT-Q07 | Comparison grid | 6 arms x 2 seats x 6 layouts x 3 bots x 16 seeds (3456 episodes); `--quick` 4 seeds |
| EXT-Q08 | D-KILL recommendation rule and the new metrics | Criteria (a)..(d) of section 3.2; `steals`, `glances`, `boss_ai_kills`, `cine_companion_moments`, `CompanionEvent` counts |
| EXT-Q09 | CA-37 AI Carl push kick and the CA-20 predicted-indirect-kill penalty | Proposed to move to the AI Carl `brawler` work order (which also owns the speed guard); not in Floor 1. On the owner decision list (section 9) |
| EXT-Q10 | `empty_press` after the biscuit | Verify AI dry presses = 0; route to Swat only if not |
| EXT-Q11 | REW-09B AI rows | Arms `cf02_free` / `cf02_free_never`; gates and targets of section 3.3 |
| EXT-Q12 | Save location and slot | One slot under `$XDG_DATA_HOME/dungeon-floorbreak/saves/`; atomic write; one `.prev` backup |
| EXT-Q13 | Save points | Room exit to the next room, and floor complete; never mid-room |
| EXT-Q14 | Who writes saves | Live-input, non-scripted `--f01-run` only (ADR-0011 scope, `live_input()`); `--save-dir` moves the directory only; `--no-save` and `FLOORBREAK_SAVE=off` disable writing and are mandatory in every script, check, evidence capture and agent run; a test proves scripted and autopilot runs never write |
| EXT-Q15 | Resume UX | `--continue`; a new run backs up and overwrites; no title menu in v1 |
| EXT-Q16 | Version policy | Integer `version`, chained migrations, refuse newer, floor section reset on an unknown floor-snapshot version (ADR-0013) |
| EXT-Q17 | What crosses a floor | The ledger (capabilities and receipts) and `floors_completed` only (ADR-0013) |
| EXT-Q18 | Gameplay flags in the save | Allowlist (`--companion`, `--no-rewards`, `campaign_rewards`, the story-flag switches); the saved value wins on `--continue` |
| EXT-Q19 | Capability record model | A ledger capability row with optional `enhances`; the record is the ledger receipt; schema version stays 1 |
| EXT-Q20 | REW-08 mechanic | Pierce-launch on the reinforced haymaker, push-kick impulse at 100%; goblins (Common, Engineer) and Tusklings only (Tuskling via `TuskHit.launch`, so BOSB-AD8 applies); llamas keep the KC12 Interrupt; never on bosses or any other enemy |
| EXT-Q21 | REW-08 grant point | Zone trigger in `rest_aftermath` x 900..940 with an exit fallback, armed only under the gate flag `campaign_rewards` (EXT-AD-GATE); the existing `ring_crates_b` prop at (896, 532) marks it; mastery pin and `Loadout::All` unchanged |
| EXT-AD-GATE | How a reward-only trigger is gated | Optional `TriggerRow.requires_flag` naming a `gate_flags` row; new `SceneKind::RestAftermath`; `campaign_rewards` = rewards on and save enabled; off in `--no-rewards`, `--no-save` and every fixture; triggers without the field arm exactly as today |
| EXT-Q22 | A Donut persistent object on Floor 1? | No; one object (Carl) keeps the budget small |
| EXT-Q23 | Numeric audience threshold? | No; AUDIENCE-01 migration not scheduled |
| EXT-Q24 | Notoriety counting rule | Section 5.1: non-plain, awarded > 0, human source, broadcast live, at most 2 per target; no helper credit (waits on REW-Q10) |
| EXT-Q25 | Feats and milestone thresholds | Feat weight 4; `n1` 8 points / 3 categories, `n2` 20 points / 4 categories |
| EXT-Q26 | Notoriety scope | Floor-scoped, in the REW-03 snapshot, rolled back on restart |
| EXT-Q27 | Opportunities and cooldown | `rest_camp`, `rest_aftermath`; cooldown 3 stage clears; 2 per floor per team; delivery 60 ticks after entry |
| EXT-Q28 | Pending receipt order | Earliest tick, then Carl first |
| EXT-Q29 | Sponsor to category mapping | `sponsor_a` supply, `sponsor_b` floor boon (fallback supply), `sponsor_c` story capability |
| EXT-Q30 | Supply rows and numbers | `sup_patch` (one 0-damage hit), `sup_quick_fuse` (210 instead of 420 ticks once), `sup_spark` (one free missile); next combat room only |
| EXT-Q31 | Floor boon choice | Priority list RF-01, RF-03, RF-02; resolved on the rest room's exit panel (REW-C panel family); at cap the replacement cards with "keep current" focused; headless keeps |
| EXT-Q32 | Live `story_capability` sponsor row on Floor 1? | None; fixture-only row; the Floor 1 object comes from the EXT-2 story trigger |
| EXT-Q33 | Co-op attribution and budget | Per-hero receipts, team cap 2 per floor, same budget in 1P and 2P |
| EXT-Q34 | Sponsor presentation | Two CRT lines, at most 40 characters each, no pause, no new HUD element during combat; the boon uses the exit panel |
| EXT-Q35 | Sponsor switch | Follows the rewards switch (ADR-0012); story gate never bypassed |
| EXT-Q36 | Lore names and lines | The section 6 draft, owner lore review pending |
| EXT-Q37 | Stage order | Lane A: EXT-1A then EXT-1B; lane B: EXT-3 (sponsors, after REW-D) then EXT-2 (save + REW-08), as the owner scheduled in roadmap section G; EXT-DOCS last |
| EXT-Q38 | The selector's identical-hash acceptance (raised by EXT-1A) | The `CompanionRuntime` hash block mixed `set as u64`, so `cf02_free` and `cf02_free_never` could never hash alike. It now mixes `set.base() as u64`: the three data sets keep their value (every existing golden and hash is unchanged) and a selector variant hashes as its base. The director also reads the policy *before* a press (it skips a press that would be lethal under `never`), so the two arms are identical only until an enemy is weak enough for an AI hit to be lethal (an earlier hit on it), not only until a glance; the test pins the non-lethal script and the "no divergence before any enemy was hit" property **Adopted (orchestrator), PR #357 review.** |
| EXT-Q39 | Where the glance log lives, and the name collision (EXT-1A) | The diagnostic `glance_log` is a field of `CompanionRuntime` (a member of `CombatState`, unhashed, kept across an attempt reset like the event log) and is drained through `CombatState::take_glances()`; the strike sites are the Carl goblin and llama group, the Carl boss and slot sites, and Donut's pounce, swat, missile and boss sites. `steals` equals `companion_direct_kills_after_seat_contribution` (same definition in AP-Q30 and section 3.1); the per-hero `glances` is the `DonutGlance` count of AP-Q30 and the team-level `glances` is the kill-policy log (the two live in different objects) **Adopted (orchestrator), PR #357 review.** |
| EXT-Q40 | Pins under `cf02_rules = true` (EXT-1A) | The 30 new pins are the `cf02_rules = false` pre-entry hashes (the companion is not part of the pre-entry state, so they equal the six `follow_and_jump_bot` pins, as pinned literals per id). A `cf02_rules = true` run has no roster pin: its fresh hash is recorded in the `/2` header and compared by `verify`; the env skips only the pinned comparison for it **Adopted (orchestrator), PR #357 review.** |
| EXT-Q41 | Eval CLI details (EXT-1A) | `eval` is a new subcommand next to `evaluate`; `--companion` is its flag (`run` and `list-scenarios` keep `--companion-profile`); `--seeds a..b` is inclusive; `--cf02-rules` defaults to `on` (EXT-Q05); one run is one arm and one seat, so "one `party_eval.txt` per arm" is 12 files (6 arms x 2 seats), and `compare --runs DIR,DIR` reads each run's `party_arm.json` **Adopted (orchestrator), PR #357 review.** |
| EXT-Q42 | The GIF path (EXT-1A) | There was no way to render a `party_solo` episode in the Bevy window. Adopted: a presentation-only `floor01_scene --autoplay-replay FILE.jsonl` flag that rebuilds a party fixture from a `/2` artifact (the recorded slot-0 actions as holds; the roster's companion tuning and Donut setup) and runs it through the existing `--party-fixture` capture path; the evidence checks the headless hash of the last tick against the artifact's own final checkpoint. Limit: only `cf02_rules = false` artifacts (the window's combat builder has no `with_cf02()` path for a party fixture, and a `cf02_` name prefix gives only part of that state), so the two GIFs show the pinned `cf02_rules = false` construction while every eval arm runs with it on; a cf02-on viewer is a follow-up (propose: a `with_cf02()` hook in the window and headless party-fixture builders) **Adopted (orchestrator), PR #357 review.** |
| EXT-Q43 | Identity-check sweep (EXT-1A) | The counts of 37 and 11 sites were mostly constructors, `.set(...)` lookups and test fixtures; the only identity checks outside `profile.rs` are the autoplay tuning tag (explicit tags 5 and 6 added) and the name parsers (`--companion`, the playtrace `companion` flag, now `ProfileSetId::from_name`). Every behavior of the autonomy layer reads the set's data, so the selector variants get the whole layer without a rewrite **Adopted (orchestrator), PR #357 review.** |
| EXT-Q44 | The throughput acceptance (raised by EXT-1A, adopted in the PR #357 review) | **Adopted (orchestrator), PR #357 review.** The target "`party_solo` at least 50% of the `solo` env steps per second" was miscalibrated: the raw party sim alone (two heroes, the follower bot or the companion AI, the nav graph and `flat_span`) runs at 0.14 to 0.57 of solo, and the harness costs about 7% (perf), so no harness could reach 50%. Measured in release on the layout-matched pair (`ap2a_two_goblins_wide` against `ap_two_goblins_wide`, seat Carl, `cf02_rules` on): ratio to solo 0.35 (`follow_and_jump_bot`), 0.13 to 0.28 (the AI arms); the env keeps 0.69 to 0.96 of the bare `PartyFixtureSim::step_slots` it wraps. **The new gate:** the env reaches at least **0.65 of the raw party sim per arm**, plus a **release floor of at least 200k ticks/s per arm**. The bench compares like with like (the `cf02_rules` setting, `cf02` on, is the same on both sides). The owner may restore a solo ratio as a gate and take the AI-step cost as a COMPANION work order |
| EXT-Q45 | Which seat the D-KILL rule reads (raised by EXT-1B part 1) | Section 3.2 says the rule "pools both seats" while the batch-21 note says it reads the Carl seat. Conservative reading adopted: **the Carl seat decides** (with Donut seated the `cf02_*` sets keep AI Carl passive, so the two kill policies hit identical states and pooling would dilute any difference toward `factual`), on the two policies `approach_and_attack` and `reactive_survivor`. The report also prints the both-seats pooled reading and the Carl-seat three-policy reading, marked informational; they never decide **Adopted (orchestrator), PR #360 review.** |
| EXT-Q46 | How criteria (a) to (d) read their arms (EXT-1B part 1) | (a) and (d) compare the two arms; (b) and (c) are held to the factual arm's value (the never arm's values are printed beside it). A criterion that cannot be measured fails, so the recommendation falls to `never`: (b) with no defeat at all, (c) with no credited kill, (d) when either arm has no successful episode (a factual arm that never clears is not faster). Boundaries are inclusive (exactly 2 points, 5 per 100, 50%, x 1.05 pass). A `factual` recommendation needs both pairs to pass all four **Adopted (orchestrator), PR #360 review.** |
| EXT-Q47 | The 01E tooling (raised by EXT-1B part 1) | The grid is one command, `autoplay companion-report [--quick \| --seeds a..b] --out DIR` (default seeds 0..15, `--quick` 0..3), writing `companion_01e.txt`, `companion_01e.json`, `companion_01e_arms.csv` (reproducible: no clock, no path, no commit) and `companion_01e_timing.txt` (wall-clock, not reproducible). The evidence lives in `docs/evidence/ext-1b/` (the stage brief; section 3.2 named `docs/evidence/f01-extras/`). CPU profiling times `CombatState::companion_inputs`, the whole companion layer per active tick (the director step plus the nav follow, regroup and autonomy layer that feed it), through a thread-local opt-in hook; the bare director step has no seam of its own. The EXT-Q44 gates are printed per arm by `autoplay benchmark --mode party_solo` (`cf02_rules` on is the gate setting). **Adopted (orchestrator), PR #360 review.** |
| EXT-AD-SPLIT2 | Parallel work with EXT-3 | EXT-2 is split: **EXT-2a** is section 4.1 (the save core, `--continue`, the fail-closed switches, ADR-0013) and covers every floor-scoped field on main; **EXT-2b** is section 4.2 (REW-08, the gate flags, `campaign_rewards`, the `TABLE_HASH` re-pin). EXT-3 keeps the sponsor state inside the rewards snapshot, so the save and `cross_floor` need no new field; the second of the two to merge regenerates the save fixtures **Adopted (orchestrator).** |
| EXT-Q48 | What `--continue` shows at a `floor_complete` save (raised by EXT-2a) | Section 4.1 says "shows the existing floor-end panel", but that panel is an overlay drawn over the room that was just cleared and there is no next floor to launch. Adopted: it prints the floor-end facts from the save (`CAMPAIGN_CONTINUE kind=floor_complete`, the cleared heading, the run total, what each hero holds; facts only) and exits 0, with no window. A window panel would need a room built only to host it; revisit when Floor 2 exists and `cross_floor` has a destination **Adopted (EXT-2a), proposed answer.** |
| EXT-Q49 | When a room-entry save is written (raised by EXT-2a) | Section 4.1 says "after the room-clear decision picks `NextStep::Room`". A floor-card offer is still unresolved at that moment and the relaunch carry changes with the choice, so: a room entry **without** an offer is written when the room-clear panel opens; with an offer it is written when the choice is made (the same moment the relaunch is built), so a save never holds a state the relaunch chain cannot produce. Quitting at the card menu leaves the previous save (the cleared room is played again). The `floor_complete` save is written when the floor-end panel opens. A new run (no `--f01-run-tally`: the run's first room) moves an existing slot to `slot0.prev.json` first **Adopted (EXT-2a), proposed answer.** |
| EXT-Q50 | The gameplay flag allowlist (raised by EXT-2a) | `companion` (the explicit `--companion` id, else `null`: the run's default), `loadout` (`story` or `all`, the story-flag switch of a floor run, passed back on `--continue`; the test loadout carries no ledger), `rewards` (the resolved switch) and `campaign_rewards` (stored, always `false` until EXT-2b). `--audience`, `--cine-showcase` and every display, audio, window and debug flag are not saved: they are presentation, and the audience carry is saved as its own value. A `--continue` with saving off (`--no-save`, `FLOORBREAK_SAVE=off`) or in a scripted run must name `--save-dir` (it never reads the default directory). The story ledger is stored as optional and mirrors `f01_run::carry_for` exactly (absent under the TEST LOADOUT): `--continue` passes `--f01-carry` only when the relaunch would **Adopted (EXT-2a), proposed answer.** |
| EXT-Q51 | Unknown floor-snapshot version (raised by EXT-2a) | ADR-0013 item 5 says it "resets only the floor section". Adopted reading (review of #361): the snapshot is decoded by `RewardSnapshot::decode_carry`, which owns the format version, its migration and the offer replay. Only its **unknown-version error** resets `floor.rewards` (to an empty floor reward state, with a warning); the tally, the audience carry and the campaign ledger are kept. Any other decode error (a damaged or inconsistent snapshot) is a corrupt save: a one-line error, `--continue` refuses and never overwrites it. A `gameplay_flags.rewards` that disagrees with `floor.rewards` is also an error **Adopted (EXT-2a), proposed answer.** |
| EXT-AD-PAR | Stage order of EXT-3 (raised by the orchestrator) | **Adopted (orchestrator).** EXT-3 starts before REW-D merges, not after it as EXT-Q37 says: REW-D only retunes `rewards_v0.json` values and adds a report harness, so the sponsors do not depend on it. Whichever of REW-D and EXT-2a merges first, the other rebases onto it and keeps its pins; `TUNING_HASH` is recomputed by the PR that merges second |
| EXT-Q52 | The carry (raised by EXT-3) | Snapshot version 3 and lifetime rules 3: the `sponsor` field holds the notoriety, the receipts, the grants, the pending supply and the pending boon. A version 2 carry **migrates** by filling it empty (version 1 stays refused by name). The carry replay is extended: receipts must be derived (`ClearReceipt::of_sponsor`) and backed by notoriety, grants must be legal results of their sponsor category after their receipt's room with the cooldown and the floor cap, the pending supply must be the last grant's in the room just cleared, and a boon (taken, declined, or a supply instead of a boon) is replayed against the card state in stage order **Adopted (orchestrator), PR #363 review.** |
| EXT-Q53 | Receipt order across rooms (raised by EXT-3) | "Earliest tick" is room-local, so the order key is (the receipt room's place in the run, the tick, Carl first). A receipt's tick is the room's elapsed ticks at its clear **Adopted (orchestrator), PR #363 review.** |
| EXT-Q54 | Where a milestone is checked and what a feat needs (raised by EXT-3) | At `stage_exit` of a first clear only. A feat also needs a human-driven credited hero and a live broadcast (the same rules as a fact), and the carry replay needs its stage (`hoarder`, `juicer`) on the floor **Adopted (orchestrator), PR #363 review.** |
| EXT-Q55 | Boon scripted policy and chooser (raised by EXT-3) | Under the cap the headless run, the smoke and a replay take the boon; at the cap they keep the current cards (declined). The chooser is P2 for Donut's boon in two-player and P1 otherwise; the companion never chooses. At the cap the keep row of the exit panel has the focus **Adopted (orchestrator), PR #363 review.** |
| EXT-Q56 | Lore file contents (raised by EXT-3) | `assets/data/fan_layer/sponsors_f01_v0.json` holds the sponsor, supply and `declined` entries of section 6 and **not** `fist_reinforced_launch`: EXT-2 appends it together with its engine id (the lore test requires every entry to name an engine id). The `declined` line is printed on the choice line and is the keep row's text; a mid-room notice for it would need the line carried across the relaunch **Adopted (orchestrator), PR #363 review.** |
| EXT-Q57 | Presentation of the notice (raised by EXT-3) | The two-line notice is a panel of the lab overlay (the room-clear panel's font and tones), up for 240 ticks, steady (reduced motion changes nothing), opaque under high contrast. The HUD's one-line `LabelId` notice queue is not extended **Adopted (orchestrator), PR #363 review.** |
| EXT-Q58 | Seeds on a deterministic grid, and the room rows (raised by EXT-1B part 2) | The env seed does not reach the sim and none of the four seat policies samples, so the specified 16 seeds replay one trajectory per (layout, policy, mode, seat, arm): 4608 episodes are 288 distinct trajectories. The grid runs exactly as specified and the report prints the distinct count per cell (`traj` column) and in its notes, so the effective sample is stated. Proposed: a stochastic seat policy (`random_legal`) or a seeded perturbation in a follow-up if a real spread is wanted; not added here **Room rows:** REW-D proposed an arena-seam extension and a room-row restructure (`Plan::validate`, `RoomPlan`, `render_text` keyed by policy id) for the AI rows; section 3.3 specifies the rows on the `party_solo` env, which is what is built, and the 20-room run with an AI partner is **not** part of 3.3 and is not implemented (proposed: a follow-up if the owner wants a floor-length AI row). **Adopted (EXT-1B part 2), proposed answer.** |
| EXT-Q59 | The gate counters (raised by EXT-1B part 2) | Read from the evaluator's own record stream by a report-only tally in the reward runtime (`SynergyStats`, not in the digest, not in `REWARD_DIAG`). A **grant** is an eligibility (a grant attempt: one per hero per scope), the stricter count. `ai_only_momentum_grants`: an eligibility for a hero with no human points in the chain (`human_points = 0`). `team grants per defeated target`: the most eligibilities, both heroes, set off by the facts of one target in one scope; the rule is at most 1. Companion-driven hero: the hero's source at the tick it became eligible. **Notoriety** is the real EXT-3 counter (`Notoriety::count_fact`, the EXT-Q24 rule): the env tells the runtime the broadcast is live (`rewards_enter_room("party_solo", true)`, a non-opportunity room, so no sponsor delivery can touch the sim) because notoriety counts nothing while it is dark and the gate would hold by silence; the gate is the number of points counted for a fact whose source was `Companion`. `human_finish_on_companion_setup` is reported as the REW-Q10 data (it earns nothing) **Adopted (EXT-1B part 2), proposed answer.** |
| EXT-Q60 | The target pools and the baseline (raised by EXT-1B part 2) | Seat success and passivity pool the two play policies (`approach_and_attack`, `reactive_survivor`) over the six layouts and the seeds, per arm, seat and intensity; passivity is idle ticks (neutral stick and no button) over seat ticks; the farm bots are exploit probes read by the anti-farm rows only. Companion share is awarded style points (the actor's by its source, the helper's share by the helper hero's source), unweighted, over the play policies; the 50% trigger applies to `cf02_free` (the `cf02_free_never` rows are printed informationally). Anti-farm compares grants per minute of each farm bot, per arm and seat, with REW-09A's own run of the same bot at the same intensity (CF02 arena, Carl seated, the 16 default seeds, 1800 ticks), exactly by cross-multiplication (no rounding); the layouts differ (six party layouts with a companion against the arena), which is part of the comparison. Margins: 5 percentage points (50 per mille) **Adopted (EXT-1B part 2), proposed answer.** |
| EXT-Q61 | Env plumbing of the rewards switch (raised by EXT-1B part 2) | `on` is the shipped tuning; a profile id installs that profile's tuning on the thread around the env's reset and every step (the runtime copies it at construction, the cards and momentum read it by `active()` while stepping). With the rewards on the pinned roster initial-hash comparison is skipped (the reward runtime is part of the state hash, like `cf02_rules`); the `/2` header gains an optional `rewards` key written only when not `off`, so every existing artifact keeps its bytes, `verify` rebuilds the switch, and the window viewer refuses it. `autoplay benchmark --mode party_solo --rewards ...` runs the EXT-Q44 gates with the rewards on, both sides of the raw ratio built the same way. The `autoplay eval` CLI has no `--rewards` flag (the grid is `rewards_report --ai-synergy`) **Adopted (EXT-1B part 2), proposed answer.** |

### EXT-3 implementation notes (REW-06 and REW-07)

- **Where:** `src/rewards/notoriety.rs` (counting), `src/rewards/sponsor.rs` (the `sponsors` block of `rewards_v0.json`, the state, delivery, boon resolution, carry validation), `src/rewards/lore.rs` and `assets/data/fan_layer/sponsors_f01_v0.json` (the fan layer), the snapshot (`src/rewards/snapshot.rs`, carry version 3), the offer replay (`src/rewards/cards.rs`), the runtime (`src/rewards/runtime.rs`), the adapter (`src/combat_scene/rewards.rs`, the three supply hooks in `src/combat_scene.rs`, `thrown.rs`, `donut.rs` and `src/thrown_charge.rs`), the run layer (`src/f01_run.rs`: receipts at `stage_exit`, the boon as an `OfferPrompt`) and the overlay notice. Tests: `src/rewards/sponsor_tests.rs` (`spn_*`).
- **Built:** both milestones (`n1_noticed` to `sponsor_a`, `n2_talked_about` to `sponsor_b`), the two feats, the grant categories `immediate_supply` (`sup_quick_fuse`, `sup_spark`, `sup_patch`), `floor_boon` (priority list RF-01, RF-03, RF-02; RF-02 is unsupported and skipped; the supply as the fallback) and `story_capability` (implemented as `sponsor::grant_story_capability` and tested on a stub table; no live row, EXT-Q32).
- **Accepted limits (PR #363 review):**
  - `sup_patch` is spent even on a hit the solo last-HP guard would have capped anyway (accepted; an owner game-feel note).
  - Notoriety points are not verifiable from the carry: a carry can claim more points than the run earned. This is the same accepted limit as momentum. The receipts and grants are replayed; the point totals are not.
  - A restart of a room is a fresh attempt: it hands back the supply the room was entered with, unspent, as the same room relaunched from its carry does. The v2 carry migration is as strict as v3 (a duplicate key or a claim of lifetime rules 3 is refused with exit 2).
- **Save (EXT-2a, after #361):** the sponsor state lives inside the rewards snapshot, so there is no new `FloorSection` member and no `FLOOR_FIELDS` row. The committed examples `v1_room_entry.json` and `v1_floor_complete.json` hold rewards version 3; `v1_rewards_v2_migrates.json` keeps a rewards version 2 floor snapshot that loads through `RewardSnapshot::decode_carry` with its floor modifiers intact (test `a_version_2_reward_snapshot_migrates_and_keeps_its_floor_modifiers`). `rwd_stage_to_floor_reset` runs on ledgers with a non-fresh sponsor state, and `a_sponsor_granted_capability_round_trips_through_the_save` covers the `story_capability` path.
- **Unchanged:** every golden and fixture pinned `rewards=off`. With rewards on the digest mixes the sponsor state only when there is some, so the committed rewards-on golden changes only its `tuning=` hash (the data file grew).

## 8. Living-horizon fit

Checked against the [character progression horizon](../01-design/character-progression-horizon.md): **fits, no horizon update needed.** REW-08 gives an existing action a new property (a counter that launches) instead of more damage, adds no input and keeps Carl a scrappy punch-and-kick improviser; sponsors are rare, curated and floor-limited, with no inventory and no viewer-count-to-power conversion; credit stays per hero and the companion cannot farm. Nothing here is approval to implement a horizon example; game feel stays the owner's call after play.

## 9. Escalations

None in the rights, ADR-conflict or large-blocker classes. The owner lists:

- **Game feel (after play):** the pierce launch itself (EXT-Q20); the pierce-launched Tuskling as a new way to stagger the Ball of Swine (a 20-tick BOSB-AD8 freeze from a haymaker, not only from a push kick); D-KILL and D-AUTO after the 01E numbers.
- **Lore review:** every line of the section 6 draft, and a trademark search for the names Kettleby, Gutterline and Rust Belt before any of them is treated as more than a placeholder.
- **Decisions:** EXT-Q09 (moving CA-37, the AI Carl push kick, and CA-20, the predicted-indirect-kill penalty, to the brawler work order); REW-Q10 (whether an AI setup may credit the human helper); D-CTRL on real pads, which gates 01D and the ordered half of 01E (EXT-Q03).
