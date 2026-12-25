//! The night's plan: which encounters each floor of a run holds, decided before the floor is laid out.
//!
//! A `Beat` is one encounter: a `Scheme` (what the creatures are up to) and its cast. A floor's beats come from the
//! run's `Night`, one of:
//!
//! - dealt by the dice (the usual case): a night from `content::nights`, drawn from the run's seed, leans the draw;
//! - written: a `Script` naming the beats floor by floor, made by a person or a language model and read from a file.
//!   `Script::parse` checks it against the game's own tables, so whatever wrote it can only ask for what the game
//!   can stage. Floors it leaves out are dealt by the dice.
//!
//! The plan is a pure function of the run's seed (or the script) and the depth. It never looks at how the player is
//! doing, so a daily descent is the same for everyone and a run can be replayed. How a beat plays out once the
//! lamplighter walks in is not planned at all: that is left to the creatures' rules in `packs.rs`.
//!
//! Headless like `game.rs`.

use crate::content::monsters::Kind;
use crate::content::nights::{NIGHTS, NightDef};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Keeps the plan's dice apart from everything else rolled from the run's seed.
const SALT: u64 = 0x4E16_4817;
/// Most encounters a floor may hold.
pub const MOST_BEATS: usize = 3;
/// Deepest floor a script may write.
const DEEPEST: i32 = 99;

/// What the creatures of an encounter are up to. How each plays out is in `packs.rs`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scheme {
    /// Two packs of different kinds fight each other as the lamplighter comes near.
    Quarrel,
    /// A lookout calls to a second pack elsewhere on the floor, unless it is struck first.
    Horn,
    /// Once a pack is bloodied, one of them breaks off to fetch whoever is nearest.
    Errand,
    /// A pack asleep around a hoard: noise or a close step wakes it.
    Sleepers,
}

impl Scheme {
    pub const ALL: [Scheme; 4] = [Scheme::Quarrel, Scheme::Horn, Scheme::Errand, Scheme::Sleepers];

    /// How many kinds of creature it takes, and what each is there for, in the order a cast lists them.
    pub fn parts(self) -> &'static [&'static str] {
        match self {
            Scheme::Quarrel => &["one side", "the other side"],
            Scheme::Horn => &["the lookout's pack", "the pack that answers"],
            Scheme::Errand => &["the pack"],
            Scheme::Sleepers => &["the pack"],
        }
    }

    /// The name it goes by in a script and on the command line.
    pub fn id(self) -> &'static str {
        match self {
            Scheme::Quarrel => "quarrel",
            Scheme::Horn => "horn",
            Scheme::Errand => "errand",
            Scheme::Sleepers => "sleepers",
        }
    }

    pub fn from_id(id: &str) -> Option<Scheme> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// One encounter: a scheme and the kinds that play its parts, in `Scheme::parts` order.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    pub scheme: Scheme,
    pub cast: Vec<Kind>,
}

impl Beat {
    /// Why this can't be staged at `depth`, if it can't.
    fn fault(&self, depth: i32) -> Option<String> {
        let parts = self.scheme.parts();
        if self.cast.len() != parts.len() {
            return Some(format!("{} takes {} kinds: {}", self.scheme.id(), parts.len(), parts.join(", ")));
        }
        if self.scheme == Scheme::Quarrel && self.cast[0] == self.cast[1] {
            return Some("a quarrel needs two different kinds".to_owned());
        }
        let here: Vec<Kind> = Kind::spawnable(depth).collect();
        let stray = self.cast.iter().find(|k| !here.contains(k))?;
        let names: Vec<&str> = here.iter().map(|k| k.id()).collect();
        Some(format!("no {} roams depth {depth}; there are: {}", stray.id(), names.join(", ")))
    }
}

/// A night written out by hand or by a language model, floor by floor. As JSON:
/// `{"name": "...", "omen": "...", "floors": {"1": [{"scheme": "quarrel", "cast": ["rat", "slime"]}]}}`
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub name: String,
    /// Told as the lamplighter first goes below.
    pub omen: String,
    pub floors: BTreeMap<i32, Vec<Beat>>,
}

/// Longest omen the message log shows on one line.
const OMEN_LENGTH: usize = 70;

impl Script {
    /// Reads a script and checks that the game can stage all of it. The message says what to mend.
    pub fn parse(json: &str) -> Result<Script, String> {
        let script: Script = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if script.omen.chars().count() > OMEN_LENGTH || script.omen.contains('\n') {
            return Err(format!("the omen must be one line of at most {OMEN_LENGTH} characters"));
        }
        for (&depth, beats) in &script.floors {
            if !(1..=DEEPEST).contains(&depth) {
                return Err(format!("floor {depth}: floors run from 1 to {DEEPEST}"));
            }
            if beats.len() > MOST_BEATS {
                return Err(format!("floor {depth}: at most {MOST_BEATS} encounters fit"));
            }
            if let Some(fault) = beats.iter().find_map(|b| b.fault(depth)) {
                return Err(format!("floor {depth}: {fault}"));
            }
        }
        Ok(script)
    }
}

/// Where a run's encounters come from.
#[derive(Clone, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Night {
    /// A night drawn from the seed.
    #[default]
    Dealt,
    /// The night in `NIGHTS` with this id, its encounters still dealt from the seed.
    Named(String),
    Written(Script),
}

impl Night {
    /// The night `name` names, by id.
    pub fn named(name: &str) -> Result<Night, String> {
        match NIGHTS.iter().find(|n| n.id == name) {
            Some(n) => Ok(Night::Named(n.id.to_owned())),
            None => {
                let ids: Vec<&str> = NIGHTS.iter().map(|n| n.id).collect();
                Err(format!("No night {name:?}; the nights are: {}", ids.join(", ")))
            }
        }
    }

    /// The row of `NIGHTS` that leans the dice on a run with this seed.
    fn def(&self, seed: u64) -> &'static NightDef {
        let drawn = || &NIGHTS[Rng::new(seed ^ SALT).range(0, NIGHTS.len() as i32) as usize];
        match self {
            Night::Named(id) => NIGHTS.iter().find(|n| n.id == id).unwrap_or_else(drawn),
            _ => drawn(),
        }
    }

    pub fn name(&self, seed: u64) -> &str {
        match self {
            Night::Written(script) => &script.name,
            _ => self.def(seed).name,
        }
    }

    pub fn omen(&self, seed: u64) -> &str {
        match self {
            Night::Written(script) => &script.omen,
            _ => self.def(seed).omen,
        }
    }

    /// The encounters on the floor at `depth`. Works down from the first floor each time, so that a floor's beats
    /// can avoid what the run has already seen without anything having to be remembered.
    pub fn beats(&self, seed: u64, depth: i32) -> Vec<Beat> {
        let def = self.def(seed);
        let mut seen: Vec<Beat> = Vec::new();
        let mut here = Vec::new();
        for floor in 1..=depth {
            here = match self {
                Night::Written(script) if script.floors.contains_key(&floor) => script.floors[&floor].clone(),
                _ => deal(def, seed, floor, &seen),
            };
            seen.extend(here.iter().cloned());
        }
        here
    }
}

/// How many encounters the dice give a floor. The rest of its creatures roam as ever.
fn beats_at(depth: i32) -> usize {
    match depth {
        ..=1 => 1,
        2..=5 => 2,
        _ => MOST_BEATS,
    }
}

/// Deals a floor's encounters, each a different scheme where the night allows it, and none that the run has `seen`
/// while there is a cast it hasn't.
fn deal(night: &NightDef, seed: u64, depth: i32, seen: &[Beat]) -> Vec<Beat> {
    let mut rng = Rng::new(seed ^ SALT ^ (depth as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let lean = night.turns.iter().rev().find(|t| depth >= t.from).map_or(&[][..], |t| t.lean);
    let mut left: Vec<(Scheme, i32)> = lean.to_vec();
    let mut beats = Vec::new();
    for _ in 0..beats_at(depth) {
        let Some(scheme) = draw(&mut rng, &left) else { break };
        left.retain(|&(s, _)| s != scheme);
        // The cast least met so far this run, a scarcer creature as scarce here as anywhere.
        let casts = casts(scheme, depth);
        let met = |cast: &Vec<Kind>| seen.iter().filter(|b| b.scheme == scheme && b.cast == *cast).count();
        let least = casts.iter().map(|(c, _)| met(c)).min().unwrap_or(0);
        let fresh: Vec<(Vec<Kind>, i32)> = casts.into_iter().filter(|(c, _)| met(c) == least).collect();
        if let Some(cast) = draw(&mut rng, &fresh) {
            beats.push(Beat { scheme, cast });
        }
    }
    beats
}

/// Every cast that can play `scheme` at `depth`, weighted by how common its creatures are.
fn casts(scheme: Scheme, depth: i32) -> Vec<(Vec<Kind>, i32)> {
    let weight = |k: Kind| k.stats().spawn.map_or(0, |s| s.weight);
    let mut casts: Vec<(Vec<Kind>, i32)> = vec![(Vec::new(), 1)];
    for _ in scheme.parts() {
        casts = casts
            .into_iter()
            .flat_map(|(cast, w)| {
                Kind::spawnable(depth).map(move |k| ([cast.as_slice(), &[k]].concat(), w * weight(k)))
            })
            .collect();
    }
    // Which side of a quarrel is named first makes no odds, so each pair counts once.
    let order = |k: Kind| Kind::all().position(|o| o == k);
    casts.retain(|(c, _)| scheme != Scheme::Quarrel || order(c[0]) < order(c[1]));
    casts
}

/// One of `from`, by weight.
fn draw<T: Clone>(rng: &mut Rng, from: &[(T, i32)]) -> Option<T> {
    let mut roll = rng.range(0, from.iter().map(|(_, w)| w).sum());
    from.iter()
        .find(|(_, w)| {
            roll -= w;
            roll < 0
        })
        .map(|(t, _)| t.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// The encounters of floors 1 to `to`.
    fn run(night: &Night, seed: u64, to: i32) -> Vec<Vec<Beat>> {
        (1..=to).map(|d| night.beats(seed, d)).collect()
    }

    #[test]
    fn nights_are_well_formed() {
        let ids: HashSet<&str> = NIGHTS.iter().map(|n| n.id).collect();
        assert_eq!(ids.len(), NIGHTS.len());
        for n in NIGHTS {
            assert!(!n.name.is_empty() && n.omen.chars().count() <= OMEN_LENGTH, "{}", n.id);
            assert_eq!(n.turns[0].from, 1, "{} must say how it begins", n.id);
            assert!(n.turns.windows(2).all(|w| w[0].from < w[1].from), "{}", n.id);
            for t in n.turns {
                assert!(t.lean.len() >= 2 && t.lean.iter().all(|&(_, w)| w > 0), "{}", n.id);
            }
            assert!(Night::named(n.id).is_ok());
        }
        assert!(Night::named("nonsuch").is_err());
    }

    #[test]
    fn scheme_names_match_what_a_script_uses() {
        for s in Scheme::ALL {
            assert_eq!(serde_json::to_string(&s).unwrap(), format!("{:?}", s.id()));
            assert_eq!(Scheme::from_id(s.id()), Some(s));
        }
    }

    #[test]
    fn every_dealt_encounter_can_be_staged() {
        for seed in 0..200 {
            for (n, beats) in run(&Night::Dealt, seed, 14).iter().enumerate() {
                let depth = n as i32 + 1;
                assert!(!beats.is_empty() && beats.len() <= MOST_BEATS);
                for b in beats {
                    assert_eq!(b.fault(depth), None, "seed {seed} depth {depth}: {b:?}");
                }
                let schemes: HashSet<&str> = beats.iter().map(|b| b.scheme.id()).collect();
                assert_eq!(schemes.len(), beats.len(), "a floor never holds the same scheme twice");
            }
        }
    }

    #[test]
    fn the_same_seed_deals_the_same_night() {
        assert_eq!(run(&Night::Dealt, 77, 12), run(&Night::Dealt, 77, 12));
    }

    /// The point of the thing: two runs should hardly ever hold the same encounters in the same order, and one run
    /// shouldn't repeat itself while it has something new to show.
    #[test]
    fn runs_differ_and_do_not_repeat_themselves() {
        const RUNS: u64 = 400;
        let runs: Vec<Vec<Vec<Beat>>> = (0..RUNS).map(|s| run(&Night::Dealt, s, 5)).collect();
        let distinct: HashSet<String> = runs.iter().map(|r| format!("{r:?}")).collect();
        let openings: HashSet<String> = runs.iter().map(|r| format!("{:?}", &r[..2])).collect();
        println!("{} of {RUNS} runs to depth 5 are distinct, {} first two floors", distinct.len(), openings.len());
        assert!(distinct.len() as u64 >= RUNS * 98 / 100);
        let names: HashSet<&str> = (0..RUNS).map(|s| Night::Dealt.name(s)).collect();
        assert_eq!(names.len(), NIGHTS.len(), "every night turns up");
        for (seed, r) in runs.iter().enumerate() {
            let beats: Vec<&Beat> = r.iter().flatten().collect();
            let repeats = beats.iter().enumerate().filter(|(i, b)| beats[..*i].contains(b)).count();
            assert!(repeats <= 1, "seed {seed} repeats itself {repeats} times by depth 5: {beats:?}");
        }
    }

    #[test]
    fn a_night_leans_the_way_it_says() {
        let still = Night::named("still").unwrap();
        let first: Vec<Scheme> = (0..300).map(|s| still.beats(s, 1)[0].scheme).collect();
        let asleep = first.iter().filter(|&&s| s == Scheme::Sleepers).count();
        assert!(asleep > 150, "only {asleep} of 300 still nights open on sleepers");
        // A night that turns holds none of what it has put behind it.
        let calm = Night::named("false-calm").unwrap();
        assert!((0..100).flat_map(|s| calm.beats(s, 5)).all(|b| b.scheme != Scheme::Sleepers));
    }

    const WRITTEN: &str = include_str!("../resources/nights/rat-war.json");

    #[test]
    fn a_written_night_is_staged_as_written_and_dealt_where_it_is_silent() {
        let night = Night::Written(Script::parse(WRITTEN).unwrap());
        assert_eq!(night.name(5), "The Rat War");
        assert_eq!(night.beats(5, 1), vec![Beat { scheme: Scheme::Quarrel, cast: vec![Kind::Rat, Kind::Slime] }]);
        assert_eq!(night.beats(5, 3).len(), 2);
        assert!(!night.beats(5, 2).is_empty(), "a floor it leaves out is dealt");
        let saved = serde_json::to_string(&night).unwrap();
        assert_eq!(serde_json::from_str::<Night>(&saved).unwrap(), night);
    }

    #[test]
    fn a_written_night_the_game_cannot_stage_is_refused_with_a_reason() {
        let floor = |depth: &str, beats: &str| {
            Script::parse(&format!(r#"{{"name": "x", "omen": "y", "floors": {{"{depth}": [{beats}]}}}}"#))
        };
        let rat = r#"{"scheme": "sleepers", "cast": ["rat"]}"#;
        assert!(floor("1", rat).is_ok());
        let refused = [
            ("1", r#"{"scheme": "sleepers", "cast": ["cragback"]}"#.to_owned(), "no cragback roams depth 1"),
            ("5", r#"{"scheme": "sleepers", "cast": ["warden"]}"#.to_owned(), "no warden roams"),
            ("5", r#"{"scheme": "sleepers", "cast": ["dragon"]}"#.to_owned(), "unknown Kind"),
            ("5", r#"{"scheme": "dance", "cast": ["rat"]}"#.to_owned(), "unknown variant"),
            ("5", r#"{"scheme": "quarrel", "cast": ["rat"]}"#.to_owned(), "takes 2 kinds"),
            ("5", r#"{"scheme": "quarrel", "cast": ["rat", "rat"]}"#.to_owned(), "two different kinds"),
            ("0", rat.to_owned(), "floors run from 1"),
            ("5", [rat; 4].join(","), "at most 3"),
        ];
        for (depth, beats, why) in refused {
            let e = floor(depth, &beats).expect_err(why);
            assert!(e.contains(why), "{e:?} should say {why:?}");
        }
    }
}
