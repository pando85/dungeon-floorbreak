//! EXT-3: the replaceable fan-concept layer of the sponsors.
//!
//! The engine data ([`crate::rewards::sponsor`]) names only generic ids
//! (`sponsor_a`, `sponsor_b`, `sponsor_c`, `sup_*`). The names and the CRT lines
//! live in one data file, `assets/data/fan_layer/sponsors_f01_v0.json`, that a
//! release adapter can swap. **Every line is "draft, owner lore review pending"**:
//! original text, no franchise names, quotes or canon claims, not
//! trademark-searched.
//!
//! This module is presentation: the overlay reads it to print the two-line CRT
//! notice. It is never hashed and the simulation never reads it.

use serde::Deserialize;

/// The embedded fan-layer file.
pub const LORE_JSON: &str = include_str!("../../assets/data/fan_layer/sponsors_f01_v0.json");

/// The review marker every entry carries.
pub const REVIEW_MARKER: &str = "draft, owner lore review pending";

/// The longest CRT line (a line of the System notice at 640x360).
pub const MAX_CRT_CHARS: usize = 40;

/// The id of the result of a boon the chooser kept the current cards over.
pub const DECLINED: &str = "declined";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoreEntry {
    pub id: String,
    pub name: String,
    pub crt_line: String,
    /// The longer flavour text (section 6 of the extras work order). Optional: only the entries
    /// that carry one in the work order (EXT-2b: the Counterweight strap). The game shows only
    /// the CRT lines in v1; the blurb is for the lore review and a release adapter.
    #[serde(default)]
    pub blurb: Option<String>,
    pub review: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsorLore {
    pub schema_version: u32,
    pub layer: String,
    pub review: String,
    pub provenance: String,
    pub entries: Vec<LoreEntry>,
}

impl SponsorLore {
    /// Parse and validate.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let lore: Self = serde_json::from_str(text).map_err(|e| format!("sponsor lore: {e}"))?;
        lore.validate()?;
        Ok(lore)
    }

    /// The embedded file: one shared static.
    pub fn active() -> &'static Self {
        static ACTIVE: std::sync::OnceLock<SponsorLore> = std::sync::OnceLock::new();
        ACTIVE
            .get_or_init(|| Self::from_json(LORE_JSON).expect("the embedded sponsor lore is valid"))
    }

    /// The engine ids the layer must name: every sponsor, every supply, the
    /// declined result and every enhancement record of the story table (EXT-2b: the
    /// Counterweight strap, `fist_reinforced_launch`).
    pub fn engine_ids() -> Vec<String> {
        let t = crate::rewards::sponsor::tuning();
        t.sponsors
            .iter()
            .map(|s| s.id.clone())
            .chain(t.supplies.iter().map(|s| s.id.clone()))
            .chain(std::iter::once(DECLINED.to_owned()))
            .chain(
                crate::story_unlock::StoryTable::active()
                    .capabilities
                    .iter()
                    .filter(|row| row.enhances.is_some())
                    .map(|row| row.id.clone()),
            )
            .collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 || self.layer != "fan_concept" {
            return Err("sponsor lore: schema_version 1 of the fan_concept layer".to_owned());
        }
        if self.review != REVIEW_MARKER || self.provenance.trim().is_empty() {
            return Err(
                "sponsor lore: the file carries the review marker and its provenance".to_owned(),
            );
        }
        for (i, e) in self.entries.iter().enumerate() {
            if e.review != REVIEW_MARKER {
                return Err(format!(
                    "sponsor lore: entry {:?} lacks the review marker",
                    e.id
                ));
            }
            if e.crt_line.is_empty() || !e.crt_line.is_ascii() || e.crt_line.len() > MAX_CRT_CHARS {
                return Err(format!(
                    "sponsor lore: the CRT line of {:?} is empty, not ASCII or over {MAX_CRT_CHARS} characters",
                    e.id
                ));
            }
            if e.blurb.as_deref().is_some_and(|b| b.trim().is_empty()) {
                return Err(format!("sponsor lore: the blurb of {:?} is empty", e.id));
            }
            if e.name.trim().is_empty() || self.entries[..i].iter().any(|o| o.id == e.id) {
                return Err(format!(
                    "sponsor lore: entry {:?} has no name or is listed twice",
                    e.id
                ));
            }
        }
        let known = Self::engine_ids();
        if let Some(extra) = self.entries.iter().find(|e| !known.contains(&e.id)) {
            return Err(format!(
                "sponsor lore: {:?} is not an id of the engine data",
                extra.id
            ));
        }
        if let Some(missing) = known.iter().find(|id| self.entry(id).is_none()) {
            return Err(format!(
                "sponsor lore: the engine id {missing:?} has no entry"
            ));
        }
        Ok(())
    }

    pub fn entry(&self, id: &str) -> Option<&LoreEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// The CRT line of `id`, or the id itself when the layer has none (a swapped
    /// layer must still show something, never panic).
    pub fn crt_line<'a>(&'a self, id: &'a str) -> &'a str {
        self.entry(id).map_or(id, |e| e.crt_line.as_str())
    }

    /// The two lines of the System notice for a delivery: the sponsor's line,
    /// then the result (`result` is a supply id, a card name or [`DECLINED`]).
    pub fn notice(&self, sponsor: &str, result: &str) -> [String; 2] {
        let second = self.entry(result).map_or(result, |e| e.crt_line.as_str());
        [
            self.crt_line(sponsor).to_owned(),
            second.chars().take(MAX_CRT_CHARS).collect(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layer_is_valid_marked_and_covers_every_engine_id() {
        let lore = SponsorLore::active();
        assert_eq!(lore.entries.len(), SponsorLore::engine_ids().len());
        assert!(lore.entries.iter().all(|e| e.review == REVIEW_MARKER));
        assert!(
            lore.entries
                .iter()
                .all(|e| e.crt_line.len() <= MAX_CRT_CHARS && e.crt_line.is_ascii())
        );
        assert_eq!(
            lore.crt_line("sponsor_b"),
            "RUST BELT ACADEMY: LESSON TWO, DUCK."
        );
        assert_eq!(lore.crt_line(DECLINED), "KEPT YOUR OLD TRICKS");
    }

    /// EXT-2b: the Counterweight strap's entry (display name, CRT line, blurb) is in the fan layer
    /// only, marked for the lore review, and names the engine id of its enhancement record.
    #[test]
    fn the_strap_is_a_fan_layer_entry_of_an_engine_enhancement_row() {
        let lore = SponsorLore::active();
        let entry = lore
            .entry("fist_reinforced_launch")
            .expect("the strap entry");
        assert_eq!(entry.name, "Counterweight strap");
        assert_eq!(entry.crt_line, "COUNTERWEIGHT STRAP FITTED");
        assert_eq!(entry.review, REVIEW_MARKER);
        assert!(
            entry
                .blurb
                .as_deref()
                .is_some_and(|b| b.contains("lead shot"))
        );
        assert!(
            SponsorLore::engine_ids()
                .iter()
                .any(|id| id == "fist_reinforced_launch")
        );
        // The engine row names the mechanic, not the fan-layer words.
        let row = crate::story_unlock::StoryTable::active()
            .capability("fist_reinforced_launch")
            .unwrap();
        assert_eq!(row.enhances.as_deref(), Some("fist_reinforced"));
        // A layer that drops it is refused: the engine id has no entry.
        let without = LORE_JSON
            .lines()
            .filter(|l| !l.contains("fist_reinforced_launch"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(SponsorLore::from_json(&without).is_err());
    }

    #[test]
    fn the_notice_is_two_short_lines() {
        let lore = SponsorLore::active();
        let [a, b] = lore.notice("sponsor_a", "sup_patch");
        assert_eq!(
            (a.as_str(), b.as_str()),
            ("GUTTERLINE FREIGHT: SIGN HERE. OR DON'T.", "PATCHED UP")
        );
        let [_, wall] = lore.notice("sponsor_b", "WALL DANCER");
        assert_eq!(wall, "WALL DANCER");
        let long = "X".repeat(80);
        assert_eq!(lore.notice("sponsor_a", &long)[1].len(), MAX_CRT_CHARS);
    }

    #[test]
    fn a_bad_layer_is_refused() {
        let edit = |from: &str, to: &str| LORE_JSON.replacen(from, to, 1);
        assert!(SponsorLore::from_json(&edit(REVIEW_MARKER, "approved")).is_err());
        assert!(SponsorLore::from_json(&edit("PATCHED UP", &"P".repeat(41))).is_err());
        assert!(
            SponsorLore::from_json(&edit("\"id\": \"sup_patch\"", "\"id\": \"sup_other\""))
                .is_err()
        );
        assert!(
            SponsorLore::from_json(&edit("\"layer\": \"fan_concept\"", "\"layer\": \"engine\""))
                .is_err()
        );
        let franchise_free = LORE_JSON.to_ascii_lowercase();
        for word in ["dungeon crawler carl", "princess donut", "mongo"] {
            assert!(!franchise_free.contains(word), "{word}");
        }
    }
}
