//! ENV-FINISH-ELEMENTAL: the scalded (`burned`) and `dissolved` finishes of the goblin and the llama.
//!
//! Pure, Bevy-free **presentation** code (`docs/02-art/env-finish-elemental-spec.md`). A lethal steam hit scalds the
//! body and a lethal acid hit dissolves it into a residue pool; the presenter ([`crate::death_present`]) draws one of
//! six sheets (goblin A, goblin B and the llama, each scalded and dissolved) where the body stood. Nothing here is read
//! by the simulation, stored in simulation state, mixed into a replay hash or carried by an event.
//!
//! An [`ElementalArt`] reads one sheet's manifest (`elemental_finish` block: tick rows, tags and the timeline of
//! ELEM-AD6) and its pixel-grid source, and composes the [`Sheet`] per gore preset with the same code as the death
//! poses ([`SheetSource`]): `steam`, `acid` and `molten` are drawn at every preset, `gore` is hidden at preset 1.
//! The playback is a pure function of the ticks since the defeat ([`ElementalArt::frame_at`]).

use std::path::Path;

use serde::Deserialize;

use crate::gore::{GorePreset, LLAMA_VARIANT, Sheet, SheetSource};

/// The two finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementalKind {
    /// A steam kill: boiled pale, blistered, steaming.
    Burned,
    /// An acid kill: eaten into a residue pool.
    Dissolved,
}

impl ElementalKind {
    pub const ALL: [Self; 2] = [Self::Burned, Self::Dissolved];

    pub const fn index(self) -> usize {
        match self {
            Self::Burned => 0,
            Self::Dissolved => 1,
        }
    }
}

/// The sets of one kind: goblin variant A, goblin variant B and the llama (the presenter's death variants 0, 1 and
/// [`LLAMA_VARIANT`]).
pub const ELEMENTAL_SETS: usize = 3;
/// Sheets in a full art set: [`ElementalKind::ALL`] times [`ELEMENTAL_SETS`].
pub const ELEMENTAL_SHEETS: usize = 2 * ELEMENTAL_SETS;

/// The set of a death variant (goblin A, goblin B, llama), `None` for a variant with no elemental art (the Engineer,
/// the troglodytes).
pub const fn set_of_variant(variant: usize) -> Option<usize> {
    match variant {
        0 | 1 => Some(variant),
        LLAMA_VARIANT => Some(2),
        _ => None,
    }
}

/// Index of the sheet of `kind` and `set` in a full art set.
pub const fn sheet_index(kind: ElementalKind, set: usize) -> usize {
    kind.index() * ELEMENTAL_SETS + set
}

/// The manifest of the sheet of `kind` and `set`.
pub const fn manifest_path(kind: ElementalKind, set: usize) -> &'static str {
    match (kind, set) {
        (ElementalKind::Burned, 0) => "assets/manifests/goblin_a_burned_h36.json",
        (ElementalKind::Burned, 1) => "assets/manifests/goblin_b_burned_h36.json",
        (ElementalKind::Burned, _) => "assets/manifests/llama_burned_h64.json",
        (ElementalKind::Dissolved, 0) => "assets/manifests/goblin_a_dissolved_h36.json",
        (ElementalKind::Dissolved, 1) => "assets/manifests/goblin_b_dissolved_h36.json",
        (ElementalKind::Dissolved, _) => "assets/manifests/llama_dissolved_h64.json",
    }
}

#[derive(Deserialize)]
struct Manifest {
    grid_source: String,
    frame_size: [i32; 2],
    pivot: [i32; 2],
    elemental_finish: Block,
}

#[derive(Deserialize)]
struct Block {
    tick_hz: u64,
    frames: Vec<Row>,
    timeline: TimelineRaw,
}

#[derive(Deserialize)]
struct Row {
    index: usize,
    tag: String,
    ticks: Option<u64>,
}

#[derive(Deserialize)]
struct TimelineRaw {
    start_tag: String,
    remains_tag: String,
    remains_hold_ticks: u64,
    loop_tag: String,
    loop_ticks: u64,
    end_tag: String,
}

/// One sheet of the finish: its pixel source, its frame rows and its timeline.
#[derive(Debug)]
pub struct ElementalArt {
    pub kind: ElementalKind,
    /// 0 goblin A, 1 goblin B, 2 llama.
    pub set: usize,
    pub frame_size: (i32, i32),
    /// The pivot (contact row) of a frame: the same as the death poses of the species, so the sheet is drawn exactly
    /// where the death poses go.
    pub pivot: (i32, i32),
    source: SheetSource,
    /// `(frame, ticks)` of the tag that plays first (the death itself).
    start: Vec<(usize, u64)>,
    remains: usize,
    remains_hold: u64,
    /// `(frame, ticks)` of the looped ambient frames (wisps, bubbles).
    looped: Vec<(usize, u64)>,
    loop_ticks: u64,
    end: usize,
}

impl ElementalArt {
    /// Read the sheet of `kind` and `set` below `root` (the repository root).
    pub fn load(root: &Path, kind: ElementalKind, set: usize) -> Result<Self, String> {
        let path = manifest_path(kind, set);
        let read = |p: &str| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));
        let manifest: Manifest =
            serde_json::from_str(&read(path)?).map_err(|e| format!("{path}: {e}"))?;
        let source = SheetSource::parse(&read(&manifest.grid_source)?)
            .map_err(|e| format!("{}: {e}", manifest.grid_source))?;
        Self::build(kind, set, manifest, source).map_err(|e| format!("{path}: {e}"))
    }

    /// The six sheets in [`sheet_index`] order.
    pub fn load_all(root: &Path) -> Result<Vec<Self>, String> {
        let mut out = Vec::with_capacity(ELEMENTAL_SHEETS);
        for kind in ElementalKind::ALL {
            for set in 0..ELEMENTAL_SETS {
                out.push(Self::load(root, kind, set)?);
            }
        }
        Ok(out)
    }

    fn build(
        kind: ElementalKind,
        set: usize,
        manifest: Manifest,
        source: SheetSource,
    ) -> Result<Self, String> {
        let block = manifest.elemental_finish;
        if block.tick_hz != 60 {
            return Err(format!("tick_hz {} is not 60", block.tick_hz));
        }
        let frame_size = (manifest.frame_size[0], manifest.frame_size[1]);
        if source.canvas() != frame_size || source.frame_count() != block.frames.len() {
            return Err("manifest and grid disagree".into());
        }
        for (i, row) in block.frames.iter().enumerate() {
            if row.index != i {
                return Err(format!("frame row {i} is not at its index"));
            }
        }
        let timeline = block.timeline;
        let rows_of = |tag: &str| -> Result<Vec<(usize, Option<u64>)>, String> {
            let rows: Vec<_> = block
                .frames
                .iter()
                .filter(|r| r.tag == tag)
                .map(|r| (r.index, r.ticks))
                .collect();
            if rows.is_empty() {
                Err(format!("no frame carries the tag {tag:?}"))
            } else {
                Ok(rows)
            }
        };
        let timed = |tag: &str| -> Result<Vec<(usize, u64)>, String> {
            rows_of(tag)?
                .into_iter()
                .map(|(f, t)| {
                    t.map(|t| (f, t))
                        .ok_or(format!("{tag}: frame {f} has no ticks"))
                })
                .collect()
        };
        Ok(Self {
            kind,
            set,
            frame_size,
            pivot: (manifest.pivot[0], manifest.pivot[1]),
            source,
            start: timed(&timeline.start_tag)?,
            remains: rows_of(&timeline.remains_tag)?[0].0,
            remains_hold: timeline.remains_hold_ticks,
            looped: timed(&timeline.loop_tag)?,
            loop_ticks: timeline.loop_ticks,
            end: rows_of(&timeline.end_tag)?[0].0,
        })
    }

    pub fn frame_count(&self) -> usize {
        self.source.frame_count()
    }

    /// The sheet composed for `preset`.
    pub fn compose(&self, preset: GorePreset) -> Result<Sheet, String> {
        self.source.compose(preset)
    }

    /// Ticks of the death itself (the first tag), before the remains frame.
    pub fn death_ticks(&self) -> u64 {
        self.start.iter().map(|(_, t)| t).sum()
    }

    /// Ticks after which the sheet stops changing: the death, the remains hold and (unless `reduced_motion`) the
    /// ambient loop. The corpse counts as settled from here.
    pub fn settle_ticks(&self, reduced_motion: bool) -> u64 {
        self.death_ticks() + self.remains_hold + if reduced_motion { 0 } else { self.loop_ticks }
    }

    /// The sheet frame `age` ticks after the defeat: the death frames, the remains frame for its hold, the ambient loop
    /// for its length, then the held last frame. With `reduced_motion` the loop is skipped: the remains frame jumps
    /// straight to the held last frame (the death itself still plays).
    pub fn frame_at(&self, age: u64, reduced_motion: bool) -> usize {
        let mut t = age;
        for &(frame, ticks) in &self.start {
            if t < ticks {
                return frame;
            }
            t -= ticks;
        }
        if t < self.remains_hold {
            return self.remains;
        }
        t -= self.remains_hold;
        if reduced_motion || t >= self.loop_ticks {
            return self.end;
        }
        let period: u64 = self.looped.iter().map(|(_, k)| k).sum();
        let mut u = t % period.max(1);
        for &(frame, ticks) in &self.looped {
            if u < ticks {
                return frame;
            }
            u -= ticks;
        }
        self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn all() -> Vec<ElementalArt> {
        ElementalArt::load_all(&root()).expect("the six elemental sheets")
    }

    #[test]
    fn variants_map_to_sets_and_sheets_to_indices() {
        assert_eq!(set_of_variant(0), Some(0));
        assert_eq!(set_of_variant(1), Some(1));
        assert_eq!(set_of_variant(LLAMA_VARIANT), Some(2));
        assert_eq!(
            set_of_variant(LLAMA_VARIANT + 1),
            None,
            "the Engineer has none"
        );
        assert_eq!(set_of_variant(9), None);
        let mut seen = [false; ELEMENTAL_SHEETS];
        for kind in ElementalKind::ALL {
            for set in 0..ELEMENTAL_SETS {
                seen[sheet_index(kind, set)] = true;
            }
        }
        assert!(seen.iter().all(|s| *s));
    }

    /// The six sheets load, in index order, with the canvas and pivot of the species' death poses (so the
    /// presenter places them where the death poses go) and the frame counts of spec section 5.
    #[test]
    fn the_six_sheets_load_with_the_death_pose_canvas_and_pivot() {
        let arts = all();
        assert_eq!(arts.len(), ELEMENTAL_SHEETS);
        let want_frames = [8, 8, 7, 10, 10, 9];
        for (i, art) in arts.iter().enumerate() {
            assert_eq!(sheet_index(art.kind, art.set), i);
            assert_eq!(art.frame_count(), want_frames[i], "sheet {i}");
            let (size, pivot) = if art.set == 2 {
                ((96, 72), (44, 71))
            } else {
                ((64, 56), (28, 55))
            };
            assert_eq!((art.frame_size, art.pivot), (size, pivot), "sheet {i}");
            for preset in GorePreset::ALL {
                let sheet = art.compose(preset).expect("composes");
                assert_eq!(sheet.frames, art.frame_count());
                assert!(
                    (0..sheet.frames).all(|f| sheet.opaque[f] > 0),
                    "no empty frame"
                );
            }
        }
    }

    /// ELEM-AD6 and spec section 5: the timeline of every sheet, tick by tick.
    #[test]
    fn the_timeline_plays_the_death_the_remains_the_loop_then_holds_the_last_frame() {
        let arts = all();
        // goblin burned (A): 0 6, 1 6, 2 12, 3 6; remains 4 for 12; wisps 5, 6 (12 each) for 150; cooled 7.
        let goblin = &arts[sheet_index(ElementalKind::Burned, 0)];
        let frames: Vec<usize> = (0..30).map(|t| goblin.frame_at(t, false)).collect();
        assert_eq!(frames[0], 0);
        assert_eq!(frames[6], 1);
        assert_eq!(frames[12], 2);
        assert_eq!(frames[23], 2);
        assert_eq!(frames[24], 3);
        assert_eq!(goblin.death_ticks(), 30);
        assert_eq!(goblin.frame_at(30, false), 4);
        assert_eq!(goblin.frame_at(41, false), 4);
        assert_eq!(goblin.frame_at(42, false), 5);
        assert_eq!(goblin.frame_at(54, false), 6);
        assert_eq!(goblin.frame_at(66, false), 5, "the wisps loop");
        assert_eq!(goblin.settle_ticks(false), 30 + 12 + 150);
        assert_eq!(
            goblin.frame_at(30 + 12 + 149, false),
            5,
            "149 mod 24 is in the first wisp frame"
        );
        assert_eq!(goblin.frame_at(30 + 12 + 140, false), 6);
        assert_eq!(goblin.frame_at(30 + 12 + 150, false), 7);
        assert_eq!(
            goblin.frame_at(10_000, false),
            7,
            "the cooled frame is held"
        );
        // goblin dissolved: 6, 8, 8, 12, 12, 12 = 58; residue 12; bubbles 16 each for 240; settled.
        let dissolved = &arts[sheet_index(ElementalKind::Dissolved, 1)];
        assert_eq!(dissolved.death_ticks(), 58);
        assert_eq!(dissolved.frame_at(0, false), 0);
        assert_eq!(dissolved.frame_at(57, false), 5);
        assert_eq!(dissolved.frame_at(58, false), 6);
        assert_eq!(dissolved.frame_at(70, false), 7);
        assert_eq!(dissolved.frame_at(86, false), 8);
        assert_eq!(dissolved.settle_ticks(false), 58 + 12 + 240);
        assert_eq!(dissolved.frame_at(58 + 12 + 240, false), 9);
        // llama burned: 12, 8, 8 = 28; llama dissolved: 6, 8, 12, 12, 12 = 50.
        assert_eq!(
            arts[sheet_index(ElementalKind::Burned, 2)].death_ticks(),
            28
        );
        assert_eq!(
            arts[sheet_index(ElementalKind::Dissolved, 2)].death_ticks(),
            50
        );
    }

    /// ELEM-AT9: with reduced motion the loop is skipped; the death plays, the remains key holds its first 12
    /// ticks and the sheet lands on the cooled or settled frame.
    #[test]
    fn reduced_motion_skips_the_steam_and_bubble_loops() {
        for art in all() {
            let hold = art.death_ticks();
            assert_eq!(
                art.frame_at(0, true),
                art.frame_at(0, false),
                "the death still plays"
            );
            assert_eq!(art.frame_at(hold - 1, true), art.frame_at(hold - 1, false));
            assert_eq!(
                art.frame_at(hold, true),
                art.frame_at(hold, false),
                "the remains hold"
            );
            let landed = art.frame_at(hold + 12, true);
            assert_eq!(landed, art.frame_count() - 1, "{:?} {}", art.kind, art.set);
            assert_eq!(art.frame_at(hold + 13, true), landed);
            assert_eq!(art.settle_ticks(true), hold + 12);
            assert!(art.settle_ticks(false) > art.settle_ticks(true));
            // No frame of the loop is ever shown.
            for age in 0..art.settle_ticks(false) + 5 {
                let f = art.frame_at(age, true);
                assert!(
                    age < hold + 12 || f == landed,
                    "{:?} {} age {age} shows frame {f}",
                    art.kind,
                    art.set
                );
            }
        }
    }

    /// ELEM-AT6 and spec section 7: steam, acid and molten are drawn at every preset; preset 1 hides only `gore`
    /// (and draws no blood key), preset 2 mutes it; the composed presets differ only where gore is.
    #[test]
    fn presets_touch_only_the_gore_layer() {
        for art in all() {
            let full = art.compose(GorePreset::Full).unwrap();
            let medium = art.compose(GorePreset::Medium).unwrap();
            let reduced = art.compose(GorePreset::Reduced).unwrap();
            let off = art.compose(GorePreset::Off).unwrap();
            assert_eq!(full, medium, "presets 3 and 4 share the same sheet");
            let mut gore_pixels = 0;
            for f in 0..full.frames {
                for y in 0..full.cell_h {
                    for x in 0..full.cell_w {
                        let (a, b, c) = (
                            full.pixel(f, x, y),
                            reduced.pixel(f, x, y),
                            off.pixel(f, x, y),
                        );
                        if a != c {
                            gore_pixels += 1;
                        }
                        // Preset 2 and preset 1 keep the silhouette of preset 4: gore only recolours.
                        assert_eq!(b[3] != 0, a[3] != 0, "preset 2 keeps the silhouette");
                        assert_eq!(c[3] != 0, a[3] != 0, "preset 1 keeps the silhouette");
                    }
                }
            }
            assert!(
                gore_pixels > 0,
                "{:?} {}: the gore layer is drawn at preset 4",
                art.kind,
                art.set
            );
        }
    }
}
