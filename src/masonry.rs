//! The stone the dungeon is built from: ground and walls drawn from larger,
//! seamless panels (eight tiles across) instead of one cell per tile, so flags
//! and courses run on across tile edges, and a shader that lights every texel
//! by which way it faces the lamp.
//!
//! Each panel is worked out as a colour and a height per texel. The heights give
//! the way each texel faces, kept in a second sheet laid out like the first, so
//! new stone needs only its shape: the shading follows.

use crate::rng::Rng;
use macroquad::prelude::*;

/// Texels per tile, as on the tileset.
const T: f32 = 16.0;
const SHEET: (u16, u16) = (512, 256);

/// Where a panel sits on the sheet, in texels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

const fn panel(x: u32, y: u32, w: u32, h: u32) -> Panel {
    Panel { x, y, w, h }
}

pub const FLAGS: Panel = panel(0, 0, 128, 128);
pub const CAVE_FLOOR: Panel = panel(128, 0, 128, 128);
pub const TURF: Panel = panel(256, 0, 128, 128);
pub const STONE_TOP: Panel = panel(384, 0, 128, 64);
pub const ROCK_TOP: Panel = panel(384, 64, 128, 64);
/// Wall faces: their last row meets the ground.
pub const ASHLAR: Panel = panel(0, 128, 128, 40);
pub const ROCK_FACE: Panel = panel(0, 168, 128, 40);
/// The edging along the top of a wall, `TRIM` rows deep.
pub const STONE_TRIM: Panel = panel(128, 128, 128, 5);
pub const ROCK_TRIM: Panel = panel(128, 136, 128, 5);
pub const TRIM: f32 = 5.0;
/// A door's planks and ironwork, hinges at the left; its edges; and the dressed stone it is hung in.
pub const DOOR_LEAF: Panel = panel(256, 128, 16, DOOR_LEAF_TALL);
pub const DOOR_LEAF_TALL: u32 = 14;
pub const DOOR_EDGE: Panel = panel(272, 128, 16, 16);
pub const JAMB: Panel = panel(288, 128, 16, 16);

/// Which way a drawn surface faces, telling the shader how to turn its texels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Facing {
    Up = 0,
    South = 1,
    North = 2,
    East = 3,
    West = 4,
}

/// One corner of a surface: where it is on screen, in the world (tiles, height
/// up) and on its panel (texels), and the light falling there.
#[derive(Clone, Copy)]
pub struct Corner {
    pub screen: Vec2,
    pub world: Vec3,
    pub texel: Vec2,
    pub light: Color,
    /// How much of the light is the lamp's, which picks out the relief.
    pub seen: f32,
}

/// Surfaces gathered up to be drawn together.
#[derive(Default)]
pub struct Pile {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
}

/// Surfaces per draw call, within macroquad's 5000 indices.
const BATCH: usize = 800;

impl Pile {
    pub fn quad(&mut self, panel: Panel, facing: Facing, corners: [Corner; 4]) {
        let first = (self.vertices.len() % (BATCH * 4)) as u16;
        for c in corners {
            let uv = (vec2(panel.x as f32, panel.y as f32) + c.texel) / vec2(SHEET.0 as f32, SHEET.1 as f32);
            let mut v = Vertex::new2(c.screen.extend(0.0), uv, Color { a: c.seen, ..c.light });
            v.normal = c.world.extend(facing as i32 as f32);
            self.vertices.push(v);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
}

/// How the shader lights the stone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    /// The lamp: tiles, and its height above the ground.
    pub lamp: Vec3,
    /// How strongly each texel's slope shows, from 0 (painted) up.
    pub relief: f32,
    /// How warm the lamp's pool is against the cool dark round it, from 0 to 1.
    pub grade: f32,
}

pub struct Masonry {
    material: Material,
    colour: Texture2D,
    /// Kept so it outlives the material, which only borrows it.
    _facing: Texture2D,
}

impl Masonry {
    pub fn new() -> Self {
        let (colour, facing) = sheets();
        let texture = |img: &Image| {
            let t = Texture2D::from_image(img);
            t.set_filter(FilterMode::Nearest);
            t
        };
        let material = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(miniquad::BlendState::new(
                        miniquad::Equation::Add,
                        miniquad::BlendFactor::Value(miniquad::BlendValue::SourceAlpha),
                        miniquad::BlendFactor::OneMinusValue(miniquad::BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("lamp", UniformType::Float3),
                    UniformDesc::new("relief", UniformType::Float1),
                    UniformDesc::new("grade", UniformType::Float1),
                ],
                textures: vec!["Facing".to_string()],
            },
        )
        .expect("the stone shader compiles");
        let facing = texture(&facing);
        material.set_texture("Facing", facing.clone());
        Self { material, colour: texture(&colour), _facing: facing }
    }

    pub fn draw(&self, pile: Pile, lighting: Lighting) {
        self.material.set_uniform("lamp", lighting.lamp);
        self.material.set_uniform("relief", lighting.relief);
        self.material.set_uniform("grade", lighting.grade);
        gl_use_material(&self.material);
        for (vertices, indices) in pile.vertices.chunks(BATCH * 4).zip(pile.indices.chunks(BATCH * 6)) {
            draw_mesh(&Mesh {
                vertices: vertices.to_vec(),
                indices: indices.to_vec(),
                texture: Some(self.colour.clone()),
            });
        }
        gl_use_default_material();
    }
}

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp vec2 uv;
varying highp vec3 world;
varying mediump vec4 light;
varying mediump float side;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    uv = texcoord;
    light = color0 / 255.0;
    world = normal.xyz;
    side = normal.w;
}
"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp vec2 uv;
varying highp vec3 world;
varying mediump vec4 light;
varying mediump float side;
uniform sampler2D Texture;
uniform sampler2D Facing;
uniform vec3 lamp;
uniform float relief;
uniform float grade;

void main() {
    vec4 stone = texture2D(Texture, uv);
    vec3 t = texture2D(Facing, uv).xyz * 2.0 - 1.0;
    // Turn the texel's slope from its panel into the world: x east, y south, z up.
    vec3 n = t;
    vec3 flat_ = vec3(0.0, 0.0, 1.0);
    if (side > 3.5) { n = vec3(-t.z, t.x, -t.y); flat_ = vec3(-1.0, 0.0, 0.0); }
    else if (side > 2.5) { n = vec3(t.z, t.x, -t.y); flat_ = vec3(1.0, 0.0, 0.0); }
    else if (side > 1.5) { n = vec3(t.x, -t.z, -t.y); flat_ = vec3(0.0, -1.0, 0.0); }
    else if (side > 0.5) { n = vec3(t.x, t.z, -t.y); flat_ = vec3(0.0, 1.0, 0.0); }

    vec3 to = lamp - world;
    vec3 l = normalize(to);
    float seen = light.a;
    // A wall turned to the lamp is brighter than one turned away.
    float k = side > 0.5 ? clamp(0.72 + 0.5 * dot(flat_, l), 0.55, 1.2) : 1.0;
    k = mix(0.8, k, seen);
    k *= clamp(1.0 + relief * seen * dot(n - flat_, l), 0.3, 2.2);
    float near = exp(-dot(to.xy, to.xy) / 13.0);
    vec3 mood = mix(vec3(0.80, 0.90, 1.14), vec3(1.42, 1.2, 0.94), near);
    vec3 c = stone.rgb * light.rgb * k * mix(vec3(1.0), mood, grade * seen);
    gl_FragColor = vec4(c, stone.a);
}
"#;

/// A panel being carved: colour and height for each texel, wrapping sideways
/// (and, for ground, downwards).
struct Slab {
    w: i32,
    h: i32,
    wrap_y: bool,
    colour: Vec<Color>,
    height: Vec<f32>,
}

impl Slab {
    fn new(p: Panel, wrap_y: bool, base: Color) -> Self {
        let n = (p.w * p.h) as usize;
        Self { w: p.w as i32, h: p.h as i32, wrap_y, colour: vec![base; n], height: vec![0.0; n] }
    }

    fn at(&self, x: i32, y: i32) -> usize {
        let y = if self.wrap_y { y.rem_euclid(self.h) } else { y.clamp(0, self.h - 1) };
        (y * self.w + x.rem_euclid(self.w)) as usize
    }

    fn set(&mut self, x: i32, y: i32, c: Color, height: f32) {
        let i = self.at(x, y);
        (self.colour[i], self.height[i]) = (c, height);
    }

    /// Lays a cut stone over the rectangle: worn corners, a worn edge, a lean of
    /// its own so each catches the light differently, and the odd pit or crack.
    #[allow(clippy::too_many_arguments)]
    fn stone(&mut self, rng: &mut Rng, x: i32, y: i32, w: i32, h: i32, base: Color, lean: f32, cracks: f32) {
        let tone = tint(base, (rng.f32() - 0.5) * 0.3, (rng.f32() - 0.5) * 0.06);
        let (sx, sy) = ((rng.f32() - 0.5) * lean, (rng.f32() - 0.5) * lean);
        for ly in 0..h {
            for lx in 0..w {
                let (ex, ey) = (lx.min(w - 1 - lx), ly.min(h - 1 - ly));
                if ex + ey == 0 || (ex + ey == 1 && w > 8 && h > 8 && rng.chance(0.35)) {
                    continue;
                }
                let edge = ex.min(ey) == 0;
                if edge && rng.chance(0.05) {
                    continue;
                }
                let grain = match rng.range(0, 12) {
                    0 | 1 => -0.09,
                    2 => 0.08,
                    _ => 0.0,
                };
                let pit = rng.chance(0.012);
                let c = tint(tone, grain + if edge { -0.07 } else { 0.0 } + if pit { -0.3 } else { 0.0 }, 0.0);
                let rise = 1.6 + sx * (lx - w / 2) as f32 + sy * (ly - h / 2) as f32;
                self.set(x + lx, y + ly, c, rise - if edge { 0.55 } else { 0.0 } - if pit { 0.6 } else { 0.0 });
            }
        }
        if rng.chance(cracks) && w > 7 && h > 7 {
            // A crack wanders in from the top edge.
            let (mut cx, mut cy) = (rng.range(3, w - 3), 0);
            while cy < h && cx > 0 && cx < w - 1 {
                self.set(x + cx, y + cy, tint(tone, -0.42, 0.0), 0.7);
                match rng.range(0, 4) {
                    0 => cx += 1,
                    1 => cx -= 1,
                    _ => cy += 1,
                }
                if rng.chance(0.06) {
                    break;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Breaks the panel into rough rock: irregular facets, each its own tone and
    /// lean, with dark cracks where they meet.
    fn rock(&mut self, rng: &mut Rng, facets: i32, base: Color, lean: f32, crack: f32, stretch: f32, vary: f32) {
        struct Facet {
            at: Vec2,
            tone: Color,
            slope: Vec2,
            rise: f32,
        }
        let facets: Vec<Facet> = (0..facets)
            .map(|_| Facet {
                at: vec2(rng.f32() * self.w as f32, rng.f32() * self.h as f32),
                tone: tint(base, (rng.f32() - 0.5) * vary, (rng.f32() - 0.5) * vary * 0.25),
                slope: vec2(rng.f32() - 0.5, rng.f32() - 0.5) * lean,
                rise: rng.f32() * lean * 4.0,
            })
            .collect();
        for y in 0..self.h {
            for x in 0..self.w {
                let wobble = vec2(rng.f32() - 0.5, rng.f32() - 0.5) * 1.6;
                let mut best = (f32::MAX, 0, Vec2::ZERO);
                let mut second = f32::MAX;
                for (i, f) in facets.iter().enumerate() {
                    let mut d = vec2(x as f32, y as f32) + wobble - f.at;
                    d.x -= (d.x / self.w as f32).round() * self.w as f32;
                    if self.wrap_y {
                        d.y -= (d.y / self.h as f32).round() * self.h as f32;
                    }
                    let len = vec2(d.x, d.y * stretch).length();
                    if len < best.0 {
                        second = best.0;
                        best = (len, i, d);
                    } else if len < second {
                        second = len;
                    }
                }
                let f = &facets[best.1];
                let gap = second - best.0;
                let grain = if rng.chance(0.14) { -0.07 } else { 0.0 };
                let cracked = gap < crack;
                let c = tint(f.tone, grain - if cracked { 0.34 } else { 0.0 }, 0.0);
                self.set(x, y, c, 1.5 + f.rise + f.slope.dot(best.2) - if cracked { 0.6 } else { 0.0 });
            }
        }
    }

    /// Darkens or lightens rows by `k(row)`.
    fn grade(&mut self, k: impl Fn(i32) -> f32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = self.at(x, y);
                self.colour[i] = tint(self.colour[i], k(y), 0.0);
            }
        }
    }

    /// Puts the panel on the sheets: a little of the shading painted in, lit from
    /// the upper left, and the way each texel faces.
    fn place(&self, p: Panel, colour: &mut Image, facing: &mut Image) {
        for y in 0..self.h {
            for x in 0..self.w {
                let d = |dx: i32, dy: i32| self.height[self.at(x + dx, y + dy)];
                let slope = vec2(d(-1, 0) - d(1, 0), d(0, -1) - d(0, 1)) * 0.5;
                let n = vec3(slope.x, slope.y, 1.0).normalize();
                let painted = (n.dot(vec3(-0.45, -0.6, 0.66)) - 0.66) * 0.55;
                let c = self.colour[self.at(x, y)];
                let (sx, sy) = (p.x + x as u32, p.y + y as u32);
                colour.set_pixel(sx, sy, tint(c, painted, 0.0));
                facing.set_pixel(sx, sy, Color::new(n.x * 0.5 + 0.5, n.y * 0.5 + 0.5, n.z * 0.5 + 0.5, 1.0));
            }
        }
    }
}

/// `c`, lighter by `amt` and warmer by `warm` (less of either below zero).
fn tint(c: Color, amt: f32, warm: f32) -> Color {
    let k = 1.0 + amt;
    let f = |v: f32, w: f32| (v * k * (1.0 + w)).clamp(0.0, 1.0);
    Color::new(f(c.r, warm), f(c.g, 0.0), f(c.b, -warm), c.a)
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

/// Paving, a tile to most stones so the ground still counts out steps, with
/// some doubled and some split.
fn flags(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(FLAGS, true, rgb(27, 26, 31));
    let n = (FLAGS.w / 16) as i32;
    let mut taken = vec![false; (n * n) as usize];
    let base = rgb(82, 80, 90);
    for cy in 0..n {
        for cx in 0..n {
            let i = |x: i32, y: i32| (y * n + x) as usize;
            if taken[i(cx, cy)] {
                continue;
            }
            let free = |t: &[bool], x: i32, y: i32| x < n && y < n && !t[i(x, y)];
            let r = rng.f32();
            let (w, h) = if r < 0.16 && free(&taken, cx + 1, cy) {
                (2, 1)
            } else if r < 0.3 && free(&taken, cx, cy + 1) {
                (1, 2)
            } else {
                (1, 1)
            };
            for dy in 0..h {
                for dx in 0..w {
                    taken[i(cx + dx, cy + dy)] = true;
                }
            }
            let (x, y, w, h) = (cx * 16, cy * 16, w * 16 - 1, h * 16 - 1);
            if r > 0.9 {
                let cut = rng.range(6, 10);
                s.stone(rng, x, y, w, cut, base, 0.16, 0.0);
                s.stone(rng, x, y + cut + 1, w, h - cut - 1, base, 0.16, 0.0);
            } else if r > 0.8 {
                let cut = rng.range(6, 10);
                s.stone(rng, x, y, cut, h, base, 0.16, 0.0);
                s.stone(rng, x + cut + 1, y, w - cut - 1, h, base, 0.16, 0.0);
            } else {
                s.stone(rng, x, y, w, h, base, 0.12, 0.16);
            }
        }
    }
    s
}

fn cave_floor(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(CAVE_FLOOR, true, BLACK);
    s.rock(rng, 90, rgb(78, 62, 50), 0.2, 0.7, 1.0, 0.34);
    // Loose stones.
    for _ in 0..70 {
        let (x, y, r) = (rng.range(0, s.w), rng.range(0, s.h), rng.range(1, 3));
        let tone = tint(rgb(104, 84, 68), (rng.f32() - 0.5) * 0.3, 0.0);
        for dy in -r..=r {
            for dx in -r..=r {
                let d = dx * dx + dy * dy;
                if d <= r * r {
                    s.set(x + dx, y + dy, tone, 3.6 - d as f32 * 0.5);
                }
            }
        }
    }
    s
}

fn turf(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(TURF, true, BLACK);
    s.rock(rng, 60, rgb(44, 70, 36), 0.0, 0.0, 1.0, 0.1);
    for _ in 0..900 {
        // A tuft: a short blade or two, lit at the tip.
        let (x, y) = (rng.range(0, s.w), rng.range(0, s.h));
        let tone = tint(rgb(74, 112, 46), (rng.f32() - 0.5) * 0.4, 0.0);
        for k in 0..rng.range(2, 4) {
            s.set(x, y - k, tint(tone, k as f32 * 0.14 - 0.15, 0.0), 2.0 + k as f32 * 0.3);
        }
    }
    for _ in 0..26 {
        let c = [rgb(214, 196, 120), rgb(196, 186, 204)][rng.range(0, 2) as usize];
        s.set(rng.range(0, s.w), rng.range(0, s.h), c, 2.6);
    }
    s
}

/// Dressed stone: a heavy footing, then staggered courses.
fn ashlar(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(ASHLAR, false, rgb(33, 29, 38));
    let base = rgb(118, 106, 122);
    let mut bottom = s.h;
    let mut course = 0;
    while bottom > 0 {
        let h = if course == 0 { 6 } else { 7 };
        let start = rng.range(0, 12);
        let mut x = 0;
        while x < s.w {
            let mut w = rng.range(9, 18) + if course == 0 { 6 } else { 0 };
            if s.w - (x + w) < 9 {
                w = s.w - x;
            }
            let tone = if course == 0 { tint(base, -0.2, 0.0) } else { base };
            s.stone(rng, start + x, bottom - h, w - 1, h - 1, tone, 0.22, 0.05);
            x += w;
        }
        bottom -= h;
        course += 1;
    }
    let last = s.h;
    s.grade(|y| -0.3 * ((y - last + 10).max(0) as f32 / 10.0));
    s
}

fn rock_face(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(ROCK_FACE, false, BLACK);
    s.rock(rng, 46, rgb(112, 88, 70), 0.5, 1.1, 0.62, 0.34);
    let last = s.h;
    s.grade(|y| -0.35 * ((y - last + 12).max(0) as f32 / 12.0));
    s
}

fn top(p: Panel, rng: &mut Rng, base: Color) -> Slab {
    let mut s = Slab::new(p, true, base);
    s.rock(rng, 60, base, 0.1, 0.5, 1.0, 0.3);
    s
}

fn stone_trim(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(STONE_TRIM, false, rgb(30, 27, 35));
    let mut x = 0;
    while x < s.w {
        let mut w = rng.range(9, 16);
        if s.w - (x + w) < 9 {
            w = s.w - x;
        }
        s.stone(rng, x, 0, w - 1, 5, rgb(136, 124, 138), 0.1, 0.0);
        x += w;
    }
    s
}

/// A ragged lip, its inner edge breaking off into the dark of the rock.
fn rock_trim(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(ROCK_TRIM, false, BLANK);
    let mut depth = 3;
    for x in 0..s.w {
        if x % 3 == 0 {
            depth = (depth + rng.range(-1, 2)).clamp(2, 5);
        }
        for y in 0..depth {
            let c = tint(rgb(138, 110, 86), -0.12 * y as f32 + (rng.f32() - 0.5) * 0.16, 0.0);
            s.set(x, y, c, 2.0 - y as f32 * 0.3);
        }
    }
    s
}

/// Three planks between two iron straps, with a ring to pull. The leaf is twelve texels wide.
fn door_leaf(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(DOOR_LEAF, false, rgb(44, 26, 18));
    for (x0, x1) in [(0, 3), (4, 7), (8, 11)] {
        let tone = tint(rgb(150, 98, 56), (rng.f32() - 0.5) * 0.24, 0.0);
        for x in x0..=x1 {
            let streak = (rng.f32() - 0.5) * 0.2;
            for y in 0..s.h {
                let seam = x == x1 && x1 < 11;
                let grain = streak + if rng.chance(0.12) { -0.14 } else { 0.0 };
                let c = tint(tone, if seam { -0.62 } else { grain }, 0.0);
                s.set(x, y, c, if seam { 0.6 } else { 1.5 });
            }
        }
    }
    let iron = rgb(84, 84, 98);
    for y in [2, 10] {
        for x in 0..12 {
            let stud = x % 4 == 1;
            s.set(x, y, tint(iron, if stud { 0.6 } else { 0.1 }, 0.0), if stud { 3.0 } else { 2.3 });
            s.set(x, y + 1, tint(iron, -0.3, 0.0), 2.0);
        }
    }
    for (x, y, shine) in [
        (9, 5, 0.2),
        (10, 5, 0.1),
        (8, 6, 0.0),
        (11, 6, -0.2),
        (8, 7, -0.1),
        (11, 7, -0.25),
        (9, 8, -0.2),
        (10, 8, -0.3),
    ] {
        s.set(x, y, tint(rgb(206, 160, 70), shine, 0.0), 2.6);
    }
    s
}

fn door_edge(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(DOOR_EDGE, false, BLACK);
    for y in 0..s.h {
        for x in 0..s.w {
            s.set(x, y, tint(rgb(122, 80, 48), (rng.f32() - 0.5) * 0.2, 0.0), 1.0);
        }
    }
    s
}

/// Paler than the courses round it, so a doorway stands out in a wall. The top
/// course is the lintel, in one length.
fn jamb(rng: &mut Rng) -> Slab {
    let mut s = Slab::new(JAMB, false, rgb(40, 36, 46));
    for y in 0..s.h {
        let joint = [2, 7, 12].contains(&y);
        for x in 0..s.w {
            let c = tint(rgb(150, 138, 150), (rng.f32() - 0.5) * 0.16 - if joint { 0.55 } else { 0.0 }, 0.0);
            s.set(x, y, c, if joint { 0.9 } else { 1.6 });
        }
    }
    s
}

/// The colour sheet and the facing sheet.
fn sheets() -> (Image, Image) {
    let mut colour = Image::gen_image_color(SHEET.0, SHEET.1, BLANK);
    let mut facing = Image::gen_image_color(SHEET.0, SHEET.1, Color::new(0.5, 0.5, 1.0, 1.0));
    let mut rng = Rng::new(0x57_0E);
    for (p, slab) in [
        (FLAGS, flags(&mut rng)),
        (CAVE_FLOOR, cave_floor(&mut rng)),
        (TURF, turf(&mut rng)),
        (STONE_TOP, top(STONE_TOP, &mut rng, rgb(40, 36, 47))),
        (ROCK_TOP, top(ROCK_TOP, &mut rng, rgb(42, 33, 29))),
        (ASHLAR, ashlar(&mut rng)),
        (ROCK_FACE, rock_face(&mut rng)),
        (STONE_TRIM, stone_trim(&mut rng)),
        (ROCK_TRIM, rock_trim(&mut rng)),
        (DOOR_LEAF, door_leaf(&mut rng)),
        (DOOR_EDGE, door_edge(&mut rng)),
        (JAMB, jamb(&mut rng)),
    ] {
        slab.place(p, &mut colour, &mut facing);
    }
    (colour, facing)
}

/// Where tile coordinate `at` falls on a panel `span` texels long that repeats:
/// the texel of the tile's near edge (its far edge is a tile further on).
pub fn along(at: i32, span: u32) -> f32 {
    (at * T as i32).rem_euclid(span as i32) as f32
}

impl Panel {
    pub fn w(&self) -> u32 {
        self.w
    }

    pub fn h(&self) -> u32 {
        self.h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_fit_the_sheet_and_do_not_overlap() {
        let all = [
            FLAGS, CAVE_FLOOR, TURF, STONE_TOP, ROCK_TOP, ASHLAR, ROCK_FACE, STONE_TRIM, ROCK_TRIM, DOOR_LEAF,
            DOOR_EDGE, JAMB,
        ];
        for (i, a) in all.iter().enumerate() {
            assert!(a.x + a.w <= SHEET.0 as u32 && a.y + a.h <= SHEET.1 as u32, "{a:?}");
            assert_eq!(a.w % T as u32, 0, "{a:?} must repeat on whole tiles");
            for b in &all[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }
}
