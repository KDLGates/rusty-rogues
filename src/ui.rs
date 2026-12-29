//! Text and sizing for the interface, so it reads on a small screen.
//!
//! The built-in font is thin, and thin strokes vanish at 16 to 24 pixels over a dark, busy
//! picture. Text drawn here is struck twice, a pixel apart, to give it weight, and ringed in
//! black so it holds up over the lit floor as much as the dark. Large display type (titles,
//! the death card) is left as it was: it is big enough already.
//!
//! Interface size is a setting (`Settings::text_size`): the HUD multiplies its measurements
//! by `scale()`, which the main loop sets from the option each frame.

use macroquad::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// The choices the Options page cycles through: a label and the factor it scales the HUD by.
pub const SIZES: [(&str, f32); 3] = [("Normal", 1.0), ("Large", 1.25), ("Huge", 1.5)];

/// What new settings start at: the large size, which is easy to read in a window of a laptop's size.
pub const DEFAULT_SIZE: usize = 1;

/// Text this big and over is drawn single-struck: it needs no extra weight.
const BOLD_BELOW: f32 = 34.0;

static SCALE: AtomicU32 = AtomicU32::new(0x3fa0_0000); // 1.25

/// The factor the HUD's measurements are multiplied by.
pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Sets the factor from an index into `SIZES`.
pub fn set_size(index: usize) {
    SCALE.store(factor(index).to_bits(), Ordering::Relaxed);
}

/// The factor for an index into `SIZES`; past the end is the largest.
pub fn factor(index: usize) -> f32 {
    SIZES[index.min(SIZES.len() - 1)].1
}

/// A length in design pixels, scaled to the interface size.
pub fn px(v: f32) -> f32 {
    v * scale()
}

/// How much larger than its own pixels a menu is being drawn (1 outside `in_menu`).
static MENU: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0

/// The least room menus and dialogue lay themselves out in. A window too small to magnify this
/// much shows them nearer their own size.
const MENU_ROOM: Vec2 = vec2(900.0, 680.0);

/// The magnification for menus in a window of `window` pixels at interface scale `scale`.
fn menu_factor(window: Vec2, scale: f32) -> f32 {
    scale.min(window.x / MENU_ROOM.x).min(window.y / MENU_ROOM.y).max(1.0)
}

fn menu_scale() -> f32 {
    f32::from_bits(MENU.load(Ordering::Relaxed))
}

/// Draws a menu or a conversation magnified to the interface size. `draw` lays out in its own
/// pixels, asking this module (not macroquad) for `screen_width`, `screen_height`, `mouse_position`
/// and `measure_text`. The type is rasterized at the size it lands on screen, so it stays sharp.
pub fn in_menu<T>(draw: impl FnOnce() -> T) -> T {
    let window = vec2(macroquad::prelude::screen_width(), macroquad::prelude::screen_height());
    let k = menu_factor(window, scale());
    MENU.store(k.to_bits(), Ordering::Relaxed);
    let room = window / k;
    set_camera(&Camera2D { zoom: 2.0 / room, target: room * 0.5, ..Default::default() });
    let out = draw();
    set_default_camera();
    MENU.store(1.0f32.to_bits(), Ordering::Relaxed);
    out
}

/// The nearest magnification to `scale` that gives every pixel of a picture the same whole number
/// of screen pixels, so pixel art drawn in a menu stays even.
pub fn whole(scale: f32) -> f32 {
    let k = menu_scale();
    (scale * k).round().max(1.0) / k
}

pub fn screen_width() -> f32 {
    macroquad::prelude::screen_width() / menu_scale()
}

pub fn screen_height() -> f32 {
    macroquad::prelude::screen_height() / menu_scale()
}

pub fn mouse_position() -> (f32, f32) {
    let ((x, y), k) = (macroquad::prelude::mouse_position(), menu_scale());
    (x / k, y / k)
}

/// macroquad's `measure_text`, for the size the type is really rasterized at.
pub fn measure_text(text: &str, font: Option<&Font>, size: u16, font_scale: f32) -> TextDimensions {
    let k = menu_scale();
    macroquad::prelude::measure_text(text, font, (size as f32 * k) as u16, font_scale / k)
}

/// The width `text` takes at `size`, allowing for the second strike that gives it weight.
pub fn width(text: &str, size: f32) -> f32 {
    measure_text(text, None, size as u16, 1.0).width + if size < BOLD_BELOW { 1.0 } else { 0.0 }
}

/// Draws `text` with its baseline at `y`: heavy, and outlined in black so it reads over any ground.
pub fn text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let k = menu_scale();
    // From here on in real pixels, whatever the menu's magnification.
    let (x, y, size) = ((x * k).round(), (y * k).round(), size * k);
    let strike = |dx: f32, dy: f32, color: Color| {
        let params = TextParams { font_size: size as u16, font_scale: 1.0 / k, color, ..Default::default() };
        draw_text_ex(text, (x + dx) / k, (y + dy) / k, params);
    };
    let bold = size < BOLD_BELOW;
    let ring = Color::new(0.0, 0.0, 0.0, color.a * 0.85);
    // One pixel of outline up to the mid sizes, then two for the bigger type.
    let r = if size >= 40.0 { 2.0 } else { 1.0 };
    for (dx, dy) in
        [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)]
    {
        strike(dx * r, dy * r, ring);
        if bold {
            strike(dx * r + 1.0, dy * r, ring);
        }
    }
    // A soft drop beneath the ring, as before, to lift it off a bright floor.
    strike(2.0, 2.0, Color::new(0.0, 0.0, 0.0, color.a * 0.5));
    strike(0.0, 0.0, color);
    if bold {
        strike(1.0, 0.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_grow_and_the_default_is_one_of_them() {
        assert!(SIZES.windows(2).all(|w| w[0].1 < w[1].1));
        assert!(DEFAULT_SIZE < SIZES.len());
        assert_eq!(SIZES[0].1, 1.0, "the first is the design size");
    }

    #[test]
    fn menus_grow_with_the_text_size_but_always_have_room() {
        assert_eq!(menu_factor(vec2(1920.0, 1080.0), 1.25), 1.25);
        assert_eq!(menu_factor(vec2(800.0, 500.0), 1.5), 1.0, "never smaller than their own pixels");
        let k = menu_factor(vec2(1280.0, 800.0), 1.25);
        assert!(k > 1.0 && 800.0 / k >= MENU_ROOM.y - 0.01, "{k}");
    }

    #[test]
    fn factor_clamps_rather_than_panics() {
        for (i, (_, f)) in SIZES.iter().enumerate() {
            assert_eq!(factor(i), *f);
        }
        assert_eq!(factor(99), SIZES[SIZES.len() - 1].1);
        // The static's starting value is the default size.
        assert_eq!(scale(), factor(DEFAULT_SIZE));
    }
}
