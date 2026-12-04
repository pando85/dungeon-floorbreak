//! ENVR-01: the room layout validator. Rules LR-1 to LR-12 of the Floor 01 location guide (section 4,
//! `docs/02-art/floor-01-location-guide.md`) over the **composed layout** of a room: the finished
//! [`EnvKit`] (the way the game builds it, dressing included) plus the kit contracts' piece fields
//! (`anchor_kind`, `structural`, `edge_ok`) and the per-room presentation data in
//! `assets/data/floor01/room_layout_v1.json`.
//!
//! Presentation only: nothing here is read by the simulation, collision or a hash. The module is pure
//! (rect arithmetic over data, no Bevy types); the room loading and the baseline comparison live in
//! `env_layout_tests`. Every rule is a function from a [`RoomLayout`] to its [`Violation`]s, so each is
//! unit-tested on a hand-built layout that breaks it and one that passes.
//!
//! Adopted defaults (recorded as data in `room_layout_v1.json`, `adopted`): ENVR-AD1 `anchor_kind` is the
//! name of the support field, because `anchor` is already the pivot of every contract piece; ENVR-AD2 the
//! static light cap is 24 per 640x360 view (the zone 1 and 6 spec); ENVR-AD3 a floor piece stands on the
//! deck: its bottom lies from the deck's back edge to the walking line (the deck surface is
//! `deck_top_px` deep, 20 px in the catacomb kit) with 1 px tolerance; ENVR-AD4 the main fight view is the
//! 640 px window centred on the mean x of the room's roster.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;

use crate::env_kit::{EnvKit, IRect, PieceDef};
use crate::lighting::{MAX_LIGHTS, ViewRect};

/// Width of the view the rules measure (the 640x360 presentation view).
pub const VIEW_W: i32 = 640;
/// Height of the 640x360 view.
pub const VIEW_H: i32 = 360;
/// Tolerance in px for "touching" and "exact" tests.
const TOL: i32 = 1;
/// How far a piece resting on another floor piece may sink into its top (a candle flame on a desk).
const STACK_SINK: i32 = 4;
/// The ENV-01 arch bay: pier to pier width, and the pitch rules read it from the pieces.
const BAY_W: i32 = 304;
/// Actor band: from the walking line up this far (LR-5).
const ACTOR_BAND: i32 = 64;
/// LR-5: widest foreground piece inside the actor band.
const ACTOR_BAND_MAX_W: i32 = 24;
/// LR-5: largest share of a 640x360 view one foreground piece may cover, in percent.
const FOREGROUND_MAX_PCT: i32 = 12;
/// LR-6: pooled torches on one tier are at least this far apart.
const POOLED_TORCH_GAP: i32 = 240;
/// LR-6: no two torch sprites closer than this.
const TORCH_SPRITE_GAP: i32 = 48;
/// LR-6: torches per 640 px at most.
const TORCHES_PER_VIEW: usize = 3;
/// LR-6: an unlit stretch this long in every 1280 px.
const UNLIT_STRETCH: i32 = 400;
/// LR-8: the longest bare run of floor band.
const FLOOR_BARE_MAX: i32 = 320;
/// LR-7: backwall tiles tolerated inside a ground window: the composer's opening mask follows the arch only to
/// whole cells, so a cell or two at the arc edge keeps its brick.
const BLIND_ARCH_TOLERANCE: usize = 4;
/// Where the flame of a `torch_wall` sits from the piece's top-left (the contract's `flame` emitter).
const TORCH_FLAME: (i32, i32) = (8, 18);

// ------------------------------------------------------------------------------------- violations

/// One broken rule: `room rule piece x y reason`, the line of the baseline file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    pub room: String,
    pub rule: &'static str,
    pub piece: String,
    pub x: i32,
    pub y: i32,
    pub reason: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {} {} {}",
            self.room, self.rule, self.piece, self.x, self.y, self.reason
        )
    }
}

fn v(room: &str, rule: &'static str, piece: &str, x: i32, y: i32, reason: String) -> Violation {
    Violation {
        room: room.to_owned(),
        rule,
        piece: piece.to_owned(),
        x,
        y,
        reason,
    }
}

// ------------------------------------------------------------------------------------------- data

/// What a piece rests on (`anchor_kind` in the kit contracts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Floor,
    Wall,
    Ceiling,
    Hang,
    Span,
    Free,
}

impl Anchor {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "floor" => Self::Floor,
            "wall" => Self::Wall,
            "ceiling" => Self::Ceiling,
            "hang" => Self::Hang,
            "span" => Self::Span,
            "free" => Self::Free,
            _ => return None,
        })
    }
}

/// One placement of the composed layout (a decal, structure, prop or foreground piece).
#[derive(Debug, Clone)]
pub struct Placement {
    pub layer: String,
    pub piece: String,
    pub index: usize,
    /// The piece's rect at its placement (layout px), whole, before any decal clipping.
    pub rect: IRect,
    pub anchor: Anchor,
    pub structural: bool,
    pub edge_ok: bool,
    /// The contract gives the piece a light emitter.
    pub has_light: bool,
}

impl Placement {
    fn right(&self) -> i32 {
        self.rect.x + self.rect.w
    }
    fn bottom(&self) -> i32 {
        self.rect.y + self.rect.h
    }
    fn cx(&self) -> i32 {
        self.rect.x + self.rect.w / 2
    }
    fn cy(&self) -> i32 {
        self.rect.y + self.rect.h / 2
    }
}

/// An arch window: the half disc above the arc centre line plus the rectangle down to the floor back line.
#[derive(Debug, Clone)]
pub struct Window {
    /// Index of the arch placement that owns the window.
    pub owner: usize,
    pub arc: (i32, i32, i32),
    pub rect: IRect,
    pub bounds: IRect,
}

impl Window {
    /// Whether the pixel centred at (`x`, `y`) lies inside the window.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (cx, cy, r) = (
            f64::from(self.arc.0),
            f64::from(self.arc.1),
            f64::from(self.arc.2),
        );
        let in_arc = y < cy && (x - cx).powi(2) + (y - cy).powi(2) < r * r;
        let in_rect = x >= f64::from(self.rect.x)
            && x < f64::from(self.rect.x + self.rect.w)
            && y >= f64::from(self.rect.y)
            && y < f64::from(self.rect.y + self.rect.h);
        in_arc || in_rect
    }

    /// Whether a whole cell lies inside the window shape (all four pixel corners).
    pub fn contains_cell(&self, x: i32, y: i32, t: i32) -> bool {
        [(0, 0), (t - 1, 0), (0, t - 1), (t - 1, t - 1)]
            .iter()
            .all(|&(dx, dy)| self.contains(f64::from(x + dx) + 0.5, f64::from(y + dy) + 0.5))
    }
}

/// A rect the dressing must keep clear (a door, the exit, a hazard telegraph, an enemy spawn column).
#[derive(Debug, Clone)]
pub struct KeepClear {
    pub kind: &'static str,
    pub rect: IRect,
}

/// A static light of the composed layout (an emitter of a placed piece, layout px).
#[derive(Debug, Clone)]
pub struct LightPoint {
    pub x: i32,
    pub y: i32,
}

/// The composed layout of one room, reduced to what the rules read.
#[derive(Debug, Clone)]
pub struct RoomLayout {
    pub room: String,
    pub width: i32,
    pub height: i32,
    pub tile: i32,
    pub walk_y: i32,
    /// Depth of the deck's visible top surface above the walking line (`deck_top_px`).
    pub deck_top: i32,
    pub placements: Vec<Placement>,
    pub solids: Vec<IRect>,
    /// The solids that a collision tile draws (at least half of the rect lies on collision tiles); a
    /// collision-only slab (the lane ceiling) is in `solids` but not here.
    pub drawn_solids: Vec<IRect>,
    pub cols: usize,
    pub rows: usize,
    /// Row-major cells that hold a backwall tile.
    pub backwall: Vec<bool>,
    /// Row-major cells that hold a collision tile.
    pub collision: Vec<bool>,
    pub windows: Vec<Window>,
    /// The drawn parts of the backwall decals after the ENV-FIX-01 clip: (piece, placement index, rect).
    pub decal_parts: Vec<(String, usize, IRect)>,
    pub lights: Vec<LightPoint>,
    /// Lights that reach each sliding 640x360 view: (view left, count).
    pub light_counts: Vec<(i32, usize)>,
    /// Positions of emitters with a magenta colour.
    pub magenta_lights: Vec<LightPoint>,
    /// The parallax strips: (layer, piece).
    pub parallax: Vec<(String, String)>,
    pub keep_clear: Vec<KeepClear>,
    pub first_view: IRect,
    pub fight_view: IRect,
}

/// What the sidecar adds to a layout (absent for the boss arenas).
#[derive(Debug, Clone, Default)]
pub struct Sidecar {
    pub exit: Option<IRect>,
    pub protected_spawn: Option<IRect>,
    pub doors: Vec<IRect>,
    pub hazards: Vec<IRect>,
    pub spawn_xs: Vec<i32>,
}

fn irect(r: [i32; 4]) -> IRect {
    IRect {
        x: r[0],
        y: r[1],
        w: r[2],
        h: r[3],
    }
}

impl RoomLayout {
    /// An empty room of `width` x `height` px with its walking line at `walk_y` and a 20 px deck surface:
    /// the starting point of a hand-built layout (a test plants pieces and solids on it).
    pub fn empty(room: &str, width: i32, height: i32, walk_y: i32) -> Self {
        let view = IRect {
            x: 0,
            y: walk_y - 288,
            w: VIEW_W,
            h: VIEW_H,
        };
        Self {
            room: room.to_owned(),
            width,
            height,
            tile: 16,
            walk_y,
            deck_top: 20,
            placements: Vec::new(),
            solids: Vec::new(),
            drawn_solids: Vec::new(),
            cols: (width / 16) as usize,
            rows: (height / 16) as usize,
            backwall: vec![false; (width / 16 * (height / 16)) as usize],
            collision: vec![false; (width / 16 * (height / 16)) as usize],
            windows: Vec::new(),
            decal_parts: Vec::new(),
            lights: Vec::new(),
            light_counts: Vec::new(),
            magenta_lights: Vec::new(),
            parallax: Vec::new(),
            keep_clear: Vec::new(),
            first_view: view,
            fight_view: view,
        }
    }

    /// Builds the rule input from a finished kit. `defs` maps piece ids to their contract definitions.
    pub fn from_kit(
        room: &str,
        kit: &EnvKit,
        defs: &BTreeMap<String, PieceDef>,
        sidecar: &Sidecar,
    ) -> Result<Self, String> {
        let tile = kit.tile;
        let cols = (kit.width / tile) as usize;
        let rows = (kit.height / tile) as usize;
        let mut backwall = vec![false; cols * rows];
        let mut collision = vec![false; cols * rows];
        for t in &kit.tiles {
            let cell = t.row as usize * cols + t.col as usize;
            match t.layer.as_str() {
                "backwall" => backwall[cell] = true,
                "collision" => collision[cell] = true,
                _ => {}
            }
        }
        // One placement per (layer, index): the clip splits a decal into parts that share the index.
        let mut placements: Vec<Placement> = Vec::new();
        let mut seen: BTreeSet<(String, usize)> = BTreeSet::new();
        let mut decal_parts = Vec::new();
        for p in &kit.pieces {
            if p.layer == "backwall_decal" {
                decal_parts.push((
                    p.piece.clone(),
                    p.index,
                    IRect {
                        x: p.x,
                        y: p.y,
                        w: p.rect.w,
                        h: p.rect.h,
                    },
                ));
            }
            if !seen.insert((p.layer.clone(), p.index)) {
                continue;
            }
            let def = defs
                .get(&p.piece)
                .ok_or_else(|| format!("{room}: piece {} has no contract definition", p.piece))?;
            let kind = def.anchor_kind.as_deref().ok_or_else(|| {
                format!(
                    "{room}: piece {} has no anchor_kind in its contract",
                    p.piece
                )
            })?;
            let anchor = Anchor::parse(kind)
                .ok_or_else(|| format!("{room}: piece {} anchor_kind {kind:?}", p.piece))?;
            placements.push(Placement {
                layer: p.layer.clone(),
                piece: p.piece.clone(),
                index: p.index,
                rect: IRect {
                    x: p.placed_at.0,
                    y: p.placed_at.1,
                    w: def.rect[2],
                    h: def.rect[3],
                },
                anchor,
                structural: def.structural.unwrap_or(false),
                edge_ok: def.edge_ok.unwrap_or(false),
                has_light: !def.lights.is_empty(),
            });
        }
        let mut windows = Vec::new();
        for (i, pl) in placements.iter().enumerate() {
            if let Some(w) = defs.get(&pl.piece).and_then(|d| d.window.as_ref()) {
                let b = w.bounds();
                windows.push(Window {
                    owner: i,
                    arc: (
                        pl.rect.x + w.arc_centre[0],
                        pl.rect.y + w.arc_centre[1],
                        w.arc_radius,
                    ),
                    rect: irect([
                        pl.rect.x + w.rect[0],
                        pl.rect.y + w.rect[1],
                        w.rect[2],
                        w.rect[3],
                    ]),
                    bounds: IRect {
                        x: pl.rect.x + b.x,
                        y: pl.rect.y + b.y,
                        w: b.w,
                        h: b.h,
                    },
                });
            }
        }
        let mut lights = Vec::new();
        let mut magenta_lights = Vec::new();
        let mut light_counts = Vec::new();
        if let Some(scene) = &kit.lighting {
            for e in scene.emitters.iter().filter(|e| e.strip.is_none()) {
                let pt = LightPoint {
                    x: e.x.round() as i32,
                    y: e.y.round() as i32,
                };
                // Magenta: strong red and blue, weak green (the Juicer's accent tube, zone 9 only).
                if e.colour[0] > 0.6 && e.colour[2] > 0.5 && e.colour[1] < 0.4 {
                    magenta_lights.push(pt.clone());
                }
                lights.push(pt);
            }
            let view_y = kit.base_walk_line_y - 288;
            let mut left = 0;
            while left + VIEW_W <= kit.width {
                let (g, dropped) = scene.gather(
                    kit,
                    ViewRect {
                        left,
                        top: view_y,
                        w: VIEW_W,
                        h: VIEW_H,
                    },
                    0,
                );
                light_counts.push((left, g.lights.len() + dropped));
                left += 16;
            }
        }
        let mut keep_clear = Vec::new();
        let mut add = |kind: &'static str, r: IRect| {
            if r.w > 0 && r.h > 0 {
                keep_clear.push(KeepClear { kind, rect: r });
            }
        };
        if let Some(e) = sidecar.exit.or(kit.exit) {
            add("exit", e);
        }
        if let Some(r) = sidecar.protected_spawn {
            add("spawn", r);
        }
        for r in &sidecar.doors {
            add("door", *r);
        }
        for r in &sidecar.hazards {
            add("hazard", *r);
        }
        for x in &sidecar.spawn_xs {
            add(
                "enemy spawn",
                IRect {
                    x: x - 16,
                    y: kit.base_walk_line_y - 96,
                    w: 32,
                    h: 96,
                },
            );
        }
        let clamp = |left: i32| left.clamp(0, (kit.width - VIEW_W).max(0));
        let first_x = clamp(kit.spawn.0 - VIEW_W / 2);
        let fight_x = if sidecar.spawn_xs.is_empty() {
            clamp(kit.width / 2 - VIEW_W / 2)
        } else {
            let mean = sidecar.spawn_xs.iter().sum::<i32>() / sidecar.spawn_xs.len() as i32;
            clamp(mean - VIEW_W / 2)
        };
        let view = |x: i32| IRect {
            x,
            y: kit.base_walk_line_y - 288,
            w: VIEW_W,
            h: VIEW_H,
        };
        let t = tile;
        let drawn_solids = kit
            .solid_rects
            .iter()
            .filter(|s| {
                let mut on = 0i64;
                for r in s.y.div_euclid(t)..=(s.y + s.h - 1).div_euclid(t) {
                    for c in s.x.div_euclid(t)..=(s.x + s.w - 1).div_euclid(t) {
                        if collision
                            .get(r as usize * cols + c as usize)
                            .copied()
                            .unwrap_or(false)
                        {
                            let cell = IRect {
                                x: c * t,
                                y: r * t,
                                w: t,
                                h: t,
                            };
                            on += overlap_area(s, &cell);
                        }
                    }
                }
                on * 2 >= i64::from(s.w) * i64::from(s.h)
            })
            .copied()
            .collect();
        Ok(Self {
            room: room.to_owned(),
            width: kit.width,
            height: kit.height,
            tile,
            walk_y: kit.base_walk_line_y,
            deck_top: kit.deck_top_px,
            placements,
            solids: kit.solid_rects.clone(),
            drawn_solids,
            cols,
            rows,
            backwall,
            collision,
            windows,
            decal_parts,
            lights,
            light_counts,
            magenta_lights,
            parallax: kit
                .strips
                .iter()
                .map(|s| (s.layer.clone(), s.piece.clone()))
                .collect(),
            keep_clear,
            first_view: view(first_x),
            fight_view: view(fight_x),
        })
    }

    fn cell(&self, grid: &[bool], col: i32, row: i32) -> bool {
        col >= 0
            && row >= 0
            && (col as usize) < self.cols
            && (row as usize) < self.rows
            && grid[row as usize * self.cols + col as usize]
    }

    /// Whether the cell holds a backwall or a collision tile, or sits inside an arch window (an
    /// aperture is part of the wall it is cut in).
    fn wall_region(&self, col: i32, row: i32) -> bool {
        if self.cell(&self.backwall, col, row) || self.cell(&self.collision, col, row) {
            return true;
        }
        let (x, y) = (col * self.tile, row * self.tile);
        self.windows.iter().any(|w| {
            x < w.bounds.x + w.bounds.w
                && w.bounds.x < x + self.tile
                && y < w.bounds.y + w.bounds.h
                && w.bounds.y < y + self.tile
        })
    }

    fn named(&self, piece: &str) -> impl Iterator<Item = &Placement> {
        let piece = piece.to_owned();
        self.placements.iter().filter(move |p| p.piece == piece)
    }

    fn of_layer<'a>(&'a self, layers: &'a [&str]) -> impl Iterator<Item = &'a Placement> {
        self.placements
            .iter()
            .filter(move |p| layers.contains(&p.layer.as_str()))
    }
}

fn x_overlap(a: &IRect, b: &IRect) -> i32 {
    (a.x + a.w).min(b.x + b.w) - a.x.max(b.x)
}

fn y_overlap(a: &IRect, b: &IRect) -> i32 {
    (a.y + a.h).min(b.y + b.h) - a.y.max(b.y)
}

fn overlap_area(a: &IRect, b: &IRect) -> i64 {
    i64::from(x_overlap(a, b).max(0)) * i64::from(y_overlap(a, b).max(0))
}

fn contains_pt(r: &IRect, x: i32, y: i32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

fn is_arch_family(id: &str) -> bool {
    id.starts_with("arch_") || id.starts_with("pier_") || id.starts_with("pilaster_")
}

// ------------------------------------------------------------------------------------ rule input

/// Room side the place visibly continues past (`edge_continues`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

/// A room's row of `room_layout_v1.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RoomRules {
    pub id: String,
    pub zone: u8,
    pub backdrop: String,
    /// The piece id of the room's landmark placement; `None` while the landmark is not a kit piece.
    pub landmark: Option<String>,
    /// What the guide's section 3.3 names as the landmark.
    pub landmark_note: String,
    #[serde(default = "one")]
    pub foreground_min: f64,
    #[serde(default)]
    pub edge_continues: Vec<Side>,
    #[serde(default)]
    pub unlit_exempt: bool,
    /// A declared variant of the backdrop's far strip (the camp's ring tiers behind a gallery).
    #[serde(default)]
    pub parallax_far: Option<Vec<String>>,
    #[serde(default)]
    pub parallax_mid: Option<Vec<String>>,
}

fn one() -> f64 {
    1.0
}

/// Whether a backdrop type has ENV-01 arch rings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arches {
    Required,
    Forbidden,
    Optional,
}

/// A backdrop type of the guide's section 3.1 (LR-10).
#[derive(Debug, Clone, Deserialize)]
pub struct Backdrop {
    pub name: String,
    /// `free`: the type keeps its own recipe and LR-10 checks nothing (BD-BALLROOM).
    #[serde(default)]
    pub free: bool,
    /// The parallax pieces the type uses, far then mid (empty: no strip of that layer).
    #[serde(default)]
    pub parallax_far: Vec<String>,
    #[serde(default)]
    pub parallax_mid: Vec<String>,
    /// Whether the room carries ENV-01 arch rings (the ground tier).
    pub arches: Arches,
    /// Most upper (blind) arch tiers allowed above the ground tier.
    pub max_upper_tiers: usize,
}

/// A zone of the guide's section 3.2 (LR-9).
#[derive(Debug, Clone, Deserialize)]
pub struct ZoneRules {
    pub name: String,
    /// Kit contract file stems whose own pieces the zone may use.
    pub kits: Vec<String>,
    #[serde(default)]
    pub pieces: Vec<String>,
}

/// The shared base every zone may use besides its own kit.
#[derive(Debug, Clone, Deserialize)]
pub struct SharedRules {
    pub kits: Vec<String>,
    /// Piece id prefixes of those kits that are not shared (the pipes belong to zone 5).
    #[serde(default)]
    pub exclude_prefixes: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub pieces: Vec<String>,
}

/// `assets/data/floor01/room_layout_v1.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RulesFile {
    pub schema: String,
    /// ENVR-AD2: static lights per 640x360 view.
    pub light_cap_per_view: usize,
    pub backdrops: BTreeMap<String, Backdrop>,
    pub zones: BTreeMap<String, ZoneRules>,
    pub shared: SharedRules,
    /// Piece ids that count as floor dressing (LR-8).
    pub floor_dressing: Vec<String>,
    /// The only zone that may carry magenta light (LR-9).
    pub magenta_zone: u8,
    pub rooms: Vec<RoomRules>,
}

impl RulesFile {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let f: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if f.schema != "floor01-room-layout-v1" {
            return Err(format!("room layout schema {:?}", f.schema));
        }
        Ok(f)
    }

    pub fn room(&self, id: &str) -> Option<&RoomRules> {
        self.rooms.iter().find(|r| r.id == id)
    }

    /// The piece ids a zone may use: its kits' own pieces, its extras and the shared base.
    /// `own` maps a kit file stem to the ids of the pieces that contract defines itself.
    pub fn allowed(
        &self,
        zone: u8,
        own: &BTreeMap<String, Vec<String>>,
    ) -> Result<BTreeSet<String>, String> {
        let z = self
            .zones
            .get(&zone.to_string())
            .ok_or_else(|| format!("zone {zone} is not in room_layout_v1.json"))?;
        let mut out: BTreeSet<String> = BTreeSet::new();
        let kit = |stem: &String| {
            own.get(stem)
                .ok_or_else(|| format!("kit {stem:?} of zone {zone} is not a contract"))
        };
        for stem in &z.kits {
            out.extend(kit(stem)?.iter().cloned());
        }
        out.extend(z.pieces.iter().cloned());
        for stem in &self.shared.kits {
            for id in kit(stem)? {
                let excluded = self.shared.exclude.contains(id)
                    || self
                        .shared
                        .exclude_prefixes
                        .iter()
                        .any(|p| id.starts_with(p.as_str()));
                if !excluded {
                    out.insert(id.clone());
                }
            }
        }
        out.extend(self.shared.pieces.iter().cloned());
        Ok(out)
    }
}

/// Everything one room's check reads besides its layout.
pub struct RoomCheck<'a> {
    pub rules: &'a RulesFile,
    pub room: &'a RoomRules,
    pub allowed: &'a BTreeSet<String>,
    /// The landmark piece ids of the previous and the next room of the run.
    pub neighbour_landmarks: [Option<&'a str>; 2],
}

/// All twelve rules over one room, sorted.
pub fn check_room(l: &RoomLayout, c: &RoomCheck) -> Vec<Violation> {
    let mut out = Vec::new();
    out.extend(lr1_anchored(l));
    out.extend(lr2_whole(l, c.room));
    out.extend(lr3_arch_rhythm(l, c.rules, c.room));
    out.extend(lr4_one_landmark(l, c.room, c.neighbour_landmarks));
    out.extend(lr5_foreground(l, c.room));
    out.extend(lr6_torches(l, c.rules, c.room));
    out.extend(lr7_apertures_empty(l));
    out.extend(lr8_floor_band(l, c.rules));
    out.extend(lr9_zone_kit(l, c.rules, c.room, c.allowed));
    out.extend(lr10_backdrop(l, c.rules, c.room));
    out.extend(lr11_gameplay_clear(l));
    out.extend(lr12_light_rules(l));
    out.sort();
    out
}

// ---------------------------------------------------------------------------------------------- LR-1

/// Ceiling lines over `[x0, x1)`: the underside of the room's top solids and the bottoms of ceiling soffits.
fn ceiling_lines(l: &RoomLayout, r: &IRect) -> Vec<i32> {
    let mut lines: Vec<i32> = l
        .solids
        .iter()
        .filter(|s| s.y <= 0 && x_overlap(s, r) > 0)
        .map(|s| s.y + s.h)
        .collect();
    lines.extend(
        l.placements
            .iter()
            .filter(|q| q.anchor == Anchor::Ceiling && q.structural && x_overlap(&q.rect, r) > 0)
            .map(|q| q.bottom()),
    );
    lines
}

fn floor_supported(l: &RoomLayout, i: usize) -> bool {
    let p = &l.placements[i];
    let need = p.rect.w.min(8);
    for s in &l.solids {
        if x_overlap(&p.rect, s) < need {
            continue;
        }
        // The foot stands on the deck: from its back edge to the walking line.
        if p.bottom() >= s.y - l.deck_top - TOL && p.bottom() <= s.y + TOL {
            return true;
        }
        // A skin or step that is the top of the solid itself.
        if (p.rect.y - s.y).abs() <= TOL && p.structural {
            return true;
        }
    }
    // Resting on another floor piece (a candle on a desk, a bell on a counter).
    l.placements.iter().enumerate().any(|(j, q)| {
        j != i
            && matches!(q.layer.as_str(), "prop" | "structure")
            && q.anchor == Anchor::Floor
            && x_overlap(&p.rect, &q.rect) >= need
            && p.bottom() >= q.rect.y - TOL
            && p.bottom() <= q.rect.y + STACK_SINK
    })
}

fn ceiling_supported(l: &RoomLayout, i: usize) -> bool {
    let p = &l.placements[i];
    // A soffit draws the underside of the lane ceiling slab: it lies inside that solid.
    let inside = |s: &IRect| {
        p.structural
            && p.rect.x >= s.x - TOL
            && p.right() <= s.x + s.w + TOL
            && p.rect.y >= s.y - TOL
            && p.bottom() <= s.y + s.h + TOL
    };
    l.solids.iter().any(inside)
        || ceiling_lines(l, &p.rect)
            .iter()
            .any(|&c| (p.rect.y - c).abs() <= TOL)
}

fn wall_supported(l: &RoomLayout, i: usize) -> Result<(), String> {
    let p = &l.placements[i];
    let t = l.tile;
    let (c0, c1) = (
        p.rect.x.div_euclid(t),
        (p.rect.x + p.rect.w - 1).div_euclid(t),
    );
    let (r0, r1) = (
        p.rect.y.div_euclid(t),
        (p.rect.y + p.rect.h - 1).div_euclid(t),
    );
    // A structural piece (a pier, a ring) is opaque and covers the cells the composer cleared under it, so
    // only a non-structural piece has to lie on backwall cells.
    if !p.structural {
        for r in r0..=r1 {
            for c in c0..=c1 {
                if !l.wall_region(c, r) {
                    return Err(format!(
                        "cell ({c}, {r}) is not backwall: the piece is not on a wall"
                    ));
                }
            }
        }
    }
    if !is_arch_family(&p.piece) {
        for w in &l.windows {
            if w.owner == i || overlap_area(&p.rect, &w.bounds) == 0 {
                continue;
            }
            // Sample the piece rect on a 4 px grid against the window shape.
            let mut y = p.rect.y;
            while y < p.bottom() {
                let mut x = p.rect.x;
                while x < p.right() {
                    if w.contains(f64::from(x) + 0.5, f64::from(y) + 0.5) {
                        return Err("the piece lies over an aperture".to_owned());
                    }
                    x += 4;
                }
                y += 4;
            }
        }
    }
    Ok(())
}

/// Whether a hang piece reaches a ceiling or a girder through touching chain, rod or cable pieces.
fn hang_supported(l: &RoomLayout, i: usize) -> bool {
    let touching = |a: &IRect, b: &IRect| {
        a.x < b.x + b.w + TOL
            && b.x < a.x + a.w + TOL
            && a.y < b.y + b.h + TOL
            && b.y < a.y + a.h + TOL
    };
    let mut seen = BTreeSet::from([i]);
    let mut stack = vec![i];
    while let Some(c) = stack.pop() {
        let p = &l.placements[c];
        if ceiling_lines(l, &p.rect)
            .iter()
            .any(|&line| (p.rect.y - line).abs() <= TOL)
        {
            return true;
        }
        if c != i && matches!(p.anchor, Anchor::Ceiling | Anchor::Span) && p.structural {
            return true;
        }
        for (j, q) in l.placements.iter().enumerate() {
            let link = matches!(q.anchor, Anchor::Hang | Anchor::Span | Anchor::Ceiling);
            // A link continues upwards: it ends no lower than the top of the piece below it.
            if !seen.contains(&j)
                && link
                && matches!(q.layer.as_str(), "prop" | "structure")
                && touching(&p.rect, &q.rect)
                && q.rect.y <= p.rect.y + TOL
            {
                seen.insert(j);
                stack.push(j);
            }
        }
    }
    false
}

/// The free ends of a span piece, as probe points one pixel outside the piece. `None` for a piece with
/// no free end (a flange, a bracket or a valve wheel sits on a pipe).
fn span_ends(p: &Placement) -> Option<Vec<(i32, i32)>> {
    let id = p.piece.as_str();
    let (x, y, w, h) = (p.rect.x, p.rect.y, p.rect.w, p.rect.h);
    if id.starts_with("pipe_elbow_") {
        // `rd`: arms to the right (centre y 8) and down (centre x 8); mirrored for l and u.
        let suffix = id.trim_start_matches("pipe_elbow_");
        let (horizontal_right, vertical_down) = (suffix.starts_with('r'), suffix.ends_with('d'));
        let hx = if horizontal_right { x + w } else { x - 1 };
        let hy = if vertical_down { y + 8 } else { y + h - 8 };
        let vx = if horizontal_right { x + 8 } else { x + w - 8 };
        let vy = if vertical_down { y + h } else { y - 1 };
        return Some(vec![(hx, hy), (vx, vy)]);
    }
    if id.starts_with("pipe_flange") || id.starts_with("pipe_bracket") || id == "valve_wheel" {
        return None;
    }
    if id.starts_with("pipe_v") {
        return Some(vec![(x + w / 2, y - 1), (x + w / 2, y + h)]);
    }
    // pipe_h*, girders, lintels and horizontal chains run left to right.
    Some(vec![(x - 1, y + h / 2), (x + w, y + h / 2)])
}

/// Whether a placement of a floor, wall or ceiling kind rests on its support (the checks of LR-1 for that kind).
fn kind_supported(l: &RoomLayout, i: usize) -> bool {
    match l.placements[i].anchor {
        Anchor::Floor => floor_supported(l, i),
        Anchor::Ceiling => ceiling_supported(l, i),
        Anchor::Wall => wall_supported(l, i).is_ok(),
        Anchor::Hang => hang_supported(l, i),
        Anchor::Span | Anchor::Free => false,
    }
}

/// A fitting sits on a pipe run (a flange, a bracket or a valve wheel); it has no free end of its own.
fn is_fitting(p: &Placement) -> bool {
    p.anchor == Anchor::Span && span_ends(p).is_none()
}

/// A fitting that may end a run: a collar, or a flange that touches a wall, a floor or a ceiling.
fn is_terminator(p: &Placement) -> bool {
    p.piece.starts_with("pipe_collar") || p.piece.starts_with("pipe_flange")
}

/// The vertical or horizontal orientation of a fitting (`_v`, `_h`; a valve wheel sits on a vertical drop).
fn fitting_runs_vertically(p: &Placement) -> bool {
    p.piece == "valve_wheel" || p.piece.ends_with("_v")
}

/// What the ends of a pipe network resolve to. The guide's LR-1: a span ends on a wall, a pier or a collar,
/// and a pipe run ends in a collar, an elbow or a flange that touches a wall, a ceiling or a floor. This
/// walks each connected run back to a real support: a solid, or a structural piece that is itself anchored
/// (a pier on its wall, a soffit on the ceiling); a joint with another piece of the run only passes the
/// question on to that piece's own ends, and a run that reaches no support at all is reported. Fittings are
/// checked against their run. Returns the reason per failing placement index.
fn span_problems(l: &RoomLayout) -> BTreeMap<usize, String> {
    let layers = |p: &Placement| matches!(p.layer.as_str(), "prop" | "structure");
    let runs: Vec<usize> = (0..l.placements.len())
        .filter(|&i| {
            let p = &l.placements[i];
            layers(p) && p.anchor == Anchor::Span && span_ends(p).is_some()
        })
        .collect();
    // Structural pieces that are themselves anchored are supports; a floating pier is not.
    let anchored: Vec<usize> = (0..l.placements.len())
        .filter(|&i| {
            let p = &l.placements[i];
            layers(p)
                && p.structural
                && matches!(p.anchor, Anchor::Floor | Anchor::Wall | Anchor::Ceiling)
                && kind_supported(l, i)
        })
        .collect();
    let real_support = |x: i32, y: i32| {
        l.solids.iter().any(|s| contains_pt(s, x, y))
            || anchored
                .iter()
                .any(|&j| contains_pt(&l.placements[j].rect, x, y))
    };
    let touches_support = |r: &IRect| {
        let grown = IRect {
            x: r.x - TOL,
            y: r.y - TOL,
            w: r.w + 2 * TOL,
            h: r.h + 2 * TOL,
        };
        l.solids.iter().any(|s| overlap_area(&grown, s) > 0)
            || anchored
                .iter()
                .any(|&j| overlap_area(&grown, &l.placements[j].rect) > 0)
    };
    // Resolve every end of every run piece; join runs that meet.
    let mut parent: Vec<usize> = (0..l.placements.len()).collect();
    fn find(parent: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while parent[r] != r {
            r = parent[r];
        }
        parent[i] = r;
        r
    }
    let mut end_failure: BTreeMap<usize, String> = BTreeMap::new();
    // Terminating fittings (a collar or flange that a run ends in) are judged by the run's end, not as hosts.
    let mut terminating: BTreeSet<usize> = BTreeSet::new();
    let mut grounded: BTreeSet<usize> = BTreeSet::new();
    for &i in &runs {
        for (ex, ey) in span_ends(&l.placements[i]).unwrap_or_default() {
            if real_support(ex, ey) {
                grounded.insert(i);
                continue;
            }
            if let Some(&j) = runs
                .iter()
                .find(|&&j| j != i && contains_pt(&l.placements[j].rect, ex, ey))
            {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                parent[a] = b;
                continue;
            }
            let fitting = l.placements.iter().enumerate().find(|(j, q)| {
                *j != i
                    && layers(q)
                    && (is_fitting(q) || q.piece.starts_with("pipe_collar"))
                    && contains_pt(&q.rect, ex, ey)
            });
            match fitting {
                Some((j, q)) if is_terminator(q) => {
                    terminating.insert(j);
                    let ok = if q.piece.starts_with("pipe_collar") {
                        kind_supported(l, j)
                    } else {
                        touches_support(&q.rect)
                    };
                    if ok {
                        grounded.insert(i);
                    } else {
                        end_failure.entry(i).or_insert_with(|| {
                            format!(
                                "the run ends in a {} at ({}, {}) that touches no wall, floor or ceiling",
                                q.piece, q.rect.x, q.rect.y
                            )
                        });
                    }
                }
                _ => {
                    end_failure.entry(i).or_insert_with(|| {
                        format!(
                            "the end at ({ex}, {ey}) touches no wall, pier, collar, flange or elbow"
                        )
                    });
                }
            }
        }
    }
    // A connected run is grounded when any of its pieces is.
    let mut component_grounded: BTreeSet<usize> = BTreeSet::new();
    for &i in &grounded {
        let root = find(&mut parent, i);
        component_grounded.insert(root);
    }
    let mut out: BTreeMap<usize, String> = BTreeMap::new();
    let roots: Vec<(usize, usize)> = runs.iter().map(|&i| (i, find(&mut parent, i))).collect();
    let failing_roots: BTreeSet<usize> = roots
        .iter()
        .filter(|(i, _)| end_failure.contains_key(i))
        .map(|&(_, r)| r)
        .collect();
    let mut bad_roots = failing_roots.clone();
    for &(i, root) in &roots {
        if let Some(e) = end_failure.get(&i) {
            out.insert(i, e.clone());
        } else if !component_grounded.contains(&root) {
            // A closed run with no free end that touches no support at all: said once, on its first piece.
            bad_roots.insert(root);
            if roots.iter().find(|&&(_, r)| r == root).map(|&(j, _)| j) == Some(i) {
                out.insert(
                    i,
                    "the run reaches no wall, floor, ceiling or anchored pier".to_owned(),
                );
            }
        }
    }
    // A fitting is only as good as the whole connected run it sits on.
    for (j, q) in l.placements.iter().enumerate() {
        if !layers(q) || !is_fitting(q) {
            continue;
        }
        let (cx, cy) = (q.cx(), q.cy());
        let vertical = fitting_runs_vertically(q);
        let host = runs.iter().copied().find(|&i| {
            let r = &l.placements[i];
            let r_vertical = r.piece.starts_with("pipe_v");
            contains_pt(&r.rect, cx, cy) && r_vertical == vertical && r.piece.starts_with("pipe_")
        });
        match host {
            None if terminating.contains(&j) || q.piece.starts_with("pipe_collar") => {}
            None => {
                out.insert(j, "a pipe fitting that sits on no pipe run".to_owned());
            }
            Some(i) => {
                let root = find(&mut parent, i);
                if bad_roots.contains(&root) {
                    out.insert(
                        j,
                        "a pipe fitting on a run that reaches no support".to_owned(),
                    );
                }
            }
        }
    }
    out
}

/// LR-1: every prop and structure placement rests on a support.
pub fn lr1_anchored(l: &RoomLayout) -> Vec<Violation> {
    let mut out = Vec::new();
    let spans = span_problems(l);
    for (i, p) in l.placements.iter().enumerate() {
        if !matches!(p.layer.as_str(), "prop" | "structure") {
            continue;
        }
        let fail = |reason: String| v(&l.room, "LR-1", &p.piece, p.rect.x, p.rect.y, reason);
        match p.anchor {
            Anchor::Free => out.push(fail(
                "a free piece on the prop or structure layer (free is for backwall decals and parallax)"
                    .to_owned(),
            )),
            Anchor::Floor => {
                if !floor_supported(l, i) {
                    out.push(fail(format!(
                        "floor piece with its bottom at {} is not on the walking line or a platform top",
                        p.bottom()
                    )));
                }
            }
            Anchor::Ceiling => {
                if !ceiling_supported(l, i) {
                    out.push(fail(format!(
                        "ceiling piece with its top at {} is not on the ceiling underside or a soffit",
                        p.rect.y
                    )));
                }
            }
            Anchor::Wall => {
                if let Err(e) = wall_supported(l, i) {
                    out.push(fail(format!("wall piece: {e}")));
                }
            }
            Anchor::Hang => {
                if !hang_supported(l, i) {
                    out.push(fail(
                        "hung piece with no chain, rod or cable up to a ceiling or girder".to_owned(),
                    ));
                }
            }
            Anchor::Span => {
                if let Some(e) = spans.get(&i) {
                    out.push(fail(format!("span piece: {e}")));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-2

/// LR-2: no structural piece is cut by the room edge or by a solid it is not designed to meet. One line per
/// cut piece.
pub fn lr2_whole(l: &RoomLayout, room: &RoomRules) -> Vec<Violation> {
    let mut out = Vec::new();
    for (i, p) in l.placements.iter().enumerate() {
        if !p.structural {
            continue;
        }
        let fail = |reason: String| v(&l.room, "LR-2", &p.piece, p.rect.x, p.rect.y, reason);
        if !p.edge_ok {
            if p.rect.x < 0 && !room.edge_continues.contains(&Side::Left) {
                out.push(fail("cut by the left room edge".to_owned()));
            }
            if p.right() > l.width && !room.edge_continues.contains(&Side::Right) {
                out.push(fail("cut by the right room edge".to_owned()));
            }
        }
        // An arch (a ring, a pier, a threshold) cut by a drawn solid it is not designed to meet besides the
        // collision tiles below: a soffit, the drawn underside of the lane ceiling slab, or a wall opening
        // (a breach, a niche, a window frame) drawn over it (ENVR-AD8). Other structural pieces (girders,
        // ledges, steps) are not solids and do not cut an arch; two structural pieces overlapping is not
        // what the guide's LR-2 asks.
        if is_arch_family(&p.piece) && p.layer == "structure" {
            let cutters: Vec<&Placement> = l
                .placements
                .iter()
                .enumerate()
                .filter(|&(j, q)| j != i && cuts_arches(q))
                .map(|(_, q)| q)
                .filter(|q| {
                    let area = overlap_area(&p.rect, &q.rect);
                    area > 0 && area < i64::from(p.rect.w) * i64::from(p.rect.h)
                })
                .collect();
            if let Some(first) = cutters.first() {
                out.push(fail(format!(
                    "cut by {} x{} from ({}, {})",
                    first.piece,
                    cutters.len(),
                    first.rect.x,
                    first.rect.y
                )));
            }
        }
        // Partly inside a solid that a collision tile draws, unless the piece is a floor piece, a skin or an
        // edge-ok run (a soffit runs into the end walls by design).
        if p.anchor != Anchor::Floor && !p.edge_ok {
            for s in &l.drawn_solids {
                let area = overlap_area(&p.rect, s);
                if area > 0
                    && area < i64::from(p.rect.w) * i64::from(p.rect.h)
                    && x_overlap(&p.rect, s) > 4
                    && y_overlap(&p.rect, s) > 4
                {
                    out.push(fail(format!(
                        "cut by the solid at ({}, {}, {}, {})",
                        s.x, s.y, s.w, s.h
                    )));
                    break;
                }
            }
        }
    }
    out
}

/// Whether `q` is a drawn solid-like piece that cuts an arch it overlaps: a soffit (a structural ceiling
/// piece) or a wall opening (a structural wall piece that is not part of an arch).
fn cuts_arches(q: &Placement) -> bool {
    q.structural
        && q.layer == "structure"
        && !is_arch_family(&q.piece)
        && matches!(q.anchor, Anchor::Ceiling | Anchor::Wall)
}

// ---------------------------------------------------------------------------------------------- LR-3

/// The ground tier is the lowest tier of arch rings; the others are upper tiers.
fn arch_tiers(l: &RoomLayout) -> BTreeMap<i32, Vec<&Placement>> {
    let mut tiers: BTreeMap<i32, Vec<&Placement>> = BTreeMap::new();
    for p in l
        .placements
        .iter()
        .filter(|p| p.piece.starts_with("arch_ring_"))
    {
        tiers.entry(p.rect.y).or_default().push(p);
    }
    for v in tiers.values_mut() {
        v.sort_by_key(|p| p.rect.x);
    }
    tiers
}

/// LR-3: arch bays share one pitch, fit the span between the end walls, are at least 304 px wide, and the
/// upper tiers stay inside what the backdrop allows.
pub fn lr3_arch_rhythm(l: &RoomLayout, rules: &RulesFile, room: &RoomRules) -> Vec<Violation> {
    let mut out = Vec::new();
    let tiers = arch_tiers(l);
    let backdrop = rules.backdrops.get(&room.backdrop);
    let upper = tiers.len().saturating_sub(1);
    if let Some(b) = backdrop
        && !b.free
        && upper > b.max_upper_tiers
    {
        let first = tiers.values().next().and_then(|t| t.first()).copied();
        if let Some(p) = first {
            out.push(v(
                &l.room,
                "LR-3",
                &p.piece,
                p.rect.x,
                p.rect.y,
                format!(
                    "{upper} upper arch tiers, {} allows {}",
                    b.name, b.max_upper_tiers
                ),
            ));
        }
    }
    let (left_wall, right_wall) = (16, l.width - 16);
    for (y, bays) in &tiers {
        // Bay extent: a ring sits 16 px right of its bay origin and the bay is 304 px wide.
        let pitches: BTreeSet<i32> = bays.windows(2).map(|w| w[1].rect.x - w[0].rect.x).collect();
        if pitches.len() > 1 {
            out.push(v(
                &l.room,
                "LR-3",
                &bays[0].piece,
                bays[0].rect.x,
                *y,
                format!(
                    "tier y {y} has {} different bay pitches {pitches:?}",
                    pitches.len()
                ),
            ));
        }
        let first = bays[0].rect.x - 16;
        let last = bays[bays.len() - 1].rect.x - 16 + BAY_W;
        let (ml, mr) = (first - left_wall, right_wall - last);
        if (ml - mr).abs() > 16 {
            out.push(v(
                &l.room,
                "LR-3",
                &bays[0].piece,
                bays[0].rect.x,
                *y,
                format!("tier y {y} end margins differ: {ml} left, {mr} right"),
            ));
        }
    }
    // Bay width: pier to pier on each bay.
    for pl in l.named("pier_l") {
        let r = l
            .named("pier_r")
            .filter(|q| q.rect.y == pl.rect.y && q.rect.x > pl.rect.x)
            .map(|q| q.right())
            .min();
        if let Some(r) = r
            && r - pl.rect.x < BAY_W
        {
            out.push(v(
                &l.room,
                "LR-3",
                "pier_l",
                pl.rect.x,
                pl.rect.y,
                format!(
                    "a bay {} px wide, the narrowest allowed is {BAY_W}",
                    r - pl.rect.x
                ),
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-4

/// LR-4: exactly one landmark placement, tall enough, in the first or the fight view, lit, and not the
/// landmark of the neighbouring rooms.
pub fn lr4_one_landmark(
    l: &RoomLayout,
    room: &RoomRules,
    neighbours: [Option<&str>; 2],
) -> Vec<Violation> {
    let Some(id) = room.landmark.as_deref() else {
        return vec![v(
            &l.room,
            "LR-4",
            "-",
            0,
            0,
            format!("no landmark piece declared ({})", room.landmark_note),
        )];
    };
    let found: Vec<&Placement> = l.named(id).collect();
    if found.len() != 1 {
        return vec![v(
            &l.room,
            "LR-4",
            id,
            0,
            0,
            format!(
                "the landmark is placed {} times, exactly one is required",
                found.len()
            ),
        )];
    }
    let p = found[0];
    let mut out = Vec::new();
    let fail = |reason: String| v(&l.room, "LR-4", id, p.rect.x, p.rect.y, reason);
    let need = if l.walk_y - 32 > 360 { 96 } else { 64 };
    if p.rect.h < need {
        out.push(fail(format!(
            "the landmark is {} px tall, at least {need} required",
            p.rect.h
        )));
    }
    if !contains_pt(&l.first_view, p.cx(), p.cy()) && !contains_pt(&l.fight_view, p.cx(), p.cy()) {
        out.push(fail(
            "the landmark lies outside the first view and the main fight view".to_owned(),
        ));
    }
    let lit = p.has_light
        || l.lights.iter().any(|pt| {
            (i64::from(pt.x - p.cx())).pow(2) + (i64::from(pt.y - p.cy())).pow(2) <= 160 * 160
        });
    if !lit {
        out.push(fail(
            "no light within 160 px of the landmark and it emits none".to_owned(),
        ));
    }
    for n in neighbours.into_iter().flatten() {
        if n == id {
            out.push(fail(
                "the landmark is the previous or the next room's landmark".to_owned(),
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-5

/// LR-5: enough foreground, none too big, none wide inside the actor band, none over a door, the exit, a
/// hazard telegraph or an enemy spawn column.
pub fn lr5_foreground(l: &RoomLayout, room: &RoomRules) -> Vec<Violation> {
    let mut out = Vec::new();
    let fg: Vec<&Placement> = l.of_layer(&["foreground"]).collect();
    let need = (room.foreground_min * f64::from(l.width) / f64::from(VIEW_W)).ceil() as usize;
    if fg.len() < need {
        out.push(v(
            &l.room,
            "LR-5",
            "-",
            0,
            0,
            format!(
                "{} foreground placements, {need} required ({} per 640 px)",
                fg.len(),
                room.foreground_min
            ),
        ));
    }
    for p in fg {
        let fail = |reason: String| v(&l.room, "LR-5", &p.piece, p.rect.x, p.rect.y, reason);
        let area = i64::from(p.rect.w) * i64::from(p.rect.h);
        if area * 100 > i64::from(FOREGROUND_MAX_PCT) * i64::from(VIEW_W) * i64::from(VIEW_H) {
            out.push(fail(format!(
                "covers more than {FOREGROUND_MAX_PCT} percent of a 640x360 view"
            )));
        }
        let in_band = p.rect.y < l.walk_y && p.bottom() > l.walk_y - ACTOR_BAND;
        if in_band && p.rect.w > ACTOR_BAND_MAX_W {
            out.push(fail(format!(
                "{} px wide inside the actor band, at most {ACTOR_BAND_MAX_W}",
                p.rect.w
            )));
        }
        for k in &l.keep_clear {
            if overlap_area(&p.rect, &k.rect) > 0 {
                out.push(fail(format!(
                    "covers the {} at ({}, {})",
                    k.kind, k.rect.x, k.rect.y
                )));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-6

fn flame(p: &Placement) -> (i32, i32) {
    (p.rect.x + TORCH_FLAME.0, p.rect.y + TORCH_FLAME.1)
}

/// The torch tier: ground (the flame within 200 px of the walking line) or a number of 272 px tiers up.
fn torch_tier(l: &RoomLayout, p: &Placement) -> i32 {
    let (_, fy) = flame(p);
    ((l.walk_y - fy) / 272).max(0)
}

/// LR-6: torch spacing, torches per view, the unlit stretch, pier torches that bake their own light, and
/// the static light budget per view.
pub fn lr6_torches(l: &RoomLayout, rules: &RulesFile, room: &RoomRules) -> Vec<Violation> {
    let mut out = Vec::new();
    let torches: Vec<&Placement> = l.named("torch_wall").collect();
    let piers: Vec<&Placement> = l
        .placements
        .iter()
        .filter(|p| p.layer == "structure" && (p.piece == "pier_l" || p.piece == "pier_r"))
        .collect();
    let on_pier = |p: &Placement| {
        let (fx, fy) = flame(p);
        piers.iter().any(|q| contains_pt(&q.rect, fx, fy))
    };
    // Pools: a torch_pool decal centred on the flame (the pool piece anchor is 120, 130).
    let pools: Vec<&Placement> = l
        .placements
        .iter()
        .filter(|p| p.piece.starts_with("torch_pool_"))
        .collect();
    let pooled = |p: &Placement| {
        let (fx, fy) = flame(p);
        // The composer puts the pool 8 px right of and 28 px below the flame centre; within 48 px it is
        // the torch's own pool.
        pools
            .iter()
            .any(|q| (q.rect.x + 120 - fx).abs() <= 48 && (q.rect.y + 130 - fy).abs() <= 48)
    };
    for p in &torches {
        if on_pier(p) && pooled(p) {
            out.push(v(
                &l.room,
                "LR-6",
                &p.piece,
                p.rect.x,
                p.rect.y,
                "a light pool at a pier torch (the pier bakes its own light)".to_owned(),
            ));
        }
    }
    for (i, a) in torches.iter().enumerate() {
        for b in &torches[i + 1..] {
            let (fa, fb) = (flame(a), flame(b));
            let d = f64::from(fa.0 - fb.0).hypot(f64::from(fa.1 - fb.1));
            let (lo, hi) = if a.rect.x <= b.rect.x { (a, b) } else { (b, a) };
            if d < f64::from(TORCH_SPRITE_GAP) {
                out.push(v(
                    &l.room,
                    "LR-6",
                    &lo.piece,
                    lo.rect.x,
                    lo.rect.y,
                    format!("two torch sprites {d:.0} px apart (at least {TORCH_SPRITE_GAP}), the other at ({}, {})", hi.rect.x, hi.rect.y),
                ));
            } else if torch_tier(l, a) == torch_tier(l, b)
                && pooled(a)
                && pooled(b)
                && !(on_pier(a) && on_pier(b))
                && (fa.0 - fb.0).abs() < POOLED_TORCH_GAP
            {
                out.push(v(
                    &l.room,
                    "LR-6",
                    &lo.piece,
                    lo.rect.x,
                    lo.rect.y,
                    format!(
                        "pooled torches {} px apart on one tier (at least {POOLED_TORCH_GAP}), the other at ({}, {})",
                        (fa.0 - fb.0).abs(),
                        hi.rect.x,
                        hi.rect.y
                    ),
                ));
            }
        }
    }
    // At most three torches per 640 px.
    let mut xs: Vec<i32> = torches.iter().map(|p| flame(p).0).collect();
    xs.sort_unstable();
    let mut worst = (0usize, 0i32);
    for &a in &xs {
        let n = xs.iter().filter(|&&x| x >= a && x < a + VIEW_W).count();
        if n > worst.0 {
            worst = (n, a);
        }
    }
    if worst.0 > TORCHES_PER_VIEW {
        out.push(v(
            &l.room,
            "LR-6",
            "torch_wall",
            worst.1,
            0,
            format!(
                "{} torches within 640 px from x {} (at most {TORCHES_PER_VIEW})",
                worst.0, worst.1
            ),
        ));
    }
    // An unlit stretch of at least 400 px in every 1280 px of a wide room.
    if l.width >= 1280 && !room.unlit_exempt {
        let mut lights: Vec<i32> = l.lights.iter().map(|p| p.x).collect();
        lights.sort_unstable();
        let mut left = 0;
        let mut worst: Option<(i32, i32)> = None;
        while left + 1280 <= l.width {
            let mut prev = left;
            let mut gap = 0;
            for &x in lights.iter().filter(|&&x| x >= left && x < left + 1280) {
                gap = gap.max(x - prev);
                prev = x;
            }
            gap = gap.max(left + 1280 - prev);
            if gap < UNLIT_STRETCH && worst.is_none_or(|(g, _)| gap < g) {
                worst = Some((gap, left));
            }
            left += 160;
        }
        if let Some((gap, at)) = worst {
            out.push(v(
                &l.room,
                "LR-6",
                "-",
                at,
                0,
                format!("the longest unlit stretch in the 1280 px from x {at} is {gap} px (at least {UNLIT_STRETCH})"),
            ));
        }
    }
    // The static light budget of ENVR-AD2.
    if let Some((left, n)) = l.light_counts.iter().max_by_key(|(_, n)| *n).copied()
        && n > rules.light_cap_per_view
    {
        out.push(v(
            &l.room,
            "LR-6",
            "-",
            left,
            0,
            format!(
                "{n} static lights reach the 640x360 view at x {left} (cap {})",
                rules.light_cap_per_view
            ),
        ));
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-7

/// The cells of a window's bounding box that hold no wall tile: where the parallax shows through.
fn aperture_cells(l: &RoomLayout, w: &Window) -> Vec<(i32, i32)> {
    let t = l.tile;
    let mut out = Vec::new();
    for r in w.bounds.y.div_euclid(t)..=(w.bounds.y + w.bounds.h - 1).div_euclid(t) {
        for c in w.bounds.x.div_euclid(t)..=(w.bounds.x + w.bounds.w - 1).div_euclid(t) {
            if !l.cell(&l.backwall, c, r) && !l.cell(&l.collision, c, r) {
                out.push((c, r));
            }
        }
    }
    out
}

/// LR-7 (the Rust half): no backwall tile inside an aperture and no backwall decal drawn over one, after
/// the ENV-FIX-01 clip. The pixel half is `scripts/check_room_apertures.py`.
pub fn lr7_apertures_empty(l: &RoomLayout) -> Vec<Violation> {
    let mut out = Vec::new();
    let t = l.tile;
    for w in &l.windows {
        let owner = &l.placements[w.owner];
        // An upper tier is a blind arcade by design (LR-3 counts the tiers); only a ground window, the one
        // that reaches the floor, has to show the parallax.
        if w.rect.y + w.rect.h < l.walk_y - l.deck_top - 8 {
            continue;
        }
        let mut bricks = Vec::new();
        for r in w.bounds.y.div_euclid(t)..=(w.bounds.y + w.bounds.h - 1).div_euclid(t) {
            for c in w.bounds.x.div_euclid(t)..=(w.bounds.x + w.bounds.w - 1).div_euclid(t) {
                if l.cell(&l.backwall, c, r) && w.contains_cell(c * t, r * t, t) {
                    bricks.push((c, r));
                }
            }
        }
        if bricks.len() > BLIND_ARCH_TOLERANCE {
            out.push(v(
                &l.room,
                "LR-7",
                &owner.piece,
                owner.rect.x,
                owner.rect.y,
                format!(
                    "{} backwall tiles inside the aperture, first at cell {:?} (a blind arch)",
                    bricks.len(),
                    bricks[0]
                ),
            ));
        }
    }
    // Decals: per placement, the drawn parts that overlap an aperture cell.
    let mut flagged: BTreeSet<usize> = BTreeSet::new();
    for w in &l.windows {
        let cells = aperture_cells(l, w);
        for (piece, index, rect) in &l.decal_parts {
            if flagged.contains(index) {
                continue;
            }
            let hit = cells.iter().find(|&&(c, r)| {
                let cell = IRect {
                    x: c * t,
                    y: r * t,
                    w: t,
                    h: t,
                };
                overlap_area(rect, &cell) > 0
            });
            if let Some(&(c, r)) = hit {
                flagged.insert(*index);
                let at = l
                    .placements
                    .iter()
                    .find(|p| p.layer == "backwall_decal" && p.index == *index)
                    .map_or((rect.x, rect.y), |p| (p.rect.x, p.rect.y));
                out.push(v(
                    &l.room,
                    "LR-7",
                    piece,
                    at.0,
                    at.1,
                    format!("a backwall decal is drawn over the aperture at cell ({c}, {r})"),
                ));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-8

/// LR-8: every 320 px of the floor band holds a floor dressing, no bare run is longer than 320 px and the
/// same decal is not repeated at a fixed pitch more than three times in a row.
pub fn lr8_floor_band(l: &RoomLayout, rules: &RulesFile) -> Vec<Violation> {
    let mut out = Vec::new();
    let band = IRect {
        x: 0,
        y: l.walk_y - 24,
        w: l.width,
        h: 24 + l.tile * 3,
    };
    let mut dress: Vec<&Placement> = l
        .placements
        .iter()
        .filter(|p| rules.floor_dressing.contains(&p.piece) && overlap_area(&p.rect, &band) > 0)
        .collect();
    dress.sort_by_key(|p| p.rect.x);
    // Bare runs between the walls (16 px each side).
    let mut at = 16;
    let mut longest = (0, 16);
    for p in &dress {
        if p.rect.x - at > longest.0 {
            longest = (p.rect.x - at, at);
        }
        at = at.max(p.right());
    }
    if l.width - 16 - at > longest.0 {
        longest = (l.width - 16 - at, at);
    }
    if longest.0 > FLOOR_BARE_MAX {
        out.push(v(
            &l.room,
            "LR-8",
            "-",
            longest.1,
            l.walk_y,
            format!(
                "a bare run of floor band {} px long (at most {FLOOR_BARE_MAX})",
                longest.0
            ),
        ));
    }
    // The same decal at one pitch four or more times in a row.
    let mut by_piece: BTreeMap<&str, Vec<i32>> = BTreeMap::new();
    for p in &dress {
        by_piece.entry(p.piece.as_str()).or_default().push(p.rect.x);
    }
    for (piece, xs) in by_piece {
        // `run` counts the placements in the current equal-pitch chain.
        let mut run = 1;
        for i in 1..xs.len() {
            if i >= 2 && xs[i] - xs[i - 1] == xs[i - 1] - xs[i - 2] {
                run += 1;
            } else {
                run = 2;
            }
            if run >= 4 {
                out.push(v(
                    &l.room,
                    "LR-8",
                    piece,
                    xs[i - 3],
                    l.walk_y,
                    format!(
                        "repeated at a fixed pitch of {} px more than 3 times in a row",
                        xs[i] - xs[i - 1]
                    ),
                ));
                break;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- LR-9

/// LR-9: a room uses only the pieces of its zone's kit list and the shared base; magenta light only in the
/// Juicer's zone.
pub fn lr9_zone_kit(
    l: &RoomLayout,
    rules: &RulesFile,
    room: &RoomRules,
    allowed: &BTreeSet<String>,
) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for p in &l.placements {
        if !allowed.contains(&p.piece) && seen.insert(p.piece.as_str()) {
            out.push(v(
                &l.room,
                "LR-9",
                &p.piece,
                p.rect.x,
                p.rect.y,
                format!(
                    "not in the kit list of zone {} ({})",
                    room.zone,
                    rules
                        .zones
                        .get(&room.zone.to_string())
                        .map_or("?", |z| z.name.as_str())
                ),
            ));
        }
    }
    if room.zone != rules.magenta_zone
        && let Some(m) = l.magenta_lights.first()
    {
        out.push(v(
            &l.room,
            "LR-9",
            "-",
            m.x,
            m.y,
            format!(
                "{} magenta light emitters outside zone {}",
                l.magenta_lights.len(),
                rules.magenta_zone
            ),
        ));
    }
    out
}

// --------------------------------------------------------------------------------------------- LR-10

/// LR-10: the room is composed with its declared backdrop type.
pub fn lr10_backdrop(l: &RoomLayout, rules: &RulesFile, room: &RoomRules) -> Vec<Violation> {
    let mut out = Vec::new();
    let Some(b) = rules.backdrops.get(&room.backdrop) else {
        return vec![v(
            &l.room,
            "LR-10",
            "-",
            0,
            0,
            format!("backdrop {:?} is not defined", room.backdrop),
        )];
    };
    if b.free {
        return out;
    }
    let far = room.parallax_far.as_ref().unwrap_or(&b.parallax_far);
    let mid = room.parallax_mid.as_ref().unwrap_or(&b.parallax_mid);
    for (layer, want) in [("parallax_far", far), ("parallax_mid", mid)] {
        let have: Vec<&str> = l
            .parallax
            .iter()
            .filter(|(name, _)| name == layer)
            .map(|(_, piece)| piece.as_str())
            .collect();
        let want: Vec<&str> = want.iter().map(String::as_str).collect();
        if have != want {
            out.push(v(
                &l.room,
                "LR-10",
                have.first().copied().unwrap_or("-"),
                0,
                0,
                format!("{layer} is {have:?}, {} uses {want:?}", b.name),
            ));
        }
    }
    let rings = !arch_tiers(l).is_empty();
    match (b.arches, rings) {
        (Arches::Forbidden, true) => out.push(v(
            &l.room,
            "LR-10",
            "arch_ring_a",
            0,
            0,
            format!("{} has no arch rings, the room has some", b.name),
        )),
        (Arches::Required, false) => out.push(v(
            &l.room,
            "LR-10",
            "-",
            0,
            0,
            format!("{} needs the ground arch rings, the room has none", b.name),
        )),
        _ => {}
    }
    out
}

// --------------------------------------------------------------------------------------------- LR-11

/// LR-11: no dressing overlaps a solid; no foreground piece (drawn over the actors) overlaps a door, the
/// exit, a hazard telegraph or an enemy spawn column. Props are drawn behind the actors, so a prop that
/// stands in front of the exit marker's rect hides nothing.
pub fn lr11_gameplay_clear(l: &RoomLayout) -> Vec<Violation> {
    let mut out = Vec::new();
    for p in l.of_layer(&["prop", "foreground"]) {
        let fail = |reason: String| v(&l.room, "LR-11", &p.piece, p.rect.x, p.rect.y, reason);
        // A floor piece stands on the deck and may overlap its top by the foot tolerance only.
        let body = IRect {
            x: p.rect.x,
            y: p.rect.y,
            w: p.rect.w,
            h: if p.anchor == Anchor::Floor {
                p.rect.h - STACK_SINK
            } else {
                p.rect.h
            },
        };
        // The exit and door pieces are the openings in the walls themselves; a collision-only slab (the lane
        // ceiling) is not drawn, so a pipe crossing it overlaps nothing the player sees.
        let own =
            p.piece.contains("portal") || p.piece.contains("_door") || p.piece.contains("_exit");
        if !own && let Some(s) = l.drawn_solids.iter().find(|s| overlap_area(&body, s) > 0) {
            out.push(fail(format!(
                "overlaps the solid at ({}, {}, {}, {})",
                s.x, s.y, s.w, s.h
            )));
        }
        if p.layer == "foreground" {
            for k in &l.keep_clear {
                if overlap_area(&p.rect, &k.rect) > 0 {
                    out.push(fail(format!(
                        "covers the {} at ({}, {})",
                        k.kind, k.rect.x, k.rect.y
                    )));
                }
            }
        }
    }
    out
}

// --------------------------------------------------------------------------------------------- LR-12

/// LR-12: no more than [`MAX_LIGHTS`] light emitters (the size of the lighting pass's uniform array) reach
/// any 640x360 view. The 24 static lights of ENVR-AD2 (LR-6) are the stricter budget, so this rule only
/// fires when the pass itself would have to drop lights.
pub fn lr12_light_rules(l: &RoomLayout) -> Vec<Violation> {
    match l.light_counts.iter().max_by_key(|(_, n)| *n) {
        Some(&(left, n)) if n > MAX_LIGHTS => vec![v(
            &l.room,
            "LR-12",
            "-",
            left,
            0,
            format!(
                "{n} lights reach the 640x360 view at x {left} (the lighting pass holds {MAX_LIGHTS})"
            ),
        )],
        _ => Vec::new(),
    }
}
