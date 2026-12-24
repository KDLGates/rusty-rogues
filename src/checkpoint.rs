//! Checkpoints: a character as a typical run has it on first arriving at some depth, so a
//! mid or late game fight can be played, screenshotted or simulated without playing the
//! hours before it. `Game::start_at` builds one; `--kit NAME` on the command line starts there.
//!
//! The numbers are measured, not guessed: the balance bot's median clearing character on
//! arrival at each depth (`cargo test arrival_profile -- --ignored --nocapture` prints the
//! table). When the curve changes, rerun it and update the rows; a test checks that the rows
//! still agree with a bot that plays up to each depth.

/// A character at a point in a run.
pub struct Checkpoint {
    /// What `--kit` takes.
    pub name: &'static str,
    /// One line on where in a run this is.
    pub blurb: &'static str,
    /// The depth it stands at the stair of.
    pub depth: i32,
    pub level: i32,
    pub gold: i32,
    pub potions: i32,
    /// Gear tiers, as in `townsfolk::GEAR`.
    pub weapon: u8,
    pub armor: u8,
    /// Curios in the pouch.
    pub curios: usize,
}

/// Every checkpoint, shallowest first.
pub const ALL: &[Checkpoint] = &[
    Checkpoint {
        name: "crypt",
        blurb: "Early crypt, a level or two in: first kit from Mara, nothing yet earned",
        depth: 3,
        level: 2,
        gold: 40,
        potions: 3,
        weapon: 1,
        armor: 1,
        curios: 0,
    },
    Checkpoint {
        name: "warden",
        blurb: "The Warden's hall, as a clearing player meets it: the first real test",
        depth: 5,
        level: 4,
        gold: 30,
        potions: 4,
        weapon: 2,
        armor: 2,
        curios: 0,
    },
    Checkpoint {
        name: "caverns",
        blurb: "First caverns level, the Warden laid to rest behind",
        depth: 6,
        level: 5,
        gold: 100,
        potions: 4,
        weapon: 2,
        armor: 2,
        curios: 0,
    },
    Checkpoint {
        name: "mid",
        blurb: "Mid game: tier 3 gear, a curio, deep rats and cragbacks about",
        depth: 8,
        level: 7,
        gold: 80,
        potions: 3,
        weapon: 3,
        armor: 3,
        curios: 1,
    },
    Checkpoint {
        name: "deep",
        blurb: "Deep caverns, the Black Hollows: first of tier 4 gear",
        depth: 11,
        level: 9,
        gold: 220,
        potions: 3,
        weapon: 4,
        armor: 3,
        curios: 1,
    },
    Checkpoint {
        name: "late",
        blurb: "Late game: tier 4 gear throughout, two curios; where a clearing run usually ends",
        depth: 13,
        level: 11,
        gold: 270,
        potions: 3,
        weapon: 4,
        armor: 4,
        curios: 2,
    },
    Checkpoint {
        name: "endgame",
        blurb: "The far end: tier 5 gear, level 13; the best clearing runs, past where most end",
        depth: 15,
        level: 13,
        gold: 240,
        potions: 3,
        weapon: 5,
        armor: 5,
        curios: 2,
    },
];

/// The checkpoint called `name`, if there is one.
pub fn by_name(name: &str) -> Option<&'static Checkpoint> {
    ALL.iter().find(|c| c.name == name)
}

/// The checkpoint names, for a usage message.
pub fn names() -> String {
    ALL.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class;
    use crate::townsfolk::GEAR;

    #[test]
    fn checkpoints_are_well_formed() {
        let mut last = 0;
        for c in ALL {
            assert!(c.depth > last, "{} should be deeper than the one before", c.name);
            last = c.depth;
            assert_eq!(by_name(c.name).map(|c| c.depth), Some(c.depth));
            assert!(c.level >= 1 && c.gold >= 0 && c.potions >= 0 && c.potions <= crate::game::POTION_CAP);
            assert!(c.curios <= crate::curio::MAX_CARRIED);
            for (slot, tier) in [(crate::townsfolk::Slot::Weapon, c.weapon), (crate::townsfolk::Slot::Armor, c.armor)] {
                assert!(
                    tier == 0 || GEAR.iter().any(|g| g.slot == slot && g.tier == tier),
                    "{}: no tier {tier} for sale",
                    c.name
                );
            }
            assert!(!c.blurb.is_empty());
        }
        let names: std::collections::HashSet<_> = ALL.iter().map(|c| c.name).collect();
        assert_eq!(names.len(), ALL.len(), "checkpoint names are unique");
        assert!(class::DEFAULT.start.hp > 0);
    }
}
