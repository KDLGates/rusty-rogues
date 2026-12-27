//! Small voxel models for the things that stand on the floor: candles, bones,
//! grave slabs, rubble and mushrooms, the furnishings of creatures' haunts (headstones, a
//! goblin's chest and coin, rats' nests, slime, stalagmites, boulders) and the town's
//! furniture. Each model is cut into horizontal slices,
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
    /// The rope ladder up to the level above, hanging down out of the dark.
    Ladder,
    /// The rope to town, hanging down a shaft and coiled on the floor.
    Rope,
    // The town's furniture.
    Table,
    Stool,
    Bed,
    Barrel,
    Crate,
    /// A stone hearth with a log fire burning in it.
    Hearth,
    /// A length of bar or shop counter, so a row of them joins up.
    Counter,
    /// Shelves of bottles and jars.
    Rack,
    /// A bench in the abbey.
    Pew,
    Altar,
    // Hollowmere's restorations (see `restore.rs`).
    /// An iron lantern on a post by the north road, cold.
    LanternCold,
    /// The same lantern, burning.
    LanternLit,
    /// The old well's winch, its frame snapped and the rope frayed through.
    WinchBroken,
    /// The winch mended: a frame, a crank and a bucket on a rope.
    WinchMended,
    /// New timber steps, three of them, rising towards the back of the tile.
    Steps,
    /// An upright headstone, round-topped, a cross cut in its face.
    Headstone,
    /// A heap of bones with a skull on top.
    BonePile,
    /// An iron-bound chest with a gilt lock.
    Chest,
    /// The same chest with its lid thrown back, nothing left inside.
    ChestOpen,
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
    /// A cold iron brazier: a bowl on three legs, heaped with ash.
    Brazier,
    /// The same brazier lit, its coals aglow and flames above.
    BrazierLit,
    /// One of the dead in a winding sheet on his slab, a candle burning at his head.
    Rested,
}

impl Prop {
    pub const ALL: [Prop; 39] = [
        Prop::Skull,
        Prop::Bone,
        Prop::BoneSlant,
        Prop::Rubble,
        Prop::Candles,
        Prop::Mushrooms,
        Prop::Slab,
        Prop::Ladder,
        Prop::Rope,
        Prop::Table,
        Prop::Stool,
        Prop::Bed,
        Prop::Barrel,
        Prop::Crate,
        Prop::Hearth,
        Prop::Counter,
        Prop::Rack,
        Prop::Pew,
        Prop::Altar,
        Prop::LanternCold,
        Prop::LanternLit,
        Prop::WinchBroken,
        Prop::WinchMended,
        Prop::Steps,
        Prop::Headstone,
        Prop::BonePile,
        Prop::Chest,
        Prop::ChestOpen,
        Prop::Coins,
        Prop::Goblets,
        Prop::Sack,
        Prop::Nest,
        Prop::Urn,
        Prop::Ooze,
        Prop::Stalagmite,
        Prop::Boulder,
        Prop::Brazier,
        Prop::BrazierLit,
        Prop::Rested,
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
            Prop::Ladder => ladder(),
            Prop::Rope => rope(),
            Prop::Table => table(),
            Prop::Stool => stool(),
            Prop::Bed => bed(),
            Prop::Barrel => barrel(),
            Prop::Crate => crate_(),
            Prop::Hearth => hearth(),
            Prop::Counter => counter(),
            Prop::Rack => rack(),
            Prop::Pew => pew(),
            Prop::Altar => altar(),
            Prop::LanternCold => lantern(false),
            Prop::LanternLit => lantern(true),
            Prop::WinchBroken => winch(false),
            Prop::WinchMended => winch(true),
            Prop::Steps => steps(),
            Prop::Headstone => headstone(),
            Prop::BonePile => bone_pile(),
            Prop::Chest => chest(),
            Prop::ChestOpen => chest_open(),
            Prop::Coins => coins(),
            Prop::Goblets => goblets(),
            Prop::Sack => sack(),
            Prop::Nest => nest(),
            Prop::Urn => urn(),
            Prop::Ooze => ooze(),
            Prop::Stalagmite => stalagmites(),
            Prop::Boulder => boulder(),
            Prop::Brazier => brazier(false),
            Prop::BrazierLit => brazier(true),
            Prop::Rested => rested(),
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

/// A brazier: an iron bowl on three splayed legs, standing in the south of its
/// tile so that the bowl's rim stays within it. Cold, it holds ash and dead
/// coals; lit, a heap of glowing ones with flames above.
fn brazier(lit: bool) -> Model {
    let mut m = Model::new();
    let iron = rgb(70, 68, 78);
    // Brass, so that a cold one still catches the lamp against grey stone.
    let rim = rgb(214, 158, 74);
    for (foot, top) in [
        (vec3(3.8, 14.8, 0.0), vec3(5.5, 12.5, 4.5)),
        (vec3(12.2, 14.8, 0.0), vec3(10.5, 12.5, 4.5)),
        (vec3(8.0, 9.2, 0.0), vec3(8.0, 10.5, 4.5)),
    ] {
        m.capsule(foot, top, 0.9, |p| grain(settle(iron, p.z, 5.0), p, 0.1));
    }
    let centre = vec2(8.0, 11.5);
    m.each(|p, v| {
        let (dx, dy) = ((p.x - centre.x) / 5.0, (p.y - centre.y) / 4.0);
        let flat = dx * dx + dy * dy;
        if p.z < 8.0 {
            // The bowl: a half-ellipsoid, hollowed out and filled with coals.
            let outer = flat + ((p.z - 8.0) / 4.0).powi(2);
            let inner =
                ((p.x - centre.x) / 4.0).powi(2) + ((p.y - centre.y) / 3.1).powi(2) + ((p.z - 8.5) / 3.6).powi(2);
            if outer > 1.0 {
                return;
            }
            *v = if inner > 1.0 {
                Some(grain(settle(iron, p.z, 8.0), p, 0.12))
            } else if p.z < 7.0 || (flat < 0.3 && p.z < 7.8) {
                Some(coal(lit, p))
            } else {
                None
            };
        } else if p.z < 9.0 && (0.55..=1.0).contains(&flat) {
            *v = Some(grain(rim, p, 0.1));
        }
    });
    if lit {
        m.flames.extend([vec3(8.0, 11.5, 8.0), vec3(6.2, 12.2, 8.0), vec3(9.8, 10.8, 8.0)]);
    }
    m
}

/// A coal in a brazier's bowl: ash and char when cold, orange embers when lit.
fn coal(lit: bool, p: Vec3) -> Color {
    let spot = (p.x as u32 * 7 + p.y as u32 * 13 + p.z as u32 * 5) % 5;
    match (lit, spot) {
        (false, 0) => grain(rgb(44, 40, 42), p, 0.2),
        (false, _) => grain(rgb(96, 92, 90), p, 0.2),
        (true, 0) => grain(rgb(190, 70, 24), p, 0.2),
        (true, 1) => grain(rgb(255, 214, 96), p, 0.15),
        (true, _) => grain(rgb(246, 128, 40), p, 0.2),
    }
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

/// One of the dead laid out on his slab, wound in linen from head to foot, with a candle at his head.
fn rested() -> Model {
    let mut m = Model::new();
    let stone = rgb(150, 152, 162);
    let linen = rgb(214, 204, 176);
    let fold = rgb(150, 138, 112);
    m.cuboid(vec3(2.0, 4.0, 0.0), vec3(14.0, 15.0, 2.0), |p| grain(settle(stone, p.z, 3.0), p, 0.1));
    // Bands across him, a few voxels apart, where the sheet is tied.
    let wound = |p: Vec3| grain(settle(if (p.x as i32) % 3 == 0 { fold } else { linen }, p.z, 6.0), p, 0.07);
    m.ellipsoid(vec3(8.6, 10.5, 2.4), vec3(4.8, 2.6, 2.6), wound);
    m.ellipsoid(vec3(4.0, 10.5, 3.0), vec3(1.9, 1.9, 1.9), wound);
    m.ellipsoid(vec3(12.8, 10.5, 2.8), vec3(1.2, 1.9, 2.0), wound);
    // The candle stands behind his head.
    let c = vec2(3.5, 6.5);
    m.cylinder(c, 1.2, 0.0, 6.0, |p| grain(settle(rgb(238, 232, 214), p.z, 6.0), p, 0.06));
    m.cuboid(vec3(c.x - 0.5, c.y - 0.5, 6.0), vec3(c.x + 0.5, c.y + 0.5, 7.0), |_| rgb(SOCKET.0, SOCKET.1, SOCKET.2));
    m.flames.push(vec3(c.x, c.y, 7.0));
    m
}

/// Things that hang down from above fade into the dark towards the top.
fn into_the_dark(c: Color, z: f32) -> Color {
    let k = 1.0 - 0.45 * (z / (MAX_HEIGHT - 1) as f32).powi(2);
    Color::new(c.r * k, c.g * k, c.b * k, 1.0)
}

/// A rope ladder: wooden sides and rope rungs, hanging straight down at the
/// front of its tile from a hatch somewhere up in the dark.
fn ladder() -> Model {
    let mut m = Model::new();
    let wood = rgb(132, 88, 52);
    let rung = rgb(196, 168, 110);
    let top = (MAX_HEIGHT - 1) as f32;
    for x in [4.0, 11.0] {
        m.cuboid(vec3(x, 13.0, 0.0), vec3(x + 1.0, 14.0, top), |p| into_the_dark(grain(wood, p, 0.12), p.z));
    }
    for z in (1..MAX_HEIGHT - 1).step_by(3) {
        let z = z as f32;
        m.cuboid(vec3(5.0, 13.0, z), vec3(11.0, 14.0, z + 1.0), |p| into_the_dark(grain(rung, p, 0.1), p.z));
    }
    m
}

/// A rope hanging down a shaft, twisted, the slack of it coiled on the floor.
fn rope() -> Model {
    let mut m = Model::new();
    let light = rgb(196, 168, 110);
    let dark = rgb(166, 132, 74);
    let twist = |p: Vec3| if (p.z as i32 + p.x as i32) % 3 == 0 { dark } else { light };
    let centre = vec2(8.0, 12.5);
    // The coil, two turns of it, the upper one a little smaller.
    for (z, outer, inner) in [(0.0, 3.6, 1.8), (1.0, 3.0, 1.4)] {
        m.each(|p, v| {
            let d = ((p.xy() - centre) * vec2(1.0, 1.3)).length();
            if p.z > z && p.z < z + 1.0 && d <= outer && d >= inner {
                *v = Some(grain(twist(p), p, 0.1));
            }
        });
    }
    m.cuboid(vec3(7.0, 13.0, 0.0), vec3(9.0, 15.0, (MAX_HEIGHT - 1) as f32), |p| {
        into_the_dark(grain(twist(p), p, 0.08), p.z)
    });
    m
}

// ------------------------------------------------------------------ furniture

/// A plank colour, lighter or darker by `k`, with the grain of boards running
/// along x: a darker seam every few voxels of y.
fn plank(base: (u8, u8, u8), k: f32, p: Vec3) -> Color {
    let seam = if (p.y as i32) % 3 == 0 { 0.86 } else { 1.0 };
    let c = rgb(base.0, base.1, base.2);
    grain(Color::new((c.r * k * seam).min(1.0), (c.g * k * seam).min(1.0), (c.b * k * seam).min(1.0), 1.0), p, 0.1)
}

const OAK: (u8, u8, u8) = (150, 100, 58);
const PINE: (u8, u8, u8) = (186, 140, 82);
const DARK_OAK: (u8, u8, u8) = (96, 62, 42);

/// A table: a plank top on four legs, a mug and a stub of candle on it.
fn table() -> Model {
    let mut m = Model::new();
    for x in [1.0, 13.0] {
        for y in [5.0, 13.0] {
            m.cuboid(vec3(x, y, 0.0), vec3(x + 2.0, y + 2.0, 6.0), |p| {
                grain(settle(rgb(OAK.0, OAK.1, OAK.2), p.z, 5.0), p, 0.1)
            });
        }
    }
    m.cuboid(vec3(0.0, 5.0, 6.0), vec3(16.0, 16.0, 7.0), |p| plank(OAK, 1.1, p));
    // A pewter mug and a candle stub with its flame.
    m.cylinder(vec2(5.5, 10.5), 1.6, 7.0, 10.0, |p| grain(rgb(168, 170, 182), p, 0.08));
    m.cylinder(vec2(5.5, 10.5), 1.0, 9.0, 10.0, |_| rgb(214, 160, 70));
    m.cylinder(vec2(11.5, 9.5), 1.1, 7.0, 9.0, |p| grain(rgb(238, 232, 214), p, 0.06));
    m.cuboid(vec3(11.0, 9.0, 9.0), vec3(12.0, 10.0, 10.0), |_| rgb(SOCKET.0, SOCKET.1, SOCKET.2));
    m.flames.push(vec3(11.5, 9.5, 10.0));
    m
}

/// A three-legged stool, in a corner of its tile.
fn stool() -> Model {
    let mut m = Model::new();
    let c = vec2(8.0, 11.0);
    for a in [0.4_f32, 2.5, 4.6] {
        let leg = c + vec2(a.cos(), a.sin()) * 2.6;
        m.cylinder(leg, 0.9, 0.0, 4.0, |p| grain(settle(rgb(DARK_OAK.0, DARK_OAK.1, DARK_OAK.2), p.z, 4.0), p, 0.1));
    }
    m.cylinder(c, 3.8, 4.0, 5.0, |p| plank(OAK, 1.0, p));
    m
}

/// A bed against the wall: a plank frame, a white mattress with a pillow at the
/// head and a red blanket folded over its foot.
fn bed() -> Model {
    let mut m = Model::new();
    m.cuboid(vec3(1.0, 3.0, 0.0), vec3(15.0, 16.0, 3.0), |p| plank(DARK_OAK, 1.1, p));
    m.cuboid(vec3(1.0, 3.0, 3.0), vec3(15.0, 5.0, 5.0), |p| plank(DARK_OAK, 1.2, p));
    m.cuboid(vec3(2.0, 5.0, 3.0), vec3(14.0, 15.0, 4.0), |p| grain(rgb(232, 228, 214), p, 0.06));
    m.cuboid(vec3(4.0, 5.0, 4.0), vec3(12.0, 8.0, 5.0), |p| grain(rgb(244, 240, 228), p, 0.05));
    m.cuboid(vec3(2.0, 9.0, 4.0), vec3(14.0, 15.0, 5.0), |p| {
        let hem = p.y > 13.0;
        grain(if hem { rgb(150, 38, 42) } else { rgb(190, 62, 54) }, p, 0.1)
    });
    m
}

/// A barrel, banded in iron, bulging a little at the middle.
fn barrel() -> Model {
    let mut m = Model::new();
    m.each(|p, v| {
        let t = (p.z / 9.0).clamp(0.0, 1.0);
        let r = 3.7 + 0.7 * (1.0 - (t * 2.0 - 1.0).powi(2));
        if p.z < 9.0 && (p.xy() - vec2(8.0, 11.5)).length() <= r {
            let band = [1, 2, 6, 7].contains(&(p.z as i32));
            let c = if band { rgb(78, 74, 82) } else { plank(OAK, 0.95, p.zyx()) };
            let lid = p.z > 8.0;
            *v = Some(if lid { plank(PINE, 1.0, p) } else { c });
        }
    });
    m
}

/// A wooden crate with a darker lid and cross-slats.
fn crate_() -> Model {
    let mut m = Model::new();
    m.cuboid(vec3(3.0, 7.0, 0.0), vec3(13.0, 15.0, 8.0), |p| {
        let slat = (p.z as i32) % 3 == 2;
        grain(settle(if slat { rgb(150, 108, 62) } else { rgb(PINE.0, PINE.1, PINE.2) }, p.z, 8.0), p, 0.1)
    });
    m.cuboid(vec3(2.0, 6.0, 7.0), vec3(14.0, 16.0, 8.0), |p| plank(PINE, 1.05, p));
    m
}

/// A stone hearth: a hearthstone, a back wall and two jambs, a lintel, and a
/// log fire laid on glowing embers.
fn hearth() -> Model {
    let mut m = Model::new();
    let stone = |p: Vec3| grain(settle(rgb(142, 140, 152), p.z, 6.0), p, 0.16);
    m.cuboid(vec3(0.0, 5.0, 0.0), vec3(16.0, 16.0, 1.0), stone);
    m.cuboid(vec3(1.0, 5.0, 1.0), vec3(15.0, 8.0, 7.0), stone);
    m.cuboid(vec3(1.0, 5.0, 1.0), vec3(4.0, 15.0, 6.0), stone);
    m.cuboid(vec3(12.0, 5.0, 1.0), vec3(15.0, 15.0, 6.0), stone);
    m.cuboid(vec3(1.0, 12.0, 6.0), vec3(15.0, 15.0, 7.0), stone);
    m.cuboid(vec3(4.0, 8.0, 1.0), vec3(12.0, 15.0, 2.0), |p| grain(rgb(222, 96, 40), p, 0.3));
    for (a, b) in [(vec3(4.5, 12.0, 2.6), vec3(11.5, 10.0, 2.6)), (vec3(5.0, 9.5, 2.6), vec3(11.0, 13.0, 2.6))] {
        m.capsule(a, b, 1.0, |p| grain(rgb(70, 44, 30), p, 0.2));
    }
    m.flames = vec![vec3(6.5, 11.0, 3.6), vec3(8.5, 10.5, 3.8), vec3(10.5, 11.5, 3.6)];
    m
}

/// A length of counter: a plank top over a panelled front, running the whole
/// width of the tile so a row of them reads as one bar.
fn counter() -> Model {
    let mut m = Model::new();
    m.cuboid(vec3(0.0, 6.0, 0.0), vec3(16.0, 15.0, 6.0), |p| {
        let panel = (p.x as i32) % 6 == 0 && p.y > 13.0;
        grain(
            settle(if panel { rgb(DARK_OAK.0, DARK_OAK.1, DARK_OAK.2) } else { rgb(OAK.0, OAK.1, OAK.2) }, p.z, 6.0),
            p,
            0.1,
        )
    });
    m.cuboid(vec3(0.0, 6.0, 6.0), vec3(16.0, 16.0, 7.0), |p| plank(PINE, 1.0, p));
    m
}

/// A rack of shelves, three tiers of bottles and jars.
fn rack() -> Model {
    let mut m = Model::new();
    m.cuboid(vec3(1.0, 9.0, 0.0), vec3(15.0, 11.0, 8.0), |p| plank(DARK_OAK, 0.9, p));
    m.cuboid(vec3(1.0, 9.0, 0.0), vec3(2.0, 15.0, 8.0), |p| plank(OAK, 1.0, p));
    m.cuboid(vec3(14.0, 9.0, 0.0), vec3(15.0, 15.0, 8.0), |p| plank(OAK, 1.0, p));
    for z in [0.0, 3.0, 6.0] {
        m.cuboid(vec3(1.0, 9.0, z), vec3(15.0, 15.0, z + 1.0), |p| plank(OAK, 1.1, p));
    }
    let glass = [rgb(200, 52, 48), rgb(70, 112, 196), rgb(76, 156, 70), rgb(240, 196, 70), rgb(176, 220, 244)];
    for (tier, z) in [1.0, 4.0, 7.0].into_iter().enumerate() {
        let tall = if z > 6.0 { 1.0 } else { 3.0 };
        for k in 0..4 {
            let c = vec2(3.5 + 3.0 * k as f32, 12.0 + (k % 2) as f32);
            let colour = glass[(tier * 2 + k) % glass.len()];
            m.cylinder(c, 1.0, z, z + tall, |p| grain(colour, p, 0.1));
        }
    }
    m
}

/// A pew: a plank seat on two legs with a high back, seen from behind as the
/// congregation faces the altar to the north.
fn pew() -> Model {
    let mut m = Model::new();
    for x in [1.0, 13.0] {
        m.cuboid(vec3(x, 6.0, 0.0), vec3(x + 2.0, 13.0, 3.0), |p| plank(DARK_OAK, 0.9, p));
    }
    m.cuboid(vec3(0.0, 6.0, 3.0), vec3(16.0, 12.0, 4.0), |p| plank(DARK_OAK, 1.1, p));
    m.cuboid(vec3(0.0, 12.0, 2.0), vec3(16.0, 14.0, 9.0), |p| plank(DARK_OAK, 1.0, p));
    m
}

/// The abbey's altar: a block of dressed stone under a worn white cloth.
fn altar() -> Model {
    let mut m = Model::new();
    let stone = rgb(150, 152, 162);
    m.cuboid(vec3(2.0, 8.0, 0.0), vec3(14.0, 16.0, 8.0), |p| grain(settle(stone, p.z, 6.0), p, 0.12));
    m.cuboid(vec3(1.0, 7.0, 8.0), vec3(15.0, 15.0, 9.0), |p| {
        let hem = p.y > 13.0;
        grain(if hem { rgb(150, 144, 132) } else { rgb(196, 190, 174) }, p, 0.06)
    });
    // A cross cut into the face of the block.
    m.each(|p, v| {
        let (x, z) = (p.x as i32, p.z as i32);
        if p.y >= 15.0
            && v.is_some()
            && (((7..9).contains(&x) && (2..6).contains(&z)) || ((6..10).contains(&x) && z == 4))
        {
            *v = Some(rgb(84, 84, 96));
        }
    });
    m
}

const IRON: (u8, u8, u8) = (62, 62, 72);
const TIMBER: (u8, u8, u8) = (154, 108, 62);
const ROPE: (u8, u8, u8) = (196, 168, 112);

/// An iron lantern on a post at the front of its tile, so it can stand tall: a
/// plinth, a thin shaft, and a cage of glass under a pointed cap. Cold, the glass
/// is dull and sooted; lit, it is amber and a flame burns inside.
fn lantern(lit: bool) -> Model {
    let mut m = Model::new();
    let iron = rgb(IRON.0, IRON.1, IRON.2);
    let glass = if lit { rgb(250, 196, 96) } else { rgb(84, 90, 98) };
    m.cuboid(vec3(6.0, 13.0, 0.0), vec3(10.0, 16.0, 2.0), |p| grain(settle(iron, p.z, 3.0), p, 0.1));
    m.cuboid(vec3(7.0, 14.0, 2.0), vec3(9.0, 16.0, 9.0), |p| grain(settle(iron, p.z, 8.0), p, 0.1));
    // The cage: glass between four iron corner posts.
    m.cuboid(vec3(6.0, 13.0, 9.0), vec3(10.0, 16.0, 13.0), |p| grain(glass, p, 0.08));
    for (x, y) in [(6.0, 13.0), (9.0, 13.0), (6.0, 15.0), (9.0, 15.0)] {
        m.cuboid(vec3(x, y, 9.0), vec3(x + 1.0, y + 1.0, 13.0), |p| grain(iron, p, 0.1));
    }
    m.cuboid(vec3(5.0, 13.0, 13.0), vec3(11.0, 16.0, 14.0), |p| grain(iron, p, 0.1));
    m.cuboid(vec3(7.0, 14.0, 14.0), vec3(9.0, 16.0, 15.0), |p| grain(iron, p, 0.1));
    if lit {
        m.flames.push(vec3(8.0, 14.5, 10.0));
    }
    m
}

/// The well's winch: two posts and a roller across them, with a crank at one end
/// and a bucket hanging by the rope. Broken, one post is snapped short, the roller
/// lies on the ground and the bucket has rolled loose with a length of rope.
fn winch(mended: bool) -> Model {
    let mut m = Model::new();
    let timber = |p: Vec3| grain(settle(rgb(TIMBER.0, TIMBER.1, TIMBER.2), p.z, 9.0), p, 0.14);
    let rope = rgb(ROPE.0, ROPE.1, ROPE.2);
    let iron = rgb(IRON.0, IRON.1, IRON.2);
    let bucket = |m: &mut Model, c: Vec2, z0: f32| {
        m.cylinder(c, 2.2, z0, z0 + 3.0, |p| grain(settle(rgb(120, 86, 52), p.z, 6.0), p, 0.12));
        m.cylinder(c, 2.4, z0 + 1.0, z0 + 1.8, |p| grain(iron, p, 0.1));
    };
    if mended {
        m.cuboid(vec3(2.0, 11.0, 0.0), vec3(4.0, 14.0, 10.0), timber);
        m.cuboid(vec3(12.0, 11.0, 0.0), vec3(14.0, 14.0, 10.0), timber);
        // A cap across the posts' tops, the roller beneath it, and the rope wound on it.
        m.cuboid(vec3(2.0, 11.0, 10.0), vec3(14.0, 14.0, 11.0), timber);
        m.capsule(vec3(3.0, 12.5, 8.0), vec3(13.0, 12.5, 8.0), 1.4, |p| {
            grain(settle(rgb(176, 130, 78), p.z, 9.0), p, 0.12)
        });
        m.capsule(vec3(6.0, 12.5, 8.0), vec3(10.0, 12.5, 8.0), 1.9, |p| grain(rope, p, 0.14));
        // The crank, out past the right-hand post.
        m.capsule(vec3(13.0, 12.5, 8.0), vec3(15.0, 12.5, 8.0), 0.6, |p| grain(iron, p, 0.1));
        m.capsule(vec3(14.5, 12.5, 8.0), vec3(14.5, 12.5, 5.0), 0.6, |p| grain(iron, p, 0.1));
        // The rope down to the bucket.
        m.cuboid(vec3(8.0, 12.0, 5.0), vec3(9.0, 13.0, 7.0), |p| grain(rope, p, 0.14));
        bucket(&mut m, vec2(8.5, 12.5), 2.0);
    } else {
        m.cuboid(vec3(2.0, 11.0, 0.0), vec3(4.0, 14.0, 10.0), timber);
        // The right-hand post is snapped off short, its splinters standing.
        m.cuboid(vec3(12.0, 11.0, 0.0), vec3(14.0, 14.0, 3.0), timber);
        m.cuboid(vec3(12.0, 12.0, 3.0), vec3(13.0, 13.0, 5.0), timber);
        // The roller lies aslant on the ground, with a coil of rope.
        m.capsule(vec3(5.0, 14.5, 1.2), vec3(11.0, 11.5, 1.2), 1.3, |p| {
            grain(settle(rgb(150, 108, 66), p.z, 4.0), p, 0.14)
        });
        m.cylinder(vec2(8.0, 13.0), 2.2, 0.0, 1.0, |p| grain(rope, p, 0.16));
        // The bucket on its side, a frayed end of rope trailing from the roller.
        m.capsule(vec3(3.5, 14.0, 1.4), vec3(5.5, 14.0, 1.4), 1.6, |p| {
            grain(settle(rgb(120, 86, 52), p.z, 5.0), p, 0.12)
        });
        m.cuboid(vec3(3.0, 11.0, 9.0), vec3(5.0, 12.0, 10.0), |p| grain(rope, p, 0.14));
        m.cuboid(vec3(3.0, 11.0, 6.0), vec3(4.0, 12.0, 9.0), |p| grain(rope, p, 0.14));
    }
    m
}

/// Three timber steps rising towards the back of the tile, between two rails.
fn steps() -> Model {
    let mut m = Model::new();
    let tread = |p: Vec3| grain(settle(rgb(TIMBER.0 + 10, TIMBER.1 + 8, TIMBER.2 + 4), p.z, 6.0), p, 0.14);
    for (y0, y1, h) in [(11.0, 16.0, 2.0), (8.0, 11.0, 4.0), (5.0, 8.0, 6.0)] {
        m.cuboid(vec3(3.0, y0, 0.0), vec3(13.0, y1, h), tread);
        // A paler edge on the tread's lip, where new wood is still bright.
        m.cuboid(vec3(3.0, y1 - 1.0, h - 1.0), vec3(13.0, y1, h), |p| grain(rgb(196, 148, 92), p, 0.1));
    }
    for x in [2.0, 13.0] {
        m.cuboid(vec3(x, 5.0, 0.0), vec3(x + 1.0, 16.0, 1.0), |p| grain(rgb(112, 76, 44), p, 0.12));
    }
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

/// The chest emptied: its lid thrown back behind it, the box open and dark inside.
fn chest_open() -> Model {
    let mut m = Model::new();
    let iron = rgb(74, 74, 84);
    let paint = |p: Vec3| {
        let band = (5.0..6.0).contains(&p.x) || (10.0..11.0).contains(&p.x);
        let plank = if (p.z as i32) % 2 == 0 { rgb(128, 82, 46) } else { rgb(92, 58, 34) };
        grain(if band { iron } else { plank }, p, 0.12)
    };
    m.cuboid(vec3(3.0, 7.0, 0.0), vec3(13.0, 14.0, 5.0), paint);
    // Hollowed out, down to a dark floor.
    let dark = rgb(26, 18, 18);
    m.each(|p, v| {
        if (4.0..12.0).contains(&p.x) && (8.0..13.0).contains(&p.y) && p.z > 1.0 {
            *v = if p.z < 2.0 { Some(dark) } else { None };
        }
    });
    // The lid leans back on its hinges, its paler lining to the front.
    m.cuboid(vec3(3.0, 5.0, 0.0), vec3(13.0, 6.0, 6.0), paint);
    m.cuboid(vec3(3.0, 6.0, 0.0), vec3(13.0, 7.0, 7.0), |p| grain(rgb(158, 110, 66), p, 0.12));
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

    /// A cold brazier holds ash and no flames; lit, its flames burn on the
    /// coals, not inside the bowl's iron.
    #[test]
    fn a_lit_brazier_burns_above_its_coals() {
        assert!(Prop::Brazier.model().flames.is_empty());
        let m = Prop::BrazierLit.model();
        assert!(!m.flames.is_empty());
        for f in &m.flames {
            assert!(m.get(f.x as usize, f.y as usize, f.z as usize - 1).is_some(), "no coal under the flame at {f}");
            assert!(m.get(f.x as usize, f.y as usize, f.z as usize).is_none(), "flame at {f} is inside the coals");
        }
    }

    /// The ladder has its rungs, and both it and the rope reach up into the
    /// dark rather than stopping short.
    #[test]
    fn ladders_and_ropes_climb_out_of_sight() {
        let ladder = Prop::Ladder.model();
        let rungs = (0..MAX_HEIGHT).filter(|&z| ladder.get(7, 13, z).is_some()).count();
        assert!(rungs >= 4, "only {rungs} rungs");
        for prop in [Prop::Ladder, Prop::Rope] {
            assert_eq!(prop.model().height(), MAX_HEIGHT - 1, "{prop:?} stops short");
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
