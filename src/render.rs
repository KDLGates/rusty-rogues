//! Drawing: world (terrain, items, actors, effects) and the HUD.

use crate::abilities;
use crate::ambient;
use crate::bounty::Stage;
use crate::content::monsters::{Bit, Motion, Stain};
use crate::content::props::{Decor, Form};
use crate::content::quest::{Milestone, QUEST};
use crate::content::themes::{Motes, PLAIN, Palette, Theme};
use crate::content::town::{BELFRY, TOWN};
use crate::curio::CurioId;
use crate::deeds::Gesture;
use crate::door;
use crate::game::RAGE_WARNING;
use crate::game::{
    Actor, FALL_DROP, FALL_END, FALL_TOPPLE, FLARE_GLOW, FLASH_RED, Fall, GESTURE_SECS, GHOST_LIFE, Game, ItemKind,
    Npc, SIGN_BODY, SIGN_BODY_LINE, SIGN_TITLE, SIGN_TITLE_LINE, SPEECH_SECS, TEXT_LIFE, WELL_BURST, WELL_CLIMB,
    WELL_DRY, WELL_OUT, WELL_RIM, Walker, stride_frame,
};
use crate::gamepad;
use crate::lore;
use crate::map::{self, Map, Tile};
use crate::masonry::{self, Corner, Facing, Lighting, Panel, Pile};
use crate::menu::{self, Settings};
use crate::oil::OilId;
use crate::post::{self, Lens, Post};
use crate::tileset::{self as ts, Pose, TILE, Tileset};
use crate::townsfolk::Slot;
use crate::ui;
use crate::voxel::{self, Prop};
use macroquad::prelude::*;

/// Maps world positions (tile units) to screen pixels.
pub struct View {
    origin: Vec2,
    pub tpx: f32,
    pub zoom: f32,
    /// The lens's ground tilt, for things drawn over the lens that must line up
    /// with the tilted world; the world itself is drawn flat and tilted after.
    tilt: f32,
    /// Light from sources other than the lamp, tile by tile.
    glow: Glow,
    /// How far the lamp has cooled towards blue, from 0 to 1 (see `trouble`).
    cool: f32,
    /// Whether figures get a dark outline (see `outline`).
    outlines: bool,
}

impl View {
    pub fn at(&self, p: Vec2) -> Vec2 {
        let flat = self.origin + p * self.tpx;
        if self.tilt == 0.0 {
            flat.round()
        } else {
            post::project(flat, vec2(screen_width(), screen_height()), self.tilt).round()
        }
    }
}

/// Seconds before it hatches that an egg-sac starts to quiver.
const HATCH_WOBBLE: f32 = 1.5;
/// How far the ground leans away from the camera under the lens.
const GROUND_TILT: f32 = 0.27;
/// The lens's blur at full strength, as a fraction of the screen height.
const LENS_BLUR: f32 = 0.008;
/// How tall walls stand, in tiles, where nothing behind them needs seeing.
const WALL_HEIGHT: f32 = 1.6;
/// How much bigger the top of a wall is drawn than its foot, per tile of height: it is nearer the
/// camera, so walls show the side facing the middle of the screen.
const LOOM: f32 = 0.12;
/// How strongly the lamp picks out each stone, and how warm its pool is against the dark (see
/// `masonry::Lighting`).
const RELIEF: f32 = 0.6;
const GRADE: f32 = 0.8;

/// How far a prop's top shifts away from the middle of the screen per pixel of
/// height, per screen height it stands from the middle: a touch of perspective,
/// so props show the side facing the middle and turn as the player walks past.
const LEAN: f32 = 0.3;

/// Light from the dungeon itself: shrine candles, lit braziers, ember cracks
/// and pale fungus each cast a small coloured pool into the dark, beyond the
/// lamp's own. `of` works out how much of each colour falls on every tile, which
/// is added to the lamp's light wherever that tile is drawn.
struct Glow {
    w: i32,
    light: Vec<[f32; 3]>,
}

/// One pool of light: where it comes from, its colour, how far it reaches (in
/// tiles) and how bright it is at its heart.
struct Source {
    at: IVec2,
    colour: [f32; 3],
    reach: f32,
    power: f32,
}

impl Glow {
    fn none() -> Self {
        Self { w: 0, light: Vec::new() }
    }

    /// The light the dungeon's own sources throw on the explored tiles of the
    /// level, each pool stopping at walls.
    fn of(g: &Game) -> Self {
        let map = &g.map;
        if g.depth == 0 || g.in_belfry() {
            return Self::none();
        }
        let mut sources = Vec::new();
        for i in 0..map.tiles.len() {
            if !map.explored[i] {
                continue;
            }
            let at = map.pos(i);
            let h = hash(at, 0x0DD5);
            let flicker = 0.88 + 0.12 * (g.time * 9.0 + (h % 31) as f32).sin();
            let def = map.decor[i].def();
            let (colour, reach, power) = match def.light {
                Some(light) if map.tiles[i] == Tile::Floor => {
                    let power = if def.burns {
                        match map::ember_phase(at, g.time) {
                            map::Ember::Dormant => 0.22,
                            map::Ember::Warning(k) => 0.3 + 0.3 * k,
                            map::Ember::Flaring => 1.0,
                        }
                    } else if def.glows {
                        light.power * flicker
                    } else {
                        light.power
                    };
                    (light.colour, light.reach, power)
                }
                _ => match map.theme.def().glimmer {
                    Some((odds, light)) if map.tiles[i] == Tile::Grass && h.is_multiple_of(odds) => {
                        (light.colour, light.reach, light.power)
                    }
                    _ => continue,
                },
            };
            sources.push(Source { at, colour, reach, power });
        }
        let mut light = vec![[0.0; 3]; map.tiles.len()];
        for s in &sources {
            let r = s.reach.ceil() as i32;
            for dy in -r..=r {
                for dx in -r..=r {
                    let q = s.at + ivec2(dx, dy);
                    let d = ivec2(dx, dy).as_vec2().length();
                    if d > s.reach || !map.in_bounds(q) || !map.explored[map.idx(q)] || !map.clear_line(s.at, q) {
                        continue;
                    }
                    let k = s.power * (1.0 - d / s.reach).powf(1.5);
                    let cell = &mut light[map.idx(q)];
                    for (c, m) in cell.iter_mut().zip(s.colour) {
                        *c += k * m;
                    }
                }
            }
        }
        Self { w: map.w, light }
    }

    /// The light thrown on tile `p`.
    fn at(&self, p: IVec2) -> [f32; 3] {
        if p.x < 0 || p.y < 0 || p.x >= self.w {
            return [0.0; 3];
        }
        self.light.get((p.y * self.w + p.x) as usize).copied().unwrap_or([0.0; 3])
    }
}

/// `c` with `light` added, as bright as a tint can be.
fn lit_by(c: Color, light: [f32; 3]) -> Color {
    Color::new((c.r + light[0]).min(1.0), (c.g + light[1]).min(1.0), (c.b + light[2]).min(1.0), c.a)
}

/// How much trouble the lamp is in, from 0 at half health or better to 1 near
/// death: it gutters and cools towards blue. Cosmetic: nothing else follows it.
fn trouble(g: &Game) -> f32 {
    let p = g.player();
    if g.dead { 1.0 } else { (1.0 - 2.0 * p.hp as f32 / p.max_hp as f32).clamp(0.0, 1.0) }
}

/// A torch colour cooled by `trouble`: amber towards a pale, cold blue.
fn cooled(torch: [f32; 3], trouble: f32) -> [f32; 3] {
    let cold = [0.62, 0.8, 1.0];
    std::array::from_fn(|i| torch[i] + (cold[i] - torch[i]) * trouble * 0.85)
}

/// How the theme looks (see `content::themes`).
fn palette(theme: Theme) -> &'static Palette {
    &theme.def().palette
}

/// What a tile is made of, for choosing its colour cast.
fn material(t: Tile) -> fn(&Palette) -> [f32; 3] {
    match t {
        Tile::Wall => |p| p.wall,
        Tile::Grass | Tile::Tree | Tile::Well | Tile::WellFull => |p| p.moss,
        Tile::Water => |p| p.water,
        Tile::Floor | Tile::Stairs | Tile::Stairwell | Tile::StairsUp | Tile::Rope | Tile::TowerLadder => |p| p.floor,
        Tile::Wood | Tile::Door | Tile::OpenDoor | Tile::BellRope | Tile::Bell | Tile::Hatch => |_| PLAIN,
    }
}

fn cast(c: Color, k: [f32; 3]) -> Color {
    Color::new((c.r * k[0]).min(1.0), (c.g * k[1]).min(1.0), (c.b * k[2]).min(1.0), c.a)
}

/// Cheap per-tile hash for scattering decorations.
pub fn hash(p: IVec2, salt: u32) -> u32 {
    let mut h = (p.x as u32).wrapping_mul(0x9E37_79B1) ^ (p.y as u32).wrapping_mul(0x85EB_CA77) ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// Draws the world and HUD. `titled` leaves out the death card and the controls
/// hint, which the title screen has its own of.
pub fn draw(g: &Game, tiles: &Tileset, settings: &Settings, post: &mut Post, titled: bool) {
    ui::set_size(settings.text_size);
    let pal = palette(g.map.theme);
    let tpx = TILE * settings.zoom;
    let screen = vec2(screen_width(), screen_height());
    let shake = if g.shake > 0.0 && settings.screen_shake {
        vec2((g.time * 91.0).sin(), (g.time * 73.0).cos()) * g.shake * 12.0
    } else {
        Vec2::ZERO
    };
    let origin = (screen * 0.5 - (g.camera + 0.5) * tpx + shake).round();
    let cool = trouble(g);
    let pal = &Palette { torch: cooled(pal.torch, cool), ..*pal };
    let glow = Glow::of(g);
    let view = View { origin, tpx, zoom: settings.zoom, tilt: 0.0, glow, cool, outlines: settings.outlines };

    // From the belfry, the town far below goes down first, onto its own layer.
    let below = g.town_below();
    if let Some((town, npcs, walkers)) = below {
        post.begin_soft(BELOW_SOFTEN);
        draw_town_below(g, town, npcs, walkers, tiles, &view);
    }
    if settings.tilt_shift {
        post.begin();
    } else {
        set_default_camera();
    }
    clear_background(pal.background);
    if below.is_some() {
        post.draw_soft();
    }

    draw_stair(g, tiles, &view, pal);
    draw_ground(g, tiles, &view, pal);
    draw_stair_kerbs(g, tiles, &view, pal, false);
    draw_walls(g, tiles, &view, pal, Walls::All);
    draw_remains(g, &view, pal);
    draw_well_puddles(g, &view);
    draw_pools(g, &view);
    draw_props(g, tiles, &view, pal);
    draw_landmarks(g, tiles, &view, pal);
    draw_walls(g, tiles, &view, pal, Walls::OverProps);
    draw_items(g, tiles, &view);
    if settings.ambient {
        ambient::on_ground(g, &view);
    }
    draw_townsfolk(g, tiles, &view);
    draw_chains(g, &view);
    draw_reeling(g, &view);
    draw_rage(g, &view);
    draw_cleaves(g, &view);
    draw_shocks(g, &view);
    draw_slag_landings(g, &view);
    draw_egg_sites(g, &view);
    if let Some(f) = &g.fall {
        draw_fall(g, f, tiles, &view);
    }
    draw_actors(g, tiles, &view);
    draw_slag_globs(g, &view);
    draw_props_in_front(g, tiles, &view, pal);
    draw_stair_kerbs(g, tiles, &view, pal, true);
    draw_walls(g, tiles, &view, pal, Walls::OverFigures);
    if settings.ambient {
        ambient::in_air(g, &view);
        draw_motes(g, &view, pal);
    }
    draw_well_water(g, &view);
    draw_level_up_halo(g, &view);
    draw_flare_burst(g, &view);
    draw_particles(g, &view);
    // The mist thins over figures, so a foe wading through it is never lost.
    if settings.tilt_shift {
        post.begin_figures();
        draw_items(g, tiles, &view);
        draw_townsfolk(g, tiles, &view);
        draw_actors(g, tiles, &view);
    }
    let tilt = if settings.tilt_shift { GROUND_TILT } else { 0.0 };
    // Words and bars are drawn over the lens, at the world's tilted positions.
    let over = View { tilt, ..view };
    if settings.tilt_shift {
        // Focus on the player's feet; the band and blur scale with the window.
        let h = screen_height();
        let focus = over.at(g.player().draw + vec2(0.5, 0.8)).y;
        let anchor = over.origin;
        let lamp = anchor + (g.player().draw + 0.5) * over.tpx;
        post.finish(&Lens {
            focus,
            band: 0.07,
            ramp: 0.34,
            blur: h * LENS_BLUR,
            bloom: 1.1,
            tilt,
            lamp,
            anchor,
            texel: settings.zoom * TILE / ts::SIZE as f32,
            time: g.time,
            night: settings.night.max(pal.night),
        });
    }
    // Words and bars stay sharp whatever the lens does.
    if g.depth > 0 || g.in_belfry() {
        draw_sign(g, &over);
    } else if !titled {
        draw_arrival(g);
    }
    draw_name_tags(g, &over);
    draw_speech(g, &over);
    draw_health_bars(g, &over);
    draw_floating_text(g, &over);
    draw_vignette(pal.vignette);
    if !titled {
        draw_blackout(g);
    }
    draw_hud(g, tiles, titled);
    if !titled {
        draw_curio_offer(g, tiles);
    }
    draw_boss_bar(g);
    draw_banner(g, tiles);
    draw_toast(g);
    if settings.minimap {
        draw_minimap(g);
    }
    if g.dead && !titled {
        draw_death(g);
    }
    if let Some(at) = g.bell_rung_at {
        draw_ending(g, g.time - at);
    }
}

/// Torch light falloff around the player, with a little flicker. Town is lit
/// by lanterns and windows, so it never gets as dark.
pub fn light(g: &Game, p: Vec2) -> f32 {
    // As the lamp fails it gutters: the same flicker, wilder.
    let gutter = 1.0 + trouble(g) * 3.0;
    let flicker = ((g.time * 7.3).sin() * 0.12 + (g.time * 12.7).sin() * 0.08) * gutter
        + trouble(g) * (g.time * 23.0).sin() * (g.time * 3.1).sin().max(0.0) * 0.5;
    let radius = ((g.light_radius() as f32 + 0.5 + flicker) * lamp_level(g)).max(0.05);
    let d = (p - g.player().draw).length();
    // The flare throws the light wide for an instant.
    let radius = radius + 2.5 * g.flare_glow / FLARE_GLOW;
    let ambient = palette(g.map.theme).ambient;
    let torch = ambient + (1.0 - ambient) * (1.0 - (d / radius).powi(2)).clamp(0.0, 1.0);
    torch.max(lantern_light(g, p, ambient))
}

/// How far a relit lantern's light reaches, in tiles.
const LANTERN_REACH: f32 = 5.5;

/// Light from the town's lamps once their restoration is paid for (the lanterns along
/// the north road): the town brightens in pools around each post, as bright as the torch
/// is close by.
fn lantern_light(g: &Game, p: Vec2, ambient: f32) -> f32 {
    if g.depth != 0 || g.in_belfry() {
        return 0.0;
    }
    let flicker = (g.time * 6.1).sin() * 0.03;
    TOWN.fixtures
        .iter()
        .filter(|f| f.done.def().halo && g.restored(f.by))
        .flat_map(|f| f.at)
        .map(|post| {
            let d = (p - (post.as_vec2() + vec2(0.5, 0.5))).length();
            ambient + (1.0 - ambient + flicker) * (1.0 - (d / LANTERN_REACH).powi(2)).clamp(0.0, 1.0)
        })
        .fold(0.0, f32::max)
}

/// How much of its light the lamp still gives: all of it, until the lamplighter
/// dies and it gutters out, stuttering as it goes.
fn lamp_level(g: &Game) -> f32 {
    let out = g.gutter();
    if out <= 0.0 {
        return 1.0;
    }
    let stutter = 0.6 + 0.4 * (g.time * 26.0).sin().abs();
    (1.0 - out).powf(1.3) * stutter
}

/// Torchlight of strength `l`, in the current theme's torch colour.
fn torch_in(pal: &Palette, l: f32) -> Color {
    Color::new(l * pal.torch[0], l * pal.torch[1], l * pal.torch[2], 1.0)
}

impl View {
    /// Torchlight on creatures and items: always the torch's own warm colour
    /// (cooled when the lamp is failing), with any glow falling on the tile at `at`.
    fn torch(&self, l: f32, at: Vec2) -> Color {
        let [r, g, b] = cooled([1.0, 0.92, 0.8], self.cool);
        lit_by(Color::new(l * r, l * g, l * b, 1.0), self.glow.at(at.round().as_ivec2()))
    }
}

/// The sprite for a tile of `map`, plus an optional overlay drawn on top of it.
fn tile_sprites(g: &Game, map: &Map, p: IVec2) -> (usize, Option<usize>) {
    let v = map.variant[map.idx(p)] as usize;
    let floor = if map.theme.is_cave() { ts::FLOOR_DIRT + v } else { ts::FLOOR_STONE + v };
    match map.tile(p) {
        Tile::Tree => (ts::GRASS + v % 2, Some(ts::TREE)),
        // Dungeon doors are hung in stone doorways, with flagstones under them.
        Tile::Door if map.theme != Theme::Town => (floor, Some(ts::DOOR)),
        Tile::OpenDoor if map.theme != Theme::Town => (floor, Some(ts::OPEN_DOOR)),
        Tile::Door => (ts::WOOD, Some(ts::DOOR)),
        Tile::OpenDoor => (ts::WOOD, Some(ts::OPEN_DOOR)),
        Tile::StairsUp | Tile::TowerLadder => (floor, Some(ts::STAIRS_UP)),
        Tile::Rope => (floor, Some(ts::ROPE)),
        Tile::BellRope => (ts::WOOD, Some(ts::BELL_ROPE)),
        // The bell shows its clapper only once it has been hung again.
        Tile::Bell if g.has(Milestone::BellRung) => (ts::WOOD, Some(ts::BELL_RUNG)),
        Tile::Bell => (ts::WOOD, Some(ts::BELL)),
        Tile::Hatch => (ts::WOOD, Some(ts::HATCH)),
        Tile::Well => (ts::GRASS + v % 2, Some(ts::WELL)),
        Tile::WellFull => (ts::GRASS + v % 2, Some(ts::WELL_FULL)),
        _ => (tile_sprite(g, map, p), None),
    }
}

/// Whether the tile at `p` of `map` has been explored and is of a kind that `is` accepts.
fn seen_on(map: &Map, p: IVec2, is: impl Fn(Tile) -> bool) -> bool {
    map.in_bounds(p) && map.explored[map.idx(p)] && is(map.tile(p))
}

fn tile_sprite(g: &Game, map: &Map, p: IVec2) -> usize {
    let v = map.variant[map.idx(p)] as usize;
    let cave = map.theme.is_cave();
    match map.tile(p) {
        Tile::Wall => {
            // Walls with open space below show their front face, but only once
            // that space has been seen: otherwise walls bordering the dark would
            // show faces or tops by what lies unseen beyond them.
            let face = seen_on(map, p + ivec2(0, 1), |t| t != Tile::Wall);
            match (cave, face) {
                (false, false) => ts::WALL_TOP_BRICK,
                (false, true) => ts::WALL_FACE_BRICK,
                (true, false) => ts::WALL_TOP_ROCK,
                (true, true) => ts::WALL_FACE_ROCK,
            }
        }
        Tile::Floor if cave => ts::FLOOR_DIRT + v,
        Tile::Floor => ts::FLOOR_STONE + v,
        Tile::Grass => ts::GRASS + v % 2,
        Tile::Water => ts::WATER + ((g.time * 2.0) as usize + v) % 2,
        // Seen from the belfry only: up close it is built of stone (see `draw_stair`).
        Tile::Stairs | Tile::Stairwell => ts::STAIRS,
        Tile::Wood | Tile::Door | Tile::OpenDoor | Tile::BellRope | Tile::Bell | Tile::Hatch => ts::WOOD,
        Tile::Tree => ts::GRASS + v % 2,
        Tile::StairsUp | Tile::Rope | Tile::TowerLadder => ts::FLOOR_STONE + v,
        Tile::Well | Tile::WellFull => ts::GRASS + v % 2,
    }
}

/// The explored tiles in view, row by row from the back, including the lens's
/// margin, which the tilt pulls into view.
pub fn tiles_in_view(g: &Game, v: &View) -> impl Iterator<Item = IVec2> {
    let map = &g.map;
    let pad = vec2(screen_width(), screen_height()) * post::MARGIN;
    let x0 = (((-pad.x - v.origin.x) / v.tpx).floor() as i32).max(0);
    let y0 = (((-pad.y - v.origin.y) / v.tpx).floor() as i32).max(0);
    let x1 = (((screen_width() + pad.x - v.origin.x) / v.tpx).ceil() as i32).min(map.w - 1);
    let y1 = (((screen_height() + pad.y - v.origin.y) / v.tpx).ceil() as i32).min(map.h - 1);
    (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| ivec2(x, y))).filter(|&p| map.explored[map.idx(p)])
}

/// How a tile is lit: by the torch while in sight, else as remembered.
fn tile_tint(g: &Game, p: IVec2, pal: &Palette, v: &View) -> Color {
    let glow = v.glow.at(p);
    if g.map.is_visible(p) {
        lit_by(torch_in(pal, light(g, p.as_vec2())), glow)
    } else {
        // A pool of light out of sight still shows, dimmer, on what is remembered.
        lit_by(pal.remembered, glow.map(|c| c * 0.5))
    }
}

/// How the grid corner `c` (the top left corner of tile `c`) is lit: the torch's
/// falloff worked out at the corner itself, blended with the remembered dimness
/// by how many of the four tiles meeting there are in sight, and dimmed where
/// they are unexplored, so light and fog fade across tiles instead of stepping at
/// their edges.
fn corner_tint(g: &Game, c: IVec2, pal: &Palette, v: &View, solid: bool) -> Color {
    corner_light(g, c, pal, v, solid).0
}

/// As `corner_tint`, with how much of the corner is in sight, from 0 to 1.
fn corner_light(g: &Game, c: IVec2, pal: &Palette, v: &View, solid: bool) -> (Color, f32) {
    let map = &g.map;
    let (mut seen, mut known, mut glow) = (0.0f32, 0.0f32, [0.0f32; 3]);
    for t in [c + ivec2(-1, -1), c + ivec2(0, -1), c + ivec2(-1, 0), c] {
        if !map.in_bounds(t) {
            continue;
        }
        if map.explored[map.idx(t)] {
            known += 0.25;
        }
        if map.is_visible(t) {
            seen += 0.25;
        }
        for (sum, k) in glow.iter_mut().zip(v.glow.at(t)) {
            *sum += k * 0.25;
        }
    }
    // `light` takes a tile and measures to its middle, half a tile in from its corner.
    let lit = lit_by(torch_in(pal, light(g, c.as_vec2() - 0.5)), glow);
    let remembered = lit_by(pal.remembered, glow.map(|k| k * 0.5));
    let c = mix(remembered, lit, seen);
    // Corners at the edge of what has been explored fade towards the dark.
    // Walls bounding the explored map stay legible: their far side is rock, not fog.
    let known = if solid { 0.7 + known * 0.3 } else { known };
    let fade = FOG_EDGE + (1.0 - FOG_EDGE) * ((known - 0.5) * 2.0).clamp(0.0, 1.0);
    (Color::new(c.r * fade, c.g * fade, c.b * fade, 1.0), seen)
}

/// How much light is left at a corner on the very edge of the explored map.
const FOG_EDGE: f32 = 0.1;

/// The four corners of tile `p`, lit (top left, top right, bottom right, bottom
/// left), each cast by `k`.
fn tile_corners(g: &Game, p: IVec2, pal: &Palette, v: &View, k: [f32; 3]) -> [Color; 4] {
    let solid = g.map.tile(p) == Tile::Wall;
    [ivec2(0, 0), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1)].map(|d| cast(corner_tint(g, p + d, pal, v, solid), k))
}

/// The panel a tile's ground is cut from, or none for what the tileset draws.
fn ground_panel(map: &Map, t: Tile) -> Option<Panel> {
    let paved = if map.theme.is_cave() { masonry::CAVE_FLOOR } else { masonry::FLAGS };
    match t {
        Tile::Floor | Tile::StairsUp | Tile::Rope | Tile::TowerLadder => Some(paved),
        Tile::Door | Tile::OpenDoor if map.theme != Theme::Town => Some(paved),
        Tile::Grass | Tile::Tree | Tile::Well | Tile::WellFull => Some(masonry::TURF),
        _ => None,
    }
}

/// The lamp, as the stone shader wants it.
fn stone_light(g: &Game) -> Lighting {
    let p = g.player().draw + 0.5;
    Lighting { lamp: vec3(p.x, p.y, 1.1), relief: RELIEF, grade: GRADE * lamp_level(g).max(0.0) }
}

/// The ground, from the seamless panels of `masonry`, with what lies on it.
fn draw_ground(g: &Game, tiles: &Tileset, v: &View, pal: &Palette) {
    let map = &g.map;
    let mut pile = Pile::default();
    for p in tiles_in_view(g, v) {
        let t = map.tile(p);
        let Some(panel) = ground_panel(map, t) else { continue };
        let k = material(t)(pal);
        let texel = vec2(masonry::along(p.x, panel.w()), masonry::along(p.y, panel.h()));
        pile.quad(
            panel,
            Facing::Up,
            [ivec2(0, 0), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1)].map(|d| {
                let q = (p + d).as_vec2();
                let (light, seen) = corner_light(g, p + d, pal, v, false);
                Corner {
                    screen: v.at(q),
                    world: q.extend(0.0),
                    texel: texel + d.as_vec2() * ts::SIZE as f32,
                    light: cast(light, k),
                    seen,
                }
            }),
        );
    }
    tiles.masonry.draw(pile, stone_light(g));
    for p in tiles_in_view(g, v) {
        let i = map.idx(p);
        if matches!(map.tiles[i], Tile::Wall | Tile::Stairs | Tile::Stairwell) {
            continue;
        }
        let tint = tile_tint(g, p, pal, v);
        let s = v.at(p.as_vec2());
        let (base, overlay) = tile_sprites(g, map, p);
        if ground_panel(map, map.tiles[i]).is_none() {
            tiles.draw_lit(base, s, v.zoom, tile_corners(g, p, pal, v, material(map.tiles[i])(pal)));
        }
        // Trees, doors, ladders and ropes stand up off the ground; see `draw_landmarks`, `draw_walls` and `draw_props`.
        let ladder = matches!(map.tiles[i], Tile::StairsUp | Tile::TowerLadder | Tile::Rope);
        let door = matches!(map.tiles[i], Tile::Door | Tile::OpenDoor);
        let stands = ladder || door || landmark(g, p).is_some();
        if let Some(top) = overlay.filter(|_| !stands) {
            tiles.draw(top, s.x, s.y, v.zoom, tint, false);
        }
        if matches!(map.tiles[i], Tile::Floor | Tile::Wood)
            && let Form::Flat { sprite, mirrored, turned, under_shade: true } = map.decor[i].def().form
        {
            tiles.draw_flat(sprite, s, v.zoom, tint, mirrored, turned);
        }
        draw_wall_shade(map, p, s, v);
        if map.tiles[i] == Tile::Water {
            draw_bank(map, p, s, v, tint);
        }
        if map.tiles[i] == Tile::Floor {
            draw_decor(g, p, s, v, tiles, tint, map.visible[i]);
        }
    }
}

/// How high the kerb round a stairwell stands, in tiles: enough to see, too low to hide more than feet.
const KERB: f32 = 0.2;

/// The stair down as it is built: a flight of steps cut into the ground.
struct Flight {
    /// The middle of its upper edge, and which way it runs.
    head: Vec2,
    way: Vec2,
    /// Where the steps begin and end along `way`, in tiles: before them is level ground.
    from: f32,
    to: f32,
    steps: i32,
    /// How far down the last step lies, in tiles.
    deep: f32,
}

impl Flight {
    fn of(map: &Map) -> Self {
        let well = map.stair_way();
        // With no room for a well, a steep flight on the one tile, away from the way in.
        let way = well.unwrap_or_else(|| {
            let open = |d: IVec2| map.open(map.exit - d);
            [ivec2(1, 0), ivec2(-1, 0), ivec2(0, -1), ivec2(0, 1)].into_iter().find(|&d| open(d)).unwrap_or(ivec2(0, 1))
        });
        let (from, to, steps, deep) = if well.is_some() { (0.4, 2.0, 6, 0.84) } else { (0.125, 1.0, 4, 0.56) };
        let way = way.as_vec2();
        Self { head: map.exit.as_vec2() + 0.5 - way * 0.5, way, from, to, steps, deep }
    }

    /// The point `along` the flight and `aside` of its middle, looking down it.
    fn at(&self, along: f32, aside: f32) -> Vec2 {
        self.head + self.way * along + vec2(-self.way.y, self.way.x) * aside
    }

    #[allow(clippy::too_many_arguments)]
    /// The corner of its stonework at `q`, `h` above the ground. Light fails as the steps go down.
    fn corner(&self, g: &Game, v: &View, pal: &Palette, q: Vec2, h: f32, texel: Vec2, dim: f32) -> Corner {
        let seen = g.map.is_visible(g.map.exit);
        let glow = v.glow.at(g.map.exit);
        let light = if seen {
            lit_by(torch_in(pal, light(g, q - 0.5)), glow)
        } else {
            lit_by(pal.remembered, glow.map(|c| c * 0.5))
        };
        let dim = dim * (1.0 + 0.72 * h.min(0.0) / self.deep);
        let light = cast(light, pal.floor.map(|c| c * dim));
        Corner { screen: raised(v, q, h), world: q.extend(h), texel, light, seen: if seen { 1.0 } else { 0.0 } }
    }
}

/// Which way a surface facing `d` is turned.
fn facing(d: Vec2) -> Facing {
    match (d.x, d.y) {
        (x, _) if x > 0.5 => Facing::East,
        (x, _) if x < -0.5 => Facing::West,
        (_, y) if y < -0.5 => Facing::North,
        _ => Facing::South,
    }
}

/// The well the stair runs down into: its sides, then its steps from the bottom up. It goes down before the ground,
/// which covers whatever of it lies behind the near edge.
fn draw_stair(g: &Game, tiles: &Tileset, v: &View, pal: &Palette) {
    let map = &g.map;
    if map.tile(map.exit) != Tile::Stairs || !map.explored[map.idx(map.exit)] {
        return;
    }
    let f = Flight::of(map);
    let size = ts::SIZE as f32;
    let (face, tread) = if map.theme.is_cave() {
        (masonry::ROCK_FACE, masonry::ROCK_TRIM)
    } else {
        (masonry::ASHLAR, masonry::STONE_TRIM)
    };
    let mut pile = Pile::default();
    let wall = |pile: &mut Pile, a: Vec2, b: Vec2, top: f32, foot: f32, turned: Vec2, dim: f32| {
        let long = (b - a).length() * size;
        let (t0, t1) = (0.0, (top - foot) * size);
        pile.quad(
            face,
            facing(turned),
            [
                f.corner(g, v, pal, a, top, vec2(0.0, t0), dim),
                f.corner(g, v, pal, b, top, vec2(long, t0), dim),
                f.corner(g, v, pal, b, foot, vec2(long, t1), dim),
                f.corner(g, v, pal, a, foot, vec2(0.0, t1), dim),
            ],
        );
    };
    let side = f.at(0.0, 1.0) - f.at(0.0, 0.0);
    wall(&mut pile, f.at(f.to, -0.5), f.at(f.to, 0.5), 0.0, -f.deep, -f.way, 0.6);
    for s in [-1.0, 1.0] {
        // The side towards the camera shows only its back, which the ground hides.
        if side.y * s < 0.5 {
            wall(&mut pile, f.at(0.0, 0.5 * s), f.at(f.to, 0.5 * s), 0.0, -f.deep, -side * s, 0.6);
        }
    }
    let run = (f.to - f.from) / f.steps as f32;
    let rise = f.deep / f.steps as f32;
    for k in (0..=f.steps).rev() {
        // The landing first (`k` of 0, last drawn), then each step after its riser.
        let (a, b) = if k == 0 { (0.0, f.from) } else { (f.from + run * (k - 1) as f32, f.from + run * k as f32) };
        let h = -rise * k as f32;
        if k > 0 {
            wall(&mut pile, f.at(a, -0.5), f.at(a, 0.5), h + rise, h, f.way, 0.5);
        }
        let deep = if k == 0 { masonry::TRIM } else { run * size };
        let u = (k * 23 % 96) as f32;
        // Its nose, worn pale by feet, sets each step off from the one below.
        let nose = b - 1.0 / size;
        for (a, b, t0, t1, dim) in [(a, nose, 0.0, deep, 1.1), (nose, b, 2.0, 3.0, 1.7)] {
            let corners = [(a, -0.5, t0), (a, 0.5, t0), (b, 0.5, t1), (b, -0.5, t1)];
            pile.quad(
                tread,
                Facing::Up,
                corners.map(|(along, aside, t)| {
                    f.corner(g, v, pal, f.at(along, aside), h, vec2(u + (aside + 0.5) * size, t), dim)
                }),
            );
        }
    }
    tiles.masonry.draw(pile, stone_light(g));
    // Whatever of it reaches past its edges, where the ground beyond may not have been seen.
    let (a, b) = (f.at(0.0, -0.5), f.at(f.to, 0.5));
    let (min, max) = (v.at(a.min(b)), v.at(a.max(b)));
    let past = v.tpx * 2.0;
    let dark = pal.background;
    draw_rectangle(min.x - past, max.y, max.x - min.x + past * 2.0, past, dark);
    draw_rectangle(min.x - past, min.y - past, past, max.y - min.y + past, dark);
    draw_rectangle(max.x, min.y - past, past, max.y - min.y + past, dark);
}

/// The edging round the stair where no wall stands: a flush course beside its head, and a low kerb round its well.
/// `front` draws again only the kerb behind the well, over the feet of whoever stands behind that.
fn draw_stair_kerbs(g: &Game, tiles: &Tileset, v: &View, pal: &Palette, front: bool) {
    let map = &g.map;
    if map.tile(map.exit) != Tile::Stairs || !map.explored[map.idx(map.exit)] {
        return;
    }
    let f = Flight::of(map);
    let size = ts::SIZE as f32;
    let (face, trim) = if map.theme.is_cave() {
        (masonry::ROCK_FACE, masonry::ROCK_TRIM)
    } else {
        (masonry::ASHLAR, masonry::STONE_TRIM)
    };
    let wide = 3.0 / size;
    let bare = |p: IVec2| seen_on(map, p, |t| t != Tile::Wall);
    // Each length of edging: the box it covers on the ground, and its height.
    let mut lengths: Vec<(Vec2, Vec2, f32)> = Vec::new();
    let way = f.way.as_ivec2();
    let beside = ivec2(-way.y, way.x);
    let well = map.stair_way().map(|d| map.exit + d);
    for (p, h) in [(Some(map.exit), 0.0), (well, KERB)] {
        let Some(p) = p else { continue };
        let end = (Some(p) == well || well.is_none()).then_some(way);
        for d in [Some(beside), Some(-beside), end].into_iter().flatten().filter(|&d| bare(p + d)) {
            if front && !(h > 0.0 && d.y < 0) {
                continue;
            }
            let (lo, hi) = (p.as_vec2(), p.as_vec2() + 1.0);
            let (mut min, mut max) = (lo, hi);
            match (d.x, d.y) {
                (1, _) => (min.x, max.x) = (hi.x, hi.x + wide),
                (-1, _) => (min.x, max.x) = (lo.x - wide, lo.x),
                (_, 1) => (min.y, max.y) = (hi.y, hi.y + wide),
                _ => (min.y, max.y) = (lo.y - wide, lo.y),
            }
            // The end meets the sides at its corners.
            if d == way {
                let aside = beside.abs().as_vec2() * wide;
                (min, max) = (min - aside, max + aside);
            }
            lengths.push((min, max, h));
        }
    }
    lengths.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    let mut pile = Pile::default();
    for (min, max, h) in lengths {
        let (sw, se, ne, nw) = (vec2(min.x, max.y), max, vec2(max.x, min.y), min);
        let mut side = |a: Vec2, b: Vec2, turned: Facing| {
            let (long, tall) = ((b - a).length() * size, h * size);
            let foot = face.h() as f32;
            let c = |q, h, texel, dim| f.corner(g, v, pal, q, h, texel, dim);
            pile.quad(
                face,
                turned,
                [
                    c(a, h, vec2(0.0, foot - tall), 0.9),
                    c(b, h, vec2(long, foot - tall), 0.9),
                    c(b, 0.0, vec2(long, foot), 0.75),
                    c(a, 0.0, vec2(0.0, foot), 0.75),
                ],
            );
        };
        if h > 0.0 {
            side(se, ne, Facing::East);
            side(nw, sw, Facing::West);
            side(sw, se, Facing::South);
        }
        let along_x = max.x - min.x > max.y - min.y;
        pile.quad(
            trim,
            Facing::Up,
            [nw, ne, se, sw].map(|q| {
                let d = (q - min) * size;
                let texel = if along_x { d } else { vec2(d.y, d.x) };
                f.corner(g, v, pal, q, h, texel, 1.1)
            }),
        );
    }
    tiles.masonry.draw(pile, stone_light(g));
}

/// How tall a wall is kept where open ground lies right behind it, in tiles, so
/// it hides no more of that ground than the feet of whoever stands there.
const LOW_WALL: f32 = 0.2;

/// How a wall tile is built: how far its foot reaches back from its front edge
/// and how tall it stands, both in tiles. A wall's top is drawn that much further
/// up the screen, so walls are cut away as a doll's house is: full height only
/// where there is enough wall behind to be hidden, low where a room lies behind.
/// A wall with rooms on both sides is a thin slab, so it can show a full face.
fn wall_build(map: &Map, p: IVec2, tall: f32) -> (f32, f32) {
    let open = |q: IVec2| seen_on(map, q, |t| t != Tile::Wall);
    let front = open(p + ivec2(0, 1));
    let behind = (1..=3).take_while(|&k| !open(p - ivec2(0, k))).count() as f32;
    if front && behind == 0.0 {
        // A pillar standing alone is kept shorter, so it leans over less.
        let alone = open(p - ivec2(1, 0)) && open(p + ivec2(1, 0));
        let tall = if alone { 0.75 } else { 1.0 };
        return (1.0 + LOW_WALL - tall, tall);
    }
    (1.0, tall.min(behind + LOW_WALL))
}

/// Where a point `h` tiles above the ground at `q` is drawn.
fn raised(v: &View, q: Vec2, h: f32) -> Vec2 {
    let s = v.at(q);
    let middle = vec2(screen_width(), screen_height()) * 0.5;
    (s + (s - middle) * LOOM * h - vec2(0.0, h * v.tpx)).round()
}

/// Whether the door at `p` hangs in a wall running east to west, so that the way through is north to south.
fn hung_across(map: &Map, p: IVec2) -> bool {
    map.tile(p - ivec2(1, 0)) == Tile::Wall && map.tile(p + ivec2(1, 0)) == Tile::Wall
}

/// Whether anyone is drawn standing on the tile at `p`, or stepping on or off it.
fn in_doorway(g: &Game, p: IVec2) -> bool {
    let drawn = g.actors.iter().filter(|a| a.alive).map(|a| a.draw);
    let folk = g.npcs.iter().map(|n| n.draw).chain(g.walkers.iter().map(|w| w.draw));
    drawn.chain(folk).any(|at| (at - p.as_vec2()).abs().max_element() < 0.9)
}

/// The door at `p`, frame and leaf, as solid blocks among the walls (see `door`).
fn draw_door(g: &Game, p: IVec2, pal: &Palette, v: &View, pile: &mut Pile) {
    let lights = [ivec2(0, 0), ivec2(1, 0), ivec2(0, 1), ivec2(1, 1)].map(|d| corner_light(g, p + d, pal, v, true));
    // Light within the tile, blended from its corners.
    let light = |q: Vec2| {
        let q = q.clamp(Vec2::ZERO, Vec2::ONE);
        let across = |(a, sa): (Color, f32), (b, sb): (Color, f32), t: f32| (mix(a, b, t), sa + (sb - sa) * t);
        across(across(lights[0], lights[1], q.x), across(lights[2], lights[3], q.x), q.y)
    };
    for block in door::blocks(hung_across(&g.map, p), g.map.tile(p) == Tile::OpenDoor) {
        let k = if block.skin == door::Skin::Stone { pal.wall } else { PLAIN };
        for face in block.faces() {
            let at = face.corners.map(|(q, h, _)| raised(v, p.as_vec2() + q, h));
            // Sides turned away from the camera wind the other way on screen.
            if (at[1] - at[0]).perp_dot(at[2] - at[1]) <= 0.0 {
                continue;
            }
            let corners = std::array::from_fn(|i| {
                let (q, h, texel) = face.corners[i];
                let (light, seen) = light(q);
                Corner { screen: at[i], world: (p.as_vec2() + q).extend(h), texel, light: cast(light, k), seen }
            });
            pile.quad(face.panel, face.facing, corners);
        }
    }
}

/// Which walls a call to `draw_walls` draws.
#[derive(Clone, Copy, PartialEq)]
enum Walls {
    All,
    /// Again, over the props: those leaning out across the floor beside them.
    OverProps,
    /// Again, over the figures: those with open ground behind them.
    OverFigures,
}

/// The walls and the doors in them, back to front, as blocks of stone with a top and the sides that
/// can be seen.
fn draw_walls(g: &Game, tiles: &Tileset, v: &View, pal: &Palette, which: Walls) {
    let map = &g.map;
    let open = |q: IVec2| seen_on(map, q, |t| t != Tile::Wall);
    let (face, cap, trim) = if map.theme.is_cave() {
        (masonry::ROCK_FACE, masonry::ROCK_TOP, masonry::ROCK_TRIM)
    } else {
        (masonry::ASHLAR, masonry::STONE_TOP, masonry::STONE_TRIM)
    };
    let size = ts::SIZE as f32;
    let middle = vec2(screen_width(), screen_height()) * 0.5;
    let mut pile = Pile::default();
    let mut row = Vec::new();
    // Across a row, from the edges in to the middle, so nearer sides cover farther.
    let mut all: Vec<IVec2> =
        tiles_in_view(g, v).filter(|&p| matches!(map.tile(p), Tile::Wall | Tile::Door | Tile::OpenDoor)).collect();
    all.sort_by_key(|p| (p.y, -((v.at(p.as_vec2()).x + v.tpx * 0.5 - middle.x).abs() as i32)));
    let front = which == Walls::OverFigures;
    // Whether the wall at `q` looms out over open floor to one side of it.
    let leans_over = |q: IVec2| {
        if !map.in_bounds(q) || map.tile(q) != Tile::Wall {
            return false;
        }
        let tall = wall_build(map, q, WALL_HEIGHT).1;
        let lean = |x: i32| {
            let foot = ivec2(x, q.y + 1).as_vec2();
            raised(v, foot, tall).x - v.at(foot).x
        };
        (open(q + ivec2(1, 0)) && lean(q.x + 1) > 0.0) || (open(q - ivec2(1, 0)) && lean(q.x) < 0.0)
    };
    for p in all {
        let skip = match which {
            Walls::All => false,
            // With the walls just south of one, whose tops reach up across it.
            Walls::OverProps => !(0..=2).any(|k| leans_over(p - ivec2(0, k))),
            Walls::OverFigures => !open(p - ivec2(0, 1)),
        };
        if skip {
            continue;
        }
        let (deep, tall) = wall_build(map, p, WALL_HEIGHT);
        // Over a door the wall goes on up, where it stands taller than the frame.
        let mut base = 0.0;
        if map.tile(p) != Tile::Wall {
            // Whoever stands in an open doorway is in front of its leaf.
            if !(front && in_doorway(g, p)) {
                draw_door(g, p, pal, v, &mut pile);
            }
            base = door::HEIGHT;
            if tall <= base || !hung_across(map, p) {
                continue;
            }
        }
        let lights = [ivec2(0, 0), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1)].map(|d| corner_light(g, p + d, pal, v, true));
        let (x0, x1) = (p.x as f32, p.x as f32 + 1.0);
        let (y0, y1) = (p.y as f32 + 1.0 - deep, p.y as f32 + 1.0);
        let corner = |q: Vec2, h: f32, texel: Vec2, (light, seen): (Color, f32), dim: f32| Corner {
            screen: raised(v, q, h),
            world: q.extend(h),
            texel,
            light: cast(light, pal.wall.map(|c| c * dim)),
            seen,
        };
        // How tall the neighbour stands on a side: the ground, if it is open or unseen.
        let beside = |d: IVec2| {
            let q = p + d;
            if map.in_bounds(q) && map.explored[map.idx(q)] && map.tile(q) == Tile::Wall {
                wall_build(map, q, WALL_HEIGHT).1
            } else {
                0.0
            }
        };
        let foot = |h: f32| face.h() as f32 - h * size;
        // Sides, darkening a little towards the top, out of the lamp's reach.
        let mut side = |facing: Facing, a: Vec2, b: Vec2, along: f32, la, lb, from: f32| {
            let from = from.max(base);
            if from >= tall {
                return;
            }
            let (t0, t1) = (foot(tall), foot(from));
            pile.quad(
                face,
                facing,
                [
                    corner(a, tall, vec2(along, t0), la, 0.8),
                    corner(b, tall, vec2(along + size, t0), lb, 0.8),
                    corner(b, from, vec2(along + size, t1), lb, 1.0),
                    corner(a, from, vec2(along, t1), la, 1.0),
                ],
            );
        };
        let (ax, ay) = (masonry::along(p.x, face.w()), masonry::along(p.y, face.w()));
        let east = raised(v, vec2(x1, y1), tall).x > v.at(vec2(x1, y1)).x;
        let west = raised(v, vec2(x0, y1), tall).x < v.at(vec2(x0, y1)).x;
        if !east {
            side(Facing::East, vec2(x1, y1), vec2(x1, y0), ay, lights[2], lights[1], beside(ivec2(1, 0)));
        }
        if !west {
            side(Facing::West, vec2(x0, y0), vec2(x0, y1), ay, lights[0], lights[3], beside(ivec2(-1, 0)));
        }
        if raised(v, vec2(x0, y0), tall).y > v.at(vec2(x0, y0)).y {
            side(Facing::North, vec2(x1, y0), vec2(x0, y0), ax, lights[1], lights[0], beside(ivec2(0, -1)));
        }
        side(Facing::South, vec2(x0, y1), vec2(x1, y1), ax, lights[3], lights[2], beside(ivec2(0, 1)));
        // The top, dark so rooms stand out, edged with a course of trim.
        let texel = vec2(masonry::along(p.x, cap.w()), masonry::along(p.y, cap.h()));
        pile.quad(
            cap,
            Facing::Up,
            [
                corner(vec2(x0, y0), tall, texel, lights[0], 0.8),
                corner(vec2(x1, y0), tall, texel + vec2(size, 0.0), lights[1], 0.8),
                corner(vec2(x1, y1), tall, texel + vec2(size, size * deep), lights[2], 0.8),
                corner(vec2(x0, y1), tall, texel + vec2(0.0, size * deep), lights[3], 0.8),
            ],
        );
        let t = masonry::TRIM / size;
        let u = masonry::along(p.x, trim.w());
        let w = masonry::along(p.y, trim.w());
        let mut edge = |c: [(Vec2, Vec2, usize); 4]| {
            pile.quad(trim, Facing::Up, c.map(|(q, texel, l)| corner(q, tall, texel, lights[l], 1.0)));
        };
        let d = masonry::TRIM;
        if open(p - ivec2(0, 1)) {
            edge([
                (vec2(x0, y0), vec2(u, 0.0), 0),
                (vec2(x1, y0), vec2(u + size, 0.0), 1),
                (vec2(x1, y0 + t), vec2(u + size, d), 1),
                (vec2(x0, y0 + t), vec2(u, d), 0),
            ]);
        }
        if open(p + ivec2(-1, 0)) {
            edge([
                (vec2(x0, y0), vec2(w, 0.0), 0),
                (vec2(x0, y1), vec2(w + size * deep, 0.0), 3),
                (vec2(x0 + t, y1), vec2(w + size * deep, d), 3),
                (vec2(x0 + t, y0), vec2(w, d), 0),
            ]);
        }
        if open(p + ivec2(1, 0)) {
            edge([
                (vec2(x1, y0), vec2(w, 0.0), 1),
                (vec2(x1, y1), vec2(w + size * deep, 0.0), 2),
                (vec2(x1 - t, y1), vec2(w + size * deep, d), 2),
                (vec2(x1 - t, y0), vec2(w, d), 1),
            ]);
        }
        if open(p + ivec2(0, 1)) {
            edge([
                (vec2(x0, y1), vec2(u, 0.0), 3),
                (vec2(x1, y1), vec2(u + size, 0.0), 2),
                (vec2(x1, y1 - t), vec2(u + size, d), 2),
                (vec2(x0, y1 - t), vec2(u, d), 3),
            ]);
            row.push(p);
        }
    }
    tiles.masonry.draw(pile, stone_light(g));
    // What hangs on the faces.
    for p in row {
        let i = map.idx(p);
        let tint = tile_tint(g, p, pal, v);
        let hang = |sprite: usize| {
            let foot = p.as_vec2() + vec2(0.0, 1.0);
            let at = [
                raised(v, foot, 1.0),
                raised(v, foot + vec2(1.0, 0.0), 1.0),
                raised(v, foot + vec2(1.0, 0.0), 0.0),
                raised(v, foot, 0.0),
            ];
            (at, sprite)
        };
        // Its shadow slides along the wall, away from the lamp.
        let solid = |sprite: usize| {
            let (at, _) = hang(sprite);
            let slide = ((p.x as f32 - g.player().draw.x) * 0.04).clamp(-0.12, 0.12);
            let shift = vec2(slide, 0.09) * v.tpx;
            tiles.draw_hung(sprite, at.map(|c| c + shift), Color::new(0.0, 0.0, 0.0, 0.45 * tint.a));
            tiles.draw_hung(sprite, at, tint);
        };
        if g.depth == 0
            && !g.in_belfry()
            && let Some(&(_, sprite)) = map.signs.iter().find(|&&(at, _)| at == p)
        {
            solid(sprite);
        }
        if let Some(secret) = map.secret_at(p) {
            let (at, crack) = hang(if secret.hits == 0 { ts::WALL_CRACK } else { ts::WALL_CRACKED });
            tiles.draw_across(crack, at, tint);
        }
        if let Form::Hanging { sprite } = map.decor[i].def().form {
            solid(sprite);
        }
    }
}

/// Washes each pool of light's colour over the ground it falls on. Tinting
/// alone can only keep a dark floor from darkening; this is what lets a pool
/// read as coloured light.
fn draw_pools(g: &Game, v: &View) {
    for p in tiles_in_view(g, v) {
        let at = |d: IVec2| -> ([f32; 3], f32) {
            // A corner takes the light of the four tiles meeting there.
            let mut light = [0.0f32; 3];
            let mut seen = 0.0;
            for t in [p + d + ivec2(-1, -1), p + d + ivec2(0, -1), p + d + ivec2(-1, 0), p + d] {
                for (sum, k) in light.iter_mut().zip(v.glow.at(t)) {
                    *sum += k * 0.25;
                }
                seen += if g.map.is_visible(t) { 0.125 } else { 0.0625 };
            }
            (light, seen)
        };
        let corners = [ivec2(0, 0), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1)].map(|d| {
            let (light, seen) = at(d);
            let strength = light[0].max(light[1]).max(light[2]);
            (light, strength, (strength * 0.34).min(0.4) * seen * 2.0)
        });
        if corners.iter().all(|c| c.1 < 0.02) {
            continue;
        }
        // Colour comes from the strongest corner, so a fading edge keeps its hue.
        let heart = corners.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let hue = [heart.0[0] / heart.1, heart.0[1] / heart.1, heart.0[2] / heart.1];
        let s = v.at(p.as_vec2());
        ts::gradient_rect(s.x, s.y, v.tpx, v.tpx, corners.map(|c| Color::new(hue[0], hue[1], hue[2], c.2)));
    }
}

/// The shop's or the tavern's sign, if `p` is the wall it hangs from.
fn draw_town_sign(town: &Map, p: IVec2, s: Vec2, zoom: f32, tint: Color, tiles: &Tileset) {
    if let Some(&(_, sprite)) = town.signs.iter().find(|&&(at, _)| at == p) {
        tiles.draw(sprite, s.x, s.y, zoom, tint, false);
    }
}

/// How much smaller the town looks from up in the belfry. It is that much
/// farther away, so it also slides by that much slower as the player walks.
const BELOW: f32 = 0.5;
/// How many times coarser the town below is drawn, which softens it once it is
/// stretched back over the screen, as if out of focus.
const BELOW_SOFTEN: f32 = 2.5;

/// The view down from the belfry: the town far below, with the belfry over the
/// bell tower, drawn small and moonlit and hazed by the height, the townsfolk
/// still going about their day. The forest goes on past the edge of the map.
fn draw_town_below(g: &Game, town: &Map, npcs: &[Npc], walkers: &[Walker], tiles: &Tileset, above: &View) {
    clear_background(palette(Theme::Town).background);
    let tower = (TOWN.tower.min + TOWN.tower.max + 1).as_vec2() * 0.5;
    let belfry = BELFRY.size.as_vec2() * 0.5;
    let tpx = above.tpx * BELOW;
    // Line the tower up under the belfry's middle, then scale out from there.
    let hub = above.origin + belfry * above.tpx;
    let v = View {
        origin: hub - tower * tpx,
        tpx,
        zoom: above.zoom * BELOW,
        tilt: 0.0,
        glow: Glow::none(),
        cool: 0.0,
        outlines: false,
    };
    let moon = Color::new(0.68, 0.72, 0.86, 1.0);

    let pad = vec2(screen_width(), screen_height()) * post::MARGIN;
    let x0 = ((-pad.x - v.origin.x) / tpx).floor() as i32 - 1;
    let y0 = ((-pad.y - v.origin.y) / tpx).floor() as i32 - 1;
    let x1 = ((screen_width() + pad.x - v.origin.x) / tpx).ceil() as i32;
    let y1 = ((screen_height() + pad.y - v.origin.y) / tpx).ceil() as i32;
    // One texture at a time: every switch is another draw call, and there are thousands of tiles
    // in view from up here. Ground first, then the shade on it, then the trees standing on it.
    let tiles_below = || (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| ivec2(x, y)));
    for p in tiles_below() {
        let s = v.at(p.as_vec2());
        if !town.in_bounds(p) {
            let h = hash(p, 0xF0E5);
            tiles.draw(ts::GRASS + (h % 2) as usize, s.x, s.y, v.zoom, moon, false);
            continue;
        }
        let (base, overlay) = tile_sprites(g, town, p);
        tiles.draw(base, s.x, s.y, v.zoom, moon, false);
        if let Some(top) = overlay {
            tiles.draw(top, s.x, s.y, v.zoom, moon, false);
        }
        if town.tile(p) == Tile::Wall {
            draw_town_sign(town, p, s, v.zoom, moon, tiles);
        }
    }
    for p in tiles_below() {
        // (Beyond the map edge is forest, not wall, so cast no shade there.)
        let inner = (1..town.w - 1).contains(&p.x) && (1..town.h - 1).contains(&p.y);
        if inner && town.tile(p) != Tile::Wall {
            draw_wall_shade(town, p, v.at(p.as_vec2()), &v);
        }
    }
    for p in tiles_below().filter(|&p| !town.in_bounds(p)) {
        // The forest all around, the trees out of line and thinning in a few clearings.
        let h = hash(p, 0xF0E5);
        if !h.is_multiple_of(5) {
            let s = v.at(p.as_vec2());
            let nudge = |bits: u32| (((h >> bits) % 5) as f32 - 2.0) * v.zoom;
            let (x, y) = (s.x + nudge(8), s.y + nudge(12));
            let turned = (h >> 3).is_multiple_of(2);
            tiles.draw_figure(ts::TREE, x, y, v.zoom * 1.2, moon, turned, Pose::default());
        }
    }
    let folk = npcs.iter().map(|n| (n.pos, n.draw, n.person().sprite, n.flip, n.stride));
    for (pos, at, sprite, flip, stride) in
        folk.chain(walkers.iter().map(|w| (w.pos, w.draw, w.kind().sprite, w.flip, w.stride)))
    {
        let sprite = pose(sprite, stride_frame(stride, at, pos));
        let s = v.at(at);
        draw_ellipse(s.x + tpx * 0.5, s.y + tpx * 0.92, tpx * 0.32, tpx * 0.1, 0.0, Color::new(0.0, 0.0, 0.0, 0.35));
        tiles.draw_figure(sprite, s.x, s.y, v.zoom, Color::new(0.75, 0.75, 0.82, 1.0), flip, Pose::default());
    }

    // Night air between the belfry and the ground.
    let (w, h) = (screen_width() + pad.x * 2.0, screen_height() + pad.y * 2.0);
    draw_rectangle(-pad.x, -pad.y, w, h, Color::new(0.16, 0.18, 0.3, 0.3));
    // The belfry's shadow falls across the rooftops, away from the moon.
    let corner = above.origin + vec2(0.4, 0.7) * above.tpx;
    let size = BELFRY.size.as_vec2() * above.tpx;
    for k in 0..6 {
        let grow = k as f32 * above.tpx * 0.25;
        let c = Color::new(0.0, 0.0, 0.0, 0.12);
        draw_rectangle(corner.x - grow, corner.y - grow, size.x + grow * 2.0, size.y + grow * 2.0, c);
    }
}

/// What grows or is built on the open ground of a tile and stands up off it, as a modelled figure.
fn landmark(g: &Game, p: IVec2) -> Option<usize> {
    match g.map.tile(p) {
        Tile::Tree => Some(ts::TREE),
        // It stays full until the water is thrown out of it.
        Tile::Well if g.surfacing.is_some_and(|s| s.drains && s.age < WELL_BURST) => Some(ts::WELL_FULL),
        Tile::Well => Some(ts::WELL),
        Tile::WellFull => Some(ts::WELL_FULL),
        // The bell shows its clapper only once it has been hung again.
        Tile::Bell if g.has(Milestone::BellRung) => Some(ts::BELL_RUNG),
        Tile::Bell => Some(ts::BELL),
        _ => None,
    }
}

/// How big a landmark is drawn, how far it stands off its tile's middle and whether it is turned
/// about: no two trees in a row are alike.
fn growth(sprite: usize, p: IVec2) -> (f32, Vec2, bool) {
    if sprite != ts::TREE {
        return (1.15, Vec2::ZERO, false);
    }
    let h = hash(p, 0x7EE5);
    let offset = vec2(nudge(h, 4), nudge(h, 9) * 0.5) * 0.14;
    (1.15 + 0.4 * (h % 16) as f32 / 15.0, offset, (h >> 16).is_multiple_of(2))
}

fn draw_landmark(g: &Game, tiles: &Tileset, p: IVec2, sprite: usize, v: &View, pal: &Palette) {
    let (k, offset, flip) = growth(sprite, p);
    let (s, scale) = sized(v.at(p.as_vec2() + offset), k, v);
    tiles.draw_figure(sprite, s.x, s.y, scale, tile_tint(g, p, pal, v), flip, Pose::default());
}

/// Trees, the well and the bell: their shadows go down first, then they stand over them, so a row of
/// trees shades the grass behind it rather than itself.
fn draw_landmarks(g: &Game, tiles: &Tileset, v: &View, pal: &Palette) {
    let all: Vec<(IVec2, usize)> =
        tiles_in_view(g, v).filter_map(|p| landmark(g, p).map(|sprite| (p, sprite))).collect();
    for &(p, sprite) in &all {
        let (k, offset, flip) = growth(sprite, p);
        draw_shadow(g, tiles, sprite, p.as_vec2() + offset, flip, false, k, v);
    }
    for &(p, sprite) in &all {
        draw_landmark(g, tiles, p, sprite, v, pal);
    }
}

/// Sinks water below the ground round it: the far bank shows its earth and shades the water under
/// it, the near and side banks a dark lip, and every corner where two banks meet is rounded off.
fn draw_bank(map: &Map, p: IVec2, s: Vec2, v: &View, tint: Color) {
    let dry = |d: IVec2| map.in_bounds(p + d) && !matches!(map.tile(p + d), Tile::Water | Tile::Wall);
    let t = v.zoom;
    let earth = |k: f32| Color::new(0.30 * k * tint.r, 0.22 * k * tint.g, 0.15 * k * tint.b, 1.0);
    let foam = Color::new(0.62 * tint.r, 0.78 * tint.g, 0.86 * tint.b, 0.5);
    let shade = |a: f32| Color::new(0.0, 0.0, 0.0, a);
    let (north, south) = (dry(ivec2(0, -1)), dry(ivec2(0, 1)));
    if north {
        draw_rectangle(s.x, s.y, v.tpx, 2.0 * t, earth(1.0));
        draw_rectangle(s.x, s.y + 2.0 * t, v.tpx, t, earth(0.55));
        draw_rectangle(s.x, s.y + 3.0 * t, v.tpx, t * 0.5, foam);
        for k in 0..4 {
            draw_rectangle(s.x, s.y + (3.5 + k as f32) * t, v.tpx, t, shade(0.34 * (1.0 - k as f32 / 4.0)));
        }
    }
    if south {
        draw_rectangle(s.x, s.y + v.tpx - t * 0.5, v.tpx, t * 0.5, earth(0.6));
    }
    for (side, x, inner) in [(-1, 0.0, 1.0), (1, v.tpx - t, -1.0)] {
        if !dry(ivec2(side, 0)) {
            continue;
        }
        draw_rectangle(s.x + x, s.y, t, v.tpx, earth(0.7));
        draw_rectangle(s.x + x + inner * t, s.y, t, v.tpx, shade(0.22));
        for (meets, y) in [(north, 0.0), (south, v.tpx - 2.0 * t)] {
            if meets {
                draw_rectangle(s.x + x.min(v.tpx - 2.0 * t), s.y + y, 2.0 * t, 2.0 * t, earth(0.8));
            }
        }
    }
}

/// Gives walls height: a soft shadow falls from a wall face onto the ground
/// below it, and ground hugging a wall's side darkens into the corner.
fn draw_wall_shade(map: &Map, p: IVec2, s: Vec2, v: &View) {
    let wall = |d: IVec2| matches!(map.tile(p + d), Tile::Wall | Tile::Door);
    let shade = |a: f32| Color::new(0.0, 0.0, 0.0, a);
    let t = v.zoom;
    if wall(ivec2(0, -1)) {
        // Strongest against the face, fading over most of a tile.
        for k in 0..12 {
            draw_rectangle(s.x, s.y + k as f32 * t, v.tpx, t, shade(0.6 * (1.0 - k as f32 / 12.0).powi(2)));
        }
    }
    // Ground meeting the foot of a wall below it, which is seen from above: a
    // thin contact shadow along the edge.
    if wall(ivec2(0, 1)) {
        for k in 0..4 {
            draw_rectangle(s.x, s.y + v.tpx - (k + 1) as f32 * t, v.tpx, t, shade(0.32 * (1.0 - k as f32 / 4.0)));
        }
    }
    for (side, x) in [(-1, 0.0), (1, 1.0)] {
        if wall(ivec2(side, 0)) {
            for k in 0..4 {
                let dx = if x == 0.0 { k as f32 * t } else { v.tpx - (k + 1) as f32 * t };
                draw_rectangle(s.x + dx, s.y, t, v.tpx, shade(0.3 * (1.0 - k as f32 / 4.0)));
            }
        }
    }
}

/// Flat things on the floor that lie over the walls' shadows, such as cobwebs in
/// room corners, and where a theme has them, cracks that glow from below whether
/// or not the torch is near. Everything that stands up off the floor is a prop
/// (see `draw_props`).
fn draw_decor(g: &Game, p: IVec2, s: Vec2, v: &View, tiles: &Tileset, tint: Color, visible: bool) {
    let h = hash(p, 0x0DD5);
    if let Form::Flat { sprite, mirrored, turned, under_shade: false } = g.map.decor(p).def().form {
        tiles.draw_flat(sprite, s, v.zoom, tint, mirrored, turned);
        return;
    }
    if g.map.decor(p).def().burns {
        draw_ember(g, p, s, v, tiles, visible);
        return;
    }
    let cracks = g.map.theme.def().cracks;
    if g.map.decor(p) == Decor::None && cracks.is_some_and(|odds| h.is_multiple_of(odds)) {
        // Idle cracks light themselves, pulsing slowly: duller than the ember
        // cracks, which flare and burn.
        let pulse = 0.4 * (0.55 + 0.45 * (g.time * 1.3 + (h % 97) as f32).sin());
        let a = if visible { pulse } else { pulse * 0.4 };
        let (x, y) = (s.x + nudge(h, 8) * v.zoom * 0.5, s.y + nudge(h, 11) * v.zoom * 0.5);
        tiles.draw(ts::CRACK, x, y, v.zoom, Color::new(1.0, 1.0, 1.0, a), (h >> 6).is_multiple_of(2));
    }
}

/// An ember crack: dully aglow between flares, brightening and blinking an
/// orange frame round its tile as the warning, then flaring white-hot with
/// flames, the whole tile alight, while it burns whoever stands on it.
fn draw_ember(g: &Game, p: IVec2, s: Vec2, v: &View, tiles: &Tileset, visible: bool) {
    let h = hash(p, 0x0DD5);
    let seen = if visible { 1.0 } else { 0.45 };
    let (x, y) = (s.x + nudge(h, 8) * v.zoom * 0.5, s.y + nudge(h, 11) * v.zoom * 0.5);
    let flip = (h >> 6).is_multiple_of(2);
    let inset = v.tpx * 0.06;
    let tile = |c: Color| draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
    match map::ember_phase(p, g.time) {
        map::Ember::Dormant => {
            let pulse = 0.55 + 0.45 * (g.time * 1.3 + (h % 97) as f32).sin();
            tiles.draw(ts::CRACK, x, y, v.zoom, Color::new(1.0, 1.0, 1.0, 0.45 * seen + 0.2 * pulse * seen), flip);
        }
        map::Ember::Warning(k) => {
            // Blinks faster as the flare nears.
            let on = (g.time * (7.0 + 14.0 * k)).sin() > -0.2;
            tile(Color::new(1.0, 0.4, 0.1, (0.1 + 0.3 * k) * seen));
            tiles.draw(ts::CRACK, x, y, v.zoom, Color::new(1.0, 1.0, 1.0, (0.7 + 0.3 * k) * seen), flip);
            if on {
                let t = (v.zoom * 1.2).max(2.0);
                draw_rectangle_lines(
                    s.x + inset,
                    s.y + inset,
                    v.tpx - inset * 2.0,
                    v.tpx - inset * 2.0,
                    t,
                    Color::new(1.0, 0.55, 0.15, (0.5 + 0.4 * k) * seen),
                );
            }
        }
        map::Ember::Flaring => {
            tile(Color::new(1.0, 0.3, 0.05, 0.55 * seen));
            tiles.draw(ts::CRACK, x, y, v.zoom, Color::new(1.0, 1.0, 1.0, seen), flip);
            // Tongues of flame licking up out of the crack.
            let px = v.tpx / voxel::SIDE as f32;
            for (k, dx) in [4.0, 8.0, 11.5].into_iter().enumerate() {
                draw_flame(g, vec2(s.x + dx * px, s.y + v.tpx * 0.85), px, h.wrapping_add(k as u32 * 7), visible, 1.5);
            }
        }
    }
}

/// A shift of up to one sheet pixel either way (-1, 0 or 1), so loose things
/// don't sit dead centre. It keeps every sprite inside its tile.
fn nudge(h: u32, bits: u32) -> f32 {
    ((h >> bits) % 3) as f32 - 1.0
}

/// A prop as placed on its tile: which, how far it is nudged off centre (in
/// tiles), whether it is mirrored and whether it glows or haloes.
struct Placed {
    prop: Prop,
    offset: Vec2,
    flip: bool,
    glows: bool,
    /// Throws a halo and a pool of light about it.
    halo: bool,
    /// How big its flames burn.
    flame: f32,
}

/// What stands on the floor at `p`: the ladder up and the rope to town, a room's
/// furnishings (see `Map::decor`), otherwise whatever the theme litters its bare
/// floors with.
fn prop_at(g: &Game, p: IVec2) -> Option<Placed> {
    let hanging = |prop| Some(Placed { prop, offset: Vec2::ZERO, flip: false, glows: false, halo: false, flame: 1.0 });
    let def = g.map.decor(p).def();
    match g.map.tile(p) {
        Tile::StairsUp | Tile::TowerLadder => return hanging(Prop::Ladder),
        Tile::Rope => return hanging(Prop::Rope),
        Tile::Floor | Tile::Wood => {}
        // The town's restorations stand on grass as readily as on flagstones.
        _ if def.anywhere => {}
        _ => return None,
    }
    let h = hash(p, 0x0DD5);
    let loose = vec2(nudge(h, 8), nudge(h, 11)) / voxel::SIDE as f32;
    let flip = (h >> 6).is_multiple_of(2);
    match def.form {
        Form::Standing { model, loose: is_loose, mirror } => Some(Placed {
            prop: model,
            offset: if is_loose { loose } else { Vec2::ZERO },
            flip: mirror && flip,
            glows: def.glows,
            halo: def.halo,
            flame: def.flame,
        }),
        Form::Strewn { models } => {
            let prop = models[(h >> 4) as usize % models.len()];
            Some(Placed { prop, offset: loose, flip, glows: def.glows, halo: def.halo, flame: def.flame })
        }
        Form::Nothing => {
            let litter = g.map.theme.def().litter.as_ref()?;
            if !h.is_multiple_of(litter.odds) {
                return None;
            }
            let prop = litter.props[(h >> 4) as usize % litter.props.len()];
            Some(Placed { prop, offset: loose, flip, glows: false, halo: false, flame: 1.0 })
        }
        Form::Flat { .. } | Form::Hanging { .. } => None,
    }
}

/// How a prop at `p` is lit. Props that glow show even beyond the torch,
/// flickering a little.
fn prop_tint(g: &Game, p: IVec2, placed: &Placed, pal: &Palette, v: &View) -> Color {
    let tint = tile_tint(g, p, pal, v);
    if !placed.glows {
        return tint;
    }
    let f = 0.85 + 0.15 * (g.time * 9.0 + (hash(p, 0x0DD5) % 31) as f32).sin();
    let lit = if g.map.is_visible(p) { f } else { 0.5 * f };
    Color::new(tint.r.max(lit), tint.g.max(lit * 0.9), tint.b.max(lit * 0.75), 1.0)
}

/// How far a prop at screen position `s` leans per pixel of height.
fn lean_at(s: Vec2, v: &View) -> Vec2 {
    let screen = vec2(screen_width(), screen_height());
    (s + v.tpx * 0.5 - screen * 0.5) / screen.y * LEAN
}

/// The props standing on the floor: their shadows first, then the props from
/// the back row forward, so nearer ones stand in front.
fn draw_props(g: &Game, tiles: &Tileset, v: &View, pal: &Palette) {
    let props: Vec<(IVec2, Placed)> =
        tiles_in_view(g, v).filter_map(|p| prop_at(g, p).map(|placed| (p, placed))).collect();
    for (p, placed) in &props {
        if g.map.is_visible(*p) {
            draw_prop_shadow(g, tiles, *p, placed, v);
        }
    }
    for (p, placed) in &props {
        draw_prop(g, tiles, *p, placed, v, pal);
    }
}

fn draw_prop(g: &Game, tiles: &Tileset, p: IVec2, placed: &Placed, v: &View, pal: &Palette) {
    let s = v.at(p.as_vec2() + placed.offset);
    let px = v.tpx / voxel::SIDE as f32;
    let lean = lean_at(s, v);
    let tint = prop_tint(g, p, placed, pal, v);
    tiles.props.draw(placed.prop, s, px, lean, tint, placed.flip);
    // A brazier's fire is bigger than a candle's.
    for f in tiles.props.flames(placed.prop, px, lean, placed.flip) {
        draw_flame(g, s + f, px, hash(p, f.x.to_bits()), g.map.is_visible(p), placed.flame);
        if placed.halo {
            // A halo round the lamp, which the lens lets bloom.
            let flicker = 0.85 + 0.15 * (g.time * 8.0 + (hash(p, 0x1A4E) % 29) as f32).sin();
            let c = s + f - vec2(0.0, px);
            draw_circle(c.x, c.y, px * 5.0 * flicker, Color::new(1.0, 0.8, 0.4, 0.13));
            draw_circle(c.x, c.y, px * 2.8 * flicker, Color::new(1.0, 0.85, 0.5, 0.16));
            // And a pool on the ground below, squashed to lie in the tilted plane.
            let foot = s + vec2(0.5, 0.9) * v.tpx;
            for k in 1..=9 {
                let r = k as f32 * 0.3 * flicker;
                draw_ellipse(foot.x, foot.y, v.tpx * r, v.tpx * r * 0.6, 0.0, Color::new(1.0, 0.72, 0.3, 0.022));
            }
        }
    }
}

/// A candle flame: a flickering teardrop, white at the heart, that the lens
/// lets glow.
fn draw_flame(g: &Game, base: Vec2, px: f32, h: u32, visible: bool, size: f32) {
    let flicker = 0.8 + 0.2 * (g.time * 11.0 + (h % 61) as f32).sin();
    let a = if visible { 1.0 } else { 0.6 };
    let (w, tall) = ((px * size).round().max(1.0), (px * 2.6 * size * flicker).round());
    let x = (base.x - w * 0.5).round();
    let sway = ((g.time * 5.0 + (h % 17) as f32).sin() * px * 0.3 * size).round();
    draw_rectangle(x + sway, base.y - tall, w, tall, Color::new(1.0, 0.8, 0.35, a));
    draw_rectangle(
        x - w * 0.5 + sway * 0.5,
        base.y - px * 1.2 * size,
        w * 2.0,
        px * 1.2 * size,
        Color::new(1.0, 0.62, 0.2, 0.55 * a),
    );
    draw_rectangle(x + sway, base.y - px * 1.6 * size, w, px * size, Color::new(1.0, 0.98, 0.86, a));
}

/// A prop's shadow, cast away from the light like a figure's.
fn draw_prop_shadow(g: &Game, tiles: &Tileset, p: IVec2, placed: &Placed, v: &View) {
    let s = v.at(p.as_vec2() + placed.offset);
    let foot = s + tiles.props.foot(placed.prop, placed.flip) * v.tpx;
    let at = p.as_vec2() + placed.offset + tiles.props.foot(placed.prop, placed.flip) - vec2(0.5, 0.92);
    let source = tiles.props.silhouette(placed.prop);
    lay_shadow(g, &tiles.props.texture, source, s.x, foot, at, placed.flip, false, 1.0, v);
}

/// Props stand in front of anyone just behind them, but the figures are drawn
/// after the props; so draw again any prop that a figure standing behind it
/// overlaps, unless someone stands on the prop's own tile, in front of it.
fn draw_props_in_front(g: &Game, tiles: &Tileset, v: &View, pal: &Palette) {
    let actors = g.actors.iter().enumerate().filter(|(i, a)| *i == 0 || g.map.is_visible(a.pos)).map(|(_, a)| a.draw);
    let folk = g.npcs.iter().filter(|n| g.map.is_visible(n.pos)).map(|n| n.draw);
    let walkers = g.walkers.iter().filter(|w| g.map.is_visible(w.pos)).map(|w| w.draw);
    let figures: Vec<Vec2> = actors.chain(folk).chain(walkers).collect();
    for at in &figures {
        let tile = at.floor().as_ivec2();
        for p in [tile + ivec2(0, 1), tile + ivec2(1, 1)] {
            let Some(placed) = prop_at(g, p) else { continue };
            let (front, height) = (tiles.props.front(placed.prop), tiles.props.height(placed.prop));
            let spot = p.as_vec2() + placed.offset;
            let blocked = figures.iter().any(|f| on(*f, spot));
            if g.map.explored[g.map.idx(p)] && !blocked && behind(*at, spot, front, height) {
                draw_prop(g, tiles, p, &placed, v, pal);
            }
        }
        // A tree reaches up over the feet of whoever stands behind it.
        for dx in -1..=1 {
            let p = tile + ivec2(dx, 1);
            if let Some(sprite) = landmark(g, p)
                && g.map.explored[g.map.idx(p)]
                && (at.x - p.x as f32).abs() < 1.0
            {
                draw_landmark(g, tiles, p, sprite, v, pal);
            }
        }
    }
}

/// Whether a figure drawn at `at` stands on the tile of a prop placed at `p`.
fn on(at: Vec2, p: Vec2) -> bool {
    at.y.round() == p.y.round() && (at.x - p.x).abs() < 1.0
}

/// Whether a figure drawn at `at` stands on a tile behind a prop placed at
/// `p`, close enough for the prop to hide its feet. `front` is how far down its
/// tile the prop's base reaches and `height` how tall it is in voxels.
fn behind(at: Vec2, p: Vec2, front: f32, height: usize) -> bool {
    let feet = at.y + 0.92;
    let base = p.y + front;
    let rises = height as f32 / voxel::SIDE as f32;
    at.y.round() < p.y.round() && (at.x - p.x).abs() < 1.0 && feet < base && feet > base - rises - 1.0
}

/// Specks in the air around the player, drifting through a window of the world
/// that wraps around so there are always a few in view.
fn draw_motes(g: &Game, v: &View, pal: &Palette) {
    if pal.motes == Motes::None || g.depth == 0 {
        return;
    }
    let window = vec2(40.0, 26.0);
    let corner = g.camera - window / 2.0;
    let count = match pal.motes {
        Motes::Embers => 70,
        _ => 160,
    };
    for k in 0..count {
        let h = hash(ivec2(k, 7), 0x5EED);
        let seed = vec2((h % 1000) as f32 / 1000.0, ((h >> 10) % 1000) as f32 / 1000.0) * window;
        let speed = 0.5 + ((h >> 20) % 100) as f32 / 100.0;
        let t = g.time;
        let drift = match pal.motes {
            Motes::Dust => vec2(0.25 * speed * t + (t * 0.7 + k as f32).sin() * 0.4, (t * 0.5 + k as f32).cos() * 0.3),
            Motes::Embers => vec2((t * 0.9 + k as f32).sin() * 0.6, -0.8 * speed * t),
            Motes::None => Vec2::ZERO,
        };
        // Wrap into the window so specks re-enter on the far side.
        let local = seed + drift - corner;
        let rel = vec2(local.x.rem_euclid(window.x), local.y.rem_euclid(window.y));
        let pos = corner + rel;
        let tile = pos.round().as_ivec2();
        // Embers glow on their own and drift through the dark too, fainter.
        let seen = g.map.is_visible(tile) && g.map.tile(tile).walkable();
        if !seen && pal.motes != Motes::Embers {
            continue;
        }
        let s = v.at(pos);
        let near = light(g, pos) - pal.ambient;
        let (color, size) = match pal.motes {
            Motes::Dust => {
                // Each speck glints now and then as it turns in the light.
                let glint = ((t * 1.3 + k as f32 * 2.3).sin() * 0.5 + 0.5).powf(1.5);
                (Color::new(1.0, 0.93, 0.78, near.max(0.0).sqrt() * (0.15 + 0.85 * glint)), v.zoom * 0.6)
            }
            _ => {
                let flick = 0.6 + 0.4 * (t * 5.0 + k as f32 * 1.7).sin();
                (Color::new(1.0, 0.45, 0.15, if seen { 0.8 } else { 0.35 } * flick), v.zoom * 0.6)
            }
        };
        draw_rectangle(s.x, s.y, size.max(1.0), size.max(1.0), color);
    }
}

/// Darkens the screen edges, more so the deeper the theme.
fn draw_vignette(strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let (w, h) = (screen_width(), screen_height());
    let steps = 16;
    let band = w.min(h) * 0.3 / steps as f32;
    // Stacked translucent frames, each one band further in, build a gradient.
    let a = strength / steps as f32 * 1.6;
    for k in 0..steps {
        let i = k as f32 * band;
        let c = Color::new(0.0, 0.0, 0.0, a);
        draw_rectangle(i, i, w - 2.0 * i, band, c);
        draw_rectangle(i, h - i - band, w - 2.0 * i, band, c);
        draw_rectangle(i, i + band, band, h - 2.0 * i - 2.0 * band, c);
        draw_rectangle(w - i - band, i + band, band, h - 2.0 * i - 2.0 * band, c);
    }
}

/// The level sign: text painted into the void near the start, anchored to the
/// map so it scrolls and scales with the world. It fades in as the level opens.
fn draw_sign(g: &Game, v: &View) {
    let sign = &g.sign;
    let fade = ((g.time - g.level_start) / 1.2).clamp(0.0, 1.0);
    let min = v.at(sign.min.as_vec2());
    let size = v.at((sign.min + sign.size).as_vec2()) - min;
    if fade <= 0.0 || min.x > screen_width() || min.y > screen_height() || min.x + size.x < 0.0 || min.y + size.y < 0.0
    {
        return;
    }

    // Font sizes follow the zoom; shrink uniformly if a line would overflow.
    let font = |i: usize| v.tpx * if i == 0 { SIGN_TITLE } else { SIGN_BODY };
    let widest = sign
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| measure_text(l, None, font(i) as u16, 1.0).width)
        .fold(0.0, f32::max);
    let scale = ((size.x - 2.0 * v.tpx) / widest).min(1.0);
    let line_h = |i: usize| font(i) * scale * if i == 0 { SIGN_TITLE_LINE } else { SIGN_BODY_LINE };
    let total: f32 = (0..sign.lines.len()).map(line_h).sum();

    let mut top = min.y + (size.y - total) / 2.0;
    for (i, line) in sign.lines.iter().enumerate() {
        let fs = font(i) * scale;
        let w = measure_text(line, None, fs as u16, 1.0).width;
        let x = (min.x + (size.x - w) / 2.0).round();
        let baseline = (top + fs * 0.8).round();
        let color =
            if i == 0 { Color::new(0.97, 0.82, 0.5, 0.95 * fade) } else { Color::new(0.88, 0.85, 0.8, 0.92 * fade) };
        shadow_text(line, x, baseline, fs, color);
        if i == 0 {
            // A thin rule under the title.
            let rule_w = w * 0.7;
            let y = top + fs * SIGN_TITLE_LINE - fs * 0.25;
            draw_rectangle(
                min.x + (size.x - rule_w) / 2.0,
                y,
                rule_w,
                (v.zoom * 0.5).max(1.0),
                Color::new(0.93, 0.76, 0.45, 0.35 * fade),
            );
        }
        top += line_h(i);
    }
}

/// How long the town's name stays up on arriving, and how long it takes to fade.
const ARRIVAL_SECS: f32 = 7.0;
const ARRIVAL_FADE: f32 = 1.0;

/// The town's sign. Hollowmere is all lit ground with no dark to paint it into, so
/// it stands at the top of the screen for a few seconds on arriving.
fn draw_arrival(g: &Game) {
    let t = g.time - g.level_start;
    let fade = (t / 1.2).min((ARRIVAL_SECS - t) / ARRIVAL_FADE).clamp(0.0, 1.0);
    // A banner or a notice has the top of the screen to itself.
    let taken = g.banner.as_ref().is_some_and(|b| g.time - b.at < BANNER_SECS)
        || g.toast.as_ref().is_some_and(|t| g.time - t.at < TOAST_SECS);
    if fade <= 0.0 || taken {
        return;
    }
    let mut top = screen_height() * 0.05;
    for (i, line) in g.sign.lines.iter().enumerate() {
        let size = ui::px(if i == 0 { 30.0 } else { 18.0 });
        let x = ((screen_width() - ui::width(line, size)) / 2.0).round();
        let color =
            if i == 0 { Color::new(0.97, 0.82, 0.5, 0.95 * fade) } else { Color::new(0.88, 0.85, 0.8, 0.92 * fade) };
        shadow_text(line, x, (top + size * 0.8).round(), size, color);
        top += size * if i == 0 { SIGN_TITLE_LINE } else { SIGN_BODY_LINE };
    }
}

fn draw_items(g: &Game, tiles: &Tileset, v: &View) {
    for s in g.map.charge.iter().flat_map(|c| &c.sluices).filter(|s| g.map.is_visible(s.wheel)) {
        let at = s.wheel.as_vec2();
        let p = v.at(at);
        // Turned, it shows dull.
        let lit = v.torch(light(g, at), at);
        let tint = if s.turned { mix(lit, BLACK, 0.45) } else { lit };
        tiles.draw(ts::SLUICE_WHEEL, p.x, p.y, v.zoom, tint, false);
    }
    // The rope down the old well's shaft, with the light it comes down in.
    if let Some(c) = g.map.shaft.filter(|&c| g.map.is_visible(c)) {
        let p = v.at(c.as_vec2());
        let half = v.tpx * 0.5;
        draw_circle(p.x + half, p.y + half, v.tpx * 0.9, Color::new(0.75, 0.8, 0.9, 0.12));
        let x = p.x + half;
        draw_line(x, p.y - v.tpx * 2.5, x, p.y + half, v.zoom * 1.5, Color::new(0.6, 0.5, 0.32, 0.9));
    }
    if g.hands_full() {
        let at = g.player().draw;
        let p = v.at(at);
        tiles.draw(ts::CLAPPER, p.x, p.y - v.tpx * 0.75, v.zoom, v.torch(light(g, at), at), false);
    }
    if g.barred() && g.map.is_visible(g.map.exit) {
        let at = g.map.exit.as_vec2();
        let s = v.at(at);
        tiles.draw(ts::GRATE, s.x, s.y, v.zoom, v.torch(light(g, at), at), false);
    }
    for it in &g.items {
        if !g.map.is_visible(it.pos) {
            continue;
        }
        let phase = g.time * 3.0 + (it.pos.x * 7 + it.pos.y) as f32;
        let mut bob = (phase.sin() * 0.5).round() / TILE; // One texel up/down.
        // What falls from a boss's robes hits the floor and hops twice.
        if let Some(f) = g.fall.as_ref().filter(|f| f.pos == it.pos && f.age >= FALL_DROP) {
            let t = ((f.age - FALL_DROP) / 0.5).min(1.0);
            bob -= (t * std::f32::consts::PI * 2.0).sin().abs() * (1.0 - t) * 0.35;
        }
        let s = v.at(it.pos.as_vec2() + vec2(0.0, bob));
        let sprite = match it.kind {
            ItemKind::Potion => ts::POTION,
            ItemKind::Gold(_) => ts::GOLD,
            ItemKind::Curio(id) => {
                draw_curio_gleam(g, s, phase, id.cursed(), v);
                id.curio().sprite
            }
            ItemKind::Oil(id) => {
                draw_relic_gleam(g, s, phase, v);
                id.oil().sprite
            }
            ItemKind::Key => {
                draw_relic_gleam(g, s, phase, v);
                ts::WARDEN_KEY
            }
            ItemKind::Relic => {
                draw_relic_gleam(g, s, phase, v);
                QUEST.relic.sprite
            }
            ItemKind::Page => {
                draw_page(s, v.torch(light(g, it.pos.as_vec2()), it.pos.as_vec2()), phase, v);
                continue;
            }
        };
        let tint = v.torch(light(g, it.pos.as_vec2()), it.pos.as_vec2());
        tiles.draw_figure(sprite, s.x, s.y, v.zoom, tint, false, Pose::default());
    }
}

/// A faint shimmer under a curio, so a rare find stands out from the gold: violet, or red
/// under a cursed one.
fn draw_curio_gleam(g: &Game, s: Vec2, phase: f32, cursed: bool, v: &View) {
    let c = s + v.tpx * 0.5;
    let pulse = 0.5 + 0.5 * (g.time * 2.0 + phase).sin();
    let (r, g, b) = if cursed { (1.0, 0.25, 0.2) } else { (0.75, 0.5, 1.0) };
    draw_circle(c.x, c.y, v.tpx * (0.5 + 0.08 * pulse), Color::new(r, g, b, 0.08 + 0.05 * pulse));
}

/// A torn page lying on the floor: a slanted scrap of parchment with a few lines
/// of ink and a notched corner, and a faint warm gleam so it isn't missed.
fn draw_page(s: Vec2, tint: Color, phase: f32, v: &View) {
    let c = s + v.tpx * 0.5;
    let pulse = 0.5 + 0.5 * (phase * 0.8).sin();
    draw_circle(c.x, c.y, v.tpx * 0.42, Color::new(1.0, 0.85, 0.5, 0.05 + 0.03 * pulse));
    let (w, h) = (v.tpx * 0.44, v.tpx * 0.56);
    let tilt = -0.28;
    let tinted = |r: f32, g: f32, b: f32| Color::new(r * tint.r, g * tint.g, b * tint.b, 1.0);
    let sheet = |x: f32, y: f32, w: f32, h: f32, color: Color| {
        let params = DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: tilt, color };
        draw_rectangle_ex(c.x + x, c.y + y, w, h, params);
    };
    sheet(v.zoom * 0.5, v.zoom * 0.5, w, h, Color::new(0.0, 0.0, 0.0, 0.3));
    sheet(0.0, 0.0, w, h, tinted(0.86, 0.78, 0.58));
    // Ink, in lines that run to a ragged end.
    let ink = tinted(0.3, 0.22, 0.16);
    let line = (v.zoom * 0.7).max(1.0);
    for (i, frac) in [0.8, 0.6, 0.7, 0.4].iter().enumerate() {
        let y = -h * 0.3 + i as f32 * h * 0.2;
        // The lines sit on the sheet's slant, so shift them along it.
        let (dx, dy) = (-w * 0.5 * (1.0 - frac) * tilt.cos(), -w * 0.5 * (1.0 - frac) * tilt.sin());
        sheet(dx - y * tilt.sin(), dy + y * tilt.cos(), w * 0.7 * frac, line, ink);
    }
}

/// A warm pulse of light under the relic, and a glint now and then, so the
/// one item that matters is hard to miss lying in the dark.
fn draw_relic_gleam(g: &Game, s: Vec2, phase: f32, v: &View) {
    let c = s + v.tpx * 0.5;
    let pulse = 0.5 + 0.5 * (g.time * 2.5).sin();
    draw_circle(c.x, c.y, v.tpx * (0.7 + 0.1 * pulse), Color::new(1.0, 0.8, 0.35, 0.1 + 0.06 * pulse));
    draw_circle(c.x, c.y, v.tpx * 0.38, Color::new(1.0, 0.85, 0.45, 0.16 + 0.08 * pulse));
    // A four-pointed glint flares on the rim every couple of seconds.
    let cycle = (phase * 0.25).rem_euclid(1.0);
    if cycle < 0.15 {
        let k = (cycle / 0.15 * std::f32::consts::PI).sin();
        let at = c + vec2(v.tpx * 0.18, -v.tpx * 0.22);
        let (long, thin) = (v.tpx * 0.28 * k, v.zoom.max(1.0));
        let color = Color::new(1.0, 0.95, 0.75, k);
        draw_rectangle(at.x - long, at.y - thin * 0.5, long * 2.0, thin, color);
        draw_rectangle(at.x - thin * 0.5, at.y - long, thin, long * 2.0, color);
    }
}

/// The Warden's fall. It reels under the killing blow, dropping its chain;
/// topples away from the player and hits the floor, where the clapper falls
/// from its robes; then crumbles to dust while its shade rises and fades,
/// laid to rest at last.
fn draw_fall(g: &Game, f: &Fall, tiles: &Tileset, v: &View) {
    if !g.map.is_visible(f.pos) {
        return;
    }
    use std::f32::consts::PI;
    let age = f.age;
    let stats = f.kind.stats();
    let (sprite, k) = (stats.sprite, stats.scale); // Drawn as large as in life.
    let size = v.tpx * k;
    let s = v.at(f.draw);
    let texel = v.tpx / 16.0;
    let feet = vec2(s.x + v.tpx * 0.5, s.y + v.tpx);
    let lit = light(g, f.draw).max(0.6);
    // It falls away from the player.
    let away = if f.draw.x < g.player().draw.x { -1.0 } else { 1.0 };

    // The body: reeling, then toppling about its feet, then lying still and crumbling.
    let (shove, angle, alpha, ash) = if age < FALL_TOPPLE {
        let u = age / FALL_TOPPLE;
        let shudder = (age * 55.0).sin() * (1.0 - u) * texel * 1.5;
        (vec2(shudder, -(u * PI).sin() * texel * 2.0), 0.0, 1.0, 0.0)
    } else if age < FALL_DROP {
        let u = (age - FALL_TOPPLE) / (FALL_DROP - FALL_TOPPLE);
        (Vec2::ZERO, away * u * u * 1.45, 1.0, u * 0.5)
    } else {
        let t = age - FALL_DROP;
        let settle = (t * 30.0).sin() * (1.0 - t / 0.25).max(0.0) * 0.08;
        let crumble = ((age - FALL_DROP - 0.5) / (FALL_END - FALL_DROP - 0.5)).clamp(0.0, 1.0);
        (Vec2::ZERO, away * (1.45 - settle), 1.0 - crumble, 0.5 + crumble * 0.5)
    };
    if age < FALL_TOPPLE {
        draw_shadow(g, tiles, sprite, f.draw, f.flip, false, k, v);
    }
    let shade = lit * (1.0 - ash * 0.55);
    let tint =
        if age < 0.12 { Color::new(1.0, 0.25, 0.25, 1.0) } else { Color::new(shade, shade * 0.95, shade * 0.9, alpha) };
    let pivot = feet + shove;
    tiles.draw_toppling(sprite, pivot, size, tint, f.flip, angle);

    // Its chain slips from its grip: links drop from overhead to its feet.
    if age < FALL_TOPPLE + 0.3 {
        let u = (age / (FALL_TOPPLE * 0.8)).min(1.0);
        for n in 0..6 {
            let spread = (n as f32 - 2.5) * texel * 2.5;
            let x = feet.x + spread + (n as f32 * 1.7).sin() * texel * 2.0;
            let y = feet.y - size * 0.9 * (1.0 - u * u) - texel;
            let link = Color::new(0.62 * lit, 0.6 * lit, 0.58 * lit, 1.0);
            draw_rectangle(x, y, v.zoom * 1.5, v.zoom * 1.5, link);
        }
    }

    // Ash drifting up from the body as it crumbles.
    if age > FALL_DROP + 0.3 {
        for n in 0..12 {
            let rise = ((age - FALL_DROP - 0.3) * 0.7 + n as f32 * 0.137).rem_euclid(1.0);
            let x = feet.x + away * ((n as f32 * 2.3).sin() * 0.5 + 0.5) * size * 0.9;
            let at = vec2(x + (age * 2.0 + n as f32).sin() * texel * 2.0, feet.y - texel * 3.0 - rise * size * 0.8);
            let c = Color::new(0.5, 0.48, 0.46, (1.0 - rise) * 0.8 * (1.0 - age / FALL_END).min(0.6) / 0.6);
            draw_rectangle(at.x, at.y, v.zoom, v.zoom, c);
        }
    }

    // Its shade rises from where it fell, pale and quiet, and fades away.
    let rise_from = FALL_TOPPLE + 0.2;
    if age > rise_from {
        let u = (age - rise_from) / (FALL_END - rise_from);
        let a = (u * PI).sin();
        let column = Color::new(0.75, 0.85, 1.0, 0.1 * a);
        draw_rectangle(feet.x - v.tpx * 0.75, feet.y - v.tpx * 3.5, v.tpx * 0.9, v.tpx * 3.5, column);
        draw_rectangle(feet.x - v.tpx * 0.2, feet.y - v.tpx * 3.5, v.tpx * 0.4, v.tpx * 3.5, column);
        let grow = k + u * 0.3;
        let sz = v.tpx * grow;
        let lift = u * v.tpx * 1.8;
        let sway = (age * 3.0).sin() * texel * 1.5;
        let ghost = Color::new(0.7, 0.85, 1.0, 0.5 * a);
        let (x, y) = (feet.x - sz * 0.5 + sway, feet.y - sz - lift);
        tiles.draw_figure(sprite, x, y, grow * v.zoom, ghost, f.flip, Pose::default());
    }
}

/// The way a figure's shadow falls and how long it is, in tiles. In town the
/// moon casts every shadow the same way; below, the player's lantern does, and
/// the player's own falls away from the lantern hand.
fn shadow_cast(g: &Game, p: Vec2, player: bool) -> Option<(Vec2, f32)> {
    if g.depth == 0 {
        return Some((vec2(0.45, 0.9).normalize(), 0.8));
    }
    let away = if player { vec2(if g.player().flip { 0.6 } else { -0.6 }, 0.5) } else { p - g.player().draw };
    let dist = away.length();
    (dist > 0.05).then(|| (away / dist, (0.45 + dist * 0.1).min(0.9)))
}

/// A figure's shadow: a dark pool at its feet, and its silhouette laid flat on
/// the ground, cast away from the light and longer the further it stands.
/// The top left corner and zoom of a figure drawn `k` times its tile's size, its feet left where they stand.
fn sized(s: Vec2, k: f32, v: &View) -> (Vec2, f32) {
    (s - vec2(0.5, 1.0) * v.tpx * (k - 1.0), v.zoom * k)
}

#[allow(clippy::too_many_arguments)]
fn draw_shadow(g: &Game, tiles: &Tileset, sprite: usize, at: Vec2, flip: bool, player: bool, k: f32, v: &View) {
    let s = v.at(at);
    let feet = vec2(s.x + v.tpx * 0.5, s.y + v.tpx * 0.92);
    draw_ellipse(feet.x, feet.y, v.tpx * 0.32 * k, v.tpx * 0.1 * k, 0.0, Color::new(0.0, 0.0, 0.0, 0.35));
    lay_shadow(g, &tiles.texture, tiles.source(sprite), sized(s, k, v).0.x, feet, at, flip, player, k, v);
}

/// Lays the shape in `source` flat on the ground as a shadow: flipped upside
/// down so it meets the ground at `feet`, squashed, then swung round the feet to
/// point away from the light. `left` is the screen x of the shape's left edge
/// and `at` the world position of the figure casting it.
#[allow(clippy::too_many_arguments)]
fn lay_shadow(
    g: &Game,
    texture: &Texture2D,
    source: Rect,
    left: f32,
    feet: Vec2,
    at: Vec2,
    flip: bool,
    player: bool,
    k: f32,
    v: &View,
) {
    let Some((dir, length)) = shadow_cast(g, at, player) else { return };
    let alpha = if g.depth == 0 { 0.4 } else { 0.4 * (light(g, at) - palette(g.map.theme).ambient).clamp(0.4, 1.0) };
    let (w, h) = (v.tpx * k, v.tpx * k * length);
    draw_texture_ex(
        texture,
        left,
        feet.y,
        Color::new(0.0, 0.0, 0.0, alpha),
        DrawTextureParams {
            dest_size: Some(vec2(w, h)),
            source: Some(source),
            rotation: (-dir.x).atan2(dir.y),
            pivot: Some(feet),
            flip_x: flip,
            flip_y: true,
        },
    );
}

/// Townsfolk and passers-by.
fn draw_townsfolk(g: &Game, tiles: &Tileset, v: &View) {
    let folk = g.npcs.iter().map(|n| (n.pos, n.draw, n.person().sprite, n.flip, n.stride, gesture(g, n)));
    let walkers = g.walkers.iter().map(|w| (w.pos, w.draw, w.kind().sprite, w.flip, w.stride, Vec2::ZERO));
    for (pos, draw, sprite, flip, stride, lean) in folk.chain(walkers) {
        if !g.map.is_visible(pos) {
            continue;
        }
        let sprite = pose(sprite, stride_frame(stride, draw, pos));
        let s = v.at(draw + lean);
        draw_shadow(g, tiles, sprite, draw, flip, false, 1.0, v);
        outline(tiles, v, sprite, s.x, s.y, v.zoom, flip);
        tiles.draw_figure(sprite, s.x, s.y, v.zoom, v.torch(light(g, draw).max(0.7), draw), flip, Pose::default());
    }
}

/// How far a villager's gesture has them off their spot, in tiles.
fn gesture(g: &Game, n: &Npc) -> Vec2 {
    let Some(said) = &n.speech else { return Vec2::ZERO };
    let toward = (g.player().draw - n.draw).normalize_or_zero();
    // Out and back once, and for a lean, holding there while the words last.
    let t = (said.age / GESTURE_SECS).min(1.0);
    let once = (t * std::f32::consts::PI).sin();
    let hold = (said.age / 0.25).min((SPEECH_SECS - said.age) / 0.25).clamp(0.0, 1.0);
    match said.gesture {
        Gesture::Nod => vec2(0.0, 0.08 * once),
        Gesture::Bow => vec2(0.0, 0.16 * once),
        Gesture::Hop => vec2(0.0, -0.3 * (t * std::f32::consts::TAU).sin().abs()),
        Gesture::StepUp => toward * 0.3 * hold,
        Gesture::StepBack => toward * -0.25 * hold,
        Gesture::TurnAway => Vec2::ZERO,
    }
}

/// What villagers call out, over their heads and clear of their names.
fn draw_speech(g: &Game, v: &View) {
    let size = (v.zoom * 3.8).max(ui::px(17.0));
    for n in g.npcs.iter().filter(|n| g.map.is_visible(n.pos)) {
        let Some(said) = &n.speech else { continue };
        let fade = (said.age / 0.2).min((SPEECH_SECS - said.age) / 0.5).clamp(0.0, 1.0);
        let lines = crate::menu::wrap(&said.text, size * 13.0, size);
        let widest = lines.iter().map(|l| measure_text(l, None, size as u16, 1.0).width).fold(0.0, f32::max);
        let (line_h, pad) = (size * 1.05, size * 0.45);
        let (w, h) = (widest + pad * 2.0, lines.len() as f32 * line_h + pad * 1.4);
        let s = v.at(n.draw);
        // Kept on the screen, whoever is speaking at its edge.
        let x = (s.x + (v.tpx - w) / 2.0).clamp(8.0, (screen_width() - w - 8.0).max(8.0)).round();
        // Over their head, or at their feet when the lamplighter is on the far side, so as never to cover them.
        let above = g.player().draw.y >= n.draw.y;
        let y = if above { (s.y - v.zoom * 7.0 - h).max(8.0) } else { s.y + v.tpx + v.zoom * 3.0 }.round();
        draw_rectangle(x, y, w, h, Color::new(0.07, 0.065, 0.09, 0.82 * fade));
        draw_rectangle_lines(x, y, w, h, 2.0, Color::new(0.95, 0.78, 0.4, 0.4 * fade));
        for (i, l) in lines.iter().enumerate() {
            shadow_text(l, x + pad, y + pad * 0.4 + (i + 1) as f32 * line_h, size, Color::new(0.93, 0.9, 0.82, fade));
        }
    }
}

/// Townsfolk's names, once the player is close.
fn draw_name_tags(g: &Game, v: &View) {
    let size = (v.zoom * 3.5).max(ui::px(16.0));
    for n in &g.npcs {
        if !g.map.is_visible(n.pos) {
            continue;
        }
        let s = v.at(n.draw);
        let near = (n.draw - g.player().draw).length();
        if near < 4.5 {
            let alpha = ((4.5 - near) / 1.5).clamp(0.0, 1.0);
            let name = n.person().name;
            let w = measure_text(name, None, size as u16, 1.0).width;
            shadow_text(
                name,
                (s.x + (v.tpx - w) / 2.0).round(),
                s.y - v.zoom * 2.0,
                size,
                Color::new(0.95, 0.85, 0.6, alpha),
            );
        }
    }
}

fn draw_actors(g: &Game, tiles: &Tileset, v: &View) {
    // The slain, caught in white for the length of the blow that killed them.
    for ghost in g.ghosts.iter().filter(|x| g.map.is_visible(x.draw.round().as_ivec2())) {
        let stats = ghost.kind.stats();
        let (s, scale) = sized(v.at(ghost.draw), stats.scale, v);
        let fade = (ghost.life / GHOST_LIFE).clamp(0.0, 1.0);
        let tint = Color::new(1.0, 1.0, 1.0, fade);
        tiles.draw_figure(stats.sprite, s.x, s.y, scale, tint, ghost.flip, Pose { white: fade, ..Pose::default() });
    }
    // Reverse so the player (index 0) is drawn on top.
    for (i, a) in g.actors.iter().enumerate().rev() {
        if i != 0 && !g.map.is_visible(a.pos) {
            continue;
        }
        // A winding-up monster draws back from its target and brightens until it strikes.
        if a.submerged {
            draw_ripples(g, a.draw, v);
            continue;
        }
        if let (true, Some(restless)) = (a.down > 0.0, a.restless()) {
            draw_fallen(g, tiles, a, restless.fallen, v);
            continue;
        }
        if i == 0 && g.surfacing.is_some_and(|s| s.age < WELL_OUT) {
            draw_surfacing(g, tiles, v);
            continue;
        }
        let tell = tell(a);
        let mut at = a.draw + a.bump + tell.back;
        if a.kind.stats().traits.hatch.is_some() && a.hatch < HATCH_WOBBLE {
            // About to split: it quivers harder as the last moments run out.
            let shake = 1.0 - a.hatch / HATCH_WOBBLE;
            at.x += (g.time * 40.0).sin() * 0.06 * shake;
        }
        let kneel = if i == 0 { g.kneel_progress() } else { None };
        // Kneeling, the lamplighter sinks a little towards the brazier.
        let sink = kneel.map_or(Vec2::ZERO, |t| {
            let toward = g.kneeling_at().map_or(Vec2::ZERO, |b| (b.as_vec2() - a.draw).normalize_or_zero());
            vec2(toward.x * 0.08, 0.14 + toward.y * 0.04) * (t * 8.0).min(1.0)
        });
        let s = v.at(at + sink);
        let stats = a.kind.stats();
        let frame = match stats.motion {
            Motion::Wingbeat => {
                // Always on the wing: base, wings up, base, wings down.
                let beat = (g.time * 14.0) as usize;
                beat.is_multiple_of(2).then_some(beat / 2 % 2)
            }
            Motion::Walk => stride_frame(a.stride, a.draw, a.pos),
        };
        // The lamplighter shows the gear bought for it; everyone else is just posed.
        let sprite =
            if i == 0 { ts::geared(stats.sprite, g.weapon, g.armor, frame) } else { pose(stats.sprite, frame) };
        // Something swimming has no shadow on the ground.
        if !a.kind.swims() {
            draw_shadow(g, tiles, sprite, at, a.flip, i == 0, stats.scale, v);
        }
        // A blow shows white for a moment, then red; a wind-up warms and brightens.
        let mut pose = Pose { stretch: squash_stretch(a.squash), white: tell.white };
        let tint = if a.flash > 0.0 {
            if a.flash > FLASH_RED {
                pose.white = 1.0;
            }
            Color::new(1.0, 0.25, 0.25, 1.0)
        } else if a.shock > 0.0 {
            // Charging: it crackles brighter and flickers faster until it lets go.
            let t = 1.0 - a.shock / a.kind.stats().traits.shock.map_or(1.0, |c| c.windup);
            let flicker = 0.5 + 0.5 * (g.time * (20.0 + 30.0 * t)).sin();
            Color::new(0.6 + 0.4 * flicker * t, 0.9 + 0.1 * flicker, 1.0, 1.0)
        } else if tell.windup > 0.0 {
            Color::new(1.0, 1.0 - 0.3 * tell.windup, 0.55 - 0.4 * tell.windup, 1.0)
        } else if i == 0 && g.dead {
            Color::new(0.45, 0.1, 0.1, 1.0)
        } else if a.oiled.frozen > 0.0 {
            // Ice, thinning as it gives.
            mix(v.torch(light(g, a.draw).max(0.6), a.draw), OilId::Frost.oil().colour, (a.oiled.frozen * 2.0).min(1.0))
        } else if a.oiled.burning > 0.0 {
            let flicker = 0.5 + 0.5 * (g.time * 24.0 + i as f32).sin();
            mix(OilId::Ember.oil().colour, Color::new(1.0, 0.8, 0.4, 1.0), flicker)
        } else if a.oiled.marked > 0.0 {
            let pulse = 0.5 + 0.3 * (g.time * 6.0).sin();
            mix(v.torch(light(g, a.draw).max(0.6), a.draw), OilId::Grave.oil().colour, pulse)
        } else if a.slowed > 0.0 {
            // Sodden: slowed by a shove into water.
            let lit = v.torch(light(g, a.draw).max(0.6), a.draw);
            Color::new(lit.r * 0.6, lit.g * 0.8, lit.b, 1.0)
        } else {
            v.torch(light(g, a.draw).max(0.6), a.draw)
        };
        let (mut corner, scale) = sized(s, stats.scale, v);
        // The shadow, the lamp's glow and all else stay where they are: only the figure leaves the ground.
        corner.y -= ts::stride_lift(stats.sprite, frame) * scale;
        outline(tiles, v, sprite, corner.x, corner.y, scale, a.flip);
        tiles.draw_figure(sprite, corner.x, corner.y, scale, tint, a.flip, pose);
        if stats.boss.is_some() {
            draw_glint(&tell, s + vec2(0.0, -v.tpx * 0.25), v);
            continue; // Its health shows in the boss bar instead.
        }
        draw_glint(&tell, s, v);
        if i == 0 && !g.dead {
            draw_lantern_glow(g, s, a.flip, v);
            if let Some(t) = g.drink_progress() {
                draw_drinking(tiles, s, a.flip, t, tint, v);
            }
            if let (Some(t), Some(at)) = (kneel, g.kneeling_at()) {
                draw_kneeling(g, s, at, t, v);
            }
        }
    }
}

/// A creature lying where it was struck down, not dead: it twitches as it gathers itself to get up.
fn draw_fallen(g: &Game, tiles: &Tileset, a: &Actor, sprite: usize, v: &View) {
    let stirring = a.stirring();
    // Twitches in fits: a hard jerk and a heave off the floor, then slack again, the fits running closer together.
    let fit = if (g.time * (9.0 + 8.0 * stirring)).sin() > 0.2 { stirring.sqrt() } else { 0.0 };
    let at = a.draw + vec2((g.time * 47.0).sin() * 0.14 * fit, -0.12 * fit);
    let scale = a.kind.stats().scale;
    draw_shadow(g, tiles, sprite, at, a.flip, false, scale, v);
    let (s, scale) = sized(v.at(at), scale, v);
    outline(tiles, v, sprite, s.x, s.y, scale, a.flip);
    let lit = v.torch(light(g, a.draw).max(0.5), a.draw);
    tiles.draw_figure(sprite, s.x, s.y, scale, mix(lit, WHITE, 0.35 * stirring), a.flip, Pose::default());
}

/// How far down its tile the mouth of the well lies, where whoever climbs it comes into view.
const WELL_MOUTH: f32 = 0.62;

/// The lamplighter coming up the well hand over hand, then over the rim onto the grass.
fn draw_surfacing(g: &Game, tiles: &Tileset, v: &View) {
    let Some(s) = g.surfacing.filter(|s| s.age >= WELL_CLIMB) else { return };
    let a = g.player();
    let stats = a.kind.stats();
    let tint = v.torch(light(g, a.draw).max(0.6), a.draw);
    let frame = Some((s.age * 7.0) as usize % 2);
    let sprite = ts::geared(stats.sprite, g.weapon, g.armor, frame);
    if s.age < WELL_RIM {
        // Three pulls on the rope, each quick and then held.
        let pulls = 3.0 * (s.age - WELL_CLIMB) / (WELL_RIM - WELL_CLIMB);
        let up = ((pulls.floor() + (pulls.fract() * 1.6).min(1.0)) / 3.0).min(1.0);
        let c = v.at(a.draw) + vec2(0.0, (WELL_MOUTH - up) * v.tpx);
        tiles.draw_sunk(sprite, c.x, c.y, v.zoom, tint, a.flip, up);
        return;
    }
    let t = (s.age - WELL_RIM) / (WELL_OUT - WELL_RIM);
    // From the rim, where the feet are, down to the ground of the next tile in one short hop.
    let lift = (1.0 - WELL_MOUTH) * (1.0 - t) + 0.35 * (t * std::f32::consts::PI).sin();
    draw_shadow(g, tiles, sprite, a.draw, a.flip, true, stats.scale, v);
    let c = v.at(a.draw) - vec2(0.0, lift * v.tpx);
    tiles.draw_figure(sprite, c.x, c.y, v.zoom, tint, a.flip, Pose::default());
    draw_lantern_glow(g, c, a.flip, v);
}

/// The well's water the one time it goes: heaving at the brim, thrown up and out as the rope is
/// climbed, and falling in drops that splash and soak into the grass.
fn draw_well_water(g: &Game, v: &View) {
    let Some(s) = g.surfacing.filter(|s| s.drains) else { return };
    let mouth = g.map.well.as_vec2() + vec2(0.5, WELL_MOUTH - 0.05);
    let c = v.at(mouth);
    let (water, foam) = (Color::new(0.32, 0.5, 0.86, 1.0), Color::new(0.78, 0.9, 1.0, 1.0));
    if s.age < WELL_BURST {
        // It domes and sinks, higher each time, and bubbles.
        let t = s.age / WELL_BURST;
        let heave = (t * std::f32::consts::PI * 3.0).sin().abs() * t;
        let rise = heave * 0.22 * v.tpx;
        draw_ellipse(c.x, c.y - rise * 0.5, v.tpx * 0.36, v.tpx * 0.1 + rise, 0.0, water);
        draw_ellipse(c.x, c.y - rise * 0.9, v.tpx * 0.2, v.tpx * 0.03 + rise * 0.4, 0.0, Color { a: 0.5, ..foam });
        for k in 0..6 {
            let pop = (s.age * 4.0 + k as f32 * 0.39).fract();
            let x = c.x + ((k * 5 % 6) as f32 / 5.0 - 0.5) * 0.6 * v.tpx;
            draw_circle(x, c.y - rise - pop * 0.12 * v.tpx, v.zoom * (0.5 + pop), Color { a: (1.0 - pop) * t, ..foam });
        }
        return;
    }
    let age = s.age - WELL_BURST;
    // The column, up and gone, falling back down the shaft.
    let column = age / 0.32;
    if column < 1.0 {
        let tall = (column * std::f32::consts::PI).sin() * 1.3 * v.tpx;
        let wide = v.tpx * (0.3 - 0.12 * column);
        draw_rectangle(c.x - wide, c.y - tall, wide * 2.0, tall, Color { a: 0.8, ..water });
        draw_rectangle(c.x - wide * 0.4, c.y - tall, wide * 0.5, tall, Color { a: 0.6, ..foam });
        draw_ellipse(c.x, c.y - tall, wide * 1.3, wide * 0.7, 0.0, Color { a: 0.8, ..foam });
    }
    for d in splashes(g, age) {
        if d.since >= 0.0 {
            continue;
        }
        let at = v.at(d.at);
        let size = (v.zoom * d.size).max(1.0);
        draw_rectangle(at.x, at.y - d.height * v.tpx, size, size * 1.6, if d.foam { foam } else { water });
    }
}

/// A drop of the water thrown out of the well.
struct Splash {
    /// Over which spot of ground it is, in tiles, and how high above it.
    at: Vec2,
    height: f32,
    /// Across, in sheet pixels.
    size: f32,
    foam: bool,
    /// Seconds since it landed; negative while it is in the air.
    since: f32,
}

/// The well's water `age` seconds after it is thrown out, drop by drop.
fn splashes(g: &Game, age: f32) -> impl Iterator<Item = Splash> {
    const DROPS: u32 = 90;
    const FALL: f32 = 9.0;
    let well = g.map.well;
    let mouth = well.as_vec2() + vec2(0.5, WELL_MOUTH - 0.05);
    (0..DROPS).map(move |k| {
        let h = hash(well, k.wrapping_mul(0x51_7C));
        let part = |shift: u32| ((h >> shift) & 0xFF) as f32 / 255.0;
        let (sin, cos) = (std::f32::consts::TAU * (k as f32 + part(0)) / DROPS as f32).sin_cos();
        let up = 2.2 + 2.4 * part(8);
        let flight = 2.0 * up / FALL;
        let t = age.min(flight);
        Splash {
            at: mouth + vec2(cos, sin * 0.8) * (0.6 + 1.1 * part(16)) * t / flight,
            height: up * t - 0.5 * FALL * t * t,
            size: 0.6 + 0.9 * part(4),
            foam: k % 3 == 0,
            since: age - flight,
        }
    })
}

/// Where the well's water has come down: a ring as each drop lands, over grass that is dark until it dries.
fn draw_well_puddles(g: &Game, v: &View) {
    let Some(s) = g.surfacing.filter(|s| s.drains && s.age >= WELL_BURST) else { return };
    for d in splashes(g, s.age - WELL_BURST).filter(|d| d.since >= 0.0) {
        let at = v.at(d.at);
        let dry = ((WELL_DRY - s.age) / 1.2).clamp(0.0, 1.0);
        let wide = v.zoom * (1.5 + d.size * 1.5);
        draw_ellipse(at.x, at.y, wide, wide * 0.5, 0.0, Color::new(0.03, 0.07, 0.14, 0.28 * dry));
        let ring = d.since / 0.3;
        if ring < 1.0 {
            let r = v.tpx * (0.05 + 0.14 * ring);
            let c = Color::new(0.78, 0.9, 1.0, 0.7 * (1.0 - ring));
            draw_ellipse_lines(at.x, at.y, r, r * 0.5, 0.0, v.zoom * 0.5, c);
        }
    }
}

/// A one-pixel dark outline round a figure, drawn under it when the Outlines
/// option is on: the sprite laid in dark ink one pixel of its art out in every
/// direction. It keeps a figure's shape clear against busy floors such as the
/// Ossuary's bones. `scale` is the sprite's, and the pixel is half of it.
fn outline(tiles: &Tileset, v: &View, sprite: usize, x: f32, y: f32, scale: f32, flip: bool) {
    if !v.outlines {
        return;
    }
    let d = (scale * 0.5).round().max(1.0);
    let ink = Color::new(0.02, 0.015, 0.03, 0.92);
    for (dx, dy) in
        [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
    {
        tiles.draw(sprite, x + dx * d, y + dy * d, scale, ink, flip);
    }
}

/// A figure's sprite, or one of its walk frames.
fn pose(sprite: usize, frame: Option<usize>) -> usize {
    frame.map_or(sprite, |f| ts::walk_frame(sprite, f))
}

/// How far a figure draws back from the blow it is winding up, in tiles.
const DRAW_BACK: f32 = 3.0 / 16.0;
/// The share of a wind-up, at its end, that is shown as a glint.
const GLINT_AT: f32 = 0.88;

/// What a wind-up looks like at this moment: the figure leans back, brightens, and
/// glints just before the blow lands, so a strike can be read and sidestepped.
struct Tell {
    /// Progress through the wind-up, from 0 (not winding up) to 1.
    windup: f32,
    /// Where the figure sits relative to where it stands.
    back: Vec2,
    /// The way the blow will fall.
    aim: Vec2,
    /// How strongly white is washed over the figure.
    white: f32,
    glint: bool,
}

fn tell(a: &Actor) -> Tell {
    let (windup, aim) = windup_of(a);
    let aim = aim.normalize_or_zero();
    // It draws back quickly, then holds, rather than creeping.
    let lean = 1.0 - (1.0 - windup) * (1.0 - windup);
    let glint = windup >= GLINT_AT;
    Tell { windup, back: -aim * DRAW_BACK * lean, aim, white: if glint { 0.8 } else { windup * 0.4 }, glint }
}

/// A figure squashed by a blow: narrower and a touch taller when hit from the
/// side, shorter and a touch wider when hit from above or below. Whole sheet
/// pixels, so it stays crisp: up to 2 pixels at the moment of contact.
fn squash_stretch(squash: Vec2) -> Vec2 {
    let n = (squash.length() * 2.0).round();
    let give = (n * 0.5).round();
    if squash.x.abs() >= squash.y.abs() { vec2(-n, give) } else { vec2(give, -n) }
}

/// A small four-pointed spark off the blade at the end of a wind-up.
fn draw_glint(tell: &Tell, s: Vec2, v: &View) {
    if !tell.glint || tell.aim == Vec2::ZERO {
        return;
    }
    let texel = v.tpx / 16.0;
    let c = s + v.tpx * 0.5 + tell.aim * v.tpx * 0.42 - vec2(0.0, texel * 2.0);
    let white = Color::new(1.0, 1.0, 0.9, 0.95);
    for (dx, dy, len) in [(1.0, 0.0, 3.0), (0.0, 1.0, 3.0), (0.7, 0.7, 1.6), (0.7, -0.7, 1.6)] {
        let d = vec2(dx, dy) * texel * len;
        draw_line(c.x - d.x, c.y - d.y, c.x + d.x, c.y + d.y, texel.max(1.0), white);
    }
}

/// How far through its wind-up a monster is, from 0 to 1.
fn windup_of(a: &Actor) -> (f32, Vec2) {
    if a.windup > 0.0 {
        (1.0 - a.windup / a.kind.stats().windup, a.windup_dir.as_vec2())
    } else if a.chain > 0.0 {
        // Swinging a chain: it draws back from the line it is about to cast along.
        let aim = a.chain_path.first().map_or(Vec2::ZERO, |p| (*p - a.pos).as_vec2());
        (1.0 - a.chain / a.kind.stats().traits.chain.map_or(1.0, |c| c.windup), aim)
    } else if a.lob > 0.0 {
        // Hawking up slag: it rears back from where the glob will land.
        let windup = a.kind.stats().traits.lob.map_or(1.0, |l| l.windup);
        (1.0 - a.lob / windup, (a.lob_at - a.pos).as_vec2().normalize_or_zero())
    } else if a.lay > 0.0 {
        // Straining to lay: it swells and glows until the sac is out.
        (1.0 - a.lay / a.kind.stats().traits.lay.map_or(1.0, |l| l.time), Vec2::ZERO)
    } else if a.cleave > 0.0 {
        // Heaving for a cleave: it draws back from the middle of the arc.
        let aim = a.cleave_arc.iter().fold(Vec2::ZERO, |sum, p| sum + (*p - a.pos).as_vec2());
        (1.0 - a.cleave / a.kind.stats().traits.cleave.map_or(1.0, |c| c.windup), aim.normalize_or_zero())
    } else if a.shock > 0.0 {
        // Charging a shock through the water: nowhere to draw back from, so it only brightens.
        (1.0 - a.shock / a.kind.stats().traits.shock.map_or(1.0, |c| c.windup), Vec2::ZERO)
    } else {
        (0.0, Vec2::ZERO)
    }
}

/// Health bars over wounded monsters (a boss's is the boss bar).
fn draw_health_bars(g: &Game, v: &View) {
    for a in g.actors.iter().skip(1) {
        if !g.map.is_visible(a.pos) || a.kind.stats().boss.is_some() || a.submerged || a.down > 0.0 || a.hp >= a.max_hp
        {
            continue;
        }
        let s = v.at(a.draw + a.bump + tell(a).back);
        let w = v.tpx * 0.75;
        let h = v.zoom.max(2.0);
        let (x, y) = (s.x + (v.tpx - w) * 0.5, s.y - h * 1.5);
        draw_rectangle(x, y, w, h, Color::new(0.1, 0.0, 0.0, 0.8));
        draw_rectangle(x, y, w * a.hp.max(0) as f32 / a.max_hp as f32, h, Color::new(0.9, 0.2, 0.2, 1.0));
    }
}

/// The line a chain is about to lash along, reddening as the cast comes, with
/// the chain itself whirling over the caster's head.
fn draw_chains(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.chain > 0.0 && g.map.is_visible(a.pos)) {
        let t = 1.0 - a.chain / a.kind.stats().traits.chain.map_or(1.0, |c| c.windup);
        let pulse = 0.5 + 0.5 * (g.time * 18.0).sin();
        for p in &a.chain_path {
            let s = v.at(p.as_vec2());
            let inset = v.tpx * 0.08;
            let c = Color::new(0.9, 0.2, 0.15, 0.22 + 0.25 * t + 0.1 * pulse);
            draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
        }
        // A pillar on the line is going to come down: ringed in gold, shedding grit.
        for p in a.chain_path.iter().filter(|&&p| g.pillar(p)) {
            let s = v.at(p.as_vec2());
            let gold = Color::new(1.0, 0.82, 0.3, 0.55 + 0.45 * pulse);
            draw_rectangle_lines(s.x, s.y - v.tpx * 0.4, v.tpx, v.tpx * 1.4, v.zoom * 3.0, gold);
            for n in 0..5 {
                let fall = (g.time * 2.3 + n as f32 * 0.37).fract();
                let at = s + vec2(v.tpx * (0.1 + 0.2 * n as f32), v.tpx * (fall * 1.2 - 0.5));
                draw_rectangle(at.x, at.y, v.zoom * 1.5, v.zoom * 1.5, Color::new(0.75, 0.7, 0.62, 1.0 - fall));
            }
        }
        // Links circling overhead, faster as the cast nears.
        let head = v.at(a.draw + a.bump) + vec2(v.tpx * 0.5, -v.tpx * 0.75);
        let spin = g.time * (8.0 + 10.0 * t);
        for n in 0..6 {
            let angle = spin + n as f32 * std::f32::consts::TAU / 6.0;
            let r = v.tpx * 0.55;
            let at = head + vec2(angle.cos() * r, angle.sin() * r * 0.35);
            draw_rectangle(at.x, at.y, v.zoom * 1.5, v.zoom * 1.5, Color::new(0.62, 0.6, 0.58, 1.0));
        }
    }
}

/// The stone a berserk caster is about to bring down, reddening as it comes, with grit sifting over it.
fn draw_rage(g: &Game, v: &View) {
    for rage in g.actors.iter().filter(|a| a.alive).filter_map(|a| a.rage.as_ref()) {
        let t = 1.0 - rage.timer / RAGE_WARNING;
        let pulse = 0.5 + 0.5 * (g.time * 18.0).sin();
        for (n, p) in rage.marks.iter().enumerate() {
            let s = v.at(p.as_vec2());
            let inset = v.tpx * 0.08;
            let c = Color::new(0.95, 0.25, 0.1, 0.2 + 0.35 * t + 0.1 * pulse);
            draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
            let fall = (g.time * 2.3 + n as f32 * 0.37).fract();
            let at = s + vec2(v.tpx * 0.5, v.tpx * (fall - 0.7));
            draw_rectangle(at.x, at.y, v.zoom * 2.0, v.zoom * 2.0, Color::new(0.75, 0.7, 0.62, 1.0 - fall));
        }
    }
}

/// Sparks wheeling over whatever is lying under a fallen pillar: the time to strike.
fn draw_reeling(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.alive && a.reeling > 0.0 && g.map.is_visible(a.pos)) {
        let head = v.at(a.draw + a.bump) + vec2(v.tpx * 0.5, -v.tpx * 0.55);
        for n in 0..4 {
            let angle = g.time * 5.0 + n as f32 * std::f32::consts::FRAC_PI_2;
            let at = head + vec2(angle.cos() * v.tpx * 0.5, angle.sin() * v.tpx * 0.18);
            let (w, c) = (v.zoom * 3.0, Color::new(1.0, 0.85, 0.35, 1.0));
            draw_rectangle(at.x - w * 0.5, at.y, w, v.zoom, c);
            draw_rectangle(at.x, at.y - w * 0.5 + v.zoom * 0.5, v.zoom, w, c);
        }
    }
}

/// The arc a cleave is about to sweep, reddening as the blow comes, with the
/// chain hauled back in a curve behind the caster.
fn draw_cleaves(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.cleave > 0.0 && g.map.is_visible(a.pos)) {
        let t = 1.0 - a.cleave / a.kind.stats().traits.cleave.map_or(1.0, |c| c.windup);
        let pulse = 0.5 + 0.5 * (g.time * 18.0).sin();
        for p in &a.cleave_arc {
            let s = v.at(p.as_vec2());
            let inset = v.tpx * 0.08;
            let c = Color::new(0.95, 0.3, 0.1, 0.25 + 0.3 * t + 0.1 * pulse);
            draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
        }
        // Links trailing round behind the caster, swinging further back as the heave builds.
        let aim = a.cleave_arc.iter().fold(Vec2::ZERO, |sum, p| sum + (*p - a.pos).as_vec2()).normalize_or_zero();
        let centre = v.at(a.draw + a.bump) + vec2(v.tpx * 0.5, v.tpx * 0.35);
        let back = (-aim.y).atan2(-aim.x);
        let spread = 0.6 + 0.9 * t;
        for n in 0..7 {
            let angle = back + spread * (n as f32 / 3.0 - 1.0);
            let r = v.tpx * (0.95 + 0.04 * n as f32);
            let at = centre + vec2(angle.cos(), angle.sin()) * r;
            draw_rectangle(at.x, at.y, v.zoom * 1.5, v.zoom * 1.5, Color::new(0.62, 0.6, 0.58, 1.0));
        }
    }
}

/// The tiles a glob of slag will splash, brightening as it comes down, with a
/// ring closing on the one it lands on.
fn draw_slag_landings(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.lob > 0.0 && g.map.is_visible(a.lob_at)) {
        let t = 1.0 - a.lob / a.kind.stats().traits.lob.map_or(1.0, |l| l.windup);
        let pulse = 0.5 + 0.5 * (g.time * 16.0).sin();
        for p in g.slag_tiles(a.lob_at) {
            let s = v.at(p.as_vec2());
            let inset = v.tpx * 0.08;
            let heat = if p == a.lob_at { 0.3 } else { 0.14 };
            let c = Color::new(1.0, 0.55 - 0.25 * t, 0.08, heat + 0.3 * t + 0.1 * pulse);
            draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
        }
        let mid = v.at(a.lob_at.as_vec2()) + vec2(v.tpx, v.tpx) * 0.5;
        let radius = v.tpx * (1.1 - 0.65 * t);
        draw_circle_lines(mid.x, mid.y, radius, v.zoom.max(2.0), Color::new(1.0, 0.8, 0.3, 0.5 + 0.4 * t));
    }
}

/// A glob of slag arcing through the air from the slagspitter to where it will land.
fn draw_slag_globs(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.lob > 0.0 && (g.map.is_visible(a.pos) || g.map.is_visible(a.lob_at))) {
        let t = 1.0 - a.lob / a.kind.stats().traits.lob.map_or(1.0, |l| l.windup);
        let from = a.draw + vec2(0.5, 0.35);
        let to = a.lob_at.as_vec2() + vec2(0.5, 0.5);
        let ground = from.lerp(to, t);
        // Higher the further it flies, peaking mid-way.
        let height = (to - from).length().max(2.0) * 0.35 * (t * std::f32::consts::PI).sin();
        let at = v.at(ground - vec2(0.0, height));
        let shadow = v.at(ground);
        let size = v.tpx * 0.16;
        draw_circle(shadow.x, shadow.y + v.tpx * 0.1, size * 0.8, Color::new(0.0, 0.0, 0.0, 0.3));
        draw_circle(at.x, at.y, size * 1.5, Color::new(1.0, 0.45, 0.1, 0.35));
        draw_circle(at.x, at.y, size, Color::new(1.0, 0.6, 0.15, 1.0));
        draw_circle(at.x - size * 0.2, at.y - size * 0.2, size * 0.5, Color::new(1.0, 0.92, 0.5, 1.0));
    }
}

/// The tile a hollow-mother is straining to lay a sac on, filling in as it comes.
fn draw_egg_sites(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.lay > 0.0 && g.map.is_visible(a.lay_at)) {
        let t = 1.0 - a.lay / a.kind.stats().traits.lay.map_or(1.0, |l| l.time);
        let s = v.at(a.lay_at.as_vec2());
        let inset = v.tpx * (0.3 - 0.2 * t);
        let c = Color::new(0.85, 0.8, 0.5, 0.2 + 0.4 * t);
        draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
    }
}

/// Rings spreading on the water where a submerged eel swims: all that shows of it.
fn draw_ripples(g: &Game, at: Vec2, v: &View) {
    let s = v.at(at) + vec2(v.tpx * 0.5, v.tpx * 0.6);
    for k in 0..2 {
        let phase = (g.time * 0.9 + k as f32 * 0.5).fract();
        let r = v.tpx * (0.12 + 0.3 * phase);
        draw_ellipse_lines(s.x, s.y, r, r * 0.4, 0.0, v.zoom * 0.6, Color::new(0.75, 0.9, 1.0, 0.35 * (1.0 - phase)));
    }
}

/// The water an eel is charging to shock, lit tile by tile with crackling arcs,
/// flickering faster and brighter until the shock lets go.
fn draw_shocks(g: &Game, v: &View) {
    for a in g.actors.iter().filter(|a| a.shock > 0.0 && g.map.is_visible(a.pos)) {
        let t = 1.0 - a.shock / a.kind.stats().traits.shock.map_or(1.0, |c| c.windup);
        let pulse = 0.5 + 0.5 * (g.time * (14.0 + 26.0 * t)).sin();
        for p in &a.shock_area {
            let s = v.at(p.as_vec2());
            let inset = v.tpx * 0.04;
            let c = Color::new(0.45 + 0.4 * pulse, 0.85, 1.0, 0.18 + 0.3 * t + 0.15 * pulse);
            draw_rectangle(s.x + inset, s.y + inset, v.tpx - inset * 2.0, v.tpx - inset * 2.0, c);
            // A short jagged arc in the tile, which jumps about every few frames.
            let h = hash(*p, (g.time * 12.0) as u32);
            if !h.is_multiple_of(3) {
                continue;
            }
            let from = s + vec2(nudge(h, 4), nudge(h, 6)) * v.tpx * 0.4 + vec2(v.tpx * 0.5, v.tpx * 0.5);
            let mid = from + vec2(nudge(h, 8), nudge(h, 10)) * v.tpx * 0.5;
            let to = mid + vec2(nudge(h, 12), nudge(h, 14)) * v.tpx * 0.5;
            let arc = Color::new(0.85, 1.0, 1.0, 0.5 + 0.4 * t);
            draw_line(from.x, from.y, mid.x, mid.y, v.zoom * 0.7, arc);
            draw_line(mid.x, mid.y, to.x, to.y, v.zoom * 0.7, arc);
        }
    }
}

/// A warm halo around the lantern hanging from the lamplighter's hook.
fn draw_lantern_glow(g: &Game, s: Vec2, flip: bool, v: &View) {
    let lamp = lamp_level(g);
    if lamp <= 0.0 {
        return;
    }
    // The lantern's glass is around (14.5, 6) in the 16x16 sprite.
    let x = if flip { 1.5 } else { 14.5 };
    let texel = v.tpx / 16.0;
    let (cx, cy) = (s.x + x * texel, s.y + 6.0 * texel);
    let flicker =
        (1.0 + ((g.time * 9.1).sin() * 0.08 + (g.time * 15.3).sin() * 0.05) * (1.0 + trouble(g) * 3.0)) * lamp;
    let [r, gr, b] = cooled([1.0, 0.8, 0.4], trouble(g));
    for (radius, alpha) in [(6.0, 0.1), (3.5, 0.16)] {
        draw_circle(cx, cy, radius * texel * flicker, Color::new(r, gr, b, alpha * lamp));
    }
}

/// The lamplighter lighting a brazier: the lamp held to its coals, which warm
/// and swell with light as the kneel goes on, with a bar showing how long the
/// lamplighter is tied up, and how little a blow would take to break it.
fn draw_kneeling(g: &Game, s: Vec2, brazier: IVec2, t: f32, v: &View) {
    let c = v.at(brazier.as_vec2()) + vec2(v.tpx * 0.5, v.tpx * 0.55);
    let swell = 0.5 + t;
    for (radius, alpha) in [(0.9, 0.06), (0.55, 0.1), (0.3, 0.16)] {
        draw_circle(c.x, c.y, v.tpx * radius * swell, Color::new(1.0, 0.6, 0.2, alpha * (0.4 + t)));
    }
    // A few sparks lifting off the coals as they catch.
    for k in 0..4 {
        let rise = (g.time * 1.6 + k as f32 * 0.37).fract();
        let x = c.x + ((g.time * 3.0 + k as f32 * 2.1).sin() * 0.25) * v.tpx;
        draw_rectangle(x, c.y - rise * v.tpx * 0.7, v.zoom, v.zoom, Color::new(1.0, 0.8, 0.4, (1.0 - rise) * t));
    }
    let w = v.tpx * 0.75;
    let h = v.zoom.max(2.0);
    let (x, y) = (s.x + (v.tpx - w) * 0.5, s.y - h * 1.5);
    draw_rectangle(x, y, w, h, Color::new(0.1, 0.04, 0.0, 0.8));
    draw_rectangle(x, y, w * t, h, Color::new(1.0, 0.6, 0.2, 1.0));
}

/// The potion being drunk: raised to the hood, tipped back as it goes down,
/// then lowered empty, with a bar showing how long the player is tied up.
fn draw_drinking(tiles: &Tileset, s: Vec2, flip: bool, t: f32, tint: Color, v: &View) {
    let texel = v.tpx / 16.0;
    // Raise over the first fifth, tip back through the middle, lower at the end.
    let lift = (t / 0.2).min(1.0).min((1.0 - t) / 0.12);
    let tip = ((t - 0.15) / 0.65).clamp(0.0, 1.0);
    let tip = (tip * tip * (3.0 - 2.0 * tip)).min(lift);
    // Held in front of the hood: from the chest up to where a mouth would be,
    // with a little swallow bob as it tips.
    let gulp = (t * 22.0).sin().max(0.0) * tip * (1.0 - tip) * 2.0;
    let (cx, cy) = (11.5 - lift * 1.5, 12.0 - lift * 5.5 + gulp);
    let cx = if flip { 16.0 - cx } else { cx };
    let size = v.tpx * 0.5;
    let center = vec2(s.x + cx * texel, s.y + cy * texel);
    // The neck tips in toward the face: up to well past level.
    let angle = if flip { tip * 1.7 } else { -tip * 1.7 };
    let corner = (center - size * 0.5).round();
    tiles.draw_turned(ts::POTION, corner.x, corner.y, v.zoom * 0.5, tint, flip, angle);
    let w = v.tpx * 0.75;
    let h = v.zoom.max(2.0);
    let (x, y) = (s.x + (v.tpx - w) * 0.5, s.y - h * 1.5);
    draw_rectangle(x, y, w, h, Color::new(0.1, 0.0, 0.0, 0.8));
    draw_rectangle(x, y, w * t, h, Color::new(0.84, 0.22, 0.22, 1.0));
}

/// Golden rings that swell outward from the player just after a level-up.
fn draw_level_up_halo(g: &Game, v: &View) {
    let glow = g.level_up_glow();
    if glow <= 0.0 {
        return;
    }
    let c = v.at(g.player().draw + 0.5);
    let grow = 1.0 - glow;
    draw_circle(c.x, c.y, v.tpx * (0.6 + grow * 0.6), Color::new(1.0, 0.85, 0.4, glow * 0.18));
    // Two rings, the second trailing the first.
    for (delay, width) in [(0.0, 3.0), (0.3, 2.0)] {
        let t = ((grow - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        let color = Color::new(1.0, 0.85, 0.4, glow.min(1.0 - t));
        draw_circle_lines(c.x, c.y, v.tpx * (0.5 + t * 1.8), width, color);
    }
}

/// The lamp flare's burst: a white-gold flash and a ring racing out to the tiles it reaches.
fn draw_flare_burst(g: &Game, v: &View) {
    let left = g.flare_glow / FLARE_GLOW;
    if left <= 0.0 {
        return;
    }
    let c = v.at(g.player().draw + 0.5);
    let grow = 1.0 - left;
    // The oil in the lamp colours it.
    let (flash, ring) = match g.oil {
        Some(id) => (id.oil().colour, id.oil().colour),
        None => (Color::new(1.0, 0.95, 0.7, 1.0), Color::new(1.0, 0.92, 0.6, 1.0)),
    };
    draw_circle(c.x, c.y, v.tpx * (0.8 + grow * 1.6), Color { a: left * 0.3, ..flash });
    draw_circle_lines(c.x, c.y, v.tpx * (0.5 + grow.sqrt() * 2.2), 4.0 * left + 1.0, Color { a: left, ..ring });
}

/// Blends from `a` to `b` as `t` goes from 0 to 1.
fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

fn draw_particles(g: &Game, v: &View) {
    for p in &g.particles {
        let s = v.at(p.pos);
        let size = p.size * v.zoom;
        let mut c = p.color;
        c.a = (p.life / 0.3).min(1.0);
        match p.bit {
            Bit::Dot => draw_rectangle(s.x, s.y, size, size, c),
            Bit::Shard => {
                let d = p.vel.normalize_or_zero() * size;
                draw_line(s.x, s.y, s.x + d.x, s.y + d.y, v.zoom, c);
            }
            Bit::Blob => draw_circle(s.x, s.y, size * 0.5, c),
            Bit::Puff => {
                // Swells as it thins.
                let left = (p.life / p.span).clamp(0.0, 1.0);
                c.a *= 0.6 * left.sqrt();
                draw_circle(s.x, s.y, size * 0.5 * (2.0 - left), c);
            }
        }
    }
}

/// Marks on the floor where things died, lit like the floor they lie on.
fn draw_remains(g: &Game, v: &View, pal: &Palette) {
    let texel = v.tpx / 16.0;
    let (w, h) = (screen_width(), screen_height());
    for r in &g.remains {
        if !g.map.in_bounds(r.pos) || !g.map.explored[g.map.idx(r.pos)] {
            continue;
        }
        let s = v.at(r.pos.as_vec2());
        if s.x < -v.tpx || s.y < -v.tpx || s.x > w || s.y > h {
            continue;
        }
        let lit = tile_tint(g, r.pos, pal, v);
        let Some(stain) = r.kind.stats().stain else { continue };
        remains_marks(stain, hash(r.pos, 0xDEAD), |x, y, mw, mh, c| {
            let c = Color::new(c.r * lit.r, c.g * lit.g, c.b * lit.b, c.a);
            draw_rectangle(s.x + x * texel, s.y + y * texel, mw * texel, mh * texel, c);
        });
    }
}

/// The marks a kill leaves, as rectangles `(x, y, w, h, colour)` in sheet pixels
/// within the 16x16 tile, scattered by `h` so no two look alike.
fn remains_marks(stain: Stain, h: u32, mut mark: impl FnMut(f32, f32, f32, f32, Color)) {
    let rgba = |r: u8, g: u8, b: u8, a: f32| Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a);
    let roll = |i: u32, n: u32| -> f32 {
        let mut x = h ^ i.wrapping_mul(0x9E37_79B1);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        (x % n) as f32
    };
    // A scatter of bone, `n` bits across the middle of the tile.
    let bones = |n: u32, salt: u32, mark: &mut dyn FnMut(f32, f32, f32, f32, Color)| {
        for i in 0..n {
            let (x, y) = (3.0 + roll(salt + i * 3, 8), 4.0 + roll(salt + i * 3 + 1, 8));
            let (bw, bh) = if roll(salt + i * 3 + 2, 2) == 0.0 { (3.0, 1.0) } else { (1.0, 3.0) };
            mark(x, y + 1.0, bw, bh, rgba(120, 112, 96, 0.6));
            mark(x, y, bw, bh, rgba(226, 218, 192, 1.0));
        }
    };
    match stain {
        Stain::Bones => {
            bones(6, 0, &mut mark);
            // The skull.
            let (x, y) = (6.0 + roll(40, 3), 7.0 + roll(41, 3));
            mark(x, y, 3.0, 2.0, rgba(232, 226, 204, 1.0));
            mark(x, y + 2.0, 2.0, 1.0, rgba(190, 182, 160, 1.0));
            mark(x + 1.0, y + 1.0, 1.0, 1.0, rgba(40, 36, 34, 1.0));
        }
        Stain::Boneyard => {
            mark(3.0, 6.0, 10.0, 5.0, rgba(40, 34, 32, 0.65));
            bones(10, 0, &mut mark);
        }
        Stain::Puddle => {
            let green = rgba(76, 168, 78, 0.65);
            for (x, y, w, h) in [(5.0, 7.0, 6.0, 1.0), (4.0, 8.0, 8.0, 3.0), (5.0, 11.0, 6.0, 1.0)] {
                mark(x, y, w, h, green);
            }
            mark(6.0 + roll(0, 3), 8.0, 2.0, 1.0, rgba(150, 224, 130, 0.8));
            for i in 1..3 {
                mark(2.0 + roll(i, 12), 4.0 + roll(i + 9, 8), 1.0, 1.0, green);
            }
        }
        Stain::Fur => {
            mark(5.0 + roll(0, 3), 8.0 + roll(1, 2), 4.0, 2.0, rgba(112, 24, 30, 0.8));
            for i in 0..3 {
                mark(4.0 + roll(2 + i, 8), 6.0 + roll(5 + i, 5), 1.0 + roll(8 + i, 2), 1.0, rgba(132, 108, 84, 1.0));
            }
            mark(9.0, 10.0, 3.0, 1.0, rgba(176, 134, 134, 1.0));
        }
        Stain::Splat => {
            let blood = rgba(72, 16, 22, 0.85);
            for (x, y, w, h) in [(5.0, 8.0, 5.0, 2.0), (7.0, 7.0, 3.0, 1.0), (6.0, 10.0, 4.0, 1.0)] {
                mark(x, y, w, h, blood);
            }
            mark(9.0 + roll(0, 2), 9.0, 2.0, 2.0, rgba(90, 72, 50, 1.0));
            mark(4.0, 10.0, 2.0, 1.0, rgba(70, 112, 60, 1.0));
        }
        Stain::Feathers => {
            for i in 0..4 {
                let (x, y) = (3.0 + roll(i, 7), 4.0 + roll(i + 4, 6));
                for k in 0..3 {
                    let tip = k == 2;
                    mark(
                        x + k as f32,
                        y + k as f32,
                        1.0,
                        1.0,
                        if tip { rgba(98, 78, 122, 1.0) } else { rgba(60, 44, 82, 1.0) },
                    );
                }
            }
            mark(7.0, 9.0, 2.0, 1.0, rgba(120, 28, 36, 0.8));
        }
        Stain::Rubble => {
            mark(4.0, 8.0, 8.0, 3.0, rgba(96, 90, 80, 0.45));
            for i in 0..4 {
                let (x, y) = (3.0 + roll(i, 9), 5.0 + roll(i + 4, 7));
                let w = 2.0 + roll(i + 8, 2);
                mark(x, y, w, 2.0, rgba(118, 110, 96, 1.0));
                mark(x, y, w, 1.0, rgba(172, 164, 148, 1.0));
            }
        }
    }
}

/// The dark that falls as the lamp goes out, over the world but under the words.
fn draw_blackout(g: &Game) {
    let out = g.gutter();
    if out > 0.0 {
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, out.powf(1.6)));
    }
}

/// Damage numbers and other words floating up from the action.
fn draw_floating_text(g: &Game, v: &View) {
    let size = (v.zoom * 5.0).max(ui::px(18.0));
    for t in &g.texts {
        let s = v.at(t.pos);
        let dim = measure_text(&t.text, None, size as u16, 1.0);
        let mut c = t.color;
        c.a = 1.0 - (t.age / TEXT_LIFE).powi(2);
        // Each line up from the first sits a line's height higher.
        shadow_text(&t.text, s.x - dim.width * 0.5, s.y - t.lane as f32 * size * 1.1, size, c);
    }
}

/// Text for the interface: heavy and outlined so it reads on a small screen (see `ui`).
pub fn shadow_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    ui::text(text, x, y, size, color);
}

fn bar(x: f32, y: f32, w: f32, h: f32, frac: f32, fill: Color) {
    draw_rectangle(x, y, w, h, Color::new(0.08, 0.06, 0.1, 1.0));
    draw_rectangle(x, y, w * frac.clamp(0.0, 1.0), h, fill);
    draw_rectangle_lines(x, y, w, h, 1.0, Color::new(1.0, 1.0, 1.0, 0.25));
}

/// Width the message log wraps at and the most rows it shows: it keeps inside the
/// bottom-left panel that level signs stay out of (`game::SIGN_KEEP_OUT`).
const LOG_WIDTH: f32 = 424.0;
const LOG_ROWS: usize = 6;

/// How big the top-left corner (stats and curios) is drawn against the rest of the HUD: a little
/// smaller, so it stays readable without crowding the view.
const CORNER: f32 = 0.885;

fn draw_hud(g: &Game, tiles: &Tileset, titled: bool) {
    let u = ui::scale() * CORNER;
    let p = g.player();
    // While the relic is carried, the panel grows a line to say so.
    let carrying = g.carrying_relic();
    // Likewise a bounty under way, from Captain Hask.
    let bounty = g.bounty.filter(|b| b.stage != Stage::Offered);
    // And what there is to be done on this floor, or with the clapper.
    let duty = g.duty_standing();
    let clapper = g.clapper_line();
    let (row_h, text) = (27.0 * u, 24.0 * u);
    let panel_w = 308.0 * u;
    let line_h = |shown: bool, h: f32| if shown { h * u } else { 0.0 };
    let (relic_h, duty_h, bounty_h) =
        (line_h(carrying, 34.0), line_h(duty.is_some() || clapper.is_some(), 30.0), line_h(bounty.is_some(), 30.0));
    let panel_h = (66.0 + 3.0 * 27.0) * u + relic_h + duty_h + bounty_h;
    draw_rectangle(12.0, 12.0, panel_w, panel_h, Color::new(0.0, 0.0, 0.0, 0.68));
    // The panel glows gold for a moment after a level-up.
    let glow = g.level_up_glow();
    if glow > 0.0 {
        draw_rectangle(12.0, 12.0, panel_w, panel_h, Color::new(1.0, 0.8, 0.3, glow * 0.12));
        draw_rectangle_lines(12.0, 12.0, panel_w, panel_h, 2.0, Color::new(1.0, 0.85, 0.4, glow));
    }
    let stats_y = 24.0 + 62.0 * u + 18.0 * u;
    if carrying {
        let y = stats_y + 3.0 * row_h;
        let pulse = 0.5 + 0.5 * (g.time * 2.5).sin();
        draw_circle(24.0 + 15.0 * u, y - 7.0 * u, 16.0 * u, Color::new(1.0, 0.8, 0.35, 0.14 + 0.1 * pulse));
        tiles.draw(QUEST.relic.sprite, 24.0, y - 22.0 * u, 30.0 * u / TILE, WHITE, false);
        shadow_text(QUEST.relic.carried, 24.0 + 36.0 * u, y, text, GOLD);
    }

    if let Some(duty) = duty {
        let y = stats_y + 3.0 * row_h + relic_h;
        let pulse = 0.6 + 0.4 * (g.time * 5.0).sin();
        let color = match (duty.done, duty.pressing) {
            (true, _) => Color::new(0.62, 0.74, 0.5, 1.0),
            (_, true) => mix(GOLD, WHITE, pulse),
            _ => GOLD,
        };
        shadow_text(&duty.line, 24.0, y, 20.0 * u, color);
    }

    if let Some(line) = clapper {
        shadow_text(&line, 24.0, stats_y + 3.0 * row_h + relic_h, 20.0 * u, GOLD);
    }

    if let Some(b) = bounty {
        let y = stats_y + 3.0 * row_h + relic_h + duty_h;
        let (line, color) = match b.stage {
            Stage::Done => ("Bounty done: see Hask".to_string(), GOLD),
            _ => (format!("Bounty: {}", b.task.brief()), SKYBLUE),
        };
        shadow_text(&line, 24.0, y, 20.0 * u, color);
    }

    // Below the stat panel.
    draw_curios(g, tiles, 12.0 + panel_h + 6.0);

    let hp_frac = p.hp.max(0) as f32 / p.max_hp as f32;
    let bar_w = panel_w - 24.0;
    let (hp_h, xp_h) = (26.0 * u, 8.0 * u);
    bar(24.0, 24.0, bar_w, hp_h, hp_frac, Color::from_rgba(200, 50, 60, 255));
    shadow_text(&format!("HP {}/{}", p.hp.max(0), p.max_hp), 32.0, 24.0 + hp_h * 0.5 + 8.0 * u, 22.0 * u, WHITE);

    // The XP bar shows full while the glow lasts, then drains to the new level's progress.
    let xp = (g.xp as f32 / g.xp_next() as f32).max(glow);
    bar(24.0, 24.0 + hp_h + 6.0 * u, bar_w, xp_h, xp, Color::from_rgba(230, 190, 70, 255));

    let place = if g.in_belfry() {
        "Hollowmere  Belfry".to_string()
    } else if g.depth == 0 {
        "Hollowmere".to_string()
    } else {
        format!("Depth {}  {}", g.depth, g.map.theme.name())
    };
    let bonus = g.gear_bonus(Slot::Weapon);
    // Potions and the lamp are on the action bar below, with their icons.
    let lines = [
        place,
        format!("Lv {}   Gold {}", g.level, g.gold),
        format!("Atk {}-{}   Def {}", p.atk.0 + bonus, p.atk.1 + bonus, g.gear_bonus(Slot::Armor)),
    ];
    for (k, line) in lines.iter().enumerate() {
        // The line with the level flashes from gold back to grey.
        let color =
            if k == 1 { mix(Color::new(0.88, 0.88, 0.88, 1.0), GOLD, glow) } else { Color::new(0.88, 0.88, 0.88, 1.0) };
        shadow_text(line, 24.0, stats_y + k as f32 * row_h, text, color);
    }

    let u = ui::scale();
    abilities::draw_action_bar(g);

    // The potion and flare keys are on the action bar, so the hint keeps to the rest.
    let help = if g.depth == 0 {
        gamepad::hint(
            "WASD: move   Walk into people: talk   Esc: menu & help",
            "Stick: move   Walk into people: talk   Start: menu & help",
        )
    } else {
        gamepad::hint(
            "WASD: move & attack   Space: stairs / climb   Esc: menu & help",
            "Stick: move & attack   A: stairs / climb   Start: menu & help",
        )
    };
    let help_size = 17.0 * u;
    let help_x = screen_width() - ui::width(help, help_size) - 12.0;

    // Message log, newest at the bottom, fading out with age. Long messages wrap, so the
    // log keeps to its corner, clear of level signs, the action bar and the controls hint.
    let h = screen_height();
    let (log_size, log_row) = (23.0 * u, 26.0 * u);
    let log_w = LOG_WIDTH.min(abilities::left_edge(g) - 32.0).max(180.0);
    // In a narrow window the hint reaches under the log, which then sits a row higher.
    let foot = if !titled && help_x < 16.0 + log_w { 20.0 + log_row } else { 20.0 };
    let mut row = 0;
    'log: for (k, m) in g.messages.iter().rev().enumerate() {
        let fade = 1.0 - ((m.age - 6.0) / 2.0).clamp(0.0, 1.0);
        if fade <= 0.0 {
            continue;
        }
        let mut c = m.color;
        c.a = fade * (1.0 - k as f32 * 0.12);
        for line in menu::wrap(&m.text, log_w, log_size).iter().rev() {
            if row == LOG_ROWS {
                break 'log;
            }
            shadow_text(line, 16.0, h - foot - row as f32 * log_row, log_size, c);
            row += 1;
        }
    }

    if !titled {
        shadow_text(help, help_x, h - 12.0, help_size, Color::new(1.0, 1.0, 1.0, 0.62));
    }
}

/// The curios carried, one to a line under the stat panel starting at `top`, each in its own frame.
fn draw_curios(g: &Game, tiles: &Tileset, top: f32) {
    if g.curios.is_empty() {
        return;
    }
    let u = ui::scale() * CORNER;
    let (row, icon) = (38.0 * u, 32.0 * u);
    let width = 308.0 * u;
    draw_rectangle(12.0, top, width, g.curios.len() as f32 * row + 6.0, Color::new(0.0, 0.0, 0.0, 0.68));
    for (k, id) in g.curios.iter().enumerate() {
        let (c, y) = (id.curio(), top + 4.0 + k as f32 * row);
        // The fleece shows as spent once it has spared the lamplighter on this level.
        let spent = *id == CurioId::PellsFleece && !g.fleece_ready();
        let tint = if spent { Color::new(1.0, 1.0, 1.0, 0.4) } else { WHITE };
        draw_rectangle(18.0, y, icon, icon, Color::new(0.1, 0.06, 0.16, 0.9));
        draw_rectangle_lines(
            18.0,
            y,
            icon,
            icon,
            2.0,
            if spent { Color::new(0.5, 0.4, 0.6, 0.5) } else { Color::new(0.75, 0.5, 1.0, 0.85) },
        );
        tiles.draw(c.sprite, 18.0 + 3.0 * u, y + 3.0 * u, (icon - 6.0 * u) / TILE, tint, false);
        let label = if spent { format!("{} (spent)", c.name) } else { c.name.to_string() };
        shadow_text(
            &label,
            18.0 + icon + 10.0 * u,
            y + icon * 0.5 + 7.0 * u,
            22.0 * u,
            match () {
                _ if spent => GRAY,
                _ if id.cursed() => menu::CURSE_TEXT,
                _ => PURPLE,
            },
        );
    }
}

/// The choice offered by a curio underfoot (see `Game::offer`): what it does and what it
/// costs, then how to take it, or with a full pouch which carried curio to leave behind
/// for it. Walking away declines.
fn draw_curio_offer(g: &Game, tiles: &Tileset) {
    let Some(id) = g.offer else { return };
    let (new, w) = (id.curio(), ui::px(480.0).min(screen_width() - 24.0));
    let px = ui::px;
    let name_color = |id: CurioId| if id.cursed() { menu::CURSE_TEXT } else { PURPLE };
    let mut lines: Vec<(String, Color)> = Vec::new();
    let mut say =
        |text: &str, color| lines.extend(menu::wrap(text, w - px(72.0), px(20.0)).into_iter().map(|l| (l, color)));
    say(new.blurb, LIGHTGRAY);
    if let Some(cost) = new.curse {
        say(cost, menu::CURSE_TEXT);
        say(lore::CURSED, LIGHTGRAY);
    }
    let room = g.pouch_has_room();
    let prompt = if room {
        gamepad::hint("Press Space to take it, or step away.", "Press A to take it, or step away.")
    } else if g.curios.iter().all(|c| c.cursed()) {
        "Pouch full, and nothing in it will be left behind."
    } else {
        "Pouch full: press a number to swap, or step away."
    };
    let rows = if room { &[][..] } else { &g.curios[..] };
    let text_h = px(40.0 + lines.len() as f32 * 22.0);
    let h = text_h + px(34.0 + rows.len() as f32 * 36.0);
    let (x, y) = (screen_width() - w - 12.0, screen_height() - h - abilities::bar_height() - px(30.0) - 24.0);
    draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.92));
    draw_rectangle_lines(x, y, w, h, 2.0, Color { a: 0.8, ..name_color(id) });
    tiles.draw(new.sprite, x + px(12.0), y + px(8.0), px(32.0) / TILE, WHITE, false);
    shadow_text(new.name, x + px(56.0), y + px(28.0), px(26.0), name_color(id));
    for (n, (line, color)) in lines.iter().enumerate() {
        shadow_text(line, x + px(56.0), y + px(54.0 + n as f32 * 22.0), px(20.0), *color);
    }
    shadow_text(prompt, x + px(12.0), y + text_h + px(18.0), px(18.0), WHITE);
    for (k, id) in rows.iter().enumerate() {
        let c = id.curio();
        let row = y + text_h + px(32.0 + k as f32 * 36.0);
        let (key, tint) = if id.cursed() {
            ("Cursed:".to_string(), Color::new(1.0, 1.0, 1.0, 0.5))
        } else {
            (format!("[{}]", k + 1), WHITE)
        };
        tiles.draw(c.sprite, x + px(12.0), row - px(4.0), px(28.0) / TILE, tint, false);
        shadow_text(&format!("{key} {}", c.name), x + px(50.0), row + px(18.0), px(22.0), name_color(*id));
    }
}

/// How long a story banner stays up, in seconds, including its fades.
const BANNER_SECS: f32 = 4.5;

/// A story banner across the upper screen: a band of dark with gold rules,
/// a sprite above the title if it has one, fading in quickly and out slowly.
fn draw_banner(g: &Game, tiles: &Tileset) {
    let Some(b) = &g.banner else { return };
    let t = g.time - b.at;
    let fade = (t / 0.35).min((BANNER_SECS - t) / 1.2).clamp(0.0, 1.0);
    if fade <= 0.0 || b.lines.is_empty() {
        return;
    }
    let (w, h) = (screen_width(), screen_height());
    let (title_size, body_size, gap) = (52.0, 24.0, 6.0);
    let icon = if b.icon.is_some() { 80.0 + 8.0 } else { 0.0 };
    let block = icon + title_size + (b.lines.len() - 1) as f32 * (body_size + gap);
    let top = h * 0.11;
    let pad = 22.0;
    // The band keeps to the middle half, clear of the stats panel and minimap,
    // and softens at its ends.
    let half = w * 0.25;
    for k in 0..4 {
        let inset = k as f32 * w * 0.02;
        let shade = Color::new(0.03, 0.02, 0.02, 0.16 * fade);
        draw_rectangle(w * 0.5 - half + inset, top - pad, (half - inset) * 2.0, block + pad * 2.0, shade);
    }
    let gold = Color::new(0.93, 0.76, 0.45, fade);
    // The rules draw out from the middle as it fades in.
    let rule = half * (t / 0.5).min(1.0);
    for y in [top - pad, top + block + pad] {
        draw_line(w * 0.5 - rule, y, w * 0.5 + rule, y, 2.0, gold);
    }
    let mut y = top;
    if let Some(sprite) = b.icon {
        let pulse = 0.5 + 0.5 * (g.time * 3.0).sin();
        draw_circle(w * 0.5, y + 40.0, 44.0 + 4.0 * pulse, Color::new(1.0, 0.8, 0.35, 0.14 * fade));
        draw_circle(w * 0.5, y + 40.0, 28.0, Color::new(1.0, 0.85, 0.45, 0.14 * fade));
        let scale = 80.0 / TILE;
        tiles.draw(sprite, (w * 0.5 - 40.0).round(), y.round(), scale, Color::new(1.0, 1.0, 1.0, fade), false);
        y += icon;
    }
    for (i, line) in b.lines.iter().enumerate() {
        let (size, color) = if i == 0 { (title_size, gold) } else { (body_size, Color::new(0.85, 0.82, 0.78, fade)) };
        let dim = measure_text(line, None, size as u16, 1.0);
        y += if i == 0 { size * 0.8 } else { body_size + gap };
        shadow_text(line, ((w - dim.width) * 0.5).round(), y.round(), size, color);
    }
}

/// How long a hint or feat stays up, in seconds, including its fades.
const TOAST_SECS: f32 = 6.0;

/// A hint or a feat just earned, on a dark pill at the top of the screen between
/// the stats panel and the minimap.
fn draw_toast(g: &Game) {
    let Some(toast) = &g.toast else { return };
    let t = g.time - toast.at;
    let fade = (t / 0.3).min((TOAST_SECS - t) / 1.0).clamp(0.0, 1.0);
    if fade <= 0.0 {
        return;
    }
    let w = screen_width();
    let size = ui::px(21.0);
    let max_w = (w - 2.0 * 330.0).clamp(280.0, 640.0);
    let lines = crate::menu::wrap(&toast.text, max_w, size);
    let title_h = if toast.title.is_some() { ui::px(24.0) } else { 0.0 };
    let (pad, line_h) = (12.0, size * 1.3);
    let width = lines.iter().map(|l| ui::width(l, size)).fold(0.0, f32::max);
    let width = width.max(toast.title.map_or(0.0, |t| ui::width(t, ui::px(17.0))));
    let height = title_h + lines.len() as f32 * line_h + pad * 2.0 - 4.0;
    // Under the boss bar and its advice, while they show.
    let boss = g.actors.iter().any(|a| a.alive && a.alert && a.kind.stats().boss.is_some());
    let top = if boss { 30.0 + ui::px(14.0) + ui::px(16.0) + ui::px(16.0) } else { 14.0 };
    let (x, y) = (((w - width) * 0.5 - pad).round(), top);
    draw_rectangle(x, y, width + pad * 2.0, height, Color::new(0.04, 0.03, 0.06, 0.82 * fade));
    let gold = Color::new(0.93, 0.76, 0.45, fade);
    draw_rectangle_lines(x, y, width + pad * 2.0, height, 1.0, Color::new(0.93, 0.76, 0.45, 0.4 * fade));
    let mut base = y + pad;
    if let Some(title) = toast.title {
        let tsize = ui::px(17.0);
        let tw = ui::width(title, tsize);
        base += ui::px(15.0);
        shadow_text(title, ((w - tw) * 0.5).round(), base.round(), tsize, gold);
        base += 8.0;
    }
    let color =
        if toast.title.is_some() { Color::new(1.0, 0.95, 0.85, fade) } else { Color::new(0.85, 0.9, 0.95, fade) };
    for line in &lines {
        let tw = ui::width(line, size);
        base += line_h;
        shadow_text(line, ((w - tw) * 0.5).round(), (base - 6.0).round(), size, color);
    }
}

/// A health bar across the top of the screen once a boss is roused.
fn draw_boss_bar(g: &Game) {
    let Some((w, title)) =
        g.actors.iter().find_map(|a| a.kind.stats().boss.filter(|_| a.alive && a.alert).map(|t| (a, t)))
    else {
        return;
    };
    let width = 420.0_f32.min(screen_width() * 0.4);
    let x = (screen_width() - width) * 0.5;
    // Its mail greys the bar; once the pillars are done with, or while it reels, it bleeds red.
    let i = g.actors.iter().position(|a| std::ptr::eq(a, w)).unwrap_or(0);
    let mailed = g.mail(i).is_some();
    let fill = if mailed { Color::from_rgba(170, 160, 190, 255) } else { Color::from_rgba(200, 70, 60, 255) };
    bar(x, 30.0, width, ui::px(14.0), w.hp.max(0) as f32 / w.max_hp as f32, fill);
    let raging = w.rage.is_some();
    if mailed || raging {
        let small = ui::px(16.0);
        let line = if raging { lore::BERSERK_ADVICE } else { lore::PILLARS_ADVICE };
        let y = 30.0 + ui::px(14.0) + small + ui::px(4.0);
        shadow_text(line, (screen_width() - ui::width(line, small)) * 0.5, y, small, LIGHTGRAY);
    }
    let size = ui::px(24.0);
    shadow_text(title, (screen_width() - ui::width(title, size)) * 0.5, 24.0, size, Color::new(0.93, 0.76, 0.45, 1.0));
}

fn draw_minimap(g: &Game) {
    let map = &g.map;
    let cell = 3.0;
    let (w, h) = (map.w as f32 * cell, map.h as f32 * cell);
    let (ox, oy) = (screen_width() - w - 12.0, 12.0);
    draw_rectangle(ox - 4.0, oy - 4.0, w + 8.0, h + 8.0, Color::new(0.0, 0.0, 0.0, 0.6));
    for i in 0..map.tiles.len() {
        if !map.explored[i] {
            continue;
        }
        let mut c = match map.tiles[i] {
            Tile::Wall => Color::from_rgba(110, 100, 120, 255),
            Tile::Floor => Color::from_rgba(55, 50, 62, 255),
            Tile::Grass => Color::from_rgba(45, 75, 40, 255),
            Tile::Water | Tile::WellFull => Color::from_rgba(40, 70, 130, 255),
            Tile::Stairs
            | Tile::Stairwell
            | Tile::StairsUp
            | Tile::Rope
            | Tile::BellRope
            | Tile::Bell
            | Tile::Well
            | Tile::TowerLadder
            | Tile::Hatch => Color::from_rgba(250, 210, 80, 255),
            Tile::Tree => Color::from_rgba(28, 52, 30, 255),
            Tile::Wood | Tile::Door | Tile::OpenDoor => Color::from_rgba(96, 70, 48, 255),
        };
        if map.decor[i] == Decor::BrazierLit {
            c = Color::from_rgba(255, 150, 40, 255);
        }
        if map.charge.as_ref().is_some_and(|duty| duty.found && !duty.done && duty.niche == Some(map.pos(i))) {
            c = Color::from_rgba(250, 210, 80, 255);
        }
        if g.items.iter().any(|it| it.kind == ItemKind::Key && it.pos == map.pos(i)) {
            c = Color::from_rgba(250, 210, 80, 255);
        }
        let wheel = |s: &crate::game::Sluice| !s.turned && s.wheel == map.pos(i);
        if map.charge.as_ref().is_some_and(|duty| duty.sluices.iter().any(wheel)) {
            c = Color::from_rgba(250, 210, 80, 255);
        }
        if map.shaft == Some(map.pos(i)) {
            c = Color::from_rgba(250, 210, 80, 255);
        }
        if !map.visible[i] {
            c = Color::new(c.r * 0.6, c.g * 0.6, c.b * 0.6, 1.0);
        }
        let p = map.pos(i);
        draw_rectangle(ox + p.x as f32 * cell, oy + p.y as f32 * cell, cell, cell, c);
    }
    // Cold braziers that have been seen are marked, larger than a tile, to be come back to.
    for &b in map.braziers.iter().filter(|&&b| map.explored[map.idx(b)] && map.decor(b) == Decor::BrazierCold) {
        let (x, y) = (ox + b.x as f32 * cell, oy + b.y as f32 * cell);
        draw_rectangle(x - 2.0, y - 2.0, cell + 4.0, cell + 4.0, BLACK);
        draw_rectangle(x - 1.0, y - 1.0, cell + 2.0, cell + 2.0, Color::from_rgba(226, 120, 58, 255));
    }
    for n in &g.npcs {
        let (x, y) = (ox + n.pos.x as f32 * cell, oy + n.pos.y as f32 * cell);
        draw_rectangle(x - 1.0, y - 1.0, cell + 2.0, cell + 2.0, Color::from_rgba(120, 220, 230, 255));
    }
    for (i, a) in g.actors.iter().enumerate() {
        if i == 0 || (map.is_visible(a.pos) && !a.submerged && a.down <= 0.0) {
            let c = if i == 0 { WHITE } else { RED };
            let x = ox + a.pos.x as f32 * cell;
            let y = oy + a.pos.y as f32 * cell;
            draw_rectangle(x - 1.0, y - 1.0, cell + 2.0, cell + 2.0, c);
        }
    }
}

/// How long the bell's ending card stays up, in seconds, including its fades.
const ENDING_SECS: f32 = 12.0;

/// The ending card after the bell rings: it fades in, holds, and fades out, and
/// the run carries on beneath it.
fn draw_ending(g: &Game, t: f32) {
    let fade = (t / 1.5).min((ENDING_SECS - t) / 2.0).clamp(0.0, 1.0);
    if fade <= 0.0 {
        return;
    }
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.04, 0.03, 0.02, 0.6 * fade));
    let stats = format!("Deepest {}  -  Level {}  -  {} kills", g.deepest, g.level, g.kills);
    let gold = Color::new(0.93, 0.76, 0.45, fade);
    let mut lines = vec![(QUEST.finale.ending[0], 64.0, gold)];
    lines.extend(QUEST.finale.ending[1..].iter().map(|l| (*l, 26.0, Color::new(0.85, 0.82, 0.78, fade))));
    lines.push((&stats, 22.0, Color::new(0.6, 0.6, 0.6, fade)));
    let mut y = h * 0.38;
    for (text, size, color) in lines {
        let dim = measure_text(text, None, size as u16, 1.0);
        shadow_text(text, (w - dim.width) * 0.5, y, size, color);
        y += size + 18.0;
    }
}

fn draw_death(g: &Game) {
    // Nothing until the lamp is out, then the card comes up out of the dark.
    let fade = g.death_card();
    if fade <= 0.0 {
        return;
    }
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.05, 0.0, 0.0, 0.65 * fade));
    let lines = [
        ("YOU DIED", 72.0, RED),
        (
            &*format!("Depth {}  -  Level {}  -  {} gold  -  {} kills", g.depth, g.level, g.gold, g.kills),
            26.0,
            LIGHTGRAY,
        ),
        ("R: new run   Esc: menu", 24.0, GRAY),
    ];
    let mut y = h * 0.42;
    for (text, size, color) in lines {
        let dim = measure_text(text, None, size as u16, 1.0);
        shadow_text(text, (w - dim.width) * 0.5, y, size, Color { a: fade, ..color });
        y += size + 18.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::monsters::Kind;

    /// A wall only shows its front face once the open ground below it has been
    /// seen, so unexplored space can't be read from the walls around it.
    #[test]
    fn wall_faces_wait_for_the_ground_below_to_be_seen() {
        let mut g = Game::new(7);
        g.descend();
        let map = &g.map;
        let wall = (0..map.tiles.len())
            .map(|i| map.pos(i))
            .find(|&p| map.tile(p) == Tile::Wall && map.tile(p + ivec2(0, 1)).walkable())
            .expect("a level has walls over open ground");
        let below = g.map.idx(wall + ivec2(0, 1));
        g.map.explored[below] = false;
        let top = tile_sprite(&g, &g.map, wall);
        assert!(top == ts::WALL_TOP_BRICK || top == ts::WALL_TOP_ROCK, "a face over unseen ground");
        g.map.explored[below] = true;
        let face = tile_sprite(&g, &g.map, wall);
        assert!(face == ts::WALL_FACE_BRICK || face == ts::WALL_FACE_ROCK, "no face over seen ground");
    }

    /// Faces stand taller only over more wall: a thin wall keeps its face to a
    /// tile, since the half tile above it would cover floor.
    #[test]
    fn light_is_centred_on_the_lamplighter_and_fades_into_the_unexplored() {
        let mut g = Game::new(3);
        g.descend();
        g.map.explored.fill(true);
        g.map.visible.fill(true);
        let v = View {
            origin: Vec2::ZERO,
            tpx: 16.0,
            zoom: 1.0,
            tilt: 0.0,
            glow: Glow::none(),
            cool: 0.0,
            outlines: false,
        };
        let pal = palette(g.map.theme);
        let p = g.player().draw.round().as_ivec2();
        let near =
            [ivec2(0, 0), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1)].map(|d| corner_tint(&g, p + d, pal, &v, false).r);
        assert!(near.iter().all(|c| (c - near[0]).abs() < 1e-4), "{near:?}");
        let before = near[3];
        // Forget the row below: its edge goes dark for floor, less so for wall.
        for dx in -1..=1 {
            let i = g.map.idx(p + ivec2(dx, 1));
            g.map.explored[i] = false;
            g.map.visible[i] = false;
        }
        let floor = corner_tint(&g, p + ivec2(0, 1), pal, &v, false).r;
        let wall = corner_tint(&g, p + ivec2(0, 1), pal, &v, true).r;
        assert!(floor < wall && wall < before, "{floor} {wall} {before}");
    }

    /// Walls stand tall only where there is wall enough behind to be hidden: one with a room right
    /// behind it is kept low, so it covers no more than the feet of whoever stands there.
    #[test]
    fn walls_never_hide_the_room_behind() {
        let (mut thick, mut thin) = (0, 0);
        for seed in 1..6 {
            let mut g = Game::new(seed);
            g.descend();
            g.map.explored.fill(true);
            let map = &g.map;
            for p in (0..map.tiles.len()).map(|i| map.pos(i)).filter(|&p| map.tile(p) == Tile::Wall) {
                let behind = map.tile(p - ivec2(0, 1));
                let (deep, tall) = wall_build(map, p, WALL_HEIGHT);
                if map.in_bounds(p - ivec2(0, 1)) && behind != Tile::Wall {
                    let covers = tall - (1.0 - deep) - 1.0;
                    assert!(covers <= LOW_WALL + 1e-3, "{p} covers {covers} of the {behind:?} behind it");
                    thin += 1;
                } else if tall > 1.0 {
                    thick += 1;
                }
            }
        }
        assert!(thick > 0 && thin > 0, "levels have both thick walls ({thick}) and thin ones ({thin})");
    }

    /// A candle hides the feet of someone standing on the tile behind it, but
    /// not of someone standing on its own tile or two tiles back.
    /// A monster of the first kind on a level, winding up a blow to the east.
    fn winding_up(progress: f32) -> Game {
        let mut g = Game::new(7);
        g.descend();
        let a = &mut g.actors[1];
        a.windup = a.kind.stats().windup * (1.0 - progress);
        a.windup_dir = ivec2(1, 0);
        g
    }

    #[test]
    fn a_wind_up_leans_back_brightens_and_glints_at_its_end() {
        let mut last = (0.0, 0.0);
        for k in 1..=17 {
            let g = winding_up(k as f32 / 20.0);
            let t = tell(&g.actors[1]);
            assert!(t.back.x < 0.0 && t.back.y == 0.0, "it draws back from where it will strike");
            assert!(t.back.length() <= DRAW_BACK + 1e-4, "by no more than 3 pixels");
            assert!(t.white >= last.0 && t.back.length() >= last.1, "and only more so as it goes");
            assert_eq!(t.glint, t.windup >= GLINT_AT);
            last = (t.white, t.back.length());
        }
        let calm = tell(&winding_up(0.0).actors[1]);
        assert!(!calm.glint && calm.white == 0.0);
        let glint = tell(&winding_up(0.95).actors[1]);
        assert!(glint.glint && glint.white > last.0, "the glint is the brightest it gets");
    }

    #[test]
    fn a_squashed_figure_stays_planted_and_within_two_pixels() {
        assert_eq!(squash_stretch(Vec2::ZERO), Vec2::ZERO);
        for (dir, narrower) in [(vec2(1.0, 0.0), true), (vec2(-1.0, 0.0), true), (vec2(0.0, 1.0), false)] {
            let stretch = squash_stretch(dir);
            let (along, across) = if narrower { (stretch.x, stretch.y) } else { (stretch.y, stretch.x) };
            assert_eq!((along, across), (-2.0, 1.0), "squashed along the blow, a touch fuller across it");
            // Fading out: a pixel, then nothing.
            assert_eq!(squash_stretch(dir * 0.5).abs().max_element(), 1.0);
            assert_eq!(squash_stretch(dir * 0.1), Vec2::ZERO);
        }
    }

    #[test]
    fn remains_stay_inside_their_tile() {
        let stains: Vec<_> = Kind::all().filter_map(|k| k.stats().stain).collect();
        assert!(stains.len() >= 6, "the land creatures leave something");
        for stain in stains {
            for h in (0..500u32).map(|n| n.wrapping_mul(0x9E37_79B1)) {
                let mut marks = 0;
                remains_marks(stain, h, |x, y, w, hh, c| {
                    marks += 1;
                    assert!(
                        x >= 0.0 && y >= 0.0 && x + w <= 16.0 && y + hh <= 16.0,
                        "{stain:?} mark at {x},{y} ({w}x{hh})"
                    );
                    assert!(c.a > 0.0);
                });
                assert!(marks > 0, "{stain:?} leaves something");
            }
        }
        // The lamplighter and the eel (which dies in the water) leave nothing.
        assert!(Kind::Player.stats().stain.is_none() && Kind::Eel.stats().stain.is_none());
    }

    #[test]
    fn props_stand_in_front_of_figures_behind_them() {
        let m = Prop::Candles.model();
        let (front, height) = (m.front() / voxel::SIDE as f32, m.height());
        let candle = vec2(5.0, 5.0);
        assert!(behind(vec2(5.0, 4.0), candle, front, height));
        assert!(behind(vec2(5.4, 4.3), candle, front, height), "walking down towards it");
        assert!(!behind(vec2(5.0, 5.0), candle, front, height), "standing on it");
        assert!(!behind(vec2(5.0, 3.0), candle, front, height), "well behind it");
        assert!(!behind(vec2(6.0, 4.0), candle, front, height), "off to the side");
        assert!(on(vec2(5.3, 4.8), candle) && !on(vec2(5.0, 4.0), candle));
    }

    /// Below ground, shadows fall away from the player's lantern; in town the
    /// moon throws them all the same way.
    #[test]
    fn shadows_fall_away_from_the_light() {
        let mut g = Game::new(7);
        let moon = shadow_cast(&g, g.player().draw + vec2(3.0, -2.0), false).unwrap().0;
        assert_eq!(moon, shadow_cast(&g, g.player().draw + vec2(-4.0, 1.0), false).unwrap().0);
        g.descend();
        let at = g.player().draw;
        for off in [vec2(3.0, 0.0), vec2(-2.0, 1.0), vec2(0.5, -4.0)] {
            let (dir, length) = shadow_cast(&g, at + off, false).unwrap();
            assert!(dir.dot(off) > 0.0, "shadow at {off} falls towards the lantern");
            assert!(length > 0.0 && length < 1.0);
        }
        assert!(shadow_cast(&g, at, false).is_none(), "the light's own spot has no direction");
    }

    /// Each new band met on the way down is no brighter than the ones before
    /// it, and colour casts stay within what a tint can do.
    #[test]
    fn palettes_darken_with_depth_and_casts_only_darken() {
        let (mut prev, mut seen) = (f32::MAX, Vec::new());
        for depth in 0..=12 {
            let theme = Theme::for_depth(depth);
            let pal = palette(theme);
            for k in [pal.floor, pal.wall, pal.moss, pal.water, pal.torch] {
                assert!(k.iter().all(|&c| (0.0..=1.0).contains(&c)), "depth {depth}: cast {k:?} out of range");
            }
            if depth > 0 && !seen.contains(&theme) {
                assert!(pal.ambient <= prev, "the {} is brighter than the bands above", theme.name());
                prev = pal.ambient;
                seen.push(theme);
            }
        }
    }

    /// A lit brazier throws amber light on the floor round it, stopping at walls,
    /// and a cold one throws none.
    #[test]
    fn lit_braziers_cast_pools_that_stop_at_walls() {
        let mut g = Game::new(7);
        g.peek_at_brazier(false, false);
        let b = g.map.braziers[0];
        // Nothing else in the level casts light: only the braziers are under test.
        for i in 0..g.map.decor.len() {
            if g.map.decor[i].def().light.is_some() {
                g.map.decor[i] = Decor::None;
            }
        }
        for &q in &g.map.braziers.clone() {
            g.map.set_decor(q, Decor::BrazierCold);
        }
        let cold = Glow::of(&g);
        assert!(cold.at(b) == [0.0; 3] && cold.at(b + ivec2(1, 0)) == [0.0; 3], "cold braziers cast nothing");
        for &q in &g.map.braziers.clone() {
            g.map.set_decor(q, Decor::BrazierLit);
        }
        let glow = Glow::of(&g);
        let amber = |p: IVec2| {
            let [r, gr, bl] = glow.at(p);
            r > gr && gr > bl
        };
        let beside = [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1)]
            .into_iter()
            .map(|d| b + d)
            .find(|&p| g.map.tile(p).walkable() && g.map.explored[g.map.idx(p)])
            .expect("a floor tile beside it");
        assert!(amber(beside), "warm light beside the brazier: {:?}", glow.at(beside));
        // Unseen ground is left alone, and no light passes through rock.
        for i in 0..g.map.tiles.len() {
            let p = g.map.pos(i);
            let near = (p - b).as_vec2().length() < 6.0;
            if near && !g.map.clear_line(b, p) && glow.at(p) != [0.0; 3] {
                assert!(
                    g.map
                        .braziers
                        .iter()
                        .any(|&o| o != b && (o - p).as_vec2().length() < 6.0 && g.map.clear_line(o, p)),
                    "light reaches {p} through a wall"
                );
            }
            if !g.map.explored[i] {
                assert_eq!(glow.at(p), [0.0; 3], "light on unexplored ground at {p}");
            }
        }
    }

    /// The lamp gutters only once health is low, cooling towards blue as it
    /// falls, and the colour it cools to stays within what a tint can do.
    #[test]
    fn the_lamp_cools_towards_blue_as_health_falls() {
        let mut g = Game::new(7);
        assert_eq!(trouble(&g), 0.0);
        let max = g.actors[0].max_hp;
        g.actors[0].hp = max / 2;
        assert_eq!(trouble(&g), 0.0, "half health is still fine");
        let mut prev = 0.0;
        for hp in (1..max / 2).rev() {
            g.actors[0].hp = hp;
            let t = trouble(&g);
            assert!(t >= prev && t <= 1.0, "trouble rises as health falls");
            prev = t;
        }
        let warm = [1.0, 0.92, 0.8];
        let cold = cooled(warm, prev);
        assert!(cold[2] > warm[2] && cold[0] < warm[0], "cooler: {cold:?}");
        assert!(cold.iter().all(|c| (0.0..=1.0).contains(c)));
        assert_eq!(cooled(warm, 0.0), warm, "no change while healthy");
    }
}
