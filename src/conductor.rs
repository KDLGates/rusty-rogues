//! The conductor: decides what the music does, on the beat. It knows nothing of the audio device, only of
//! the `Mood` of the run and the time gone by, and answers with the phrases to start. Changes land on musical
//! boundaries: danger is answered on the next beat, the fight's layers come in on the next bar, and the calm
//! layers turn over every two bars, picked from their pools so that no two visits sound alike.

use crate::content::scores::{Layer, Score};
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

pub struct Conductor {
    score: Score,
    rng: Rng,
    /// Seconds since the score began.
    time: f32,
    /// The next beat to be played.
    beat: u32,
    /// The tension the music is at, which falls later than the run's.
    tension: Tension,
    calm_for: f32,
    /// A `Fall` is owed at the next bar.
    release: bool,
    ended: bool,
    last: std::collections::HashMap<Layer, usize>,
}

impl Conductor {
    pub fn new(score: Score, seed: u64) -> Self {
        Self {
            score,
            rng: Rng::new(seed),
            time: 0.0,
            beat: 0,
            tension: Tension::Calm,
            calm_for: 0.0,
            release: false,
            ended: false,
            last: Default::default(),
        }
    }

    pub fn score(&self) -> Score {
        self.score
    }

    /// How loud a layer should be now, so that what no longer belongs fades away under what does.
    pub fn level(&self, layer: Layer, mood: &Mood) -> f32 {
        if mood.dead {
            return if layer == Layer::Death { 1.0 } else { 0.0 };
        }
        let fighting = self.tension >= Tension::Fight;
        match layer {
            Layer::Bed => {
                if fighting {
                    0.6
                } else {
                    1.0
                }
            }
            Layer::Lead => {
                if fighting || mood.hurt {
                    0.0
                } else {
                    1.0
                }
            }
            Layer::Air => {
                if fighting {
                    0.4
                } else {
                    1.0
                }
            }
            Layer::Pulse => (self.tension >= Tension::Wary) as u8 as f32,
            Layer::Drums | Layer::Drive => fighting as u8 as f32,
            Layer::Dread => (self.tension == Tension::Boss) as u8 as f32,
            Layer::Heart => mood.hurt as u8 as f32,
            Layer::Rise | Layer::Fall => 1.0,
            Layer::Death => 0.0,
        }
    }

    /// A phrase of `layer` for this chord, as an index into the score's `all()`; never the same twice running.
    fn pick(&mut self, layer: Layer, chord: u8) -> Option<usize> {
        let fits: Vec<usize> = self
            .score
            .def()
            .all()
            .enumerate()
            .filter(|(_, p)| p.layer == layer && p.chord.is_none_or(|c| c == chord))
            .map(|(i, _)| i)
            .collect();
        let last = self.last.get(&layer).copied();
        let fresh: Vec<usize> = fits.iter().copied().filter(|&i| fits.len() == 1 || Some(i) != last).collect();
        if fresh.is_empty() {
            return None;
        }
        let choice = fresh[self.rng.range(0, fresh.len() as i32 - 1) as usize];
        self.last.insert(layer, choice);
        Some(choice)
    }

    /// Moves the music on by `dt` seconds and returns the phrases to start now.
    pub fn tick(&mut self, dt: f32, mood: &Mood) -> Vec<(Layer, usize)> {
        let def = self.score.def();
        let mut cues = Vec::new();
        let mut cue = |c: &mut Self, layer: Layer, chord: u8| {
            if let Some(i) = c.pick(layer, chord) {
                cues.push((layer, i));
            }
        };
        if mood.dead {
            if !self.ended {
                self.ended = true;
                cue(self, Layer::Death, 0);
            }
            return cues;
        }
        // A new run over the same place picks the music up again.
        if self.ended {
            *self = Self::new(self.score, self.rng.range(0, i32::MAX) as u64);
        }

        if mood.tension >= self.tension {
            self.calm_for = 0.0;
        } else {
            self.calm_for += dt;
        }
        let rose = mood.tension >= Tension::Fight && self.tension < Tension::Fight;
        if mood.tension > self.tension {
            self.tension = mood.tension;
        } else if self.calm_for >= LINGER {
            self.release |= self.tension >= Tension::Fight && mood.tension < Tension::Fight;
            self.tension = mood.tension;
            self.calm_for = 0.0;
        }

        let beat_length = 60.0 / def.bpm;
        let new_beat = self.time + dt >= self.beat as f32 * beat_length;
        self.time += dt;
        // The stroke for new danger doesn't wait for the bar, only for the beat.
        if rose {
            self.release = false;
            cue(self, Layer::Rise, 0);
        }
        if !new_beat {
            return cues;
        }
        // After a stall, rejoin at the present beat instead of playing the missed ones at once.
        let beat = (self.time / beat_length) as u32;
        let from = self.beat.max(beat);
        self.beat = from + 1;
        if !from.is_multiple_of(def.beats) {
            return cues;
        }
        let bar = from / def.beats;
        let chord = ((bar / 2) % def.chords as u32) as u8;
        if bar.is_multiple_of(2) {
            cue(self, Layer::Bed, chord);
            // The first phrase states the place by itself.
            if bar > 0 {
                if self.tension < Tension::Fight && !mood.hurt && self.rng.chance(def.lead) {
                    cue(self, Layer::Lead, chord);
                }
                if self.rng.chance(if mood.bell { def.air.max(0.6) } else { def.air }) {
                    cue(self, Layer::Air, chord);
                }
            }
        }
        if self.release {
            self.release = false;
            cue(self, Layer::Fall, chord);
        }
        for layer in [Layer::Pulse, Layer::Drums, Layer::Drive, Layer::Dread, Layer::Heart] {
            if self.level(layer, mood) > 0.0 {
                cue(self, layer, chord);
            }
        }
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mood(tension: Tension) -> Mood {
        Mood { score: Score::Halls, tension, hurt: false, dead: false, bell: false }
    }

    /// Runs `seconds` at 60 frames a second and returns what started, with the times.
    fn run(c: &mut Conductor, m: Mood, seconds: f32) -> Vec<(f32, Layer, usize)> {
        let mut out = Vec::new();
        for _ in 0..(seconds * 60.0) as usize {
            let cues = c.tick(1.0 / 60.0, &m);
            out.extend(cues.into_iter().map(|(l, i)| (c.time, l, i)));
        }
        out
    }

    #[test]
    fn calm_music_turns_over_every_two_bars_and_holds_back_the_drums() {
        let mut c = Conductor::new(Score::Halls, 3);
        let cues = run(&mut c, mood(Tension::Calm), 60.0);
        let beds: Vec<f32> = cues.iter().filter(|c| c.1 == Layer::Bed).map(|c| c.0).collect();
        let two_bars = 8.0 * 60.0 / Score::Halls.def().bpm;
        assert_eq!(beds.len(), (60.0 / two_bars) as usize + 1);
        assert!(beds.windows(2).all(|w| (w[1] - w[0] - two_bars).abs() < 0.05), "{beds:?}");
        assert!(cues.iter().all(|c| matches!(c.1, Layer::Bed | Layer::Lead | Layer::Air)));
        assert!(cues.iter().any(|c| c.1 == Layer::Lead) && cues.iter().any(|c| c.1 == Layer::Air));
    }

    #[test]
    fn a_fight_is_answered_at_once_and_drums_keep_the_bar() {
        let mut c = Conductor::new(Score::Halls, 3);
        run(&mut c, mood(Tension::Calm), 5.0);
        let beat = 60.0 / Score::Halls.def().bpm;
        let cues = run(&mut c, mood(Tension::Fight), 20.0);
        assert_eq!((cues[0].1, cues[0].0 < 5.0 + 0.1), (Layer::Rise, true), "{cues:?}");
        let drums: Vec<f32> = cues.iter().filter(|c| c.1 == Layer::Drums).map(|c| c.0).collect();
        assert!(drums[0] - 5.0 <= 4.0 * beat + 0.05);
        assert!(drums.windows(2).all(|w| (w[1] - w[0] - 4.0 * beat).abs() < 0.05));
        assert_eq!(cues.iter().filter(|c| c.1 == Layer::Rise).count(), 1);
        assert!(!cues.iter().any(|c| matches!(c.1, Layer::Lead | Layer::Dread)));
    }

    #[test]
    fn a_fight_lingers_then_lets_out_its_breath_once() {
        let mut c = Conductor::new(Score::Halls, 3);
        run(&mut c, mood(Tension::Fight), 10.0);
        let cues = run(&mut c, mood(Tension::Calm), 3.0);
        assert!(cues.iter().any(|c| c.1 == Layer::Drums), "a moment's lull changes nothing");
        assert_eq!(c.level(Layer::Drums, &mood(Tension::Calm)), 1.0);
        // Danger again before it has settled: no second stroke.
        assert!(!run(&mut c, mood(Tension::Fight), 3.0).iter().any(|c| c.1 == Layer::Rise));
        let cues = run(&mut c, mood(Tension::Calm), 20.0);
        assert_eq!(cues.iter().filter(|c| c.1 == Layer::Fall).count(), 1);
        assert_eq!(c.level(Layer::Drums, &mood(Tension::Calm)), 0.0);
        assert!(!cues.iter().any(|c| c.1 == Layer::Drums && c.0 > 16.0 + LINGER + 0.1));
    }

    #[test]
    fn death_plays_once_and_silences_the_rest() {
        let mut c = Conductor::new(Score::Halls, 3);
        run(&mut c, mood(Tension::Fight), 5.0);
        let dead = Mood { dead: true, ..mood(Tension::Fight) };
        let cues = run(&mut c, dead, 10.0);
        assert_eq!(cues.iter().map(|c| c.1).collect::<Vec<_>>(), [Layer::Death]);
        assert!(Layer::ALL.iter().all(|&l| c.level(l, &dead) == if l == Layer::Death { 1.0 } else { 0.0 }));
        assert!(run(&mut c, mood(Tension::Calm), 5.0).iter().any(|c| c.1 == Layer::Bed), "and a new run starts over");
    }

    #[test]
    fn no_phrase_follows_itself_and_seeds_differ() {
        let take = |seed| {
            let mut c = Conductor::new(Score::Town, seed);
            let m = Mood { score: Score::Town, ..mood(Tension::Calm) };
            run(&mut c, m, 200.0).iter().map(|c| (c.1, c.2)).collect::<Vec<_>>()
        };
        let a = take(1);
        for layer in [Layer::Bed, Layer::Lead] {
            let of: Vec<usize> = a.iter().filter(|c| c.0 == layer).map(|c| c.1).collect();
            assert!(of.windows(2).all(|w| w[0] != w[1]), "{layer:?} {of:?}");
        }
        assert_ne!(a, take(2));
    }
}
