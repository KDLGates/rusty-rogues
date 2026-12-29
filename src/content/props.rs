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
    /// A worn runner across the middle of a cellar hall, laid side to side...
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
    // The clutter of the creatures' haunts (see `haunts`).
    /// An upright headstone.
    pub const Headstone: Decor = Decor(20);
    /// A heap of bones and skulls.
    pub const BonePile: Decor = Decor(21);
    /// A stray bone or skull.
    pub const Bones: Decor = Decor(22);
    /// An iron-bound chest, shut, with a find inside (see `Game::open_chest`)...
    pub const Chest: Decor = Decor(23);
    /// A heap of coin.
    pub const Coins: Decor = Decor(24);
    /// Gilt cups, one standing, one tipped over.
    pub const Goblets: Decor = Decor(25);
    /// A burst grain sack.
    pub const Sack: Decor = Decor(26);
    /// A rats' nest of straw and rags.
    pub const Nest: Decor = Decor(27);
    /// A cracked clay urn, ichor dribbling down it.
    pub const Urn: Decor = Decor(28);
    /// A puddle of slime.
    pub const Ooze: Decor = Decor(29);
    pub const Stalagmite: Decor = Decor(30);
    pub const Boulder: Decor = Decor(31);
    // The fixtures Hollowmere's restoration changes (see `town`).
    /// An iron lantern on a post by the north road: cold until relit.
    pub const LanternCold: Decor = Decor(32);
    pub const LanternLit: Decor = Decor(33);
    /// The old well's winch: cracked and rotted until mended.
    pub const WinchBroken: Decor = Decor(34);
    pub const WinchMended: Decor = Decor(35);
    /// New timber steps at the foot of the bell tower.
    pub const Steps: Decor = Decor(36);
    /// A crack in the Black Hollows' floor that flares and burns (see `map::ember_phase`).
    pub const Embers: Decor = Decor(37);
    /// A cold iron brazier standing against a wall, to be lit by kneeling beside it...
    pub const BrazierCold: Decor = Decor(38);
    /// ...and the same once lit.
    pub const BrazierLit: Decor = Decor(39);
    /// ...and a chest once opened.
    pub const ChestOpen: Decor = Decor(40);
    /// A name cut in the wall over a burial niche (see `duty.rs`)...
    pub const NameStone: Decor = Decor(41);
    /// ...and one of the dead lying in it, a candle at his head.
    pub const Rested: Decor = Decor(42);
    /// ...and the runner laid up and down, for a column of tiles.
    pub const RugDown: Decor = Decor(43);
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

    /// Whether this stands in the way: furniture, a headstone, a boulder, a post. Nobody walks onto its tile.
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
    /// Loose pieces: one of `models`, picked by the tile, lying a pixel or so off
    /// centre and flipped at random.
    Strewn { models: &'static [Prop] },
    /// A sprite lying flat on the floor. `under_shade` ones lie beneath the
    /// shadows the walls cast, as a rug does. `turned` ones are drawn a quarter turn
    /// clockwise, so a sprite that tiles side to side runs up and down instead.
    Flat { sprite: usize, mirrored: bool, turned: bool, under_shade: bool },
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
    /// Stands on any open ground, grass and all, rather than only on floor and boards.
    pub anywhere: bool,
    /// Throws a halo and a pool of light about it, as a lit lantern does.
    pub halo: bool,
    /// Casts a coloured pool of light on the ground around it, stopping at walls (see `render::Glow`).
    pub light: Option<Light>,
    /// How big its flames burn, as a multiple of a candle's.
    pub flame: f32,
    /// Flares on a rhythm and burns whoever stands on it, monster or lamplighter
    /// (see `map::ember_phase`); its light follows the flare.
    pub burns: bool,
    /// Holds a find: what it turns into once the lamplighter has opened it.
    pub opens: Option<Decor>,
}

/// A pool of coloured light: its colour, how far it reaches (in tiles) and how bright it
/// is at its heart. Added to the lamp's own light wherever a tile is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    pub colour: [f32; 3],
    pub reach: f32,
    pub power: f32,
}

const fn prop(id: &'static str, form: Form) -> PropDef {
    PropDef {
        id,
        form,
        glows: false,
        hum: None,
        blocks: false,
        anywhere: false,
        halo: false,
        light: None,
        flame: 1.0,
        burns: false,
        opens: None,
    }
}

pub const CANDLE_LIGHT: Light = Light { colour: [1.0, 0.7, 0.34], reach: 3.6, power: 0.7 };
pub const BRAZIER_LIGHT: Light = Light { colour: [1.0, 0.58, 0.24], reach: 6.0, power: 1.3 };
pub const EMBER_LIGHT: Light = Light { colour: [1.0, 0.24, 0.08], reach: 2.8, power: 1.0 };
pub const FUNGUS_LIGHT: Light = Light { colour: [0.5, 0.95, 0.78], reach: 2.6, power: 0.38 };
/// The pale violet fungus that grows on the Black Hollows' grass.
pub const HOLLOW_FUNGUS_LIGHT: Light = Light { colour: [0.62, 0.55, 0.95], reach: 2.2, power: 0.28 };

/// Furniture: a model that stands in the way, flipped at random like the rest (`loose` ones sit a pixel or so off centre).
const fn furniture(id: &'static str, model: Prop, loose: bool) -> PropDef {
    PropDef { blocks: true, ..prop(id, Form::Standing { model, loose, mirror: true }) }
}

/// A loose piece of the clutter in a creature's haunt: off centre, flipped at random.
const fn clutter(id: &'static str, model: Prop) -> PropDef {
    prop(id, Form::Standing { model, loose: true, mirror: true })
}

/// A standing piece that is never flipped, such as a headstone or a chest.
const fn fixed(id: &'static str, model: Prop) -> PropDef {
    prop(id, Form::Standing { model, loose: false, mirror: false })
}

/// Something solid that stands in the way though it isn't furniture: a headstone, a boulder, a post.
/// Anything a lamplighter would expect to bump into belongs here; the generators only stand it where there is room to step round it.
const fn solid(def: PropDef) -> PropDef {
    PropDef { blocks: true, ..def }
}

/// A fixture of the town's restoration: it stands on grass as readily as on flagstones.
const fn fixture(id: &'static str, model: Prop) -> PropDef {
    PropDef { anywhere: true, ..fixed(id, model) }
}

/// Bones, and now and then a skull, lie where they fell.
pub const BONES: &[Prop] = &[Prop::Skull, Prop::Bone, Prop::BoneSlant];

pub static PROPS: [PropDef; 44] = [
    prop("none", Form::Nothing),
    prop("slab", Form::Standing { model: Prop::Slab, loose: false, mirror: false }),
    PropDef {
        glows: true,
        hum: Some(Ambience::Candles),
        light: Some(CANDLE_LIGHT),
        ..prop("candles", Form::Standing { model: Prop::Candles, loose: false, mirror: true })
    },
    prop("cobweb_left", Form::Flat { sprite: ts::COBWEB, mirrored: false, turned: false, under_shade: false }),
    prop("cobweb_right", Form::Flat { sprite: ts::COBWEB, mirrored: true, turned: false, under_shade: false }),
    prop("rubble", Form::Standing { model: Prop::Rubble, loose: true, mirror: true }),
    prop("rug", Form::Flat { sprite: ts::RUG, mirrored: false, turned: false, under_shade: true }),
    PropDef {
        light: Some(FUNGUS_LIGHT),
        ..prop("mushrooms", Form::Standing { model: Prop::Mushrooms, loose: true, mirror: true })
    },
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
    solid(fixed("headstone", Prop::Headstone)),
    solid(clutter("bone_pile", Prop::BonePile)),
    prop("bones", Form::Strewn { models: BONES }),
    PropDef { opens: Some(Decor::ChestOpen), ..solid(fixed("chest", Prop::Chest)) },
    clutter("coins", Prop::Coins),
    clutter("goblets", Prop::Goblets),
    clutter("sack", Prop::Sack),
    clutter("nest", Prop::Nest),
    solid(clutter("urn", Prop::Urn)),
    clutter("ooze", Prop::Ooze),
    solid(clutter("stalagmite", Prop::Stalagmite)),
    solid(clutter("boulder", Prop::Boulder)),
    solid(fixture("lantern_cold", Prop::LanternCold)),
    PropDef { glows: true, halo: true, ..solid(fixture("lantern_lit", Prop::LanternLit)) },
    solid(fixture("winch_broken", Prop::WinchBroken)),
    solid(fixture("winch_mended", Prop::WinchMended)),
    fixture("steps", Prop::Steps),
    PropDef { burns: true, light: Some(EMBER_LIGHT), ..prop("embers", Form::Nothing) },
    furniture("brazier_cold", Prop::Brazier, false),
    PropDef {
        glows: true,
        hum: Some(Ambience::Candles),
        light: Some(BRAZIER_LIGHT),
        flame: 1.9,
        ..furniture("brazier_lit", Prop::BrazierLit, false)
    },
    solid(fixed("chest_open", Prop::ChestOpen)),
    prop("name_stone", Form::Hanging { sprite: ts::NAME_STONE }),
    PropDef {
        glows: true,
        hum: Some(Ambience::Candles),
        light: Some(CANDLE_LIGHT),
        ..solid(fixed("rested", Prop::Rested))
    },
    prop("rug_down", Form::Flat { sprite: ts::RUG, mirrored: false, turned: true, under_shade: true }),
];

/// Where in a room a prop goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// Against the top wall, halfway along it.
    TopMiddle,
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

/// One step in furnishing an area: a room, or a lair or closet cut out of open ground.
/// Steps only ever lay props on bare floor (or, for the hung ones, on a wall that looks onto
/// one), so they never overwrite each other.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// A row down the middle of the room, wall to wall.
    Runner(Decor),
    /// A column down the middle of the room, in rooms at least `min_room` across (width, height).
    Column { decor: Decor, min_room: (i32, i32) },
    /// One prop every `step` tiles each way across the floor, inside the walls.
    Grid { decor: Decor, step: usize },
    /// Rows of graves, every other tile: `carved` where the dice of the place fall that way
    /// (two in five), `plain` elsewhere.
    Graves { plain: Decor, carved: Decor },
    /// Rank on rank across the floor, one every `step` tiles (across, down), with a way left clear up the middle.
    Ranks { decor: Decor, step: (i32, i32) },
    /// Along the foot of the walls to the north and south, one every `step` tiles.
    Walls { decor: Decor, step: i32 },
    /// In a corner of the room, or as near it as there is floor.
    At { decor: Decor, corner: Corner },
    /// Hung on the room's top wall, in rooms at least `min_width` wide.
    Hang { decor: Decor, along: Along, min_width: i32 },
    /// A few at random spots on the floor.
    Scatter { decor: Decor, count: (i32, i32) },
    /// `base` of them, plus one for every `per` tiles of the area (0: none), at most `cap`
    /// (0: no limit), on bare floor at random; if `by_wall`, only where a wall is beside it.
    Strew { decor: Decor, base: i32, per: i32, cap: i32, by_wall: bool },
}

impl Part {
    /// The props this step lays.
    pub fn decors(self) -> impl Iterator<Item = Decor> {
        let (first, second) = match self {
            Part::Runner(decor)
            | Part::Column { decor, .. }
            | Part::Grid { decor, .. }
            | Part::Ranks { decor, .. }
            | Part::Walls { decor, .. }
            | Part::At { decor, .. }
            | Part::Hang { decor, .. }
            | Part::Scatter { decor, .. }
            | Part::Strew { decor, .. } => (decor, None),
            Part::Graves { plain, carved } => (plain, Some(carved)),
        };
        std::iter::once(first).chain(second)
    }

    /// Whether this step hangs its props on a wall.
    pub fn hangs(self) -> bool {
        matches!(self, Part::Hang { .. })
    }
}

/// A recipe for furnishing a room.
pub struct Dressing {
    pub id: &'static str,
    pub parts: &'static [Part],
}

/// A runner down the hall (the undercroft's cellars).
pub static RUNNER: Dressing = Dressing { id: "runner", parts: &[Part::Runner(Decor::Rug)] };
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
/// The abbey's stores, where the stair comes down: barrels, crates and a rack of bottles along the walls,
/// sacks, a runner down the middle and candles still burning in two corners.
pub static CELLAR: Dressing = Dressing {
    id: "cellar",
    parts: &[
        Part::Runner(Decor::Rug),
        Part::At { decor: Decor::Candles, corner: Corner::TopLeft },
        Part::At { decor: Decor::Candles, corner: Corner::TopRight },
        Part::Strew { decor: Decor::Barrel, base: 2, per: 24, cap: 4, by_wall: true },
        Part::Strew { decor: Decor::Crate, base: 1, per: 30, cap: 2, by_wall: true },
        Part::Strew { decor: Decor::Rack, base: 1, per: 40, cap: 2, by_wall: true },
        Part::Strew { decor: Decor::Sack, base: 1, per: 0, cap: 0, by_wall: true },
    ],
};
/// A larder the rats have got into: split sacks, a straw nest, gnawed bones. Nothing in it is solid: the
/// floor of a closet is for the pack that holds it.
pub static LARDER: Dressing = Dressing {
    id: "larder",
    parts: &[
        Part::Strew { decor: Decor::Sack, base: 2, per: 4, cap: 3, by_wall: false },
        Part::Strew { decor: Decor::Nest, base: 1, per: 0, cap: 0, by_wall: true },
        Part::Strew { decor: Decor::Sack, base: 1, per: 0, cap: 0, by_wall: true },
        Part::Strew { decor: Decor::Bones, base: 1, per: 5, cap: 0, by_wall: false },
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

/// Pews before an altar, where the wardens prayed over their dead.
pub static CHAPEL: Dressing = Dressing {
    id: "chapel",
    parts: &[
        Part::At { decor: Decor::Altar, corner: Corner::TopMiddle },
        Part::At { decor: Decor::Candles, corner: Corner::TopLeft },
        Part::At { decor: Decor::Candles, corner: Corner::TopRight },
        Part::Hang { decor: Decor::Banner, along: Along::Quarters, min_width: 7 },
        Part::Column { decor: Decor::RugDown, min_room: (7, 6) },
        Part::Ranks { decor: Decor::Pew, step: (2, 3) },
    ],
};
/// Where the brothers slept: beds down both walls, and what they left behind.
pub static DORTER: Dressing = Dressing {
    id: "dorter",
    parts: &[
        Part::Walls { decor: Decor::Bed, step: 3 },
        Part::Strew { decor: Decor::Stool, base: 1, per: 40, cap: 3, by_wall: true },
        Part::Strew { decor: Decor::Candles, base: 1, per: 0, cap: 0, by_wall: true },
        Part::Scatter { decor: Decor::Rubble, count: (0, 3) },
    ],
};
/// Tables still set about with stools, some of them overturned.
pub static REFECTORY: Dressing = Dressing {
    id: "refectory",
    parts: &[
        Part::Ranks { decor: Decor::Table, step: (4, 3) },
        Part::Strew { decor: Decor::Stool, base: 2, per: 16, cap: 7, by_wall: false },
        Part::Strew { decor: Decor::Goblets, base: 1, per: 60, cap: 2, by_wall: false },
        Part::Strew { decor: Decor::Candles, base: 1, per: 0, cap: 0, by_wall: true },
    ],
};
/// Goods stacked where they were carried in, never to be carried out.
pub static STORES: Dressing = Dressing {
    id: "stores",
    parts: &[
        Part::Walls { decor: Decor::Barrel, step: 2 },
        Part::Strew { decor: Decor::Crate, base: 2, per: 18, cap: 8, by_wall: false },
        Part::Strew { decor: Decor::Sack, base: 1, per: 30, cap: 4, by_wall: false },
    ],
};
/// The records room: shelves along the walls and a table to write at.
pub static SCRIPTORIUM: Dressing = Dressing {
    id: "scriptorium",
    parts: &[
        Part::Walls { decor: Decor::Rack, step: 2 },
        Part::Ranks { decor: Decor::Table, step: (3, 4) },
        Part::Strew { decor: Decor::Candles, base: 1, per: 50, cap: 2, by_wall: false },
        Part::Strew { decor: Decor::Stool, base: 1, per: 40, cap: 2, by_wall: false },
    ],
};
/// Where the bones were put when the niches were full.
pub static CHARNEL: Dressing = Dressing {
    id: "charnel",
    parts: &[
        Part::Hang { decor: Decor::Shelf, along: Along::Alternate, min_width: 0 },
        Part::Strew { decor: Decor::BonePile, base: 1, per: 14, cap: 6, by_wall: true },
        Part::Strew { decor: Decor::Bones, base: 2, per: 12, cap: 8, by_wall: false },
    ],
};
/// The roof has come down: boulders and broken stone, and fungus where the damp gets in.
pub static FALLEN: Dressing = Dressing {
    id: "fallen",
    parts: &[
        Part::Strew { decor: Decor::Boulder, base: 1, per: 22, cap: 5, by_wall: false },
        Part::Strew { decor: Decor::Rubble, base: 2, per: 9, cap: 12, by_wall: false },
        Part::Strew { decor: Decor::Mushrooms, base: 1, per: 25, cap: 4, by_wall: true },
    ],
};

pub static DRESSINGS: [&Dressing; 12] = [
    &RUNNER,
    &SHRINE,
    &WEBBED,
    &CELLAR,
    &LARDER,
    &CHAPEL,
    &DORTER,
    &REFECTORY,
    &STORES,
    &SCRIPTORIUM,
    &CHARNEL,
    &FALLEN,
];
