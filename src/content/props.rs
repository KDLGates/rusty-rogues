//! Furnishings and how rooms are dressed with them.
//!
//! A `Decor` is a prop a level can lay on a tile. What it looks like (a voxel
//! model standing up off the floor, a flat sprite lying on it or a sprite hung on
//! a wall face) is its `PropDef`, so the generators place props without knowing
//! what any of them is, and the renderer draws them without knowing where they
//! belong. A `Dressing` is a recipe for furnishing one room out of props: themes
//! pick among dressings by weight (see `themes`).

use crate::sounds::Ambience;
use crate::tileset as ts;
use crate::voxel::Prop;
use std::fmt;

/// A prop in `PROPS`, by position, as stored in `Map::decor`. `Decor::None` is
/// bare ground.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Decor(u8);

/// The built-in props, named for use in code and tests; they must stay in
/// `PROPS` order (a test checks).
#[allow(non_upper_case_globals)]
impl Decor {
    pub const None: Decor = Decor(0);
    /// A grave slab set into the floor.
    pub const Slab: Decor = Decor(1);
    pub const Candles: Decor = Decor(2);
    /// Cobwebs in a room's top-left corner...
    pub const CobwebLeft: Decor = Decor(3);
    /// ...and the same mirrored for the top-right one.
    pub const CobwebRight: Decor = Decor(4);
    pub const Rubble: Decor = Decor(5);
    /// A worn runner down the middle of a cellar hall.
    pub const Rug: Decor = Decor(6);
    pub const Mushrooms: Decor = Decor(7);
    pub const Banner: Decor = Decor(8);
    /// A shelf of skulls cut into the wall.
    pub const Shelf: Decor = Decor(9);
    // The town's furniture: all of it stands in the way.
    pub const Table: Decor = Decor(10);
    pub const Stool: Decor = Decor(11);
    pub const Bed: Decor = Decor(12);
    pub const Barrel: Decor = Decor(13);
    pub const Crate: Decor = Decor(14);
    /// A stone hearth with a fire laid in it.
    pub const Hearth: Decor = Decor(15);
    /// A bar or shop counter, a few set side by side.
    pub const Counter: Decor = Decor(16);
    /// A shop's shelves of bottles and jars.
    pub const Rack: Decor = Decor(17);
    /// A bench in the abbey's nave.
    pub const Pew: Decor = Decor(18);
    /// The abbey's altar.
    pub const Altar: Decor = Decor(19);
}

impl fmt::Debug for Decor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.def().id)
    }
}

impl Decor {
    pub fn def(self) -> &'static PropDef {
        &PROPS[self.0 as usize]
    }

    pub fn id(self) -> &'static str {
        self.def().id
    }

    pub fn from_id(id: &str) -> Option<Decor> {
        PROPS.iter().position(|p| p.id == id).map(|i| Decor(i as u8))
    }

    /// Whether this is furniture that stops anyone walking onto its tile.
    pub fn blocks(self) -> bool {
        self.def().blocks
    }

    /// The props that make a sound of their own, and the sound each makes.
    pub fn humming() -> impl Iterator<Item = (Decor, Ambience)> {
        PROPS.iter().enumerate().filter_map(|(i, p)| p.hum.map(|hum| (Decor(i as u8), hum)))
    }
}

impl serde::Serialize for Decor {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Decor {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Decor::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Decor {id:?}")))
    }
}

/// How a prop is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// Bare ground: nothing is drawn.
    Nothing,
    /// A voxel model standing on the floor. `loose` props sit a pixel or so off
    /// centre, and `mirror` ones are flipped at random, so no two look the same.
    Standing { model: Prop, loose: bool, mirror: bool },
    /// A sprite lying flat on the floor. `under_shade` ones lie beneath the
    /// shadows the walls cast, as a rug does.
    Flat { sprite: usize, mirrored: bool, under_shade: bool },
    /// A sprite hung on the face of a wall that looks onto a room.
    Hanging { sprite: usize },
}

impl Form {
    /// Whether it hangs on a wall rather than lying on the floor.
    pub fn on_wall(self) -> bool {
        matches!(self, Form::Hanging { .. })
    }
}

pub struct PropDef {
    /// Stable name, for saves and lookups.
    pub id: &'static str,
    pub form: Form,
    /// Shines with its own light, flickering, even beyond the torch.
    pub glows: bool,
    /// Makes a sound of its own, heard as a layer over the background loop when it is close.
    pub hum: Option<Ambience>,
    /// Stands in the way: nobody can walk onto its tile.
    pub blocks: bool,
}

const fn prop(id: &'static str, form: Form) -> PropDef {
    PropDef { id, form, glows: false, hum: None, blocks: false }
}

/// Furniture: a model that stands in the way, flipped at random like the rest (`loose` ones sit a pixel or so off centre).
const fn furniture(id: &'static str, model: Prop, loose: bool) -> PropDef {
    PropDef { blocks: true, ..prop(id, Form::Standing { model, loose, mirror: true }) }
}

pub static PROPS: [PropDef; 20] = [
    prop("none", Form::Nothing),
    prop("slab", Form::Standing { model: Prop::Slab, loose: false, mirror: false }),
    PropDef {
        glows: true,
        hum: Some(Ambience::Candles),
        ..prop("candles", Form::Standing { model: Prop::Candles, loose: false, mirror: true })
    },
    prop("cobweb_left", Form::Flat { sprite: ts::COBWEB, mirrored: false, under_shade: false }),
    prop("cobweb_right", Form::Flat { sprite: ts::COBWEB, mirrored: true, under_shade: false }),
    prop("rubble", Form::Standing { model: Prop::Rubble, loose: true, mirror: true }),
    prop("rug", Form::Flat { sprite: ts::RUG, mirrored: false, under_shade: true }),
    prop("mushrooms", Form::Standing { model: Prop::Mushrooms, loose: true, mirror: true }),
    prop("banner", Form::Hanging { sprite: ts::BANNER }),
    prop("shelf", Form::Hanging { sprite: ts::SHELF }),
    furniture("table", Prop::Table, false),
    furniture("stool", Prop::Stool, true),
    furniture("bed", Prop::Bed, false),
    furniture("barrel", Prop::Barrel, false),
    furniture("crate", Prop::Crate, false),
    PropDef { glows: true, ..furniture("hearth", Prop::Hearth, false) },
    furniture("counter", Prop::Counter, false),
    furniture("rack", Prop::Rack, false),
    furniture("pew", Prop::Pew, false),
    furniture("altar", Prop::Altar, false),
];

/// Where in a room a prop goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Where along a room's top wall hanging props go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Along {
    Middle,
    /// A quarter of the way in from each end.
    Quarters,
    /// Every other tile.
    Alternate,
}

/// One step in dressing a room.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// A row down the middle of the room, wall to wall.
    Runner(Decor),
    /// One prop every `step` tiles each way across the floor, inside the walls.
    Grid {
        decor: Decor,
        step: usize,
    },
    At {
        decor: Decor,
        corner: Corner,
    },
    /// Hung on the room's top wall, in rooms at least `min_width` wide.
    Hang {
        decor: Decor,
        along: Along,
        min_width: i32,
    },
    /// A few at random spots on the floor.
    Scatter {
        decor: Decor,
        count: (i32, i32),
    },
}

/// A recipe for furnishing a room.
pub struct Dressing {
    pub id: &'static str,
    pub parts: &'static [Part],
}

/// Left as it is.
pub static BARE: Dressing = Dressing { id: "bare", parts: &[] };
/// A runner down the hall (the undercroft's cellars).
pub static RUNNER: Dressing = Dressing { id: "runner", parts: &[Part::Runner(Decor::Rug)] };
/// Rows of grave slabs.
pub static TOMB: Dressing = Dressing { id: "tomb", parts: &[Part::Grid { decor: Decor::Slab, step: 2 }] };
/// Candles in the corners under banners.
pub static SHRINE: Dressing = Dressing {
    id: "shrine",
    parts: &[
        Part::At { decor: Decor::Candles, corner: Corner::TopLeft },
        Part::At { decor: Decor::Candles, corner: Corner::TopRight },
        Part::At { decor: Decor::Candles, corner: Corner::BottomLeft },
        Part::At { decor: Decor::Candles, corner: Corner::BottomRight },
        Part::Hang { decor: Decor::Banner, along: Along::Middle, min_width: 0 },
        Part::Hang { decor: Decor::Banner, along: Along::Quarters, min_width: 9 },
    ],
};
/// Cobwebs and fallen stone: long forgotten.
pub static WEBBED: Dressing = Dressing {
    id: "webbed",
    parts: &[
        Part::At { decor: Decor::CobwebLeft, corner: Corner::TopLeft },
        Part::At { decor: Decor::CobwebRight, corner: Corner::TopRight },
        Part::Scatter { decor: Decor::Rubble, count: (2, 5) },
    ],
};
/// Shelves of skulls along the wall.
pub static CHARNEL: Dressing =
    Dressing { id: "charnel", parts: &[Part::Hang { decor: Decor::Shelf, along: Along::Alternate, min_width: 0 }] };

pub static DRESSINGS: [&Dressing; 6] = [&BARE, &RUNNER, &TOMB, &SHRINE, &WEBBED, &CHARNEL];
