//! Themes: what a stretch of the Underkeep (or the town above it) is made of and
//! how it looks. A `ThemeDef` says how its levels are laid out and furnished,
//! what colour and darkness it has, what drifts in its air, what is heard there,
//! what lies scattered on its floors and what its signs say. The generators, the
//! renderer and the audio all read these fields; none of them names a theme.
//!
//! Which themes make up the dungeon, and at what depths, is `BANDS`.

use super::haunts::Haunt;
use super::monsters::Kind;
use super::props::{
    BONES, CELLAR, CHAPEL, CHARNEL, DORTER, Decor, Dressing, FALLEN, HOLLOW_FUNGUS_LIGHT, LARDER, Light, REFECTORY,
    RUNNER, SCRIPTORIUM, SHRINE, STORES, WEBBED,
};
use super::shapes::{Outline, Shape};
use crate::content::scores::Score;
use crate::lore;
use crate::sounds::Ambience;
use crate::voxel::Prop;
use macroquad::prelude::Color;
use std::fmt;

/// A theme in `THEMES`, by position.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Theme(u8);

/// The built-in themes, named for use in code and tests; they must stay in
/// `THEMES` order (a test checks).
#[allow(non_upper_case_globals)]
impl Theme {
    pub const Town: Theme = Theme(0);
    /// Depth 1: the abbey's cellars. Big pillared halls, still almost homely.
    pub const Undercroft: Theme = Theme(1);
    /// Depths 2 and 3: the wardens' burial halls, with niches cut into the walls.
    pub const Crypt: Theme = Theme(2);
    /// Depths 4 and 5: the last of the stonework. Cramped bone rooms joined by
    /// long winding passages.
    pub const Ossuary: Theme = Theme(3);
    /// Depth 6: the first natural rock below the crypts, mossy and damp.
    pub const Caverns: Theme = Theme(4);
    /// Depth 7: caves half under black water, which slows anyone wading.
    pub const DrownedCaves: Theme = Theme(5);
    /// Depth 8 and below: vast open dark where nothing grows.
    pub const BlackHollows: Theme = Theme(6);
}

impl fmt::Debug for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// The themes the dungeon passes through, as (first depth, theme): each holds
/// until the next begins, and the last goes on for ever. Above the first, and in
/// town, the theme is `Theme::Town`.
pub const BANDS: [(i32, Theme); 6] = [
    (1, Theme::Undercroft),
    (2, Theme::Crypt),
    (4, Theme::Ossuary),
    (6, Theme::Caverns),
    (7, Theme::DrownedCaves),
    (8, Theme::BlackHollows),
];

impl Theme {
    pub fn def(self) -> &'static ThemeDef {
        &THEMES[self.0 as usize]
    }

    pub fn id(self) -> &'static str {
        self.def().id
    }

    pub fn from_id(id: &str) -> Option<Theme> {
        THEMES.iter().position(|t| t.id == id).map(|i| Theme(i as u8))
    }

    /// The theme of the level at `depth` (0 is the town).
    pub fn for_depth(depth: i32) -> Self {
        BANDS.iter().rev().find(|&&(first, _)| depth >= first).map_or(Theme::Town, |&(_, theme)| theme)
    }

    /// The depth at which this theme begins, if the dungeon has it.
    pub fn first_depth(self) -> Option<i32> {
        BANDS.iter().find(|&&(_, theme)| theme == self).map(|&(first, _)| first)
    }

    pub fn name(self) -> &'static str {
        self.def().name
    }

    /// Natural rock (dirt floors, rough walls) rather than dressed stone.
    pub fn is_cave(self) -> bool {
        matches!(self.def().layout, Layout::Caves(_))
    }
}

impl serde::Serialize for Theme {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Theme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Theme::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Theme {id:?}")))
    }
}

pub struct ThemeDef {
    /// Stable name, for saves and lookups.
    pub id: &'static str,
    pub name: &'static str,
    pub layout: Layout,
    /// The shapes its floors take, by weight (none for the town).
    pub shapes: &'static [(Shape, i32)],
    pub furnish: Furnish,
    pub palette: Palette,
    /// The background loop for the place.
    pub ambience: Ambience,
    /// The music heard there.
    pub score: Score,
    /// How loud the sound of nearby water is laid over the bed, 0 to 1 (a bed that is
    /// already all water needs it only to bring the water closer).
    pub water_layer: f32,
    pub signs: Signs,
    /// Loose props that lie about the bare floor: one tile in `odds` has one of `props`.
    pub litter: Option<Litter>,
    /// Cracks glow from below in one bare floor tile in this many.
    pub cracks: Option<u32>,
    /// A share of the bare floor, clear of the stairs, is cut with ember cracks that flare
    /// and burn (see `Decor::Embers`).
    pub embers: Option<f32>,
    /// A fungus glimmers on one tile of grass in this many, in the given light.
    pub glimmer: Option<(u32, Light)>,
    /// Cosmetic movement in the place (see `ambient`).
    pub motion: AmbientMotion,
    /// The set pieces every level here has, whatever the dice say (see `Signature`).
    pub signature: Option<Signature>,
}

/// What gives a theme's levels a character of their own: a few set pieces laid down
/// on every level, around the random furnishing, so that each visit has the same
/// memorable beats in a different order. Each piece is optional, and a theme with no
/// `Signature` is laid out and populated by the dice alone.
pub struct Signature {
    /// How the arrival room is furnished, in place of a random style.
    pub landing: &'static Dressing,
    /// A cold brazier waits in sight of the arrival point, so that lighting one is
    /// learned in the first moments (it is counted among the level's braziers).
    pub landing_brazier: bool,
    /// A purse of gold lies in the landing, as (least, most) before the depth's share.
    pub purse: (i32, i32),
    /// The first creature met: one lone creature, awake, on the way to the stair.
    pub first_foe: Option<FirstFoe>,
    /// A monster closet that every level has, with a keeper and a reward in it.
    pub stash: Option<Stash>,
}

/// The one foe a theme puts on the first stretch of the way down, in place of one
/// of the level's roaming monsters.
pub struct FirstFoe {
    pub kind: Kind,
    /// How many steps from the arrival point it stands, give or take a few.
    pub away: i32,
}

/// A closet every level of a theme has: furnished as `dressing` says, held by a pack
/// of `keeper`s, with `potions` among the gold.
pub struct Stash {
    pub dressing: &'static Dressing,
    pub keeper: Kind,
    pub potions: i32,
    /// The least floor area (tiles) the closet is cut with, so that the pack and the
    /// stores both fit.
    pub min_area: i32,
}

/// The ambient motion a theme has, drawn by `ambient`: purely cosmetic.
#[derive(Clone, Copy)]
pub struct AmbientMotion {
    /// Water drips from the walls and rings the floor.
    pub drips: bool,
    /// A bat now and then crosses the edge of the lamp's light.
    pub bats: bool,
    /// House chimneys smoke.
    pub chimneys: bool,
    /// Moths flutter round the lights.
    pub moths: bool,
}

impl AmbientMotion {
    pub const STILL: AmbientMotion = AmbientMotion { drips: false, bats: false, chimneys: false, moths: false };
    pub const BATS: AmbientMotion = AmbientMotion { bats: true, ..AmbientMotion::STILL };
    pub const DRIPS: AmbientMotion = AmbientMotion { drips: true, bats: true, ..AmbientMotion::STILL };
    pub const VILLAGE: AmbientMotion = AmbientMotion { chimneys: true, moths: true, ..AmbientMotion::STILL };
}

pub struct Litter {
    pub odds: u32,
    pub props: &'static [Prop],
}

/// How a theme's levels are laid out.
pub enum Layout {
    /// Hollowmere, laid out by hand (see `town`).
    Town,
    /// Rooms joined by corridors, in worked stone.
    Rooms(RoomsSpec),
    /// Natural caves grown by cellular automata.
    Caves(CavesSpec),
}

/// Room-size and layout knobs for the worked-stone levels, and what is done to
/// the rooms once they are cut.
pub struct RoomsSpec {
    pub max: usize,
    pub w: (i32, i32),
    pub h: (i32, i32),
    /// What its rooms are cut to, by weight; the smallest are always left square.
    pub outlines: &'static [(Outline, i32)],
    /// Corridors wander through random waypoints instead of a single bend.
    pub winding: bool,
    /// Rows of pillars in rooms big enough.
    pub pillars: Option<Pillars>,
    /// Chance a room (other than the first) is overgrown with moss.
    pub moss: Option<f32>,
    /// Otherwise, chance a room big enough is flooded.
    pub flood: Option<f32>,
    /// Chance of a burial niche cut into each stretch of wall.
    pub niches: Option<f32>,
    /// Doors hung in the doorways of some rooms.
    pub doors: Option<Doors>,
    /// Chance a level has one cracked wall hiding a small cache (see `map::Secret`).
    pub secrets: Option<f32>,
}

/// Doors in a level's rooms: the share of rooms whose doorways all get one (only a
/// room whose every way in is a plain one-tile gap in its wall can), and the share
/// of those doors left standing open when the level is made.
pub struct Doors {
    pub rooms: f32,
    pub open: f32,
}

const SECRETS: Option<f32> = Some(0.4);
const DOORS: Option<Doors> = Some(Doors { rooms: 0.35, open: 0.25 });

/// Pillars `inset` tiles in from a room's walls and `step` apart, in rooms at
/// least `min_room` across. Each stands alone in open floor, so none can cut a path.
pub struct Pillars {
    pub inset: i32,
    pub step: usize,
    pub min_room: (i32, i32),
}

/// Knobs for the cellular-automata levels.
pub struct CavesSpec {
    /// Chance each cell starts as rock; lower means bigger open chambers.
    pub fill: f32,
    /// (count range, steps per blob) for moss and for water.
    pub grass: ((i32, i32), (i32, i32)),
    pub water: ((i32, i32), (i32, i32)),
}

/// How a level is furnished once it is laid out. Purely for show.
pub enum Furnish {
    Nothing,
    /// Each room gets one of these styles, picked by weight. A room kept as the
    /// dead's haunt has graves with chance `graves`, and heaps of bones otherwise.
    Rooms {
        styles: &'static [(Style, i32)],
        graves: f32,
    },
    /// Floor with at least `min_walls` walls around it may hold the first prop
    /// whose chance comes up; and some patches of it are kept as creatures' lairs.
    Ground {
        min_walls: usize,
        scatter: &'static [(Decor, f32)],
        lairs: Option<Lairs>,
    },
}

/// How one room is furnished.
#[derive(Clone, Copy)]
pub enum Style {
    /// Set out as a recipe says.
    Dress(&'static Dressing),
    /// Kept as some creature's home.
    Haunt(Haunt),
}

/// Patches of open ground kept as lairs, each a square `2 * reach + 1` tiles across,
/// well apart and at least `far` steps from the way in.
pub struct Lairs {
    /// How many to try for, as a half-open range.
    pub count: (i32, i32),
    pub far: i32,
    pub reach: i32,
    /// Whose, by weight.
    pub kinds: &'static [(Haunt, i32)],
}

/// What a level's sign says: a fixed text for every level of the theme, else the
/// first level of the band gives a hint of what lies ahead, and the rest a tip.
pub struct Signs {
    pub fixed: Option<&'static [&'static str]>,
    pub first: Option<[&'static str; 2]>,
}

/// How a theme looks: the colour cast of its materials, how dark it is beyond
/// the torch, and what hangs in the air. The deeper themes are darker, colder
/// or redder, and close in from the screen edges.
#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color,
    /// Light level at the edge of the torch's reach.
    pub ambient: f32,
    /// The torch's colour.
    pub torch: [f32; 3],
    /// Explored tiles out of sight.
    pub remembered: Color,
    /// Highlight on wall sides that border open ground.
    pub edge: Color,
    /// Colour casts multiplied into the tileset's floors, walls, moss and water.
    /// Tints are clamped at 1, so casts can only darken: keep every channel <= 1
    /// or the hue shifts as the torch brightens a tile.
    pub floor: [f32; 3],
    pub wall: [f32; 3],
    pub moss: [f32; 3],
    pub water: [f32; 3],
    /// How strongly the screen edges are darkened.
    pub vignette: f32,
    /// How far everything beyond the lamp is darkened towards moonlit blue, from 0 to 1: for open
    /// ground at night, where walls don't make the dark.
    pub night: f32,
    pub motes: Motes,
}

/// Specks drifting in the air, drawn in world space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motes {
    None,
    /// Dust drifting slowly sideways, seen only by torchlight.
    Dust,
    /// Embers rising from the deep that glow on their own.
    Embers,
}

pub const PLAIN: [f32; 3] = [1.0, 1.0, 1.0];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

/// Three to five lairs, a square nine tiles across each, a dozen steps from the way in.
const LAIRS: Lairs = Lairs { count: (3, 6), far: 12, reach: 4, kinds: &[] };

const CAVERNS: CavesSpec = CavesSpec { fill: 0.45, grass: ((4, 8), (30, 90)), water: ((2, 5), (20, 70)) };
/// Half the floor under black water.
const DROWNED: CavesSpec = CavesSpec { fill: 0.45, grass: ((1, 3), (20, 50)), water: ((8, 12), (70, 160)) };
/// Wide open dark, with only a little pale growth.
const HOLLOWS: CavesSpec = CavesSpec { fill: 0.41, grass: ((1, 3), (15, 40)), water: ((1, 3), (15, 40)) };

#[rustfmt::skip]
pub static THEMES: [ThemeDef; 7] = [
    ThemeDef {
        id: "town",
        name: "Hollowmere",
        layout: Layout::Town,
        shapes: &[],
        furnish: Furnish::Nothing,
        palette: Palette {
            background: rgb(10, 9, 14), ambient: 0.6, torch: [1.0, 0.92, 0.8],
            remembered: Color::new(0.38, 0.4, 0.55, 1.0), edge: rgb(118, 108, 130),
            floor: PLAIN, wall: PLAIN, moss: PLAIN, water: PLAIN, vignette: 0.0, night: 0.0, motes: Motes::None,
        },
        ambience: Ambience::Town,
        score: Score::Town,
        water_layer: 1.0,
        signs: Signs { fixed: Some(lore::SIGN_TOWN), first: None },
        litter: None,
        cracks: None,
        embers: None,
        glimmer: None,
        motion: AmbientMotion::VILLAGE,
        signature: None,
    },
    // Warm sandstone cellars, still close to the world above.
    ThemeDef {
        id: "undercroft",
        name: "Undercroft",
        layout: Layout::Rooms(RoomsSpec {
            max: 10, w: (8, 17), h: (7, 13), winding: false,
            outlines: &[(Outline::Joined, 5), (Outline::Canted, 2), (Outline::Fallen, 2), (Outline::Square, 2)],
            pillars: Some(Pillars { inset: 2, step: 3, min_room: (7, 6) }),
            moss: Some(0.15), flood: None, niches: None, doors: DOORS, secrets: SECRETS,
        }),
        shapes: &[(Shape::Scattered, 2), (Shape::Gallery, 3), (Shape::Ring, 2), (Shape::Halls, 2), (Shape::Wings, 1)],
        furnish: Furnish::Rooms {
            styles: &[
                (Style::Dress(&RUNNER), 2),
                (Style::Dress(&SHRINE), 2),
                (Style::Dress(&WEBBED), 1),
                (Style::Dress(&REFECTORY), 2),
                (Style::Dress(&STORES), 2),
                (Style::Dress(&DORTER), 2),
                (Style::Dress(&SCRIPTORIUM), 1),
                (Style::Dress(&FALLEN), 1),
                (Style::Haunt(Haunt::Rats), 2),
                (Style::Haunt(Haunt::Slimes), 1),
            ],
            graves: 0.85,
        },
        palette: Palette {
            background: rgb(14, 11, 10), ambient: 0.32, torch: [1.0, 0.9, 0.72],
            remembered: Color::new(0.22, 0.19, 0.2, 1.0), edge: rgb(158, 134, 106),
            floor: [1.0, 0.8, 0.6], wall: [1.0, 0.84, 0.66], moss: PLAIN, water: PLAIN,
            vignette: 0.1, night: 0.0, motes: Motes::Dust,
        },
        ambience: Ambience::Undercroft,
        score: Score::Cellars,
        water_layer: 1.0,
        signs: Signs { fixed: Some(lore::SIGN_UNDERCROFT), first: None },
        litter: None,
        cracks: None,
        embers: None,
        glimmer: None,
        motion: AmbientMotion::BATS,
        signature: Some(Signature {
            landing: &CELLAR,
            landing_brazier: true,
            purse: (6, 12),
            first_foe: Some(FirstFoe { kind: Kind::Rat, away: 10 }),
            stash: Some(Stash { dressing: &LARDER, keeper: Kind::Rat, potions: 1, min_area: 6 }),
        }),
    },
    ThemeDef {
        id: "crypt",
        name: "Crypt",
        layout: Layout::Rooms(RoomsSpec {
            max: 14, w: (5, 14), h: (5, 11), winding: false,
            outlines: &[(Outline::Joined, 4), (Outline::Round, 3), (Outline::Canted, 2), (Outline::Fallen, 2), (Outline::Square, 2)],
            pillars: None, moss: Some(0.25), flood: Some(0.2), niches: Some(0.35), doors: DOORS, secrets: SECRETS,
        }),
        shapes: &[(Shape::Scattered, 2), (Shape::Gallery, 2), (Shape::Ring, 2), (Shape::Wings, 2), (Shape::Warren, 1)],
        furnish: Furnish::Rooms {
            styles: &[
                (Style::Haunt(Haunt::Dead), 4),
                (Style::Dress(&SHRINE), 2),
                (Style::Dress(&WEBBED), 1),
                (Style::Dress(&CHAPEL), 2),
                (Style::Dress(&SCRIPTORIUM), 1),
                (Style::Dress(&CHARNEL), 1),
                (Style::Dress(&FALLEN), 1),
                (Style::Haunt(Haunt::Goblins), 2),
                (Style::Haunt(Haunt::Rats), 1),
                (Style::Haunt(Haunt::Slimes), 1),
            ],
            graves: 0.85,
        },
        palette: Palette {
            background: rgb(10, 9, 14), ambient: 0.25, torch: [1.0, 0.92, 0.8],
            remembered: Color::new(0.16, 0.17, 0.26, 1.0), edge: rgb(118, 108, 130),
            floor: PLAIN, wall: PLAIN, moss: PLAIN, water: PLAIN, vignette: 0.25, night: 0.0, motes: Motes::Dust,
        },
        ambience: Ambience::Crypt,
        score: Score::Halls,
        water_layer: 1.0,
        signs: Signs { fixed: None, first: Some(lore::HINT_CRYPT) },
        litter: Some(Litter { odds: 40, props: BONES }),
        cracks: None,
        embers: None,
        glimmer: None,
        motion: AmbientMotion::BATS,
        signature: None,
    },
    // Bone-pale floors between cold, greenish walls.
    ThemeDef {
        id: "ossuary",
        name: "Ossuary",
        layout: Layout::Rooms(RoomsSpec {
            max: 22, w: (4, 9), h: (3, 8), winding: true,
            outlines: &[(Outline::Fallen, 5), (Outline::Joined, 3), (Outline::Round, 2), (Outline::Square, 1)],
            pillars: None, moss: None, flood: None, niches: Some(0.6), doors: DOORS, secrets: SECRETS,
        }),
        shapes: &[(Shape::Scattered, 2), (Shape::Warren, 3), (Shape::Ring, 2), (Shape::Wings, 2), (Shape::Gallery, 1)],
        furnish: Furnish::Rooms {
            styles: &[
                (Style::Haunt(Haunt::Dead), 5),
                (Style::Dress(&SHRINE), 1),
                (Style::Dress(&WEBBED), 1),
                (Style::Dress(&CHARNEL), 2),
                (Style::Dress(&CHAPEL), 1),
                (Style::Dress(&FALLEN), 1),
                (Style::Haunt(Haunt::Goblins), 2),
                (Style::Haunt(Haunt::Rats), 1),
                (Style::Haunt(Haunt::Slimes), 1),
            ],
            // Bones are heaped here more often than graves are dug.
            graves: 0.25,
        },
        palette: Palette {
            background: rgb(5, 8, 7), ambient: 0.19, torch: [0.95, 0.92, 0.84],
            remembered: Color::new(0.11, 0.15, 0.13, 1.0), edge: rgb(122, 138, 122),
            floor: [1.0, 0.98, 0.84], wall: [0.66, 0.82, 0.74], moss: PLAIN, water: [0.7, 0.9, 0.8],
            vignette: 0.55, night: 0.0, motes: Motes::Dust,
        },
        ambience: Ambience::Ossuary,
        score: Score::Bones,
        water_layer: 1.0,
        signs: Signs { fixed: None, first: Some(lore::HINT_OSSUARY) },
        litter: Some(Litter { odds: 5, props: BONES }),
        cracks: None,
        embers: None,
        glimmer: None,
        motion: AmbientMotion::BATS,
        signature: None,
    },
    ThemeDef {
        id: "caverns",
        name: "Caverns",
        layout: Layout::Caves(CAVERNS),
        shapes: &[(Shape::Open, 2), (Shape::Gorge, 2), (Shape::Chambers, 2), (Shape::Round, 2), (Shape::Mere, 1)],
        furnish: Furnish::Ground {
            min_walls: 3,
            scatter: &[(Decor::Mushrooms, 0.05), (Decor::Rubble, 0.025)],
            lairs: Some(Lairs {
                kinds: &[
                    (Haunt::Bats, 3),
                    (Haunt::Slimes, 2),
                    (Haunt::Rats, 2),
                    (Haunt::Goblins, 2),
                    (Haunt::Dead, 1),
                ],
                ..LAIRS
            }),
        },
        palette: Palette {
            background: rgb(10, 9, 12), ambient: 0.16, torch: [1.0, 0.92, 0.8],
            remembered: Color::new(0.18, 0.16, 0.22, 1.0), edge: rgb(128, 102, 82),
            floor: PLAIN, wall: PLAIN, moss: PLAIN, water: PLAIN, vignette: 0.3, night: 0.0, motes: Motes::None,
        },
        ambience: Ambience::Caverns,
        score: Score::Caves,
        water_layer: 1.0,
        signs: Signs { fixed: None, first: Some(lore::HINT_CAVERNS) },
        litter: None,
        cracks: None,
        embers: None,
        glimmer: None,
        motion: AmbientMotion::DRIPS,
        signature: None,
    },
    // Cold silt and murky water.
    ThemeDef {
        id: "drowned_caves",
        name: "Drowned Caves",
        layout: Layout::Caves(DROWNED),
        shapes: &[(Shape::Open, 1), (Shape::Mere, 3), (Shape::Chambers, 2), (Shape::Gorge, 2)],
        furnish: Furnish::Ground {
            min_walls: 3,
            scatter: &[(Decor::Mushrooms, 0.02), (Decor::Rubble, 0.025)],
            lairs: Some(Lairs {
                kinds: &[
                    (Haunt::Bats, 2),
                    (Haunt::Slimes, 3),
                    (Haunt::Rats, 1),
                    (Haunt::Goblins, 1),
                    (Haunt::Dead, 1),
                ],
                ..LAIRS
            }),
        },
        palette: Palette {
            background: rgb(4, 9, 12), ambient: 0.12, torch: [0.95, 0.92, 0.82],
            remembered: Color::new(0.09, 0.15, 0.19, 1.0), edge: rgb(82, 112, 118),
            floor: [0.74, 0.94, 1.0], wall: [0.68, 0.88, 1.0], moss: [0.7, 1.0, 0.95], water: [0.55, 0.8, 0.7],
            vignette: 0.45, night: 0.0, motes: Motes::None,
        },
        ambience: Ambience::DrownedCaves,
        score: Score::DeepWater,
        water_layer: 0.25,
        signs: Signs { fixed: None, first: Some(lore::HINT_DROWNED) },
        litter: None,
        cracks: None,
        embers: None,
        glimmer: None,
        motion: AmbientMotion::DRIPS,
        signature: None,
    },
    // Near-black red rock, pale fungus and black water. The torch barely holds.
    ThemeDef {
        id: "black_hollows",
        name: "Black Hollows",
        layout: Layout::Caves(HOLLOWS),
        // No mushrooms grow here, but the entry stays at zero so the dice fall as they always have.
        shapes: &[(Shape::Open, 2), (Shape::Round, 2), (Shape::Gorge, 2), (Shape::Chambers, 2), (Shape::Mere, 1)],
        furnish: Furnish::Ground {
            min_walls: 3,
            scatter: &[(Decor::Mushrooms, 0.0), (Decor::Rubble, 0.025)],
            lairs: Some(Lairs {
                kinds: &[
                    (Haunt::Crawlers, 3),
                    (Haunt::Bats, 2),
                    (Haunt::Goblins, 1),
                    (Haunt::Slimes, 1),
                    (Haunt::Dead, 1),
                ],
                ..LAIRS
            }),
        },
        palette: Palette {
            background: rgb(6, 2, 3), ambient: 0.07, torch: [1.0, 0.82, 0.64],
            remembered: Color::new(0.13, 0.06, 0.07, 1.0), edge: rgb(116, 58, 48),
            floor: [0.78, 0.58, 0.56], wall: [0.82, 0.54, 0.5], moss: [0.9, 0.62, 1.0], water: [0.45, 0.4, 0.55],
            vignette: 0.7, night: 0.0, motes: Motes::Embers,
        },
        ambience: Ambience::BlackHollows,
        score: Score::Hollows,
        water_layer: 1.0,
        signs: Signs { fixed: None, first: Some(lore::HINT_HOLLOWS) },
        litter: None,
        cracks: Some(11),
        embers: Some(0.03),
        glimmer: Some((4, HOLLOW_FUNGUS_LIGHT)),
        motion: AmbientMotion::STILL,
        signature: None,
    },
];
