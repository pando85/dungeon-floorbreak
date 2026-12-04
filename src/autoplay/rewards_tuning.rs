//! REW-09B: the automated tuning pass of the rewards (`autoplay rewards-tuning`).
//!
//! The pass answers, with numbers, the questions of the REW-09B work order that a
//! machine can answer, over a **fixed seed set**, for the disabled control and for
//! two named reward intensity profiles (`standard`, the shipped numbers, and `bold`,
//! the strongest the validators allow; [`crate::rewards::profiles`]):
//!
//! - **the full 20-room run** (the order of `assets/levels/f01_late/manifest.json`),
//!   played room by room by the committed scripted pilots on the **real game binary**
//!   (`floor01_scene --headless-floor01-smoke`, one process per room, the reward carry
//!   chained from room to room exactly as the floor run chains it), by two scripted
//!   policies: `carl_1p` and `duo_2p` (see `rewards_tuning_pass_v0.json`);
//! - **the arena bots** of REW-09A on the CF02 microarena under each profile, the
//!   anti-farm loops among them ([`super::rewards_report`]).
//!
//! It reports grind and passivity (the clear-time cost of a reward and the farm yield
//! of the loops), exploit loops (duplicate payouts, grants against the per-scope cap),
//! boss overpower (time to kill with the rewards on and off, per boss), clear time,
//! deaths and the card pick distribution, then judges each against the acceptance
//! thresholds of the plan (REW-AD-PASS-1..6).
//!
//! The scripted pilots **never read a reward cue**: a difference between two
//! conditions is the effect of the reward on a fixed plan. A human verdict on fun,
//! motivation, perception, fairness and choice duration is still required; the
//! AI-synergy rows (COMPANION-AI 01E, AUTOPLAY-02a) join in EXT-1B part 2.
//!
//! The report carries no wall clock and no path, and every table is integers, so two
//! runs of one commit are byte-identical.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::rewards_report::{self, DEFAULT_SEEDS, FARM_POLICIES, PRIMED};
use crate::rewards::profiles::{self, BOLD, STANDARD};

/// The version of the report format and of the plan it reads.
pub const REPORT_VERSION: u32 = 1;

/// The embedded plan.
pub const PLAN_JSON: &str = include_str!("../../assets/data/gameplay/rewards_tuning_pass_v0.json");

/// The schema version [`Plan`] accepts.
pub const PLAN_SCHEMA_VERSION: u32 = 1;

// ---------------------------------------------------------------------------------------
// The plan (data)
// ---------------------------------------------------------------------------------------

/// How a room takes its seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SeedMode {
    /// `--cf02-seed N`.
    Cf02,
    /// The pilot string carries `{seed}`.
    Aligned,
    /// The room takes no seed.
    None,
}

/// What a room is, for the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Combat,
    SetPiece,
    Quiet,
    Boss,
}

impl RoomKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Combat => "combat",
            Self::SetPiece => "set_piece",
            Self::Quiet => "quiet",
            Self::Boss => "boss",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomPlan {
    pub id: String,
    pub kind: RoomKind,
    pub seed: SeedMode,
    pub carl_1p: String,
    pub duo_2p: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyPlan {
    pub id: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub id: String,
    pub summary: String,
    pub rewards: bool,
    pub profile: Option<String>,
    pub pick: Option<String>,
    /// A **primed** condition (`--rewards-probe`): both heroes are given a momentum buff at tick 0
    /// of every room, lasting its 480-tick window (it ends at `BossEngaged`). A stress probe, not a play
    /// result (a natural grant needs a chain the scripted pilots rarely make).
    #[serde(default)]
    pub primed: bool,
}

/// A one-knob sensitivity sweep of the arena bots (a data knob and the values to try).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SweepPlan {
    pub id: String,
    /// A dotted path into `rewards_v0.json` to an integer.
    pub knob: String,
    pub values: Vec<u64>,
    pub policies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArenaPlan {
    pub policies: Vec<String>,
    pub seeds: usize,
    pub quick_seeds: usize,
    pub max_ticks: u64,
}

/// The acceptance thresholds of the pass.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    pub ac1_duplicate_payouts_max: u32,
    pub ac2_farm_grants_per_episode_max_standard: u32,
    pub ac2_farm_grants_per_episode_max_bold: u32,
    pub ac3_run_time_ratio_pct_min: u32,
    pub ac3_run_time_ratio_pct_max: u32,
    pub ac3_room_slowdown_pct_max: u32,
    pub ac3_room_slowdown_min_ticks: u32,
    pub ac4_boss_ttk_ratio_pct_min_standard: u32,
    pub ac4_boss_ttk_ratio_pct_min_bold: u32,
    pub ac5_deaths_over_off_max: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub schema_version: u32,
    pub provenance: String,
    pub seeds: Vec<u64>,
    pub quick_seeds: Vec<u64>,
    pub room_capture_ticks: u64,
    pub arena: ArenaPlan,
    pub sweeps: Vec<SweepPlan>,
    pub policies: Vec<PolicyPlan>,
    pub conditions: Vec<Condition>,
    pub rooms: Vec<RoomPlan>,
    pub acceptance: Acceptance,
}

impl Plan {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let plan: Self = serde_json::from_str(text).map_err(|e| format!("tuning plan: {e}"))?;
        plan.validate()?;
        Ok(plan)
    }

    pub fn shipped() -> Result<Self, String> {
        Self::from_json(PLAN_JSON)
    }

    /// The structural checks: the schema, unique ids, the first condition the
    /// disabled control, every profile and card known, every pilot template
    /// consistent with its seed mode, and the acceptance bands ordered.
    pub fn validate(&self) -> Result<(), String> {
        let bad = |m: &str| Err(format!("tuning plan: {m}"));
        if self.schema_version != PLAN_SCHEMA_VERSION {
            return bad("schema_version");
        }
        if self.provenance.trim().is_empty() || self.seeds.is_empty() || self.quick_seeds.is_empty()
        {
            return bad("a provenance and a non-empty seed set");
        }
        if !self.quick_seeds.iter().all(|s| self.seeds.contains(s)) {
            return bad("the quick seeds are a subset of the seeds");
        }
        let unique = |ids: Vec<&str>| {
            let mut sorted = ids.clone();
            sorted.sort_unstable();
            sorted.dedup();
            sorted.len() == ids.len()
        };
        let mut seeds = self.seeds.clone();
        seeds.sort_unstable();
        seeds.dedup();
        if seeds.len() != self.seeds.len() {
            return bad("the seeds are distinct");
        }
        if self.room_capture_ticks < 600 {
            return bad("room_capture_ticks is at least 600");
        }
        let policy_ids: Vec<&str> = self.policies.iter().map(|p| p.id.as_str()).collect();
        if policy_ids != ["carl_1p", "duo_2p"] {
            return bad("the policies are exactly carl_1p and duo_2p");
        }
        if !unique(self.conditions.iter().map(|c| c.id.as_str()).collect()) {
            return bad("condition ids are unique");
        }
        let first = self.conditions.first();
        if !first
            .is_some_and(|c| !c.rewards && c.profile.is_none() && c.pick.is_none() && !c.primed)
        {
            return bad(
                "the first condition is the disabled control (no rewards, profile or pick)",
            );
        }
        let profile_file = profiles::Profiles::shipped().map_err(|e| e.to_string())?;
        for c in self.conditions.iter().skip(1) {
            let Some(profile) = c.profile.as_deref() else {
                return bad("a rewards condition names its profile");
            };
            if !c.rewards || profile_file.get(profile).is_none() || c.pick.is_none() {
                return bad("a rewards condition is rewards-on with a known profile and a pick");
            }
            let pick = c.pick.as_deref().unwrap_or("");
            let shipped = crate::rewards::RewardsTuning::pinned().map_err(|e| e.to_string())?;
            let supported = shipped
                .catalogue
                .cards
                .iter()
                .any(|card| card.supported && card.id == pick);
            if pick != "first" && pick != "skip" && !supported {
                return bad("a pick is first, skip or a supported card id");
            }
        }
        for profile in [STANDARD, BOLD] {
            if !self.conditions.iter().any(|c| {
                c.profile.as_deref() == Some(profile) && c.pick.as_deref() == Some("first")
            }) {
                return bad("each profile has a first-card condition");
            }
        }
        if !unique(self.rooms.iter().map(|r| r.id.as_str()).collect()) || self.rooms.is_empty() {
            return bad("room ids are unique and not empty");
        }
        for room in &self.rooms {
            let seeded = [&room.carl_1p, &room.duo_2p]
                .iter()
                .filter(|p| p.contains("{seed}"))
                .count();
            if (room.seed == SeedMode::Aligned) != (seeded > 0) {
                return bad(&format!(
                    "room {}: a pilot string carries {{seed}} only when the seed mode is aligned, and an aligned room has one",
                    room.id
                ));
            }
            for pilot in [&room.carl_1p, &room.duo_2p] {
                if pilot
                    .split_whitespace()
                    .next()
                    .is_none_or(|a| !a.starts_with("--"))
                {
                    return bad(&format!(
                        "room {}: a pilot is a flag and its value",
                        room.id
                    ));
                }
            }
        }
        if self.arena.policies.is_empty()
            || self.arena.seeds == 0
            || self.arena.seeds > DEFAULT_SEEDS.len()
            || self.arena.quick_seeds == 0
            || self.arena.quick_seeds > self.arena.seeds
        {
            return bad("the arena has policies and 1..=16 seeds");
        }
        for sweep in &self.sweeps {
            let shipped: Value = serde_json::from_str(crate::rewards::TUNING_JSON)
                .map_err(|e| format!("tuning plan: {e}"))?;
            let at = format!("/{}", sweep.knob.replace('.', "/"));
            if sweep.values.len() < 2
                || sweep.policies.is_empty()
                || !shipped.pointer(&at).is_some_and(Value::is_u64)
                || !sweep
                    .values
                    .iter()
                    .any(|v| shipped.pointer(&at).and_then(Value::as_u64) == Some(*v))
            {
                return bad(&format!(
                    "sweep {}: an integer knob of rewards_v0.json, at least two values, the shipped one among them, and policies",
                    sweep.id
                ));
            }
            if sweep.values.windows(2).any(|w| w[0] >= w[1]) {
                return bad(&format!("sweep {}: ascending values", sweep.id));
            }
            for id in &sweep.policies {
                if !self.arena.policies.contains(id) {
                    return bad(&format!(
                        "sweep {}: policy {id} is not an arena policy",
                        sweep.id
                    ));
                }
            }
        }
        let a = &self.acceptance;
        if a.ac3_run_time_ratio_pct_min >= 100
            || a.ac3_run_time_ratio_pct_max <= 100
            || a.ac4_boss_ttk_ratio_pct_min_bold > a.ac4_boss_ttk_ratio_pct_min_standard
            || a.ac4_boss_ttk_ratio_pct_min_standard > 100
            || a.ac2_farm_grants_per_episode_max_bold < a.ac2_farm_grants_per_episode_max_standard
        {
            return bad("the acceptance bands are ordered (bold is never stricter than standard)");
        }
        Ok(())
    }

    /// The plan's rooms must be exactly the listed rooms of the manifest, in run order.
    pub fn check_rooms(&self, listed: &[&str]) -> Result<(), String> {
        let ours: Vec<&str> = self.rooms.iter().map(|r| r.id.as_str()).collect();
        if ours != listed {
            return Err(format!(
                "the tuning plan's rooms {ours:?} are not the manifest's listed rooms {listed:?}"
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------
// One room on the real binary
// ---------------------------------------------------------------------------------------

/// Runs one room process and returns its stdout. The real one spawns
/// `floor01_scene`; a test can answer from canned text.
pub trait RoomRunner: Sync {
    fn run(&self, args: &[String]) -> Result<String, String>;
}

/// Spawns `floor01_scene` from the repository root, silent and headless.
pub struct BinRunner {
    pub bin: PathBuf,
    pub root: PathBuf,
}

impl RoomRunner for BinRunner {
    fn run(&self, args: &[String]) -> Result<String, String> {
        let output = Command::new(&self.bin)
            .args(args)
            .current_dir(&self.root)
            // No audio, no save, no display: a window run fails closed instead of appearing.
            .env("FLOORBREAK_AUDIO", "off")
            .env("FLOORBREAK_SAVE", "off")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .map_err(|e| format!("cannot run {}: {e}", self.bin.display()))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "floor01_scene {} failed: {}",
                args.join(" "),
                err.lines().last().unwrap_or("no message")
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// What one room of a run did, read from the headless smoke's output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoomRun {
    pub room: String,
    /// The scene tick the hero reached the exit and the room stopped, if it did.
    pub exit_tick: Option<u64>,
    /// The room's time: the exit tick, else the tick of the last defeat once no enemy is alive.
    pub time_tick: Option<u64>,
    pub cleared: bool,
    pub alive: u32,
    pub defeats: u32,
    pub hurts: u32,
    pub deaths: u32,
    pub hp_end: u32,
    pub wall_slams: u32,
    pub body_contacts: u32,
    /// The boss fight: engaged and defeated ticks (a boss room only).
    pub boss_engaged: Option<u64>,
    pub boss_defeated: Option<u64>,
    /// The `REWARD_DIAG` counters (rewards on), by name.
    pub diag: BTreeMap<String, u32>,
    /// `REWARD_CARDS`: the card counters (wall_dancer, feline, patch) and the active cards.
    pub card_effects: BTreeMap<String, u32>,
    pub active_cards: Vec<String>,
    /// The offer of this room and the card taken (rewards on, an offering room).
    pub offered: Vec<String>,
    pub taken: Option<String>,
    pub dropped: Option<String>,
    /// The carry this room hands the next one (not part of the report).
    #[serde(skip)]
    pub carry: Option<String>,
    pub state_hash: String,
}

impl RoomRun {
    /// The boss time to kill, when both ends were seen.
    pub fn boss_ttk(&self) -> Option<u64> {
        match (self.boss_engaged, self.boss_defeated) {
            (Some(a), Some(b)) if b >= a => Some(b - a),
            _ => None,
        }
    }

    pub fn grants(&self) -> u32 {
        self.diag.get("grants").copied().unwrap_or(0)
    }

    pub fn counter(&self, key: &str) -> u32 {
        self.diag.get(key).copied().unwrap_or(0)
    }
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!(" {key}=");
    let at = line.find(&needle)? + needle.len();
    Some(line[at..].split(' ').next().unwrap_or(""))
}

fn number<T: std::str::FromStr>(line: &str, key: &str) -> Option<T> {
    field(line, key)?.parse().ok()
}

/// How many entries of a `name=x/hp,...` list have health left.
fn alive_in(list: &str) -> u32 {
    list.split(',')
        .filter_map(|entry| entry.rsplit_once('/'))
        .filter(|(_, hp)| hp.parse::<i64>().is_ok_and(|hp| hp > 0))
        .count() as u32
}

/// Read one room's output. `capture_ticks` is the run's cap: a scene tick below
/// it means the hero reached the exit and the room stopped.
pub fn parse_room_run(room: &str, text: &str, capture_ticks: u64) -> Result<RoomRun, String> {
    let mut run = RoomRun {
        room: room.to_owned(),
        exit_tick: None,
        time_tick: None,
        cleared: false,
        alive: 0,
        defeats: 0,
        hurts: 0,
        deaths: 0,
        hp_end: 0,
        wall_slams: 0,
        body_contacts: 0,
        boss_engaged: None,
        boss_defeated: None,
        diag: BTreeMap::new(),
        card_effects: BTreeMap::new(),
        active_cards: Vec::new(),
        offered: Vec::new(),
        taken: None,
        dropped: None,
        carry: None,
        state_hash: String::new(),
    };
    let mut last_defeat = None;
    let mut boss_state_defeated = false;
    let mut state_seen = false;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("COMBAT_EVENT tick=") {
            let tick: u64 = rest
                .split(' ')
                .next()
                .and_then(|t| t.parse().ok())
                .ok_or("a COMBAT_EVENT without a tick")?;
            match field(line, "kind") {
                Some("enemy_defeated") => {
                    run.defeats += 1;
                    last_defeat = Some(tick);
                }
                Some("hero_hurt") => run.hurts += 1,
                Some("wall_slam") => run.wall_slams += 1,
                Some("body_contact") => run.body_contacts += 1,
                Some("boss_engaged") => run.boss_engaged = run.boss_engaged.or(Some(tick)),
                _ => {}
            }
        } else if line.starts_with("COMBAT_STATE ") {
            state_seen = true;
            let scene_tick = number::<u64>(line, "tick").ok_or("COMBAT_STATE without a tick")?;
            let elapsed = number::<u64>(line, "elapsed").ok_or("COMBAT_STATE without elapsed")?;
            run.deaths = number(line, "deaths").unwrap_or(0);
            run.hp_end = number(line, "hero_hp").unwrap_or(0);
            run.alive = alive_in(field(line, "enemies").unwrap_or(""))
                + alive_in(field(line, "llamas").unwrap_or(""));
            boss_state_defeated = field(line, "boss").is_some_and(|b| b.contains("/defeated/"));
            if scene_tick < elapsed.min(capture_ticks) {
                run.exit_tick = Some(scene_tick);
            }
            run.state_hash = field(line, "hash").unwrap_or("").to_owned();
        } else if line.starts_with("REWARD_DIAG ") {
            for part in line.split(' ').skip(2) {
                if let Some((key, value)) = part.split_once('=')
                    && let Ok(value) = value.parse::<u32>()
                {
                    run.diag.insert(key.to_owned(), value);
                }
            }
        } else if line.starts_with("REWARD_CARDS ") {
            for key in ["wall_dancer", "feline", "patch"] {
                if let Some(v) = number::<u32>(line, key) {
                    run.card_effects.insert(key.to_owned(), v);
                }
            }
            if let Some(active) = field(line, "active") {
                run.active_cards = active
                    .split(',')
                    .filter_map(|c| c.split(':').next())
                    .filter(|c| !c.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
        } else if line.starts_with("REWARD_OFFER ") {
            run.offered = field(line, "cards")
                .unwrap_or("")
                .split(',')
                .filter(|c| !c.is_empty())
                .map(str::to_owned)
                .collect();
        } else if line.starts_with("REWARD_CHOICE ") {
            run.taken = field(line, "take").map(str::to_owned);
            run.dropped = field(line, "drop").map(str::to_owned);
        } else if let Some(at) = line.find(" carry=")
            && line.starts_with("REWARD_STAGE_CARRY ")
        {
            run.carry = Some(line[at + " carry=".len()..].to_owned());
        }
    }
    if !state_seen {
        return Err(format!("{room}: no COMBAT_STATE line in the output"));
    }
    // The bout of a boss: the last defeat once the boss state says defeated.
    if boss_state_defeated {
        run.boss_defeated = last_defeat;
    }
    run.cleared = run.exit_tick.is_some() || (run.alive == 0 && run.defeats > 0);
    run.time_tick = run
        .exit_tick
        .or(if run.cleared { last_defeat } else { None });
    Ok(run)
}

/// The argument list of one room of a run.
pub fn room_args(
    plan: &Plan,
    room: &RoomPlan,
    policy: &str,
    condition: &Condition,
    seed: u64,
    carry: Option<&str>,
) -> Vec<String> {
    let mut args: Vec<String> = [
        "--headless-floor01-smoke",
        "--scene",
        "f01_late",
        "--f01-room",
        &room.id,
        "--f01-run",
        "--no-audio",
        "--no-record",
        "--capture-tick",
        &plan.room_capture_ticks.to_string(),
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let pilot = if policy == "duo_2p" {
        &room.duo_2p
    } else {
        &room.carl_1p
    };
    args.extend(
        pilot
            .replace("{seed}", &seed.to_string())
            .split_whitespace()
            .map(str::to_owned),
    );
    if room.seed == SeedMode::Cf02 {
        args.extend(["--cf02-seed".to_owned(), seed.to_string()]);
    }
    if condition.rewards {
        args.push("--rewards".to_owned());
        if let Some(profile) = &condition.profile {
            args.extend(["--rewards-profile".to_owned(), profile.clone()]);
        }
        if let Some(pick) = &condition.pick {
            args.extend(["--rewards-pick".to_owned(), pick.clone()]);
        }
        if condition.primed {
            args.push("--rewards-probe".to_owned());
        }
        if let Some(carry) = carry {
            args.extend(["--f01-rewards".to_owned(), carry.to_owned()]);
        }
    } else {
        args.push("--no-rewards".to_owned());
    }
    args
}

/// One full run of the floor: every room in order for one policy, condition and seed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chain {
    pub policy: String,
    pub condition: String,
    pub seed: u64,
    pub rooms: Vec<RoomRun>,
}

pub fn run_chain(
    runner: &dyn RoomRunner,
    plan: &Plan,
    policy: &str,
    condition: &Condition,
    seed: u64,
) -> Result<Chain, String> {
    let mut rooms = Vec::with_capacity(plan.rooms.len());
    let mut carry: Option<String> = None;
    for room in &plan.rooms {
        let args = room_args(plan, room, policy, condition, seed, carry.as_deref());
        let text = runner.run(&args)?;
        let run = parse_room_run(&room.id, &text, plan.room_capture_ticks)?;
        if condition.rewards {
            // The next room starts from what this room's stage clear hands on (REW-03).
            carry = Some(
                run.carry
                    .clone()
                    .ok_or_else(|| format!("{}: a rewards-on room printed no carry", room.id))?,
            );
        }
        rooms.push(run);
    }
    Ok(Chain {
        policy: policy.to_owned(),
        condition: condition.id.clone(),
        seed,
        rooms,
    })
}

/// Every chain of the plan over `seeds`, in the order (policy, condition, seed), played on
/// `jobs` threads. The order of the result does not depend on the thread count.
pub fn run_chains(
    runner: &dyn RoomRunner,
    plan: &Plan,
    seeds: &[u64],
    jobs: usize,
) -> Result<Vec<Chain>, String> {
    let mut work = Vec::new();
    for policy in &plan.policies {
        for condition in &plan.conditions {
            for &seed in seeds {
                work.push((policy.id.as_str(), condition, seed));
            }
        }
    }
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<Result<Chain, String>>>> = Mutex::new(vec![None; work.len()]);
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1).min(work.len().max(1)) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(policy, condition, seed)) = work.get(i) else {
                        break;
                    };
                    let result = run_chain(runner, plan, policy, condition, seed);
                    slots.lock().expect("slots")[i] = Some(result);
                }
            });
        }
    });
    slots
        .into_inner()
        .expect("slots")
        .into_iter()
        .map(|slot| slot.ok_or_else(|| "a run was not played".to_owned())?)
        .collect()
}

// ---------------------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------------------

/// Sums of one (policy, condition) over the seed set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Group {
    pub policy: String,
    pub condition: String,
    pub profile: String,
    pub runs: u32,
    pub rooms_played: u32,
    pub rooms_cleared: u32,
    pub deaths: u32,
    pub hurts: u32,
    pub defeats: u32,
    pub facts: u32,
    pub eligible: u32,
    pub grants: u32,
    pub rooms_with_grant: u32,
    pub refused_cap: u32,
    pub expired_unused: u32,
    pub kicks_spent: u32,
    pub holds_spent: u32,
    pub hold_ticks_added: u32,
    pub buffed_launches: u32,
    pub buffed_slams: u32,
    pub buffed_contacts: u32,
    pub duplicate_payouts: u32,
    pub offers: u32,
    pub cards_taken: BTreeMap<String, u32>,
    pub card_effects: BTreeMap<String, u32>,
    /// Paired against the disabled control of the same policy and seed, over the
    /// rooms both cleared: the sums of their times and the pair count.
    pub paired_rooms: u32,
    pub paired_time_off: u64,
    pub paired_time_on: u64,
    /// The run-time ratio in percent (on over off); 100 without pairs.
    pub run_time_ratio_pct: u32,
    /// The worst mean slowdown of one room (percent, ticks, room); `None` if none slowed.
    pub worst_slowdown: Option<(String, u32, i64)>,
    /// Deaths of this condition minus the disabled control's (can be negative).
    pub deaths_over_off: i64,
    /// Room runs whose grants exceed `2 x per-scope cap x scopes` (an invariant).
    pub cap_violations: u32,
}

/// One room, one policy: the mean room time per condition over the seeds that cleared it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoomRow {
    pub policy: String,
    pub room: String,
    pub kind: String,
    /// condition id -> (runs, cleared runs, mean time of the cleared runs, grants, deaths)
    pub by_condition: BTreeMap<String, (u32, u32, u64, u32, u32)>,
}

/// One boss, one policy, one condition: the time to kill against the disabled control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BossRow {
    pub policy: String,
    pub room: String,
    pub condition: String,
    pub pairs: u32,
    pub ttk_off_mean: u64,
    pub ttk_on_mean: u64,
    /// On over off in percent; 100 without pairs.
    pub ratio_pct: u32,
}

/// The card offers of the first-card standard run, per offering room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OfferRow {
    pub policy: String,
    pub room: String,
    pub offered: Vec<String>,
    pub taken: String,
    pub runs: u32,
}

/// One arena profile run: the REW-09A report under that profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArenaRun {
    pub profile: String,
    pub report: rewards_report::Report,
}

/// One arena policy at one sweep point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SweepPolicyRow {
    pub policy: String,
    pub grants: u32,
    pub episodes: u32,
    pub cleared_on: u32,
    pub cleared_off: u32,
}

/// One sweep point: a knob at one value, every sweep policy on the arena.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SweepRow {
    pub sweep: String,
    pub knob: String,
    pub value: u64,
    pub shipped: bool,
    pub policies: Vec<SweepPolicyRow>,
}

/// What a knob's sweep says: the lowest value from which every farm loop and the idle player
/// earn nothing, and the highest value at which the approach bot still earns a grant in at
/// least half of its episodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SweepSummary {
    pub sweep: String,
    pub knob: String,
    pub shipped: u64,
    pub farm_free_from: Option<u64>,
    pub earnable_until: Option<u64>,
}

/// The buff use of the primed standard run, per room and policy, summed over the seeds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuffRow {
    pub policy: String,
    pub room: String,
    pub kind: String,
    pub grants: u32,
    pub spent: u32,
    pub unspent: u32,
    pub launches: u32,
}

/// One acceptance row at one profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub pass: bool,
    pub measured: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AcceptanceRow {
    pub id: String,
    pub rule: String,
    pub standard: Verdict,
    pub bold: Verdict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub report_version: u32,
    pub seeds: Vec<u64>,
    pub rooms: Vec<String>,
    pub conditions: Vec<Condition>,
    pub profiles: Vec<(String, String)>,
    pub groups: Vec<Group>,
    pub room_rows: Vec<RoomRow>,
    pub boss_rows: Vec<BossRow>,
    pub offer_rows: Vec<OfferRow>,
    pub arena: Vec<ArenaRun>,
    pub sweeps: Vec<SweepRow>,
    pub sweep_summaries: Vec<SweepSummary>,
    pub buff_rows: Vec<BuffRow>,
    pub acceptance: Vec<AcceptanceRow>,
    pub not_measured: Vec<String>,
}

fn mean(sum: u64, n: u32) -> u64 {
    sum.checked_div(u64::from(n)).unwrap_or(0)
}

fn pct(on: u64, off: u64) -> u32 {
    (on * 100).checked_div(off).map_or(100, |v| v as u32)
}

/// Build the report from the played chains and the arena runs.
pub fn build_report(
    plan: &Plan,
    seeds: &[u64],
    chains: &[Chain],
    arena: Vec<ArenaRun>,
    sweeps: Vec<SweepRow>,
) -> Result<Report, String> {
    let profile_file = profiles::Profiles::shipped().map_err(|e| e.to_string())?;
    let find = |policy: &str, condition: &str, seed: u64| {
        chains
            .iter()
            .find(|c| c.policy == policy && c.condition == condition && c.seed == seed)
    };
    let off_id = plan.conditions[0].id.as_str();
    let mut groups = Vec::new();
    let mut room_rows = Vec::new();
    let mut boss_rows = Vec::new();
    for policy in &plan.policies {
        for condition in &plan.conditions {
            let profile = condition.profile.clone().unwrap_or_else(|| "none".into());
            let cap = condition
                .profile
                .as_deref()
                .map(|p| {
                    profiles::tuning_of(p).map(|t| u32::from(t.momentum.grants_per_scope_per_hero))
                })
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or(0);
            let mut g = Group {
                policy: policy.id.clone(),
                condition: condition.id.clone(),
                profile,
                run_time_ratio_pct: 100,
                ..Group::default()
            };
            let mut slow: BTreeMap<&str, (i64, u32)> = BTreeMap::new();
            let mut deaths_off = 0u32;
            for &seed in seeds {
                let Some(chain) = find(&policy.id, &condition.id, seed) else {
                    return Err(format!("missing run {} {} {seed}", policy.id, condition.id));
                };
                let off = find(&policy.id, off_id, seed);
                g.runs += 1;
                for (i, room) in chain.rooms.iter().enumerate() {
                    g.rooms_played += 1;
                    g.rooms_cleared += u32::from(room.cleared);
                    g.deaths += room.deaths;
                    g.hurts += room.hurts;
                    g.defeats += room.defeats;
                    g.facts += room.counter("facts");
                    g.eligible += room.counter("eligible");
                    g.grants += room.grants();
                    g.rooms_with_grant += u32::from(room.grants() > 0);
                    g.refused_cap += room.counter("refused_cap");
                    g.expired_unused += room.counter("expired_unused");
                    g.kicks_spent += room.counter("kicks_spent");
                    g.holds_spent += room.counter("holds_spent");
                    g.hold_ticks_added += room.counter("hold_ticks_added");
                    g.buffed_launches += room.counter("buffed_launches");
                    g.buffed_slams += room.counter("buffed_slams");
                    g.buffed_contacts += room.counter("buffed_contacts");
                    g.duplicate_payouts += room.counter("duplicate_payouts");
                    g.offers += u32::from(!room.offered.is_empty());
                    if let Some(taken) = &room.taken {
                        *g.cards_taken.entry(taken.clone()).or_default() += 1;
                    }
                    for (key, value) in &room.card_effects {
                        *g.card_effects.entry(key.clone()).or_default() += value;
                    }
                    if condition.rewards && room.grants() > 2 * cap * room.counter("scopes").max(1)
                    {
                        g.cap_violations += 1;
                    }
                    if let Some(off) = off
                        && condition.rewards
                    {
                        let base = &off.rooms[i];
                        if let (Some(t_on), Some(t_off)) = (room.time_tick, base.time_tick) {
                            g.paired_rooms += 1;
                            g.paired_time_on += t_on;
                            g.paired_time_off += t_off;
                            let entry = slow.entry(room.room.as_str()).or_default();
                            entry.0 += t_on as i64 - t_off as i64;
                            entry.1 += 1;
                        }
                    }
                }
                if let Some(off) = off {
                    deaths_off += off.rooms.iter().map(|r| r.deaths).sum::<u32>();
                }
            }
            if condition.rewards {
                g.run_time_ratio_pct = pct(g.paired_time_on, g.paired_time_off);
                g.deaths_over_off = i64::from(g.deaths) - i64::from(deaths_off);
                // The worst mean slowdown of one room, as percent of that room's off time.
                for (room, (delta_sum, n)) in &slow {
                    let mean_delta = delta_sum / i64::from((*n).max(1));
                    let off_mean = mean(
                        seeds
                            .iter()
                            .filter_map(|&s| find(&policy.id, off_id, s))
                            .filter_map(|c| c.rooms.iter().find(|r| r.room == *room)?.time_tick)
                            .sum::<u64>(),
                        seeds.len() as u32,
                    )
                    .max(1);
                    let share = (mean_delta.max(0) as u64 * 100 / off_mean) as u32;
                    if mean_delta > 0
                        && g.worst_slowdown
                            .as_ref()
                            .is_none_or(|w| (share, mean_delta) > (w.1, w.2))
                    {
                        g.worst_slowdown = Some(((*room).to_owned(), share, mean_delta));
                    }
                }
            }
            groups.push(g);
        }
        for room in &plan.rooms {
            let mut by_condition = BTreeMap::new();
            for condition in &plan.conditions {
                let (mut runs, mut cleared, mut time, mut grants, mut deaths) = (0, 0, 0u64, 0, 0);
                for &seed in seeds {
                    let Some(chain) = find(&policy.id, &condition.id, seed) else {
                        continue;
                    };
                    let r = chain
                        .rooms
                        .iter()
                        .find(|r| r.room == room.id)
                        .expect("room in chain");
                    runs += 1;
                    cleared += u32::from(r.cleared);
                    time += r.time_tick.unwrap_or(0);
                    grants += r.grants();
                    deaths += r.deaths;
                }
                let timed = seeds
                    .iter()
                    .filter_map(|&s| find(&policy.id, &condition.id, s))
                    .filter(|c| {
                        c.rooms
                            .iter()
                            .any(|r| r.room == room.id && r.time_tick.is_some())
                    })
                    .count() as u32;
                by_condition.insert(
                    condition.id.clone(),
                    (runs, cleared, mean(time, timed), grants, deaths),
                );
            }
            room_rows.push(RoomRow {
                policy: policy.id.clone(),
                room: room.id.clone(),
                kind: room.kind.name().to_owned(),
                by_condition,
            });
            if room.kind == RoomKind::Boss {
                for condition in plan.conditions.iter().skip(1) {
                    let (mut pairs, mut off_sum, mut on_sum) = (0u32, 0u64, 0u64);
                    for &seed in seeds {
                        let (Some(on), Some(off)) = (
                            find(&policy.id, &condition.id, seed),
                            find(&policy.id, off_id, seed),
                        ) else {
                            continue;
                        };
                        let pick = |c: &Chain| {
                            c.rooms
                                .iter()
                                .find(|r| r.room == room.id)
                                .and_then(RoomRun::boss_ttk)
                        };
                        if let (Some(a), Some(b)) = (pick(on), pick(off)) {
                            pairs += 1;
                            on_sum += a;
                            off_sum += b;
                        }
                    }
                    boss_rows.push(BossRow {
                        policy: policy.id.clone(),
                        room: room.id.clone(),
                        condition: condition.id.clone(),
                        pairs,
                        ttk_off_mean: mean(off_sum, pairs),
                        ttk_on_mean: mean(on_sum, pairs),
                        ratio_pct: pct(on_sum, off_sum),
                    });
                }
            }
        }
    }
    // The offers of each profile's first-card run, per offering room (the same on every seed
    // when the run is deterministic; the row shows the first seed's and counts the runs).
    let mut offer_rows = Vec::new();
    for policy in &plan.policies {
        let first = plan
            .conditions
            .iter()
            .find(|c| c.profile.as_deref() == Some(STANDARD) && c.pick.as_deref() == Some("first"))
            .expect("validated");
        for room in &plan.rooms {
            let mut seen: Option<OfferRow> = None;
            for &seed in seeds {
                let Some(chain) = find(&policy.id, &first.id, seed) else {
                    continue;
                };
                let r = chain
                    .rooms
                    .iter()
                    .find(|r| r.room == room.id)
                    .expect("room");
                if r.offered.is_empty() {
                    continue;
                }
                match &mut seen {
                    Some(row) => row.runs += 1,
                    None => {
                        seen = Some(OfferRow {
                            policy: policy.id.clone(),
                            room: room.id.clone(),
                            offered: r.offered.clone(),
                            taken: r.taken.clone().unwrap_or_else(|| "skip".into()),
                            runs: 1,
                        });
                    }
                }
            }
            offer_rows.extend(seen);
        }
    }
    // The buff use of the primed standard run: where a buff is ever spent, per room.
    let mut buff_rows = Vec::new();
    if let Some(primed) = plan
        .conditions
        .iter()
        .find(|c| c.primed && c.profile.as_deref() == Some(STANDARD))
    {
        for policy in &plan.policies {
            for room in &plan.rooms {
                let mut row = BuffRow {
                    policy: policy.id.clone(),
                    room: room.id.clone(),
                    kind: room.kind.name().to_owned(),
                    grants: 0,
                    spent: 0,
                    unspent: 0,
                    launches: 0,
                };
                for &seed in seeds {
                    let Some(chain) = find(&policy.id, &primed.id, seed) else {
                        continue;
                    };
                    let r = chain
                        .rooms
                        .iter()
                        .find(|r| r.room == room.id)
                        .expect("room");
                    row.grants += r.grants();
                    row.spent += r.counter("kicks_spent") + r.counter("holds_spent");
                    row.unspent += r.counter("expired_unused");
                    row.launches += r.counter("plain_launches") + r.counter("buffed_launches");
                }
                buff_rows.push(row);
            }
        }
    }
    let sweep_summaries = summarize_sweeps(plan, &sweeps)?;
    let boss_spent: u32 = buff_rows
        .iter()
        .filter(|r| r.kind == "boss")
        .map(|r| r.spent)
        .sum();
    let spent_rooms = buff_rows
        .iter()
        .filter(|r| r.spent > 0 && r.policy == "carl_1p")
        .count();
    let mut report = Report {
        report_version: REPORT_VERSION,
        seeds: seeds.to_vec(),
        rooms: plan.rooms.iter().map(|r| r.id.clone()).collect(),
        conditions: plan.conditions.clone(),
        profiles: profile_file
            .profiles
            .iter()
            .map(|p| (p.id.clone(), p.summary.clone()))
            .collect(),
        groups,
        room_rows,
        boss_rows,
        offer_rows,
        arena,
        sweeps,
        sweep_summaries,
        buff_rows,
        acceptance: Vec::new(),
        not_measured: vec![
            "fun, motivation, perception, fairness and the duration of the stage choice (the owner's verdict packet)".into(),
            "a reward-chasing player: the scripted pilots never read a reward cue, only the arena bots do".into(),
            "AI-synergy rows (COMPANION-AI 01E and AUTOPLAY-02a: EXT-1B part 2)".into(),
            "real two-pad play (no two-pad run has ever been made); duo_2p is a script".into(),
        ],
    };
    if boss_spent == 0 {
        report.not_measured.push(
            "boss overpower is structurally excluded, not exercised: a buff ends at BossEngaged (REW-AD-BOSS) and a kick on a boss costs no charge, the Juicer's fight has no goblins and the Ball's only Tusklings, so the boss time to kill cannot move".into(),
        );
    }
    if spent_rooms < report.rooms.len() / 2 {
        report.not_measured.push(format!(
            "the buff is spent in only {spent_rooms} of {} rooms by the scripted 1P pilot even when primed (see BUFF USE): the pilots rarely kick a living goblin or pounce, and no other species takes the buff",
            report.rooms.len()
        ));
    }
    report.acceptance = judge(plan, &report);
    Ok(report)
}

/// The acceptance rows of the pass, per profile.
fn judge(plan: &Plan, report: &Report) -> Vec<AcceptanceRow> {
    let a = &plan.acceptance;
    let of_profile = |profile: &str| -> Vec<&Group> {
        report
            .groups
            .iter()
            .filter(|g| g.profile == profile)
            .collect()
    };
    let arena_of = |profile: &str| report.arena.iter().find(|r| r.profile == profile);
    let row = |id: &str, rule: &str, f: &dyn Fn(&str) -> Verdict| AcceptanceRow {
        id: id.to_owned(),
        rule: rule.to_owned(),
        standard: f(STANDARD),
        bold: f(BOLD),
    };
    vec![
        row(
            "AC1",
            &format!(
                "duplicate payouts at most {} in every room run and every arena episode",
                a.ac1_duplicate_payouts_max
            ),
            &|profile| {
                let rooms: u32 = of_profile(profile)
                    .iter()
                    .map(|g| g.duplicate_payouts)
                    .sum();
                let arena: u32 = arena_of(profile)
                    .map(|r| {
                        r.report
                            .policies
                            .iter()
                            .map(|p| p.rewards.duplicate_payouts)
                            .sum()
                    })
                    .unwrap_or(0);
                Verdict {
                    pass: rooms + arena <= a.ac1_duplicate_payouts_max,
                    measured: format!("rooms {rooms}, arena {arena}"),
                }
            },
        ),
        row(
            "AC2",
            &format!(
                "a farm loop (jab loop, kick loop, idle) earns at most {} grants per episode (the mean over the seeds, rounded up, not the worst episode) at standard and {} at bold",
                a.ac2_farm_grants_per_episode_max_standard, a.ac2_farm_grants_per_episode_max_bold
            ),
            &|profile| {
                let max = if profile == STANDARD {
                    a.ac2_farm_grants_per_episode_max_standard
                } else {
                    a.ac2_farm_grants_per_episode_max_bold
                };
                let (mut worst, mut who) = (0u32, String::from("-"));
                if let Some(run) = arena_of(profile) {
                    let episodes = run.report.seeds.len().max(1) as u32;
                    for p in &run.report.policies {
                        let loop_policy = (p.farm || p.policy == "idle") && !p.probe;
                        let per_episode = p.rewards.grants.div_ceil(episodes);
                        if loop_policy && (who == "-" || per_episode > worst) {
                            worst = per_episode;
                            who = p.policy.clone();
                        }
                    }
                }
                Verdict {
                    pass: worst <= max,
                    measured: format!("worst {worst} per episode ({who})"),
                }
            },
        ),
        row(
            "AC3",
            &format!(
                "a reward changes the summed room time of a run by {}..{} percent of the disabled control, and no room slows by more than {} percent and {} ticks (mean over seeds)",
                a.ac3_run_time_ratio_pct_min,
                a.ac3_run_time_ratio_pct_max,
                a.ac3_room_slowdown_pct_max,
                a.ac3_room_slowdown_min_ticks
            ),
            &|profile| {
                let groups: Vec<&Group> = of_profile(profile)
                    .into_iter()
                    .filter(|g| g.paired_rooms > 0)
                    .collect();
                let lo = groups
                    .iter()
                    .map(|g| g.run_time_ratio_pct)
                    .min()
                    .unwrap_or(100);
                let hi = groups
                    .iter()
                    .map(|g| g.run_time_ratio_pct)
                    .max()
                    .unwrap_or(100);
                let slow = groups
                    .iter()
                    .filter_map(|g| g.worst_slowdown.clone())
                    .max_by_key(|(_, share, ticks)| (*share, *ticks));
                let slow_bad = slow.as_ref().is_some_and(|(_, share, ticks)| {
                    *share > a.ac3_room_slowdown_pct_max
                        && *ticks >= i64::from(a.ac3_room_slowdown_min_ticks)
                });
                Verdict {
                    pass: lo >= a.ac3_run_time_ratio_pct_min
                        && hi <= a.ac3_run_time_ratio_pct_max
                        && !slow_bad,
                    measured: format!(
                        "run ratio {lo}..{hi} percent, worst room {}",
                        slow.map_or("none slower".to_owned(), |(room, share, ticks)| format!(
                            "{room} +{share} percent (+{ticks} ticks)"
                        ))
                    ),
                }
            },
        ),
        row(
            "AC4",
            &format!(
                "the time to kill a boss with the rewards on is at least {} percent of the disabled control's at standard and {} at bold",
                a.ac4_boss_ttk_ratio_pct_min_standard, a.ac4_boss_ttk_ratio_pct_min_bold
            ),
            &|profile| {
                let min = if profile == STANDARD {
                    a.ac4_boss_ttk_ratio_pct_min_standard
                } else {
                    a.ac4_boss_ttk_ratio_pct_min_bold
                };
                let conditions: Vec<&str> = plan
                    .conditions
                    .iter()
                    .filter(|c| c.profile.as_deref() == Some(profile))
                    .map(|c| c.id.as_str())
                    .collect();
                let worst = report
                    .boss_rows
                    .iter()
                    .filter(|b| conditions.contains(&b.condition.as_str()) && b.pairs > 0)
                    .min_by_key(|b| b.ratio_pct);
                let spent: u32 = report
                    .buff_rows
                    .iter()
                    .filter(|r| r.kind == "boss")
                    .map(|r| r.spent)
                    .sum();
                Verdict {
                    pass: worst.is_none_or(|b| b.ratio_pct >= min),
                    measured: worst.map_or("no boss pair".to_owned(), |b| {
                        format!(
                            "lowest {} percent ({} {} {}); buffs spent in the primed boss runs: {spent}",
                            b.ratio_pct, b.room, b.policy, b.condition
                        )
                    }),
                }
            },
        ),
        row(
            "AC5",
            &format!(
                "a rewards-on run has at most {} more deaths than the disabled control (summed over seeds)",
                a.ac5_deaths_over_off_max
            ),
            &|profile| {
                let worst = of_profile(profile)
                    .into_iter()
                    .filter(|g| g.profile != "none")
                    .max_by_key(|g| g.deaths_over_off);
                Verdict {
                    pass: worst
                        .is_none_or(|g| g.deaths_over_off <= i64::from(a.ac5_deaths_over_off_max)),
                    measured: worst.map_or("-".into(), |g| {
                        format!(
                            "worst {:+} ({} {})",
                            g.deaths_over_off, g.policy, g.condition
                        )
                    }),
                }
            },
        ),
        row(
            "AC6",
            "no room run grants more than 2 heroes x the per-scope cap x its scopes",
            &|profile| {
                let violations: u32 = of_profile(profile).iter().map(|g| g.cap_violations).sum();
                Verdict {
                    pass: violations == 0,
                    measured: format!("{violations} violations"),
                }
            },
        ),
    ]
}

/// The report as pretty JSON.
pub fn render_json(report: &Report) -> String {
    let mut text = serde_json::to_string_pretty(report).expect("the report serializes");
    text.push('\n');
    text
}

fn verdict(v: &Verdict) -> String {
    format!("{} ({})", if v.pass { "PASS" } else { "FAIL" }, v.measured)
}

/// The report as text tables.
pub fn render_text(report: &Report) -> String {
    let mut t = String::new();
    let _ = writeln!(
        t,
        "REWARDS_TUNING v{} seeds={} rooms={} conditions={}",
        report.report_version,
        report.seeds.len(),
        report.rooms.len(),
        report.conditions.len()
    );
    let _ = writeln!(t, "\nPROFILES");
    for (id, summary) in &report.profiles {
        let _ = writeln!(t, "  {id}: {summary}");
    }
    let _ = writeln!(t, "\nCONDITIONS");
    for c in &report.conditions {
        let _ = writeln!(t, "  {:<14} {}", c.id, c.summary);
    }
    let _ = writeln!(t, "\nACCEPTANCE (REW-AD-PASS)");
    for row in &report.acceptance {
        let _ = writeln!(t, "  {}: {}", row.id, row.rule);
        let _ = writeln!(t, "      standard {}", verdict(&row.standard));
        let _ = writeln!(t, "      bold     {}", verdict(&row.bold));
    }
    let _ = writeln!(
        t,
        "\nRUNS: the full {}-room run per policy and condition, summed over {} seeds",
        report.rooms.len(),
        report.seeds.len()
    );
    let _ = writeln!(
        t,
        "{:<8} {:<14} {:>5} {:>7} {:>6} {:>6} {:>6} {:>7} {:>6} {:>8} {:>6} {:>7} {:>7} {:>6}",
        "policy",
        "condition",
        "runs",
        "cleared",
        "deaths",
        "hurts",
        "grants",
        "w/grant",
        "unspent",
        "spent",
        "dups",
        "ratio%",
        "worst%",
        "caps"
    );
    for g in &report.groups {
        let _ = writeln!(
            t,
            "{:<8} {:<14} {:>5} {:>3}/{:<3} {:>6} {:>6} {:>6} {:>7} {:>6} {:>8} {:>6} {:>7} {:>7} {:>6}",
            g.policy,
            g.condition,
            g.runs,
            g.rooms_cleared,
            g.rooms_played,
            g.deaths,
            g.hurts,
            g.grants,
            g.rooms_with_grant,
            g.expired_unused,
            g.kicks_spent + g.holds_spent,
            g.duplicate_payouts,
            if g.profile == "none" {
                "-".to_owned()
            } else {
                g.run_time_ratio_pct.to_string()
            },
            g.worst_slowdown
                .as_ref()
                .map_or("-".to_owned(), |w| format!("{}:{}", w.0, w.1)),
            g.cap_violations
        );
    }
    let _ = writeln!(
        t,
        "\nBOSS TIME TO KILL (ticks, rewards on over the disabled control)"
    );
    let _ = writeln!(
        t,
        "{:<8} {:<8} {:<14} {:>5} {:>8} {:>8} {:>7}",
        "policy", "boss", "condition", "pairs", "off", "on", "ratio%"
    );
    for b in &report.boss_rows {
        let _ = writeln!(
            t,
            "{:<8} {:<8} {:<14} {:>5} {:>8} {:>8} {:>7}",
            b.policy, b.room, b.condition, b.pairs, b.ttk_off_mean, b.ttk_on_mean, b.ratio_pct
        );
    }
    let _ = writeln!(
        t,
        "\nROOMS: mean room time in ticks (cleared runs), grants and deaths, summed over seeds"
    );
    let ids: Vec<&str> = report.conditions.iter().map(|c| c.id.as_str()).collect();
    for policy in ["carl_1p", "duo_2p"] {
        let _ = writeln!(t, "  policy {policy}");
        let _ = write!(t, "  {:<15} {:<9}", "room", "kind");
        for id in &ids {
            let _ = write!(t, " {:>14}", id);
        }
        let _ = writeln!(t);
        for r in report.room_rows.iter().filter(|r| r.policy == policy) {
            let _ = write!(t, "  {:<15} {:<9}", r.room, r.kind);
            for id in &ids {
                let (runs, cleared, time, grants, deaths) = r.by_condition[*id];
                let cell = if cleared == 0 {
                    format!("n/c g{grants} d{deaths}")
                } else if cleared < runs {
                    format!("{time}* g{grants} d{deaths}")
                } else {
                    format!("{time} g{grants} d{deaths}")
                };
                let _ = write!(t, " {:>14}", cell);
            }
            let _ = writeln!(t);
        }
    }
    let _ = writeln!(t, "  (n/c: never cleared; *: cleared in some seeds only)");
    let _ = writeln!(
        t,
        "\nCARDS: the offer of the first-card standard run and what each card did"
    );
    for o in &report.offer_rows {
        let _ = writeln!(
            t,
            "  {:<8} {:<15} offered {} took {} ({} runs)",
            o.policy,
            o.room,
            o.offered.join(","),
            o.taken,
            o.runs
        );
    }
    let _ = writeln!(
        t,
        "  {:<8} {:<14} {:>6} {:>10} {:>8} {:>6}  takes",
        "policy", "condition", "offers", "wall_dance", "feline", "patch"
    );
    for g in report.groups.iter().filter(|g| g.profile != "none") {
        let takes: Vec<String> = g
            .cards_taken
            .iter()
            .map(|(k, v)| format!("{k}x{v}"))
            .collect();
        let _ = writeln!(
            t,
            "  {:<8} {:<14} {:>6} {:>10} {:>8} {:>6}  {}",
            g.policy,
            g.condition,
            g.offers,
            g.card_effects.get("wall_dancer").copied().unwrap_or(0),
            g.card_effects.get("feline").copied().unwrap_or(0),
            g.card_effects.get("patch").copied().unwrap_or(0),
            takes.join(" ")
        );
    }
    let _ = writeln!(
        t,
        "\nBUFF USE: the standard_primed run (both heroes start every room with a buff), summed over seeds"
    );
    let _ = writeln!(
        t,
        "  {:<15} {:<9} {:>8} {:>8} {:>8} {:>8} | {:>8} {:>8} {:>8} {:>8}",
        "room",
        "kind",
        "1p grant",
        "1p spent",
        "1p unsp",
        "1p kicks",
        "2p grant",
        "2p spent",
        "2p unsp",
        "2p kicks"
    );
    for room in &report.rooms {
        let one = report
            .buff_rows
            .iter()
            .find(|r| &r.room == room && r.policy == "carl_1p");
        let two = report
            .buff_rows
            .iter()
            .find(|r| &r.room == room && r.policy == "duo_2p");
        if let (Some(one), Some(two)) = (one, two) {
            let _ = writeln!(
                t,
                "  {:<15} {:<9} {:>8} {:>8} {:>8} {:>8} | {:>8} {:>8} {:>8} {:>8}",
                room,
                one.kind,
                one.grants,
                one.spent,
                one.unspent,
                one.launches,
                two.grants,
                two.spent,
                two.unspent,
                two.launches
            );
        }
    }
    let _ = writeln!(
        t,
        "\nSWEEPS: arena bots, grants over episodes per knob value (shipped value marked *)"
    );
    for sweep in report
        .sweeps
        .iter()
        .map(|r| r.sweep.as_str())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let rows: Vec<&SweepRow> = report.sweeps.iter().filter(|r| r.sweep == sweep).collect();
        let _ = write!(t, "  {:<22}", rows[0].knob);
        for p in &rows[0].policies {
            let _ = write!(t, " {:>20}", p.policy);
        }
        let _ = writeln!(t);
        for r in rows {
            let _ = write!(
                t,
                "  {:<22}",
                format!("{}{}", r.value, if r.shipped { "*" } else { "" })
            );
            for p in &r.policies {
                let _ = write!(
                    t,
                    " {:>20}",
                    format!(
                        "{}/{} (clear {}/{})",
                        p.grants, p.episodes, p.cleared_on, p.cleared_off
                    )
                );
            }
            let _ = writeln!(t);
        }
    }
    for s in &report.sweep_summaries {
        let show = |v: Option<u64>| v.map_or("none".to_owned(), |v| v.to_string());
        let _ = writeln!(
            t,
            "  {}: shipped {}, the farm loops and the idle player earn nothing from {}, the approach bot still earns in half its episodes up to {}",
            s.knob,
            s.shipped,
            show(s.farm_free_from),
            show(s.earnable_until)
        );
    }
    let _ = writeln!(
        t,
        "\nARENA BOTS (the CF02 microarena, REW-09A bots, per profile)"
    );
    for run in &report.arena {
        let _ = writeln!(
            t,
            "  profile {} ({} seeds)",
            run.profile,
            run.report.seeds.len()
        );
        let _ = writeln!(
            t,
            "  {:<28} {:>9} {:>9} {:>7} {:>6} {:>7} {:>6} {:>10}",
            "policy",
            "off clear",
            "on clear",
            "grants",
            "dups",
            "spent",
            "unspent",
            "extra slam/1000"
        );
        for p in &run.report.policies {
            let _ = writeln!(
                t,
                "  {:<28} {:>5}/{:<3} {:>5}/{:<3} {:>7} {:>6} {:>7} {:>6} {:>10}",
                p.policy,
                p.disabled.cleared,
                p.disabled.episodes,
                p.enabled.cleared,
                p.enabled.episodes,
                p.rewards.grants,
                p.rewards.duplicate_payouts,
                p.rewards.kicks_spent + p.rewards.holds_spent,
                p.rewards.expired_unused,
                p.rewards.extra_slams_per_1000_buffed_kicks
            );
        }
    }
    let _ = writeln!(t, "\nNOT MEASURED");
    for item in &report.not_measured {
        let _ = writeln!(t, "  - {item}");
    }
    t
}

// ---------------------------------------------------------------------------------------
// The whole pass
// ---------------------------------------------------------------------------------------

/// Options of [`run_pass`].
pub struct PassOptions {
    pub quick: bool,
    pub jobs: usize,
    pub root: PathBuf,
}

/// Play the arena bots under every profile of the plan, in-process.
pub fn run_arena(plan: &Plan, root: &Path, quick: bool) -> Result<Vec<ArenaRun>, String> {
    let n = if quick {
        plan.arena.quick_seeds
    } else {
        plan.arena.seeds
    };
    let seeds = &DEFAULT_SEEDS[..n];
    let ids: Vec<&str> = plan.arena.policies.iter().map(String::as_str).collect();
    for id in &ids {
        let base = id.strip_suffix(PRIMED).unwrap_or(id);
        if !rewards_report::POLICIES.contains(id) && !FARM_POLICIES.contains(&base) {
            return Err(format!("unknown arena policy {id:?}"));
        }
    }
    [STANDARD, BOLD]
        .into_iter()
        .map(|profile| {
            let report = profiles::with_profile(profile, || {
                rewards_report::run_report(root, &ids, seeds, plan.arena.max_ticks)
            })
            .map_err(|e| e.to_string())??;
            Ok(ArenaRun {
                profile: profile.to_owned(),
                report,
            })
        })
        .collect()
}

/// The overrides of one sweep point. A threshold at or below the per-target cap also lowers the cap
/// (the validator keeps a single target from satisfying the threshold).
fn sweep_overrides(knob: &str, value: u64) -> Vec<(String, Value)> {
    let mut list = vec![(knob.to_owned(), Value::from(value))];
    let cap = u64::from(
        crate::rewards::RewardsTuning::active()
            .scoring
            .per_target_cap_points,
    );
    if knob == "scoring.threshold_points" && value <= cap {
        list.push((
            "scoring.per_target_cap_points".to_owned(),
            Value::from(value.saturating_sub(10)),
        ));
    }
    list
}

/// Play the sweeps: every point of every sweep on the arena bots, in-process.
pub fn run_sweeps(plan: &Plan, root: &Path, quick: bool) -> Result<Vec<SweepRow>, String> {
    let n = if quick {
        plan.arena.quick_seeds
    } else {
        plan.arena.seeds
    };
    let seeds = &DEFAULT_SEEDS[..n];
    let shipped: Value =
        serde_json::from_str(crate::rewards::TUNING_JSON).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for sweep in &plan.sweeps {
        let ids: Vec<&str> = sweep.policies.iter().map(String::as_str).collect();
        let at = format!("/{}", sweep.knob.replace('.', "/"));
        for &value in &sweep.values {
            let at_shipped = shipped.pointer(&at).and_then(Value::as_u64) == Some(value);
            let tuning = if at_shipped {
                // The shipped point is the shipped file itself (no override).
                crate::rewards::RewardsTuning::active()
            } else {
                let list = sweep_overrides(&sweep.knob, value);
                let refs: Vec<(&str, Value)> =
                    list.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                profiles::tuning_with(&refs).map_err(|e| e.to_string())?
            };
            let report = profiles::with_tuning(tuning, || {
                rewards_report::run_report(root, &ids, seeds, plan.arena.max_ticks)
            })?;
            rows.push(SweepRow {
                sweep: sweep.id.clone(),
                knob: sweep.knob.clone(),
                value,
                shipped: at_shipped,
                policies: report
                    .policies
                    .iter()
                    .map(|p| SweepPolicyRow {
                        policy: p.policy.clone(),
                        grants: p.rewards.grants,
                        episodes: p.enabled.episodes,
                        cleared_on: p.enabled.cleared,
                        cleared_off: p.disabled.cleared,
                    })
                    .collect(),
            });
        }
    }
    Ok(rows)
}

/// What each sweep says (see [`SweepSummary`]).
pub fn summarize_sweeps(plan: &Plan, rows: &[SweepRow]) -> Result<Vec<SweepSummary>, String> {
    let mut out = Vec::new();
    for sweep in &plan.sweeps {
        let points: Vec<&SweepRow> = rows.iter().filter(|r| r.sweep == sweep.id).collect();
        if points.is_empty() {
            continue;
        }
        let shipped = points
            .iter()
            .find(|r| r.shipped)
            .map(|r| r.value)
            .ok_or("a sweep without its shipped point")?;
        let loop_free = |r: &SweepRow| {
            r.policies
                .iter()
                .filter(|p| p.policy != "approach_and_attack" && p.policy != "buff_chaser")
                .all(|p| p.grants == 0)
        };
        // The lowest value from which every higher point is farm-free too.
        let farm_free_from = (0..points.len())
            .find(|&i| points[i..].iter().all(|r| loop_free(r)))
            .map(|i| points[i].value);
        let earns = |r: &SweepRow| {
            r.policies
                .iter()
                .find(|p| p.policy == "approach_and_attack")
                .is_some_and(|p| p.grants * 2 >= p.episodes && p.grants > 0)
        };
        let earnable_until = points.iter().rev().find(|r| earns(r)).map(|r| r.value);
        out.push(SweepSummary {
            sweep: sweep.id.clone(),
            knob: sweep.knob.clone(),
            shipped,
            farm_free_from,
            earnable_until,
        });
    }
    Ok(out)
}

/// Run the whole pass and build the report.
pub fn run_pass(
    runner: &dyn RoomRunner,
    plan: &Plan,
    options: &PassOptions,
) -> Result<Report, String> {
    let manifest = crate::f01_late::Manifest::load(&options.root)?;
    plan.check_rooms(&manifest.listed())?;
    let seeds: Vec<u64> = if options.quick {
        plan.quick_seeds.clone()
    } else {
        plan.seeds.clone()
    };
    let chains = run_chains(runner, plan, &seeds, options.jobs)?;
    let arena = run_arena(plan, &options.root, options.quick)?;
    let sweeps = run_sweeps(plan, &options.root, options.quick)?;
    build_report(plan, &seeds, &chains, arena, sweeps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_plan_is_valid_and_lists_the_twenty_rooms_of_the_manifest() {
        let plan = Plan::shipped().expect("the plan is valid");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let manifest = crate::f01_late::Manifest::load(&root).unwrap();
        plan.check_rooms(&manifest.listed()).unwrap();
        assert_eq!(plan.rooms.len(), 20);
        assert_eq!(plan.conditions[0].id, "off");
        // The two profiles are both exercised and the card conditions are known cards.
        for profile in [STANDARD, BOLD] {
            assert!(
                plan.conditions
                    .iter()
                    .any(|c| c.profile.as_deref() == Some(profile))
            );
        }
    }

    fn edit(f: impl FnOnce(&mut serde_json::Value)) -> Result<Plan, String> {
        let mut v: serde_json::Value = serde_json::from_str(PLAN_JSON).unwrap();
        f(&mut v);
        Plan::from_json(&v.to_string())
    }

    #[test]
    fn the_plan_validator_refuses_a_bad_plan() {
        assert!(edit(|_| ()).is_ok());
        assert!(edit(|v| v["schema_version"] = 2.into()).is_err());
        assert!(edit(|v| v["seeds"] = serde_json::json!([1, 1])).is_err());
        assert!(edit(|v| v["quick_seeds"] = serde_json::json!([99])).is_err());
        // The first condition is the disabled control.
        assert!(edit(|v| v["conditions"][0]["rewards"] = true.into()).is_err());
        assert!(edit(|v| v["conditions"][1]["profile"] = "loud".into()).is_err());
        assert!(edit(|v| v["conditions"][1]["pick"] = "RF-99".into()).is_err());
        // An aligned pilot carries {seed}, any other does not.
        assert!(
            edit(|v| {
                v["rooms"][3]["carl_1p"] = "--room-pilot corral:carl_solo:0".into();
                v["rooms"][3]["duo_2p"] = "--room-pilot corral:donut_fights:0".into();
            })
            .is_err()
        );
        assert!(edit(|v| v["rooms"][0]["carl_1p"] = "--act1-pilot {seed}".into()).is_err());
        // Acceptance bands: bold is never stricter.
        assert!(edit(|v| v["acceptance"]["ac4_boss_ttk_ratio_pct_min_bold"] = 95.into()).is_err());
        assert!(edit(|v| v["acceptance"]["ac3_run_time_ratio_pct_min"] = 100.into()).is_err());
        // The rooms must be the manifest's.
        let plan = Plan::shipped().unwrap();
        assert!(plan.check_rooms(&["act1_chase"]).is_err());
    }

    #[test]
    fn a_room_gets_its_pilot_seed_profile_pick_and_carry() {
        let plan = Plan::shipped().unwrap();
        let by = |id: &str| plan.rooms.iter().find(|r| r.id == id).unwrap();
        let cond = |id: &str| plan.conditions.iter().find(|c| c.id == id).unwrap();
        let args = room_args(
            &plan,
            by("corral"),
            "duo_2p",
            cond("bold"),
            3,
            Some("{\"c\":1}"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("--room-pilot corral:donut_fights:3"));
        assert!(
            !joined.contains("--cf02-seed"),
            "an aligned pilot takes its seed in the plan"
        );
        assert!(joined.contains("--rewards --rewards-profile bold --rewards-pick first"));
        assert_eq!(args.last().unwrap(), "{\"c\":1}");
        let args = room_args(&plan, by("warren"), "carl_1p", cond("off"), 5, None).join(" ");
        assert!(args.contains("--warren-pilot carl --cf02-seed 5"));
        assert!(
            args.ends_with("--no-rewards"),
            "the control carries nothing: {args}"
        );
        assert!(
            !room_args(&plan, by("bos"), "carl_1p", cond("standard"), 7, None)
                .join(" ")
                .contains("--cf02-seed")
        );
        // The harness always plays silent, recorded nowhere, on the headless smoke.
        let primed =
            room_args(&plan, by("juicer"), "carl_1p", cond("bold_primed"), 2, None).join(" ");
        assert!(
            primed.contains("--rewards-profile bold") && primed.contains("--rewards-probe"),
            "{primed}"
        );
        assert!(
            !args.contains("--rewards-probe"),
            "only a primed condition probes"
        );
        assert!(
            args.contains("--headless-floor01-smoke")
                && args.contains("--no-audio")
                && args.contains("--no-record")
        );
    }

    const WARREN_LIKE: &str = "\
COMBAT_EVENT tick=614 kind=enemy_defeated target=5701 force=heavy
COMBAT_EVENT tick=700 kind=hero_hurt source=12 health_left=3 hero=carl
COMBAT_EVENT tick=955 kind=enemy_defeated target=5828
COMBAT_STATE fixture=f01_warren seed=0xf017207 tick=1242 elapsed=6000 hero_hp=3 deaths=0 enemies= hash=0277bb245a5e8280 demo_cp=0 env=
REWARD_OFFER stage=warren ordinal=0 receipt=aa chooser=P1 cards=RF-05,RF-01,RF-03
REWARD_CHOICE stage=warren receipt=aa take=RF-05
REWARD_STAGE_CARRY room=warren in=0 out=1 receipt=bb first=true carry={\"version\":2}
REWARD_PROFILE id=standard threshold=350 cooldown=1800
REWARD_DIAG v1 facts=9 eligible=2 scopes=1 duplicate_payouts=0 rejected=0 suppressed_cooldown=0 grants=1 refreshed=0 refused_cap=0 expired_unused=1 kicks_spent=0 holds_spent=0 hold_ticks_added=0 plain_launches=0 plain_slams=0 plain_contacts=0 buffed_launches=0 buffed_slams=0 buffed_contacts=0
";

    #[test]
    fn a_room_output_is_read_into_the_counters_the_report_uses() {
        let run = parse_room_run("warren", WARREN_LIKE, 6000).unwrap();
        assert_eq!(
            run.exit_tick,
            Some(1242),
            "a scene tick below the cap is the exit"
        );
        assert_eq!(run.time_tick, Some(1242));
        assert!(run.cleared && run.alive == 0);
        assert_eq!(
            (run.defeats, run.hurts, run.deaths, run.hp_end),
            (2, 1, 0, 3)
        );
        assert_eq!(run.grants(), 1);
        assert_eq!(run.counter("expired_unused"), 1);
        assert_eq!(run.offered, ["RF-05", "RF-01", "RF-03"]);
        assert_eq!(run.taken.as_deref(), Some("RF-05"));
        assert_eq!(run.carry.as_deref(), Some("{\"version\":2}"));
        assert_eq!(run.state_hash, "0277bb245a5e8280");
        assert!(parse_room_run("x", "nothing", 6000).is_err());
    }

    #[test]
    fn a_room_that_never_exits_is_timed_by_its_last_defeat_once_no_enemy_lives() {
        let text = "\
COMBAT_EVENT tick=101 kind=enemy_defeated target=1
COMBAT_EVENT tick=672 kind=enemy_defeated target=4
COMBAT_STATE fixture=f01_mastery seed=0x1 tick=6000 elapsed=6000 hero_hp=1 deaths=0 enemies=e0=431.8/0,e1=509.5/0 hash=ab llamas=l0=600.0/0 demo_cp=1 env=
";
        let run = parse_room_run("mastery", text, 6000).unwrap();
        assert_eq!(
            (run.exit_tick, run.time_tick, run.cleared),
            (None, Some(672), true)
        );
        let alive = text.replace("e1=509.5/0", "e1=509.5/2");
        let run = parse_room_run("mastery", &alive, 6000).unwrap();
        assert_eq!((run.alive, run.cleared, run.time_tick), (1, false, None));
    }

    #[test]
    fn a_boss_room_gives_its_time_to_kill_from_the_engage_to_the_last_defeat() {
        let text = "\
COMBAT_EVENT tick=21 kind=boss_engaged
COMBAT_EVENT tick=3175 kind=enemy_defeated target=16981
COMBAT_STATE fixture=boss01_scene seed=0x1 tick=3255 elapsed=6000 hero_hp=4 deaths=0 enemies= hash=9c boss=0/36/defeated/p3 boss_x=330.80
";
        let run = parse_room_run("juicer", text, 6000).unwrap();
        assert_eq!(run.boss_ttk(), Some(3154));
        let alive = text.replace("/defeated/", "/alive/");
        assert_eq!(
            parse_room_run("juicer", &alive, 6000).unwrap().boss_ttk(),
            None
        );
    }

    /// A runner that answers every room from one canned output, to test the chain logic.
    struct Canned(String);
    impl RoomRunner for Canned {
        fn run(&self, args: &[String]) -> Result<String, String> {
            if args.iter().any(|a| a == "--no-rewards") {
                // The control prints no reward line at all.
                return Ok(self
                    .0
                    .lines()
                    .filter(|l| !l.starts_with("REWARD_"))
                    .collect::<Vec<_>>()
                    .join("\n"));
            }
            Ok(self.0.clone())
        }
    }

    #[test]
    fn a_chain_plays_every_room_in_order_and_needs_a_carry_while_the_rewards_are_on() {
        let plan = Plan::shipped().unwrap();
        let runner = Canned(WARREN_LIKE.to_owned());
        let on = plan.conditions.iter().find(|c| c.id == "standard").unwrap();
        let chain = run_chain(&runner, &plan, "carl_1p", on, 0).unwrap();
        let rooms: Vec<&str> = chain.rooms.iter().map(|r| r.room.as_str()).collect();
        assert_eq!(rooms.len(), 20);
        assert_eq!(rooms[0], "act1_chase");
        let off = &plan.conditions[0];
        assert!(run_chain(&runner, &plan, "carl_1p", off, 0).is_ok());
        // A rewards-on room that prints no carry fails the chain by name.
        let no_carry = Canned(
            WARREN_LIKE
                .lines()
                .filter(|l| !l.starts_with("REWARD_STAGE_CARRY"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let err = run_chain(&no_carry, &plan, "carl_1p", on, 0).unwrap_err();
        assert!(err.contains("printed no carry"), "{err}");
    }

    #[test]
    fn the_report_is_deterministic_across_thread_counts() {
        let mut plan = Plan::shipped().unwrap();
        plan.rooms.truncate(2);
        let runner = Canned(WARREN_LIKE.to_owned());
        let a = run_chains(&runner, &plan, &[0, 1], 1).unwrap();
        let b = run_chains(&runner, &plan, &[0, 1], 4).unwrap();
        assert_eq!(
            a, b,
            "the thread count never changes the result or its order"
        );
        assert_eq!(a.len(), 2 * plan.conditions.len() * 2);
    }

    #[test]
    fn the_judge_flags_a_slow_run_an_overpowered_boss_a_duplicate_and_a_cap_break() {
        let mut plan = Plan::shipped().unwrap();
        plan.rooms.truncate(2);
        let runner = Canned(WARREN_LIKE.to_owned());
        let seeds = [0u64];
        let chains = run_chains(&runner, &plan, &seeds, 1).unwrap();
        let report = build_report(&plan, &seeds, &chains, Vec::new(), Vec::new()).unwrap();
        // The same canned room everywhere: nothing slower, no boss, no duplicate.
        let by = |id: &str| report.acceptance.iter().find(|r| r.id == id).unwrap();
        assert!(by("AC1").standard.pass && by("AC3").standard.pass && by("AC6").standard.pass);
        assert!(by("AC4").standard.pass, "no boss pair is not a failure");
        // Break it: a slower rewards-on room, a boss that dies faster, a duplicate payout.
        let mut broken = chains.clone();
        for chain in broken.iter_mut().filter(|c| c.condition == "standard") {
            chain.rooms[0].time_tick = Some(5000);
            chain.rooms[0].diag.insert("duplicate_payouts".into(), 1);
            chain.rooms[0].diag.insert("grants".into(), 9);
        }
        let report = build_report(&plan, &seeds, &broken, Vec::new(), Vec::new()).unwrap();
        let by = |id: &str| report.acceptance.iter().find(|r| r.id == id).unwrap();
        assert!(!by("AC1").standard.pass, "{:?}", by("AC1"));
        assert!(!by("AC3").standard.pass, "{:?}", by("AC3"));
        assert!(!by("AC6").standard.pass, "{:?}", by("AC6"));
        assert!(
            by("AC1").bold.pass,
            "the bold profile's runs were not touched"
        );
        // A boss that dies in a third of the time.
        let mut boss_plan = Plan::shipped().unwrap();
        boss_plan.rooms = vec![
            boss_plan
                .rooms
                .iter()
                .find(|r| r.id == "juicer")
                .unwrap()
                .clone(),
        ];
        let boss_text = "\
COMBAT_EVENT tick=21 kind=boss_engaged
COMBAT_EVENT tick=3175 kind=enemy_defeated target=1
COMBAT_STATE fixture=boss01_scene seed=0x1 tick=3255 elapsed=6000 hero_hp=4 deaths=0 enemies= hash=9c boss=0/36/defeated/p3 boss_x=1
REWARD_STAGE_CARRY room=juicer in=0 out=1 receipt=bb first=true carry={}
REWARD_DIAG v1 facts=0 eligible=0 scopes=1 duplicate_payouts=0 grants=0
";
        let chains = run_chains(&Canned(boss_text.to_owned()), &boss_plan, &seeds, 1).unwrap();
        let mut quick = chains.clone();
        for chain in quick.iter_mut().filter(|c| c.condition == "standard") {
            chain.rooms[0].boss_defeated = Some(1100);
        }
        let report = build_report(&boss_plan, &seeds, &quick, Vec::new(), Vec::new()).unwrap();
        let ac4 = report.acceptance.iter().find(|r| r.id == "AC4").unwrap();
        assert!(!ac4.standard.pass, "{ac4:?}");
        assert!(ac4.bold.pass);
    }

    /// The committed report (`docs/evidence/rew-09b/`) is the evidence behind the shipped numbers. This
    /// test pins what it defends, so a change that breaks the evidence fails here instead of silently:
    /// the report was made on this plan, every acceptance row holds at both profiles, and the shipped
    /// momentum threshold still sits inside the window the sweep measured (REW-AD-PASS-THRESHOLD): no
    /// farm loop earns at or above it, and the approach bot still earns at or below it. Nothing was
    /// retuned, so this is the regression pin of the values the pass kept; regenerate the report
    /// (`bash scripts/make_rew09b_evidence.sh`) after any plan or tuning change.
    #[test]
    fn the_committed_report_holds_every_row_and_defends_the_shipped_threshold() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(root.join("docs/evidence/rew-09b/rewards_tuning.json"))
            .expect("the committed REW-09B report exists");
        let report: Value = serde_json::from_str(&text).unwrap();
        let plan = Plan::shipped().unwrap();
        assert_eq!(report["report_version"], REPORT_VERSION);
        // Made on this plan: the seed set, the rooms and the conditions are the plan's.
        assert_eq!(report["seeds"], serde_json::json!(plan.seeds));
        let rooms: Vec<&str> = plan.rooms.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(report["rooms"], serde_json::json!(rooms));
        assert_eq!(
            report["conditions"],
            serde_json::to_value(&plan.conditions).unwrap()
        );
        // Every acceptance row holds, at the shipped numbers and at the strongest allowed.
        let rows = report["acceptance"].as_array().unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["AC1", "AC2", "AC3", "AC4", "AC5", "AC6"]);
        for row in rows {
            for profile in ["standard", "bold"] {
                assert_eq!(
                    row[profile]["pass"], true,
                    "{} {profile}: {}",
                    row["id"], row[profile]["measured"]
                );
            }
        }
        // The threshold's window: a farm loop earns nothing from `farm_free_from`, the approach bot
        // earns up to `earnable_until`, and the shipped value is inside both.
        let threshold = u64::from(
            crate::rewards::RewardsTuning::pinned()
                .unwrap()
                .scoring
                .threshold_points,
        );
        let sweep = &report["sweep_summaries"][0];
        assert_eq!(sweep["knob"], "scoring.threshold_points");
        assert_eq!(
            sweep["shipped"], threshold,
            "the report was made on another threshold: regenerate it"
        );
        let from = sweep["farm_free_from"].as_u64().expect("a farm-free value");
        let until = sweep["earnable_until"].as_u64().expect("an earnable value");
        assert!(
            from <= threshold && threshold <= until,
            "{from} <= {threshold} <= {until}"
        );
        // The sweep points are real: the loop earned below the window, so the edge is measured.
        let rows = report["sweeps"].as_array().unwrap();
        let loop_grants_below: u64 = rows
            .iter()
            .filter(|r| r["value"].as_u64().unwrap() < from)
            .flat_map(|r| r["policies"].as_array().unwrap().iter())
            .filter(|p| p["policy"] == "jab_farm")
            .map(|p| p["grants"].as_u64().unwrap())
            .sum();
        assert!(
            loop_grants_below > 0,
            "the jab loop earns just below the window"
        );
        // The edge is re-measured live, not only read from the file: the jab loop over the 16
        // arena seeds earns nothing at the shipped threshold and something just below it.
        let grants_at = |value: u64| {
            let points = [("scoring.threshold_points", Value::from(value))];
            let tuning = if value == threshold {
                crate::rewards::RewardsTuning::active()
            } else {
                profiles::tuning_with(&points).unwrap()
            };
            let report = profiles::with_tuning(tuning, || {
                rewards_report::run_report(
                    &root,
                    &["jab_farm"],
                    &DEFAULT_SEEDS,
                    plan.arena.max_ticks,
                )
            })
            .unwrap();
            report.policies[0].rewards.grants
        };
        assert_eq!(
            grants_at(threshold),
            0,
            "the jab loop earns nothing at the shipped threshold"
        );
        assert!(
            grants_at(340) > 0,
            "the jab loop still earns at 340: the edge is real"
        );
        // The condition that matters most: the shipped run never earned a duplicate payout.
        assert!(
            report["groups"]
                .as_array()
                .unwrap()
                .iter()
                .all(|g| g["duplicate_payouts"] == 0)
        );
    }

    #[test]
    fn the_text_and_json_render_without_a_path_or_a_clock() {
        let mut plan = Plan::shipped().unwrap();
        plan.rooms.truncate(3);
        let runner = Canned(WARREN_LIKE.to_owned());
        let chains = run_chains(&runner, &plan, &[0], 2).unwrap();
        let report = build_report(&plan, &[0], &chains, Vec::new(), Vec::new()).unwrap();
        let text = render_text(&report);
        assert!(text.starts_with("REWARDS_TUNING v1 seeds=1 rooms=3 conditions=9"));
        for needle in [
            "ACCEPTANCE",
            "RUNS:",
            "BOSS TIME",
            "ROOMS:",
            "CARDS:",
            "NOT MEASURED",
            "AC6",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
        let json = render_json(&report);
        assert!(
            !json.contains("/home") && !json.contains("/work"),
            "no local path"
        );
        assert!(json.ends_with("}\n"));
        assert_eq!(text, render_text(&report), "rendering is a pure function");
    }
}
