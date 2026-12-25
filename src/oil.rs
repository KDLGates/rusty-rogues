//! Lamp oils: rare finds, laid up in chests, that change what the lamp flare does. The lamp
//! holds one at a time, for good, until another is poured in its place.
//!
//! This is plain data. An oil is an entry in `ALL` keyed by an `OilId`, and what it does is one
//! of the `Effect`s, which `Game::flare` carries out. A new oil with an effect listed here needs
//! only a row and a sprite.

use crate::tileset as ts;
use macroquad::prelude::Color;
use serde::{Deserialize, Serialize};

/// Which oil. Saved by name, so an oil can be added without disturbing runs in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum OilId {
    Ember,
    Frost,
    Storm,
    Grave,
}

/// Damage that keeps pace with the dungeon: a base, and so much more for each level down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Might(pub i32, pub f32);

impl Might {
    pub fn at(self, depth: i32) -> i32 {
        self.0 + (depth as f32 * self.1) as i32
    }
}

/// What an oil adds to the flare. Reaches are in tiles, and nothing reaches through a wall.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Effect {
    /// Foes the flare drives back burn for `secs`, hurt every `every` seconds. Water puts them out.
    Burn { secs: f32, every: f32, damage: Might },
    /// Foes within `reach` are frozen where they stand for `secs`, rather than driven back.
    Freeze { reach: i32, secs: f32 },
    /// Lightning strikes the nearest foe within `reach`, then leaps up to `leap` tiles from foe
    /// to foe, `foes` in all, costing each `stagger` seconds.
    Arc { reach: i32, leap: i32, foes: usize, stagger: f32, damage: Might },
    /// Foes within `reach` are marked for `secs`. One that dies marked bursts, hurting other
    /// monsters beside it.
    Mark { reach: i32, secs: f32, damage: Might },
}

pub struct Oil {
    pub id: OilId,
    pub name: &'static str,
    /// What the action bar calls the flare while this burns in the lamp: short, to fit under its slot.
    pub flare: &'static str,
    /// What it does, in a short sentence.
    pub blurb: &'static str,
    /// The banner on finding it.
    pub banner: &'static [&'static str],
    /// The colour of its flare, and of what it does to foes.
    pub colour: Color,
    pub sprite: usize,
    pub effect: Effect,
}

pub const ALL: [Oil; 4] = [
    Oil {
        id: OilId::Ember,
        name: "Ember oil",
        flare: "Ember",
        blurb: "Your flare sets the foes it drives back alight. Water puts them out.",
        banner: &["EMBER OIL", "Your flare sets foes alight"],
        colour: Color::new(1.0, 0.45, 0.15, 1.0),
        sprite: ts::OIL_EMBER,
        effect: Effect::Burn { secs: 3.0, every: 0.5, damage: Might(1, 0.25) },
    },
    Oil {
        id: OilId::Frost,
        name: "Frost oil",
        flare: "Frost",
        blurb: "Your flare reaches two tiles and freezes foes in place instead of driving them back.",
        banner: &["FROST OIL", "Your flare freezes foes where they stand"],
        colour: Color::new(0.55, 0.85, 1.0, 1.0),
        sprite: ts::OIL_FROST,
        effect: Effect::Freeze { reach: 2, secs: 2.5 },
    },
    Oil {
        id: OilId::Storm,
        name: "Storm oil",
        flare: "Storm",
        blurb: "Your flare also throws lightning that leaps from foe to foe.",
        banner: &["STORM OIL", "Your flare throws lightning from foe to foe"],
        colour: Color::new(0.98, 0.95, 0.45, 1.0),
        sprite: ts::OIL_STORM,
        effect: Effect::Arc { reach: 5, leap: 3, foes: 4, stagger: 0.5, damage: Might(4, 1.0) },
    },
    Oil {
        id: OilId::Grave,
        name: "Grave oil",
        flare: "Grave",
        blurb: "Your flare marks foes nearby. Slay one while the mark lasts and it bursts among the rest.",
        banner: &["GRAVE OIL", "Foes your flare marks burst when slain"],
        colour: Color::new(0.5, 0.95, 0.6, 1.0),
        sprite: ts::OIL_GRAVE,
        effect: Effect::Mark { reach: 3, secs: 6.0, damage: Might(6, 1.0) },
    },
];

impl OilId {
    pub fn oil(self) -> &'static Oil {
        ALL.iter().find(|o| o.id == self).expect("every oil is in ALL")
    }

    /// The oil a name such as `ember` stands for (the `--oil` flag).
    pub fn named(name: &str) -> Option<OilId> {
        ALL.iter().map(|o| o.id).find(|id| format!("{id:?}").eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_oil_is_in_the_table_once_with_its_own_name_and_sprite() {
        for (i, o) in ALL.iter().enumerate() {
            assert_eq!(o.id.oil().name, o.name);
            assert_eq!(OilId::named(&format!("{:?}", o.id).to_lowercase()), Some(o.id));
            for other in &ALL[..i] {
                assert!(other.id != o.id && other.name != o.name && other.sprite != o.sprite, "{} repeats", o.name);
            }
        }
        assert_eq!(OilId::named("lamp"), None);
    }
}
