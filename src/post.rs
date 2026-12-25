//! The miniature lens: the world is drawn into an offscreen target, then put on
//! screen through a shader that keeps a band around the player sharp and blurs
//! towards the top and bottom (a tilt-shift, so the dungeon reads as a model on a
//! table), lets bright light bleed into a soft glow, and lifts the colour a little.
//! The ground is also tilted a little away from the camera, as if seen from an
//! oblique angle: rows above the middle of the screen recede and rows below come
//! closer. The HUD and text are drawn after, so they stay crisp; anything pinned
//! to the world among them goes through `project` to land where the world was put.

use macroquad::prelude::*;

/// How far beyond each screen edge the world is drawn, as a fraction of the
/// screen, so the tilt has something to pull in at the receding top corners.
pub const MARGIN: f32 = 0.14;

/// Where a point drawn at screen position `p` (pixels) ends up once the ground
/// is tilted by `tilt`; the inverse of the lookup the shader does. The middle
/// row of the screen is the hinge and stays put.
pub fn project(p: Vec2, screen: Vec2, tilt: f32) -> Vec2 {
    let c = screen * 0.5;
    let dp = (p.y - c.y) / screen.y;
    let dq = dp / (1.0 - tilt * dp);
    vec2(c.x + (p.x - c.x) * (1.0 + tilt * dq), c.y + dq * screen.y)
}

/// How the lens is set up, in fractions of the screen height.
pub struct Lens {
    /// Screen y (pixels) that is in perfect focus.
    pub focus: f32,
    /// Half-height of the band that stays sharp.
    pub band: f32,
    /// Distance beyond the band over which the blur reaches full strength.
    pub ramp: f32,
    /// Blur radius at full strength.
    pub blur: f32,
    /// How strongly bright pixels glow.
    pub bloom: f32,
    /// How far the ground leans away: 0 is straight down, and at 0.2 the top
    /// edge of the screen shows a tenth more ground across than the middle.
    pub tilt: f32,
    pub style: Style,
    /// The lamp and the map's top left corner, in screen pixels before the tilt.
    pub lamp: Vec2,
    pub anchor: Vec2,
    /// Screen pixels to one texel of the art.
    pub texel: f32,
    pub time: f32,
    /// How far the scene is darkened to night beyond the lamp, from 0 to 1.
    pub night: f32,
}

/// What the finished picture is made to look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Pixel art as drawn.
    Plain = 0,
    /// Black ink cut into pale paper, with spots of colour.
    Woodcut = 1,
    /// Broad flat brush marks.
    Gouache = 2,
    /// A dozen colours, dithered.
    Relic = 3,
    /// Drifting mist that the lamp cuts through.
    Mist = 4,
}

pub struct Post {
    material: Material,
    target: Option<RenderTarget>,
    /// A small layer for things far out of focus (see `begin_soft`).
    soft: Option<RenderTarget>,
    /// Figures and finds alone, so a style can keep them crisp (see `begin_figures`).
    figures: Option<RenderTarget>,
}

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    uv = texcoord;
}
"#;

const FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform sampler2D Figures;
uniform vec2 screen;
uniform vec2 margin;
uniform vec2 size;
uniform float tilt;
uniform float focus;
uniform float band;
uniform float ramp;
uniform float blur;
uniform float bloom;
uniform float glow_radius;
uniform float style;
uniform vec2 lamp;
uniform vec2 anchor;
uniform float texel_px;
uniform float time;
uniform float night;

const int TAPS = 24;
const float GOLDEN = 2.39996323;

float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
    return noise(p) * 0.5 + noise(p * 2.03 + 7.1) * 0.28 + noise(p * 4.1 - 3.7) * 0.15 + noise(p * 8.3) * 0.07;
}

// Everything below works in target pixels `t`, so marks stay put on the ground.
float figure(vec2 t) { return step(0.62, texture2D(Figures, t / size).a); }
vec3 look(vec2 t) { return texture2D(Texture, t / size).rgb; }

vec3 graded(vec3 c, vec2 t) {
    vec2 d = (t - margin - lamp) / (texel_px * 16.0);
    float near = exp(-dot(d, d) / 9.0);
    return c * mix(vec3(1.0), mix(vec3(0.20, 0.30, 0.52), vec3(1.16, 0.95, 0.86), near), night);
}

float sat(vec3 c) {
    float hi = max(c.r, max(c.g, c.b)), lo = min(c.r, min(c.g, c.b));
    return hi > 0.02 ? (hi - lo) / hi : 0.0;
}

vec3 woodcut(vec2 t) {
    vec2 cell = floor((t - margin - anchor) / texel_px * 2.0);
    vec2 at = (cell + 0.5) * texel_px * 0.5 + margin + anchor;
    vec3 c = graded(look(at), at);
    float o = texel_px;
    vec3 black = vec3(0.050, 0.043, 0.066);
    if (figure(at) > 0.5) return max(floor(pow(c, vec3(0.8)) * 1.3 * 5.0 + 0.5) / 5.0, black);
    // A figure stands clear of the hatching behind it.
    if (figure(at + vec2(o, 0.0)) + figure(at - vec2(o, 0.0)) + figure(at + vec2(0.0, o)) + figure(at - vec2(0.0, o)) > 0.5)
        return black;
    // Moonlight has to leave something uncut, or a night outdoors is solid ink.
    float l = pow(luma(c), 0.62) * 1.28 + night * 0.13;
    float gx = luma(look(at + vec2(o, 0.0))) - luma(look(at - vec2(o, 0.0)));
    float gy = luma(look(at + vec2(0.0, o))) - luma(look(at - vec2(0.0, o)));
    float edge = smoothstep(0.09, 0.22, length(vec2(gx, gy)));
    // One set of strokes, thickening as the light goes until they close to black.
    float a = abs(fract((cell.x + cell.y + floor(noise(cell / 14.0) * 5.0)) / 6.0) - 0.5) * 2.0;
    float ink = max(step(l, 0.27 + a * 0.30), edge * step(l, 0.95));
    vec2 d = (t - margin - lamp) / (texel_px * 16.0);
    // Two more blocks: the stone's own tint, and the lamp's.
    vec3 hue = c / max(max(c.r, max(c.g, c.b)), 0.02);
    vec3 paper = mix(vec3(0.80, 0.77, 0.70), hue * 0.86, 0.34 + 0.5 * smoothstep(0.45, 0.8, sat(c)));
    paper *= mix(vec3(0.60, 0.66, 0.80), vec3(1.10, 0.95, 0.70), exp(-dot(d, d) / 14.0));
    paper *= 0.95 + 0.05 * hash(cell);
    return mix(paper, black, ink);
}

vec3 gouache(vec2 t) {
    // The calmest of four neighbourhoods: flat marks with firm edges.
    vec2 wob = (vec2(noise(t / 9.0), noise(t / 9.0 + 40.0)) - 0.5) * texel_px * 1.6;
    float step_ = texel_px * 0.62;
    vec3 best = vec3(0.0);
    float least = 1e9;
    for (int q = 0; q < 4; q++) {
        vec2 dir = vec2(q == 0 || q == 2 ? 1.0 : -1.0, q < 2 ? 1.0 : -1.0);
        vec3 m = vec3(0.0), m2 = vec3(0.0);
        for (int i = 0; i < 4; i++) for (int j = 0; j < 4; j++) {
            vec3 c = look(t + wob + dir * vec2(float(i), float(j)) * step_);
            m += c; m2 += c * c;
        }
        m /= 16.0; m2 = abs(m2 / 16.0 - m * m);
        float v = m2.r + m2.g + m2.b;
        if (v < least) { least = v; best = m; }
    }
    vec3 c = graded(mix(best, look(t), figure(t)), t);
    float l = luma(c);
    // Dusk in the shadows, peach in the lights, and the drag of a dry brush.
    c = c * 1.22 + mix(vec3(0.050, 0.045, 0.105), vec3(0.05, 0.02, -0.02), smoothstep(0.05, 0.5, l));
    float brush = (1.0 - figure(t) * 0.8) * (noise(vec2(t.x * 0.09 + t.y * 0.05, t.y * 0.5 - t.x * 0.12)) - 0.5);
    c *= 1.0 + brush * 0.20;
    c += (hash(floor(t)) - 0.5) * 0.018;
    return mix(vec3(luma(c)), c, 1.25);
}

vec3 swatch(int i) {
    if (i == 0) return vec3(0.035, 0.03, 0.07);
    if (i == 1) return vec3(0.11, 0.09, 0.20);
    if (i == 2) return vec3(0.22, 0.18, 0.31);
    if (i == 3) return vec3(0.37, 0.27, 0.34);
    if (i == 4) return vec3(0.34, 0.14, 0.13);
    if (i == 5) return vec3(0.68, 0.22, 0.15);
    if (i == 6) return vec3(0.86, 0.47, 0.18);
    if (i == 7) return vec3(0.98, 0.80, 0.42);
    if (i == 8) return vec3(0.93, 0.90, 0.78);
    if (i == 9) return vec3(0.09, 0.20, 0.19);
    if (i == 10) return vec3(0.22, 0.42, 0.24);
    if (i == 11) return vec3(0.54, 0.44, 0.40);
    return vec3(0.24, 0.40, 0.54);
}

vec3 relic(vec2 t) {
    vec2 cell = floor((t - margin - anchor) / texel_px);
    vec2 at = (cell + 0.5) * texel_px + margin + anchor;
    vec3 c = pow(graded(look(at), at), vec3(0.80)) * 1.12;
    vec3 a = vec3(0.0), b = vec3(0.0);
    float da = 1e9, db = 1e9;
    for (int i = 0; i < 13; i++) {
        vec3 s = swatch(i);
        vec3 e = (s - c) * vec3(0.9, 1.2, 0.8);
        float d = dot(e, e);
        if (d < da) { b = a; db = da; a = s; da = d; } else if (d < db) { b = s; db = d; }
    }
    vec2 m = mod(cell, 2.0);
    float bayer = (m.x + m.y * 2.0 == 0.0 ? 0.125 : m.x + m.y * 2.0 == 3.0 ? 0.375 : m.x > 0.5 ? 0.625 : 0.875);
    float k = clamp(dot(c - a, b - a) / max(dot(b - a, b - a), 1e-4), 0.0, 0.5);
    return k > bayer * 0.72 ? b : a;
}

vec3 mist(vec2 t, vec3 c) {
    vec2 p = (t - margin - anchor) / (texel_px * 16.0);
    vec2 d = (t - margin - lamp) / (texel_px * 16.0);
    float r = length(d);
    // Light and shadow drawn out along the line from the lamp.
    float shaft = 0.0;
    vec2 to = lamp + margin - t;
    for (int i = 1; i <= 16; i++) shaft += luma(look(t + to * float(i) / 17.0 * 0.6));
    shaft = shaft / 16.0;
    float m = fbm(p * 0.42 + vec2(time * 0.05, -time * 0.03) + fbm(p * 0.8 - time * 0.04) * 1.1);
    m = smoothstep(0.30, 0.78, m);
    // Foes wade through it rather than vanish.
    m *= 1.0 - 0.6 * figure(t);
    // Thin round the lamp, banked up in the dark beyond.
    float bank = smoothstep(1.2, 6.5, r);
    vec3 cold = mix(vec3(0.10, 0.145, 0.21), vec3(0.055, 0.085, 0.14), night);
    vec3 warm = vec3(0.95, 0.60, 0.27) * exp(-r * r / 11.0);
    c = graded(c, t) * mix(1.12, 0.74, bank * m);
    c += cold * m * bank * 1.15;
    c += warm * (0.10 + 0.34 * m) * smoothstep(0.03, 0.30, shaft) * 0.75;
    return c;
}

void main() {
    // Where this screen pixel looks on the tilted ground: further rows are
    // squeezed toward the middle, nearer ones spread out.
    vec2 q = uv * screen;
    vec2 mid = screen * 0.5;
    float w = 1.0 / (1.0 + tilt * (q.y - mid.y) / screen.y);
    vec2 st = (mid + (q - mid) * w + margin) / size;
    vec2 texel = 1.0 / size;

    // How far out of focus this pixel is: zero inside the band, easing to one.
    float t = smoothstep(band, band + ramp, abs(q.y - focus) / screen.y);
    float radius = t * t * blur;
    vec3 base = texture2D(Texture, st).rgb;

    // A disc of taps on a golden-angle spiral: one set sized by the blur, one
    // wider set gathering light for the glow.
    vec3 sum = base;
    vec3 glow = vec3(0.0);
    for (int i = 1; i <= TAPS; i++) {
        float f = float(i);
        float r = sqrt(f / float(TAPS));
        vec2 dir = vec2(cos(f * GOLDEN), sin(f * GOLDEN)) * r;
        // In focus, every blur tap would land on this pixel anyway.
        sum += radius < 0.25 ? base : texture2D(Texture, st + dir * radius * texel).rgb;
        vec3 g = texture2D(Texture, st + dir * glow_radius * texel).rgb;
        glow += g * smoothstep(0.55, 0.95, luma(g)) * (1.0 - r * 0.5);
    }
    vec3 c = sum / float(TAPS + 1);
    c += glow / float(TAPS) * bloom;

    // A little more colour and contrast, like a photo of a painted model.
    vec2 t_ = st * size;
    if (style > 3.5) c = mist(t_, c);
    else if (style > 2.5) c = relic(t_);
    else if (style > 1.5) c = gouache(t_);
    else if (style > 0.5) c = woodcut(t_);
    else c = graded(c, t_);
    if (style > 0.5 && style < 3.5) { gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0); return; }
    float l = luma(c);
    c = mix(vec3(l), c, 1.18);
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.22);
    gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#;

impl Post {
    pub fn new() -> Self {
        let material = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("screen", UniformType::Float2),
                    UniformDesc::new("margin", UniformType::Float2),
                    UniformDesc::new("size", UniformType::Float2),
                    UniformDesc::new("tilt", UniformType::Float1),
                    UniformDesc::new("focus", UniformType::Float1),
                    UniformDesc::new("band", UniformType::Float1),
                    UniformDesc::new("ramp", UniformType::Float1),
                    UniformDesc::new("blur", UniformType::Float1),
                    UniformDesc::new("bloom", UniformType::Float1),
                    UniformDesc::new("glow_radius", UniformType::Float1),
                    UniformDesc::new("style", UniformType::Float1),
                    UniformDesc::new("lamp", UniformType::Float2),
                    UniformDesc::new("anchor", UniformType::Float2),
                    UniformDesc::new("texel_px", UniformType::Float1),
                    UniformDesc::new("time", UniformType::Float1),
                    UniformDesc::new("night", UniformType::Float1),
                ],
                textures: vec!["Figures".to_string()],
                ..Default::default()
            },
        )
        .expect("the lens shader compiles");
        Self { material, target: None, soft: None, figures: None }
    }

    /// The margin around the screen, in whole pixels.
    fn margin() -> Vec2 {
        (vec2(screen_width(), screen_height()) * MARGIN).round()
    }

    /// Points drawing at the offscreen target: the window plus a margin all round,
    /// with screen coordinates unchanged.
    pub fn begin(&mut self) {
        let screen = vec2(screen_width().max(1.0), screen_height().max(1.0)).round();
        let size = screen + Self::margin() * 2.0;
        let (w, h) = (size.x as u32, size.y as u32);
        let stale =
            self.target.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (w, h));
        if stale {
            let target = render_target(w, h);
            target.texture.set_filter(FilterMode::Linear);
            self.target = Some(target);
        }
        let target = self.target.as_ref().expect("just made");
        set_camera(&Camera2D {
            zoom: vec2(2.0 / size.x, 2.0 / size.y),
            target: screen * 0.5,
            render_target: Some(target.clone()),
            ..Default::default()
        });
    }

    /// Points drawing at a layer `shrink` times smaller than the lens's target,
    /// covering the same ground (the window plus a margin all round) with screen
    /// coordinates unchanged. Stretched back up by `draw_soft`, what was drawn
    /// there comes out smoothed, like something far out of focus.
    pub fn begin_soft(&mut self, shrink: f32) {
        let screen = vec2(screen_width().max(1.0), screen_height().max(1.0)).round();
        let size = screen + Self::margin() * 2.0;
        let (w, h) = ((size.x / shrink).ceil() as u32, (size.y / shrink).ceil() as u32);
        let stale = self.soft.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (w, h));
        if stale {
            let target = render_target(w, h);
            target.texture.set_filter(FilterMode::Linear);
            self.soft = Some(target);
        }
        let target = self.soft.as_ref().expect("just made");
        set_camera(&Camera2D {
            zoom: vec2(2.0 / size.x, 2.0 / size.y),
            target: screen * 0.5,
            render_target: Some(target.clone()),
            ..Default::default()
        });
    }

    /// Points drawing at an empty layer the size of the lens's target. Whatever is
    /// drawn there again marks where the figures are: a style draws those plainly
    /// enough to fight by.
    pub fn begin_figures(&mut self) {
        let screen = vec2(screen_width().max(1.0), screen_height().max(1.0)).round();
        let size = screen + Self::margin() * 2.0;
        let (w, h) = (size.x as u32, size.y as u32);
        let stale =
            self.figures.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (w, h));
        if stale {
            let target = render_target(w, h);
            target.texture.set_filter(FilterMode::Nearest);
            self.figures = Some(target);
        }
        let target = self.figures.as_ref().expect("just made");
        set_camera(&Camera2D {
            zoom: vec2(2.0 / size.x, 2.0 / size.y),
            target: screen * 0.5,
            render_target: Some(target.clone()),
            ..Default::default()
        });
        clear_background(BLANK);
    }

    /// Draws the layer from `begin_soft`, full size, into whatever is being
    /// drawn to now: the lens's target or the screen.
    pub fn draw_soft(&self) {
        let Some(soft) = &self.soft else { return };
        let margin = Self::margin();
        let size = vec2(screen_width(), screen_height()).round() + margin * 2.0;
        draw_texture_ex(
            &soft.texture,
            -margin.x,
            -margin.y,
            WHITE,
            DrawTextureParams { dest_size: Some(size), ..Default::default() },
        );
    }

    /// Puts what was drawn since `begin` on screen through the lens.
    pub fn finish(&self, lens: &Lens) {
        set_default_camera();
        let Some(target) = &self.target else { return };
        let (w, h) = (screen_width(), screen_height());
        self.material.set_uniform("screen", vec2(w, h));
        self.material.set_uniform("margin", Self::margin());
        self.material.set_uniform("size", vec2(target.texture.width(), target.texture.height()));
        self.material.set_uniform("tilt", lens.tilt);
        self.material.set_uniform("focus", lens.focus);
        self.material.set_uniform("band", lens.band);
        self.material.set_uniform("ramp", lens.ramp);
        self.material.set_uniform("blur", lens.blur);
        self.material.set_uniform("bloom", lens.bloom);
        self.material.set_uniform("glow_radius", h * 0.025);
        self.material.set_uniform("style", lens.style as i32 as f32);
        self.material.set_uniform("lamp", lens.lamp);
        self.material.set_uniform("anchor", lens.anchor);
        self.material.set_uniform("texel_px", lens.texel);
        self.material.set_uniform("time", lens.time);
        self.material.set_uniform("night", lens.night);
        if let Some(figures) = &self.figures {
            self.material.set_texture("Figures", figures.texture.clone());
        }
        gl_use_material(&self.material);
        draw_texture_ex(
            &target.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() },
        );
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The middle row stays put, the far half of the screen shrinks toward the
    /// middle and the near half spreads, and a flat tilt changes nothing.
    #[test]
    fn tilt_recedes_above_the_middle_and_nears_below() {
        let screen = vec2(1280.0, 800.0);
        let middle = vec2(1000.0, 400.0);
        assert!((project(middle, screen, 0.2) - middle).length() < 1e-3);
        let far = project(vec2(1000.0, 100.0), screen, 0.2);
        assert!(far.x < 1000.0 && far.y > 100.0, "far ground should draw in: {far}");
        let near = project(vec2(1000.0, 700.0), screen, 0.2);
        assert!(near.x > 1000.0 && near.y > 700.0, "near ground should spread out: {near}");
        let p = vec2(37.0, 611.0);
        assert!((project(p, screen, 0.0) - p).length() < 1e-3);
    }
}
