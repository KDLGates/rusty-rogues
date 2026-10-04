//! Plays the sound catalog (`sounds.rs`) through macroquad's audio. Files load
//! from `assets/sounds/` at startup (and on Developer → Reload sounds); any
//! that are missing or unusable are skipped, and those sounds are silent.

use crate::menu::Settings;
use crate::sounds::{ALL_SFX, Ambience, Sfx, check_header};
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};
use macroquad::rand::gen_range;
use std::collections::HashMap;

pub const SOUND_DIR: &str = "assets/sounds";
const EXTENSIONS: [&str; 2] = ["ogg", "wav"];
/// Seconds for ambience to crossfade when the kind of place changes.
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
            let takes = audio.load_takes(sfx.file()).await;
            if !takes.is_empty() {
                audio.sfx.insert(sfx, takes);
            }
        }
        for amb in Ambience::ALL {
            if let Some(sound) = audio.load_takes(amb.file()).await.into_iter().next() {
                audio.ambience.insert(amb, sound);
            }
        }
        for problem in &audio.problems {
            eprintln!("audio: skipped {problem}");
        }
        audio
    }

    /// Loads `name` plus numbered takes `name_1` to `name_9`, as Ogg or WAV.
    async fn load_takes(&mut self, name: &str) -> Vec<Sound> {
        let stems = std::iter::once(name.to_string()).chain((1..=9).map(|n| format!("{name}_{n}")));
        let mut takes = Vec::new();
        for stem in stems {
            for ext in EXTENSIONS {
                let path = format!("{SOUND_DIR}/{stem}.{ext}");
                let Ok(bytes) = std::fs::read(&path) else { continue };
                match check_header(&bytes) {
                    Ok(()) => match load_sound_from_bytes(&bytes).await {
                        Ok(sound) => takes.push(sound),
                        Err(e) => self.problems.push(format!("{path}: {e:?}")),
                    },
                    Err(why) => self.problems.push(format!("{path}: {why}")),
                }
                break; // Prefer .ogg when both exist.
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
        let Some(takes) = self.sfx.get(&sfx) else { return };
        let volume = gain * sfx.volume() * settings.sfx_level();
        if volume > 0.0 {
            play_sound(&takes[gen_range(0, takes.len())], PlaySoundParams { looped: false, volume });
        }
    }

    /// Keeps the ambience for `place` playing, crossfading from any other, at
    /// the current volume settings. Call once per frame.
    pub fn update(&mut self, place: Ambience, settings: &Settings, dt: f32) {
        if let Some(sound) = self.ambience.get(&place)
            && !self.playing.contains_key(&place)
        {
            play_sound(sound, PlaySoundParams { looped: true, volume: 0.0 });
            self.playing.insert(place, 0.0);
        }
        let step = dt / FADE;
        let ambience = &self.ambience;
        self.playing.retain(|&amb, fade| {
            let sound = &ambience[&amb];
            *fade = if amb == place { (*fade + step).min(1.0) } else { (*fade - step).max(0.0) };
            if *fade <= 0.0 && amb != place {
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
