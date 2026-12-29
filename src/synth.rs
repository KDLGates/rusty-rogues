//! The instruments the soundtrack is played on: everything is synthesized here, so the game ships no music files.
//! Headless and deterministic. A phrase is played into a stereo `Canvas`, given its room, and handed to the mixer
//! as a WAV.

use crate::sound_file::RATE;
use std::f32::consts::TAU;

/// What a note is played on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inst {
    /// Twelve steel strings, picked.
    Guitar,
    /// Bowed low strings: slow to speak.
    Strings,
    /// Short, hard bow strokes.
    Stab,
    /// Voices on an open vowel, without words.
    Choir,
    /// A wooden pipe with breath in it.
    Pipe,
    /// A bronze bell, far off.
    Bell,
    /// A struck glass or drop of water.
    Glass,
    /// A pedal tone that barely moves.
    Drone,
    /// A frame drum: the note sets its pitch.
    Drum,
    /// The deep boom under a fight.
    Boom,
    /// A dry knock of wood or bone.
    Knock,
    /// Metal dragged on stone, or wind through a crack.
    Scrape,
}

/// The loudest a phrase gets before the soft limit, which puts it at 0.8 of full scale.
const CEILING: f32 = 1.1;

/// Frequency of a MIDI note.
pub fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// A small fixed-seed noise source.
#[derive(Clone, Copy)]
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Stereo samples being written.
pub struct Canvas {
    left: Vec<f32>,
    right: Vec<f32>,
}

/// A sine oscillator by rotation, cheaper than calling `sin` for every sample.
struct Osc {
    s: f32,
    c: f32,
    ds: f32,
    dc: f32,
}

impl Osc {
    fn new(freq: f32, phase: f32) -> Self {
        let (s, c) = phase.sin_cos();
        let (ds, dc) = (TAU * freq / RATE as f32).sin_cos();
        Self { s, c, ds, dc }
    }

    fn next(&mut self) -> f32 {
        let out = self.s;
        (self.s, self.c) = (self.s * self.dc + self.c * self.ds, self.c * self.dc - self.s * self.ds);
        out
    }
}

/// Rise over `attack`, hold, and fall over `release` from `hold` seconds.
fn envelope(t: f32, attack: f32, hold: f32, release: f32) -> f32 {
    let rise = (t / attack).min(1.0);
    let fall = if t > hold { (1.0 - (t - hold) / release).max(0.0) } else { 1.0 };
    rise * fall * fall
}

impl Canvas {
    pub fn new(seconds: f32) -> Self {
        let n = (seconds * RATE as f32) as usize;
        Self { left: vec![0.0; n], right: vec![0.0; n] }
    }

    /// Adds a mono voice from `start` seconds for `seconds`, placed `pan` (-1 left to 1 right).
    fn voice(&mut self, start: f32, seconds: f32, pan: f32, mut sample: impl FnMut(f32) -> f32) {
        let first = (start * RATE as f32) as usize;
        let end = (first + (seconds * RATE as f32) as usize).min(self.left.len());
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * TAU / 8.0;
        let (gr, gl) = angle.sin_cos();
        for i in first..end {
            let v = sample((i - first) as f32 / RATE as f32);
            self.left[i] += v * gl;
            self.right[i] += v * gr;
        }
    }

    /// Plays one note: `midi` pitch, `start` and `length` in seconds, `vel` 0 to 1.
    pub fn play(&mut self, inst: Inst, midi: f32, start: f32, length: f32, vel: f32) {
        let f = hz(midi);
        let mut noise = Noise(0x9e37_79b9 ^ (midi.to_bits().wrapping_mul(31)) ^ start.to_bits() | 1);
        let pan = noise.next() * 0.5;
        match inst {
            Inst::Guitar => {
                // Each course is two strings a few cents apart; the low courses pair with an octave.
                let pair = if midi < 60.0 { f * 2.003 } else { f * 1.004 };
                self.string(f, start, vel * 0.30, pan - 0.25, noise.next().to_bits());
                self.string(pair, start + 0.008, vel * 0.17, pan + 0.25, noise.next().to_bits());
            }
            Inst::Strings => self.bowed(f, start, length, vel * 0.085, pan, 0.5, 0.9, 5),
            Inst::Stab => self.bowed(f, start, length, vel * 0.13, pan * 0.5, 0.025, 0.12, 9),
            Inst::Choir => self.choir(f, start, length, vel * 0.075, pan),
            Inst::Pipe => {
                let (mut a, mut b, mut c) = (Osc::new(f, 0.0), Osc::new(f * 2.0, 0.0), Osc::new(f * 3.0, 0.0));
                let mut wobble = Osc::new(4.6, 0.0);
                let mut breath = 0.0;
                self.voice(start, length + 0.35, pan * 0.4, |t| {
                    let v = wobble.next() * (t / 0.8).min(1.0);
                    breath += (noise.next() - breath) * 0.12;
                    let tone = a.next() + 0.22 * b.next() + 0.07 * c.next();
                    (tone * (1.0 + 0.12 * v) + breath * 0.45) * envelope(t, 0.09, length, 0.35) * vel * 0.12
                });
            }
            Inst::Bell => {
                // The partials of a tuned bell, each dying at its own pace.
                const PARTIALS: [(f32, f32, f32); 6] = [
                    (0.5, 0.5, 5.0),
                    (1.0, 1.0, 3.6),
                    (1.19, 0.6, 2.8),
                    (1.56, 0.35, 2.0),
                    (2.0, 0.5, 1.6),
                    (2.74, 0.2, 0.9),
                ];
                for (ratio, gain, decay) in PARTIALS {
                    let mut o = Osc::new(f * ratio, noise.next() * 3.0);
                    self.voice(start, decay * 1.6, pan, |t| {
                        o.next() * (-t * 3.0 / decay).exp() * (t / 0.004).min(1.0) * gain * vel * 0.07
                    });
                }
            }
            Inst::Glass => {
                let (mut a, mut b) = (Osc::new(f, 0.0), Osc::new(f * 2.76, 0.0));
                self.voice(start, 1.8, pan * 1.6, |t| {
                    // A drop: the pitch leaps up as it lands.
                    let tone = a.next() + 0.3 * b.next() * (-t * 9.0).exp();
                    tone * (-t * 3.2).exp() * (t / 0.006).min(1.0) * vel * 0.12
                });
            }
            Inst::Drone => {
                for (ratio, gain, side) in [(1.0, 1.0, -0.3), (1.0035, 0.8, 0.3), (2.0, 0.28, 0.0), (3.002, 0.1, 0.5)] {
                    let mut o = Osc::new(f * ratio, noise.next() * 3.0);
                    let mut swell = Osc::new(0.07 + 0.04 * noise.next().abs(), noise.next() * 3.0);
                    self.voice(start, length + 2.0, side, |t| {
                        let v = o.next() * (0.8 + 0.2 * swell.next());
                        v * envelope(t, 1.6, length, 2.0) * gain * vel * 0.11
                    });
                }
            }
            Inst::Drum | Inst::Boom => {
                let deep = inst == Inst::Boom;
                let (ring, skin) = if deep { (1.1, 0.25) } else { (0.34, 0.6) };
                let mut phase = 0.0;
                let mut low = 0.0;
                self.voice(start, ring * 2.0, pan * 0.3, |t| {
                    // The head is tight as it is struck, then slackens.
                    phase += TAU * f * (1.0 + 1.4 * (-t * 30.0).exp()) / RATE as f32;
                    low += (noise.next() - low) * if deep { 0.05 } else { 0.25 };
                    let hit = low * skin * (-t * 28.0).exp();
                    (phase.sin() * (-t * 3.5 / ring).exp() + hit * 2.0) * (t / 0.002).min(1.0) * vel * 0.30
                });
            }
            Inst::Knock => {
                let (mut a, mut b) = (Osc::new(f, 0.0), Osc::new(f * 2.43, 1.0));
                self.voice(start, 0.25, pan * 1.5, |t| {
                    let click = noise.next() * (-t * 400.0).exp();
                    (a.next() * (-t * 38.0).exp() + 0.5 * b.next() * (-t * 60.0).exp() + click * 0.4) * vel * 0.14
                });
            }
            Inst::Scrape => {
                // Noise through a resonance that drifts about the note.
                let (mut y1, mut y2) = (0.0, 0.0);
                let drift = noise.next() * 0.3;
                self.voice(start, length + 0.8, pan * 1.8, |t| {
                    let centre = f * (1.0 + drift * t / length.max(0.1));
                    let r: f32 = 0.996;
                    let y = noise.next() * (1.0 - r) + 2.0 * r * (TAU * centre / RATE as f32).cos() * y1 - r * r * y2;
                    (y2, y1) = (y1, y);
                    // A resonance rings louder the lower it sits; even that out.
                    y * (TAU * centre / RATE as f32).sin() * envelope(t, length * 0.6, length, 0.8) * vel * 5.0
                });
            }
        }
    }

    /// A plucked string (Karplus-Strong): a burst of noise going round a delay line, dulling as it goes.
    fn string(&mut self, f: f32, start: f32, gain: f32, pan: f32, seed: u32) {
        let period = RATE as f32 / f;
        let len = period.floor() as usize;
        if len < 2 {
            return;
        }
        let frac = period - len as f32;
        let mut noise = Noise(seed | 1);
        let mut line: Vec<f32> = (0..=len).map(|_| noise.next()).collect();
        // Soften the pick: a fingertip as much as a nail.
        for i in 1..line.len() {
            line[i] = 0.6 * line[i] + 0.4 * line[i - 1];
        }
        let n = line.len();
        let mut at = 0;
        let seconds = 2.8;
        self.voice(start, seconds, pan, |t| {
            let a = line[at];
            let b = line[(at + 1) % n];
            let out = a + (b - a) * (1.0 - frac);
            let next = line[(at + 2) % n];
            line[at] = 0.4985 * (out + b + (next - b) * (1.0 - frac));
            at = (at + 1) % n;
            out * gain * ((seconds - t) / 0.3).clamp(0.0, 1.0)
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn bowed(
        &mut self,
        f: f32,
        start: f32,
        length: f32,
        gain: f32,
        pan: f32,
        attack: f32,
        release: f32,
        partials: u32,
    ) {
        for (detune, side) in [(0.9965, -0.4), (1.0035, 0.4)] {
            let mut oscs: Vec<(Osc, f32)> = (1..=partials)
                .filter(|&k| f * (k as f32) < 6_000.0)
                .map(|k| (Osc::new(f * detune * k as f32, k as f32 * 1.7), 1.0 / k as f32))
                .collect();
            let mut vibrato = 0.0;
            let mut wobble = Osc::new(5.1 * detune, side * 4.0);
            self.voice(start, length + release, pan + side, |t| {
                vibrato = wobble.next();
                let tone: f32 = oscs.iter_mut().map(|(o, g)| o.next() * *g).sum();
                tone * (1.0 + 0.1 * vibrato) * envelope(t, attack, length, release) * gain
            });
        }
    }

    fn choir(&mut self, f: f32, start: f32, length: f32, gain: f32, pan: f32) {
        // Harmonics weighted by how near they fall to the formants of "ah".
        let formant = |freq: f32| {
            [(700.0, 130.0, 1.0), (1_150.0, 160.0, 0.6), (2_700.0, 250.0, 0.2)]
                .iter()
                .map(|&(c, w, g): &(f32, f32, f32)| g / (1.0 + ((freq - c) / w).powi(2)))
                .sum::<f32>()
                + 0.04
        };
        for (detune, side, rate) in [(0.996, -0.6, 4.4), (1.0, 0.0, 5.0), (1.005, 0.6, 5.5)] {
            let base = f * detune;
            let harmonics: Vec<f32> =
                (1..=14).map(|k| base * k as f32).filter(|&h| h < 4_000.0).map(|h| formant(h) * base / h).collect();
            let mut phase = side * 2.0;
            let mut wobble = Osc::new(rate, side * 5.0);
            self.voice(start, length + 1.4, pan + side, |t| {
                phase = (phase + TAU * base * (1.0 + 0.006 * wobble.next()) / RATE as f32) % TAU;
                // Chebyshev recurrence: every harmonic from one sine.
                let (s, c) = phase.sin_cos();
                let (mut prev, mut now) = (0.0, s);
                let mut tone = 0.0;
                for &a in &harmonics {
                    tone += now * a;
                    (prev, now) = (now, 2.0 * c * now - prev);
                }
                tone * envelope(t, 0.7, length, 1.4) * gain
            });
        }
    }

    /// Puts the canvas in a stone room: `wet` is how much of the echo is heard, `size` (0 to 1) how long it rings.
    pub fn room(&mut self, wet: f32, size: f32) {
        for (channel, spread) in [(&mut self.left, 0), (&mut self.right, 23)] {
            let mut tail = vec![0.0f32; channel.len()];
            let feedback = 0.70 + 0.27 * size;
            for delay in [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
                let mut line = vec![0.0f32; delay + spread];
                let (mut at, mut damp) = (0, 0.0);
                for (out, &input) in tail.iter_mut().zip(channel.iter()) {
                    let y = line[at];
                    damp = y * 0.7 + damp * 0.3;
                    line[at] = input + damp * feedback;
                    at = (at + 1) % line.len();
                    *out += y * 0.11;
                }
            }
            for delay in [556, 441, 341, 225] {
                let mut line = vec![0.0f32; delay + spread];
                let mut at = 0;
                for x in &mut tail {
                    let y = line[at];
                    line[at] = *x + y * 0.5;
                    at = (at + 1) % line.len();
                    *x = y - *x;
                }
            }
            for (x, echo) in channel.iter_mut().zip(tail) {
                *x = *x * (1.0 - wet * 0.5) + echo * wet;
            }
        }
    }

    /// The canvas as a 16-bit stereo WAV, fading out over its last moments so nothing is cut off.
    pub fn wav(&self) -> Vec<u8> {
        let frames = self.left.len();
        let data = frames as u32 * 4;
        let mut out = Vec::with_capacity(44 + data as usize);
        out.extend(b"RIFF");
        out.extend((36 + data).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(RATE.to_le_bytes());
        out.extend((RATE * 4).to_le_bytes());
        out.extend(4u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data.to_le_bytes());
        let fade = (RATE / 3) as usize;
        // A phrase that piles up (low notes ringing in a long room) is turned down whole, not squashed.
        let peak = self.left.iter().chain(&self.right).fold(0.0f32, |m, s| m.max(s.abs()));
        let level = (CEILING / peak).min(1.0);
        for i in 0..frames {
            let g = ((frames - 1 - i) as f32 / fade as f32).min(1.0);
            for s in [self.left[i], self.right[i]] {
                // A gentle limit, so a crowded bar never clips.
                let s = (s * g * level).tanh();
                out.extend(((s * 32767.0) as i16).to_le_bytes());
            }
        }
        out
    }
}
