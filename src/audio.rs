//! Audio cue domain for Floor 01 (AUDIO-01, ADR-0008).
//!
//! Pure, headless data and rules: no Bevy audio types, no device, no clock of
//! its own. Gameplay events become IP-neutral [`CueId`]s, music and ambience
//! state changes become [`AudioCommand`]s, and [`CueBank`] maps both to files
//! through data (`assets/audio/floor01/cue_map.json` plus the pack's
//! `audio_events.json` and `asset_manifest.json`). The Bevy adapter
//! (`audio_adapter`) plays what this module resolves.
//!
//! Presentation only: nothing here feeds back into the simulation. The variant
//! picker uses [`PresentationRng`], never the gameplay RNG, and none of it is
//! hashed or replayed.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use serde::Deserialize;

use crate::bomb_lobber::YardAct;
use crate::boss::{BossMove, GateState, SupportState};
use crate::cf02::Cf02Tuning;
use crate::combat::{CombatEvent, ForceTier, MoveId, PropPhase};
use crate::dozer::DozerEvent;
use crate::llama_rush::RushEnd;
use crate::pile_boss::{PILE_BOSS_SOURCE_ID, PileEvent};
use crate::swarmer::SwarmAct;
use crate::trog::TrogAct;
use crate::tuskling::TuskAct;

/// Directory of the Floor 01 pack, relative to the repository root.
pub const PACK_DIR: &str = "assets/audio/floor01";

// ------------------------------------------------------------------- cue ids --

/// A one-shot sound the game can ask for. IP-neutral on purpose (ADR-0004):
/// the fan-layer event ids live only in `cue_map.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CueId {
    /// The player's melee move started, hit or miss. The greybox moves (jab,
    /// haymaker, push kick) all use the kick whoosh until punch audio exists.
    PlayerKickSwing,
    /// A strike was verified as a hit (a `CombatEvent::Hit`), never a swing.
    PlayerKickHitConfirmed,
    /// An enemy took damage (nonverbal placeholder in the current pack).
    EnemyHitReaction,
    /// An enemy body hit another enemy or a prop hard enough to count.
    EnemyBodyCollision,
    /// A destructible wall broke.
    WallBreak,
    /// A heavy prop (for example gym weights) crashed.
    HeavyPropCrash,
    /// A warning siren: a boss or enemy tell, the dozer's rumble and charge, a
    /// prop's pressure tell (AUDIO-02 hooks all of them).
    Warning,
    /// AUDIO-03: the room-clear panel's card offer appearing (the pack's
    /// owner-supplied pickup chirp). A presentation-layer cue
    /// ([`cues_from_card_offer`]); no combat event emits it.
    UiPickup,
    // CF02-AUDIO (COMBAT-FUN-02 Q24): the cf02 cue overlay. These five ids are
    // only ever emitted by [`cues_from_combat_event_cf02`] (so only under
    // `cf02_rules`) and are not in [`CueId::ALL`], whose global map is unchanged.
    /// A verified jab or haymaker hit (the punch no longer reuses the kick).
    PlayerPunchHitConfirmed,
    /// A verified stomp or dive-stomp hit.
    PlayerStomp,
    /// A kicked flier slammed into a solid.
    EnemyWallSlam,
    /// A dynamite charge detonated.
    BlastDetonation,
    /// An enemy defeated with heavy or catastrophic force.
    EnemyDefeatHeavy,
}

impl CueId {
    pub const ALL: [CueId; 8] = [
        CueId::PlayerKickSwing,
        CueId::PlayerKickHitConfirmed,
        CueId::EnemyHitReaction,
        CueId::EnemyBodyCollision,
        CueId::WallBreak,
        CueId::HeavyPropCrash,
        CueId::Warning,
        CueId::UiPickup,
    ];

    /// The five cf02 overlay cues (key in `cf02/cue_map_cf02.json`).
    pub const CF02: [CueId; 5] = [
        CueId::PlayerPunchHitConfirmed,
        CueId::PlayerStomp,
        CueId::EnemyWallSlam,
        CueId::BlastDetonation,
        CueId::EnemyDefeatHeavy,
    ];

    /// Whether this cue belongs to the cf02 overlay (not the global map).
    pub fn is_cf02(self) -> bool {
        Self::CF02.contains(&self)
    }

    /// Key used in `cue_map.json` (or `cf02/cue_map_cf02.json` for [`Self::CF02`]).
    pub fn name(self) -> &'static str {
        match self {
            Self::PlayerKickSwing => "PlayerKickSwing",
            Self::PlayerKickHitConfirmed => "PlayerKickHitConfirmed",
            Self::EnemyHitReaction => "EnemyHitReaction",
            Self::EnemyBodyCollision => "EnemyBodyCollision",
            Self::WallBreak => "WallBreak",
            Self::HeavyPropCrash => "HeavyPropCrash",
            Self::Warning => "Warning",
            Self::UiPickup => "UiPickup",
            Self::PlayerPunchHitConfirmed => "PlayerPunchHitConfirmed",
            Self::PlayerStomp => "PlayerStomp",
            Self::EnemyWallSlam => "EnemyWallSlam",
            Self::BlastDetonation => "BlastDetonation",
            Self::EnemyDefeatHeavy => "EnemyDefeatHeavy",
        }
    }

    /// Loud contact transients. At most [`Mixer::max_major_contacts`] may
    /// overlap, so a pile-up never turns into a wall of noise. The warning siren
    /// is not one: it has its own one-voice limiter ([`CueLimiter`], AUD2-AD6).
    pub fn is_major_contact(self) -> bool {
        matches!(
            self,
            Self::PlayerKickHitConfirmed
                | Self::EnemyBodyCollision
                | Self::WallBreak
                | Self::HeavyPropCrash
                | Self::PlayerPunchHitConfirmed
                | Self::PlayerStomp
                | Self::EnemyWallSlam
                | Self::BlastDetonation
                | Self::EnemyDefeatHeavy
        )
    }

    /// Cues that briefly duck the music bus.
    pub fn ducks_music(self) -> bool {
        matches!(
            self,
            Self::PlayerKickHitConfirmed | Self::PlayerPunchHitConfirmed | Self::PlayerStomp
        )
    }
}

/// Looping music state. Each maps to one looped track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MusicState {
    /// Floor scene start (intro, tension).
    Tension,
    /// A fight is running (the combat fixtures).
    Combat,
    /// A pursuit (AUDIO-02: the first chase and the dozer room).
    Chase,
    /// The heavy track (AUDIO-02: the boss rooms and the gym-like rooms).
    Gym,
}

impl MusicState {
    pub const ALL: [MusicState; 4] = [Self::Tension, Self::Combat, Self::Chase, Self::Gym];

    pub fn name(self) -> &'static str {
        match self {
            Self::Tension => "Tension",
            Self::Combat => "Combat",
            Self::Chase => "Chase",
            Self::Gym => "Gym",
        }
    }
}

/// Looping ambience bed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AmbienceState {
    Ventilation,
    /// The fluorescent hum bed (AUDIO-02: the gym-like rooms).
    Gym,
}

impl AmbienceState {
    pub const ALL: [AmbienceState; 2] = [Self::Ventilation, Self::Gym];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ventilation => "Ventilation",
            Self::Gym => "Gym",
        }
    }
}

/// What the adapter is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCommand {
    Cue(CueId),
    Music(MusicState),
    Ambience(AmbienceState),
    /// AUDIO-02: stop the music loop (a quiet room has none).
    StopMusic,
    /// AUDIO-02: stop the ambience loop (the chase has no bed).
    StopAmbience,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bus {
    Music,
    Ambience,
    Sfx,
}

/// Sound-family bank for the hit-confirm impacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StyleBank {
    Arcade,
    Cinematic,
    Hybrid,
}

impl StyleBank {
    pub fn name(self) -> &'static str {
        match self {
            Self::Arcade => "arcade",
            Self::Cinematic => "cinematic",
            Self::Hybrid => "hybrid",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "arcade" => Some(Self::Arcade),
            "cinematic" => Some(Self::Cinematic),
            "hybrid" => Some(Self::Hybrid),
            _ => None,
        }
    }

    /// The next bank in the A/B/C order, for the debug key.
    pub fn next(self) -> Self {
        match self {
            Self::Arcade => Self::Cinematic,
            Self::Cinematic => Self::Hybrid,
            Self::Hybrid => Self::Arcade,
        }
    }
}

// ------------------------------------------------- gameplay event -> cues --

/// Cues for one combat event. Misses count: `MoveStarted` fires on every swing.
/// Only `Hit`, which `resolve_strike` emits for a verified overlap, produces the
/// hit-confirm and the enemy reaction.
pub fn cues_from_combat_event(event: &CombatEvent) -> Vec<CueId> {
    match event {
        CombatEvent::MoveStarted { .. } => vec![CueId::PlayerKickSwing],
        CombatEvent::Hit { .. } => vec![CueId::PlayerKickHitConfirmed, CueId::EnemyHitReaction],
        // DEMO-01: existing cues only, so the shore, the block and the
        // goblin-on-goblin contact are not silent.
        CombatEvent::GoblinContact { .. } => vec![CueId::EnemyBodyCollision],
        CombatEvent::ShoreBroken { .. } => vec![CueId::WallBreak],
        CombatEvent::ShoreLanded { .. } => vec![CueId::HeavyPropCrash],
        // HUD-DEBT-03: the boss arena reuses the same cues (the siren for a
        // tell, the wall break for the crash, the heavy prop for a rack).
        CombatEvent::BossTell { .. } => vec![CueId::Warning],
        CombatEvent::BossCrash { .. } => vec![CueId::WallBreak],
        CombatEvent::RackLanded { .. } => vec![CueId::HeavyPropCrash],
        CombatEvent::BossHurt { .. } => vec![CueId::EnemyHitReaction],
        // AUDIO-02 (AUD2-AD3): the pound is a heavy slam, the other strikes are
        // already announced by their tell and the crash.
        CombatEvent::BossStrike { mv, .. } => match mv {
            BossMove::Pound | BossMove::SecondPound => vec![CueId::HeavyPropCrash],
            BossMove::Charge | BossMove::PhaseRoar => Vec::new(),
        },
        // AUDIO-02 (AUD2-AD3): the body-contact family on the existing events.
        // The cf02 overlay gives the wall slam its own cue; the global map (the
        // boss rooms, `--demo`) reuses the body collision.
        CombatEvent::BodyContact { .. }
        | CombatEvent::WallSlam { .. }
        | CombatEvent::RamBonk { .. } => vec![CueId::EnemyBodyCollision],
        // AUDIO-02: an enemy hurt by an acid patch reacts (only acid emits this event).
        CombatEvent::EnvironmentHurt { .. } => vec![CueId::EnemyHitReaction],
        // AUDIO-02: the pile boss's and the Tuskling's strike events fire at the
        // start of the attack, hit or miss, so they stay silent; a landed blow is
        // the `HeroHurt` they source (the low 16 bits of `source` name the
        // attacker, as the Rot sticker's does).
        CombatEvent::HeroHurt { source, .. }
            if matches!(
                source & 0xffff,
                PILE_BOSS_SOURCE_ID | crate::tuskling::TUSK_SOURCE_ID
            ) =>
        {
            vec![CueId::EnemyBodyCollision]
        }
        // AUDIO-02: the Rot sticker's provoke is a tell.
        CombatEvent::RotProvoked { .. } => vec![CueId::Warning],
        // AUDIO-03 (cue reuse, no new sound): the BOS-C arena's drop gate. Its warning state
        // (the panel shaking before it falls) is the siren, the gate meeting the floor and
        // its swept hit on the rolling Ball are the heavy crash, and the outer support giving
        // way is the wall break. The support's damaged state (a creak in the design) stays
        // silent (AUD3-Q1), and so do the gate's other states and the lever trigger.
        CombatEvent::GateState { state, .. } => match *state {
            GATE_WARNING => vec![CueId::Warning],
            GATE_DOWN => vec![CueId::HeavyPropCrash],
            _ => Vec::new(),
        },
        CombatEvent::GateHit { .. } => vec![CueId::HeavyPropCrash],
        CombatEvent::SupportState { state, .. } if *state == SUPPORT_BROKEN => {
            vec![CueId::WallBreak]
        }
        CombatEvent::Dozer { event, .. } => cues_from_dozer_event(event),
        CombatEvent::PileBoss { event, .. } => match event {
            PileEvent::Tell { .. } => vec![CueId::Warning],
            PileEvent::Jammed { .. } => vec![CueId::HeavyPropCrash],
            _ => Vec::new(),
        },
        CombatEvent::Trog { act, .. } => match act {
            TrogAct::Tell { .. } => vec![CueId::Warning],
            TrogAct::Strike => vec![CueId::EnemyBodyCollision],
            TrogAct::BenchSmash { .. } => vec![CueId::HeavyPropCrash],
            _ => Vec::new(),
        },
        // ENEMY-1 (cue reuse, no new sound; placeholders until AUDIO-03, ENEMY-Q21): a tell is the siren (the
        // guard's armored shove included), a bite or a shove on a hero the body collision, a non lethal hit on
        // the guard or the clutch the hit reaction, the guard's wall impact the wall slam. The clutch's break
        // and the guard's defeat play through the `EnemyDefeated` path (`WallBreak` for the clutch is the
        // placeholder of ENEMY-Q21, kept by the room table row).
        CombatEvent::Swarm { act, .. } => match act {
            SwarmAct::Tell { .. } => vec![CueId::Warning],
            SwarmAct::Strike => vec![CueId::EnemyBodyCollision],
            SwarmAct::Hit { .. } => vec![CueId::EnemyHitReaction],
            SwarmAct::GuardWallImpact { .. } => vec![CueId::EnemyWallSlam],
            _ => Vec::new(),
        },
        // ENEMY-2 (cue reuse, no new sound; placeholders until AUDIO-03, ENEMY-Q21): the Bard's and the Chopper's tell is
        // the siren, a ram on a hero the body collision, a hit the hit reaction, the Chopper's crash the heavy prop
        // crash, the Bard's wall impact the wall slam. The bomb's burst is the `Blast` event's cue; the Chopper's
        // defeat and the stack it breaks play through the `EnemyDefeated` and prop paths.
        CombatEvent::Yard { act, .. } => match act {
            YardAct::Tell { .. } => vec![CueId::Warning],
            YardAct::RamHit { .. } => vec![CueId::EnemyBodyCollision],
            YardAct::Hit { .. } => vec![CueId::EnemyHitReaction],
            YardAct::BardWallImpact { .. } => vec![CueId::EnemyWallSlam],
            YardAct::Crash { .. } => vec![CueId::HeavyPropCrash],
            _ => Vec::new(),
        },
        CombatEvent::Tuskling { act, .. } => match act {
            TuskAct::TellStart => vec![CueId::Warning],
            TuskAct::KickContact { .. } => vec![CueId::EnemyBodyCollision],
            _ => Vec::new(),
        },
        // BOIL-E (cue reuse, no new sound): a struck prop clanks, a prop's tell
        // (the valve's pressure, the brace letting go, the drum's fuse) is the
        // siren, the pipe's rupture the wall break, the landing the heavy crash.
        // The drum's blast already plays `BlastDetonation` through its `Blast`.
        CombatEvent::PropHit { .. } => vec![CueId::EnemyBodyCollision],
        CombatEvent::PropPhase { phase, .. } => match phase {
            PropPhase::Warning | PropPhase::Released => vec![CueId::Warning],
            // CORRAL-D (cue reuse): the partition breaking is the wall break.
            PropPhase::Venting | PropPhase::Broken => vec![CueId::WallBreak],
            PropPhase::Landed => vec![CueId::HeavyPropCrash],
            PropPhase::Spent | PropPhase::Falling | PropPhase::Detonated => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The wide-arena codes the gate and support hooks read (the sim's own enums).
const GATE_WARNING: u8 = GateState::Warning.code();
const GATE_DOWN: u8 = GateState::Down.code();
const SUPPORT_BROKEN: u8 = SupportState::Broken.code();

/// AUDIO-03: the cue of the card offer appearing on the room-clear panel (a
/// presentation event, not a combat event). The choice has no cue: the room
/// relaunches on confirm, so a cue queued then would never be heard (AUD3-Q4).
/// Moving the focus is silent too (no file fits).
pub fn cues_from_card_offer() -> Vec<CueId> {
    vec![CueId::UiPickup]
}

/// AUDIO-02 (AUD2-AD3): the Murder Dozer. The rumble at the rear gate and the
/// charge tell are the siren; the wheel meeting a hero is a body collision; the
/// front hitting the barricade or a stop frame landing on it is the heavy crash;
/// the front reaching timber is the wall break. The chase itself is carried by
/// the room's music, not by a cue.
fn cues_from_dozer_event(event: &DozerEvent) -> Vec<CueId> {
    match event {
        DozerEvent::Rumble { .. } | DozerEvent::ChargeTell => vec![CueId::Warning],
        DozerEvent::WheelHit { .. } => vec![CueId::EnemyBodyCollision],
        DozerEvent::BarrierImpact | DozerEvent::Stunned { .. } => vec![CueId::HeavyPropCrash],
        DozerEvent::TimberSmashed { .. } => vec![CueId::WallBreak],
        _ => Vec::new(),
    }
}

/// CF02-AUDIO (COMBAT-FUN-02 Q24, Q27, Q36): the cue overlay. With
/// `cf02_rules` and both overlay switches on, each Q24 cause has its own cue:
/// a punch no longer reuses the kick, a stomp, a wall slam, a blast and a
/// heavy defeat each get one, a body contact or a bowled body reuses
/// `EnemyBodyCollision`, and the llama tell plays the existing `Warning` on its
/// first tick (Q27). The air kick, follow-through and push kick keep the kick
/// cues; the block landing keeps `HeavyPropCrash` (already hooked to
/// `ShoreLanded`). With the overlay off (every run except `--cf02`) this is
/// exactly [`cues_from_combat_event`], so `--demo` sounds like DEMO-01.
///
/// Presentation only: the cues are never read back, hashed or replayed, and
/// no cue changes a simulation outcome.
pub fn cues_from_combat_event_cf02(event: &CombatEvent, tuning: &Cf02Tuning) -> Vec<CueId> {
    if !(tuning.on(tuning.q24_cue_overlay) && tuning.on(tuning.q36_cue_overlay)) {
        return cues_from_combat_event(event);
    }
    match event {
        CombatEvent::Hit { move_id, .. } => match move_id {
            MoveId::Jab | MoveId::Haymaker => {
                vec![CueId::PlayerPunchHitConfirmed, CueId::EnemyHitReaction]
            }
            MoveId::Stomp | MoveId::DiveStomp => vec![CueId::PlayerStomp, CueId::EnemyHitReaction],
            _ => cues_from_combat_event(event),
        },
        CombatEvent::BodyContact { .. } => vec![CueId::EnemyBodyCollision],
        // ENG-G-Q13: the pot meeting a wall is a wall slam to the ear.
        CombatEvent::RamBonk { .. } => vec![CueId::EnemyWallSlam],
        CombatEvent::WallSlam { .. } => vec![CueId::EnemyWallSlam],
        CombatEvent::Blast { .. } => vec![CueId::BlastDetonation],
        CombatEvent::LlamaTell { .. } => vec![CueId::Warning],
        // CORRAL-E (cue reuse, no new sound): the rush brace warns like the spit
        // tell, a rush stopped by a solid or the partition is a wall slam and a
        // rush that meets a hero a body collision. The commit and a miss stay
        // silent (the brace already warned).
        CombatEvent::LlamaRushTell { .. } => vec![CueId::Warning],
        CombatEvent::LlamaRushEnd { end, .. } => match end {
            RushEnd::Blocked | RushEnd::Partition => vec![CueId::EnemyWallSlam],
            RushEnd::Contact(_) => vec![CueId::EnemyBodyCollision],
            RushEnd::Miss => Vec::new(),
        },
        // ENEMY-1 (ENEMY-Q21): the Brood Guardian's defeat is the heavy defeat whatever the force, and the egg
        // clutch's break is the wall break (placeholders until AUDIO-03).
        CombatEvent::EnemyDefeated { target, .. }
            if (crate::swarmer::GUARD_ID_BASE..crate::swarmer::CLUTCH_ID_BASE).contains(target) =>
        {
            vec![CueId::EnemyDefeatHeavy]
        }
        CombatEvent::EnemyDefeated { target, .. }
            if (crate::swarmer::CLUTCH_ID_BASE..crate::swarmer::ID_BLOCK_END).contains(target) =>
        {
            vec![CueId::WallBreak]
        }
        // ENEMY-2: the Chopper's wreck is the heavy defeat whatever the force.
        CombatEvent::EnemyDefeated { target, .. }
            if (crate::bomb_lobber::CHOPPER_ID_BASE..crate::bomb_lobber::ID_BLOCK_END)
                .contains(target) =>
        {
            vec![CueId::EnemyDefeatHeavy]
        }
        CombatEvent::EnemyDefeated { force, .. } if *force >= ForceTier::Heavy => {
            vec![CueId::EnemyDefeatHeavy]
        }
        _ => cues_from_combat_event(event),
    }
}

/// What touched what in a physical contact (a future physics hook).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    EnemyEnemy,
    EnemyProp,
    /// A heavy prop landing or crashing (gym weights).
    HeavyProp,
}

/// A physical contact with its strength (any consistent unit; the threshold is
/// [`MAJOR_CONTACT_MIN_IMPULSE`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactEvent {
    pub kind: ContactKind,
    pub impulse: f32,
}

/// Contacts weaker than this make no sound.
pub const MAJOR_CONTACT_MIN_IMPULSE: f32 = 1.0;

/// Cues for one contact. The greybox has no enemy/prop physics yet, so nothing
/// emits [`ContactEvent`]s at runtime; the contract is fixed here and tested.
pub fn cues_from_contact(contact: &ContactEvent) -> Vec<CueId> {
    if contact.impulse.is_nan() || contact.impulse < MAJOR_CONTACT_MIN_IMPULSE {
        return Vec::new();
    }
    match contact.kind {
        ContactKind::EnemyEnemy | ContactKind::EnemyProp => vec![CueId::EnemyBodyCollision],
        ContactKind::HeavyProp => vec![CueId::HeavyPropCrash],
    }
}

/// Cues for `count` destructible blocks broken in one tick: one crash, however
/// many blocks fell at once.
pub fn cues_from_wall_break(count: u32) -> Vec<CueId> {
    if count == 0 {
        Vec::new()
    } else {
        vec![CueId::WallBreak]
    }
}

/// Music for a scene: the fight track when the scene has a combat fixture, the
/// tension track otherwise.
pub fn scene_music(has_combat: bool) -> MusicState {
    if has_combat {
        MusicState::Combat
    } else {
        MusicState::Tension
    }
}

/// Ambience for the corridor scene (the vent bed under everything).
pub fn scene_ambience() -> AmbienceState {
    AmbienceState::Ventilation
}

// ------------------------------------------------------ per-room audio --

/// Pack-relative file of the per-room music and ambience table (AUDIO-02).
pub const ROOM_AUDIO_FILE: &str = "room_audio.json";

impl MusicState {
    /// The state named `name` in `room_audio.json`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

impl AmbienceState {
    /// The state named `name` in `room_audio.json`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// What one room plays: a music loop and an ambience bed, either of which may be
/// absent (a quiet room has no music, the chase has no bed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomAudio {
    pub music: Option<MusicState>,
    pub ambience: Option<AmbienceState>,
}

impl RoomAudio {
    /// The commands that start this room's audio from nothing: the scene's
    /// initial queue.
    pub fn commands(self) -> Vec<AudioCommand> {
        vec![
            self.music
                .map_or(AudioCommand::StopMusic, AudioCommand::Music),
            self.ambience
                .map_or(AudioCommand::StopAmbience, AudioCommand::Ambience),
        ]
    }

    /// The commands of a room transition: only what changes. A loop that stays
    /// the same keeps playing (no restart), one that changes cuts to the new
    /// loop, one that ends stops.
    pub fn transition(self, next: RoomAudio) -> Vec<AudioCommand> {
        let mut out = Vec::new();
        if self.music != next.music {
            out.push(
                next.music
                    .map_or(AudioCommand::StopMusic, AudioCommand::Music),
            );
        }
        if self.ambience != next.ambience {
            out.push(
                next.ambience
                    .map_or(AudioCommand::StopAmbience, AudioCommand::Ambience),
            );
        }
        out
    }
}

#[derive(Debug, Deserialize)]
struct RoomAudioEntry {
    music: Option<String>,
    ambience: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RoomAudioFile {
    rooms: std::collections::BTreeMap<String, RoomAudioEntry>,
}

/// The per-room music and ambience table (`room_audio.json`, data only): room
/// id (the `f01_late` manifest id) to [`RoomAudio`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomAudioTable {
    rooms: std::collections::BTreeMap<String, RoomAudio>,
}

impl RoomAudioTable {
    pub fn load(pack_dir: &Path) -> Result<Self, BankError> {
        let text = std::fs::read_to_string(pack_dir.join(ROOM_AUDIO_FILE))
            .map_err(|e| BankError::Io(format!("cannot read {ROOM_AUDIO_FILE}: {e}")))?;
        Self::from_json(&text)
    }

    pub fn from_json(text: &str) -> Result<Self, BankError> {
        let file: RoomAudioFile =
            serde_json::from_str(text).map_err(|e| BankError::Parse(e.to_string()))?;
        let mut rooms = std::collections::BTreeMap::new();
        for (id, entry) in file.rooms {
            let music = match entry.music {
                None => None,
                Some(name) => Some(MusicState::parse(&name).ok_or_else(|| {
                    BankError::Parse(format!("room {id}: unknown music state {name:?}"))
                })?),
            };
            let ambience = match entry.ambience {
                None => None,
                Some(name) => Some(AmbienceState::parse(&name).ok_or_else(|| {
                    BankError::Parse(format!("room {id}: unknown ambience state {name:?}"))
                })?),
            };
            rooms.insert(id, RoomAudio { music, ambience });
        }
        Ok(Self { rooms })
    }

    pub fn room(&self, id: &str) -> Option<RoomAudio> {
        self.rooms.get(id).copied()
    }

    pub fn room_ids(&self) -> impl Iterator<Item = &str> {
        self.rooms.keys().map(String::as_str)
    }
}

/// The scene's initial audio commands: the room's table row when the room has
/// one, else the legacy fixture-or-tension music with the vent bed.
pub fn room_initial_commands(
    table: Option<&RoomAudioTable>,
    room: Option<&str>,
    has_combat: bool,
) -> Vec<AudioCommand> {
    match room.and_then(|id| table?.room(id)) {
        Some(audio) => audio.commands(),
        None => vec![
            AudioCommand::Music(scene_music(has_combat)),
            AudioCommand::Ambience(scene_ambience()),
        ],
    }
}

// -------------------------------------------------------------- settings --

/// Runtime settings, from defaults, then environment, then flags.
///
/// Environment: `FLOORBREAK_AUDIO` (`off`/`0`/`false`/`mute` disables),
/// `FLOORBREAK_AUDIO_STYLE` (`arcade`/`cinematic`/`hybrid`),
/// `FLOORBREAK_VOLUME_{MASTER,MUSIC,AMBIENCE,SFX}` (linear, 0 to 2) and
/// `FLOORBREAK_AUDIO_SEED`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSettings {
    pub enabled: bool,
    pub style: StyleBank,
    pub master: f32,
    pub music: f32,
    pub ambience: f32,
    pub sfx: f32,
    /// Seed of the presentation-only variant RNG.
    pub seed: u64,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            style: StyleBank::Hybrid,
            master: 1.0,
            music: 0.8,
            ambience: 0.5,
            sfx: 1.0,
            seed: 0x0A0D_1001,
        }
    }
}

impl AudioSettings {
    /// Defaults overridden by whatever `get` returns (an env lookup in the game,
    /// a map in tests). Unparsable values are ignored.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut s = Self::default();
        if let Some(v) = get("FLOORBREAK_AUDIO") {
            let v = v.trim().to_ascii_lowercase();
            if matches!(v.as_str(), "off" | "0" | "false" | "mute" | "none") {
                s.enabled = false;
            }
        }
        if let Some(style) = get("FLOORBREAK_AUDIO_STYLE").and_then(|v| StyleBank::parse(&v)) {
            s.style = style;
        }
        let volume = |key: &str| {
            get(key)
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 2.0))
        };
        if let Some(v) = volume("FLOORBREAK_VOLUME_MASTER") {
            s.master = v;
        }
        if let Some(v) = volume("FLOORBREAK_VOLUME_MUSIC") {
            s.music = v;
        }
        if let Some(v) = volume("FLOORBREAK_VOLUME_AMBIENCE") {
            s.ambience = v;
        }
        if let Some(v) = volume("FLOORBREAK_VOLUME_SFX") {
            s.sfx = v;
        }
        if let Some(seed) = get("FLOORBREAK_AUDIO_SEED").and_then(|v| v.trim().parse().ok()) {
            s.seed = seed;
        }
        s
    }

    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Linear gain of a bus including the master.
    pub fn bus_gain(&self, bus: Bus) -> f32 {
        self.master
            * match bus {
                Bus::Music => self.music,
                Bus::Ambience => self.ambience,
                Bus::Sfx => self.sfx,
            }
    }
}

// ------------------------------------------------------------- cue bank --

#[derive(Debug)]
pub enum BankError {
    Io(String),
    Parse(String),
    Missing(String),
}

impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) | Self::Parse(m) | Self::Missing(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for BankError {}

#[derive(Debug, Deserialize)]
struct EventsFile {
    mixer: MixerFile,
    events: Vec<EventDef>,
}

#[derive(Debug, Deserialize)]
struct MixerFile {
    default_variant: String,
    gain_fade_on_big_hit_db: f32,
    duck_ms: u32,
    max_concurrent_major_contacts_initial: usize,
}

#[derive(Debug, Deserialize)]
struct EventDef {
    id: String,
    bus: String,
    #[serde(default)]
    assets: Vec<String>,
    #[serde(default)]
    style_banks: HashMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct ManifestFile {
    assets: Vec<ManifestAsset>,
}

#[derive(Debug, Deserialize)]
struct ManifestAsset {
    path: String,
    duration_s: f32,
}

#[derive(Debug, Deserialize)]
struct CueMapFile {
    cues: HashMap<String, String>,
    music: HashMap<String, String>,
    ambience: HashMap<String, String>,
}

/// The pack's mixer section, clamped to the brief (duck 100 to 180 ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mixer {
    pub default_style: StyleBank,
    /// Music duck depth on a hit-confirm, dB (negative).
    pub duck_db: f32,
    pub duck_seconds: f32,
    pub max_major_contacts: usize,
}

impl Mixer {
    /// Linear gain of the duck.
    pub fn duck_gain(&self) -> f32 {
        10f32.powf(self.duck_db / 20.0)
    }
}

/// A music track plus the one-shots that start with it (the chase engine).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicPlan {
    pub looped: String,
    pub one_shots: Vec<String>,
}

/// Cue and state names resolved to pack-relative file paths.
#[derive(Debug)]
pub struct CueBank {
    pub mixer: Mixer,
    events: HashMap<String, EventDef>,
    cues: HashMap<CueId, String>,
    music: HashMap<MusicState, String>,
    ambience: HashMap<AmbienceState, String>,
    durations: HashMap<String, f32>,
    /// CF02-AUDIO: the overlay's cap of overlapping major transients (Q24), when
    /// the cf02 overlay files were read.
    pub cf02_max_transients: Option<usize>,
}

/// The cf02 overlay's own event file (`cf02/docs/audio_events_cf02.json`).
#[derive(Debug, Deserialize)]
struct OverlayEventsFile {
    mixer: OverlayMixerFile,
    events: Vec<EventDef>,
}

#[derive(Debug, Deserialize)]
struct OverlayMixerFile {
    max_concurrent_major_transients: usize,
}

/// `cf02/cue_map_cf02.json`: engine cue id to overlay event id.
#[derive(Debug, Deserialize)]
struct OverlayCueMapFile {
    cues: HashMap<String, String>,
}

/// Pack-relative files of the cf02 overlay.
pub const CF02_CUE_MAP: &str = "cf02/cue_map_cf02.json";
pub const CF02_EVENTS: &str = "cf02/docs/audio_events_cf02.json";
pub const CF02_MANIFEST: &str = "cf02/docs/asset_manifest_cf02.json";

impl CueBank {
    /// Load the pack at `pack_dir` (normally [`PACK_DIR`] under the repo root).
    pub fn load(pack_dir: &Path) -> Result<Self, BankError> {
        let read = |rel: &str| {
            std::fs::read_to_string(pack_dir.join(rel))
                .map_err(|e| BankError::Io(format!("cannot read {rel}: {e}")))
        };
        Self::from_json(
            &read("docs/audio_events.json")?,
            &read("docs/asset_manifest.json")?,
            &read("cue_map.json")?,
        )?
        .with_cf02_overlay(
            &read(CF02_EVENTS)?,
            &read(CF02_MANIFEST)?,
            &read(CF02_CUE_MAP)?,
        )
    }

    /// Add the cf02 cue overlay (CF02-AUDIO): five more cues with their own
    /// events and takes. The global cues, states and styles are untouched, and
    /// nothing emits the new cues unless `cf02_rules` is on, so reading the
    /// overlay never changes a legacy sound. An overlay event id must not
    /// collide with a global one.
    pub fn with_cf02_overlay(
        mut self,
        events: &str,
        manifest: &str,
        cue_map: &str,
    ) -> Result<Self, BankError> {
        let parse = |e: serde_json::Error| BankError::Parse(e.to_string());
        let events: OverlayEventsFile = serde_json::from_str(events).map_err(parse)?;
        let manifest: ManifestFile = serde_json::from_str(manifest).map_err(parse)?;
        let map: OverlayCueMapFile = serde_json::from_str(cue_map).map_err(parse)?;
        let mut overlay: HashMap<String, EventDef> = HashMap::new();
        for event in events.events {
            if self.events.contains_key(&event.id) {
                return Err(BankError::Parse(format!(
                    "cf02 overlay event {} collides with a global event",
                    event.id
                )));
            }
            overlay.insert(event.id.clone(), event);
        }
        for cue in CueId::CF02 {
            let id = map.cues.get(cue.name()).ok_or_else(|| {
                BankError::Missing(format!("cf02 cue map has no entry for {}", cue.name()))
            })?;
            if !overlay.contains_key(id) {
                return Err(BankError::Missing(format!(
                    "cf02 cue map entry {} points at unknown event {id}",
                    cue.name()
                )));
            }
            self.cues.insert(cue, id.clone());
        }
        self.events.extend(overlay);
        self.durations
            .extend(manifest.assets.into_iter().map(|a| (a.path, a.duration_s)));
        self.cf02_max_transients = Some(events.mixer.max_concurrent_major_transients.max(1));
        Ok(self)
    }

    pub fn from_json(events: &str, manifest: &str, cue_map: &str) -> Result<Self, BankError> {
        let parse = |e: serde_json::Error| BankError::Parse(e.to_string());
        let events: EventsFile = serde_json::from_str(events).map_err(parse)?;
        let manifest: ManifestFile = serde_json::from_str(manifest).map_err(parse)?;
        let map: CueMapFile = serde_json::from_str(cue_map).map_err(parse)?;
        let default_style = StyleBank::parse(&events.mixer.default_variant)
            .ok_or_else(|| BankError::Parse("unknown default_variant".into()))?;
        let mixer = Mixer {
            default_style,
            duck_db: events.mixer.gain_fade_on_big_hit_db.min(0.0),
            duck_seconds: events.mixer.duck_ms.clamp(100, 180) as f32 / 1000.0,
            max_major_contacts: events.mixer.max_concurrent_major_contacts_initial.max(1),
        };
        let events: HashMap<String, EventDef> = events
            .events
            .into_iter()
            .map(|e| (e.id.clone(), e))
            .collect();
        let lookup = |table: &HashMap<String, String>, name: &str| {
            let id = table
                .get(name)
                .ok_or_else(|| BankError::Missing(format!("cue_map has no entry for {name}")))?;
            if events.contains_key(id) {
                Ok(id.clone())
            } else {
                Err(BankError::Missing(format!(
                    "cue_map entry {name} points at unknown event {id}"
                )))
            }
        };
        let mut cues = HashMap::new();
        for cue in CueId::ALL {
            cues.insert(cue, lookup(&map.cues, cue.name())?);
        }
        let mut music = HashMap::new();
        for state in MusicState::ALL {
            music.insert(state, lookup(&map.music, state.name())?);
        }
        let mut ambience = HashMap::new();
        for state in AmbienceState::ALL {
            ambience.insert(state, lookup(&map.ambience, state.name())?);
        }
        let durations = manifest
            .assets
            .into_iter()
            .map(|a| (a.path, a.duration_s))
            .collect();
        Ok(Self {
            mixer,
            events,
            cues,
            music,
            ambience,
            durations,
            cf02_max_transients: None,
        })
    }

    fn event_assets(&self, id: &str, style: StyleBank) -> &[String] {
        let Some(event) = self.events.get(id) else {
            return &[];
        };
        if event.style_banks.is_empty() {
            return &event.assets;
        }
        event
            .style_banks
            .get(style.name())
            .or_else(|| event.style_banks.get(self.mixer.default_style.name()))
            .map_or(&[][..], Vec::as_slice)
    }

    /// The takes of a cue for a style bank (pack-relative paths).
    pub fn cue_assets(&self, cue: CueId, style: StyleBank) -> &[String] {
        match self.cues.get(&cue) {
            Some(id) => self.event_assets(id, style),
            None => &[],
        }
    }

    /// The loop of a music state and the one-shots that start with it.
    pub fn music_plan(&self, state: MusicState) -> Option<MusicPlan> {
        let assets = self.event_assets(&self.music[&state], self.mixer.default_style);
        let (looped, rest) = assets.split_first()?;
        Some(MusicPlan {
            looped: looped.clone(),
            one_shots: rest.to_vec(),
        })
    }

    pub fn ambience_asset(&self, state: AmbienceState) -> Option<&str> {
        self.event_assets(&self.ambience[&state], self.mixer.default_style)
            .first()
            .map(String::as_str)
    }

    /// Bus of a cue's event as written in the pack.
    pub fn cue_bus(&self, cue: CueId) -> Option<&str> {
        self.events
            .get(self.cues.get(&cue)?)
            .map(|e| e.bus.as_str())
    }

    /// Every file any cue, state or style bank can play, sorted and unique.
    pub fn referenced_assets(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in self
            .cues
            .values()
            .chain(self.music.values())
            .chain(self.ambience.values())
        {
            let event = &self.events[id];
            out.extend(event.assets.iter().cloned());
            out.extend(event.style_banks.values().flatten().cloned());
        }
        out.sort();
        out.dedup();
        out
    }

    /// Duration from the manifest, 0.5 s when unknown.
    pub fn duration(&self, path: &str) -> f32 {
        self.durations.get(path).copied().unwrap_or(0.5)
    }
}

// ----------------------------------------------------- presentation rules --

/// Presentation-only RNG (xorshift64*). Never the gameplay RNG.
#[derive(Debug, Clone)]
pub struct PresentationRng(u64);

impl PresentationRng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A take index in `0..len`, never the same as `last` when `len > 1`.
    pub fn pick_variant(&mut self, len: usize, last: Option<usize>) -> usize {
        if len <= 1 {
            return 0;
        }
        match last.filter(|l| *l < len) {
            Some(last) => {
                let n = (self.next_u64() % (len as u64 - 1)) as usize;
                if n >= last { n + 1 } else { n }
            }
            None => (self.next_u64() % len as u64) as usize,
        }
    }
}

/// Caps overlapping major contact transients (time is the caller's clock, in
/// seconds).
#[derive(Debug, Clone)]
pub struct VoiceLimiter {
    max: usize,
    ends: Vec<f32>,
}

impl VoiceLimiter {
    pub fn new(max: usize) -> Self {
        Self {
            max: max.max(1),
            ends: Vec::new(),
        }
    }

    /// Reserve a voice for `duration` seconds from `now`; false when full.
    pub fn try_acquire(&mut self, now: f32, duration: f32) -> bool {
        self.ends.retain(|end| *end > now);
        if self.ends.len() >= self.max {
            return false;
        }
        self.ends.push(now + duration.max(0.0));
        true
    }

    pub fn active(&self, now: f32) -> usize {
        self.ends.iter().filter(|end| **end > now).count()
    }
}

/// The voice gate of every cue (AUDIO-02, AUD2-AD6): the two-voice cap of the
/// major contact transients, and a separate one-voice limiter for the warning
/// siren. A tell is never dropped because hits are sounding, a siren never takes
/// a voice from a hit confirm, and a warning that arrives while one plays is
/// dropped (the newer one). Every other cue is ungated.
#[derive(Debug, Clone)]
pub struct CueLimiter {
    contacts: VoiceLimiter,
    warning: VoiceLimiter,
}

impl CueLimiter {
    pub fn new(max_major_contacts: usize) -> Self {
        Self {
            contacts: VoiceLimiter::new(max_major_contacts),
            warning: VoiceLimiter::new(1),
        }
    }

    /// Reserve a voice for `cue` (`duration` seconds from `now`); false when the
    /// cue's own limiter is full and the cue must be dropped.
    pub fn try_acquire(&mut self, cue: CueId, now: f32, duration: f32) -> bool {
        if cue == CueId::Warning {
            self.warning.try_acquire(now, duration)
        } else if cue.is_major_contact() {
            self.contacts.try_acquire(now, duration)
        } else {
            true
        }
    }
}

/// Short music duck: full depth for the duration, then a quick linear release.
#[derive(Debug, Clone)]
pub struct Ducker {
    gain: f32,
    remaining: f32,
}

/// Release ramp at the end of a duck, seconds.
const DUCK_RELEASE: f32 = 0.04;

impl Ducker {
    pub fn new(gain: f32) -> Self {
        Self {
            gain: gain.clamp(0.0, 1.0),
            remaining: 0.0,
        }
    }

    /// Start (or extend) a duck of `seconds`.
    pub fn trigger(&mut self, seconds: f32) {
        self.remaining = self.remaining.max(seconds);
    }

    pub fn tick(&mut self, dt: f32) {
        self.remaining = (self.remaining - dt).max(0.0);
    }

    /// Linear music gain right now: 1.0 idle, the duck gain while ducked.
    pub fn gain(&self) -> f32 {
        if self.remaining <= 0.0 {
            1.0
        } else if self.remaining >= DUCK_RELEASE {
            self.gain
        } else {
            self.gain + (1.0 - self.gain) * (1.0 - self.remaining / DUCK_RELEASE)
        }
    }
}

// ------------------------------------------------------------------ tests --

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::EnemyAi;
    use crate::combat::{CombatEvent, MoveId};
    use crate::combat_scene::{EnemySpawn, FIXTURES, Fixture, FixtureSim};
    use crate::env_kit::EnvKit;
    use std::path::PathBuf;

    fn hit() -> CombatEvent {
        CombatEvent::Hit {
            tick: 1,
            move_id: MoveId::PushKick,
            instance: 1,
            target: 0,
            damage: 1,
            health_left: 1,
            hit_stop: 0,
        }
    }

    #[test]
    fn a_swing_is_a_swing_cue_hit_or_miss() {
        let start = CombatEvent::MoveStarted {
            tick: 1,
            move_id: MoveId::PushKick,
            instance: 1,
        };
        assert_eq!(cues_from_combat_event(&start), vec![CueId::PlayerKickSwing]);
    }

    #[test]
    fn only_a_verified_hit_confirms_and_reacts() {
        assert_eq!(
            cues_from_combat_event(&hit()),
            vec![CueId::PlayerKickHitConfirmed, CueId::EnemyHitReaction]
        );
        for quiet in [
            CombatEvent::GoblinTell { tick: 1, goblin: 0 },
            CombatEvent::GoblinSwing { tick: 1, goblin: 0 },
            CombatEvent::GoblinInterrupted { tick: 1, goblin: 0 },
            CombatEvent::HeroDefeated {
                tick: 1,
                hero: crate::party::HeroId::Carl,
            },
            CombatEvent::Restart { tick: 1, deaths: 1 },
        ] {
            assert!(cues_from_combat_event(&quiet).is_empty(), "{quiet:?}");
        }
    }

    /// DEMO-01: the shore, the falling block and a goblin knocked into another
    /// reuse the existing crash cues (no new sound, no new file).
    #[test]
    fn demo_events_reuse_the_existing_crash_cues() {
        assert_eq!(
            cues_from_combat_event(&CombatEvent::GoblinContact {
                tick: 1,
                launch: 1,
                source: 0,
                target: 1,
            }),
            vec![CueId::EnemyBodyCollision]
        );
        assert_eq!(
            cues_from_combat_event(&CombatEvent::ShoreBroken { tick: 1, player: 0 }),
            vec![CueId::WallBreak]
        );
        assert_eq!(
            cues_from_combat_event(&CombatEvent::ShoreLanded { tick: 1 }),
            vec![CueId::HeavyPropCrash]
        );
        assert!(
            cues_from_combat_event(&CombatEvent::ShoreHit {
                tick: 1,
                instance: 1,
                hits: 1
            })
            .is_empty()
        );
        assert!(
            cues_from_combat_event(&CombatEvent::Respawn {
                tick: 1,
                checkpoint: 1
            })
            .is_empty()
        );
    }

    #[test]
    fn enemy_contacts_and_heavy_props_map_to_their_cues() {
        let c = |kind, impulse| cues_from_contact(&ContactEvent { kind, impulse });
        assert_eq!(
            c(ContactKind::EnemyEnemy, 2.0),
            vec![CueId::EnemyBodyCollision]
        );
        assert_eq!(
            c(ContactKind::EnemyProp, 1.0),
            vec![CueId::EnemyBodyCollision]
        );
        assert_eq!(c(ContactKind::HeavyProp, 3.0), vec![CueId::HeavyPropCrash]);
        assert!(
            c(ContactKind::EnemyEnemy, 0.2).is_empty(),
            "a graze is silent"
        );
        assert!(c(ContactKind::EnemyEnemy, f32::NAN).is_empty());
    }

    #[test]
    fn many_blocks_in_one_tick_make_one_wall_break() {
        assert!(cues_from_wall_break(0).is_empty());
        assert_eq!(cues_from_wall_break(1), vec![CueId::WallBreak]);
        assert_eq!(cues_from_wall_break(5), vec![CueId::WallBreak]);
    }

    #[test]
    fn a_real_bomb_breaking_a_timber_reports_the_wall_cue() {
        let mut world = crate::prototype::World::new();
        let before = world.intact_timbers();
        let (x, y) = world
            .blocks
            .iter()
            .find(|b| b.intact && b.material.destructible())
            .expect("the stage has a timber barrier")
            .rect
            .center();
        world.bombs.push(crate::prototype::Bomb { x, y, fuse: 1 });
        world.step(&Default::default());
        assert!(world.intact_timbers() < before);
        assert_eq!(
            cues_from_wall_break(world.timbers_broken_last_step),
            vec![CueId::WallBreak]
        );
        world.step(&Default::default());
        assert_eq!(world.timbers_broken_last_step, 0, "one cue per break");
    }

    #[test]
    fn every_fixture_emits_a_swing_per_move_and_a_confirm_only_per_real_hit() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let kit = EnvKit::load(&root, "assets/levels/floor01/corridor_abc_sample.json").unwrap();
        let mut total_hits = 0;
        for fixture in FIXTURES {
            let mut sim = FixtureSim::new(&kit, 360, fixture).unwrap();
            sim.run_scripted(fixture.ticks);
            let events = sim.combat.events.clone();
            let cues: Vec<CueId> = events.iter().flat_map(cues_from_combat_event).collect();
            let starts = events
                .iter()
                .filter(|e| matches!(e, CombatEvent::MoveStarted { .. }))
                .count();
            let hits = events
                .iter()
                .filter(|e| matches!(e, CombatEvent::Hit { .. }))
                .count();
            let count = |c| cues.iter().filter(|x| **x == c).count();
            assert_eq!(count(CueId::PlayerKickSwing), starts, "{}", fixture.name);
            assert_eq!(
                count(CueId::PlayerKickHitConfirmed),
                hits,
                "{}",
                fixture.name
            );
            assert_eq!(count(CueId::EnemyHitReaction), hits, "{}", fixture.name);
            total_hits += hits;
        }
        assert!(total_hits > 0, "some fixture lands a hit");
    }

    /// A stationary goblin at column `x` (Carl at column 400), no script.
    macro_rules! dummy {
        ($name:ident, $x:expr) => {
            static $name: Fixture = Fixture {
                name: "audio_test_dummy",
                summary: "test",
                seed: 7,
                carl_x: 400,
                enemies: &[EnemySpawn {
                    x: $x,
                    ai: EnemyAi::Passive,
                }],
                shore_dx: None,
                boss: None,
                engineers: &[],
                llamas: &[],
                charges: &[],
                script: &[],
                ticks: 100,
                room: crate::combat_scene::FixtureRoom::Corridor,
            };
        };
    }
    dummy!(IN_REACH, 428);
    dummy!(OUT_OF_REACH, 560);

    /// Run one whole push kick (press, then every tick of the move) against a
    /// stationary goblin and return the combat events.
    fn whole_kick(fixture: &'static Fixture) -> Vec<CombatEvent> {
        use crate::combat::{MoveId, carl_move};
        use crate::input::RawInput;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let kit = EnvKit::load(&root, "assets/levels/floor01/corridor_abc_sample.json").unwrap();
        let mut sim = FixtureSim::new(&kit, 360, fixture).unwrap();
        let total = carl_move(MoveId::PushKick).unwrap().total();
        sim.step(RawInput {
            physical: true,
            ..RawInput::NONE
        });
        for _ in 0..total {
            sim.step(RawInput::default());
        }
        sim.combat.events.clone()
    }

    fn count_of(events: &[CombatEvent], cue: CueId) -> usize {
        events
            .iter()
            .flat_map(cues_from_combat_event)
            .filter(|c| *c == cue)
            .count()
    }

    #[test]
    fn a_whole_kick_out_of_reach_swings_without_a_confirm_and_in_reach_confirms_once() {
        // The same move, once against a goblin in reach and once against one 160
        // px away: the hit/miss split comes from `resolve_strike`, not from the
        // cue mapping.
        let hits = |e: &[CombatEvent]| {
            e.iter()
                .filter(|e| matches!(e, CombatEvent::Hit { .. }))
                .count()
        };
        let hit = whole_kick(&IN_REACH);
        let miss = whole_kick(&OUT_OF_REACH);
        assert_eq!(hits(&miss), 0, "the kick out of reach hits nothing");
        assert_eq!(count_of(&miss, CueId::PlayerKickSwing), 1);
        assert_eq!(count_of(&miss, CueId::PlayerKickHitConfirmed), 0);
        assert_eq!(count_of(&miss, CueId::EnemyHitReaction), 0);
        assert_eq!(hits(&hit), 1, "the kick in reach lands exactly once");
        assert_eq!(count_of(&hit, CueId::PlayerKickSwing), 1);
        assert_eq!(count_of(&hit, CueId::PlayerKickHitConfirmed), 1);
        assert_eq!(count_of(&hit, CueId::EnemyHitReaction), 1);
    }

    #[test]
    fn scene_state_picks_the_fight_or_the_tension_track() {
        assert_eq!(scene_music(true), MusicState::Combat);
        assert_eq!(scene_music(false), MusicState::Tension);
        assert_eq!(scene_ambience(), AmbienceState::Ventilation);
    }

    fn settings(pairs: &[(&str, &str)]) -> AudioSettings {
        AudioSettings::from_lookup(|k| {
            pairs
                .iter()
                .find(|(key, _)| *key == k)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn settings_default_to_hybrid_and_take_env_overrides() {
        let d = settings(&[]);
        assert!(d.enabled);
        assert_eq!(d.style, StyleBank::Hybrid);
        let s = settings(&[
            ("FLOORBREAK_AUDIO_STYLE", "Arcade"),
            ("FLOORBREAK_VOLUME_MUSIC", "0.25"),
            ("FLOORBREAK_VOLUME_MASTER", "0.5"),
            ("FLOORBREAK_VOLUME_SFX", "nonsense"),
        ]);
        assert_eq!(s.style, StyleBank::Arcade);
        assert!((s.bus_gain(Bus::Music) - 0.125).abs() < 1e-6);
        assert!((s.sfx - 1.0).abs() < 1e-6, "bad value ignored");
        assert!(!settings(&[("FLOORBREAK_AUDIO", "off")]).enabled);
        let loud = settings(&[("FLOORBREAK_VOLUME_SFX", "99")]);
        assert!((loud.sfx - 2.0).abs() < 1e-6, "clamped");
    }

    #[test]
    fn style_banks_cycle_arcade_cinematic_hybrid() {
        assert_eq!(StyleBank::Arcade.next(), StyleBank::Cinematic);
        assert_eq!(StyleBank::Cinematic.next(), StyleBank::Hybrid);
        assert_eq!(StyleBank::Hybrid.next(), StyleBank::Arcade);
        assert_eq!(StyleBank::parse("nope"), None);
    }

    #[test]
    fn rng_is_deterministic_and_never_repeats_the_last_take() {
        let mut a = PresentationRng::new(7);
        let mut b = PresentationRng::new(7);
        let mut last = None;
        for _ in 0..200 {
            let x = a.pick_variant(3, last);
            assert_eq!(x, b.pick_variant(3, last));
            assert!(x < 3 && Some(x) != last);
            last = Some(x);
        }
        assert_eq!(a.pick_variant(1, Some(0)), 0);
    }

    #[test]
    fn at_most_two_major_contacts_overlap() {
        let mut v = VoiceLimiter::new(2);
        assert!(v.try_acquire(0.0, 0.3));
        assert!(v.try_acquire(0.05, 0.3));
        assert!(
            !v.try_acquire(0.1, 0.3),
            "third overlapping contact dropped"
        );
        assert_eq!(v.active(0.1), 2);
        assert!(v.try_acquire(0.31, 0.3), "first one finished");
    }

    #[test]
    fn the_duck_is_about_three_db_for_a_short_while() {
        let mut d = Ducker::new(10f32.powf(-3.2 / 20.0));
        assert_eq!(d.gain(), 1.0);
        d.trigger(0.15);
        assert!((d.gain() - 0.692).abs() < 0.01);
        d.tick(0.1);
        assert!((d.gain() - 0.692).abs() < 0.01, "still ducked at 100 ms");
        d.tick(0.03);
        assert!(d.gain() > 0.692 && d.gain() < 1.0, "releasing");
        d.tick(0.1);
        assert_eq!(d.gain(), 1.0);
    }

    // ------------------------------------------------ CF02-AUDIO (Q24) ----

    fn cf02() -> &'static Cf02Tuning {
        crate::cf02::active()
    }

    fn hit_by(move_id: MoveId) -> CombatEvent {
        CombatEvent::Hit {
            tick: 1,
            move_id,
            instance: 1,
            target: 0,
            damage: 1,
            health_left: 1,
            hit_stop: 0,
        }
    }

    fn defeated(force: ForceTier) -> CombatEvent {
        CombatEvent::EnemyDefeated {
            tick: 1,
            target: 0,
            cause: crate::combat::DefeatCause::Melee,
            force,
            instigator: Some(0),
        }
    }

    /// Every event the overlay maps or must leave alone, one of each.
    fn sample_events() -> Vec<CombatEvent> {
        vec![
            hit_by(MoveId::Jab),
            hit_by(MoveId::Haymaker),
            hit_by(MoveId::PushKick),
            hit_by(MoveId::FollowKick),
            hit_by(MoveId::AirKick),
            hit_by(MoveId::Stomp),
            hit_by(MoveId::DiveStomp),
            hit_by(MoveId::Swat),
            defeated(ForceTier::Routine),
            defeated(ForceTier::Heavy),
            defeated(ForceTier::Catastrophic),
            CombatEvent::MoveStarted {
                tick: 1,
                move_id: MoveId::AirKick,
                instance: 1,
            },
            CombatEvent::MoveStarted {
                tick: 1,
                move_id: MoveId::Stomp,
                instance: 1,
            },
            CombatEvent::BodyContact {
                tick: 1,
                launch: 1,
                source: 0,
                target: 1,
                instigator: Some(0),
            },
            CombatEvent::GoblinContact {
                tick: 1,
                launch: 1,
                source: 0,
                target: 1,
            },
            CombatEvent::WallSlam {
                tick: 1,
                launch: 1,
                goblin: 0,
                instigator: Some(0),
            },
            CombatEvent::Blast { tick: 1, charge: 0 },
            CombatEvent::LlamaTell { tick: 1, llama: 0 },
            CombatEvent::ShoreLanded { tick: 1 },
            CombatEvent::ShoreBroken { tick: 1, player: 0 },
            CombatEvent::GoblinTell { tick: 1, goblin: 0 },
        ]
    }

    /// BOIL-E: the props reuse the existing cues (no new sound id), under the
    /// legacy map and the cf02 overlay alike; the phases that need no sound of
    /// their own (the vent closing, the fall in flight, the drum's blast, which
    /// its `Blast` event plays) stay silent.
    #[test]
    fn boil_e_the_props_reuse_the_existing_cues() {
        use crate::env_prop::StimulusKind;
        let phase = |phase| CombatEvent::PropPhase {
            tick: 1,
            prop: 0,
            phase,
            player: Some(0),
        };
        let hit = CombatEvent::PropHit {
            tick: 1,
            prop: 0,
            kind: StimulusKind::MeleeHit,
            progress: 1,
            player: Some(0),
        };
        let on = crate::cf02::Cf02Tuning::pinned().unwrap();
        for map in [
            |e: &CombatEvent, _: &crate::cf02::Cf02Tuning| cues_from_combat_event(e),
            |e: &CombatEvent, t: &crate::cf02::Cf02Tuning| cues_from_combat_event_cf02(e, t),
        ] {
            assert_eq!(map(&hit, &on), [CueId::EnemyBodyCollision]);
            assert_eq!(map(&phase(PropPhase::Warning), &on), [CueId::Warning]);
            assert_eq!(map(&phase(PropPhase::Released), &on), [CueId::Warning]);
            assert_eq!(map(&phase(PropPhase::Venting), &on), [CueId::WallBreak]);
            assert_eq!(map(&phase(PropPhase::Landed), &on), [CueId::HeavyPropCrash]);
            for silent in [PropPhase::Spent, PropPhase::Falling, PropPhase::Detonated] {
                assert!(map(&phase(silent), &on).is_empty(), "{silent:?}");
            }
        }
    }

    /// Overlay off (the default for every run but `--cf02`): the cue map is the
    /// legacy one for every event, so `--demo` sounds like DEMO-01.
    #[test]
    fn q36_overlay_off_is_the_legacy_cue_map_for_every_event() {
        let off = crate::cf02::Cf02Tuning::pinned().unwrap();
        assert!(!off.cf02_rules);
        let mut no_cue_switch = cf02().clone();
        no_cue_switch.q24_cue_overlay = false;
        let mut no_death_switch = cf02().clone();
        no_death_switch.q36_cue_overlay = false;
        for event in sample_events() {
            let legacy = cues_from_combat_event(&event);
            for tuning in [&off, &no_cue_switch, &no_death_switch] {
                assert_eq!(
                    cues_from_combat_event_cf02(&event, tuning),
                    legacy,
                    "{event:?}"
                );
            }
            assert!(
                legacy.iter().all(|c| !c.is_cf02()),
                "the legacy map never emits an overlay cue: {event:?}"
            );
        }
    }

    /// Q24: each cause has its own cue; the reuse list keeps the existing ones.
    #[test]
    fn q24_each_cause_has_its_own_cue_and_the_reuse_map_holds() {
        use CueId::*;
        let map = |e: CombatEvent| cues_from_combat_event_cf02(&e, cf02());
        assert_eq!(
            map(hit_by(MoveId::Jab)),
            [PlayerPunchHitConfirmed, EnemyHitReaction]
        );
        assert_eq!(
            map(hit_by(MoveId::Haymaker)),
            [PlayerPunchHitConfirmed, EnemyHitReaction]
        );
        for stamp in [MoveId::Stomp, MoveId::DiveStomp] {
            assert_eq!(map(hit_by(stamp)), [PlayerStomp, EnemyHitReaction]);
        }
        // Reused: the kicks (push, follow-through, air kick) keep the kick cues.
        for kick in [MoveId::PushKick, MoveId::FollowKick, MoveId::AirKick] {
            assert_eq!(
                map(hit_by(kick)),
                [PlayerKickHitConfirmed, EnemyHitReaction],
                "{kick:?}"
            );
        }
        assert_eq!(
            map(CombatEvent::MoveStarted {
                tick: 1,
                move_id: MoveId::AirKick,
                instance: 1
            }),
            [PlayerKickSwing]
        );
        let wall = CombatEvent::WallSlam {
            tick: 1,
            launch: 1,
            goblin: 0,
            instigator: Some(0),
        };
        assert_eq!(map(wall), [EnemyWallSlam]);
        assert_eq!(
            map(CombatEvent::Blast { tick: 1, charge: 0 }),
            [BlastDetonation]
        );
        assert_eq!(map(defeated(ForceTier::Routine)), Vec::<CueId>::new());
        assert_eq!(map(defeated(ForceTier::Heavy)), [EnemyDefeatHeavy]);
        assert_eq!(map(defeated(ForceTier::Catastrophic)), [EnemyDefeatHeavy]);
        // Reused: contacts, the block landing and the llama tell (Q27).
        let body = CombatEvent::BodyContact {
            tick: 1,
            launch: 1,
            source: 0,
            target: 1,
            instigator: None,
        };
        assert_eq!(map(body), [EnemyBodyCollision]);
        assert_eq!(map(CombatEvent::ShoreLanded { tick: 1 }), [HeavyPropCrash]);
        assert_eq!(map(CombatEvent::LlamaTell { tick: 1, llama: 0 }), [Warning]);
        // CORRAL-E: the rush reuses the tell, the wall slam and the body cue.
        use crate::llama_rush::RushEnd;
        assert_eq!(
            map(CombatEvent::LlamaRushTell { tick: 1, llama: 1 }),
            [Warning]
        );
        let end = |end| CombatEvent::LlamaRushEnd {
            tick: 1,
            llama: 1,
            end,
        };
        assert_eq!(map(end(RushEnd::Blocked)), [EnemyWallSlam]);
        assert_eq!(map(end(RushEnd::Partition)), [EnemyWallSlam]);
        assert_eq!(
            map(end(RushEnd::Contact(crate::party::HeroId::Carl))),
            [EnemyBodyCollision]
        );
        assert_eq!(map(end(RushEnd::Miss)), Vec::<CueId>::new());
        assert_eq!(
            map(CombatEvent::LlamaRushCommit { tick: 1, llama: 1 }),
            Vec::<CueId>::new()
        );
        // Five distinct new cue ids.
        let mut names: Vec<_> = CueId::CF02.iter().map(|c| c.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 5);
        assert!(
            CueId::CF02
                .iter()
                .all(|c| c.is_cf02() && c.is_major_contact())
        );
        assert!(CueId::ALL.iter().all(|c| !c.is_cf02()));
    }

    fn bank() -> CueBank {
        CueBank::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(PACK_DIR)).unwrap()
    }

    /// Every overlay cue has its own takes in the overlay folder, on the sfx
    /// bus, distinct from every other cue's and from the global ones.
    #[test]
    fn q24_the_overlay_cues_resolve_to_their_own_files() {
        let bank = bank();
        let mut seen = std::collections::HashSet::new();
        for cue in CueId::CF02 {
            let takes = bank.cue_assets(cue, StyleBank::Hybrid);
            assert_eq!(takes.len(), 3, "{}", cue.name());
            assert_eq!(bank.cue_bus(cue), Some("sfx"));
            for take in takes {
                assert!(take.starts_with("cf02/sfx/"), "{take}");
                assert!(seen.insert(take.clone()), "{take} is used twice");
            }
            // The style bank does not change an overlay cue.
            assert_eq!(takes, bank.cue_assets(cue, StyleBank::Arcade));
        }
        for cue in CueId::ALL {
            assert!(
                bank.cue_assets(cue, StyleBank::Hybrid)
                    .iter()
                    .all(|t| !t.starts_with("cf02/")),
                "the global {} map did not change",
                cue.name()
            );
        }
        // The adapter loads every referenced file: the overlay's are included.
        let referenced = bank.referenced_assets();
        assert!(seen.iter().all(|t| referenced.contains(t)));
    }

    /// The overlap limit holds: at most two major transients, the pack's rule,
    /// equal to the Q24 knob; a third overlapping one is dropped.
    #[test]
    fn q24_the_overlap_limit_holds_for_the_overlay_cues() {
        let bank = bank();
        assert_eq!(bank.mixer.max_major_contacts, 2);
        assert_eq!(bank.cf02_max_transients, Some(2));
        assert_eq!(
            usize::from(cf02().q24_max_overlapping_transients),
            bank.mixer.max_major_contacts
        );
        // A lethal wall slam: a wall slam, a heavy defeat and a body contact on
        // one tick. Only two of the three major transients start.
        let cues = [
            CueId::EnemyWallSlam,
            CueId::EnemyDefeatHeavy,
            CueId::EnemyBodyCollision,
        ];
        assert!(cues.iter().all(|c| c.is_major_contact()));
        let mut limiter = VoiceLimiter::new(bank.mixer.max_major_contacts);
        let started = cues
            .iter()
            .filter(|c| {
                let take = &bank.cue_assets(**c, StyleBank::Hybrid)[0];
                limiter.try_acquire(0.0, bank.duration(take))
            })
            .count();
        assert_eq!(started, 2);
    }

    /// No cue drives gameplay: only the audio adapter, the two binaries and the
    /// domain module itself may name the audio module; no simulation file does.
    #[test]
    fn q24_no_simulation_file_reads_the_audio_module() {
        fn rust_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    rust_files(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        for file in files {
            let rel = file
                .strip_prefix(&src)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel == "audio.rs"
                || rel == "audio_adapter.rs"
                || rel == "main.rs"
                || rel.starts_with("bin/")
            {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            // The substring is split so this test file does not trip itself.
            let needle = ["crate::", "audio"].concat();
            assert!(
                !text.contains(&needle),
                "{rel} reads the audio module: a cue must never drive gameplay"
            );
        }
    }

    /// The real CF02 fixtures drive the overlay: across the registry every
    /// cause with a fixture sounds its own cue, and the legacy map never does.
    #[test]
    fn q24_the_cf02_fixtures_emit_the_overlay_cues() {
        use crate::cf02_fixtures::CF02_FIXTURES;
        use crate::party_scene::PartyFixtureSim;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let corridor =
            EnvKit::load(&root, "assets/levels/floor01/corridor_abc_sample.json").unwrap();
        let arena = crate::cf02::arena::load_arena(&root).unwrap();
        let mut seen = std::collections::HashSet::new();
        for fixture in CF02_FIXTURES.iter().filter(|f| f.base.boss.is_none()) {
            let kit = if fixture.base.room == crate::combat_scene::FixtureRoom::Arena {
                &arena
            } else {
                &corridor
            };
            let mut sim = PartyFixtureSim::new(kit, 360, fixture).unwrap();
            sim.run_scripted(fixture.base.ticks);
            for event in &sim.combat.events {
                for cue in cues_from_combat_event_cf02(event, cf02()) {
                    seen.insert(cue);
                }
                assert!(
                    cues_from_combat_event(event).iter().all(|c| !c.is_cf02()),
                    "{event:?}"
                );
            }
        }
        for cue in [
            CueId::PlayerPunchHitConfirmed,
            CueId::PlayerStomp,
            CueId::EnemyWallSlam,
            CueId::EnemyDefeatHeavy,
            CueId::EnemyBodyCollision,
        ] {
            assert!(seen.contains(&cue), "no CF02 fixture sounds {}", cue.name());
        }
    }

    // ------------------------------------------------------------ AUDIO-02 --

    /// AUD2-AD5: each new hook emits its cue from a synthetic event, under the
    /// global map and the cf02 overlay alike (the overlay's own causes aside).
    #[test]
    fn audio_02_every_new_hook_emits_its_cue() {
        use crate::dozer::DozerEvent;
        use crate::party::HeroId;
        use crate::pile_boss::{ObstacleKind, PileAttack, PileEvent};
        use crate::trog::TrogAct;
        use crate::tuskling::TuskAct;
        let on = cf02();
        let all = |event: CombatEvent, want: &[CueId]| {
            assert_eq!(cues_from_combat_event(&event), want, "global {event:?}");
            assert_eq!(
                cues_from_combat_event_cf02(&event, on),
                want,
                "overlay {event:?}"
            );
        };
        let dozer = |event| CombatEvent::Dozer { tick: 1, event };
        let pile = |event| CombatEvent::PileBoss { tick: 1, event };
        let trog = |act| CombatEvent::Trog {
            tick: 1,
            enemy: 0,
            act,
        };
        let tusk = |act| CombatEvent::Tuskling {
            tick: 1,
            enemy: 0,
            act,
        };
        let strike = |mv| CombatEvent::BossStrike { tick: 1, mv };
        // Enemy body collision.
        let contact = CombatEvent::BodyContact {
            tick: 1,
            launch: 1,
            source: 0,
            target: 1,
            instigator: None,
        };
        all(contact, &[CueId::EnemyBodyCollision]);
        all(
            dozer(DozerEvent::WheelHit { hero: HeroId::Carl }),
            &[CueId::EnemyBodyCollision],
        );
        all(trog(TrogAct::Strike), &[CueId::EnemyBodyCollision]);
        // The pile boss's and the Tuskling's strikes fire at attack start, hit or
        // miss: silent. Their landed blow is the `HeroHurt` they source.
        let hurt = |source| CombatEvent::HeroHurt {
            tick: 1,
            source,
            health_left: 1,
            hero: HeroId::Carl,
        };
        all(hurt(PILE_BOSS_SOURCE_ID), &[CueId::EnemyBodyCollision]);
        all(
            hurt(crate::tuskling::TUSK_SOURCE_ID | (3 << 16)),
            &[CueId::EnemyBodyCollision],
        );
        all(hurt(0x1234), &[]);
        all(
            tusk(TuskAct::KickContact {
                launch: 1,
                staggered: true,
            }),
            &[CueId::EnemyBodyCollision],
        );
        // The wall slam and the ram: the global map reuses the body collision,
        // the overlay gives them the wall slam.
        let slam = CombatEvent::WallSlam {
            tick: 1,
            launch: 1,
            goblin: 0,
            instigator: None,
        };
        assert_eq!(cues_from_combat_event(&slam), [CueId::EnemyBodyCollision]);
        assert_eq!(
            cues_from_combat_event_cf02(&slam, on),
            [CueId::EnemyWallSlam]
        );
        let bonk = CombatEvent::RamBonk {
            tick: 1,
            goblin: 0,
            instigator: None,
        };
        assert_eq!(cues_from_combat_event(&bonk), [CueId::EnemyBodyCollision]);
        // Heavy prop crash.
        all(strike(BossMove::Pound), &[CueId::HeavyPropCrash]);
        all(strike(BossMove::SecondPound), &[CueId::HeavyPropCrash]);
        all(dozer(DozerEvent::BarrierImpact), &[CueId::HeavyPropCrash]);
        all(
            dozer(DozerEvent::Stunned {
                front_x: 0,
                by: None,
            }),
            &[CueId::HeavyPropCrash],
        );
        all(
            pile(PileEvent::Jammed {
                obstacle: ObstacleKind::Post,
            }),
            &[CueId::HeavyPropCrash],
        );
        all(
            trog(TrogAct::BenchSmash { bait: HeroId::Carl }),
            &[CueId::HeavyPropCrash],
        );
        all(
            dozer(DozerEvent::TimberSmashed { id: 0 }),
            &[CueId::WallBreak],
        );
        // Warning.
        all(
            dozer(DozerEvent::Rumble { by_trigger: false }),
            &[CueId::Warning],
        );
        all(dozer(DozerEvent::ChargeTell), &[CueId::Warning]);
        all(
            pile(PileEvent::Tell {
                attack: PileAttack::Swipe,
                target: HeroId::Carl,
            }),
            &[CueId::Warning],
        );
        all(
            trog(TrogAct::Tell {
                target: HeroId::Carl,
            }),
            &[CueId::Warning],
        );
        all(tusk(TuskAct::TellStart), &[CueId::Warning]);
        all(
            CombatEvent::RotProvoked {
                tick: 1,
                sticker: 0,
                cause: crate::rot_sticker::RotCause::Proximity,
                hit: None,
                player: None,
            },
            &[CueId::Warning],
        );
        // An enemy hurt by the room reacts.
        all(
            CombatEvent::EnvironmentHurt {
                tick: 1,
                target: 0,
                prop: 0,
                class: crate::env_hazard::HazardClass::Steam,
                damage: 1,
                health_left: 1,
                player: None,
            },
            &[CueId::EnemyHitReaction],
        );
        // Events that stay silent: the strike that another cue already covers,
        // and states with no sound of their own.
        for silent in [
            strike(BossMove::Charge),
            strike(BossMove::PhaseRoar),
            pile(PileEvent::Strike {
                attack: PileAttack::Shove,
            }),
            tusk(TuskAct::Strike),
            dozer(DozerEvent::Disabled),
            dozer(DozerEvent::Wedged),
            pile(PileEvent::Flinch),
            trog(TrogAct::Whiff),
            tusk(TuskAct::Hurt),
        ] {
            all(silent, &[]);
        }
    }

    /// AUD2-AD6: the siren has its own one-voice limiter. Two hit transients
    /// are playing and a warning still plays; a warning never takes a hit's
    /// voice; a second warning while one plays is dropped (the newer one).
    #[test]
    fn audio_02_the_warning_has_its_own_one_voice_limiter() {
        assert!(!CueId::Warning.is_major_contact());
        let mut limiter = CueLimiter::new(2);
        assert!(limiter.try_acquire(CueId::PlayerKickHitConfirmed, 0.0, 0.5));
        assert!(limiter.try_acquire(CueId::EnemyBodyCollision, 0.1, 0.5));
        assert!(
            !limiter.try_acquire(CueId::WallBreak, 0.2, 0.5),
            "a third hit transient is dropped"
        );
        assert!(
            limiter.try_acquire(CueId::Warning, 0.2, 0.5),
            "the warning plays with two hits sounding"
        );
        assert!(
            !limiter.try_acquire(CueId::Warning, 0.3, 0.5),
            "a second warning while one plays is dropped"
        );
        assert!(
            !limiter.try_acquire(CueId::HeavyPropCrash, 0.3, 0.5),
            "the siren took no hit voice: the two hits still hold the cap"
        );
        assert!(
            limiter.try_acquire(CueId::Warning, 0.7, 0.5),
            "free again after the first warning ends"
        );
        // A siren playing never blocks a hit confirm.
        let mut limiter = CueLimiter::new(2);
        assert!(limiter.try_acquire(CueId::Warning, 0.0, 0.5));
        assert!(limiter.try_acquire(CueId::PlayerKickHitConfirmed, 0.1, 0.5));
        assert!(limiter.try_acquire(CueId::EnemyBodyCollision, 0.1, 0.5));
        // Ungated cues always play.
        assert!(limiter.try_acquire(CueId::PlayerKickSwing, 0.1, 0.5));
    }

    // ------------------------------------------------------------ AUDIO-03 --

    /// AUD3-AD5: the BOS-C gate and support hooks, from synthetic events, under the
    /// global map and the cf02 overlay alike; the codes they read are the sim's own enums.
    #[test]
    fn audio_03_the_gate_and_support_hooks_emit_their_cues() {
        let on = cf02();
        let all = |event: CombatEvent, want: &[CueId]| {
            assert_eq!(cues_from_combat_event(&event), want, "global {event:?}");
            assert_eq!(
                cues_from_combat_event_cf02(&event, on),
                want,
                "overlay {event:?}"
            );
        };
        let gate = |state: GateState| CombatEvent::GateState {
            tick: 1,
            state: state.code(),
        };
        let support = |state: SupportState| CombatEvent::SupportState {
            tick: 1,
            state: state.code(),
        };
        all(gate(GateState::Warning), &[CueId::Warning]);
        all(gate(GateState::Down), &[CueId::HeavyPropCrash]);
        all(
            CombatEvent::GateHit { tick: 1, by: 0 },
            &[CueId::HeavyPropCrash],
        );
        all(support(SupportState::Broken), &[CueId::WallBreak]);
        // Silent on purpose: the gate's moving states, the support's damage (AUD3-Q1)
        // and the lever or latch trigger.
        for silent in [
            gate(GateState::Raised),
            gate(GateState::Descending),
            gate(GateState::Ascending),
            support(SupportState::Intact),
            support(SupportState::Damaged),
            CombatEvent::GateTriggered {
                tick: 1,
                by: 0,
                device: 0,
            },
        ] {
            all(silent, &[]);
        }
    }

    /// AUD3-AD5: the warren and yard events (rats, swarm, guard, clutch, the Bard's
    /// fuse and burst, the Chopper's engine and crash) sound as the inventory says,
    /// under the global map and the overlay (the yard and the warren are overlay
    /// rooms; the Blast, the heavy defeat and the clutch's break are the overlay's).
    #[test]
    fn audio_03_the_warren_and_yard_events_sound_as_the_inventory_says() {
        use crate::bomb_lobber::{CHOPPER_ID_BASE, YardAct};
        use crate::party::HeroId;
        use crate::swarmer::{CLUTCH_ID_BASE, GUARD_ID_BASE, RAT_ID_BASE, SWARMER_ID_BASE};
        let on = cf02();
        let swarm = |act| CombatEvent::Swarm {
            tick: 1,
            enemy: RAT_ID_BASE,
            act,
        };
        let yard = |act| CombatEvent::Yard {
            tick: 1,
            enemy: CHOPPER_ID_BASE,
            act,
        };
        let both = |event: CombatEvent, want: &[CueId]| {
            assert_eq!(cues_from_combat_event(&event), want, "global {event:?}");
            assert_eq!(
                cues_from_combat_event_cf02(&event, on),
                want,
                "overlay {event:?}"
            );
        };
        // Rats, swarmers, the guard and the clutch (one `Swarm` event family).
        both(
            swarm(SwarmAct::Tell {
                target: HeroId::Carl,
            }),
            &[CueId::Warning],
        );
        both(swarm(SwarmAct::Strike), &[CueId::EnemyBodyCollision]);
        both(
            swarm(SwarmAct::Hit { hp_left: 1 }),
            &[CueId::EnemyHitReaction],
        );
        both(
            swarm(SwarmAct::GuardWallImpact { x: 0 }),
            &[CueId::EnemyWallSlam],
        );
        for silent in [
            SwarmAct::Scatter { from_x: 0 },
            SwarmAct::Regroup,
            SwarmAct::Stun,
            SwarmAct::ClutchSpawn { ordinal: 1 },
        ] {
            both(swarm(silent), &[]);
        }
        // The Bard (tell, wall impact, hit) and the Chopper (tell, ram, crash).
        both(
            yard(YardAct::Tell {
                target: HeroId::Carl,
            }),
            &[CueId::Warning],
        );
        both(
            yard(YardAct::RamHit {
                target: HeroId::Carl,
            }),
            &[CueId::EnemyBodyCollision],
        );
        both(
            yard(YardAct::Hit { hp_left: 1 }),
            &[CueId::EnemyHitReaction],
        );
        both(
            yard(YardAct::BardWallImpact { x: 0 }),
            &[CueId::EnemyWallSlam],
        );
        both(
            yard(YardAct::Crash { x: 0, solid: 1 }),
            &[CueId::HeavyPropCrash],
        );
        // The Bard's fuse (the throw) and the Chopper's engine (the charge, the creep)
        // have no fitting file: silent (AUD3-Q2, AUD3-Q3).
        for silent in [
            YardAct::Throw { ordinal: 1 },
            YardAct::Charge { target_x: 0 },
            YardAct::Creep,
            YardAct::BombReturned { player: 0 },
        ] {
            both(yard(silent), &[]);
        }
        // The bomb's burst is the `Blast` of the overlay (the yard runs under it).
        assert_eq!(
            cues_from_combat_event_cf02(&CombatEvent::Blast { tick: 1, charge: 0 }, on),
            [CueId::BlastDetonation]
        );
        // Defeats: the guard and the Chopper are heavy, the clutch's break is the wall break
        // and a swarmer or rat falls through the ordinary rule (routine force: silent).
        let defeat = |target, force| CombatEvent::EnemyDefeated {
            tick: 1,
            target,
            cause: crate::combat::DefeatCause::Melee,
            force,
            instigator: Some(0),
        };
        for (target, want) in [
            (GUARD_ID_BASE, &[CueId::EnemyDefeatHeavy][..]),
            (CHOPPER_ID_BASE, &[CueId::EnemyDefeatHeavy][..]),
            (CLUTCH_ID_BASE, &[CueId::WallBreak][..]),
            (SWARMER_ID_BASE, &[][..]),
            (RAT_ID_BASE, &[][..]),
        ] {
            assert_eq!(
                cues_from_combat_event_cf02(&defeat(target, ForceTier::Routine), on),
                want,
                "defeat of {target}"
            );
        }
    }

    /// AUD3-AD5: the card offer plays the pickup chirp (a presentation event, not a
    /// combat event), which resolves to the owner-supplied file, sits on the sfx bus,
    /// takes no transient voice and never ducks the music. The choice has no cue
    /// (the room relaunches on confirm, AUD3-AD6).
    #[test]
    fn audio_03_the_card_offer_plays_the_pickup_chirp() {
        assert_eq!(cues_from_card_offer(), [CueId::UiPickup]);
        assert!(!CueId::UiPickup.is_major_contact());
        assert!(!CueId::UiPickup.ducks_music());
        assert!(!CueId::UiPickup.is_cf02());
        let bank = bank();
        for style in [StyleBank::Arcade, StyleBank::Cinematic, StyleBank::Hybrid] {
            assert_eq!(
                bank.cue_assets(CueId::UiPickup, style),
                ["sfx/ui_pickup_synth.ogg"]
            );
        }
        // No combat event ever emits it.
        let sample = sample_events();
        assert!(
            sample
                .iter()
                .all(|e| !cues_from_combat_event(e).contains(&CueId::UiPickup))
        );
        // A chirp plays with two hit transients sounding and takes none of their voices.
        let mut limiter = CueLimiter::new(2);
        assert!(limiter.try_acquire(CueId::PlayerKickHitConfirmed, 0.0, 0.5));
        assert!(limiter.try_acquire(CueId::HeavyPropCrash, 0.0, 0.5));
        assert!(limiter.try_acquire(CueId::UiPickup, 0.1, 0.4));
        assert!(!limiter.try_acquire(CueId::WallBreak, 0.1, 0.5));
    }

    /// AUD3-AD5: the two-transient cap and the siren's own limiter still hold for the
    /// new gate cues: a gate landing and a support break on top of a hit confirm are
    /// capped at two, and a gate warning arriving with a boss tell is one siren.
    #[test]
    fn audio_03_the_caps_still_limit_the_new_cues() {
        let mut limiter = CueLimiter::new(2);
        assert!(limiter.try_acquire(CueId::PlayerKickHitConfirmed, 0.0, 0.5));
        assert!(limiter.try_acquire(CueId::HeavyPropCrash, 0.0, 0.5), "gate");
        assert!(
            !limiter.try_acquire(CueId::WallBreak, 0.0, 0.5),
            "a support break over two transients is dropped"
        );
        assert!(
            limiter.try_acquire(CueId::Warning, 0.0, 0.5),
            "the gate warning is not a transient"
        );
        assert!(
            !limiter.try_acquire(CueId::Warning, 0.1, 0.5),
            "a boss tell while the gate warning plays is dropped"
        );
    }

    fn table() -> RoomAudioTable {
        RoomAudioTable::load(&resolve_pack()).expect("the committed room table loads")
    }

    fn resolve_pack() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(PACK_DIR)
    }

    /// AUD2-AD5. Each Floor 1 room is a relaunch of the scene binary, so a room
    /// transition is the next process starting its table row. This test proves
    /// only the pure function that compares two rows ([`RoomAudio::transition`])
    /// against the committed table: a changed loop emits its command, an
    /// unchanged loop emits nothing, an ended loop emits a stop. It does not play
    /// anything and does not drive a relaunch.
    #[test]
    fn audio_02_room_audio_transition_emits_only_the_changed_loops() {
        let t = table();
        let chase = t.room("act1_chase").unwrap();
        let shore = t.room("act1_shore").unwrap();
        let guild = t.room("act1_guild").unwrap();
        let refuge = t.room("rest_refuge").unwrap();
        let hoarder = t.room("hoarder").unwrap();
        assert_eq!(chase.music, Some(MusicState::Chase));
        // chase to shore: the music changes (and the bed starts).
        assert_eq!(
            chase.transition(shore),
            [
                AudioCommand::Music(MusicState::Tension),
                AudioCommand::Ambience(AmbienceState::Ventilation)
            ]
        );
        // shore to guild: the same loops, no command.
        assert!(shore.transition(guild).is_empty());
        // guild to the refuge: the music ends, the bed is the same.
        assert_eq!(guild.transition(refuge), [AudioCommand::StopMusic]);
        // the refuge to the Hoarder: a music loop starts, the bed is the same.
        assert_eq!(
            refuge.transition(hoarder),
            [AudioCommand::Music(MusicState::Gym)]
        );
        // A launch starts from nothing: both commands, always.
        assert_eq!(
            chase.commands(),
            [
                AudioCommand::Music(MusicState::Chase),
                AudioCommand::StopAmbience
            ]
        );
    }

    /// AUD2-AD3: chase music in the chase rooms, gym music in the boss rooms,
    /// a bed and no music in the rest rooms.
    #[test]
    fn audio_02_the_table_puts_each_state_where_the_brief_says() {
        let t = table();
        for room in ["act1_chase", "dozer"] {
            assert_eq!(
                t.room(room).unwrap().music,
                Some(MusicState::Chase),
                "{room}"
            );
        }
        for room in ["hoarder", "juicer", "bos"] {
            assert_eq!(t.room(room).unwrap().music, Some(MusicState::Gym), "{room}");
        }
        // AUDIO-03: the warren and the yard (ENEMY-1, ENEMY-2) are Combat rooms with the bed.
        for room in ["warren", "yard"] {
            let row = t.room(room).unwrap();
            assert_eq!(row.music, Some(MusicState::Combat), "{room}");
            assert_eq!(row.ambience, Some(AmbienceState::Ventilation), "{room}");
        }
        for room in ["rest_refuge", "rest_camp", "rest_aftermath"] {
            let row = t.room(room).unwrap();
            assert_eq!(row.music, None, "{room}");
            // AUD2-AD7: the same bed in all three rest rooms.
            assert_eq!(row.ambience, Some(AmbienceState::Ventilation), "{room}");
        }
    }

    #[test]
    fn audio_02_a_room_without_a_row_keeps_the_legacy_music() {
        let t = table();
        assert_eq!(
            room_initial_commands(Some(&t), None, true),
            [
                AudioCommand::Music(MusicState::Combat),
                AudioCommand::Ambience(AmbienceState::Ventilation)
            ]
        );
        assert_eq!(
            room_initial_commands(Some(&t), Some("not_a_room"), false),
            [
                AudioCommand::Music(MusicState::Tension),
                AudioCommand::Ambience(AmbienceState::Ventilation)
            ]
        );
        assert_eq!(
            room_initial_commands(None, Some("corral"), false)[0],
            AudioCommand::Music(MusicState::Tension)
        );
        assert_eq!(
            room_initial_commands(Some(&t), Some("corral"), false)[0],
            AudioCommand::Music(MusicState::Combat)
        );
        assert!(
            RoomAudioTable::from_json(r#"{"rooms":{"x":{"music":"Nope","ambience":null}}}"#)
                .is_err()
        );
    }
}
