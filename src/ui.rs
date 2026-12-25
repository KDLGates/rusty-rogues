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

/// The width `text` takes at `size`, allowing for the second strike that gives it weight.
pub fn width(text: &str, size: f32) -> f32 {
    measure_text(text, None, size as u16, 1.0).width + if size < BOLD_BELOW { 1.0 } else { 0.0 }
}

/// Draws `text` with its baseline at `y`: heavy, and outlined in black so it reads over any ground.
pub fn text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let bold = size < BOLD_BELOW;
    let ring = Color::new(0.0, 0.0, 0.0, color.a * 0.85);
    // One pixel of outline up to the mid sizes, then two for the bigger type.
    let r = if size >= 40.0 { 2.0 } else { 1.0 };
    for (dx, dy) in
        [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)]
    {
        draw_text(text, x + dx * r, y + dy * r, size, ring);
        if bold {
            draw_text(text, x + dx * r + 1.0, y + dy * r, size, ring);
        }
    }
    // A soft drop beneath the ring, as before, to lift it off a bright floor.
    draw_text(text, x + 2.0, y + 2.0, size, Color::new(0.0, 0.0, 0.0, color.a * 0.5));
    draw_text(text, x, y, size, color);
    if bold {
        draw_text(text, x + 1.0, y, size, color);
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
    fn factor_clamps_rather_than_panics() {
        for (i, (_, f)) in SIZES.iter().enumerate() {
            assert_eq!(factor(i), *f);
        }
        assert_eq!(factor(99), SIZES[SIZES.len() - 1].1);
        // The static's starting value is the default size.
        assert_eq!(scale(), factor(DEFAULT_SIZE));
    }
}
