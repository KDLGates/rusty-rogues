//! The soundtrack, as data: what each place sounds like. All of it is original to this game.
//!
//! A score is a tempo, a mode, and pools of short phrases, one pool to each `Layer`. The conductor
//! (`conductor.rs`) picks from the pools as the run goes, so a place never plays the same way twice.
//! The calm layers (`Bed`, `Lead`, `Air`) are two bars long; the rest are one bar, so that danger is answered
//! quickly. Every phrase in a score must sit well over every other that can sound with it.
//!
//! Notes are written `degree@beat/length*velocity`: the degree counts up the score's mode from 1, `'` and `,`
//! raise and lower it an octave, `#` and `b` bend it a semitone, and length and velocity default to 1 and 0.8.

use crate::synth::Inst::{self, *};

/// Which part of the music a phrase belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Layer {
    /// The ground the place stands on. Always sounding.
    Bed,
    /// A melody, when nothing threatens.
    Lead,
    /// Far-off things: bells, water, stone.
    Air,
    /// A slow tread once something is near.
    Pulse,
    /// The drums of a fight.
    Drums,
    /// The bowed figure that drives a fight.
    Drive,
    /// Voices over the boss.
    Dread,
    /// The lamplighter's own heart, when badly hurt.
    Heart,
    /// The stroke that answers danger appearing.
    Rise,
    /// The breath out when it is over.
    Fall,
    /// The run has ended.
    Death,
}

impl Layer {
    pub const ALL: [Layer; 11] = [
        Layer::Bed,
        Layer::Lead,
        Layer::Air,
        Layer::Pulse,
        Layer::Drums,
        Layer::Drive,
        Layer::Dread,
        Layer::Heart,
        Layer::Rise,
        Layer::Fall,
        Layer::Death,
    ];

    /// Bars in one phrase of this layer.
    pub fn bars(self) -> u32 {
        match self {
            Layer::Bed | Layer::Lead | Layer::Air => 2,
            _ => 1,
        }
    }
}

pub struct Phrase {
    pub layer: Layer,
    /// The place in the score's progression it is written for, or any.
    pub chord: Option<u8>,
    pub parts: &'static [(Inst, &'static str)],
}

const fn any(layer: Layer, parts: &'static [(Inst, &'static str)]) -> Phrase {
    Phrase { layer, chord: None, parts }
}

const fn on(layer: Layer, chord: u8, parts: &'static [(Inst, &'static str)]) -> Phrase {
    Phrase { layer, chord: Some(chord), parts }
}

pub struct ScoreDef {
    /// Stable name, for the themes that play it and for listening tools.
    pub id: &'static str,
    pub bpm: f32,
    pub beats: u32,
    /// MIDI note of degree 1.
    pub root: i32,
    /// Semitones above the root of the seven degrees.
    pub mode: [i32; 7],
    /// Two-bar chords before the music comes round again (1: it stays on its pedal).
    pub chords: u8,
    /// Loudness of the ground, and of the melody and far-off things, so every place sits at one level
    /// whatever it is played on.
    pub bed_gain: f32,
    pub tune_gain: f32,
    /// Echo: how much, and how long.
    pub wet: f32,
    pub size: f32,
    /// How often the melody and the far-off things are heard, 0 to 1. Silence is part of the place.
    pub lead: f32,
    pub air: f32,
    pub phrases: &'static [Phrase],
    /// Whether the fight layers every place shares are played in this one's key.
    pub fights: bool,
}

impl ScoreDef {
    /// Every phrase the score can play: its own, then the shared fight layers.
    pub fn all(&self) -> impl Iterator<Item = &'static Phrase> {
        self.phrases.iter().chain(if self.fights { FIGHT } else { &[] })
    }

    /// The MIDI note a written degree stands for.
    pub fn pitch(&self, degree: &str) -> Option<i32> {
        let mut octave = 0;
        let mut bend = 0;
        let mut number = None;
        for c in degree.chars() {
            match c {
                '1'..='7' if number.is_none() => number = c.to_digit(10),
                '\'' => octave += 1,
                ',' => octave -= 1,
                '#' => bend += 1,
                'b' => bend -= 1,
                _ => return None,
            }
        }
        Some(self.root + self.mode[number? as usize - 1] + 12 * octave + bend)
    }
}

/// One written note, in beats from the start of its phrase.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Note<'a> {
    pub degree: &'a str,
    pub beat: f32,
    pub length: f32,
    pub vel: f32,
}

/// Reads a written part; `None` for any note that doesn't parse.
pub fn notes(part: &str) -> impl Iterator<Item = Option<Note<'_>>> {
    part.split_whitespace().map(|word| {
        let (degree, rest) = word.split_once('@')?;
        let (rest, vel) = match rest.split_once('*') {
            Some((r, v)) => (r, v.parse().ok()?),
            None => (rest, 0.8),
        };
        let (beat, length) = match rest.split_once('/') {
            Some((b, l)) => (b, l.parse().ok()?),
            None => (rest, 1.0),
        };
        Some(Note { degree, beat: beat.parse().ok()?, length, vel })
    })
}

const AEOLIAN: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const LOCRIAN: [i32; 7] = [0, 1, 3, 5, 6, 8, 10];
/// A raised fourth over a minor third: cold water.
const UKRAINIAN: [i32; 7] = [0, 2, 3, 6, 7, 9, 10];
const HUNGARIAN: [i32; 7] = [0, 2, 3, 6, 7, 8, 11];

/// The fight, written once in degrees and so heard in whatever key the place is in.
#[rustfmt::skip]
const FIGHT: &[Phrase] = &[
    any(Layer::Pulse, &[(Boom, "1,@0*.45 1,@2*.3")]),
    any(Layer::Pulse, &[(Boom, "1,@0*.45"), (Knock, "5'@1.5*.25 5'@3.5*.2")]),
    any(Layer::Pulse, &[(Boom, "1,@0*.4 1,@.5*.25"), (Stab, "1,@2/.4*.35 2,@3/.4*.3")]),
    any(Layer::Drums, &[(Boom, "1,@0*.9 1,@2.5*.6"), (Drum, "1@1*.6 1@1.5*.35 5,@3*.8 1@3.5*.5")]),
    any(Layer::Drums, &[(Boom, "1,@0*.9 1,@1.5*.5 1,@2*.7"), (Drum, "5,@1*.7 1@2.5*.4 1@2.75*.4 5,@3*.8")]),
    any(Layer::Drums, &[(Boom, "1,@0*.9"), (Drum, "1@.5*.4 5,@1*.7 1@1.75*.4 1@2*.6 5,@3*.8 1@3.25*.4 1@3.5*.5 1@3.75*.6")]),
    any(Layer::Drive, &[(Stab, "1,@0/.35 1,@.5/.35*.5 2,@1/.35 1,@1.5/.35*.5 1,@2/.35 1,@2.5/.35*.5 3,@3/.35 2,@3.5/.35")]),
    any(Layer::Drive, &[(Stab, "1,@0/.35 1,@.75/.35*.6 1,@1.5/.35 5,,@2/.35 1,@2.75/.35*.6 2,@3.5/.35")]),
    any(Layer::Drive, &[(Stab, "5,@0/.35 4,@.5/.35 5,@1/.35*.6 1,@1.5/.35 5,@2/.35 6,@2.5/.35 5,@3/.7"), (Strings, "1,@0/4*.5")]),
    any(Layer::Dread, &[(Choir, "1@0/4*.85 2@0/4*.55 5,@0/4*.75"), (Bell, "1,@0*.65")]),
    any(Layer::Dread, &[(Choir, "1@0/2*.9 5@0/2*.7 2@2/2*.9 6@2/2*.6"), (Boom, "5,,@3.5*.8")]),
    any(Layer::Dread, &[(Choir, "5@0/4*.8 b5@2/2*.6"), (Scrape, "5@0/3*.35")]),
    any(Layer::Heart, &[(Boom, "5,,@0*.7 5,,@.4*.45 5,,@2*.7 5,,@2.4*.45")]),
    any(Layer::Rise, &[(Boom, "1,@0*1"), (Stab, "1,@0/.8 5,@0/.8 2@0/.8"), (Scrape, "5'@0/1*.4")]),
    any(Layer::Fall, &[(Strings, "1,@0/3*.8 5,@0/3*.6 3@.5/2.5*.5"), (Bell, "5@1*.4")]),
    any(Layer::Death, &[
        (Drone, "1,,@0/4*.9"),
        (Choir, "1@0/4*.8 3@0/4*.6 5@0/2*.6 b5@2/2*.5"),
        (Bell, "1,@0*1 1,@2*.7"),
    ]),
];

/// Hollowmere: twelve strings by a low window. Slow threes, and a tune that half remembers being glad.
#[rustfmt::skip]
const TOWN: &[Phrase] = &[
    // The picked figure, over four chords: i9, bVII, bVI, v.
    on(Layer::Bed, 0, &[(Guitar, "1,@0 5,@.5*.5 2@1*.6 3@1.5*.5 5@2*.55 3@2.5*.4 1,@3*.7 5,@3.5*.45 3@4*.6 2@4.5*.45 5,@5*.5")]),
    on(Layer::Bed, 0, &[(Guitar, "1,@0 3@1*.55 5@1*.45 2@2*.5 5,@3*.6 1@3.5*.5 3@4*.55 5@4.5*.45 2@5*.5")]),
    on(Layer::Bed, 1, &[(Guitar, "7,,@0 4,@.5*.5 2@1*.6 4@1.5*.45 1'@2*.45 4@2.5*.4 7,,@3*.7 4,@3.5*.45 2@4*.6 1@4.5*.45 4,@5*.5")]),
    on(Layer::Bed, 1, &[(Guitar, "7,,@0 2@1*.55 4@1*.45 1@2*.5 4,@3*.6 7,@3.5*.5 2@4*.55 4@5*.45")]),
    on(Layer::Bed, 2, &[(Guitar, "6,,@0 3,@.5*.5 1@1*.6 3@1.5*.5 7@2*.45 3@2.5*.4 6,,@3*.7 3,@3.5*.45 1@4*.6 5,@4.5*.45 3,@5*.5")]),
    on(Layer::Bed, 2, &[(Guitar, "6,,@0 1@1*.55 3@1*.45 5@2*.45 3,@3*.6 6,@3.5*.5 1@4*.55 7@5*.4")]),
    on(Layer::Bed, 3, &[(Guitar, "5,,@0 2,@.5*.5 7,@1*.6 2@1.5*.5 4@2*.5 2@2.5*.4 5,,@3*.7 2,@3.5*.45 7,@4*.6 2@4.5*.5 4@5*.45")]),
    on(Layer::Bed, 3, &[(Guitar, "5,,@0 7,@1*.55 4@1*.45 3@2*.5 2@3*.6 7,@4*.5 2,@5*.45")]),
    // The tune, on the pipe and sometimes on the strings.
    on(Layer::Lead, 0, &[(Pipe, "5@1/2 3@3/1*.6 2@4/.5*.6 1@4.5/1.5")]),
    on(Layer::Lead, 0, &[(Guitar, "1'@0 7@1.5*.6 5@2*.7 3@3*.6 2@4 3@4.5*.5 5@5*.6")]),
    on(Layer::Lead, 1, &[(Pipe, "4@0/2 2@2/1*.6 4@3/1 7@4/2*.7")]),
    on(Layer::Lead, 1, &[(Guitar, "2'@.5*.6 1'@1.5 7@2.5*.5 4@3.5*.7 2@5*.6")]),
    on(Layer::Lead, 2, &[(Pipe, "3@0/1.5 5@1.5/.5*.6 1'@2/2 7@4/2*.6")]),
    on(Layer::Lead, 2, &[(Guitar, "7@0 5@1.5*.6 3@2*.6 1@3 3@4.5*.5 5@5*.5")]),
    on(Layer::Lead, 3, &[(Pipe, "2@0/2 4@2/1*.6 3@3/.5*.5 2@3.5/2.5*.7")]),
    on(Layer::Lead, 3, &[(Guitar, "7@.5*.6 2'@1.5 4'@3*.5 2'@4*.6 7@5*.5")]),
    on(Layer::Air, 0, &[(Strings, "1,@0/6*.45 5,@0/6*.3")]),
    on(Layer::Air, 1, &[(Strings, "7,,@0/6*.45 4,@0/6*.3")]),
    on(Layer::Air, 2, &[(Strings, "6,,@0/6*.45 3,@0/6*.3")]),
    on(Layer::Air, 3, &[(Strings, "5,,@0/6*.45 2,@0/6*.3")]),
    any(Layer::Air, &[(Bell, "5@3*.25")]),
    any(Layer::Heart, &[(Boom, "5,,@0*.5 5,,@.4*.3")]),
    any(Layer::Death, &[(Guitar, "1,@0 5,@.5 1@1 3@1.5"), (Bell, "1,@0*.8")]),
];

/// The abbey cellars: still almost homely. The town's strings, heard through the floor.
#[rustfmt::skip]
const CELLARS: &[Phrase] = &[
    any(Layer::Bed, &[(Drone, "1,,@0/8*.7"), (Guitar, "1,@0*.45 5,@4*.3")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.7 5,,@4/4*.4")]),
    any(Layer::Bed, &[(Strings, "1,@0/8*.45 5,@0/4*.35 6,@4/4*.35"), (Drone, "1,,@0/8*.45")]),
    any(Layer::Lead, &[(Guitar, "5@0*.6 2'@1*.45 1'@2*.55 3@4*.5")]),
    any(Layer::Lead, &[(Guitar, "1@.5*.55 3@1*.5 5@1.5*.45 7@2*.4 5@5*.5 4@6*.45")]),
    any(Layer::Lead, &[(Pipe, "5@1/3*.55 6@4/1*.4 5@5/2.5*.45")]),
    any(Layer::Lead, &[(Guitar, "3'@0*.35 2'@3*.35 7@5*.3 1'@6.5*.3")]),
    any(Layer::Air, &[(Bell, "5,@2*.3")]),
    any(Layer::Air, &[(Choir, "1@0/6*.3 3@2/5*.25")]),
    any(Layer::Air, &[(Knock, "1'@3*.25 1'@3.4*.15 5@6*.2")]),
    any(Layer::Air, &[(Scrape, "5,@1/4*.25")]),
];

/// The wardens' burial halls: voices with no words, and a bell that counts.
#[rustfmt::skip]
const HALLS: &[Phrase] = &[
    any(Layer::Bed, &[(Drone, "1,,@0/8*.75"), (Choir, "1,@0/7*.35 5,@0/7*.25")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.75"), (Strings, "1,@0/4*.4 2,@4/4*.35")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.6 5,,@0/8*.35"), (Choir, "5,@0/4*.3 6,@4/4*.25")]),
    any(Layer::Lead, &[(Choir, "1@0/3*.5 2@3/1*.45 1@4/4*.4")]),
    any(Layer::Lead, &[(Choir, "5@1/3*.45 6@4/2*.4 5@6/2*.35")]),
    any(Layer::Lead, &[(Strings, "3@0/2*.5 2@2/2*.55 1@4/4*.45")]),
    any(Layer::Lead, &[(Guitar, "1@0*.5 2@2*.45 5,@3*.4 4@5*.35 3@7*.3")]),
    any(Layer::Air, &[(Bell, "1@0*.45")]),
    any(Layer::Air, &[(Bell, "5,@1*.35 2@5*.25")]),
    any(Layer::Air, &[(Scrape, "1@0/5*.3")]),
    any(Layer::Air, &[(Glass, "5'@2.5*.2 2'@6*.15")]),
];

/// The bone rooms: nothing rests on the fifth, and something dry keeps touching.
#[rustfmt::skip]
const BONES: &[Phrase] = &[
    any(Layer::Bed, &[(Drone, "1,,@0/8*.75 5,,@0/8*.3")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.65"), (Strings, "1,@0/8*.35 2,@2/6*.3")]),
    any(Layer::Bed, &[(Drone, "1,,@0/4*.7 2,,@4/4*.55"), (Choir, "4,@0/8*.2")]),
    any(Layer::Lead, &[(Pipe, "5@0/2*.45 4@2/1*.4 2@3/1*.35 1@4/3*.4")]),
    any(Layer::Lead, &[(Strings, "1'@0/3*.4 7@3/1*.35 5@4/4*.35")]),
    any(Layer::Lead, &[(Guitar, "1,@0*.5 5,@.75*.4 2@1.5*.35 1,@4*.45 4@5.5*.3")]),
    any(Layer::Air, &[(Knock, "5@0*.35 5@.25*.2 1'@.75*.25 2'@3*.2 5@5.5*.3 5@5.66*.2 5@5.8*.15")]),
    any(Layer::Air, &[(Knock, "2'@2*.2 1'@2.33*.25 7@2.66*.2 5@3*.15 1'@7*.2")]),
    any(Layer::Air, &[(Scrape, "4@1/4*.3")]),
    any(Layer::Air, &[(Bell, "b5@3*.2")]),
];

/// The first natural rock: wider, slower, a pipe somewhere ahead.
#[rustfmt::skip]
const CAVES: &[Phrase] = &[
    any(Layer::Bed, &[(Drone, "1,,@0/8*.8"), (Scrape, "1,@0/6*.2")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.7 5,,@0/8*.4")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.6"), (Strings, "5,@0/8*.3 1@2/6*.25")]),
    any(Layer::Lead, &[(Pipe, "1@0/1.5*.5 3@1.5/.5*.4 4@2/3*.5 5@6/1.5*.35")]),
    any(Layer::Lead, &[(Pipe, "6@1/2*.45 5@3/1*.4 2@4/4*.4")]),
    any(Layer::Lead, &[(Pipe, "5'@0/.5*.3 4'@.5/2.5*.35 1'@5/2*.3")]),
    any(Layer::Lead, &[(Guitar, "1,@0*.45 4@1*.35 5@1.5*.3 6@2*.3")]),
    any(Layer::Air, &[(Glass, "5'@1*.3 1'@4.5*.2")]),
    any(Layer::Air, &[(Knock, "1@2*.3 5,@2.5*.2")]),
    any(Layer::Air, &[(Choir, "1@0/7*.2 4@0/7*.18")]),
    any(Layer::Air, &[(Scrape, "5@2/4*.25")]),
];

/// The flooded caves: drops into black water, and something long moving under it.
#[rustfmt::skip]
const DEEP_WATER: &[Phrase] = &[
    any(Layer::Bed, &[(Drone, "1,,@0/8*.7"), (Glass, "5@.5*.25 1'@3*.15 3'@6.5*.2")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.6"), (Glass, "1'@1*.2 4'@2.5*.15 5'@3*.2 1@7*.2")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.55 5,,@0/8*.4"), (Strings, "1,@0/4*.25 4,@4/4*.25")]),
    any(Layer::Lead, &[(Choir, "3@0/3*.4 4@3/1*.35 3@4/1*.3 1@5/3*.3")]),
    any(Layer::Lead, &[(Pipe, "5@1/2*.4 4@3/4*.45")]),
    any(Layer::Lead, &[(Glass, "1'@0*.4 3'@.66*.35 4'@1.33*.4 5'@2*.3 4'@4*.3 3'@5*.25")]),
    any(Layer::Air, &[(Strings, "1,,@0/7*.6 2,,@3/4*.4")]),
    any(Layer::Air, &[(Glass, "7'@2*.2 5'@2.2*.2 4'@2.4*.15 1'@5*.2")]),
    any(Layer::Air, &[(Scrape, "1@1/5*.3")]),
];

/// The Black Hollows: hardly music. Huge, low, and never quite still.
#[rustfmt::skip]
const HOLLOWS: &[Phrase] = &[
    any(Layer::Bed, &[(Drone, "1,,@0/8*.8 2,,@0/8*.2")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.75"), (Choir, "1,@0/8*.25 4,@0/8*.2")]),
    any(Layer::Bed, &[(Drone, "1,,@0/8*.7 5,,@0/8*.3"), (Scrape, "1,,@0/7*.35")]),
    any(Layer::Lead, &[(Strings, "7@0/6*.25 1'@6/2*.2")]),
    any(Layer::Lead, &[(Choir, "4@1/3*.35 3@4/4*.3")]),
    any(Layer::Lead, &[(Guitar, "1,@1*.4 4,@1.5*.3 7@5*.2")]),
    any(Layer::Air, &[(Boom, "1,,@2*.35")]),
    any(Layer::Air, &[(Bell, "4,@0*.3")]),
    any(Layer::Air, &[(Scrape, "7@0/6*.2")]),
    any(Layer::Air, &[(Glass, "4'@3*.15 7@3.5*.15")]),
];

#[rustfmt::skip]
pub const SCORES: &[ScoreDef] = &[
    ScoreDef { id: "town", bpm: 76.0, beats: 3, root: 62, mode: DORIAN, chords: 4, bed_gain: 2.4, tune_gain: 1.6, wet: 0.30, size: 0.5,
        lead: 0.6, air: 0.45, phrases: TOWN, fights: false },
    ScoreDef { id: "cellars", bpm: 72.0, beats: 4, root: 57, mode: AEOLIAN, chords: 1, bed_gain: 1.1, tune_gain: 2.4, wet: 0.40, size: 0.6,
        lead: 0.5, air: 0.35, phrases: CELLARS, fights: true },
    ScoreDef { id: "halls", bpm: 66.0, beats: 4, root: 52, mode: PHRYGIAN, chords: 1, bed_gain: 0.62, tune_gain: 1.5, wet: 0.55, size: 0.8,
        lead: 0.45, air: 0.45, phrases: HALLS, fights: true },
    ScoreDef { id: "bones", bpm: 70.0, beats: 4, root: 54, mode: LOCRIAN, chords: 1, bed_gain: 1.4, tune_gain: 1.7, wet: 0.45, size: 0.65,
        lead: 0.4, air: 0.55, phrases: BONES, fights: true },
    ScoreDef { id: "caves", bpm: 63.0, beats: 4, root: 50, mode: DORIAN, chords: 1, bed_gain: 0.4, tune_gain: 1.7, wet: 0.60, size: 0.85,
        lead: 0.4, air: 0.45, phrases: CAVES, fights: true },
    ScoreDef { id: "deep_water", bpm: 60.0, beats: 4, root: 48, mode: UKRAINIAN, chords: 1, bed_gain: 0.42, tune_gain: 1.4, wet: 0.65, size: 0.85,
        lead: 0.4, air: 0.4, phrases: DEEP_WATER, fights: true },
    ScoreDef { id: "hollows", bpm: 56.0, beats: 4, root: 49, mode: HUNGARIAN, chords: 1, bed_gain: 0.26, tune_gain: 1.4, wet: 0.70, size: 0.95,
        lead: 0.3, air: 0.4, phrases: HOLLOWS, fights: true },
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

    pub fn all() -> impl Iterator<Item = Score> {
        (0..SCORES.len() as u8).map(Score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_note_is_written_properly_and_fits_its_bars() {
        for def in SCORES {
            for (i, phrase) in def.all().enumerate() {
                for (_, part) in phrase.parts {
                    for note in notes(part) {
                        let at = format!("score {}, phrase {i}: {part}", def.id);
                        let note = note.unwrap_or_else(|| panic!("{at}"));
                        assert!(def.pitch(note.degree).is_some(), "{at}: {}", note.degree);
                        assert!(note.beat >= 0.0 && note.beat < (phrase.layer.bars() * def.beats) as f32, "{at}");
                        assert!(note.length > 0.0 && (0.0..=1.0).contains(&note.vel), "{at}");
                    }
                }
                assert!(phrase.chord.is_none_or(|c| c < def.chords), "score {}, phrase {i}", def.id);
            }
        }
    }

    #[test]
    fn every_score_has_what_the_conductor_asks_of_it() {
        for def in SCORES {
            for chord in 0..def.chords {
                for layer in [Layer::Bed, Layer::Lead, Layer::Air] {
                    let n = def.all().filter(|p| p.layer == layer && p.chord.is_none_or(|c| c == chord)).count();
                    assert!(n >= 2, "{} has {n} {layer:?} phrases for chord {chord}", def.id);
                }
            }
            if def.fights {
                for layer in Layer::ALL {
                    assert!(def.all().any(|p| p.layer == layer), "{} has no {layer:?}", def.id);
                }
            }
        }
        let ids: std::collections::HashSet<_> = SCORES.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), SCORES.len());
    }
}
