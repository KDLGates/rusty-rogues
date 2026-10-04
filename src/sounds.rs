//! The sound catalog: every effect and ambience loop the game can play, and the
//! file each one is loaded from in `assets/sounds/`. This is plain data, so game
//! logic can request sounds without touching the audio device; `audio.rs` does
//! the playback.
//!
//! A sound named `hit` loads `hit.wav` (or `.mp3` or `.ogg`), plus any numbered takes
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
    WardenDeath,
    Alert,
    Coin,
    PotionPickup,
    Clapper,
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
    Bell,
}

pub const ALL_SFX: [Sfx; 27] = [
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
    Sfx::WardenDeath,
    Sfx::Alert,
    Sfx::Coin,
    Sfx::PotionPickup,
    Sfx::Clapper,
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
    Sfx::Bell,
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
            Sfx::WardenDeath => "death_warden",
            Sfx::Alert => "alert",
            Sfx::Coin => "coin",
            Sfx::PotionPickup => "potion_pickup",
            Sfx::Clapper => "clapper",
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
            Sfx::Bell => "bell",
        }
    }

    /// Mix level relative to other effects. Frequent sounds sit lower.
    pub fn volume(self) -> f32 {
        match self {
            Sfx::Step | Sfx::MenuMove => 0.3,
            Sfx::Splash | Sfx::Talk | Sfx::MenuBack => 0.4,
            Sfx::Swing | Sfx::Coin | Sfx::PotionPickup | Sfx::Alert | Sfx::MenuConfirm | Sfx::Denied => 0.5,
            Sfx::Hit | Sfx::Drink | Sfx::Stairs | Sfx::Rope | Sfx::Purchase => 0.6,
            Sfx::RatDeath | Sfx::SlimeDeath | Sfx::GoblinDeath => 0.6,
            // Bony clatter and sharp crits are spiky and level quieter, so they sit higher.
            Sfx::SkeletonDeath | Sfx::WardenDeath => 0.9,
            Sfx::Clapper => 0.7,
            Sfx::Hurt | Sfx::LevelUp => 0.75,
            Sfx::Crit => 1.0,
            Sfx::PlayerDeath => 0.9,
            Sfx::Bell => 1.0,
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

#[cfg(test)]
mod tests {
    use super::*;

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
