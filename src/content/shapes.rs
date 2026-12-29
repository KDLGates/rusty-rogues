//! Shapes: the bones of a floor. A theme says what a floor is built of (its rooms, its
//! rock, its furnishing) and a shape says how that is arranged: strung along a gallery,
//! bent into a ring, split into two wings. Which shapes suit a theme, and how often, is
//! `ThemeDef::shapes`; which one a floor of a given run gets is planned in `night.rs`;
//! the generators in `ground.rs` carry it out.
//!
//! A new arrangement of an existing plan is a new row in `SHAPES`.

use std::fmt;

/// A shape in `SHAPES`, by position.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shape(u8);

/// The built-in shapes, in `SHAPES` order (a test checks).
#[allow(non_upper_case_globals)]
impl Shape {
    pub const Scattered: Shape = Shape(0);
    pub const Gallery: Shape = Shape(1);
    pub const Ring: Shape = Shape(2);
    pub const Halls: Shape = Shape(3);
    pub const Wings: Shape = Shape(4);
    pub const Warren: Shape = Shape(5);
    pub const Open: Shape = Shape(6);
    pub const Gorge: Shape = Shape(7);
    pub const Chambers: Shape = Shape(8);
    pub const Round: Shape = Shape(9);
    pub const Mere: Shape = Shape(10);
}

impl Shape {
    pub fn all() -> impl Iterator<Item = Shape> {
        (0..SHAPES.len() as u8).map(Shape)
    }

    pub fn def(self) -> &'static ShapeDef {
        &SHAPES[self.0 as usize]
    }

    pub fn id(self) -> &'static str {
        self.def().id
    }

    pub fn from_id(id: &str) -> Option<Shape> {
        Shape::all().find(|s| s.id() == id)
    }
}

impl fmt::Debug for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl serde::Serialize for Shape {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Shape {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Shape::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Shape {id:?}")))
    }
}

pub struct ShapeDef {
    /// Stable name, for saves, `--shape` and written nights.
    pub id: &'static str,
    /// Told on first coming to such a floor: what can be made out of it from the ladder.
    pub told: &'static str,
    pub ground: Ground,
}

/// What a shape arranges. A theme of worked stone takes `Stone` shapes and caves take `Rock`.
pub enum Ground {
    Stone(Stone),
    Rock(Rock),
}

/// How rooms are placed and joined.
pub struct Stone {
    pub plan: StonePlan,
    /// Most rooms, and their sizes as (width, height) ranges, in place of the theme's own.
    pub rooms: Option<Rooms>,
    /// Links beyond those it takes to join every room, between near neighbours.
    pub loops: usize,
}

pub struct Rooms {
    pub max: usize,
    pub w: (i32, i32),
    pub h: (i32, i32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StonePlan {
    /// Wherever they fit, each joined to its nearest.
    Scattered,
    /// Either side of one long hall that runs the length of the floor.
    Gallery,
    /// Round a circuit, with one room in the middle of it.
    Ring,
    /// In two halves with solid rock between, joined at two crossings.
    Wings,
}

/// What a room is cut to within the rectangle it takes up. The middle of the rectangle is always open floor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outline {
    /// The whole of it, four square corners.
    Square,
    /// Two halls run together, one across and one down: an ell, a tee or a cross, as they happen to fall.
    Joined,
    /// Rounded off all about.
    Round,
    /// Square, but with its corners cut away.
    Canted,
    /// Worn and fallen in along its walls, with one corner lost under the rock.
    Fallen,
}

/// How a cave is hollowed out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rock {
    /// All of a piece, as the rock falls.
    Open,
    /// One winding ravine with pockets off it.
    Gorge,
    /// Separate caverns joined by narrow ways.
    Chambers,
    /// A way either side of a great mass of rock.
    Round,
    /// Shores around a wide black pool.
    Mere,
}

const fn stone(plan: StonePlan, loops: usize) -> Ground {
    Ground::Stone(Stone { plan, rooms: None, loops })
}

const HALLS: Rooms = Rooms { max: 6, w: (13, 21), h: (9, 14) };
const WARREN: Rooms = Rooms { max: 26, w: (3, 7), h: (3, 6) };

#[rustfmt::skip]
pub static SHAPES: [ShapeDef; 11] = [
    ShapeDef {
        id: "scattered",
        told: "Passages lead off every which way.",
        ground: stone(StonePlan::Scattered, 3),
    },
    ShapeDef {
        id: "gallery",
        told: "Your steps echo down a long hall somewhere ahead.",
        ground: stone(StonePlan::Gallery, 2),
    },
    ShapeDef {
        id: "ring",
        told: "The walls bend. These halls run round in a ring.",
        ground: stone(StonePlan::Ring, 0),
    },
    ShapeDef {
        id: "halls",
        told: "The dark is wide here. Few halls, and great ones.",
        ground: Ground::Stone(Stone { plan: StonePlan::Scattered, rooms: Some(HALLS), loops: 2 }),
    },
    ShapeDef {
        id: "wings",
        told: "Two wings, by the old plan, and two ways across.",
        ground: stone(StonePlan::Wings, 2),
    },
    ShapeDef {
        id: "warren",
        told: "Small cells crowd close, one into the next.",
        ground: Ground::Stone(Stone { plan: StonePlan::Scattered, rooms: Some(WARREN), loops: 7 }),
    },
    ShapeDef {
        id: "open",
        told: "The rock opens out on all sides.",
        ground: Ground::Rock(Rock::Open),
    },
    ShapeDef {
        id: "gorge",
        told: "A ravine winds away into the dark.",
        ground: Ground::Rock(Rock::Gorge),
    },
    ShapeDef {
        id: "chambers",
        told: "The rock closes in. Air moves through narrow ways.",
        ground: Ground::Rock(Rock::Chambers),
    },
    ShapeDef {
        id: "round",
        told: "A great mass of rock stands ahead, a way round either side.",
        ground: Ground::Rock(Rock::Round),
    },
    ShapeDef {
        id: "mere",
        told: "Still water, wide and black, lies at the heart of this place.",
        ground: Ground::Rock(Rock::Mere),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::themes::{Layout, THEMES};

    #[test]
    fn shapes_are_well_formed_and_each_is_used_where_it_can_be_built() {
        let named = [
            (Shape::Scattered, "scattered"),
            (Shape::Gallery, "gallery"),
            (Shape::Ring, "ring"),
            (Shape::Halls, "halls"),
            (Shape::Wings, "wings"),
            (Shape::Warren, "warren"),
            (Shape::Open, "open"),
            (Shape::Gorge, "gorge"),
            (Shape::Chambers, "chambers"),
            (Shape::Round, "round"),
            (Shape::Mere, "mere"),
        ];
        assert_eq!(named.len(), SHAPES.len());
        for (shape, id) in named {
            assert_eq!(shape.id(), id);
            assert_eq!(Shape::from_id(id), Some(shape));
            assert!(shape.def().told.chars().count() <= 70, "{id}: too long for the log");
            assert!(THEMES.iter().any(|t| t.shapes.iter().any(|&(s, _)| s == shape)), "{id} is never used");
        }
        for t in &THEMES {
            assert_eq!(t.shapes.len() >= 2, !matches!(t.layout, Layout::Town), "{}", t.id);
            for &(shape, weight) in t.shapes {
                let fits = match t.layout {
                    Layout::Town => false,
                    Layout::Rooms(_) => matches!(shape.def().ground, Ground::Stone(_)),
                    Layout::Caves(_) => matches!(shape.def().ground, Ground::Rock(_)),
                };
                assert!(fits && weight > 0, "{} can't be laid out as {shape:?}", t.id);
            }
        }
    }
}
