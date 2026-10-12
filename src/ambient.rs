//! Ambient motion: small, purely cosmetic movement that makes a place feel
//! lived in. Cavern drips fall from the ceiling and ring the floor, a bat now
//! and then crosses the edge of the lamp's light, chimneys smoke in Hollowmere
//! and moths flutter round its lights.
//!
//! Everything here is a pure function of the clock and the map, never touching
//! the game's random numbers or state, so it can neither change a run nor
//! desync a save. The `Settings::ambient` option turns the lot off.

use crate::game::Game;
use crate::map::{Map, Tile};
use crate::render::{View, hash, light, tiles_in_view};
use macroquad::prelude::*;

/// Ambient motion on the ground, under the figures: drips and their rings.
pub fn on_ground(g: &Game, v: &View) {
    if g.map.theme.def().motion.drips {
        draw_drips(g, v);
    }
}

/// Ambient motion in the air, over the figures: a bat, smoke, moths.
pub fn in_air(g: &Game, v: &View) {
    let motion = g.map.theme.def().motion;
    if motion.bats {
        draw_bat(g, v);
    }
    if motion.chimneys {
        draw_smoke(g, v);
    }
    if motion.moths {
        draw_moths(g, v);
    }
}

/// One world pixel of art, in screen pixels.
fn texel(v: &View) -> f32 {
    v.tpx / 16.0
}

/// A square `size` texels across, centred on world position `at`.
fn speck(v: &View, at: Vec2, size: f32, color: Color) {
    let s = v.at(at);
    let side = (size * texel(v)).max(1.0);
    draw_rectangle(
        (s.x - side / 2.0).round(),
        (s.y - side / 2.0).round(),
        side.round().max(1.0),
        side.round().max(1.0),
        color,
    );
}

// --- Cavern drips --------------------------------------------------------

/// Roughly one wall face in this many has a drip.
const DRIP_ONE_IN: u32 = 6;

/// Where a drip is in its cycle.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Drip {
    /// A bead swelling at the stalactite, from 0 to 1.
    Swell(f32),
    /// Falling to the floor, from 0 to 1.
    Fall(f32),
    /// The ring spreading where it landed, from 0 to 1.
    Splash(f32),
    /// Between drips.
    Still,
}

const SWELL: f32 = 0.7;
const FALL: f32 = 0.3;
const SPLASH: f32 = 0.45;

/// How long a drip cycle lasts for the wall tile hashed to `h`: a few seconds,
/// differing from tile to tile so the drips never fall in step.
fn drip_period(h: u32) -> f32 {
    3.0 + ((h >> 8) % 60) as f32 / 10.0
}

fn drip_stage(h: u32, time: f32) -> Drip {
    let period = drip_period(h);
    let t = (time + ((h >> 16) % 1000) as f32 / 1000.0 * period).rem_euclid(period);
    if t < SWELL {
        Drip::Swell(t / SWELL)
    } else if t < SWELL + FALL {
        Drip::Fall((t - SWELL) / FALL)
    } else if t < SWELL + FALL + SPLASH {
        Drip::Splash((t - SWELL - FALL) / SPLASH)
    } else {
        Drip::Still
    }
}

/// Whether the wall at `p` drips onto the ground below it.
fn drips(map: &Map, p: IVec2) -> Option<u32> {
    let below = p + IVec2::Y;
    let h = hash(p, 0xD21B);
    (map.tile(p) == Tile::Wall && map.tile(below).walkable() && h.is_multiple_of(DRIP_ONE_IN)).then_some(h)
}

fn draw_drips(g: &Game, v: &View) {
    let water = Color::new(0.65, 0.82, 1.0, 1.0);
    for p in tiles_in_view(g, v) {
        let Some(h) = drips(&g.map, p) else { continue };
        let below = p + IVec2::Y;
        if !g.map.is_visible(below) {
            continue;
        }
        // Only the lamp's light shows them; they glint at its edge too.
        let lit = (0.25 + light(g, below.as_vec2() + vec2(0.5, 0.5))).clamp(0.0, 1.0);
        let x = p.x as f32 + 0.3 + ((h >> 4) % 40) as f32 / 100.0;
        let top = p.y as f32 + 0.97;
        let floor = below.y as f32 + 0.55;
        match drip_stage(h, g.time) {
            Drip::Swell(t) => speck(v, vec2(x, top), 1.0 + 0.8 * t, Color { a: lit * (0.35 + 0.65 * t), ..water }),
            Drip::Fall(t) => {
                let y = top + (floor - top) * t * t;
                speck(v, vec2(x, y), 1.6, Color { a: lit, ..water });
                speck(v, vec2(x, y - 0.12), 1.0, Color { a: lit * 0.5, ..water });
            }
            Drip::Splash(t) => {
                // A flat ring, widening and fading, with a spark thrown up at first.
                let r = (0.06 + 0.26 * t) * v.tpx;
                let s = v.at(vec2(x, floor));
                draw_ellipse_lines(
                    s.x,
                    s.y,
                    r,
                    r * 0.45,
                    0.0,
                    (texel(v) * 0.6).max(2.0),
                    Color { a: lit * 0.8 * (1.0 - t), ..water },
                );
                if t < 0.35 {
                    speck(v, vec2(x, floor - 0.2 * t), 1.0, Color { a: lit * 0.8, ..water });
                }
            }
            Drip::Still => {}
        }
    }
}

// --- Bats ----------------------------------------------------------------

/// A bat passes about this often, in seconds.
const BAT_EVERY: f32 = 27.0;
/// How long a pass takes.
const BAT_PASS: f32 = 3.4;

/// A bat on the wing: where it is relative to the lamplighter, how visible,
/// and which way its wings are beating.
#[derive(Clone, Copy, Debug)]
struct Bat {
    at: Vec2,
    alpha: f32,
    wings_up: bool,
}

/// The bat crossing the edge of a light of the given `radius` at `time`, if any.
/// It swings round the lamplighter in an arc where the light is thinning, darting
/// about as it goes, and arrives and leaves out of the dark. Passes come about
/// once in `BAT_EVERY` seconds, at times that differ from level to level.
fn bat(depth: i32, time: f32, radius: f32) -> Option<Bat> {
    let n = (time / BAT_EVERY).floor();
    let h = hash(ivec2(n as i32, depth), 0xBA7);
    // One epoch in four goes by without a bat.
    if h.is_multiple_of(4) {
        return None;
    }
    let start = n * BAT_EVERY + ((h >> 4) % 1000) as f32 / 1000.0 * (BAT_EVERY - BAT_PASS);
    let p = (time - start) / BAT_PASS;
    if !(0.0..1.0).contains(&p) {
        return None;
    }
    let sweep = if (h >> 14) & 1 == 0 { 1.0 } else { -1.0 };
    let angle = ((h >> 16) % 628) as f32 / 100.0 + sweep * (p - 0.5) * 2.4;
    // Wandering in and out and up and down, as bats do.
    let r = radius * (0.64 + 0.08 * (p * 11.0).sin()) + (p * 23.0).sin() * 0.15;
    let at = vec2(angle.cos(), angle.sin() * 0.8) * r + vec2(0.0, (p * 17.0).sin() * 0.2);
    let fade = (p / 0.15).min((1.0 - p) / 0.15).clamp(0.0, 1.0);
    Some(Bat { at, alpha: fade, wings_up: (time * 15.0) as i32 % 2 == 0 })
}

fn draw_bat(g: &Game, v: &View) {
    if g.dead {
        return;
    }
    let radius = g.light_radius() as f32;
    let Some(b) = bat(g.depth, g.time, radius) else { return };
    let s = v.at(g.player().draw + vec2(0.5, 0.5) + b.at);
    // A bat's pixel is a texel and a half, so it reads at a glance.
    let t = texel(v) * 1.5;
    let color = Color::new(0.02, 0.015, 0.03, 0.95 * b.alpha);
    // Ears and body, then the wings, whose tips beat up and down.
    let tip = if b.wings_up { -1.0 } else { 1.0 };
    let shape = [
        (-1.0, -2.0),
        (1.0, -2.0),
        (0.0, -1.0),
        (0.0, 0.0),
        (0.0, 1.0),
        (-1.0, 0.0),
        (1.0, 0.0),
        (-2.0, tip * 0.5),
        (2.0, tip * 0.5),
        (-3.0, tip),
        (3.0, tip),
        (-4.0, tip * 1.5),
        (4.0, tip * 1.5),
    ];
    for (dx, dy) in shape {
        draw_rectangle((s.x + dx * t).round(), (s.y + dy * t).round(), t.ceil(), t.ceil(), color);
    }
}

// --- Chimney smoke -------------------------------------------------------

/// Puffs rising from each chimney at once.
const PUFFS: u32 = 5;
/// How long a puff takes to rise and fade, in seconds.
const PUFF_LIFE: f32 = 6.0;

/// Whether `p` is a stretch of a house's north wall, where a wall fronts wooden floor.
fn roofline(map: &Map, p: IVec2) -> bool {
    map.tile(p) == Tile::Wall && map.tile(p + IVec2::Y) == Tile::Wood && map.tile(p - IVec2::Y) != Tile::Wall
}

/// A chimney on a house's north wall: the stretch of wall whose hash is lowest
/// within five tiles either side, so a house has one or two and they keep apart.
fn chimney(map: &Map, p: IVec2) -> Option<u32> {
    let h = hash(p, 0xC41);
    let lowest = roofline(map, p)
        && (-5..=5).all(|dx| {
            let q = p + ivec2(dx, 0);
            dx == 0 || !roofline(map, q) || hash(q, 0xC41) > h
        });
    lowest.then_some(h)
}

/// How far a puff has risen, from 0 (just left the chimney) to 1 (gone), for
/// puff `k` of a chimney hashed to `h`.
fn puff(h: u32, k: u32, time: f32) -> f32 {
    let offset = (h >> 8) % 100;
    (time / PUFF_LIFE + k as f32 / PUFFS as f32 + offset as f32 / 100.0).rem_euclid(1.0)
}

fn draw_smoke(g: &Game, v: &View) {
    for p in tiles_in_view(g, v) {
        let Some(h) = chimney(&g.map, p) else { continue };
        if !g.map.is_visible(p) {
            continue;
        }
        let base = p.as_vec2() + vec2(0.5, 0.3);
        for k in 0..PUFFS {
            let t = puff(h, k, g.time);
            // Drifts east on a light wind, wavering as it climbs, and thins out.
            let sway = (t * 7.0 + h as f32).sin() * 0.12 * t;
            let at = base + vec2(0.7 * t * t + sway, -1.9 * t);
            let alpha = 0.4 * (1.0 - t) * (t / 0.08).min(1.0);
            // Soft puffs, small at the chimney and spreading as they thin.
            let s = v.at(at);
            draw_circle(s.x, s.y, (1.2 + 2.2 * t) * texel(v), Color::new(0.82, 0.8, 0.84, alpha));
        }
    }
}

// --- Moths ---------------------------------------------------------------

/// Where moth `k` is, relative to the light it circles, at `time`: round and
/// round in a loop that drifts in and out and jinks now and then.
fn moth(k: u32, time: f32) -> Vec2 {
    let phase = hash(ivec2(k as i32, 3), 0x3077) % 628;
    let phase = phase as f32 / 100.0;
    let angle = time * (1.6 + 0.35 * (k % 3) as f32) + phase + (time * 2.3 + phase).sin() * 1.1;
    let r = 0.3 + 0.2 * (time * 0.8 + phase * 2.0).sin();
    vec2(angle.cos() * r, angle.sin() * r * 0.7)
}

fn draw_moths(g: &Game, v: &View) {
    // They keep to lights: the lamplighter's lantern and the sign over Mara's door.
    let me = g.player();
    let lantern = me.draw + vec2(if me.flip { 1.5 } else { 14.5 } / 16.0, 6.0 / 16.0);
    let mut lights = vec![(lantern, 3)];
    for &(sign, _) in &g.map.signs {
        if g.map.is_visible(sign) {
            lights.push((sign.as_vec2() + vec2(0.5, 0.4), 3));
        }
    }
    for (source, moths) in lights {
        for k in 0..moths {
            let at = source + moth(k, g.time);
            let wing = (g.time * 19.0 + k as f32 * 1.3) as i32 % 2 == 0;
            let color = Color::new(0.97, 0.93, 0.8, 0.85);
            // Wings open as a pale pair either side of the body, then close.
            speck(v, at, 1.3, color);
            if wing {
                speck(v, at - vec2(0.09, 0.03), 1.1, Color { a: 0.6, ..color });
                speck(v, at + vec2(0.09, -0.03), 1.1, Color { a: 0.6, ..color });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::themes::Theme;
    use crate::rng::Rng;

    #[test]
    fn a_drip_cycles_through_every_stage() {
        for h in [1u32, 0xDEAD, 0x1234_5678, 0xFFFF_FFFF] {
            let period = drip_period(h);
            let mut seen = [false; 4];
            for i in 0..(period * 200.0) as i32 {
                match drip_stage(h, i as f32 * 0.01) {
                    Drip::Swell(t) | Drip::Fall(t) | Drip::Splash(t) => assert!((0.0..=1.0).contains(&t)),
                    Drip::Still => {}
                }
                seen[match drip_stage(h, i as f32 * 0.01) {
                    Drip::Swell(_) => 0,
                    Drip::Fall(_) => 1,
                    Drip::Splash(_) => 2,
                    Drip::Still => 3,
                }] = true;
            }
            assert!(seen.iter().all(|&s| s), "hash {h:#x} skipped a stage: {seen:?}");
        }
    }

    #[test]
    fn drip_periods_differ_between_tiles() {
        let periods: Vec<u32> = (0..40).map(|i| (drip_period(hash(ivec2(i, 5), 0xD21B)) * 10.0) as u32).collect();
        let first = periods[0];
        assert!(periods.iter().any(|&p| p != first), "every drip shares one period");
        assert!(periods.iter().all(|&p| (30..=90).contains(&p)));
    }

    #[test]
    fn a_bat_passes_now_and_then_near_the_edge_of_the_light() {
        let radius = 6.0;
        let mut flying = 0;
        let steps = 20_000;
        for i in 0..steps {
            let time = i as f32 * 0.05;
            if let Some(b) = bat(3, time, radius) {
                flying += 1;
                let d = b.at.length();
                assert!(d > radius * 0.35 && d < radius * 0.9, "bat at {d} tiles, light reaches {radius}");
                assert!((0.0..=1.0).contains(&b.alpha));
            }
        }
        // Present for a small share of the time, and at all.
        let share = flying as f32 / steps as f32;
        assert!(share > 0.03 && share < 0.25, "a bat is about {:.0}% of the time", share * 100.0);
    }

    #[test]
    fn bats_come_at_different_times_on_different_levels() {
        let when = |depth| (0..2000).find(|&i| bat(depth, i as f32 * 0.05, 5.0).is_some());
        let times: Vec<_> = (1..8).map(when).collect();
        assert!(times.iter().any(|t| *t != times[0]), "every level's bat comes at once: {times:?}");
    }

    #[test]
    fn smoke_rises_and_thins() {
        for k in 0..PUFFS {
            for i in 0..600 {
                let t = puff(7, k, i as f32 * 0.05);
                assert!((0.0..1.0).contains(&t));
            }
        }
        // Each puff is a fifth of a life behind the last.
        let a = puff(7, 0, 1.0);
        let b = puff(7, 1, 1.0);
        assert!(((b - a).rem_euclid(1.0) - 1.0 / PUFFS as f32).abs() < 1e-4);
    }

    #[test]
    fn moths_stay_near_their_light() {
        for k in 0..4 {
            for i in 0..1000 {
                assert!(moth(k, i as f32 * 0.1).length() <= 0.51);
            }
        }
    }

    #[test]
    fn hollowmere_has_chimneys_and_caverns_have_drips() {
        let town = crate::map::generate(0, &mut Rng::new(1));
        let chimneys = (0..town.h)
            .flat_map(|y| (0..town.w).map(move |x| ivec2(x, y)))
            .filter(|&p| chimney(&town, p).is_some())
            .count();
        assert!((4..=9).contains(&chimneys), "{chimneys} chimneys");
        let cave = crate::map::generate(6, &mut Rng::new(1));
        assert_eq!(cave.theme, Theme::Caverns);
        let drips = (0..cave.h)
            .flat_map(|y| (0..cave.w).map(move |x| ivec2(x, y)))
            .filter(|&p| drips(&cave, p).is_some())
            .count();
        assert!(drips >= 10, "{drips} drips");
    }
}
