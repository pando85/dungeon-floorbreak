//! CAMPAIGN-SAVE-01 (ADR-0013): the save and `--continue`, exercised as separate processes of
//! the real `floor01_scene` binary. Every test works in a scratch directory under the cargo
//! target directory and points `XDG_DATA_HOME` and `HOME` at it: nothing ever touches a real data
//! directory, and the assertions prove that a scripted run leaves the default directory empty.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use dungeon_floorbreak::campaign_save::{self, CampaignSave, GameplayFlags, SLOT_FILE};
use dungeon_floorbreak::f01_late::Manifest;
use dungeon_floorbreak::f01_run::{
    AudienceCarry, BoundaryKind, FLAG_REWARDS, RunBoundary, RunTally, relaunch_argv, stage_exit,
};
use dungeon_floorbreak::rewards::cards::HumanSlots;
use dungeon_floorbreak::rewards::snapshot::RewardSnapshot;
use dungeon_floorbreak::rewards::stage::FLOOR_F01;
use dungeon_floorbreak::story_unlock::LedgerSnapshot;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("campaign-save-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Run the binary with `args`, the data home and `HOME` pointed at `home` and the save switch
/// removed from the environment (so only the program's own rules protect the directory).
fn run(args: &[String], home: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_floor01_scene"))
        .args(args)
        .current_dir(root())
        .env("XDG_DATA_HOME", home)
        .env("HOME", home)
        .env("FLOORBREAK_AUDIO", "off")
        .env_remove("FLOORBREAK_SAVE")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the floor01_scene binary runs")
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The last `COMBAT_STATE ... hash=` of a smoke, the room's state after its 600 scripted ticks.
fn state_hash(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .rfind(|l| l.starts_with("COMBAT_STATE"))
        .and_then(|l| l.split_whitespace().find(|w| w.starts_with("hash=")))
        .map(str::to_owned)
}

/// The reward state after the first `rooms` rooms of the run, the first card of every offer taken.
fn walked(manifest: &Manifest, rooms: usize, ledger: &LedgerSnapshot) -> RewardSnapshot {
    let held: Vec<(u8, String)> = ledger
        .held
        .iter()
        .map(|h| (h.hero, h.capability.clone()))
        .collect();
    let mut snap = RewardSnapshot::fresh(FLOOR_F01);
    for (i, row) in manifest.rooms.iter().take(rooms).enumerate() {
        let tick = 600 + 60 * i as u64;
        let exit = stage_exit(&snap, &row.id, &held, HumanSlots::SOLO, tick).unwrap();
        snap = match exit.prompt {
            Some(prompt) if i + 1 < manifest.rooms.len() => {
                prompt.resolve(&prompt.first_card()).unwrap()
            }
            _ => exit.after,
        };
    }
    snap
}

/// What the run hands on when it enters `manifest.rooms[at]`: the story ledger (empty before the
/// Hoarder, her defeat ledger from the Hoarder on), the tally, the audience (live after the
/// corral) and the reward state.
fn boundary_before(manifest: &Manifest, at: usize, hoarder_ledger: &LedgerSnapshot) -> RunBoundary {
    let id = manifest.rooms[at].id.as_str();
    let index = |room: &str| manifest.rooms.iter().position(|r| r.id == room).unwrap();
    let ledger = if at >= index("hoarder") {
        hoarder_ledger.clone()
    } else {
        LedgerSnapshot {
            version: dungeon_floorbreak::story_unlock::SNAPSHOT_VERSION,
            held: Vec::new(),
            receipts: Vec::new(),
        }
    };
    RunBoundary {
        kind: BoundaryKind::RoomEntry,
        room: id.to_owned(),
        rewards: Some(walked(manifest, at, &ledger)),
        ledger: Some(ledger),
        tally: RunTally {
            rooms: at as u32,
            ticks: 3_600 * at as u64,
            deaths: u32::from(at > 6),
            restarts: u32::from(at > 11) * 2,
        },
        audience: (at > index("corral"))
            .then(|| AudienceCarry::from_counts([(4_200, 5_100), (3_900, 4_400)])),
    }
}

const BASE: [&str; 6] = [
    "floor01_scene",
    "--scene",
    "f01_late",
    "--f01-run",
    "--headless-floor01-smoke",
    "--no-save",
];

/// `continue_parity`: for every listed room, the state hash after the smoke's 600 ticks of a fixed
/// scripted input is identical when the room is launched by `relaunch_argv` and by `--continue`
/// from a save written at that boundary. The save travels through the real file.
#[test]
fn continue_parity() {
    let manifest = Manifest::load(root()).unwrap();
    let hoarder_ledger = dungeon_floorbreak::f01_late_fixtures::hoarder_defeat(root())
        .unwrap()
        .snapshot()
        .unwrap();
    let home = scratch("parity-home");
    let mut agree = 0;
    for (at, row) in manifest.rooms.iter().enumerate() {
        let boundary = boundary_before(&manifest, at, &hoarder_ledger);
        // The relaunch route: the arguments the previous room's exit would have built.
        let base = strings(&BASE);
        let mut relaunch = relaunch_argv(
            &base,
            &row.id,
            boundary.ledger.as_ref(),
            boundary.tally,
            boundary.audience,
        );
        relaunch.extend([
            FLAG_REWARDS.to_owned(),
            boundary.rewards.as_ref().unwrap().encode_carry(),
        ]);
        let by_relaunch = run(&relaunch[1..], &home);
        let out = text(&by_relaunch.stdout);
        let hash = state_hash(&out);
        assert!(
            by_relaunch.status.success() && hash.is_some(),
            "{}: the relaunch route failed: {}",
            row.id,
            text(&by_relaunch.stderr)
        );
        // The continue route: the same boundary through the slot file.
        let dir = scratch(&format!("parity-{at}"));
        let save = CampaignSave::at_boundary(&boundary, GameplayFlags::standard());
        campaign_save::write_slot(&dir, &save, true).unwrap();
        let mut resume = strings(&BASE);
        resume.extend(strings(&[
            "--continue",
            "--save-dir",
            dir.to_str().unwrap(),
        ]));
        let by_continue = run(&resume[1..], &home);
        let resumed = text(&by_continue.stdout);
        assert!(
            by_continue.status.success(),
            "{}: --continue failed: {}",
            row.id,
            text(&by_continue.stderr)
        );
        assert!(
            resumed.contains(&format!(
                "CAMPAIGN_CONTINUE kind=room_entry room={}",
                row.id
            )),
            "{}: {resumed}",
            row.id
        );
        assert_eq!(
            state_hash(&resumed),
            hash,
            "{}: the state hashes differ",
            row.id
        );
        // Not only the hash: the room's whole report is the relaunched room's.
        let report = |s: &str| {
            s.lines()
                .filter(|l| !l.starts_with("CAMPAIGN_CONTINUE"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(
            report(&resumed),
            report(&out),
            "{}: the reports differ",
            row.id
        );
        // `--continue` only reads: the slot is as it was written.
        assert_eq!(entries(&dir), [SLOT_FILE]);
        agree += 1;
        println!(
            "CONTINUE_PARITY {}/{} room={} {} status=ok",
            at + 1,
            manifest.rooms.len(),
            row.id,
            hash.unwrap()
        );
    }
    println!("CONTINUE_PARITY {agree}/{} agree", manifest.rooms.len());
    assert_eq!(agree, manifest.rooms.len());
    // Nothing of this wrote to the (redirected) default directory.
    assert!(entries(&home).is_empty());
}

/// A scripted run never writes a save, whatever else it is given, and never touches the default
/// directory (the data home is a scratch directory that must stay empty).
#[test]
fn scripted_runs_leave_the_default_save_directory_empty() {
    let home = scratch("scripted-home");
    for args in [
        strings(&[
            "--headless-floor01-smoke",
            "--scene",
            "f01_late",
            "--f01-run",
            "--f01-room",
            "act1_chase",
        ]),
        strings(&[
            "--headless-floor01-smoke",
            "--scene",
            "f01_late",
            "--f01-run",
            "--f01-room",
            "bos",
        ]),
        strings(&["--headless-floor01-smoke", "--demo", "--autopilot"]),
        strings(&[
            "--headless-floor01-smoke",
            "--fixture",
            "cp01_single_goblin",
        ]),
    ] {
        let out = run(&args, &home);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        assert!(
            !text(&out.stdout).contains("CAMPAIGN_SAVE"),
            "{args:?} reported a save"
        );
    }
    assert!(
        entries(&home).is_empty(),
        "a scripted run wrote {:?}",
        entries(&home)
    );
}

/// A scripted `--continue` without `--save-dir` is refused before it reads anything: it never
/// reads the default directory, not even one that holds a save.
#[test]
fn a_scripted_continue_never_reads_the_default_directory() {
    let home = scratch("default-dir-home");
    let save_dir = campaign_save::dir_from(Some(home.clone().into()), None).unwrap();
    let manifest = Manifest::load(root()).unwrap();
    let ledger = LedgerSnapshot {
        version: dungeon_floorbreak::story_unlock::SNAPSHOT_VERSION,
        held: Vec::new(),
        receipts: Vec::new(),
    };
    let save = CampaignSave::at_boundary(
        &boundary_before(&manifest, 1, &ledger),
        GameplayFlags::standard(),
    );
    campaign_save::write_slot(&save_dir, &save, true).unwrap();
    let mut args = strings(&BASE);
    args.push("--continue".to_owned());
    let out = run(&args[1..], &home);
    assert_eq!(out.status.code(), Some(2));
    let err = text(&out.stderr);
    assert!(
        err.contains("never reads the default save directory"),
        "{err}"
    );
    assert!(!text(&out.stdout).contains("CAMPAIGN_CONTINUE"));
}

/// `--continue` on a missing, damaged or newer slot: a missing slot starts a new run (and says so);
/// the others are refused with one line, exit 2, and the file is never touched.
#[test]
fn continue_refuses_what_it_cannot_resume_and_never_overwrites_it() {
    let home = scratch("refuse-home");
    let continue_in = |dir: &Path| {
        let mut args = strings(&BASE);
        args.extend(strings(&[
            "--continue",
            "--save-dir",
            dir.to_str().unwrap(),
        ]));
        run(&args[1..], &home)
    };
    // No slot: a new run from the first room.
    let empty = scratch("refuse-none");
    let out = continue_in(&empty);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("no campaign save; starting a new run"));
    assert!(text(&out.stdout).contains("F01_LATE_ENTRY room=act1_chase"));
    assert!(entries(&empty).is_empty());
    // Damaged, newer and unresolvable slots.
    let manifest = Manifest::load(root()).unwrap();
    let ledger = LedgerSnapshot {
        version: dungeon_floorbreak::story_unlock::SNAPSHOT_VERSION,
        held: Vec::new(),
        receipts: Vec::new(),
    };
    let good = CampaignSave::at_boundary(
        &boundary_before(&manifest, 3, &ledger),
        GameplayFlags::standard(),
    )
    .to_json();
    let removed_room = good.replace("\"room\": \"corral\"", "\"room\": \"a_room_since_removed\"");
    assert_ne!(removed_room, good);
    let cases = [
        ("truncated", good[..good.len() / 2].to_owned(), "damaged"),
        ("bad json", "{ nope".to_owned(), "damaged"),
        (
            "newer",
            good.replace("\"version\": 1,", "\"version\": 99,"),
            "newer than this build",
        ),
        (
            "unknown capability",
            good.replace(
                "\"held\": []",
                "\"held\": [{\"hero\": 0, \"capability\": \"no_such_capability\"}]",
            ),
            "ledger",
        ),
        ("unlisted room", removed_room, "not listed"),
    ];
    for (what, body, fragment) in cases {
        let dir = scratch(&format!("refuse-{}", what.replace(' ', "-")));
        std::fs::write(dir.join(SLOT_FILE), &body).unwrap();
        let out = continue_in(&dir);
        let err = text(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{what}: {err}");
        assert!(err.contains(fragment), "{what}: {err}");
        assert_eq!(err.trim().lines().count(), 1, "{what}: one line: {err:?}");
        assert!(
            !text(&out.stdout).contains("F01_LATE_ENTRY"),
            "{what} started a run"
        );
        // Never overwritten, never replaced by a new run: the file is byte for byte as it was.
        assert_eq!(
            std::fs::read_to_string(dir.join(SLOT_FILE)).unwrap(),
            body,
            "{what}"
        );
        assert_eq!(entries(&dir), [SLOT_FILE], "{what}");
    }
}

/// A `floor_complete` save resumes to the floor-end facts (no room is launched).
#[test]
fn continue_on_a_finished_floor_shows_the_floor_end_facts() {
    let home = scratch("done-home");
    let dir = scratch("done-dir");
    let manifest = Manifest::load(root()).unwrap();
    let ledger = LedgerSnapshot {
        version: dungeon_floorbreak::story_unlock::SNAPSHOT_VERSION,
        held: Vec::new(),
        receipts: Vec::new(),
    };
    let mut boundary = boundary_before(&manifest, manifest.rooms.len() - 1, &ledger);
    boundary.kind = BoundaryKind::FloorComplete;
    boundary.tally.rooms = manifest.rooms.len() as u32;
    boundary.rewards = Some(walked(&manifest, manifest.rooms.len(), &ledger));
    let save = CampaignSave::at_boundary(&boundary, GameplayFlags::standard());
    campaign_save::write_slot(&dir, &save, true).unwrap();
    let mut args = strings(&BASE);
    args.extend(strings(&[
        "--continue",
        "--save-dir",
        dir.to_str().unwrap(),
    ]));
    let out = run(&args[1..], &home);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        stdout.contains("CAMPAIGN_CONTINUE kind=floor_complete room=bos"),
        "{stdout}"
    );
    assert!(stdout.contains("FLOOR 1 CLEARED (saved)"), "{stdout}");
    assert!(!stdout.contains("F01_LATE_ENTRY"));
}

/// `continue_parity` where the relaunch carries **no** ledger (`carry_for` returns `None`): the
/// TEST LOADOUT and a story room with no snapshot. The save stores the ledger as absent and
/// `--continue` passes no `--f01-carry`, exactly as the relaunch does.
#[test]
fn continue_parity_without_a_carry() {
    let manifest = Manifest::load(root()).unwrap();
    let hoarder_ledger = dungeon_floorbreak::f01_late_fixtures::hoarder_defeat(root())
        .unwrap()
        .snapshot()
        .unwrap();
    let home = scratch("nocarry-home");
    let mut checked = 0;
    for (room, loadout) in [
        ("act1_shore", "story"),
        ("hoarder", "story"),
        ("juicer", "story"),
        ("juicer", "all"),
        ("bos", "all"),
    ] {
        let at = manifest.rooms.iter().position(|r| r.id == room).unwrap();
        let mut boundary = boundary_before(&manifest, at, &hoarder_ledger);
        boundary.ledger = None;
        let mut base = strings(&BASE);
        let mut flags = GameplayFlags::standard();
        if loadout == "all" {
            base.extend(strings(&["--f01-loadout", "all"]));
            flags.loadout = "all".to_owned();
        }
        let mut relaunch = relaunch_argv(&base, room, None, boundary.tally, boundary.audience);
        relaunch.extend([
            FLAG_REWARDS.to_owned(),
            boundary.rewards.as_ref().unwrap().encode_carry(),
        ]);
        assert!(!relaunch.iter().any(|a| a == "--f01-carry"));
        let by_relaunch = run(&relaunch[1..], &home);
        assert!(
            by_relaunch.status.success(),
            "{room}: {}",
            text(&by_relaunch.stderr)
        );
        let dir = scratch(&format!("nocarry-{room}-{loadout}"));
        let save = CampaignSave::at_boundary(&boundary, flags);
        assert_eq!(save.campaign.ledger, None);
        campaign_save::write_slot(&dir, &save, true).unwrap();
        let mut resume = base.clone();
        resume.extend(strings(&[
            "--continue",
            "--save-dir",
            dir.to_str().unwrap(),
        ]));
        let by_continue = run(&resume[1..], &home);
        assert!(
            by_continue.status.success(),
            "{room}: {}",
            text(&by_continue.stderr)
        );
        let (a, b) = (text(&by_relaunch.stdout), text(&by_continue.stdout));
        assert!(state_hash(&a).is_some());
        assert_eq!(state_hash(&b), state_hash(&a), "{room} {loadout}");
        let report = |s: &str| {
            s.lines()
                .filter(|l| !l.starts_with("CAMPAIGN_CONTINUE"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(report(&b), report(&a), "{room} {loadout}");
        checked += 1;
    }
    println!("CONTINUE_PARITY_NO_CARRY {checked}/5 agree");
    assert!(entries(&home).is_empty());
}

/// A live `--continue` (no scripted flag) with saving off never reads the default save directory:
/// it is refused before any read, even when that directory holds a save, and `--save-dir` lifts it.
#[test]
fn a_live_continue_with_saving_off_needs_a_save_dir() {
    let home = scratch("live-off-home");
    let default_dir = campaign_save::dir_from(Some(home.clone().into()), None).unwrap();
    let manifest = Manifest::load(root()).unwrap();
    let ledger = LedgerSnapshot {
        version: dungeon_floorbreak::story_unlock::SNAPSHOT_VERSION,
        held: Vec::new(),
        receipts: Vec::new(),
    };
    let save = CampaignSave::at_boundary(
        &boundary_before(&manifest, 1, &ledger),
        GameplayFlags::standard(),
    );
    campaign_save::write_slot(&default_dir, &save, true).unwrap();
    let before = std::fs::read_to_string(default_dir.join(SLOT_FILE)).unwrap();
    let live = strings(&[
        "--scene",
        "f01_late",
        "--f01-run",
        "--continue",
        "--no-audio",
    ]);
    // `--no-save`, and the environment switch, each refuse.
    let mut no_save = live.clone();
    no_save.push("--no-save".to_owned());
    let mut off = Command::new(env!("CARGO_BIN_EXE_floor01_scene"));
    off.args(&live)
        .current_dir(root())
        .env("XDG_DATA_HOME", &home)
        .env("HOME", &home)
        .env("FLOORBREAK_SAVE", "off")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    for out in [run(&no_save, &home), off.output().unwrap()] {
        assert_eq!(out.status.code(), Some(2), "{}", text(&out.stderr));
        assert!(
            text(&out.stderr).contains("never reads the default save directory"),
            "{}",
            text(&out.stderr)
        );
        assert!(!text(&out.stdout).contains("CAMPAIGN_CONTINUE"));
    }
    assert_eq!(
        std::fs::read_to_string(default_dir.join(SLOT_FILE)).unwrap(),
        before
    );
}

/// Evidence helper (ignored; run by `scripts/make_ext2a_evidence.sh`): writes a live-style slot
/// into `CAMPAIGN_SAVE_EVIDENCE_DIR` through the same functions the binary's save points call
/// (`CampaignSave::at_boundary` and `write_slot`): the first write of a new run, a later write
/// of the same run, then a second new run that moves the slot to the one backup. It prints the
/// file names after each step, never a path.
#[test]
#[ignore = "evidence helper: needs CAMPAIGN_SAVE_EVIDENCE_DIR"]
fn write_the_evidence_slot() {
    let dir = PathBuf::from(
        std::env::var_os("CAMPAIGN_SAVE_EVIDENCE_DIR").expect("CAMPAIGN_SAVE_EVIDENCE_DIR"),
    );
    let manifest = Manifest::load(root()).unwrap();
    let hoarder_ledger = dungeon_floorbreak::f01_late_fixtures::hoarder_defeat(root())
        .unwrap()
        .snapshot()
        .unwrap();
    let at = |room: &str| manifest.rooms.iter().position(|r| r.id == room).unwrap();
    for (step, room, new_run) in [
        ("first write of a new run", "ring_split", true),
        ("later write of the same run", "rest_camp", false),
        ("second new run", "warren", true),
    ] {
        let boundary = boundary_before(&manifest, at(room), &hoarder_ledger);
        let save = CampaignSave::at_boundary(&boundary, GameplayFlags::standard());
        campaign_save::write_slot(&dir, &save, new_run).unwrap();
        println!(
            "EVIDENCE_SAVE step={step:?} room={room} files={:?}",
            entries(&dir)
        );
    }
    // The slot holds the last write, the backup the one before it.
    let slot = campaign_save::read_slot(&dir).unwrap().unwrap().save;
    assert_eq!(slot.position.room, "warren");
    assert_eq!(slot.tally().unwrap().rooms as usize, at("warren"));
}
