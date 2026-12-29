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
    GloamwingDeath,
    CragbackDeath,
    SlagspitterDeath,
    HollowMotherDeath,
    Deflect,
    WardenDeath,
    WardenChain,
    WardenCleave,
    SlagLob,
    SlagImpact,
    EggBreak,
    SacHatch,
    EelCharge,
    EelShock,
    EelDeath,
    Alert,
    Coin,
    PotionPickup,
    Clapper,
    Drink,
    Flare,
    LevelUp,
    Stairs,
    Rope,
    WellDrain,
    PlayerDeath,
    MenuMove,
    MenuConfirm,
    MenuBack,
    Talk,
    Purchase,
    Denied,
    Bell,
    DoorOpen,
    DoorClose,
    BrazierLight,
    EmberFlare,
    WallCrack,
    WallBreak,
    Curio,
    ChestOpen,
    RestlessRise,
    LaidToRest,
}

pub const ALL_SFX: [Sfx; 53] = [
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
    Sfx::GloamwingDeath,
    Sfx::CragbackDeath,
    Sfx::SlagspitterDeath,
    Sfx::HollowMotherDeath,
    Sfx::Deflect,
    Sfx::WardenDeath,
    Sfx::WardenChain,
    Sfx::WardenCleave,
    Sfx::SlagLob,
    Sfx::SlagImpact,
    Sfx::EggBreak,
    Sfx::SacHatch,
    Sfx::EelCharge,
    Sfx::EelShock,
    Sfx::EelDeath,
    Sfx::Alert,
    Sfx::Coin,
    Sfx::PotionPickup,
    Sfx::Clapper,
    Sfx::Drink,
    Sfx::Flare,
    Sfx::LevelUp,
    Sfx::Stairs,
    Sfx::Rope,
    Sfx::WellDrain,
    Sfx::PlayerDeath,
    Sfx::MenuMove,
    Sfx::MenuConfirm,
    Sfx::MenuBack,
    Sfx::Talk,
    Sfx::Purchase,
    Sfx::Denied,
    Sfx::Bell,
    Sfx::DoorOpen,
    Sfx::DoorClose,
    Sfx::BrazierLight,
    Sfx::EmberFlare,
    Sfx::WallCrack,
    Sfx::WallBreak,
    Sfx::Curio,
    Sfx::ChestOpen,
    Sfx::RestlessRise,
    Sfx::LaidToRest,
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
            Sfx::GloamwingDeath => "death_gloamwing",
            Sfx::CragbackDeath => "death_cragback",
            Sfx::SlagspitterDeath => "death_slagspitter",
            Sfx::HollowMotherDeath => "death_hollow_mother",
            Sfx::Deflect => "deflect",
            Sfx::WardenDeath => "death_warden",
            Sfx::WardenChain => "warden_chain",
            Sfx::WardenCleave => "warden_cleave",
            Sfx::SlagLob => "slag_lob",
            Sfx::SlagImpact => "slag_impact",
            Sfx::EggBreak => "egg_break",
            Sfx::SacHatch => "sac_hatch",
            Sfx::EelCharge => "eel_charge",
            Sfx::EelShock => "eel_shock",
            Sfx::EelDeath => "death_eel",
            Sfx::Alert => "alert",
            Sfx::Coin => "coin",
            Sfx::PotionPickup => "potion_pickup",
            Sfx::Clapper => "clapper",
            Sfx::Drink => "drink",
            Sfx::Flare => "flare",
            Sfx::LevelUp => "level_up",
            Sfx::Stairs => "stairs",
            Sfx::Rope => "rope",
            Sfx::WellDrain => "well_drain",
            Sfx::PlayerDeath => "player_death",
            Sfx::MenuMove => "ui_move",
            Sfx::MenuConfirm => "ui_confirm",
            Sfx::MenuBack => "ui_back",
            Sfx::Talk => "talk",
            Sfx::Purchase => "purchase",
            Sfx::Denied => "denied",
            Sfx::Bell => "bell",
            Sfx::DoorOpen => "door_open",
            Sfx::DoorClose => "door_close",
            Sfx::BrazierLight => "brazier_light",
            Sfx::EmberFlare => "ember_flare",
            Sfx::WallCrack => "wall_crack",
            Sfx::WallBreak => "wall_break",
            Sfx::Curio => "curio",
            Sfx::ChestOpen => "chest_open",
            Sfx::RestlessRise => "restless_rise",
            Sfx::LaidToRest => "laid_to_rest",
        }
    }

    /// Mix level relative to other effects. Frequent sounds sit lower.
    pub fn volume(self) -> f32 {
        match self {
            Sfx::Step | Sfx::MenuMove => 0.3,
            Sfx::Splash | Sfx::Talk | Sfx::MenuBack | Sfx::DoorClose => 0.4,
            Sfx::Swing | Sfx::Coin | Sfx::PotionPickup | Sfx::Alert | Sfx::MenuConfirm | Sfx::Denied => 0.5,
            Sfx::DoorOpen | Sfx::Curio => 0.5,
            Sfx::WallCrack => 0.7,
            Sfx::WallBreak | Sfx::WellDrain => 0.8,
            Sfx::EmberFlare => 0.4,
            Sfx::BrazierLight | Sfx::ChestOpen | Sfx::RestlessRise | Sfx::LaidToRest => 0.7,
            Sfx::Hit | Sfx::Deflect | Sfx::Drink | Sfx::Stairs | Sfx::Rope | Sfx::Purchase => 0.6,
            Sfx::RatDeath | Sfx::SlimeDeath | Sfx::GoblinDeath | Sfx::GloamwingDeath | Sfx::CragbackDeath => 0.6,
            Sfx::SlagspitterDeath | Sfx::HollowMotherDeath | Sfx::EggBreak | Sfx::SacHatch => 0.6,
            Sfx::SlagLob | Sfx::SlagImpact => 0.7,
            Sfx::EelDeath => 0.6,
            // Bony clatter and sharp crits are spiky and level quieter, so they sit higher.
            Sfx::SkeletonDeath | Sfx::WardenDeath => 0.9,
            Sfx::Clapper | Sfx::WardenChain | Sfx::WardenCleave | Sfx::Flare => 0.7,
            Sfx::EelCharge => 0.6,
            Sfx::EelShock => 0.9,
            Sfx::Hurt | Sfx::LevelUp => 0.75,
            Sfx::Crit => 1.0,
            Sfx::PlayerDeath => 0.9,
            Sfx::Bell => 1.0,
        }
    }

    /// A sound to play instead while this one has no files yet, so a newly
    /// catalogued sound isn't silent before it has been generated.
    pub fn stand_in(self) -> Option<Sfx> {
        match self {
            Sfx::WardenDeath => Some(Sfx::SkeletonDeath),
            Sfx::Clapper => Some(Sfx::Coin),
            Sfx::BrazierLight | Sfx::EmberFlare => Some(Sfx::Swing),
            Sfx::SlagspitterDeath => Some(Sfx::CragbackDeath),
            Sfx::HollowMotherDeath | Sfx::EggBreak | Sfx::SacHatch => Some(Sfx::SlimeDeath),
            Sfx::SlagLob => Some(Sfx::Swing),
            Sfx::SlagImpact | Sfx::WellDrain => Some(Sfx::Splash),
            Sfx::WallCrack => Some(Sfx::Hit),
            Sfx::WallBreak => Some(Sfx::CragbackDeath),
            Sfx::Curio => Some(Sfx::Coin),
            Sfx::ChestOpen => Some(Sfx::DoorOpen),
            Sfx::RestlessRise => Some(Sfx::SkeletonDeath),
            Sfx::LaidToRest => Some(Sfx::LevelUp),
            Sfx::Flare => Some(Sfx::LevelUp),
            _ => None,
        }
    }
}

/// The looping backgrounds. Each kind of place has a bed that plays throughout
/// it; layers play on top of it near what makes them (see `Game::ambience`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Ambience {
    Town,
    Undercroft,
    Crypt,
    Ossuary,
    Caverns,
    DrownedCaves,
    BlackHollows,
    /// Layer: lapping and trickling near water.
    Water,
    /// Layer: the flutter of shrine candles.
    Candles,
    /// Layer: the Warden's hall, while the Warden still stands.
    WardenHall,
}

impl Ambience {
    pub const ALL: [Ambience; 10] = [
        Ambience::Town,
        Ambience::Undercroft,
        Ambience::Crypt,
        Ambience::Ossuary,
        Ambience::Caverns,
        Ambience::DrownedCaves,
        Ambience::BlackHollows,
        Ambience::Water,
        Ambience::Candles,
        Ambience::WardenHall,
    ];

    pub fn file(self) -> &'static str {
        match self {
            Ambience::Town => "ambience_town",
            Ambience::Undercroft => "ambience_undercroft",
            Ambience::Crypt => "ambience_crypt",
            Ambience::Ossuary => "ambience_ossuary",
            Ambience::Caverns => "ambience_caverns",
            Ambience::DrownedCaves => "ambience_drowned",
            Ambience::BlackHollows => "ambience_hollows",
            Ambience::Water => "ambience_water",
            Ambience::Candles => "ambience_candles",
            Ambience::WardenHall => "ambience_warden_hall",
        }
    }

    pub fn volume(self) -> f32 {
        match self {
            Ambience::Town | Ambience::Water => 0.5,
            Ambience::Candles => 0.4,
            // Background: it runs under everything on its floors, and the music with it.
            Ambience::DrownedCaves => 0.22,
            _ => 0.6,
        }
    }

    /// Whether this plays throughout a kind of place, rather than near something in it.
    #[cfg(test)]
    pub fn is_bed(self) -> bool {
        !matches!(self, Ambience::Water | Ambience::Candles | Ambience::WardenHall)
    }

    /// A bed to play instead while this one has no file yet, so a newly
    /// catalogued place isn't silent before its track has been generated.
    /// Layers have none: they are only ever extra.
    pub fn stand_in(self) -> Option<Ambience> {
        None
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

    fn has_file(name: &str) -> bool {
        let stems = std::iter::once(name.to_string()).chain((1..=9).map(|n| format!("{name}_{n}")));
        stems
            .flat_map(|s| ["wav", "mp3", "ogg"].map(|e| format!("assets/sounds/{s}.{e}")))
            .any(|p| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(p).exists())
    }

    /// Every effect has a file in `assets/sounds/`, or a stand-in that does.
    #[test]
    fn every_effect_can_be_heard() {
        for sfx in ALL_SFX {
            let heard = has_file(sfx.file()) || sfx.stand_in().is_some_and(|s| has_file(s.file()));
            assert!(heard, "no file or stand-in file for `{}`", sfx.file());
            assert!(sfx.stand_in().is_none_or(|s| s.stand_in().is_none()), "`{}` stands in for a stand-in", sfx.file());
        }
    }

    /// Every place has a bed with a file, or a stand-in bed that has one.
    #[test]
    fn every_place_has_a_bed() {
        for amb in Ambience::ALL.into_iter().filter(|a| a.is_bed()) {
            let heard = has_file(amb.file()) || amb.stand_in().is_some_and(|s| has_file(s.file()));
            assert!(heard, "no file or stand-in file for `{}`", amb.file());
            assert!(
                amb.stand_in().is_none_or(|s| s.is_bed() && s.stand_in().is_none()),
                "bad stand-in for `{}`",
                amb.file()
            );
        }
        assert!(Ambience::ALL.iter().all(|a| a.is_bed() || a.stand_in().is_none()));
    }

    #[test]
    fn the_prompt_sheet_covers_every_sound() {
        let sheet = include_str!("../resources/audio.md");
        for name in ALL_SFX.iter().map(|s| s.file()).chain(Ambience::ALL.iter().map(|a| a.file())) {
            assert!(sheet.contains(&format!("`{name}`")), "resources/audio.md has no entry for `{name}`");
        }
    }
}
