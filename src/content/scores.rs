//! The soundtrack, as data: which music each kind of place has. The music itself is written in
//! `tools/compose/pieces.py` and recorded by `tools/compose/compose.py` into `assets/music/`, with
//! `music.json` listing what was made. All of it is original to this game.
//!
//! A `Set` is a piece in a few sections, each of which may follow any other. A section comes as stems recorded
//! apart, so the `conductor.rs` can bring one in or leave it out without the music stopping.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One layer of a section.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stem {
    /// The piece itself. Always sounding.
    Core,
    /// A line over it, not always there.
    Voice,
    /// Something is near.
    Tread,
    /// The note the tune is missing, once Hollowmere's bell can ring it.
    Bell,
    /// The weight of a fight.
    Brass,
}

impl Stem {
    fn file(self) -> &'static str {
        match self {
            Stem::Core => "core",
            Stem::Voice => "voice",
            Stem::Tread => "tread",
            Stem::Bell => "bell",
            Stem::Brass => "brass",
        }
    }
}

#[derive(Deserialize, Debug)]
pub struct Section {
    name: String,
    /// Seconds until the next section may start. The recording rings on a little after.
    pub seconds: f32,
    pub bars: u32,
    pub stems: Vec<Stem>,
}

/// A handle to a set, by its name in `music.json`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Set(&'static str);

/// The Warden's music, wherever it is met.
pub const BOSS: Set = Set("fight_warden");
pub const DEATH: Set = Set("death");
/// One beat of the lamplighter's heart.
pub const HEART: Set = Set("heart");

type Listing = HashMap<String, Vec<Section>>;

fn listing() -> &'static Listing {
    static LISTING: OnceLock<Listing> = OnceLock::new();
    LISTING.get_or_init(|| serde_json::from_str(include_str!("../../assets/music/music.json")).expect("music.json"))
}

impl Set {
    pub fn sections(self) -> &'static [Section] {
        &listing()[self.0]
    }

    pub fn path(self, section: usize, stem: Stem) -> String {
        format!("assets/music/{}_{}_{}.ogg", self.0, self.sections()[section].name, stem.file())
    }
}

pub struct ScoreDef {
    /// Stable name, for listening tools.
    pub id: &'static str,
    pub calm: Set,
    /// A fight's music and the breath out after it, in the calm music's key. `None` where nobody fights.
    pub fight: Option<(Set, Set)>,
    /// Seconds of quiet, at least and at most, once the piece has been played through. Silence is part of the place.
    pub rest: (f32, f32),
}

const STONE: Option<(Set, Set)> = Some((Set("fight_stone"), Set("after_stone")));
const DEEP: Option<(Set, Set)> = Some((Set("fight_deep"), Set("after_deep")));

#[rustfmt::skip]
const SCORES: &[ScoreDef] = &[
    ScoreDef { id: "town", calm: Set("town"), fight: None, rest: (8.0, 18.0) },
    ScoreDef { id: "cellars", calm: Set("cellars"), fight: STONE, rest: (10.0, 20.0) },
    ScoreDef { id: "halls", calm: Set("halls"), fight: STONE, rest: (12.0, 25.0) },
    ScoreDef { id: "bones", calm: Set("bones"), fight: STONE, rest: (12.0, 25.0) },
    ScoreDef { id: "caves", calm: Set("caves"), fight: DEEP, rest: (12.0, 25.0) },
    ScoreDef { id: "deep_water", calm: Set("deep_water"), fight: DEEP, rest: (14.0, 28.0) },
    ScoreDef { id: "hollows", calm: Set("hollows"), fight: DEEP, rest: (15.0, 30.0) },
];

/// A handle to a score.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Score(u8);

#[allow(non_upper_case_globals)]
impl Score {
    pub const Town: Score = Score(0);
    pub const Cellars: Score = Score(1);
    pub const Halls: Score = Score(2);
    pub const Bones: Score = Score(3);
    pub const Caves: Score = Score(4);
    pub const DeepWater: Score = Score(5);
    pub const Hollows: Score = Score(6);

    pub fn def(self) -> &'static ScoreDef {
        &SCORES[self.0 as usize]
    }

    #[cfg(test)]
    pub fn all() -> impl Iterator<Item = Score> {
        (0..SCORES.len() as u8).map(Score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_its_music_and_every_file_is_there() {
        let mut used = vec![BOSS, DEATH, HEART];
        for score in Score::all() {
            let def = score.def();
            assert!(def.calm.sections().len() >= 3, "{} soon repeats itself", def.id);
            assert!(def.rest.0 <= def.rest.1);
            used.push(def.calm);
            used.extend(def.fight.into_iter().flat_map(|(a, b)| [a, b]));
        }
        for set in &used {
            for (i, s) in set.sections().iter().enumerate() {
                assert_eq!(s.stems[0], Stem::Core, "{set:?} {}", s.name);
                assert!(s.seconds > 0.5 && s.bars > 0);
                for &stem in &s.stems {
                    let path = set.path(i, stem);
                    assert!(std::path::Path::new(&path).exists(), "{path} is missing: run tools/compose/compose.py");
                }
            }
        }
        for name in listing().keys() {
            assert!(used.iter().any(|s| s.0 == name), "nothing plays {name}");
        }
    }

    #[test]
    fn the_files_are_credited() {
        let credits = std::fs::read_to_string("assets/music/CREDITS.md").unwrap();
        for name in listing().keys() {
            assert!(credits.contains(&format!("`{name}_")), "{name} is not in assets/music/CREDITS.md");
        }
    }
}
