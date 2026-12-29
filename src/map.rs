//! Tile map and level generation.
//!
//! Depth 0 is the town of Hollowmere, laid out by hand (see `content::town`).
//! Below it come levels built to the theme of their depth (`Theme::for_depth`):
//! worked stone of rooms and corridors down to `LAST_CRYPT`, then natural
//! caverns made by cellular automata. How each theme is laid out and furnished is
//! data in `content::themes`; the generators here carry it out.

use crate::content::haunts::HauntDef;
use crate::content::props::{Along, Corner, Part};
use crate::content::quest::{Hall, QUEST};
use crate::content::shapes::Shape;
use crate::content::themes::{CavesSpec, Doors, Furnish, Lairs, Layout, RoomsSpec, Style};
use crate::content::town::{BELFRY, Building, Furnishing, TOWN};
use crate::game::Charge;
use crate::restore::Fund;
use crate::rng::Rng;
use crate::townsfolk;
use macroquad::prelude::{IVec2, Rect, Vec2, ivec2, vec2};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

#[path = "ground.rs"]
mod ground;
pub use ground::{Brief, Place, Want};

pub const MAP_W: i32 = 72;
/// The deepest level of worked stone; every level below it is natural cave.
pub const LAST_CRYPT: i32 = 5;
/// The first level of the Black Hollows.
pub const HOLLOWS_DEPTH: i32 = 8;
pub const MAP_H: i32 = 48;

/// Cardinal directions first, then diagonals.
pub const DIRS8: [IVec2; 8] = [
    IVec2::new(0, -1),
    IVec2::new(1, 0),
    IVec2::new(0, 1),
    IVec2::new(-1, 0),
    IVec2::new(1, -1),
    IVec2::new(1, 1),
    IVec2::new(-1, 1),
    IVec2::new(-1, -1),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tile {
    Wall,
    Floor,
    Grass,
    Water,
    /// Leads down: the abbey stair in town, the way deeper in the dungeon.
    Stairs,
    /// The open well the stair runs down into, beside its head (`Stairs`). It can be seen across, not walked on.
    Stairwell,
    /// The ladder up to the level above, where the stairs from it come down.
    StairsUp,
    /// A rope hanging beside each level's ladder that climbs straight to town.
    Rope,
    Tree,
    /// Wooden floorboards inside town buildings.
    Wood,
    /// A shut door: it blocks sight, and has to be opened before anyone can pass.
    Door,
    /// A door standing open, as the shop's does.
    OpenDoor,
    /// The rope of the abbey's great bell, hanging below it in the belfry.
    BellRope,
    /// The great bell itself, hanging in the belfry. It can be seen past but not walked through.
    Bell,
    /// The ladder at the foot of the bell tower, up to the belfry.
    TowerLadder,
    /// The trapdoor in the belfry floor, back down the tower.
    Hatch,
    /// Hollowmere's old well, drained: the shaft every rope below climbs, and the way back down.
    Well,
    /// The old well as a run finds it, full to the brim. Climbing a rope drains it.
    WellFull,
}

impl Tile {
    pub fn walkable(self) -> bool {
        !matches!(self, Tile::Wall | Tile::Tree | Tile::Bell | Tile::Door | Tile::WellFull | Tile::Stairwell)
    }

    /// Walkable, or a shut door that can be opened: what a route may pass through.
    pub fn passable(self) -> bool {
        self.walkable() || self == Tile::Door
    }

    pub fn opaque(self) -> bool {
        matches!(self, Tile::Wall | Tile::Door)
    }
}

pub use crate::content::haunts::Haunt;
pub use crate::content::props::Decor;
pub use crate::content::themes::Theme;

/// A door set in the wall of a dungeon room, where a corridor comes in. Whether
/// it is shut or open is its tile (`Tile::Door` or `Tile::OpenDoor`); this is
/// what the level remembers about it besides.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Doorway {
    pub pos: IVec2,
    /// Opened by the lamplighter and not shut since. A patroller who sees it
    /// standing open knows someone has been through. Doors that were already
    /// open when the level was made raise no suspicion.
    pub tampered: bool,
    /// Seconds until the patroller who opened it shuts it behind them, or 0 if
    /// nobody will.
    pub closing: f32,
}

/// A monster closet walled up from the room or passage it opens on, its pack
/// inside. It is plain `Tile::Wall` until the lamplighter passes close by; then all
/// of `wall` comes down at once and the pack is out (see `Game::update_ambushes`).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Ambush {
    /// The closet, as an index into `Map::closets`.
    pub closet: usize,
    /// The false wall: every tile between the chamber and open floor.
    pub wall: Vec<IVec2>,
    /// The open floor in front of each tile of `wall`.
    pub front: Vec<IVec2>,
}

/// A cracked stretch of crypt wall. It is a plain `Tile::Wall` until it has taken
/// `SECRET_BLOWS` blows, or had a creature thrown against it, then it crumbles and opens on whatever lies behind: a
/// little cache, or, where `cache` is empty, another part of the floor and a short way to it.
/// Floor lies just south of it, so its face shows the cracks (see `render.rs`).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Secret {
    pub pos: IVec2,
    /// Blows it has taken so far.
    pub hits: u8,
    /// The cache chamber behind the wall: one or two tiles, hidden in solid rock. None behind a short way through.
    pub cache: Vec<IVec2>,
}

/// Blows it takes to break a cracked wall.
pub const SECRET_BLOWS: u8 = 3;

#[derive(Serialize, Deserialize)]
pub struct Map {
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<Tile>,
    /// Per-tile random value used to pick sprite variants.
    pub variant: Vec<u8>,
    pub explored: Vec<bool>,
    pub visible: Vec<bool>,
    pub theme: Theme,
    /// Where the player arrives.
    pub start: IVec2,
    /// The way down (dungeon stairs, or the abbey stair in town).
    pub exit: IVec2,
    /// Dungeon only: the rope to town, beside the ladder up at `start`.
    pub rope: IVec2,
    /// Town only: home tiles for the townsfolk, in `townsfolk::ALL` order.
    pub npc_spots: Vec<IVec2>,
    /// Belfry only: where the great bell's rope hangs, below the bell.
    pub bell: IVec2,
    /// Town only: the ladder at the foot of the bell tower, up to the belfry.
    pub tower: IVec2,
    /// Town only: the walls the signs of the shop and the tavern hang from, beside
    /// their doors, and the sprite each shows.
    pub signs: Vec<(IVec2, usize)>,
    /// Town only: spots in the street that passers-by walk between.
    pub errands: Vec<IVec2>,
    /// Town only: the middle of the meadow where Pell's sheep graze.
    pub pasture: IVec2,
    /// Town only: the old well, full until a rope is first climbed, and from then on the way back down.
    pub well: IVec2,
    /// The last crypt level only: the Warden's hall, as (min corner, size), an
    /// open room around the stair down where the Warden is met.
    pub hall: Option<(IVec2, IVec2)>,
    /// The well's foot only: the spot under the old well's shaft.
    #[serde(default)]
    pub shaft: Option<IVec2>,
    /// Worked-stone levels only: the rooms, as (min corner, size).
    pub rooms: Vec<(IVec2, IVec2)>,
    /// Monster closets, as (min corner, size): small dead-end chambers where a
    /// pack lies in wait (see `Game::populate`), walled up (see `ambushes`) but for
    /// a theme's stash, which stands open behind a one-tile mouth.
    pub closets: Vec<(IVec2, IVec2)>,
    /// The closet, among `closets`, that the theme's signature stash fills (see `themes::Stash`).
    #[serde(default)]
    pub stashed: Option<usize>,
    /// Worked-stone levels only: the doors hung in some rooms' doorways.
    pub doors: Vec<Doorway>,
    pub decor: Vec<Decor>,
    /// Dungeon levels only: where the braziers stand, lit or cold (the decor says which).
    #[serde(default)]
    pub braziers: Vec<IVec2>,
    /// Crypt levels only: cracked walls that break open onto a small cache.
    #[serde(default)]
    pub secrets: Vec<Secret>,
    /// The closets still walled up, their packs not yet sprung. Levels saved from
    /// before closets were walled up load with none, their closets standing open.
    #[serde(default)]
    pub ambushes: Vec<Ambush>,
    /// Areas furnished as a creature's haunt, as (min corner, size, whose):
    /// themed rooms in the crypts, lairs in the caves, and dressed closets.
    /// Saves from before haunts existed load with none.
    #[serde(default)]
    pub haunts: Vec<(IVec2, IVec2, Haunt)>,
    /// Dungeon levels only: how it is laid out.
    #[serde(default)]
    pub shape: Option<Shape>,
    /// Dungeon levels only: the roomy parts of it and how each is reached, for setting something there. The
    /// arrival room, the way down and the boss's hall are not among them.
    #[serde(default)]
    pub places: Vec<Place>,
    /// Dungeon levels only: what there is to be done here, if anything, and how it stands (see `duty.rs`).
    #[serde(default)]
    pub charge: Option<Charge>,
}

impl Map {
    fn filled(theme: Theme) -> Self {
        Self::filled_sized(MAP_W, MAP_H, theme)
    }

    fn filled_sized(w: i32, h: i32, theme: Theme) -> Self {
        let n = (w * h) as usize;
        Self {
            w,
            h,
            tiles: vec![Tile::Wall; n],
            variant: vec![0; n],
            explored: vec![false; n],
            visible: vec![false; n],
            theme,
            start: IVec2::ZERO,
            exit: IVec2::ZERO,
            rope: IVec2::ZERO,
            npc_spots: Vec::new(),
            bell: IVec2::ZERO,
            tower: IVec2::ZERO,
            signs: Vec::new(),
            errands: Vec::new(),
            pasture: IVec2::ZERO,
            well: IVec2::ZERO,
            hall: None,
            shaft: None,
            rooms: Vec::new(),
            closets: Vec::new(),
            stashed: None,
            doors: Vec::new(),
            decor: vec![Decor::None; n],
            braziers: Vec::new(),
            secrets: Vec::new(),
            ambushes: Vec::new(),
            haunts: Vec::new(),
            shape: None,
            places: Vec::new(),
            charge: None,
        }
    }

    pub fn in_bounds(&self, p: IVec2) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h
    }

    pub fn idx(&self, p: IVec2) -> usize {
        (p.y * self.w + p.x) as usize
    }

    pub fn pos(&self, i: usize) -> IVec2 {
        ivec2(i as i32 % self.w, i as i32 / self.w)
    }

    pub fn tile(&self, p: IVec2) -> Tile {
        if self.in_bounds(p) { self.tiles[self.idx(p)] } else { Tile::Wall }
    }

    pub fn set(&mut self, p: IVec2, t: Tile) {
        if self.in_bounds(p) {
            let i = self.idx(p);
            self.tiles[i] = t;
        }
    }

    /// Whether `p` lies in a closet still walled up.
    pub fn walled_up(&self, p: IVec2) -> bool {
        self.ambushes.iter().any(|a| {
            let (min, size) = self.closets[a.closet];
            p.cmpge(min).all() && p.cmplt(min + size).all()
        })
    }

    /// Whether `p` lies in the Warden's hall.
    pub fn in_hall(&self, p: IVec2) -> bool {
        self.hall.is_some_and(|(min, size)| p.cmpge(min).all() && p.cmplt(min + size).all())
    }

    /// Whether `p` lies in a monster closet.
    pub fn in_closet(&self, p: IVec2) -> bool {
        self.closets.iter().any(|&(min, size)| p.cmpge(min).all() && p.cmplt(min + size).all())
    }

    /// Which way the stair down runs from its head into its well, if it has one (see `sink_stair`).
    pub fn stair_way(&self) -> Option<IVec2> {
        DIRS8[..4].iter().copied().find(|&d| self.tile(self.exit + d) == Tile::Stairwell)
    }

    /// The cracked wall at `p`, if there is one.
    pub fn secret_at(&self, p: IVec2) -> Option<&Secret> {
        self.secrets.iter().find(|s| s.pos == p)
    }

    /// Whose haunt `p` lies in, if anyone's. A closet may lie in the rock of a cut corner, within the rectangle a room
    /// takes up; the smaller of the two is the one `p` is in.
    pub fn haunt(&self, p: IVec2) -> Option<Haunt> {
        let holds = |h: &&(IVec2, IVec2, Haunt)| p.cmpge(h.0).all() && p.cmplt(h.0 + h.1).all();
        self.haunts.iter().filter(holds).min_by_key(|h| h.1.element_product()).map(|h| h.2)
    }

    /// The rooms kept as shrines, as (min corner, size): those with candles in a corner.
    pub fn shrine_rooms(&self) -> Vec<(IVec2, IVec2)> {
        let candles = |&p: &IVec2| self.decor(p) == Decor::Candles;
        let corners = [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight];
        let shrine = |&(min, size): &(IVec2, IVec2)| corners.iter().any(|&c| candles(&tucked(self, min, size, c)));
        self.rooms.iter().copied().filter(shrine).collect()
    }

    pub fn decor(&self, p: IVec2) -> Decor {
        if self.in_bounds(p) { self.decor[self.idx(p)] } else { Decor::None }
    }

    /// Puts `d` on the tile at `p`, in place of what stood there.
    pub fn set_decor(&mut self, p: IVec2, d: Decor) {
        if self.in_bounds(p) {
            let i = self.idx(p);
            self.decor[i] = d;
        }
    }

    pub fn is_visible(&self, p: IVec2) -> bool {
        self.in_bounds(p) && self.visible[self.idx(p)]
    }

    /// How many braziers are lit and how many there are in all.
    pub fn braziers_lit(&self) -> (usize, usize) {
        let lit = self.braziers.iter().filter(|&&b| self.decor(b) == Decor::BrazierLit).count();
        (lit, self.braziers.len())
    }

    /// A cold brazier within arm's reach of `p`, if there is one.
    pub fn cold_brazier_near(&self, p: IVec2) -> Option<IVec2> {
        self.braziers.iter().copied().find(|&b| self.decor(b) == Decor::BrazierCold && (b - p).abs().max_element() <= 1)
    }

    /// An unopened chest within arm's reach of `p`, if there is one.
    pub fn chest_near(&self, p: IVec2) -> Option<IVec2> {
        DIRS8.into_iter().map(|d| p + d).find(|&q| self.decor(q).def().opens.is_some())
    }

    /// Whether `p` stands in the light of a lit brazier: close enough, and in
    /// its sight.
    pub fn brazier_light(&self, p: IVec2) -> bool {
        self.braziers.iter().any(|&b| {
            self.decor(b) == Decor::BrazierLit && (b - p).as_vec2().length() <= BRAZIER_REACH && self.clear_line(b, p)
        })
    }

    /// Terrain-only movement check. Diagonal steps may not cut wall corners,
    /// and shut doors are in the way.
    pub fn can_step(&self, from: IVec2, d: IVec2) -> bool {
        self.steps(from, d, Tile::walkable)
    }

    /// Whether `p` can be walked onto: walkable ground with no furniture on it.
    pub fn open(&self, p: IVec2) -> bool {
        self.tile(p).walkable() && !self.decor(p).blocks()
    }

    /// As `can_step`, but through shut doors too: whether a route may go this way.
    pub fn can_path(&self, from: IVec2, d: IVec2) -> bool {
        self.steps(from, d, Tile::passable)
    }

    /// Whether a step from `from` by `d` lands on ground that `through` accepts,
    /// with no furniture on it, and (if diagonal) cuts no corner.
    fn steps(&self, from: IVec2, d: IVec2, through: fn(Tile) -> bool) -> bool {
        let open = |p: IVec2| through(self.tile(p)) && !self.decor(p).blocks();
        open(from + d) && (d.x == 0 || d.y == 0 || (open(from + ivec2(d.x, 0)) && open(from + ivec2(0, d.y))))
    }

    /// The door at `p`, if one hangs there.
    pub fn doorway(&mut self, p: IVec2) -> Option<&mut Doorway> {
        self.doors.iter_mut().find(|d| d.pos == p)
    }

    /// Whether the straight line from `a` to `b` is clear of anything that
    /// blocks sight (the ends themselves aside).
    pub fn clear_line(&self, a: IVec2, b: IVec2) -> bool {
        let n = (b - a).abs().max_element();
        (1..n).all(|k| {
            let t = k as f32 / n as f32;
            let p = (a.as_vec2() + (b - a).as_vec2() * t).round().as_ivec2();
            !self.tile(p).opaque()
        })
    }

    /// BFS step distance from `from` to every tile (`i32::MAX` if unreachable),
    /// counting shut doors as passable.
    pub fn distances(&self, from: IVec2) -> Vec<i32> {
        let mut dist = vec![i32::MAX; self.tiles.len()];
        if !self.in_bounds(from) {
            return dist;
        }
        let mut queue = VecDeque::from([from]);
        dist[self.idx(from)] = 0;
        while let Some(p) = queue.pop_front() {
            let d = dist[self.idx(p)];
            for dir in DIRS8 {
                if !self.can_path(p, dir) {
                    continue;
                }
                let i = self.idx(p + dir);
                if dist[i] == i32::MAX {
                    dist[i] = d + 1;
                    queue.push_back(p + dir);
                }
            }
        }
        dist
    }

    /// Every tile of the body of water that includes `from`: connected water,
    /// diagonals included. Empty if `from` isn't water.
    pub fn water_body(&self, from: IVec2) -> Vec<IVec2> {
        if self.tile(from) != Tile::Water {
            return Vec::new();
        }
        let mut seen = vec![false; self.tiles.len()];
        seen[self.idx(from)] = true;
        let mut body = vec![from];
        let mut next = 0;
        while next < body.len() {
            let p = body[next];
            next += 1;
            for d in DIRS8 {
                let n = p + d;
                if self.tile(n) == Tile::Water && !seen[self.idx(n)] {
                    seen[self.idx(n)] = true;
                    body.push(n);
                }
            }
        }
        body
    }

    /// Every separate body of water on the level.
    pub fn water_bodies(&self) -> Vec<Vec<IVec2>> {
        let mut taken = vec![false; self.tiles.len()];
        let mut bodies = Vec::new();
        for i in 0..self.tiles.len() {
            if self.tiles[i] == Tile::Water && !taken[i] {
                let body = self.water_body(self.pos(i));
                for p in &body {
                    taken[self.idx(*p)] = true;
                }
                bodies.push(body);
            }
        }
        bodies
    }

    /// Top-left corner of the `size` block nearest `near` that is best suited
    /// to hold world-anchored text: ideally rock the player can never see, so
    /// the text floats over empty darkness. `view` and `keep_out` are in tiles
    /// relative to `near`: the text (the block minus a one-tile margin) should
    /// stay inside `view` and clear of `keep_out` (e.g. HUD panels).
    pub fn find_void(&self, near: IVec2, size: IVec2, view: Rect, keep_out: &[Rect]) -> IVec2 {
        // Rock with no open tile among its neighbours is never lit or revealed.
        let hidden: Vec<bool> = (0..self.tiles.len())
            .map(|i| {
                let p = self.pos(i);
                DIRS8.iter().chain([IVec2::ZERO].iter()).all(|d| !self.tile(p + *d).walkable())
            })
            .collect();
        let target = near.as_vec2() + 0.5;
        let mut best = (f32::MAX, near - size / 2);
        // The block may extend past the map edge: off-map space is always dark.
        for y in -size.y..=self.h {
            for x in -size.x..=self.w {
                let (mut exposed, mut open) = (0, 0);
                for yy in y..y + size.y {
                    for xx in x..x + size.x {
                        let p = ivec2(xx, yy);
                        if self.in_bounds(p) {
                            let i = self.idx(p);
                            exposed += !hidden[i] as i32;
                            // Open ground under the margin is fine; under text it isn't.
                            let margin = xx == x || yy == y || xx == x + size.x - 1 || yy == y + size.y - 1;
                            open += (self.tiles[i].walkable() && !margin) as i32;
                        }
                    }
                }
                let lo = ivec2(x, y).as_vec2() - target;
                // Screens are wider than tall, so horizontal distance costs less.
                let off = lo + size.as_vec2() / 2.0;
                let dist = (off.x / 1.6).hypot(off.y);
                let text = Rect::new(lo.x + 1.0, lo.y + 1.0, (size.x - 2) as f32, (size.y - 2) as f32);
                let area = |r: Option<Rect>| r.map_or(0.0, |r| r.w * r.h);
                let hidden_text = text.w * text.h - area(text.intersect(view))
                    + keep_out.iter().map(|k| area(text.intersect(*k))).sum::<f32>();
                let score = dist + exposed as f32 * 4.0 + open as f32 * 50.0 + hidden_text * 400.0;
                if score < best.0 {
                    best = (score, ivec2(x, y));
                }
            }
        }
        best.1
    }

    /// The straight way from the ladder to the stair, tile by tile from the stair back (the
    /// way a diver takes), given `dist` from the ladder (see `distances`).
    pub fn route(&self, dist: &[i32]) -> Vec<IVec2> {
        let mut route = Vec::new();
        let mut at = self.exit;
        while at != self.start && dist[self.idx(at)] != i32::MAX {
            route.push(at);
            let here = dist[self.idx(at)];
            match DIRS8.into_iter().find(|&d| self.can_path(at, d) && dist[self.idx(at + d)] == here - 1) {
                Some(d) => at += d,
                None => break,
            }
        }
        route
    }

    pub fn random_tile(&self, rng: &mut Rng, pred: impl Fn(Tile) -> bool) -> Option<IVec2> {
        (0..1000).map(|_| ivec2(rng.range(0, self.w), rng.range(0, self.h))).find(|&p| pred(self.tile(p)))
    }
}

/// How far a lit brazier's light carries, in tiles: the reach of what it does
/// to the skeletons standing in it.
pub const BRAZIER_REACH: f32 = 3.5;

/// How an ember crack in the Black Hollows stands at some moment. Each crack
/// runs through the same cycle, glowing dully, then brightening and blinking as
/// a warning, then flaring and burning whoever stands on it. The cracks are in
/// three groups, a third of a cycle apart, so the flares run in a rhythm.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ember {
    Dormant,
    /// About to flare; 0 as the warning begins, rising to 1 as the flare comes.
    Warning(f32),
    Flaring,
}

/// Length of an ember crack's cycle, in seconds.
pub const EMBER_PERIOD: f32 = 4.5;
/// Seconds into a cycle at which the warning starts, and at which the flare does.
const EMBER_WARN: f32 = 2.9;
const EMBER_FLARE: f32 = 3.8;

/// Which third of the rhythm the crack at `p` keeps to, as a delay in seconds.
fn ember_delay(p: IVec2) -> f32 {
    let h = (p.x as u32).wrapping_mul(0x9E37_79B1) ^ (p.y as u32).wrapping_mul(0x85EB_CA77);
    ((h >> 13) % 3) as f32 * EMBER_PERIOD / 3.0
}

/// The state of the ember crack at `p` at `time` seconds into the run.
pub fn ember_phase(p: IVec2, time: f32) -> Ember {
    let t = (time + ember_delay(p)).rem_euclid(EMBER_PERIOD);
    if t >= EMBER_FLARE {
        Ember::Flaring
    } else if t >= EMBER_WARN {
        Ember::Warning((t - EMBER_WARN) / (EMBER_FLARE - EMBER_WARN))
    } else {
        Ember::Dormant
    }
}

/// Whether the crack at `p` began to flare between `from` (exclusive) and `to`.
pub fn ember_flared(p: IVec2, from: f32, to: f32) -> bool {
    let delay = ember_delay(p);
    let cycle = ((to + delay - EMBER_FLARE) / EMBER_PERIOD).floor();
    cycle * EMBER_PERIOD + EMBER_FLARE - delay > from
}

/// The town, or any floor that suits its depth.
pub fn generate(depth: i32, rng: &mut Rng) -> Map {
    if depth <= 0 {
        return town(rng);
    }
    let brief = Brief::any(Theme::for_depth(depth), rng);
    generate_to(&brief, depth, rng)
}

/// The floor at `depth` (1 or deeper), made to `brief`.
pub fn generate_to(brief: &Brief, depth: i32, rng: &mut Rng) -> Map {
    let theme = Theme::for_depth(depth);
    let mut map = ground::break_ground(brief, depth, rng);
    // A ladder climbs back up from the start, with a rope to town beside it.
    let dist = map.distances(map.start);
    map.set(map.exit, Tile::Stairs);
    map.set(map.start, Tile::StairsUp);
    map.rope = rope_spot(&map, &dist);
    map.set(map.rope, Tile::Rope);
    // A theme's stash is a closet every level has, furnished and held to its signature.
    if let Some(stash) = theme.def().signature.as_ref().and_then(|sig| sig.stash.as_ref()) {
        let before = map.closets.len();
        for _ in 0..STASH_TRIES {
            closet(&mut map, rng, &dist, stash.min_area);
            if map.closets.len() > before {
                let (min, size) = map.closets[before];
                lay_parts(&mut map, rng, stash.dressing.parts, min, size);
                map.stashed = Some(before);
                break;
            }
        }
    }
    // Now and then a pack lies in wait in a closet off the beaten path.
    if rng.chance(CLOSET_CHANCE) {
        closet(&mut map, rng, &dist, 0);
        if rng.chance(0.25) {
            closet(&mut map, rng, &dist, 0);
        }
    }
    furnish(&mut map, rng);

    for v in map.variant.iter_mut() {
        *v = rng.range(0, 4) as u8;
    }
    if let Layout::Rooms(RoomsSpec { doors, secrets, .. }) = &theme.def().layout {
        if let Some(doors) = doors {
            hang_doors(&mut map, rng, doors);
        }
        if let Some(chance) = *secrets {
            // Seeded from the layout rather than drawn from `rng`, so adding secrets
            // leaves everything else rolled from the run's stream where it was.
            let mut rng = Rng::new(layout_seed(&map, depth));
            if rng.chance(chance) {
                secret_wall(&mut map, &mut rng, &dist);
            }
            short_ways(&mut map, &mut rng);
        }
    }
    // Last, so that a brazier never stands in a doorway or crowds a door.
    braziers(&mut map, rng);
    let mut rng = Rng::new(layout_seed(&map, depth) ^ 0xC4E5);
    chest(&mut map, &mut rng);
    sink_stair(&mut map);
    // The closets are walled up once all else is laid out; the stash keeps its open mouth.
    for n in 0..map.closets.len() {
        if map.stashed != Some(n) {
            wall_up(&mut map, n);
        }
    }
    map
}

/// Opens the well the stair down runs into, on one side of its head: cut into solid rock where there is some, else in
/// open floor where everyone can step round it. Where neither fits, the flight is a steep one on the head's own tile.
/// It draws nothing from the run's stream, so it moves nothing else on the level.
fn sink_stair(m: &mut Map) {
    // Towards the camera shows a flight best, tread and riser both; away from it, the treads close up.
    const WAYS: [IVec2; 4] = [ivec2(0, 1), ivec2(1, 0), ivec2(-1, 0), ivec2(0, -1)];
    let at = m.exit;
    let inside = |p: IVec2| p.cmpge(ivec2(1, 1)).all() && p.x < m.w - 1 && p.y < m.h - 1;
    // The way in is opposite the well if it can be, else from beside it, as in a corner.
    let straight = WAYS.into_iter().filter(|&d| m.open(at - d));
    let aside = WAYS.into_iter().filter(|&d| !m.open(at - d) && (m.open(at + d.perp()) || m.open(at - d.perp())));
    let ways: Vec<IVec2> = straight.chain(aside).filter(|&d| inside(at + d)).collect();
    let rock = |d: IVec2| {
        let p = at + d;
        let side = ivec2(d.y, d.x);
        [p, p + d, p + side, p - side, p + d + side, p + d - side]
            .iter()
            .all(|&q| m.tile(q) == Tile::Wall && m.secret_at(q).is_none() && m.decor(q) == Decor::None)
    };
    let floor = |d: IVec2| {
        let p = at + d;
        let doorway = DIRS8.iter().any(|&e| matches!(m.tile(p + e), Tile::Door | Tile::OpenDoor));
        m.tile(p) == Tile::Floor
            && m.decor(p) == Decor::None
            && !m.in_closet(p)
            && !m.in_hall(p)
            && !doorway
            && !plugs(m, p)
    };
    if let Some(d) = ways.iter().find(|&&d| rock(d)).or_else(|| ways.iter().find(|&&d| floor(d))).copied() {
        m.set(at + d, Tile::Stairwell);
    }
}

/// Share of levels laid out with the way down across the map from the way in.
const ACROSS_CHANCE: f32 = 5.0 / 6.0;
/// On such a level, the stairs lie within this many tiles of the nearest dry
/// floor to the point opposite the start.
const ACROSS_SLACK: f32 = 6.0;

/// Each point with how far along `across` (see `generate`) it lies from the
/// middle of the map; the way in goes where this is least.
fn along(across: Vec2, points: impl Iterator<Item = IVec2>) -> impl Iterator<Item = (IVec2, f32)> {
    let centre = vec2(MAP_W as f32, MAP_H as f32) / 2.0;
    points.map(move |p| (p, (p.as_vec2() - centre).dot(across)))
}

/// A dry floor tile beside the ladder at `start` for the rope to town: two steps
/// straight out if there's room, so the two read apart, else the nearest.
fn rope_spot(map: &Map, dist: &[i32]) -> IVec2 {
    let open = |p: IVec2| map.tile(p) == Tile::Floor;
    let straight = DIRS8[..4].iter().map(|&d| map.start + d * 2).find(|&p| open(p) && dist[map.idx(p)] == 2);
    straight
        .or_else(|| {
            (1..=4).find_map(|step| {
                (0..dist.len()).find(|&i| dist[i] == step && map.tiles[i] == Tile::Floor).map(|i| map.pos(i))
            })
        })
        // A ladder that comes out in the shallows has no dry floor close by: the rope then goes on
        // the nearest wading ground, never on the ladder itself.
        .or_else(|| {
            (1..=4).find_map(|step| {
                (0..dist.len())
                    .find(|&i| dist[i] == step && matches!(map.tiles[i], Tile::Water | Tile::Grass))
                    .map(|i| map.pos(i))
            })
        })
        .unwrap_or(map.start)
}

/// Hollowmere: a village in a forest clearing around the ruined abbey whose
/// stair leads down into the Underkeep. The layout is fixed (`content::town`);
/// the forest edge, stray trees and the abbey's toppled pillars vary with the seed.
fn town(rng: &mut Rng) -> Map {
    let t = &TOWN;
    let (w, h) = (t.size.x, t.size.y);
    let mut m = Map::filled_sized(w, h, Theme::Town);

    // A meadow ringed by ragged forest.
    for y in 0..h {
        for x in 0..w {
            let edge = x.min(y).min(w - 1 - x).min(h - 1 - y);
            let tree = edge < 2 || (edge == 2 && rng.chance(0.5)) || (edge == 3 && rng.chance(0.15));
            m.set(ivec2(x, y), if tree { Tile::Tree } else { Tile::Grass });
        }
    }

    // The ruined abbey, open to the south, with the stair down behind the altar in its nave.
    building(&mut m, &t.abbey);
    fill(&mut m, t.nave.min, t.nave.max, Tile::Floor);
    // The walls stand whole, so the road is the one way in. A pillar here and there has toppled and leaves
    // its footing strewn with the fallen blocks.
    for &p in t.pillars {
        if rng.chance(0.12) {
            m.set_decor(p, Decor::Rubble);
        } else {
            m.set(p, Tile::Wall);
        }
    }
    m.exit = t.stair;
    m.set(m.exit, Tile::Stairs);
    m.set(m.exit + ivec2(1, 0), Tile::Stairwell);

    // The bell tower, still standing west of the ruin, with a ladder up to the
    // belfry where the great bell hangs (see `belfry`).
    building(&mut m, &t.tower);
    m.tower = t.tower_ladder;
    m.set(m.tower, Tile::TowerLadder);

    // Cobbled lanes.
    for lane in t.lanes {
        fill(&mut m, lane.min, lane.max, Tile::Floor);
    }

    // Houses, each with a door onto the street, and a sign beside the door of the
    // ones that keep a trade.
    for house in t.houses {
        building(&mut m, house);
        m.signs.extend(house.sign);
    }

    // The well and the pond. The well is full until somebody climbs up it.
    m.well = t.well;
    m.set(m.well, Tile::WellFull);
    let pond = &t.pond;
    for y in pond.min.y..=pond.max.y {
        for x in pond.min.x..=pond.max.x {
            let d = vec2((x as f32 - pond.centre.0) / pond.radii.0, (y as f32 - pond.centre.1) / pond.radii.1);
            if d.length_squared() < 1.0 {
                m.set(ivec2(x, y), Tile::Water);
            }
        }
    }

    // Lone trees in open meadow; a tree with grass all around can't block a path.
    for y in 0..h {
        for x in 0..w {
            let p = ivec2(x, y);
            if DIRS8.iter().chain(&[IVec2::ZERO]).all(|d| m.tile(p + *d) == Tile::Grass) && rng.chance(0.05) {
                m.set(p, Tile::Tree);
            }
        }
    }

    m.start = t.start;
    m.npc_spots = townsfolk::ALL
        .iter()
        .map(|person| t.homes.iter().find(|h| h.0 == person.id).map_or(t.start, |h| h.1))
        .collect();
    m.errands = t.errands.to_vec();
    m.pasture = t.pasture;
    for p in m.npc_spots.iter().chain(&m.errands).copied().collect::<Vec<_>>() {
        if !m.tile(p).walkable() {
            m.set(p, Tile::Grass);
        }
    }

    furnish_town(&mut m, rng);

    // Fill any pockets the ragged forest edge sealed off.
    let dist = m.distances(m.start);
    for (i, &d) in dist.iter().enumerate() {
        if d == i32::MAX && m.open(m.pos(i)) {
            m.tiles[i] = Tile::Tree;
        }
    }

    // Home turf: the whole town is known from the start.
    m.explored.fill(true);
    for v in m.variant.iter_mut() {
        *v = rng.range(0, 4) as u8;
    }
    m
}

/// The top of the bell tower: a small plank floor with the great bell hanging
/// from its beam, the bell's rope below it, and a trapdoor back down. It isn't
/// part of the town map; `Game` swaps it in while the player is up here.
pub fn belfry() -> Map {
    let b = &BELFRY;
    let mut m = Map::filled_sized(b.size.x, b.size.y, Theme::Town);
    building(&mut m, &Building { min: IVec2::ZERO, max: b.size - 1, floor: Tile::Wood, door: None, sign: None });
    m.set(b.bell - ivec2(0, 1), Tile::Bell);
    m.bell = b.bell;
    m.set(m.bell, Tile::BellRope);
    m.start = b.hatch;
    m.set(m.start, Tile::Hatch);
    m.explored.fill(true);
    m
}

/// Dresses the town for what Hollowmere has been given. Safe to run again as more is
/// given, and on a town already dressed: each fixture is set outright from `fund`.
/// Everything is decor, and the solid pieces (posts, the winch) stand on open grass where nobody is shut off.
pub fn restore_town(m: &mut Map, fund: &Fund) {
    if m.theme != Theme::Town {
        return;
    }
    for fixture in TOWN.fixtures {
        let decor = if fund.restored(fixture.by) { fixture.done } else { fixture.undone };
        for &p in fixture.at {
            let faces = fixture.facing.is_none_or(|below| m.tile(p + ivec2(0, 1)) == below);
            // Only on `on` tiles that hold nothing that stands in the way but the fixture itself.
            let ours = [fixture.undone, fixture.done].contains(&m.decor(p));
            if faces && m.tile(p) == fixture.on && (ours || !m.decor(p).blocks()) {
                let i = m.idx(p);
                m.decor[i] = decor;
            }
        }
    }
}

/// Lays `d` on each of `spots` that is bare floor or boards.
fn lay(m: &mut Map, d: Decor, spots: &[(i32, i32)]) {
    for &(x, y) in spots {
        let p = ivec2(x, y);
        if matches!(m.tile(p), Tile::Floor | Tile::Wood) && m.decor(p) == Decor::None {
            let i = m.idx(p);
            m.decor[i] = d;
        }
    }
}

/// Furnishes the town's buildings from `TOWN.furnishings`. Everything stands clear
/// of the way in, and each bar or counter has a gap where the keeper stands, so
/// nobody is out of reach: no tile is ever left walled in by furniture (see the
/// connectivity test).
fn furnish_town(m: &mut Map, rng: &mut Rng) {
    for step in TOWN.furnishings {
        match *step {
            Furnishing::Lay(decor, at) => lay(m, decor, at),
            Furnishing::Worn { decor, worn, chance, at } => {
                for &spot in at {
                    lay(m, if rng.chance(chance) { worn } else { decor }, &[spot]);
                }
            }
            Furnishing::Hang(decor, xs, y) => {
                for &x in xs {
                    let p = ivec2(x, y);
                    if m.tile(p) == Tile::Wall && m.tile(p + ivec2(0, 1)) == Tile::Floor {
                        let i = m.idx(p);
                        m.decor[i] = decor;
                    }
                }
            }
            Furnishing::Scatter { decor, count, x, y } => {
                for _ in 0..count {
                    lay(m, decor, &[(rng.range(x.0, x.1), rng.range(y.0, y.1))]);
                }
            }
        }
    }
}

/// Stamps a building: walls round its rectangle, its floor inside, and its door.
fn building(m: &mut Map, b: &Building) {
    for y in b.min.y..=b.max.y {
        for x in b.min.x..=b.max.x {
            let edge = x == b.min.x || x == b.max.x || y == b.min.y || y == b.max.y;
            m.set(ivec2(x, y), if edge { Tile::Wall } else { b.floor });
        }
    }
    if let Some((at, door)) = b.door {
        m.set(at, door);
    }
}

/// Lays `tile` over the rectangle `min..=max`.
fn fill(m: &mut Map, min: IVec2, max: IVec2, tile: Tile) {
    for y in min.y..=max.y {
        for x in min.x..=max.x {
            m.set(ivec2(x, y), tile);
        }
    }
}

/// Clears the boss's hall: a wide, open room around the stair down, so the
/// boss is met with space to dodge it. Four pillars stand in it, each alone
/// in open floor, to duck behind. The stair moves to the far side of the hall.
fn boss_hall(m: &mut Map, hall: &Hall) {
    let size = hall.size;
    // Centred on the stair if it can be, but never swallowing the arrival
    // point: the hall is somewhere to walk into. Failing that, shift it off.
    let centred = (m.exit - size / 2).clamp(ivec2(1, 1), ivec2(m.w - 1, m.h - 1) - size);
    let (s, exit, edge) = (m.start, m.exit, ivec2(m.w - 1, m.h - 1));
    let Some(min) = (0..size.y)
        .flat_map(|y| (0..size.x).map(move |x| exit - ivec2(x, y)))
        .filter(|&min| min.cmpge(ivec2(1, 1)).all() && (min + size).cmple(edge).all())
        .filter(|&min| {
            let max = min + size - 1;
            s.x < min.x - 1 || s.x > max.x + 1 || s.y < min.y - 1 || s.y > max.y + 1
        })
        .min_by_key(|&min| (min - centred).length_squared())
    else {
        return;
    };
    let max = min + size - 1;
    for y in min.y..min.y + size.y {
        for x in min.x..min.x + size.x {
            m.set(ivec2(x, y), Tile::Floor);
        }
    }
    let k = hall.pillars;
    for p in [ivec2(k, k), ivec2(size.x - 1 - k, k), ivec2(k, size.y - 1 - k), ivec2(size.x - 1 - k, size.y - 1 - k)] {
        m.set(min + p, Tile::Wall);
    }
    // The stair goes in the middle of whichever wall of the hall lies farthest
    // from the start, so the boss stands guard with the hall spread before it.
    let dist = m.distances(m.start);
    let mid = min + size / 2;
    m.exit = [ivec2(mid.x, min.y), ivec2(mid.x, max.y), ivec2(min.x, mid.y), ivec2(max.x, mid.y)]
        .into_iter()
        .filter(|&p| dist[m.idx(p)] != i32::MAX)
        .max_by_key(|&p| dist[m.idx(p)])
        .unwrap_or(m.exit);
    m.hall = Some((min, size));
}

/// Share of dungeon levels with a monster closet (a few of those get two).
const CLOSET_CHANCE: f32 = 0.35;
/// How many times a level tries to cut its stash, each trying many spots.
const STASH_TRIES: usize = 4;
/// A closet's mouth is at least this many steps from the arrival point.
const CLOSET_MIN_DIST: i32 = 14;
/// Spots tried for a closet before giving up on it.
const CLOSET_TRIES: i32 = 400;

/// Cuts a monster closet into solid rock beside open floor: a chamber of two or
/// three tiles each way behind a one-tile mouth, out of sight until the player
/// stands in the doorway. Gives up quietly if no spot fits.
fn closet(m: &mut Map, rng: &mut Rng, dist: &[i32], min_area: i32) {
    for attempt in 0..CLOSET_TRIES {
        let Some(at) = m.random_tile(rng, |t| t == Tile::Floor) else {
            return;
        };
        if dist[m.idx(at)] < CLOSET_MIN_DIST || m.in_hall(at) || m.in_closet(at) {
            continue;
        }
        let out = DIRS8[rng.range(0, 4) as usize];
        let side = ivec2(out.y, out.x).abs();
        let mouth = at + out;
        let (deep, wide) = (rng.range(2, 4), rng.range(2, 4));
        let first = mouth + out - side * rng.range(0, wide);
        let last = first + out * (deep - 1) + side * (wide - 1);
        let (min, size) = (first.min(last), (first - last).abs() + 1);
        // Solid rock all round, clear of the map's edge, but for the mouth.
        let solid = (min.y - 1..=min.y + size.y).all(|y| {
            (min.x - 1..=min.x + size.x).all(|x| {
                let q = ivec2(x, y);
                q == mouth || (q.x > 0 && q.y > 0 && q.x < m.w - 1 && q.y < m.h - 1 && m.tile(q) == Tile::Wall)
            })
        });
        if !solid || m.tile(mouth) != Tile::Wall || size.x * size.y < min_area {
            continue;
        }
        // The false wall may come down either side of the mouth, and that is not to be near the ladder either.
        if (0..wide).any(|k| dist[m.idx(first + side * k - out * 2)] < CLOSET_MIN_DIST - 1) {
            continue;
        }
        // Where a pack is to burst out, look first for a place with room to come two abreast.
        let abreast = (0..wide).filter(|&k| m.tile(first + side * k - out * 2) == Tile::Floor).count();
        if min_area == 0 && abreast < 2 && attempt < CLOSET_TRIES * 3 / 4 {
            continue;
        }
        for y in min.y..min.y + size.y {
            for x in min.x..min.x + size.x {
                m.set(ivec2(x, y), Tile::Floor);
            }
        }
        m.set(mouth, Tile::Floor);
        m.closets.push((min, size));
        return;
    }
}

/// Walls up closet `n`, so that nothing shows until its pack springs. The false
/// wall takes in the mouth and whatever of the wall either side of it has the chamber
/// behind and open floor in front: when it comes down the pack isn't left to file
/// out through one doorway. Done last of all, so that the level is laid out and
/// furnished with the closet open.
fn wall_up(m: &mut Map, n: usize) {
    let (min, size) = m.closets[n];
    let mid = min + size / 2;
    // The mouth is the one open tile beside the chamber.
    let mouth = (min.y - 1..=min.y + size.y)
        .flat_map(|y| (min.x - 1..=min.x + size.x).map(move |x| ivec2(x, y)))
        .find(|&p| !m.in_closet(p) && m.tile(p).walkable());
    let Some(mouth) = mouth else { return };
    let out = if mouth.x < min.x || mouth.x >= min.x + size.x {
        ivec2((mouth.x - mid.x).signum(), 0)
    } else {
        ivec2(0, (mouth.y - mid.y).signum())
    };
    let side = ivec2(out.y, out.x).abs();
    let wall: Vec<IVec2> = (-2..=2)
        .map(|k| mouth + side * k)
        .filter(|&p| m.in_closet(p - out) && m.tile(p + out) == Tile::Floor && m.open(p + out) && m.open(p - out))
        .filter(|&p| p == mouth || (m.tile(p) == Tile::Wall && m.secret_at(p).is_none()))
        .collect();
    // Behind a door, say: it stays as it is, with the door to hide it.
    if !wall.contains(&mouth) {
        return;
    }
    let front = wall.iter().map(|&p| p + out).collect();
    m.set(mouth, Tile::Wall);
    m.set_decor(mouth, Decor::None);
    m.ambushes.push(Ambush { closet: n, wall, front });
}

/// Cracks a stretch of wall beside open floor and hollows out a cache of one or
/// two tiles behind it, in solid rock all round: the wall's tile, its neighbours
/// and the chamber's ring must all be bare wall. The cracked wall faces south, so
/// its face (where the cracks show) can be seen. Gives up quietly if nothing fits.
fn secret_wall(m: &mut Map, rng: &mut Rng, dist: &[i32]) {
    for _ in 0..600 {
        let Some(at) = m.random_tile(rng, |t| t == Tile::Wall) else {
            return;
        };
        let below = at + ivec2(0, 1);
        if m.tile(below) != Tile::Floor
            || !m.open(below)
            || dist[m.idx(below)] == i32::MAX
            || m.decor(at) != Decor::None
        {
            continue;
        }
        if m.in_hall(below) || m.in_closet(below) || m.secret_at(at).is_some() {
            continue;
        }
        // Two tiles side by side, or two deep, or just one.
        let (wide, deep) = match rng.range(0, 3) {
            0 => (2, 1),
            1 => (1, 2),
            _ => (1, 1),
        };
        let side = if rng.chance(0.5) { 1 } else { -1 };
        let cache: Vec<IVec2> =
            (0..deep).flat_map(|y| (0..wide).map(move |x| ivec2(at.x + x * side, at.y - 1 - y))).collect();
        let (lo, hi) = (cache.iter().fold(at, |a, &p| a.min(p)), cache.iter().fold(at, |a, &p| a.max(p)));
        let solid = (lo.y - 1..=hi.y).all(|y| {
            (lo.x - 1..=hi.x + 1).all(|x| {
                let q = ivec2(x, y);
                q.x > 0 && q.y > 0 && q.x < m.w - 1 && q.y < m.h - 1 && m.tile(q) == Tile::Wall
            })
        });
        if !solid {
            continue;
        }
        for &p in &cache {
            m.set(p, Tile::Floor);
        }
        m.secrets.push(Secret { pos: at, hits: 0, cache });
        return;
    }
}

/// Most short ways through a level can have, and how many steps each must save.
const SHORT_WAYS: usize = 3;
const SHORT_WAY_SAVES: i32 = 16;
/// The most tiles from a cracked wall to the open floor on its far side.
const SHORT_WAY_LONGEST: i32 = 7;

/// Cracks up to `SHORT_WAYS` walls that stand, two to seven tiles thick, between parts of the level a long walk apart,
/// so that breaking one through changes the lie of the floor. Like any cracked wall it is struck from the south; from
/// the far side it is the end of a short blind passage.
fn short_ways(m: &mut Map, rng: &mut Rng) {
    let mut spots: Vec<IVec2> = (0..m.tiles.len()).map(|i| m.pos(i)).filter(|&p| m.tile(p) == Tile::Wall).collect();
    for i in (1..spots.len()).rev() {
        spots.swap(i, rng.range(0, i as i32 + 1) as usize);
    }
    let up = ivec2(0, -1);
    let plain = |m: &Map, p: IVec2| m.tile(p) == Tile::Floor && m.open(p) && !m.in_hall(p) && !m.in_closet(p);
    let mut cut = 0;
    for at in spots {
        if cut == SHORT_WAYS {
            return;
        }
        let near = at - up;
        // How far up the next open ground is, with rock to either side all the way.
        let Some(thick) = (1..=SHORT_WAY_LONGEST + 1).find(|&k| m.tile(at + up * k) != Tile::Wall) else { continue };
        let far = at + up * thick;
        let crowded = m.secrets.iter().any(|s| (s.pos - at).abs().max_element() < 8)
            || [m.start, m.exit, m.rope].iter().any(|&q| (q - at).abs().max_element() < 5);
        if !(2..=SHORT_WAY_LONGEST).contains(&thick)
            || !plain(m, near)
            || !plain(m, far)
            || m.decor(at) != Decor::None
            || crowded
        {
            continue;
        }
        let sealed = (0..thick).all(|k| {
            let p = at + up * k;
            m.decor(p) == Decor::None && [-1, 1].iter().all(|&x| m.tile(p + ivec2(x, 0)) == Tile::Wall)
        });
        let walk = m.distances(near)[m.idx(far)];
        if !sealed || walk == i32::MAX || walk < thick + SHORT_WAY_SAVES {
            continue;
        }
        for k in 1..thick {
            m.set(at + up * k, Tile::Floor);
        }
        m.secrets.push(Secret { pos: at, hits: 0, cache: Vec::new() });
        cut += 1;
    }
}

/// Hangs doors in the doorways of some rooms. A room only gets them if every
/// way in is a plain one-tile gap in its wall, so a room with doors can only be
/// entered through them; one with a wider breach, or whose doorway would lead
/// straight into a monster closet or the Warden's hall, is left open.
fn hang_doors(m: &mut Map, rng: &mut Rng, doors: &Doors) {
    for (min, size) in m.rooms.clone() {
        if !rng.chance(doors.rooms) {
            continue;
        }
        let max = min + size - 1;
        let ring: Vec<IVec2> = (min.y - 1..=max.y + 1)
            .flat_map(|y| (min.x - 1..=max.x + 1).map(move |x| ivec2(x, y)))
            .filter(|&p| p.x < min.x || p.y < min.y || p.x > max.x || p.y > max.y)
            .collect();
        let hall = |p: IVec2| DIRS8.iter().chain(&[IVec2::ZERO]).any(|&d| m.in_hall(p + d));
        if ring.iter().any(|&p| hall(p)) {
            continue;
        }
        let mut doorways = Vec::new();
        let fits = ring.iter().filter(|&&p| m.tile(p).walkable()).all(|&p| {
            let out = ivec2(
                if p.x < min.x { -1 } else { (p.x > max.x) as i32 },
                if p.y < min.y { -1 } else { (p.y > max.y) as i32 },
            );
            if out.x != 0 && out.y != 0 {
                return false; // Open at a corner: no wall for a door to hang in.
            }
            let side = ivec2(out.y, out.x).abs();
            if m.tile(p + side) != Tile::Wall || m.tile(p - side) != Tile::Wall {
                return false; // Wider than one tile.
            }
            if m.tile(p + out) == Tile::Wall || m.tile(p - out) == Tile::Wall {
                return true; // A burial niche, not a way in.
            }
            let near_door = DIRS8.iter().any(|&d| matches!(m.tile(p + d), Tile::Door | Tile::OpenDoor));
            doorways.push(p);
            m.tile(p) == Tile::Floor && m.tile(p + out).walkable() && !m.in_closet(p + out) && !near_door
        });
        if !fits {
            continue;
        }
        for pos in doorways {
            m.set(pos, if rng.chance(doors.open) { Tile::OpenDoor } else { Tile::Door });
            let i = m.idx(pos);
            m.decor[i] = Decor::None;
            m.doors.push(Doorway { pos, tampered: false, closing: 0.0 });
        }
    }
}

/// How many braziers a level has, least and most.
const BRAZIERS: (i32, i32) = (2, 4);
/// Braziers stand at least this many tiles (each way) from the stairs and the
/// rope, and from each other.
const BRAZIER_ROOM: i32 = 4;
const BRAZIER_APART: i32 = 6;
/// Tiles either side of the straight way from the ladder to the stair that
/// count as on the way: a brazier there is no side trip.
const BRAZIER_OFF_ROUTE: i32 = 3;

/// Stands two to four cold braziers against the walls, mostly well off the
/// straight way from the ladder to the stair so that divers pass them by. Each
/// goes in a room on worked-stone levels, or a nook in the caves, and never
/// where it would cut the level in two or plug a passage. Skips quietly where nothing fits.
fn braziers(m: &mut Map, rng: &mut Rng) {
    let dist = m.distances(m.start);
    // The way a diver takes: from the stair back down the distance field.
    let route = m.route(&dist);
    let off_route = |p: IVec2| route.iter().all(|&r| (r - p).abs().max_element() > BRAZIER_OFF_ROUTE);
    if m.theme.def().signature.as_ref().is_some_and(|sig| sig.landing_brazier) {
        landing_brazier(m, rng);
    }
    let want = rng.range(BRAZIERS.0, BRAZIERS.1 + 1);
    for n in 0..want {
        // What can be reached with those before it in place.
        let dist = m.distances(m.start);
        // The first two are always a side trip if one can be had; the rest are as likely not.
        let side = n < 2 || rng.chance(0.5);
        // Failing that, anywhere that fits.
        'placed: for strict in [side, false] {
            for _ in 0..400 {
                let Some(p) = m.random_tile(rng, |t| t == Tile::Floor) else { break };
                let near = |q: IVec2, k: i32| (q - p).abs().max_element() < k;
                let in_room = |&(min, size): &(IVec2, IVec2)| p.cmpge(min).all() && p.cmplt(min + size).all();
                let spot = dist[m.idx(p)] != i32::MAX
                    && m.decor(p) == Decor::None
                    && !matches!(m.decor(p - ivec2(0, 1)), Decor::Banner | Decor::Shelf)
                    && !m.in_hall(p)
                    && !m.in_closet(p)
                    && (m.theme.is_cave() || m.rooms.iter().any(in_room))
                    && !near(m.start, BRAZIER_ROOM)
                    && !near(m.exit, BRAZIER_ROOM)
                    && !near(m.rope, BRAZIER_ROOM)
                    && !m.braziers.iter().any(|&b| near(b, BRAZIER_APART))
                    && DIRS8.iter().filter(|&&d| m.tile(p + d) == Tile::Wall).count() >= 3
                    && DIRS8.iter().all(|&d| !matches!(m.tile(p + d), Tile::Door | Tile::OpenDoor))
                    && m.secret_at(p - ivec2(0, 1)).is_none()
                    && !plugs(m, p);
                if !spot || (strict && !off_route(p)) {
                    continue;
                }
                let i = m.idx(p);
                m.decor[i] = Decor::BrazierCold;
                m.braziers.push(p);
                break 'placed;
            }
        }
    }
}

/// A seed made from where a level's stairs lie, for what is rolled apart from the run's stream.
fn layout_seed(map: &Map, depth: i32) -> u64 {
    [map.start, map.exit]
        .iter()
        .fold(depth as u64, |h, p| h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add((p.x * MAP_H + p.y) as u64))
}

/// Share of levels with a chest somewhere on them.
const CHEST_CHANCE: f32 = 0.4;
/// Tiles (each way) a chest keeps from the stairs and the rope, and from any brazier.
const CHEST_ROOM: i32 = 4;
const CHEST_CLEAR: i32 = 2;

/// Now and then stands a chest against a wall: in a hoarding creature's haunt for choice, else
/// off the straight way to the stair, so that it is a side trip. It never plugs a
/// way through, and it is skipped quietly where nothing fits.
fn chest(m: &mut Map, rng: &mut Rng) {
    if !rng.chance(CHEST_CHANCE) {
        return;
    }
    let dist = m.distances(m.start);
    let route = m.route(&dist);
    let mut spots: Vec<IVec2> = (0..m.tiles.len())
        .map(|i| m.pos(i))
        .filter(|&p| {
            let near = |q: IVec2, k: i32| (q - p).abs().max_element() < k;
            m.tile(p) == Tile::Floor
                && dist[m.idx(p)] != i32::MAX
                && m.decor(p) == Decor::None
                && !matches!(m.decor(p - ivec2(0, 1)), Decor::Banner | Decor::Shelf)
                && !m.in_hall(p)
                && !m.in_closet(p)
                && (m.theme.is_cave() || m.rooms.iter().any(|&(o, s)| p.cmpge(o).all() && p.cmplt(o + s).all()))
                && ![m.start, m.exit, m.rope].iter().any(|&q| near(q, CHEST_ROOM))
                && !m.braziers.iter().any(|&b| near(b, CHEST_CLEAR))
                && !m.secrets.iter().any(|s| near(s.pos, CHEST_CLEAR))
                && DIRS8.iter().filter(|&&d| m.tile(p + d) == Tile::Wall).count() >= 3
                && DIRS8.iter().all(|&d| !matches!(m.tile(p + d), Tile::Door | Tile::OpenDoor))
        })
        .collect();
    for i in (1..spots.len()).rev() {
        spots.swap(i, rng.range(0, i as i32 + 1) as usize);
    }
    // Stable, so the shuffle still decides among equals.
    spots.sort_by_key(|&p| {
        let hoard = m.haunt(p).is_some_and(|h| h.def().hoard);
        let on_route = route.iter().any(|&r| (r - p).abs().max_element() <= BRAZIER_OFF_ROUTE);
        (!hoard, on_route)
    });
    if let Some(p) = spots.into_iter().find(|&p| !plugs(m, p)) {
        m.set_decor(p, Decor::Chest);
    }
}

/// How far from the arrival point (each way) the landing's brazier stands: close enough to see
/// at once, far enough not to crowd the ladder.
const LANDING_BRAZIER: (i32, i32) = (3, 6);

/// Stands a cold brazier against a wall of the arrival room, in sight of the ladder, so that the
/// first thing a lamplighter can do is light something. Skips quietly where nothing fits.
fn landing_brazier(m: &mut Map, rng: &mut Rng) {
    let Some(&(min, size)) = m.rooms.first() else { return };
    for _ in 0..200 {
        let p = min + ivec2(rng.range(0, size.x), rng.range(0, size.y));
        let reach = (p - m.start).abs().max_element();
        let spot = m.tile(p) == Tile::Floor
            && m.decor(p) == Decor::None
            && (LANDING_BRAZIER.0..=LANDING_BRAZIER.1).contains(&reach)
            && !matches!(m.decor(p - ivec2(0, 1)), Decor::Banner | Decor::Shelf)
            && (p - m.rope).abs().max_element() >= LANDING_BRAZIER.0
            && DIRS8.iter().filter(|&&d| m.tile(p + d) == Tile::Wall).count() >= 3
            && DIRS8.iter().all(|&d| !matches!(m.tile(p + d), Tile::Door | Tile::OpenDoor))
            && m.secret_at(p - ivec2(0, 1)).is_none()
            && !plugs(m, p);
        if !spot {
            continue;
        }
        let i = m.idx(p);
        m.decor[i] = Decor::BrazierCold;
        m.braziers.push(p);
        return;
    }
}

/// Ember cracks keep at least this far (each way) from the stairs and the rope.
const EMBER_CLEAR: i32 = 5;

/// Cuts ember cracks into `share` of the floor, a theme's `embers`.
fn cracks(m: &mut Map, rng: &mut Rng, share: f32) {
    for i in 0..m.tiles.len() {
        let p = m.pos(i);
        let clear = [m.start, m.exit, m.rope].iter().all(|&q| (q - p).abs().max_element() >= EMBER_CLEAR);
        if m.tiles[i] == Tile::Floor && m.decor[i] == Decor::None && clear && rng.chance(share) {
            m.decor[i] = Decor::Embers;
        }
    }
}

/// Picks one of `options` by weight; the weights needn't sum to anything.
fn weighted<T: Copy>(rng: &mut Rng, options: &[(T, i32)]) -> T {
    let total: i32 = options.iter().map(|o| o.1).sum();
    let mut roll = rng.range(0, total);
    options
        .iter()
        .find(|o| {
            roll -= o.1;
            roll < 0
        })
        .unwrap_or(&options[0])
        .0
}

/// Dresses the level by its theme's recipe so rooms read apart, some of them as the
/// haunts of what lives down here, and scatters a little growth and fallen rock
/// through the caves, with a few lairs among it. Purely for show.
fn furnish(m: &mut Map, rng: &mut Rng) {
    if let Some(share) = m.theme.def().embers {
        cracks(m, rng, share);
    }
    match m.theme.def().furnish {
        Furnish::Nothing => {}
        Furnish::Ground { min_walls, scatter, ref lairs } => {
            for i in 0..m.tiles.len() {
                let p = m.pos(i);
                let walls = DIRS8.iter().filter(|&&d| m.tile(p + d) == Tile::Wall).count();
                if m.tiles[i] != Tile::Floor || walls < min_walls {
                    continue;
                }
                if let Some(&(decor, _)) = scatter.iter().find(|&&(_, chance)| rng.chance(chance)) {
                    m.decor[i] = decor;
                }
            }
            if let Some(lairs) = lairs {
                lay_lairs(m, rng, lairs);
            }
        }
        Furnish::Rooms { styles, .. } => {
            let landing = m.theme.def().signature.as_ref().map(|sig| sig.landing);
            // Dealt like a deck, so that one floor's rooms are as unlike each other as they can be.
            let mut deck: Vec<(Style, i32)> = Vec::new();
            for (n, (min, size)) in m.rooms.clone().into_iter().enumerate() {
                // The arrival room has its theme's own look, if it has one.
                if let (0, Some(landing)) = (n, landing) {
                    lay_parts(m, rng, landing.parts, min, size);
                    continue;
                }
                if deck.iter().all(|card| card.1 == 0) {
                    deck = styles.to_vec();
                }
                let card = weighted(rng, &(0..deck.len()).map(|n| (n, deck[n].1)).collect::<Vec<_>>());
                deck[card].1 -= 1;
                match deck[card].0 {
                    Style::Dress(dressing) => lay_parts(m, rng, dressing.parts, min, size),
                    // A room the boss's hall swallowed may have nowhere left to dress.
                    Style::Haunt(haunt) => {
                        if dress_haunt(m, rng, min, size, haunt) {
                            m.haunts.push((min, size, haunt));
                        }
                    }
                }
            }
        }
    }
}

/// Marks out a few lairs in open ground, well apart and away from the arrival
/// point, and furnishes each as some creature's haunt.
fn lay_lairs(m: &mut Map, rng: &mut Rng, lairs: &Lairs) {
    let dist = m.distances(m.start);
    let reach = IVec2::splat(lairs.reach);
    let mut centres: Vec<IVec2> = Vec::new();
    for _ in 0..rng.range(lairs.count.0, lairs.count.1) {
        let spot = (0..60).find_map(|_| {
            let p = m.random_tile(rng, |t| t == Tile::Floor)?;
            let far = dist[m.idx(p)] != i32::MAX && dist[m.idx(p)] >= lairs.far;
            let apart = centres.iter().all(|c| (*c - p).abs().max_element() > lairs.reach * 2);
            (far && apart && !m.in_hall(p) && !m.in_closet(p)).then_some(p)
        });
        let Some(c) = spot else { break };
        centres.push(c);
        let min = (c - reach).max(IVec2::ONE);
        let size = (c + reach + 1).min(ivec2(m.w - 1, m.h - 1)) - min;
        let haunt = weighted(rng, lairs.kinds);
        if dress_haunt(m, rng, min, size, haunt) {
            m.haunts.push((min, size, haunt));
        }
    }
}

/// Furnishes the area `min..min + size` as `haunt`'s. A room is laid out along
/// its walls; a lair or closet is strewn. Only bare floor is furnished. Returns
/// whether anything was placed.
pub fn dress_haunt(m: &mut Map, rng: &mut Rng, min: IVec2, size: IVec2, haunt: Haunt) -> bool {
    let furnished = |m: &Map| {
        (min.y - 1..min.y + size.y)
            .flat_map(|y| (min.x..min.x + size.x).map(move |x| ivec2(x, y)))
            .filter(|&p| m.decor(p) != Decor::None)
            .count()
    };
    let before = furnished(m);
    let room = m.rooms.contains(&(min, size));
    // The dice are rolled for every haunt in a room, whatever it is, so that levels made
    // before haunts differed keep their shape.
    let graves = match m.theme.def().furnish {
        Furnish::Rooms { graves, .. } => room && rng.chance(graves),
        _ => false,
    };
    let HauntDef { graves: grave_parts, in_room, in_lair, always, .. } = *haunt.def();
    if graves && !grave_parts.is_empty() {
        lay_parts(m, rng, grave_parts, min, size);
    } else {
        lay_parts(m, rng, if room { in_room } else { in_lair }, min, size);
        lay_parts(m, rng, always, min, size);
    }
    furnished(m) > before
}

/// The tiles a rug can lie on in the room `min..=max`, down the row (`along` is X) or column (`along` is Y) with the
/// longest clear run, and of those the one nearest its middle. It stops a tile short of the walls and never passes
/// under a pillar. A row just north of pillars is a last resort: they rise in front of it.
fn clear_lane(m: &Map, min: IVec2, max: IVec2, along: IVec2) -> Vec<IVec2> {
    let across = IVec2::ONE - along;
    let (first, last) = (min.dot(across) + 1, max.dot(across) - 1);
    let mid = (first + last + 1) / 2;
    let at = |lane: i32, k: i32| along * k + across * lane;
    let run = |lane: i32| {
        let (mut best, mut from) = ((0, 0), min.dot(along));
        for k in min.dot(along)..=max.dot(along) + 1 {
            if k > max.dot(along) || m.tile(at(lane, k)) == Tile::Wall {
                if k - from > best.1 - best.0 {
                    best = (from, k);
                }
                from = k + 1;
            }
        }
        (best.0 + 1, best.1 - 1)
    };
    let hidden = |lane: i32, (from, to): (i32, i32)| {
        along == IVec2::X && lane < last && (from..to).any(|k| m.tile(at(lane + 1, k)) == Tile::Wall)
    };
    (first..=last)
        .map(|lane| (lane, run(lane)))
        .filter(|&(_, (from, to))| to > from)
        .min_by_key(|&(lane, run)| (hidden(lane, run), run.0 - run.1, (lane - mid).abs(), -lane))
        .map(|(lane, (from, to))| (from..to).map(|k| at(lane, k)).collect())
        .unwrap_or_default()
}

/// The floor nearest a corner of the room `min..min + size`, or the middle of its top wall, on the straight way from
/// there to the middle of the room.
fn tucked(m: &Map, min: IVec2, size: IVec2, corner: Corner) -> IVec2 {
    let (max, mid) = (min + size - 1, min + size / 2);
    let from = match corner {
        Corner::TopLeft => min,
        Corner::TopRight => ivec2(max.x, min.y),
        Corner::BottomLeft => ivec2(min.x, max.y),
        Corner::BottomRight => max,
        Corner::TopMiddle => ivec2(mid.x, min.y),
    };
    let steps = (mid - from).abs().max_element().max(1);
    let way = (mid - from).as_vec2() / steps as f32;
    (0..=steps).map(|k| from + (way * k as f32).round().as_ivec2()).find(|&p| m.tile(p) != Tile::Wall).unwrap_or(mid)
}

/// Where something hung on the north wall of a room goes in column `x`: the first wall above floor from the top.
fn top_wall(m: &Map, min: IVec2, size: IVec2, x: i32) -> IVec2 {
    let floor = (min.y..min.y + size.y).find(|&y| m.tile(ivec2(x, y)) != Tile::Wall).unwrap_or(min.y);
    ivec2(x, floor - 1)
}

/// Furnishes the area `min..min + size` with `parts`.
fn lay_parts(m: &mut Map, rng: &mut Rng, parts: &[Part], min: IVec2, size: IVec2) {
    let max = min + size - 1;
    let mid = min + size / 2;
    let area = size.x * size.y;
    for part in parts {
        match *part {
            Part::Runner(decor) => {
                for p in clear_lane(m, min, max, IVec2::X) {
                    put(m, p, decor);
                }
            }
            Part::Column { decor, min_room } => {
                if size.x >= min_room.0 && size.y >= min_room.1 {
                    for p in clear_lane(m, min, max, IVec2::Y) {
                        put(m, p, decor);
                    }
                }
            }
            Part::Grid { decor, step } => {
                for y in (min.y + 1..max.y).step_by(step) {
                    for x in (min.x + 1..max.x).step_by(step) {
                        put(m, ivec2(x, y), decor);
                    }
                }
            }
            Part::Graves { plain, carved } => {
                for y in (min.y + 1..max.y).step_by(2) {
                    for x in (min.x + 1..max.x).step_by(2) {
                        put(m, ivec2(x, y), if (x * 7 + y * 3) % 5 < 2 { carved } else { plain });
                    }
                }
            }
            Part::At { decor, corner } => {
                put(m, tucked(m, min, size, corner), decor);
            }
            Part::Ranks { decor, step } => {
                for y in (min.y + 2..max.y).step_by(step.1 as usize) {
                    for x in min.x + 1..max.x {
                        // Counted from the middle, so that both sides of the way up it match.
                        let off = (x - mid.x).abs();
                        if off > 0 && (off - 1) % step.0 == step.0 - 1 {
                            put(m, ivec2(x, y), decor);
                        }
                    }
                }
            }
            Part::Walls { decor, step } => {
                for x in (min.x + 1..max.x).step_by(step as usize) {
                    let column = || (min.y..=max.y).map(move |y| ivec2(x, y));
                    let ends =
                        [column().find(|&p| m.tile(p) == Tile::Floor), column().rfind(|&p| m.tile(p) == Tile::Floor)];
                    for p in ends.into_iter().flatten() {
                        put(m, p, decor);
                    }
                }
            }
            Part::Hang { decor, along, min_width } => {
                if size.x < min_width {
                    continue;
                }
                let spot = |m: &Map, x: i32| top_wall(m, min, size, x);
                match along {
                    Along::Middle => hang(m, spot(m, mid.x), decor),
                    Along::Quarters => {
                        hang(m, spot(m, min.x + size.x / 4), decor);
                        hang(m, spot(m, max.x - size.x / 4), decor);
                    }
                    Along::Alternate => {
                        for x in (min.x..=max.x).filter(|x| (x - min.x) % 2 == 1) {
                            hang(m, spot(m, x), decor);
                        }
                    }
                }
            }
            Part::Scatter { decor, count } => {
                for _ in 0..rng.range(count.0, count.1) {
                    put(m, min + ivec2(rng.range(0, size.x), rng.range(0, size.y)), decor);
                }
            }
            Part::Strew { decor, base, per, cap, by_wall } => {
                let mut n = base + if per > 0 { area / per } else { 0 };
                if cap > 0 {
                    n = n.min(cap);
                }
                strew(m, rng, min, size, decor, n, by_wall);
            }
        }
    }
}

/// Lays up to `n` of `d` on bare floor at random in the area `min..min + size`,
/// if `by_wall` only where a wall is beside it.
fn strew(m: &mut Map, rng: &mut Rng, min: IVec2, size: IVec2, d: Decor, n: i32, by_wall: bool) {
    let mut left = n;
    for _ in 0..n * 12 {
        if left <= 0 {
            return;
        }
        let p = min + ivec2(rng.range(0, size.x), rng.range(0, size.y));
        let walled = DIRS8[..4].iter().any(|&dir| m.tile(p + dir) == Tile::Wall);
        if m.decor(p) == Decor::None && m.tile(p) == Tile::Floor && (walled || !by_wall) && !m.in_hall(p) {
            put(m, p, d);
            left -= 1;
        }
    }
}

/// Whether something standing at `p` would plug a way through: a hallway, a doorway or the mouth of a room, a
/// closet or a niche. It plugs nothing if everyone who could have crossed `p` can still step round it, that is, if
/// the open tiles beside it are all joined through those at its corners. Nothing is ever cut off then, and nobody
/// is sent the long way round either.
fn plugs(m: &Map, p: IVec2) -> bool {
    // Nor may anything stand in the blind way behind a cracked wall: it is a passage as soon as the wall is down.
    let behind = |s: &Secret| s.pos.x == p.x && (p.y..s.pos.y).all(|y| m.tile(ivec2(p.x, y)) != Tile::Wall);
    if m.secrets.iter().any(|s| s.cache.is_empty() && p.y < s.pos.y && s.pos.y - p.y <= SHORT_WAY_LONGEST && behind(s))
    {
        return true;
    }
    // The eight tiles round `p` in order, each a straight step from the next.
    const RING: [IVec2; 8] =
        [ivec2(0, -1), ivec2(1, -1), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1), ivec2(-1, 1), ivec2(-1, 0), ivec2(-1, -1)];
    let open = RING.map(|d| m.tile(p + d).passable() && !m.decor(p + d).blocks());
    let sides = (0..8).step_by(2).filter(|&k| open[k]).count();
    // Neighbouring sides joined by an open corner. Four such joins make a full ring, of which one is spare.
    let joins = (0..8).step_by(2).filter(|&k| open[k] && open[k + 1] && open[(k + 2) % 8]).count();
    sides > joins + 1
}

/// Lays floor decor on bare floor outside the boss's hall.
fn put(m: &mut Map, p: IVec2, d: Decor) {
    if m.tile(p) == Tile::Floor && m.decor(p) == Decor::None && !m.in_hall(p) {
        let i = m.idx(p);
        if d.blocks() {
            // Furniture keeps clear of the ladder, the rope and the stair, and stands where everyone can step round it.
            if [m.start, m.rope, m.exit].iter().any(|&q| (q - p).abs().max_element() <= 1) {
                return;
            }
            // A closet's few tiles are for the pack that lies in wait there.
            if m.in_closet(p) || plugs(m, p) {
                return;
            }
            // Two pieces corner to corner would make a wall between them.
            if DIRS8.iter().any(|&d| d.x * d.y != 0 && m.decor(p + d).blocks()) {
                return;
            }
        }
        m.decor[i] = d;
    }
}

/// Hangs wall decor on the face of the wall at `p`, if it is one.
fn hang(m: &mut Map, p: IVec2, d: Decor) {
    if m.tile(p) == Tile::Wall && m.tile(p + ivec2(0, 1)) == Tile::Floor && !m.in_hall(p + ivec2(0, 1)) {
        let i = m.idx(p);
        m.decor[i] = d;
    }
}

/// Scatters moss over a room.
fn moss(m: &mut Map, rng: &mut Rng, min: IVec2, size: IVec2) {
    for _ in 0..size.x * size.y / 3 {
        let p = min + ivec2(rng.range(0, size.x), rng.range(0, size.y));
        if m.tile(p) == Tile::Floor {
            m.set(p, Tile::Grass);
        }
    }
}

/// Burial niches: one-tile alcoves cut into room walls. A niche is only cut
/// where solid wall surrounds it, so it never opens into another space.
fn niches(m: &mut Map, rng: &mut Rng, rooms: &[(IVec2, IVec2)], chance: f32) {
    for &(min, size) in rooms {
        let mut spots = Vec::new();
        for x in min.x..min.x + size.x {
            spots.push((ivec2(x, min.y - 1), ivec2(0, -1)));
            spots.push((ivec2(x, min.y + size.y), ivec2(0, 1)));
        }
        for y in min.y..min.y + size.y {
            spots.push((ivec2(min.x - 1, y), ivec2(-1, 0)));
            spots.push((ivec2(min.x + size.x, y), ivec2(1, 0)));
        }
        for (p, out) in spots {
            let side = ivec2(out.y, out.x);
            let solid = [p + out, p + side, p - side, p + out + side, p + out - side].iter().all(|&q| {
                m.in_bounds(q) && q.x > 0 && q.y > 0 && q.x < m.w - 1 && q.y < m.h - 1 && m.tile(q) == Tile::Wall
            });
            if m.tile(p) == Tile::Wall
                && m.tile(p - out) == Tile::Floor
                && solid
                && (p.x + p.y) % 2 == 0
                && rng.chance(chance)
            {
                m.set(p, Tile::Floor);
            }
        }
    }
}

impl Map {
    /// Where a niche could be cut in the top wall of a room so that the lamplighter sees into it, and its name on the
    /// wall above: at least `away` steps from the ladder by `dist`, in no particular order.
    pub fn niche_spots(&self, dist: &[i32], away: i32, rng: &mut Rng) -> Vec<IVec2> {
        let mut spots = Vec::new();
        for &(min, size) in &self.rooms {
            for x in min.x..min.x + size.x {
                let p = ivec2(x, min.y - 1);
                let front = p + ivec2(0, 1);
                // Rock all round but for the way in, and rock enough above for the wall to have a face.
                let solid = [ivec2(-1, 0), ivec2(1, 0), ivec2(-1, -1), ivec2(0, -1), ivec2(1, -1), ivec2(0, -2)]
                    .iter()
                    .all(|&d| self.in_bounds(p + d) && self.tile(p + d) == Tile::Wall && !self.guarded(p + d));
                let roomy = [ivec2(-1, 0), ivec2(0, 0), ivec2(1, 0)].iter().all(|&d| self.open(front + d))
                    && self.tile(front) == Tile::Floor;
                let far = self.in_bounds(front) && dist[self.idx(front)] >= away && dist[self.idx(front)] != i32::MAX;
                let clear = [self.start, self.rope, self.exit].iter().all(|&q| (q - p).abs().max_element() > 3);
                if self.tile(p) == Tile::Wall
                    && self.decor(p) == Decor::None
                    && !self.guarded(p)
                    && solid
                    && roomy
                    && far
                    && clear
                    && !self.in_hall(front)
                    && !self.in_closet(front)
                {
                    spots.push(p);
                }
            }
        }
        for i in (1..spots.len()).rev() {
            spots.swap(i, rng.range(0, i as i32 + 1) as usize);
        }
        spots
    }

    /// Whether the wall at `p` hides something: a cracked one, one with a pack behind it, or the caches and closets
    /// themselves.
    fn guarded(&self, p: IVec2) -> bool {
        self.secrets.iter().any(|s| s.pos == p || s.cache.contains(&p))
            || self.ambushes.iter().any(|a| a.wall.contains(&p))
            || self.in_closet(p)
    }

    /// Cuts the niche at `p`, a slab in it and a name in the wall above.
    pub fn cut_niche(&mut self, p: IVec2) {
        self.set(p, Tile::Floor);
        self.set_decor(p, Decor::Slab);
        self.set_decor(p - ivec2(0, 1), Decor::NameStone);
    }
}

/// Points nearer than this are joined directly even where passages wind: a crooked way there is only a longer one.
const STRAIGHT: i32 = 16;

/// Corridor between two points: one L-bend, or a crooked chain of them.
fn corridor(m: &mut Map, rng: &mut Rng, a: IVec2, b: IVec2, winding: bool) {
    if !winding || (a - b).abs().element_sum() < STRAIGHT {
        tunnel(m, rng, a, b, REUSE);
        return;
    }
    let mut from = a;
    for _ in 0..rng.range(1, 3) {
        let jitter = ivec2(rng.range(-8, 9), rng.range(-6, 7));
        let mid = ((from + b) / 2 + jitter).clamp(ivec2(1, 1), ivec2(m.w - 2, m.h - 2));
        tunnel(m, rng, from, mid, REUSE);
        from = mid;
    }
    tunnel(m, rng, from, b, REUSE);
}

/// What a corridor pays for each tile of open ground it runs along, where fresh rock costs five or more: little, so
/// that it joins those already dug, or more than rock, so that it makes a way of its own.
const REUSE: i32 = 2;
const APART: i32 = 12;

/// Digs a corridor from `a` to `b` along the cheapest path. Open ground costs
/// `reuse` a tile, while rock beside open ground costs
/// far more, so a corridor joins or crosses those already dug rather than
/// running alongside them or along a room's wall. Turns cost a little, so it
/// runs straight where it can.
fn tunnel(m: &mut Map, rng: &mut Rng, a: IVec2, b: IVec2, reuse: i32) {
    let open = |p: IVec2| m.tile(p) != Tile::Wall;
    let cost: Vec<i32> = (0..m.tiles.len())
        .map(|i| {
            let p = m.pos(i);
            if p.x < 1 || p.y < 1 || p.x > m.w - 2 || p.y > m.h - 2 {
                return i32::MAX;
            }
            if open(p) {
                return reuse;
            }
            let beside = DIRS8.iter().filter(|&&d| open(p + d)).count() as i32;
            let near = DIRS8[..4].iter().filter(|&&d| open(p + d * 2)).count() as i32;
            5 + rng.range(0, 3) + beside * 30 + near * 6
        })
        .collect();
    // Dijkstra over (tile, heading), so turns can be charged for.
    let node = |p: IVec2, dir: usize| m.idx(p) * 4 + dir;
    let mut best = vec![i32::MAX; m.tiles.len() * 4];
    let mut came = vec![usize::MAX; m.tiles.len() * 4];
    let mut heap = BinaryHeap::new();
    for dir in 0..4 {
        best[node(a, dir)] = 0;
        heap.push(Reverse((0, node(a, dir))));
    }
    let mut end = None;
    while let Some(Reverse((c, n))) = heap.pop() {
        if c > best[n] {
            continue;
        }
        let (p, dir) = (m.pos(n / 4), n % 4);
        if p == b {
            end = Some(n);
            break;
        }
        for (next_dir, &d) in DIRS8[..4].iter().enumerate() {
            let q = p + d;
            if !m.in_bounds(q) || cost[m.idx(q)] == i32::MAX {
                continue;
            }
            let turn = if next_dir == dir { 0 } else { 4 };
            let nc = c + cost[m.idx(q)] + turn;
            let k = node(q, next_dir);
            if nc < best[k] {
                best[k] = nc;
                came[k] = n;
                heap.push(Reverse((nc, k)));
            }
        }
    }
    let mut n = end.expect("the map interior is always connected for digging");
    loop {
        let p = m.pos(n / 4);
        if m.tile(p) == Tile::Wall {
            m.set(p, Tile::Floor);
        }
        if came[n] == usize::MAX {
            break;
        }
        n = came[n];
    }
}

/// Count of walls (or out-of-bounds cells) in the square of radius `r` around (x, y).
fn walls_around(tiles: &[Tile], x: i32, y: i32, r: i32) -> i32 {
    let mut n = 0;
    for yy in y - r..=y + r {
        for xx in x - r..=x + r {
            if xx < 0 || yy < 0 || xx >= MAP_W || yy >= MAP_H || tiles[(yy * MAP_W + xx) as usize] == Tile::Wall {
                n += 1;
            }
        }
    }
    n
}

/// Fills every open region except the largest; returns the largest region's size.
fn keep_largest_region(m: &mut Map) -> usize {
    let mut label = vec![usize::MAX; m.tiles.len()];
    let mut sizes = Vec::new();
    for start in 0..m.tiles.len() {
        if m.tiles[start] == Tile::Wall || label[start] != usize::MAX {
            continue;
        }
        let id = sizes.len();
        let mut size = 0;
        let mut stack = vec![start];
        label[start] = id;
        while let Some(i) = stack.pop() {
            size += 1;
            let p = m.pos(i);
            for d in &DIRS8[..4] {
                let n = p + *d;
                if m.tile(n) != Tile::Wall {
                    let j = m.idx(n);
                    if label[j] == usize::MAX {
                        label[j] = id;
                        stack.push(j);
                    }
                }
            }
        }
        sizes.push(size);
    }
    let Some((best, &best_size)) = sizes.iter().enumerate().max_by_key(|&(_, s)| *s) else {
        return 0;
    };
    for (tile, &l) in m.tiles.iter_mut().zip(&label) {
        if *tile != Tile::Wall && l != best {
            *tile = Tile::Wall;
        }
    }
    best_size
}

/// Random walk that paints `tile` over floor, producing organic patches.
fn drunk_blob(m: &mut Map, rng: &mut Rng, tile: Tile, steps: (i32, i32)) {
    let steps = rng.range(steps.0, steps.1);
    let Some(mut p) = m.random_tile(rng, |t| t == Tile::Floor) else {
        return;
    };
    for _ in 0..steps {
        if m.tile(p) == Tile::Floor {
            m.set(p, tile);
        }
        let n = p + DIRS8[rng.range(0, 4) as usize];
        if m.tile(n).walkable() {
            p = n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_is_fully_connected_with_distant_stairs() {
        for seed in 0..25 {
            let mut rng = Rng::new(seed);
            for depth in 1..=12 {
                let m = generate(depth, &mut rng);
                assert!(m.tile(m.start).walkable(), "seed {seed} depth {depth}: bad start");
                let dist = m.distances(m.start);
                let stairs = m.tiles.iter().position(|&t| t == Tile::Stairs).expect("stairs placed");
                assert!(dist[stairs] >= 10, "seed {seed} depth {depth}: stairs too close");
                let sealed = |p: IVec2| m.walled_up(p) || m.secrets.iter().any(|s| s.cache.contains(&p));
                for (i, t) in m.tiles.iter().enumerate() {
                    assert!(
                        !t.walkable() || m.decor[i].blocks() || dist[i] != i32::MAX || sealed(m.pos(i)),
                        "seed {seed} depth {depth}: unreachable tile at {:?}",
                        m.pos(i)
                    );
                }
            }
        }
    }

    #[test]
    fn nothing_solid_plugs_a_passage() {
        let mut solid = 0;
        for seed in 0..40 {
            let mut rng = Rng::new(seed);
            for depth in 1..=12 {
                let m = generate(depth, &mut rng);
                for p in (0..m.tiles.len()).map(|i| m.pos(i)).filter(|&p| m.decor(p).blocks()) {
                    solid += 1;
                    let ways: Vec<IVec2> = DIRS8.iter().map(|&d| p + d).filter(|&q| m.can_path(q, p - q)).collect();
                    assert!(ways.is_empty(), "seed {seed} depth {depth}: {:?} can be walked onto", m.decor(p));
                    // Everyone beside it can get to its other sides without leaving its surroundings.
                    let sides: Vec<IVec2> =
                        DIRS8.iter().filter(|d| d.x == 0 || d.y == 0).map(|&d| p + d).filter(|&q| m.open(q)).collect();
                    let Some(&first) = sides.first() else { continue };
                    let mut seen = vec![first];
                    let mut next = 0;
                    while next < seen.len() {
                        let at = seen[next];
                        next += 1;
                        for q in DIRS8.iter().filter(|&&d| m.can_path(at, d)).map(|&d| at + d) {
                            if (q - p).abs().max_element() <= 3 && !seen.contains(&q) {
                                seen.push(q);
                            }
                        }
                    }
                    assert!(
                        sides.iter().all(|q| seen.contains(q)),
                        "seed {seed} depth {depth}: {:?} plugs the way at {p}",
                        m.decor(p)
                    );
                }
                for s in &m.secrets {
                    assert!(m.open(s.pos + ivec2(0, 1)), "seed {seed} depth {depth}: a cracked wall is blocked");
                }
            }
        }
        assert!(solid > 1000, "only {solid} solid props");
    }

    #[test]
    fn rugs_lie_the_way_they_run() {
        let (mut across, mut down) = (0, 0);
        for seed in 0..40 {
            let mut rng = Rng::new(seed);
            for depth in 0..=12 {
                let m = generate(depth, &mut rng);
                let rug = |p: IVec2| matches!(m.decor(p), Decor::Rug | Decor::RugDown);
                for p in (0..m.tiles.len()).map(|i| m.pos(i)).filter(|&p| rug(p)) {
                    let beside = rug(p - IVec2::X) || rug(p + IVec2::X);
                    let above = rug(p - IVec2::Y) || rug(p + IVec2::Y);
                    let at = format!("seed {seed} depth {depth}: {:?} at {p}", m.decor(p));
                    match (beside, above) {
                        (true, false) => assert_eq!(m.decor(p), Decor::Rug, "{at}"),
                        (false, true) => assert_eq!(m.decor(p), Decor::RugDown, "{at}"),
                        _ => {}
                    }
                    across += usize::from(beside);
                    down += usize::from(above);
                }
            }
        }
        assert!(across > 0 && down > 0, "{across} across, {down} down");
    }

    #[test]
    fn rugs_keep_clear_of_pillars() {
        let mut laid = 0;
        for seed in 0..60 {
            let mut rng = Rng::new(seed);
            for depth in 1..=4 {
                let m = generate(depth, &mut rng);
                for &(min, size) in &m.rooms {
                    let inside = |p: IVec2| p.cmpgt(min).all() && p.cmplt(min + size - 1).all();
                    for y in min.y + 1..min.y + size.y - 1 {
                        for p in (min.x + 1..min.x + size.x - 1).map(|x| ivec2(x, y)) {
                            let way = match m.decor(p) {
                                Decor::Rug => IVec2::X,
                                Decor::RugDown => IVec2::Y,
                                _ => continue,
                            };
                            laid += 1;
                            for q in [p - way, p + way].into_iter().filter(|&q| inside(q)) {
                                assert_ne!(m.tile(q), Tile::Wall, "seed {seed} depth {depth}: a rug runs under {q}");
                            }
                        }
                    }
                }
            }
        }
        assert!(laid > 100, "only {laid} tiles of rug");
    }

    #[test]
    fn the_stair_sinks_into_a_well_that_blocks_no_way() {
        let (mut wells, mut floors) = (0, 0);
        for seed in 0..40 {
            let mut rng = Rng::new(seed);
            for depth in 0..=12 {
                let m = generate(depth, &mut rng);
                floors += 1;
                assert!(
                    DIRS8.iter().any(|&d| m.can_path(m.exit, d)),
                    "seed {seed} depth {depth}: the stair is shut in"
                );
                let Some(d) = m.stair_way() else { continue };
                wells += 1;
                assert_eq!(m.tiles.iter().filter(|&&t| t == Tile::Stairwell).count(), 1);
                assert!(
                    [-d, d.perp(), -d.perp()].iter().any(|&e| m.open(m.exit + e)),
                    "seed {seed} depth {depth}: no way onto the stair"
                );
                assert!(!plugs(&m, m.exit + d), "seed {seed} depth {depth}: the well plugs a way");
            }
        }
        assert!(wells * 20 >= floors * 17, "only {wells} of {floors} stairs have a well");
    }

    #[test]
    fn a_prop_plugs_a_hallway_but_not_a_room() {
        let mut m = Map::filled_sized(12, 9, Theme::for_depth(1));
        fill(&mut m, ivec2(1, 1), ivec2(4, 7), Tile::Floor);
        fill(&mut m, ivec2(5, 4), ivec2(10, 4), Tile::Floor);
        assert!(plugs(&m, ivec2(7, 4)), "the middle of a hallway");
        assert!(plugs(&m, ivec2(4, 4)), "a hallway's mouth");
        for p in [ivec2(1, 1), ivec2(1, 4), ivec2(2, 4), ivec2(10, 4)] {
            assert!(!plugs(&m, p), "a corner, a wall, open floor or a dead end at {p}");
        }
        // Two abreast fill a hall between them, though either alone leaves room.
        fill(&mut m, ivec2(5, 5), ivec2(10, 5), Tile::Floor);
        assert!(!plugs(&m, ivec2(7, 4)));
        m.set_decor(ivec2(7, 5), Decor::Boulder);
        assert!(plugs(&m, ivec2(7, 4)));
    }

    #[test]
    fn the_abbey_walls_stand_whole_but_for_the_road_in() {
        let (abbey, nave, road) = (&TOWN.abbey, &TOWN.nave, &TOWN.lanes[0]);
        for seed in 0..60 {
            let m = generate(0, &mut Rng::new(seed));
            for y in abbey.min.y..=abbey.max.y {
                for x in abbey.min.x..=abbey.max.x {
                    let p = ivec2(x, y);
                    let inside = p.cmpge(nave.min).all() && p.cmple(nave.max).all();
                    let on_road = p.cmpge(road.min).all() && p.cmple(road.max).all();
                    if !inside && !on_road {
                        assert_eq!(m.tile(p), Tile::Wall, "seed {seed}: a hole in the abbey wall at {p}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_abbey_stair_lies_behind_the_altar() {
        let m = generate(0, &mut Rng::new(1));
        let altar = m.pos(m.decor.iter().position(|&d| d == Decor::Altar).expect("an altar"));
        assert!(altar.x == m.exit.x && altar.y > m.exit.y, "altar at {altar}, stair at {}", m.exit);
    }

    /// Share of levels (over many seeds and every theme) whose stairs lie across the map.
    #[test]
    fn most_levels_put_the_stairs_across_the_map_from_the_ladder() {
        let (mut across, mut total) = (0, 0);
        for seed in 0..60 {
            let mut rng = Rng::new(seed);
            for depth in 1..=12 {
                let m = generate(depth, &mut rng);
                let centre = vec2(MAP_W as f32, MAP_H as f32) / 2.0;
                let (a, b) = (m.start.as_vec2() - centre, m.exit.as_vec2() - centre);
                let span = (m.exit - m.start).as_vec2().length() / centre.length() / 2.0;
                total += 1;
                across += (a.normalize_or_zero().dot(b.normalize_or_zero()) < -0.5 && span > 0.5) as i32;
            }
        }
        let share = across as f32 / total as f32;
        assert!(share > 0.75, "only {share:.2} of levels put the stairs across the map");
        assert!(share < 0.97, "{share:.2} of levels put the stairs across the map: none keep the old placement");
    }

    #[test]
    fn the_undercroft_has_a_furnished_landing_with_a_brazier_in_sight() {
        for seed in 0..40 {
            let m = generate(1, &mut Rng::new(seed));
            let (min, size) = m.rooms[0];
            let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
            let furnished = (0..size.y)
                .flat_map(|y| (0..size.x).map(move |x| min + ivec2(x, y)))
                .filter(|&p| m.decor(p) != Decor::None)
                .count();
            assert!(furnished >= 5, "seed {seed}: a bare landing ({furnished} props)");
            let near: Vec<IVec2> = m.braziers.iter().copied().filter(|&b| inside(b)).collect();
            assert!(!near.is_empty(), "seed {seed}: no brazier in the landing");
            let sighted =
                |b: &IVec2| (LANDING_BRAZIER.0..=LANDING_BRAZIER.1).contains(&(*b - m.start).abs().max_element());
            assert!(near.iter().any(sighted), "seed {seed}: no brazier near the ladder");
            // The ladder, the rope and the stair stay clear of furniture, and all are reachable.
            let dist = m.distances(m.start);
            for q in [m.rope, m.exit] {
                assert_ne!(dist[m.idx(q)], i32::MAX, "seed {seed}");
            }
            for d in DIRS8 {
                for q in [m.start, m.rope, m.exit] {
                    assert!(!m.decor(q + d).blocks(), "seed {seed}: furniture beside a way in or out");
                }
            }
        }
    }

    #[test]
    fn only_themes_with_a_stash_cut_one() {
        for depth in 1..=12 {
            for seed in 0..10 {
                let m = generate(depth, &mut Rng::new(seed));
                let wants = m.theme.def().signature.as_ref().is_some_and(|sig| sig.stash.is_some());
                assert_eq!(m.stashed.is_some(), wants, "seed {seed} depth {depth}");
                if let Some(n) = m.stashed {
                    let (_, size) = m.closets[n];
                    assert!(size.x * size.y >= 6, "seed {seed}: a cramped larder");
                }
            }
        }
    }

    #[test]
    fn some_levels_hold_a_chest_that_can_be_reached_and_shuts_nothing_off() {
        let (mut chests, mut hoarded, mut levels) = (0, 0, 0);
        for seed in 0..40 {
            for depth in 1..=12 {
                let m = generate(depth, &mut Rng::new(seed));
                levels += 1;
                let here: Vec<IVec2> =
                    (0..m.decor.len()).filter(|&i| m.decor[i] == Decor::Chest).map(|i| m.pos(i)).collect();
                assert!(here.len() <= 1, "seed {seed} depth {depth}: {} chests", here.len());
                let Some(&c) = here.first() else { continue };
                chests += 1;
                hoarded += m.haunt(c).is_some_and(|h| h.def().hoard) as i32;
                assert!(!m.open(c), "a chest is in the way");
                let dist = m.distances(m.start);
                assert!(DIRS8.iter().any(|&d| m.open(c + d) && dist[m.idx(c + d)] != i32::MAX), "out of reach");
                assert!(dist[m.idx(m.exit)] != i32::MAX && dist[m.idx(m.rope)] != i32::MAX);
                assert!(m.braziers.iter().all(|&b| dist[m.idx(b)] == i32::MAX && b != c));
            }
        }
        let share = chests as f32 / levels as f32;
        assert!((0.3..0.5).contains(&share), "chests are uncommon, not on {share} of levels");
        assert!(hoarded * 5 > chests, "only {hoarded} of {chests} are in a hoard");
    }

    #[test]
    fn levels_hold_a_few_braziers_mostly_off_the_straight_way() {
        let (mut total, mut off) = (0, 0);
        for seed in 0..25 {
            let mut rng = Rng::new(seed);
            for depth in 1..=12 {
                let m = generate(depth, &mut rng);
                let n = m.braziers.len();
                // A theme's landing brazier is one more than the usual two to four.
                let landing = m.theme.def().signature.as_ref().is_some_and(|sig| sig.landing_brazier) as usize;
                assert!((2..=4 + landing).contains(&n), "seed {seed} depth {depth}: {n} braziers");
                assert_eq!(m.braziers_lit(), (0, n), "braziers start cold");
                let dist = m.distances(m.start);
                // The straight way, as a diver would walk it.
                let mut route = Vec::new();
                let mut at = m.exit;
                while at != m.start {
                    route.push(at);
                    let here = dist[m.idx(at)];
                    at += DIRS8.into_iter().find(|&d| m.can_path(at, d) && dist[m.idx(at + d)] == here - 1).unwrap();
                }
                for &b in &m.braziers {
                    assert_eq!(m.decor(b), Decor::BrazierCold);
                    assert!(!m.open(b), "a brazier is in the way");
                    assert!(
                        !m.in_hall(b) && !m.in_closet(b),
                        "seed {seed} depth {depth}: brazier at {b} in a hall or closet"
                    );
                    for q in [m.start, m.exit, m.rope] {
                        // The landing brazier stands closer to the ladder and the rope, on purpose.
                        let room = if q != m.exit && landing > 0 { LANDING_BRAZIER.0 } else { BRAZIER_ROOM };
                        assert!((q - b).abs().max_element() >= room, "brazier {b} crowds the stairs");
                    }
                    total += 1;
                    off += route.iter().all(|&r| (r - b).abs().max_element() > BRAZIER_OFF_ROUTE) as i32;
                }
                // Putting them in cuts nothing off: every floor tile is still reachable.
                for (i, tile) in m.tiles.iter().enumerate() {
                    let sealed = m.walled_up(m.pos(i)) || m.secrets.iter().any(|s| s.cache.contains(&m.pos(i)));
                    if tile.walkable() && !m.decor[i].blocks() && !sealed {
                        assert_ne!(dist[i], i32::MAX, "seed {seed} depth {depth}: {} cut off", m.pos(i));
                    }
                }
            }
        }
        assert!(off * 10 >= total * 7, "only {off} of {total} braziers are off the straight way");
    }

    #[test]
    fn only_the_hollows_have_ember_cracks_and_they_keep_a_rhythm() {
        for depth in 1..=10 {
            let m = generate(depth, &mut Rng::new(3));
            let cracks = m.decor.iter().filter(|&&d| d == Decor::Embers).count();
            assert_eq!(cracks > 0, m.theme.def().embers.is_some(), "depth {depth}: {cracks} cracks");
            for i in 0..m.tiles.len() {
                if m.decor[i] == Decor::Embers {
                    assert_eq!(m.tiles[i], Tile::Floor);
                    for q in [m.start, m.exit, m.rope] {
                        assert!((q - m.pos(i)).abs().max_element() >= EMBER_CLEAR, "a crack by the stairs");
                    }
                }
            }
        }
        // Each crack runs dormant, then warns, then flares, once every period.
        for p in [ivec2(3, 4), ivec2(10, 7), ivec2(20, 20)] {
            let (mut flares, mut t) = (0, 0.0);
            let mut seen = Vec::new();
            while t < EMBER_PERIOD * 4.0 {
                let next = t + 0.01;
                flares += ember_flared(p, t, next) as i32;
                let phase = std::mem::discriminant(&ember_phase(p, next));
                if seen.last() != Some(&phase) {
                    seen.push(phase);
                }
                if let Ember::Warning(k) = ember_phase(p, next) {
                    assert!((0.0..=1.0).contains(&k));
                }
                t = next;
            }
            assert_eq!(flares, 4, "one flare a period at {p}");
            assert!(seen.len() >= 12, "dormant, warning and flaring in turn, four times over");
            assert_eq!(seen[1], std::mem::discriminant(&Ember::Warning(0.0)), "a warning comes before every flare");
        }
    }

    #[test]
    fn themes_follow_the_depth_bands() {
        let themes: Vec<Theme> = (0..=10).map(Theme::for_depth).collect();
        let t = [
            Theme::Town,
            Theme::Undercroft,
            Theme::Crypt,
            Theme::Ossuary,
            Theme::Caverns,
            Theme::DrownedCaves,
            Theme::BlackHollows,
        ];
        let expected = [t[0], t[1], t[2], t[2], t[3], t[3], t[4], t[5], t[6], t[6], t[6]];
        assert_eq!(themes, expected);
        for depth in 1..=10 {
            // The crypts come first, then caves all the way down.
            assert_eq!(Theme::for_depth(depth).is_cave(), depth > LAST_CRYPT);
            assert_eq!(generate(depth, &mut Rng::new(1)).theme, Theme::for_depth(depth));
        }
    }

    #[test]
    fn undercroft_has_pillars_and_crypts_have_niches() {
        let open = |m: &Map, p: IVec2| m.tile(p).walkable();
        for seed in 0..10 {
            let m = generate(1, &mut Rng::new(seed));
            let pillars = (0..m.tiles.len())
                .map(|i| m.pos(i))
                .filter(|&p| m.tile(p) == Tile::Wall && DIRS8.iter().all(|d| open(&m, p + *d)))
                .count();
            assert!(pillars >= 4, "seed {seed}: only {pillars} free-standing pillars");

            let m = generate(LAST_CRYPT, &mut Rng::new(seed));
            // A niche: open ground with rock on three sides.
            let niches = (0..m.tiles.len())
                .map(|i| m.pos(i))
                .filter(|&p| open(&m, p) && DIRS8[..4].iter().filter(|d| !open(&m, p + **d)).count() == 3)
                .count();
            assert!(niches >= 10, "seed {seed}: only {niches} niches in the ossuary");
        }
    }

    #[test]
    fn drowned_caves_are_wetter_and_hollows_more_open() {
        let share = |depth: i32, t: Tile| {
            let total: usize = (0..10).map(|s| generate(depth, &mut Rng::new(s)).tiles.len()).sum();
            let n: usize =
                (0..10).map(|s| generate(depth, &mut Rng::new(s)).tiles.iter().filter(|&&x| x == t).count()).sum();
            n as f32 / total as f32
        };
        assert!(share(7, Tile::Water) > 2.0 * share(6, Tile::Water), "drowned caves aren't much wetter");
        assert!(share(8, Tile::Wall) < share(6, Tile::Wall), "the hollows aren't more open");
    }

    #[test]
    fn the_last_crypt_has_an_open_hall_around_the_stair() {
        for seed in 0..40 {
            let m = generate(LAST_CRYPT, &mut Rng::new(seed));
            let (min, size) = m.hall.unwrap_or_else(|| panic!("seed {seed}: no Warden's hall"));
            assert!(m.in_hall(m.exit), "seed {seed}: the stair isn't in the hall");
            assert!(!m.in_hall(m.start), "seed {seed}: the hall swallowed the arrival point");
            let walls = (min.y..min.y + size.y)
                .flat_map(|y| (min.x..min.x + size.x).map(move |x| ivec2(x, y)))
                .filter(|&p| !m.tile(p).walkable())
                .count();
            assert_eq!(walls, 4, "seed {seed}: the hall should be open floor but for its four pillars");
        }
        for depth in (1..LAST_CRYPT).chain(LAST_CRYPT + 1..=10) {
            assert!(generate(depth, &mut Rng::new(1)).hall.is_none(), "depth {depth} has a Warden's hall");
        }
    }

    #[test]
    fn town_is_connected_with_reachable_abbey_stair_and_townsfolk() {
        for seed in 0..10 {
            let m = generate(0, &mut Rng::new(seed));
            assert_eq!(m.theme, Theme::Town);
            assert_eq!(m.tile(m.exit), Tile::Stairs);
            let dist = m.distances(m.start);
            assert_ne!(dist[m.idx(m.exit)], i32::MAX, "seed {seed}: abbey stair unreachable");
            assert!(m.tile(m.exit + ivec2(0, 1)).walkable(), "seed {seed}: no room below the stair");
            assert_eq!(m.tile(m.tower), Tile::TowerLadder);
            assert_eq!(m.tile(ivec2(11, 18)), Tile::OpenDoor, "seed {seed}: the shop door is shut");
            assert_eq!(m.signs.len(), 2, "seed {seed}: the shop and the tavern each hang a sign");
            assert_eq!(m.tile(m.well), Tile::WellFull, "seed {seed}: the well is full until climbed");
            assert_ne!(dist[m.idx(m.well + ivec2(0, 1))], i32::MAX, "seed {seed}: no room beside the well");
            assert_ne!(dist[m.idx(m.tower)], i32::MAX, "seed {seed}: bell tower ladder unreachable");
            for &p in m.npc_spots.iter().chain(&m.errands) {
                assert_ne!(dist[m.idx(p)], i32::MAX, "seed {seed}: townsperson at {p} unreachable");
            }
            for (i, t) in m.tiles.iter().enumerate() {
                let walled_in = t.walkable() && !m.decor[i].blocks() && dist[i] == i32::MAX;
                assert!(!walled_in, "seed {seed}: pocket at {:?}", m.pos(i));
            }
        }
    }

    #[test]
    fn town_buildings_are_furnished_and_everyone_in_them_can_be_reached() {
        let furnished = |m: &Map, min: IVec2, max: IVec2| {
            let (xs, ys) = (min.x..=max.x, min.y..=max.y);
            ys.flat_map(|y| xs.clone().map(move |x| ivec2(x, y))).filter(|&p| m.decor(p).blocks()).count()
        };
        for seed in 0..10 {
            let m = generate(0, &mut Rng::new(seed));
            // The shop, the tavern, the two homes and the abbey nave all hold furniture.
            for (min, max) in [(7, 14, 15, 17), (40, 24, 46, 28), (40, 13, 46, 17), (7, 25, 13, 29), (20, 3, 35, 9)]
                .map(|(x0, y0, x1, y1)| (ivec2(x0, y0), ivec2(x1, y1)))
            {
                assert!(furnished(&m, min, max) >= 4, "seed {seed}: bare room at {min}");
            }
            assert_eq!(m.tile(ivec2(43, 23)), Tile::OpenDoor, "seed {seed}: the tavern door is shut");
            for &(at, _) in &m.signs {
                assert_eq!(m.tile(at), Tile::Wall, "seed {seed}: a sign hangs in the air at {at}");
            }
            // Furniture stops anyone walking onto it, but never a keeper's own tile.
            let dist = m.distances(m.start);
            for &p in &m.npc_spots {
                assert_eq!(m.decor(p), Decor::None, "seed {seed}: furniture on {p}");
                let reachable = [ivec2(0, -1), ivec2(1, 0), ivec2(0, 1), ivec2(-1, 0)]
                    .iter()
                    .any(|&d| dist[m.idx(p + d)] != i32::MAX && !m.npc_spots.contains(&(p + d)));
                assert!(reachable, "seed {seed}: nobody can walk up to the person at {p}");
            }
            assert!(!m.can_step(ivec2(42, 26), ivec2(0, 1)), "seed {seed}: walked through the bar");
        }
    }

    #[test]
    fn belfry_has_the_bell_over_its_rope_and_a_way_down() {
        let m = belfry();
        assert_eq!(m.tile(m.bell), Tile::BellRope);
        assert_eq!(m.tile(m.bell + ivec2(0, -1)), Tile::Bell);
        assert_eq!(m.tile(m.start), Tile::Hatch);
        assert_ne!(m.distances(m.start)[m.idx(m.bell)], i32::MAX);
    }

    #[test]
    fn doors_block_sight_and_passage_unless_open() {
        assert!(Tile::Door.opaque() && !Tile::Door.walkable() && Tile::Door.passable());
        assert!(!Tile::OpenDoor.opaque() && Tile::OpenDoor.walkable());
    }

    #[test]
    fn some_crypt_rooms_have_doors_in_every_doorway() {
        let (mut rooms, mut doored, mut open) = (0, 0, 0);
        for seed in 0..40 {
            for depth in 1..=12 {
                let m = generate(depth, &mut Rng::new(seed * 100 + depth as u64));
                if depth > LAST_CRYPT {
                    assert!(m.doors.is_empty(), "seed {seed} depth {depth}: doors in the caves");
                    continue;
                }
                for d in &m.doors {
                    let p = d.pos;
                    assert!(matches!(m.tile(p), Tile::Door | Tile::OpenDoor), "seed {seed} depth {depth}: {p}");
                    open += (m.tile(p) == Tile::OpenDoor) as i32;
                    // Set in a wall: rock to either side, open ground before and behind.
                    let across = [ivec2(1, 0), ivec2(0, 1)]
                        .into_iter()
                        .find(|&s| m.tile(p + s) == Tile::Wall && m.tile(p - s) == Tile::Wall);
                    let across =
                        across.unwrap_or_else(|| panic!("seed {seed} depth {depth}: door at {p} not in a wall"));
                    let through = ivec2(across.y, across.x);
                    assert!(m.tile(p + through).walkable() && m.tile(p - through).walkable(), "door at {p}");
                    assert!(!m.in_closet(p + through) && !m.in_closet(p - through), "door into a closet at {p}");
                }
                for &(min, size) in &m.rooms {
                    rooms += 1;
                    let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
                    let ring = (min.y - 1..=min.y + size.y)
                        .flat_map(|y| (min.x - 1..=min.x + size.x).map(move |x| ivec2(x, y)))
                        .filter(|&p| !inside(p));
                    let (doors, others): (Vec<IVec2>, Vec<IVec2>) =
                        ring.filter(|&p| m.tile(p).passable()).partition(|&p| m.doors.iter().any(|d| d.pos == p));
                    if !doors.is_empty() {
                        doored += 1;
                        // Every other gap in the wall is a niche or the back of a cracked wall, leading nowhere.
                        let blind = |p: IVec2| {
                            m.secrets
                                .iter()
                                .any(|s| s.pos.x == p.x && (1..=SHORT_WAY_LONGEST).contains(&(s.pos.y - p.y)))
                        };
                        for p in others.into_iter().filter(|&p| !blind(p)) {
                            let ways = DIRS8[..4].iter().filter(|&&d| m.tile(p + d).passable()).count();
                            assert_eq!(ways, 1, "seed {seed} depth {depth}: a doored room left open at {p}");
                        }
                    }
                }
            }
        }
        let share = doored as f32 / rooms as f32;
        assert!((0.15..=0.4).contains(&share), "{share:.2} of rooms have doors");
        assert!(open > 0, "no door was ever left open");
    }

    #[test]
    fn dungeon_levels_have_a_ladder_up_with_a_rope_beside_it() {
        for seed in 0..25 {
            let mut rng = Rng::new(seed);
            for depth in 1..=12 {
                let m = generate(depth, &mut rng);
                assert_eq!(m.tile(m.start), Tile::StairsUp);
                assert_eq!(m.tile(m.exit), Tile::Stairs);
                assert_eq!(m.tile(m.rope), Tile::Rope, "seed {seed} depth {depth}: no rope");
                let dist = m.distances(m.start);
                let steps = dist[m.idx(m.rope)];
                // A ladder that comes out in the shallows has no dry floor to hang the rope
                // on close by, and the rope goes on the nearest there is.
                let dry_near = (0..dist.len()).any(|i| dist[i] <= 2 && m.tiles[i] == Tile::Floor);
                assert!(
                    (1..=2).contains(&steps) || !dry_near,
                    "seed {seed} depth {depth}: rope {steps} steps from the ladder"
                );
            }
        }
    }

    /// 2x2 blocks of open ground outside every room, closet and hall: where two
    /// corridors run side by side, or one hugs a room's wall.
    fn side_by_side(m: &Map) -> usize {
        let inside = |p: IVec2| {
            m.in_hall(p) || m.in_closet(p) || m.rooms.iter().any(|&(o, s)| p.cmpge(o).all() && p.cmplt(o + s).all())
        };
        (0..m.tiles.len())
            .map(|i| m.pos(i))
            .filter(|&p| {
                let block = [p, p + ivec2(1, 0), p + ivec2(0, 1), p + ivec2(1, 1)];
                block.iter().all(|&q| m.tile(q).walkable()) && !block.iter().any(|&q| inside(q))
            })
            .count()
    }

    #[test]
    fn corridors_never_run_side_by_side() {
        let mut total = 0;
        for seed in 0..40 {
            for depth in 1..=LAST_CRYPT {
                let m = generate(depth, &mut Rng::new(seed));
                total += side_by_side(&m);
            }
        }
        // Only the odd junction of a winding ossuary passage (main had over 10,000).
        assert!(total <= 50, "{total} side-by-side corridor blocks over 200 crypt levels");
    }

    #[test]
    fn some_levels_have_a_monster_closet_walled_up_or_behind_a_narrow_mouth() {
        let mut levels = 0;
        let (mut with, mut walled, mut abreast) = (0, 0, 0);
        for seed in 0..40 {
            for depth in 1..=12 {
                let m = generate(depth, &mut Rng::new(seed * 100 + depth as u64));
                levels += 1;
                with += !m.closets.is_empty() as i32;
                let dist = m.distances(m.start);
                for (n, &(min, size)) in m.closets.iter().enumerate() {
                    assert!(size.cmpge(ivec2(2, 2)).all() && size.cmple(ivec2(3, 3)).all(), "closet of {size}");
                    // Exactly one tile of the ring around it is open, the mouth; or none, if it
                    // is walled up, with open floor to burst out onto.
                    let ring: Vec<IVec2> = (min.y - 1..=min.y + size.y)
                        .flat_map(|y| (min.x - 1..=min.x + size.x).map(move |x| ivec2(x, y)))
                        .filter(|&p| !(p.cmpge(min).all() && p.cmplt(min + size).all()))
                        .collect();
                    let mouths: Vec<&IVec2> = ring.iter().filter(|&&p| m.tile(p).walkable()).collect();
                    if let Some(a) = m.ambushes.iter().find(|a| a.closet == n) {
                        assert!(mouths.is_empty() && m.stashed != Some(n), "seed {seed} depth {depth}: {mouths:?}");
                        assert!(!a.wall.is_empty() && a.wall.len() == a.front.len());
                        for (&w, &f) in a.wall.iter().zip(&a.front) {
                            assert!(m.tile(w) == Tile::Wall && m.in_closet(w * 2 - f), "seed {seed}: false wall {w}");
                            let away = dist[m.idx(f)];
                            assert!(
                                away >= CLOSET_MIN_DIST - 1 && away != i32::MAX,
                                "seed {seed} depth {depth}: {away}"
                            );
                        }
                        walled += 1;
                        abreast += (a.wall.len() >= 2) as i32;
                        continue;
                    }
                    assert_eq!(mouths.len(), 1, "seed {seed} depth {depth}: closet mouths {mouths:?}");
                    assert!(dist[m.idx(*mouths[0])] >= CLOSET_MIN_DIST, "seed {seed} depth {depth}: closet too near");
                    assert!(!m.in_hall(*mouths[0] + ivec2(1, 0)) || !m.in_hall(*mouths[0] - ivec2(1, 0)));
                }
            }
        }
        let share = with as f32 / levels as f32;
        assert!((0.15..=0.5).contains(&share), "{share:.2} of levels have a closet");
        assert!(walled >= 80, "only {walled} closets are walled up");
        assert!(abreast * 10 >= walled * 9, "only {abreast} of {walled} packs can come out two abreast");
    }

    /// Every haunt is dressed in its own furnishings, haunts turn up on most
    /// levels and at every depth, and no two kinds of haunt overlap.
    #[test]
    fn haunts_are_furnished_to_match() {
        let mut seen = std::collections::HashSet::new();
        let (mut levels, mut bare) = (0, 0);
        for seed in 0..30 {
            for depth in 1..=10 {
                let m = generate(depth, &mut Rng::new(seed));
                levels += 1;
                bare += m.haunts.is_empty() as i32;
                for (k, &(min, size, haunt)) in m.haunts.iter().enumerate() {
                    seen.insert(haunt);
                    let (lo, hi) = (min - ivec2(0, 1), min + size);
                    let own = (lo.y..hi.y)
                        .flat_map(|y| (lo.x..hi.x).map(move |x| ivec2(x, y)))
                        .filter(|&p| haunt.def().marks().any(|d| d == m.decor(p)))
                        .count();
                    assert!(own > 0, "seed {seed} depth {depth}: bare {haunt:?} haunt at {min}");
                    for &(omin, osize, _) in &m.haunts[k + 1..] {
                        let apart = omin.x >= min.x + size.x
                            || min.x >= omin.x + osize.x
                            || omin.y >= min.y + size.y
                            || min.y >= omin.y + osize.y;
                        assert!(apart, "seed {seed} depth {depth}: haunts at {min} and {omin} overlap");
                    }
                }
            }
        }
        assert!(bare * 10 < levels, "{bare} of {levels} levels have no haunt");
        assert_eq!(seen.len(), Haunt::all().count(), "every kind of haunt turns up somewhere: {seen:?}");
    }

    /// Haunts lean on their depths: the crypts' rooms are mostly the dead's,
    /// but not all of them, and caves hold bat roosts and crawler dens.
    #[test]
    fn haunt_kinds_follow_the_depths_loosely() {
        let count = |depths: std::ops::RangeInclusive<i32>| {
            let mut tally = std::collections::HashMap::new();
            for seed in 0..40 {
                for depth in depths.clone() {
                    for &(_, _, h) in &generate(depth, &mut Rng::new(seed)).haunts {
                        *tally.entry(h).or_insert(0) += 1;
                    }
                }
            }
            tally
        };
        let crypts = count(2..=4);
        let total: i32 = crypts.values().sum();
        let dead = crypts.get(&Haunt::Dead).copied().unwrap_or(0);
        assert!(dead * 3 > total && dead * 10 < total * 8, "the dead hold {dead} of {total} crypt haunts");
        assert!(crypts.len() >= 4, "crypt haunts are mixed: {crypts:?}");
        assert!(!crypts.contains_key(&Haunt::Bats) && !crypts.contains_key(&Haunt::Crawlers));
        let deep = count(8..=10);
        assert!(
            deep.get(&Haunt::Crawlers).copied().unwrap_or(0) > 0 && deep.get(&Haunt::Bats).copied().unwrap_or(0) > 0
        );
    }

    #[test]
    fn crypt_rooms_are_furnished_and_decor_sits_where_it_belongs() {
        for seed in 0..20 {
            for depth in 1..=10 {
                let m = generate(depth, &mut Rng::new(seed));
                for (i, &d) in m.decor.iter().enumerate() {
                    let p = m.pos(i);
                    match d {
                        Decor::None => {}
                        Decor::Banner | Decor::Shelf => {
                            assert_eq!(m.tiles[i], Tile::Wall);
                            assert!(m.tile(p + ivec2(0, 1)).walkable(), "seed {seed} depth {depth}: wall decor at {p}");
                        }
                        _ => assert_eq!(m.tiles[i], Tile::Floor, "seed {seed} depth {depth}: decor at {p}"),
                    }
                }
                // Rooms the Warden's hall was cut through are left as they fell.
                let kept: Vec<_> =
                    m.rooms.iter().filter(|&&(min, size)| !m.in_hall(min) && !m.in_hall(min + size - 1)).collect();
                let furnished = kept
                    .iter()
                    .filter(|&&&(min, size)| {
                        (min.y - 1..min.y + size.y)
                            .flat_map(|y| (min.x..min.x + size.x).map(move |x| ivec2(x, y)))
                            .any(|p| m.decor(p) != Decor::None)
                    })
                    .count();
                if depth <= LAST_CRYPT {
                    assert!(
                        furnished * 5 >= kept.len() * 2,
                        "seed {seed} depth {depth}: {furnished} of {} rooms furnished",
                        kept.len()
                    );
                } else {
                    assert!(m.rooms.is_empty());
                }
            }
        }
    }

    #[test]
    fn border_is_solid() {
        let mut rng = Rng::new(3);
        for depth in 1..=10 {
            let m = generate(depth, &mut rng);
            for x in 0..m.w {
                assert_eq!(m.tile(ivec2(x, 0)), Tile::Wall);
                assert_eq!(m.tile(ivec2(x, m.h - 1)), Tile::Wall);
            }
            for y in 0..m.h {
                assert_eq!(m.tile(ivec2(0, y)), Tile::Wall);
                assert_eq!(m.tile(ivec2(m.w - 1, y)), Tile::Wall);
            }
        }
    }

    #[test]
    fn no_tree_grows_inside_a_house() {
        for seed in 0..50 {
            let m = town(&mut Rng::new(seed));
            for house in TOWN.houses {
                for y in house.min.y..=house.max.y {
                    for x in house.min.x..=house.max.x {
                        assert_ne!(m.tile(ivec2(x, y)), Tile::Tree, "seed {seed} at {x},{y}");
                    }
                }
            }
        }
    }
}
