//! Plays the soundtrack: renders each place's phrases on a thread of its own (`synth.rs`), and starts them as
//! the `conductor.rs` calls for them.

use crate::conductor::{Conductor, Mood};
use crate::content::scores::{Layer, Phrase, Score, notes};
use crate::synth::Canvas;
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};
use std::sync::mpsc::{Receiver, channel};

/// Loudness of the music against the effects and ambience, at full volume.
const MIX: f32 = 0.8;
/// Seconds to fade a layer out, or a whole place when leaving it. Layers come in at once.
const FADE: f32 = 1.8;

/// One phrase of a score, as a WAV.
pub fn render(score: Score, phrase: &Phrase) -> Vec<u8> {
    let def = score.def();
    let beat = 60.0 / def.bpm;
    // Room after the bars for the last notes to ring.
    let mut canvas = Canvas::new((phrase.layer.bars() * def.beats) as f32 * beat + 2.5 + def.size);
    for &(inst, part) in phrase.parts {
        for note in notes(part).flatten() {
            if let Some(midi) = def.pitch(note.degree) {
                let gain = match phrase.layer {
                    Layer::Bed => def.bed_gain,
                    Layer::Lead | Layer::Air | Layer::Death => def.tune_gain,
                    _ => 1.0,
                };
                canvas.play(inst, midi as f32, note.beat * beat, note.length * beat, note.vel * gain);
            }
        }
    }
    canvas.room(def.wet, def.size);
    canvas.wav()
}

/// A place's music: its conductor, and its phrases as they arrive from the renderer.
struct Stage {
    conductor: Conductor,
    incoming: Receiver<Vec<u8>>,
    sounds: Vec<Sound>,
    ready: bool,
    /// Volume of each layer, as last set.
    levels: [f32; Layer::ALL.len()],
    /// The sounds that may still be ringing, with their layer and seconds left.
    ringing: Vec<(usize, Layer, f32)>,
}

impl Stage {
    fn new(score: Score, seed: u64) -> Self {
        let (tx, incoming) = channel();
        std::thread::spawn(move || {
            for phrase in score.def().all() {
                // The place was left before it was ready.
                if tx.send(render(score, phrase)).is_err() {
                    break;
                }
            }
        });
        Self {
            conductor: Conductor::new(score, seed),
            incoming,
            sounds: Vec::new(),
            ready: false,
            levels: [0.0; Layer::ALL.len()],
            ringing: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct Music {
    stage: Option<Stage>,
    /// The place just left, fading away, with its volume.
    leaving: Option<(Stage, f32)>,
    plays: u64,
}

impl Music {
    /// Call once per frame. `level` is the Music volume, 0 to 1.
    pub async fn update(&mut self, mood: &Mood, level: f32, dt: f32) {
        if self.stage.as_ref().is_none_or(|s| s.conductor.score() != mood.score) {
            if let Some(old) = self.stage.take() {
                self.silence_leaving();
                self.leaving = Some((old, 1.0));
            }
            self.plays += 1;
            let seed = self.plays.wrapping_mul(0x9e37_79b9) ^ (macroquad::miniquad::date::now() * 1000.0) as u64;
            self.stage = Some(Stage::new(mood.score, seed));
        }
        if let Some((old, volume)) = &mut self.leaving {
            *volume -= dt / FADE;
            if *volume <= 0.0 {
                self.silence_leaving();
            } else {
                for &(i, layer, _) in &old.ringing {
                    set_sound_volume(&old.sounds[i], old.levels[layer as usize] * *volume * level * MIX);
                }
            }
        }
        let Some(stage) = &mut self.stage else { return };
        if !stage.ready {
            // One phrase a frame, so taking them in never stalls a frame.
            match stage.incoming.try_recv() {
                Ok(wav) => match load_sound_from_bytes(&wav).await {
                    Ok(sound) => stage.sounds.push(sound),
                    Err(e) => eprintln!("music: {e:?}"),
                },
                Err(std::sync::mpsc::TryRecvError::Disconnected) => stage.ready = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            if !stage.ready {
                return;
            }
        }
        let cues = stage.conductor.tick(dt, mood);
        for layer in Layer::ALL {
            let target = stage.conductor.level(layer, mood);
            let now = &mut stage.levels[layer as usize];
            *now = if target >= *now { target } else { (*now - dt / FADE).max(target) };
        }
        let def = mood.score.def();
        for (layer, i) in cues {
            let Some(sound) = stage.sounds.get(i) else { continue };
            let volume = stage.levels[layer as usize] * level * MIX;
            play_sound(sound, PlaySoundParams { looped: false, volume });
            let seconds = (layer.bars() * def.beats) as f32 * 60.0 / def.bpm + 2.5 + def.size;
            stage.ringing.push((i, layer, seconds));
        }
        for &(i, layer, _) in &stage.ringing {
            set_sound_volume(&stage.sounds[i], stage.levels[layer as usize] * level * MIX);
        }
        stage.ringing.retain_mut(|r| {
            r.2 -= dt;
            r.2 > 0.0
        });
    }

    fn silence_leaving(&mut self) {
        if let Some((old, _)) = self.leaving.take() {
            for &(i, _, _) in &old.ringing {
                stop_sound(&old.sounds[i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conductor::Tension;
    use crate::sound_file::RATE;

    #[test]
    fn every_phrase_is_heard_and_none_is_crushed() {
        for score in Score::all() {
            for (i, phrase) in score.def().all().enumerate() {
                let wav = render(score, phrase);
                let samples: Vec<f32> =
                    wav[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32767.0).collect();
                let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                assert!(
                    (0.02..=0.81).contains(&peak),
                    "{} phrase {i} ({:?}) peaks at {peak}",
                    score.def().id,
                    phrase.layer
                );
            }
        }
    }

    /// Writes a few minutes of the game's music as WAV files, playing each scene's moods through the conductor:
    /// `MUSIC_OUT=dir cargo test --release music_demo -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn music_demo() {
        use Tension::{Boss, Calm, Fight, Wary};
        let dir = std::env::var("MUSIC_OUT").unwrap_or_else(|_| "target/music".into());
        std::fs::create_dir_all(&dir).unwrap();
        type Scene = (&'static str, Score, &'static [(f32, Tension, bool, bool)]);
        let scenes: [Scene; 4] = [
            ("1-hollowmere", Score::Town, &[(48.0, Calm, false, false)]),
            (
                "2-crypt-into-a-fight",
                Score::Halls,
                &[
                    (22.0, Calm, false, false),
                    (8.0, Wary, false, false),
                    (22.0, Fight, false, false),
                    (6.0, Fight, true, false),
                    (18.0, Calm, false, false),
                ],
            ),
            (
                "3-the-warden",
                Score::Bones,
                &[
                    (12.0, Calm, false, false),
                    (7.0, Wary, false, false),
                    (28.0, Boss, false, false),
                    (8.0, Boss, true, false),
                    (8.0, Boss, true, true),
                ],
            ),
            ("4-drowned-caves", Score::DeepWater, &[(40.0, Calm, false, false)]),
        ];
        for (name, score, script) in scenes {
            let started = std::time::Instant::now();
            let wavs: Vec<Vec<u8>> = score.def().all().map(|p| render(score, p)).collect();
            let bytes: usize = wavs.iter().map(Vec::len).sum();
            println!("{name}: {} phrases, {} MB, rendered in {:?}", wavs.len(), bytes >> 20, started.elapsed());
            let total: f32 = script.iter().map(|s| s.0).sum::<f32>() + 5.0;
            let mut mix = vec![0.0f32; (total * RATE as f32) as usize * 2];
            let mut conductor = Conductor::new(score, 7);
            let mut levels = [0.0f32; Layer::ALL.len()];
            let mut ringing: Vec<(usize, Layer, usize)> = Vec::new();
            let frame = RATE as usize / 60;
            let mut at = 0;
            let mut end = 0.0;
            for &(seconds, tension, hurt, dead) in script {
                end += seconds;
                let mood = Mood { score, tension, hurt, dead, bell: false };
                while (at as f32) < end * RATE as f32 {
                    let cues = conductor.tick(1.0 / 60.0, &mood);
                    for l in Layer::ALL {
                        let target = conductor.level(l, &mood);
                        let now = &mut levels[l as usize];
                        *now = if target >= *now { target } else { (*now - 1.0 / 60.0 / FADE).max(target) };
                    }
                    ringing.extend(cues.into_iter().map(|(l, i)| (i, l, 0)));
                    for (i, l, pos) in &mut ringing {
                        let data = &wavs[*i][44..];
                        for n in 0..frame {
                            let k = (*pos + n) * 4;
                            if k + 4 > data.len() || (at + n) * 2 + 1 >= mix.len() {
                                break;
                            }
                            for c in 0..2 {
                                let s = i16::from_le_bytes([data[k + c * 2], data[k + c * 2 + 1]]) as f32 / 32767.0;
                                mix[(at + n) * 2 + c] += s * levels[*l as usize] * MIX;
                            }
                        }
                        *pos += frame;
                    }
                    at += frame;
                }
            }
            let peak = mix.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            println!("  peak {peak:.2}");
            let mut out = wavs[0][..44].to_vec();
            out[4..8].copy_from_slice(&(36 + mix.len() as u32 * 2).to_le_bytes());
            out[40..44].copy_from_slice(&(mix.len() as u32 * 2).to_le_bytes());
            for s in mix {
                out.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
            std::fs::write(format!("{dir}/{name}.wav"), out).unwrap();
        }
    }
}
