//! What Hollowmere knows of the lamplighter: the trip just made, and what a run's
//! worth of trips has made them known for.
//!
//! The rules decide everything here. Coming home, `Trip` is weighed into `Fact`s,
//! most telling first; whoever the lamplighter passes speaks to one of them, with a
//! line and a gesture dealt from `content::hearsay`. Nothing said changes a price,
//! a reward or a die roll: the dice for it are its own, so a run plays out the same
//! whether or not anyone speaks. Another source of words (a local model, say) would
//! stand in for `deal`, and change nothing else.

use crate::content::hearsay::{DECK, Line};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Something true of the last trip, or of the lamplighter by now. In order of how
/// telling it is: the town speaks of the first ones first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    WardenFell,
    /// Roused the Warden and left it standing.
    FledWarden,
    /// Came home with hardly any health left.
    NearDeath,
    /// Lit every brazier on some level.
    Lit,
    NewDepth,
    /// Fought, and was never struck.
    Unhurt,
    Slaughter,
    /// Drank a good many potions.
    Drinker,
    /// Fought hard with potions to hand, and drank none.
    Dry,
    KnownReckless,
    KnownLight,
    KnownBold,
    KnownCareful,
    Rich,
    /// Hardly went down at all.
    Timid,
}

pub const FACTS: [Fact; 15] = [
    Fact::WardenFell,
    Fact::FledWarden,
    Fact::NearDeath,
    Fact::Lit,
    Fact::NewDepth,
    Fact::Unhurt,
    Fact::Slaughter,
    Fact::Drinker,
    Fact::Dry,
    Fact::KnownReckless,
    Fact::KnownLight,
    Fact::KnownBold,
    Fact::KnownCareful,
    Fact::Rich,
    Fact::Timid,
];

impl Fact {
    /// What `--deeds` calls it, and a save.
    pub fn id(self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
    }

    pub fn from_id(id: &str) -> Option<Fact> {
        FACTS.into_iter().find(|f| f.id() == id)
    }
}

/// What a villager does as they speak. All of it is drawn, none of it moves them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gesture {
    Nod,
    /// Leans in towards the lamplighter.
    StepUp,
    StepBack,
    /// Delighted.
    Hop,
    Bow,
    /// Looks the other way.
    TurnAway,
}

/// A trip below, from leaving town to coming back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trip {
    /// The run's tallies as the trip began.
    pub since: Tally,
    /// Levels whose last brazier was lit on this trip.
    pub lit: u32,
    /// Left the boss roused and standing.
    pub fled: bool,
}

/// Running totals of the run, compared from one end of a trip to the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tally {
    pub time: f32,
    pub kills: i32,
    pub hits: u32,
    pub drunk: u32,
    pub deepest: i32,
    pub boss_fell: bool,
}

/// How things stand on coming home.
pub struct Return {
    pub now: Tally,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i32,
    pub potions: i32,
}

/// Kills on one trip worth remarking on.
const MANY_KILLS: i32 = 30;
/// Kills that make a trip a fight, for coming through it unhurt or dry.
const A_FIGHT: i32 = 8;
const MANY_POTIONS: u32 = 3;
const RICH: i32 = 250;
/// A new depth is news from here down.
const DEPTH_NEWS: i32 = 3;
/// Shorter than this many seconds, with hardly a blow struck, is no trip at all.
const SHORT_TRIP: f32 = 45.0;
/// Times a deed must be done, over and above its contrary, to be known for it.
const KNOWN: i32 = 2;
/// The most a mark counts for, so that old habits can be lived down.
const MARK_MAX: i32 = 4;

/// What the lamplighter is known for this run: each mark grows with its deeds and
/// is worn away by contrary ones.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub light: i32,
    pub bold: i32,
    pub careful: i32,
    pub reckless: i32,
}

impl Marks {
    /// Weighs a trip's facts into what the town makes of the lamplighter.
    fn weigh(&mut self, facts: &[Fact]) {
        let did = |f: Fact| facts.contains(&f);
        let nudge = |mark: &mut i32, by: i32| *mark = (*mark + by).clamp(0, MARK_MAX);
        if did(Fact::Lit) {
            nudge(&mut self.light, 1);
        }
        if did(Fact::NewDepth) {
            nudge(&mut self.bold, 1);
        }
        if did(Fact::Timid) {
            nudge(&mut self.bold, -1);
        }
        if did(Fact::Unhurt) || did(Fact::Dry) {
            nudge(&mut self.careful, 1);
            nudge(&mut self.reckless, -1);
        }
        if did(Fact::NearDeath) {
            nudge(&mut self.reckless, 1);
            nudge(&mut self.careful, -1);
        }
    }

    fn known(&self) -> impl Iterator<Item = Fact> {
        [
            (self.reckless, Fact::KnownReckless),
            (self.light, Fact::KnownLight),
            (self.bold, Fact::KnownBold),
            (self.careful, Fact::KnownCareful),
        ]
        .into_iter()
        .filter(|&(n, _)| n >= KNOWN)
        .map(|(_, f)| f)
    }
}

/// What happened on `trip`, seen from the other end of it.
fn weigh(trip: &Trip, home: &Return) -> Vec<Fact> {
    let (was, now) = (&trip.since, &home.now);
    let (kills, hits, drunk) = (now.kills - was.kills, now.hits - was.hits, now.drunk - was.drunk);
    let fell = now.boss_fell && !was.boss_fell;
    let deeper = now.deepest > was.deepest;
    let fought = kills >= A_FIGHT;
    let near_death = home.hp * 5 <= home.max_hp;
    [
        (fell, Fact::WardenFell),
        (trip.fled && !now.boss_fell, Fact::FledWarden),
        (near_death, Fact::NearDeath),
        (trip.lit > 0, Fact::Lit),
        (deeper && now.deepest >= DEPTH_NEWS, Fact::NewDepth),
        (fought && hits == 0, Fact::Unhurt),
        (kills >= MANY_KILLS, Fact::Slaughter),
        (drunk >= MANY_POTIONS, Fact::Drinker),
        (fought && hits > 0 && drunk == 0 && home.potions > 0 && !near_death, Fact::Dry),
        (home.gold >= RICH, Fact::Rich),
        (!deeper && kills < 3 && now.time - was.time < SHORT_TRIP, Fact::Timid),
    ]
    .into_iter()
    .filter_map(|(is, fact)| is.then_some(fact))
    .collect()
}

/// The town's side of it: what there is to talk about, and what has been said.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hearsay {
    pub trip: Trip,
    pub marks: Marks,
    /// What is true this visit, most telling first.
    facts: Vec<Fact>,
    /// The last trip's numbers, for the lines that quote them.
    kills: i32,
    drunk: u32,
    deepest: i32,
    /// Facts someone has already spoken to this visit; the others look for something else first.
    aired: Vec<Fact>,
    /// Villagers (ids) who have had their say this visit.
    spoken: Vec<String>,
    /// Lines used this run, as written, so that none is heard twice.
    used: Vec<String>,
    /// Lines called out this visit, as against told in conversation.
    pub called: u32,
}

impl Hearsay {
    /// Leaving town.
    pub fn set_out(&mut self, now: Tally) {
        self.trip = Trip { since: now, ..Trip::default() };
        self.clear();
    }

    /// Coming home: weighs the trip, and lets the town start talking.
    pub fn come_home(&mut self, home: &Return) {
        let facts = weigh(&self.trip, home);
        self.marks.weigh(&facts);
        self.kills = home.now.kills - self.trip.since.kills;
        self.drunk = home.now.drunk - self.trip.since.drunk;
        self.deepest = home.now.deepest;
        self.clear();
        self.facts = facts;
        self.facts.extend(self.marks.known());
        self.facts.sort();
    }

    /// Sets the town talking about `facts`, with numbers to match. For the `--deeds` dev flag.
    pub fn stage(&mut self, facts: Vec<Fact>, deepest: i32) {
        self.clear();
        (self.facts, self.kills, self.drunk, self.deepest) = (facts, 34, 3, deepest.max(DEPTH_NEWS));
        self.facts.sort();
    }

    fn clear(&mut self) {
        self.facts.clear();
        self.aired.clear();
        self.spoken.clear();
        self.called = 0;
    }

    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    /// Whether `who` still has something to say this visit.
    pub fn has_word(&self, who: &str) -> bool {
        self.pick(who).is_some()
    }

    fn unused(&self, who: &str, fact: Fact) -> Vec<&'static Line> {
        let lines = DECK.iter().find(|(id, _)| *id == who).map_or(&[][..], |(_, l)| l);
        lines.iter().filter(|l| l.fact == fact && !self.used.iter().any(|u| u == l.text)).collect()
    }

    /// The fact `who` would speak to: the most telling one nobody has raised, else the
    /// most telling one they have a line left for.
    fn pick(&self, who: &str) -> Option<Fact> {
        if self.spoken.iter().any(|s| s == who) {
            return None;
        }
        let fresh = self.facts.iter().filter(|f| !self.aired.contains(f));
        fresh.chain(&self.facts).copied().find(|&f| !self.unused(who, f).is_empty())
    }

    /// Deals `who` their line for this visit, if they have one, filled in and with its gesture.
    pub fn deal(&mut self, who: &str, rng: &mut Rng) -> Option<(String, Gesture)> {
        let fact = self.pick(who)?;
        let lines = self.unused(who, fact);
        let line = lines[rng.range(0, lines.len() as i32) as usize];
        self.aired.push(fact);
        self.spoken.push(who.to_owned());
        self.used.push(line.text.to_owned());
        let text = line
            .text
            .replace("{deepest}", &self.deepest.to_string())
            .replace("{kills}", &self.kills.to_string())
            .replace("{potions}", &self.drunk.to_string());
        Some((text, line.gesture))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::hearsay::MAX_LINE;
    use crate::townsfolk;

    fn home(now: Tally) -> Return {
        Return { now, hp: 30, max_hp: 30, gold: 0, potions: 0 }
    }

    #[test]
    fn everyone_has_something_to_say_and_every_line_keeps_to_the_rules() {
        let ids: Vec<&str> = townsfolk::ALL.iter().map(|p| p.id).collect();
        assert_eq!(DECK.map(|(id, _)| id).to_vec(), ids, "the deck is in the townsfolk's order");
        let mut seen: Vec<&str> = Vec::new();
        for (who, lines) in &DECK {
            for f in FACTS.into_iter().filter(|f| !f.id().starts_with("known")) {
                assert!(lines.iter().any(|l| l.fact == f), "{who} has nothing to say about {f:?}");
            }
            for l in *lines {
                assert!(l.text.chars().count() <= MAX_LINE, "too long: {}", l.text);
                assert!(!seen.contains(&l.text), "twice: {}", l.text);
                seen.push(l.text);
                let bare = l.text.replace("{deepest}", "").replace("{kills}", "").replace("{potions}", "");
                assert!(!bare.contains(['{', '}', '\u{2014}']), "stray marks: {}", l.text);
                assert!(l.text.is_ascii(), "the game's font may lack a letter of: {}", l.text);
                // A number may only be quoted by a line about the thing it counts.
                for (mark, fact) in
                    [("{deepest}", Fact::NewDepth), ("{kills}", Fact::Slaughter), ("{potions}", Fact::Drinker)]
                {
                    assert!(!l.text.contains(mark) || l.fact == fact, "{mark} out of place: {}", l.text);
                }
            }
        }
        for f in FACTS {
            assert!(DECK.iter().any(|(_, ls)| ls.iter().any(|l| l.fact == f)), "nobody speaks of {f:?}");
        }
    }

    #[test]
    fn facts_have_ids_that_read_back() {
        for f in FACTS {
            assert_eq!(Fact::from_id(&f.id()), Some(f));
        }
        assert_eq!(Fact::from_id("wings"), None);
    }

    #[test]
    fn a_trip_is_weighed_by_what_changed_on_it() {
        let since = Tally { time: 100.0, kills: 50, hits: 9, drunk: 6, deepest: 4, boss_fell: false };
        let trip = Trip { since, lit: 0, fled: false };
        // Nothing of an earlier trip counts towards this one.
        let quiet = Tally { time: 110.0, ..since };
        assert_eq!(weigh(&trip, &home(quiet)), [Fact::Timid]);
        let clean = Tally { time: 300.0, kills: 60, deepest: 5, ..since };
        assert_eq!(weigh(&trip, &home(clean)), [Fact::NewDepth, Fact::Unhurt]);
        let grim = Tally { time: 300.0, kills: 85, hits: 20, drunk: 9, boss_fell: false, ..since };
        let back = Return { hp: 5, ..home(grim) };
        let fled = Trip { fled: true, ..trip.clone() };
        assert_eq!(weigh(&fled, &back), [Fact::FledWarden, Fact::NearDeath, Fact::Slaughter, Fact::Drinker]);
        let won = Tally { boss_fell: true, time: 300.0, kills: 51, hits: 10, ..since };
        assert_eq!(weigh(&fled, &home(won)), [Fact::WardenFell], "beaten in the end is not fled from");
        let dry = Tally { time: 300.0, kills: 60, hits: 10, ..since };
        assert_eq!(weigh(&trip, &Return { potions: 2, ..home(dry) }), [Fact::Dry]);
        assert_eq!(weigh(&trip, &home(dry)), [], "with none to drink there's no restraint in it");
    }

    #[test]
    fn a_name_is_earned_by_repetition_and_lived_down() {
        let mut m = Marks::default();
        m.weigh(&[Fact::NearDeath]);
        assert_eq!(m.known().count(), 0, "once is an accident");
        m.weigh(&[Fact::NearDeath]);
        assert_eq!(m.known().collect::<Vec<_>>(), [Fact::KnownReckless]);
        m.weigh(&[Fact::Unhurt]);
        assert_eq!(m.known().count(), 0, "a clean trip mends it");
    }

    #[test]
    fn villagers_speak_once_a_visit_and_spread_out_over_the_news() {
        let mut h = Hearsay::default();
        h.stage(vec![Fact::NewDepth, Fact::NearDeath], 7);
        let mut rng = Rng::new(1);
        let (first, _) = h.deal("mara", &mut rng).unwrap();
        assert!(!first.contains("epth 7"), "the brush with death comes first: {first}");
        let (second, _) = h.deal("hask", &mut rng).unwrap();
        assert!(second.contains("epth 7"), "Hask finds something nobody has raised: {second}");
        assert!(h.deal("mara", &mut rng).is_none(), "once a visit");
        assert!(h.deal("pell", &mut rng).is_some(), "with all of it raised, Pell still has a view");
        // Two visits of the same news use up both of Mara's lines on it, then she is out.
        let mut heard = vec![first];
        for _ in 0..4 {
            h.stage(vec![Fact::NearDeath], 7);
            heard.extend(h.deal("mara", &mut rng).map(|(t, _)| t));
        }
        assert_eq!(heard.len(), 2, "no line is heard twice in a run: {heard:?}");
    }
}
