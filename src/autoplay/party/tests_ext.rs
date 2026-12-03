//! EXT-1A tests (02a-C and 02a-D): the six-companion registry and its pins,
//! `cf02_rules` in `party_solo`, the kill-policy selector, the party reward,
//! the `autoplay-episode/2` replay, determinism, the attribution invariants and
//! the eval and compare output.

use std::path::PathBuf;

use super::*;
use crate::autoplay::bots::{BOT_IDS, make_bot};
use crate::autoplay::env::Outcome;
use crate::autoplay::eval::{
    PartyEvalOptions, ReplayMode, RunIdentity, compare_party, evaluate_party, parse_seed_range,
    party_invariants, resolve_party_scenarios, run_party_episode,
};
use crate::autoplay::metrics::{EpisodeContext, EpisodeMetrics, METRICS_SCHEMA};
use crate::autoplay::replay::{
    self, REPLAY_SCHEMA, REPLAY_SCHEMA_V2, ReplayError, ReplayV2, verify_v2,
};
use crate::autoplay::{ActionV1, AutoplayConfig, AutoplayError};
use crate::env_kit::EnvKit;
use crate::party::HeroId;
use crate::party_scene::PartyFixtureSim;

use scenario::{
    CF02_ASSIST, CF02_FREE, CF02_FREE_NEVER, COMPANION_IDS, COMPANION_V0_FACTUAL,
    COMPANION_V0_NEVER, FOLLOW_AND_JUMP_BOT,
};

const LAYOUT: &str = "assets/levels/floor01/corridor_abc_sample.json";
const BISCUIT: &str = "ap2a_two_goblins_biscuit";

/// The six pinned pre-entry hashes of the roster, in roster order. The
/// companion is not part of the pre-entry state, so every id shares them.
const PINS: [u64; 6] = [
    0xbde5_4184_e0c6_befb,
    0x89de_e33c_081a_bf93,
    0x5e88_a024_1da9_32d7,
    0xc9c6_b42f_bbb1_d698,
    0xbbf1_59d5_a5e5_267d,
    0xfc59_516e_a203_d277,
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("autoplay-ext1a-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn identity() -> RunIdentity {
    RunIdentity {
        commit: "test".into(),
        kit_hash: replay::kit_content_hash(&root()).unwrap(),
    }
}

fn config(scenario: &str, seat: HeroId, companion: &str, cf02: bool) -> AutoplayConfig {
    let mut config = AutoplayConfig::party_solo(scenario, seat, companion);
    config.cf02_rules = cf02;
    config
}

fn env_with(scenario: &str, seat: HeroId, companion: &str, cf02: bool) -> PartyAutoplayEnv {
    PartyAutoplayEnv::new(config(scenario, seat, companion, cf02), &root()).unwrap()
}

fn ctx(scenario: &str, policy: &str, seed: u64, replay: bool) -> EpisodeContext {
    EpisodeContext {
        episode: 1,
        scenario: scenario.into(),
        split: "development".into(),
        policy: policy.into(),
        requested_seed: seed,
        replay: replay.then(|| "episode".to_string()),
        action_hash: 0,
        required_enemies: 0,
    }
}

/// One episode through the eval runner.
fn episode(
    scenario: &str,
    seat: HeroId,
    companion: &str,
    cf02: bool,
    policy: &str,
    seed: u64,
    replay: bool,
) -> (EpisodeMetrics, Option<ReplayV2>) {
    let mut env = env_with(scenario, seat, companion, cf02);
    let mut bot = make_bot(policy).unwrap();
    run_party_episode(
        &mut env,
        bot.as_mut(),
        seed,
        ctx(scenario, policy, seed, replay),
        &identity(),
        companion,
    )
    .unwrap()
}

fn party(e: &EpisodeMetrics) -> &super::metrics::PartyMetrics {
    e.party
        .as_ref()
        .expect("a party episode has a party object")
}

// ------------------------------------------------------- registry and pins --

#[test]
fn every_companion_id_has_a_roster_with_the_thirty_new_pins_and_the_old_ones() {
    assert_eq!(COMPANION_IDS.len(), 6);
    let kit = EnvKit::load(&root(), LAYOUT).unwrap();
    let mut pinned = 0;
    for id in COMPANION_IDS {
        let roster = scenario::roster(id).unwrap();
        assert_eq!(roster.len(), ROSTER_LEN_PIN);
        for (entry, pin) in roster.iter().zip(PINS) {
            assert_eq!(entry.initial_hash, pin, "{id} {}", entry.id);
            assert_eq!(entry.companion, id);
            let sim = PartyFixtureSim::new(&kit, 360, entry.fixture).unwrap();
            assert_eq!(sim.state_hash(), pin, "{id} {}", entry.id);
            // The roster tuning is the id's `uncontrolled_hero`, nothing else.
            let hero = scenario::uncontrolled_hero_of(id).unwrap();
            assert_eq!(entry.fixture.tuning.uncontrolled_hero, hero, "{id}");
            assert_eq!(format!("{hero:?}"), entry.uncontrolled_hero, "{id}");
            let mut env = env_with(entry.id, HeroId::Carl, id, false);
            assert_eq!(env.reset(0).unwrap().initial_hash, pin);
            pinned += 1;
        }
    }
    assert_eq!(
        pinned, 36,
        "6 ids x 6 layouts: 30 new pins and the 6 old ones"
    );
    // Same layouts and fingerprints for every companion.
    let fjb = scenario::roster(FOLLOW_AND_JUMP_BOT).unwrap();
    for id in COMPANION_IDS {
        let roster = scenario::roster(id).unwrap();
        for (a, b) in fjb.iter().zip(&roster) {
            assert_eq!(a.id, b.id);
            assert_eq!(
                scenario::layout_fingerprint(a.fixture),
                scenario::layout_fingerprint(b.fixture)
            );
        }
    }
}

const ROSTER_LEN_PIN: usize = 6;

#[test]
fn the_tuning_hash_tags_are_distinct_and_the_registry_names_the_kill_policy() {
    let hashes: Vec<u64> = COMPANION_IDS
        .iter()
        .map(|id| party_tuning_hash(&scenario::roster(id).unwrap()[0].fixture.tuning))
        .collect();
    let mut unique = hashes.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 6, "the six companions hash differently");
    // The follow-and-jump bot's hash is the pinned one (byte-identical).
    assert_eq!(hashes[0], 0x6593_418b_436d_c999);
    for (id, policy) in [
        (FOLLOW_AND_JUMP_BOT, "n/a"),
        (CF02_ASSIST, "factual"),
        (COMPANION_V0_NEVER, "never"),
        (COMPANION_V0_FACTUAL, "factual"),
        (CF02_FREE, "factual"),
        (CF02_FREE_NEVER, "never"),
    ] {
        assert_eq!(scenario::kill_policy_label(id), Some(policy), "{id}");
    }
    assert_eq!(scenario::kill_policy_label("x"), None);
    assert!(scenario::uncontrolled_hero_of("x").is_none());
}

// ---------------------------------------------------------------- cf02_rules --

#[test]
fn cf02_rules_off_keeps_the_pinned_construction_and_on_builds_the_cf02_state() {
    for seat in HeroId::ALL {
        let mut off = env_with(BISCUIT, seat, CF02_FREE, false);
        let mut on = env_with(BISCUIT, seat, CF02_FREE, true);
        let off_info = off.reset(0).unwrap();
        let on_info = on.reset(0).unwrap();
        assert_eq!(off_info.initial_hash, PINS[5], "off is the pinned hash");
        assert!(!off_info.cf02_rules && on_info.cf02_rules);
        assert_ne!(on_info.initial_hash, PINS[5], "on is a different state");
        // Both episodes are deterministic and differ from each other.
        let run = |env: &mut PartyAutoplayEnv| {
            let mut bot = make_bot("approach_and_attack").unwrap();
            bot.reset(0);
            for _ in 0..400 {
                if env
                    .step(bot.act(&env.observe().as_v1()))
                    .unwrap()
                    .outcome
                    .is_some()
                {
                    break;
                }
            }
            env.state_hash()
        };
        let a = run(&mut off);
        let b = run(&mut on);
        assert_ne!(a, b);
        let mut again = env_with(BISCUIT, seat, CF02_FREE, true);
        again.reset(0).unwrap();
        assert_eq!(run(&mut again), b);
    }
}

#[test]
fn the_header_and_the_party_object_record_cf02_rules() {
    for cf02 in [false, true] {
        let (m, r) = episode(
            BISCUIT,
            HeroId::Carl,
            CF02_FREE,
            cf02,
            "approach_and_attack",
            0,
            true,
        );
        assert_eq!(party(&m).cf02_rules, cf02);
        assert_eq!(r.unwrap().header.cf02_rules, cf02);
    }
}

// ------------------------------------------------------------------- reward --

#[test]
fn the_party_reward_profiles_carry_the_ap_q32_numbers_as_data() {
    use super::reward::{DEFAULT_PARTY_REWARD_ID, PartyRewardProfile};
    assert_eq!(DEFAULT_PARTY_REWARD_ID, "combat-party-v1");
    let all = PartyRewardProfile::all();
    assert_eq!(all.len(), 2);
    let sparse = PartyRewardProfile::by_id("sparse-party-v1").unwrap();
    assert_eq!(
        (
            sparse.success,
            sparse.defeat,
            sparse.abandoned,
            sparse.timeout
        ),
        (1.0, -1.0, -1.0, 0.0)
    );
    assert_eq!(
        (
            sparse.enemy_defeated,
            sparse.seat_hurt,
            sparse.companion_hurt,
            sparse.tick
        ),
        (0.0, 0.0, 0.0, 0.0)
    );
    let combat = PartyRewardProfile::by_id("combat-party-v1").unwrap();
    assert_eq!(
        (
            combat.success,
            combat.defeat,
            combat.abandoned,
            combat.timeout
        ),
        (10.0, -10.0, -10.0, 0.0)
    );
    assert_eq!(
        (
            combat.enemy_defeated,
            combat.seat_hurt,
            combat.companion_hurt,
            combat.tick
        ),
        (1.0, -1.0, 0.0, -0.001)
    );
    assert!(
        PartyRewardProfile::by_id("combat-v1").is_err(),
        "v1 ids are solo-only"
    );
    // The default config uses combat-party-v1; the v1 ids are rejected in party_solo
    // and the party ids are rejected by the solo env.
    assert_eq!(
        AutoplayConfig::party_solo(BISCUIT, HeroId::Carl, FOLLOW_AND_JUMP_BOT).reward_id,
        "combat-party-v1"
    );
    let mut solo = AutoplayConfig::new("ap_two_goblins_wide");
    solo.reward_id = "sparse-party-v1".into();
    assert!(matches!(
        solo.validate(),
        Err(AutoplayError::InvalidConfig(_))
    ));
    let mut p = AutoplayConfig::party_solo(BISCUIT, HeroId::Carl, FOLLOW_AND_JUMP_BOT);
    p.reward_id = "sparse-v1".into();
    assert!(matches!(p.validate(), Err(AutoplayError::InvalidConfig(_))));
    p.reward_id = "sparse-party-v1".into();
    p.validate()
        .expect("the sparse party profile is valid in party_solo");
}

#[test]
fn the_reward_is_team_credit_once_per_id_with_seat_hurt_and_a_tick_cost() {
    use super::reward::{PartyRewardProfile, PartyRewardTracker};
    use crate::combat::{CombatEvent, DefeatCause, ForceTier};
    let defeat = |target, instigator| CombatEvent::EnemyDefeated {
        tick: 5,
        target,
        cause: DefeatCause::Melee,
        force: ForceTier::Routine,
        instigator,
    };
    let hurt = |hero| CombatEvent::HeroHurt {
        tick: 5,
        source: 0,
        health_left: 2,
        hero,
    };
    let profile = PartyRewardProfile::by_id("combat-party-v1").unwrap();
    // Seat Carl: the companion's defeat pays the same as the seat's (team credit).
    let mut t = PartyRewardTracker::new(profile.clone(), HeroId::Carl, &[0, 1]);
    let b = t.step(
        &[defeat(0, Some(1)), defeat(0, Some(0)), defeat(1, None)],
        3,
        None,
    );
    assert_eq!(b.defeats.len(), 2, "once per id, any instigator");
    assert_eq!(b.enemy_defeated, 2.0);
    assert_eq!(b.tick, -0.003);
    assert_eq!(b.terminal, 0.0);
    let b = t.step(&[defeat(0, Some(0)), defeat(7, Some(0))], 1, None);
    assert!(
        b.defeats.is_empty(),
        "a repeated or non-required id pays nothing"
    );
    // Hurts: the seat pays, the companion pays `companion_hurt` (0 as data).
    let mut t = PartyRewardTracker::new(profile.clone(), HeroId::Donut, &[0]);
    let b = t.step(
        &[hurt(HeroId::Donut), hurt(HeroId::Donut), hurt(HeroId::Carl)],
        1,
        None,
    );
    assert_eq!((b.seat_hurt_events, b.companion_hurt_events), (2, 1));
    assert_eq!(b.seat_hurt, -2.0);
    assert_eq!(b.companion_hurt, 0.0);
    // Terminal values and the running total.
    let b = t.step(&[], 1, Some(Outcome::Success));
    assert_eq!(b.terminal, 10.0);
    assert_eq!(t.total(), -2.0 - 0.001 + (10.0 - 0.001));
    let mut t = PartyRewardTracker::new(profile, HeroId::Carl, &[0]);
    assert_eq!(t.step(&[], 1, Some(Outcome::Defeat)).terminal, -10.0);
    let mut t = PartyRewardTracker::new(
        PartyRewardProfile::by_id("sparse-party-v1").unwrap(),
        HeroId::Carl,
        &[0],
    );
    assert_eq!(
        t.step(&[defeat(0, Some(0))], 5, Some(Outcome::Timeout))
            .total(),
        0.0
    );
}

#[test]
fn the_episode_return_is_the_sum_of_the_step_rewards_and_reset_events_are_never_paid() {
    for seat in HeroId::ALL {
        let mut env = env_with(BISCUIT, seat, CF02_ASSIST, true);
        env.reset(0).unwrap();
        assert_eq!(env.episode_return(), 0.0, "nothing is paid by reset");
        let mut bot = make_bot("approach_and_attack").unwrap();
        bot.reset(0);
        let mut total = 0.0;
        loop {
            let step = env.step(bot.act(&env.observe().as_v1())).unwrap();
            total += step.reward.total();
            if step.outcome.is_some() {
                break;
            }
        }
        assert_eq!(env.episode_return().to_bits(), total.to_bits());
    }
}

// ----------------------------------------------------------- kill selector --

/// A non-lethal script: nothing the AI does can be lethal, so the two kill
/// policies hash identically on every tick (only a lethal AI hit may differ).
#[test]
fn cf02_free_and_cf02_free_never_hash_alike_until_a_lethal_ai_hit() {
    // Non-lethal: the goblin is far away for the whole script.
    let idle = ActionV1::new([1, 0, 0, 0, 0, 0]).unwrap();
    for seat in HeroId::ALL {
        let mut free = env_with("ap2a_single_goblin_far", seat, CF02_FREE, true);
        let mut never = env_with("ap2a_single_goblin_far", seat, CF02_FREE_NEVER, true);
        free.reset(0).unwrap();
        never.reset(0).unwrap();
        for tick in 0..60 {
            free.step(idle).unwrap();
            never.step(idle).unwrap();
            assert_eq!(
                free.state_hash(),
                never.state_hash(),
                "{seat:?} tick {tick}"
            );
        }
        assert_eq!(never.party_metrics(CF02_FREE_NEVER).glances, 0);
    }
    // The policy only matters once an enemy is weak enough for an AI hit to be
    // lethal (the director skips such a press under `never`, and a started one
    // glances), which needs an earlier hit on it: until some enemy has been
    // hit the two arms hash alike, whoever plays.
    let mut diverged = 0;
    for seat in HeroId::ALL {
        for scenario in ["ap2a_two_goblins", "ap2a_two_goblins_wide_biscuit", BISCUIT] {
            for policy in BOT_IDS {
                let mut free = env_with(scenario, seat, CF02_FREE, true);
                let mut never = env_with(scenario, seat, CF02_FREE_NEVER, true);
                free.reset(0).unwrap();
                never.reset(0).unwrap();
                let (mut bot_a, mut bot_b) = (make_bot(policy).unwrap(), make_bot(policy).unwrap());
                bot_a.reset(1);
                bot_b.reset(1);
                for _ in 0..600 {
                    // The same observation on both while they are in the same state.
                    let a = bot_a.act(&free.observe().as_v1());
                    let b = bot_b.act(&never.observe().as_v1());
                    assert_eq!(a, b, "while the states are equal the observations are");
                    let (fa, fb) = (free.step(a).unwrap(), never.step(b).unwrap());
                    if free.state_hash() != never.state_hash() {
                        let hit = |env: &PartyAutoplayEnv| {
                            env.episode_events()
                                .iter()
                                .any(|e| matches!(e, crate::combat::CombatEvent::Hit { .. }))
                        };
                        assert!(
                            hit(&free) && hit(&never),
                            "{scenario} {policy} {seat:?}: the arms differ before any enemy was hit"
                        );
                        diverged += 1;
                        break;
                    }
                    if fa.outcome.is_some() || fb.outcome.is_some() {
                        break;
                    }
                }
            }
        }
    }
    assert!(
        diverged > 0,
        "the grid must reach a lethal AI hit, or the check proves nothing"
    );
}

#[test]
fn the_selector_never_arms_never_kill_directly_and_the_factual_arms_can() {
    // Seat Carl, companion Donut: the companion is the hero that glances.
    let mut never_glances = 0;
    let mut factual_direct = 0;
    for (id, factual) in [
        (COMPANION_V0_NEVER, false),
        (CF02_FREE_NEVER, false),
        (COMPANION_V0_FACTUAL, true),
        (CF02_FREE, true),
        (CF02_ASSIST, true),
    ] {
        for scenario in ["ap2a_two_goblins", BISCUIT, "ap2a_two_goblins_wide_biscuit"] {
            for policy in BOT_IDS {
                let (m, _) = episode(scenario, HeroId::Carl, id, true, policy, 0, false);
                let p = party(&m);
                if factual {
                    factual_direct += p.heroes["donut"].kills_direct;
                    assert_eq!(
                        p.glances_by_reason["policy"], 0,
                        "{id}: factual has no policy glance"
                    );
                } else {
                    assert_eq!(
                        p.heroes["donut"].kills_direct, 0,
                        "{id} {scenario} {policy}"
                    );
                    never_glances += p.glances_by_reason["policy"];
                }
            }
        }
    }
    assert!(
        never_glances > 0,
        "the never arms must glance for the check to mean anything"
    );
    assert!(
        factual_direct > 0,
        "a factual arm lets the companion land a direct kill"
    );
}

// ------------------------------------------------------- attribution grid --

#[test]
fn the_attribution_invariants_hold_on_the_quick_grid_for_every_arm_and_seat() {
    // 6 arms x 2 seats x 6 layouts x 3 bots x 4 seeds, all under cf02_rules on.
    let mut episodes = 0;
    for id in COMPANION_IDS {
        for seat in HeroId::ALL {
            let mut rows = Vec::new();
            for entry in scenario::roster(id).unwrap() {
                let mut env = env_with(entry.id, seat, id, true);
                for policy in BOT_IDS {
                    let mut bot = make_bot(policy).unwrap();
                    for seed in 0..4 {
                        let (m, _) = run_party_episode(
                            &mut env,
                            bot.as_mut(),
                            seed,
                            ctx(entry.id, policy, seed, false),
                            &identity(),
                            id,
                        )
                        .unwrap();
                        assert_eq!(m.schema, METRICS_SCHEMA);
                        rows.push(m);
                        episodes += 1;
                    }
                }
            }
            let arm = eval_arm(id, seat, &rows);
            for (name, holds) in party_invariants(&arm, &rows) {
                assert!(holds, "{id} {seat:?}: {name}");
            }
        }
    }
    assert_eq!(episodes, 6 * 2 * 6 * 3 * 4);
}

fn eval_arm(
    id: &str,
    seat: HeroId,
    rows: &[EpisodeMetrics],
) -> crate::autoplay::eval::PartyArmFile {
    use super::metrics::PartyArmSummary;
    let refs: Vec<&EpisodeMetrics> = rows.iter().collect();
    crate::autoplay::eval::PartyArmFile {
        schema: crate::autoplay::eval::PARTY_ARM_SCHEMA.into(),
        companion: id.into(),
        seat: seat_name(seat).into(),
        cf02_rules: true,
        kill_policy: scenario::kill_policy_label(id).unwrap().into(),
        pooled: PartyArmSummary::of(id, &refs),
        by_policy: Vec::new(),
    }
}

// --------------------------------------------------------------- the replay --

#[test]
fn a_replay_v2_round_trips_and_re_simulates_to_the_same_hashes_for_every_arm_and_seat() {
    let mut verified = 0;
    for id in COMPANION_IDS {
        for seat in HeroId::ALL {
            for cf02 in [false, true] {
                let (_, replay) = episode(BISCUIT, seat, id, cf02, "approach_and_attack", 2, true);
                let replay = replay.unwrap();
                assert_eq!(replay.header.schema, REPLAY_SCHEMA_V2);
                assert_eq!(replay.header.obs_version, 2);
                assert_eq!(replay.header.obs_projection, "v1");
                assert_eq!(replay.header.mode, "party_solo");
                assert_eq!(
                    replay.header.seat_entry,
                    if seat == HeroId::Donut {
                        "swap_entry_tick"
                    } else {
                        "idle_entry_tick"
                    }
                );
                assert_eq!(replay.header.assist_window_ticks, 90);
                assert_eq!(
                    replay.header.companion_data_hash,
                    if id == FOLLOW_AND_JUMP_BOT {
                        "none".to_string()
                    } else {
                        "d64d7be01a400c43".to_string()
                    }
                );
                let text = replay.to_jsonl();
                let parsed = ReplayV2::from_jsonl(&text).unwrap();
                assert_eq!(parsed, replay);
                assert_eq!(parsed.to_jsonl(), text);
                // The first action line is tick 2 (tick 1 is the injected entry).
                assert!(text.lines().nth(1).unwrap().contains("\"t\":2"));
                let report = verify_v2(&text, &root(), "test").unwrap();
                assert_eq!(report.checkpoints, replay.checkpoints.len());
                verified += 1;
            }
        }
    }
    assert_eq!(verified, 24);
}

#[test]
fn the_v1_and_v2_readers_reject_each_others_files_by_schema() {
    let (_, replay) = episode(
        BISCUIT,
        HeroId::Carl,
        CF02_FREE,
        true,
        "approach_and_attack",
        0,
        true,
    );
    let v2 = replay.unwrap().to_jsonl();
    assert_eq!(
        replay::Replay::from_jsonl(&v2).unwrap_err(),
        ReplayError::UnsupportedSchema(REPLAY_SCHEMA_V2.into())
    );
    // A real /1 file from the solo env.
    let mut solo =
        crate::autoplay::AutoplayEnv::new(AutoplayConfig::new("ap_two_goblins_wide"), &root())
            .unwrap();
    let mut bot = make_bot("approach_and_attack").unwrap();
    let (_, v1) = crate::autoplay::eval::run_episode(
        &mut solo,
        bot.as_mut(),
        0,
        ctx("ap_two_goblins_wide", "approach_and_attack", 0, true),
        &identity(),
    )
    .unwrap();
    let v1_text = v1.unwrap().to_jsonl();
    assert!(v1_text.contains(REPLAY_SCHEMA));
    assert_eq!(
        verify_v2(&v1_text, &root(), "test").unwrap_err(),
        ReplayError::UnsupportedSchema(REPLAY_SCHEMA.into())
    );
    // The solo path still verifies its own /1 artifact.
    replay::verify(&v1_text, &root(), "test").unwrap();
}

#[test]
fn every_header_mismatch_is_rejected_with_an_error_naming_the_field() {
    let (_, replay) = episode(
        BISCUIT,
        HeroId::Donut,
        CF02_FREE_NEVER,
        true,
        "approach_and_attack",
        0,
        true,
    );
    let good = replay.unwrap().to_jsonl();
    verify_v2(&good, &root(), "test").unwrap();
    let tamper = |field: &str, from: &str, to: &str| {
        let first = good.lines().next().unwrap();
        let needle = format!("\"{field}\":{from}");
        assert!(first.contains(&needle), "{needle} in the header");
        let edited = first.replacen(&needle, &format!("\"{field}\":{to}"), 1);
        let text = good.replacen(first, &edited, 1);
        verify_v2(&text, &root(), "test").unwrap_err().to_string()
    };
    for (field, from, to) in [
        ("mode", "\"party_solo\"", "\"solo\""),
        ("seat_entry", "\"swap_entry_tick\"", "\"idle_entry_tick\""),
        (
            "uncontrolled_hero",
            "\"Companion(Cf02FreeNever)\"",
            "\"Companion(Cf02Free)\"",
        ),
        ("kill_policy", "\"never\"", "\"factual\""),
        ("companion_data_hash", "\"d64d7be01a400c43\"", "\"none\""),
        (
            "party_tuning_hash",
            &format!("\"{}\"", party_hash_of(CF02_FREE_NEVER)),
            "\"0000000000000000\"",
        ),
        ("donut_setup", "\"unlocked:8\"", "\"locked\""),
        ("obs_version", "2", "1"),
        ("action_repeat", "1", "4"),
        ("assist_window_ticks", "90", "60"),
        (
            "kit_hash",
            &format!("\"{}\"", kit_hash_text()),
            "\"0000000000000000\"",
        ),
        (
            "scenario_fingerprint",
            &format!("\"{}\"", fingerprint_of(CF02_FREE_NEVER)),
            "\"x\"",
        ),
    ] {
        let message = tamper(field, from, to);
        assert!(message.contains(field), "{field}: {message}");
    }
    // The seat: a Donut seat re-run as Carl is a seat_entry mismatch first.
    let message = tamper("seat", "\"donut\"", "\"carl\"");
    assert!(message.contains("seat_entry"), "{message}");
    // A companion id swapped for another registry id names the identity it breaks.
    let message = tamper(
        "companion_profile",
        "\"cf02_free_never\"",
        "\"cf02_assist\"",
    );
    assert!(message.contains("uncontrolled_hero"), "{message}");
    let message = tamper("companion_profile", "\"cf02_free_never\"", "\"nope\"");
    assert!(message.contains("nope"), "{message}");
    // The cf02 switch changes the fresh state, which the verifier compares.
    let message = tamper("cf02_rules", "true", "false");
    assert!(message.contains("initial state_hash"), "{message}");
}

fn party_hash_of(id: &str) -> String {
    format!(
        "{:016x}",
        party_tuning_hash(&scenario::roster(id).unwrap()[5].fixture.tuning)
    )
}

fn kit_hash_text() -> String {
    format!("{:016x}", replay::kit_content_hash(&root()).unwrap())
}

fn fingerprint_of(id: &str) -> String {
    scenario::layout_fingerprint(scenario::roster(id).unwrap()[5].fixture)
}

#[test]
fn a_tampered_action_trace_or_checkpoint_fails_the_replay() {
    let (_, replay) = episode(
        BISCUIT,
        HeroId::Carl,
        CF02_ASSIST,
        true,
        "approach_and_attack",
        0,
        true,
    );
    let replay = replay.unwrap();
    let mut bad = replay.clone();
    bad.actions[40] = ActionV1::new([0, 1, 1, 1, 0, 0]).unwrap();
    assert!(matches!(
        verify_v2(&bad.to_jsonl(), &root(), "test"),
        Err(ReplayError::Mismatch(_))
    ));
    let mut bad = replay.clone();
    bad.checkpoints[0].state_hash = "0000000000000000".into();
    assert!(matches!(
        verify_v2(&bad.to_jsonl(), &root(), "test"),
        Err(ReplayError::Mismatch(_))
    ));
    let mut bad = replay;
    bad.checkpoints.remove(0);
    assert!(matches!(
        verify_v2(&bad.to_jsonl(), &root(), "test"),
        Err(ReplayError::Mismatch(_))
    ));
}

// ------------------------------------------------------ determinism and eval --

fn options(out: PathBuf, id: &str, seat: HeroId, replays: ReplayMode) -> PartyEvalOptions {
    PartyEvalOptions {
        seat,
        companion: id.into(),
        cf02_rules: true,
        scenarios: resolve_party_scenarios("all", id).unwrap(),
        policies: BOT_IDS.iter().map(|s| (*s).to_string()).collect(),
        first_seed: 0,
        seeds: 2,
        max_ticks: 1800,
        replays,
        out,
        assets_root: root(),
        commit: "test".into(),
    }
}

#[test]
fn two_runs_of_the_same_eval_are_byte_identical_and_every_replay_verifies() {
    let (a, b) = (scratch("det-a"), scratch("det-b"));
    let sa = evaluate_party(&options(
        a.clone(),
        CF02_FREE,
        HeroId::Donut,
        ReplayMode::All,
    ))
    .unwrap();
    let _sb = evaluate_party(&options(
        b.clone(),
        CF02_FREE,
        HeroId::Donut,
        ReplayMode::All,
    ))
    .unwrap();
    assert_eq!(sa.episodes_total, 6 * 3 * 2);
    for file in [
        "episodes.json",
        "aggregate.json",
        "manifest.json",
        "party_arm.json",
        "party_episodes.csv",
        "party_aggregate.csv",
        "party_eval.txt",
    ] {
        let (x, y) = (
            std::fs::read(a.join(file)).unwrap(),
            std::fs::read(b.join(file)).unwrap(),
        );
        assert!(!x.is_empty(), "{file}");
        assert_eq!(x, y, "{file} is byte-identical");
    }
    // 100% of the episodes re-simulate from their /2 replay to the same hashes.
    let mut verified = 0;
    for e in &sa.episodes {
        let path = a.join(e.replay.as_ref().expect("replays all"));
        let text = std::fs::read_to_string(&path).unwrap();
        let report = verify_v2(&text, &root(), "test").unwrap();
        assert_eq!(report.final_state_hash, e.final_state_hash);
        assert_eq!(report.event_hash, e.event_hash);
        verified += 1;
    }
    assert_eq!(verified, sa.episodes.len());
    // The summary and the CSVs carry the arm and the invariants.
    let text = std::fs::read_to_string(a.join("party_eval.txt")).unwrap();
    assert!(text.contains("arm: cf02_free  seat: donut  kill_policy: factual  cf02_rules: on"));
    assert!(text.contains("PASS boss_ai_kills = 0"));
    assert!(!text.contains("FAIL"));
    let csv = std::fs::read_to_string(a.join("party_episodes.csv")).unwrap();
    assert_eq!(csv.lines().count(), 1 + 36);
    let header_cols = csv.lines().next().unwrap().split(',').count();
    assert!(csv.lines().all(|l| l.split(',').count() == header_cols));
    // compare reads the written arm files back.
    let compared = compare_party(&[a.clone(), b.clone()]).unwrap();
    assert!(compared.contains("cf02_free donut cf02=on"));
    assert!(compared.matches("cf02_free donut cf02=on  ").count() >= 2);
    let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
}

#[test]
fn eval_helpers_parse_seeds_scenarios_and_reject_bad_input() {
    assert_eq!(parse_seed_range("0..15").unwrap(), (0, 16));
    assert_eq!(parse_seed_range("3..3").unwrap(), (3, 1));
    for bad in ["", "5", "3..2", "a..b", "0..", "..4"] {
        assert!(parse_seed_range(bad).is_err(), "{bad}");
    }
    assert_eq!(resolve_party_scenarios("all", CF02_FREE).unwrap().len(), 6);
    assert_eq!(resolve_party_scenarios("dev", CF02_FREE).unwrap().len(), 3);
    assert_eq!(
        resolve_party_scenarios("holdout", CF02_FREE).unwrap().len(),
        3
    );
    assert_eq!(
        resolve_party_scenarios(&format!("{BISCUIT},{BISCUIT}"), CF02_FREE)
            .unwrap()
            .len(),
        1
    );
    assert!(resolve_party_scenarios("ap_two_goblins_wide", CF02_FREE).is_err());
    assert!(resolve_party_scenarios("all", "nope").is_err());
    assert!(compare_party(&[]).is_err());
    assert!(compare_party(&[PathBuf::from("/nonexistent-run")]).is_err());
}

// ----------------------------------------------------- bundles and glance log --

#[test]
fn the_party_metrics_do_not_depend_on_how_the_ticks_are_bundled() {
    // A held action stream, so a bundle of four is the same four ticks as four steps.
    let held = [
        ActionV1::new([2, 0, 0, 0, 0, 0]).unwrap(),
        ActionV1::new([2, 0, 1, 0, 0, 0]).unwrap(),
        ActionV1::new([1, 0, 1, 1, 0, 0]).unwrap(),
    ];
    for seat in HeroId::ALL {
        let run = |repeat: u32| {
            let mut config = config(BISCUIT, seat, CF02_FREE, true);
            config.action_repeat = repeat;
            let mut env = PartyAutoplayEnv::new(config, &root()).unwrap();
            env.reset(0).unwrap();
            // 30 bundles of 4 ticks (or 120 single steps), each action held 4 ticks.
            'run: for block in 0..30 {
                for _ in 0..(4 / repeat) {
                    if env
                        .step(held[block % held.len()])
                        .unwrap()
                        .outcome
                        .is_some()
                    {
                        break 'run;
                    }
                }
            }
            (
                env.party_metrics(CF02_FREE),
                env.state_hash(),
                env.tick_count(),
            )
        };
        assert_eq!(run(1), run(4), "{seat:?}");
    }
}

#[test]
fn clearing_the_glance_log_every_tick_never_changes_the_state_hash() {
    use crate::autoplay::party::env::build_sim;
    use crate::autoplay::party::observation::observe_v2;
    use crate::input::RawInput;
    let kit = EnvKit::load(&root(), LAYOUT).unwrap();
    let fixture = scenario::roster(CF02_FREE_NEVER).unwrap()[5].fixture;
    let mut drained = build_sim(&kit, fixture, true).unwrap();
    let mut kept = build_sim(&kit, fixture, true).unwrap();
    let mut bot = make_bot("approach_and_attack").unwrap();
    bot.reset(0);
    let mut glances = 0;
    for tick in 0..400 {
        let action = if tick == 0 {
            ActionV1::new([1, 0, 0, 0, 0, 0]).unwrap()
        } else {
            bot.act(
                &observe_v2(
                    &drained.scene,
                    &drained.combat,
                    &drained.party,
                    HeroId::Carl,
                )
                .0
                .as_v1(),
            )
        };
        let raw = RawInput {
            swap: false,
            ..action.to_raw_input()
        };
        for sim in [&mut drained, &mut kept] {
            sim.step_slots([raw, RawInput::NONE]);
        }
        // Only one of the two ever empties its diagnostic logs.
        glances += drained.combat.take_glances().len();
        drained.combat.take_companion_events();
        assert_eq!(drained.state_hash(), kept.state_hash(), "tick {tick}");
    }
    // The sim that never drained holds exactly the glances the other one counted.
    assert_eq!(kept.combat.take_glances().len(), glances);
    assert!(
        glances > 0,
        "the script must reach a glance or the check is vacuous"
    );
}

// ----------------------------------------------------------- the replay viewer --

/// EXT-Q42: the viewer fixture re-simulates a `/2` artifact through the game's own
/// party path (`PartyFixtureSim::new` and the fixture script, which is what
/// `floor01_scene --party-fixture` runs) to the artifact's own checkpoint hashes.
/// An artifact recorded under `cf02_rules = true` is refused.
#[test]
fn the_viewer_fixture_replays_every_arm_and_seat_to_the_artifacts_checkpoints() {
    let kit = EnvKit::load(&root(), LAYOUT).unwrap();
    let mut checked = 0;
    for id in COMPANION_IDS {
        for seat in HeroId::ALL {
            for policy in ["approach_and_attack", "random_legal"] {
                let (_, replay) = episode(BISCUIT, seat, id, false, policy, 1, true);
                let replay = replay.unwrap();
                let fixture = replay::viewer_fixture(&replay).unwrap();
                let mut sim = PartyFixtureSim::new(&kit, 360, fixture).unwrap();
                let mut next = replay.checkpoints.iter().peekable();
                for tick in 1..=replay.end.ticks {
                    sim.step_scripted();
                    while let Some(c) = next.next_if(|c| c.t == tick) {
                        assert_eq!(
                            format!("{:016x}", sim.state_hash()),
                            c.state_hash,
                            "{id} {seat:?} {policy} tick {tick}"
                        );
                    }
                }
                assert!(next.peek().is_none());
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 24);
    let (_, replay) = episode(
        BISCUIT,
        HeroId::Carl,
        CF02_FREE,
        true,
        "approach_and_attack",
        0,
        true,
    );
    match replay::viewer_fixture(&replay.unwrap()) {
        Err(ReplayError::VersionMismatch { field, .. }) => assert_eq!(field, "cf02_rules"),
        other => panic!("a cf02_rules = true artifact must be refused, got {other:?}"),
    }
}
