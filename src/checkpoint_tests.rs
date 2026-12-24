//! Checks on the checkpoint table that need the rest of the game. They live apart from `checkpoint.rs` because
//! the development launcher includes that file on its own, and it can't see the game's other modules.

use crate::checkpoint::*;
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
