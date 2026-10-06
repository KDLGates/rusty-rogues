//! Player classes, as data: who you play and what you start with. The class
//! screen (in `menu.rs`) reads these to describe each class, and `Game` reads the
//! same fields to set a run up, so a new class is one more entry in `ALL`.

use crate::tileset as ts;

/// What a class starts with and gains as it levels.
pub struct Template {
    pub hp: i32,
    /// Both ends of the attack roll.
    pub atk: (i32, i32),
    pub gold: i32,
    pub potions: i32,
    /// Gear tiers, as in `townsfolk::GEAR` (0 is the starting kit).
    pub weapon: u8,
    pub armor: u8,
    /// Gained on every level-up: max health, and both ends of the attack roll.
    pub hp_per_level: i32,
    pub atk_per_level: i32,
}

pub struct Class {
    /// Stable key, kept in saves. Never change it once shipped.
    pub id: &'static str,
    pub name: &'static str,
    /// A few words on how it plays.
    pub role: &'static str,
    /// Paragraphs of overview.
    pub overview: &'static [&'static str],
    /// What it carries at the start, one line each.
    pub kit: &'static [&'static str],
    /// (name, what it does): what sets it apart, beyond its numbers.
    pub traits: &'static [(&'static str, &'static str)],
    pub sprite: usize,
    pub start: Template,
}

pub const LAMPLIGHTER: Class = Class {
    id: "lamplighter",
    name: "Lamplighter",
    role: "Generalist",
    overview: &[
        "The last lamplighter Hollowmere has. Trained to carry light into dark places and \
         bring it back, never to fight in them, so the lamplighter makes do with a bit of everything: \
         steady in a scrap, quick on the feet, and never far from the torch that keeps the dark at bay.",
        "No strength is sharpened and no weakness laid bare. That makes the lamplighter the way to \
         learn the Underkeep, and the one every other calling will be measured against.",
    ],
    kit: &["A lantern on a hook", "No armor: Mara's shop sells weapons and armor in tiers"],
    traits: &[
        ("Torchbearer", "The torch is the only light underground."),
        ("Even-handed", "Nothing sharpened and nothing neglected, so every road is open."),
    ],
    sprite: ts::PLAYER,
    start: Template {
        hp: 30,
        atk: (2, 5),
        gold: 35,
        potions: 1,
        weapon: 0,
        armor: 0,
        hp_per_level: 12,
        atk_per_level: 2,
    },
};

/// Every class that can be chosen, in the order the class screen lists them.
pub const ALL: &[Class] = &[LAMPLIGHTER];

/// The class a run gets unless another is chosen.
pub const DEFAULT: &Class = &ALL[0];

/// The class with this saved key, if this build has it.
pub fn by_id(id: &str) -> Option<&'static Class> {
    ALL.iter().find(|c| c.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn classes_are_well_formed() {
        assert!(!ALL.is_empty());
        let ids: HashSet<_> = ALL.iter().map(|c| c.id).collect();
        assert_eq!(ids.len(), ALL.len(), "class ids are unique");
        for c in ALL {
            assert_eq!(by_id(c.id).map(|c| c.name), Some(c.name));
            assert!(c.start.hp > 0 && c.start.atk.0 <= c.start.atk.1 && c.start.gold >= 0 && c.start.potions >= 0);
            assert!(!c.overview.is_empty() && !c.kit.is_empty());
        }
    }
}
