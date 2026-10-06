//! What the player has learned and done across runs: the first-time hints they
//! have already been shown, and the feats they have earned. It lives in its own
//! small JSON file beside the save and survives death and new runs.
//!
//! The game never touches it: `Game` only reports `Event`s, and the main loop
//! decides what is new to this player.

use crate::lore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

const FILE_NAME: &str = "notebook.json";

/// A one-line tip, shown the first time its moment comes up and never again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    /// A monster draws back to strike.
    WindUp,
    /// A monster's blow missed and it stands open.
    Opening,
    /// The Warden swings its chain overhead.
    Chain,
    /// The lamplighter wades into shallow water.
    Water,
    /// The lamplighter heaves open a shut door.
    Door,
    /// A pack that lay waiting in a closet is roused.
    Closet,
    /// Health is low and a potion is in the pack.
    Faint,
}

pub const HINTS: [Hint; 7] =
    [Hint::WindUp, Hint::Opening, Hint::Chain, Hint::Water, Hint::Door, Hint::Closet, Hint::Faint];

impl Hint {
    /// The name it is remembered by on disk; never change one.
    pub fn key(self) -> &'static str {
        match self {
            Hint::WindUp => "wind_up",
            Hint::Opening => "opening",
            Hint::Chain => "chain",
            Hint::Water => "water",
            Hint::Door => "door",
            Hint::Closet => "closet",
            Hint::Faint => "faint",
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

#[derive(Default, Serialize, Deserialize)]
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

    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a notebook always serializes")
    }
}

pub struct NotebookFile {
    path: PathBuf,
}

impl NotebookFile {
    /// The notebook at `path`, or in the per-user data directory if `None`.
    pub fn new(path: Option<String>) -> Self {
        Self { path: path.map(PathBuf::from).unwrap_or_else(|| crate::save::data_dir().join(FILE_NAME)) }
    }

    /// The notebook as written, or an empty one if there is none or it can't be read.
    pub fn load(&self) -> Notebook {
        std::fs::read_to_string(&self.path).map(|json| Notebook::from_json(&json)).unwrap_or_default()
    }

    /// Writes the notebook, replacing the earlier one only once the new one is complete.
    pub fn write(&self, notebook: &Notebook) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let partial = self.path.with_extension("json.part");
        std::fs::write(&partial, notebook.to_json())?;
        std::fs::rename(&partial, &self.path)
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
        let mut n = Notebook::default();
        n.notice(Hint::Chain);
        n.earn(Feat::CleanDoorway);
        let back = Notebook::from_json(&n.to_json());
        assert!(back.has(Feat::CleanDoorway));
        assert_eq!(back.hints_seen(), 1);
        // Damaged or unfamiliar contents start a fresh notebook rather than failing.
        assert_eq!(Notebook::from_json("not json").hints_seen(), 0);
        assert!(!Notebook::from_json("{}").has(Feat::PlainCloth));
        // Keys from some later version are kept out of the way, not an error.
        assert!(Notebook::from_json(r#"{"feats":["plain_cloth","from_the_future"]}"#).has(Feat::PlainCloth));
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
    fn it_is_written_and_read_back() {
        let dir = std::env::temp_dir().join(format!("rusty-rogues-notebook-{}", std::process::id()));
        let file = NotebookFile::new(Some(dir.join("notebook.json").to_string_lossy().into_owned()));
        assert_eq!(file.load().hints_seen(), 0, "nothing written yet");
        let mut n = Notebook::default();
        n.earn(Feat::PlainCloth);
        file.write(&n).unwrap();
        assert!(file.load().has(Feat::PlainCloth));
        let _ = std::fs::remove_dir_all(dir);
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
