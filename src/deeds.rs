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
use std::collections::BTreeMap;

/// Something true of the last trip, or of the lamplighter by now. In order of how
/// telling it is: the town speaks of the first ones first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    /// The great bell has just been rung.
    BellRung,
    WardenFell,
    /// Roused the Warden and left it standing.
    FledWarden,
    /// Came home with hardly any health left.
    NearDeath,
    /// The last of the gold was given for one of the town's restorations.
    Mended,
    /// Bought a weapon or armour.
    Armed,
    /// Found a curio, and still carries it.
    Found,
    /// Lit every brazier on some level.
    Lit,
    NewDepth,
    /// Walked into an ambush and out again.
    Ambushed,
    /// Caught by an eel's shock.
    Shocked,
    /// Came home at half health or less, but not near death.
    Hurt,
    /// Fought, and was never struck.
    Unhurt,
    Slaughter,
    /// Killed a good many of one kind of creature.
    Slew,
    /// Drank a good many potions.
    Drinker,
    /// Fought hard with potions to hand, and drank none.
    Dry,
    KnownReckless,
    KnownLight,
    KnownBold,
    KnownCareful,
    Rich,
    /// Came home without a coin.
    Penniless,
    /// Hardly went down at all.
    Timid,
    /// Was never struck, fight or no fight. An aside.
    Untouched,
    /// Had potions and drank none, however it went. An aside.
    Undrunk,
}

pub const FACTS: [Fact; 26] = [
    Fact::BellRung,
    Fact::WardenFell,
    Fact::FledWarden,
    Fact::NearDeath,
    Fact::Mended,
    Fact::Armed,
    Fact::Found,
    Fact::Lit,
    Fact::NewDepth,
    Fact::Ambushed,
    Fact::Shocked,
    Fact::Hurt,
    Fact::Unhurt,
    Fact::Slaughter,
    Fact::Slew,
    Fact::Drinker,
    Fact::Dry,
    Fact::KnownReckless,
    Fact::KnownLight,
    Fact::KnownBold,
    Fact::KnownCareful,
    Fact::Rich,
    Fact::Penniless,
    Fact::Timid,
    Fact::Untouched,
    Fact::Undrunk,
];

impl Fact {
    /// What `--deeds` calls it, and a save.
    pub fn id(self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
    }

    pub fn from_id(id: &str) -> Option<Fact> {
        FACTS.into_iter().find(|f| f.id() == id)
    }

    /// Too slight to be news alone: it only ever colours a line about something else.
    pub fn is_aside(self) -> bool {
        matches!(self, Fact::Untouched | Fact::Undrunk)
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
    /// Brought an ambush down on themselves.
    pub ambushed: bool,
    /// Caught by an eel's shock.
    pub shocked: bool,
    /// The last curio found, by `CurioId::key`.
    pub found: Option<String>,
    /// Creatures killed, by `Kind::id`.
    pub slain: BTreeMap<String, i32>,
}

impl Trip {
    pub fn slay(&mut self, kind: &str) {
        *self.slain.entry(kind.to_owned()).or_insert(0) += 1;
    }

    /// The kind most killed, if it was a good many.
    fn quarry(&self) -> Option<(&String, i32)> {
        self.slain.iter().map(|(k, &n)| (k, n)).filter(|&(_, n)| n >= MANY_OF_A_KIND).max_by_key(|&(_, n)| n)
    }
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
/// Kills of one kind of creature worth remarking on.
const MANY_OF_A_KIND: i32 = 6;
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
    let hurt = hits > 0 && !near_death && home.hp * 2 <= home.max_hp;
    [
        (fell, Fact::WardenFell),
        (trip.fled && !now.boss_fell, Fact::FledWarden),
        (near_death, Fact::NearDeath),
        (trip.found.is_some(), Fact::Found),
        (trip.lit > 0, Fact::Lit),
        (deeper && now.deepest >= DEPTH_NEWS, Fact::NewDepth),
        (trip.ambushed, Fact::Ambushed),
        (trip.shocked, Fact::Shocked),
        (hurt, Fact::Hurt),
        (fought && hits == 0, Fact::Unhurt),
        (kills >= MANY_KILLS, Fact::Slaughter),
        (trip.quarry().is_some(), Fact::Slew),
        (drunk >= MANY_POTIONS, Fact::Drinker),
        (fought && hits > 0 && drunk == 0 && home.potions > 0 && !near_death, Fact::Dry),
        (home.gold >= RICH, Fact::Rich),
        (home.gold <= 0, Fact::Penniless),
        (!deeper && kills < 3 && now.time - was.time < SHORT_TRIP, Fact::Timid),
    ]
    .into_iter()
    .filter_map(|(is, fact)| is.then_some(fact))
    .collect()
}

/// The asides that go with a trip's facts.
fn asides(trip: &Trip, home: &Return) -> Vec<Fact> {
    let (was, now) = (&trip.since, &home.now);
    [(now.hits == was.hits, Fact::Untouched), (now.drunk == was.drunk && home.potions > 0, Fact::Undrunk)]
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
    /// True as well, but only worth saying along with one of `facts`.
    asides: Vec<Fact>,
    /// What some facts are about: which creature, ware, curio or restoration.
    about: BTreeMap<Fact, String>,
    /// Facts that came about since coming home. Whoever has had their say may speak again of these.
    late: Vec<Fact>,
    /// Who has spoken to which of those already: a word each is enough.
    answered: Vec<(String, Fact)>,
    /// The last trip's numbers, for the lines that quote them.
    kills: i32,
    slain: i32,
    drunk: u32,
    deepest: i32,
    /// Facts someone has already spoken to this visit; the others look for something else first.
    aired: Vec<Fact>,
    /// The last coin went on something in town. It colours lines about what it bought, and no others.
    spent_out: bool,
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
        if let Some((kind, n)) = self.trip.quarry() {
            self.about.insert(Fact::Slew, kind.clone());
            self.slain = n;
        }
        if let Some(curio) = &self.trip.found {
            self.about.insert(Fact::Found, curio.clone());
        }
        self.asides = asides(&self.trip, home);
        self.facts = facts;
        self.facts.extend(self.marks.known());
        self.facts.sort();
    }

    /// Something done in town, that the town talks of from then on until the next trip.
    pub fn note(&mut self, fact: Fact, about: &str) {
        self.about.insert(fact, about.to_owned());
        for list in [&mut self.facts, &mut self.late] {
            if !list.contains(&fact) {
                list.push(fact);
            }
        }
        self.aired.retain(|&f| f != fact);
        self.answered.retain(|&(_, f)| f != fact);
        self.facts.sort();
    }

    /// Gold spent in town, leaving `gold`: nobody calls a purse full once it isn't.
    pub fn spend(&mut self, gold: i32) {
        if gold < RICH {
            self.facts.retain(|&f| f != Fact::Rich);
        }
        self.spent_out = gold <= 0;
    }

    /// Sets the town talking about `facts`, with numbers to match, each about the thing given with it or
    /// else the first the deck has a line for. For the `--deeds` dev flag.
    pub fn stage(&mut self, facts: Vec<(Fact, Option<String>)>, deepest: i32) {
        self.clear();
        (self.kills, self.slain, self.drunk, self.deepest) = (34, 12, 3, deepest.max(DEPTH_NEWS));
        for (fact, about) in facts {
            let known = || DECK.iter().flat_map(|(_, l)| *l).find(|l| l.fact == fact && l.also.is_none());
            if let Some(about) = about.or_else(|| known().map(|l| l.of.to_owned())) {
                self.about.insert(fact, about);
            }
            if fact.is_aside() { &mut self.asides } else { &mut self.facts }.push(fact);
        }
        self.facts.sort();
    }

    fn clear(&mut self) {
        self.facts.clear();
        self.asides.clear();
        self.about.clear();
        self.late.clear();
        self.answered.clear();
        self.aired.clear();
        self.spent_out = false;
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

    /// Whether everything `line` says is so.
    fn holds(&self, line: &Line) -> bool {
        let spent = |f| f == Fact::Penniless && self.spent_out && matches!(line.fact, Fact::Mended | Fact::Armed);
        let so = |f: Fact| self.facts.contains(&f) || self.asides.contains(&f) || spent(f);
        let about = |f: Fact| self.about.get(&f).is_some_and(|a| a == line.of);
        so(line.fact) && line.also.is_none_or(so) && (line.of.is_empty() || line.facts().any(about))
    }

    /// The lines `who` could say now that lead with `fact`.
    fn lines(&self, who: &str, fact: Fact) -> Vec<&'static Line> {
        let lines = DECK.iter().find(|(id, _)| *id == who).map_or(&[][..], |(_, l)| l);
        let again = self.spoken.iter().any(|s| s == who);
        let news = |f: Fact| self.late.contains(&f) && !self.answered.iter().any(|(w, g)| w == who && *g == f);
        lines
            .iter()
            .filter(|l| l.fact == fact && self.holds(l) && !self.used.iter().any(|u| u == l.text))
            .filter(|l| !again || l.facts().any(news))
            .collect()
    }

    /// The fact `who` would speak to: the most telling one nobody has raised, else the
    /// most telling one they have a line left for.
    fn pick(&self, who: &str) -> Option<Fact> {
        let fresh = self.facts.iter().filter(|f| !self.aired.contains(f));
        fresh.chain(&self.facts).copied().find(|&f| !self.lines(who, f).is_empty())
    }

    /// Deals `who` their line for this visit, if they have one, filled in and with its gesture.
    /// A line that takes in two things at once is worth more than one that takes in either.
    pub fn deal(&mut self, who: &str, rng: &mut Rng) -> Option<(String, Gesture)> {
        let fact = self.pick(who)?;
        let mut lines = self.lines(who, fact);
        if lines.iter().any(|l| l.also.is_some()) {
            lines.retain(|l| l.also.is_some());
        }
        let line = lines[rng.range(0, lines.len() as i32) as usize];
        self.aired.extend(line.facts());
        self.answered.extend(line.facts().filter(|f| self.late.contains(f)).map(|f| (who.to_owned(), f)));
        if !self.spoken.iter().any(|s| s == who) {
            self.spoken.push(who.to_owned());
        }
        self.used.push(line.text.to_owned());
        let text = line
            .text
            .replace("{deepest}", &self.deepest.to_string())
            .replace("{kills}", &self.kills.to_string())
            .replace("{slain}", &self.slain.to_string())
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
        Return { now, hp: 30, max_hp: 30, gold: 50, potions: 0 }
    }

    #[test]
    fn everyone_has_something_to_say_and_every_line_keeps_to_the_rules() {
        let ids: Vec<&str> = townsfolk::ALL.iter().map(|p| p.id).collect();
        assert_eq!(DECK.map(|(id, _)| id).to_vec(), ids, "the deck is in the townsfolk's order");
        let mut seen: Vec<&str> = Vec::new();
        for (who, lines) in &DECK {
            // Finds come in many kinds, and not everyone has a view on each.
            for f in FACTS.into_iter().filter(|f| !f.is_aside() && !f.id().starts_with("known")) {
                assert!(lines.iter().any(|l| l.fact == f && l.also.is_none()), "{who} has nothing to say about {f:?}");
            }
            for l in *lines {
                let shown = ["{deepest}", "{kills}", "{potions}", "{slain}"]
                    .iter()
                    .fold(l.text.to_owned(), |t, mark| t.replace(mark, "00"));
                assert!(shown.len() <= MAX_LINE, "too long: {}", l.text);
                assert!(!seen.contains(&l.text), "twice: {}", l.text);
                seen.push(l.text);
                assert!(!shown.contains(['{', '}', '\u{2014}']), "stray marks: {}", l.text);
                assert!(l.text.is_ascii(), "the game's font may lack a letter of: {}", l.text);
                // A number may only be quoted by a line about the thing it counts.
                for (mark, fact) in [
                    ("{deepest}", Fact::NewDepth),
                    ("{kills}", Fact::Slaughter),
                    ("{slain}", Fact::Slew),
                    ("{potions}", Fact::Drinker),
                ] {
                    assert!(!l.text.contains(mark) || l.facts().any(|f| f == fact), "{mark} out of place: {}", l.text);
                }
                assert!(!l.fact.is_aside(), "an aside can't lead: {}", l.text);
                assert!(l.also.is_none_or(|a| l.fact < a), "the more telling fact leads: {}", l.text);
                // A line about one thing in particular says which, by an id that exists. A pair may
                // leave it out, and speak of any purchase, repair or find; a creature is always named.
                let particular = |f| matches!(f, Fact::Slew | Fact::Armed | Fact::Mended | Fact::Found);
                let any = l.also.is_some() && !l.facts().any(|f| f == Fact::Slew);
                assert!(l.facts().any(particular) || l.of.is_empty(), "about nothing it can be: {}", l.text);
                assert!(!l.facts().any(particular) || any || !l.of.is_empty(), "about what? {}", l.text);
                let real = l.of.is_empty()
                    || crate::game::Kind::from_id(l.of).is_some()
                    || townsfolk::GEAR.iter().any(|g| g.name == l.of)
                    || crate::restore::ALL.iter().any(|r| r.id == l.of)
                    || crate::curio::ALL.iter().any(|c| c.id.key() == l.of);
                assert!(real, "no such thing as {}", l.of);
            }
        }
        for f in FACTS {
            assert!(DECK.iter().any(|(_, ls)| ls.iter().any(|l| l.facts().any(|g| g == f))), "nobody speaks of {f:?}");
        }
    }

    /// The creature or thing the line written as `text` is about.
    fn about(text: &str) -> &'static str {
        DECK.iter().flat_map(|(_, l)| *l).find(|l| l.text == text).map_or("", |l| l.of)
    }

    #[test]
    fn spending_in_town_changes_what_is_said_of_a_purse() {
        let mut h = Hearsay::default();
        h.stage(vec![(Fact::NearDeath, None), (Fact::Rich, None)], 7);
        h.spend(RICH);
        assert!(h.facts().contains(&Fact::Rich));
        h.spend(0);
        h.note(Fact::Armed, "Chainmail");
        assert_eq!(h.facts(), [Fact::NearDeath, Fact::Armed], "no longer rich, and not come home poor");
        let broke = |lead: Fact| {
            let all = DECK.iter().flat_map(|(_, l)| *l);
            all.filter(|l| l.fact == lead && l.also == Some(Fact::Penniless) && h.holds(l)).count()
        };
        assert!(broke(Fact::Armed) > 0, "the last coin went on the mail, and that is remarked on");
        assert_eq!(broke(Fact::NearDeath), 0, "but they didn't come home without one");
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
        let trip = Trip { since, ..Trip::default() };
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
        h.stage(vec![(Fact::Shocked, None), (Fact::NearDeath, None)], 7);
        let mut rng = Rng::new(1);
        assert_eq!(h.pick("mara"), Some(Fact::NearDeath), "the brush with death comes first");
        assert!(h.deal("mara", &mut rng).is_some());
        // As if she had spoken to that alone: a line of hers may take in both.
        h.aired = vec![Fact::NearDeath];
        assert_eq!(h.pick("hask"), Some(Fact::Shocked), "Hask finds something nobody has raised");
        assert!(h.deal("hask", &mut rng).is_some());
        assert!(h.deal("mara", &mut rng).is_none(), "once a visit");
        assert!(h.deal("pell", &mut rng).is_some(), "with all of it raised, Pell still has a view");
        // The same news over and over uses up all of Mara's lines on it, then she is out.
        let (_, mara) = DECK.iter().find(|(id, _)| *id == "mara").unwrap();
        let hers = mara.iter().filter(|l| l.fact == Fact::NearDeath && l.also.is_none()).count();
        h.used.clear();
        let mut heard = Vec::new();
        for _ in 0..hers + 3 {
            h.stage(vec![(Fact::NearDeath, None)], 7);
            heard.extend(h.deal("mara", &mut rng).map(|(t, _)| t));
        }
        heard.sort();
        assert_eq!(heard.len(), hers, "she says each and stops: {heard:?}");
        heard.dedup();
        assert_eq!(heard.len(), hers, "no line is heard twice in a run");
    }

    #[test]
    fn a_line_about_two_things_waits_for_both_and_then_comes_first() {
        let heard = |facts: &[Fact]| {
            let mut h = Hearsay::default();
            (0..40)
                .filter_map(|seed| {
                    h.used.clear();
                    h.stage(facts.iter().map(|&f| (f, None)).collect(), 7);
                    h.deal("mara", &mut Rng::new(seed)).map(|(t, _)| t)
                })
                .collect::<Vec<_>>()
        };
        let (_, mara) = DECK.iter().find(|(id, _)| *id == "mara").unwrap();
        let both = |t: &String| mara.iter().any(|l| l.text == t && l.also.is_some());
        assert!(!heard(&[Fact::NearDeath]).iter().any(both), "nothing is said that isn't so");
        assert!(heard(&[Fact::NearDeath, Fact::Rich]).iter().all(both));
        assert!(heard(&[Fact::NearDeath, Fact::Undrunk]).iter().all(both), "an aside will do");
        assert!(heard(&[Fact::Undrunk]).is_empty(), "but is no news by itself");
    }

    #[test]
    fn a_line_about_one_creature_is_kept_for_it() {
        let since = Tally::default();
        let mut trip = Trip { since, ..Trip::default() };
        for _ in 0..7 {
            trip.slay("goblin");
        }
        for _ in 0..3 {
            trip.slay("rat");
        }
        let now = Tally { time: 300.0, kills: 10, hits: 4, ..since };
        let mut h = Hearsay { trip, ..Hearsay::default() };
        h.come_home(&home(now));
        assert_eq!(h.facts(), [Fact::Slew]);
        let (text, _) = h.deal("mara", &mut Rng::new(1)).unwrap();
        assert!(text.contains('7') && about(&h.used[0]) == "goblin", "{text}");
    }

    #[test]
    fn news_made_in_town_gets_a_word_from_those_who_have_spoken() {
        let mut h = Hearsay::default();
        h.stage(vec![(Fact::NearDeath, None)], 7);
        let mut rng = Rng::new(1);
        assert!(h.deal("mara", &mut rng).is_some() && !h.has_word("mara"));
        h.note(Fact::Armed, "Steel Sword");
        let (text, _) = h.deal("mara", &mut rng).unwrap();
        assert!(DECK[0].1.iter().any(|l| l.text == h.used[1] && l.facts().any(|f| f == Fact::Armed)), "{text}");
        assert!(!h.has_word("mara"), "and no more than that");
        h.set_out(Tally::default());
        assert!(!h.has_word("wren"), "it is old news after the next trip");
    }
}
