//! ENV-FIX-01: over the kit of every room of the Floor 1 run (`assets/levels/f01_late/manifest.json`),
//! no backwall decal paints inside an aperture (a cell with neither backwall nor collision tile, the
//! arch window where the parallax gallery shows) and no free wall torch sits inside the light radius
//! of another torch. Presentation only: these read the finished [`EnvKit`] draw data.

use std::path::Path;

use crate::camera_lab::layout::{CATACOMB_CONTRACT, TORCH_CLEARANCE};
use crate::env_kit::{EnvKit, IRect, PieceDraw, load_contract};

/// Where the flame of a `torch_wall` sits from the piece's top-left (the contract's `flame` emitter).
const TORCH_FLAME_OFFSET: (i32, i32) = (8, 18);

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The kit of each of the 20 rooms of the run, built through the room's own launch (so the room's
/// dressing is applied), in run order.
fn room_kits() -> Vec<(&'static str, EnvKit)> {
    use crate::f01_act1::Act1Room;
    use crate::f01_late::Manifest;
    use crate::f01_rest::RestRoom;
    use crate::f01_ring::RingRoom;
    use crate::f01_trog::TrogRoom;
    let r = root();
    let ok = |id: &str, kit: Result<EnvKit, String>| match kit {
        Ok(k) => k,
        Err(e) => panic!("{id}: {e}"),
    };
    let kits = vec![
        (
            "act1_chase",
            ok(
                "act1_chase",
                crate::f01_act1::launch(r, Act1Room::Chase).map(|x| x.kit),
            ),
        ),
        (
            "act1_shore",
            ok(
                "act1_shore",
                crate::f01_act1::launch(r, Act1Room::Shore).map(|x| x.kit),
            ),
        ),
        (
            "act1_guild",
            ok(
                "act1_guild",
                crate::f01_act1::launch(r, Act1Room::Guild).map(|x| x.kit),
            ),
        ),
        (
            "corral",
            ok("corral", crate::f01_corral::launch(r).map(|x| x.kit)),
        ),
        (
            "rest_refuge",
            ok(
                "rest_refuge",
                crate::f01_rest::launch(r, RestRoom::Refuge).map(|x| x.kit),
            ),
        ),
        (
            "warren",
            ok("warren", crate::f01_warren::launch(r).map(|x| x.kit)),
        ),
        (
            "hoarder",
            ok("hoarder", crate::f01_hoarder::launch(r).map(|x| x.kit)),
        ),
        (
            "boiler",
            ok("boiler", crate::f01_boiler::launch(r).map(|x| x.kit)),
        ),
        (
            "dozer",
            ok("dozer", crate::f01_dozer::launch(r).map(|x| x.kit)),
        ),
        (
            "yard",
            ok("yard", crate::f01_yard::launch(r).map(|x| x.kit)),
        ),
        (
            "hazards",
            ok("hazards", crate::f01_hazards::launch(r).map(|x| x.kit)),
        ),
        (
            "ring_court",
            ok(
                "ring_court",
                crate::f01_ring::launch(r, RingRoom::Court).map(|x| x.kit),
            ),
        ),
        (
            "ring_split",
            ok(
                "ring_split",
                crate::f01_ring::launch(r, RingRoom::Split).map(|x| x.kit),
            ),
        ),
        (
            "rest_camp",
            ok(
                "rest_camp",
                crate::f01_rest::launch(r, RestRoom::Camp).map(|x| x.kit),
            ),
        ),
        (
            "trog_run",
            ok(
                "trog_run",
                crate::f01_trog::launch(r, TrogRoom::Run).map(|x| x.kit),
            ),
        ),
        (
            "trog_strength",
            ok(
                "trog_strength",
                crate::f01_trog::launch(r, TrogRoom::Strength).map(|x| x.kit),
            ),
        ),
        ("juicer", ok("juicer", crate::boss_scene::load_arena(r))),
        (
            "rest_aftermath",
            ok(
                "rest_aftermath",
                crate::f01_rest::launch(r, RestRoom::Aftermath).map(|x| x.kit),
            ),
        ),
        (
            "mastery",
            ok("mastery", crate::f01_mastery::launch(r).map(|x| x.kit)),
        ),
        (
            "bos",
            ok("bos", crate::boss_scene::load_ball_arena_dressed(r)),
        ),
    ];
    // The list is the run: it must be the manifest's rooms in the manifest's order.
    let manifest = Manifest::load(r).expect("the f01_late manifest loads");
    let ids: Vec<&str> = manifest.rooms.iter().map(|row| row.id.as_str()).collect();
    let ours: Vec<&str> = kits.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids, ours,
        "room_kits() must list every room of the run, in order"
    );
    kits
}

/// Whether the cell (`col`, `row`) holds a backwall or collision tile.
fn occupied_grid(kit: &EnvKit) -> Vec<Vec<bool>> {
    let cols = (kit.width / kit.tile) as usize;
    let rows = (kit.height / kit.tile) as usize;
    let mut g = vec![vec![false; cols]; rows];
    for t in &kit.tiles {
        if t.layer == "backwall" || t.layer == "collision" {
            g[t.row as usize][t.col as usize] = true;
        }
    }
    g
}

/// The cells inside an arch window of the kit that a decal rect covers and that hold no wall tile:
/// the apertures where the parallax gallery shows through the arch ring.
fn aperture_cells(
    kit: &EnvKit,
    grid: &[Vec<bool>],
    windows: &[IRect],
    p: &PieceDraw,
) -> Vec<(i32, i32)> {
    let t = kit.tile;
    let mut out = Vec::new();
    let (c0, c1) = (p.x.div_euclid(t), (p.x + p.rect.w - 1).div_euclid(t));
    let (r0, r1) = (p.y.div_euclid(t), (p.y + p.rect.h - 1).div_euclid(t));
    for r in r0..=r1 {
        for c in c0..=c1 {
            if r < 0 || c < 0 || r as usize >= grid.len() || c as usize >= grid[0].len() {
                continue;
            }
            let in_window = windows.iter().any(|w| {
                c * t < w.x + w.w && w.x < (c + 1) * t && r * t < w.y + w.h && w.y < (r + 1) * t
            });
            if in_window && !grid[r as usize][c as usize] {
                out.push((c, r));
            }
        }
    }
    out
}

/// The window bounds of every placed arch ring of the kit, layout px.
fn arch_windows(kit: &EnvKit) -> Vec<IRect> {
    let contract = load_contract(root(), CATACOMB_CONTRACT).expect("the catacomb contract loads");
    kit.pieces
        .iter()
        .filter_map(|p| {
            let def = contract.pieces.iter().find(|d| d.id == p.piece)?;
            let b = def.window.as_ref()?.bounds();
            Some(IRect {
                x: p.x + b.x,
                y: p.y + b.y,
                w: b.w,
                h: b.h,
            })
        })
        .collect()
}

#[test]
fn no_backwall_decal_paints_inside_an_aperture_in_any_room_of_the_run() {
    let mut report = Vec::new();
    let mut total_windows = 0;
    for (id, kit) in room_kits() {
        let grid = occupied_grid(&kit);
        let windows = arch_windows(&kit);
        total_windows += windows.len();
        for p in kit.pieces.iter().filter(|p| {
            p.layer == "backwall_decal"
                && ["torch_pool_", "pier_spill_", "grime_"]
                    .iter()
                    .any(|prefix| p.piece.starts_with(prefix))
        }) {
            let cells = aperture_cells(&kit, &grid, &windows, p);
            if !cells.is_empty() {
                report.push(format!(
                    "{id}: {} at ({}, {}) paints {} aperture cells, first {:?}",
                    p.piece,
                    p.x,
                    p.y,
                    cells.len(),
                    cells[0]
                ));
            }
        }
    }
    // The check is not vacuous: the rooms place arch windows (cleared of backwall) to clip against.
    assert!(
        total_windows >= 20,
        "the rooms place arch windows ({total_windows})"
    );
    assert!(
        report.is_empty(),
        "decals inside an aperture:\n{}",
        report.join("\n")
    );
}

/// A torch light source: the wall torch's flame (the `flame` emitter at piece offset 8, 18).
struct Torch {
    x: i32,
    y: i32,
    on_pier: bool,
}

fn torches(kit: &EnvKit) -> Vec<Torch> {
    let piers: Vec<&PieceDraw> = kit
        .pieces
        .iter()
        .filter(|p| p.layer == "structure" && (p.piece == "pier_l" || p.piece == "pier_r"))
        .collect();
    kit.pieces
        .iter()
        .filter(|p| p.piece == "torch_wall")
        .map(|p| {
            let (x, y) = (p.x + TORCH_FLAME_OFFSET.0, p.y + TORCH_FLAME_OFFSET.1);
            let on_pier = piers
                .iter()
                .any(|q| x >= q.x && x < q.x + q.rect.w && y >= q.y && y < q.y + q.rect.h);
            Torch { x, y, on_pier }
        })
        .collect()
}

#[test]
fn no_free_wall_torch_sits_inside_the_light_radius_of_another_torch_in_any_room_of_the_run() {
    let mut report = Vec::new();
    for (id, kit) in room_kits() {
        let ts = torches(&kit);
        for (i, a) in ts.iter().enumerate() {
            for b in &ts[i + 1..] {
                // Two torches baked into neighbouring piers are the bay rhythm of the kit itself.
                if a.on_pier && b.on_pier {
                    continue;
                }
                let (dx, dy) = ((a.x - b.x) as f64, (a.y - b.y) as f64);
                let d = dx.hypot(dy);
                if d < f64::from(TORCH_CLEARANCE) {
                    report.push(format!(
                        "{id}: torches at ({}, {}) and ({}, {}) are {d:.0} px apart (< {TORCH_CLEARANCE})",
                        a.x, a.y, b.x, b.y
                    ));
                }
            }
        }
    }
    assert!(report.is_empty(), "doubled torches:\n{}", report.join("\n"));
}
