//! Procedurally generated pixel-art tileset, cached on disk.
//!
//! Terrain textures are generated from seeded noise with a slightly varied
//! palette; creatures, townsfolk and items are drawn as ASCII pixel art. The
//! sheet is a single row of 16x16 cells. Art drawn at 8x8 (the terrain and the
//! `ART` and `FOLK` tables) is doubled up; `HI` sprites use the full 16x16. On first run it is generated and saved
//! to `cache/tileset.png`, which later runs load instead; the developer menu
//! can clear that cache to roll a new one. A hand-made `assets/tileset.png`
//! with the same layout overrides both (`--export-tileset` writes a template).

use crate::rng::Rng;
use macroquad::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// World units per tile on screen; zoom is in screen pixels per unit.
pub const TILE: f32 = 8.0;
/// Size of the low-res art: terrain generators and 8-row sprites.
const T: u32 = 8;
/// Size of a cell in the sheet.
const CELL: u32 = 16;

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
const COUNT: usize = 39;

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
    texture: Texture2D,
    pub image: Image,
    pub source: Source,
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
        Self { texture, image, source }
    }

    pub fn describe(&self) -> &'static str {
        match self.source {
            Source::Custom => "Using custom art from assets/tileset.png.",
            Source::Cached => "Using the cached tileset from cache/tileset.png.",
            Source::Generated => "Generated this run and cached in cache/tileset.png.",
        }
    }

    pub fn draw(&self, idx: usize, x: f32, y: f32, scale: f32, tint: Color, flip_x: bool) {
        draw_texture_ex(
            &self.texture,
            x,
            y,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(TILE * scale, TILE * scale)),
                source: Some(Rect::new((idx as u32 * CELL) as f32, 0.0, CELL as f32, CELL as f32)),
                flip_x,
                ..Default::default()
            },
        );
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
    let expected = (CELL * COUNT as u32, CELL);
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
        stone_floor(&mut img, FLOOR_STONE + v, &mut rng, v == 3);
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

    let mut sheet = upscale(&img);
    draw_sprites(&mut sheet);
    sheet
}

/// Doubles a low-res sheet up to full cell size.
fn upscale(low: &Image) -> Image {
    let k = CELL / T;
    let mut img = Image::gen_image_color((CELL * COUNT as u32) as u16, CELL as u16, BLANK);
    for y in 0..CELL {
        for x in 0..CELL * COUNT as u32 {
            img.set_pixel(x, y, low.get_pixel(x / k, y / k));
        }
    }
    img
}

/// Draws the hand-made sprites over their cells. Sprites aren't seeded, so
/// this is also reapplied to cached sheets to pick up art changes.
fn draw_sprites(img: &mut Image) {
    for (cell, rows) in ART {
        sprite(img, cell, &rows, palette);
    }
    for (cell, rows) in FOLK {
        sprite(img, cell, &rows, folk_palette);
    }
    for (cell, rows) in HI {
        sprite(img, cell, &rows, folk_palette);
    }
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

#[rustfmt::skip]
const ART: [(usize, [&str; 8]); 16] = [
    (STAIRS, [
        "dddddddd",
        "wwwwwwwd",
        "gggggggd",
        "dwwwwwkd",
        "dgggggkd",
        "ddwwwkkd",
        "ddgggkkd",
        "dddkkkkd",
    ]),
    (RAT, [
        "........",
        "........",
        "....g.g.",
        "...ggggg",
        ".ggggkgp",
        "pgggggg.",
        "..d..d..",
        "........",
    ]),
    (SLIME, [
        "........",
        "...GG...",
        "..GGGG..",
        ".GGwGGG.",
        ".GkGGkG.",
        "GGGGGGGG",
        "GGGGGGGG",
        ".DDDDDD.",
    ]),
    (GOBLIN, [
        "........",
        ".D.GG.D.",
        "..GGGG..",
        "..rGGr..",
        "..GGGG..",
        ".nnnnnn.",
        "G.nnnn.G",
        "..D..D..",
    ]),
    (SKELETON, [
        "..wwww..",
        ".wkwwkw.",
        ".wwwwww.",
        "..wkkw..",
        ".wwwwww.",
        "w.wkkw.w",
        "..wwww..",
        "..w..w..",
    ]),
    (POTION, [
        "........",
        "...nn...",
        "...cc...",
        "..crrc..",
        ".crrrrc.",
        ".crwrrc.",
        ".crrrrc.",
        "..cccc..",
    ]),
    (GOLD, [
        "........",
        "........",
        "........",
        "...yw...",
        "..yyyy..",
        ".yyoyyy.",
        "oyyyyoyy",
        ".oooooo.",
    ]),
    (TREE, [
        "...DD...",
        "..DGGD..",
        ".DGGGGD.",
        ".DGDGGD.",
        "DGGGGDGD",
        ".DDGGDD.",
        "...nn...",
        "..nnnn..",
    ]),
    (DOOR, [
        "..nnnn..",
        ".nonnon.",
        ".nonnon.",
        ".nnnnyn.",
        ".nonnon.",
        ".nonnon.",
        ".nonnon.",
        ".nnnnnn.",
    ]),
    (STAIRS_UP, [
        "..n..n..",
        "..nnnn..",
        "..n..n..",
        "..nnnn..",
        "..n..n..",
        "..nnnn..",
        "..n..n..",
        ".kn..nk.",
    ]),
    (SWORD, [
        "......gw",
        ".....gwg",
        "....gwg.",
        ".n.gwg..",
        "..nwg...",
        "..yn....",
        ".y..n...",
        "y.......",
    ]),
    (ARMOR, [
        ".nn..nn.",
        "nnnnnnnn",
        "nnnnnnnn",
        ".nnnnnn.",
        ".nnyynn.",
        ".nnnnnn.",
        ".nnnnnn.",
        "..nnnn..",
    ]),
    (WARDEN, [
        "..gggg.y",
        ".ggkkgg.",
        ".gkckcg.",
        ".ggkkgg.",
        "gdgggdgo",
        "gggwgggn",
        ".dgggd.n",
        ".gggggg.",
    ]),
    (CLAPPER, [
        "...gg...",
        "..g..g..",
        "...gg...",
        "...dd...",
        "...dg...",
        "..dddg..",
        ".ddddgd.",
        "..dddd..",
    ]),
    (GLOAMWING, [
        "........",
        "..d..d..",
        "g.dddd.g",
        "ggrddrgg",
        "gggddggg",
        "g.gddg.g",
        "g..dd..g",
        "........",
    ]),
    (CRAGBACK, [
        "........",
        ".gggg...",
        "ggdgdg..",
        "gdgdgdg.",
        "ggggggok",
        "ddddddkk",
        "k.k.k.k.",
        "........",
    ]),
];

/// The people of Hollowmere, drawn with their own palette (`folk_palette`) so
/// each has a signature colour and silhouette. All face right.
#[rustfmt::skip]
const FOLK: [(usize, [&str; 8]); 5] = [
    // Mara: red kerchief, plum dress, white apron, coin purse at the hip.
    (SHOPKEEPER, [
        "..rrrr..",
        ".rrrrrr.",
        "rNpkpkN.",
        ".Npppp..",
        ".Nvvvvv.",
        "pvwwwwvp",
        ".vwwwwvy",
        ".vvvvvv.",
    ]),
    // Brother Edric: tonsured, white-bearded, in a long habit with a rope belt,
    // carrying the order's records.
    (ELDER, [
        "..pppp..",
        ".gppppg.",
        ".gpkpkg.",
        "..gwwg..",
        ".NNwRRN.",
        "pNttRRp.",
        ".NnNNnN.",
        "NNNNNNNN",
    ]),
    // Pell: broad straw hat, rosy cheeks, a stalk of wheat, blue overalls.
    (VILLAGER, [
        "..snns..",
        "ssssssss",
        "..pkpk..",
        "..PppPs.",
        ".wbwwbw.",
        "p.bbbb.p",
        "..bbbb..",
        "..n..n..",
    ]),
    // Wren: small, copper-haired, holding up something shiny.
    (CHILD, [
        "........",
        "...C...w",
        "..CCCC.y",
        ".CpkpkCp",
        "..PppPT.",
        ".TTTTT..",
        "p.TTnT..",
        "..k..k..",
    ]),
    // Captain Hask: steel helm, eyepatch, handlebar moustache, red watch coat
    // with brass epaulettes.
    (GUARD, [
        "..gggg..",
        ".gwgggg.",
        ".wkkpkw.",
        "..wwww..",
        "yrrrrrry",
        "p.ryrr.p",
        "..dddd..",
        "..k..k..",
    ]),
];

/// Full-resolution 16x16 sprites, also in `folk_palette`. Faces right.
#[rustfmt::skip]
const HI: [(usize, [&str; 16]); 1] = [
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
];

fn wood_floor(img: &mut Image, cell: usize, rng: &mut Rng) {
    let base = rgb(96, 66, 42);
    for y in 0..T {
        for x in 0..T {
            // Planks two pixels tall with staggered ends.
            let row = y / 2;
            let seam = y % 2 == 1 || (x + row * 3) % 8 == 0;
            let c = if seam { shade(base, -0.3) } else { noisy(base, rng, 0.12) };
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

fn stone_floor(img: &mut Image, cell: usize, rng: &mut Rng, cracked: bool) {
    let base = rgb(56, 52, 64);
    for y in 0..T {
        for x in 0..T {
            let n = rng.f32();
            let mut c = noisy(base, rng, 0.1);
            if n < 0.05 {
                c = shade(base, 0.18);
            } else if n < 0.09 {
                c = shade(base, -0.18);
            }
            // Flagstone seams on the bottom/right edge, a light bevel on the top/left.
            if x == T - 1 || y == T - 1 {
                c = shade(base, -0.3);
            } else if x == 0 || y == 0 {
                c = shade(c, 0.08);
            }
            put(img, cell, x, y, c);
        }
    }
    if cracked {
        for (x, y) in [(2, 3), (3, 4), (5, 4)] {
            put(img, cell, x, y, shade(base, -0.2));
        }
    }
}

fn dirt_floor(img: &mut Image, cell: usize, rng: &mut Rng) {
    let base = rgb(62, 49, 40);
    plain(img, cell, rng, base, 0.14);
    for _ in 0..rng.range(1, 4) {
        let x = rng.range(0, 8) as u32;
        let y = rng.range(0, 7) as u32;
        put(img, cell, x, y, rgb(98, 82, 66));
        put(img, cell, x, y + 1, shade(base, -0.3));
    }
}

fn brick_face(img: &mut Image, cell: usize, rng: &mut Rng) {
    let brick = rgb(104, 92, 108);
    let mortar = rgb(52, 46, 58);
    for y in 0..T {
        for x in 0..T {
            let (row, ly) = (y / 4, y % 4);
            let lx = (x + row * 4) % 8;
            let c = if ly == 3 || lx == 7 {
                mortar
            } else if ly == 0 {
                shade(brick, 0.15)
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
            let mut c = noisy(base, rng, 0.18);
            if y == 0 {
                c = shade(c, 0.25);
            } else if y == T - 1 {
                c = shade(c, -0.35);
            }
            put(img, cell, x, y, c);
        }
    }
    for _ in 0..3 {
        let x = rng.range(1, 7) as u32;
        let y = rng.range(2, 6) as u32;
        put(img, cell, x, y, shade(base, -0.4));
        put(img, cell, x, y + 1, shade(base, -0.3));
    }
}

fn grass(img: &mut Image, cell: usize, rng: &mut Rng) {
    plain(img, cell, rng, rgb(40, 62, 36), 0.15);
    for _ in 0..5 {
        let x = rng.range(0, 8) as u32;
        let y = rng.range(2, 8) as u32;
        put(img, cell, x, y, rgb(78, 118, 58));
        put(img, cell, x, y - 1, rgb(108, 152, 72));
    }
}

fn water(img: &mut Image, cell: usize, frame: u32) {
    let base = rgb(34, 60, 108);
    let crest = rgb(78, 118, 176);
    for y in 0..T {
        for x in 0..T {
            let c = if y % 4 == 1 && (x + frame * 2 + (y / 4) * 3) % 8 < 3 {
                crest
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

/// Colours for `FOLK`: skin, hair and clothing tones, plus the lantern.
fn folk_palette(ch: char) -> Option<Color> {
    Some(match ch {
        'k' => rgb(20, 16, 24),
        'w' => rgb(236, 232, 220),
        'g' => rgb(150, 152, 162),
        'd' => rgb(84, 84, 96),
        'p' => rgb(240, 190, 150),
        'q' => rgb(204, 142, 110), // Skin in shadow.
        'P' => rgb(232, 140, 120), // Rosy cheeks.
        'n' => rgb(132, 88, 52),
        'N' => rgb(82, 54, 40),
        't' => rgb(196, 168, 110), // Rope.
        's' => rgb(226, 196, 112), // Straw.
        'r' => rgb(200, 52, 48),
        'R' => rgb(150, 40, 44), // Book binding.
        'y' => rgb(240, 196, 70),
        'v' => rgb(116, 56, 104),
        'b' => rgb(64, 104, 190),
        'C' => rgb(196, 96, 44), // Copper hair.
        'T' => rgb(56, 128, 116),
        'h' => rgb(30, 46, 60), // Hood and cloak.
        'H' => rgb(52, 84, 102),
        'j' => rgb(74, 118, 136),
        'a' => rgb(236, 150, 52), // Amber scarf.
        'A' => rgb(186, 100, 36),
        'm' => rgb(150, 112, 56), // Lantern frame.
        'L' => rgb(255, 232, 140),
        'l' => rgb(255, 250, 214),
        _ => return None,
    })
}

/// Clears a full-size cell and draws square ASCII art over it, doubling
/// each pixel of 8-row art.
fn sprite(img: &mut Image, cell: usize, rows: &[&str], palette: fn(char) -> Option<Color>) {
    let k = CELL / rows.len() as u32;
    for y in 0..CELL {
        for x in 0..CELL {
            let ch = rows[(y / k) as usize].chars().nth((x / k) as usize);
            let c = ch.and_then(palette).unwrap_or(BLANK);
            img.set_pixel(cell as u32 * CELL + x, y, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_are_square_and_use_known_colours() {
        type Palette = fn(char) -> Option<Color>;
        let mut tables: Vec<(usize, &[&str], Palette)> = Vec::new();
        tables.extend(ART.iter().map(|(cell, rows)| (*cell, &rows[..], palette as Palette)));
        tables.extend(FOLK.iter().map(|(cell, rows)| (*cell, &rows[..], folk_palette as Palette)));
        tables.extend(HI.iter().map(|(cell, rows)| (*cell, &rows[..], folk_palette as Palette)));
        for (cell, rows, pal) in tables {
            assert_eq!(CELL % rows.len() as u32, 0, "cell {cell}: {} rows", rows.len());
            for row in rows {
                assert_eq!(row.chars().count(), rows.len(), "cell {cell}: {row:?}");
                for ch in row.chars().filter(|&c| c != '.') {
                    assert!(pal(ch).is_some(), "cell {cell}: unknown colour {ch:?}");
                }
            }
        }
    }

    #[test]
    fn cached_sheets_pick_up_new_character_art() {
        // An old sheet with garbage in the player's cell gets the current art.
        let mut img = build_image(1);
        let fresh = img.clone();
        for y in 0..CELL {
            for x in 0..CELL {
                img.set_pixel(PLAYER as u32 * CELL + x, y, RED);
            }
        }
        draw_sprites(&mut img);
        assert_eq!(img.bytes, fresh.bytes);
    }
}
