//! Plays the soundtrack: the recordings in `assets/music/`, as the `conductor.rs` calls for them. It runs on a
//! thread of its own with an audio stream of its own, so reading a recording never holds up a frame and a slow
//! frame never holds up the music. Only what is sounding and what may come next is kept in memory.

use crate::conductor::{Conductor, Cue, Mood, Part};
use crate::content::scores::{Set, Stem};
use crate::sound_file;
use quad_snd::{AudioContext, PlaySoundParams, Playback, Sound};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// Loudness of the music against the effects and ambience, at full volume.
const MIX: f32 = 1.2;
/// Seconds for a recording to fade in or out.
const FADE: f32 = 0.9;
/// Seconds a recording is held after its section, at least, for its last notes to ring.
const RING: f32 = 7.0;
/// How often the music looks up.
const TICK: Duration = Duration::from_millis(8);

/// The game's end of the music.
#[derive(Default)]
pub struct Music {
    player: Option<Sender<(Mood, f32)>>,
    told: Option<(Mood, f32)>,
}

impl Music {
    /// Call once per frame. `level` is the Music volume, 0 to 1.
    pub fn update(&mut self, mood: &Mood, level: f32) {
        let now = Some((*mood, level));
        if self.told == now {
            return;
        }
        self.told = now;
        let player = self.player.get_or_insert_with(|| {
            let (tx, rx) = channel();
            std::thread::spawn(move || play(rx));
            tx
        });
        // If the player is gone the game goes on without music.
        let _ = player.send((*mood, level));
    }
}

/// One recording.
type Take = (Set, usize, Stem);

fn takes(part: &Part) -> impl Iterator<Item = Take> {
    part.stems.iter().map(|&stem| (part.set, part.section, stem))
}

/// Recordings read from disk by a second thread, so the music keeps time meanwhile.
struct Shelf {
    ask: Sender<Take>,
    given: Receiver<(Take, Option<Vec<u8>>)>,
    /// `None`: on its way. `Some(None)`: missing or unusable, so silent.
    sounds: HashMap<Take, Option<Option<Sound>>>,
}

impl Shelf {
    fn new() -> Self {
        let (ask, asked) = channel::<Take>();
        let (give, given) = channel();
        std::thread::spawn(move || {
            for take in asked {
                let path = take.0.path(take.1, take.2);
                let wav = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| sound_file::music(&b, "ogg"));
                if let Err(why) = &wav {
                    eprintln!("music: skipped {path}: {why}");
                }
                if give.send((take, wav.ok())).is_err() {
                    break;
                }
            }
        });
        Self { ask, given, sounds: HashMap::new() }
    }

    fn ready(&self, part: &Part) -> bool {
        takes(part).all(|t| self.sounds.get(&t).is_some_and(Option::is_some))
    }

    /// Takes in what has been read, asks for what is wanted, and lets go of what is neither wanted nor in use.
    fn keep(&mut self, wanted: &[Part], used: impl Fn(&Take) -> bool, ctx: &AudioContext) {
        if let Ok((take, wav)) = self.given.try_recv() {
            self.sounds.insert(take, Some(wav.map(|w| Sound::load(ctx, &w))));
        }
        for take in wanted.iter().flat_map(takes) {
            self.sounds.entry(take).or_insert_with(|| {
                let _ = self.ask.send(take);
                None
            });
        }
        self.sounds.retain(|take, sound| {
            let Some(loaded) = sound else { return true };
            let keep = used(take) || wanted.iter().flat_map(takes).any(|t| t == *take);
            if let (false, Some(sound)) = (keep, loaded) {
                sound.delete(ctx);
            }
            keep
        });
    }
}

/// A recording that is sounding.
struct Voice {
    cue: Cue,
    playback: Playback,
    /// Its fade, 0 to 1, and the volume last asked of the mixer.
    fade: f32,
    volume: f32,
    left: f32,
    /// Its place has been left.
    leaving: bool,
}

/// One step of a fade toward `target`.
fn step(fade: f32, target: f32, dt: f32) -> f32 {
    if fade < target { (fade + dt / FADE).min(target) } else { (fade - dt / FADE).max(target) }
}

fn play(told: Receiver<(Mood, f32)>) {
    let Ok((mut mood, mut level)) = told.recv() else { return };
    let ctx = AudioContext::new();
    let mut shelf = Shelf::new();
    let mut seed = std::time::UNIX_EPOCH.elapsed().map_or(1, |t| t.as_micros() as u64);
    let mut conductor = Conductor::new(mood.score, seed);
    let mut voices: Vec<Voice> = Vec::new();
    let mut last = Instant::now();
    loop {
        match told.recv_timeout(TICK) {
            Ok(news) => (mood, level) = news,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while let Ok(news) = told.try_recv() {
            (mood, level) = news;
        }
        let now = Instant::now();
        // The computer may have slept.
        let dt = (now - last).as_secs_f32().min(1.0);
        last = now;
        if conductor.score() != mood.score {
            seed = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(1);
            conductor = Conductor::new(mood.score, seed);
            voices.iter_mut().for_each(|v| v.leaving = true);
        }
        let used = |take: &Take| voices.iter().any(|v| (v.cue.set, v.cue.section, v.cue.stem) == *take);
        shelf.keep(&conductor.wanted(&mood), used, &ctx);

        for cue in conductor.tick(dt, &mood, |p| shelf.ready(p)) {
            let Some(Some(Some(sound))) = shelf.sounds.get(&(cue.set, cue.section, cue.stem)) else { continue };
            let fade = conductor.level(&cue, &mood);
            let volume = fade * level * MIX;
            let playback = sound.play(&ctx, PlaySoundParams { looped: false, volume });
            let left = cue.set.sections()[cue.section].seconds + RING;
            voices.push(Voice { cue, playback, fade, volume, left, leaving: false });
        }
        for v in &mut voices {
            v.left -= dt;
            let target = if v.leaving { 0.0 } else { conductor.level(&v.cue, &mood) };
            v.fade = step(v.fade, target, dt);
            let volume = v.fade * level * MIX;
            if volume != v.volume {
                v.volume = volume;
                v.playback.set_volume(&ctx, volume);
            }
        }
        let gone = |v: &mut Voice| v.left <= 0.0 || (v.leaving && v.fade <= 0.0);
        for v in voices.extract_if(.., gone) {
            v.playback.stop(&ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conductor::Tension;
    use crate::content::scores::Score;

    fn samples(take: Take) -> Vec<f32> {
        let path = take.0.path(take.1, take.2);
        let wav = sound_file::music(&std::fs::read(&path).unwrap(), "ogg").unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(wav[22], 2, "{path} is not in stereo");
        wav[44..].as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b) as f32 / 32767.0).collect()
    }

    #[test]
    fn a_recording_lasts_its_section_and_no_longer_than_it_is_held() {
        let (fight, after) = Score::Caves.def().fight.unwrap();
        for set in [Score::Town.def().calm, Score::Hollows.def().calm, fight, after] {
            let section = &set.sections()[0];
            let seconds = samples((set, 0, Stem::Core)).len() as f32 / 2.0 / sound_file::RATE as f32;
            assert!((section.seconds..section.seconds + RING).contains(&seconds), "{set:?} lasts {seconds} s");
        }
    }

    /// Writes a few minutes of the game's music as raw 32-bit float stereo at 44.1 kHz, playing each scene's moods through the conductor:
    /// `MUSIC_OUT=dir cargo test --release music_demo -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn music_demo() {
        use Tension::{Boss, Calm, Fight, Wary};
        let dir = std::env::var("MUSIC_OUT").unwrap_or_else(|_| "target/music".into());
        std::fs::create_dir_all(&dir).unwrap();
        // Each step: seconds, tension, then any of h(urt), d(ead), b(ell hung).
        type Scene = (&'static str, Score, &'static [(f32, Tension, &'static str)]);
        let scenes: &[Scene] = &[
            ("1-hollowmere", Score::Town, &[(98.0, Calm, "")]),
            ("2-hollowmere-once-the-bell-rings", Score::Town, &[(27.0, Calm, "b")]),
            ("3-undercroft", Score::Cellars, &[(76.0, Calm, "")]),
            (
                "4-crypt-into-a-fight",
                Score::Halls,
                &[(24.0, Calm, ""), (10.0, Wary, ""), (34.0, Fight, ""), (9.0, Fight, "h"), (24.0, Calm, "")],
            ),
            (
                "5-ossuary-and-the-warden",
                Score::Bones,
                &[(38.0, Calm, ""), (8.0, Wary, ""), (52.0, Boss, ""), (10.0, Boss, "h"), (15.0, Boss, "hd")],
            ),
            ("6-caverns-into-a-fight", Score::Caves, &[(44.0, Calm, ""), (30.0, Fight, ""), (19.0, Calm, "")]),
            ("7-drowned-caves", Score::DeepWater, &[(62.0, Calm, "")]),
            ("8-black-hollows", Score::Hollows, &[(72.0, Calm, "")]),
        ];
        const FRAMES: usize = sound_file::RATE as usize / 100;
        for &(name, score, script) in scenes {
            let total: f32 = script.iter().map(|s| s.0).sum();
            let mut mix = vec![0.0f32; (total * 100.0) as usize * FRAMES * 2];
            let mut conductor = Conductor::new(score, 7);
            let mut voices: Vec<(Cue, f32, std::rc::Rc<Vec<f32>>, usize)> = Vec::new();
            let mut read: HashMap<Take, std::rc::Rc<Vec<f32>>> = HashMap::new();
            let mut blocks = mix.chunks_mut(FRAMES * 2);
            for &(seconds, tension, how) in script {
                let is = |c| how.contains(c);
                let mood = Mood { score, tension, hurt: is('h'), dead: is('d'), bell: is('b') };
                for out in blocks.by_ref().take((seconds * 100.0) as usize) {
                    for cue in conductor.tick(0.01, &mood, |_| true) {
                        let take = (cue.set, cue.section, cue.stem);
                        let sound = read.entry(take).or_insert_with(|| samples(take).into()).clone();
                        voices.push((cue, conductor.level(&cue, &mood), sound, 0));
                    }
                    for (cue, fade, sound, at) in &mut voices {
                        *fade = step(*fade, conductor.level(cue, &mood), 0.01);
                        for (o, s) in out.iter_mut().zip(sound.iter().skip(*at)) {
                            *o += s * *fade * MIX;
                        }
                        *at += out.len();
                    }
                }
            }
            let peak = mix.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let loud = (mix.iter().map(|s| (s * s) as f64).sum::<f64>() / mix.len() as f64).sqrt();
            println!("{name}: {total} s, peak {peak:.2}, average {:.1} dB", 20.0 * loud.log10());
            std::fs::write(format!("{dir}/{name}.f32"), mix.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>())
                .unwrap();
        }
    }
}
