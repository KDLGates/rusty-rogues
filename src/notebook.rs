//! What the player has learned and done across runs: the first-time hints they
//! have already been shown, and the feats they have earned. It is a section of
//! the profile (`profile.rs`), so it survives death and new runs.
//!
//! The game never touches it: `Game` only reports `Event`s, and the main loop
//! decides what is new to this player.

use crate::lore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A one-line tip, shown the first time its moment comes up and never again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    /// A monster draws back to strike.
    WindUp,
    /// A monster's blow missed and it stands open.
    Opening,
    /// The Warden swings its chain overhead.
    Chain,
    /// A blow is turned by the Warden's mail.
    Mail,
    /// The lamplighter wades into shallow water.
    Water,
    /// The lamplighter heaves open a shut door.
    Door,
    /// A pack that lay waiting in a closet is roused.
    Closet,
    /// Health is low and a potion is in the pack.
    Faint,
    /// A curio goes into the pouch.
    Trinket,
}

pub const HINTS: [Hint; 9] = [
    Hint::WindUp,
    Hint::Opening,
    Hint::Chain,
    Hint::Mail,
    Hint::Water,
    Hint::Door,
    Hint::Closet,
    Hint::Faint,
    Hint::Trinket,
];

impl Hint {
    /// The name it is remembered by on disk; never change one.
    pub fn key(self) -> &'static str {
        match self {
            Hint::WindUp => "wind_up",
            Hint::Opening => "opening",
            Hint::Chain => "chain",
            Hint::Mail => "mail",
            Hint::Water => "water",
            Hint::Door => "door",
            Hint::Closet => "closet",
            Hint::Faint => "faint",
            Hint::Trinket => "trinket",
        }
    }
}

/// Something worth remembering having done, listed on the title screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feat {
    /// Rang the great bell without ever buying armour.
    PlainCloth,
    /// Cleared a monster closet without being struck once.
    CleanDoorway,
    /// Reached depth 10 without drinking a potion.
    DryDescent,
}

pub const FEATS: [Feat; 3] = [Feat::PlainCloth, Feat::CleanDoorway, Feat::DryDescent];

/// The deepest level `Feat::DryDescent` asks for.
pub const DRY_DESCENT_DEPTH: i32 = 10;

impl Feat {
    /// The name it is remembered by on disk; never change one.
    pub fn key(self) -> &'static str {
        match self {
            Feat::PlainCloth => "plain_cloth",
            Feat::CleanDoorway => "clean_doorway",
            Feat::DryDescent => "dry_descent",
        }
    }
}

/// What a run reports as it happens, for the main loop to weigh against the notebook.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Hint(Hint),
    Feat(Feat),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Notebook {
    #[serde(default)]
    hints: BTreeSet<String>,
    #[serde(default)]
    feats: BTreeSet<String>,
    /// Changed since it was last written.
    #[serde(skip)]
    dirty: bool,
}

impl Notebook {
    /// Notes that `hint`'s moment came up, and returns its text if the player hasn't seen it.
    pub fn notice(&mut self, hint: Hint) -> Option<&'static str> {
        let new = self.hints.insert(hint.key().to_string());
        self.dirty |= new;
        new.then(|| lore::hint_text(hint))
    }

    /// Records a feat; true if it is a new one.
    pub fn earn(&mut self, feat: Feat) -> bool {
        let new = self.feats.insert(feat.key().to_string());
        self.dirty |= new;
        new
    }

    pub fn has(&self, feat: Feat) -> bool {
        self.feats.contains(feat.key())
    }

    pub fn hints_seen(&self) -> usize {
        HINTS.iter().filter(|h| self.hints.contains(h.key())).count()
    }

    /// Whether anything changed since the last call, for deciding when to write.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_is_shown_once() {
        let mut n = Notebook::default();
        assert!(n.notice(Hint::WindUp).is_some());
        assert!(n.notice(Hint::WindUp).is_none(), "shown again");
        assert!(n.notice(Hint::Water).is_some(), "another hint was swallowed");
        assert_eq!(n.hints_seen(), 2);
    }

    #[test]
    fn a_feat_is_earned_once() {
        let mut n = Notebook::default();
        assert!(!n.has(Feat::DryDescent));
        assert!(n.earn(Feat::DryDescent));
        assert!(!n.earn(Feat::DryDescent));
        assert!(n.has(Feat::DryDescent) && !n.has(Feat::PlainCloth));
    }

    #[test]
    fn it_survives_a_round_trip_and_a_reading_it_cant_do() {
        let from_json = |json: &str| serde_json::from_str::<Notebook>(json).unwrap_or_default();
        let mut n = Notebook::default();
        n.notice(Hint::Chain);
        n.earn(Feat::CleanDoorway);
        let back = from_json(&serde_json::to_string(&n).unwrap());
        assert!(back.has(Feat::CleanDoorway));
        assert_eq!(back.hints_seen(), 1);
        assert!(!from_json("{}").has(Feat::PlainCloth));
        // Keys from some later version are kept out of the way, not an error.
        assert!(from_json(r#"{"feats":["plain_cloth","from_the_future"]}"#).has(Feat::PlainCloth));
    }

    #[test]
    fn it_reports_changes_for_writing() {
        let mut n = Notebook::default();
        assert!(!n.take_dirty());
        n.notice(Hint::Door);
        assert!(n.take_dirty());
        n.notice(Hint::Door);
        assert!(!n.take_dirty(), "nothing new, nothing to write");
    }

    #[test]
    fn every_hint_and_feat_has_words_and_a_unique_key() {
        let mut keys = BTreeSet::new();
        for h in HINTS {
            assert!(keys.insert(h.key()), "duplicate key {}", h.key());
            assert!(!lore::hint_text(h).is_empty());
        }
        for f in FEATS {
            assert!(keys.insert(f.key()), "duplicate key {}", f.key());
            let (name, how) = lore::feat_text(f);
            assert!(!name.is_empty() && !how.is_empty());
        }
    }
}
