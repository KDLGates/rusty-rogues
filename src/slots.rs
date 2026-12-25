//! The three save profiles offered on the title screen. Each is a run (`save.rs`) and what is
//! kept between runs (`profile.rs`), in a pair of files of its own.
//!
//! The first profile's files are the ones the game used when it had only one, so a player's
//! progress from then is already there. The others sit beside them as `save-2.json`,
//! `profile-2.json` and so on, and `slots.json` remembers which was open last.

use crate::game::Game;
use crate::profile::{self, Profile, ProfileFile};
use crate::save::{self, Brief, SaveFile};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

pub const COUNT: usize = 3;

const INDEX_NAME: &str = "slots.json";

/// What the title screen shows of a profile.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Card {
    /// There is something kept here, readable or not.
    pub used: bool,
    /// The run suspended here.
    pub run: Option<Brief>,
    pub best_depth: i32,
    /// Runs in the history.
    pub runs: usize,
    pub bell_rung: bool,
}

impl Card {
    fn new(used: bool, run: Option<Brief>, profile: &Profile) -> Self {
        Self { used, run, best_depth: profile.best_depth, runs: profile.history.len(), bell_rung: profile.bell_rung }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Index {
    last: usize,
}

pub struct Slots {
    save: PathBuf,
    profile: PathBuf,
    /// Where the last profile opened is noted; not kept when the files are named by hand.
    index: Option<PathBuf>,
}

impl Slots {
    /// The profiles kept in the per-user data directory, or at the paths given for the first one.
    pub fn new(save: Option<String>, profile: Option<String>) -> Self {
        let named = save.is_some() || profile.is_some();
        let dir = save::data_dir();
        Self {
            save: save.map_or_else(|| dir.join(save::FILE_NAME), PathBuf::from),
            profile: profile.map_or_else(|| dir.join(profile::FILE_NAME), PathBuf::from),
            index: (!named).then(|| dir.join(INDEX_NAME)),
        }
    }

    pub fn save(&self, slot: usize) -> SaveFile {
        SaveFile::at(numbered(&self.save, slot))
    }

    pub fn profile(&self, slot: usize) -> ProfileFile {
        ProfileFile::at(numbered(&self.profile, slot))
    }

    /// The profile opened last, or the first.
    pub fn last(&self) -> usize {
        let json = self.index.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let index: Index = serde_json::from_str(&json).unwrap_or_default();
        if index.last < COUNT { index.last } else { 0 }
    }

    /// Notes which profile is open, for the next launch.
    pub fn set_last(&self, slot: usize) {
        let Some(path) = &self.index else { return };
        let json = serde_json::to_string(&Index { last: slot }).expect("an index always serializes");
        if let Err(e) = write_whole(path, &json) {
            eprintln!("Couldn't note the last profile: {e}");
        }
    }

    /// Every profile as the title screen shows it. The one open is told from what's in play
    /// (`game` is its suspended run, if it has one); the others are only looked at, so one
    /// this build can't read is left as it is.
    pub fn cards(&self, open: usize, profile: &Profile, game: Option<&Game>) -> [Card; COUNT] {
        std::array::from_fn(|slot| {
            if slot == open {
                return Card::new(self.used(slot) || game.is_some(), game.map(Brief::of), profile);
            }
            Card::new(self.used(slot), self.save(slot).peek(), &self.profile(slot).peek().unwrap_or_default())
        })
    }

    fn used(&self, slot: usize) -> bool {
        self.files(slot).iter().any(|p| p.exists())
    }

    fn files(&self, slot: usize) -> [PathBuf; 2] {
        [numbered(&self.profile, slot), numbered(&self.save, slot)]
    }

    /// Makes `to` the same as `from`, replacing whatever was there. The files are carried over
    /// as they are, whether or not this build can read them.
    pub fn copy(&self, from: usize, to: usize) -> io::Result<()> {
        // Everything is read before anything is replaced.
        let mut contents = Vec::new();
        for path in self.files(from) {
            contents.push(match std::fs::read_to_string(&path) {
                Ok(json) => Some(json),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            });
        }
        for (path, json) in self.files(to).iter().zip(contents) {
            match json {
                Some(json) => write_whole(path, &json)?,
                None => remove(path)?,
            }
        }
        Ok(())
    }

    /// Deletes everything kept in a profile.
    pub fn delete(&self, slot: usize) -> io::Result<()> {
        self.files(slot).iter().try_for_each(|p| remove(p))
    }
}

/// `save.json` for the first profile, `save-2.json` for the second.
fn numbered(first: &Path, slot: usize) -> PathBuf {
    if slot == 0 {
        return first.to_path_buf();
    }
    let stem = first.file_stem().unwrap_or_default().to_string_lossy();
    let ext = first.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    first.with_file_name(format!("{stem}-{}{ext}", slot + 1))
}

fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Writes a file, replacing any earlier one only once the new one is complete.
pub fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("json.part");
    std::fs::write(&partial, text)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::RunRecord;
    use crate::save::Load;

    /// A directory of its own for a test, removed when it ends.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("rusty-rogues-slots-{name}-{}", std::process::id())))
        }

        fn slots(&self) -> Slots {
            Slots {
                save: self.0.join("save.json"),
                profile: self.0.join("profile.json"),
                index: Some(self.0.join(INDEX_NAME)),
            }
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn kept(deepest: i32) -> Profile {
        let mut p = Profile::default();
        p.record_run(RunRecord { deepest, ..Default::default() });
        p
    }

    fn blank(slots: &Slots) -> [Card; COUNT] {
        // Looks at every slot from outside: none of them is the one open.
        slots.cards(COUNT, &Profile::default(), None)
    }

    #[test]
    fn progress_from_when_there_was_one_save_is_the_first_profile() {
        let dir = Dir::new("legacy");
        let mut g = Game::new(4);
        g.descend();
        // The names the game wrote before there were profiles to choose from.
        write_whole(&dir.0.join("save.json"), &save::to_json(&g)).unwrap();
        write_whole(&dir.0.join("profile.json"), &profile::to_json(&kept(9))).unwrap();
        let slots = dir.slots();
        assert_eq!(slots.last(), 0);
        let cards = blank(&slots);
        assert_eq!(cards[0].run, Some(Brief::of(&g)));
        assert_eq!((cards[0].best_depth, cards[0].runs), (9, 1));
        assert!(!cards[1].used && !cards[2].used);
        assert!(matches!(slots.save(0).load(), Load::Run(_)));
        assert_eq!(slots.profile(0).load().best_depth, 9);
    }

    #[test]
    fn profiles_are_kept_apart() {
        let dir = Dir::new("apart");
        let slots = dir.slots();
        slots.profile(0).write(&kept(3)).unwrap();
        slots.profile(2).write(&kept(7)).unwrap();
        slots.save(2).write(&Game::new(1)).unwrap();
        let cards = blank(&slots);
        assert_eq!(cards.each_ref().map(|c| c.best_depth), [3, 0, 7]);
        assert_eq!(cards.each_ref().map(|c| c.run.is_some()), [false, false, true]);
        slots.save(2).delete();
        assert!(blank(&slots)[2].used, "dying ends the run, not the profile");
    }

    #[test]
    fn a_copy_replaces_all_that_was_there_and_leaves_the_original() {
        let dir = Dir::new("copy");
        let slots = dir.slots();
        slots.profile(0).write(&kept(5)).unwrap();
        slots.profile(1).write(&kept(2)).unwrap();
        slots.save(1).write(&Game::new(1)).unwrap();
        slots.copy(0, 1).unwrap();
        let cards = blank(&slots);
        assert_eq!(cards[0], cards[1]);
        assert_eq!(cards[1].run, None, "the run that was suspended there went with the rest");
        assert_eq!(cards[0].best_depth, 5);
    }

    #[test]
    fn deleting_empties_one_profile_only() {
        let dir = Dir::new("delete");
        let slots = dir.slots();
        for slot in 0..COUNT {
            slots.profile(slot).write(&kept(slot as i32 + 1)).unwrap();
            slots.save(slot).write(&Game::new(1)).unwrap();
        }
        slots.delete(1).unwrap();
        slots.delete(1).expect("there being nothing to delete is no error");
        let cards = blank(&slots);
        assert_eq!(cards[1], Card::default());
        assert!(cards[0].used && cards[0].run.is_some() && cards[2].used && cards[2].run.is_some());
    }

    #[test]
    fn looking_at_a_profile_never_changes_one_that_cant_be_read() {
        let dir = Dir::new("peek");
        let slots = dir.slots();
        for path in slots.files(1) {
            write_whole(&path, "{\"version\":0").unwrap();
        }
        let card = &blank(&slots)[1];
        assert!(card.used && card.run.is_none(), "not offered as empty");
        assert!(slots.files(1).iter().all(|p| p.exists()));
    }

    #[test]
    fn the_last_profile_opened_is_remembered() {
        let dir = Dir::new("last");
        let slots = dir.slots();
        slots.set_last(2);
        assert_eq!(slots.last(), 2);
        write_whole(slots.index.as_ref().unwrap(), "{\"last\": 9}").unwrap();
        assert_eq!(slots.last(), 0);
    }

    #[test]
    fn a_file_named_by_hand_is_the_first_profile() {
        let slots = Slots::new(Some("/x/mine.json".into()), None);
        assert_eq!(slots.last(), 0);
        assert_eq!(numbered(&slots.save, 0), Path::new("/x/mine.json"));
        assert_eq!(numbered(&slots.save, 1), Path::new("/x/mine-2.json"));
        assert_eq!(numbered(Path::new("/x/run"), 2), Path::new("/x/run-3"));
    }
}
