# REWARDS-01 — Agent implementation handoff and verification matrix

**State: REW-01 (the pure scoring domain in `src/rewards/`), REW-02 (the two momentum effects, wired into the combat scene), STAGE-BOUNDARY-01 and REW-03 (the stage and floor events, the typed snapshot and the `--f01-rewards` carry), REW-04 (the floor modifier catalogue and the offers), REW-05 (the cards on the room-clear panel) the measurable part of REW-09A (reward observations and the disabled/enabled seed-set report), **REW-06 and REW-07 (EXT-3: the sponsors)** and the automated part of REW-09B (the tuning pass `autoplay rewards-tuning` and the owner verdict packet) are implemented; data in `assets/data/gameplay/rewards_v0.json` (schema 3, with the `sponsors` block) and `rewards_profiles_v0.json` / `rewards_tuning_pass_v0.json` (REW-09B). REW-08 and the AI-synergy rows and the human verdict of REW-09B are not done.** Owner's direction is to remove conventional item/gear management and reward expressive combat. Rewards are on by default once wired, `--no-rewards` opts out ([ADR-0012](../05-decisions/ADR-0012-rewards-on-by-default.md)). Read [REWARDS-01 spec](../01-design/combat-rewards-and-no-inventory-v1.md), [roadmap](../04-production/rewards-roadmap.md), [ADR-0010](../05-decisions/ADR-0010-combat-first-progression.md), `AGENTS.md`, [MVP controls](../01-design/mvp-controller-contract.md), [character horizon](../01-design/character-progression-horizon.md), [AUTOPLAY](../03-tech/autoplay-01-automated-gameplay-evaluation.md), AUDIENCE-01, CINE-01, CF02 and COMPANION designs **before any coding**.

## A. Global implementation contract

- Implementation: **100% existing Rust + Bevy**, fixed step, seeded randomness, Bevy-free pure gameplay domain. No ML code or Python in shipped runtime; do not start a second game engine. Version schemas.
- One authoritative defeat and no derived kill events from death visuals. Read the *current* `CombatEvent`, `DefeatCause`, `MoveId`, `ForceTier`, and hero attribution before extending. Do not pretend hypothetical enum names in this document already compile.
- No new persistent HUD bars, inventory screens, player attack buttons, consumable hotbar or sponsor UI at Floor 01 start. Existing `HudSettings` and native 640x360/400 captures remain the visual authority.
- Product decisions are accepted; numeric points, 8 s duration, effect strengths and card selection defaults are **experiments**, stored as JSON tuning with schema + validator. Roll back any failing option.
- Every implementation change is feature-flagged. **Amended by [ADR-0012](../05-decisions/ADR-0012-rewards-on-by-default.md) (owner, 2026-12-03): rewards are on by default once wired (including the default run), and `--no-rewards` opts out.** Fixtures and goldens pin `rewards=off` in their descriptor, so legacy `COMBAT_STATE`, camera, CINE and AUDIENCE goldens stay byte-identical. Changes with rewards on get independently versioned reward digests and replay evidence. (This line used to say rewards start **off** by default, including on `--demo`.)
- Stable hero identities, **not controller slot numbers**, govern attribution. AI and human control must not create new wallets or clone a grant on swap. Team modifiers are never per-player duplicated. Enemy material/immunity and story capability gates are always stronger than a reward.
- Any effect must create an *observable combat decision* (push, timing, setup, survival), not merely inflate global damage. Keep authored floor navigation and boss tells intact.
- Rebase on the merged **CF02-00 (#134, `a572b89f`, merged 2026-11-20)** and coordinate with the open **COMPANION-AI #129/#130/#131** PRs and the not-yet-merged CF02-A/B/H work. No simultaneous edits to shared combat, input, party, HUD or camera files without explicit API ownership transfer and rebasing.
- All PR/commit/doc/code text in English. No franchise-specific names baked into simulation IDs. Use source-backed chapter/lore evidence for eventual special objects; do not represent this concept as a franchise license.

## B. Event/versioned data proposal (compile only after reconciling source)

```rust
// Sketch only: resolve to existing combat/party types first.
struct SpectacleFactV1 {
    event_id: u64,          // derived: (attempt, attempt-local tick, per-tick ordinal); no event_id exists in CombatEvent today
    tick: u64,              // attempt-local, as in CombatEvent
    encounter_id: u32,      // provisional M1 scope (REW-01), replaced by STAGE-BOUNDARY-01
    target_id: u32,
    actor_hero: Option<HeroId>, // party::HeroId: Carl (demolitionist), Donut (caster)
    helper_hero: Option<HeroId>,
    fact: SpectacleFactKind,
    source: SourceAuthority, // human, companion, authored environment
}

struct RewardStateV1 {
    per_hero_momentum: [MomentumState; 2],
    active_team_floor_modifiers: Vec<FloorModifierId>, // len <= 2
    stage_receipts: BTreeSet<StageClearId>,
    event_receipts: BTreeSet<EventId>,
    campaign_capability_refs: Vec<CapabilityId>,
    reward_rng_state: u64,
    reward_rules_version: u32,
}
```

Prefer existing domain IDs / ordered sets and structs from the live repo. Use at most one allocation-bounded receipt store per active floor/attempt or a proven equivalent; no indefinite unbounded event history. There is no separate persistent item instance, stack count or slot UI. A deterministic story item is a capability flag.

**Source-of-truth fan-out:** `CombatState` authoritative event -> one immutable normalized event stream -> REW-01 evaluator and AUDIENCE observer and CINE presentational signal. The reward domain may apply grant effects to combat only via a stable explicitly owned adapter; the HUD only reads reward snapshots. Do not put `AudienceState` or `HudRuntime` inside `CombatState`. If true numeric viewer thresholds become mandatory, implement a separate domain-owned audience projection and parity migration first (see `REW-06` below).

## C. Numbered delivery order with independent PRs

### REW-00 — This design/ADR PR

- Verify status against current main/merged contracts, add product policy and catalogue, dependency roadmap, agent-ready specifications, backlog and horizon.
- Ensure all new links exist; docs CI green; independent top-tier design review for conflicting input, AI, 1P/2P, story and audience assumptions.
- No gameplay modules, sprites or reward flag in this PR.

### REW-01 — Pure scoring/evaluator domain

- Own new `src/rewards/events.rs` and `src/rewards/spectacle.rs` (or the closest idiomatic module structure after source inspection). Pure inputs from existing accepted combat event types. Add a normalization adapter **only when its source-file owner has released the seam**.
- **Normalise attribution into `party::HeroId`:** `CombatEvent::EnemyDefeated.instigator` is an `Option<u32>` (documented as a "player", in practice the hero index whichever pad drives it) and `CombatEvent::Hit` has no attacker, so hits are attributed through `MoveId::hero()` (a `u32`). Neither is a controller slot. Keep a swap / 2P pad-permutation fixture.
- **Derive event ids** as (attempt, attempt-local tick, per-tick ordinal); `CombatEvent` has no `event_id` and ticks restart at 1 after each `Restart`.
- **Provisional M1 encounter scope** (spec section 9): the attempt (`Restart`), the checkpoint segment between DEMO-01 `Respawn { checkpoint }` boundaries and `BossEngaged`, plus a **1800-tick (30 s) cooldown** exposed as a tunable knob. STAGE-BOUNDARY-01 later replaces it with a real encounter id through an explicit migration (versioned reward rules, new reward digests, legacy goldens untouched). REW-01 may start immediately on synthetic facts; it does not wait for CF02.
- Data-driven scoring, 180-tick chain window, integer repeat damping, skill-category uniqueness, manual-vs-companion source distinction, target/event dedupe, bounded processing and fixed-seed proof.
- Test category mix (a plain defeat never counts as a meaningful category), 3-second expiry, once-per-target explosion, wall knockdown vs harmless contact, authored anticipation not granting style, unknown instigator, two-hero contributions, no-gore-difference and changing pad/active hero ownership. Do not score CINE cosmetic triggers.
- Print separate, versioned `REWARD_STYLE_STATE` fixtures, never reuse `AUDIENCE_STATE` and do not change old hashes when off.

### REW-02 — Two small, real momentum effects

- **Hard prerequisites: REW-01, CF02-A (Q38 pounce hold, `src/goblin.rs` hold keyed on `MoveId::Pounce`) and CF02-B (`CombatEvent::WallSlam` / `BodyContact`).** CF02-00 (#134) is merged. The M1 probe and its human verdict run under `cf02_rules` (`--cf02`); legacy `--demo` has no hold, and legacy `GoblinContact` is "no damage" so it is not a meaningful category. Reason: the legacy arithmetic reaches only 335 of 350 points (jab to haymaker 70, damped repeat 35, shore-block kill 170, three plain defeats 60). Domain state under `src/rewards/momentum.rs`; small scene adapter in a serialized PR after the CF02 combat PRs.
- **Introduce the caps; do not assume them.** `src/` has no launch-impulse maximum and no enemy control-immunity cap. REW-02 adds both as data knobs with tests (a launch-impulse maximum for `RM-CARL-01`; a maximum total hold length for `RM-DONUT-01`, optionally bound to the CF02 Q38 hold length).
- `RM-CARL-01`: +12% clamped impulse for next two landed kicks, max 8 s; **no direct damage increase**; indirect wall-slam / body-contact outcomes under CF02-B are expected and counted in REW-09A (extra slams and contacts per buffed kick). Eligible kicks are a data list: default `PushKick`, plus CF02 `FollowKick` / `AirKick` only when those moves exist under `cf02_rules`. `RM-DONUT-01`: one pounce adds at most six legal hold ticks, max 8 s (no pre-biscuit magic). All numbers configurable; include non-effect guard for immune/invalid contacts.
- Tests: no buff on a routine solo kill, cap per encounter, expiry during hero switch, companion eligibility, two controllers, boss caps, save/retry and no perturbation of critical material. Show actual real Bevy A/B evidence. Manual gamepad verdict required.
- **Implemented (REW-02 PR), adopted defaults for the owner's game-feel review:**
  - Where: `src/rewards/momentum.rs` (pure buff state and the `momentum` tuning block), `src/rewards/runtime.rs` (evaluator plus momentum plus counters, the `REWARD_STATE v1` line), `src/combat_scene/rewards.rs` (the adapter: Carl's kick landing, Donut's pounce, the event feed, the hash), `src/goblin.rs` (`boost_launch_impulse`, `extend_hold`).
  - Numbers (all in `rewards_v0.json`): window 480 ticks (8 s); `RM-CARL-01` +12 percent horizontal launch impulse on the next 2 landed eligible kicks, **launch-impulse cap 200 px/s** (the push kick's 170 becomes 190.4; a cap never lowers a launch); `RM-DONUT-01` +6 hold ticks on the next pounce that starts the Q38 hold, **hold cap 26 ticks** (20 plus 6); at most 1 grant per hero per scope.
  - A kick is a landed eligible kick only when it **launches a living goblin** (a defeating kick, a hit on a committed swing, a boss and a llama cost no charge); the vertical impulse and the damage never change. Eligible kicks follow REW-Q4: `PushKick`, plus `FollowKick` and `AirKick` only under `cf02_rules`.
  - The buff belongs to a `HeroId` (never a pad slot, never whoever drives the hero); a restart, a checkpoint respawn, a room relaunch and `BossEngaged` all clear it (REW-AD-BOSS: the design doc's RM table says it ends on an encounter boundary, and the design doc outranks this work order) and open a fresh grant cap.
  - **Scope boundary at a room relaunch:** ticks and target ids restart in a new room process, so `RewardsRuntime::new` and `room_relaunch` feed the evaluator a `RoomRelaunch` input (a new attempt: no stale `chain_last`, cooldown, receipts or defeated set); `Restart`, `Respawn { checkpoint }` and `BossEngaged` are boundaries as before (REW-01).
  - Flag: `--no-rewards` opts out, `--rewards`, `--rewards on|off` and `--rewards=on|off` are explicit spellings, the last wins. **REW-AD-SCRIPTED (adopted default, ADR-0012): default on for a run a player plays or smokes; a scripted golden (a named `--fixture` or `--party-fixture`, `--autopilot`, a room or evidence pilot, the combat lab) defaults off** (it pins `rewards=off` in its invocation, so every golden, committed replay and eval log is byte-identical) and an explicit `--rewards` turns it on there. The QA flag `--rewards-probe` (fixture runs only, never recorded) forces a buff on both heroes at tick 0 for A/B captures.
  - **REW-AD-CUE:** the small momentum notice of the design doc section 10 is a presentation-only HUD chip under the buffed hero's plate (`KICK BOOST X2`, `POUNCE BOOST`, a brief start flash, no new art; `HudRuntime::set_momentum`, `PlateView::momentum`); it changes no sim hash.
  - PLAYTRACE descriptor: `rewards` is written only when true (absent means off, so every earlier recording verifies as before); a rewards-on recording also records the `rewards` feature flag and the `rewards_tuning` content pin, and the verifier rebuilds the run with `enable_rewards` at the same point as the binary.
  - Digests: a rewards-on run prints `REWARD_STATE v1 rules=.. momentum_rules=.. tuning=.. digest=..` next to `COMBAT_STATE`, and its `COMBAT_STATE` hash mixes the reward digest (rewards off mixes nothing).
- **M1 may be validated once REW-09A telemetry lands; stage choices/sponsors are not prerequisites.**

### STAGE-BOUNDARY-01 (upstream, coordinate owner)

- Audit current demo progression/respawn, checkpoint state, room stage clear and floor exit; write the smallest authoritative `StageCleared` and `FloorExited` contract with unique clear receipt + snapshot integration. Existing route progression is not proof of this API.
- Tests must distinguish encounter, stage, floor, attempt; verify repeated stage re-entry, full restart and death. Assign file ownership to existing scene/checkpoint lead.
- This is a first-class dependency in the roadmap, **not a hidden responsibility** of REW-02.
- **Implemented (REW-B, merged, game-feel review pending):** `StageCleared` / `FloorExited` are run-layer events of `f01_run::on_exit` (room = stage, floor end = floor exit, REW-Q5) with chained clear receipts; the lifetime table is `src/rewards/stage.rs`. See the [rewards roadmap ledger](../04-production/rewards-roadmap.md).
- **REW-AD-STAGE-OFF (adopted default, orchestrator):** `StageCleared` and `FloorExited` are emitted **only while the rewards are on**. With `--no-rewards` the run layer emits neither and writes no reward carry (`--no-rewards` = identity), because their receipts chain through the carried reward state. The carry a room accepts is a contiguous run of listed rooms in manifest order that ends immediately before it, starting at any listed room because a run can start mid-floor (an empty carry is the first room; no gap, no later room, not the room itself); the PLAYTRACE verifier runs the same checks. REW-C bumped the carry to version 2 (the offer receipt, the charges, the RNG state): see REW-04.

### REW-03 — Snapshot and lifetime engine

- Typed reward `snapshot()/restore()` with fixed-tick momentum, floor modifier stacks/charges, authoritatively consumed offer receipt, RNG seed and dedupe.
- On respawn restore exact defined checkpoint snapshot with no duplicate reward. Stage clear retains floor modifiers; floor exit removes them; campaign capability flags remain. `--no-rewards` (rewards off) = identity.
- Test three distinct transitions: stage clear -> checkpoint death, floor boundary, complete replay from same seed, plus mixed swap ownership.
- Do not invent a general cross-session persistence layer.
- **Implemented (REW-B):** `src/rewards/snapshot.rs`, `--f01-rewards` carry version 1, strictly parsed; the floor-modifier slot REW-C filled (carry version 2); no cross-session persistence (REW-Q6).

### REW-04 — Floor modifier catalogue and offers

- Read `assets/data/gameplay/rewards_v0.json` with schema validation (exact file name subject to current pipeline conventions). Include minimum 3 *meaningful, actually supported* proposals from RF-01..RF-06 and 3-card no-duplicate offer logic. No invalid pre-story cards; if fewer than 3 legitimate cards, use a smaller offer or skip without fake filler.
- `RF-01` (Carl wall-crash stagger) needs a stagger cap introduced here as a data knob with tests (no enemy resilience stat exists). `RF-05` triggers only on a human-controlled hero (the controlled hero in solo, either human hero in 2P) because `PartyTuning::solo_last_hp_guard` already keeps the uncontrolled solo hero at 1 HP or more.
- Exactly one team-owned selection per qualifying stage. At most two concurrent floor modifiers, choose replacement explicitly when at cap; never reroll repeatedly at same checkpoint. Log offer ID, choices, selection, resulting state and scene constraints.
- Scripted two-stage run tests: 1P and 2P, controller reassign, companion source, checkpoint retry, post-floor reset, seeded deterministic order. Balance the same-stage reward budget across 1P and 2P.
- **Implemented (REW-C PR), adopted defaults for the owner's game-feel review:**
  - Where: `src/rewards/cards.rs` (the catalogue types and validator, the seeded offer, the team cap and the explicit replacement, the 2P chooser, `RewardSnapshot::offer_for` and `resolve_offer`), the `catalogue` block of `rewards_v0.json` (schema 3), `src/rewards/runtime.rs` (live charges, the `REWARD_CARDS` line) and the three adapters (`src/combat_scene/rewards.rs`, `contacts_cf02.rs`, `goblin.rs`).
  - **Supported at runtime: RF-01, RF-03 and RF-05.** RF-02 (needs an aerial-recovery hook the CF02 air moves do not have), RF-04 (no Magic Missile finisher fact, and never before the biscuit) and RF-06 (the design keeps it disabled until an interaction playtest) are listed with the reason and are never offered. The validator refuses `supported` on a card with no runtime effect, so a card never does nothing.
  - `RF-01 WALL DANCER`: Carl's first wall crash of an encounter that leaves the goblin alive keeps it down 12 more ticks, capped at 18 (the stagger cap knob, `catalogue.wall_dancer`). Damage, the crash and the get-up are untouched. `RF-03 FELINE FOLLOW-UP`: Donut's first pounce of an encounter that starts the Q38 hold adds 6 hold ticks under its own cap of 32 (the momentum cap 26 is the floor, so the two stack). `RF-05 LAST SECOND PATCH`: once a **stage**, a damaging hit that leaves a **human-controlled** hero (the controlled hero in solo, either human in 2P, never the solo-guarded hero or a companion-driven one) on 1 HP heals 1 HP at the next tick; it never undoes a defeat, and a retry of the stage never refills it. RF-01 and RF-03 refill at every encounter boundary.
  - The offer: after the **first** clear of a cleared combat room (`catalogue.offer_rooms`, REW-Q7: never a rest room, the floor end `bos`, the Act I chase or guild, or the troglodyte run; the two room lists must cover every listed room, a test checks it), up to 3 distinct supported cards that are not already active, in a seeded Fisher-Yates order (the floor RNG state and the stage's clear receipt). A smaller offer is allowed, and so is none, never filler. The team holds at most 2 cards; taking a third needs an explicit replacement. A stage never offers twice and a retry of the stage draws the same offer (no reroll).
  - **Carry version 2** (`--f01-rewards`): each modifier is `{id, charges}`, the floor holds the offer receipts (`stage`, the receipt chained from the stage's clear receipt, the offered `cards`, the `chooser`, the card `taken`, the card `replaced`) and the RNG state (`rng`, 16 hex digits). A version 1 carry is **rejected by name** (it cannot prove an offer was not minted twice), not migrated. The lifetime rules are version 2. `check_rewards_carry` is unchanged (a contiguous run from any start). **Carry validation replays the offers:** besides the receipt chain, decoding replays every recorded offer from the floor seed (the stage is an offering room, the redrawn cards and receipt equal the record, P2 chooses only at an odd ordinal, the take, replacement or skip is legal) and compares the replayed active cards and RNG state with the carried ones, so a held card with no offer, a zeroed `rng`, an offer in a non-offering room, swapped cards or a wrong chooser is refused (exit 2). The format is unchanged. Replay draws with no held capability, which is sound while no supported card needs one.
  - Reward-on digests: a run with no card keeps the exact `COMBAT_STATE` and `REWARD_STATE` digests it had (the committed rewards-on golden changes only its `tuning=` hash, because the data file grew); a held card joins the digest with its charges.
  - Adopted questions: **REW-Q7** only cleared combat rooms offer cards; **REW-Q8** in 2P the chooser alternates per offered stage (P1, P2, P1, ...), the companion never chooses, and the seat (not the pad) chooses, so a reassigned controller keeps its turn; **REW-Q9** the headless, smoke and replay policy is the first card (at the cap it replaces the oldest card). New, raised here: **REW-Q12** no cue shows a card firing (momentum has its plate chip; a card has none, only the `REWARD_CARDS` line): add one after the owner plays; **REW-Q11** with three supported cards the offers shrink (3, 2, then 1 at the cap): the pool grows only when RF-02, RF-04 or RF-06 get an effect.

### REW-05 — CRT stage reward selection and score/choice evidence

- Reuse existing stage-end/CRT UI design, native pixel fonts and HUD setup. Do not copy external games' card artwork. Prove readibility at 640x360/400, real controller focus/highlight, reduced motion/high contrast, co-op choice ownership.
- Compare alternation of chooser per stage vs P1-only. Record the owner verdict before locking defaults. The AI never forces a selection. No pause in active enemy combat or cutscene collision.
- Stage-end optional style recap may be shown, but never invent a new permanently visible style counter or replace individual viewer plates.
- **Implemented (REW-C PR):** the cards are drawn on `room_clear_panel` by the lab overlay's own font and tones (`src/combat_lab_overlay.rs`; no new pixel art) from the pure menu of `src/rewards/menu.rs`: a header with the chooser, one row and one description line per card, a SKIP row, and at the cap a replacement screen (`TEAM IS FULL: REPLACE WHICH CARD WITH ...?`). Up/down (W, S, the arrows, the d-pad) move the focus, Enter, A or Start confirms, Backspace or B goes back from the replacement screen; the focus is a `>` and brackets, never color alone. In 2P only the chooser's keyboard (P1) or pad counts; a chooser whose pad is gone leaves the menu to anyone. `--hud-reduced-motion` keeps the focus caret steady, `--hud-high-contrast` lifts every tone to at least 7:1 and makes the panel opaque. The room-clear panel never opens during combat (it opens at the exit). Evidence: [`docs/evidence/rew-05-cards/`](../evidence/rew-05-cards/README.md). The choice is carried on the relaunch's `--f01-rewards`. Not compared yet: the P1-only chooser (the alternation is the adopted default, the owner's verdict decides).
  - **Owner notes (adopted defaults, owner game-feel verdict pending):** the **SKIP row** and the **alternating 2P chooser** (P1, P2, P1, ...) are adopted defaults, both marked "owner game-feel verdict pending" (this is the "record the owner verdict" step of REW-05; the P1-only comparison is still to do). **REW-Q11** is adopted by the orchestrator: offers shrink 3, 2, then 1 as cards go active, with no filler, and after the team cap every offer is a single-card swap; this is a game-feel note for the owner, who may change it in a follow-up PR.

### REW-09A — AUTOPLAY analysis, in parallel with REW-03/04

- Extend the existing AUTOPLAY Observation/reward telemetry with versioned, **non-privileged** reward observations where players would know them. Diagnostics may include privileged event details but not policy inputs. Reward-grant events are **not** an RL exploit objective by default.
- Repeat same seed sets disabled/enabled (reward probe under `cf02_rules`); report extra wall slams and extra body contacts per buffed Carl kick, encounter success, style category entropy, duplicate payout count, damage, clear time, unusual action repeats, active modifier pick skew. Include anti-farm bots and multi-hit loops.
- **Implemented (REW-02 PR):** `src/autoplay/rewards.rs` (the non-privileged `RewardObservationV1`: whether each hero's buff is live, its charges and the share of its window left, appended beside `ObservationV1`/`V2` without changing either schema; the privileged `RewardDiagnostics` for reports only) and `src/autoplay/rewards_report.rs` with the `rewards_report` binary (`target/rewards_report/rewards_report.{json,txt}`): 16 seeds by 8 policies (the three shipped bots, the reward-aware `buff_chaser`, the room's own `pilot_direct`, the `jab_farm` and `kick_farm` anti-farm bots, `idle`) plus three primed probe rows, each played with the rewards off and on on the real CF02 microarena. Not measured: category entropy over many encounters, modifier pick skew, the AI-synergy rows and every game-feel question (listed in the report).
- Keep 01C/PPO optional. Preserve the existing AUTOPLAY baseline, release build tests and real simulation.

### REW-06 — Later sponsor eligibility, gated by story

- Requires canonical `broadcast_live` unlock and authored sponsor opportunity. No Floor 01 opening audience. Sponsor threshold is independent of HUD; implement domain-owned notoriety milestones and bounded sponsor cooldowns using the same source facts.
- If a *numeric* audience threshold is wanted, this PR must **first** produce a separate coordinated AUDIENCE-01 migration extracting pure scoring and introducing an authoritative projection with digest parity against the original observer. Never read a rendered viewer number.
- Test fake authored anticipation, humiliation, explicit special feat, uncapped spikes, replay restart dedupe, which hero attracted attention, separate sponsor vs momentum criteria. No actual crate/grant yet.
- **Implemented (EXT-3 PR):** `src/rewards/notoriety.rs`; the spec and the adopted values are `docs/07-agents/f01-extras-workorder.md` section 5.1 and EXT-Q23..EXT-Q26, EXT-Q52..EXT-Q54. No numeric audience (the AUDIENCE-01 migration is not needed). Tests `spn_anticipation_zero`, `spn_humiliation_zero`, `spn_feat_counts_once`, `spn_uncapped_spike_zero`, `spn_restart_dedupe`, `spn_attention_hero`, `spn_ai_only_zero`, `spn_separate_from_momentum`.

### REW-07 — Sponsor grant resolution

- Safe delivery time, exactly one result per eligibility receipt, curated categories: immediate supply, existing floor boon, narrative one-off. No inventory slot. Deferred grant stays pending if combat still active; no guaranteed drop from any fixed view count.
- If story content is not canon-approved, keep placeholder generic original fixture only. Floor boon must count against the existing two-modifier cap, never spawn independent stacking system.
- Verify co-op ownership and solo companion attribution without increasing reward budget; visuals are optional until logic passes.
- **Implemented (EXT-3 PR):** `src/rewards/sponsor.rs` and its adapters; section 5.2 of the extras work order and EXT-Q27..EXT-Q35, EXT-Q55..EXT-Q57. Sponsor names and lines are the fan-concept layer, **draft, owner lore review pending**. The sponsors follow the rewards switch (on by default, off with `--no-rewards`). Tests `spn_one_result_per_receipt`, `spn_cooldown`, `spn_floor_cap_two`, `spn_no_grant_in_combat`, `spn_boon_counts_against_cap`, `spn_boon_replacement_keep`, `spn_boon_fallback_supply`, `spn_supply_story_gated`, `spn_story_cap_fixture_idempotent`, `spn_pending_dropped_at_floor_exit`, `spn_off_switch`, plus the carry forgery and migration tests.

### CAMPAIGN-SAVE-01 + REW-08 — Exceptional persistent objects

- Only after explicit campaign save contract and lore approval: a named object automatically unlocks a typed capability enhancement that survives floor transition. It cannot be removed/sold/equipped into armor slots.
- Example *mechanical pattern*: story-earned enhancement of existing punch collision, not the claim of an invented canonical item. Use existing character capability IDs and save migration. One story grant = one idempotent capability record.
- Assert that an item never appears before its story chapter; test old save compatibility and no regression to the single-special grammar.

### REW-09B — Human and automated acceptance / tuning

- Integrated 1P, local 2P and (when COMPANION 01E + AUTOPLAY-02a exist) AI synergy evaluation. Exercise 2 reward intensities plus disabled control. Record owner answers for fun, motivation, perception, fairness and stage-choice duration.
- Update the spec values/catalogue by evidence. A green unit test does not equal game-feel acceptance. Any reward that induces grind or passivity is deleted or retuned.
- Refuse wider rollout if effects overpower the boss, break actor gates, clash with dangerous camera cues or incentivize exploit loops.
- **Implemented (REW-D PR, automated part):** `autoplay rewards-tuning` ([evidence and findings](../evidence/rew-09b/README.md)). Two named intensity profiles are data (`assets/data/gameplay/rewards_profiles_v0.json`: `standard` is the shipped file, `bold` the strongest the validators allow; `src/rewards/profiles.rs` installs one per thread, the game never does). The pass plays the 20-room run on the real binary under the disabled control and both profiles (plus floor-card and primed conditions) on the 1P and 2P scripted policies over 8 seeds, the arena bots under both profiles and a threshold sweep, and judges six acceptance rows (REW-AD-PASS-1..6, thresholds in `rewards_tuning_pass_v0.json`). Result: every row holds at the shipped numbers and at bold, **no number is retuned** (**REW-AD-PASS-THRESHOLD adopted: keep 350**, orchestrator, PR #362 review; 400 was proposed for margin and rejected); open findings REW-Q11 (the offer collapses to one card) and REW-Q13 (the buff spends only on goblins). The owner verdict questions (fun, motivation, perception, fairness, choice duration) are in the [playtest packet](../04-production/f01-playtest-ready-01.md). **Implemented (EXT-1B part 2, REW-Q10 open, game feel pending):** the AI-synergy rows run on the `party_solo` env, not on the arena or the room pilots: `rewards: off|on|<intensity id>` in its config, the `ai_synergy` section of `rewards_report` (`rewards_report --ai-synergy`), the gates and targets of the [extras work order](f01-extras-workorder.md) section 3.3 and [`docs/evidence/ext-1b/`](../evidence/ext-1b/README.md#ext-1b-part-2-the-rew-09b-ai-synergy-rows). The `rewards_tuning::run_arena` seam is untouched; the room rows with a companion-driven policy (the `Plan::validate` / `RoomPlan` / `render_text` restructure by policy id) are not built (EXT-Q58). **Follow-up (PR #365 review, EXT-AD-DRIVER):** the momentum evaluator now checks who drives the hero at grant time; a chain that completes while its hero is companion-driven grants nothing and is counted in the diagnostics (`SynergyStats::driver_refused`), which enforces the "an AI-only chain never satisfies the threshold" rule for a mid-chain swap in the real solo game too. The chain's credit stays factual and the hero's once-per-scope eligibility is spent. The REW-Q10 metric counts a companion finisher with a human helper.

## D. Fixture and regression matrix (minimum)

| Test case | Expected |
| --- | --- |
| `rwd_routine_goblin_no_momentum` | Basic kill fun unchanged; no buff |
| `rwd_carl_wall_launch_then_environment` | Meaningful categories + one eligible Carl chain |
| `rwd_donut_pre_biscuit` | Feline buff eligible; zero magic grants |
| `rwd_same_target_explosion_dedupe` | One target, one defeat credit, one receipt |
| `rwd_repeat_mitigation` | No exponential style farming by the same move |
| `rwd_gore_preset_parity` | 1–4 / reduced presentation changes zero reward state |
| `rwd_cine_no_reward_feedback` | Cinematic trigger never recursively awards style |
| `rwd_viewer_spike_not_mastery` | Audience anticipation spike cannot issue momentum |
| `rwd_swap_and_pad_permutation` | Hero 0/1 stable despite swap/2P slot changes |
| `rwd_ai_assist_no_double_pay` | Credit remains factual, team grants once |
| `rwd_buffed_kick_indirect_outcomes` | `RM-CARL-01` adds no direct damage; extra slams/contacts are counted, not hidden |
| `rwd_solo_patch_human_hero_only` | `RF-05` never fires for the uncontrolled solo hero (already guarded) |
| `rwd_checkpoint_reentry_idempotent` | Duplicate stage clear cannot reroll |
| `rwd_stage_to_floor_reset` | Floor modifier lost at floor exit, story skill retained |
| `rwd_offer_story_gating` | No mana card before biscuit or bombs before unlock |
| `rwd_stage_choice_native_deck` | Real controller, no clipping or focus deadlock |
| `rwd_held_out_autoplay` | Per-seed A/B numbers and exploit report |
| `rwd_legacy_off_golden` | All existing unrelated goldens identical |

Replace fixture names with actual registry naming style after inspecting the current suite; do not assert any already exists. Store expected versioned hashes with a short human-readable scenario report.

## E. PR evidence / review checklist

Each implementation PR description must state: 
1. `REW-XX` ID, target milestone, exact upstream merged PRs and file owner, flag/status.
2. Domain changes vs Bevy presentation-only changes, event version/schema migration and old-hash parity.
3. At least one fixture proof command + test result + supported artifact, a real native screenshot or short capture for visible changes, and a fixed-seed replay digest.
4. 1P, 2P, AI companion scope, exact story unlock guard and resource/boss/material safety.
5. AUTOPLAY diagnostics for changed reward balance or an honest dependency blocker.
6. Independent top-tier design / code review after implementation plus CI green; merged gameplay remains **game-feel review pending** until owner trial per `AGENTS.md`.
7. Updated [roadmap ledger](../04-production/rewards-roadmap.md) and [backlog](../04-production/backlog.md), not a private agent-memory note.

Recommended validation **when supported by the current repo**:
```sh
python3 scripts/check_docs.py
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 scripts/validate_assets.py
```

Adapt real scenario CLI/CI names after inspecting them, and quote actual output. Do not mark reward effects 'proven fun' from headless metrics alone. This handoff is deliberately implementable by agents after the documented dependencies merge, without another speculative design round.
