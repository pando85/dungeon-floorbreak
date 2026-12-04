//! ENVR-01: the `room_layout_rules` test (all 20 rooms of the Floor 1 run against LR-1..LR-12 and the checked-in
//! baseline) and the planted-violation unit tests of each rule.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::env_kit::{EnvKit, IRect, PieceDef, load_contract};
use crate::env_layout::*;
use crate::lighting::MAX_LIGHTS;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

const TERRAIN: &str = "assets/source/terrain/floor01";
const RULES: &str = "assets/data/floor01/room_layout_v1.json";
const BASELINE: &str = "docs/evidence/envr-01/baseline_violations.txt";

/// The kit contract files (stem, relative path), sorted.
fn contract_files() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(root().join(TERRAIN))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            let stem = name.strip_suffix(".json")?.to_owned();
            (stem.starts_with("floor01_") && stem.ends_with("_kit"))
                .then(|| (stem, format!("{TERRAIN}/{name}")))
        })
        .collect();
    out.sort();
    out
}

/// Every piece definition of every kit contract (the extends chain merged), by id.
fn piece_defs() -> BTreeMap<String, PieceDef> {
    let mut out = BTreeMap::new();
    for (_, rel) in contract_files() {
        let c = load_contract(root(), &rel).unwrap_or_else(|e| panic!("{rel}: {e}"));
        for p in c.pieces {
            out.entry(p.id.clone()).or_insert(p);
        }
    }
    out
}

/// The ids of the pieces each contract defines itself (not the extends chain), by file stem.
fn own_pieces() -> BTreeMap<String, Vec<String>> {
    contract_files()
        .into_iter()
        .map(|(stem, rel)| {
            let v: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(root().join(rel)).unwrap()).unwrap();
            let ids = v["pieces"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| p["id"].as_str().unwrap().to_owned())
                        .collect()
                })
                .unwrap_or_default();
            (stem, ids)
        })
        .collect()
}

fn ir(r: crate::camera_lab::room::IRect) -> IRect {
    IRect {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
    }
}

fn sidecar_of(e: &crate::encounter::Encounter) -> Sidecar {
    Sidecar {
        exit: Some(ir(e.exit)),
        protected_spawn: Some(ir(e.protected_spawn)),
        doors: e
            .props
            .iter()
            .filter(|p| p.kind == crate::encounter::PropKind::Shutter)
            .map(|p| ir(p.target))
            .collect(),
        hazards: e
            .hazards
            .iter()
            .map(|h| ir(h.spec.telegraph_rect))
            .collect(),
        spawn_xs: e.roster.iter().map(|r| r.x).collect(),
    }
}

/// A room of the run as built: id, kit, sidecar and the layouts the build handed to the loader.
type BuiltRoom = (
    &'static str,
    EnvKit,
    Sidecar,
    Vec<(String, crate::env_kit::Layout)>,
);

/// The finished kit and the sidecar of each of the 20 rooms of the run, built through the room's own launch
/// (so the room's dressing is applied), in run order. Records the composed layouts when `capture` is set.
fn room_kits() -> Vec<BuiltRoom> {
    use crate::f01_act1::Act1Room;
    use crate::f01_late::Manifest;
    use crate::f01_rest::RestRoom;
    use crate::f01_ring::RingRoom;
    use crate::f01_trog::TrogRoom;
    let r = root();
    let mut out = Vec::new();
    macro_rules! room {
        ($id:expr, $launch:expr) => {{
            crate::env_kit::capture::start();
            let run = $launch.unwrap_or_else(|e| panic!("{}: {e}", $id));
            let side = sidecar_of(&run.loaded.encounter);
            out.push(($id, run.kit, side, crate::env_kit::capture::take()));
        }};
    }
    macro_rules! boss {
        ($id:expr, $launch:expr) => {{
            crate::env_kit::capture::start();
            let kit = $launch.unwrap_or_else(|e| panic!("{}: {e}", $id));
            out.push((
                $id,
                kit,
                Sidecar::default(),
                crate::env_kit::capture::take(),
            ));
        }};
    }
    room!("act1_chase", crate::f01_act1::launch(r, Act1Room::Chase));
    room!("act1_shore", crate::f01_act1::launch(r, Act1Room::Shore));
    room!("act1_guild", crate::f01_act1::launch(r, Act1Room::Guild));
    room!("corral", crate::f01_corral::launch(r));
    room!("rest_refuge", crate::f01_rest::launch(r, RestRoom::Refuge));
    room!("warren", crate::f01_warren::launch(r));
    room!("hoarder", crate::f01_hoarder::launch(r));
    room!("boiler", crate::f01_boiler::launch(r));
    room!("dozer", crate::f01_dozer::launch(r));
    room!("yard", crate::f01_yard::launch(r));
    room!("hazards", crate::f01_hazards::launch(r));
    room!("ring_court", crate::f01_ring::launch(r, RingRoom::Court));
    room!("ring_split", crate::f01_ring::launch(r, RingRoom::Split));
    room!("rest_camp", crate::f01_rest::launch(r, RestRoom::Camp));
    room!("trog_run", crate::f01_trog::launch(r, TrogRoom::Run));
    room!(
        "trog_strength",
        crate::f01_trog::launch(r, TrogRoom::Strength)
    );
    boss!("juicer", crate::boss_scene::load_arena(r));
    room!(
        "rest_aftermath",
        crate::f01_rest::launch(r, RestRoom::Aftermath)
    );
    room!("mastery", crate::f01_mastery::launch(r));
    boss!("bos", crate::boss_scene::load_ball_arena_dressed(r));
    // The list is the run: it must be the manifest's rooms in the manifest's order.
    let manifest = Manifest::load(r).expect("the f01_late manifest loads");
    let ids: Vec<&str> = manifest.rooms.iter().map(|row| row.id.as_str()).collect();
    let ours: Vec<&str> = out.iter().map(|(id, ..)| *id).collect();
    assert_eq!(
        ids, ours,
        "room_kits() must list every room of the run, in order"
    );
    out
}

/// The contract file (relative path) of each `kit_id`.
fn contract_paths() -> BTreeMap<String, String> {
    contract_files()
        .into_iter()
        .map(|(_, rel)| {
            let v: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(root().join(&rel)).unwrap()).unwrap();
            (v["kit_id"].as_str().unwrap().to_owned(), rel)
        })
        .collect()
}

/// Writes `<room>.layout.json` for every room: the composed layout the game builds (tile ids, piece
/// placements and parallax strips) and the contract it was built with, for the pixel half of LR-7.
fn dump_layouts(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let paths = contract_paths();
    for (id, kit, _side, built) in room_kits() {
        let (kit_id, layout) = built
            .iter()
            .rev()
            .find(|(_, l)| l.pixel_size == [kit.width, kit.height])
            .unwrap_or_else(|| {
                panic!(
                    "{id}: no captured layout of {}x{} among {:?}",
                    kit.width,
                    kit.height,
                    built
                        .iter()
                        .map(|(k, l)| (k, &l.layout_id, l.pixel_size))
                        .collect::<Vec<_>>()
                )
            });
        let placements = |list: &Vec<crate::env_kit::PiecePlacement>| {
            list.iter()
                .map(|p| {
                    let mut o = serde_json::json!({"piece": p.piece, "x": p.x, "y": p.y});
                    if let Some(f) = p.frame_offset {
                        o["frame_offset"] = f.into();
                    }
                    o
                })
                .collect::<Vec<_>>()
        };
        let value = serde_json::json!({
            "format": "env-kit-layout-v2",
            "room": id,
            "layout_id": layout.layout_id,
            // The default composition merges the catacomb and opening contracts under the catacomb's
            // `kit_id`; the opening contract extends the catacomb one, so it is the file that has them all.
            "kit_contract": if kit_id == "floor01_catacomb" { &paths["floor01_opening"] } else { &paths[kit_id] },
            "pixel_size": layout.pixel_size,
            "grid_size": layout.grid_size,
            "base_walk_line_y": layout.base_walk_line_y,
            "tile_layers": layout.tile_layers,
            "piece_layers": layout.piece_layers.iter().map(|(k, v)| (k.clone(), placements(v))).collect::<BTreeMap<_, _>>(),
            // What the engine draws on the backwall decal layer after the ENV-FIX-01 clip: the atlas
            // sub-rect of each part and where it lands. The pixel check composes these, not the placements.
            "decal_draws": kit.pieces.iter().filter(|p| p.layer == "backwall_decal").map(|p| serde_json::json!({
                "piece": p.piece, "x": p.x, "y": p.y, "rect": [p.rect.x, p.rect.y, p.rect.w, p.rect.h],
            })).collect::<Vec<_>>(),
            "parallax_layers": layout.parallax_layers.iter().map(|(k, p)| (k.clone(), serde_json::json!({"piece": p.piece, "x_origin": p.x_origin, "y": p.y}))).collect::<BTreeMap<_, _>>(),
        });
        std::fs::write(
            dir.join(format!("{id}.layout.json")),
            serde_json::to_string(&value).unwrap(),
        )
        .unwrap();
    }
}

fn rules() -> RulesFile {
    let text = std::fs::read_to_string(root().join(RULES)).expect("room_layout_v1.json exists");
    RulesFile::from_json(&text).expect("room_layout_v1.json parses")
}

/// The composed layout of every room of the run, in run order.
fn run_layouts() -> Vec<RoomLayout> {
    let defs = piece_defs();
    room_kits()
        .into_iter()
        .map(|(id, kit, side, _)| {
            RoomLayout::from_kit(id, &kit, &defs, &side).unwrap_or_else(|e| panic!("{e}"))
        })
        .collect()
}

/// Every violation of the 20 rooms, as the lines of the baseline file, sorted.
fn run_violations(rules: &RulesFile, layouts: &[RoomLayout]) -> Vec<Violation> {
    let own = own_pieces();
    assert_eq!(
        rules
            .rooms
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        layouts.iter().map(|l| l.room.as_str()).collect::<Vec<_>>(),
        "room_layout_v1.json lists the 20 rooms of the run, in order"
    );
    let mut allowed: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    for r in &rules.rooms {
        allowed
            .entry(r.zone)
            .or_insert_with(|| rules.allowed(r.zone, &own).unwrap());
    }
    let mut out = Vec::new();
    for (i, l) in layouts.iter().enumerate() {
        let room = &rules.rooms[i];
        let prev = i
            .checked_sub(1)
            .and_then(|j| rules.rooms[j].landmark.as_deref());
        let next = rules.rooms.get(i + 1).and_then(|r| r.landmark.as_deref());
        out.extend(check_room(
            l,
            &RoomCheck {
                rules,
                room,
                allowed: &allowed[&room.zone],
                neighbour_landmarks: [prev, next],
            },
        ));
    }
    out
}

fn baseline_lines() -> Vec<String> {
    std::fs::read_to_string(root().join(BASELINE))
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The baseline comparison as a multiset: two identical violations are two lines and need two fixes.
/// Returns the lines that happen more often than the baseline lists them, and the lines the baseline lists
/// more often than they happen (each with its surplus count when it is more than one).
fn compare_baseline(base: &[String], now: &[String]) -> (Vec<String>, Vec<String>) {
    let tally = |lines: &[String]| {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for l in lines {
            *m.entry(l.clone()).or_default() += 1;
        }
        m
    };
    let (base, now) = (tally(base), tally(now));
    let surplus = |a: &BTreeMap<String, usize>, b: &BTreeMap<String, usize>| -> Vec<String> {
        a.iter()
            .filter_map(|(k, n)| {
                let extra = n.saturating_sub(b.get(k).copied().unwrap_or(0));
                match extra {
                    0 => None,
                    1 => Some(k.clone()),
                    _ => Some(format!("{k}  (x{extra})")),
                }
            })
            .collect()
    };
    (surplus(&now, &base), surplus(&base, &now))
}

/// ENVR-01: the composed layout of the 20 rooms of the run against LR-1..LR-12. Report mode: the
/// baseline (`docs/evidence/envr-01/baseline_violations.txt`) lists the known violations, one line each
/// (`room rule piece x y reason`); the test fails on a violation that is not in the baseline and on a
/// baseline line that no longer happens, so the baseline only shrinks (a re-layout slice removes its rooms
/// on purpose, with `ENVR_UPDATE_BASELINE=1 cargo test --lib room_layout_rules`).
///
/// `ENVR_DUMP_DIR=<dir>` also writes each room's composed layout as `<room>.layout.json` for
/// `scripts/check_room_apertures.py` (the pixel half of LR-7).
#[test]
fn room_layout_rules() {
    let rules = rules();
    if let Ok(dir) = std::env::var("ENVR_DUMP_DIR") {
        dump_layouts(Path::new(&dir));
    }
    let layouts = run_layouts();
    let found: Vec<String> = run_violations(&rules, &layouts)
        .iter()
        .map(ToString::to_string)
        .collect();
    if std::env::var("ENVR_UPDATE_BASELINE").is_ok() {
        let mut text = found.join("\n");
        text.push('\n');
        std::fs::create_dir_all(root().join(BASELINE).parent().unwrap()).unwrap();
        std::fs::write(root().join(BASELINE), text).unwrap();
        return;
    }
    let (new, gone) = compare_baseline(&baseline_lines(), &found);
    assert!(
        new.is_empty() && gone.is_empty(),
        "room layout rules: {} new violation(s) (fix them or, for a known defect, add the line), \
         {} baseline line(s) that no longer happen (remove them: the baseline only shrinks)\nNEW:\n{}\nGONE:\n{}",
        new.len(),
        gone.len(),
        new.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        gone.iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    );
}

// ------------------------------------------------------------------------------ planted violations

/// A 640 px room (walking line 580, ceiling slab, end walls, backwall rows 2..35 everywhere) with no
/// pieces: the base of every planted layout.
fn base() -> RoomLayout {
    let mut l = RoomLayout::empty("plant", 640, 672, 580);
    l.solids = vec![
        IRect {
            x: 0,
            y: 0,
            w: 640,
            h: 32,
        },
        IRect {
            x: 0,
            y: 32,
            w: 16,
            h: 560,
        },
        IRect {
            x: 624,
            y: 32,
            w: 16,
            h: 560,
        },
        IRect {
            x: 16,
            y: 580,
            w: 608,
            h: 12,
        },
        IRect {
            x: 0,
            y: 592,
            w: 640,
            h: 80,
        },
    ];
    l.drawn_solids = l.solids.clone();
    for r in 2..36 {
        for c in 1..39 {
            l.backwall[r * l.cols + c] = true;
        }
    }
    l
}

#[allow(clippy::too_many_arguments)]
fn put(
    l: &mut RoomLayout,
    layer: &str,
    piece: &str,
    anchor: Anchor,
    (x, y, w, h): (i32, i32, i32, i32),
    structural: bool,
    edge_ok: bool,
) -> usize {
    let index = l.placements.iter().filter(|p| p.layer == layer).count();
    l.placements.push(Placement {
        layer: layer.to_owned(),
        piece: piece.to_owned(),
        index,
        rect: IRect { x, y, w, h },
        anchor,
        structural,
        edge_ok,
        has_light: false,
    });
    l.placements.len() - 1
}

/// An ENV-01 ground bay: pier, ring (with its window) and pier at bay origin (`x0`, `y0`).
fn bay(l: &mut RoomLayout, x0: i32, y0: i32) -> usize {
    put(
        l,
        "structure",
        "pier_l",
        Anchor::Wall,
        (x0, y0, 72, 272),
        true,
        false,
    );
    let ring = put(
        l,
        "structure",
        "arch_ring_a",
        Anchor::Wall,
        (x0 + 16, y0, 272, 144),
        true,
        false,
    );
    put(
        l,
        "structure",
        "pier_r",
        Anchor::Wall,
        (x0 + 224, y0, 80, 272),
        true,
        false,
    );
    l.windows.push(Window {
        owner: ring,
        arc: (x0 + 16 + 136, y0 + 134, 96),
        rect: IRect {
            x: x0 + 16 + 40,
            y: y0 + 134,
            w: 192,
            h: 122,
        },
        bounds: IRect {
            x: x0 + 16 + 40,
            y: y0 + 38,
            w: 192,
            h: 218,
        },
    });
    // The composer clears the backwall inside the window.
    let w = l.windows.last().unwrap().clone();
    for r in 0..l.rows {
        for c in 0..l.cols {
            if w.contains_cell(c as i32 * 16, r as i32 * 16, 16) {
                l.backwall[r * l.cols + c] = false;
            }
        }
    }
    ring
}

fn room_rules(backdrop: &str) -> RoomRules {
    RoomRules {
        id: "plant".to_owned(),
        zone: 1,
        backdrop: backdrop.to_owned(),
        landmark: None,
        landmark_note: "none".to_owned(),
        foreground_min: 1.0,
        edge_continues: vec![],
        unlit_exempt: false,
        parallax_far: None,
        parallax_mid: None,
    }
}

fn count(v: &[Violation], rule: &str) -> usize {
    v.iter().filter(|x| x.rule == rule).count()
}

#[test]
fn lr1_a_floor_piece_must_stand_on_the_deck_and_a_floating_pipe_collar_is_reported() {
    let mut bad = base();
    put(
        &mut bad,
        "prop",
        "pipe_collar_floor",
        Anchor::Floor,
        (692, 506, 32, 8),
        false,
        false,
    );
    assert_eq!(count(&lr1_anchored(&bad), "LR-1"), 1);
    let mut good = base();
    put(
        &mut good,
        "prop",
        "pipe_collar_floor",
        Anchor::Floor,
        (192, 560, 32, 20),
        false,
        false,
    );
    // A candle on a desk: it rests on another floor piece.
    put(
        &mut good,
        "prop",
        "refuge_desk",
        Anchor::Floor,
        (272, 554, 56, 26),
        false,
        false,
    );
    put(
        &mut good,
        "prop",
        "refuge_candle_flame",
        Anchor::Floor,
        (311, 552, 3, 4),
        false,
        false,
    );
    assert!(lr1_anchored(&good).is_empty(), "{:?}", lr1_anchored(&good));
}

#[test]
fn lr1_ceiling_wall_hang_span_and_free_pieces_need_their_support() {
    let mut l = base();
    // ceiling: top on the slab underside (32) passes, top at 100 fails
    put(
        &mut l,
        "prop",
        "ceil_ok",
        Anchor::Ceiling,
        (100, 32, 32, 8),
        false,
        false,
    );
    put(
        &mut l,
        "prop",
        "ceil_bad",
        Anchor::Ceiling,
        (200, 100, 32, 8),
        false,
        false,
    );
    // wall: on backwall passes, hanging off the wall region (a cell outside the backwall) fails
    put(
        &mut l,
        "prop",
        "wall_ok",
        Anchor::Wall,
        (300, 200, 16, 56),
        false,
        false,
    );
    put(
        &mut l,
        "prop",
        "wall_bad",
        Anchor::Wall,
        (600, 200, 32, 56),
        false,
        false,
    );
    // hang: a chain from the ceiling to a weight passes, a weight alone fails
    put(
        &mut l,
        "prop",
        "chain",
        Anchor::Hang,
        (400, 32, 8, 64),
        false,
        false,
    );
    put(
        &mut l,
        "prop",
        "weight_ok",
        Anchor::Hang,
        (396, 96, 16, 16),
        false,
        false,
    );
    put(
        &mut l,
        "prop",
        "weight_bad",
        Anchor::Hang,
        (500, 200, 16, 16),
        false,
        false,
    );
    // free is only for decals and parallax
    put(
        &mut l,
        "prop",
        "free_bad",
        Anchor::Free,
        (100, 300, 16, 16),
        false,
        false,
    );
    let bad: Vec<String> = lr1_anchored(&l).iter().map(|x| x.piece.clone()).collect();
    assert_eq!(bad, ["ceil_bad", "wall_bad", "weight_bad", "free_bad"]);
}

#[test]
fn lr1_a_pipe_run_must_end_on_a_wall_pier_or_collar() {
    // A horizontal run that stops in the air, with a vertical drop that ends 40 px above its collar.
    let mut bad = base();
    for k in 0..4 {
        put(
            &mut bad,
            "prop",
            "pipe_h",
            Anchor::Span,
            (64 + k * 16, 48, 16, 16),
            false,
            false,
        );
    }
    assert_eq!(
        count(&lr1_anchored(&bad), "LR-1"),
        2,
        "both free ends of the run are reported"
    );
    // The same run from the left end wall to a pier on the right: both ends held.
    let mut good = base();
    for k in 0..4 {
        put(
            &mut good,
            "prop",
            "pipe_h",
            Anchor::Span,
            (16 + k * 16, 48, 16, 16),
            false,
            false,
        );
    }
    put(
        &mut good,
        "structure",
        "pier_l",
        Anchor::Wall,
        (80, 32, 72, 272),
        true,
        false,
    );
    assert!(lr1_anchored(&good).is_empty(), "{:?}", lr1_anchored(&good));
}

#[test]
fn lr2_a_structural_piece_is_not_cut_by_the_room_edge_or_a_soffit_unless_the_side_continues() {
    let mut l = base();
    put(
        &mut l,
        "structure",
        "arch_ring_a",
        Anchor::Wall,
        (-40, 100, 272, 144),
        true,
        false,
    );
    let r = room_rules("BD-GALLERY");
    assert!(
        lr2_whole(&l, &r)
            .iter()
            .any(|v| v.reason == "cut by the left room edge")
    );
    let mut continues = r.clone();
    continues.edge_continues = vec![Side::Left];
    assert!(
        lr2_whole(&l, &continues)
            .iter()
            .all(|v| v.reason != "cut by the left room edge"),
        "the place continues past the left edge"
    );
    // An edge_ok run may leave the room.
    let mut run = base();
    put(
        &mut run,
        "structure",
        "ring_soffit",
        Anchor::Ceiling,
        (-16, 32, 32, 16),
        true,
        true,
    );
    assert!(lr2_whole(&run, &r).is_empty());
    // A soffit drawn across an arch cuts it (the half-arches of ring_split); a whole arch is fine.
    let mut cut = base();
    bay(&mut cut, 16, 304);
    put(
        &mut cut,
        "structure",
        "ring_soffit",
        Anchor::Ceiling,
        (0, 336, 640, 16),
        true,
        true,
    );
    assert!(
        lr2_whole(&cut, &r)
            .iter()
            .any(|v| v.piece == "arch_ring_a" && v.reason.contains("cut by ring_soffit"))
    );
    let mut whole = base();
    bay(&mut whole, 16, 304);
    assert!(
        lr2_whole(&whole, &r).is_empty(),
        "{:?}",
        lr2_whole(&whole, &r)
    );
}

#[test]
fn lr3_arch_bays_share_a_pitch_fit_the_walls_and_stay_in_the_tier_limit() {
    let rules = rules();
    let gallery = room_rules("BD-GALLERY");
    // Two bays 336 apart in a 1024 px room (walls at 16 and 1008): centred they leave 176 px each side.
    let mut off = RoomLayout::empty("plant", 1024, 672, 580);
    bay(&mut off, 160, 304);
    bay(&mut off, 496, 304);
    assert_eq!(
        count(&lr3_arch_rhythm(&off, &rules, &gallery), "LR-3"),
        1,
        "unequal end margins"
    );
    let mut centred = RoomLayout::empty("plant", 1024, 672, 580);
    bay(&mut centred, 192, 304);
    bay(&mut centred, 528, 304);
    assert_eq!(
        lr3_arch_rhythm(&centred, &rules, &gallery),
        vec![],
        "pitch 336, margins 176 and 176"
    );
    // A third bay at another pitch breaks the rhythm.
    let mut uneven = RoomLayout::empty("plant", 1280, 672, 580);
    bay(&mut uneven, 160, 304);
    bay(&mut uneven, 496, 304);
    bay(&mut uneven, 864, 304);
    assert!(
        lr3_arch_rhythm(&uneven, &rules, &gallery)
            .iter()
            .any(|v| v.reason.contains("different bay pitches"))
    );
    // Two upper tiers over a gallery are one too many; an interior allows none.
    let mut tiers = RoomLayout::empty("plant", 1024, 672, 580);
    for y0 in [304, 32] {
        bay(&mut tiers, 192, y0);
        bay(&mut tiers, 528, y0);
    }
    assert!(
        lr3_arch_rhythm(&tiers, &rules, &gallery).is_empty(),
        "one upper tier is allowed"
    );
    assert!(
        lr3_arch_rhythm(&tiers, &rules, &room_rules("BD-INTERIOR"))
            .iter()
            .any(|v| v.reason.contains("upper arch tiers"))
    );
    // A bay narrower than 304 px.
    let mut narrow = RoomLayout::empty("plant", 640, 672, 580);
    put(
        &mut narrow,
        "structure",
        "pier_l",
        Anchor::Wall,
        (100, 304, 72, 272),
        true,
        false,
    );
    put(
        &mut narrow,
        "structure",
        "pier_r",
        Anchor::Wall,
        (260, 304, 80, 272),
        true,
        false,
    );
    assert!(
        lr3_arch_rhythm(&narrow, &rules, &gallery)
            .iter()
            .any(|v| v.reason.contains("a bay 240 px wide"))
    );
}

#[test]
fn lr4_a_room_has_exactly_one_tall_lit_landmark_that_is_not_its_neighbours() {
    let mut r = room_rules("BD-GALLERY");
    let none = lr4_one_landmark(&base(), &r, [None, None]);
    assert_eq!(count(&none, "LR-4"), 1, "no landmark declared");
    r.landmark = Some("hearth".to_owned());
    let mut l = base();
    l.lights.push(LightPoint { x: 300, y: 500 });
    put(
        &mut l,
        "prop",
        "hearth",
        Anchor::Floor,
        (260, 480, 80, 100),
        false,
        false,
    );
    assert_eq!(
        lr4_one_landmark(&l, &r, [None, None]),
        vec![],
        "tall, in view, lit"
    );
    // Placed twice, too short, out of view, unlit, and the neighbour's landmark.
    let mut twice = l.clone();
    put(
        &mut twice,
        "prop",
        "hearth",
        Anchor::Floor,
        (100, 480, 80, 100),
        false,
        false,
    );
    assert!(
        lr4_one_landmark(&twice, &r, [None, None])[0]
            .reason
            .contains("placed 2 times")
    );
    let mut small = base();
    small.lights.push(LightPoint { x: 300, y: 540 });
    put(
        &mut small,
        "prop",
        "hearth",
        Anchor::Floor,
        (260, 540, 80, 40),
        false,
        false,
    );
    assert!(
        lr4_one_landmark(&small, &r, [None, None])[0]
            .reason
            .contains("40 px tall, at least 96")
    );
    let mut far = RoomLayout::empty("plant", 2048, 672, 580);
    far.lights.push(LightPoint { x: 1800, y: 540 });
    put(
        &mut far,
        "prop",
        "hearth",
        Anchor::Floor,
        (1760, 480, 80, 100),
        false,
        false,
    );
    assert!(
        lr4_one_landmark(&far, &r, [None, None])[0]
            .reason
            .contains("outside the first view")
    );
    let mut dark = base();
    put(
        &mut dark,
        "prop",
        "hearth",
        Anchor::Floor,
        (260, 480, 80, 100),
        false,
        false,
    );
    assert!(
        lr4_one_landmark(&dark, &r, [None, None])[0]
            .reason
            .contains("no light within 160 px")
    );
    assert!(
        lr4_one_landmark(&l, &r, [Some("hearth"), None])[0]
            .reason
            .contains("previous or the next")
    );
}

#[test]
fn lr5_foreground_is_enough_small_narrow_in_the_actor_band_and_off_the_gameplay_rects() {
    let r = room_rules("BD-GALLERY");
    let bare = lr5_foreground(&base(), &r);
    assert_eq!(count(&bare, "LR-5"), 1, "no foreground at all");
    let mut good = base();
    put(
        &mut good,
        "foreground",
        "post",
        Anchor::Floor,
        (300, 500, 16, 80),
        false,
        true,
    );
    assert_eq!(lr5_foreground(&good, &r), vec![]);
    let mut wide = base();
    put(
        &mut wide,
        "foreground",
        "rubble_a",
        Anchor::Floor,
        (300, 552, 64, 32),
        false,
        true,
    );
    assert!(
        lr5_foreground(&wide, &r)[0]
            .reason
            .contains("inside the actor band")
    );
    let mut huge = base();
    put(
        &mut huge,
        "foreground",
        "wall",
        Anchor::Floor,
        (100, 40, 400, 100),
        false,
        true,
    );
    assert!(
        lr5_foreground(&huge, &r)
            .iter()
            .any(|v| v.reason.contains("percent of a 640x360 view"))
    );
    let mut over = base();
    over.keep_clear.push(KeepClear {
        kind: "exit",
        rect: IRect {
            x: 296,
            y: 480,
            w: 40,
            h: 100,
        },
    });
    put(
        &mut over,
        "foreground",
        "post",
        Anchor::Floor,
        (300, 500, 16, 80),
        false,
        true,
    );
    assert!(
        lr5_foreground(&over, &r)[0]
            .reason
            .contains("covers the exit")
    );
}

/// A torch at tile column `x` (the flame sits 8 right and 18 down from the piece's top-left).
fn torch(l: &mut RoomLayout, x: i32, y: i32) {
    put(
        l,
        "prop",
        "torch_wall",
        Anchor::Wall,
        (x, y, 16, 56),
        false,
        false,
    );
    l.lights.push(LightPoint {
        x: x + 8,
        y: y + 18,
    });
}

#[test]
fn lr6_torches_keep_their_distance_have_an_unlit_stretch_and_pier_torches_get_no_pool() {
    let rules = rules();
    let r = room_rules("BD-GALLERY");
    // Four torches within 640 px, two of them 40 px apart.
    let mut crowded = RoomLayout::empty("plant", 640, 672, 580);
    for x in [100, 140, 300, 500] {
        torch(&mut crowded, x, 400);
    }
    let v = lr6_torches(&crowded, &rules, &r);
    assert!(v.iter().any(|x| x.reason.contains("two torch sprites")));
    assert!(
        v.iter()
            .any(|x| x.reason.contains("4 torches within 640 px"))
    );
    // Spaced torches in a 640 px room: nothing to report.
    let mut spaced = RoomLayout::empty("plant", 640, 672, 580);
    for x in [100, 340, 580] {
        torch(&mut spaced, x, 400);
    }
    assert_eq!(lr6_torches(&spaced, &rules, &r), vec![]);
    // A pier torch with a pool of its own is reported; the same torch without the pool is not.
    let mut pier = base();
    put(
        &mut pier,
        "structure",
        "pier_l",
        Anchor::Wall,
        (160, 304, 72, 272),
        true,
        false,
    );
    torch(&mut pier, 184, 400);
    put(
        &mut pier,
        "backwall_decal",
        "torch_pool_a",
        Anchor::Free,
        (72, 318, 240, 224),
        false,
        true,
    );
    assert!(
        lr6_torches(&pier, &rules, &r)
            .iter()
            .any(|x| x.reason.contains("pier torch"))
    );
    pier.placements.pop();
    assert!(lr6_torches(&pier, &rules, &r).is_empty());
    // A wide room needs an unlit stretch of 400 px in each 1280 px.
    let mut lit = RoomLayout::empty("plant", 1280, 672, 580);
    for x in (0..1280).step_by(240) {
        lit.lights.push(LightPoint { x, y: 400 });
    }
    assert!(
        lr6_torches(&lit, &rules, &r)
            .iter()
            .any(|x| x.reason.contains("unlit stretch"))
    );
    let mut exempt = r.clone();
    exempt.unlit_exempt = true;
    assert!(lr6_torches(&lit, &rules, &exempt).is_empty());
    let mut dark = RoomLayout::empty("plant", 1280, 672, 580);
    dark.lights = vec![
        LightPoint { x: 100, y: 400 },
        LightPoint { x: 1200, y: 400 },
    ];
    assert!(lr6_torches(&dark, &rules, &r).is_empty());
    // The static light cap of ENVR-AD2.
    let mut bright = RoomLayout::empty("plant", 640, 672, 580);
    bright.light_counts = vec![(0, 18), (16, rules.light_cap_per_view + 1)];
    assert!(
        lr6_torches(&bright, &rules, &r)
            .iter()
            .any(|x| x.reason.contains("static lights reach"))
    );
    bright.light_counts = vec![(0, rules.light_cap_per_view)];
    assert!(lr6_torches(&bright, &rules, &r).is_empty());
}

#[test]
fn lr7_an_aperture_holds_no_backwall_tile_and_no_decal_but_a_blind_upper_tier_is_not_one() {
    let mut open = base();
    bay(&mut open, 160, 304);
    assert!(
        lr7_apertures_empty(&open).is_empty(),
        "an open ground bay with its backwall cleared"
    );
    // Backwall tiles inside the ground window: a blind arch (what mastery and trog_run have).
    let mut blind = base();
    let ring = bay(&mut blind, 160, 304);
    let w = blind.windows[0].clone();
    assert_eq!(w.owner, ring);
    for r in 0..blind.rows {
        for c in 0..blind.cols {
            if w.contains_cell(c as i32 * 16, r as i32 * 16, 16) {
                blind.backwall[r * blind.cols + c] = true;
            }
        }
    }
    let v = lr7_apertures_empty(&blind);
    assert_eq!(v.len(), 1);
    assert!(v[0].reason.contains("blind arch"));
    // The same bricks in an upper tier (a blind arcade by design) are LR-3's business, not LR-7's.
    let mut upper = base();
    bay(&mut upper, 160, 32);
    let w = upper.windows[0].clone();
    for r in 0..upper.rows {
        for c in 0..upper.cols {
            if w.contains_cell(c as i32 * 16, r as i32 * 16, 16) {
                upper.backwall[r * upper.cols + c] = true;
            }
        }
    }
    assert!(lr7_apertures_empty(&upper).is_empty());
    // A backwall decal drawn over an open aperture cell.
    let mut decal = base();
    bay(&mut decal, 160, 304);
    decal.decal_parts.push((
        "ff_wainscot_a".to_owned(),
        0,
        IRect {
            x: 300,
            y: 500,
            w: 32,
            h: 32,
        },
    ));
    decal.placements.push(Placement {
        layer: "backwall_decal".to_owned(),
        piece: "ff_wainscot_a".to_owned(),
        index: 0,
        rect: IRect {
            x: 300,
            y: 500,
            w: 32,
            h: 32,
        },
        anchor: Anchor::Free,
        structural: false,
        edge_ok: true,
        has_light: false,
    });
    assert!(
        lr7_apertures_empty(&decal)
            .iter()
            .any(|v| v.reason.contains("decal is drawn over the aperture"))
    );
    decal.decal_parts[0].2 = IRect {
        x: 40,
        y: 500,
        w: 32,
        h: 32,
    };
    assert!(
        lr7_apertures_empty(&decal).is_empty(),
        "the same decal on the wall beside the arch"
    );
}

#[test]
fn lr8_the_floor_band_has_dressing_in_every_320_px_and_no_repeated_pitch() {
    let rules = rules();
    let bare = RoomLayout::empty("plant", 640, 672, 580);
    assert_eq!(count(&lr8_floor_band(&bare, &rules), "LR-8"), 1);
    let mut dressed = RoomLayout::empty("plant", 640, 672, 580);
    for x in [100, 400] {
        put(
            &mut dressed,
            "structure",
            "hazard_grit",
            Anchor::Floor,
            (x, 560, 96, 20),
            false,
            true,
        );
    }
    assert_eq!(lr8_floor_band(&dressed, &rules), vec![]);
    // Four identical decals at a fixed pitch.
    let mut pitch = RoomLayout::empty("plant", 640, 672, 580);
    for k in 0..4 {
        put(
            &mut pitch,
            "structure",
            "hazard_grit",
            Anchor::Floor,
            (40 + k * 140, 560, 96, 20),
            false,
            true,
        );
    }
    assert!(
        lr8_floor_band(&pitch, &rules)
            .iter()
            .any(|v| v.reason.contains("fixed pitch"))
    );
    let mut three = RoomLayout::empty("plant", 640, 672, 580);
    for k in 0..3 {
        put(
            &mut three,
            "structure",
            "hazard_grit",
            Anchor::Floor,
            (60 + k * 200, 560, 96, 20),
            false,
            true,
        );
    }
    assert!(
        lr8_floor_band(&three, &rules).is_empty(),
        "three in a row is the limit, not a violation"
    );
}

#[test]
fn lr9_a_room_uses_its_zones_kit_and_magenta_light_only_in_the_juicers_zone() {
    let rules = rules();
    let own = own_pieces();
    let allowed = rules.allowed(5, &own).unwrap();
    let mut room = room_rules("BD-HALL");
    room.zone = 5;
    let mut l = base();
    put(
        &mut l,
        "prop",
        "pipe_h",
        Anchor::Span,
        (16, 48, 16, 16),
        false,
        false,
    );
    put(
        &mut l,
        "prop",
        "torch_wall",
        Anchor::Wall,
        (300, 400, 16, 56),
        false,
        false,
    );
    assert_eq!(
        lr9_zone_kit(&l, &rules, &room, &allowed),
        vec![],
        "pipes belong to the goblin works"
    );
    // The same pipe in the ossuary breach (zone 1) is out of kit; so is a gym piece in the works.
    let zone1 = rules.allowed(1, &own).unwrap();
    room.zone = 1;
    assert_eq!(count(&lr9_zone_kit(&l, &rules, &room, &zone1), "LR-9"), 1);
    room.zone = 5;
    put(
        &mut l,
        "prop",
        "gym_bench",
        Anchor::Floor,
        (200, 562, 44, 18),
        false,
        false,
    );
    assert!(
        lr9_zone_kit(&l, &rules, &room, &allowed)
            .iter()
            .any(|v| v.piece == "gym_bench")
    );
    // Magenta outside zone 9.
    l.magenta_lights.push(LightPoint { x: 10, y: 10 });
    assert!(
        lr9_zone_kit(&l, &rules, &room, &allowed)
            .iter()
            .any(|v| v.reason.contains("magenta"))
    );
    room.zone = 9;
    let nine = rules.allowed(9, &own).unwrap();
    assert!(
        lr9_zone_kit(&l, &rules, &room, &nine)
            .iter()
            .all(|v| !v.reason.contains("magenta"))
    );
}

#[test]
fn lr10_the_room_is_composed_with_its_backdrop_type() {
    let rules = rules();
    let mut gallery = base();
    gallery.parallax = vec![
        ("parallax_far".into(), "gallery_far".into()),
        ("parallax_mid".into(), "gallery_mid".into()),
    ];
    bay(&mut gallery, 160, 304);
    assert_eq!(
        lr10_backdrop(&gallery, &rules, &room_rules("BD-GALLERY")),
        vec![]
    );
    // The same composition under an interior or a hall backdrop: gallery strips and arch rings are wrong.
    let interior = lr10_backdrop(&gallery, &rules, &room_rules("BD-INTERIOR"));
    assert_eq!(interior.len(), 3, "{interior:?}");
    assert!(
        lr10_backdrop(&gallery, &rules, &room_rules("BD-HALL"))
            .iter()
            .any(|v| v.reason.contains("works_far"))
    );
    // A gallery without arches, and a declared strip variant.
    let mut bare = base();
    bare.parallax = vec![
        ("parallax_far".into(), "ring_tiers_far".into()),
        ("parallax_mid".into(), "gallery_mid".into()),
    ];
    let mut camp = room_rules("BD-GALLERY");
    camp.parallax_far = Some(vec!["ring_tiers_far".into()]);
    let v = lr10_backdrop(&bare, &rules, &camp);
    assert_eq!(v.len(), 1);
    assert!(v[0].reason.contains("needs the ground arch rings"));
    // BD-BALLROOM keeps its own recipe.
    assert!(lr10_backdrop(&bare, &rules, &room_rules("BD-BALLROOM")).is_empty());
}

#[test]
fn lr11_dressing_does_not_sit_in_a_solid_and_foreground_does_not_cover_gameplay() {
    let mut l = base();
    // A barrel embedded in the left end wall, a pipe across the invisible lane slab, a portal in the wall.
    put(
        &mut l,
        "prop",
        "refuge_barrel",
        Anchor::Floor,
        (8, 552, 22, 28),
        false,
        false,
    );
    put(
        &mut l,
        "prop",
        "guild_portal_closed",
        Anchor::Floor,
        (536, 444, 112, 136),
        false,
        false,
    );
    let v = lr11_gameplay_clear(&l);
    assert_eq!(v.len(), 1, "{v:?}");
    assert_eq!(v[0].piece, "refuge_barrel");
    let mut slab = base();
    slab.solids.push(IRect {
        x: 0,
        y: 336,
        w: 640,
        h: 16,
    }); // collision only: not in drawn_solids
    put(
        &mut slab,
        "prop",
        "pipe_v",
        Anchor::Span,
        (300, 330, 16, 32),
        false,
        false,
    );
    assert!(lr11_gameplay_clear(&slab).is_empty());
    let mut fg = base();
    fg.keep_clear.push(KeepClear {
        kind: "hazard",
        rect: IRect {
            x: 296,
            y: 560,
            w: 64,
            h: 20,
        },
    });
    put(
        &mut fg,
        "foreground",
        "rubble_b",
        Anchor::Floor,
        (300, 556, 48, 24),
        false,
        true,
    );
    assert!(
        lr11_gameplay_clear(&fg)
            .iter()
            .any(|v| v.reason.contains("covers the hazard"))
    );
}

#[test]
fn lr12_no_more_than_the_lighting_passs_array_reaches_a_view() {
    let mut l = base();
    l.light_counts = vec![(0, 12), (16, MAX_LIGHTS)];
    assert!(lr12_light_rules(&l).is_empty());
    l.light_counts = vec![(0, 12), (16, MAX_LIGHTS + 1)];
    assert_eq!(lr12_light_rules(&l).len(), 1);
}

// ------------------------------------------------------------------------------ data and contract

#[test]
fn every_contract_piece_has_the_three_layout_fields() {
    for (stem, rel) in contract_files() {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root().join(&rel)).unwrap()).unwrap();
        for p in v["pieces"].as_array().unwrap() {
            let id = p["id"].as_str().unwrap();
            let kind = p["anchor_kind"]
                .as_str()
                .unwrap_or_else(|| panic!("{stem}: {id} has no anchor_kind"));
            assert!(Anchor::parse(kind).is_some(), "{stem}: {id}: {kind}");
            assert!(
                p["structural"].is_boolean() && p["edge_ok"].is_boolean(),
                "{stem}: {id}"
            );
        }
    }
}

#[test]
fn room_layout_data_covers_the_20_rooms_and_lists_the_kit_pieces_of_each_zone() {
    let rules = rules();
    assert_eq!(rules.rooms.len(), 20);
    let own = own_pieces();
    let defs = piece_defs();
    for z in 1..=10u8 {
        let allowed = rules.allowed(z, &own).unwrap_or_else(|e| panic!("{e}"));
        assert!(!allowed.is_empty());
        // Every allowed id is a real contract piece or a declared later kit piece of the guide (never a typo).
        for id in &allowed {
            assert!(
                defs.contains_key(id),
                "zone {z}: {id} is not a contract piece"
            );
        }
    }
    for r in &rules.rooms {
        assert!(
            rules.backdrops.contains_key(&r.backdrop),
            "{}: {}",
            r.id,
            r.backdrop
        );
        assert!(rules.zones.contains_key(&r.zone.to_string()), "{}", r.id);
    }
    let pipes_only_in_the_works: Vec<u8> = (1..=10u8)
        .filter(|z| rules.allowed(*z, &own).unwrap().contains("pipe_h"))
        .collect();
    assert_eq!(
        pipes_only_in_the_works,
        [5],
        "pipe_h (LR-9: pipes belong to zone 5)"
    );
}

#[test]
fn the_baseline_is_a_multiset_so_a_second_identical_violation_is_new() {
    let line = |s: &str| s.to_owned();
    let base = vec![line("a"), line("b"), line("b")];
    assert_eq!(compare_baseline(&base, &base), (vec![], vec![]));
    // A third "b" is new; a missing second "b" is a stale baseline line; a missing "a" likewise.
    let more = vec![line("a"), line("b"), line("b"), line("b")];
    assert_eq!(compare_baseline(&base, &more), (vec![line("b")], vec![]));
    assert_eq!(compare_baseline(&more, &base), (vec![], vec![line("b")]));
    let less = vec![line("b")];
    assert_eq!(
        compare_baseline(&base, &less),
        (vec![], vec![line("a"), line("b")])
    );
}

/// A horizontal run of `n` pipe pieces from x `x0` at y 48.
fn pipe_run(l: &mut RoomLayout, x0: i32, n: i32) {
    for k in 0..n {
        put(
            l,
            "prop",
            "pipe_h",
            Anchor::Span,
            (x0 + k * 16, 48, 16, 16),
            false,
            false,
        );
    }
}

fn pier(l: &mut RoomLayout, x: i32) {
    put(
        l,
        "structure",
        "pier_l",
        Anchor::Wall,
        (x, 32, 72, 272),
        true,
        false,
    );
}

fn reasons(l: &RoomLayout) -> Vec<String> {
    lr1_anchored(l)
        .iter()
        .map(|v| format!("{} {}", v.piece, v.reason))
        .collect()
}

#[test]
fn lr1_a_run_ending_in_a_flange_in_mid_air_fails_and_one_on_a_pier_passes() {
    // Run from the left end wall to a flange: x 16..192, flange_h at 192..200.
    let mut bad = base();
    pipe_run(&mut bad, 16, 11);
    put(
        &mut bad,
        "prop",
        "pipe_flange_h",
        Anchor::Span,
        (192, 40, 8, 32),
        false,
        false,
    );
    let r = reasons(&bad);
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(
        r[0].contains("ends in a pipe_flange_h") && r[0].contains("touches no wall"),
        "{r:?}"
    );
    // The same flange against a pier that is itself on the wall.
    let mut good = bad.clone();
    pier(&mut good, 200);
    assert!(reasons(&good).is_empty(), "{:?}", reasons(&good));
}

#[test]
fn lr1_a_pipe_end_on_a_floating_structural_piece_is_not_held() {
    // A bos post floating 200 px above the floor is structural but not anchored: not a support.
    let mut bad = base();
    pipe_run(&mut bad, 16, 11);
    put(
        &mut bad,
        "structure",
        "bos_post_shaft",
        Anchor::Floor,
        (192, 300, 24, 77),
        true,
        false,
    );
    let r = reasons(&bad);
    assert!(
        r.iter()
            .any(|x| x.starts_with("pipe_h ") && x.contains("touches no wall")),
        "{r:?}"
    );
    assert!(
        r.iter().any(|x| x.starts_with("bos_post_shaft ")),
        "the post itself floats too: {r:?}"
    );
    let mut good = base();
    pipe_run(&mut good, 16, 11);
    put(
        &mut good,
        "structure",
        "bos_post_shaft",
        Anchor::Floor,
        (192, 503, 24, 77),
        true,
        false,
    );
    // The post stands on the floor but the run is at y 48: it must reach the post.
    assert!(reasons(&good).iter().any(|x| x.starts_with("pipe_h ")));
    let mut tall = base();
    pipe_run(&mut tall, 16, 11);
    put(
        &mut tall,
        "structure",
        "bos_post_shaft",
        Anchor::Floor,
        (192, 503, 24, 77),
        true,
        false,
    );
    tall.placements.last_mut().unwrap().rect.h = 532; // a post from the floor up to the run
    tall.placements.last_mut().unwrap().rect.y = 48;
    assert!(reasons(&tall).is_empty(), "{:?}", reasons(&tall));
}

#[test]
fn lr1_fittings_are_checked_against_their_run() {
    // A drop from the ceiling to a floor collar with a valve wheel on it.
    let mut good = base();
    for k in 0..33 {
        put(
            &mut good,
            "prop",
            "pipe_v",
            Anchor::Span,
            (300, 32 + k * 16, 16, 16),
            false,
            false,
        );
    }
    put(
        &mut good,
        "prop",
        "pipe_collar_floor",
        Anchor::Floor,
        (292, 556, 32, 8),
        false,
        false,
    );
    put(
        &mut good,
        "prop",
        "valve_wheel",
        Anchor::Span,
        (292, 300, 32, 32),
        false,
        false,
    );
    assert!(reasons(&good).is_empty(), "{:?}", reasons(&good));
    // No collar: the run ends in the air and the valve sits on a run that reaches no support.
    let mut bad = good.clone();
    bad.placements.retain(|p| p.piece != "pipe_collar_floor");
    let r = reasons(&bad);
    assert!(r.iter().any(|x| x.starts_with("pipe_v ")), "{r:?}");
    assert!(
        r.iter()
            .any(|x| x.starts_with("valve_wheel ") && x.contains("reaches no support")),
        "{r:?}"
    );
    // A valve wheel on no pipe at all.
    let mut lone = good.clone();
    put(
        &mut lone,
        "prop",
        "valve_wheel",
        Anchor::Span,
        (492, 300, 32, 32),
        false,
        false,
    );
    let r = reasons(&lone);
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("sits on no pipe run"));
    // A flange_h on a vertical pipe is the wrong orientation.
    let mut wrong = good.clone();
    put(
        &mut wrong,
        "prop",
        "pipe_flange_h",
        Anchor::Span,
        (304, 200, 8, 32),
        false,
        false,
    );
    assert!(
        reasons(&wrong)
            .iter()
            .any(|x| x.starts_with("pipe_flange_h "))
    );
}

#[test]
fn lr1_a_closed_loop_of_pipes_that_touches_no_support_is_reported_once() {
    let mut l = base();
    for (id, x, y) in [
        ("pipe_elbow_rd", 100, 100),
        ("pipe_elbow_ld", 132, 100),
        ("pipe_elbow_ru", 100, 132),
        ("pipe_elbow_lu", 132, 132),
    ] {
        put(
            &mut l,
            "prop",
            id,
            Anchor::Span,
            (x, y, 32, 32),
            false,
            false,
        );
    }
    let r = reasons(&l);
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("reaches no wall, floor, ceiling or anchored pier"));
}
