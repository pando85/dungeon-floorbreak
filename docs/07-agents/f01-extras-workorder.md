# F01-EXTRAS: status audit and execution specs for the Floor 1 extras (EXT-1..EXT-3)

**Status:** design adopted (orchestrator defaults, owner design-defaults directive of 2026-11-19); **owner lore review pending** for every line of the lore draft (section 6). Design-only: nothing here is implemented. Each value an execution agent needs is fixed below and recorded as an `EXT-Q*` row (section 7). Mechanics merged from these specs stay "merged, game-feel review pending" until the owner plays them.

**Design:** Claude Opus (top tier). **Execution:** Claude Sonnet (medium tier) in EXT-1..EXT-3, each reviewed by an independent top-tier agent (AGENTS.md).

**Read with:** [REWARDS-01 work order](rewards-01-workorder.md) (REW-06, REW-07, CAMPAIGN-SAVE-01 + REW-08, REW-09B), [REWARDS-01 design](../01-design/combat-rewards-and-no-inventory-v1.md), [rewards roadmap](../04-production/rewards-roadmap.md), [ADR-0010](../05-decisions/ADR-0010-combat-first-progression.md), [ADR-0012](../05-decisions/ADR-0012-rewards-on-by-default.md), the new [ADR-0013 draft](../05-decisions/ADR-0013-campaign-save.md), [COMPANION-AI-01 work order](companion-ai-01-workorder.md), [COMPANION-AI-02 design](../03-tech/companion-ai-02-donut-autonomy.md), [ADR-0009](../05-decisions/ADR-0009-companion-ai-authority.md), [AUTOPLAY spec section 11](../03-tech/autoplay-01-automated-gameplay-evaluation.md), [CARL-PROG-01](../03-tech/carl-prog-01-floor01-combat-progression.md), [antihero tone](../01-design/antihero-tone.md), [character horizon](../01-design/character-progression-horizon.md) and [rights and release](../04-production/rights-and-release.md).

**Baseline:** `origin/main` at `53d51ddc` (REW-02, #351). The run order is the manifest order of `assets/levels/f01_late/manifest.json`; this document names rooms by id, never by index, so the planned `yard` room (ENEMY-2) does not change any spec here.

## 1. Status audit

| Item | Status on main (`53d51ddc`) | Superseded by CA2? | Exact remaining scope | Recommendation |
| --- | --- | --- | --- | --- |
| **COMPANION 01D** (four orders Focus/Hold/Regroup/Assist, order HUD, D-CTRL binding) | **Not started.** Only the isolated 01C grammar spike (#130, `src/companion/command_input.rs`) exists; no order reaches a scene. | **No.** CA2 (#198..#278) is no-orders autonomy by design ("commands: 01D, owner D-CTRL"); it removes the *need* for orders in normal Floor 1 play but does not implement them. | Everything in the 01D acceptance: the order state machine wired into the director, the four orders, the order HUD, and the L1 contract (O1, D-CTRL), which only the owner can settle on real pads. | **Defer out of the Floor 1 extras** (EXT-Q01). Not dropped: it stays a COMPANION-AI-01 item, gated on owner D-CTRL. Nothing in EXT-1..3 depends on it. |
| **COMPANION 01E** (combat synergy and evaluation) | **Not started as a stage**, but most of its *behaviour* landed through CA2 and PR-A (#250): positioning inside the camera (CA2-A/B), the human-finisher anti-steal claim set (FA-Q34, `CompanionView::reserved`), the `factual` kill policy inside `cf02_free`, boss play under `fa_q02_boss_play` with the boss-kill glance (CA2-Q35 / FA-Q06), and the CA2 metrics harness `cf02_free_fixtures::autonomy_metrics` (M1..M16). | **Partly.** The behavioural half is superseded by CA2/PR-A. The evaluation half (the `never` vs `factual` comparison on AUTOPLAY-02a, the D-KILL recommendation) and the ordered comparison are not. | (a) A kill-policy selector so one build runs each profile under `never` and `factual`; (b) the `never` vs `factual` comparison on 02a with all arms under `cf02_rules`; (c) kill-attribution metrics (`ai_indirect_kills`, steals, CA-29 CINE check, boss glance check) and the mechanical D-KILL recommendation; (d) the `empty_press` check after the biscuit. The CA-37 AI Carl push kick and the CA-20 predicted-indirect-kill penalty move to the AI Carl `brawler` work order (EXT-Q09). The ordered half is dropped with 01D (EXT-Q03). | **Merge the remainder into EXT-1B.** Drop the ordered half and CA-37/CA-20 from Floor 1. |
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

1. **Kill-policy selector (EXT-Q04).** Append two variants to `ProfileSetId`: `CompanionV0Factual` (name `companion_v0_factual`) and `Cf02FreeNever` (name `cf02_free_never`). `ProfileFile::set()` resolves them to the `companion_v0` and `cf02_free` rows with only `ca19_kill_policy` overridden (`factual` and `never`). The profile JSON does not change, so `PROFILE_HASH` and every golden stay. The run and the `--companion` flag accept the two names (owner A/B play, EXT-Q04); the default stays `cf02_free`.
2. **Registry (EXT-Q06).** `COMPANION_IDS` becomes, in this order: `follow_and_jump_bot`, `cf02_assist`, `companion_v0_never`, `companion_v0_factual`, `cf02_free`, `cf02_free_never`; `PLANNED_COMPANIONS` is removed. `roster_for!` instantiates the six `ap2a_*` layouts per id and pins six initial hashes per new id (30 new pins). `party_tuning_hash` tags: the existing 2 (`Cf02Assist`), 3 (`CompanionV0`), 4 (`Cf02Free`), appended 5 (`CompanionV0Factual`) and 6 (`Cf02FreeNever`). The existing `follow_and_jump_bot` pins stay byte-identical.
3. **`cf02_rules` in `party_solo` (EXT-Q05, resolves conflict 5).** `party_solo` accepts `cf02_rules = true`; the env then builds through `PartyFixtureSim::from_parts` with `CombatState::with_cf02()`. With `false`, construction is unchanged (byte-identical hashes). The header and the report label record the value. The test that asserts `cf02_rules = true` is rejected in `party_solo` is inverted on purpose.
4. **Party metrics (AP-Q30, AP-Q31)** exactly as specified, in `src/autoplay/party/metrics.rs`, `ASSIST_WINDOW_TICKS = 90`. Additive fields for 01E (EXT-Q08), per hero: `kills_direct`, `kills_indirect` (AP-Q30), plus team-level `steals` (a companion-credited **direct** kill of an enemy the seat landed a qualifying contribution on inside the assist window), `glances` (companion `Hit` with damage 0 whose damage before the glance was at least the target's HP; read from the existing glance log), `boss_ai_kills` (must be 0), `cine_companion_moments` (CINE moments fed by a companion-credited defeat; must be 0), and `CompanionEvent` counts: `presses`, `chain_presses`, `regroups`, `nav_waits`, `goal_changes`, drained with `take_companion_events` after each env tick (never hashed). `solo` metrics, CSVs and `METRICS_SCHEMA = autoplay-metrics/1` stay byte-identical.
5. **Reward (AP-Q32).** The new data file with `sparse-party-v1` and `combat-party-v1` (default) exactly as AP-Q32; `PARTY_REWARD_PENDING` and the placeholder id are removed.
6. **Replay (AP-Q33).** `autoplay-episode/2` header fields as AP-Q33 plus `cf02_rules`; `solo` keeps `/1` byte-identically.
7. **Eval CLI.** `autoplay eval --mode party_solo --seat carl|donut --companion <id> --cf02-rules on|off --policy <bot> --seeds <a..b> --out <dir>`; `--out` is accepted for `party_solo`. Output: per-episode metrics JSON, one CSV per run, a `party_eval.txt` summary. A `compare` subcommand takes several runs and prints the arm table of section 3.2.
8. **Evidence.** One `party_eval.txt` per arm at 4 seeds, and two short GIFs (seat Carl with `cf02_free`, seat Donut with `cf02_free`) at 1x on `ap2a_pair_biscuit`.

**Numeric acceptance.**

- Determinism: 100% of episodes re-simulate from their `/2` replay to the same final party hash; two runs of the same eval produce byte-identical metrics JSON.
- Parity: every existing `solo` output (`/1` replays, `autoplay-metrics/1`, CSVs, the AUTOPLAY baseline) byte-identical; all `follow_and_jump_bot` roster pins unchanged; the AP-Q35 parity tests pass unchanged.
- Attribution invariants on the full 16-seed grid of section 3.2: `kills_direct` of the companion = 0 under every `never` arm and under `cf02_assist`; `boss_ai_kills` = 0 and `cine_companion_moments` = 0 under every arm; the companion is never defeated (AP-Q29).
- Throughput: release-mode `party_solo` at least 50% of the `solo` env steps per second on the same machine (from `src/autoplay/bench.rs`), reported in the PR body.

### 3.2 EXT-1B part 1: the COMPANION 01E remainder

**Goal.** The `never` vs `factual` comparison and a mechanical D-KILL recommendation; the owner still decides D-KILL and D-AUTO after play (ADR-0009, O2a/O2b).

**Grid (EXT-Q07).** Arms: `follow_and_jump_bot`, `cf02_assist`, `companion_v0_never`, `companion_v0_factual`, `cf02_free`, `cf02_free_never`, all with `cf02_rules = true`. Seats: `carl` and `donut`. Scenarios: the six `ap2a_*` layouts. Seat policies: `approach_and_attack`, `reactive_survivor`, `random_legal`. Seeds: 0..15. Episodes: 6 x 2 x 6 x 3 x 16 = 3456, the v1 default `max_ticks`. A `--quick` variant (seeds 0..3) runs in the local check list; the full grid is run once for the PR and its summary committed under `docs/evidence/f01-extras/` (text only).

**Report table** (per arm and seat, pooled over scenarios; the D-KILL rule pools both seats and uses only `approach_and_attack` and `reactive_survivor`): success rate, defeat rate, mean clear ticks, seat kill share, companion `kills_direct`, `kills_indirect` (`ai_indirect_kills`), assists each way, `steals` per 100 defeats, `glances`, seat `HeroHurt` per episode, companion presses per minute, regroups per episode.

**D-KILL recommendation rule (EXT-Q08).** Compare `cf02_free` (factual) with `cf02_free_never`, and `companion_v0_factual` with `companion_v0_never`. Recommend `factual` as the default only if, for **both** pairs: (a) factual success rate >= never success rate minus 2 percentage points; (b) `steals` <= 5 per 100 defeats; (c) seat kill share >= 50%; (d) mean clear ticks factual <= never mean clear ticks times 1.05. Otherwise recommend `never`. The report prints each criterion with its value; the recommendation is advice for the owner's D-KILL, not a default change: `cf02_free` keeps `factual` and `companion_v0` keeps `never` until the owner answers.

**`empty_press` after the biscuit (EXT-Q10).** Verify, do not redesign: across the grid, AI-started presses that end in `Mana(CastRejected)` = 0. If the count is not 0, route the AI's primary to Swat through the existing `empty_press: "swat"` route when `unlocked && !can_start_cast`, add a fixture, and report the before/after count.

**Dropped from 01E (EXT-Q03, EXT-Q09).** No ordered comparison, no order metrics, no AI Carl push kick, no predicted-indirect-kill penalty; the 01E report says so in its first lines. CPU profiling: report the director's mean and p99 microseconds per tick on the grid (no gate).

**Acceptance.** The report exists and is reproducible (same numbers twice); all section 3.1 invariants still hold; no golden changes (the selector variants are new ids only).

### 3.3 EXT-1B part 2: the REW-09B AI-synergy rows

**Goal.** The AI rows that REW-D could not run (ESC-5): does a companion farm, dominate or double-pay rewards?

**Spec (EXT-Q11).** Add `rewards: off|on|<intensity id>` to the `party_solo` config (default `off`, REW-AD-SCRIPTED); the intensity ids are REW-D's two profiles. The party env reads `RewardDiagnostics` (privileged, report only) and never feeds reward state into ObservationV2 or the policy reward. Grid: arms `cf02_free` and `cf02_free_never`, seats `carl` and `donut`, the six layouts, policies `approach_and_attack`, `reactive_survivor`, plus REW-09A's `jab_farm` and `kick_farm` anti-farm bots on the seat, seeds 0..15, each under `off` and both intensities. Results go into the `rewards_report` output as a new `ai_synergy` section (schema field appended, the existing sections byte-identical).

**Numeric acceptance (hard gates, the PR fails if any is broken).**

- `ai_only_momentum_grants` = 0 (no grant from a chain whose every link was `SourceAuthority::Companion`).
- `duplicate_payouts` = 0 and team grants per defeated target <= 1 (`rwd_ai_assist_no_double_pay`).
- Credit stays factual: for every `HeroSetup` fact with a companion actor, the momentum credit (if any) goes to the human hero only.

**Numeric targets (reported; a miss is a finding for the orchestrator, not a retune in this PR).**

- Seat success rate with rewards on >= off minus 5 percentage points, per arm and seat.
- Seat passivity: share of seat ticks with a neutral action, on <= off plus 5 percentage points.
- Companion share of awarded style points <= 50% under `cf02_free` (the "AI dominates" stop trigger of roadmap section E).
- Anti-farm: `jab_farm` and `kick_farm` momentum grants per minute with rewards on <= the REW-09A solo baseline for the same bot.

## 4. EXT-2: CAMPAIGN-SAVE-01 and REW-08

### 4.1 CAMPAIGN-SAVE-01

The contract is [ADR-0013](../05-decisions/ADR-0013-campaign-save.md) (proposed, adopted by the orchestrator under the design-defaults directive). This section is its execution checklist.

**Files.** New `src/campaign_save.rs` (pure, Bevy-free: schema types, `to_json`, `from_json`, `migrate`, `cross_floor`, `launch_args`), `src/f01_run.rs` (write at the save points, `--continue`, `--save-dir`, `--no-save`), `src/lib.rs` (module), the argv parser, tests, `assets/data/gameplay/campaign_save_fixtures/` (committed example saves, section 4.1 tests).

**Save points (EXT-Q13).** After the room-clear decision of `f01_run::on_exit` picks `NextStep::Room(next)`: position `room_entry` of `next`. After `NextStep::FloorEnd`: position `floor_complete`. Never mid-room, never on death or restart.

**When saves are written (EXT-Q14).** Only by a windowed `--f01-run` with a real display, or by any run given an explicit `--save-dir`. Never by a fixture, autoplay, a PLAYTRACE replay, a pilot, the smoke or any headless path without `--save-dir`. `--no-save` disables writing everywhere.

**Location and slot (EXT-Q12).** One slot, `slot0.json`, in `$XDG_DATA_HOME/dungeon-floorbreak/saves/`, falling back to `$HOME/.local/share/dungeon-floorbreak/saves/`; `--save-dir <dir>` overrides. Atomic write: `slot0.json.tmp`, flush and sync, rename. Before the first write of a new run, an existing `slot0.json` is renamed to `slot0.prev.json` (one backup, replaced each new run).

**Resume (EXT-Q15).** `floor01_scene --scene f01_late --f01-run --continue` reads the slot, migrates it, and builds the exact argv that `relaunch_argv` would have built for `position.room` (`--f01-room`, `--f01-carry`, `--f01-rewards`, `--f01-run-tally`, `--f01-audience`, and the stored gameplay flags), then launches as a relaunch does. `--continue` with no slot prints `no campaign save; starting a new run` and starts room 0. `floor_complete` with no next floor shows the existing floor-end panel.

**Gameplay flags (EXT-Q18).** The save stores the allowlist of sim-affecting flags the run was launched with: `--companion <id>`, `--no-rewards`, and the story-flag switches the run passes. The command line of `--continue` may not change them (a conflicting flag prints a warning and the saved value wins), so a resumed room is the same simulation.

**Tests and numeric acceptance.**

- `continue_parity`: for every listed room, the state hash after 600 ticks of a fixed scripted input is identical when the room is launched by `relaunch_argv` and by `--continue` from a save written at that boundary (19 rooms today, 100%).
- Every existing golden and fixture byte-identical (no fixture writes or reads a save).
- Migration: the committed `v1_room_entry.json`, `v1_floor_complete.json` and `v1_unknown_rewards_version.json` load; a `version: 99` file is refused and never overwritten by `--continue` (a new run backs it up as `slot0.v99.bak` before writing).
- Corruption: a truncated file, a bad JSON and an unknown capability id each produce a one-line error and no crash; `--continue` then refuses with a message, it never silently starts a new run over the file.
- `rwd_stage_to_floor_reset`: after `cross_floor`, the floor modifiers, momentum, pending sponsor receipts and supplies, notoriety and the audience carry are gone; every ledger capability and receipt remains (property test over 256 random ledgers and floor sections).
- The save file contains no absolute path, user name or host name (test on a written file).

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

**Mechanic (EXT-Q20).** While the ledger holds `fist_reinforced_launch`, a reinforced haymaker that **pierces a committed attack** (CP-Q40, the `pierces_commit` path in `Goblin::take_hit_split` and the Engineer's mapping) launches the target instead of staggering it: the landed reaction gets `launch: true` with the push kick's tuned impulse (`KICK_FEEL` `knock_vx`/`knock_vy`, 100%). Everything else is unchanged: damage, hit-stop (+1, CP-Q42), the non-pierce haymaker (28-tick stagger), the jab, every kick, the support weight (CP-Q41) and the boss (super armour is never pierced, and the enhancement explicitly never applies to a boss or a boss-rules target). Under `cf02_rules` the launched body produces the existing wall slams and body contacts. Data: two rows appended to `carl_prog_v0.json`, `extq20_pierce_launch: true` and `extq20_pierce_launch_impulse_pct: 100`, `TUNING_HASH` re-pinned.

The combat decision this creates: a haymaker thrown into a wind-up now sends the attacker flying (into a wall or its friends) but gives up the 28-tick stagger and the follow-up jab chain; a haymaker after the swing keeps the stagger. Facing and spacing decide which one Carl wants.

**Grant point (EXT-Q21).** A zone trigger in `rest_aftermath` (the quiet room after the Juicer, where `fist_reinforced` is already held):

```json
{
  "id": "f01_aftermath_crate_found",
  "kind": "zone",
  "zone": { "hero": 0, "min_x": 900.0, "max_x": 940.0, "min_y": -100000.0, "max_y": 100000.0 },
  "event": null,
  "grants": ["fist_reinforced_launch"],
  "flag": "campaign_rewards",
  "armed_in": ["rest_aftermath"],
  "cp_q": "EXT-Q21"
}
```

plus the story flag `{"flag": "campaign_rewards", "heroes": [0], "cp_q": "EXT-Q21"}`, enabled exactly when rewards are on (ADR-0012: on by default in the run, off with `--no-rewards`, off in every fixture). The room's single lane (exit at x 1224) passes the zone. **Exit fallback:** on the room-exit tick, before the carry snapshot is taken, if the trigger is armed and unspent, the scene grants it with source `trigger:f01_aftermath_crate_found:exit` (an AI Carl that was regrouped past the zone still gets it; one receipt either way). The `rest_aftermath` `story_order` row gains the grant `{"capability": "fist_reinforced_launch", "trigger": "f01_aftermath_crate_found"}`; its "grants nothing" status line is updated; `MANIFEST_HASH` re-pinned. Decor: the existing aftermath decor gets one crate rectangle at x 900..940 (greybox decor, no new art).

**Pins stay unchanged.** The `f01_late_mastery` pin and `Loadout::All` do **not** hold `fist_reinforced_launch`: rows with `enhances` set are campaign records, reachable only through a grant, the run carry or a save. The pin test that counts "every capability" excludes `enhances` rows. So the mastery and bos goldens and every `--f01-loadout all` output stay byte-identical. A new fixture-only pin `ext_enh_held` (scene `f01_late`, flag `campaign_rewards`, holds `fist_reinforced` and `fist_reinforced_launch`) serves the enhancement fixtures.

**Tests and numeric acceptance.**

- `ext_enh_pierce_launch_goblin`: a haymaker on goblin attack tick 25 launches the goblin with the push-kick impulse when the record is held; without it the same input staggers for 28 ticks (CP-D's `carl_prog_pierce_goblin` stays byte-identical).
- `ext_enh_pierce_launch_wall`: under `cf02_rules`, the launched goblin hits the wall: exactly one `WallImpact` fact.
- `ext_enh_no_boss`: the Juicer's and the Ball of Swine's reactions are identical with and without the record.
- `ext_enh_non_pierce_unchanged`: a haymaker on an idle goblin staggers 28 ticks with the record held.
- `ext_enh_order`: the KR12 story-order test passes with the new grant; no room pin holds the record; a direct launch of any room before `rest_aftermath` never holds it.
- `ext_enh_idempotent`: crossing the zone, restarting, leaving by the exit fallback and continuing from a save each leave exactly 1 receipt for `fist_reinforced_launch`.
- `ext_enh_survives_floor`: after `cross_floor` the record is held.
- `ext_enh_off`: with `--no-rewards` the trigger is unarmed and nothing is granted.
- Run evidence: in `RUN_SMOKE` with rewards on, the record is held at `mastery` entry in 100% of runs (both seats with `cf02_free`); a 1x GIF of the pierce launch in `mastery`.

## 5. EXT-3: REW-06 and REW-07 (sponsors)

### 5.1 REW-06: domain-owned notoriety and eligibility

**No numeric audience (EXT-Q23).** Eligibility never reads `AudienceState`, `AudienceView`, `HudRuntime`, a rendered count or `CineAdapter`. Notoriety is computed from the same normalized facts the reward evaluator already produces (`SpectacleFact`, after its dedupe and damping) plus authored story events. The AUDIENCE-01 migration (pure audience scoring, an authoritative projection, digest parity with the observer) is therefore **not** needed and not scheduled; if a later design wants a viewer-count threshold, that migration is its own PR first, with digest parity against the existing observer on every audience fixture.

**Files.** New `src/rewards/notoriety.rs` and `src/rewards/sponsor.rs` (pure), the REW-03 snapshot (`src/rewards/snapshot.rs` from REW-B, version bump with migration), `assets/data/gameplay/rewards_v0.json` (a `sponsors` block, schema 3, `TUNING_HASH` re-pinned), `src/f01_run.rs` (opportunities at stage boundaries), tests.

**Counting rule (EXT-Q24).** A `SpectacleFact` counts one notoriety point for a hero when all hold: its category is not `PlainDefeat`; its awarded points after damping are greater than 0; its `source` is `Human`; the broadcast is live for its room (the room comes after `corral`, `AUDIENCE_UNLOCK_AFTER`); and fewer than 2 facts on the same `target` in the same scope have already counted. Credit goes to the `actor`; a fact whose actor is companion-driven and whose `helper` is a human hero counts for the helper instead. Credit attaches to `HeroId`, never a pad slot.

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
| `sponsor_b` | `floor_boon` | The first legitimate, not held, story-allowed floor modifier of the priority list `RF-01`, `RF-03`, `RF-02` (REW-04 ids as REW-C ships them; a row REW-C left disabled is skipped). If the team holds 2 modifiers, REW-C's replacement prompt opens with "keep current" focused; the earning hero's human chooses in 2P; headless and smoke pick "keep current". Keeping current resolves the receipt as `declined` (still its one result). If no modifier is eligible, it falls back to `sponsor_a`'s supply resolution. |
| `sponsor_c` | `story_capability` | Implemented, validated and tested, but **no live row on Floor 1** (EXT-Q32): the only row is the fixture-only `fixture_story_cap` (a generic placeholder capability in a test table), which proves the path calls `UnlockLedger::grant` with source `sponsor:<receipt id>` and is idempotent through the run carry (EXT-2 later adds its save round-trip test). The Floor 1 persistent object reaches the player through the guaranteed story trigger of EXT-2, never through a missable notoriety gate. |

**Supplies (EXT-Q30).** A supply is applied at the start of the next combat room and lasts for that room only; it is carried in the snapshot as `pending_supply {hero, row}`. `sup_patch`: the hero's first damaging hit in that room deals 0 damage but keeps its hurt reaction and knockback (one hit, then gone). `sup_quick_fuse`: Carl's first thrown-charge recharge in that room takes 210 ticks instead of 420 (`cpq19_recharge_ticks`). `sup_spark`: Donut's first Magic Missile in that room costs 0 mana and still respects every story gate. At most one pending supply per hero.

**Co-op attribution and budget (EXT-Q33).** Receipts are per hero; the floor cap of 2 is per team; the 1P and 2P budgets are identical. A supply belongs to the earning hero; a floor boon is team-owned and counts against the REW-04 cap of 2 concurrent modifiers (no separate stack). In solo, the companion never earns a receipt (EXT-Q24), but a supply for the hero the human swapped away from still applies to that hero.

**Presentation (EXT-Q34).** One System CRT notice of 2 lines, each at most 40 characters, from the fan-layer file (section 6): line 1 the sponsor line, line 2 the result (`PATCHED UP`, `SHORT FUSE`, `FREE SPARK`, the modifier name, or `KEPT YOUR OLD TRICKS` for `declined`). No pause, no new HUD element, no crate animation in v1. The HUD reads the snapshot only. Validate at 640x360 and 640x400, regular, high contrast and reduced motion.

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
| EXT-Q03 | The ordered half of 01E? | Dropped with 01D; 01E reports no-orders numbers only |
| EXT-Q04 | Kill-policy selector shape | Two appended `ProfileSetId` variants (`CompanionV0Factual`, `Cf02FreeNever`) overriding only `ca19_kill_policy`; profile JSON and `PROFILE_HASH` unchanged; both names accepted by `--companion` |
| EXT-Q05 | `cf02_rules` in `party_solo` | Allowed through `from_parts` + `with_cf02()`; all comparison arms run with it on; `false` keeps today's construction |
| EXT-Q06 | 02a companion registry | Six ids in the order of section 3.1; tags 5 and 6 appended |
| EXT-Q07 | Comparison grid | 6 arms x 2 seats x 6 layouts x 3 bots x 16 seeds (3456 episodes); `--quick` 4 seeds |
| EXT-Q08 | D-KILL recommendation rule and the new metrics | Criteria (a)..(d) of section 3.2; `steals`, `glances`, `boss_ai_kills`, `cine_companion_moments`, `CompanionEvent` counts |
| EXT-Q09 | CA-37 AI Carl push kick and the CA-20 predicted-indirect-kill penalty | Moved to the AI Carl `brawler` work order (which also owns the speed guard); not in Floor 1 |
| EXT-Q10 | `empty_press` after the biscuit | Verify AI dry presses = 0; route to Swat only if not |
| EXT-Q11 | REW-09B AI rows | Arms `cf02_free` / `cf02_free_never`; gates and targets of section 3.3 |
| EXT-Q12 | Save location and slot | One slot under `$XDG_DATA_HOME/dungeon-floorbreak/saves/`; atomic write; one `.prev` backup |
| EXT-Q13 | Save points | Room exit to the next room, and floor complete; never mid-room |
| EXT-Q14 | Who writes saves | Windowed `--f01-run` or explicit `--save-dir` only; `--no-save` |
| EXT-Q15 | Resume UX | `--continue`; a new run backs up and overwrites; no title menu in v1 |
| EXT-Q16 | Version policy | Integer `version`, chained migrations, refuse newer, floor section reset on an unknown floor-snapshot version (ADR-0013) |
| EXT-Q17 | What crosses a floor | The ledger (capabilities and receipts) and `floors_completed` only (ADR-0013) |
| EXT-Q18 | Gameplay flags in the save | Allowlist (`--companion`, `--no-rewards`, the story-flag switches); the saved value wins on `--continue` |
| EXT-Q19 | Capability record model | A ledger capability row with optional `enhances`; the record is the ledger receipt; schema version stays 1 |
| EXT-Q20 | REW-08 mechanic | Pierce-launch on the reinforced haymaker, push-kick impulse at 100%, never on bosses |
| EXT-Q21 | REW-08 grant point | Zone trigger in `rest_aftermath` x 900..940 with an exit fallback; story flag `campaign_rewards` follows the rewards switch; mastery pin and `Loadout::All` unchanged |
| EXT-Q22 | A Donut persistent object on Floor 1? | No; one object (Carl) keeps the budget small |
| EXT-Q23 | Numeric audience threshold? | No; AUDIENCE-01 migration not scheduled |
| EXT-Q24 | Notoriety counting rule | Section 5.1: non-plain, awarded > 0, human source, broadcast live, at most 2 per target; helper credit |
| EXT-Q25 | Feats and milestone thresholds | Feat weight 4; `n1` 8 points / 3 categories, `n2` 20 points / 4 categories |
| EXT-Q26 | Notoriety scope | Floor-scoped, in the REW-03 snapshot, rolled back on restart |
| EXT-Q27 | Opportunities and cooldown | `rest_camp`, `rest_aftermath`; cooldown 3 stage clears; 2 per floor per team; delivery 60 ticks after entry |
| EXT-Q28 | Pending receipt order | Earliest tick, then Carl first |
| EXT-Q29 | Sponsor to category mapping | `sponsor_a` supply, `sponsor_b` floor boon (fallback supply), `sponsor_c` story capability |
| EXT-Q30 | Supply rows and numbers | `sup_patch` (one 0-damage hit), `sup_quick_fuse` (210 instead of 420 ticks once), `sup_spark` (one free missile); next combat room only |
| EXT-Q31 | Floor boon choice | Priority list RF-01, RF-03, RF-02; at cap the replacement prompt with "keep current" focused; headless keeps |
| EXT-Q32 | Live `story_capability` sponsor row on Floor 1? | None; fixture-only row; the Floor 1 object comes from the EXT-2 story trigger |
| EXT-Q33 | Co-op attribution and budget | Per-hero receipts, team cap 2 per floor, same budget in 1P and 2P |
| EXT-Q34 | Sponsor presentation | Two CRT lines, at most 40 characters each, no pause, no new HUD element |
| EXT-Q35 | Sponsor switch | Follows the rewards switch (ADR-0012); story gate never bypassed |
| EXT-Q36 | Lore names and lines | The section 6 draft, owner lore review pending |
| EXT-Q37 | Stage order | Lane A: EXT-1A then EXT-1B; lane B: EXT-3 (sponsors, after REW-D) then EXT-2 (save + REW-08), as the owner scheduled in roadmap section G; EXT-DOCS last |

## 8. Living-horizon fit

Checked against the [character progression horizon](../01-design/character-progression-horizon.md): **fits, no horizon update needed.** REW-08 gives an existing action a new property (a counter that launches) instead of more damage, adds no input and keeps Carl a scrappy punch-and-kick improviser; sponsors are rare, curated and floor-limited, with no inventory and no viewer-count-to-power conversion; credit stays per hero and the companion cannot farm. Nothing here is approval to implement a horizon example; game feel stays the owner's call after play.

## 9. Escalations

None in the rights, ADR-conflict or large-blocker classes. The lore draft (section 6) needs the owner's lore review before it is treated as more than a placeholder; 01D stays gated on the owner's D-CTRL decision on real pads; D-KILL and D-AUTO stay owner decisions after play.
