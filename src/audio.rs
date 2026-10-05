//! Plays the sound catalog (`sounds.rs`) through macroquad's audio. Files load
//! from `assets/sounds/` at startup (and on Developer → Reload sounds), are
//! cleaned up by `sound_file::prepare`, and any that are missing or unusable
//! are skipped, so those sounds are silent.

use crate::menu::Settings;
use crate::sound_file::{self, Usage};
use crate::sounds::{ALL_SFX, Ambience, Sfx};
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};
use macroquad::rand::gen_range;
use std::collections::HashMap;

pub const SOUND_DIR: &str = "assets/sounds";
/// In order of preference when a sound exists in several formats.
const EXTENSIONS: [&str; 3] = ["wav", "mp3", "ogg"];
/// Seconds for an ambience loop to fade fully in or out, as when crossfading
/// between places.
const FADE: f32 = 1.5;

pub struct Audio {
    sfx: HashMap<Sfx, Vec<Sound>>,
    ambience: HashMap<Ambience, Sound>,
    /// Fade level (0 to 1) of each ambience loop that is currently playing.
    playing: HashMap<Ambience, f32>,
    /// Files that exist but couldn't be used, with the reason.
    pub problems: Vec<String>,
}

impl Audio {
    pub async fn load() -> Self {
        let mut audio =
            Self { sfx: HashMap::new(), ambience: HashMap::new(), playing: HashMap::new(), problems: Vec::new() };
        for sfx in ALL_SFX {
            let takes = audio.load_takes(sfx.file(), Usage::Effect).await;
            if !takes.is_empty() {
                audio.sfx.insert(sfx, takes);
            }
        }
        for amb in Ambience::ALL {
            if let Some(sound) = audio.load_takes(amb.file(), Usage::Loop).await.into_iter().next() {
                audio.ambience.insert(amb, sound);
            }
        }
        for problem in &audio.problems {
            eprintln!("audio: skipped {problem}");
        }
        audio
    }

    /// Loads `name` plus numbered takes `name_1` to `name_9`, in any supported format.
    async fn load_takes(&mut self, name: &str, usage: Usage) -> Vec<Sound> {
        let stems = std::iter::once(name.to_string()).chain((1..=9).map(|n| format!("{name}_{n}")));
        let mut takes = Vec::new();
        for stem in stems {
            for ext in EXTENSIONS {
                let path = format!("{SOUND_DIR}/{stem}.{ext}");
                let Ok(bytes) = std::fs::read(&path) else { continue };
                match sound_file::prepare(&bytes, ext, usage) {
                    Ok(wav) => match load_sound_from_bytes(&wav).await {
                        Ok(sound) => takes.push(sound),
                        Err(e) => self.problems.push(format!("{path}: {e:?}")),
                    },
                    Err(why) => self.problems.push(format!("{path}: {why}")),
                }
                break; // One file per take.
            }
        }
        takes
    }

    /// Summary for the developer menu.
    pub fn describe(&self) -> String {
        let found = self.sfx.len() + self.ambience.len();
        let total = ALL_SFX.len() + Ambience::ALL.len();
        let mut text = format!("Sounds: {found} of {total} found in {SOUND_DIR}/ (prompts in resources/audio.md).");
        if !self.problems.is_empty() {
            text += &format!(" {} file(s) skipped; see the console.", self.problems.len());
        }
        text
    }

    /// Plays an effect at `gain` (0 to 1, e.g. quieter when far away).
    pub fn play(&self, sfx: Sfx, gain: f32, settings: &Settings) {
        let Some(takes) = self.sfx.get(&sfx).or_else(|| self.sfx.get(&sfx.stand_in()?)) else { return };
        let volume = gain * sfx.volume() * settings.sfx_level();
        if volume > 0.0 {
            play_sound(&takes[gen_range(0, takes.len())], PlaySoundParams { looped: false, volume });
        }
    }

    /// Keeps the requested ambience loops playing, each fading toward its gain
    /// (0 to 1) and any others fading out, at the current volume settings. A
    /// bed with no file plays its stand-in. Call once per frame.
    pub fn update(&mut self, wanted: &[(Ambience, f32)], settings: &Settings, dt: f32) {
        let mut targets: HashMap<Ambience, f32> = HashMap::new();
        for &(amb, gain) in wanted {
            let Some(have) = std::iter::once(amb).chain(amb.stand_in()).find(|a| self.ambience.contains_key(a)) else {
                continue;
            };
            let target = targets.entry(have).or_insert(0.0);
            *target = target.max(gain);
        }
        for (&amb, &gain) in &targets {
            if gain > 0.0 && !self.playing.contains_key(&amb) {
                play_sound(&self.ambience[&amb], PlaySoundParams { looped: true, volume: 0.0 });
                self.playing.insert(amb, 0.0);
            }
        }
        let step = dt / FADE;
        let ambience = &self.ambience;
        self.playing.retain(|&amb, fade| {
            let sound = &ambience[&amb];
            let target = targets.get(&amb).copied().unwrap_or(0.0);
            *fade = if *fade < target { (*fade + step).min(target) } else { (*fade - step).max(target) };
            if *fade <= 0.0 && target <= 0.0 {
                stop_sound(sound);
                return false;
            }
            set_sound_volume(sound, *fade * amb.volume() * settings.ambience_level());
            true
        });
    }

    pub fn stop_all(&mut self) {
        for amb in self.playing.keys() {
            stop_sound(&self.ambience[amb]);
        }
        self.playing.clear();
    }
}
