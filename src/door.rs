//! What a door is built from: a stone frame set in the wall and a plank leaf on
//! hinges, as solid blocks that `render` draws and lights with the walls. Shut,
//! the leaf fills the frame; open, it is swung back inside its own tile.

use crate::masonry::{self, Facing, Panel};
use macroquad::prelude::*;

/// One texel of the panels, in tiles.
const TEXEL: f32 = 1.0 / 16.0;
/// How wide a post is, along the wall.
const POST: f32 = 2.0 * TEXEL;
/// How thick the frame is, through the wall: as thick as a wall with rooms on both sides.
const DEPTH: f32 = 0.2;
const LEAF_THICK: f32 = 2.0 * TEXEL;
const LEAF_WIDTH: f32 = 1.0 - POST * 2.0;
const LEAF_HEIGHT: f32 = masonry::DOOR_LEAF_TALL as f32 * TEXEL;
/// The top of the frame.
pub const HEIGHT: f32 = 1.0;
/// How far an open leaf is swung back: short of square, so its face can be seen.
const SWING: f32 = 1.2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin {
    Stone,
    /// Planks and iron on the two broad faces, bare wood on the edges.
    Leaf,
}

/// An upright block standing on a four-sided plan.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    /// Its corners in tiles, from the tile's own: back left, back right, front right, front left.
    pub plan: [Vec2; 4],
    pub bottom: f32,
    pub top: f32,
    pub skin: Skin,
}

/// One face of a block: its corners (top left, top right, bottom right, bottom
/// left, as seen from outside), each with its height, and where they fall on `panel`.
pub struct Face {
    pub panel: Panel,
    pub facing: Facing,
    pub corners: [(Vec2, f32, Vec2); 4],
}

/// The blocks of a door, in the order to draw them. `across` is a door in a wall
/// running east to west, passed through going north or south.
pub fn blocks(across: bool, open: bool) -> Vec<Block> {
    let slab = |lo: Vec2, hi: Vec2, bottom: f32, top: f32| Block {
        plan: [lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y)],
        bottom,
        top,
        skin: Skin::Stone,
    };
    if across {
        // Flush with the front of the wall, the leaf swinging back out of the way.
        let (y0, y1) = (1.0 - DEPTH, 1.0);
        let swing = if open { -SWING } else { 0.0 };
        vec![
            leaf(vec2(POST, (y0 + y1) * 0.5), Vec2::from_angle(swing)),
            slab(vec2(0.0, y0), vec2(POST, y1), 0.0, LEAF_HEIGHT),
            slab(vec2(1.0 - POST, y0), vec2(1.0, y1), 0.0, LEAF_HEIGHT),
            slab(vec2(0.0, y0), vec2(1.0, y1), LEAF_HEIGHT, HEIGHT),
        ]
    } else {
        // Near the west side, so that the open leaf lies along the far wall within the tile. No lintel:
        // seen from above it would hide a shut leaf and pass for more wall.
        let (x0, x1) = (0.1, 0.1 + DEPTH);
        let swing = std::f32::consts::FRAC_PI_2 - if open { SWING } else { 0.0 };
        vec![
            slab(vec2(x0, 0.0), vec2(x1, POST), 0.0, HEIGHT),
            leaf(vec2((x0 + x1) * 0.5, POST), Vec2::from_angle(swing)),
            slab(vec2(x0, 1.0 - POST), vec2(x1, 1.0), 0.0, HEIGHT),
        ]
    }
}

/// The leaf, hung at `hinge` and reaching along `way`.
fn leaf(hinge: Vec2, way: Vec2) -> Block {
    let half = way.perp() * LEAF_THICK * 0.5;
    let latch = hinge + way * LEAF_WIDTH;
    Block {
        plan: [hinge - half, latch - half, latch + half, hinge + half],
        bottom: 0.0,
        top: LEAF_HEIGHT,
        skin: Skin::Leaf,
    }
}

impl Block {
    /// Its four sides, then its top. The caller leaves out those turned away.
    pub fn faces(&self) -> impl Iterator<Item = Face> + '_ {
        (0..4).map(|k| self.side(k)).chain(std::iter::once(self.lid()))
    }

    fn side(&self, k: usize) -> Face {
        let (a, b) = (self.plan[(k + 1) % 4], self.plan[k]);
        let out = (b - a).perp();
        let facing = match (out.x.abs() > out.y.abs(), out.x > 0.0, out.y > 0.0) {
            (true, true, _) => Facing::East,
            (true, false, _) => Facing::West,
            (false, _, true) => Facing::South,
            (false, _, false) => Facing::North,
        };
        let wide = a.distance(b) / TEXEL;
        let (panel, u0, u1) = match self.skin {
            Skin::Stone => (masonry::JAMB, 0.0, wide),
            // The ring is at the latch on both faces.
            Skin::Leaf if k == 2 => (masonry::DOOR_LEAF, 0.0, wide),
            Skin::Leaf if k == 0 => (masonry::DOOR_LEAF, wide, 0.0),
            Skin::Leaf => (masonry::DOOR_EDGE, 0.0, wide),
        };
        let row = |h: f32| panel.h() as f32 - h / TEXEL;
        let (t0, t1) = (row(self.top), row(self.bottom));
        Face {
            panel,
            facing,
            corners: [
                (a, self.top, vec2(u0, t0)),
                (b, self.top, vec2(u1, t0)),
                (b, self.bottom, vec2(u1, t1)),
                (a, self.bottom, vec2(u0, t1)),
            ],
        }
    }

    fn lid(&self) -> Face {
        let [a, b, c, d] = self.plan;
        let (long, deep) = (a.distance(b) / TEXEL, b.distance(c) / TEXEL);
        let panel = match self.skin {
            Skin::Stone => masonry::JAMB,
            Skin::Leaf => masonry::DOOR_EDGE,
        };
        Face {
            panel,
            facing: Facing::Up,
            corners: [
                (a, self.top, vec2(0.0, 0.0)),
                (b, self.top, vec2(long, 0.0)),
                (c, self.top, vec2(long, deep)),
                (d, self.top, vec2(0.0, deep)),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANGINGS: [(bool, bool); 4] = [(true, false), (true, true), (false, false), (false, true)];

    /// Nothing sticks out where someone could walk through it, and every face is cut from its panel.
    #[test]
    fn doors_stay_in_their_tile_and_on_their_panels() {
        for (across, open) in HANGINGS {
            for face in blocks(across, open).iter().flat_map(|b| b.faces().collect::<Vec<_>>()) {
                for (at, h, texel) in face.corners {
                    let inside = |v: f32| (-1e-4..=1.0 + 1e-4).contains(&v);
                    assert!(inside(at.x) && inside(at.y) && (0.0..=HEIGHT).contains(&h), "{at} {h}");
                    let (w, tall) = (face.panel.w() as f32, face.panel.h() as f32);
                    assert!(
                        (-1e-3..=w + 1e-3).contains(&texel.x) && (-1e-3..=tall + 1e-3).contains(&texel.y),
                        "{texel}"
                    );
                }
            }
        }
    }

    /// Shut, the leaf bars the way from post to post; open, the middle of the way is clear at the far side.
    #[test]
    fn a_leaf_fills_its_frame_only_when_shut() {
        for (across, open) in HANGINGS {
            let blocks = blocks(across, open);
            let leaf = blocks.iter().find(|b| b.skin == Skin::Leaf).expect("a door has a leaf");
            let along = |p: Vec2| if across { p.x } else { p.y };
            let reach = leaf.plan.iter().map(|&p| along(p)).fold(0.0, f32::max);
            if open {
                assert!(reach < 0.5, "across {across}: an open leaf reaches {reach}");
            } else {
                assert!((reach - (1.0 - POST)).abs() < 1e-4, "across {across}: a shut leaf reaches {reach}");
            }
        }
    }
}
