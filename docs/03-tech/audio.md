# Audio integration (AUDIO-01, AUDIO-02)

Decision record: [ADR-0008](../05-decisions/ADR-0008-audio.md). Asset pack and its own docs: `assets/audio/floor01/` (`docs/README.md`, `AUDIO_DIRECTION.md`, `REVIEW_SCORECARD.md`). The pack docs name a franchise title and fan-layer characters; that stays in the asset docs and in `cue_map.json` data only.

## Layers

| Layer | File | Notes |
| --- | --- | --- |
| Domain (headless, no Bevy audio types) | `src/audio.rs` | Cue ids, music/ambience states, gameplay-event to cue translation, cue bank, settings, variant RNG, voice cap, music duck. |
| Data | `assets/audio/floor01/cue_map.json`, `docs/audio_events.json`, `docs/asset_manifest.json` | `cue_map.json` maps the IP-neutral ids to the pack's event ids. Swap the right-hand side to re-skin. |
| Bevy adapter | `src/audio_adapter.rs` | `FloorAudioPlugin`, `AudioQueue`. Loads the Ogg files, plays one-shots and loops, applies bus gains and the duck. |

## What emits what

| Gameplay event | Cue |
| --- | --- |
| `CombatEvent::MoveStarted` (every swing, hit or miss; jab, haymaker and push kick all use the kick whoosh until punch audio exists) | `PlayerKickSwing` |
| `CombatEvent::Hit` (only a verified hit from `resolve_strike`) | `PlayerKickHitConfirmed` (ducks music) and `EnemyHitReaction` |
| Bomb destroys a timber barrier in the prototype world (`World::timbers_broken_last_step`) | `WallBreak` |
| Floor 1 scene start | music `Tension` (no fixture) or `Combat` (fixture), ambience `Ventilation`; a Floor 1 run room plays its row of `room_audio.json` instead (AUDIO-02) |

The table above is the AUDIO-01 base. AUDIO-02 added the hooks and the per-room music below; the inventory there is the full map of what sounds and what does not.

## AUDIO-02: hooks, per-room music and the inventory

AUDIO-02 hooks the cues AUDIO-01 defined but left silent, using events that already exist (AUD2-AD3; no sim event was added, and the adapter never writes the sim, AUD2-AD4). Rights (AUD2-AD1): only the owner-supplied pack is used; no audio was generated, downloaded or synthesized. Where no file fits, the closest existing cue is reused or the event stays silent and the gap is listed below.

**Per-room music and ambience.** `assets/audio/floor01/room_audio.json` maps each of the 18 run rooms (the `f01_late` manifest ids) to a music state and an ambience state (or `null`). A room is one launch of the scene binary, so the room transition is the next launch starting its row; `RoomAudio::transition` (a pure comparison of two rows, used by its test only and by any future in-process transition; each room is a relaunch, so nothing drives it at runtime) emits only what changes, and `AudioCommand::StopMusic` / `StopAmbience` end a loop a room does not have. A scene with no row (every non-run scene) keeps the legacy music: Combat with a fixture, else Tension, over the vent bed. The music change is a cut to the new loop (no crossfade yet); the hit duck still applies. Adopted defaults (AUD2-AD3a, data, changeable without code): chase rooms `Chase` (`act1_chase`, `dozer`, no bed under the chase), boss rooms and the gym-like rooms (`hoarder`, `trog_strength`, `juicer`, `mastery`, `bos`) `Gym`, the other fight rooms `Combat`, `act1_shore` and `act1_guild` `Tension`, and the rest rooms (`rest_refuge`, `rest_camp`, `rest_aftermath`) no music with only a bed (AUD2-AD7: all three use the same `Ventilation` bed).

**Event hooks added** (the global map, so the cf02 overlay falls back to them too; the overlay's own causes are unchanged):

| Cue | New sources |
| --- | --- |
| `EnemyBodyCollision` | `BodyContact`, `WallSlam` and `RamBonk` (global map; under cf02 the wall slam and the ram keep `EnemyWallSlam`), `Dozer::WheelHit`, `Trog::Strike`, `Tuskling::KickContact`, and the `HeroHurt` sourced by the pile boss or a Tuskling (the pile's and the Tuskling's own `Strike` events fire at attack start, hit or miss, so they stay silent) |
| `HeavyPropCrash` | `BossStrike` (pound, second pound), `Dozer::BarrierImpact` and `Dozer::Stunned`, `PileBoss::Jammed`, `Trog::BenchSmash` |
| `WallBreak` | `Dozer::TimberSmashed` |
| `Warning` | `Dozer::Rumble` and `Dozer::ChargeTell`, `PileBoss::Tell`, `Trog::Tell`, `Tuskling::TellStart`, `RotProvoked` (the existing boss, prop, llama and rush tells stay) |
| `EnemyHitReaction` | `EnvironmentHurt` (only the acid patch emits it; steam and the wheel hurt through other events) |
| music `Chase`, `Gym`; ambience `Gym` | the per-room table above |

**AUD2-AD6 (orchestrator, replaces the cap rule of AUD2-AD3):** `Warning` has its own one-voice limiter (`CueLimiter`), separate from the two-voice cap of the contact transients. A tell is never dropped because hits are sounding, a siren never takes a voice from a hit confirm, and a second warning that arrives while one plays is dropped (the newer one).

### Inventory (AUD2-AD2)

Status: **hooked** (sounds now), **hook now** (done in AUDIO-02), **no fitting cue** (silent on purpose or no file; the gap is listed). Unless noted, events sound the same in every room (cf02 overlay rooms and the two boss rooms).

| Item | Status | Cue or reason |
| --- | --- | --- |
| Cue `PlayerKickSwing` | hooked | `MoveStarted` |
| Cue `PlayerKickHitConfirmed`, `EnemyHitReaction` | hooked | `Hit` (cf02: punch and stomp variants) |
| Cue `EnemyBodyCollision` | hook now | see the table above |
| Cue `WallBreak` | hooked | bomb on timber, `ShoreBroken`, `BossCrash`, `PropPhase` venting or broken, `Dozer::TimberSmashed` |
| Cue `HeavyPropCrash` | hook now | `ShoreLanded`, `RackLanded`, `PropPhase::Landed`, plus the table above |
| Cue `Warning` | hook now | see the table above |
| Music `Tension`, `Combat` | hooked | the room table |
| Music `Chase` | hook now | `act1_chase`, `dozer` |
| Music `Gym` | hook now | boss rooms and gym-like rooms |
| Ambience `Ventilation` | hooked | most rooms |
| Ambience `Gym` | hook now | `trog_strength`, `mastery` |
| `MoveStarted`, `Hit`, `EnemyDefeated` | hooked | swing, confirm and reaction; heavy or catastrophic defeat under cf02 plays `EnemyDefeatHeavy` |
| Death finishes (exploded, burned, dissolved) | no fitting cue | the finish art is silent; the defeat uses the hit and the heavy defeat cue only (AUD2-Q4) |
| `GoblinContact`, `BodyContact`, `WallSlam`, `RamBonk` | hooked | body collision (wall slam under cf02) |
| `ShoreHit`, `ShoreTripped`, `GoblinReaction` | no fitting cue | covered by the hit cues |
| `ShoreBroken`, `ShoreLanded` | hooked | wall break, heavy crash |
| `GoblinTell`, `GoblinSwing`, `GoblinInterrupted` | no fitting cue | every goblin tells constantly; a siren per tell would drown the mix (silent on purpose) |
| `LlamaTell`, `LlamaRushTell` | hooked | `Warning` (cf02 overlay rooms only) |
| `LlamaSpit`, `LlamaInterrupted`, `LlamaRushCommit` | no fitting cue | silent |
| `LlamaRushEnd` | hooked | wall slam or body collision (cf02) |
| `Blast` | hooked in cf02 rooms | `BlastDetonation`; the two boss rooms run without the overlay, so a blast there is silent (AUD2-Q5) |
| `BossEngaged`, `BossPhase`, `BossSelfHurt` | no fitting cue | the phase roar's `BossTell` already warns; the music carries the room |
| `BossTell` | hooked | `Warning` |
| `BossStrike` | hook now | heavy crash for the pounds, silent for charge and roar |
| `BossCrash`, `BossHurt` | hooked | wall break, hit reaction |
| `RackArmed`, `RackHit`, `RackDropped` | no fitting cue | silent; `RackLanded` is hooked |
| `PropHit`, `PropPhase` | hooked | clank, warning, wall break, heavy crash |
| Steam (`PropPhase::Warning`, `Venting`) | hooked | warning, wall break (nearest); no hiss file (AUD2-Q3) |
| Acid and slime (`EnvironmentHurt`, `EnvironmentKill`) | hook now | hit reaction on acid damage (the only source of `EnvironmentHurt`); no sizzle file (AUD2-Q3) |
| Wheel (`Dozer::WheelHit`) | hook now | body collision |
| Dozer (`Rumble`, `ChargeTell`, `BarrierImpact`, `Stunned`, `TimberSmashed`) | hook now | warning, heavy crash, wall break; the chase is the room music |
| Dozer other sub-events (`Emerged`, `BandChanged`, `Brake*`, `Clang`, `Glance`, `Charge*`, `Pocket`, `Wedged`, rescue) | no fitting cue | silent |
| Shutter warning and closing | no fitting cue | no combat event exists (the shutter's phase is env state; AUD2-Q1) |
| Ring waves | no fitting cue | no wave event exists (AUD2-Q2) |
| `PileBoss`, `Trog`, `Tuskling` | hook now | tells warn, a troglodyte strike or a kicked Tuskling's contact collides, the pile's and Tuskling's landed blows collide through their `HeroHurt`, a jam or bench smash crashes; the pile's and Tuskling's `Strike` events (attack start, hit or miss) and other acts are silent |
| `RotProvoked` | hook now | `Warning` |
| `EnvironmentKill` | no fitting cue | the `EnemyDefeated` of the same kill sounds |
| `HeroHurt` (from the pile boss or a Tuskling: hooked, body collision), other `HeroHurt`, `HeroDefeated`, `Restart`, `Respawn` | no fitting cue | the pack has no hero voice or hurt sound (AUD2-Q3) |
| `DonutGlance`, `Mana`, `HeroEvaded`, `EvadeArmed`, `Special*`, `Blink*`, `Charge*` (thrown), `ChargeChained` | no fitting cue | silent; the pack has no whoosh, blink or throw sound |
| `CapabilityGranted`, locks, `LedgerFact` | no fitting cue | `ui_pickup_synth.ogg`, `donut_warning_hiss_sketch.ogg` and `mongo_chirp_sketch.ogg` are in the pack but have no cue id (AUD2-Q6) |
| Room clear panel, floor exit | no fitting cue | no combat event; the run layer sounds nothing (AUD2-Q6) |
| Rest rooms | hook now | no music, an ambience bed |

### Gaps and open questions (AUD2-Q*)

- **AUD2-Q1** Shutter warning: the shutter's phases are env state, not combat events. Hooking it needs a new event (a sim change) or the adapter reading env state; left out.
- **AUD2-Q2** Ring waves: no event exists; left out.
- **AUD2-Q3** No hero hurt or defeat sound, no steam hiss or acid sizzle file. The owner supplies any new audio.
- **AUD2-Q4** The death finishes have no dedicated sound.
- **AUD2-Q5** The boss rooms run without the cf02 overlay, so a blast there is silent (the overlay cues are cf02-only by design and a test pins it).
- **AUD2-Q6** Three pack files (`ui_pickup_synth`, `donut_warning_hiss_sketch`, `mongo_chirp_sketch`) have no cue id; grants, room clear and the floor exit sound nothing. Adding cue ids would edit the pack's event data.
- **AUD2-Q7** The chase music starts with the room, not at the dozer's emergence; a within-room music change on a boss phase is not wired.

No audio capture exists for AUDIO-02 (nothing can be captured headless); the tests assert cue ids and the table, not sound. Listening is the owner's review.

## cf02 cue overlay (CF02-AUDIO, COMBAT-FUN-02 Q24, Q27, Q36)

Under `--cf02` (every `cf02_*` fixture too) `cues_from_combat_event_cf02` replaces the global event-to-cue map when `cf02_rules`, `q24_cue_overlay` and `q36_cue_overlay` are all on; with any off it **is** the global map (DEMO-01's cues plus the AUDIO-02 hooks). The five new cue ids are not in `CueId::ALL`, `cue_map.json`, `audio_events.json` or `asset_manifest.json`; they live in `assets/audio/floor01/cf02/` (`cue_map_cf02.json`, `docs/audio_events_cf02.json`, `docs/asset_manifest_cf02.json`, `docs/QA_REPORT.md`, `docs/README.md`, `sfx/`, `previews/`). The cue bank reads the overlay files always (data only), but nothing emits an overlay cue unless `cf02_rules` is on.

| Cause (event) | Cue under the overlay | New file |
| --- | --- | --- |
| Jab or haymaker hit (`Hit`) | `PlayerPunchHitConfirmed` + `EnemyHitReaction` (was the kick confirm) | `cf02_punch_hit_01..03` |
| Stomp or dive-stomp hit (`Hit`) | `PlayerStomp` (the design's `CarlStomp`, IP-neutral id) + `EnemyHitReaction` | `cf02_stomp_01..03` |
| Kicked flier meets a solid (`WallSlam`) | `EnemyWallSlam` | `cf02_wall_slam_01..03` |
| Charge detonates (`Blast`) | `BlastDetonation` | `cf02_blast_01..03` |
| Defeat with heavy or catastrophic force (`EnemyDefeated`) | `EnemyDefeatHeavy` | `cf02_defeat_heavy_01..03` |
| Push kick, follow-through, air kick (`Hit`); any swing (`MoveStarted`) | `PlayerKickHitConfirmed`, `PlayerKickSwing` (reused) | none |
| Body contact and bowling (`BodyContact`) | `EnemyBodyCollision` (reused) | none |
| Block landing (`ShoreLanded`) | `HeavyPropCrash` (reused, as in DEMO-01) | none |
| Llama tell (`LlamaTell`, tick 0; Q27) | `Warning` (reused) | none |

The five cues are major contact transients under the pack's rule (at most two overlap; the pack mixer value, the overlay's `max_concurrent_major_transients` and the Q24 knob all read 2, and a test pins them equal); the punch and the stomp duck the music like the kick confirm. No reaction or voice cue exists. A dive that lands without hitting is silent (the simulation emits no landing event and this PR adds none); an air kick or a dive's start plays the existing swing whoosh.

**Provenance.** The five cues are original deterministic DSP made by `scripts/author_cf02_audio.py` (seeded noise and damped sinusoids, encoded with ffmpeg libvorbis in bit-exact mode, so the generator reproduces the committed files), the same kind of material as the Floor 01 pack. The pack's own generator source is not in the repository (see the ADR); this one is. No recording, sample, third-party or generated-model audio and no voice. Structural QA only; the owner listens on real speakers (design section 8, item 3). Nothing here is approved audio.

## Controls and switches

- `--no-audio` (both binaries) or `FLOORBREAK_AUDIO=off`: no sound, no audio device. Screenshot, reference-frame and perf runs (`--freeze`, `--capture-*`, `--reference-frame`, `--perf-frames`) are silent automatically. The headless smokes never create an app.
- Style bank (changes the hit-confirm impacts): `FLOORBREAK_AUDIO_STYLE=arcade|cinematic|hybrid` (default `hybrid`), `--audio-style <name>` on `floor01_scene`, or **F9** in the window to cycle arcade, cinematic, hybrid. The active bank is printed as `AUDIO_STYLE <name>`.
- **F10** mutes and unmutes everything (prints `AUDIO_MUTE`).
- Volumes (linear, 0 to 2): `FLOORBREAK_VOLUME_MASTER`, `_MUSIC`, `_AMBIENCE`, `_SFX`. Defaults: music 0.8, ambience 0.5, sfx 1.0, master 1.0. `FLOORBREAK_AUDIO_SEED` seeds the variant picker.

Try it from the repository root:

```bash
cargo run --bin floor01_scene -- --fixture cp01_kick --manual
FLOORBREAK_AUDIO_STYLE=arcade cargo run --bin floor01_scene -- --fixture cp01_two_hits
```

## Rules the code keeps

- Presentation only: the simulation only pushes commands; nothing is read back, hashed or replayed. Variant choice uses a presentation RNG, never the gameplay RNG.
- At most 2 overlapping major contact transients (hit-confirm, body collision, wall break, heavy crash); extra ones are dropped, not queued.
- Music duck on a verified hit: about 3.2 dB (from the pack mixer), 150 ms (clamped to 100-180 ms), 40 ms release.
- With no audio device, one-shots that never get a sink are despawned after about 1 s (Bevy 0.20 would otherwise keep them forever). F10 mute also silences effects already playing.
- Music and ambience loop; a music state change cuts to the new loop (no crossfade yet). A room's table row picks the loops at launch.

## Tests

- `src/audio.rs` unit tests: cue emission for swing, miss, verified hit, contacts and a real bomb wall break; every combat fixture checked for one swing cue per move and one confirm per real hit; settings, RNG, voice cap, duck.
- `tests/audio_assets.rs`: every cue, state and style bank resolves to an existing Ogg; all 38 manifest assets exist with matching sha256 and none is unlisted; mixer values; engine cue names are IP-neutral.
- CF02-AUDIO: `src/audio.rs` tests pin overlay-off equals the global map for every event, each Q24 cause's own cue and the reuse map, the overlay files and the 2-transient limit, that no simulation file names the audio module, and that the real `cf02_*` fixtures sound the new cues; `tests/audio_assets.rs` pins the overlay manifest (15 files, sha256, provenance fields, nothing unlisted) and IP-neutral ids; `python3 scripts/author_cf02_audio.py --check` verifies the committed files against the manifest.
- AUDIO-02: `src/audio.rs` tests pin each new hook's cue from a synthetic event under the global map and the overlay, the warning's own one-voice limiter (a warning plays with two hit transients sounding), what `RoomAudio::transition` emits between two rows (a pure function; each room is a relaunch, so no playback or relaunch is exercised), the table's placement and the legacy fallback; `tests/audio_assets.rs` pins that the room table covers exactly the 18 run rooms.
- Audio itself cannot be asserted headless. Listening is a human review; use `assets/audio/floor01/docs/REVIEW_SCORECARD.md`.
