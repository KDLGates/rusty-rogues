//! The miniature lens: the world is drawn into an offscreen target, then put on
//! screen through a shader that keeps a band around the player sharp and blurs
//! towards the top and bottom (a tilt-shift, so the dungeon reads as a model on a
//! table), lets bright light bleed into a soft glow, and lifts the colour a little. Mist drifts in
//! the dark, thin round the lamp and over figures.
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
    /// The lamp and the map's top left corner, in screen pixels before the tilt.
    pub lamp: Vec2,
    pub anchor: Vec2,
    /// Screen pixels to one texel of the art.
    pub texel: f32,
    pub time: f32,
    /// How far the scene is darkened to night beyond the lamp, from 0 to 1.
    pub night: f32,
}

pub struct Post {
    material: Material,
    /// The glow, mist and lamp shafts, and the small layer they are drawn to.
    haze_material: Material,
    haze: Option<RenderTarget>,
    target: Option<RenderTarget>,
    /// A small layer for things far out of focus (see `begin_soft`).
    soft: Option<RenderTarget>,
    /// Figures and finds alone, so the mist can thin over them (see `begin_figures`).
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

/// How many times coarser than the screen the glow, mist and lamp shafts are worked out.
/// All three are soft, and doing them for every screen pixel cost more than the rest of the frame.
const HAZE_SHRINK: f32 = 4.0;

/// What both of the lens's shaders declare.
macro_rules! common {
    () => {
        r#"#version 100
precision highp float;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec2 margin;
uniform vec2 size;
uniform float texel_px;
uniform vec2 lamp;

float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
"#
    };
}

/// Drawn small, over the lens's target: the glow of bright things and the light in the
/// mist as colour to add, and how thick the mist is as alpha.
const HAZE: &str = concat!(
    common!(),
    r#"
uniform float bloom;
uniform float glow_radius;
uniform vec2 anchor;
uniform float time;

const int TAPS = 24;
const float GOLDEN = 2.39996323;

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

void main() {
    vec2 texel = 1.0 / size;
    // A disc of taps on a golden-angle spiral gathering light for the glow.
    vec3 glow = vec3(0.0);
    for (int i = 1; i <= TAPS; i++) {
        float f = float(i);
        float r = sqrt(f / float(TAPS));
        vec2 dir = vec2(cos(f * GOLDEN), sin(f * GOLDEN)) * r;
        vec3 g = texture2D(Texture, uv + dir * glow_radius * texel).rgb;
        glow += g * smoothstep(0.55, 0.95, luma(g)) * (1.0 - r * 0.5);
    }

    vec2 t = uv * size;
    vec2 p = (t - margin - anchor) / (texel_px * 16.0);
    vec2 d = (t - margin - lamp) / (texel_px * 16.0);
    // Light and shadow drawn out along the line from the lamp.
    float shaft = 0.0;
    vec2 to = lamp + margin - t;
    for (int i = 1; i <= 8; i++) shaft += luma(texture2D(Texture, (t + to * (float(i) - 0.5) / 8.0 * 0.6) / size).rgb);
    shaft = shaft / 8.0;
    float m = fbm(p * 0.42 + vec2(time * 0.05, -time * 0.03) + fbm(p * 0.8 - time * 0.04) * 1.1);
    m = smoothstep(0.40, 0.95, m);
    vec3 warm = vec3(0.95, 0.60, 0.27) * exp(-dot(d, d) / 11.0);
    vec3 light = glow / float(TAPS) * bloom + warm * (0.10 + 0.20 * m) * smoothstep(0.03, 0.30, shaft) * 0.75;
    gl_FragColor = vec4(clamp(light, 0.0, 1.0), m);
}
"#
);

const FRAGMENT: &str = concat!(
    common!(),
    r#"
uniform sampler2D Figures;
uniform sampler2D Haze;
uniform vec2 screen;
uniform float tilt;
uniform float focus;
uniform float band;
uniform float ramp;
uniform float blur;
uniform float night;

const int TAPS = 16;
const float GOLDEN = 2.39996323;

// Everything below works in target pixels `t`, so marks stay put on the ground.
float figure(vec2 t) { return step(0.62, texture2D(Figures, t / size).a); }

vec3 graded(vec3 c, vec2 t) {
    vec2 d = (t - margin - lamp) / (texel_px * 16.0);
    float near = exp(-dot(d, d) / 9.0);
    return c * mix(vec3(1.0), mix(vec3(0.20, 0.30, 0.52), vec3(1.16, 0.95, 0.86), near), night);
}

vec3 mist(vec2 t, vec3 c, vec4 haze) {
    float r = length((t - margin - lamp) / (texel_px * 16.0));
    // Foes wade through it rather than vanish.
    float m = haze.a * (1.0 - 0.6 * figure(t));
    // Thin round the lamp, banked up in the dark beyond.
    float bank = smoothstep(2.5, 8.5, r);
    vec3 cold = mix(vec3(0.10, 0.145, 0.21), vec3(0.055, 0.085, 0.14), night);
    c = graded(c, t) * mix(1.10, 0.90, bank * m);
    c += cold * m * bank * 0.55;
    return c + haze.rgb;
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
    vec3 c = texture2D(Texture, st).rgb;

    // A disc of taps on a golden-angle spiral, sized by the blur. In focus, every
    // tap would land on this pixel anyway.
    if (radius >= 0.25) {
        for (int i = 1; i <= TAPS; i++) {
            float f = float(i);
            vec2 dir = vec2(cos(f * GOLDEN), sin(f * GOLDEN)) * sqrt(f / float(TAPS));
            c += texture2D(Texture, st + dir * radius * texel).rgb;
        }
        c /= float(TAPS + 1);
    }

    c = mist(st * size, c, texture2D(Haze, st));
    // A little more colour and contrast, like a photo of a painted model.
    float l = luma(c);
    c = mix(vec3(l), c, 1.18);
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.22);
    gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#
);

impl Post {
    pub fn new() -> Self {
        let load = |fragment: &'static str, textures: &[&str]| {
            load_material(
                ShaderSource::Glsl { vertex: VERTEX, fragment },
                MaterialParams {
                    uniforms: [
                        ("screen", UniformType::Float2),
                        ("margin", UniformType::Float2),
                        ("size", UniformType::Float2),
                        ("tilt", UniformType::Float1),
                        ("focus", UniformType::Float1),
                        ("band", UniformType::Float1),
                        ("ramp", UniformType::Float1),
                        ("blur", UniformType::Float1),
                        ("bloom", UniformType::Float1),
                        ("glow_radius", UniformType::Float1),
                        ("lamp", UniformType::Float2),
                        ("anchor", UniformType::Float2),
                        ("texel_px", UniformType::Float1),
                        ("time", UniformType::Float1),
                        ("night", UniformType::Float1),
                    ]
                    .map(|(name, kind)| UniformDesc::new(name, kind))
                    .to_vec(),
                    textures: textures.iter().map(|t| t.to_string()).collect(),
                    ..Default::default()
                },
            )
            .expect("the lens shader compiles")
        };
        let material = load(FRAGMENT, &["Figures", "Haze"]);
        let haze_material = load(HAZE, &[]);
        Self { material, haze_material, haze: None, target: None, soft: None, figures: None }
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
    /// drawn there again marks where the figures are, and the mist stays thin over them.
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
    pub fn finish(&mut self, lens: &Lens) {
        let Some(target) = self.target.clone() else { return set_default_camera() };
        let (w, h) = (screen_width(), screen_height());
        let margin = Self::margin();
        let size = vec2(target.texture.width(), target.texture.height());
        for material in [&self.material, &self.haze_material] {
            material.set_uniform("screen", vec2(w, h));
            material.set_uniform("margin", margin);
            material.set_uniform("size", size);
            material.set_uniform("tilt", lens.tilt);
            material.set_uniform("focus", lens.focus);
            material.set_uniform("band", lens.band);
            material.set_uniform("ramp", lens.ramp);
            material.set_uniform("blur", lens.blur);
            material.set_uniform("bloom", lens.bloom);
            material.set_uniform("glow_radius", h * 0.025);
            material.set_uniform("lamp", lens.lamp);
            material.set_uniform("anchor", lens.anchor);
            material.set_uniform("texel_px", lens.texel);
            material.set_uniform("time", lens.time);
            material.set_uniform("night", lens.night);
        }

        // The soft things first, on their own small layer.
        let (hw, hh) = ((size.x / HAZE_SHRINK).ceil() as u32, (size.y / HAZE_SHRINK).ceil() as u32);
        if self.haze.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (hw, hh)) {
            let haze = render_target(hw, hh);
            haze.texture.set_filter(FilterMode::Linear);
            self.haze = Some(haze);
        }
        let haze = self.haze.clone().expect("just made");
        set_camera(&Camera2D {
            zoom: vec2(2.0 / size.x, 2.0 / size.y),
            target: vec2(w.max(1.0), h.max(1.0)).round() * 0.5,
            render_target: Some(haze.clone()),
            ..Default::default()
        });
        gl_use_material(&self.haze_material);
        draw_texture_ex(
            &target.texture,
            -margin.x,
            -margin.y,
            WHITE,
            DrawTextureParams { dest_size: Some(size), ..Default::default() },
        );
        gl_use_default_material();

        set_default_camera();
        if let Some(figures) = &self.figures {
            self.material.set_texture("Figures", figures.texture.clone());
        }
        self.material.set_texture("Haze", haze.texture.clone());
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
