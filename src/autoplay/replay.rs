//! Native episode replay: record, parse and verify (AUTOPLAY-01B, AP-Q19).
//!
//! An episode artifact is JSONL. Line 1 is the header (`schema =
//! "autoplay-episode/1"`, build and scenario identity, versions), then one
//! `tick` line per executed tick with the compact action, a `checkpoint`
//! line every [`CHECKPOINT_EVERY`] ticks and at the end (rolling event hash
//! and `state_hash`), and a last `end` line with the outcome and tick count.
//!
//! Verification rebuilds the env from reset, feeds the recorded actions and
//! compares every checkpoint. It needs no Python, model, renderer or audio.
//! A seed and a scenario id are never a substitute for the action trace, and
//! any schema or version mismatch is rejected explicitly.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::donut_mana::content_hash;

use super::action::ActionV1;
use super::config::{ACTION_VERSION_V1, AutoplayConfig};
use super::env::{AutoplayEnv, CORRIDOR_LAYOUT, ResetInfo, StepOutcome};
use super::error::AutoplayError;
use super::metrics::{EventHasher, fnv_mix, hex};
use super::observation::OBSERVATION_VERSION;
use super::reward::RewardProfile;
use super::scenario;

pub const REPLAY_SCHEMA: &str = "autoplay-episode/1";
/// The `party_solo` artifact (AP-Q33). `solo` keeps writing `/1` byte-identically.
pub const REPLAY_SCHEMA_V2: &str = "autoplay-episode/2";
/// A checkpoint line every this many executed ticks, and at the end.
pub const CHECKPOINT_EVERY: u64 = 60;

/// Content hash of the Floor 01 corridor layout and the kit contract it names
/// (FNV-1a 64 via the repository's own helper, no new crate).
pub fn kit_content_hash(assets_root: &Path) -> Result<u64, AutoplayError> {
    let read = |path: &Path| {
        std::fs::read_to_string(path)
            .map_err(|e| AutoplayError::Sim(format!("cannot read {}: {e}", path.display())))
    };
    let layout_text = read(&assets_root.join(CORRIDOR_LAYOUT))?;
    let value: serde_json::Value = serde_json::from_str(&layout_text)
        .map_err(|e| AutoplayError::Sim(format!("layout is not valid JSON: {e}")))?;
    let contract = value
        .get("kit_contract")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AutoplayError::Sim("layout names no kit_contract".into()))?;
    let contract_text = read(&assets_root.join(contract))?;
    Ok(fnv_mix(
        content_hash(&layout_text),
        content_hash(&contract_text),
    ))
}

/// Line 1 of an episode artifact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Header {
    #[serde(rename = "type")]
    pub kind: String,
    pub schema: String,
    pub run_id: String,
    /// Git commit of the working tree at run time, `-dirty` appended when it
    /// had uncommitted changes (`unknown` when the tool could not tell). A
    /// different commit is allowed on verify.
    pub commit: String,
    pub scenario: String,
    /// Layout fingerprint of the scenario (not its name, script or ticks).
    pub scenario_fingerprint: String,
    /// 64-bit content hash of the corridor layout and kit contract, hex.
    pub kit_hash: String,
    pub action_version: u32,
    pub obs_version: u32,
    pub reward_id: String,
    pub cf02_rules: bool,
    /// The fixture's own constant, hex (no gameplay RNG exists on this build).
    pub sim_seed: String,
    pub requested_seed: u64,
    pub policy: String,
    pub bot_settings_version: u32,
    pub action_repeat: u32,
    pub max_ticks: u64,
    /// `state_hash` of the fresh sim, hex.
    pub initial_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct TickLine {
    #[serde(rename = "type")]
    kind: String,
    t: u64,
    /// Compact action: six digits, one per `ActionV1` component.
    a: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    #[serde(rename = "type")]
    pub kind: String,
    pub t: u64,
    pub event_hash: String,
    pub state_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct End {
    #[serde(rename = "type")]
    pub kind: String,
    pub outcome: String,
    pub ticks: u64,
    /// Episode return as raw `f64` bits, hex (exact comparison).
    pub return_bits: String,
}

/// A parsed or freshly recorded episode artifact.
#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    pub header: Header,
    pub actions: Vec<ActionV1>,
    pub checkpoints: Vec<Checkpoint>,
    pub end: End,
}

fn compact(action: ActionV1) -> String {
    action.as_array().iter().map(|v| v.to_string()).collect()
}

fn parse_compact(text: &str) -> Option<ActionV1> {
    let digits: Vec<u8> = text
        .chars()
        .map(|c| c.to_digit(10).map(|d| d as u8))
        .collect::<Option<_>>()?;
    let array: [u8; 6] = digits.try_into().ok()?;
    ActionV1::new(array).ok()
}

impl Replay {
    /// Serialise to JSONL (one trailing newline).
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        let mut line = |value: &dyn ErasedSerialize| {
            out.push_str(&value.json());
            out.push('\n');
        };
        line(&self.header);
        let mut next = self.checkpoints.iter().peekable();
        for (index, action) in self.actions.iter().enumerate() {
            let t = index as u64 + 1;
            line(&TickLine {
                kind: "tick".into(),
                t,
                a: compact(*action),
            });
            while let Some(checkpoint) = next.next_if(|c| c.t == t) {
                line(checkpoint);
            }
        }
        line(&self.end);
        out
    }

    /// Parse a JSONL artifact. An unknown `schema` is rejected before the
    /// rest of the header is read.
    pub fn from_jsonl(text: &str) -> Result<Self, ReplayError> {
        let mut lines = text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty());
        let (_, first) = lines
            .next()
            .ok_or_else(|| ReplayError::Parse(1, "the artifact is empty".into()))?;
        let value: serde_json::Value =
            serde_json::from_str(first).map_err(|e| ReplayError::Parse(1, e.to_string()))?;
        let schema = value
            .get("schema")
            .and_then(|v| v.as_str())
            .unwrap_or("<missing>");
        if schema != REPLAY_SCHEMA {
            return Err(ReplayError::UnsupportedSchema(schema.to_string()));
        }
        if value.get("type").and_then(|v| v.as_str()) != Some("header") {
            return Err(ReplayError::Parse(
                1,
                "the first line must have type \"header\"".into(),
            ));
        }
        let header: Header =
            serde_json::from_value(value).map_err(|e| ReplayError::Parse(1, e.to_string()))?;
        let (actions, checkpoints, end) = parse_body(lines, 1, text)?;
        Ok(Self {
            header,
            actions,
            checkpoints,
            end,
        })
    }
}

/// The tick, checkpoint and end lines after a header, shared by the `/1` and
/// `/2` readers. `first_tick` is the tick of the first action line: 1 for `/1`
/// and 2 for `/2` (the injected entry tick is tick 1, AP-Q33).
fn parse_body<'a>(
    lines: impl Iterator<Item = (usize, &'a str)>,
    first_tick: u64,
    text: &str,
) -> Result<(Vec<ActionV1>, Vec<Checkpoint>, End), ReplayError> {
    let mut actions: Vec<ActionV1> = Vec::new();
    let mut checkpoints: Vec<Checkpoint> = Vec::new();
    let mut end: Option<End> = None;
    for (index, line) in lines {
        let number = index + 1;
        let bad = |msg: String| ReplayError::Parse(number, msg);
        if end.is_some() {
            return Err(bad("content after the end line".into()));
        }
        let value: serde_json::Value =
            serde_json::from_str(line).map_err(|e| bad(e.to_string()))?;
        match value.get("type").and_then(|v| v.as_str()) {
            Some("tick") => {
                let tick: TickLine =
                    serde_json::from_value(value).map_err(|e| bad(e.to_string()))?;
                let expected = actions.len() as u64 + first_tick;
                if tick.t != expected {
                    return Err(bad(format!(
                        "tick {} is out of order (expected {expected})",
                        tick.t
                    )));
                }
                let action = parse_compact(&tick.a)
                    .ok_or_else(|| bad(format!("invalid action {:?}", tick.a)))?;
                actions.push(action);
            }
            Some("checkpoint") => {
                checkpoints.push(serde_json::from_value(value).map_err(|e| bad(e.to_string()))?);
            }
            Some("end") => {
                end = Some(serde_json::from_value(value).map_err(|e| bad(e.to_string()))?);
            }
            other => return Err(bad(format!("unknown line type {other:?}"))),
        }
    }
    let end = end.ok_or_else(|| {
        ReplayError::Parse(text.lines().count(), "the artifact has no end line".into())
    })?;
    Ok((actions, checkpoints, end))
}

/// The body of an artifact as JSONL lines (tick, checkpoint and end lines).
fn write_body(
    out: &mut String,
    first_tick: u64,
    actions: &[ActionV1],
    checkpoints: &[Checkpoint],
    end: &End,
) {
    let mut line = |value: &dyn ErasedSerialize| {
        out.push_str(&value.json());
        out.push('\n');
    };
    let mut next = checkpoints.iter().peekable();
    for (index, action) in actions.iter().enumerate() {
        let t = index as u64 + first_tick;
        line(&TickLine {
            kind: "tick".into(),
            t,
            a: compact(*action),
        });
        while let Some(checkpoint) = next.next_if(|c| c.t == t) {
            line(checkpoint);
        }
    }
    line(end);
}

/// Object-safe serialisation helper for [`Replay::to_jsonl`].
trait ErasedSerialize {
    fn json(&self) -> String;
}

impl<T: Serialize> ErasedSerialize for T {
    fn json(&self) -> String {
        serde_json::to_string(self).expect("replay lines always serialise")
    }
}

/// Builds a [`Replay`] while an episode runs (action repeat 1 only: every
/// step is one tick, so the trace is the actual per-tick action stream).
#[derive(Debug, Clone)]
pub struct ReplayRecorder {
    header: Header,
    actions: Vec<ActionV1>,
    checkpoints: Vec<Checkpoint>,
}

impl ReplayRecorder {
    pub fn new(header: Header) -> Self {
        Self {
            header,
            actions: Vec::new(),
            checkpoints: Vec::new(),
        }
    }

    /// Whether the tick that just completed needs a checkpoint.
    pub fn wants_checkpoint(tick: u64) -> bool {
        tick > 0 && tick.is_multiple_of(CHECKPOINT_EVERY)
    }

    /// Record the action executed as tick `tick` (1-based).
    pub fn push_action(&mut self, action: ActionV1) {
        self.actions.push(action);
    }

    pub fn push_checkpoint(&mut self, tick: u64, event_hash: u64, state_hash: u64) {
        self.checkpoints.push(Checkpoint {
            kind: "checkpoint".into(),
            t: tick,
            event_hash: hex(event_hash),
            state_hash: hex(state_hash),
        });
    }

    /// Close the episode: adds the final checkpoint (unless the last tick
    /// already has one) and the end line.
    pub fn finish(
        mut self,
        outcome: &str,
        ticks: u64,
        episode_return: f64,
        event_hash: u64,
        state_hash: u64,
    ) -> Replay {
        if self.checkpoints.last().map(|c| c.t) != Some(ticks) {
            self.push_checkpoint(ticks, event_hash, state_hash);
        }
        Replay {
            header: self.header,
            actions: self.actions,
            checkpoints: self.checkpoints,
            end: End {
                kind: "end".into(),
                outcome: outcome.into(),
                ticks,
                return_bits: hex(episode_return.to_bits()),
            },
        }
    }
}

/// Records an episode driven from outside the crate (the Python bridge).
///
/// The caller supplies the actions and the env; this type reads the ordered
/// events through the crate-internal log, so the raw events stay private and
/// the replay format has exactly one writer ([`ReplayRecorder`]). Action
/// repeat must be 1: every step is one tick.
#[derive(Debug, Clone)]
pub struct EpisodeRecording {
    recorder: ReplayRecorder,
    hasher: EventHasher,
    cursor: usize,
}

impl EpisodeRecording {
    /// Start right after `env.reset`, with the `ResetInfo` it returned.
    pub fn start(
        env: &AutoplayEnv,
        reset: &ResetInfo,
        commit: &str,
        kit_hash: u64,
        policy: &str,
        episode_label: &str,
    ) -> Result<Self, AutoplayError> {
        if env.config().action_repeat != 1 {
            return Err(AutoplayError::InvalidConfig(
                "episode recording needs action_repeat = 1 (one step is one tick)".into(),
            ));
        }
        let header = make_header(env.config(), reset, commit, kit_hash, policy, episode_label)?;
        Ok(Self {
            recorder: ReplayRecorder::new(header),
            hasher: EventHasher::new(),
            cursor: env.episode_events().len(),
        })
    }

    /// Fold the step that just ran (`env.step(action)` returned `step`).
    pub fn on_step(&mut self, env: &AutoplayEnv, action: ActionV1, step: &StepOutcome) {
        let events = env.episode_events();
        self.hasher.fold(&events[self.cursor..]);
        self.cursor = events.len();
        self.recorder.push_action(action);
        if ReplayRecorder::wants_checkpoint(step.tick) {
            self.recorder
                .push_checkpoint(step.tick, self.hasher.value(), env.state_hash());
        }
    }

    /// Close the episode (call once it ended, like `run_episode`).
    pub fn finish(self, env: &AutoplayEnv) -> Replay {
        let outcome = env.outcome().map_or("timeout", |o| o.name());
        self.recorder.finish(
            outcome,
            env.tick_count(),
            env.episode_return(),
            self.hasher.value(),
            env.state_hash(),
        )
    }
}

/// Hash of an action trace (for trajectory identity).
pub fn action_trace_hash(actions: &[ActionV1]) -> u64 {
    let mut hash = super::metrics::FNV_SEED;
    for action in actions {
        let mut packed = 0u64;
        for value in action.as_array() {
            packed = packed * 3 + u64::from(value);
        }
        hash = fnv_mix(hash, packed);
    }
    hash
}

/// Build the header for a fresh episode.
pub fn make_header(
    config: &AutoplayConfig,
    reset: &ResetInfo,
    commit: &str,
    kit_hash: u64,
    policy: &str,
    episode_label: &str,
) -> Result<Header, AutoplayError> {
    let (requested_seed, initial_hash, sim_seed) =
        (reset.requested_seed, reset.initial_hash, reset.sim_seed);
    let entry = scenario::lookup(&config.scenario_id)?;
    Ok(Header {
        kind: "header".into(),
        schema: REPLAY_SCHEMA.into(),
        run_id: format!(
            "{}:{}:{}:{}",
            config.scenario_id, policy, requested_seed, episode_label
        ),
        commit: commit.into(),
        scenario: config.scenario_id.clone(),
        scenario_fingerprint: scenario::layout_fingerprint(entry.fixture),
        kit_hash: hex(kit_hash),
        action_version: config.action_version,
        obs_version: OBSERVATION_VERSION,
        reward_id: config.reward_id.clone(),
        cf02_rules: config.cf02_rules,
        sim_seed: hex(sim_seed),
        requested_seed,
        policy: policy.into(),
        bot_settings_version: super::bots::BOT_SETTINGS_VERSION,
        action_repeat: config.action_repeat,
        max_ticks: config.max_ticks,
        initial_hash: hex(initial_hash),
    })
}

/// One difference between a stored and a re-run episode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub tick: u64,
    pub what: String,
    pub expected: String,
    pub actual: String,
}

impl fmt::Display for Diff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "tick {}: {} expected {} but the re-run produced {}",
            self.tick, self.what, self.expected, self.actual
        )
    }
}

/// Why a replay could not be verified.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplayError {
    /// Line number (1-based) and the problem.
    Parse(usize, String),
    UnsupportedSchema(String),
    /// A recorded identity or version differs from this build.
    VersionMismatch {
        field: &'static str,
        recorded: String,
        current: String,
    },
    Env(AutoplayError),
    /// The re-run diverged from the stored hashes or outcome.
    Mismatch(Vec<Diff>),
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(line, msg) => write!(f, "replay line {line}: {msg}"),
            Self::UnsupportedSchema(schema) => write!(
                f,
                "replay rejected: unsupported schema {schema:?} (this build reads {REPLAY_SCHEMA:?}); no migration exists"
            ),
            Self::VersionMismatch {
                field,
                recorded,
                current,
            } => write!(
                f,
                "replay rejected: {field} was {recorded} when recorded but is {current} in this build"
            ),
            Self::Env(e) => write!(f, "replay cannot run: {e}"),
            Self::Mismatch(diffs) => {
                write!(
                    f,
                    "replay verification FAILED ({} difference(s))",
                    diffs.len()
                )?;
                for diff in diffs {
                    write!(f, "\n  {diff}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<AutoplayError> for ReplayError {
    fn from(e: AutoplayError) -> Self {
        Self::Env(e)
    }
}

/// What a successful verification proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyReport {
    pub scenario: String,
    pub policy: String,
    pub ticks: u64,
    pub checkpoints: usize,
    pub outcome: String,
    pub final_state_hash: String,
    pub event_hash: String,
    pub recorded_commit: String,
    pub current_commit: String,
}

fn check<T: PartialEq + ToString>(
    field: &'static str,
    recorded: T,
    current: T,
) -> Result<(), ReplayError> {
    if recorded == current {
        Ok(())
    } else {
        Err(ReplayError::VersionMismatch {
            field,
            recorded: recorded.to_string(),
            current: current.to_string(),
        })
    }
}

/// The fixed checkpoint schedule of an episode that ran `ticks` ticks: every
/// [`CHECKPOINT_EVERY`] ticks plus the final tick, in increasing order.
pub fn expected_checkpoint_ticks(ticks: u64) -> Vec<u64> {
    let mut expected: Vec<u64> = (1..=ticks / CHECKPOINT_EVERY)
        .map(|n| n * CHECKPOINT_EVERY)
        .collect();
    if ticks > 0 && expected.last() != Some(&ticks) {
        expected.push(ticks);
    }
    expected
}

/// Require exactly the fixed schedule: every missing, extra, duplicate or
/// out-of-order checkpoint is reported with its tick. Without this a replay
/// stripped of its checkpoints would verify on the end line alone.
fn check_schedule(checkpoints: &[Checkpoint], ticks: u64) -> Result<(), ReplayError> {
    let expected = expected_checkpoint_ticks(ticks);
    let recorded: Vec<u64> = checkpoints.iter().map(|c| c.t).collect();
    if recorded == expected {
        return Ok(());
    }
    let schedule = |ticks: &[u64]| {
        if ticks.is_empty() {
            "none".to_string()
        } else {
            ticks
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        }
    };
    let mut diffs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut previous = None;
    for &t in &recorded {
        let problem = if !seen.insert(t) {
            Some("a duplicate checkpoint")
        } else if previous.is_some_and(|p| t < p) {
            Some("an out-of-order checkpoint")
        } else if !expected.contains(&t) {
            Some("an extra checkpoint outside the schedule")
        } else {
            None
        };
        if let Some(problem) = problem {
            diffs.push(Diff {
                tick: t,
                what: "checkpoint schedule".into(),
                expected: format!("only ticks {}", schedule(&expected)),
                actual: problem.into(),
            });
        }
        previous = Some(t);
    }
    for &t in &expected {
        if !seen.contains(&t) {
            diffs.push(Diff {
                tick: t,
                what: "checkpoint schedule".into(),
                expected: "a checkpoint (every 60 ticks and the final tick)".into(),
                actual: "none recorded".into(),
            });
        }
    }
    if diffs.is_empty() {
        diffs.push(Diff {
            tick: 0,
            what: "checkpoint schedule".into(),
            expected: schedule(&expected),
            actual: schedule(&recorded),
        });
    }
    Err(ReplayError::Mismatch(diffs))
}

/// Re-run a stored episode from reset and compare it with the artifact.
/// `current_commit` is only reported: verifying an old artifact on a newer
/// commit is the point of the replay, and a real gameplay change shows up as
/// a hash mismatch.
pub fn verify(
    text: &str,
    assets_root: &Path,
    current_commit: &str,
) -> Result<VerifyReport, ReplayError> {
    let replay = Replay::from_jsonl(text)?;
    let h = &replay.header;
    check_schedule(&replay.checkpoints, replay.end.ticks)?;
    check("action_version", h.action_version, ACTION_VERSION_V1)?;
    check("obs_version", h.obs_version, OBSERVATION_VERSION)?;
    check("cf02_rules", h.cf02_rules, false)?;
    check("action_repeat", h.action_repeat, 1)?;
    RewardProfile::by_id(&h.reward_id).map_err(|_| ReplayError::VersionMismatch {
        field: "reward_id",
        recorded: h.reward_id.clone(),
        current: "an id this build knows".into(),
    })?;
    let entry = scenario::lookup(&h.scenario)?;
    check(
        "scenario_fingerprint",
        h.scenario_fingerprint.clone(),
        scenario::layout_fingerprint(entry.fixture),
    )?;
    check(
        "kit_hash",
        h.kit_hash.clone(),
        hex(kit_content_hash(assets_root)?),
    )?;

    let mut config = AutoplayConfig::new(h.scenario.clone());
    config.max_ticks = h.max_ticks;
    config.reward_id = h.reward_id.clone();
    let mut env = AutoplayEnv::new(config, assets_root)?;
    let reset = env.reset(h.requested_seed)?;
    check("sim_seed", h.sim_seed.clone(), hex(reset.sim_seed))?;
    let mut diffs = Vec::new();
    if hex(reset.initial_hash) != h.initial_hash {
        diffs.push(Diff {
            tick: 0,
            what: "initial state_hash".into(),
            expected: h.initial_hash.clone(),
            actual: hex(reset.initial_hash),
        });
    }

    let mut hasher = EventHasher::new();
    let mut cursor = env.episode_events().len();
    let mut checkpoints = replay.checkpoints.iter().peekable();
    let mut ended_at = None;
    for (index, action) in replay.actions.iter().enumerate() {
        if !diffs.is_empty() {
            break;
        }
        let tick = index as u64 + 1;
        let step = match env.step(*action) {
            Ok(step) => step,
            Err(e) => {
                diffs.push(Diff {
                    tick,
                    what: "step".into(),
                    expected: "a running episode".into(),
                    actual: e.to_string(),
                });
                break;
            }
        };
        hasher.fold(&env.episode_events()[cursor..]);
        cursor = env.episode_events().len();
        while let Some(checkpoint) = checkpoints.next_if(|c| c.t == tick) {
            let state = hex(env.state_hash());
            let events = hex(hasher.value());
            if checkpoint.state_hash != state {
                diffs.push(Diff {
                    tick,
                    what: "state_hash (checkpoint)".into(),
                    expected: checkpoint.state_hash.clone(),
                    actual: state,
                });
            }
            if checkpoint.event_hash != events {
                diffs.push(Diff {
                    tick,
                    what: "event_hash (checkpoint)".into(),
                    expected: checkpoint.event_hash.clone(),
                    actual: events,
                });
            }
        }
        if let Some(outcome) = step.outcome {
            ended_at = Some((tick, outcome));
            if tick < replay.actions.len() as u64 && diffs.is_empty() {
                diffs.push(Diff {
                    tick,
                    what: "episode end".into(),
                    expected: format!("a running episode until tick {}", replay.actions.len()),
                    actual: format!("ended as {} at tick {tick}", outcome.name()),
                });
            }
            break;
        }
    }
    if diffs.is_empty() {
        match ended_at {
            Some((tick, outcome)) => {
                if outcome.name() != replay.end.outcome {
                    diffs.push(Diff {
                        tick,
                        what: "outcome".into(),
                        expected: replay.end.outcome.clone(),
                        actual: outcome.name().into(),
                    });
                }
                if tick != replay.end.ticks {
                    diffs.push(Diff {
                        tick,
                        what: "tick count".into(),
                        expected: replay.end.ticks.to_string(),
                        actual: tick.to_string(),
                    });
                }
                let bits = hex(env.episode_return().to_bits());
                if bits != replay.end.return_bits {
                    diffs.push(Diff {
                        tick,
                        what: "episode return (f64 bits)".into(),
                        expected: replay.end.return_bits.clone(),
                        actual: bits,
                    });
                }
            }
            None => diffs.push(Diff {
                tick: replay.actions.len() as u64,
                what: "episode end".into(),
                expected: format!("{} at tick {}", replay.end.outcome, replay.end.ticks),
                actual: "still running after the last recorded action".into(),
            }),
        }
        if diffs.is_empty() && checkpoints.peek().is_some() {
            diffs.push(Diff {
                tick: checkpoints.peek().map_or(0, |c| c.t),
                what: "checkpoint".into(),
                expected: "a checkpoint within the recorded ticks".into(),
                actual: "none (the checkpoint lies beyond the last tick)".into(),
            });
        }
    }
    if !diffs.is_empty() {
        return Err(ReplayError::Mismatch(diffs));
    }
    Ok(VerifyReport {
        scenario: h.scenario.clone(),
        policy: h.policy.clone(),
        ticks: replay.end.ticks,
        checkpoints: replay.checkpoints.len(),
        outcome: replay.end.outcome.clone(),
        final_state_hash: hex(env.state_hash()),
        event_hash: hex(hasher.value()),
        recorded_commit: h.commit.clone(),
        current_commit: current_commit.into(),
    })
}

// ---------------------------------------------------- autoplay-episode/2 --

/// Line 1 of an `autoplay-episode/2` artifact (AP-Q33): the `/1` header fields
/// plus the party identity. `obs_version` is 2 and `initial_hash` is the fresh,
/// **pre-entry** `PartyFixtureSim::state_hash` (AP-Q23).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeaderV2 {
    #[serde(rename = "type")]
    pub kind: String,
    pub schema: String,
    pub run_id: String,
    pub commit: String,
    pub mode: String,
    pub scenario: String,
    pub scenario_fingerprint: String,
    pub kit_hash: String,
    pub action_version: u32,
    pub obs_version: u32,
    pub reward_id: String,
    pub cf02_rules: bool,
    pub sim_seed: String,
    pub requested_seed: u64,
    pub policy: String,
    /// The projection of ObservationV2 the policy saw (`v1` for the stage-B bots).
    pub obs_projection: String,
    pub bot_settings_version: u32,
    pub action_repeat: u32,
    pub max_ticks: u64,
    pub initial_hash: String,
    /// `carl` or `donut`.
    pub seat: String,
    /// `swap_entry_tick` (donut) or `idle_entry_tick` (carl): the injected tick 1.
    pub seat_entry: String,
    pub companion_profile: String,
    /// The `UncontrolledHero` debug name of the roster instantiation.
    pub uncontrolled_hero: String,
    /// `never`, `factual` or `n/a`.
    pub kill_policy: String,
    /// `none` for the follow-and-jump bot, else the profile data hash.
    pub companion_data_hash: String,
    pub party_tuning_hash: String,
    pub donut_setup: String,
    pub assist_window_ticks: u64,
    /// EXT-1B part 2: the rewards switch (`on` or a profile id). Absent from the header while the
    /// rewards are off, so every existing artifact keeps its exact bytes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rewards: String,
}

/// A parsed or freshly recorded `autoplay-episode/2` artifact. The first action
/// line is tick 2: the injected entry tick (tick 1) is re-derived from
/// `seat_entry` on verify and is not an action line.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayV2 {
    pub header: HeaderV2,
    pub actions: Vec<ActionV1>,
    pub checkpoints: Vec<Checkpoint>,
    pub end: End,
}

/// The tick of the first action line of a `/2` artifact.
pub const V2_FIRST_ACTION_TICK: u64 = 2;

impl ReplayV2 {
    /// Serialise to JSONL (one trailing newline).
    pub fn to_jsonl(&self) -> String {
        let mut out = self.header.json();
        out.push('\n');
        write_body(
            &mut out,
            V2_FIRST_ACTION_TICK,
            &self.actions,
            &self.checkpoints,
            &self.end,
        );
        out
    }

    /// Parse a JSONL artifact. A `/1` file (or any other schema) is rejected
    /// before the rest of the header is read, naming the schema.
    pub fn from_jsonl(text: &str) -> Result<Self, ReplayError> {
        let mut lines = text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty());
        let (_, first) = lines
            .next()
            .ok_or_else(|| ReplayError::Parse(1, "the artifact is empty".into()))?;
        let value: serde_json::Value =
            serde_json::from_str(first).map_err(|e| ReplayError::Parse(1, e.to_string()))?;
        let schema = value
            .get("schema")
            .and_then(|v| v.as_str())
            .unwrap_or("<missing>");
        if schema != REPLAY_SCHEMA_V2 {
            return Err(ReplayError::UnsupportedSchema(schema.to_string()));
        }
        if value.get("type").and_then(|v| v.as_str()) != Some("header") {
            return Err(ReplayError::Parse(
                1,
                "the first line must have type \"header\"".into(),
            ));
        }
        let header: HeaderV2 =
            serde_json::from_value(value).map_err(|e| ReplayError::Parse(1, e.to_string()))?;
        let (actions, checkpoints, end) = parse_body(lines, V2_FIRST_ACTION_TICK, text)?;
        Ok(Self {
            header,
            actions,
            checkpoints,
            end,
        })
    }
}

/// Builds a [`ReplayV2`] while a `party_solo` episode runs (action repeat 1).
#[derive(Debug, Clone)]
pub struct ReplayRecorderV2 {
    header: HeaderV2,
    actions: Vec<ActionV1>,
    checkpoints: Vec<Checkpoint>,
}

impl ReplayRecorderV2 {
    pub fn new(header: HeaderV2) -> Self {
        Self {
            header,
            actions: Vec::new(),
            checkpoints: Vec::new(),
        }
    }

    /// Record the action executed as tick `tick` (2-based: tick 1 is the entry).
    pub fn push_action(&mut self, action: ActionV1) {
        self.actions.push(action);
    }

    pub fn push_checkpoint(&mut self, tick: u64, event_hash: u64, state_hash: u64) {
        self.checkpoints.push(Checkpoint {
            kind: "checkpoint".into(),
            t: tick,
            event_hash: hex(event_hash),
            state_hash: hex(state_hash),
        });
    }

    /// Close the episode: the final checkpoint (unless the last tick has one)
    /// and the end line.
    pub fn finish(
        mut self,
        outcome: &str,
        ticks: u64,
        episode_return: f64,
        event_hash: u64,
        state_hash: u64,
    ) -> ReplayV2 {
        if self.checkpoints.last().map(|c| c.t) != Some(ticks) {
            self.push_checkpoint(ticks, event_hash, state_hash);
        }
        ReplayV2 {
            header: self.header,
            actions: self.actions,
            checkpoints: self.checkpoints,
            end: End {
                kind: "end".into(),
                outcome: outcome.into(),
                ticks,
                return_bits: hex(episode_return.to_bits()),
            },
        }
    }
}

/// The `seat_entry` header value of a seat (AP-Q23).
pub fn seat_entry_label(seat: crate::party::HeroId) -> &'static str {
    match seat {
        crate::party::HeroId::Donut => "swap_entry_tick",
        crate::party::HeroId::Carl => "idle_entry_tick",
    }
}

/// `none` for the follow-and-jump bot, else the profile data hash (AP-Q24).
fn companion_data_hash_label(companion: &str) -> String {
    if companion == super::party::scenario::FOLLOW_AND_JUMP_BOT {
        "none".into()
    } else {
        hex(crate::companion::profile::PROFILE_HASH)
    }
}

/// Build the `/2` header for a fresh `party_solo` episode.
pub fn make_header_v2(
    config: &AutoplayConfig,
    reset: &ResetInfo,
    commit: &str,
    kit_hash: u64,
    policy: &str,
    episode_label: &str,
) -> Result<HeaderV2, AutoplayError> {
    use super::party::{self, scenario as pscenario};
    let super::party::AutoplayMode::PartySolo {
        seat,
        companion_profile,
    } = &config.mode
    else {
        return Err(AutoplayError::InvalidConfig(
            "a /2 header needs mode party_solo".into(),
        ));
    };
    let entry = pscenario::lookup(&config.scenario_id, companion_profile)?;
    let requested_seed = reset.requested_seed;
    Ok(HeaderV2 {
        kind: "header".into(),
        schema: REPLAY_SCHEMA_V2.into(),
        run_id: format!(
            "{}:{}:{}:{}:{}:{}",
            config.scenario_id,
            party::seat_name(*seat),
            companion_profile,
            policy,
            requested_seed,
            episode_label
        ),
        commit: commit.into(),
        mode: config.mode.name().into(),
        scenario: config.scenario_id.clone(),
        scenario_fingerprint: pscenario::layout_fingerprint(entry.fixture),
        kit_hash: hex(kit_hash),
        action_version: config.action_version,
        obs_version: config.obs_version,
        reward_id: config.reward_id.clone(),
        cf02_rules: config.cf02_rules,
        sim_seed: hex(reset.sim_seed),
        requested_seed,
        policy: policy.into(),
        obs_projection: "v1".into(),
        bot_settings_version: super::bots::BOT_SETTINGS_VERSION,
        action_repeat: config.action_repeat,
        max_ticks: config.max_ticks,
        initial_hash: hex(reset.initial_hash),
        seat: party::seat_name(*seat).into(),
        seat_entry: seat_entry_label(*seat).into(),
        companion_profile: companion_profile.clone(),
        uncontrolled_hero: entry.uncontrolled_hero.into(),
        kill_policy: pscenario::kill_policy_label(companion_profile)
            .unwrap_or("n/a")
            .into(),
        companion_data_hash: companion_data_hash_label(companion_profile),
        party_tuning_hash: hex(party::party_tuning_hash(&entry.fixture.tuning)),
        donut_setup: pscenario::donut_setup_label(&entry.fixture.donut),
        assist_window_ticks: party::metrics::ASSIST_WINDOW_TICKS,
        rewards: match &config.rewards {
            super::config::RewardsMode::Off => String::new(),
            mode => mode.name().to_owned(),
        },
    })
}

/// Re-run a stored `/2` episode from reset and compare it with the artifact.
/// The `/2` verifier rejects a `/1` file, and a mismatch of mode, seat,
/// companion id, kill policy, companion data hash, tuning hash or Donut setup
/// between header and build is an error naming the field (AP-Q33).
pub fn verify_v2(
    text: &str,
    assets_root: &Path,
    current_commit: &str,
) -> Result<VerifyReport, ReplayError> {
    use super::party::{self, PartyAutoplayEnv, scenario as pscenario};
    let replay = ReplayV2::from_jsonl(text)?;
    let h = &replay.header;
    check_schedule(&replay.checkpoints, replay.end.ticks)?;
    check("mode", h.mode.clone(), "party_solo".to_string())?;
    check("action_version", h.action_version, ACTION_VERSION_V1)?;
    check("obs_version", h.obs_version, 2)?;
    check("action_repeat", h.action_repeat, 1)?;
    check("obs_projection", h.obs_projection.clone(), "v1".to_string())?;
    check(
        "assist_window_ticks",
        h.assist_window_ticks,
        party::metrics::ASSIST_WINDOW_TICKS,
    )?;
    party::reward::PartyRewardProfile::by_id(&h.reward_id).map_err(|_| {
        ReplayError::VersionMismatch {
            field: "reward_id",
            recorded: h.reward_id.clone(),
            current: "a party reward id this build knows".into(),
        }
    })?;
    let seat = party::parse_seat(&h.seat).ok_or_else(|| ReplayError::VersionMismatch {
        field: "seat",
        recorded: h.seat.clone(),
        current: "carl or donut".into(),
    })?;
    check(
        "seat_entry",
        h.seat_entry.clone(),
        seat_entry_label(seat).to_string(),
    )?;
    let entry = pscenario::lookup(&h.scenario, &h.companion_profile)?;
    check(
        "scenario_fingerprint",
        h.scenario_fingerprint.clone(),
        pscenario::layout_fingerprint(entry.fixture),
    )?;
    check(
        "kit_hash",
        h.kit_hash.clone(),
        hex(kit_content_hash(assets_root)?),
    )?;
    check(
        "uncontrolled_hero",
        h.uncontrolled_hero.clone(),
        entry.uncontrolled_hero.to_string(),
    )?;
    check(
        "kill_policy",
        h.kill_policy.clone(),
        pscenario::kill_policy_label(&h.companion_profile)
            .unwrap_or("n/a")
            .to_string(),
    )?;
    check(
        "companion_data_hash",
        h.companion_data_hash.clone(),
        companion_data_hash_label(&h.companion_profile),
    )?;
    check(
        "party_tuning_hash",
        h.party_tuning_hash.clone(),
        hex(party::party_tuning_hash(&entry.fixture.tuning)),
    )?;
    check(
        "donut_setup",
        h.donut_setup.clone(),
        pscenario::donut_setup_label(&entry.fixture.donut),
    )?;

    let mut config =
        AutoplayConfig::party_solo(h.scenario.clone(), seat, h.companion_profile.clone());
    config.max_ticks = h.max_ticks;
    config.reward_id = h.reward_id.clone();
    config.cf02_rules = h.cf02_rules;
    if !h.rewards.is_empty() {
        config.rewards = super::config::RewardsMode::parse(&h.rewards)?;
    }
    let mut env = PartyAutoplayEnv::new(config, assets_root)?;
    let reset = env.reset(h.requested_seed)?;
    check("sim_seed", h.sim_seed.clone(), hex(reset.sim_seed))?;
    let mut diffs = Vec::new();
    if hex(reset.initial_hash) != h.initial_hash {
        diffs.push(Diff {
            tick: 0,
            what: "initial state_hash (pre-entry)".into(),
            expected: h.initial_hash.clone(),
            actual: hex(reset.initial_hash),
        });
    }
    let mut hasher = EventHasher::new();
    let mut cursor = env.episode_events().len();
    let mut checkpoints = replay.checkpoints.iter().peekable();
    let mut ended_at = None;
    let last_tick = replay.actions.len() as u64 + V2_FIRST_ACTION_TICK - 1;
    for (index, action) in replay.actions.iter().enumerate() {
        if !diffs.is_empty() {
            break;
        }
        let tick = index as u64 + V2_FIRST_ACTION_TICK;
        let step = match env.step(*action) {
            Ok(step) => step,
            Err(e) => {
                diffs.push(Diff {
                    tick,
                    what: "step".into(),
                    expected: "a running episode".into(),
                    actual: e.to_string(),
                });
                break;
            }
        };
        hasher.fold(&env.episode_events()[cursor..]);
        cursor = env.episode_events().len();
        while let Some(checkpoint) = checkpoints.next_if(|c| c.t == tick) {
            let state = hex(env.state_hash());
            let events = hex(hasher.value());
            if checkpoint.state_hash != state {
                diffs.push(Diff {
                    tick,
                    what: "state_hash (checkpoint)".into(),
                    expected: checkpoint.state_hash.clone(),
                    actual: state,
                });
            }
            if checkpoint.event_hash != events {
                diffs.push(Diff {
                    tick,
                    what: "event_hash (checkpoint)".into(),
                    expected: checkpoint.event_hash.clone(),
                    actual: events,
                });
            }
        }
        if let Some(outcome) = step.outcome {
            ended_at = Some((tick, outcome));
            if tick < last_tick && diffs.is_empty() {
                diffs.push(Diff {
                    tick,
                    what: "episode end".into(),
                    expected: format!("a running episode until tick {last_tick}"),
                    actual: format!("ended as {} at tick {tick}", outcome.name()),
                });
            }
            break;
        }
    }
    if diffs.is_empty() {
        match ended_at {
            Some((tick, outcome)) => {
                if outcome.name() != replay.end.outcome {
                    diffs.push(Diff {
                        tick,
                        what: "outcome".into(),
                        expected: replay.end.outcome.clone(),
                        actual: outcome.name().into(),
                    });
                }
                if tick != replay.end.ticks {
                    diffs.push(Diff {
                        tick,
                        what: "tick count".into(),
                        expected: replay.end.ticks.to_string(),
                        actual: tick.to_string(),
                    });
                }
                let bits = hex(env.episode_return().to_bits());
                if bits != replay.end.return_bits {
                    diffs.push(Diff {
                        tick,
                        what: "episode return (f64 bits)".into(),
                        expected: replay.end.return_bits.clone(),
                        actual: bits,
                    });
                }
            }
            None => diffs.push(Diff {
                tick: last_tick,
                what: "episode end".into(),
                expected: format!("{} at tick {}", replay.end.outcome, replay.end.ticks),
                actual: "still running after the last recorded action".into(),
            }),
        }
        if diffs.is_empty() && checkpoints.peek().is_some() {
            diffs.push(Diff {
                tick: checkpoints.peek().map_or(0, |c| c.t),
                what: "checkpoint".into(),
                expected: "a checkpoint within the recorded ticks".into(),
                actual: "none (the checkpoint lies beyond the last tick)".into(),
            });
        }
    }
    if !diffs.is_empty() {
        return Err(ReplayError::Mismatch(diffs));
    }
    Ok(VerifyReport {
        scenario: h.scenario.clone(),
        policy: h.policy.clone(),
        ticks: replay.end.ticks,
        checkpoints: replay.checkpoints.len(),
        outcome: replay.end.outcome.clone(),
        final_state_hash: hex(env.state_hash()),
        event_hash: hex(hasher.value()),
        recorded_commit: h.commit.clone(),
        current_commit: current_commit.into(),
    })
}

// ------------------------------------------------------- the replay viewer --

/// A party fixture that plays a `/2` artifact in the game's own party path, for
/// the evidence GIFs (EXT-Q42; `floor01_scene --autoplay-replay FILE`). It is
/// presentation plumbing only: the recorded slot-0 actions become fixture holds
/// (tick 1 is the injected entry, a swap press for the Donut seat) and the
/// roster's companion tuning and Donut setup are kept, so the scene's own
/// construction (`PartyFixtureSim::new`) reproduces the `cf02_rules = false`
/// episode hash for hash. An artifact recorded under `cf02_rules = true` is
/// refused: the window's combat builder has no `with_cf02()` path for a party
/// fixture, and a name prefix would give only part of that state. Nothing here is
/// read by the simulation of an evaluation.
///
/// The fixture is leaked (a viewer process builds exactly one).
pub fn viewer_fixture(
    replay: &ReplayV2,
) -> Result<&'static crate::party_scene::PartyFixture, ReplayError> {
    use super::party::scenario as pscenario;
    use crate::boss_scene::Pilot;
    use crate::input::RawInput;
    use crate::party_scene::{PartyFixture, SlotHold, base};
    let h = &replay.header;
    if h.cf02_rules {
        return Err(ReplayError::VersionMismatch {
            field: "cf02_rules",
            recorded: "true".into(),
            current: "false (the viewer renders the pinned cf02_rules = false construction only)"
                .into(),
        });
    }
    if !h.rewards.is_empty() {
        return Err(ReplayError::VersionMismatch {
            field: "rewards",
            recorded: h.rewards.clone(),
            current: "off (the viewer renders the rewards-off construction only)".into(),
        });
    }
    let entry = pscenario::lookup(&h.scenario, &h.companion_profile)?;
    let seat = super::party::parse_seat(&h.seat).ok_or_else(|| ReplayError::VersionMismatch {
        field: "seat",
        recorded: h.seat.clone(),
        current: "carl or donut".into(),
    })?;
    let mut holds: Vec<SlotHold> = Vec::new();
    if seat == crate::party::HeroId::Donut {
        holds.push(SlotHold {
            from: 1,
            to: 2,
            slot: 0,
            input: RawInput {
                swap: true,
                ..RawInput::NONE
            },
        });
    }
    // The env strips the reserved swap index, so a policy action never swaps.
    let raw = |a: &ActionV1| RawInput {
        swap: false,
        ..a.to_raw_input()
    };
    let mut run_start = 0;
    for index in 1..=replay.actions.len() {
        let same = replay
            .actions
            .get(index)
            .is_some_and(|a| a == &replay.actions[run_start]);
        if same {
            continue;
        }
        let input = raw(&replay.actions[run_start]);
        if input != RawInput::NONE {
            holds.push(SlotHold {
                from: run_start as u64 + V2_FIRST_ACTION_TICK,
                to: index as u64 + V2_FIRST_ACTION_TICK,
                slot: 0,
                input,
            });
        }
        run_start = index;
    }
    let holds: &'static [SlotHold] = Box::leak(holds.into_boxed_slice());
    let name: &'static str = Box::leak(
        format!(
            "autoplay_replay_{}_{}_{}",
            h.scenario, h.seat, h.companion_profile
        )
        .into_boxed_str(),
    );
    let fixture = base(
        name,
        "autoplay replay viewer",
        entry.fixture.base.seed,
        entry.fixture.base.enemies,
        replay.end.ticks,
    );
    Ok(Box::leak(Box::new(PartyFixture {
        base: Box::leak(Box::new(fixture)),
        two_player: false,
        tuning: entry.fixture.tuning,
        script: holds,
        pilot: Pilot::None,
        donut: entry.fixture.donut,
    })))
}
