//! Small voxel models for the things that stand on the floor: candles, bones,
//! grave slabs, rubble and mushrooms, and the furnishings of creatures' haunts
//! (headstones, a goblin's chest and coin, rats' nests, slime, stalagmites,
//! boulders). Each model is cut into horizontal slices,
//! one 16x16 cell per layer, and drawn as a stack: every slice is laid down a
//! screen pixel higher than the last, darker for the sides and lit for the top,
//! so the props read as solid under the tilted camera. Figures stay flat sprites.
//!
//! The models are built from simple shapes here, without drawing anything, so
//! they can be tested; `Sheet` turns them into a texture once a window exists.

use macroquad::prelude::*;

/// A model's footprint in voxels: one tile, at the tileset's pixel density.
pub const SIDE: usize = 16;
/// The tallest a model may be, in voxels.
pub const MAX_HEIGHT: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Skull,
    Bone,
    /// A bone lying aslant.
    BoneSlant,
    Rubble,
    Candles,
    Mushrooms,
    /// A grave slab raised a little off the floor, a cross cut in its lid.
    Slab,
    /// An upright headstone, round-topped, a cross cut in its face.
    Headstone,
    /// A heap of bones with a skull on top.
    BonePile,
    /// An iron-bound chest with a gilt lock.
    Chest,
    /// A heap of coin, a few strays rolled away from it.
    Coins,
    /// A gilt cup standing, another tipped over in a spill of wine.
    Goblets,
    /// A grain sack gnawed open, its grain spilled.
    Sack,
    /// A ring of straw and rags.
    Nest,
    /// A clay urn with a broken lip, slime dribbling down it.
    Urn,
    /// Puddles of slime.
    Ooze,
    /// Stalagmites, one tall and two small.
    Stalagmite,
    /// A rough boulder and a smaller stone.
    Boulder,
}

impl Prop {
    pub const ALL: [Prop; 18] = [
        Prop::Skull,
        Prop::Bone,
        Prop::BoneSlant,
        Prop::Rubble,
        Prop::Candles,
        Prop::Mushrooms,
        Prop::Slab,
        Prop::Headstone,
        Prop::BonePile,
        Prop::Chest,
        Prop::Coins,
        Prop::Goblets,
        Prop::Sack,
        Prop::Nest,
        Prop::Urn,
        Prop::Ooze,
        Prop::Stalagmite,
        Prop::Boulder,
    ];

    pub fn model(self) -> Model {
        match self {
            Prop::Skull => skull(),
            Prop::Bone => bone(vec2(3.5, 9.0), vec2(12.5, 9.0)),
            Prop::BoneSlant => bone(vec2(4.0, 12.5), vec2(12.0, 4.5)),
            Prop::Rubble => rubble(),
            Prop::Candles => candles(),
            Prop::Mushrooms => mushrooms(),
            Prop::Slab => slab(),
            Prop::Headstone => headstone(),
            Prop::BonePile => bone_pile(),
            Prop::Chest => chest(),
            Prop::Coins => coins(),
            Prop::Goblets => goblets(),
            Prop::Sack => sack(),
            Prop::Nest => nest(),
            Prop::Urn => urn(),
            Prop::Ooze => ooze(),
            Prop::Stalagmite => stalagmites(),
            Prop::Boulder => boulder(),
        }
    }
}

/// A block of voxels `SIDE` across and deep and up to `MAX_HEIGHT` tall. x runs
/// east, y south (towards the camera) and z up.
pub struct Model {
    voxels: Vec<Option<Color>>,
    /// Where flames burn, in voxels, just above the wicks.
    pub flames: Vec<Vec3>,
}

impl Model {
    fn new() -> Self {
        Self { voxels: vec![None; SIDE * SIDE * MAX_HEIGHT], flames: Vec::new() }
    }

    fn index(x: usize, y: usize, z: usize) -> usize {
        (z * SIDE + y) * SIDE + x
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> Option<Color> {
        self.voxels[Self::index(x, y, z)]
    }

    /// How many layers hold anything.
    pub fn height(&self) -> usize {
        (0..MAX_HEIGHT).rev().find(|&z| self.layer_used(z)).map_or(0, |z| z + 1)
    }

    fn layer_used(&self, z: usize) -> bool {
        (0..SIDE * SIDE).any(|i| self.voxels[z * SIDE * SIDE + i].is_some())
    }

    /// Visits every voxel, by its centre.
    fn each(&mut self, mut f: impl FnMut(Vec3, &mut Option<Color>)) {
        for z in 0..MAX_HEIGHT {
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let c = vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                    f(c, &mut self.voxels[Self::index(x, y, z)]);
                }
            }
        }
    }

    /// Fills an ellipsoid centred on `c` with radii `r`, coloured by `paint`
    /// from the voxel's position.
    fn ellipsoid(&mut self, c: Vec3, r: Vec3, paint: impl Fn(Vec3) -> Color) {
        self.each(|p, v| {
            if ((p - c) / r).length_squared() <= 1.0 {
                *v = Some(paint(p));
            }
        });
    }

    /// Fills an upright cylinder from `z0` up to `z1` around `c`.
    fn cylinder(&mut self, c: Vec2, r: f32, z0: f32, z1: f32, paint: impl Fn(Vec3) -> Color) {
        self.each(|p, v| {
            if p.z >= z0 && p.z < z1 && (p.xy() - c).length() <= r {
                *v = Some(paint(p));
            }
        });
    }

    /// Fills the voxels whose centres lie between `lo` and `hi`.
    fn cuboid(&mut self, lo: Vec3, hi: Vec3, paint: impl Fn(Vec3) -> Color) {
        self.each(|p, v| {
            if p.cmpge(lo).all() && p.cmplt(hi).all() {
                *v = Some(paint(p));
            }
        });
    }

    /// Fills a rod of radius `r` from `a` to `b`, rounded at the ends.
    fn capsule(&mut self, a: Vec3, b: Vec3, r: f32, paint: impl Fn(Vec3) -> Color) {
        let ab = b - a;
        self.each(|p, v| {
            let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            if (p - (a + ab * t)).length() <= r {
                *v = Some(paint(p));
            }
        });
    }

    /// Where the model meets the floor, in voxels: the middle of its bottom layer.
    pub fn foot(&self) -> Vec2 {
        let mut sum = Vec2::ZERO;
        let mut n = 0.0;
        for y in 0..SIDE {
            for x in 0..SIDE {
                if self.get(x, y, 0).is_some() {
                    sum += vec2(x as f32 + 0.5, y as f32 + 0.5);
                    n += 1.0;
                }
            }
        }
        if n > 0.0 { sum / n } else { Vec2::splat(SIDE as f32 * 0.5) }
    }

    /// How far forward (south) the model's base reaches, in voxels: things
    /// standing further back than this are hidden behind it.
    pub fn front(&self) -> f32 {
        (0..SIDE).rev().find(|&y| (0..SIDE).any(|x| self.get(x, y, 0).is_some())).map_or(0.0, |y| y as f32 + 1.0)
    }

    /// Layer `z` as a cell of pixels, row by row from the north.
    pub fn slice(&self, z: usize) -> Vec<Option<Color>> {
        (0..SIDE * SIDE).map(|i| self.get(i % SIDE, i / SIDE, z)).collect()
    }

    /// The model seen from the front, ground at the bottom row: the shape its
    /// shadow takes.
    pub fn silhouette(&self) -> Vec<bool> {
        (0..SIDE * SIDE)
            .map(|i| {
                let (x, z) = (i % SIDE, SIDE - 1 - i / SIDE);
                (0..SIDE).any(|y| self.get(x, y, z).is_some())
            })
            .collect()
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

/// A steady pseudo-random number in 0..1 for the voxel at `p`.
fn noise(p: Vec3) -> f32 {
    let mut h = (p.x as u32).wrapping_mul(0x9E37_79B1)
        ^ (p.y as u32).wrapping_mul(0x85EB_CA77)
        ^ (p.z as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h % 1000) as f32 / 1000.0
}

/// A little per-voxel grain so faces aren't flat colour.
fn grain(c: Color, p: Vec3, amount: f32) -> Color {
    let k = 1.0 + (noise(p) - 0.5) * amount;
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), 1.0)
}

/// Darker towards the floor, where less light reaches.
fn settle(c: Color, z: f32, over: f32) -> Color {
    let k = 0.72 + 0.28 * (z / over).min(1.0);
    Color::new(c.r * k, c.g * k, c.b * k, 1.0)
}

const BONE: (u8, u8, u8) = (220, 210, 182);
const SOCKET: (u8, u8, u8) = (40, 32, 34);

fn bone_paint(p: Vec3) -> Color {
    grain(settle(rgb(BONE.0, BONE.1, BONE.2), p.z, 4.0), p, 0.1)
}

/// A skull lying on the floor, face up: the old flat sprite raised into a
/// dome, its sockets left low.
fn skull() -> Model {
    #[rustfmt::skip]
    const FACE: [&str; 16] = [
        "................",
        "................",
        "................",
        "................",
        "................",
        "......eeee......",
        "....eeeeeeee....",
        "...eeeeeeeeeB...",
        "...ekkeeekkeB...",
        "...ekkeeekkeB...",
        "...eeeekkeeeB...",
        "....BeeeeeeB....",
        ".....eBeBeB.....",
        "......eeee......",
        "................",
        "................",
    ];
    let mut m = Model::new();
    let dark = rgb(SOCKET.0, SOCKET.1, SOCKET.2);
    let shade = rgb(170, 158, 128);
    for (y, row) in FACE.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let colour = match ch {
                'e' => None,
                'B' => Some(shade),
                'k' => Some(dark),
                _ => continue,
            };
            // Highest in the middle of the cranium, lower towards the jaw.
            let c = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let dome = 1.0 - ((c - vec2(8.0, 8.5)) / vec2(5.0, 5.5)).length_squared();
            let rise = 1 + (dome * 3.5).round().max(0.0) as usize;
            let top = if ch == 'k' { rise.saturating_sub(1).max(1) } else { rise };
            for z in 0..top {
                let p = vec3(c.x, c.y, z as f32 + 0.5);
                let own = colour.filter(|_| z + 1 == top || ch == 'k');
                let bone = grain(rgb(BONE.0, BONE.1, BONE.2), p, 0.08);
                m.voxels[Model::index(x, y, z)] = Some(own.unwrap_or(bone));
            }
        }
    }
    m
}

/// A long bone from `a` to `b`, knobbed at both ends.
fn bone(a: Vec2, b: Vec2) -> Model {
    let mut m = Model::new();
    let along = (b - a).normalize();
    let across = vec2(-along.y, along.x);
    m.capsule(a.extend(0.9), b.extend(0.9), 1.0, bone_paint);
    for end in [a, b] {
        for side in [-1.0, 1.0] {
            let c = end - along * 0.4 + across * side * 0.95;
            m.ellipsoid(c.extend(1.0), vec3(1.25, 1.25, 1.25), bone_paint);
        }
    }
    m
}

/// Blocks of masonry fallen from the vault, one tipped against another.
fn rubble() -> Model {
    let mut m = Model::new();
    let greys = [rgb(164, 164, 174), rgb(140, 140, 154), rgb(120, 120, 134)];
    for (k, (lo, hi)) in [
        ((7.0, 7.0, 0.0), (13.0, 12.0, 2.0)),
        ((9.0, 8.0, 2.0), (12.0, 11.0, 3.0)),
        ((2.0, 5.0, 0.0), (6.0, 9.0, 2.0)),
        ((2.0, 11.0, 0.0), (6.0, 14.0, 1.0)),
        ((10.0, 3.0, 0.0), (12.0, 5.0, 1.0)),
        ((7.0, 13.0, 0.0), (9.0, 15.0, 1.0)),
    ]
    .into_iter()
    .enumerate()
    {
        let base = greys[k % greys.len()];
        m.cuboid(Vec3::from(lo), Vec3::from(hi), |p| grain(base, p, 0.16));
    }
    m
}

/// Three candles burnt down to different heights, in a pool of wax.
fn candles() -> Model {
    let mut m = Model::new();
    let pool = rgb(184, 174, 150);
    m.ellipsoid(vec3(8.5, 11.0, 0.0), vec3(4.6, 3.0, 0.9), |p| grain(pool, p, 0.12));
    let wax = rgb(238, 232, 214);
    let melt = rgb(244, 222, 160);
    let wick = rgb(SOCKET.0, SOCKET.1, SOCKET.2);
    for (c, h) in [(vec2(6.5, 9.5), 10.0), (vec2(11.5, 10.5), 7.0), (vec2(8.5, 12.5), 4.0)] {
        m.cylinder(c, 1.2, 0.0, h, |p| {
            let top = p.z > h - 1.0;
            grain(settle(if top { melt } else { wax }, p.z, 6.0), p, 0.06)
        });
        // A drip of wax down the front of the taller ones.
        if h > 5.0 {
            m.cuboid(vec3(c.x - 0.5, c.y + 1.5, h - 4.0), vec3(c.x + 0.5, c.y + 2.5, h - 1.0), |_| wax);
        }
        m.cuboid(vec3(c.x - 0.5, c.y - 0.5, h), vec3(c.x + 0.5, c.y + 0.5, h + 1.0), |_| wick);
        m.flames.push(vec3(c.x, c.y, h + 1.0));
    }
    m
}

/// Pale cave mushrooms: a tall one and two small ones.
fn mushrooms() -> Model {
    let mut m = Model::new();
    let stem = rgb(214, 204, 176);
    let cap = rgb(186, 176, 200);
    let crown = rgb(216, 208, 226);
    let gills = rgb(110, 100, 122);
    for (c, stalk, r) in [(vec2(10.0, 8.5), 6.0, 3.0_f32), (vec2(4.5, 11.0), 3.5, 2.2), (vec2(8.5, 13.0), 2.0, 1.5)] {
        m.cylinder(c, 0.9, 0.0, stalk, |p| grain(settle(stem, p.z, 4.0), p, 0.08));
        // A low dome, paler towards the crown, dark gills underneath.
        let tall = (r * 0.55).max(1.0);
        m.each(|p, v| {
            let d = ((p.xy() - c) / r).length_squared() + ((p.z - stalk) / tall).powi(2);
            if p.z >= stalk - 0.5 && d <= 1.0 {
                let colour = if p.z < stalk {
                    gills
                } else if d < 0.5 && p.z > stalk + 0.5 {
                    crown
                } else {
                    cap
                };
                *v = Some(grain(colour, p, 0.08));
            }
        });
    }
    m
}

/// A grave slab on a low plinth, a cross and a line of letters cut in its lid.
fn slab() -> Model {
    let mut m = Model::new();
    let stone = rgb(150, 152, 162);
    let pale = rgb(186, 186, 192);
    let cut = rgb(84, 84, 96);
    m.cuboid(vec3(2.0, 2.0, 0.0), vec3(14.0, 15.0, 1.0), |p| grain(settle(stone, p.z, 3.0), p, 0.1));
    m.cuboid(vec3(3.0, 3.0, 1.0), vec3(13.0, 14.0, 3.0), |p| {
        // Weathered paler on the lid's far and left edges, where the light falls.
        let edge = p.z > 2.0 && (p.y < 4.0 || p.x < 4.0);
        grain(settle(if edge { pale } else { stone }, p.z, 3.0), p, 0.1)
    });
    // The cross, then a row of letters below it, cut one voxel deep.
    let cross = |p: Vec3| {
        let (x, y) = (p.x as i32, p.y as i32);
        ((7..9).contains(&x) && (4..10).contains(&y)) || ((5..11).contains(&x) && (5..7).contains(&y))
    };
    let letters = |p: Vec3| {
        let (x, y) = (p.x as i32, p.y as i32);
        (y == 11 || y == 12) && (4..12).contains(&x) && (x * 3 + y) % 4 != 0
    };
    m.each(|p, v| {
        if p.z > 2.0 && (cross(p) || letters(p)) {
            *v = None;
        } else if p.z > 1.0 && p.z < 2.0 && (cross(p) || letters(p)) {
            *v = Some(cut);
        }
    });
    m
}

const STONE: (u8, u8, u8) = (150, 152, 162);
const GOLD: (u8, u8, u8) = (226, 184, 76);
const SLIME: (u8, u8, u8) = (100, 200, 90);

fn gold_paint(p: Vec3) -> Color {
    grain(settle(rgb(GOLD.0, GOLD.1, GOLD.2), p.z, 3.0), p, 0.22)
}

/// An upright headstone on a low footing, its rounded top worn, a cross cut
/// into the face it turns to the camera.
fn headstone() -> Model {
    let mut m = Model::new();
    let stone = rgb(STONE.0, STONE.1, STONE.2);
    let lichen = rgb(128, 140, 112);
    let cut = rgb(84, 84, 96);
    m.cuboid(vec3(3.0, 9.0, 0.0), vec3(13.0, 15.0, 1.0), |p| grain(settle(stone, p.z, 3.0), p, 0.12));
    let (top, shoulder) = (11.0, 8.0);
    m.each(|p, v| {
        let rounded = ((p.x - 8.0) / 4.0).powi(2) + ((p.z - shoulder).max(0.0) / (top - shoulder)).powi(2) <= 1.0;
        if p.y > 10.0 && p.y < 13.0 && p.z >= 1.0 && p.z < top && p.x > 4.0 && p.x < 12.0 && rounded {
            let low = p.z < 3.0 && noise(p) < 0.5;
            *v = Some(grain(settle(if low { lichen } else { stone }, p.z, 6.0), p, 0.12));
        }
    });
    // The cross, on the front face.
    for z in 3..9 {
        m.voxels[Model::index(7, 12, z)] = Some(cut);
        m.voxels[Model::index(8, 12, z)] = Some(cut);
    }
    for x in 6..10 {
        m.voxels[Model::index(x, 12, 6)] = Some(cut);
    }
    m
}

/// A small skull, face to the camera, centred on `c`.
fn little_skull(m: &mut Model, c: Vec3) {
    let r = vec3(2.4, 2.2, 2.0);
    m.ellipsoid(c, r, bone_paint);
    let dark = rgb(SOCKET.0, SOCKET.1, SOCKET.2);
    // Sockets and nose on the frontmost voxel of their columns.
    let (cx, cz) = (c.x.floor() as usize, c.z.floor() as usize);
    for (x, z) in [(cx - 1, cz), (cx + 1, cz), (cx, cz - 1)] {
        if let Some(y) = (0..SIDE).rev().find(|&y| m.get(x, y, z).is_some()) {
            m.voxels[Model::index(x, y, z)] = Some(dark);
        }
    }
}

/// Bones heaped up, a skull on top.
fn bone_pile() -> Model {
    let mut m = Model::new();
    for (a, b) in [
        (vec3(3.0, 8.0, 0.9), vec3(13.0, 12.0, 0.9)),
        (vec3(4.0, 13.0, 0.9), vec3(12.0, 6.5, 0.9)),
        (vec3(5.0, 10.0, 2.4), vec3(12.0, 10.5, 2.0)),
        (vec3(6.0, 7.0, 2.0), vec3(9.5, 13.0, 2.8)),
    ] {
        m.capsule(a, b, 0.95, bone_paint);
        for end in [a, b] {
            m.ellipsoid(end, Vec3::splat(1.3), bone_paint);
        }
    }
    little_skull(&mut m, vec3(8.5, 10.5, 5.0));
    m
}

/// A wooden chest bound with iron, a gilt lock on its front.
fn chest() -> Model {
    let mut m = Model::new();
    let wood = rgb(128, 82, 46);
    let dark = rgb(92, 58, 34);
    let iron = rgb(74, 74, 84);
    let paint = |p: Vec3| {
        let band = (5.0..6.0).contains(&p.x) || (10.0..11.0).contains(&p.x);
        let seam = p.z > 4.0 && p.z < 5.0;
        let plank = if (p.z as i32) % 2 == 0 { wood } else { dark };
        grain(if band || seam { iron } else { plank }, p, 0.12)
    };
    m.cuboid(vec3(3.0, 6.0, 0.0), vec3(13.0, 13.0, 6.0), paint);
    m.cuboid(vec3(3.0, 7.0, 6.0), vec3(13.0, 12.0, 7.0), paint);
    for z in 2..5 {
        for x in 7..9 {
            m.voxels[Model::index(x, 12, z)] = Some(rgb(GOLD.0, GOLD.1, GOLD.2));
        }
    }
    m.voxels[Model::index(7, 12, 3)] = Some(rgb(SOCKET.0, SOCKET.1, SOCKET.2));
    m
}

/// A heap of coin, and a few strays.
fn coins() -> Model {
    let mut m = Model::new();
    m.ellipsoid(vec3(8.0, 10.0, 0.0), vec3(4.5, 3.5, 2.8), gold_paint);
    for (x, y) in [(2.5, 13.5), (12.5, 14.0), (13.0, 6.5), (4.0, 6.0)] {
        m.cylinder(vec2(x, y), 1.0, 0.0, 1.0, gold_paint);
    }
    m
}

/// A gilt cup on its foot, a red stone set in it, and another fallen in a
/// spill of wine.
fn goblets() -> Model {
    let mut m = Model::new();
    let wine = rgb(110, 26, 40);
    m.ellipsoid(vec3(11.5, 13.0, 0.0), vec3(3.2, 1.8, 0.6), |p| grain(wine, p, 0.1));
    let c = vec2(6.5, 10.5);
    m.cylinder(c, 2.0, 0.0, 1.0, gold_paint);
    m.cylinder(c, 0.7, 1.0, 4.0, gold_paint);
    m.cylinder(c, 2.1, 4.0, 8.0, gold_paint);
    m.cylinder(c, 1.2, 6.0, 8.0, |_| rgb(70, 52, 24));
    m.voxels[Model::index(6, 12, 5)] = Some(rgb(200, 30, 40));
    // The fallen one, its mouth to the spill.
    m.capsule(vec3(13.0, 9.0, 1.2), vec3(10.0, 12.0, 1.4), 1.3, gold_paint);
    m.ellipsoid(vec3(13.6, 8.4, 1.4), vec3(0.8, 1.8, 1.8), gold_paint);
    m
}

/// A burlap sack slumped against the wall, gnawed open, grain spilling out.
fn sack() -> Model {
    let mut m = Model::new();
    let burlap = rgb(176, 150, 104);
    let grain_c = rgb(224, 204, 142);
    let c = vec2(7.0, 10.5);
    m.ellipsoid(c.extend(3.2), vec3(3.6, 3.0, 3.4), |p| grain(settle(burlap, p.z, 5.0), p, 0.18));
    m.cylinder(c, 1.0, 6.0, 8.0, |p| grain(burlap, p, 0.18));
    m.cylinder(c, 1.4, 6.0, 7.0, |_| rgb(96, 78, 52));
    m.each(|p, v| {
        let spill = ((p.xy() - vec2(11.0, 12.0)) / vec2(3.5, 2.5)).length_squared();
        if p.z < 1.0 && v.is_none() && spill < 1.0 && noise(p) < 0.8 - spill * 0.5 {
            *v = Some(grain(grain_c, p, 0.2));
        }
    });
    m
}

/// A rats' nest: a ring of straw around a hollow lined with rags.
fn nest() -> Model {
    let mut m = Model::new();
    let straw = [rgb(196, 166, 96), rgb(156, 124, 64)];
    let rags = rgb(104, 92, 96);
    let c = vec2(8.0, 10.0);
    m.cylinder(c, 3.0, 0.0, 1.0, |p| grain(rags, p, 0.2));
    m.each(|p, v| {
        let ring = (p.xy() - c) / vec2(1.0, 0.85);
        let tube = vec2(ring.length() - 3.8, p.z - 1.0);
        if tube.length() <= 1.5 + noise(p) * 0.5 {
            *v = Some(grain(straw[(noise(p + 7.0) * 2.0) as usize % 2], p, 0.2));
        }
    });
    for (a, b) in [(vec3(2.0, 12.0, 1.0), vec3(5.0, 11.0, 2.0)), (vec3(12.0, 7.5, 1.5), vec3(14.5, 6.5, 0.6))] {
        m.capsule(a, b, 0.5, |p| grain(straw[0], p, 0.2));
    }
    m
}

/// How wide the urn is at height `z`.
fn urn_radius(z: f32) -> f32 {
    match z {
        z if z < 1.0 => 2.0,
        z if z < 8.0 => 1.6 + 2.0 * (1.0 - ((z - 4.0) / 4.0).powi(2)),
        _ => 2.2,
    }
}

/// A clay burial urn with a broken lip, slime dribbling down its front into a
/// puddle at its foot.
fn urn() -> Model {
    let mut m = Model::new();
    let clay = rgb(170, 98, 64);
    let band = rgb(118, 66, 44);
    let slime = rgb(SLIME.0, SLIME.1, SLIME.2);
    m.ellipsoid(vec3(8.5, 13.5, 0.0), vec3(2.6, 1.6, 0.8), |p| grain(slime, p, 0.15));
    let c = vec2(8.0, 10.5);
    m.each(|p, v| {
        let r = (p.xy() - c).length();
        let broken = p.z > 7.0 && p.x > 9.0;
        if p.z < 10.0 && r <= urn_radius(p.z) && !broken {
            let hollow = p.z > 7.0 && r <= urn_radius(p.z) - 1.0;
            let colour = if hollow {
                rgb(40, 52, 32)
            } else if (p.z as i32) == 5 {
                band
            } else {
                clay
            };
            *v = Some(grain(settle(colour, p.z, 6.0), p, 0.1));
        }
    });
    // The dribble, on the frontmost voxels below the lip.
    for z in 2..9 {
        let x = 7 + (z % 2);
        if let Some(y) = (0..SIDE).rev().find(|&y| m.get(x, y, z).is_some()) {
            m.voxels[Model::index(x, y, z)] = Some(slime);
        }
    }
    m
}

/// Puddles of slime, glossy on top, with a bubble or two.
fn ooze() -> Model {
    let mut m = Model::new();
    let deep = rgb(60, 140, 62);
    let slime = rgb(SLIME.0, SLIME.1, SLIME.2);
    let gloss = rgb(206, 255, 196);
    let paint = |p: Vec3| grain(if p.z < 1.0 { deep } else { slime }, p, 0.12);
    m.ellipsoid(vec3(7.0, 9.0, 0.0), vec3(4.2, 3.2, 1.8), paint);
    m.ellipsoid(vec3(11.5, 12.5, 0.0), vec3(2.6, 2.0, 1.2), paint);
    m.ellipsoid(vec3(3.5, 13.5, 0.0), vec3(1.6, 1.2, 0.8), paint);
    m.ellipsoid(vec3(9.0, 8.0, 2.0), Vec3::splat(0.8), |_| slime);
    for (x, y, z) in [(6, 8, 1), (5, 9, 1), (11, 12, 0)] {
        m.voxels[Model::index(x, y, z)] = Some(gloss);
    }
    m
}

/// Stalagmites of wet rock, paler towards their tips.
fn stalagmites() -> Model {
    let mut m = Model::new();
    let rock = rgb(132, 124, 114);
    let tip = rgb(186, 178, 164);
    for (c, base, tall) in [(vec2(8.5, 11.5), 3.8, 11.0), (vec2(3.8, 8.0), 2.6, 6.0), (vec2(12.5, 7.5), 2.0, 4.0)] {
        m.each(|p, v| {
            let r = base * (1.0 - p.z / tall);
            if p.z < tall && (p.xy() - c).length() <= r.max(0.5) {
                let colour = if p.z > tall * 0.6 { tip } else { rock };
                *v = Some(grain(settle(colour, p.z, tall), p, 0.14));
            }
        });
    }
    m
}

/// A rough boulder of dark rock and a smaller stone beside it.
fn boulder() -> Model {
    let mut m = Model::new();
    let rock = rgb(120, 112, 96);
    let paint = |p: Vec3| grain(settle(rock, p.z, 7.0), p, 0.2);
    for (c, r) in [(vec3(7.5, 9.5, 3.3), vec3(5.2, 4.4, 4.0)), (vec3(12.8, 13.2, 0.6), vec3(1.8, 1.6, 1.6))] {
        m.each(|p, v| {
            if ((p - c) / r).length_squared() <= 0.85 + noise(p * 0.5) * 0.3 {
                *v = Some(paint(p));
            }
        });
    }
    m
}

/// All the models as a texture: one row per prop, one cell per layer and a
/// last cell holding the silhouette.
pub struct Sheet {
    pub texture: Texture2D,
    heights: [usize; Prop::ALL.len()],
    feet: [Vec2; Prop::ALL.len()],
    fronts: [f32; Prop::ALL.len()],
    flames: Vec<Vec<Vec3>>,
}

/// One screen pixel per step up the side of a layer, so the sides are solid;
/// but never more than this, so a close zoom stays cheap.
const MAX_STEPS: usize = 6;

/// How the sides of a prop are shaded against its top.
const SIDE_SHADE: f32 = 0.6;

impl Sheet {
    pub fn new() -> Self {
        let cols = MAX_HEIGHT + 1;
        let mut img = Image::gen_image_color((cols * SIDE) as u16, (Prop::ALL.len() * SIDE) as u16, BLANK);
        let mut heights = [0; Prop::ALL.len()];
        let mut feet = [Vec2::ZERO; Prop::ALL.len()];
        let mut fronts = [0.0; Prop::ALL.len()];
        let mut flames = Vec::new();
        for (row, prop) in Prop::ALL.iter().enumerate() {
            let m = prop.model();
            heights[row] = m.height();
            feet[row] = m.foot();
            fronts[row] = m.front();
            for z in 0..m.height() {
                for (i, c) in m.slice(z).into_iter().enumerate() {
                    if let Some(c) = c {
                        img.set_pixel((z * SIDE + i % SIDE) as u32, (row * SIDE + i / SIDE) as u32, c);
                    }
                }
            }
            for (i, on) in m.silhouette().into_iter().enumerate() {
                if on {
                    img.set_pixel((MAX_HEIGHT * SIDE + i % SIDE) as u32, (row * SIDE + i / SIDE) as u32, WHITE);
                }
            }
            flames.push(m.flames);
        }
        let texture = Texture2D::from_image(&img);
        texture.set_filter(FilterMode::Nearest);
        Self { texture, heights, feet, fronts, flames }
    }

    fn row(prop: Prop) -> usize {
        Prop::ALL.iter().position(|&p| p == prop).expect("every prop has a row")
    }

    fn cell(prop: Prop, col: usize) -> Rect {
        Rect::new((col * SIDE) as f32, (Self::row(prop) * SIDE) as f32, SIDE as f32, SIDE as f32)
    }

    /// The prop's shadow shape on the sheet.
    pub fn silhouette(&self, prop: Prop) -> Rect {
        Self::cell(prop, MAX_HEIGHT)
    }

    /// Where the prop meets the floor, as a fraction of a tile from its corner.
    pub fn foot(&self, prop: Prop, flip: bool) -> Vec2 {
        let f = self.feet[Self::row(prop)] / SIDE as f32;
        if flip { vec2(1.0 - f.x, f.y) } else { f }
    }

    /// How far down its tile the prop's base reaches, as a fraction of a tile.
    pub fn front(&self, prop: Prop) -> f32 {
        self.fronts[Self::row(prop)] / SIDE as f32
    }

    pub fn height(&self, prop: Prop) -> usize {
        self.heights[Self::row(prop)]
    }

    /// Where the prop's flames burn, as offsets in screen pixels from the tile's
    /// corner, given the size of a voxel and how the prop leans.
    pub fn flames(&self, prop: Prop, px: f32, lean: Vec2, flip: bool) -> Vec<Vec2> {
        self.flames[Self::row(prop)]
            .iter()
            .map(|f| {
                let x = if flip { SIDE as f32 - f.x } else { f.x };
                let up = f.z * px;
                vec2(x * px, f.y * px - up) + lean * up
            })
            .collect()
    }

    /// Draws a prop standing on the tile whose top-left corner is at `at`
    /// (screen pixels). `px` is a voxel's size on screen. `lean` is how far the
    /// prop's top shifts sideways per pixel of height, so props away from the
    /// middle of the screen show a side, as if seen in perspective.
    pub fn draw(&self, prop: Prop, at: Vec2, px: f32, lean: Vec2, tint: Color, flip: bool) {
        let row = Self::row(prop);
        let side = Color::new(tint.r * SIDE_SHADE, tint.g * SIDE_SHADE, tint.b * SIDE_SHADE, tint.a);
        let steps = (px.round() as usize).clamp(1, MAX_STEPS);
        let size = vec2(SIDE as f32, SIDE as f32) * px;
        for z in 0..self.heights[row] {
            let source = Some(Self::cell(prop, z));
            // The layer's sides, a step at a time, then its lit top.
            for k in 0..=steps {
                let up = (z as f32 + k as f32 / steps as f32) * px;
                let p = (at + lean * up - vec2(0.0, up)).round();
                let color = if k == steps { tint } else { side };
                draw_texture_ex(
                    &self.texture,
                    p.x,
                    p.y,
                    color,
                    DrawTextureParams { dest_size: Some(size), source, flip_x: flip, ..Default::default() },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every prop is there, stands on the floor, fits in its cell and casts a
    /// shadow; and nothing rises further up the screen than its tile's top edge,
    /// so props never poke into the row behind before they lean.
    #[test]
    fn props_stand_on_the_floor_within_their_tile() {
        for prop in Prop::ALL {
            let m = prop.model();
            let h = m.height();
            assert!(h > 0 && h < MAX_HEIGHT, "{prop:?} is {h} voxels tall");
            assert!(m.layer_used(0), "{prop:?} floats");
            assert!(m.silhouette().iter().any(|&s| s), "{prop:?} casts no shadow");
            for z in 0..h {
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        if m.get(x, y, z).is_some() {
                            assert!(y + 1 >= z, "{prop:?} pokes above its tile at {x},{y},{z}");
                        }
                    }
                }
            }
        }
    }

    /// Each candle's flame sits right on top of its wick.
    #[test]
    fn flames_burn_on_the_wicks() {
        let m = Prop::Candles.model();
        assert_eq!(m.flames.len(), 3);
        for f in &m.flames {
            let wick = m.get(f.x as usize, f.y as usize, f.z as usize - 1);
            assert!(wick.is_some(), "no wick under the flame at {f}");
            assert!(m.get(f.x as usize, f.y as usize, f.z as usize).is_none(), "flame at {f} is inside wax");
        }
    }

    /// The skull looks up at the camera: dark sockets show on its top or
    /// front, and it is solid inside.
    #[test]
    fn the_skull_has_hollow_eyes() {
        let m = Prop::Skull.model();
        let dark = rgb(SOCKET.0, SOCKET.1, SOCKET.2);
        let open = |x: usize, y: usize, z: usize| {
            y + 1 >= SIDE || z + 1 >= MAX_HEIGHT || m.get(x, y, z + 1).is_none() || m.get(x, y + 1, z).is_none()
        };
        let mut shown = 0;
        for z in 0..MAX_HEIGHT {
            for y in 0..SIDE {
                for x in 0..SIDE {
                    if m.get(x, y, z) == Some(dark) && open(x, y, z) {
                        shown += 1;
                    }
                }
            }
        }
        assert!(shown >= 6, "only {shown} dark voxels show on the face");
        assert!(m.get(8, 8, 2).is_some(), "the cranium is hollow");
    }
}
