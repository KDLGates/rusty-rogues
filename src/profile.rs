//! The profile: what the player keeps from run to run. It is one JSON file beside
//! the save (see `save.rs`), and unlike the save it survives death.
//!
//! What carries over is variety and records, never power: a run begun from the
//! profile is as hard as the first. Run history, the best depth and which vows are
//! open live here; later systems (Hollowmere's restorations, Edric's records,
//! feats, first-time hints) each add a section.
//!
//! # Adding a section
//!
//! Add a field to `Profile` with a type that derives `Serialize`, `Deserialize` and
//! `Default`. Every field of `Profile` falls back to its default when absent from
//! the file, so profiles written before the field existed still load and nothing
//! needs migrating. Bump `VERSION` only when an old file would load wrongly rather
//! than fail (a field changing meaning, say). A profile from a newer version is set
//! aside untouched rather than read, so an older build never overwrites it.
//!
//! Like the rest of the game's logic this is headless: the main loop owns the file
//! and passes the profile to the menus.

use crate::notebook::Notebook;
use crate::records::Records;
use crate::restore::Fund;
use crate::slots::write_whole;
use crate::start;
use crate::vow::Vow;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: u32 = 1;

pub const FILE_NAME: &str = "profile.json";

/// Runs kept in the history; older ones fall off the end (the best depth is kept apart).
pub const MAX_HISTORY: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub version: u32,
    /// The deepest depth any run has reached.
    pub best_depth: i32,
    /// The great bell has been rung in some run, which opens the vows.
    pub bell_rung: bool,
    /// The vows last sworn, offered again for the next run.
    pub vows: Vec<Vow>,
    /// Runs that have ended, oldest first.
    pub history: Vec<RunRecord>,
    /// Edric's records: the bestiary tallies and the torn pages found (see `records.rs`).
    pub records: Records,
    /// First-time hints shown, and feats earned.
    pub notebook: Notebook,
    /// What Hollowmere has been given towards its restoration (see `restore.rs`).
    pub fund: Fund,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            version: VERSION,
            best_depth: 0,
            bell_rung: false,
            vows: Vec::new(),
            history: Vec::new(),
            records: Records::default(),
            notebook: Notebook::default(),
            fund: Fund::default(),
        }
    }
}

impl Profile {
    /// Writes a finished run into the history and the records.
    pub fn record_run(&mut self, run: RunRecord) {
        self.best_depth = self.best_depth.max(run.deepest);
        self.history.push(run);
        let extra = self.history.len().saturating_sub(MAX_HISTORY);
        self.history.drain(..extra);
    }

    /// Notes that the bell has been rung. Returns whether that is news.
    pub fn note_bell(&mut self) -> bool {
        !std::mem::replace(&mut self.bell_rung, true)
    }

    /// The deepest any daily descent on `day` reached, if one has been played.
    pub fn daily_best(&self, day: u32) -> Option<i32> {
        self.history.iter().filter(|r| r.daily && r.day == day).map(|r| r.deepest).max()
    }

    pub fn daily_runs(&self) -> usize {
        self.history.iter().filter(|r| r.daily).count()
    }
}

/// One finished run, as the history shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunRecord {
    /// When it ended, as days since 1970-01-01 (UTC).
    pub day: u32,
    /// Key of the class played (see `class::ALL`).
    pub class: String,
    /// Where it ended, and the deepest it ever reached.
    pub depth: i32,
    pub deepest: i32,
    pub level: i32,
    /// Seconds played.
    pub time: f32,
    pub kills: i32,
    /// Ended in death (otherwise given up on).
    pub died: bool,
    /// What dealt the last blow, as a phrase: "a rat", "the Warden". Unknown if absent.
    pub killer: Option<String>,
    /// The great bell was rung during the run.
    pub bell: bool,
    /// A daily descent.
    pub daily: bool,
    pub vows: Vec<Vow>,
    /// Key of where it began (see `start::ALL`); empty for runs from before there was a choice.
    pub start: String,
}

impl RunRecord {
    /// How it ended, as a line: "Slain by a rat on depth 12".
    pub fn cause(&self) -> String {
        let place = if self.depth > 0 { format!("on depth {}", self.depth) } else { "in Hollowmere".to_string() };
        match (self.died, &self.killer) {
            (true, Some(by)) => format!("Slain by {by} {place}"),
            (true, None) => format!("Perished {place}"),
            (false, _) => format!("Abandoned {place}"),
        }
    }

    /// Short marks for the history line: daily, the bell, and each vow.
    pub fn tags(&self) -> Vec<&'static str> {
        let mut tags = Vec::new();
        // A run begun further on is marked, since its depth came easier.
        if let Some(from) = start::by_id(&self.start).filter(|s| s.id != start::DEFAULT.id) {
            tags.push(from.act);
        }
        if self.daily {
            tags.push("daily");
        }
        if self.bell {
            tags.push("bell rung");
        }
        tags.extend(self.vows.iter().map(|v| v.info().tag));
        tags
    }
}

/// Reads a profile back, or says why it can't be.
pub fn from_json(json: &str) -> Result<Profile, String> {
    let profile: Profile = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if profile.version > VERSION {
        return Err(format!("profile format {} (this build reads up to {VERSION})", profile.version));
    }
    Ok(profile)
}

pub fn to_json(profile: &Profile) -> String {
    serde_json::to_string_pretty(profile).expect("a profile always serializes")
}

pub struct ProfileFile {
    path: PathBuf,
}

impl ProfileFile {
    /// The profile at `path`, or the first one in the per-user data directory (beside the save) if `None`.
    pub fn new(path: Option<String>) -> Self {
        Self::at(path.map(PathBuf::from).unwrap_or_else(|| crate::save::data_dir().join(FILE_NAME)))
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The stored profile if there is one this build can read, leaving the file alone either way.
    pub fn peek(&self) -> Option<Profile> {
        from_json(&std::fs::read_to_string(&self.path).ok()?).ok()
    }

    /// The stored profile, or a fresh one if there is none. A file this build can't read is
    /// set aside beside it (never deleted) and a fresh profile started.
    pub fn load(&self) -> Profile {
        let Ok(json) = std::fs::read_to_string(&self.path) else { return Profile::default() };
        from_json(&json).unwrap_or_else(|why| {
            let aside = self.path.with_extension("json.unreadable");
            eprintln!("Setting aside unreadable profile {} ({why}) as {}", self.path.display(), aside.display());
            let _ = std::fs::rename(&self.path, aside);
            Profile::default()
        })
    }

    /// Writes the profile, replacing the earlier one only once the new one is complete.
    pub fn write(&self, profile: &Profile) -> std::io::Result<()> {
        write_whole(&self.path, &to_json(profile))
    }
}

// ---------------------------------------------------------------- days

const SECS_PER_DAY: u64 = 86_400;

/// Today, as days since 1970-01-01 (UTC, so the daily descent is the same dungeon for
/// everyone on the same date).
pub fn today() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| (d.as_secs() / SECS_PER_DAY) as u32)
}

/// The seed of a day's descent.
pub fn daily_seed(day: u32) -> u64 {
    crate::rng::Rng::new(0xDA11_5EED_0000_0000 ^ u64::from(day)).next_u64()
}

/// A day as `2026-10-06`.
pub fn date_string(day: u32) -> String {
    // Civil-from-days (H. Hinnant's algorithm), valid for every date the clock can show.
    let z = i64::from(day) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}")
}

/// Seconds as `4:07` or `1:02:33`.
pub fn clock(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(deepest: i32, daily_on: Option<u32>) -> RunRecord {
        RunRecord {
            depth: deepest,
            deepest,
            died: true,
            daily: daily_on.is_some(),
            day: daily_on.unwrap_or(0),
            ..Default::default()
        }
    }

    #[test]
    fn days_are_written_as_dates() {
        assert_eq!(date_string(0), "1970-01-01");
        assert_eq!(date_string(19_358), "2023-01-01");
        assert_eq!(date_string(19_782), "2024-02-29", "leap days count");
        assert_eq!(date_string(20_731), "2026-10-05");
    }

    #[test]
    fn the_daily_seed_belongs_to_the_day() {
        assert_eq!(daily_seed(20_731), daily_seed(20_731));
        assert_ne!(daily_seed(20_731), daily_seed(20_732));
    }

    #[test]
    fn clocks_read_naturally() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(247.9), "4:07");
        assert_eq!(clock(3753.0), "1:02:33");
    }

    #[test]
    fn deaths_are_told_with_where_and_by_whom() {
        let slain = RunRecord { depth: 12, killer: Some("a rat".to_string()), died: true, ..Default::default() };
        assert_eq!(slain.cause(), "Slain by a rat on depth 12");
        let unknown = RunRecord { depth: 3, died: true, ..Default::default() };
        assert_eq!(unknown.cause(), "Perished on depth 3");
        let left = RunRecord { depth: 5, ..Default::default() };
        assert_eq!(left.cause(), "Abandoned on depth 5");
        let home = RunRecord { depth: 0, died: true, ..Default::default() };
        assert_eq!(home.cause(), "Perished in Hollowmere");
    }

    #[test]
    fn the_history_marks_daily_runs_the_bell_and_vows() {
        let r =
            RunRecord { daily: true, bell: true, vows: vec![Vow::DryFlask, Vow::WakingChain], ..Default::default() };
        assert_eq!(r.tags(), ["daily", "bell rung", "dry flask", "roused Warden"]);
        assert!(RunRecord::default().tags().is_empty());
        assert!(RunRecord { start: start::default_id(), ..Default::default() }.tags().is_empty());
        assert_eq!(RunRecord { start: start::ALL[1].id.to_string(), ..Default::default() }.tags(), ["Act II"]);
    }

    #[test]
    fn records_keep_the_best_depth_even_as_old_runs_fall_off() {
        let mut p = Profile::default();
        p.record_run(run(14, None));
        for _ in 0..MAX_HISTORY + 5 {
            p.record_run(run(2, None));
        }
        assert_eq!(p.history.len(), MAX_HISTORY);
        assert_eq!(p.best_depth, 14, "the record outlives the line that set it");
    }

    #[test]
    fn the_daily_best_looks_only_at_that_days_daily_runs() {
        let mut p = Profile::default();
        p.record_run(run(9, Some(100)));
        p.record_run(run(6, Some(100)));
        p.record_run(run(12, None));
        p.record_run(run(15, Some(101)));
        assert_eq!(p.daily_best(100), Some(9));
        assert_eq!(p.daily_best(102), None);
        assert_eq!(p.daily_runs(), 3);
    }

    #[test]
    fn the_bell_is_news_once() {
        let mut p = Profile::default();
        assert!(p.note_bell());
        assert!(!p.note_bell());
    }

    #[test]
    fn a_profile_survives_a_round_trip() {
        let mut p = Profile { vows: vec![Vow::WakingChain], ..Default::default() };
        p.note_bell();
        p.record_run(RunRecord { vows: vec![Vow::DryFlask], killer: Some("the Warden".into()), ..run(5, Some(7)) });
        let back = from_json(&to_json(&p)).expect("reads back");
        assert_eq!(back.history, p.history);
        assert_eq!((back.best_depth, back.bell_rung, &back.vows), (5, true, &p.vows));
    }

    /// Sections added later, and files written before them, must keep loading.
    #[test]
    fn missing_and_unknown_fields_are_tolerated() {
        let p = from_json("{}").expect("an empty profile is a fresh one");
        assert_eq!((p.version, p.best_depth, p.history.len()), (VERSION, 0, 0));
        let p = from_json(r#"{"best_depth": 4, "history": [{"depth": 4}], "someday": {"a": 1}}"#).expect("reads");
        assert_eq!((p.best_depth, p.history.len(), p.history[0].depth), (4, 1, 4));
    }

    #[test]
    fn what_hollowmere_was_given_is_kept_and_old_profiles_have_none() {
        use crate::restore::Restoration;
        let mut p = Profile::default();
        p.fund.give(Restoration::Winch, 40);
        p.fund.give(Restoration::Lanterns, Restoration::Lanterns.cost());
        let back = from_json(&to_json(&p)).expect("reads back");
        assert_eq!(back.fund, p.fund);
        assert!(back.fund.restored(Restoration::Lanterns) && !back.fund.restored(Restoration::Winch));
        assert_eq!(from_json(r#"{"best_depth": 2}"#).expect("reads").fund.restored_count(), 0);
    }

    #[test]
    fn hints_and_feats_are_part_of_the_profile() {
        use crate::notebook::{Feat, Hint};
        let mut p = Profile::default();
        p.notebook.notice(Hint::WindUp);
        p.notebook.earn(Feat::PlainCloth);
        let back = from_json(&to_json(&p)).expect("reads back");
        assert!(back.notebook.has(Feat::PlainCloth));
        assert_eq!(back.notebook.hints_seen(), 1);
        assert!(from_json(r#"{"best_depth": 2}"#).expect("an older profile loads").notebook.hints_seen() == 0);
    }

    #[test]
    fn a_newer_profile_is_not_read() {
        assert!(from_json(&format!(r#"{{"version": {}}}"#, VERSION + 1)).is_err());
        assert!(from_json("not json").is_err());
    }

    #[test]
    fn the_file_is_written_read_and_set_aside_when_unreadable() {
        let dir = std::env::temp_dir().join(format!("rusty-rogues-profile-{}", std::process::id()));
        let path = dir.join("profile.json");
        let file = ProfileFile::new(Some(path.to_string_lossy().into_owned()));
        assert_eq!(file.load().history.len(), 0, "no file yet");
        let mut p = Profile::default();
        p.record_run(run(3, None));
        file.write(&p).expect("writes");
        assert_eq!(file.load().best_depth, 3);
        std::fs::write(&path, "garbage").expect("overwrites");
        assert_eq!(file.load().history.len(), 0, "unreadable means fresh");
        assert!(path.with_extension("json.unreadable").exists(), "the bad file is kept, not deleted");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
