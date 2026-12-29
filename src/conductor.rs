//! The conductor: decides what the music does. It knows nothing of the audio device, only of the `Mood` of the run
//! and the time gone by, and answers with the recordings to start and how loud each should be. A place's piece is
//! played through as written, then left quiet a while, then comes back in another order and with other voices.
//! Danger is answered at once; everything else waits for the end of a bar or a section.

use crate::content::scores::{BOSS, DEATH, HEART, Score, Set, Stem};
use crate::rng::Rng;

/// How much danger the lamplighter is in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Tension {
    #[default]
    Calm,
    /// Something is in sight that hasn't noticed, or is close by.
    Wary,
    Fight,
    Boss,
}

/// What the music is told of the run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mood {
    pub score: Score,
    pub tension: Tension,
    /// Badly hurt.
    pub hurt: bool,
    pub dead: bool,
    /// The great bell hangs again, and Hollowmere can hear it.
    pub bell: bool,
}

impl Mood {
    /// The title screen: the town, at rest.
    pub fn title() -> Self {
        Self { score: Score::Town, tension: Tension::Calm, hurt: false, dead: false, bell: false }
    }
}

/// Seconds a fight is held after the last threat, so the music doesn't flap with every foe.
const LINGER: f32 = 4.0;
/// Seconds within which a new fight is the last one going on, and gets no opening stroke.
const SAME_FIGHT: f32 = 20.0;
/// How often a voice is heard when a piece comes round again.
const VOICE: f32 = 0.7;
/// Seconds between heartbeats when no fight sets the time.
const PULSE: f32 = 1.05;

/// A section, with the stems it will be played with.
#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    pub set: Set,
    pub section: usize,
    pub stems: Vec<Stem>,
}

impl Part {
    fn all(set: Set, section: usize) -> Self {
        Self { set, section, stems: set.sections()[section].stems.clone() }
    }
}

/// A recording to start now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cue {
    pub set: Set,
    pub section: usize,
    pub stem: Stem,
    /// Which stretch of music it belongs to: once another has begun, it fades.
    epoch: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// Nothing but the place itself, for this many seconds more.
    Rest(f32),
    Calm,
    Fight,
    /// The breath out when a fight is over.
    After,
    Dead,
}

pub struct Conductor {
    score: Score,
    rng: Rng,
    phase: Phase,
    epoch: u32,
    /// The set and section sounding, and the seconds it has been.
    now: Option<(Set, usize)>,
    at: f32,
    calm: Vec<usize>,
    /// Whether the piece has been played through as written.
    heard: bool,
    calm_next: Part,
    fight_next: Option<Part>,
    boss_next: Part,
    tension: Tension,
    calm_for: f32,
    since_fight: f32,
    beat: f32,
}

impl Conductor {
    pub fn new(score: Score, seed: u64) -> Self {
        let mut c = Self {
            score,
            rng: Rng::new(seed),
            phase: Phase::Rest(0.5),
            epoch: 0,
            now: None,
            at: 0.0,
            calm: Vec::new(),
            heard: false,
            calm_next: Part::all(score.def().calm, 0),
            fight_next: score.def().fight.map(|(set, _)| Part::all(set, 0)),
            boss_next: Part::all(BOSS, 0),
            tension: Tension::Calm,
            calm_for: 0.0,
            since_fight: SAME_FIGHT,
            beat: 0.0,
        };
        c.calm = (1..score.def().calm.sections().len()).rev().collect();
        c
    }

    pub fn score(&self) -> Score {
        self.score
    }

    /// What may be asked for soon, the most pressing first, so it can be made ready.
    pub fn wanted(&self, mood: &Mood) -> Vec<Part> {
        let mut parts = Vec::new();
        if mood.tension == Tension::Boss || self.now.is_some_and(|n| n.0 == BOSS) {
            parts.push(self.boss_next.clone());
        }
        if mood.dead {
            parts.push(Part::all(DEATH, 0));
        }
        let calm = self.calm_next.clone();
        let Some((_, after)) = self.score.def().fight else {
            parts.push(calm);
            return parts;
        };
        let fight = self.fight_next.clone().into_iter();
        let quiet = !matches!(self.phase, Phase::Fight);
        parts.extend(quiet.then(|| calm.clone()));
        parts.extend(fight);
        parts.extend([Part::all(HEART, 0), Part::all(DEATH, 0), Part::all(after, 0)]);
        parts.extend((!quiet).then_some(calm));
        parts
    }

    /// How loud a recording should be now.
    pub fn level(&self, cue: &Cue, mood: &Mood) -> f32 {
        let on = if cue.set == HEART {
            mood.hurt && !mood.dead
        } else if cue.epoch != self.epoch {
            false
        } else {
            match cue.stem {
                Stem::Voice => !mood.hurt,
                Stem::Tread => mood.tension >= Tension::Wary,
                Stem::Bell => mood.bell,
                Stem::Core | Stem::Brass => true,
            }
        };
        on as u8 as f32
    }

    /// Moves the music on by `dt` seconds and returns the recordings to start now. `ready` says whether a part has
    /// been loaded: what isn't waits, and the music before it plays on.
    pub fn tick(&mut self, dt: f32, mood: &Mood, ready: impl Fn(&Part) -> bool) -> Vec<Cue> {
        let mut cues = Vec::new();
        self.at += dt;
        self.beat += dt;
        self.since_fight += dt;
        if mood.dead {
            let death = Part::all(DEATH, 0);
            if self.phase != Phase::Dead && ready(&death) {
                self.phase = Phase::Dead;
                self.begin(death, true, &mut cues);
            }
            return cues;
        }
        if self.phase == Phase::Dead {
            // A new run over the same place takes the music up from the start.
            *self = Self { epoch: self.epoch + 1, ..Self::new(self.score, self.rng.range(0, i32::MAX) as u64) };
        }

        // Danger is felt as soon as it is there, and let go of slowly.
        if mood.tension >= self.tension {
            self.tension = mood.tension;
            self.calm_for = 0.0;
        } else {
            self.calm_for += dt;
            if self.calm_for >= LINGER {
                self.tension = mood.tension;
                self.calm_for = 0.0;
            }
        }

        let length = self.now.map_or(0.0, |(set, i)| set.sections()[i].seconds);
        let over = self.at >= length;
        if self.tension >= Tension::Fight
            && let Some((usual, _)) = self.score.def().fight
        {
            self.since_fight = 0.0;
            let fighting = self.phase == Phase::Fight;
            let boss = self.tension == Tension::Boss || (fighting && self.now.is_some_and(|n| n.0 == BOSS));
            let next = if boss { Some(&self.boss_next) } else { self.fight_next.as_ref() };
            let turn = !fighting || over || (boss && self.now.is_some_and(|n| n.0 != BOSS));
            if let Some(part) = next.filter(|p| turn && ready(p)).cloned() {
                self.phase = Phase::Fight;
                let after = self.fight_part(if boss { BOSS } else { usual }, part.section);
                if boss {
                    self.boss_next = after;
                } else {
                    self.fight_next = Some(after);
                }
                let fresh = !fighting || self.now.is_none_or(|n| n.0 != part.set);
                self.begin(part, fresh, &mut cues);
            }
        } else {
            match self.phase {
                Phase::Fight => {
                    let (set, i) = self.now.unwrap_or((BOSS, 0));
                    let bar = length / set.sections()[i].bars as f32;
                    let on_the_bar = (self.at / bar) as u32 != ((self.at - dt).max(0.0) / bar) as u32;
                    if (on_the_bar || over)
                        && let Some((_, after)) = self.score.def().fight
                    {
                        self.phase = Phase::After;
                        self.begin(Part::all(after, 0), true, &mut cues);
                    }
                }
                Phase::After if over => self.phase = Phase::Rest(self.rng.range(3, 7) as f32),
                Phase::Calm if over && self.calm.len() + 1 == self.score.def().calm.sections().len() => {
                    // The piece has come to its end.
                    let (least, most) = self.score.def().rest;
                    self.phase = Phase::Rest(self.rng.range(least as i32, most as i32) as f32);
                }
                Phase::Calm if over && ready(&self.calm_next) => self.play_calm(false, &mut cues),
                Phase::Rest(left) if left > 0.0 => self.phase = Phase::Rest(left - dt),
                Phase::Rest(_) if ready(&self.calm_next) => self.play_calm(true, &mut cues),
                _ => {}
            }
        }
        // A fight that comes long after the last deserves its opening.
        if self.phase != Phase::Fight && self.since_fight >= SAME_FIGHT {
            self.fight_next = self.score.def().fight.map(|(set, _)| Part::all(set, 0));
            self.boss_next = Part::all(BOSS, 0);
        }

        if mood.hurt {
            // The heart keeps the time of the fight, twice a bar.
            let due = match (self.phase, self.now) {
                (Phase::Fight, Some((set, i))) => {
                    let half = set.sections()[i].seconds / set.sections()[i].bars as f32 / 2.0;
                    (self.at / half) as u32 != ((self.at - dt).max(0.0) / half) as u32
                }
                _ => self.beat >= PULSE,
            };
            let heart = Part::all(HEART, 0);
            if due && ready(&heart) {
                self.beat = 0.0;
                cues.push(Cue { set: HEART, section: 0, stem: Stem::Core, epoch: self.epoch });
            }
        }
        cues
    }

    /// Starts a part. `fresh`: what sounds now is to fade, not ring out under it.
    fn begin(&mut self, part: Part, fresh: bool, cues: &mut Vec<Cue>) {
        self.epoch += fresh as u32;
        // Late by however long the last section overran, unless this one cut it short.
        let length = self.now.map_or(self.at, |(set, i)| set.sections()[i].seconds);
        self.at = if fresh { 0.0 } else { (self.at - length).clamp(0.0, 0.1) };
        self.now = Some((part.set, part.section));
        let epoch = self.epoch;
        cues.extend(part.stems.iter().map(|&stem| Cue { set: part.set, section: part.section, stem, epoch }));
    }

    fn play_calm(&mut self, fresh: bool, cues: &mut Vec<Cue>) {
        self.phase = Phase::Calm;
        let part = self.calm_next.clone();
        let last = part.section;
        self.begin(part, fresh, cues);
        let set = self.score.def().calm;
        if self.calm.is_empty() {
            self.heard = true;
            let mut order: Vec<usize> = (0..set.sections().len()).collect();
            for i in (1..order.len()).rev() {
                order.swap(i, self.rng.range(0, i as i32 + 1) as usize);
            }
            // Taken from the end; don't open with what closed.
            if order.last() == Some(&last) {
                order.reverse();
            }
            self.calm = order;
        }
        let section = self.calm.pop().unwrap_or(0);
        let mut next = Part::all(set, section);
        if self.heard && !self.rng.chance(VOICE) {
            next.stems.retain(|&s| s != Stem::Voice);
        }
        self.calm_next = next;
    }

    /// What follows section `last` of a fight. The first section opens a fight and doesn't come back in it.
    fn fight_part(&mut self, set: Set, last: usize) -> Part {
        let n = set.sections().len();
        let next = if last + 1 < n { last + 1 } else { 1 };
        let mut part = Part::all(set, next);
        if last + 1 == n && self.rng.chance(0.3) {
            part.stems.retain(|&s| s != Stem::Brass);
        }
        part
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn mood(tension: Tension) -> Mood {
        Mood { score: Score::Halls, tension, hurt: false, dead: false, bell: false }
    }

    /// Runs `seconds` at 60 frames a second and returns what started, and when.
    fn run(c: &mut Conductor, m: Mood, seconds: f32) -> Vec<(f32, Cue)> {
        let mut out = Vec::new();
        for i in 0..(seconds / DT) as usize {
            out.extend(c.tick(DT, &m, |_| true).into_iter().map(|cue| (i as f32 * DT, cue)));
        }
        out
    }

    fn cores(cues: &[(f32, Cue)], set: Set) -> Vec<(f32, usize)> {
        cues.iter().filter(|c| c.1.set == set && c.1.stem == Stem::Core).map(|c| (c.0, c.1.section)).collect()
    }

    #[test]
    fn a_piece_is_heard_as_written_then_rests_then_returns_in_another_order() {
        let set = Score::Halls.def().calm;
        let mut c = Conductor::new(Score::Halls, 3);
        let cues = run(&mut c, mood(Tension::Calm), 400.0);
        let heard = cores(&cues, set);
        let n = set.sections().len();
        assert_eq!(heard[..n].iter().map(|c| c.1).collect::<Vec<_>>(), (0..n).collect::<Vec<_>>());
        for (i, w) in heard.windows(2).enumerate() {
            let gap = w[1].0 - w[0].0 - set.sections()[w[0].1].seconds;
            if (i + 1) % n == 0 {
                let (least, most) = Score::Halls.def().rest;
                assert!((least..=most + 0.2).contains(&gap), "a rest of {gap} s");
            } else {
                assert!(gap.abs() < 0.05, "a gap of {gap} s inside the piece");
            }
            assert_ne!(w[0].1, w[1].1, "a section follows itself");
        }
        let voices = cues.iter().filter(|c| c.1.stem == Stem::Voice).count();
        assert!((n..heard.len()).contains(&voices), "{voices} voices in {} sections", heard.len());
    }

    #[test]
    fn a_fight_is_answered_at_once_and_goes_on_without_a_gap() {
        let (fight, _) = Score::Halls.def().fight.unwrap();
        let mut c = Conductor::new(Score::Halls, 3);
        let calm = run(&mut c, mood(Tension::Calm), 5.0);
        let cues = run(&mut c, mood(Tension::Fight), 60.0);
        let heard = cores(&cues, fight);
        assert_eq!(heard[0], (0.0, 0));
        assert!(heard.windows(2).all(|w| (w[1].0 - w[0].0 - fight.sections()[w[0].1].seconds).abs() < 0.05));
        assert!(heard[1..].iter().all(|c| c.1 != 0), "the opening stroke comes once");
        assert_eq!(c.level(&calm[0].1, &mood(Tension::Fight)), 0.0, "the calm music gives way");
        assert!(cues.iter().all(|c| c.1.set == fight));
    }

    #[test]
    fn a_fight_lingers_then_breathes_out_on_the_bar() {
        let (fight, after) = Score::Halls.def().fight.unwrap();
        let mut c = Conductor::new(Score::Halls, 3);
        run(&mut c, mood(Tension::Fight), 10.0);
        assert!(cores(&run(&mut c, mood(Tension::Calm), LINGER - 0.5), after).is_empty(), "a lull changes nothing");
        assert!(cores(&run(&mut c, mood(Tension::Fight), 3.0), after).is_empty());
        let cues = run(&mut c, mood(Tension::Calm), 40.0);
        let bar = fight.sections()[1].seconds / fight.sections()[1].bars as f32;
        let out = cores(&cues, after);
        assert_eq!(out.len(), 1);
        assert!((LINGER - 0.1..LINGER + bar + 0.1).contains(&out[0].0), "{out:?}");
        assert_eq!(cores(&cues, Score::Halls.def().calm).len(), 1, "and the place's own music comes back");
    }

    #[test]
    fn the_warden_takes_over_and_keeps_it_until_the_end() {
        let mut c = Conductor::new(Score::Bones, 3);
        let at = |t| Mood { score: Score::Bones, ..mood(t) };
        run(&mut c, at(Tension::Fight), 5.0);
        assert_eq!(cores(&run(&mut c, at(Tension::Boss), 1.0), BOSS), [(0.0, 0)]);
        let cues = run(&mut c, at(Tension::Fight), 30.0);
        assert!(!cues.is_empty() && cues.iter().all(|c| c.1.set == BOSS));
    }

    #[test]
    fn what_is_not_loaded_waits_and_the_music_plays_on() {
        let mut c = Conductor::new(Score::Halls, 3);
        let cues = run(&mut c, mood(Tension::Calm), 2.0);
        for _ in 0..60 {
            assert!(c.tick(DT, &mood(Tension::Fight), |_| false).is_empty());
        }
        assert_eq!(c.level(&cues[0].1, &mood(Tension::Fight)), 1.0);
        assert!(c.wanted(&mood(Tension::Fight)).iter().any(|p| p.set != Score::Halls.def().calm));
        assert!(!run(&mut c, mood(Tension::Fight), 0.1).is_empty());
    }

    #[test]
    fn the_heart_is_heard_when_badly_hurt_and_the_voice_is_not() {
        let mut c = Conductor::new(Score::Halls, 3);
        let first = run(&mut c, mood(Tension::Calm), 2.0);
        let hurt = Mood { hurt: true, ..mood(Tension::Calm) };
        let beats = run(&mut c, hurt, 10.0).iter().filter(|c| c.1.set == HEART).count();
        assert!((8..=10).contains(&beats), "{beats}");
        let voice = first.iter().find(|c| c.1.stem == Stem::Voice).unwrap();
        assert_eq!((c.level(&voice.1, &hurt), c.level(&voice.1, &mood(Tension::Calm))), (0.0, 1.0));
        let tread = first.iter().find(|c| c.1.stem == Stem::Tread).unwrap();
        assert_eq!((c.level(&tread.1, &hurt), c.level(&tread.1, &mood(Tension::Wary))), (0.0, 1.0));
    }

    #[test]
    fn death_plays_once_and_a_new_run_starts_over() {
        let mut c = Conductor::new(Score::Halls, 3);
        let fight = run(&mut c, mood(Tension::Fight), 5.0);
        let dead = Mood { dead: true, hurt: true, ..mood(Tension::Fight) };
        let cues = run(&mut c, dead, 30.0);
        assert_eq!((cues.len(), cues[0].1.set), (1, DEATH));
        assert_eq!((c.level(&cues[0].1, &dead), c.level(&fight[0].1, &dead)), (1.0, 0.0));
        let again = run(&mut c, mood(Tension::Calm), 5.0);
        assert_eq!(cores(&again, Score::Halls.def().calm).first().map(|c| c.1), Some(0));
        assert_eq!(c.level(&cues[0].1, &mood(Tension::Calm)), 0.0);
    }

    #[test]
    fn the_town_never_fights() {
        let mut c = Conductor::new(Score::Town, 3);
        let m = Mood { score: Score::Town, ..mood(Tension::Fight) };
        assert!(run(&mut c, m, 60.0).iter().all(|c| c.1.set == Score::Town.def().calm));
    }
}
