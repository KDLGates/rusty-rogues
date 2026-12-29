//! Procedurally generated pixel-art tileset, cached on disk.
//!
//! Terrain textures are generated from seeded noise with a slightly varied
//! palette; creatures, townsfolk and items are drawn as ASCII pixel art. The
//! sheet is a single row of 16x16 cells. On first run it is generated and saved
//! to `cache/tileset.png`, which later runs load instead; the developer menu
//! can clear that cache to roll a new one. A hand-made `assets/tileset.png`
//! with the same layout overrides both (`--export-tileset` writes a template).

use crate::rng::Rng;
use macroquad::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// World units per tile on screen; zoom is in screen pixels per unit.
pub const TILE: f32 = 8.0;
/// Starting zoom, so a tile is 48 screen pixels.
pub const DEFAULT_ZOOM: f32 = 6.0;
/// Size of a cell in the sheet, in pixels.
pub const SIZE: u32 = 16;
const T: u32 = SIZE;

pub const FLOOR_STONE: usize = 0; // 4 variants
pub const FLOOR_DIRT: usize = 4; // 4 variants
pub const WALL_TOP_BRICK: usize = 8;
pub const WALL_FACE_BRICK: usize = 9;
pub const WALL_TOP_ROCK: usize = 10;
pub const WALL_FACE_ROCK: usize = 11;
pub const GRASS: usize = 12; // 2 variants
pub const WATER: usize = 14; // 2 animation frames
pub const STAIRS: usize = 16;
pub const PLAYER: usize = 17;
pub const RAT: usize = 18;
pub const SLIME: usize = 19;
pub const GOBLIN: usize = 20;
pub const SKELETON: usize = 21;
pub const POTION: usize = 22;
pub const GOLD: usize = 23;
pub const TREE: usize = 24; // Drawn over grass.
pub const WOOD: usize = 25;
pub const DOOR: usize = 26;
pub const STAIRS_UP: usize = 27; // Rope ladder, drawn over floor.
pub const SHOPKEEPER: usize = 28;
pub const ELDER: usize = 29;
pub const VILLAGER: usize = 30;
pub const CHILD: usize = 31;
pub const GUARD: usize = 32;
pub const SWORD: usize = 33;
pub const ARMOR: usize = 34;
pub const WARDEN: usize = 35;
pub const CLAPPER: usize = 36;
pub const GLOAMWING: usize = 37;
pub const CRAGBACK: usize = 38;
pub const BELL: usize = 39; // The great bell, silent: no clapper hangs in it yet.
pub const WELL: usize = 40; // The old well with a rope down it, drawn over grass.
pub const ROPE: usize = 41; // The rope to town, hanging from a shaft, drawn over floor.
// Floor decor, drawn over floor: crypt bones, and the Black Hollows' glowing cracks.
pub const SKULL: usize = 42;
pub const BONE: usize = 43;
pub const BONE_SLANT: usize = 44;
pub const CRACK: usize = 45;
// The village: the bell with its clapper hung, the bell's rope, the belfry
// trapdoor, the shop's open door and sign, and the folk who pass through town.
pub const BELL_RUNG: usize = 46;
pub const BELL_ROPE: usize = 47;
pub const HATCH: usize = 48;
pub const OPEN_DOOR: usize = 49;
pub const SHOP_SIGN: usize = 50;
pub const WOODCUTTER: usize = 51;
pub const WASHERWOMAN: usize = 52;
pub const SHEEP: usize = 53;
// Room furnishings (see `map::Decor`): flat ones drawn over floor, then loose
// ones, then two hung on wall faces.
pub const SLAB: usize = 54;
pub const RUG: usize = 55;
pub const CANDLES: usize = 56;
pub const COBWEB: usize = 57; // In a room's top-left corner; mirrored for the right.
pub const RUBBLE: usize = 58;
pub const MUSHROOMS: usize = 59;
pub const BANNER: usize = 60;
pub const SHELF: usize = 61;
pub const EEL: usize = 62; // Drawn over water.
// The tavern: its sign, and the keeper who stands behind the bar.
pub const TAVERN_SIGN: usize = 63;
pub const KEEPER: usize = 64;
// Curios (see `curio::ALL`): the item on the ground and the icon in the HUD.
pub const CHARM: usize = 65;
pub const KEYS: usize = 66;
pub const COLLAR: usize = 67;
pub const FLEECE: usize = 68;
pub const ASH: usize = 69;
// Cracks drawn over a wall face (see `map::Secret`): a hairline, then once struck.
pub const WALL_CRACK: usize = 70;
pub const WALL_CRACKED: usize = 71;
// The deep Black Hollows: a slag-lobber, the crawler that lays egg-sacs, and what hatches from them.
pub const SLAGSPITTER: usize = 72;
pub const HOLLOW_MOTHER: usize = 73;
pub const EGG_SAC: usize = 74;
pub const MITE: usize = 75;
// Curios that Hollowmere's restorations bring to the dungeon.
pub const BUCKET: usize = 76;
pub const RIBBON: usize = 77;
// Lamp oils (see `oil::ALL`), found in chests.
pub const OIL_EMBER: usize = 78;
pub const OIL_FROST: usize = 79;
pub const OIL_STORM: usize = 80;
pub const OIL_GRAVE: usize = 81;
// The cursed curios.
pub const WHETSTONE: usize = 82;
pub const TALLOW: usize = 83;
pub const LENS: usize = 84;
// The duties: a dead man out of his niche, on his feet and struck down, and the name over his niche.
pub const RESTLESS: usize = 85;
pub const RESTLESS_FALLEN: usize = 86;
pub const NAME_STONE: usize = 87;
/// The Warden's key, lying where it fell from its hook, and the bars over a stair.
pub const WARDEN_KEY: usize = 88;
pub const GRATE: usize = 89;
/// An iron sluice wheel.
pub const SLUICE_WHEEL: usize = 90;
pub const WELL_FULL: usize = 88; // The old well brimming, its rope wound up out of the water.
// Walk frames: two cells for each mover in `WALK`, in its order, from here on.
const WALK_CELLS: usize = 92;
// Then the lamplighter in each combination of gear (see `geared`), after the walk frames
// so that cells added above shift them along.
const GEAR_CELLS: usize = WALK_CELLS + 2 * WALK.len();
pub const COUNT: usize = GEAR_CELLS + GEAR_SPRITES;

/// Gear tiers a figure can be drawn wearing: the starting kit and each tier in Mara's shop.
pub const GEAR_TIERS: usize = 6;
/// Standing, and each of the two strides.
const POSES: usize = 3;
/// Cells for the lamplighter in every combination of weapon and armour tier but the bare kit,
/// which is the plain sprite.
const GEAR_SPRITES: usize = (GEAR_TIERS * GEAR_TIERS - 1) * POSES;

pub const CUSTOM_PATH: &str = "assets/tileset.png";
pub const CACHE_DIR: &str = "cache";
pub const CACHE_PATH: &str = "cache/tileset.png";

/// Where the active tileset came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// Hand-made art from `assets/tileset.png`.
    Custom,
    /// Loaded from the cache written by an earlier run.
    Cached,
    /// Generated this run (and cached for next time, if possible).
    Generated,
}

pub struct Tileset {
    pub texture: Texture2D,
    pub image: Image,
    pub source: Source,
    /// The voxel props that stand on the floor, sliced for stacking.
    pub props: crate::voxel::Sheet,
    /// Every sprite carved into a solid figure (see `draw_figure`).
    pub figures: crate::figure::Figures,
    /// The stone of the ground and walls.
    pub masonry: crate::masonry::Masonry,
}

impl Tileset {
    /// Custom art if present, else the cached sheet, else a freshly generated one.
    pub fn load() -> Self {
        if let Some(img) = read_sheet(CUSTOM_PATH) {
            return Self::from_image(img, Source::Custom);
        }
        if let Some(mut img) = read_sheet(CACHE_PATH) {
            draw_sprites(&mut img);
            return Self::from_image(img, Source::Cached);
        }
        Self::generate()
    }

    /// Deletes the cached sheet and generates a new one with a fresh seed.
    /// Custom art in `assets/` still takes precedence.
    pub fn regenerate() -> Self {
        let _ = std::fs::remove_file(CACHE_PATH);
        Self::load()
    }

    fn generate() -> Self {
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        let img = build_image(seed);
        if std::fs::create_dir_all(CACHE_DIR).is_ok() {
            save_png(&img, CACHE_PATH);
        }
        Self::from_image(img, Source::Generated)
    }

    fn from_image(image: Image, source: Source) -> Self {
        let texture = Texture2D::from_image(&image);
        texture.set_filter(FilterMode::Nearest);
        let figures = crate::figure::Figures::new(&image, |cell| crate::sculpt::of(owner(cell)));
        Self {
            texture,
            figures,
            image,
            source,
            props: crate::voxel::Sheet::new(),
            masonry: crate::masonry::Masonry::new(),
        }
    }

    pub fn describe(&self) -> &'static str {
        match self.source {
            Source::Custom => "Using custom art from assets/tileset.png.",
            Source::Cached => "Using the cached tileset from cache/tileset.png.",
            Source::Generated => "Generated this run and cached in cache/tileset.png.",
        }
    }

    /// Where a cell sits on the sheet.
    pub fn source(&self, idx: usize) -> Rect {
        Rect::new((idx as u32 * T) as f32, 0.0, T as f32, T as f32)
    }

    pub fn draw(&self, idx: usize, x: f32, y: f32, scale: f32, tint: Color, flip_x: bool) {
        self.draw_turned(idx, x, y, scale, tint, flip_x, 0.0);
    }

    /// Draws a sprite with a colour at each corner (top left, top right, bottom
    /// right, bottom left) that blends across it: light that falls off smoothly
    /// across a tile instead of stepping at its edge.
    pub fn draw_lit(&self, idx: usize, at: Vec2, scale: f32, corners: [Color; 4]) {
        let (src, size) = (self.source(idx), TILE * scale);
        let sheet = vec2(self.texture.width(), self.texture.height());
        let square = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)];
        draw_mesh(&Mesh {
            vertices: square
                .iter()
                .zip(corners)
                .map(|(&c, tint)| {
                    Vertex::new2((at + c * size).extend(0.0), (src.point() + c * src.size()) / sheet, tint)
                })
                .collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(self.texture.clone()),
        });
    }

    /// Draws a sprite across four screen points (top left, top right, bottom
    /// right, bottom left), for what hangs on a wall seen at an angle.
    pub fn draw_across(&self, idx: usize, at: [Vec2; 4], tint: Color) {
        let src = self.source(idx);
        let sheet = vec2(self.texture.width(), self.texture.height());
        let uv = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)]
            .map(|c| (vec2(src.x, src.y) + c * vec2(src.w, src.h)) / sheet);
        draw_mesh(&Mesh {
            vertices: at.iter().zip(uv).map(|(p, uv)| Vertex::new2(p.extend(0.0), uv, tint)).collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(self.texture.clone()),
        });
    }

    /// Draws a sprite lying flat on the ground, mirrored or `turned` a quarter turn clockwise.
    pub fn draw_flat(&self, idx: usize, at: Vec2, scale: f32, tint: Color, mirrored: bool, turned: bool) {
        let mut corners = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)];
        if mirrored {
            corners = corners.map(|c| vec2(1.0 - c.x, c.y));
        }
        if turned {
            corners = corners.map(|c| vec2(1.0 - c.y, c.x));
        }
        self.draw_across(idx, corners.map(|c| at + c * TILE * scale), tint);
    }

    /// Draws a sprite turned clockwise by `rotation` radians about its centre.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_turned(&self, idx: usize, x: f32, y: f32, scale: f32, tint: Color, flip_x: bool, rotation: f32) {
        draw_texture_ex(
            &self.texture,
            x,
            y,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(TILE * scale, TILE * scale)),
                source: Some(self.source(idx)),
                flip_x,
                rotation,
                ..Default::default()
            },
        );
    }
}

/// How a figure is drawn out of its resting shape: squashed by a blow, or
/// washed with white by a hit or a wind-up.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// Sheet pixels added to the sprite's width and height; it stays planted on its feet.
    pub stretch: Vec2,
    /// How strongly a white silhouette is laid over it, from 0 to 1.
    pub white: f32,
}

impl Tileset {
    /// Hangs a sprite on a wall as a solid thing, its corners at `at`, clockwise from the top left.
    pub fn draw_hung(&self, idx: usize, at: [Vec2; 4], tint: Color) {
        self.figures.draw_across(idx, at, tint);
    }

    /// Draws a figure `size` pixels tall with its feet at `feet`, tipped over them by `angle`.
    pub fn draw_toppling(&self, idx: usize, feet: Vec2, size: f32, tint: Color, flip_x: bool, angle: f32) {
        let corner = feet - vec2(size * 0.5, size);
        self.figures.draw_turned(idx, corner, Vec2::splat(size), tint, flip_x, false, Some((angle, feet)));
    }

    /// Draws a sprite in `pose` as a solid voxel figure, standing on its feet at the bottom of the tile at `x`, `y`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_figure(&self, idx: usize, x: f32, y: f32, scale: f32, tint: Color, flip_x: bool, pose: Pose) {
        let stretch = pose.stretch * (TILE / T as f32) * scale;
        let size = vec2(TILE, TILE) * scale + stretch;
        let at = vec2(x - stretch.x * 0.5, y - stretch.y);
        self.figures.draw(idx, at, size, tint, flip_x, false);
        if pose.white > 0.0 {
            self.figures.draw(idx, at, size, Color::new(1.0, 1.0, 1.0, pose.white), flip_x, true);
        }
    }
}

impl Tileset {
    /// Draws the top `keep` of a figure (0 to 1), for one coming up out of the ground.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sunk(&self, idx: usize, x: f32, y: f32, scale: f32, tint: Color, flip_x: bool, keep: f32) {
        self.figures.draw_sunk(idx, vec2(x, y), vec2(TILE, TILE) * scale, tint, flip_x, keep);
    }
}

/// Saves an image right side up. macroquad's `export_png` flips rows because
/// it is built for (bottom-up) screen captures, so pre-flip to cancel that out.
pub fn save_png(img: &Image, path: &str) {
    let row = img.width() * 4;
    let mut flipped = img.clone();
    for (dst, src) in flipped.bytes.chunks_exact_mut(row).zip(img.bytes.chunks_exact(row).rev()) {
        dst.copy_from_slice(src);
    }
    flipped.export_png(path);
}

/// Reads a sheet from disk if it exists and has the current layout.
fn read_sheet(path: &str) -> Option<Image> {
    let bytes = std::fs::read(path).ok()?;
    let img = Image::from_file_with_format(&bytes, Some(ImageFormat::Png)).ok()?;
    let expected = (T * COUNT as u32, T);
    if (img.width() as u32, img.height() as u32) == expected {
        Some(img)
    } else {
        eprintln!("ignoring {path}: expected a {}x{} sheet", expected.0, expected.1);
        None
    }
}

pub fn build_image(seed: u64) -> Image {
    let mut img = Image::gen_image_color((T * COUNT as u32) as u16, T as u16, BLANK);
    let mut rng = Rng::new(seed);
    for v in 0..4 {
        stone_floor(&mut img, FLOOR_STONE + v, &mut rng, v);
        dirt_floor(&mut img, FLOOR_DIRT + v, &mut rng);
    }
    plain(&mut img, WALL_TOP_BRICK, &mut rng, rgb(44, 40, 52), 0.12);
    brick_face(&mut img, WALL_FACE_BRICK, &mut rng);
    plain(&mut img, WALL_TOP_ROCK, &mut rng, rgb(46, 37, 33), 0.2);
    rock_face(&mut img, WALL_FACE_ROCK, &mut rng);
    for v in 0..2 {
        grass(&mut img, GRASS + v, &mut rng);
        water(&mut img, WATER + v, v as u32);
    }
    wood_floor(&mut img, WOOD, &mut rng);

    // Give each terrain material its own slight colour cast for this seed.
    let materials: [&[usize]; 6] = [
        &[FLOOR_STONE, FLOOR_STONE + 1, FLOOR_STONE + 2, FLOOR_STONE + 3],
        &[FLOOR_DIRT, FLOOR_DIRT + 1, FLOOR_DIRT + 2, FLOOR_DIRT + 3],
        &[WALL_TOP_BRICK, WALL_FACE_BRICK],
        &[WALL_TOP_ROCK, WALL_FACE_ROCK],
        &[GRASS, GRASS + 1],
        &[WOOD],
    ];
    for cells in materials {
        let cast = [0.9 + rng.f32() * 0.2, 0.9 + rng.f32() * 0.2, 0.9 + rng.f32() * 0.2];
        for &cell in cells {
            tint_cell(&mut img, cell, cast);
        }
    }

    draw_sprites(&mut img);
    img
}

/// Draws the hand-made sprites over their cells. Sprites aren't seeded, so
/// this is also reapplied to cached sheets to pick up art changes.
fn draw_sprites(img: &mut Image) {
    for (cell, rows) in ART {
        sprite(img, cell, &rows, palette);
    }
    for (cell, rows) in HI {
        sprite(img, cell, &rows, hi_palette);
    }
    for (i, (cell, frames)) in WALK.iter().enumerate() {
        for (f, rows) in frames.iter().enumerate() {
            sprite(img, WALK_CELLS + 2 * i + f, &walk_rows(*cell, rows), hi_palette);
        }
    }
    for weapon in 0..GEAR_TIERS {
        for armor in 0..GEAR_TIERS {
            for pose in 0..POSES {
                if let Some(cell) = gear_cell(PLAYER, weapon, armor, pose) {
                    let rows = geared_rows(weapon, armor, pose);
                    sprite(img, cell, &rows.iter().map(String::as_str).collect::<Vec<_>>(), hi_palette);
                }
            }
        }
    }
}

/// One of a mover's two walk frames, or the sprite itself if it has none.
pub fn walk_frame(sprite: usize, frame: usize) -> usize {
    WALK.iter().position(|(cell, _)| *cell == sprite).map_or(sprite, |i| WALK_CELLS + 2 * i + frame % 2)
}

/// How many sprite pixels a figure rises off the ground mid-stride. The lamplighter springs with each step, as their
/// walk frames are drawn to; everyone else keeps their feet down.
pub fn stride_lift(sprite: usize, frame: Option<usize>) -> f32 {
    if sprite == PLAYER && frame.is_some() { 1.0 } else { 0.0 }
}

/// A figure's cell for a standing pose (`frame` None) or a stride, wearing the weapon and
/// armour tiers given. Only the lamplighter shows gear, so everyone else is just posed.
pub fn geared(sprite: usize, weapon: u8, armor: u8, frame: Option<usize>) -> usize {
    let pose = frame.map_or(0, |f| 1 + f % 2);
    gear_cell(sprite, weapon as usize, armor as usize, pose).unwrap_or_else(|| match frame {
        Some(f) => walk_frame(sprite, f),
        None => sprite,
    })
}

/// The sprite a cell is a pose of: a walk frame's mover, the lamplighter for gear, or itself.
fn owner(cell: usize) -> usize {
    match cell {
        GEAR_CELLS.. => PLAYER,
        WALK_CELLS.. => WALK[(cell - WALK_CELLS) / 2].0,
        _ => cell,
    }
}

/// Where the lamplighter wearing this gear in this pose (0 standing, 1 and 2 the strides) is
/// on the sheet. None for the bare kit and for anyone else.
fn gear_cell(sprite: usize, weapon: usize, armor: usize, pose: usize) -> Option<usize> {
    let combo = weapon.min(GEAR_TIERS - 1) * GEAR_TIERS + armor.min(GEAR_TIERS - 1);
    (sprite == PLAYER && combo > 0).then(|| GEAR_CELLS + (combo - 1) * POSES + pose)
}

/// The lamplighter in one pose, with the weapon and armour of those tiers drawn over.
fn geared_rows(weapon: usize, armor: usize, pose: usize) -> Vec<String> {
    let base = HI.iter().find(|(c, _)| *c == PLAYER).map(|(_, rows)| rows).expect("the lamplighter is in HI");
    let mut rows: Vec<String> = match pose {
        0 => base.iter().map(|r| r.to_string()).collect(),
        _ => {
            let (_, frames) = WALK.iter().find(|(c, _)| *c == PLAYER).expect("the lamplighter walks");
            walk_rows(PLAYER, frames[pose - 1]).iter().map(|r| r.to_string()).collect()
        }
    };
    let worn = [
        armor.checked_sub(1).map(|t| &ARMOR_ART[t.min(GEAR_TIERS - 2)]),
        weapon.checked_sub(1).map(|t| &WEAPON_ART[t.min(GEAR_TIERS - 2)]),
    ];
    for art in worn.into_iter().flatten() {
        for (row, over) in rows.iter_mut().zip(art) {
            *row = row.chars().zip(over.chars()).map(|(under, over)| if over == '.' { under } else { over }).collect();
        }
    }
    rows
}

/// A walk frame in full: the mover's sprite with its bottom rows swapped out.
fn walk_rows(cell: usize, bottom: &[&'static str]) -> Vec<&'static str> {
    let base = HI.iter().find(|(c, _)| *c == cell).map(|(_, rows)| rows).expect("walk frames for a sprite not in HI");
    let mut rows = base[..base.len() - bottom.len()].to_vec();
    rows.extend_from_slice(bottom);
    rows
}

fn tint_cell(img: &mut Image, cell: usize, cast: [f32; 3]) {
    for y in 0..T {
        for x in 0..T {
            let px = cell as u32 * T + x;
            let c = img.get_pixel(px, y);
            let tinted = Color::new((c.r * cast[0]).min(1.0), (c.g * cast[1]).min(1.0), (c.b * cast[2]).min(1.0), c.a);
            img.set_pixel(px, y, tinted);
        }
    }
}

/// 8x8 sprites in `palette`, doubled up to fill a cell. New art goes in `HI`.
#[rustfmt::skip]
const ART: [(usize, [&str; 8]); 0] = [];

/// The 16x16 sprites, drawn in `hi_palette` with dark outlines. Creatures and
/// people face right.
#[rustfmt::skip]
static HI: [(usize, [&str; 16]); 75] = [
    // Steps down into the dark.
    (STAIRS, [
        "dddddddddddddddd",
        "dWWWWWWWWWWWWWWd",
        "dgggggggggggggGd",
        "dGGGGGGGGGGGGGdd",
        "ddWWWWWWWWWWWWdd",
        "ddgggggggggggGdd",
        "ddGGGGGGGGGGGddd",
        "dddWWWWWWWWWWddd",
        "dddgggggggggGddd",
        "dddKKKKKKKKKKddd",
        "ddddGGGGGGGGdddd",
        "ddddKKKKKKKKdddd",
        "ddddkkkkkkkkdddd",
        "dddddkkkkkkddddd",
        "dddddkkkkkkddddd",
        "dddddddddddddddd",
    ]),
    // The rope ladder up to town, drawn over floor.
    (STAIRS_UP, [
        "....kn....nk....",
        "....kn....nk....",
        "....knkkkknk....",
        "....knttttnk....",
        "....knkkkknk....",
        "....kn....nk....",
        "....knkkkknk....",
        "....knttttnk....",
        "....knkkkknk....",
        "....kn....nk....",
        "....knkkkknk....",
        "....knttttnk....",
        "....knkkkknk....",
        "....kn....nk....",
        "...ktn....ntk...",
        "...kkk....kkk...",
    ]),
    // Drawn over grass.
    (TREE, [
        "......kkkk......",
        "....kkFFfFkk....",
        "...kFFfffFFFk...",
        "..kFfffFFfFFEk..",
        "..kFffFFFFFFEk..",
        ".kFFFFFfFFFEEEk.",
        ".kFfFFffFFFFEEk.",
        ".kFFFFFFFFFEEEk.",
        "..kEFFFFFEEEEk..",
        "..kEEEFFEEEEEk..",
        "...kkEEEEEEkk...",
        ".....kkNnkk.....",
        "......kNnk......",
        "......kNnk......",
        ".....kNNnnk.....",
        "......kkkk......",
    ]),
    (DOOR, [
        "....kkkkkkkk....",
        "..kkMnnMnnMnkk..",
        ".kMnnMnnMnnMnnk.",
        ".kMnnMnnMnnMnnk.",
        ".kddddddddddddk.",
        ".kMnnMnnMnnMnnk.",
        ".kMnnMnnMnnMnnk.",
        ".kMnnMnnMyyMnnk.",
        ".kMnnMnnMnyMnnk.",
        ".kMnnMnnMnnMnnk.",
        ".kddddddddddddk.",
        ".kMnnMnnMnnMnnk.",
        ".kMnnMnnMnnMnnk.",
        ".kMnnMnnMnnMnnk.",
        ".kMnnMnnMnnMnnk.",
        ".kkkkkkkkkkkkkk.",
    ]),
    // The shop's door, standing open: the leaf swung back against the jamb.
    (OPEN_DOOR, [
        "kkkkkkkkkkkkkkkk",
        "kMnMkkkkkkkkkkkk",
        "kMnMkNNNNNNNNNNN",
        "kMnMkNNNNNNNNNNN",
        "kMnMkN.N.N.N.N.N",
        "kMyMk...........",
        "kMnMk...........",
        "kMnMk...........",
        "kMyMk...........",
        "kMnMk...........",
        "kMnMk...........",
        "kMnMk...........",
        "kMnMk...........",
        "kMnMk...........",
        "kkkkk...........",
        "kMnMk...........",
    ]),
    // Hollowmere Provisions' sign: a board with a potion painted on it,
    // hung on chains from an iron bracket.
    (SHOP_SIGN, [
        "................",
        "kkkkkkkkkkkkkk..",
        "kGGGGGGGGGGGGGk.",
        "kkkkkkkkkkkkkk..",
        "...kGk...kGk....",
        ".kkkkkkkkkkkkk..",
        ".kNnnnnnnnnnNk..",
        ".knnnnkiknnnnk..",
        ".knnnnkiknnnnk..",
        ".knnnkirrknnnk..",
        ".knnkirrrrknnk..",
        ".knnkrrrrRknnk..",
        ".knnnkRRRknnnk..",
        ".kNnnnkkknnnNk..",
        ".kkkkkkkkkkkkk..",
        "................",
    ]),
    // The tavern's sign, The Hollow Mere: a board with a foaming mug painted
    // on it, hung on chains from an iron bracket.
    (TAVERN_SIGN, [
        "................",
        "kkkkkkkkkkkkkk..",
        "kGGGGGGGGGGGGGk.",
        "kkkkkkkkkkkkkk..",
        "...kGk...kGk....",
        ".kkkkkkkkkkkkk..",
        ".kNnnnnnnnnnNk..",
        ".knnkwwwwknnnk..",
        ".knnkyyyykkknk..",
        ".knnkyyyyknknk..",
        ".knnkyyyyknknk..",
        ".knnkyYyykkknk..",
        ".knnkkkkkknnnk..",
        ".kNnnnnnnnnnNk..",
        ".kkkkkkkkkkkkk..",
        "................",
    ]),
    // Bram, who keeps the tavern: bald and moustached, shirtsleeves, a brown
    // vest under a grey apron, a mug in his hand.
    (KEEPER, [
        ".....kkkkk......",
        "....kppppPk.....",
        "...kpppppppk....",
        "..kMkpppppppk...",
        "..kMkpkpppkpk...",
        "..kMkpPpppPpk...",
        "...kMMMMMMMk....",
        "....kkqqqqkk....",
        "...kwwwwwwwwk...",
        "..kwwNwwwwNwwk..",
        ".kpwNWWWWWWNwk..",
        ".kpwNWWWWWWNwkkk",
        "..kkNWWWWWWNkyyk",
        "...kNWWWWWWNkwyk",
        "...kNNWWWWNNkkk.",
        "...kkkkkkkkkk...",
    ]),
    (RAT, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "..........kk.kk.",
        ".........kPGkPGk",
        "......kkkkGGGGGk",
        "...kkGGGGGGGkrGk",
        "..kGGgggGGGGGGPk",
        "...kGGGGGGGGGGkk",
        ".kkkGGGGGGGGGk..",
        "kP.kdGGGGGGGdk..",
        "kP..kkdkkdkkk...",
        ".kPPPkPk.Pk.....",
        "..kkk.k...k.....",
    ]),
    (SLIME, [
        "................",
        "................",
        "................",
        "................",
        ".......kkkk.....",
        ".....kkfffFkk...",
        "....kffzfFFFFk..",
        "...kfffffFFFFFk.",
        "...kfFkFFFFkFEk.",
        "..kFFFkFFFFkFEEk",
        "..kFFFFFFFFFFEEk",
        "kFFFFkkkkkFFEEEk",
        "kFFFFFFFFFFEEEEk",
        "kEFFFFFFFFEEEEQk",
        "..kEEEEEEEEEEQQk",
        "...kkkkkkkkkkkk.",
    ]),
    (GOBLIN, [
        "................",
        "..k..........k..",
        "..kOk.kkkk..kOk.",
        "..kOOkooookkOOk.",
        "...kOooooooooOk.",
        "....kooroorook.W",
        "....kooooooook.w",
        ".....kowwwwok..w",
        "...kkkNNMNNNkkkN",
        "..kokNNMMNNNNkok",
        "..kok.kNNNNk.kok",
        "...kk.kNtNNk..k.",
        ".....kNNNNNNk...",
        ".....kOk..kOk...",
        ".....kOk..kOk...",
        "....kkkk..kkkk..",
    ]),
    (SKELETON, [
        "................",
        ".....kkkkkk.....",
        "....kwwwwwwk....",
        "...kwwwwwwwWk...",
        "...kwkkwwkkWk...",
        "...kwkkwwkkWk...",
        "....kwwkkwWk....",
        ".....kwkwkk.....",
        "..kkwwwwwwwwkk..",
        "..kwkkkwwkkkwk..",
        "..kWkwwwwwwkWk..",
        "..kwkkkwwkkkwk..",
        "..kWkwwwwwwkWk..",
        "..kk.kkwwkk.kk..",
        ".....kwk.kwk....",
        "....kWWk.kWWk...",
    ]),
    (GLOAMWING, [
        "................",
        "................",
        "................",
        ".....k....k.....",
        "kk...kukkuk...kk",
        "kuk..kuuuuk..kuk",
        "kGuk.kruurk.kuGk",
        "kGGukuuuuuukuGGk",
        "kGGGuuuuuuuuGGGk",
        "kGGGGuuuuuuGGGGk",
        "kGGGGkuuuukGGGGk",
        "kGkGGkuuuukGGkGk",
        "kk.kGkkuukkGk.kk",
        "....k.kkkk.k....",
        "................",
        "................",
    ]),
    (CRAGBACK, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "....kkkkkk......",
        "..kkgWgGgWkk....",
        ".kgWGGgGWGGgk...",
        ".kGGgGKGGgGGGkk.",
        "kgGKGGgGGKGGkOOk",
        "kGGGGGGGGGGGkOrk",
        "kdddddddddddkOwk",
        "kKdKdKdKdKdKkkk.",
        ".k.k.k.k.k.k....",
        "................",
        "................",
    ]),
    // A long electric eel in dark water, head to the right, a spark by its eye.
    (EEL, [
        "..............y.",
        "...........X....",
        "................",
        "................",
        "................",
        ".....kkkkk......",
        "....kk111kkkkkkk",
        "...kk12221kk1y1k",
        "...k12333211222k",
        "..kk23kkk322322k",
        "kkk13kk.kk33k33k",
        "k212kk...kkkkkkk",
        "kk2kk...........",
        ".kkk............",
        "................",
        "................",
    ]),
    // A squat, heat-cracked rock creature with a glowing slag-filled maw.
    (SLAGSPITTER, [
        "................",
        "................",
        "................",
        "................",
        "......k.........",
        "...kkkKkkk......",
        "..kKGcGGGGkkkk..",
        ".kGGGxGGKGGGGGk.",
        "kGKGGGxGGGGyGGGk",
        "kGGGKGGGxGGGGxyy",
        "kGGxGGGKGGGGGxcx",
        ".kdddddddddddxxk",
        "..kdddddddkdddk.",
        "...kkkdkkk.kkk..",
        "...kk.kk.kk.....",
        "................",
    ]),
    // A swollen pale crawler with egg-clusters bulging on its back.
    (HOLLOW_MOTHER, [
        "................",
        "................",
        ".....kkk........",
        "..kkkwwwk.......",
        ".kwwwwwwkkk.....",
        ".kwwweeewwwk....",
        ".keewwweeeek....",
        ".keeeeeeeeeek...",
        "keeeeeeeeeeeBkk.",
        "keeeBeeBeeBeUUUk",
        "keeeBeeBeeBUUrrZ",
        ".kBBBBBBBBBUUUUZ",
        "..kBBBBBBBBkZZkk",
        "..kkkBBBBkkkkkkk",
        "..k..kkkk..k....",
        ".k..k..k..k.....",
    ]),
    // A leathery egg-sac with something stirring inside.
    (EGG_SAC, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "......kkkk......",
        ".....keeeek.....",
        "....keeeeewk....",
        "...keZZeeeewk...",
        "...keZeeveeBk...",
        "..keweeVVVeBBk..",
        "...keeeeeZZBk...",
        "...kBBZBBZBBk...",
        "....kBBBBBBk....",
        ".....kBBBBk.....",
        "......kkkk......",
    ]),
    // A fast little pale mite, hatched from a sac.
    (MITE, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "......kkkk......",
        "....kkuuuukk....",
        "..k.kuuGGuurk.k.",
        "..k.kGuuuuGk.k..",
        ".k..k.kkkk.k..k.",
        "k...k......k...k",
        "................",
    ]),
    // A hulking jailer gone bad: a brimmed iron helm with pale eyes in its
    // shadow, a sickly grey scowl, rust-eaten pauldrons over mail, a faded red
    // tabard, a ring of keys at the belt and a shackle-chain hanging from one fist.
    (WARDEN, [
        "....kkkkkkkk....",
        "...kgWgggggGk...",
        "..kkGGGGGGGGkk..",
        ".kddddddddddddk.",
        "...kKXKKKKXKk...",
        "...kZUUZZUUZk...",
        "....kUkkkkUk....",
        ".kIIIJkUUkJIIIk.",
        "kIJIJkRRRRkJIJIk",
        "kJIkdgRrrRgdkJIk",
        "kUkNNNNyNNNNkUUk",
        ".kyYkgRRRRgdk.W.",
        ".kYykdRrrRdgk.g.",
        "....kNNk.kNNk.W.",
        "....kNNk.kNNkWkW",
        "...kkkk..kkkkWWW",
    ]),
    // The great bronze bell hanging from the belfry beam, silent: its mouth is empty.
    (BELL, [
        "kkkkkkkkkkkkkkkk",
        "kNNNNNNNNNNNNNNk",
        "kkkkkkkGGkkkkkkk",
        ".....kkkkkk.....",
        "....kYyyyyAk....",
        "...kYyywyyyAk...",
        "...kYywyyyyAk...",
        "...kYyyyyyyAk...",
        "..kYyyyyyyyyAk..",
        "..kYyyyyyyyyAk..",
        ".kYyyyyyyyyyyAk.",
        "kAAAAAAAAAAAAAAk",
        "kAkkkkkkkkkkkkAk",
        ".kkkkkkkkkkkkkk.",
        "..kkkkkkkkkkkk..",
        "................",
    ]),
    // The same bell with its iron clapper hung again, hanging in its mouth.
    (BELL_RUNG, [
        "kkkkkkkkkkkkkkkk",
        "kNNNNNNNNNNNNNNk",
        "kkkkkkkGGkkkkkkk",
        ".....kkkkkk.....",
        "....kYyyyyAk....",
        "...kYyywyyyAk...",
        "...kYywyyyyAk...",
        "...kYyyyyyyAk...",
        "..kYyyyyyyyyAk..",
        "..kYyyyyyyyyAk..",
        ".kYyyyyyyyyyyAk.",
        "kAAAAAAAAAAAAAAk",
        "kAkkkkkWgkkkkkAk",
        ".kkkkkkWgkkkkkk.",
        "..kkkkWwWgkkkk..",
        "......kggk......",
    ]),
    // The bell's rope, hanging from the bell above, with a woollen grip.
    (BELL_ROPE, [
        "......kttk......",
        "......kStk......",
        "......ktSk......",
        "......kStk......",
        "......ktSk......",
        ".....kkStkk.....",
        ".....krrrrk.....",
        ".....kwwwwk.....",
        ".....krrrrk.....",
        ".....kwwwwk.....",
        ".....krrrrk.....",
        ".....kkStkk.....",
        "......ktSk......",
        "......kStk......",
        ".....kttttk.....",
        "......kkkk......",
    ]),
    // The belfry trapdoor, its lid thrown back, with the ladder going down.
    (HATCH, [
        "..kkkkkkkkkkkk..",
        "..kMnnMnnMnnMk..",
        "..kMnnMnnMnyMk..",
        "..kMnnMnnMnnMk..",
        "..kkkkkkkkkkkk..",
        "..kNNNNNNNNNNk..",
        "..kNknkkkknkNk..",
        "..kNknttttnkNk..",
        "..kNknkkkknkNk..",
        "..kNknkkkknkNk..",
        "..kNknttttnkNk..",
        "..kNknkkkknkNk..",
        "..kNknkkkknkNk..",
        "..kNknttttnkNk..",
        "..kNNNNNNNNNNk..",
        "..kkkkkkkkkkkk..",
    ]),
    // The rope to town, let down a shaft in the ceiling and coiled on the floor.
    (ROPE, [
        "..kkkkkkkkkkkk..",
        ".kNNNNNNNNNNNNk.",
        "..kkkkkttkkkkk..",
        ".......ktSk.....",
        ".......kStk.....",
        "......ktSk......",
        "......kStk......",
        "......kttSk.....",
        ".....kSttttk....",
        "......kStSk.....",
        ".......ktSk.....",
        ".......kStk.....",
        "....kkkktSkkk...",
        "..kkttSttttSttk.",
        ".kSkkkkkkkkkkSk.",
        "..kkttSttSttkk..",
    ]),
    // Hollowmere's old well, with a rope let down from its crossbeam.
    (WELL, [
        "..kk........kk..",
        "..kNkkkkkkkkNk..",
        "..kNnnnnnnnnNk..",
        "..kNkkkttkkkNk..",
        "..kNk..tt..kNk..",
        "..kNk..tt..kNk..",
        "..kNk..tt..kNk..",
        ".kWWWWWttWWWWWk.",
        "kWgGkkkttkkkGgWk",
        "kgGkkkkttkkkkGgk",
        "kgGkkkkttkkkkGgk",
        "kWgGGkkkkkkGGgWk",
        "kgWgWgWgWgWgWgWk",
        "kGgGdGgGdGgGdGgk",
        "kdGdGdGdGdGdGdGk",
        ".kkkkkkkkkkkkkk.",
    ]),
    // The same well before it is drained: water to the brim, and no rope to be seen.
    (WELL_FULL, [
        "..kk........kk..",
        "..kNkkkkkkkkNk..",
        "..kNnnnnnnnnNk..",
        "..kNkkkkkkkkNk..",
        "..kNk......kNk..",
        "..kNk......kNk..",
        "..kNk......kNk..",
        ".kWWWWWWWWWWWWk.",
        "kWgBbbcbbbbbBgWk",
        "kgBbbbbbbcbbbBgk",
        "kgBbcbbbbbbbbBgk",
        "kWgBBbbbbbbBBgWk",
        "kgWgWgWgWgWgWgWk",
        "kGgGdGgGdGgGdGgk",
        "kdGdGdGdGdGdGdGk",
        ".kkkkkkkkkkkkkk.",
    ]),
    // The iron clapper of the great bell.
    (CLAPPER, [
        "................",
        "......kkkk......",
        ".....kGkkGk.....",
        ".....kGkkGk.....",
        "......kGGk......",
        "......kGGk......",
        "......kGGk......",
        "......kGGk......",
        "......kGGk......",
        "......kGGk......",
        ".....kGGGGk.....",
        "....kGgGGgGk....",
        "....kGGGGGGk....",
        "....kdGGGGdk....",
        ".....kddddk.....",
        "......kkkk......",
    ]),
    (POTION, [
        "................",
        "................",
        "......kkkk......",
        "......knnk......",
        ".......kik......",
        ".......kik......",
        ".....kkiikk.....",
        "....kiirrrrk....",
        "...kizrrrrrrk...",
        "...kizrrrrrrk...",
        "...kirrrrrrrk...",
        "...kirrrrrrRk...",
        "....kRrrrrRk....",
        ".....kkkkkk.....",
        "................",
        "................",
    ]),
    (GOLD, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        ".......kkk......",
        "......kzyyk.....",
        "....kkkyyyYkk...",
        "...kzyykYYkzyk..",
        "..kyyYkzyyykYYk.",
        ".kzyyykyyYYkyyk.",
        ".kyYYkzyyyYkYYk.",
        "..kkkkYYYYkkkk..",
        "......kkkk......",
    ]),
    (SWORD, [
        "..............kk",
        ".............kwk",
        "............kwgk",
        "...........kwgk.",
        "..........kwgk..",
        ".........kwgk...",
        "........kwgk....",
        ".......kwgk.....",
        "...kk.kwgk......",
        "...kykkwgk......",
        "....kyywk.......",
        ".....kyyk.......",
        "....kNkkyk......",
        "...kNk..kk......",
        "..kNk...........",
        "..kyk...........",
    ]),
    (ARMOR, [
        "................",
        "..kkkk....kkkk..",
        ".kggggkkkkggggk.",
        "kgwgggGkkGgggwgk",
        "kggggGGGGGGggggk",
        "kgggGGGGGGGGgggk",
        ".kkgGgGggGgGgkk.",
        "..kGgGgGGgGgGk..",
        "..kgGgGggGgGgk..",
        "..kGgGgGGgGgGk..",
        "..kgGgGggGgGgk..",
        "..kGgGgGGgGgGk..",
        "..kyyyyyyyyyyk..",
        "..kGgGgGGgGgGk..",
        "..kkkkkkkkkkkk..",
        "................",
    ]),
    // The lamplighter: hooded and faceless but for the lit cheek, amber scarf,
    // and the lamp-hook held up with its lantern hanging from the tip.
    (PLAYER, [
        ".....kkkk.......",
        "...kkHHHHk..ddd.",
        "..kHHjjjHHk.n.d.",
        ".kHHjhhhhhHkn.d.",
        ".kHhhhqqqhHknmmm",
        ".kHhhqkppkHknmLm",
        ".kHhhqppPpHknmlm",
        ".kHHhhqqpHHknmLm",
        "kAakaaaaaAkpnmmm",
        ".kAkHHaAHHjjn...",
        "..khHHHaHHHkn...",
        "..kNNNtNNNNkn...",
        "..khHHHHHHHkn...",
        "..khhhhhhhhkn...",
        "...kNk..kNk.n...",
        "..kNNk..kNNkn...",
    ]),
    // Mara: red kerchief, braid, plum dress, white apron, coin purse at the hip.
    (SHOPKEEPER, [
        ".....kkkkk......",
        "....krrrrrk.....",
        "...krrrrrrrk....",
        "..kRrrRrrrrrk...",
        ".kRkRRRRRRRRk...",
        ".kk.kNppppppk...",
        "....kNpkppkpk...",
        "....kNppppPpk...",
        "....kNNpqqpk....",
        "...kNkvvvvvvk...",
        "..kNkvwwwwwvvk..",
        "..kpvvwwwwwvpk..",
        "...kvwwwwwwvYk..",
        "...kvwwwwwwvyk..",
        "..kVvvwwwwvvvVk.",
        "..kkkkkkkkkkkkk.",
    ]),
    // Brother Edric: tonsured, white-bearded, in a long habit with a rope belt,
    // carrying the order's records.
    (ELDER, [
        ".....kkkkk......",
        "....kpppppk.....",
        "...kpppppppk....",
        "..kggpppppggk...",
        "..kgpppppppgk...",
        "..kgppkpppkpk...",
        "..kgpppppPppk...",
        "...kgwwwwwwgk...",
        "...kNwwwwwwNk...",
        "..kNMNwwwwNMNk..",
        ".kNMNNMwwMNRRk..",
        ".kpNttttttRRRpk.",
        ".kNMNNMNNNRRRk..",
        ".kNMNNMNNMNNNk..",
        "kNNMNNMNNMNNMNNk",
        "kkkkkkkkkkkkkkkk",
    ]),
    // Captain Hask: steel helm, eyepatch, handlebar moustache, red watch coat
    // with brass epaulettes.
    (GUARD, [
        ".....kkkkk......",
        "....kgwgggk.....",
        "...kgwggggGk....",
        "..kGGGGGGGGGk...",
        "...kpkpppkkpk...",
        "..wkppppppPkw...",
        "..kwwwwwwwwwwk..",
        "....kqpppqk.....",
        "..kyyrrrrrryyk..",
        ".kyyrrrrrrrryyk.",
        ".kpkrrryrrrrkpk.",
        "...kkrryrrrkk...",
        "....kNNNtNNk....",
        "....kddkkddk....",
        "....kddk.kddk...",
        "...kkkkk.kkkkk..",
    ]),
    // Pell: broad straw hat, rosy cheeks, a stalk of wheat, blue overalls.
    (VILLAGER, [
        "......kkkk......",
        ".....kssssk.....",
        ".....kSnnSk.....",
        ".kkkkssssssskkk.",
        "kssssssssssssssk",
        ".kkkkkkkkkkkkkk.",
        "....kpkppkpk....",
        "....kPppppPks...",
        "....kppqppkss...",
        "...kwbwwwwbwk...",
        "..kwkbbbbbbkwk..",
        "..kpkbbybbbkpk..",
        "....kbbbbbbk....",
        "....kbbk.kbbk...",
        "...kNNNk.kNNNk..",
        "...kkkkk.kkkkk..",
    ]),
    // Wren: small, copper-haired, holding up something shiny.
    (CHILD, [
        "................",
        "............z...",
        "......kCk..kyyk.",
        "....kkCCkk.kyzk.",
        "...kCCCCCCk.kpk.",
        "..kCCCCCCCCkkTk.",
        "..kCpppppppkTk..",
        "..kCppkppkpkTk..",
        "..kCpPpppPpkTk..",
        "...kpppqpkkTk...",
        "...kTTTTTTTk....",
        "..kTTTnTTTTk....",
        "..kpTTTTTTk.....",
        "...kTTTTTTk.....",
        "....kNk.kNk.....",
        "...kNNk.kNNk....",
    ]),
    // A woodcutter: bald, brown-bearded, in a green jerkin, axe in hand.
    (WOODCUTTER, [
        "................",
        ".....kkkkk......",
        "....kpppppk.....",
        "...kppppppPk....",
        "...kpkppkppk....",
        "...kNpppppNk.kkk",
        "...kNNNNNNNkkGgk",
        "....kNNNNNk.kGGk",
        "...kFFEFFFFkknkk",
        "..kFFFEFFFFFkn..",
        "..kpkFEFFFkpkn..",
        "....kFENNNNk.n..",
        "....kFFFFFFk.n..",
        "....kddkkddk.n..",
        "....kNNk.kNNk...",
        "...kkkkk.kkkkk..",
    ]),
    // A washerwoman: green headscarf, blue dress and apron, a basket of linen on her hip.
    (WASHERWOMAN, [
        "................",
        ".....kkkkk......",
        "....kfffffk.....",
        "...kfFfffffk....",
        "...kFpkppkpk....",
        "...kFppppPpk....",
        "....kkpqqpk.....",
        "...kjjjjjjjk....",
        "..kjjwwwwwjjk...",
        "..kpjwwwwwjkkkk.",
        "...kjwwwwwkSwwSk",
        "...kjwwwwwkSsSSk",
        "..kjjjjjjjjkkkk.",
        "..kHjjjjjjjHk...",
        "...kNk..kNk.....",
        "..kkkk..kkkk....",
    ]),
    // One of Pell's sheep.
    (SHEEP, [
        "................",
        "................",
        "................",
        "................",
        "....kkkkkkk.....",
        "...kwwWwwwwk....",
        "..kwWwwwWwwwkkk.",
        ".kwwwwwwwwwkdddk",
        ".kWwwWwwwwwkdkdk",
        ".kwwwwwWwwWkdddk",
        ".kwWwwwwwwwkkdk.",
        "..kwwWwwWwwk.k..",
        "...kkkkkkkkk....",
        "...kdk..kdk.....",
        "...kdk..kdk.....",
        "...kk...kk......",
    ]),
    // A skull lying on the floor.
    (SKULL, [
        "................",
        "................",
        "................",
        "................",
        "......kkkk......",
        "....kkeeeekk....",
        "...keeeeeeeek...",
        "...keeeeeeeBk...",
        "...kekkeekkBk...",
        "...kekkeekkBk...",
        "...keeekkeeBk...",
        "....kBeeeeBk....",
        ".....keBeBk.....",
        ".....kkkkkk.....",
        "................",
        "................",
    ]),
    // A long bone with knobbed ends.
    (BONE, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "...kk......kk...",
        "..keek....keek..",
        "..keeekkkkeeBk..",
        "...keeeeeeeBk...",
        "...keeeeeeBBk...",
        "..keeBkkkkeBBk..",
        "..kBBk....kBBk..",
        "...kk......kk...",
        "................",
        "................",
        "................",
    ]),
    // The same bone lying aslant.
    (BONE_SLANT, [
        "................",
        "..........kk....",
        ".........keek...",
        ".........keeek..",
        ".........keeeek.",
        "........keBkeBk.",
        ".......keBk.kk..",
        "......keBk......",
        ".....keBk.......",
        "..kkkeBk........",
        ".keeeBk.........",
        ".keeBBk.........",
        "..keBk..........",
        "...kBk..........",
        "....k...........",
        "................",
    ]),
    // A crack glowing from below. It lights itself; see `render::draw_decor`.
    (CRACK, [
        "................",
        "................",
        "................",
        "................",
        "........ccx.....",
        ".......cxx......",
        ".ccx..cx........",
        ".xxcccx.........",
        "...xxxcx...cx...",
        "......cx...cx...",
        "......xccccx....",
        ".......xxxxccx..",
        "...........xxcx.",
        ".............x..",
        "................",
        "................",
    ]),
    // A grave slab set into the floor, a cross cut in it and a line of letters.
    (SLAB, [
        "................",
        "..kkkkkkkkkkkk..",
        "..kWWWWWWWWWWk..",
        "..kWggggggggGk..",
        "..kWgggddgggGk..",
        "..kWgddddddgGk..",
        "..kWgggddgggGk..",
        "..kWgggddgggGk..",
        "..kWgggddgggGk..",
        "..kWggggggggGk..",
        "..kWgdgddgdgGk..",
        "..kWggggggggGk..",
        "..kWgddgdgdgGk..",
        "..kgGGGGGGGGGk..",
        "..kkkkkkkkkkkk..",
        "................",
    ]),
    // A worn red runner. It tiles side to side, so a row of them is one rug; `Form::Flat` turns it for a column.
    (RUG, [
        "................",
        "................",
        "................",
        "RRRRRRRRRRRRRRRR",
        "yRyRyRyRyRyRyRyR",
        "RRRRRRRRRRRRRRRR",
        "rrrRrrrrrrrRrrrr",
        "rrRyRrrrrrRyRrrr",
        "rRyyyRrrrRyyyRrr",
        "rrRyRrrrrrRyRrrr",
        "rrrRrrrrrrrRrrrr",
        "RRRRRRRRRRRRRRRR",
        "yRyRyRyRyRyRyRyR",
        "RRRRRRRRRRRRRRRR",
        "................",
        "................",
    ]),
    // Three candles burnt down to different heights in a pool of wax.
    (CANDLES, [
        "................",
        "....l...........",
        "...lLl..........",
        "...yLy......l...",
        "....k......lLl..",
        "...kwk.....yLy..",
        "...kwWk.....k...",
        "...kwWk..l.kwk..",
        "...kwWk.lLlkwWk.",
        "...kwWk.yLykwWk.",
        "...kwWk..k.kwWk.",
        "...kwWk.kwkkwWk.",
        "...kwWk.kwWkwWk.",
        "..kWwwWkkwWkwWWk",
        "..kkkkkkkkkkkkkk",
        "................",
    ]),
    // Cobwebs strung across a room's top-left corner.
    (COBWEB, [
        "WWWWWWWgggggggg.",
        "WWWWW...g...g...",
        "WWW.WWW.g...g...",
        "WW.WW.ggg...g...",
        "WWWWW..ggggg....",
        "W.W..g.g...gg...",
        "W.Wg..g...g.....",
        "g..ggg.g..g.....",
        "ggggg...gg......",
        "g...g...gg......",
        "g...g.gg........",
        "g...gg..........",
        "gggg.g..........",
        "g...............",
        "g...............",
        "................",
    ]),
    // Stones fallen from the vault.
    (RUBBLE, [
        "................",
        "................",
        "................",
        "..........kk....",
        ".........kgGk...",
        "..kk.....kGdk...",
        ".kgGk.....kk....",
        ".kGGdk..........",
        "..kdk....kkk....",
        "........kgggk...",
        "...kk..kggGGdk..",
        "..kgGk.kgGGddk..",
        "..kGdk..kdddk...",
        "...kk....kkk....",
        "................",
        "................",
    ]),
    // Pale cave mushrooms.
    (MUSHROOMS, [
        "................",
        "................",
        "................",
        "................",
        "........kkkk....",
        ".......kuwwuk...",
        "......kuwuuuuk..",
        "..kkk.kkkkkkkk..",
        ".kuwuk...kek....",
        "kuuuuuk..kek....",
        "kkkkkkk..kek....",
        "..kek...kkek....",
        "..kek..kuuk.....",
        "..kek..kkkk.....",
        "..kek...kek.....",
        "..kkk...kkk.....",
    ]),
    // The abbey's banner, its bell worked in gold, hung on a wall.
    (BANNER, [
        "..kkkkkkkkkkkk..",
        "..knnnnnnnnnnk..",
        "...kvvvvvvvvk...",
        "...kvvvvvvvVk...",
        "...kvvvyyvvVk...",
        "...kvvyyyyvVk...",
        "...kvvyyyyvVk...",
        "...kvyyyyyyVk...",
        "...kvvvYYvvVk...",
        "...kvvvvvvvVk...",
        "...kvvvvvvvVk...",
        "...kvvvvvvvVk...",
        "...kvvvVkvvVk...",
        "...kvvVk.kvVk...",
        "...kvVk...kVk...",
        "...kkk.....kk...",
    ]),
    // A shelf cut into the wall, stacked with skulls.
    (SHELF, [
        "................",
        ".kkkkkkkkkkkkkk.",
        ".kKKKKKKKKKKKKk.",
        ".kKkkkkKKkkkkKk.",
        ".kkeeeekkeeeekk.",
        ".keekkeekekkeek.",
        ".keekkeekekkeBk.",
        ".kkeeeBkkkeeBkk.",
        ".kKkeBkKKkeBkKk.",
        ".kgggggggggggGk.",
        ".kGGGGGGGGGGGdk.",
        ".kKkkkkKKkkkkKk.",
        ".kkeeeekkeeeekk.",
        ".keekkeekekkeBk.",
        ".kkeeeBkkkeeBkk.",
        ".kkkkkkkkkkkkkk.",
    ]),
    // Rat-bone charm: a small bone hung on a cord.
    (CHARM, [
        "................",
        "......kkkk......",
        ".....kttttk.....",
        "....kt....tk....",
        "....kt....tk....",
        ".....kt..tk.....",
        "......kttk......",
        "....kkkttkkk....",
        "...keeekkeeek...",
        "...keeeeeeeek...",
        "....kkkeBkkk....",
        ".....keeBek.....",
        ".....keeBek.....",
        "....kkkeBkkk....",
        "...keeBeeeBeek..",
        "...kkkkkkkkkkk..",
    ]),
    // The Warden's ring of keys, rust-eaten iron.
    (KEYS, [
        "................",
        ".....kkkkkk.....",
        "....kIIIIIIk....",
        "...kIkkkkkkIk...",
        "...kIk....kIk...",
        "...kIk....kIk...",
        "...kJIk..kIJk...",
        "....kkIkkIkk....",
        "..kkk.kIIk.kkk..",
        ".kIIIk.kJk.kIIk.",
        ".kIkIk.kIk.kIkk.",
        ".kIIIk.kIk.kIIk.",
        "..kkk..kIIk.kIk.",
        ".......kIk..kIk.",
        ".......kJIk.kJk.",
        "........kkk..kk.",
    ]),
    // Clover's collar: a worn leather strap with a brass buckle and tag.
    (COLLAR, [
        "................",
        "................",
        "................",
        "....kkkkkkkk....",
        "..kkMMMMMMMMkk..",
        ".kMMnnnnnnnnMMk.",
        ".kMnkkkkkkkknMk.",
        ".kMnk......knMk.",
        ".kMnk......knMk.",
        ".kMnkk.yy.kknMk.",
        "..kMnkkkykknMk..",
        "...kMMnkYkMMk...",
        "....kkkkYYkk....",
        ".........Yk.....",
        "..........k.....",
        "................",
    ]),
    // Pell's lucky fleece: a tuft of wool tied with red thread.
    (FLEECE, [
        "................",
        "................",
        "......kkkk......",
        "....kkWwwWkk....",
        "...kWwwwwwwWk...",
        "..kWwwWwwwwwWk..",
        "..kwwwwwwWwwwk..",
        "..kWwWwrrwwwWk..",
        "..kwwwwrRwwWwk..",
        "..kWwwWwrwwwwk..",
        "...kWwwwwwWwk...",
        "...kWwWwwwwWk...",
        "....kgWwwWgk....",
        ".....kkgGkk.....",
        ".......kk.......",
        "................",
    ]),
    // Wick-ash: a little heap of ash around a burnt wick, one ember still glowing.
    (ASH, [
        "................",
        "................",
        "................",
        ".........kk.....",
        "........kxLk....",
        ".......kkxxk....",
        "........kNk.....",
        "........kNk.....",
        ".....kkkkNkkk...",
        "....kgWggNgGGk..",
        "...kgWWgGgGGGdk.",
        "..kWWgGGgGGdGdk.",
        "..kgGGdGgGdGddk.",
        "...kddGdGddddk..",
        "....kkkkkkkkk...",
        "................",
    ]),
    // Well-bucket: a stave bucket on a rope handle, full of well-water.
    (BUCKET, [
        "................",
        ".....kttttk.....",
        "....kt....tk....",
        "...kt......tk...",
        "..kkkkkkkkkkkk..",
        "..kMbiibbiibMk..",
        "..kMMMMMMMMMMk..",
        "..knMnMnMnMnMk..",
        "..kGGGGGGGGGGk..",
        "..knMnMnMnMnMk..",
        "..knMnMnMnMnMk..",
        "..kGGGGGGGGGGk..",
        "...kMnMnMnMnk...",
        "....kkkkkkkk....",
        "................",
        "................",
    ]),
    // Nave ribbon: a red cloth tied in a bow, its tails frayed.
    (RIBBON, [
        "................",
        "................",
        "..kkkk....kkkk..",
        ".krrrrkkkkrrrrk.",
        ".krRrrrkRkrrRrk.",
        ".krrrrrkRkrrrrk.",
        "..kkrrrkRkrrkk..",
        "....kkkkRkkkk...",
        ".....krRRrk.....",
        ".....krrRrk.....",
        "....krrk..krrk..",
        "....krRk..kRrk..",
        "....krrk..krrk..",
        "....kRrk..kRrk..",
        ".....kk....kk...",
        "................",
    ]),
    // Headsman's whetstone: a dark block worn hollow, its face streaked red.
    (WHETSTONE, [
        "................",
        "................",
        "..........kkk...",
        "........kkGgGk..",
        "......kkGgWggk..",
        "....kkGgWgrgGk..",
        "..kkGgWggrRgdk..",
        ".kGgWggrrRgdKk..",
        ".kgggrrRggdKKk..",
        ".kdgrRggddKKk...",
        ".kKddgddKKkk....",
        ".kKKddKKkk......",
        "..kKKKkk........",
        "...kkk..........",
        "................",
        "................",
    ]),
    // Grave-tallow: a squat, sallow candle burning with a sickly green flame.
    (TALLOW, [
        "................",
        ".......k........",
        "......kfk.......",
        "......kfFk......",
        ".....kflfk......",
        ".....kflFk......",
        "......kfk.......",
        "......kNk.......",
        "....kkeNekk.....",
        "...keeeeeeBk....",
        "...keBeeeeBk....",
        "...keBeeBeBk....",
        "...keeeeBBBk....",
        "..keeeeeeBBBk...",
        "..kBBeBBBBBBk...",
        "...kkkkkkkkk....",
    ]),
    // Cracked lens: a round lamp glass in a tarnished rim, split by a bright crack.
    (LENS, [
        "................",
        ".....kkkkkk.....",
        "...kkmmmmmmkk...",
        "..kmmLLaaaammk..",
        "..kmLlLaakaamk..",
        ".kmLlLaakzaaAmk.",
        ".kmLLaakzaaaAmk.",
        ".kmLaaakzkaaAmk.",
        ".kmaaaaakzkaAmk.",
        ".kmaaaakzaakAmk.",
        ".kmaaakzaaaaAmk.",
        "..kmaakaaaaAmk..",
        "..kmmAAAAAAmmk..",
        "...kkmmmmmmkk...",
        ".....kkkkkk.....",
        "................",
    ]),
    // One of the dead, wound in his sheet from the head down and tied at neck and waist.
    (RESTLESS, [
        "......kkkkk.....",
        ".....keeeeek....",
        "....keBeeeeBk...",
        "....kekkekkBk...",
        "....kekkekkek...",
        "....kBeeeeeBk...",
        "..kkkkBkkekk....",
        ".keeeettttkk....",
        ".keBeeeeeeeek...",
        "kekkeBBeeeBeek..",
        "kek.keeeBBekek..",
        "kUk.kttttttkUk..",
        "kUk.keeeeeBkUk..",
        ".k..keBeeek.k...",
        "...keeBkkeek....",
        "...kUUk.kUUUk...",
    ]),
    // The same, lying where he was struck down.
    (RESTLESS_FALLEN, [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "...kkkk.........",
        "..keeeekkkkkkk..",
        ".keBkkeeeBeeeekk",
        ".kBekkeBetteeBUk",
        ".kBeeeBeetteBBUk",
        "..kkkkkkkkkkkkk.",
    ]),
    // A name cut in a slab of pale stone, the letters picked out in old gilt.
    (NAME_STONE, [
        "................",
        "................",
        "................",
        ".kkkkkkkkkkkkkk.",
        ".kgggggggggggGk.",
        ".kgyygygyygyyGk.",
        ".kgygygygygygGk.",
        ".kgggggggggggGk.",
        ".kgygyyyggyygGk.",
        ".kgyyygygyygyGk.",
        ".kgggggggggggGk.",
        ".kGGGGGGGGGGGdk.",
        ".kkkkkkkkkkkkkk.",
        "................",
        "................",
        "................",
    ]),
    (WARDEN_KEY, [
        "................",
        "................",
        "....kkkk........",
        "...kyyyyk.......",
        "...ky..yk.......",
        "...ky..yk.......",
        "...kyyyykkkkkkk.",
        "....kyyyyyyyyyk.",
        ".....kkkkkyykyk.",
        "..........kykyk.",
        "..........kkkkk.",
        "................",
        "................",
        "................",
        "................",
        "................",
    ]),
    (GRATE, [
        "................",
        ".kkkkkkkkkkkkkk.",
        ".kgggggggggggGk.",
        ".kgk.kg.kg.kgGk.",
        ".kgk.kg.kg.kgGk.",
        ".kgk.kg.kg.kgGk.",
        ".kgkkkgkkgkkgGk.",
        ".kggggggggggggk.",
        ".kgk.kg.kg.kgGk.",
        ".kgk.kg.kg.kgGk.",
        ".kgk.kg.kg.kgGk.",
        ".kgk.kg.kg.kgGk.",
        ".kgk.kg.kg.kgGk.",
        ".kGGGGGGGGGGGGk.",
        ".kkkkkkkkkkkkkk.",
        "................",
    ]),
    (SLUICE_WHEEL, [
        "................",
        ".....kkkkkk.....",
        "...kkgggggGkk...",
        "..kggkkkkkkgGk..",
        "..kgk.kgk..kGk..",
        ".kgk..kgk...kGk.",
        ".kgkkkkgkkkkkGk.",
        ".kgggggyygggggk.",
        ".kgkkkkgkkkkkGk.",
        ".kgk..kgk...kGk.",
        "..kgk.kgk..kGk..",
        "..kgGkkkkkkGGk..",
        "...kkGGGGGGkk...",
        ".....kkkkkk.....",
        "................",
        "................",
    ]),
    // Ember oil: the flask every lamp oil comes in, filled with its own colour.
    (OIL_EMBER, [
        "................",
        "......kkkk......",
        "......kMNk......",
        "......kMNk......",
        ".....kkkkkk.....",
        "......kiGk......",
        ".....kiGGdk.....",
        "....kiGGGGdk....",
        "...kiLLLaaxdk...",
        "...kiLLaaxxdk...",
        "...kiLaaaxxdk...",
        "...kiLaaxxxdk...",
        "...kGaaxxxxdk...",
        "....kGxxxxdk....",
        ".....kkkkkk.....",
        "................",
    ]),
    // Frost oil: the flask every lamp oil comes in, filled with its own colour.
    (OIL_FROST, [
        "................",
        "......kkkk......",
        "......kMNk......",
        "......kMNk......",
        ".....kkkkkk.....",
        "......kiGk......",
        ".....kiGGdk.....",
        "....kiGGGGdk....",
        "...killliibdk...",
        "...killiibbdk...",
        "...kiliiibbdk...",
        "...kiliibbbdk...",
        "...kGiibbbbdk...",
        "....kGbbbbdk....",
        ".....kkkkkk.....",
        "................",
    ]),
    // Storm oil: the flask every lamp oil comes in, filled with its own colour.
    (OIL_STORM, [
        "................",
        "......kkkk......",
        "......kMNk......",
        "......kMNk......",
        ".....kkkkkk.....",
        "......kiGk......",
        ".....kiGGdk.....",
        "....kiGGGGdk....",
        "...killlLLydk...",
        "...killLLyydk...",
        "...kilLLLyydk...",
        "...kilLLyyydk...",
        "...kGLLyyyydk...",
        "....kGyyyydk....",
        ".....kkkkkk.....",
        "................",
    ]),
    // Grave oil: the flask every lamp oil comes in, filled with its own colour.
    (OIL_GRAVE, [
        "................",
        "......kkkk......",
        "......kMNk......",
        "......kMNk......",
        ".....kkkkkk.....",
        "......kiGk......",
        ".....kiGGdk.....",
        "....kiGGGGdk....",
        "...kiXXXffFdk...",
        "...kiXXffFFdk...",
        "...kiXfffFFdk...",
        "...kiXffFFFdk...",
        "...kGffFFFFdk...",
        "....kGFFFFdk....",
        ".....kkkkkk.....",
        "................",
    ]),
    // Cracks running through a wall face, over the brick.
    (WALL_CRACK, [
        "................",
        "................",
        "...........k....",
        "..........kd....",
        ".........kd.....",
        "........kd......",
        "........kk......",
        ".......kd.......",
        "......kdk.......",
        "......kk........",
        ".....kd.........",
        "....kdk.........",
        "....kk..........",
        "................",
        "................",
        "................",
    ]),
    // The same wall once it has been struck: wider cracks, chips and fallen grit.
    (WALL_CRACKED, [
        "................",
        "......k....k....",
        "....k.kk..kk....",
        "....kk.kkkdk.k..",
        ".....kkkkkd.kk..",
        "...k..kkdkkk....",
        "...kkkkkdkk.....",
        "....kddkkd.k....",
        "..k.kkdkkk.kk...",
        "..kkkkkdkk.kd...",
        "...kdkkk.k.k....",
        "..kkdkd.kkkk....",
        "...kkkk..kdk....",
        "....k..k..k.....",
        "......G..g.G....",
        ".....gGgG.gGg...",
    ]),
];

fn wood_floor(img: &mut Image, cell: usize, rng: &mut Rng) {
    let base = rgb(96, 66, 42);
    for y in 0..T {
        for x in 0..T {
            // Planks four pixels tall with staggered ends, a little grain and nails.
            let row = y / 4;
            let end = (x + row * 5) % T;
            let c = if y % 4 == 3 || end == 0 {
                shade(base, -0.35)
            } else if y % 4 == 0 {
                shade(noisy(base, rng, 0.08), 0.1)
            } else if (end == 2 || end == T - 2) && y % 4 == 1 {
                rgb(58, 52, 50)
            } else if rng.f32() < 0.12 {
                shade(base, -0.15)
            } else {
                noisy(base, rng, 0.1)
            };
            put(img, cell, x, y, c);
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn shade(c: Color, amt: f32) -> Color {
    let k = 1.0 + amt;
    Color::new((c.r * k).clamp(0.0, 1.0), (c.g * k).clamp(0.0, 1.0), (c.b * k).clamp(0.0, 1.0), c.a)
}

fn noisy(c: Color, rng: &mut Rng, amt: f32) -> Color {
    shade(c, (rng.f32() - 0.5) * amt)
}

fn put(img: &mut Image, cell: usize, x: u32, y: u32, c: Color) {
    img.set_pixel(cell as u32 * T + x, y, c);
}

fn plain(img: &mut Image, cell: usize, rng: &mut Rng, base: Color, amt: f32) {
    for y in 0..T {
        for x in 0..T {
            let c = noisy(base, rng, amt);
            put(img, cell, x, y, c);
        }
    }
}

fn stone_floor(img: &mut Image, cell: usize, rng: &mut Rng, variant: usize) {
    let base = rgb(56, 52, 64);
    for y in 0..T {
        for x in 0..T {
            let n = rng.f32();
            let mut c = noisy(base, rng, 0.08);
            if n < 0.04 {
                c = shade(base, 0.16);
            } else if n < 0.08 {
                c = shade(base, -0.16);
            }
            // Variants split the cell into one, two or three flagstones.
            let split_h = variant >= 1 && y == T / 2 - 1;
            let split_v = variant == 2 && y >= T / 2 && x == T / 2 - 1;
            // Seams on the bottom/right of each stone, a light bevel on the top/left.
            if x == T - 1 || y == T - 1 || split_h || split_v {
                c = shade(base, -0.32);
            } else if x == 0 || y == 0 || (variant >= 1 && y == T / 2) || (variant == 2 && y > T / 2 && x == T / 2) {
                c = shade(c, 0.1);
            }
            put(img, cell, x, y, c);
        }
    }
    if variant == 3 {
        // A crack wandering across the stone.
        let (mut x, mut y) = (3, 4);
        while x < T - 3 && y < T - 2 {
            put(img, cell, x, y, shade(base, -0.38));
            if rng.f32() < 0.6 {
                x += 1;
            } else {
                y += 1;
            }
        }
    }
}

fn dirt_floor(img: &mut Image, cell: usize, rng: &mut Rng) {
    let base = rgb(62, 49, 40);
    plain(img, cell, rng, base, 0.14);
    for _ in 0..12 {
        let (x, y) = (rng.range(0, T as i32) as u32, rng.range(0, T as i32) as u32);
        put(img, cell, x, y, shade(base, -0.25));
    }
    // Pebbles: a lit top, a body and a shadow underneath.
    for _ in 0..rng.range(2, 6) {
        let x = rng.range(0, T as i32 - 1) as u32;
        let y = rng.range(0, T as i32 - 2) as u32;
        put(img, cell, x, y, rgb(112, 96, 78));
        put(img, cell, x + 1, y, rgb(90, 76, 62));
        put(img, cell, x, y + 1, shade(base, -0.35));
        put(img, cell, x + 1, y + 1, shade(base, -0.35));
    }
}

fn brick_face(img: &mut Image, cell: usize, rng: &mut Rng) {
    let brick = rgb(104, 92, 108);
    let mortar = rgb(52, 46, 58);
    for y in 0..T {
        for x in 0..T {
            // Bricks eight wide and four tall, every other row offset by half.
            let (row, ly) = (y / 4, y % 4);
            let lx = (x + row * 4) % 8;
            let c = if ly == 3 || lx == 7 {
                mortar
            } else if ly == 0 {
                shade(brick, 0.15)
            } else if ly == 2 || lx == 6 {
                shade(noisy(brick, rng, 0.08), -0.1)
            } else {
                noisy(brick, rng, 0.1)
            };
            put(img, cell, x, y, c);
        }
    }
}

fn rock_face(img: &mut Image, cell: usize, rng: &mut Rng) {
    let base = rgb(96, 74, 58);
    for y in 0..T {
        for x in 0..T {
            let mut c = noisy(base, rng, 0.16);
            if y < 2 {
                c = shade(c, 0.25);
            } else if y >= T - 2 {
                c = shade(c, -0.35);
            }
            put(img, cell, x, y, c);
        }
    }
    // Crevices, each with a lit lip above it.
    for _ in 0..5 {
        let x = rng.range(1, T as i32 - 3) as u32;
        let y = rng.range(3, T as i32 - 3) as u32;
        for dx in 0..rng.range(2, 4) as u32 {
            put(img, cell, x + dx, y, shade(base, -0.45));
            put(img, cell, x + dx, y - 1, shade(base, 0.12));
        }
    }
}

fn grass(img: &mut Image, cell: usize, rng: &mut Rng) {
    plain(img, cell, rng, rgb(40, 62, 36), 0.15);
    // Blades two or three pixels tall with lighter tips.
    for _ in 0..14 {
        let x = rng.range(0, T as i32) as u32;
        let y = rng.range(3, T as i32) as u32;
        put(img, cell, x, y, rgb(60, 92, 48));
        put(img, cell, x, y - 1, rgb(78, 118, 58));
        if rng.f32() < 0.5 {
            put(img, cell, x, y - 2, rgb(108, 152, 72));
        }
    }
    if rng.f32() < 0.5 {
        let (x, y) = (rng.range(1, T as i32 - 1) as u32, rng.range(1, T as i32 - 1) as u32);
        put(img, cell, x, y, rgb(232, 220, 150));
    }
}

fn water(img: &mut Image, cell: usize, frame: u32) {
    let base = rgb(34, 60, 108);
    let crest = rgb(78, 118, 176);
    for y in 0..T {
        for x in 0..T {
            let c = if y % 4 == 1 && (x + frame * 3 + (y / 4) * 5) % 8 < 3 {
                crest
            } else if y % 4 == 2 && (x + frame * 3 + (y / 4) * 5) % 8 < 3 {
                shade(base, -0.12)
            } else if (x + y + frame).is_multiple_of(7) {
                shade(base, 0.12)
            } else {
                base
            };
            put(img, cell, x, y, c);
        }
    }
}

fn palette(ch: char) -> Option<Color> {
    Some(match ch {
        'k' => rgb(16, 14, 20),
        'w' => rgb(236, 236, 230),
        'g' => rgb(150, 150, 160),
        'd' => rgb(80, 80, 92),
        'r' => rgb(214, 56, 56),
        'o' => rgb(230, 140, 50),
        'y' => rgb(250, 214, 80),
        'G' => rgb(100, 200, 90),
        'D' => rgb(40, 110, 60),
        'b' => rgb(70, 120, 220),
        'B' => rgb(40, 60, 130),
        'p' => rgb(240, 190, 150),
        'n' => rgb(140, 90, 50),
        'c' => rgb(170, 220, 240),
        _ => return None,
    })
}

/// Colours for `HI`: outline, greys, skin, cloth, metals and the lantern.
pub fn hi_palette(ch: char) -> Option<Color> {
    Some(match ch {
        'k' => rgb(22, 18, 26), // Outline.
        'w' => rgb(236, 232, 220),
        'W' => rgb(196, 192, 186),
        'g' => rgb(150, 152, 162),
        'G' => rgb(108, 110, 124),
        'd' => rgb(84, 84, 96),
        'p' => rgb(240, 190, 150),
        'q' => rgb(204, 142, 110), // Skin in shadow.
        'P' => rgb(232, 128, 112), // Rosy cheeks.
        'n' => rgb(132, 88, 52),
        'N' => rgb(82, 54, 40),
        'M' => rgb(106, 70, 46),
        't' => rgb(196, 168, 110), // Rope.
        's' => rgb(230, 202, 116), // Straw.
        'S' => rgb(186, 150, 76),
        'r' => rgb(200, 52, 48),
        'R' => rgb(140, 34, 40),
        'y' => rgb(240, 196, 70),
        'Y' => rgb(196, 140, 40),
        'v' => rgb(120, 58, 108),
        'V' => rgb(84, 38, 78),
        'b' => rgb(70, 112, 196),
        'C' => rgb(204, 100, 44), // Copper hair.
        'T' => rgb(60, 136, 122),
        'h' => rgb(30, 46, 60), // Hood and cloak.
        'H' => rgb(52, 84, 102),
        'j' => rgb(74, 118, 136),
        'a' => rgb(236, 150, 52), // Amber scarf.
        'A' => rgb(186, 100, 36),
        'm' => rgb(150, 112, 56), // Lantern frame.
        'L' => rgb(255, 232, 140),
        'l' => rgb(255, 250, 214),
        'f' => rgb(128, 204, 96), // Leaves and slime.
        'F' => rgb(76, 156, 70),
        'E' => rgb(40, 104, 58),
        'Q' => rgb(24, 64, 42),
        'o' => rgb(160, 176, 84), // Goblin skin.
        'O' => rgb(108, 124, 52),
        'i' => rgb(176, 220, 244), // Glass.
        'z' => rgb(255, 246, 190), // Glint.
        'u' => rgb(176, 168, 190), // Gloamwing fur.
        'X' => rgb(196, 246, 236), // The Warden's eyes.
        'K' => rgb(50, 46, 56),    // Stone shell.
        'e' => rgb(214, 204, 176), // Old bone.
        'B' => rgb(150, 138, 112),
        'c' => rgb(255, 214, 140), // Glowing crack.
        'x' => rgb(236, 100, 38),
        'I' => rgb(150, 78, 44), // Rusted iron.
        'J' => rgb(98, 52, 36),
        'U' => rgb(146, 154, 128), // Sickly grey skin.
        'Z' => rgb(104, 112, 92),
        '1' => rgb(34, 78, 96), // Eel back, flank and belly.
        '2' => rgb(58, 128, 142),
        '3' => rgb(168, 214, 200),
        _ => return None,
    })
}

/// Walk frames for everyone who moves about: two strides each, written as the
/// bottom rows of the sprite they replace (legs, a hem, or a slime's whole
/// body). Between them the sprite itself stands in as the passing pose.
#[rustfmt::skip]
const WALK: [(usize, [&[&str]; 2]); 18] = [
    // The lamplighter's strides are drawn from the face down. The lantern hangs a pixel lower on its chain, which
    // holds it level while the figure rises (see `stride_lift`), and the scarf's tail and the cloak's hem trail.
    (PLAYER, [&[
        ".kHhhqkppkHkn.d.",
        ".kHhhqppPpHknmmm",
        ".kHhhqppPpHknmLm",
        "kAHHhhqqpHHknmlm",
        "kaakaaaaaAkpnmLm",
        "..kkHHaAHHjjnmmm",
        "..khHHHaHHHkn...",
        "..kNNNtNNNNkn...",
        ".khHHHHHHHHkn...",
        ".khhhhhhhhhkn...",
        "..kNNk..kNk.n...",
        "........kNNkn...",
    ], &[
        ".kHhhqkppkHkn.d.",
        ".kHhhqppPpHknmmm",
        ".kHhhqppPpHknmLm",
        ".kHHhhqqpHHknmlm",
        "kAakaaaaaAkpnmLm",
        ".kAkHHaAHHjjnmmm",
        "..khHHHaHHHkn...",
        "..kNNNtNNNNkn...",
        "..khHHHHHHHkn...",
        ".khhhhhhhhhkn...",
        "...kNk...kNNk...",
        "..kNNk......n...",
    ]]),
    (RAT, [&[
        ".kPPPkPk..kPk...",
        "..kkk.k....k....",
    ], &[
        ".kPPPk..kPPk....",
        "..kkk...kkkk....",
    ]]),
    (SLIME, [&[
        "................",
        ".......kkkk.....",
        ".....kkfffFkk...",
        "....kffzfFFFFk..",
        "...kfffffFFFFFk.",
        "...kfFkFFFFkFEk.",
        "..kFFFkFFFFkFEEk",
        "kFFFFkkkkkFFEEEk",
        "kFFFFFFFFFFEEEEk",
        "kEFFFFFFFFEEEEQk",
        "kEEEEEEEEEEEEQQk",
        ".kkkkkkkkkkkkkk.",
    ], &[
        ".......kkkk.....",
        ".....kkfffFkk...",
        "....kffzfFFFFk..",
        "...kfffffFFFFFk.",
        "...kfFkFFFFkFEk.",
        "...kFFkFFFFkFEk.",
        "..kFFFFFFFFFFEEk",
        "..kFFFkkkkkFFEEk",
        "..kFFFFFFFFFEEEk",
        "..kEFFFFFFFEEEQk",
        "...kEEEEEEEEEQk.",
        "....kkkkkkkkkk..",
    ]]),
    (GOBLIN, [&[
        ".....kOk..kOk...",
        "....kkkk..kOk...",
        "..........kkkk..",
    ], &[
        ".....kOk..kOk...",
        ".....kOk..kkkk..",
        "....kkkk........",
    ]]),
    (SKELETON, [&[
        "....kWWk.kwk....",
        ".........kWWk...",
    ], &[
        ".....kwk.kWWk...",
        "....kWWk........",
    ]]),
    (RESTLESS, [&[
        "...keeBkkek.....",
        "..kUUUk.kUk.....",
    ], &[
        "....keBkkeek....",
        "....kUk..kUUk...",
    ]]),
    (GLOAMWING, [&[
        "kk............kk",
        "kGk..........kGk",
        "kGGk.k....k.kGGk",
        ".kGGkkukkukkGGk.",
        ".kGGGkuuuukGGGk.",
        "..kGGkruurkGGk..",
        "..kGGuuuuuuGGk..",
        "...kGuuuuuuGk...",
        "...kkuuuuuukk...",
        ".....kuuuuk.....",
        ".....kuuuuk.....",
        ".....kkuukk.....",
        "......kkkk......",
        "................",
        "................",
    ], &[
        ".....k....k.....",
        ".....kukkuk.....",
        ".....kuuuuk.....",
        "....kkruurkk....",
        "...kGuuuuuuGk...",
        "..kGGuuuuuuGGk..",
        ".kGGGuuuuuuGGGk.",
        ".kGGGkuuuukGGGk.",
        "kGGGGkuuuukGGGGk",
        "kGGGkkkuukkkGGGk",
        "kGGk..kkkk..kGGk",
        "kGk..........kGk",
        "kk............kk",
    ]]),
    (CRAGBACK, [&[
        "kdKdKdKdKdKdkkk.",
        "..k.k.k.k.k.k...",
    ], &[
        "kKdKdKdKdKdKkkk.",
        "k.k.k.k.k.k.....",
    ]]),
    (WARDEN, [&[
        "....kNNk.kNNk.W.",
        "...kkkk..kNNkWkW",
        ".........kkkkWWW",
    ], &[
        "....kNNk.kNNk.W.",
        "....kNNk.kkkkWkW",
        "...kkkk......WWW",
    ]]),
    (SHOPKEEPER, [&[
        "...kvwwwwwwvyk..",
        ".kVvvwwwwvvvVk..",
        ".kkkkkkkkkkkkk..",
    ], &[
        "...kvwwwwwwvyk..",
        "...kVvwwwwvvvVk.",
        "...kkkkkkkkkkkk.",
    ]]),
    (ELDER, [&[
        ".kNNMNNMNNMNNMNk",
        ".kkkkkkkkkkkkkkk",
    ], &[
        "kNNMNNMNNMNNMNk.",
        "kkkkkkkkkkkkkkk.",
    ]]),
    (GUARD, [&[
        "....kddkkddk....",
        "...kkkkk.kddk...",
        ".........kkkkk..",
    ], &[
        "....kddkkddk....",
        "....kddk.kkkkk..",
        "...kkkkk........",
    ]]),
    (VILLAGER, [&[
        "...kNNNk.kbbk...",
        "...kkkkk.kNNNk..",
        ".........kkkkk..",
    ], &[
        "....kbbk.kNNNk..",
        "...kNNNk.kkkkk..",
        "...kkkkk........",
    ]]),
    (CHILD, [&[
        "...kNNk.kNk.....",
        "........kNNk....",
    ], &[
        "....kNk.kNNk....",
        "...kNNk.........",
    ]]),
    (WOODCUTTER, [&[
        "...kNNk.kddk.n..",
        "...kkkkk.kNNk...",
        ".........kkkkk..",
    ], &[
        "....kddk.kNNk.n.",
        "....kNNk.kkkkk..",
        "...kkkkk........",
    ]]),
    (WASHERWOMAN, [&[
        "..kkkk..kNk.....",
        "........kkkk....",
    ], &[
        "...kNk..kkkk....",
        "..kkkk..........",
    ]]),
    (SHEEP, [&[
        "...kdk..kdk.....",
        "..kdk....kdk....",
        "..kk......kk....",
    ], &[
        "...kdk..kdk.....",
        "....kdkkdk......",
        "....kk..kk......",
    ]]),
    (EEL, [&[
        "kk2kk....kkkkkkk",
        "k22kk...........",
        "kkkk............",
        "................",
        "................",
    ], &[
        "k1221k...kkkkkkk",
        ".kkkk...........",
        "................",
        "................",
        "................",
    ]]),
];

/// Armour worn over the lamplighter's torso, tiers 1 to 5 (leather, mail, plate, silverweave, dawnplate). Drawn onto the
/// sprite; `.` lets what is under it show, which keeps the scarf and the belt line.
#[rustfmt::skip]
const ARMOR_ART: [[&str; 16]; GEAR_TIERS - 1] = [
    [
        "................", "................", "................", "................",
        "................", "................", "................", "................",
        "................",
        "....nn..nnM.....",
        "...nnnn.nnn.....",
        "...NNNyNNNN.....",
        "...MnnnnnnM.....",
        "...NNNNNNNN.....",
        "................", "................",
    ],
    [
        "................", "................", "................", "................",
        "................", "................", "................", "................",
        "................",
        "....Wg..gWG.....",
        "...gGgG.gGg.....",
        "......y.........",
        "...GgGgGgGg.....",
        "...dGdGdGdG.....",
        "................", "................",
    ],
    [
        "................", "................", "................", "................",
        "................", "................", "................", "................",
        "................",
        "...yGw..wGyy....",
        "...GdwG.GwG.....",
        "...yYyYyYyY.....",
        "...GGdGGdGG.....",
        "...dGdGdGdG.....",
        "................", "................",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "...gWw..wWg.....",
        "...WwWg.gWwW....",
        "...yYyYyYyYy....",
        "...gWgWgWgWg....",
        "...GgGgGgGgG....",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "..yLw..wLyy.....",
        "..yLyLw.wLyLy...",
        "...yLYLYLYLy....",
        "...yLLyLLyLL....",
        "...YyYyYyYyY....",
        "................",
        "................",
    ],
];

/// The sword slung at the lamplighter's back, tiers 1 to 5 (iron, steel, silvered, lampblack, dawnsteel): hilt low at
/// the hip and the blade rising behind the hood, longer and brighter with each tier.
#[rustfmt::skip]
const WEAPON_ART: [[&str; 16]; GEAR_TIERS - 1] = [
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        "d...............",
        "g...............",
        "g...............",
        "g...............",
        "G...............",
        "gG..............",
        "ddd.............",
        ".N..............",
        ".N..............",
        ".d..............",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "w...............",
        "w...............",
        "W...............",
        "W...............",
        "W...............",
        "W...............",
        "W...............",
        "wW..............",
        "yYy.............",
        ".N..............",
        ".N..............",
        ".y..............",
        "................",
    ],
    [
        "................",
        "z...............",
        "w...............",
        "w...............",
        "i...............",
        "w...............",
        "w...............",
        "i...............",
        "w...............",
        "w...............",
        "wi..............",
        "yXy.............",
        ".N..............",
        ".N..............",
        ".yy.............",
        "................",
    ],
    [
        "................",
        "d...............",
        "d...............",
        "G...............",
        "d...............",
        "G...............",
        "d...............",
        "G...............",
        "d...............",
        "d...............",
        "aG..............",
        "AaA.............",
        ".N..............",
        ".N..............",
        ".A..............",
        "................",
    ],
    [
        "................",
        "l...............",
        "L...............",
        "L...............",
        "y...............",
        "L...............",
        "L...............",
        "y...............",
        "L...............",
        "L...............",
        "Ly..............",
        "LyL.............",
        ".N..............",
        ".N..............",
        ".y..............",
        "................",
    ],
];

/// Clears a cell and draws square ASCII art over it, doubling each pixel of
/// 8-row art.
fn sprite(img: &mut Image, cell: usize, rows: &[&str], palette: fn(char) -> Option<Color>) {
    let k = T / rows.len() as u32;
    for y in 0..T {
        for x in 0..T {
            let ch = rows[(y / k) as usize].chars().nth((x / k) as usize);
            let c = ch.and_then(palette).unwrap_or(BLANK);
            img.set_pixel(cell as u32 * T + x, y, c);
        }
    }
}

/// A flat rectangle whose corners (top left, top right, bottom right, bottom
/// left) are different colours, blended across it.
pub fn gradient_rect(x: f32, y: f32, w: f32, h: f32, corners: [Color; 4]) {
    let vertex = |x: f32, y: f32, c: Color| Vertex::new(x, y, 0.0, 0.0, 0.0, c);
    draw_mesh(&Mesh {
        vertices: vec![
            vertex(x, y, corners[0]),
            vertex(x + w, y, corners[1]),
            vertex(x + w, y + h, corners[2]),
            vertex(x, y + h, corners[3]),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_are_square_and_use_known_colours() {
        type Palette = fn(char) -> Option<Color>;
        let mut tables: Vec<(usize, &[&str], Palette)> = Vec::new();
        tables.extend(ART.iter().map(|(cell, rows)| (*cell, &rows[..], palette as Palette)));
        tables.extend(HI.iter().map(|(cell, rows)| (*cell, &rows[..], hi_palette as Palette)));
        let walks: Vec<_> =
            WALK.iter().flat_map(|(cell, frames)| frames.map(|rows| (*cell, walk_rows(*cell, rows)))).collect();
        tables.extend(walks.iter().map(|(cell, rows)| (*cell, &rows[..], hi_palette as Palette)));
        for (cell, rows, pal) in tables {
            assert_eq!(T % rows.len() as u32, 0, "cell {cell}: {} rows", rows.len());
            for row in rows {
                assert_eq!(row.chars().count(), rows.len(), "cell {cell}: {row:?}");
                for ch in row.chars().filter(|&c| c != '.') {
                    assert!(pal(ch).is_some(), "cell {cell}: unknown colour {ch:?}");
                }
            }
        }
    }

    #[test]
    fn walk_frames_differ_from_the_standing_sprite_and_from_each_other() {
        for (i, (cell, [a, b])) in WALK.iter().enumerate() {
            assert!(WALK[..i].iter().all(|(c, _)| c != cell), "cell {cell}: walk frames twice");
            let (a, b) = (walk_rows(*cell, a), walk_rows(*cell, b));
            let base = HI.iter().find(|(c, _)| c == cell).unwrap().1;
            assert!(a != base && b != base && a != b, "cell {cell}: a walk frame doesn't move");
            assert_eq!(walk_frame(*cell, 1), WALK_CELLS + 2 * i + 1);
        }
        assert_eq!(walk_frame(POTION, 0), POTION);
    }

    #[test]
    fn every_gear_tier_in_the_shop_has_art() {
        let best = crate::townsfolk::GEAR.iter().map(|g| g.tier).max().unwrap();
        assert_eq!(GEAR_TIERS, best as usize + 1, "a gear tier without art, or art without a tier");
        for g in &crate::townsfolk::GEAR {
            let (weapon, armor) = if g.slot == crate::townsfolk::Slot::Weapon { (g.tier, 0) } else { (0, g.tier) };
            assert_ne!(geared(PLAYER, weapon, armor, None), PLAYER, "{} shows nowhere", g.name);
        }
    }

    #[test]
    fn the_lantern_hangs_level_while_the_lamplighter_rises_in_their_stride() {
        let standing = geared_rows(0, 0, 0);
        for pose in [1, 2] {
            let stride = geared_rows(0, 0, pose);
            // Each row of the lantern is drawn as far down as the figure is lifted.
            let drop = stride_lift(PLAYER, Some(pose - 1)) as usize;
            for y in 4..=8 {
                assert_eq!(stride[y + drop][13..], standing[y][13..], "pose {pose}, row {y}");
            }
        }
        assert_eq!(stride_lift(PLAYER, None), 0.0);
        assert_eq!(stride_lift(RAT, Some(0)), 0.0);
    }

    #[test]
    fn the_lamplighter_looks_different_in_every_set_of_gear_and_pose() {
        let mut seen: Vec<(Vec<String>, usize)> = Vec::new();
        for weapon in 0..GEAR_TIERS as u8 {
            for armor in 0..GEAR_TIERS as u8 {
                for frame in [None, Some(0), Some(1)] {
                    let cell = geared(PLAYER, weapon, armor, frame);
                    assert!(cell < COUNT, "cell {cell} is off the sheet");
                    let pose = frame.map_or(0, |f| 1 + f);
                    let rows = geared_rows(weapon as usize, armor as usize, pose);
                    for row in &rows {
                        assert_eq!(row.chars().count(), 16);
                        assert!(row.chars().all(|c| c == '.' || hi_palette(c).is_some()), "unknown colour in {row:?}");
                    }
                    if let Some((_, other)) = seen.iter().find(|(r, _)| *r == rows) {
                        panic!("gear {weapon},{armor} frame {frame:?} looks like cell {other}");
                    }
                    seen.push((rows, cell));
                }
            }
        }
        // Bare kit, any stride: just the plain walk frames.
        assert_eq!(geared(PLAYER, 0, 0, None), PLAYER);
        assert_eq!(geared(PLAYER, 0, 0, Some(1)), walk_frame(PLAYER, 1));
        // Cells are all different, too.
        let mut cells: Vec<usize> = seen.iter().map(|(_, c)| *c).collect();
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), seen.len(), "two looks share a cell");
    }

    #[test]
    fn gear_only_dresses_the_lamplighter() {
        assert_eq!(geared(RAT, 3, 3, None), RAT);
        assert_eq!(geared(RAT, 3, 3, Some(1)), walk_frame(RAT, 1));
        // A save from a build with more tiers still draws something sensible.
        assert_eq!(geared(PLAYER, 9, 9, None), geared(PLAYER, 5, 5, None));
    }

    #[test]
    fn gear_changes_the_sheet_pixels_where_it_is_worn() {
        let img = build_image(3);
        let px = |cell: usize| -> Vec<u8> {
            let mut bytes = Vec::new();
            for y in 0..T {
                for x in 0..T {
                    let c = img.get_pixel(cell as u32 * T + x, y);
                    bytes.extend([c.r, c.g, c.b, c.a].map(|v| (v * 255.0) as u8));
                }
            }
            bytes
        };
        let bare = px(PLAYER);
        for tier in 1..GEAR_TIERS as u8 {
            assert_ne!(px(geared(PLAYER, tier, 0, None)), bare, "weapon {tier}");
            assert_ne!(px(geared(PLAYER, 0, tier, None)), bare, "armor {tier}");
        }
    }

    #[test]
    fn cached_sheets_pick_up_new_character_art() {
        // An old sheet with garbage in the player's cell gets the current art.
        let mut img = build_image(1);
        let fresh = img.clone();
        for y in 0..T {
            for x in 0..T {
                img.set_pixel(PLAYER as u32 * T + x, y, RED);
            }
        }
        draw_sprites(&mut img);
        assert_eq!(img.bytes, fresh.bytes);
    }
}
