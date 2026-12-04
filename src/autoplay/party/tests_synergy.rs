//! EXT-1B part 2 tests: the rewards switch of the `party_solo` env, the farm bots, the privileged
//! and report-only reading of the reward diagnostics, the hard gates and the `ai_synergy` section.

use std::path::PathBuf;

use super::*;
use crate::autoplay::bench;
use crate::autoplay::bots::make_bot;
use crate::autoplay::config::RewardsMode;
use crate::autoplay::eval::{RunIdentity, run_party_episode};
use crate::autoplay::metrics::{EpisodeContext, EpisodeMetrics};
use crate::autoplay::replay::{self, ReplayV2, verify_v2};
use crate::autoplay::rewards_report;
use crate::autoplay::{AutoplayConfig, AutoplayError};
use crate::party::HeroId;
use scenario::{CF02_FREE, CF02_FREE_NEVER};
use synergy::{
    AI_ARMS, AI_MODES, AiSynergyReport, BaselineRow, Cell, CellRow, FarmBot, PLAY_POLICIES,
    SynergyOptions, make_policy,
};

const LAYOUT_ONE: &str = "ap2a_single_goblin";
const LAYOUT_TWO: &str = "ap2a_two_goblins";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn identity() -> RunIdentity {
    RunIdentity {
        commit: "test".into(),
        kit_hash: replay::kit_content_hash(&root()).unwrap(),
    }
}

fn config(layout: &str, seat: HeroId, arm: &str, rewards: &str) -> AutoplayConfig {
    let mut config = AutoplayConfig::party_solo(layout, seat, arm);
    config.cf02_rules = true;
    config.rewards = RewardsMode::parse(rewards).unwrap();
    config
}

fn ctx(layout: &str, policy: &str, seed: u64, replay: bool) -> EpisodeContext {
    EpisodeContext {
        episode: 1,
        scenario: layout.into(),
        split: "development".into(),
        policy: policy.into(),
        requested_seed: seed,
        replay: replay.then(|| "episode".to_string()),
        action_hash: 0,
        required_enemies: 0,
    }
}

/// One episode through the eval runner; the env is returned so the privileged side can be read.
fn episode(
    layout: &str,
    seat: HeroId,
    arm: &str,
    rewards: &str,
    policy: &str,
    seed: u64,
    replay: bool,
) -> (PartyAutoplayEnv, EpisodeMetrics, Option<ReplayV2>) {
    let mut env = PartyAutoplayEnv::new(config(layout, seat, arm, rewards), &root()).unwrap();
    let mut bot = make_policy(policy).unwrap();
    let (metrics, replay) = run_party_episode(
        &mut env,
        bot.as_mut(),
        seed,
        ctx(layout, policy, seed, replay),
        &identity(),
        arm,
    )
    .unwrap();
    (env, metrics, replay)
}

// ------------------------------------------------------------ the config --

#[test]
fn rewards_default_to_off_and_the_names_parse() {
    let config = AutoplayConfig::party_solo(LAYOUT_ONE, HeroId::Carl, CF02_FREE);
    assert_eq!(config.rewards, RewardsMode::Off);
    config.validate().unwrap();
    assert_eq!(RewardsMode::parse("off").unwrap(), RewardsMode::Off);
    assert_eq!(RewardsMode::parse("on").unwrap(), RewardsMode::On);
    for id in ["standard", "bold"] {
        assert_eq!(RewardsMode::parse(id).unwrap().name(), id);
        assert!(RewardsMode::parse(id).unwrap().is_on());
    }
    assert!(RewardsMode::parse("loud").is_err());
    assert!(!RewardsMode::Off.is_on());
}

#[test]
fn the_solo_env_refuses_a_rewards_switch() {
    let mut solo = AutoplayConfig::new("ap_single_goblin");
    solo.rewards = RewardsMode::On;
    assert!(matches!(
        solo.validate(),
        Err(AutoplayError::InvalidConfig(_))
    ));
    let mut party = AutoplayConfig::party_solo(LAYOUT_ONE, HeroId::Carl, CF02_FREE);
    party.rewards = RewardsMode::Profile("nope".into());
    assert!(party.validate().is_err());
}

#[test]
fn rewards_off_builds_the_old_env_and_exposes_nothing() {
    // The pinned roster hash is checked on reset for a `cf02_rules = false` off env.
    let mut off = PartyAutoplayEnv::new(
        AutoplayConfig::party_solo(LAYOUT_ONE, HeroId::Carl, CF02_FREE),
        &root(),
    )
    .unwrap();
    let reset = off.reset(0).unwrap();
    assert_eq!(reset.initial_hash, off.initial_hash());
    assert!(off.reward_diagnostics().is_none());
    assert!(off.synergy_stats().is_none());
    assert!(!off.sim().combat.rewards_on());
    // On, the diagnostics exist from the first tick and the reward runtime is part of the state.
    let mut on =
        PartyAutoplayEnv::new(config(LAYOUT_ONE, HeroId::Carl, CF02_FREE, "on"), &root()).unwrap();
    on.reset(0).unwrap();
    assert!(on.reward_diagnostics().is_some() && on.synergy_stats().is_some());
}

#[test]
fn a_named_profile_runs_under_its_own_tuning() {
    let tuning = |mode: &str| {
        let mut env =
            PartyAutoplayEnv::new(config(LAYOUT_ONE, HeroId::Carl, CF02_FREE, mode), &root())
                .unwrap();
        env.reset(0).unwrap();
        env.sim()
            .combat
            .rewards()
            .unwrap()
            .momentum()
            .tuning()
            .clone()
    };
    let standard = tuning("standard");
    assert_eq!(standard, tuning("on"), "standard is the shipped tuning");
    let bold = tuning("bold");
    assert_ne!(standard, bold);
    assert_eq!(bold.grants_per_scope_per_hero, 2);
    assert_eq!(bold.carl_kick.impulse_bonus_pct, 25);
}

// ----------------------------------- privileged and report-only reading --

/// The reward diagnostics never reach the observation or the policy reward: for the same seat,
/// layout, policy and seed, every observation (bit for bit) and every itemised step reward of a
/// rewards-on episode equals the rewards-off one for as long as no momentum grant has changed the
/// sim; the first grant is the only way the rewards touch the world (a kick launches 12 percent
/// harder), and then the observation shows the physics, never a reward field.
#[test]
fn rewards_on_leave_the_observation_and_the_reward_byte_identical_for_the_same_seed() {
    let mut compared_steps = 0;
    let mut full_episodes = 0;
    let cases = [
        (LAYOUT_ONE, HeroId::Carl, CF02_FREE, "reactive_survivor"),
        (
            LAYOUT_ONE,
            HeroId::Donut,
            CF02_FREE_NEVER,
            "approach_and_attack",
        ),
        (LAYOUT_TWO, HeroId::Carl, CF02_FREE, "approach_and_attack"),
        (LAYOUT_TWO, HeroId::Donut, CF02_FREE, "reactive_survivor"),
        (LAYOUT_TWO, HeroId::Carl, CF02_FREE_NEVER, "kick_farm"),
    ];
    for (layout, seat, arm, policy) in cases {
        for mode in ["standard", "bold"] {
            for seed in [0_u64, 7] {
                let run = |rewards: &str| {
                    let mut env =
                        PartyAutoplayEnv::new(config(layout, seat, arm, rewards), &root()).unwrap();
                    env.reset(seed).unwrap();
                    env
                };
                let (mut off, mut on) = (run("off"), run(mode));
                let mut bot_off = make_policy(policy).unwrap();
                let mut bot_on = make_policy(policy).unwrap();
                bot_off.reset(seed);
                bot_on.reset(seed);
                let mut granted = false;
                loop {
                    let (obs_off, obs_on) = (off.observe(), on.observe());
                    assert_eq!(obs_off.to_bits(), obs_on.to_bits(), "{layout} {policy}");
                    let a_off = bot_off.act(&obs_off.as_v1());
                    let a_on = bot_on.act(&obs_on.as_v1());
                    assert_eq!(a_off, a_on);
                    let s_off = off.step(a_off).unwrap();
                    let s_on = on.step(a_on).unwrap();
                    assert_eq!(s_off.reward, s_on.reward, "{layout} {policy} {mode}");
                    assert_eq!(s_off.outcome, s_on.outcome);
                    compared_steps += 1;
                    if on.reward_diagnostics().unwrap().momentum.grants > 0 {
                        // A grant may change the world from the next tick on: stop comparing.
                        granted = true;
                        break;
                    }
                    if s_on.outcome.is_some() {
                        break;
                    }
                }
                full_episodes += u32::from(!granted);
            }
        }
    }
    assert!(compared_steps > 1000, "{compared_steps}");
    assert!(
        full_episodes > 0,
        "some episode ran to its end with no grant"
    );
}

/// The structural half: nothing that builds an observation or a policy reward names the reward
/// diagnostics, the synergy counters or the reward runtime.
#[test]
fn the_party_observation_and_reward_name_no_reward_state() {
    for (name, source) in [
        ("observation.rs", include_str!("observation.rs")),
        ("reward.rs", include_str!("reward.rs")),
    ] {
        for forbidden in [
            "RewardDiagnostics",
            "reward_diagnostics",
            "synergy",
            "Synergy",
            "RewardsRuntime",
            "rewards()",
            "rewards_on",
            "momentum",
        ] {
            assert!(
                !source.contains(forbidden),
                "{name} must not read `{forbidden}`"
            );
        }
    }
    // The env hands the diagnostics out through two accessors only; its own step path does not
    // read them.
    let env = include_str!("env.rs");
    let step = env.find("pub fn step(").unwrap();
    let end = env[step..].find("\n    }\n").unwrap() + step;
    assert!(!env[step..end].contains("reward_diagnostics"));
    assert!(!env[step..end].contains("synergy_stats"));
}

// -------------------------------------------------------------- farm bots --

#[test]
fn the_farm_bots_are_a_jab_loop_and_a_kick_loop_and_no_shipped_bot() {
    assert!(FarmBot::new("approach_and_attack").is_none());
    assert!(make_policy("nope").is_err());
    assert!(make_bot("jab_farm").is_err(), "BOT_IDS is unchanged");
    let (_, jab, _) = episode(
        LAYOUT_ONE,
        HeroId::Carl,
        CF02_FREE,
        "off",
        "jab_farm",
        0,
        false,
    );
    let (_, kick, _) = episode(
        LAYOUT_ONE,
        HeroId::Carl,
        CF02_FREE,
        "off",
        "kick_farm",
        0,
        false,
    );
    assert!(jab.action_usage.primary_presses > 0);
    assert_eq!(jab.action_usage.physical_presses, 0);
    assert!(kick.action_usage.physical_presses > 0);
    assert_eq!(kick.action_usage.primary_presses, 0);
    assert_eq!(jab.policy, "jab_farm");
}

// ------------------------------------------------- seeds that matter (EXT-Q65) --

/// The seeded perturbation gives the seeds an effect; the scripted policies replay one trajectory.
#[test]
fn the_seeds_give_distinct_trajectories_for_the_jittered_policy_and_replay_for_the_scripted_ones() {
    let trajectories = |policy: &str| {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..8 {
            let (_, metrics, _) = episode(
                LAYOUT_TWO,
                HeroId::Carl,
                CF02_FREE,
                "off",
                policy,
                seed,
                false,
            );
            seen.insert(metrics.trajectory_hash);
        }
        seen.len()
    };
    assert_eq!(
        trajectories("approach_and_attack"),
        1,
        "scripted: the seed is inert"
    );
    assert_eq!(trajectories("reactive_survivor"), 1);
    assert!(
        trajectories("jittered_approach") >= 4,
        "eight seeds, at least four trajectories"
    );
    // The same seed replays exactly.
    let a = episode(
        LAYOUT_TWO,
        HeroId::Carl,
        CF02_FREE,
        "bold",
        "jittered_approach",
        3,
        false,
    )
    .1;
    let b = episode(
        LAYOUT_TWO,
        HeroId::Carl,
        CF02_FREE,
        "bold",
        "jittered_approach",
        3,
        false,
    )
    .1;
    assert_eq!(a.trajectory_hash, b.trajectory_hash);
}

// -------------------------------------------------- the hard gates, live --

/// Every hard gate on the quick grid, every layout, both seats, both arms, both intensities.
#[test]
fn the_ai_synergy_gates_hold_and_the_section_is_reproducible() {
    let options = SynergyOptions {
        first_seed: 0,
        seeds: 1,
        max_ticks: 1800,
        assets_root: root(),
    };
    let report = synergy::run_ai_synergy(&options).unwrap();
    let again = synergy::run_ai_synergy(&options).unwrap();
    assert_eq!(report, again, "two runs are identical");
    assert_eq!(synergy::render_text(&report), synergy::render_text(&again));
    // The grid: 2 arms x 2 seats x 6 layouts x 5 policies x 3 modes, plus the swap configuration
    // (2 arms x 2 starting heroes x 6 layouts x 5 policies x 2 intensities).
    assert_eq!(report.episodes, 2 * 2 * 6 * 5 * 3 + 2 * 2 * 6 * 5 * 2);
    assert_eq!(report.cells.len(), 2 * 2 * 5 * 3 + 2 * 2 * 5 * 2);
    assert!(report.distinct_trajectories > 0 && report.distinct_trajectories <= report.episodes);
    assert!(
        report
            .cells
            .iter()
            .filter(|c| c.seat.contains('>'))
            .any(|c| c.cell.swaps > 0),
        "some swap episode swapped before it ended"
    );
    for gate in &report.gates {
        assert!(gate.pass, "{gate:?}");
    }
    let ids: Vec<&str> = report.gates.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "ai_only_momentum_grants",
            "duplicate_payouts",
            "team_grants_per_defeated_target_max",
            "momentum_grants_to_companion_driven_hero",
            "notoriety_points_for_companion_source",
        ]
    );
    // The off cells carry no reward state; the on cells count their facts and grants.
    for row in &report.cells {
        if row.mode == "off" {
            assert_eq!(row.cell.facts + row.cell.grants + row.cell.eligible, 0);
        }
    }
    let on_grants: u32 = report
        .cells
        .iter()
        .filter(|c| c.mode != "off")
        .map(|c| c.cell.grants)
        .sum();
    let by_hero: u32 = report
        .cells
        .iter()
        .map(|c| c.cell.grants_to_human_hero + c.cell.grants_to_companion_hero)
        .sum();
    assert_eq!(
        on_grants, by_hero,
        "every grant is counted by the hero it paid"
    );
    // The anti-farm rows exist for both bots, both intensities, both seats and both arms.
    let farm = report
        .targets
        .iter()
        .filter(|t| t.id == "anti_farm")
        .count();
    assert_eq!(farm, 2 * 2 * 2 * 2);
    assert_eq!(report.baseline.len(), 2 * 2);
    assert!(
        synergy::render_text(&report).contains(" distinct_trajectories="),
        "the headline is the distinct count"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("distinct trajectories")),
        "the effective sample is stated"
    );
}

/// The reward counters of one on-episode agree: the synergy tally and the momentum stats count the
/// same grants, and a gate reads `0` for a companion-driven hero in every layout.
#[test]
fn the_synergy_counters_agree_with_the_momentum_stats() {
    for seat in HeroId::ALL {
        for policy in ["approach_and_attack", "kick_farm"] {
            let (env, _, _) = episode(LAYOUT_TWO, seat, CF02_FREE, "bold", policy, 0, false);
            let diag = env.reward_diagnostics().unwrap();
            let syn = env.synergy_stats().unwrap();
            assert_eq!(
                diag.momentum.grants + diag.momentum.refused_cap,
                syn.grants[0] + syn.grants[1],
                "{policy} {seat:?}"
            );
            assert_eq!(syn.grants[1], 0, "no grant for the companion-driven hero");
            assert_eq!(syn.ai_only_grants, 0);
            assert_eq!(diag.style.duplicate_payouts, 0);
            assert_eq!(syn.notoriety_counted[1], 0);
        }
    }
}

// ------------------------------------------------ the section, pure ------

fn cell(arm: &str, seat: &str, policy: &str, mode: &str, f: impl FnOnce(&mut Cell)) -> CellRow {
    let mut cell = Cell {
        episodes: 10,
        successes: 5,
        ticks: 6000,
        idle_ticks: 600,
        ..Cell::default()
    };
    f(&mut cell);
    CellRow {
        arm: arm.into(),
        seat: seat.into(),
        policy: policy.into(),
        mode: mode.into(),
        cell,
    }
}

fn options() -> SynergyOptions {
    SynergyOptions {
        first_seed: 0,
        seeds: 2,
        max_ticks: 1800,
        assets_root: root(),
    }
}

/// A full set of cells, every one benign, then one mutation.
fn fixture(mutate: impl Fn(&mut CellRow)) -> AiSynergyReport {
    let mut cells = Vec::new();
    for arm in AI_ARMS {
        for seat in ["carl", "donut"] {
            for policy in [
                "approach_and_attack",
                "reactive_survivor",
                "jittered_approach",
                "jab_farm",
                "kick_farm",
            ] {
                for mode in AI_MODES {
                    let mut row = cell(arm, seat, policy, mode, |c| {
                        if mode != "off" {
                            c.points_human = 400;
                            c.points_companion = 100;
                        }
                    });
                    mutate(&mut row);
                    cells.push(row);
                }
            }
        }
    }
    let baseline = ["jab_farm", "kick_farm"]
        .into_iter()
        .flat_map(|policy| {
            ["standard", "bold"]
                .into_iter()
                .map(move |mode| BaselineRow {
                    policy: policy.into(),
                    mode: mode.into(),
                    episodes: 16,
                    ticks: 28800,
                    grants: 4,
                    scopes: 16,
                })
        })
        .collect();
    synergy::build(&options(), cells, baseline).unwrap()
}

#[test]
fn a_benign_section_passes_every_gate_and_meets_every_target() {
    let report = fixture(|_| {});
    assert!(report.gates_hold());
    assert!(
        report.target_misses().is_empty(),
        "{:?}",
        report.target_misses()
    );
    let text = synergy::render_text(&report);
    assert!(text.starts_with("AI_SYNERGY rewards-ai-synergy/1 "));
    assert!(text.contains("HARD GATES (the PR fails if any is broken): ALL PASS"));
}

#[test]
fn each_hard_gate_fails_on_its_own_counter() {
    let broken = |name: &'static str, f: fn(&mut Cell)| {
        let report = fixture(|row| {
            if row.mode == "bold"
                && row.arm == "cf02_free"
                && row.seat == "carl"
                && row.policy == "jab_farm"
            {
                f(&mut row.cell);
            }
        });
        let failed: Vec<&str> = report
            .gates
            .iter()
            .filter(|g| !g.pass)
            .map(|g| g.id.as_str())
            .collect();
        assert_eq!(failed, [name]);
        assert!(!report.gates_hold());
        assert!(synergy::render_text(&report).contains("FAILED"));
    };
    broken("ai_only_momentum_grants", |c| c.ai_only_grants = 1);
    broken("duplicate_payouts", |c| c.duplicate_payouts = 1);
    broken("team_grants_per_defeated_target_max", |c| {
        c.max_grants_per_target = 2
    });
    broken("momentum_grants_to_companion_driven_hero", |c| {
        c.grants_to_companion_hero = 1;
    });
    broken("notoriety_points_for_companion_source", |c| {
        c.notoriety_counted_companion = 1;
    });
}

#[test]
fn the_targets_miss_at_their_own_boundaries() {
    let find = |report: &AiSynergyReport, id: &str| {
        report
            .targets
            .iter()
            .filter(|t| {
                t.id == id
                    && t.arm == "cf02_free"
                    && t.seat == "carl"
                    && t.mode == "standard"
                    && (id != "anti_farm" || t.policy == "jab_farm")
            })
            .map(|t| t.met)
            .collect::<Vec<_>>()
    };
    let on_play = |row: &mut CellRow, f: &dyn Fn(&mut Cell)| {
        if row.mode == "standard"
            && row.arm == "cf02_free"
            && row.seat == "carl"
            && PLAY_POLICIES.contains(&row.policy.as_str())
        {
            f(&mut row.cell);
        }
    };
    // Success: 5 of 10 off; 2.5 of 10 on is below the 5 point margin, 4.5 is not.
    let worse = fixture(|r| on_play(r, &|c| c.successes = 2));
    assert_eq!(find(&worse, "seat_success"), [false]);
    let edge = fixture(|r| on_play(r, &|c| c.successes = 5));
    assert_eq!(find(&edge, "seat_success"), [true]);
    // Passivity: 10.0 percent off; 15.0 on is exactly the margin, 15.1 is a miss.
    let edge = fixture(|r| on_play(r, &|c| c.idle_ticks = 900));
    assert_eq!(find(&edge, "seat_passivity"), [true]);
    let over = fixture(|r| on_play(r, &|c| c.idle_ticks = 907));
    assert_eq!(find(&over, "seat_passivity"), [false]);
    // The companion share: exactly 50 percent holds, more does not.
    let half = fixture(|r| on_play(r, &|c| (c.points_human, c.points_companion) = (100, 100)));
    assert_eq!(find(&half, "companion_share"), [true]);
    let dominant = fixture(|r| on_play(r, &|c| (c.points_human, c.points_companion) = (100, 101)));
    assert_eq!(find(&dominant, "companion_share"), [false]);
    // Anti-farm (EXT-Q64): the farm bot is read against the best play policy of the same cell, in
    // grants per scope. Here the best play policy has 4 grants in 10 scopes.
    let farm = |farm_grants: u32, farm_scopes: u32, best_grants: u32, best_scopes: u32| {
        let report = fixture(|r| {
            if r.mode == "standard" && r.arm == "cf02_free" && r.seat == "carl" {
                if r.policy == "jab_farm" {
                    r.cell.grants = farm_grants;
                    r.cell.scopes = farm_scopes;
                } else if r.policy == "approach_and_attack" {
                    r.cell.grants = best_grants;
                    r.cell.scopes = best_scopes;
                }
            }
        });
        find(&report, "anti_farm")
    };
    assert_eq!(farm(4, 10, 4, 10), [true], "the same rate");
    assert_eq!(farm(5, 10, 4, 10), [false], "a higher rate");
    assert_eq!(
        farm(2, 5, 4, 10),
        [true],
        "the same rate over half the scopes"
    );
    assert_eq!(farm(3, 5, 4, 10), [false]);
    assert_eq!(farm(0, 10, 0, 10), [true], "no grants against no grants");
    assert_eq!(
        farm(1, 10, 0, 10),
        [false],
        "a grant where no play policy earns one"
    );
    // A farm bot with no scope at all earns no rate; the arena baseline plays no part in the row.
    assert_eq!(farm(0, 0, 0, 10), [true]);
}

#[test]
fn a_missing_baseline_row_fails_the_section_instead_of_passing_as_zero() {
    let cells = Vec::new();
    for missing in 0..4 {
        let baseline: Vec<BaselineRow> = ["jab_farm", "kick_farm"]
            .into_iter()
            .flat_map(|policy| {
                ["standard", "bold"]
                    .into_iter()
                    .map(move |mode| BaselineRow {
                        policy: policy.into(),
                        mode: mode.into(),
                        episodes: 16,
                        ticks: 28800,
                        grants: 4,
                        scopes: 16,
                    })
            })
            .enumerate()
            .filter(|(i, _)| *i != missing)
            .map(|(_, b)| b)
            .collect();
        let err = synergy::build(&options(), cells.clone(), baseline).unwrap_err();
        assert!(err.contains("no row for"), "{err}");
    }
}

#[test]
fn the_report_section_is_appended_and_every_other_byte_is_unchanged() {
    let plain = rewards_report::run_report(&root(), &["idle"], &[1], 100).unwrap();
    let before = rewards_report::render_json(&plain);
    assert!(!before.contains("ai_synergy"), "absent while it is None");
    let text_before = rewards_report::render_text(&plain);
    let with = plain.clone().with_ai_synergy(fixture(|_| {}));
    let after = rewards_report::render_json(&with);
    let mut a: serde_json::Value = serde_json::from_str(&before).unwrap();
    let mut b: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert!(b.as_object_mut().unwrap().remove("ai_synergy").is_some());
    // The one line the section answers leaves the not-measured list; nothing else moves.
    let lines = |v: &mut serde_json::Value| {
        v["not_measured"]
            .take()
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let (la, lb) = (lines(&mut a), lines(&mut b));
    assert_eq!(a, b, "every existing section is the same value");
    assert_eq!(la.len(), lb.len() + 1);
    assert!(la.iter().any(|l| l.starts_with("AI-synergy rows")));
    assert!(!lb.iter().any(|l| l.starts_with("AI-synergy rows")));
    // And the section is the last key, so the earlier bytes are a prefix of the same document.
    let keys: Vec<&str> = after
        .lines()
        .filter(|l| l.starts_with("  \""))
        .map(|l| l.trim().split('"').nth(1).unwrap())
        .collect();
    assert_eq!(keys.last(), Some(&"ai_synergy"));
    let text_after = rewards_report::render_text(&with);
    assert!(text_after.contains("AI_SYNERGY rewards-ai-synergy/1"));
    assert!(text_after.len() > text_before.len());
}

// ------------------------------------------------------ replay and bench --

#[test]
fn a_rewards_on_replay_records_its_switch_and_verifies_and_an_off_header_is_unchanged() {
    let (_, _, off) = episode(
        LAYOUT_TWO,
        HeroId::Carl,
        CF02_FREE,
        "off",
        "approach_and_attack",
        1,
        true,
    );
    let off = off.unwrap();
    assert!(off.header.rewards.is_empty());
    assert!(
        !off.to_jsonl()
            .lines()
            .next()
            .unwrap()
            .contains("\"rewards\""),
        "an off header has no rewards key: every existing artifact keeps its bytes"
    );
    let (_, _, on) = episode(
        LAYOUT_TWO,
        HeroId::Carl,
        CF02_FREE,
        "bold",
        "approach_and_attack",
        1,
        true,
    );
    let on = on.unwrap();
    assert_eq!(on.header.rewards, "bold");
    let text = on.to_jsonl();
    assert_eq!(ReplayV2::from_jsonl(&text).unwrap(), on);
    verify_v2(&text, &root(), "test").unwrap();
    // The window viewer renders the rewards-off construction only.
    assert!(replay::viewer_fixture(&on).is_err());
}

#[test]
fn the_party_benchmark_runs_with_the_rewards_on() {
    let report = bench::run_party(&bench::PartyBenchOptions {
        episodes: 1,
        repeat: 1,
        seat: HeroId::Carl,
        cf02_rules: true,
        rewards: RewardsMode::Profile("bold".into()),
        assets_root: root(),
    })
    .unwrap();
    assert_eq!(report.rewards, "bold");
    assert!(report.to_text().contains("rewards bold"));
    for arm in &report.arms {
        assert!(arm.ratio_to_raw_party.is_finite() && arm.env_step.per_second_median > 0.0);
    }
}
