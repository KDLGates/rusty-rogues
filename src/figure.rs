//! Figures with a body to them: every sprite becomes a small voxel model, so monsters and people stand
//! in the same solid world as the walls and the `voxel` props while the sprite sheet stays the one
//! place their art is drawn.
//!
//! The sprite is the model's front, pixel for pixel. What stands behind it is modelled in `sculpt`:
//! `Figure::model` turns heads, shells and limbs as their sculpt says and wraps the colours at the
//! sprite's edges round the sides and back. `Figure::bake` then draws the model once, seen from a
//! little above and lit by its own shape, and the game draws that picture like any other sprite.

use macroquad::prelude::*;

use crate::sculpt::{Form, Sculpt};
use crate::tileset::{SIZE, hi_palette};

const S: i32 = SIZE as i32;
/// Voxels from the plane of the sprite to the front and to the back of the space a figure fills.
const REACH: i32 = 9;
const LAYERS: i32 = REACH * 2 + 1;
/// Pixels of the baked picture to a voxel, across and down.
const FINE: i32 = 4;
/// How much of a voxel's top shows above its front, and of its side beside it, in baked pixels: the
/// figure is seen from above and turned a little the way it faces.
const TOP: i32 = 2;
const TURN: i32 = 1;
/// Empty voxels round the sprite in the baked picture, for what stands in front, behind and beside it.
const MARGIN: i32 = 4;
const CELL: i32 = (S + MARGIN * 2) * FINE;
/// Cells to a row of the baked sheet.
const ACROSS: i32 = 32;

/// One sprite's voxels: across, down and from back to front. `None` is empty air.
pub struct Figure {
    voxels: Vec<Option<Color>>,
}

fn scaled(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), 1.0)
}

fn ink(c: Color) -> bool {
    c.r.max(c.g).max(c.b) < 0.14
}

/// Both ends of the run of `solid` cells holding `at`, from `lo` to `hi`.
fn run(at: i32, (lo, hi): (i32, i32), solid: impl Fn(i32) -> bool) -> (i32, i32) {
    let (mut a, mut b) = (at, at);
    while a > lo && solid(a - 1) {
        a -= 1;
    }
    while b < hi && solid(b + 1) {
        b += 1;
    }
    (a, b)
}

impl Figure {
    /// Models `pixels`, a sprite read row by row from its top left corner, as `sculpt` says.
    pub fn model(pixels: &[Option<Color>], sculpt: &Sculpt) -> Self {
        let pixel = |x: i32, y: i32| {
            let inside = (0..S).contains(&x) && (0..S).contains(&y);
            if inside { pixels[(y * S + x) as usize] } else { None }
        };
        let part = |x: i32, y: i32| {
            let within = |(lo, hi): (i32, i32), v: i32| (lo..=hi).contains(&v);
            sculpt.parts.iter().find(|p| within(p.cols, x) && within(p.rows, y))
        };
        let beside = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        let around = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // Coloured pixels thick enough to round off: those in a two by two block of colour. Next to a
        // thinner stroke (a rib, a tail) the outline is dropped, or it would double the stroke.
        let coloured = |x: i32, y: i32| pixel(x, y).is_some_and(|c| !ink(c));
        let thick = |x: i32, y: i32| {
            [(-1, -1), (0, -1), (-1, 0), (0, 0)]
                .iter()
                .any(|(dx, dy)| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(a, b)| coloured(x + dx + a, y + dy + b)))
        };
        // The front: the sprite, its outline taking the colour it encloses.
        let mut front = vec![None; (S * S) as usize];
        for (i, slot) in front.iter_mut().enumerate() {
            let (x, y) = (i as i32 % S, i as i32 / S);
            let Some(c) = pixel(x, y) else { continue };
            let rim = around.iter().any(|(dx, dy)| pixel(x + dx, y + dy).is_none());
            let keep = part(x, y).is_none_or(|p| p.inked);
            *slot = Some(c);
            if ink(c) && rim && !keep {
                *slot = None;
                if beside.iter().any(|(dx, dy)| thick(x + dx, y + dy)) {
                    let near: Vec<Color> =
                        around.iter().filter_map(|(dx, dy)| pixel(x + dx, y + dy)).filter(|c| !ink(*c)).collect();
                    let sum = near.iter().fold(Vec3::ZERO, |s, c| s + vec3(c.r, c.g, c.b)) / near.len().max(1) as f32;
                    *slot = Some(scaled(Color::new(sum.x, sum.y, sum.z, 1.0), sculpt.edge));
                }
            }
        }
        let shown = |x: i32, y: i32| {
            let inside = (0..S).contains(&x) && (0..S).contains(&y);
            if inside { front[(y * S + x) as usize] } else { None }
        };
        let mut figure = Self { voxels: vec![None; (S * S * LAYERS) as usize] };
        for y in 0..S {
            for x in 0..S {
                let (Some(c), Some(p)) = (shown(x, y), part(x, y)) else { continue };
                // A pixel is joined to its neighbours in the same part.
                let mine = |x: i32, y: i32| shown(x, y).is_some() && part(x, y).is_some_and(|q| std::ptr::eq(p, q));
                let hide = |a: Option<Color>, b: Option<Color>, first: bool| {
                    (if first { a.or(b) } else { b.or(a) }).unwrap_or(c)
                };
                let skin = |x: i32, y: i32| pixel(x, y).filter(|c| !ink(*c));
                let round = |at: i32, (a, b): (i32, i32), k: f32| {
                    let (middle, half) = ((a + b) as f32 * 0.5, (b - a + 1) as f32 * 0.5);
                    let off = at as f32 - middle;
                    (half * half - off * off).max(0.0).sqrt() * k
                };
                let (back, fore, wrap) = match p.form {
                    Form::Upright(k) => {
                        let (a, b) = run(x, p.cols, |x| mine(x, y));
                        let d = round(x, (a, b), k).max(0.5);
                        // What shows at the row's edges goes on round the back.
                        let left = (a..=b).find_map(|x| skin(x, y));
                        let right = (a..=b).rev().find_map(|x| skin(x, y));
                        (-d, d, hide(left, right, 2 * x <= a + b))
                    }
                    Form::Lying(k) => {
                        let (a, b) = run(y, p.rows, |y| mine(x, y));
                        let d = round(y, (a, b), k).max(0.5);
                        let upper = (a..=b).find_map(|y| skin(x, y));
                        let lower = (a..=b).rev().find_map(|y| skin(x, y));
                        (-d, d, hide(upper, lower, 2 * y <= a + b))
                    }
                    Form::Slab(back, fore) => (back, fore, c),
                };
                let depth = p.depth + p.sweep * (x as f32 - 7.5).abs();
                let cut = if ink(c) && !p.inked { sculpt.sockets } else { 0.0 };
                // Clumps two pixels across, each with its own bulge.
                let clump =
                    ((x / 2 * 5 + y / 2 * 3 + (x / 2 * (y / 2)) % 3).rem_euclid(5) as f32 / 2.0 - 1.0) * sculpt.rough;
                let depth = if matches!(p.form, Form::Upright(_)) { depth + clump } else { depth };
                let fore = (depth + fore - cut).round() as i32;
                let back = ((depth + back).round() as i32).min(fore);
                for z in back..=fore {
                    figure.set(x, y, z, if z == fore { c } else { wrap });
                }
            }
        }
        for l in sculpt.lumps {
            let Some(colour) = hi_palette(l.colour) else { continue };
            for y in 0..S {
                for x in 0..S {
                    // Nothing hidden may come forward over the sprite's own front.
                    let limit = (-REACH..=REACH).rev().find(|&z| figure.get(x, y, z).is_some()).unwrap_or(REACH);
                    for z in -REACH..limit {
                        let off = vec3(x as f32 - l.at.0, y as f32 - l.at.1, z as f32 - l.at.2);
                        let inside = (off / vec3(l.size.0, l.size.1, l.size.2)).length_squared() <= 1.0;
                        if inside && figure.get(x, y, z).is_none() {
                            figure.set(x, y, z, colour);
                        }
                    }
                }
            }
        }
        figure
    }

    fn index(x: i32, y: i32, z: i32) -> Option<usize> {
        let inside = (0..S).contains(&x) && (0..S).contains(&y) && (-REACH..=REACH).contains(&z);
        inside.then(|| (((z + REACH) * S + y) * S + x) as usize)
    }

    fn get(&self, x: i32, y: i32, z: i32) -> Option<Color> {
        Self::index(x, y, z).and_then(|i| self.voxels[i])
    }

    fn set(&mut self, x: i32, y: i32, z: i32, c: Color) {
        if let Some(i) = Self::index(x, y, z) {
            self.voxels[i] = Some(c);
        }
    }

    /// Which way the surface faces at a voxel: away from the solid round about it.
    fn normal(&self, x: i32, y: i32, z: i32) -> Vec3 {
        let mut n = Vec3::ZERO;
        for dz in -2..=2 {
            for dy in -2..=2 {
                for dx in -2..=2 {
                    if self.get(x + dx, y + dy, z + dz).is_none() {
                        n += vec3(dx as f32, dy as f32, dz as f32);
                    }
                }
            }
        }
        n.normalize_or_zero()
    }

    /// Paints the model as it is seen in play, handing each pixel of its cell and its colour to `put`.
    /// `white` leaves only the shading.
    fn bake(&self, white: bool, mut put: impl FnMut(i32, i32, Color)) {
        // Up, a touch to the front, and a little from the side the figure looks to.
        let sun = vec3(0.25, -0.8, 0.55).normalize();
        // Back to front, so nearer voxels cover those behind them.
        for z in -REACH..=REACH {
            for y in 0..S {
                for x in 0..S {
                    let Some(c) = self.get(x, y, z) else { continue };
                    let open = |dx: i32, dy: i32, dz: i32| self.get(x + dx, y + dy, z + dz).is_none();
                    let (above, ahead, left) = (open(0, -1, 0), open(0, 0, 1), open(-1, 0, 0));
                    if !above && !ahead && !left {
                        continue;
                    }
                    let lit = 0.70 + 0.34 * self.normal(x, y, z).dot(sun);
                    // Under an overhang (a brim, a chin) it is darker.
                    let roof = (1..=2).any(|d| !open(0, -d, 1));
                    let grain = 0.97 + 0.06 * ((x * 7 + y * 13 + z * 5).rem_euclid(5) as f32 / 4.0);
                    let shade = lit * grain * if roof { 0.82 } else { 1.0 };
                    let base = if white { WHITE } else { c };
                    let (px, py) = ((x + MARGIN) * FINE + z * TURN, (y + MARGIN) * FINE + z * TOP);
                    if left {
                        for step in 0..TURN {
                            for v in 0..FINE {
                                put(px - 1 - step, py + v - TOP / 2, scaled(base, shade * 0.72));
                            }
                        }
                    }
                    if above {
                        for v in 0..TOP {
                            for u in 0..FINE {
                                put(px + u - TURN * (TOP - v) / TOP, py - TOP + v, scaled(base, shade * 1.16));
                            }
                        }
                    }
                    if ahead {
                        for v in 0..FINE {
                            for u in 0..FINE {
                                put(px + u, py + v, scaled(base, shade));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Every cell of the sprite sheet, modelled and baked.
pub struct Figures {
    lit: Texture2D,
    /// The same shapes in shaded white, for the flash of a blow.
    white: Texture2D,
}

impl Figures {
    /// Models the whole sheet; `sculpt` gives the shape of each cell.
    pub fn new(sheet: &Image, sculpt: impl Fn(usize) -> &'static Sculpt) -> Self {
        let cells = sheet.width() as i32 / S;
        let rows = (cells + ACROSS - 1) / ACROSS;
        let blank = Image::gen_image_color((ACROSS * CELL) as u16, (rows * CELL) as u16, BLANK);
        let mut sheets = [blank.clone(), blank];
        for cell in 0..cells {
            let pixels: Vec<Option<Color>> = (0..S * S)
                .map(|i| sheet.get_pixel((cell * S + i % S) as u32, (i / S) as u32))
                .map(|c| (c.a > 0.5).then_some(c))
                .collect();
            let figure = Figure::model(&pixels, sculpt(cell as usize));
            let (left, top) = (cell % ACROSS * CELL, cell / ACROSS * CELL);
            for (img, white) in sheets.iter_mut().zip([false, true]) {
                figure.bake(white, |x, y, c| {
                    if (0..CELL).contains(&x) && (0..CELL).contains(&y) {
                        img.set_pixel((left + x) as u32, (top + y) as u32, c);
                    }
                });
            }
        }
        let [lit, white] = sheets.map(|img| {
            let texture = Texture2D::from_image(&img);
            texture.set_filter(FilterMode::Linear);
            texture
        });
        Self { lit, white }
    }

    /// Draws a modelled cell where the flat sprite would stand: the sprite's top left corner at
    /// `corner`, `size` pixels across and down. `white` swaps its colours for the flash of a blow.
    pub fn draw(&self, cell: usize, corner: Vec2, size: Vec2, tint: Color, flip: bool, white: bool) {
        self.draw_turned(cell, corner, size, tint, flip, white, None);
    }

    /// As `draw`, but only the top `keep` of the figure (0 to 1), as if the rest were sunk in the ground.
    pub fn draw_sunk(&self, cell: usize, corner: Vec2, size: Vec2, tint: Color, flip: bool, keep: f32) {
        let spare = size * MARGIN as f32 / S as f32;
        let at = (corner - spare).round();
        let whole = size.y + spare.y * 2.0;
        let share = (spare.y + size.y * keep.clamp(0.0, 1.0)) / whole;
        let mut source = Self::source(cell);
        source.h *= share;
        draw_texture_ex(
            &self.lit,
            at.x,
            at.y,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(size.x + spare.x * 2.0, whole * share).round()),
                source: Some(source),
                flip_x: flip,
                ..Default::default()
            },
        );
    }

    /// As `draw`, swung by an angle about a point on the screen.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_turned(
        &self,
        cell: usize,
        corner: Vec2,
        size: Vec2,
        tint: Color,
        flip: bool,
        white: bool,
        swing: Option<(f32, Vec2)>,
    ) {
        let texture = if white { &self.white } else { &self.lit };
        let spare = size * MARGIN as f32 / S as f32;
        let at = (corner - spare).round();
        draw_texture_ex(
            texture,
            at.x,
            at.y,
            tint,
            DrawTextureParams {
                dest_size: Some((size + spare * 2.0).round()),
                source: Some(Self::source(cell)),
                flip_x: flip,
                rotation: swing.map_or(0.0, |(angle, _)| angle),
                pivot: swing.map(|(_, pivot)| pivot),
                ..Default::default()
            },
        );
    }

    /// Hangs a modelled cell on a wall: the sprite's corners go to `at`, clockwise from the top left.
    pub fn draw_across(&self, cell: usize, at: [Vec2; 4], tint: Color) {
        let source = Self::source(cell);
        let sheet = vec2(self.lit.width(), self.lit.height());
        let spare = MARGIN as f32 / S as f32;
        let vertices = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)].map(|c| {
            let q = c * (1.0 + 2.0 * spare) - spare;
            let place = at[0].lerp(at[1], q.x).lerp(at[3].lerp(at[2], q.x), q.y);
            let uv = (source.point() + c * source.size()) / sheet;
            Vertex::new2(place.extend(0.0), uv, tint)
        });
        draw_mesh(&Mesh {
            vertices: vertices.to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(self.lit.clone()),
        });
    }

    /// Where a cell's picture is in the baked sheet.
    fn source(cell: usize) -> Rect {
        let cell = cell as i32;
        let (left, top) = (cell % ACROSS * CELL, cell / ACROSS * CELL);
        Rect::new(left as f32, top as f32, CELL as f32, CELL as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::{Lump, PLAIN, Part, SCULPTS};

    fn block(side: i32) -> Vec<Option<Color>> {
        let lo = (S - side) / 2;
        let within = |v: i32| (lo..lo + side).contains(&v);
        (0..S * S).map(|i| (within(i % S) && within(i / S)).then_some(RED)).collect()
    }

    fn thickness(f: &Figure, x: i32, y: i32) -> usize {
        (-REACH..=REACH).filter(|&z| f.get(x, y, z).is_some()).count()
    }

    const POT: Part =
        Part { cols: (0, 15), rows: (0, 15), form: Form::Upright(1.0), depth: 0.0, sweep: 0.0, inked: false };

    /// A turned shape is as deep as it is wide, and round: thickest in the middle of the row.
    #[test]
    fn upright_parts_are_turned_round() {
        const TURNED: Sculpt = Sculpt { parts: &[POT], lumps: &[], sockets: 0.0, edge: 0.6, rough: 0.0 };
        let f = Figure::model(&block(10), &TURNED);
        assert!((9..=11).contains(&thickness(&f, 8, 8)), "{}", thickness(&f, 8, 8));
        assert!(thickness(&f, 3, 8) < thickness(&f, 5, 8) && thickness(&f, 5, 8) < thickness(&f, 8, 8));
        assert_eq!(thickness(&f, 0, 0), 0);
    }

    /// The front keeps the sprite's own pixels, the back takes the colour at the row's edge, so a face
    /// doesn't run through the head and out behind it.
    #[test]
    fn the_front_is_the_sprite_and_the_back_is_not() {
        const TURNED: Sculpt = Sculpt { parts: &[POT], lumps: &[], sockets: 0.0, edge: 0.6, rough: 0.0 };
        let mut art = block(10);
        art[(8 * S + 7) as usize] = Some(GREEN);
        let f = Figure::model(&art, &TURNED);
        let column: Vec<Color> = (-REACH..=REACH).filter_map(|z| f.get(7, 8, z)).collect();
        assert_eq!(column.last(), Some(&GREEN));
        assert!(column[..column.len() - 1].iter().all(|c| *c == RED));
    }

    /// What is added out of sight never covers the sprite.
    #[test]
    fn lumps_stay_behind_the_front() {
        const LUMPY: Sculpt = Sculpt {
            parts: &[POT],
            lumps: &[Lump { at: (8.0, 8.0, 2.0), size: (3.0, 3.0, 7.0), colour: 'b' }],
            sockets: 0.0,
            edge: 0.6,
            rough: 0.0,
        };
        let f = Figure::model(&block(10), &LUMPY);
        let foremost = (-REACH..=REACH).rev().find_map(|z| f.get(8, 8, z));
        assert_eq!(foremost, Some(RED));
    }

    /// Every sculpt fits the space a figure has, and names colours that exist.
    #[test]
    fn sculpts_fit_and_use_known_colours() {
        for (sprite, sculpt) in SCULPTS.iter().chain([&(0, PLAIN)]) {
            assert!(!sculpt.parts.is_empty(), "sprite {sprite}");
            for l in sculpt.lumps {
                assert!(hi_palette(l.colour).is_some(), "sprite {sprite}: {:?}", l.colour);
                assert!(l.at.2.abs() + l.size.2 <= REACH as f32, "sprite {sprite}");
            }
        }
    }
}
