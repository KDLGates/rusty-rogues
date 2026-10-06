//! Hollowmere's layout as data: where the abbey, the bell tower, the lanes, the
//! houses, the well and the pond stand, and where each townsperson keeps to. The
//! generator in `map.rs` stamps these onto a meadow in order and lets the seed
//! ragged the forest edge, crumble the abbey's walls and scatter a few trees.

use super::props::Decor;
use crate::map::Tile;
use crate::restore::Restoration;
use crate::tileset as ts;
use macroquad::prelude::{IVec2, ivec2};

/// Walls round the rectangle `min..=max`, `floor` inside, and an optional door.
pub struct Building {
    pub min: IVec2,
    pub max: IVec2,
    pub floor: Tile,
    /// Where the door is, and whether it stands shut or open.
    pub door: Option<(IVec2, Tile)>,
    /// A sign (position on the wall, sprite) hung beside its door, for a trade.
    pub sign: Option<(IVec2, usize)>,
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
    /// Houses with a door each.
    pub houses: &'static [Building],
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
    /// The furniture, laid in order (the seed's dice are rolled in this order too).
    pub furnishings: &'static [Furnishing],
    /// The pieces of the town that what Hollowmere has been given mends.
    pub fixtures: &'static [Fixture],
}

/// A piece of the town that a restoration changes: each place is set to `undone` until
/// the work is paid for and to `done` after. Every fixture is decor, so none is in anyone's
/// way, and it is set outright whenever the town is dressed, so doing it again is harmless.
pub struct Fixture {
    pub by: Restoration,
    pub undone: Decor,
    pub done: Decor,
    /// What the tile must be for the fixture to go there.
    pub on: Tile,
    /// For a hung fixture: what must lie just below the place, so it faces into a room (the
    /// stretch of wall that has crumbled away has nothing to hang from).
    pub facing: Option<Tile>,
    pub at: &'static [IVec2],
}

/// One step in furnishing the town. Anything laid on a tile that isn't bare floor
/// or boards is skipped.
pub enum Furnishing {
    /// A prop on each of these tiles.
    Lay(Decor, &'static [(i32, i32)]),
    /// A prop on each tile, but each one worn down to `worn` with this chance.
    Worn { decor: Decor, worn: Decor, chance: f32, at: &'static [(i32, i32)] },
    /// A prop hung on each of these wall tiles that look onto a room.
    Hang(Decor, &'static [i32], i32),
    /// This many props on random tiles in the box `x` by `y`, each range half-open.
    Scatter { decor: Decor, count: usize, x: (i32, i32), y: (i32, i32) },
}

pub struct Pond {
    pub centre: (f32, f32),
    pub radii: (f32, f32),
    pub min: IVec2,
    pub max: IVec2,
}

pub static TOWN: Town = Town {
    size: ivec2(56, 36),
    abbey: Building { min: ivec2(19, 2), max: ivec2(36, 10), floor: Tile::Floor, door: None, sign: None },
    nave: Area { min: ivec2(20, 3), max: ivec2(35, 9) },
    pillars: &[ivec2(22, 5), ivec2(22, 7), ivec2(33, 5), ivec2(33, 7)],
    stair: ivec2(28, 5),
    whole_wall: (27, 2),
    tower: Building {
        min: ivec2(13, 3),
        max: ivec2(17, 8),
        floor: Tile::Floor,
        door: Some((ivec2(15, 8), Tile::Door)),
        sign: None,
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
            // The shop's stands open, with its sign beside it.
            sign: Some((ivec2(12, 18), ts::SHOP_SIGN)),
        },
        Building {
            min: ivec2(39, 12),
            max: ivec2(47, 18),
            floor: Tile::Wood,
            door: Some((ivec2(43, 18), Tile::Door)),
            sign: None,
        },
        // The Hollow Mere, the tavern, stands open like the shop and hangs a sign of its own.
        Building {
            min: ivec2(39, 23),
            max: ivec2(47, 29),
            floor: Tile::Wood,
            door: Some((ivec2(43, 23), Tile::OpenDoor)),
            sign: Some((ivec2(44, 23), ts::TAVERN_SIGN)),
        },
        Building {
            min: ivec2(6, 24),
            max: ivec2(14, 30),
            floor: Tile::Wood,
            door: Some((ivec2(10, 24), Tile::Door)),
            sign: None,
        },
    ],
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
        ("bram", ivec2(43, 27)),  // In the gap of the bar in the tavern.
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
    furnishings: &[
        // Hollowmere Provisions: shelves of bottles and jars along the back wall,
        // Mara in the gap of her counter, and stock stacked by the doorway.
        Furnishing::Lay(Decor::Rack, &[(7, 14), (8, 14), (9, 14), (10, 14), (12, 14), (13, 14), (14, 14), (15, 14)]),
        Furnishing::Lay(Decor::Counter, &[(8, 15), (9, 15), (10, 15), (12, 15), (13, 15), (14, 15)]),
        Furnishing::Lay(Decor::Barrel, &[(7, 15), (15, 15), (7, 17)]),
        Furnishing::Lay(Decor::Crate, &[(15, 16), (15, 17), (14, 17)]),
        Furnishing::Lay(Decor::Rug, &[(11, 16), (11, 17)]),
        Furnishing::Lay(Decor::Candles, &[(9, 17)]),
        // The Hollow Mere: a hearth in the corner, two tables with stools, and the
        // bar across the back with kegs and bottles behind it.
        Furnishing::Lay(Decor::Hearth, &[(40, 24)]),
        Furnishing::Lay(Decor::Barrel, &[(46, 24), (40, 28), (41, 28), (45, 28), (46, 28)]),
        Furnishing::Lay(Decor::Table, &[(41, 25), (45, 25)]),
        Furnishing::Lay(Decor::Stool, &[(40, 25), (42, 25), (41, 24), (44, 25), (46, 25), (45, 24)]),
        Furnishing::Lay(Decor::Counter, &[(40, 27), (41, 27), (42, 27), (44, 27), (45, 27), (46, 27)]),
        Furnishing::Lay(Decor::Rack, &[(42, 28), (44, 28)]),
        Furnishing::Lay(Decor::Rug, &[(43, 24), (43, 25), (43, 26)]),
        // Homes: a hearth, beds, a table and stools, and the household's stores.
        Furnishing::Lay(Decor::Hearth, &[(46, 13)]),
        Furnishing::Lay(Decor::Bed, &[(40, 13), (41, 13)]),
        Furnishing::Lay(Decor::Table, &[(45, 16)]),
        Furnishing::Lay(Decor::Stool, &[(44, 16), (46, 16), (45, 17)]),
        Furnishing::Lay(Decor::Barrel, &[(40, 17)]),
        Furnishing::Lay(Decor::Crate, &[(41, 17)]),
        Furnishing::Lay(Decor::Rug, &[(43, 15), (43, 16), (43, 17)]),
        Furnishing::Lay(Decor::Hearth, &[(13, 25)]),
        Furnishing::Lay(Decor::Bed, &[(7, 25), (7, 26)]),
        Furnishing::Lay(Decor::Table, &[(12, 28)]),
        Furnishing::Lay(Decor::Stool, &[(11, 28), (13, 28), (12, 27)]),
        Furnishing::Lay(Decor::Crate, &[(7, 29)]),
        Furnishing::Lay(Decor::Barrel, &[(8, 29)]),
        Furnishing::Lay(Decor::Rug, &[(10, 26), (10, 27), (10, 28)]),
        Furnishing::Lay(Decor::Candles, &[(9, 25)]),
        // The bell tower's ground floor: a few stores and a candle by the ladder.
        Furnishing::Lay(Decor::Crate, &[(14, 7)]),
        Furnishing::Lay(Decor::Barrel, &[(16, 7)]),
        Furnishing::Lay(Decor::Candles, &[(16, 4)]),
        // The abbey: an altar at the north end (its banners are Hollowmere's to rehang, see
        // `fixtures`), candles still lit here and there, and pews either side of the nave, some of them broken
        // and fallen to rubble.
        Furnishing::Lay(Decor::Altar, &[(28, 3)]),
        Furnishing::Lay(Decor::Candles, &[(27, 3), (29, 3), (21, 4), (34, 4), (23, 8), (32, 8)]),
        Furnishing::Worn {
            decor: Decor::Pew,
            worn: Decor::Rubble,
            chance: 0.2,
            at: &[
                (24, 6),
                (25, 6),
                (26, 6),
                (29, 6),
                (30, 6),
                (31, 6),
                (24, 8),
                (25, 8),
                (26, 8),
                (29, 8),
                (30, 8),
                (31, 8),
            ],
        },
        Furnishing::Scatter { decor: Decor::Rubble, count: 4, x: (20, 36), y: (3, 10) },
    ],
    fixtures: &[
        // Lantern posts either side of the north road.
        Fixture {
            by: Restoration::Lanterns,
            undone: Decor::LanternCold,
            done: Decor::LanternLit,
            on: Tile::Grass,
            facing: None,
            at: &[
                ivec2(26, 12),
                ivec2(29, 12),
                ivec2(26, 16),
                ivec2(29, 16),
                ivec2(26, 25),
                ivec2(29, 25),
                ivec2(26, 29),
                ivec2(29, 29),
            ],
        },
        // The well's winch, northeast of the well.
        Fixture {
            by: Restoration::Winch,
            undone: Decor::WinchBroken,
            done: Decor::WinchMended,
            on: Tile::Grass,
            facing: None,
            at: &[ivec2(32, 22)],
        },
        // Banners on the abbey's north wall, wherever the wall still stands (the stretch within
        // two tiles of the middle never crumbles).
        Fixture {
            by: Restoration::Banners,
            undone: Decor::None,
            done: Decor::Banner,
            on: Tile::Wall,
            facing: Some(Tile::Floor),
            at: &[ivec2(23, 2), ivec2(25, 2), ivec2(27, 2), ivec2(29, 2), ivec2(31, 2)],
        },
        // The foot of the bell tower is choked with fallen planks until the stair is mended.
        Fixture {
            by: Restoration::Stair,
            undone: Decor::Rubble,
            done: Decor::None,
            on: Tile::Floor,
            facing: None,
            at: &[ivec2(14, 5), ivec2(14, 6), ivec2(16, 6)],
        },
        Fixture {
            by: Restoration::Stair,
            undone: Decor::None,
            done: Decor::Steps,
            on: Tile::Floor,
            facing: None,
            at: &[ivec2(14, 4)],
        },
    ],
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
