//! The miniature lens: the world is drawn into an offscreen target, then put on
//! screen through a shader that keeps a band around the player sharp and blurs
//! towards the top and bottom (a tilt-shift, so the dungeon reads as a model on a
//! table), lets bright light bleed into a soft glow, and lifts the colour a little.
//! The HUD and text are drawn after, so they stay crisp.

use macroquad::prelude::*;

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
}

pub struct Post {
    material: Material,
    target: Option<RenderTarget>,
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
uniform vec2 texel;
uniform float focus;
uniform float band;
uniform float ramp;
uniform float blur;
uniform float bloom;
uniform float glow_radius;

const int TAPS = 24;
const float GOLDEN = 2.39996323;

float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }

void main() {
    // How far out of focus this pixel is: zero inside the band, easing to one.
    float t = smoothstep(band, band + ramp, abs(uv.y - focus));
    float radius = t * t * blur;
    vec3 base = texture2D(Texture, uv).rgb;

    // A disc of taps on a golden-angle spiral: one set sized by the blur, one
    // wider set gathering light for the glow.
    vec3 sum = base;
    vec3 glow = vec3(0.0);
    for (int i = 1; i <= TAPS; i++) {
        float f = float(i);
        float r = sqrt(f / float(TAPS));
        vec2 dir = vec2(cos(f * GOLDEN), sin(f * GOLDEN)) * r;
        // In focus, every blur tap would land on this pixel anyway.
        sum += radius < 0.25 ? base : texture2D(Texture, uv + dir * radius * texel).rgb;
        vec3 g = texture2D(Texture, uv + dir * glow_radius * texel).rgb;
        glow += g * smoothstep(0.55, 0.95, luma(g)) * (1.0 - r * 0.5);
    }
    vec3 c = sum / float(TAPS + 1);
    c += glow / float(TAPS) * bloom;

    // A little more colour and contrast, like a photo of a painted model.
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
                    UniformDesc::new("texel", UniformType::Float2),
                    UniformDesc::new("focus", UniformType::Float1),
                    UniformDesc::new("band", UniformType::Float1),
                    UniformDesc::new("ramp", UniformType::Float1),
                    UniformDesc::new("blur", UniformType::Float1),
                    UniformDesc::new("bloom", UniformType::Float1),
                    UniformDesc::new("glow_radius", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .expect("the lens shader compiles");
        Self { material, target: None }
    }

    /// Points drawing at the offscreen target, sized to the window.
    pub fn begin(&mut self) {
        let (w, h) = (screen_width().max(1.0) as u32, screen_height().max(1.0) as u32);
        let stale =
            self.target.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (w, h));
        if stale {
            let target = render_target(w, h);
            target.texture.set_filter(FilterMode::Linear);
            self.target = Some(target);
        }
        let target = self.target.as_ref().expect("just made");
        let (w, h) = (w as f32, h as f32);
        set_camera(&Camera2D {
            zoom: vec2(2.0 / w, 2.0 / h),
            target: vec2(w / 2.0, h / 2.0),
            render_target: Some(target.clone()),
            ..Default::default()
        });
    }

    /// Puts what was drawn since `begin` on screen through the lens.
    pub fn finish(&self, lens: &Lens) {
        set_default_camera();
        let Some(target) = &self.target else { return };
        let (w, h) = (target.texture.width(), target.texture.height());
        self.material.set_uniform("texel", vec2(1.0 / w, 1.0 / h));
        self.material.set_uniform("focus", lens.focus / h);
        self.material.set_uniform("band", lens.band);
        self.material.set_uniform("ramp", lens.ramp);
        self.material.set_uniform("blur", lens.blur);
        self.material.set_uniform("bloom", lens.bloom);
        self.material.set_uniform("glow_radius", h * 0.025);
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
