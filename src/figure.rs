//! Figures and finds with a body to them: every sprite is carved into a small voxel model, so
//! monsters and people stand in the same solid world as the walls and the `voxel` props while the
//! sprite sheet stays the one place their art is drawn.
//!
//! A sprite is read as the front of its model. Each pixel gets a depth from how far it lies inside
//! the outline, so bodies swell and blades stay thin; ink drawn inside a figure (eyes, folds) stays on
//! its face, and the inked outline, which a solid shape doesn't need, becomes its shaded edge.
//! The model is sliced from back to front, and `Figures::draw` lays the slices one over another,
//! each a little nearer the viewer: the tops catch the light and the side facing away falls dark.

use macroquad::prelude::*;

use crate::tileset::SIZE;

/// Slices from the back of a figure to its front.
pub const LAYERS: usize = 7;
/// The slice that stands where the flat sprite would.
const MIDDLE: usize = 3;
/// How far apart neighbouring slices are drawn, as a share of a voxel's height: a figure is seen
/// more from the front than from above.
const RISE: f32 = 0.62;
/// How far each slice further back trails behind the way the figure faces, in voxels.
const TURN: f32 = 0.42;
const S: usize = SIZE as usize;

/// How a sprite is carved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    /// A rounded solid without its inked outline.
    Full,
    /// Shallower, keeping the outline: solid enough to belong, but still the sprite. The lamplighter's.
    Relief,
}

/// One sprite carved into slices of coloured voxels. `None` is empty air.
pub struct Figure {
    /// The voxels as seen where a slice's thickness shows: lit on top, dark at the side.
    body: Vec<Option<Color>>,
    /// The voxels as seen from the front.
    face: Vec<Option<Color>>,
}

fn at(x: usize, y: usize, layer: usize) -> usize {
    (layer * S + y) * S + x
}

fn scaled(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), 1.0)
}

fn ink(c: Color) -> bool {
    c.r.max(c.g).max(c.b) < 0.14
}

impl Figure {
    /// Carves `pixels`, a sprite read row by row from its top left corner, in the `cut` given.
    pub fn carve(pixels: &[Option<Color>], cut: Cut) -> Self {
        let pixel = |x: i32, y: i32| {
            let inside = (0..S as i32).contains(&x) && (0..S as i32).contains(&y);
            if inside { pixels[y as usize * S + x as usize] } else { None }
        };
        let around = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // Coloured pixels thick enough to round off: those in a two by two block of colour. Next to a
        // thinner stroke (a rib, a tail) the outline is dropped, or it would double the stroke.
        let coloured = |x: i32, y: i32| pixel(x, y).is_some_and(|c| !ink(c));
        let thick = |x: i32, y: i32| {
            [(-1, -1), (0, -1), (-1, 0), (0, 0)]
                .iter()
                .any(|(dx, dy)| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(a, b)| coloured(x + dx + a, y + dy + b)))
        };
        let mut colours = vec![None; S * S];
        let mut spans = vec![None; S * S];
        for y in 0..S as i32 {
            for x in 0..S as i32 {
                let Some(c) = pixel(x, y) else { continue };
                // How many steps in from the outline, up to three.
                let deep = (1..=3i32)
                    .find(|&r| {
                        (-r..=r).any(|d| {
                            [(d, r - d.abs()), (d, d.abs() - r)].iter().any(|o| pixel(x + o.0, y + o.1).is_none())
                        })
                    })
                    .unwrap_or(4);
                let rim = around.iter().any(|(dx, dy)| pixel(x + dx, y + dy).is_none());
                let full = cut == Cut::Full;
                let front = if full { [0, 1, 2, 2] } else { [0, 1, 1, 1] }[deep as usize - 1];
                let mut colour = c;
                if ink(c) && rim && full {
                    if ![(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| thick(x + dx, y + dy)) {
                        continue;
                    }
                    // The outline takes the colour it encloses.
                    let near: Vec<Color> =
                        around.iter().filter_map(|(dx, dy)| pixel(x + dx, y + dy)).filter(|c| !ink(*c)).collect();
                    if !near.is_empty() {
                        let n = near.len() as f32;
                        let sum = near.iter().fold(Vec3::ZERO, |s, c| s + vec3(c.r, c.g, c.b)) / n;
                        colour = Color::new(sum.x * 0.66, sum.y * 0.66, sum.z * 0.68, 1.0);
                    }
                }
                let back = if full { [1, 2, 3, 3] } else { [1, 1, 2, 2] }[deep as usize - 1];
                let i = y as usize * S + x as usize;
                colours[i] = Some(colour);
                spans[i] = Some((MIDDLE - back, (MIDDLE as i32 + front) as usize));
            }
        }
        let filled = |x: usize, y: usize, layer: usize| {
            spans[y * S + x].is_some_and(|(back, front): (usize, usize)| (back..=front).contains(&layer))
        };
        let mut body = vec![None; S * S * LAYERS];
        let mut face = vec![None; S * S * LAYERS];
        for y in 0..S {
            for x in 0..S {
                let (Some(c), Some((back, front))) = (colours[y * S + x], spans[y * S + x]) else { continue };
                for layer in back..=front {
                    let open_above = y == 0 || !filled(x, y - 1, layer);
                    body[at(x, y, layer)] = Some(scaled(c, if open_above { 1.14 } else { 0.5 }));
                    // The front is lit from above and bows away at its edges.
                    let height = 0.98 - 0.22 * y as f32 / S as f32;
                    let bow = 0.86 + 0.07 * (layer as f32 - MIDDLE as f32 + 0.5).max(0.0);
                    let lip = if layer == front && open_above { 1.1 } else { 1.0 };
                    face[at(x, y, layer)] = Some(scaled(c, height * bow * lip));
                }
            }
        }
        Self { body, face }
    }
}

/// Every cell of the sprite sheet, carved: a column per cell and a row per slice, bodies above faces.
pub struct Figures {
    lit: Texture2D,
    /// The same shapes in shaded white, for the flash of a blow.
    white: Texture2D,
}

impl Figures {
    /// Carves the whole sheet; `relief` says which cells get the shallower cut.
    pub fn new(sheet: &Image, relief: impl Fn(usize) -> bool) -> Self {
        let cells = sheet.width() / S;
        let mut lit = Image::gen_image_color((cells * S) as u16, (LAYERS * 2 * S) as u16, BLANK);
        let mut white = lit.clone();
        for cell in 0..cells {
            let pixels: Vec<Option<Color>> = (0..S * S)
                .map(|i| sheet.get_pixel((cell * S + i % S) as u32, (i / S) as u32))
                .map(|c| (c.a > 0.5).then_some(c))
                .collect();
            let figure = Figure::carve(&pixels, if relief(cell) { Cut::Relief } else { Cut::Full });
            for (half, voxels) in [&figure.body, &figure.face].into_iter().enumerate() {
                for (i, c) in voxels.iter().enumerate() {
                    let Some(c) = *c else { continue };
                    let (x, y) = ((cell * S + i % S) as u32, (half * LAYERS * S + i / S) as u32);
                    lit.set_pixel(x, y, c);
                    let k = if half == 0 { 0.8 } else { 1.0 };
                    white.set_pixel(x, y, Color::new(k, k, k, 1.0));
                }
            }
        }
        let [lit, white] = [lit, white].map(|img| {
            let texture = Texture2D::from_image(&img);
            texture.set_filter(FilterMode::Nearest);
            texture
        });
        Self { lit, white }
    }

    /// Draws a carved cell where the flat sprite would stand: its top left corner at `corner`, `size`
    /// pixels across and down. `white` swaps its colours for the flash of a blow.
    pub fn draw(&self, cell: usize, corner: Vec2, size: Vec2, tint: Color, flip: bool, white: bool) {
        let texture = if white { &self.white } else { &self.lit };
        let voxel = size / S as f32;
        let facing = if flip { 1.0 } else { -1.0 };
        let steps = ((voxel.y * RISE).round() as usize).clamp(1, 4);
        let slice = |half: usize, layer: usize, back: f32| {
            let p = corner + vec2(facing * TURN * back * voxel.x, -RISE * back * voxel.y);
            let source = Rect::new((cell * S) as f32, ((half * LAYERS + layer) * S) as f32, S as f32, S as f32);
            draw_texture_ex(
                texture,
                p.x.round(),
                p.y.round(),
                tint,
                DrawTextureParams {
                    dest_size: Some(size.round()),
                    source: Some(source),
                    flip_x: flip,
                    ..Default::default()
                },
            );
        };
        for layer in 0..LAYERS {
            let back = MIDDLE as f32 - layer as f32;
            for k in 0..steps {
                slice(0, layer, back + 1.0 - k as f32 / steps as f32);
            }
            slice(1, layer, back);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(side: usize) -> Vec<Option<Color>> {
        let lo = (S - side) / 2;
        let within = |v: usize| (lo..lo + side).contains(&v);
        (0..S * S).map(|i| (within(i % S) && within(i / S)).then_some(RED)).collect()
    }

    fn thickness(f: &Figure, x: usize, y: usize) -> usize {
        (0..LAYERS).filter(|&l| f.face[at(x, y, l)].is_some()).count()
    }

    /// A body swells towards its middle, and nothing stands where the sprite is empty.
    #[test]
    fn bodies_are_thickest_inside_and_keep_the_sprites_shape() {
        let f = Figure::carve(&block(10), Cut::Full);
        assert!(thickness(&f, 8, 8) > thickness(&f, 3, 8));
        assert!(thickness(&f, 3, 8) >= 2, "even an edge has some depth");
        assert_eq!(thickness(&f, 0, 0), 0);
    }

    /// The top of a figure is lit and its side is dark.
    #[test]
    fn tops_are_brighter_than_sides() {
        let f = Figure::carve(&block(10), Cut::Full);
        let shade = |x, y| f.body[at(x, y, MIDDLE)].expect("solid").r;
        assert!(shade(8, 3) > shade(3, 8));
    }

    /// Ink round the edge takes the figure's colour; ink inside it (an eye) stays, cut in.
    #[test]
    fn outlines_go_and_eyes_stay() {
        let mut art = block(10);
        let black = Some(Color::new(0.08, 0.07, 0.1, 1.0));
        art[8 * S + 3] = black;
        art[8 * S + 8] = black;
        let f = Figure::carve(&art, Cut::Full);
        assert!(f.body[at(3, 8, MIDDLE)].expect("solid").r > 0.2, "the outline should be red");
        assert!(ink(f.face[at(8, 8, MIDDLE)].expect("solid")));
        let shallow = Figure::carve(&art, Cut::Relief);
        assert!(ink(shallow.body[at(3, 8, MIDDLE)].expect("solid")), "a relief keeps its outline");
        assert!(thickness(&shallow, 7, 7) < thickness(&f, 7, 7));
    }
}
