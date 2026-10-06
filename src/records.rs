//! Edric's records: what the lamplighter has learned below, kept across runs.
//! Each kind of creature slain adds to its entry in his bestiary (the first kill
//! opens it, ten show its numbers, a hundred add a further line), and torn pages
//! of the wardens' records found at shrines are copied into the book.
//!
//! The text is in `lore.rs`; this holds the tallies, the file they live in, and
//! the rules for what they unlock. Like the rest of the game logic it is headless:
//! `Game` updates it, and `menu.rs` draws it.

use crate::game::Kind;
use crate::lore::{self, BESTIARY, BeastEntry, TORN_PAGES, TornPage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "records.json";

/// The creatures in the bestiary, in `lore::BESTIARY`'s order.
const KINDS: [Kind; 7] =
    [Kind::Rat, Kind::Slime, Kind::Goblin, Kind::Skeleton, Kind::Gloamwing, Kind::Cragback, Kind::Warden];

/// How a creature is named in the records and in the file: its lowercase name.
pub fn kind_id(kind: Kind) -> String {
    kind.stats().name.to_lowercase()
}

/// The bestiary's creatures with their entries, in order.
pub fn beasts() -> Vec<(Kind, &'static BeastEntry)> {
    BESTIARY.iter().filter_map(|e| KINDS.iter().find(|&&k| kind_id(k) == e.id).map(|&k| (k, e))).collect()
}

/// What a kill opened in the bestiary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unlocked {
    /// The creature's entry.
    Entry,
    /// Its numbers.
    Numbers,
    /// The further line, from the wardens or in Edric's margin.
    Note,
}

/// The lamplighter's tallies over every run. A new field needs `#[serde(default)]`
/// (the struct has it), so an older file still loads.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// Creatures slain, by `kind_id`.
    pub kills: BTreeMap<String, u32>,
    /// Torn pages found, by `TornPage::id`.
    pub pages: BTreeSet<String>,
    /// Changed since it was last written.
    #[serde(skip)]
    dirty: bool,
}

impl Records {
    pub fn kills_of(&self, id: &str) -> u32 {
        self.kills.get(id).copied().unwrap_or(0)
    }

    /// Counts a kill of `id` and says what it unlocked, if anything.
    pub fn note_kill(&mut self, id: &str) -> Option<Unlocked> {
        let n = self.kills.entry(id.to_string()).or_insert(0);
        *n += 1;
        self.dirty = true;
        let has_note = BESTIARY.iter().any(|e| e.id == id && e.note.is_some());
        match *n {
            1 => Some(Unlocked::Entry),
            lore::KILLS_FOR_NUMBERS => Some(Unlocked::Numbers),
            lore::KILLS_FOR_NOTE if has_note => Some(Unlocked::Note),
            _ => None,
        }
    }

    pub fn has_page(&self, id: &str) -> bool {
        self.pages.contains(id)
    }

    /// Torn pages not yet found.
    pub fn pages_left(&self) -> usize {
        TORN_PAGES.iter().filter(|p| !self.has_page(p.id)).count()
    }

    /// The page a find on `depth` turns up: the first one not yet found that belongs
    /// to that depth, else the first not found at all. `None` once all are found.
    pub fn next_page(&self, depth: i32) -> Option<&'static TornPage> {
        let left = || TORN_PAGES.iter().filter(|p| !self.has_page(p.id));
        left().find(|p| (p.from..=p.to).contains(&depth)).or_else(|| left().next())
    }

    /// Copies a page into the records; false if it was already there.
    pub fn add_page(&mut self, id: &str) -> bool {
        let new = self.pages.insert(id.to_string());
        self.dirty |= new;
        new
    }

    /// Whether anything changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// The records on disk, or empty ones if there are none. A file that can't be
    /// read is set aside rather than overwritten, so nothing is lost.
    pub fn load() -> Self {
        Self::load_from(&path())
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(json) = std::fs::read_to_string(path) else { return Self::default() };
        serde_json::from_str(&json).unwrap_or_else(|e| {
            eprintln!("Setting aside unreadable records {}: {e}", path.display());
            let _ = std::fs::rename(path, path.with_extension("json.bad"));
            Self::default()
        })
    }

    pub fn save(&self) {
        if let Err(e) = self.write_to(&path()) {
            eprintln!("Couldn't save Edric's records: {e}");
        }
    }

    /// Writes the file, replacing the old one only once the new one is complete.
    pub fn write_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let partial = path.with_extension("json.part");
        std::fs::write(&partial, serde_json::to_string_pretty(self).expect("records always serialize"))?;
        std::fs::rename(&partial, path)
    }

    /// Some records to look at, for `--records-demo` screenshots.
    pub fn demo() -> Self {
        let kills = [("rat", 120), ("slime", 14), ("goblin", 3), ("skeleton", 1)];
        Self {
            kills: kills.iter().map(|&(id, n)| (id.to_string(), n)).collect(),
            pages: ["cellar-candles", "sealing-a-niche", "third-shelf"].iter().map(|s| s.to_string()).collect(),
            dirty: false,
        }
    }
}

fn path() -> PathBuf {
    crate::save::data_dir().join(FILE_NAME)
}

/// What Edric writes down of a creature's numbers: label and value pairs, from its stats.
pub fn numbers(kind: Kind) -> Vec<(&'static str, String)> {
    let s = kind.stats();
    let mut rows = vec![
        ("Health", s.hp.to_string()),
        ("Blow", format!("{} to {}", s.atk.0, s.atk.1)),
        ("Pace", format!("{:.1} tiles a second", 1.0 / s.move_delay)),
        ("Draws back", format!("{:.2} seconds", s.windup)),
        ("Worth", format!("{} experience", s.xp)),
    ];
    if s.min_depth < i32::MAX {
        rows.push(("First found", format!("depth {}", s.min_depth)));
    }
    if kind.shell() > 0 {
        rows.push(("Shell", format!("turns {} damage", kind.shell())));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kills_unlock_in_steps() {
        let mut r = Records::default();
        assert_eq!(r.note_kill("rat"), Some(Unlocked::Entry));
        for _ in 2..lore::KILLS_FOR_NUMBERS {
            assert_eq!(r.note_kill("rat"), None);
        }
        assert_eq!(r.note_kill("rat"), Some(Unlocked::Numbers));
        for _ in lore::KILLS_FOR_NUMBERS + 1..lore::KILLS_FOR_NOTE {
            assert_eq!(r.note_kill("rat"), None);
        }
        assert_eq!(r.note_kill("rat"), Some(Unlocked::Note));
        assert_eq!(r.note_kill("rat"), None);
        assert_eq!(r.kills_of("rat"), lore::KILLS_FOR_NOTE + 1);
        assert_eq!(r.kills_of("slime"), 0);
    }

    #[test]
    fn a_creature_without_a_note_unlocks_none() {
        let mut r = Records::default();
        r.kills.insert("warden".into(), lore::KILLS_FOR_NOTE - 1);
        assert_eq!(r.note_kill("warden"), None);
    }

    #[test]
    fn every_creature_has_an_entry_and_every_entry_a_creature() {
        let all = [Kind::Rat, Kind::Slime, Kind::Goblin, Kind::Skeleton, Kind::Gloamwing, Kind::Cragback, Kind::Warden];
        assert_eq!(beasts().len(), BESTIARY.len(), "each entry names a creature");
        for kind in all {
            let id = kind_id(kind);
            assert!(BESTIARY.iter().any(|e| e.id == id), "no entry for the {id}");
        }
    }

    #[test]
    fn pages_come_from_their_own_depths_first() {
        let mut r = Records::default();
        assert_eq!(r.next_page(5).map(|p| p.id), Some("long-dusk"));
        assert_eq!(r.next_page(1).map(|p| p.id), Some("cellar-candles"));
        // Found pages are skipped, and a depth with none left gives any other.
        for p in TORN_PAGES.iter().filter(|p| (p.from..=p.to).contains(&5)) {
            r.add_page(p.id);
        }
        let other = r.next_page(5).expect("others remain");
        assert!(!r.has_page(other.id));
        for p in TORN_PAGES {
            r.add_page(p.id);
        }
        assert!(r.next_page(3).is_none());
        assert_eq!(r.pages_left(), 0);
    }

    #[test]
    fn a_page_found_twice_is_counted_once() {
        let mut r = Records::default();
        assert!(r.add_page("long-dusk"));
        assert!(!r.add_page("long-dusk"));
        assert_eq!(r.pages.len(), 1);
    }

    #[test]
    fn page_ids_are_unique_and_their_depths_make_sense() {
        let ids: BTreeSet<_> = TORN_PAGES.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), TORN_PAGES.len());
        for p in TORN_PAGES {
            assert!(1 <= p.from && p.from <= p.to && p.to <= crate::map::LAST_CRYPT, "{} is out of the crypts", p.id);
        }
    }

    #[test]
    fn records_survive_the_file_and_old_files_still_load() {
        let dir = std::env::temp_dir().join(format!("rusty-rogues-records-{}", std::process::id()));
        let file = dir.join(FILE_NAME);
        let mut r = Records::default();
        r.note_kill("slime");
        r.add_page("lower-store");
        r.write_to(&file).unwrap();
        let back = Records::load_from(&file);
        assert_eq!((back.kills_of("slime"), back.has_page("lower-store")), (1, true));
        // A file from before pages existed has only kills.
        std::fs::write(&file, r#"{"kills":{"rat":4}}"#).unwrap();
        let old = Records::load_from(&file);
        assert_eq!((old.kills_of("rat"), old.pages.len()), (4, 0));
        // A damaged file is set aside, not overwritten.
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(Records::load_from(&file).kills.len(), 0);
        assert!(file.with_extension("json.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbers_come_from_the_stats() {
        let rat = numbers(Kind::Rat);
        assert!(rat.contains(&("Health", Kind::Rat.stats().hp.to_string())));
        assert!(numbers(Kind::Cragback).iter().any(|(l, v)| *l == "Shell" && v.contains('2')));
        assert!(numbers(Kind::Warden).iter().all(|(l, _)| *l != "First found"));
    }
}
