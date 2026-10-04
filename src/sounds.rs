//! The sound catalog: every effect and ambience loop the game can play, and the
//! file each one is loaded from in `assets/sounds/`. This is plain data, so game
//! logic can request sounds without touching the audio device; `audio.rs` does
//! the playback.
//!
//! A sound named `hit` loads `hit.ogg` (or `.wav`), plus any numbered takes
//! `hit_1` to `hit_9`; one take is picked at random each time it plays. Missing
//! files are simply silent. `resources/audio.md` has a generation prompt for
//! every sound listed here, which a test enforces.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Sfx {
    Step,
    Splash,
    Swing,
    Hit,
    Crit,
    Hurt,
    RatDeath,
    SlimeDeath,
    GoblinDeath,
    SkeletonDeath,
    Alert,
    Coin,
    PotionPickup,
    Drink,
    LevelUp,
    Stairs,
    Rope,
    PlayerDeath,
    MenuMove,
    MenuConfirm,
    MenuBack,
    Talk,
    Purchase,
    Denied,
}

pub const ALL_SFX: [Sfx; 24] = [
    Sfx::Step,
    Sfx::Splash,
    Sfx::Swing,
    Sfx::Hit,
    Sfx::Crit,
    Sfx::Hurt,
    Sfx::RatDeath,
    Sfx::SlimeDeath,
    Sfx::GoblinDeath,
    Sfx::SkeletonDeath,
    Sfx::Alert,
    Sfx::Coin,
    Sfx::PotionPickup,
    Sfx::Drink,
    Sfx::LevelUp,
    Sfx::Stairs,
    Sfx::Rope,
    Sfx::PlayerDeath,
    Sfx::MenuMove,
    Sfx::MenuConfirm,
    Sfx::MenuBack,
    Sfx::Talk,
    Sfx::Purchase,
    Sfx::Denied,
];

impl Sfx {
    /// File name in `assets/sounds/`, without extension.
    pub fn file(self) -> &'static str {
        match self {
            Sfx::Step => "step",
            Sfx::Splash => "splash",
            Sfx::Swing => "swing",
            Sfx::Hit => "hit",
            Sfx::Crit => "crit",
            Sfx::Hurt => "hurt",
            Sfx::RatDeath => "death_rat",
            Sfx::SlimeDeath => "death_slime",
            Sfx::GoblinDeath => "death_goblin",
            Sfx::SkeletonDeath => "death_skeleton",
            Sfx::Alert => "alert",
            Sfx::Coin => "coin",
            Sfx::PotionPickup => "potion_pickup",
            Sfx::Drink => "drink",
            Sfx::LevelUp => "level_up",
            Sfx::Stairs => "stairs",
            Sfx::Rope => "rope",
            Sfx::PlayerDeath => "player_death",
            Sfx::MenuMove => "ui_move",
            Sfx::MenuConfirm => "ui_confirm",
            Sfx::MenuBack => "ui_back",
            Sfx::Talk => "talk",
            Sfx::Purchase => "purchase",
            Sfx::Denied => "denied",
        }
    }

    /// Mix level relative to other effects. Frequent sounds sit lower.
    pub fn volume(self) -> f32 {
        match self {
            Sfx::Step | Sfx::MenuMove => 0.3,
            Sfx::Splash | Sfx::Talk | Sfx::MenuBack => 0.4,
            Sfx::Swing | Sfx::Coin | Sfx::PotionPickup | Sfx::Alert | Sfx::MenuConfirm | Sfx::Denied => 0.5,
            Sfx::Hit | Sfx::Drink | Sfx::Stairs | Sfx::Rope | Sfx::Purchase => 0.6,
            Sfx::RatDeath | Sfx::SlimeDeath | Sfx::GoblinDeath | Sfx::SkeletonDeath => 0.6,
            Sfx::Crit | Sfx::Hurt | Sfx::LevelUp => 0.75,
            Sfx::PlayerDeath => 0.9,
        }
    }
}

/// The looping background for each kind of place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Ambience {
    Town,
    Crypt,
    Caverns,
}

impl Ambience {
    pub const ALL: [Ambience; 3] = [Ambience::Town, Ambience::Crypt, Ambience::Caverns];

    pub fn file(self) -> &'static str {
        match self {
            Ambience::Town => "ambience_town",
            Ambience::Crypt => "ambience_crypt",
            Ambience::Caverns => "ambience_caverns",
        }
    }

    pub fn volume(self) -> f32 {
        match self {
            Ambience::Town => 0.5,
            Ambience::Crypt | Ambience::Caverns => 0.6,
        }
    }
}

/// Checks a sound file's header before handing it to the decoder, which panics
/// on anything that isn't mono or stereo PCM WAV or Ogg Vorbis.
pub fn check_header(bytes: &[u8]) -> Result<(), String> {
    let find =
        |needle: &[u8], limit: usize| bytes[..bytes.len().min(limit)].windows(needle.len()).position(|w| w == needle);
    let channels = if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        let at = find(b"fmt ", 256).ok_or("WAV file without a format chunk")?;
        let field = |offset: usize| {
            bytes
                .get(at + offset..at + offset + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .ok_or("truncated WAV header")
        };
        // 1 = integer PCM, 3 = float PCM, 0xFFFE = extensible (PCM in practice).
        if !matches!(field(8)?, 1 | 3 | 0xFFFE) {
            return Err("compressed WAV; export uncompressed PCM instead".into());
        }
        field(10)?
    } else if bytes.starts_with(b"OggS") {
        let at = find(b"\x01vorbis", 512).ok_or("Ogg file that isn't Vorbis (Opus isn't supported)")?;
        *bytes.get(at + 11).ok_or("truncated Ogg header")? as u16
    } else {
        return Err("not a WAV or Ogg Vorbis file (MP3 isn't supported; convert it)".into());
    };
    match channels {
        1 | 2 => Ok(()),
        n => Err(format!("{n} audio channels; only mono or stereo is supported")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(format: u16, channels: u16) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        b.extend(format.to_le_bytes());
        b.extend(channels.to_le_bytes());
        b.extend([0; 12]);
        b
    }

    fn ogg(channels: u8) -> Vec<u8> {
        let mut b = b"OggS".to_vec();
        b.extend([0; 24]);
        b.extend(b"\x01vorbis\0\0\0\0");
        b.push(channels);
        b
    }

    #[test]
    fn headers_are_checked_before_decoding() {
        assert!(check_header(&wav(1, 1)).is_ok());
        assert!(check_header(&wav(3, 2)).is_ok());
        assert!(check_header(&wav(1, 6)).is_err(), "5.1 surround");
        assert!(check_header(&wav(2, 2)).is_err(), "ADPCM");
        assert!(check_header(&ogg(2)).is_ok());
        assert!(check_header(&ogg(6)).is_err());
        assert!(check_header(b"ID3\x04 an mp3").is_err());
        assert!(check_header(b"").is_err());
    }

    #[test]
    fn file_names_are_unique() {
        let mut names: Vec<&str> =
            ALL_SFX.iter().map(|s| s.file()).chain(Ambience::ALL.iter().map(|a| a.file())).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn the_prompt_sheet_covers_every_sound() {
        let sheet = include_str!("../resources/audio.md");
        for name in ALL_SFX.iter().map(|s| s.file()).chain(Ambience::ALL.iter().map(|a| a.file())) {
            assert!(sheet.contains(&format!("`{name}`")), "resources/audio.md has no entry for `{name}`");
        }
    }
}
