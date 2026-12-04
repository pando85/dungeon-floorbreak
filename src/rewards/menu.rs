//! REW-05: the floor-card menu of the room-clear panel, Bevy-free.
//!
//! A pure state machine (focus, confirm, back, the explicit replacement at the
//! cap) and the text it shows. The overlay (floor-run overlay) draws it with
//! the CRT panel's own font and tones and feeds it keys; nothing here reads a
//! pad, the clock or the simulation. The text is plain ASCII of at most
//! [`MAX_LINE_CHARS`] characters, so it fits the 448 px panel at 6 px a glyph
//! at 640x360 and 640x400.
//!
//! Controls (the menu keys of the lab panels, no gameplay input):
//! - **up / down** (W, S, the arrows, the d-pad) move the focus, wrapping;
//! - **confirm** (Enter, A or Start) picks the focused card, or skips on SKIP;
//!   at the team cap a pick opens the replacement screen;
//! - **back** (Backspace or B) leaves the replacement screen for the offer. On
//!   the offer there is nothing behind it: SKIP is the way to decline.
//!
//! The focus is drawn with a `>` and brackets as well as a tone, so it never
//! relies on color alone (high contrast, color-blind players).

use crate::rewards::cards::{Choice, ChooserSlot, StageOffer, catalogue};
use crate::rewards::snapshot::RewardSnapshot;
use crate::rewards::stage::FloorModifierId;

/// The longest line the menu produces (the panel's 448 px minus the margins, at
/// 6 px a glyph, with room to spare).
pub const MAX_LINE_CHARS: usize = 68;

/// A key of the card menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKey {
    Up,
    Down,
    Confirm,
    Back,
}

/// What a line of the menu is, so the overlay can pick its tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRole {
    Header,
    /// A selectable row that has the focus.
    Focus,
    /// A selectable row.
    Row,
    /// The one-line description under a card.
    Detail,
    /// A note (the team is full).
    Note,
}

/// One line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLine {
    pub text: String,
    pub role: LineRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Screen {
    Offer,
    Replace { take: FloorModifierId },
}

/// The card menu of one offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardMenu {
    offer: StageOffer,
    held: Vec<FloorModifierId>,
    cap: usize,
    focus: usize,
    screen: Screen,
    choice: Option<Choice>,
    /// EXT-3: the sponsor's CRT line when this is a sponsor boon (its own header and
    /// keep row, and at the cap the keep row has the focus).
    sponsor: Option<String>,
}

impl CardMenu {
    /// The menu of `offer` for a team that holds the modifiers of `base`.
    pub fn new(offer: StageOffer, base: &RewardSnapshot) -> Self {
        Self {
            offer,
            held: base.modifier_ids().cloned().collect(),
            cap: usize::from(catalogue().team_cap),
            focus: 0,
            screen: Screen::Offer,
            choice: None,
            sponsor: None,
        }
    }

    /// EXT-3: the menu of a sponsor boon (one card and the keep row). `line` is the
    /// sponsor's CRT line. At the cap the **keep row has the focus** (the safe
    /// default: a stray confirm keeps the team's cards).
    pub fn sponsor(offer: StageOffer, base: &RewardSnapshot, line: String) -> Self {
        let mut menu = Self::new(offer, base);
        if menu.held.len() >= menu.cap {
            menu.focus = menu.offer.cards.len();
        }
        menu.sponsor = Some(line);
        menu
    }

    /// The player who chooses (REW-Q8).
    pub fn chooser(&self) -> ChooserSlot {
        self.offer.chooser
    }

    pub fn offer(&self) -> &StageOffer {
        &self.offer
    }

    /// The choice, once the chooser made it.
    pub fn choice(&self) -> Option<&Choice> {
        self.choice.as_ref()
    }

    pub fn is_done(&self) -> bool {
        self.choice.is_some()
    }

    /// Whether the replacement screen is up.
    pub fn replacing(&self) -> bool {
        matches!(self.screen, Screen::Replace { .. })
    }

    /// The index of the focused row (cards or held cards first, then the last row).
    pub fn focus(&self) -> usize {
        self.focus
    }

    fn rows(&self) -> usize {
        match self.screen {
            Screen::Offer => self.offer.cards.len() + 1,
            Screen::Replace { .. } => self.held.len() + 1,
        }
    }

    /// One key. A finished menu ignores every key.
    pub fn press(&mut self, key: CardKey) {
        if self.is_done() {
            return;
        }
        let rows = self.rows();
        match key {
            CardKey::Up => self.focus = (self.focus + rows - 1) % rows,
            CardKey::Down => self.focus = (self.focus + 1) % rows,
            CardKey::Back => {
                if let Screen::Replace { take } = &self.screen {
                    let at = self.offer.cards.iter().position(|c| c == take).unwrap_or(0);
                    self.screen = Screen::Offer;
                    self.focus = at;
                }
            }
            CardKey::Confirm => self.confirm(),
        }
    }

    fn confirm(&mut self) {
        match self.screen.clone() {
            Screen::Offer => {
                if self.focus >= self.offer.cards.len() {
                    self.choice = Some(Choice::Skip);
                } else {
                    let take = self.offer.cards[self.focus].clone();
                    if self.held.len() >= self.cap {
                        self.screen = Screen::Replace { take };
                        self.focus = 0;
                    } else {
                        self.choice = Some(Choice::Take(take));
                    }
                }
            }
            Screen::Replace { take } => {
                if let Some(drop) = self.held.get(self.focus) {
                    self.choice = Some(Choice::Replace {
                        take,
                        drop: drop.clone(),
                    });
                } else {
                    // The BACK row.
                    self.press(CardKey::Back);
                }
            }
        }
    }

    /// The header line.
    pub fn header(&self) -> String {
        match &self.screen {
            Screen::Offer if self.sponsor.is_some() => format!(
                "SPONSOR GIFT - {} CHOOSES (TEAM HOLDS {} OF {})",
                self.offer.chooser.label(),
                self.held.len(),
                self.cap
            ),
            Screen::Offer => format!(
                "FLOOR CARD - {} CHOOSES ONE (TEAM HOLDS {} OF {})",
                self.offer.chooser.label(),
                self.held.len(),
                self.cap
            ),
            Screen::Replace { take } => format!(
                "TEAM IS FULL: REPLACE WHICH CARD WITH {}?",
                card_name(take.as_str())
            ),
        }
    }

    /// The confirm hint line (the key names of the lab panels).
    pub fn hint(&self) -> &'static str {
        match self.screen {
            Screen::Offer => "W/S or d-pad: move   Enter, A or Start: pick a card or skip",
            Screen::Replace { .. } => {
                "W/S or d-pad: move   Enter or A: replace   Backspace or B: back"
            }
        }
    }

    /// The lines under the header. `caret_on` is the blinking `>` of the focused
    /// row: the overlay passes `true` always under reduced motion (the brackets
    /// keep the focus visible while the caret is off).
    pub fn lines(&self, caret_on: bool) -> Vec<MenuLine> {
        let mut lines = Vec::new();
        let row =
            |lines: &mut Vec<MenuLine>, focused: bool, id: &str, label: &str, detail: &str| {
                let caret = if focused && caret_on { '>' } else { ' ' };
                let text = if focused {
                    format!("{caret} [{id}] {label}")
                } else {
                    format!("  {id}  {label}")
                };
                lines.push(MenuLine {
                    text,
                    role: if focused {
                        LineRole::Focus
                    } else {
                        LineRole::Row
                    },
                });
                if !detail.is_empty() {
                    lines.push(MenuLine {
                        text: format!("        {detail}"),
                        role: LineRole::Detail,
                    });
                }
            };
        match &self.screen {
            Screen::Offer => {
                if let Some(line) = &self.sponsor {
                    lines.push(MenuLine {
                        text: line.clone(),
                        role: LineRole::Detail,
                    });
                }
                if self.held.len() >= self.cap {
                    lines.push(MenuLine {
                        text: "Your team is full: a pick replaces one of your cards.".to_owned(),
                        role: LineRole::Note,
                    });
                }
                for (i, card) in self.offer.cards.iter().enumerate() {
                    let id = card.as_str();
                    row(
                        &mut lines,
                        self.focus == i,
                        id,
                        card_name(id),
                        card_text(id),
                    );
                }
                let (id, label) = if self.sponsor.is_some() {
                    ("KEEP", "keep your current cards")
                } else {
                    ("SKIP", "take no card")
                };
                row(
                    &mut lines,
                    self.focus == self.offer.cards.len(),
                    id,
                    label,
                    "",
                );
            }
            Screen::Replace { .. } => {
                for (i, card) in self.held.iter().enumerate() {
                    let id = card.as_str();
                    row(
                        &mut lines,
                        self.focus == i,
                        id,
                        card_name(id),
                        card_text(id),
                    );
                }
                row(
                    &mut lines,
                    self.focus == self.held.len(),
                    "BACK",
                    "keep your cards",
                    "",
                );
            }
        }
        lines
    }
}

fn card_name(id: &str) -> &'static str {
    catalogue().card(id).map_or("?", |card| card.name.as_str())
}

fn card_text(id: &str) -> &'static str {
    catalogue().card(id).map_or("", |card| card.text.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::cards::{HumanSlots, OfferContext};
    use crate::rewards::stage::FLOOR_F01;

    fn floor(rooms: &[&str]) -> RewardSnapshot {
        let mut snap = RewardSnapshot::fresh(FLOOR_F01);
        for room in rooms {
            snap = snap.at_stage_clear(room).unwrap().1;
        }
        snap
    }

    fn menu_for(snap: &RewardSnapshot, room: &str, humans: HumanSlots) -> CardMenu {
        let ctx = OfferContext { held: &[], humans };
        CardMenu::new(snap.offer_for(room, &ctx).unwrap(), snap)
    }

    /// A team that already holds two cards, and a menu for the third offer.
    fn full_team() -> (RewardSnapshot, CardMenu) {
        let mut snap = floor(&["corral"]);
        for room in ["corral", "warren"] {
            if room == "warren" {
                snap = snap.at_stage_clear("warren").unwrap().1;
            }
            let ctx = OfferContext {
                held: &[],
                humans: HumanSlots::SOLO,
            };
            let offer = snap.offer_for(room, &ctx).unwrap();
            let first = offer.cards[0].clone();
            snap = snap.resolve_offer(&offer, &Choice::Take(first)).unwrap();
        }
        snap = snap.at_stage_clear("hoarder").unwrap().1;
        let menu = menu_for(&snap, "hoarder", HumanSlots::SOLO);
        (snap, menu)
    }

    #[test]
    fn the_focus_moves_and_wraps_and_confirm_takes_the_focused_card() {
        let snap = floor(&["corral"]);
        let mut menu = menu_for(&snap, "corral", HumanSlots::SOLO);
        assert_eq!((menu.focus(), menu.is_done()), (0, false));
        menu.press(CardKey::Up);
        assert_eq!(menu.focus(), 3, "wraps to the SKIP row (3 cards + SKIP)");
        menu.press(CardKey::Down);
        menu.press(CardKey::Down);
        assert_eq!(menu.focus(), 1);
        let want = menu.offer().cards[1].clone();
        menu.press(CardKey::Confirm);
        assert_eq!(menu.choice(), Some(&Choice::Take(want)));
        // A finished menu ignores every key.
        menu.press(CardKey::Up);
        menu.press(CardKey::Back);
        assert_eq!(menu.focus(), 1);
    }

    #[test]
    fn skip_declines_and_back_does_nothing_on_the_offer() {
        let snap = floor(&["corral"]);
        let mut menu = menu_for(&snap, "corral", HumanSlots::SOLO);
        menu.press(CardKey::Back);
        assert!(!menu.is_done() && !menu.replacing() && menu.focus() == 0);
        menu.press(CardKey::Up);
        menu.press(CardKey::Confirm);
        assert_eq!(menu.choice(), Some(&Choice::Skip));
    }

    #[test]
    fn at_the_cap_a_pick_opens_the_replacement_and_back_returns_to_the_offer() {
        let (snap, mut menu) = full_team();
        assert_eq!(menu.offer().cards.len(), 1);
        assert!(menu.header().contains("TEAM HOLDS 2 OF 2"));
        let take = menu.offer().cards[0].clone();
        menu.press(CardKey::Confirm);
        assert!(
            menu.replacing() && !menu.is_done(),
            "no choice without a replacement"
        );
        assert!(
            menu.header()
                .starts_with("TEAM IS FULL: REPLACE WHICH CARD WITH ")
        );
        // Back returns to the offer with the card still focused.
        menu.press(CardKey::Back);
        assert!(!menu.replacing() && menu.focus() == 0);
        // Again, then pick the second held card.
        menu.press(CardKey::Confirm);
        menu.press(CardKey::Down);
        menu.press(CardKey::Confirm);
        let held: Vec<FloorModifierId> = snap.modifier_ids().cloned().collect();
        assert_eq!(
            menu.choice(),
            Some(&Choice::Replace {
                take: take.clone(),
                drop: held[1].clone()
            })
        );
        // The choice applies: it is exactly what the snapshot accepts.
        let offer = menu.offer().clone();
        let after = snap.resolve_offer(&offer, menu.choice().unwrap()).unwrap();
        assert!(after.modifier_ids().any(|m| m == &take));
        assert!(!after.modifier_ids().any(|m| m == &held[1]));
    }

    #[test]
    fn the_back_row_of_the_replacement_returns_without_a_choice() {
        let (_, mut menu) = full_team();
        menu.press(CardKey::Confirm);
        menu.press(CardKey::Up);
        assert_eq!(menu.focus(), 2, "the BACK row follows the two held cards");
        menu.press(CardKey::Confirm);
        assert!(!menu.is_done() && !menu.replacing());
    }

    #[test]
    fn the_text_is_ascii_fits_the_panel_and_marks_the_focus_without_color() {
        let snap = floor(&["corral"]);
        let mut menu = menu_for(&snap, "corral", HumanSlots::TWO_PLAYER);
        for _ in 0..2 {
            for caret in [true, false] {
                let lines = menu.lines(caret);
                for line in &lines {
                    assert!(line.text.is_ascii(), "{line:?}");
                    assert!(line.text.len() <= MAX_LINE_CHARS, "{line:?}");
                }
                assert!(menu.header().len() <= MAX_LINE_CHARS);
                assert!(menu.hint().len() <= MAX_LINE_CHARS + 8);
                // Exactly one focused row, bracketed, whether or not the caret blinks.
                let focused: Vec<&MenuLine> =
                    lines.iter().filter(|l| l.role == LineRole::Focus).collect();
                assert_eq!(focused.len(), 1);
                assert!(focused[0].text.contains('[') && focused[0].text.contains(']'));
                assert_eq!(focused[0].text.starts_with('>'), caret);
            }
            // Three cards with a description each, then SKIP.
            let lines = menu.lines(true);
            assert_eq!(lines.len(), 3 * 2 + 1);
            assert!(lines.last().unwrap().text.contains("SKIP"));
            menu.press(CardKey::Down);
        }
        assert!(menu.header().starts_with("FLOOR CARD - P1 CHOOSES ONE"));
        // The 2P chooser alternates: the second offer is P2's.
        let after = snap
            .resolve_offer(&menu.offer().clone(), &Choice::Skip)
            .unwrap()
            .at_stage_clear("warren")
            .unwrap()
            .1;
        let second = menu_for(&after, "warren", HumanSlots::TWO_PLAYER);
        assert_eq!(second.chooser(), ChooserSlot::P2);
        assert!(second.header().starts_with("FLOOR CARD - P2 CHOOSES ONE"));
    }

    #[test]
    fn every_catalogue_card_name_and_text_fits_a_row_and_its_detail() {
        for card in &catalogue().cards {
            let row = format!("> [{}] {}", card.id, card.name);
            let detail = format!("        {}", card.text);
            assert!(row.len() <= MAX_LINE_CHARS && detail.len() <= MAX_LINE_CHARS);
        }
        assert!(
            format!("TEAM IS FULL: REPLACE WHICH CARD WITH {}?", "M".repeat(20)).len()
                <= MAX_LINE_CHARS
        );
    }
}
