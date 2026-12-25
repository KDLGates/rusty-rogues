//! Edric's records: what the lamplighter has learned below, kept across runs.
//! Each kind of creature slain adds to its entry in his bestiary (the first kill
//! opens it, ten show its numbers, a hundred add a further line), and torn pages
//! of the wardens' records found at shrines are copied into the book.
//!
//! The text is in `lore.rs`; this holds the tallies and the rules for what they
//! unlock. They are kept in the profile (see `profile.rs`). Like the rest of the game logic it is headless:
//! `Game` updates it, and `menu.rs` draws it.

use crate::curio::CurioId;
use crate::game::Kind;
use crate::lore::{self, BESTIARY, BeastEntry, TORN_PAGES, TornPage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How a creature is named in the records and in the file: its id.
pub fn kind_id(kind: Kind) -> String {
    kind.id().to_string()
}

/// The bestiary's creatures with their entries, in `lore::BESTIARY`'s order: an
/// entry belongs to the creature whose id it carries.
pub fn beasts() -> Vec<(Kind, &'static BeastEntry)> {
    BESTIARY.iter().filter_map(|e| Kind::from_id(e.id).map(|k| (k, e))).collect()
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
/// (the struct has it), so an older profile still loads. A run works on a copy of
/// these (`Game::records`); the main loop writes it back to the profile as it changes.
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// Creatures slain, by `kind_id`.
    pub kills: BTreeMap<String, u32>,
    /// Torn pages found, by `TornPage::id`.
    pub pages: BTreeSet<String>,
    /// Curios met, by `CurioId::key`.
    pub curios: BTreeSet<String>,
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

    pub fn has_curio(&self, id: CurioId) -> bool {
        self.curios.contains(&id.key())
    }

    /// Remembers a curio met.
    pub fn note_curio(&mut self, id: CurioId) {
        self.dirty |= self.curios.insert(id.key());
    }

    /// Whether anything changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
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
    if let Some(first) = s.native_depth() {
        rows.push(("First found", format!("depth {first}")));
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
        // (The eel, which lives in lakes, has no entry yet.)
        let all = Kind::all().filter(|k| k.stats().spawn.is_some() || k.stats().boss.is_some());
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
    fn records_survive_the_profile_and_old_profiles_still_load() {
        let mut profile = crate::profile::Profile::default();
        profile.records.note_kill("slime");
        profile.records.add_page("lower-store");
        let back = crate::profile::from_json(&crate::profile::to_json(&profile)).expect("loads");
        assert_eq!((back.records.kills_of("slime"), back.records.has_page("lower-store")), (1, true));
        // A profile from before the records existed has none, and one from before pages has no pages.
        let old = crate::profile::from_json(r#"{"best_depth":4}"#).expect("loads");
        assert_eq!((old.best_depth, old.records.kills.len(), old.records.pages.len()), (4, 0, 0));
        let older = crate::profile::from_json(r#"{"records":{"kills":{"rat":4}}}"#).expect("loads");
        assert_eq!((older.records.kills_of("rat"), older.records.pages.len()), (4, 0));
    }

    #[test]
    fn numbers_come_from_the_stats() {
        let rat = numbers(Kind::Rat);
        assert!(rat.contains(&("Health", Kind::Rat.stats().hp.to_string())));
        assert!(numbers(Kind::Cragback).iter().any(|(l, v)| *l == "Shell" && v.contains('2')));
        assert!(numbers(Kind::Warden).iter().all(|(l, _)| *l != "First found"));
    }
}
