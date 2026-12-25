//! The action bar: one framed slot with an icon for each thing the lamplighter can do on a key.
//!
//! Each slot shows what the ability is (a drawn icon), which key works it, how many are left, and
//! how long until it is ready (a dark wedge that sweeps away clockwise from the top, with the
//! seconds in the middle). A ready ability glows gold; a spent one dims. The icons are drawn from
//! shapes, not sheet cells, so they stay sharp at every interface size and cost no tileset slots.
//!
//! This is drawing only: it reads `Game` and never changes it.

use crate::game::{Game, QUEASY_TIME};
use crate::gamepad;
use crate::ui;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const GOLD: Color = Color::new(1.0, 0.82, 0.38, 1.0);
const GLASS: Color = Color::new(0.62, 0.78, 0.86, 1.0);

/// A slot's side and the gap between slots, in design pixels. The lettering shrinks less than the
/// frame would have it, to stay readable.
const SLOT: f32 = 36.0;
const GAP: f32 = 24.0;

/// What a slot shows besides its icon.
struct Slot<'a> {
    label: &'a str,
    key: &'a str,
    /// Seconds a wedge of dark covers the icon for, as a fraction left (1 just used, 0 ready).
    wait: f32,
    /// The seconds to write over the wedge, if any.
    seconds: Option<f32>,
    /// A number in the corner, with its colour.
    count: Option<(String, Color)>,
    /// 0 to 1, how strongly the frame glows.
    glow: f32,
    /// The icon is greyed: none left, or not to be used.
    spent: bool,
}

/// A wedge over the square at (`x`, `y`) of side `s`, covering the fraction `frac` of it,
/// from the top and sweeping anticlockwise as `frac` falls (so what is left of the wait is
/// the part still dark).
fn wedge(x: f32, y: f32, s: f32, frac: f32, color: Color) {
    if frac <= 0.0 {
        return;
    }
    let (cx, cy, half) = (x + s * 0.5, y + s * 0.5, s * 0.5);
    let steps = 64;
    let on_edge = |a: f32| {
        let (dx, dy) = (a.cos(), a.sin());
        let k = half / dx.abs().max(dy.abs());
        vec2(cx + dx * k, cy + dy * k)
    };
    // The dark part runs clockwise from the sweep's head to the top: it starts where the lit
    // part ends, at `1 - frac` of the way round, and finishes at the top.
    let start = -FRAC_PI_2 + (1.0 - frac) * TAU;
    let sweep = frac * TAU;
    for k in 0..steps {
        let (a0, a1) = (start + sweep * k as f32 / steps as f32, start + sweep * (k + 1) as f32 / steps as f32);
        draw_triangle(vec2(cx, cy), on_edge(a0), on_edge(a1), color);
    }
}

/// Plain lamp oil's flame, the colour of the flare's icon until a rarer oil is in the lamp.
const FLAME: Color = Color::new(1.0, 0.72, 0.25, 1.0);

/// The lamp flare: a flame in a ring of rays, burning `flame`. `t` turns the rays; a ready flare turns them slowly.
pub fn flare_icon(cx: f32, cy: f32, r: f32, t: f32, flame: Color, tint: Color) {
    let toward_white = |c: f32| c + (1.0 - c) * 0.55;
    let core = Color::new(
        toward_white(flame.r) * tint.r,
        toward_white(flame.g) * tint.g,
        toward_white(flame.b) * tint.b,
        tint.a,
    );
    let ray = Color::new(flame.r * tint.r, flame.g * tint.g, flame.b * tint.b, tint.a);
    for k in 0..12 {
        let a = t + k as f32 / 12.0 * TAU;
        let (inner, outer) = (r * 0.55, if k % 2 == 0 { r * 1.0 } else { r * 0.8 });
        draw_line(
            cx + a.cos() * inner,
            cy + a.sin() * inner,
            cx + a.cos() * outer,
            cy + a.sin() * outer,
            r * 0.14,
            ray,
        );
    }
    draw_circle(cx, cy, r * 0.5, Color::new(0.45 * ray.r, 0.4 * ray.g, 0.35 * ray.b, tint.a));
    // The flame: a teardrop, a point above a round belly.
    draw_circle(cx, cy + r * 0.08, r * 0.3, core);
    draw_triangle(vec2(cx - r * 0.27, cy), vec2(cx + r * 0.27, cy), vec2(cx, cy - r * 0.46), core);
    draw_circle(cx, cy + r * 0.12, r * 0.14, Color::new(1.0 * tint.r, 1.0 * tint.g, 0.9 * tint.b, tint.a));
}

/// A potion flask: a round glass belly, a neck, a cork, and the draught in it.
pub fn flask_icon(cx: f32, cy: f32, r: f32, tint: Color) {
    let glass = Color::new(GLASS.r * tint.r, GLASS.g * tint.g, GLASS.b * tint.b, tint.a);
    let red = Color::new(0.85 * tint.r, 0.16 * tint.g, 0.22 * tint.b, tint.a);
    let (bx, by, br) = (cx, cy + r * 0.28, r * 0.62);
    // The neck and its lip.
    draw_rectangle(cx - r * 0.17, cy - r * 0.62, r * 0.34, r * 0.6, glass);
    draw_rectangle(cx - r * 0.26, cy - r * 0.7, r * 0.52, r * 0.14, glass);
    draw_rectangle(
        cx - r * 0.2,
        cy - r * 0.98,
        r * 0.4,
        r * 0.3,
        Color::new(0.62 * tint.r, 0.4 * tint.g, 0.22 * tint.b, tint.a),
    );
    // The body: glass, the draught inside it, and a glint.
    draw_circle(bx, by, br, glass);
    draw_circle(bx, by + br * 0.1, br * 0.8, red);
    draw_circle(
        bx - br * 0.32,
        by - br * 0.15,
        br * 0.16,
        Color::new(1.0 * tint.r, 0.85 * tint.g, 0.85 * tint.b, tint.a * 0.9),
    );
}

/// A framed slot with `icon` drawn inside by the caller's closure, given its centre and radius.
fn draw_slot(x: f32, y: f32, s: f32, slot: &Slot, time: f32, icon: impl Fn(f32, f32, f32, Color)) {
    let u = ui::scale();
    let pulse = 0.5 + 0.5 * (time * 4.0).sin();
    // The glow halo sits behind the frame.
    if slot.glow > 0.0 {
        let halo = 3.0 * u * (0.6 + 0.4 * pulse);
        draw_rectangle(
            x - halo,
            y - halo,
            s + 2.0 * halo,
            s + 2.0 * halo,
            Color::new(1.0, 0.8, 0.35, slot.glow * (0.12 + 0.14 * pulse)),
        );
    }
    draw_rectangle(x, y, s, s, Color::new(0.05, 0.04, 0.07, 0.86));
    let tint = if slot.spent { Color::new(0.45, 0.45, 0.5, 0.7) } else { WHITE };
    icon(x + s * 0.5, y + s * 0.5 - s * 0.02, s * 0.36, tint);
    wedge(x, y, s, slot.wait, Color::new(0.0, 0.0, 0.0, 0.62));
    let edge = if slot.glow > 0.0 {
        Color::new(1.0, 0.82, 0.4, 0.55 + 0.45 * slot.glow)
    } else {
        Color::new(0.8, 0.75, 0.7, 0.45)
    };
    draw_rectangle_lines(x, y, s, s, 2.0 * u.min(1.5), edge);

    if let Some(secs) = slot.seconds {
        let label = format!("{}", secs.ceil() as i32);
        let size = s * 0.5;
        ui::text(
            &label,
            (x + (s - ui::width(&label, size)) * 0.5).round(),
            (y + s * 0.5 + size * 0.32).round(),
            size,
            WHITE,
        );
    }
    // The key's cap sits on the frame's bottom edge.
    let ksize = ui::px(12.0);
    let kw = ui::width(slot.key, ksize).max(ksize * 0.8) + ui::px(5.0);
    let kh = ksize + ui::px(3.0);
    let (kx, ky) = (x + (s - kw) * 0.5, y + s - kh * 0.5);
    draw_rectangle(kx, ky, kw, kh, Color::new(0.1, 0.09, 0.12, 0.96));
    draw_rectangle_lines(kx, ky, kw, kh, 1.0, if slot.glow > 0.0 { GOLD } else { Color::new(0.75, 0.72, 0.7, 0.8) });
    ui::text(
        slot.key,
        (kx + (kw - ui::width(slot.key, ksize)) * 0.5).round(),
        (ky + kh - ui::px(3.5)).round(),
        ksize,
        WHITE,
    );

    if let Some((n, color)) = &slot.count {
        let csize = ui::px(13.0);
        let cw = ui::width(n, csize) + ui::px(5.0);
        let ch = csize + ui::px(2.0);
        draw_rectangle(x + s - cw * 0.65, y - ch * 0.35, cw, ch, Color::new(0.06, 0.05, 0.08, 0.95));
        draw_rectangle_lines(x + s - cw * 0.65, y - ch * 0.35, cw, ch, 1.0, *color);
        ui::text(
            n,
            (x + s - cw * 0.65 + ui::px(2.5)).round(),
            (y - ch * 0.35 + csize - ui::px(1.0)).round(),
            csize,
            *color,
        );
    }
    // The ability's name under the slot.
    let lsize = ui::px(13.0);
    let lw = ui::width(slot.label, lsize);
    let ink = if slot.spent { GRAY } else { Color::new(0.93, 0.9, 0.84, 1.0) };
    ui::text(slot.label, (x + (s - lw) * 0.5).round(), (y + s + kh * 0.5 + lsize).round(), lsize, ink);
}

/// How tall the bar stands, in pixels, from the top of its slots to the foot of its labels, at
/// interface scale `u`.
fn bar_height_at(u: f32) -> f32 {
    (SLOT + 7.5 + 13.0 + 5.0) * u
}

/// The bar's height at the current interface size.
pub fn bar_height() -> f32 {
    bar_height_at(ui::scale())
}

/// Where the bar's left edge falls, so the message log can stop short of it in a narrow window.
pub fn left_edge(g: &Game) -> f32 {
    ((screen_width() - bar_width(g)) * 0.5).round()
}

/// The slots and the gap between them, in pixels: the flare has a slot only below ground.
fn bar_width(g: &Game) -> f32 {
    let (s, gap) = (ui::px(SLOT).round(), ui::px(GAP).round());
    if g.depth > 0 { 2.0 * s + gap } else { s }
}

/// Draws the bar bottom-centre: the potion everywhere, and the lamp flare below ground.
pub fn draw_action_bar(g: &Game) {
    let (s, gap) = (ui::px(SLOT).round(), ui::px(GAP).round());
    let flare = g.depth > 0;
    // Clear of the controls hint along the foot of the screen.
    let y = screen_height() - bar_height() - ui::px(30.0);
    let x = left_edge(g);

    // The potion: a count out of the pouch's size, a wedge for the settling after a drink.
    let hurt = g.player().hp < g.player().max_hp;
    let queasy = g.queasy > 0.0;
    let none = g.potions <= 0;
    let slot = Slot {
        label: "Potion",
        key: gamepad::hint("Q", "X"),
        wait: if queasy { g.queasy / QUEASY_TIME } else { 0.0 },
        seconds: queasy.then_some(g.queasy),
        count: Some((
            format!("{}/{}", g.potions, g.potion_cap()),
            if none { Color::new(1.0, 0.4, 0.4, 1.0) } else { WHITE },
        )),
        // Glows while drinking, and ready to be drunk when hurt.
        glow: if g.drinking > 0.0 {
            1.0
        } else if hurt && !queasy && !none && g.player().hp * 2 < g.player().max_hp {
            0.7
        } else {
            0.0
        },
        spent: none,
    };
    draw_slot(x, y, s, &slot, g.time, flask_icon);

    if flare {
        let left = g.flare_cooldown();
        let ready = left <= 0.0;
        let slot = Slot {
            label: g.oil.map_or("Flare", |id| id.oil().flare),
            key: gamepad::hint("F", "Y"),
            wait: left,
            seconds: (!ready).then_some(g.flare_ready),
            count: None,
            glow: if ready { 1.0 } else { 0.0 },
            spent: false,
        };
        let t = if ready { g.time * 0.6 } else { 0.0 };
        let flame = g.oil.map_or(FLAME, |id| id.oil().colour);
        draw_slot(x + s + gap, y, s, &slot, g.time, |cx, cy, r, tint| flare_icon(cx, cy, r, t, flame, tint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_taller_at_bigger_sizes_and_stays_a_modest_size() {
        let mut last = 0.0;
        for (_, u) in ui::SIZES {
            let h = bar_height_at(u);
            assert!(h > last && h < 160.0, "{h}");
            last = h;
        }
    }
}
