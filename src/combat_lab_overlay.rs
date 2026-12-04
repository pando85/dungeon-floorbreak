//! COMBAT-LAB-01 LAB-00-wire: the lab's own on-screen overlay: the control
//! strip, the REC badge, the R00 Setup Cage menu and the end panel.
//!
//! The overlay is **presentation only**. It never touches the simulation and
//! never reads it: `floor01_scene` feeds a [`LabOverlay`] resource once per
//! fixed tick from the finished state and executes the [`LabRequest`] the
//! overlay raises (a menu confirmation, an exit). The rules (the menu lists,
//! the exit rule, the room order) live in [`crate::combat_lab::flow`].
//!
//! It draws on the HUD's render layer through its own pooled `Text2d` lines
//! and rects and **never touches `src/hud.rs` or `src/hud_draw.rs`**: the
//! strip sits in the bottom 26 px of the view (masonry), the menu panel in the
//! middle, both clear of the HUD's top 60 px.
//!
//! F01-RUN reuses it for the floor run of `--scene f01_late --f01-run`
//! ([`LabOverlay::floor_run`]): no strip, only the room-clear and floor-end
//! panels, whose confirmation raises [`LabRequest::Continue`] (the rules are in
//! [`crate::f01_run`]).
//!
//! REW-05: a floor-run room-clear panel can carry a floor-card menu
//! ([`LabOverlay::cards`], the pure state machine of [`crate::rewards::menu`]):
//! the rows are drawn below the facts with the same font and tones, the focus is
//! a `>` and brackets (never color alone), a high-contrast mode brightens the
//! tones and makes the panel opaque, and reduced motion keeps the focus caret
//! steady. Only the chooser's input counts ([`CardInput`], the 2P rule).
//!
//! The REC badge shows the recorder state (PTI-09): `REC` while recording,
//! `REC ERROR: <reason>` when the recorder failed or is losing writes, and
//! `REC off (<reason>)` when it is off (`--no-record`, the environment, a
//! scripted run).

use bevy::{
    camera::visibility::RenderLayers,
    prelude::*,
    sprite::Anchor,
    text::{FontHinting, FontSmoothing, LineHeight},
};

use crate::combat_lab::flow::{LabSelection, MenuKey, MenuOutcome, SetupMenu, back_to_cage};
use crate::hud::VIEW_WIDTH;
use crate::hud_adapter::LAYER_HUD;
use crate::rewards::menu::{CardKey, CardMenu, LineRole};

/// Silkscreen is the HUD's small-text font; the binary reads its bytes.
pub const FONT_PATH: &str = "assets/fonts/silkscreen/Silkscreen-Regular.ttf";

const FONT_PX: f32 = 8.0;
const LINE_PX: f32 = 10.0;
const POOL_TEXTS: usize = 30;
const POOL_RECTS: usize = 4;
const STRIP_H: i32 = 26;
/// The HUD owns the top of the view; the menu panel stays below it.
const HUD_BAND_PX: i32 = 60;
const Z_RECT: f32 = 50.0;
const Z_TEXT: f32 = 51.0;

/// The recorder state the badge shows (PTI-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecStatus {
    /// Not recording, with the reason ("--no-record", "scripted run").
    Off(String),
    /// A session is being recorded.
    Recording,
    /// The recorder failed: the reason is shown.
    Error(String),
}

impl RecStatus {
    /// The state before the first tick reported one.
    pub fn starting() -> Self {
        Self::Off("starting".into())
    }

    pub fn badge(&self) -> (String, Tone) {
        match self {
            Self::Off(why) => (format!("REC off ({why})"), Tone::Dim),
            Self::Recording => ("REC".to_owned(), Tone::Red),
            Self::Error(why) => (format!("REC ERROR: {why}"), Tone::Amber),
        }
    }
}

/// A transition the binary executes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabRequest {
    /// Start the scene again with this selection (one room per launch).
    Relaunch(LabSelection),
    /// F01-RUN: the end panel was confirmed; the binary goes on (the next room
    /// of the floor run, or the end of it).
    Continue,
}

/// What confirming the end panel does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndAction {
    /// The lab: back to the Setup Cage.
    BackToCage,
    /// The floor run: [`LabRequest::Continue`].
    Continue,
}

/// What the end panel (R02 cleared and exited) shows: facts only (LAB-Q10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndPanel {
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Dim,
    Amber,
    Red,
    Green,
}

impl Tone {
    /// The ink of the tone. High contrast (REW-05) lifts every tone to at least
    /// 7:1 on the panel's near-black.
    pub fn rgb(self, high_contrast: bool) -> [u8; 3] {
        match (self, high_contrast) {
            (Self::Normal, false) => [230, 226, 214],
            (Self::Dim, false) => [138, 134, 126],
            (Self::Amber, false) => [240, 182, 64],
            (Self::Red, false) => [224, 72, 64],
            (Self::Green, false) => [120, 200, 110],
            (Self::Normal, true) => [255, 255, 255],
            (Self::Dim, true) => [214, 210, 200],
            (Self::Amber, true) => [255, 224, 80],
            (Self::Red, true) => [255, 140, 128],
            (Self::Green, true) => [140, 255, 140],
        }
    }

    fn color(self, high_contrast: bool) -> Color {
        let [r, g, b] = self.rgb(high_contrast);
        Color::srgb_u8(r, g, b)
    }
}

/// REW-05: whose input the card menu takes (the 2P chooser rule). The keyboard
/// is P1's; a pad belongs to the slot that owns it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CardInput {
    /// Anyone (solo, and a chooser whose pad is not connected).
    #[default]
    Any,
    /// Only the chooser: the keyboard if it is P1, and the chooser's pad.
    Only { keyboard: bool, pad: Option<u64> },
}

impl CardInput {
    pub fn accepts_keyboard(self) -> bool {
        match self {
            Self::Any => true,
            Self::Only { keyboard, .. } => keyboard,
        }
    }

    pub fn accepts_pad(self, pad: u64) -> bool {
        match self {
            Self::Any => true,
            Self::Only { pad: owner, .. } => owner == Some(pad),
        }
    }
}

/// One text line to draw, in view pixels (top-left origin).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawLine {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub tone: Tone,
}

/// One filled rectangle to draw, in view pixels (top-left origin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub alpha: u8,
}

/// The overlay state. The binary writes the `strip_*` fields and `rec` every
/// tick; the menu and the end panel are driven by the overlay's own input.
#[derive(Resource, Debug, Clone)]
pub struct LabOverlay {
    pub view_h: i32,
    /// What this launch is (`LAB R01 v1 | solo_carl | legacy | seed 1`).
    pub title: String,
    /// The exit and party state (`EXIT closed: 3 left | P2: Start on pad 2`).
    pub status: String,
    pub rec: RecStatus,
    pub menu: Option<SetupMenu>,
    pub end: Option<EndPanel>,
    pub selection: LabSelection,
    /// Raised by the overlay's input; the binary takes it.
    pub request: Option<LabRequest>,
    /// Whether the bottom strip (title, status, REC badge) is drawn: the lab's,
    /// not the floor run's (its HUD owns the screen).
    pub strip: bool,
    /// The end panel's heading and confirm hint.
    pub end_heading: String,
    pub end_hint: String,
    pub end_action: EndAction,
    /// F01-RUN: frames left during which the end panel ignores Confirm (the
    /// floor run arms it when the panel opens, so a jump pressed through the exit
    /// does not skip the facts). The lab leaves it at 0.
    pub end_lock_frames: u16,
    /// REW-05: the floor-card menu of the open room-clear panel, if the room
    /// made an offer. While it is up the panel's confirm picks a card; the run
    /// goes on only after the menu made its choice.
    pub cards: Option<CardMenu>,
    /// REW-05: whose input the card menu takes.
    pub card_input: CardInput,
    /// REW-05: reduced motion (the focus caret does not blink).
    pub reduced_motion: bool,
    /// REW-05: high contrast (brighter tones, an opaque panel).
    pub high_contrast: bool,
    /// REW-05: frames the card menu has been up (the caret's clock).
    pub frame: u32,
    /// EXT-3: the two-line System notice a sponsor delivery raised (the fan-layer
    /// CRT lines, at most 40 characters each). Presentation only: no pause, no
    /// input, and it never shows over the room-clear panel.
    pub notice: Option<[String; 2]>,
}

/// Frames a focus caret stays on or off.
const CARET_FRAMES: u32 = 24;

impl LabOverlay {
    pub fn new(view_h: i32, selection: LabSelection, menu_open: bool) -> Self {
        let menu = menu_open.then(|| SetupMenu::new(&selection));
        Self {
            view_h,
            title: String::new(),
            status: String::new(),
            rec: RecStatus::starting(),
            menu,
            end: None,
            selection,
            request: None,
            strip: true,
            end_heading: "LAB-01 R00-R02 SET FINISHED".to_owned(),
            end_hint: "Enter, A or Start: back to the Setup Cage".to_owned(),
            end_action: EndAction::BackToCage,
            end_lock_frames: 0,
            cards: None,
            card_input: CardInput::Any,
            reduced_motion: false,
            high_contrast: false,
            frame: 0,
            notice: None,
        }
    }

    /// F01-RUN: the floor run's overlay: no strip, no menu, the end panel only
    /// once a room is cleared (its heading and hint are set with it).
    pub fn floor_run(view_h: i32) -> Self {
        Self {
            strip: false,
            end_heading: String::new(),
            end_hint: String::new(),
            end_action: EndAction::Continue,
            ..Self::new(view_h, LabSelection::default(), false)
        }
    }

    /// Gameplay input is ignored while a panel is up (spec 3.6).
    pub fn blocks_gameplay(&self) -> bool {
        self.menu.is_some() || self.end.is_some()
    }

    /// One key of the menu or the end panel.
    pub fn press(&mut self, key: MenuKey) {
        if let Some(menu) = self.menu.as_mut() {
            if menu.press(key) == MenuOutcome::Confirmed {
                let picked = menu.selection();
                self.request = Some(LabRequest::Relaunch(picked));
            }
        } else if self.end.is_some() && self.cards.as_ref().is_some_and(|m| !m.is_done()) {
            // REW-05: the card menu takes the keys; its choice ends the panel.
            let card_key = match key {
                MenuKey::Up | MenuKey::Left => CardKey::Up,
                MenuKey::Down | MenuKey::Right => CardKey::Down,
                MenuKey::Confirm => CardKey::Confirm,
            };
            if card_key == CardKey::Confirm && self.end_lock_frames > 0 {
                return;
            }
            if let Some(menu) = self.cards.as_mut() {
                menu.press(card_key);
                if menu.is_done() {
                    self.request = Some(LabRequest::Continue);
                }
            }
        } else if self.end.is_some() && key == MenuKey::Confirm && self.end_lock_frames == 0 {
            self.request = Some(match self.end_action {
                EndAction::BackToCage => LabRequest::Relaunch(back_to_cage(&self.selection)),
                EndAction::Continue => LabRequest::Continue,
            });
        }
    }

    /// REW-05: the Back key (Backspace, B) of the card menu: from the replacement
    /// screen to the offer. Nothing else in the overlay has a Back.
    pub fn press_back(&mut self) {
        if self.end.is_some()
            && let Some(menu) = self.cards.as_mut()
        {
            menu.press(CardKey::Back);
        }
    }

    /// The P1 pad's Start button. While a panel is open it is Confirm and
    /// returns `true` (the caller must not quit); otherwise it returns `false`
    /// and the normal Start behaviour applies.
    pub fn pad_start(&mut self) -> bool {
        if !self.blocks_gameplay() {
            return false;
        }
        self.press(MenuKey::Confirm);
        true
    }

    /// [`Self::pad_start`] for the pad `pad` (REW-05): while the card menu is up
    /// only the chooser's pad confirms. The press never quits either way.
    pub fn pad_start_by(&mut self, pad: u64) -> bool {
        if !self.blocks_gameplay() {
            return false;
        }
        if self.cards.is_none() || self.card_input.accepts_pad(pad) {
            self.press(MenuKey::Confirm);
        }
        true
    }

    /// Everything to draw this frame.
    pub fn layout(&self) -> (Vec<DrawRect>, Vec<DrawLine>) {
        let mut rects = Vec::new();
        let mut lines = Vec::new();
        let top = self.view_h - STRIP_H;
        if self.strip {
            rects.push(DrawRect {
                x: 0,
                y: top,
                w: VIEW_WIDTH,
                h: STRIP_H,
                alpha: 200,
            });
        }
        let mut line = |x: i32, y: i32, text: &str, tone: Tone| {
            lines.push(DrawLine {
                x,
                y,
                text: text.to_owned(),
                tone,
            });
        };
        if self.strip {
            line(6, top + 3, &self.title, Tone::Normal);
            line(6, top + 14, &self.status, Tone::Normal);
            let (badge, tone) = self.rec.badge();
            // Right-aligned by the 5 px advance of the 8 px font, clear of the
            // HUD's corner emblem (the last 36 px).
            let x = (VIEW_WIDTH - 36 - 5 * badge.chars().count() as i32).max(0);
            line(x, top + 3, &badge, tone);
        }
        if let Some(menu) = &self.menu {
            panel(&mut rects, 96, HUD_BAND_PX + 8, 448, 150);
            let mut y = HUD_BAND_PX + 16;
            line(
                112,
                y,
                "THE SETUP CAGE - COMBAT LAB (dev only)",
                Tone::Amber,
            );
            y += 16;
            for row in menu.lines() {
                let tone = if row.selected {
                    Tone::Amber
                } else if row.dimmed {
                    Tone::Dim
                } else {
                    Tone::Normal
                };
                let marker = if row.selected { ">" } else { " " };
                // Proportional glyphs: the label and the value get their own
                // columns instead of padding with spaces.
                line(112, y, marker, tone);
                if row.label.is_empty() {
                    line(128, y, &row.value, tone);
                } else {
                    line(128, y, row.label, tone);
                    line(208, y, &row.value, tone);
                }
                y += 12;
            }
            if let Some(note) = menu.note {
                line(112, y + 2, note, Tone::Red);
            }
            line(
                112,
                HUD_BAND_PX + 8 + 150 - 14,
                "W/S or d-pad: row   A/D or d-pad: change   Enter, A or Start: confirm",
                Tone::Dim,
            );
        }
        if let Some(end) = &self.end {
            // The facts, then (REW-05) the card menu: the same rows, the same font.
            let mut rows: Vec<(String, Tone)> = end
                .lines
                .iter()
                .map(|text| (text.clone(), Tone::Normal))
                .collect();
            let mut hint = self.end_hint.clone();
            if let Some(menu) = self.cards.as_ref().filter(|m| !m.is_done()) {
                rows.push((menu.header(), Tone::Green));
                let caret_on = self.reduced_motion || (self.frame / CARET_FRAMES).is_multiple_of(2);
                for line in menu.lines(caret_on) {
                    let tone = match line.role {
                        LineRole::Header => Tone::Green,
                        LineRole::Focus => Tone::Amber,
                        LineRole::Row => Tone::Normal,
                        LineRole::Detail => Tone::Dim,
                        LineRole::Note => Tone::Red,
                    };
                    rows.push((line.text, tone));
                }
                hint = menu.hint().to_owned();
            }
            let h = 40 + 12 * rows.len() as i32;
            panel_alpha(
                &mut rects,
                96,
                HUD_BAND_PX + 8,
                448,
                h,
                if self.high_contrast { 255 } else { 225 },
            );
            line(112, HUD_BAND_PX + 16, &self.end_heading, Tone::Green);
            for (i, (text, tone)) in rows.iter().enumerate() {
                line(112, HUD_BAND_PX + 32 + 12 * i as i32, text, *tone);
            }
            line(112, HUD_BAND_PX + 8 + h - 14, &hint, Tone::Dim);
        } else if let Some([first, second]) = &self.notice {
            // EXT-3: the sponsor's System notice, two lines, steady (no slide, so
            // reduced motion changes nothing) and opaque under high contrast.
            panel_alpha(
                &mut rects,
                96,
                HUD_BAND_PX + 8,
                448,
                38,
                if self.high_contrast { 255 } else { 225 },
            );
            line(112, HUD_BAND_PX + 15, first, Tone::Green);
            line(112, HUD_BAND_PX + 28, second, Tone::Amber);
        }
        (rects, lines)
    }
}

fn panel(rects: &mut Vec<DrawRect>, x: i32, y: i32, w: i32, h: i32) {
    panel_alpha(rects, x, y, w, h, 225);
}

fn panel_alpha(rects: &mut Vec<DrawRect>, x: i32, y: i32, w: i32, h: i32, alpha: u8) {
    rects.push(DrawRect { x, y, w, h, alpha });
}

// -------------------------------------------------------------------- Bevy

/// The plugin: the font bytes are read by the binary (like the HUD's).
pub struct LabOverlayPlugin {
    pub font: Vec<u8>,
    pub overlay: LabOverlay,
}

#[derive(Resource)]
struct OverlayFont(Option<Vec<u8>>);

#[derive(Resource, Default)]
struct OverlayPool {
    texts: Vec<Entity>,
    rects: Vec<Entity>,
}

#[derive(Component)]
struct LabText;

#[derive(Component)]
struct LabRect;

impl Plugin for LabOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.overlay.clone())
            .insert_resource(OverlayFont(Some(self.font.clone())))
            .init_resource::<OverlayPool>()
            .add_systems(Startup, spawn_overlay)
            .add_systems(Update, (overlay_input, draw_overlay).chain());
    }
}

fn spawn_overlay(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut font_bytes: ResMut<OverlayFont>,
    mut pool: ResMut<OverlayPool>,
) {
    let layers = RenderLayers::layer(LAYER_HUD);
    let bytes = font_bytes.0.take().unwrap_or_default();
    let handle = fonts.add(Font::from_bytes(bytes));
    for _ in 0..POOL_RECTS {
        pool.rects.push(
            commands
                .spawn((
                    LabRect,
                    Sprite::default(),
                    Anchor::TOP_LEFT,
                    Transform::default(),
                    Visibility::Hidden,
                    layers.clone(),
                ))
                .id(),
        );
    }
    for _ in 0..POOL_TEXTS {
        pool.texts.push(
            commands
                .spawn((
                    LabText,
                    Text2d::new(""),
                    TextFont {
                        font: handle.clone().into(),
                        font_size: FontSize::Px(FONT_PX),
                        font_smoothing: FontSmoothing::None,
                        ..default()
                    },
                    LineHeight::Px(LINE_PX),
                    FontHinting::Enabled,
                    TextColor(Color::WHITE),
                    Anchor::TOP_LEFT,
                    Transform::default(),
                    Visibility::Hidden,
                    layers.clone(),
                ))
                .id(),
        );
    }
}

/// The keyboard and the d-pad drive the menu and the end panel. Edges only.
/// While a floor-card menu is up (REW-05) only the chooser's keyboard or pad
/// counts ([`CardInput`]), and Backspace or B (the pad's East button) is Back.
fn overlay_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<(Entity, &Gamepad)>,
    mut overlay: ResMut<LabOverlay>,
) {
    if !overlay.blocks_gameplay() {
        return;
    }
    if overlay.end_lock_frames > 0 {
        overlay.end_lock_frames -= 1;
    }
    let cards_up = overlay.cards.as_ref().is_some_and(|m| !m.is_done());
    if cards_up {
        // The caret's clock (a redraw per frame only while the menu is up).
        overlay.frame = overlay.frame.wrapping_add(1);
    }
    let filter = overlay.card_input;
    let keyboard_ok = !cards_up || filter.accepts_keyboard();
    let pad_ok = |entity: Entity| !cards_up || filter.accepts_pad(entity.to_bits());
    let mut pressed = |key: MenuKey| overlay.press(key);
    let map = [
        (
            MenuKey::Up,
            KeyCode::KeyW,
            KeyCode::ArrowUp,
            GamepadButton::DPadUp,
        ),
        (
            MenuKey::Down,
            KeyCode::KeyS,
            KeyCode::ArrowDown,
            GamepadButton::DPadDown,
        ),
        (
            MenuKey::Left,
            KeyCode::KeyA,
            KeyCode::ArrowLeft,
            GamepadButton::DPadLeft,
        ),
        (
            MenuKey::Right,
            KeyCode::KeyD,
            KeyCode::ArrowRight,
            GamepadButton::DPadRight,
        ),
    ];
    for (key, k1, k2, button) in map {
        if (keyboard_ok && (keys.just_pressed(k1) || keys.just_pressed(k2)))
            || gamepads
                .iter()
                .any(|(e, g)| pad_ok(e) && g.just_pressed(button))
        {
            pressed(key);
        }
    }
    if (keyboard_ok
        && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter)))
        || gamepads
            .iter()
            .any(|(e, g)| pad_ok(e) && g.just_pressed(GamepadButton::South))
    {
        pressed(MenuKey::Confirm);
    }
    if cards_up
        && ((keyboard_ok
            && (keys.just_pressed(KeyCode::Backspace) || keys.just_pressed(KeyCode::KeyB)))
            || gamepads
                .iter()
                .any(|(e, g)| pad_ok(e) && g.just_pressed(GamepadButton::East)))
    {
        overlay.press_back();
    }
}

type TextQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Text2d,
        &'static mut TextColor,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<LabText>, Without<LabRect>),
>;
type RectQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<LabRect>, Without<LabText>),
>;

fn draw_overlay(
    overlay: Res<LabOverlay>,
    pool: Res<OverlayPool>,
    mut texts: TextQuery,
    mut rects: RectQuery,
) {
    if !overlay.is_changed() {
        return;
    }
    let (draw_rects, draw_lines) = overlay.layout();
    let to_world = |x: i32, y: i32, z: f32| Vec3::new(x as f32, (overlay.view_h - y) as f32, z);
    for (i, &entity) in pool.rects.iter().enumerate() {
        let Ok((mut sprite, mut tr, mut vis)) = rects.get_mut(entity) else {
            continue;
        };
        match draw_rects.get(i) {
            Some(r) => {
                sprite.color = Color::srgba_u8(8, 7, 14, r.alpha);
                sprite.custom_size = Some(Vec2::new(r.w as f32, r.h as f32));
                tr.translation = to_world(r.x, r.y, Z_RECT);
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for (i, &entity) in pool.texts.iter().enumerate() {
        let Ok((mut text, mut color, mut tr, mut vis)) = texts.get_mut(entity) else {
            continue;
        };
        match draw_lines.get(i) {
            Some(l) => {
                if text.0 != l.text {
                    text.0.clone_from(&l.text);
                }
                color.set_if_neq(TextColor(l.tone.color(overlay.high_contrast)));
                tr.translation = to_world(l.x, l.y, Z_TEXT);
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat_lab::PlayerMode;

    fn overlay(menu: bool) -> LabOverlay {
        let mut o = LabOverlay::new(360, LabSelection::default(), menu);
        o.title = "LAB R00 v1 | solo_carl | legacy | seed 1".into();
        o.status = "EXIT closed: confirm the menu".into();
        o
    }

    #[test]
    fn the_badge_reads_pending_recording_and_error() {
        assert_eq!(RecStatus::starting().badge().0, "REC off (starting)");
        assert_eq!(
            RecStatus::Off("--no-record".into()).badge().0,
            "REC off (--no-record)"
        );
        assert_eq!(RecStatus::Recording.badge().0, "REC");
        let (text, tone) = RecStatus::Error("disk full".into()).badge();
        assert_eq!((text.as_str(), tone), ("REC ERROR: disk full", Tone::Amber));
    }

    #[test]
    fn everything_stays_on_screen_and_the_panels_clear_the_hud_band() {
        for view_h in [360, 400] {
            let mut o = overlay(true);
            o.view_h = view_h;
            o.end = Some(EndPanel {
                lines: vec!["R02: 1175 ticks, 1 deaths".into(); 4],
            });
            let (rects, lines) = o.layout();
            for r in &rects {
                assert!(r.x >= 0 && r.x + r.w <= VIEW_WIDTH && r.y + r.h <= view_h);
            }
            for l in &lines {
                let width = 6 * l.text.chars().count() as i32;
                assert!(
                    l.x >= 0 && l.x + width <= VIEW_WIDTH && l.y + 8 <= view_h,
                    "{l:?}"
                );
                // Everything but the strip sits below the HUD's top band.
                if l.y < view_h - STRIP_H {
                    assert!(l.y >= HUD_BAND_PX, "{l:?}");
                }
            }
            assert!(lines.len() <= POOL_TEXTS && rects.len() <= POOL_RECTS);
        }
    }

    #[test]
    fn the_menu_blocks_gameplay_until_it_confirms_and_raises_a_relaunch() {
        let mut o = overlay(true);
        assert!(o.blocks_gameplay());
        o.press(MenuKey::Up);
        o.press(MenuKey::Up);
        o.press(MenuKey::Up);
        o.press(MenuKey::Up);
        o.press(MenuKey::Right);
        o.press(MenuKey::Confirm);
        assert!(o.request.is_none(), "a value row only moves to Start");
        o.press(MenuKey::Confirm);
        let Some(LabRequest::Relaunch(sel)) = o.request.take() else {
            panic!("a confirmation raises a relaunch");
        };
        assert_eq!(sel.mode, PlayerMode::SoloDonut);
        assert!(sel.confirmed && sel.room == "R00");
    }

    #[test]
    fn a_running_room_has_no_menu_and_the_end_panel_returns_to_the_cage() {
        let mut o = overlay(false);
        assert!(!o.blocks_gameplay());
        o.end = Some(EndPanel {
            lines: vec!["R02 cleared".into()],
        });
        assert!(o.blocks_gameplay());
        o.press(MenuKey::Down);
        assert!(o.request.is_none());
        o.press(MenuKey::Confirm);
        let Some(LabRequest::Relaunch(sel)) = o.request else {
            panic!("the end panel relaunches");
        };
        assert_eq!((sel.room.as_str(), sel.confirmed), ("R00", false));
    }

    #[test]
    fn pad_start_confirms_in_a_panel_and_never_quits_there() {
        // Menu open: Start on the Start row confirms (a relaunch request).
        let mut o = overlay(true);
        assert!(o.pad_start());
        assert!(matches!(o.request.take(), Some(LabRequest::Relaunch(_))));
        // End panel open: Start goes back to the Setup Cage.
        let mut o = overlay(false);
        o.end = Some(EndPanel { lines: vec![] });
        assert!(o.pad_start());
        assert!(matches!(o.request.take(), Some(LabRequest::Relaunch(_))));
        // No panel: Start keeps its normal meaning (the caller quits).
        let mut o = overlay(false);
        assert!(!o.pad_start());
        assert!(o.request.is_none());
    }

    #[test]
    fn the_floor_run_overlay_draws_only_its_panel_and_confirms_with_continue() {
        let mut o = LabOverlay::floor_run(360);
        assert!(!o.blocks_gameplay());
        let (rects, lines) = o.layout();
        assert!(rects.is_empty() && lines.is_empty(), "no strip");
        o.end_heading = "ROOM 1/5 CLEARED: THE HOARDER".into();
        o.end_hint = "Enter, A or Start: next room (Goblin Boiler)".into();
        o.end = Some(EndPanel {
            lines: vec!["2400 ticks (0:40), deaths 0, restarts 0".into()],
        });
        assert!(o.blocks_gameplay());
        let (rects, lines) = o.layout();
        assert_eq!(rects.len(), 1, "the panel only");
        assert_eq!(lines[0].text, "ROOM 1/5 CLEARED: THE HOARDER");
        assert!(
            lines
                .last()
                .unwrap()
                .text
                .starts_with("Enter, A or Start: next room")
        );
        o.press(MenuKey::Down);
        assert!(o.request.is_none());
        // Armed: a confirm while the lock runs is swallowed (Start still never quits).
        o.end_lock_frames = 30;
        assert!(o.pad_start());
        o.press(MenuKey::Confirm);
        assert!(o.request.is_none(), "locked");
        o.end_lock_frames = 0;
        assert!(o.pad_start());
        assert_eq!(o.request.take(), Some(LabRequest::Continue));
        // The lab keeps its own heading and hint.
        let lab = overlay(false);
        assert_eq!(lab.end_heading, "LAB-01 R00-R02 SET FINISHED");
        assert_eq!(lab.end_action, EndAction::BackToCage);
    }

    #[test]
    fn the_strip_shows_the_rec_state_and_controls_text() {
        let mut o = overlay(false);
        o.rec = RecStatus::Recording;
        let (_, lines) = o.layout();
        assert!(lines.iter().any(|l| l.text == "REC" && l.tone == Tone::Red));
        assert!(lines.iter().any(|l| l.text.starts_with("LAB R00")));
    }

    // ---- REW-05: the floor-card menu on the room-clear panel ---------------------

    use crate::rewards::cards::{Choice, HumanSlots, OfferContext};
    use crate::rewards::snapshot::RewardSnapshot;
    use crate::rewards::stage::FLOOR_F01;

    /// A floor-run overlay with a room-clear panel and a card menu (the corral's
    /// offer); `cleared` rooms came before it.
    fn card_overlay(view_h: i32, held: usize) -> LabOverlay {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        let rooms = ["corral", "warren", "hoarder"];
        snap = snap.at_stage_clear("corral").unwrap().1;
        for (i, room) in rooms.iter().enumerate().take(held + 1) {
            if i > 0 {
                snap = snap.at_stage_clear(room).unwrap().1;
            }
            if i < held {
                let ctx = OfferContext {
                    held: &[],
                    humans: HumanSlots::SOLO,
                };
                let offer = snap.offer_for(room, &ctx).unwrap();
                let first = offer.cards[0].clone();
                snap = snap.resolve_offer(&offer, &Choice::Take(first)).unwrap();
            }
        }
        let room = rooms[held];
        let ctx = OfferContext {
            held: &[],
            humans: HumanSlots::TWO_PLAYER,
        };
        let offer = snap.offer_for(room, &ctx).unwrap();
        let mut o = LabOverlay::floor_run(view_h);
        o.end_heading = "ROOM 4/20 CLEARED: THE INFERNAL CORRAL".into();
        o.end_hint = "Enter, A or Start: next room (The Wrong Restaurant)".into();
        o.end = Some(EndPanel {
            lines: vec![
                "1385 ticks (0:23), deaths 0, restarts 0".into(),
                "granted here: nothing".into(),
                "run so far: 4 rooms, 5100 ticks (1:25), deaths 0, restarts 0".into(),
                "broadcast: live from the next room (viewers per hero)".into(),
                "next: The Wrong Restaurant (story ledger carried)".into(),
                "recording: REC off (scripted run)".into(),
                "Facts only: no score, no rating.".into(),
            ],
        });
        o.cards = Some(CardMenu::new(offer, &snap));
        o
    }

    #[test]
    fn the_card_menu_fits_the_panel_at_both_sizes_in_every_mode() {
        for view_h in [360, 400] {
            for held in 0..=2 {
                for (reduced, contrast) in [(false, false), (true, false), (false, true)] {
                    let mut o = card_overlay(view_h, held);
                    o.reduced_motion = reduced;
                    o.high_contrast = contrast;
                    // Both screens of the menu: the offer and (at the cap) the replacement.
                    let mut screens = vec![o.clone()];
                    if held == 2 {
                        let mut r = o.clone();
                        r.cards.as_mut().unwrap().press(CardKey::Confirm);
                        assert!(r.cards.as_ref().unwrap().replacing());
                        screens.push(r);
                    }
                    for screen in screens {
                        let (rects, lines) = screen.layout();
                        assert!(lines.len() <= POOL_TEXTS && rects.len() <= POOL_RECTS);
                        for r in &rects {
                            assert!(
                                r.x >= 0 && r.x + r.w <= VIEW_WIDTH && r.y + r.h <= view_h,
                                "{view_h} held {held}: {r:?}"
                            );
                            assert_eq!(r.alpha, if contrast { 255 } else { 225 });
                        }
                        for l in &lines {
                            let width = 6 * l.text.chars().count() as i32;
                            assert!(
                                l.x >= 0 && l.x + width <= VIEW_WIDTH && l.y + 8 <= view_h,
                                "{view_h} held {held}: {l:?}"
                            );
                            assert!(l.y >= HUD_BAND_PX, "{l:?}");
                            // The panel box ends at x 544.
                            assert!(l.x + width <= 544, "{l:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_focus_is_marked_without_color_and_reduced_motion_keeps_the_caret_steady() {
        let mut o = card_overlay(360, 0);
        let marks = |o: &LabOverlay| -> Vec<String> {
            o.layout()
                .1
                .into_iter()
                .filter(|l| l.text.contains('['))
                .map(|l| l.text)
                .collect()
        };
        // The brackets are always there; the caret blinks only when motion is on.
        let mut seen = std::collections::BTreeSet::new();
        for frame in 0..(CARET_FRAMES * 2) {
            o.frame = frame;
            let m = marks(&o);
            assert_eq!(m.len(), 1, "one focused row");
            seen.insert(m[0].starts_with('>'));
        }
        assert_eq!(seen.len(), 2, "the caret blinks in the default mode");
        o.reduced_motion = true;
        for frame in 0..(CARET_FRAMES * 2) {
            o.frame = frame;
            assert!(marks(&o)[0].starts_with('>'), "steady under reduced motion");
        }
        // High contrast lifts every tone to a bright ink and the panel to opaque.
        for tone in [Tone::Normal, Tone::Dim, Tone::Amber, Tone::Red, Tone::Green] {
            let lum = |c: [u8; 3]| {
                let f = |v: u8| {
                    let v = f64::from(v) / 255.0;
                    if v <= 0.03928 {
                        v / 12.92
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4)
                    }
                };
                0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
            };
            let bg = lum([8, 7, 14]);
            let ratio = |c: [u8; 3]| (lum(c) + 0.05) / (bg + 0.05);
            assert!(
                ratio(tone.rgb(true)) >= 7.0,
                "{tone:?} {}",
                ratio(tone.rgb(true))
            );
            assert!(ratio(tone.rgb(false)) >= 4.5, "{tone:?}");
            assert!(ratio(tone.rgb(true)) >= ratio(tone.rgb(false)));
        }
    }

    #[test]
    fn the_card_menu_takes_the_keys_and_its_choice_ends_the_panel() {
        let mut o = card_overlay(360, 0);
        o.end_lock_frames = 0;
        // Move the focus: it is a card menu, not the old confirm-to-continue panel.
        o.press(MenuKey::Down);
        assert_eq!(o.cards.as_ref().unwrap().focus(), 1);
        assert!(o.request.is_none());
        o.press(MenuKey::Confirm);
        assert_eq!(o.request.take(), Some(LabRequest::Continue));
        assert!(matches!(
            o.cards.as_ref().unwrap().choice(),
            Some(Choice::Take(_))
        ));
        // A confirm during the lock after the panel opens is swallowed.
        let mut locked = card_overlay(360, 0);
        locked.end_lock_frames = 30;
        locked.press(MenuKey::Confirm);
        assert!(locked.request.is_none() && !locked.cards.as_ref().unwrap().is_done());
        // Start confirms like A while the menu is up (and never quits).
        let mut start = card_overlay(360, 0);
        start.end_lock_frames = 0;
        assert!(start.pad_start());
        assert_eq!(start.request.take(), Some(LabRequest::Continue));
    }

    #[test]
    fn at_the_cap_confirm_opens_the_replacement_and_back_returns_to_the_offer() {
        let mut o = card_overlay(400, 2);
        o.end_lock_frames = 0;
        o.press(MenuKey::Confirm);
        assert!(o.cards.as_ref().unwrap().replacing() && o.request.is_none());
        let (_, lines) = o.layout();
        assert!(
            lines
                .iter()
                .any(|l| l.text.starts_with("TEAM IS FULL: REPLACE WHICH"))
        );
        o.press_back();
        assert!(!o.cards.as_ref().unwrap().replacing());
        // Down to the second held card and confirm: the explicit replacement.
        o.press(MenuKey::Confirm);
        o.press(MenuKey::Down);
        o.press(MenuKey::Confirm);
        assert_eq!(o.request.take(), Some(LabRequest::Continue));
        assert!(matches!(
            o.cards.as_ref().unwrap().choice(),
            Some(Choice::Replace { .. })
        ));
    }

    #[test]
    fn in_two_player_only_the_chooser_confirms() {
        let mut o = card_overlay(360, 0);
        o.end_lock_frames = 0;
        // P2 chooses: only its pad counts, not the keyboard and not P1's pad.
        o.card_input = CardInput::Only {
            keyboard: false,
            pad: Some(22),
        };
        assert!(!o.card_input.accepts_keyboard());
        assert!(!o.card_input.accepts_pad(11) && o.card_input.accepts_pad(22));
        assert!(o.pad_start_by(11), "Start never quits");
        assert!(o.request.is_none(), "P1's Start is not P2's choice");
        assert!(o.pad_start_by(22));
        assert_eq!(o.request.take(), Some(LabRequest::Continue));
        // Solo, or a chooser with no pad: anyone.
        assert!(CardInput::Any.accepts_keyboard() && CardInput::Any.accepts_pad(99));
        // P1 chooses: the keyboard and P1's pad.
        let p1 = CardInput::Only {
            keyboard: true,
            pad: Some(11),
        };
        assert!(p1.accepts_keyboard() && p1.accepts_pad(11) && !p1.accepts_pad(22));
    }

    #[test]
    fn a_panel_without_an_offer_is_the_old_panel() {
        let mut o = LabOverlay::floor_run(360);
        o.end_heading = "ROOM 1/5 CLEARED: THE HOARDER".into();
        o.end_hint = "Enter, A or Start: next room (Goblin Boiler)".into();
        o.end = Some(EndPanel {
            lines: vec!["facts".into()],
        });
        assert!(o.cards.is_none());
        let (_, lines) = o.layout();
        assert_eq!(lines.len(), 3, "heading, one fact, the hint");
        assert_eq!(
            lines[2].text,
            "Enter, A or Start: next room (Goblin Boiler)"
        );
        o.press_back();
        o.end_lock_frames = 0;
        o.press(MenuKey::Confirm);
        assert_eq!(o.request.take(), Some(LabRequest::Continue));
    }
}
