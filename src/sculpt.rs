//! How each figure is shaped behind its sprite.
//!
//! A sprite is only a front. A `Sculpt` says what solid stands behind each region of it: which rows
//! are a head, a hat's brim or a skirt, turned like a pot on a wheel; which columns are a rat's
//! body or a beetle's shell, seen from the side and turned about their length; where the arms hang,
//! how far forward the lantern is held, where the far legs stand. `figure` builds the voxels.
//!
//! Depth is measured in voxels from the plane of the sprite, towards the viewer. Parts are looked
//! up in order and the first whose region holds a pixel shapes it, so small parts go before the
//! big ones they sit on. Walk frames and gear share their owner's sculpt.

use crate::tileset as ts;

/// The solid behind a region of the sprite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Each row is a slice of something round standing upright, as deep as it is wide (times this).
    Upright(f32),
    /// Each column is a slice of something round lying along the ground, as deep as it is tall (times this).
    Lying(f32),
    /// A slab between two depths, back and front.
    Slab(f32, f32),
}

/// One region of a sprite: columns and rows, both ends included.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub cols: (i32, i32),
    pub rows: (i32, i32),
    pub form: Form,
    /// Where the middle of the solid stands.
    pub depth: f32,
    /// Depth gained per column away from the sprite's middle, for wings swept back.
    pub sweep: f32,
    /// Whether ink here is the thing itself (a spider's legs) and not an outline to take off.
    pub inked: bool,
}

/// An ellipsoid the front doesn't show: a far leg, a cloak's back. It never covers the sprite.
#[derive(Clone, Copy, Debug)]
pub struct Lump {
    /// Column, row and depth of its centre.
    pub at: (f32, f32, f32),
    pub size: (f32, f32, f32),
    /// A letter of the sprite palette.
    pub colour: char,
}

#[derive(Clone, Copy, Debug)]
pub struct Sculpt {
    pub parts: &'static [Part],
    pub lumps: &'static [Lump],
    /// How deep ink inside the figure is cut: a skull's eyes and the gaps between ribs.
    pub sockets: f32,
    /// How dark the edge is against the figure, where the sprite has its outline.
    pub edge: f32,
    /// How far clumps of the surface stand in and out: leaves, not a polished ball.
    pub rough: f32,
}

const fn part(cols: (i32, i32), rows: (i32, i32), form: Form, depth: f32) -> Part {
    Part { cols, rows, form, depth, sweep: 0.0, inked: false }
}

const fn swept(cols: (i32, i32), rows: (i32, i32), form: Form, depth: f32, sweep: f32) -> Part {
    Part { cols, rows, form, depth, sweep, inked: false }
}

/// Thin dark legs, drawn in ink.
const fn legs(cols: (i32, i32), rows: (i32, i32), depth: f32) -> Part {
    Part { cols, rows, form: Form::Slab(-0.5, 0.5), depth, sweep: 0.0, inked: true }
}

/// Bars with dark between them, which stays as wide as it is drawn.
const fn ribs(cols: (i32, i32), rows: (i32, i32)) -> Part {
    Part { cols, rows, form: Form::Upright(0.95), depth: 0.2, sweep: 0.0, inked: true }
}

const fn lump(at: (f32, f32, f32), size: (f32, f32, f32), colour: char) -> Lump {
    Lump { at, size, colour }
}

const fn sculpt(parts: &'static [Part], lumps: &'static [Lump]) -> Sculpt {
    Sculpt { parts, lumps, sockets: 0.0, edge: 0.66, rough: 0.0 }
}

use Form::{Lying, Slab, Upright};

const ALL: (i32, i32) = (0, 15);
const FOOT: Form = Slab(-1.4, 2.0);

/// Something with no sculpt of its own (a find on the floor): a small rounded relief.
pub const PLAIN: Sculpt = sculpt(&[part(ALL, ALL, Upright(0.34), 0.0)], &[]);

const BELL: Sculpt = sculpt(
    &[
        part(ALL, (0, 2), Slab(-1.4, 1.4), 0.0), // The headstock,
        part(ALL, (3, 15), Upright(0.9), 0.0),   // and the bell, turned like a pot.
    ],
    &[],
);

/// A board hung from a bracket, a thumb thick, its picture standing out a little.
const SIGN: Sculpt = sculpt(
    &[
        part(ALL, (0, 3), Slab(-0.5, 1.0), 1.0),
        part(ALL, (4, 4), Slab(-0.5, 0.5), 1.0),
        part((5, 9), (7, 12), Slab(-0.5, 2.2), 0.6),
        part(ALL, ALL, Slab(-0.5, 1.2), 0.6),
    ],
    &[],
);

/// The sculpts, by the sprite they shape.
pub const SCULPTS: [(usize, Sculpt); 36] = [
    (
        ts::PLAYER,
        Sculpt {
            parts: &[
                part((0, 0), (0, 10), Slab(-0.5, 0.5), 2.4),   // A blade held forward,
                part((1, 2), (5, 7), Slab(-0.8, 0.8), 2.4),    // its guard,
                part((0, 2), (7, 10), Upright(0.9), 1.8),      // and the hand on it.
                part((12, 12), ALL, Slab(-0.5, 0.5), 2.6),     // The staff,
                part((11, 15), (0, 3), Slab(-0.5, 0.5), 2.6),  // its crook,
                part((13, 15), (4, 9), Upright(1.0), 2.6),     // the lantern hung from it,
                part((11, 11), (8, 10), Slab(-0.6, 1.2), 1.6), // the hand.
                part((5, 8), (4, 7), Slab(-3.0, 2.4), 0.0),    // The face, back inside the hood.
                part((1, 11), (0, 7), Upright(0.68), -0.5),    // The hood.
                part((1, 10), (8, 8), Upright(0.8), 0.3),      // The scarf round the neck.
                part((1, 10), (9, 13), Upright(0.78), -0.2),   // The cloak.
                part((2, 10), (15, 15), FOOT, 0.3),
                part((2, 10), (14, 14), Upright(1.0), 0.0),
            ],
            lumps: &[lump((6.0, 10.5, -2.4), (3.9, 4.2, 2.4), 'H'), lump((6.0, 4.5, -2.8), (3.4, 3.2, 2.2), 'H')],
            sockets: 0.0,
            edge: 0.42,
            rough: 0.0,
        },
    ),
    (
        ts::RAT,
        sculpt(
            &[
                part((9, 11), (4, 6), Slab(-0.5, 0.6), 1.8), // An ear each side of the head.
                part((12, 15), (4, 6), Slab(-0.5, 0.6), -1.8),
                part((0, 2), (10, 14), Slab(-0.5, 0.5), 0.0), // The tail.
                part((5, 7), (13, 15), Slab(-0.6, 0.8), -1.8),
                part(ALL, (14, 15), Slab(-0.6, 0.9), 1.8),
                part((12, 15), (7, 11), Lying(0.72), 0.0), // The head tapers to the snout.
                part(ALL, (6, 13), Lying(0.86), 0.0),
            ],
            &[lump((4.0, 14.0, -1.9), (1.0, 1.4, 0.9), 'P'), lump((10.0, 14.0, -1.9), (0.9, 1.4, 0.9), 'P')],
        ),
    ),
    (ts::SLIME, sculpt(&[part(ALL, ALL, Upright(0.72), 0.0)], &[])),
    (
        ts::GOBLIN,
        sculpt(
            &[
                swept((0, 4), (0, 4), Slab(-0.6, 0.6), 0.6, -0.35), // Ears, laid back.
                swept((11, 15), (0, 3), Slab(-0.6, 0.6), 0.6, -0.35),
                part((3, 12), (2, 7), Upright(0.84), 0.6), // The head, thrust forward.
                part((15, 15), ALL, Slab(-0.5, 0.5), 2.6),
                part((12, 15), (8, 11), Upright(1.0), 2.0),
                part((1, 3), (8, 11), Upright(1.0), 1.4),
                part((4, 12), (8, 12), Upright(0.7), 0.0),
                part(ALL, (15, 15), FOOT, 0.4),
                part(ALL, (13, 14), Upright(1.1), 0.0),
            ],
            &[lump((7.6, 9.2, -1.8), (3.0, 2.4, 2.2), 'N')],
        ),
    ),
    (
        ts::SKELETON,
        Sculpt {
            parts: &[
                part((3, 12), (1, 5), Upright(0.88), 0.2), // The skull,
                part((4, 11), (6, 7), Upright(0.66), 0.8), // and the jaw under it.
                part((1, 4), (8, 13), Upright(0.8), 0.9),
                part((11, 14), (8, 13), Upright(0.8), 0.9),
                part((4, 11), (8, 8), Upright(0.7), 0.2), // The collar bones,
                ribs((5, 10), (9, 12)),                   // and the ribs, curving round.
                part((4, 11), (13, 13), Upright(0.6), 0.0),
                part(ALL, (15, 15), Slab(-0.8, 1.8), 0.2),
                part(ALL, (14, 14), Upright(0.9), 0.0),
            ],
            lumps: &[lump((7.0, 10.5, -1.6), (0.8, 3.0, 0.8), 'W')],
            sockets: 1.6,
            edge: 0.55,
            rough: 0.0,
        },
    ),
    (
        ts::RESTLESS,
        Sculpt {
            parts: &[
                part((4, 12), (0, 6), Upright(0.86), 1.4), // The bound head, sunk forward,
                part((0, 2), (9, 13), Upright(1.0), 1.8),  // arms hanging,
                part((11, 13), (9, 13), Upright(1.0), 1.8),
                part(ALL, (6, 13), Upright(0.7), -0.2), // the wound body, stooped,
                part(ALL, (15, 15), FOOT, 0.3),
                part(ALL, (14, 14), Upright(0.8), 0.0), // and the loose hem.
            ],
            lumps: &[lump((6.5, 10.0, -2.4), (3.0, 3.8, 1.6), 'B'), lump((6.0, 14.2, -3.0), (2.2, 1.0, 2.2), 'B')],
            sockets: 1.4,
            edge: 0.5,
            rough: 0.0,
        },
    ),
    (ts::RESTLESS_FALLEN, sculpt(&[part((0, 6), ALL, Upright(0.8), 0.6), part(ALL, ALL, Lying(1.2), 0.0)], &[])),
    (
        ts::WARDEN,
        sculpt(
            &[
                part((13, 15), (11, 15), Slab(-0.5, 0.5), 3.0), // The great key.
                part(ALL, (3, 3), Upright(0.6), -0.8),          // The helm's brim goes all the way round,
                part(ALL, (0, 2), Upright(0.7), -0.8),          // and its crown.
                part((3, 12), (4, 6), Upright(0.74), 1.2),
                part((0, 4), (7, 9), Upright(1.1), 0.2), // Pauldrons.
                part((11, 15), (7, 9), Upright(1.1), 0.2),
                part((0, 3), (10, 12), Upright(1.0), 1.6),
                part((12, 15), (10, 11), Upright(1.0), 1.6),
                part((4, 11), (7, 12), Upright(0.8), 0.0),
                part(ALL, (15, 15), FOOT, 0.4),
                part(ALL, (13, 14), Upright(1.1), 0.0),
            ],
            &[lump((7.5, 10.4, -2.8), (4.6, 4.0, 1.4), 'R')],
        ),
    ),
    (
        ts::GLOAMWING,
        sculpt(
            &[
                part((5, 10), (0, 3), Slab(-0.5, 0.6), 0.2),
                part((5, 10), ALL, Upright(0.9), 0.4),
                swept((0, 4), ALL, Slab(-0.5, 0.5), 1.4, -0.55), // Wings swept back.
                swept((11, 15), ALL, Slab(-0.5, 0.5), 1.4, -0.55),
            ],
            &[lump((7.5, 8.5, -2.0), (1.8, 2.2, 2.2), 'u')],
        ),
    ),
    (
        ts::CRAGBACK,
        sculpt(
            &[
                part((13, 15), (8, 11), Lying(0.8), 0.0),  // The head, poking out from
                part(ALL, (0, 10), Lying(0.62), 0.0),      // the shell,
                part(ALL, (11, 11), Slab(-4.4, 4.4), 0.0), // which has a flat rim.
                part(ALL, (12, 12), Slab(-1.0, 1.0), 3.0),
                legs(ALL, (13, 15), 3.0),
            ],
            &[lump((6.0, 8.4, 0.0), (5.6, 3.0, 4.6), 'G')],
        ),
    ),
    (ts::EEL, sculpt(&[part(ALL, (0, 3), Slab(-0.5, 0.5), 0.0), part(ALL, ALL, Lying(1.0), 0.0)], &[])),
    (
        ts::SLAGSPITTER,
        sculpt(
            &[
                part((13, 15), (8, 11), Lying(1.0), 0.0), // The muzzle.
                part((0, 12), (3, 11), Lying(0.62), 0.0),
                part((3, 5), (12, 15), Slab(-1.0, 1.0), 2.6),
                part((9, 13), (12, 15), Slab(-1.0, 1.0), 2.6),
                part((6, 8), (12, 15), Slab(-1.0, 1.0), -2.2),
                part(ALL, ALL, Lying(0.7), 0.0),
            ],
            &[lump((3.5, 13.0, -2.4), (1.2, 1.8, 1.2), 'd'), lump((10.5, 13.0, -2.4), (1.2, 1.8, 1.2), 'd')],
        ),
    ),
    (
        ts::HOLLOW_MOTHER,
        sculpt(
            &[
                part((11, 15), (7, 12), Lying(0.8), 0.6), // The head, low in front of
                part((0, 14), (0, 12), Lying(0.9), 0.0),  // the great egg-heavy belly.
                part((5, 8), (13, 13), Upright(0.7), 0.0),
                legs(ALL, (13, 15), 3.0),
            ],
            &[
                lump((2.5, 14.0, -2.6), (0.7, 1.8, 0.7), 'K'),
                lump((6.5, 14.0, -3.2), (0.7, 1.8, 0.7), 'K'),
                lump((10.5, 14.0, -2.6), (0.7, 1.8, 0.7), 'K'),
            ],
        ),
    ),
    (ts::EGG_SAC, sculpt(&[part(ALL, ALL, Upright(0.9), 0.0)], &[])),
    (
        ts::MITE,
        sculpt(
            &[
                part((5, 10), (9, 12), Upright(0.85), 0.0),
                legs((0, 4), ALL, 0.6),
                legs((11, 15), ALL, 0.6),
                part((4, 11), (9, 12), Upright(0.85), 0.0),
                legs(ALL, ALL, 0.6),
            ],
            &[],
        ),
    ),
    (
        ts::SHOPKEEPER,
        sculpt(
            &[
                part((1, 3), (4, 5), Slab(-1.0, 0.8), -2.0), // The kerchief's knot.
                part((3, 12), (0, 4), Upright(0.88), -0.2),
                part((4, 12), (5, 8), Upright(0.8), 0.0),
                part((2, 3), (9, 11), Upright(1.0), 1.0),
                part((11, 13), (9, 13), Upright(1.0), 1.0),
                part((1, 14), (9, 15), Upright(0.74), 0.0), // Skirts.
            ],
            &[lump((7.0, 7.0, -2.0), (3.0, 2.0, 1.8), 'N')],
        ),
    ),
    (
        ts::ELDER,
        sculpt(
            &[
                part((4, 11), (7, 10), Slab(-2.0, 3.6), 0.0), // The beard over the chest.
                part((2, 12), (0, 6), Upright(0.86), 0.0),
                part((12, 14), (9, 12), Upright(1.0), 0.8),
                part(ALL, (9, 15), Upright(0.66), 0.0),
            ],
            &[],
        ),
    ),
    (
        ts::VILLAGER,
        sculpt(
            &[
                part(ALL, (3, 5), Upright(0.8), 0.0), // A straw brim, right round.
                part(ALL, (0, 2), Upright(0.95), 0.0),
                part((3, 12), (6, 8), Upright(0.8), 0.0),
                part((2, 3), (9, 12), Upright(1.0), 0.8),
                part((12, 13), (9, 12), Upright(1.0), 0.8),
                part((4, 11), (9, 13), Upright(0.7), 0.0),
                part(ALL, (14, 15), FOOT, 0.2),
            ],
            &[],
        ),
    ),
    (
        ts::CHILD,
        sculpt(
            &[
                part((11, 15), ALL, Slab(-0.6, 0.6), 2.0), // The pinwheel.
                part((2, 10), (2, 9), Upright(0.84), 0.0),
                part((2, 10), (10, 13), Upright(0.72), 0.0),
                part(ALL, (15, 15), FOOT, 0.2),
                part(ALL, (14, 14), Upright(1.0), 0.0),
            ],
            &[lump((6.0, 6.0, -2.4), (3.2, 3.0, 1.6), 'C')],
        ),
    ),
    (
        ts::GUARD,
        sculpt(
            &[
                part((2, 12), (0, 3), Upright(0.88), 0.0), // The helmet.
                part((3, 11), (4, 5), Upright(0.8), 0.0),
                part((2, 12), (6, 7), Slab(-1.6, 3.4), 0.0), // A fine moustache.
                part((1, 3), (8, 11), Upright(1.1), 0.6),
                part((11, 13), (8, 11), Upright(1.1), 0.6),
                part((4, 10), (8, 12), Upright(0.78), 0.0),
                part(ALL, (15, 15), FOOT, 0.2),
                part(ALL, (13, 14), Upright(1.0), 0.0),
            ],
            &[],
        ),
    ),
    (
        ts::WOODCUTTER,
        sculpt(
            &[
                part((11, 15), ALL, Slab(-0.6, 0.6), 2.2), // The axe.
                part((3, 11), (6, 7), Slab(-1.4, 3.6), 0.0),
                part((3, 11), (0, 5), Upright(0.86), 0.0),
                part((2, 3), (8, 10), Upright(1.1), 0.8),
                part((9, 10), (9, 10), Upright(1.1), 1.4),
                part((3, 11), (8, 12), Upright(0.76), 0.0),
                part(ALL, (15, 15), FOOT, 0.2),
                part(ALL, (13, 14), Upright(1.0), 0.0),
            ],
            &[],
        ),
    ),
    (
        ts::WASHERWOMAN,
        sculpt(
            &[
                part((10, 15), (9, 12), Lying(0.9), 2.0), // The bundle on her hip.
                part((3, 11), (0, 3), Upright(0.9), -0.2),
                part((3, 10), (4, 6), Upright(0.8), 0.0),
                part((1, 3), (8, 10), Upright(1.0), 0.8),
                part((2, 12), (7, 13), Upright(0.76), 0.0),
                part(ALL, (14, 15), FOOT, 0.0),
            ],
            &[],
        ),
    ),
    (
        ts::KEEPER,
        sculpt(
            &[
                part((12, 15), (11, 14), Upright(1.0), 2.2), // The mug.
                part((2, 3), (3, 5), Slab(-1.2, 1.0), -1.0),
                part((3, 11), (0, 7), Upright(0.86), 0.0),
                part((1, 2), (8, 12), Upright(1.1), 0.8),
                part((11, 12), (8, 12), Upright(1.1), 1.0),
                part((2, 12), (8, 15), Upright(0.76), 0.0),
            ],
            &[],
        ),
    ),
    (
        ts::SHEEP,
        sculpt(
            &[
                part((11, 15), (6, 11), Lying(0.62), 0.4),
                part((0, 11), (3, 12), Lying(0.86), 0.0),
                part((3, 6), (13, 15), Slab(-0.7, 0.8), 2.0),
                part((7, 11), (13, 15), Slab(-0.7, 0.8), 2.0),
            ],
            &[lump((4.4, 13.6, -1.9), (0.9, 1.8, 0.9), 'd'), lump((9.4, 13.6, -1.9), (0.9, 1.8, 0.9), 'd')],
        ),
    ),
    (ts::GOLD, sculpt(&[part(ALL, ALL, Upright(0.7), 0.0)], &[])),
    (ts::POTION, sculpt(&[part(ALL, ALL, Upright(0.55), 0.0)], &[])),
    // What stands on open ground.
    (
        ts::TREE,
        Sculpt {
            parts: &[
                part(ALL, (0, 10), Upright(0.95), 0.0), // A round crown over
                part(ALL, (11, 13), Upright(1.0), 0.0), // a slim trunk,
                part(ALL, (14, 15), Upright(0.8), 0.0), // spreading at the root.
            ],
            lumps: &[],
            sockets: 0.0,
            edge: 0.6,
            rough: 1.3,
        },
    ),
    (
        ts::WELL,
        sculpt(
            &[
                part((2, 3), (0, 6), Slab(-0.8, 0.8), 0.0), // Two posts,
                part((12, 13), (0, 6), Slab(-0.8, 0.8), 0.0),
                part(ALL, (0, 3), Lying(1.0), 0.0),      // the winch between them,
                part((7, 8), ALL, Slab(-0.5, 0.5), 0.0), // the rope,
                part(ALL, (7, 15), Upright(0.7), 0.0),   // and the ring of stones.
            ],
            &[],
        ),
    ),
    (
        ts::WELL_FULL,
        sculpt(
            &[
                part((2, 3), (0, 6), Slab(-0.8, 0.8), 0.0),
                part((12, 13), (0, 6), Slab(-0.8, 0.8), 0.0),
                part(ALL, (0, 3), Lying(1.0), 0.0),
                part(ALL, (7, 15), Upright(0.7), 0.0),
            ],
            &[],
        ),
    ),
    (ts::BELL, BELL),
    (ts::BELL_RUNG, BELL),
    // What hangs on walls.
    (
        ts::BANNER,
        sculpt(
            &[
                part(ALL, (0, 1), Lying(1.0), 1.6), // The rod, and cloth falling from it in folds.
                part((0, 4), ALL, Slab(-0.5, 0.5), 0.0),
                part((5, 6), ALL, Slab(-0.5, 0.5), 1.0),
                part((7, 8), ALL, Slab(-0.5, 0.5), 1.8),
                part((9, 9), ALL, Slab(-0.5, 0.5), 1.0),
                part((10, 15), ALL, Slab(-0.5, 0.5), 0.0),
            ],
            &[],
        ),
    ),
    (
        ts::SHELF,
        sculpt(
            &[
                part(ALL, (9, 11), Slab(-0.5, 2.6), 0.0), // The stone shelf juts out;
                part(ALL, (0, 2), Slab(-0.5, 1.6), 0.0),  // the skulls sit back in the niche.
                part(ALL, ALL, Slab(-0.5, 0.8), 0.0),
            ],
            &[],
        ),
    ),
    (ts::NAME_STONE, sculpt(&[part(ALL, ALL, Slab(-0.5, 1.4), 0.0)], &[])),
    (ts::SHOP_SIGN, SIGN),
    (ts::TAVERN_SIGN, SIGN),
];

/// The sculpt for a sprite, or `PLAIN` for one without.
pub fn of(sprite: usize) -> &'static Sculpt {
    SCULPTS.iter().find(|(s, _)| *s == sprite).map_or(&PLAIN, |(_, sculpt)| sculpt)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everyone who walks the game is modelled; a new monster or townsperson needs a row here.
    #[test]
    fn every_creature_and_person_has_a_sculpt() {
        let has = |sprite: usize| SCULPTS.iter().any(|(s, _)| *s == sprite);
        for m in &crate::content::monsters::MONSTERS {
            assert!(has(m.sprite), "{} has no sculpt", m.id);
        }
        for p in &crate::townsfolk::ALL {
            assert!(has(p.sprite), "{} has no sculpt", p.name);
        }
    }
}
