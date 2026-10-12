//! Curios: rare trinkets that each bend one rule for the lamplighter who carries
//! them. They turn up in monster closets and behind cracked walls, are never
//! sold, and at most `MAX_CARRIED` can be carried: finding another means leaving
//! one behind.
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
}

pub struct Curio {
    pub id: CurioId,
    pub name: &'static str,
    /// What it does, in a short sentence.
    pub blurb: &'static str,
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
pub const ALL: [Curio; 7] = [
    Curio {
        id: CurioId::RatBoneCharm,
        name: "Rat-bone charm",
        blurb: "Rats want no part of you, and keep their distance unless cornered.",
        sprite: ts::CHARM,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::WardensKeys,
        name: "Warden's ring of keys",
        blurb: "Packs lying in wait in closets are slow to wake when they see you.",
        sprite: ts::KEYS,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::CloversCollar,
        name: "Clover's collar",
        blurb: "Monsters notice you only from two tiles nearer than usual.",
        sprite: ts::COLLAR,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::PellsFleece,
        name: "Pell's lucky fleece",
        blurb: "Once on each level, a killing blow leaves you at 1 HP instead.",
        sprite: ts::FLEECE,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::WickAsh,
        name: "Wick-ash",
        blurb: "The lamp flare also heals you a little for each foe it drives back.",
        sprite: ts::ASH,
        live: true,
        unlocked_by: None,
    },
    Curio {
        id: CurioId::WellBucket,
        name: "Well-bucket",
        blurb: "Potions go down twice as fast, and heal a quarter less.",
        sprite: ts::BUCKET,
        live: true,
        unlocked_by: Some(Restoration::Winch),
    },
    Curio {
        id: CurioId::NaveRibbon,
        name: "Nave ribbon",
        blurb: "Patrollers never grow wary of doors you leave open.",
        sprite: ts::RIBBON,
        live: true,
        unlocked_by: Some(Restoration::Banners),
    },
];

impl CurioId {
    pub fn curio(self) -> &'static Curio {
        ALL.iter().find(|c| c.id == self).expect("every curio is in ALL")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
