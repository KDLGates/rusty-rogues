//! Curios: rare trinkets that each bend one rule for the lamplighter who carries
//! them. They turn up in monster closets and behind cracked walls, are never
//! sold, and at most `MAX_CARRIED` can be carried: finding another means leaving
//! one behind. Any can be put down again from the trinkets page, except the few
//! that are cursed: stronger, each with a cost, and carried to the end of the run.
//!
//! This is plain data. A curio is an entry in `ALL` keyed by a `CurioId`; the
//! rule it bends is applied where game logic asks `Game::has_curio` (see
//! `game.rs`). Other systems that hand out curios (bounties, the town's
//! restorations) draw from the same pool through `Game::roll_curio`.

use crate::restore::Restoration;
use crate::tileset as ts;
use serde::{Deserialize, Serialize};

/// How many curios the lamplighter can carry at once.
pub const MAX_CARRIED: usize = 3;

/// Which curio. Saved by name, so a curio can be added to `ALL` (and here)
/// without disturbing runs in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CurioId {
    RatBoneCharm,
    WardensKeys,
    CloversCollar,
    PellsFleece,
    WickAsh,
    WellBucket,
    NaveRibbon,
    HeadsmansWhetstone,
    GraveTallow,
    CrackedLens,
}

pub struct Curio {
    pub id: CurioId,
    pub name: &'static str,
    /// What it does, in a short sentence.
    pub blurb: &'static str,
    /// What it costs, if it is cursed. A cursed curio is never picked up without
    /// asking, and once taken can't be put down or left behind for the rest of the run.
    pub curse: Option<&'static str>,
    /// Its cell in the tileset: the item on the ground and the icon in the HUD.
    pub sprite: usize,
    /// Whether it can turn up yet. A curio whose rule needs a mechanic that
    /// hasn't landed stays out of the pool.
    pub live: bool,
    /// The restoration of Hollowmere that lets it turn up, if any: a curio of the
    /// town's, found in the dungeon only once the town has been given to. A daily
    /// descent leaves these out, so everyone's dungeon holds the same finds.
    pub unlocked_by: Option<Restoration>,
}

#[rustfmt::skip]
pub const ALL: [Curio; 10] = [
    Curio {
        id: CurioId::RatBoneCharm,
        name: "Rat-bone charm",
        blurb: "Rats want no part of you, and keep their distance unless cornered.",
        curse: None,
        sprite: ts::CHARM,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::WardensKeys,
        name: "Warden's ring of keys",
        blurb: "Packs lying in wait in closets are slow to wake when they see you.",
        curse: None,
        sprite: ts::KEYS,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::CloversCollar,
        name: "Clover's collar",
        blurb: "Monsters notice you only from two tiles nearer than usual.",
        curse: None,
        sprite: ts::COLLAR,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::PellsFleece,
        name: "Pell's lucky fleece",
        blurb: "Once on each level, a killing blow leaves you at 1 HP instead.",
        curse: None,
        sprite: ts::FLEECE,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::WickAsh,
        name: "Wick-ash",
        blurb: "The lamp flare also heals you a little for each foe it drives back.",
        curse: None,
        sprite: ts::ASH,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::WellBucket,
        name: "Well-bucket",
        blurb: "Potions go down twice as fast, and heal a quarter less.",
        curse: None,
        sprite: ts::BUCKET,
        live: true,
        unlocked_by: Some(Restoration::Winch),
    },
    Curio {
        id: CurioId::NaveRibbon,
        name: "Nave ribbon",
        blurb: "Patrollers never grow wary of doors you leave open.",
        curse: None,
        sprite: ts::RIBBON,
        live: true,
        unlocked_by: Some(Restoration::Banners),
    },
    Curio {
        id: CurioId::HeadsmansWhetstone,
        name: "Headsman's whetstone",
        blurb: "Your blows deal half again as much damage.",
        curse: Some("Every blow you take deals a quarter more."),
        sprite: ts::WHETSTONE,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::GraveTallow,
        name: "Grave-tallow",
        blurb: "Every creature you slay gives you back 3 HP.",
        curse: Some("Potions heal you only half as much."),
        sprite: ts::TALLOW,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::CrackedLens,
        name: "Cracked lens",
        blurb: "The lamp flare recovers in half the time.",
        curse: Some("Monsters notice you from as far as your lamp shines, and keep your trail twice as long."),
        sprite: ts::LENS,
        live: true,
        unlocked_by: None,
    },
];

/// How often a curio that turns up is a cursed one, while any are left to find.
pub const CURSED_SHARE: f32 = 0.15;

/// Where a curio on the trinkets page is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whereabouts {
    Carried,
    /// Lying on this depth (0 for the town), seen or put down there.
    Lying(i32),
    /// Met before, in this run or an earlier one, but not in reach of this one.
    Known,
}

impl CurioId {
    /// The name it is remembered by in the profile and in saves.
    pub fn key(self) -> String {
        format!("{self:?}")
    }

    pub fn cursed(self) -> bool {
        self.curio().curse.is_some()
    }

    pub fn curio(self) -> &'static Curio {
        ALL.iter().find(|c| c.id == self).expect("every curio is in ALL")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursed_curios_are_the_few() {
        let cursed = ALL.iter().filter(|c| c.curse.is_some()).count();
        assert!(cursed * 2 < ALL.len() && CURSED_SHARE <= 0.2, "{cursed} of {}", ALL.len());
    }

    #[test]
    fn every_curio_is_in_the_table_once_with_its_own_name_and_sprite() {
        for (i, c) in ALL.iter().enumerate() {
            assert_eq!(c.id.curio().name, c.name);
            for other in &ALL[..i] {
                assert!(other.id != c.id, "{} listed twice", c.name);
                assert!(other.name != c.name && other.sprite != c.sprite, "{} shares a name or sprite", c.name);
            }
        }
    }
}
