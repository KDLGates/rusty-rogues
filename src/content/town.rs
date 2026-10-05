//! Hollowmere's layout as data: where the abbey, the bell tower, the lanes, the
//! houses, the well and the pond stand, and where each townsperson keeps to. The
//! generator in `map.rs` stamps these onto a meadow in order and lets the seed
//! ragged the forest edge, crumble the abbey's walls and scatter a few trees.

use crate::map::Tile;
use macroquad::prelude::{IVec2, ivec2};

/// Walls round the rectangle `min..=max`, `floor` inside, and an optional door.
pub struct Building {
    pub min: IVec2,
    pub max: IVec2,
    pub floor: Tile,
    /// Where the door is, and whether it stands shut or open.
    pub door: Option<(IVec2, Tile)>,
}

/// A rectangle of ground, corner to corner inclusive: a lane of cobbles, or the nave.
pub struct Area {
    pub min: IVec2,
    pub max: IVec2,
}

pub struct Town {
    pub size: IVec2,
    /// The ruin round the stair down: its walls, an open nave inside them, pillars
    /// in the nave and the stair itself.
    pub abbey: Building,
    pub nave: Area,
    pub pillars: &'static [IVec2],
    pub stair: IVec2,
    /// Stretches of the abbey's wall within this many tiles of this column are kept whole.
    pub whole_wall: (i32, i32),
    /// The bell tower, and its ladder up to the belfry.
    pub tower: Building,
    pub tower_ladder: IVec2,
    pub lanes: &'static [Area],
    /// Houses with a door each; the shop's sign hangs beside the door of `shop`.
    pub houses: &'static [Building],
    pub shop: usize,
    pub shop_sign: IVec2,
    /// The old well, which is plain water until a rope is found in it, and the
    /// water round it.
    pub well: IVec2,
    pub well_water: &'static [IVec2],
    /// An elliptical pond: centre, radii, and the box to test within.
    pub pond: Pond,
    pub start: IVec2,
    /// Where each townsperson (by `Townsperson::id`) keeps to.
    pub homes: &'static [(&'static str, IVec2)],
    /// Spots in the street that passers-by walk between.
    pub errands: &'static [IVec2],
    /// The middle of the meadow where the sheep graze.
    pub pasture: IVec2,
}

pub struct Pond {
    pub centre: (f32, f32),
    pub radii: (f32, f32),
    pub min: IVec2,
    pub max: IVec2,
}

pub static TOWN: Town = Town {
    size: ivec2(56, 36),
    abbey: Building { min: ivec2(19, 2), max: ivec2(36, 10), floor: Tile::Floor, door: None },
    nave: Area { min: ivec2(20, 3), max: ivec2(35, 9) },
    pillars: &[ivec2(22, 5), ivec2(22, 7), ivec2(33, 5), ivec2(33, 7)],
    stair: ivec2(28, 5),
    whole_wall: (27, 2),
    tower: Building {
        min: ivec2(13, 3),
        max: ivec2(17, 8),
        floor: Tile::Floor,
        door: Some((ivec2(15, 8), Tile::Door)),
    },
    tower_ladder: ivec2(15, 4),
    lanes: &[
        // The road north to the abbey, and the street across town.
        Area { min: ivec2(27, 10), max: ivec2(28, 35) },
        Area { min: ivec2(5, 20), max: ivec2(50, 21) },
    ],
    houses: &[
        // The shop.
        Building {
            min: ivec2(6, 13),
            max: ivec2(16, 18),
            floor: Tile::Wood,
            door: Some((ivec2(11, 18), Tile::OpenDoor)),
        },
        Building { min: ivec2(39, 12), max: ivec2(47, 18), floor: Tile::Wood, door: Some((ivec2(43, 18), Tile::Door)) },
        Building { min: ivec2(39, 23), max: ivec2(47, 29), floor: Tile::Wood, door: Some((ivec2(43, 23), Tile::Door)) },
        Building { min: ivec2(6, 24), max: ivec2(14, 30), floor: Tile::Wood, door: Some((ivec2(10, 24), Tile::Door)) },
    ],
    shop: 0,
    shop_sign: ivec2(12, 18),
    well: ivec2(31, 23),
    well_water: &[ivec2(31, 23), ivec2(32, 23), ivec2(31, 24), ivec2(32, 24)],
    pond: Pond { centre: (20.0, 28.0), radii: (3.6, 2.3), min: ivec2(15, 24), max: ivec2(25, 32) },
    start: ivec2(27, 31),
    homes: &[
        ("mara", ivec2(11, 15)),  // In her shop.
        ("edric", ivec2(25, 12)), // By the abbey.
        ("hask", ivec2(30, 30)),  // On the road in.
        ("pell", ivec2(44, 20)),  // On the street.
        ("wren", ivec2(24, 26)),  // By the pond.
    ],
    // Passers-by go between the house doors, the shop, the well, the pond and the
    // abbey road.
    errands: &[
        ivec2(11, 19),
        ivec2(43, 19),
        ivec2(43, 22),
        ivec2(10, 22),
        ivec2(30, 22),
        ivec2(20, 23),
        ivec2(27, 12),
        ivec2(15, 9),
        ivec2(50, 21),
        ivec2(28, 31),
    ],
    pasture: ivec2(35, 29),
};

/// The top of the bell tower, a small room of its own: the great bell hangs from
/// a beam over `bell`'s tile, whose rope is rung from `bell`, and a trapdoor
/// leads back down at `hatch`.
pub struct Belfry {
    pub size: IVec2,
    pub bell: IVec2,
    pub hatch: IVec2,
}

pub static BELFRY: Belfry = Belfry { size: ivec2(9, 7), bell: ivec2(4, 3), hatch: ivec2(4, 5) };
