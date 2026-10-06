//! Tile map and level generation.
//!
//! Depth 0 is the town of Hollowmere, laid out by hand. Below it come the
//! crypts, worked stone of rooms and corridors, down to `LAST_CRYPT`; beneath
//! them lie natural caverns made by cellular automata. Each band of depths has
//! its own theme, and the themes get more cramped, flooded or open, and darker,
//! the deeper they lie; see `Theme::for_depth`.

use crate::restore::{Fund, Restoration};
use crate::rng::Rng;
use macroquad::prelude::{IVec2, Rect, Vec2, ivec2, vec2};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

pub const MAP_W: i32 = 72;
/// The deepest level of worked stone; every level below it is natural cave.
pub const LAST_CRYPT: i32 = 5;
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
    /// Hollowmere's old well, once a rope hangs down it to the caverns.
    Well,
}

impl Tile {
    pub fn walkable(self) -> bool {
        !matches!(self, Tile::Wall | Tile::Tree | Tile::Bell | Tile::Door)
    }

    /// Walkable, or a shut door that can be opened: what a route may pass through.
    pub fn passable(self) -> bool {
        self.walkable() || self == Tile::Door
    }

    pub fn opaque(self) -> bool {
        matches!(self, Tile::Wall | Tile::Door)
    }
}

/// Furnishings drawn over a tile, there only to set rooms apart: none of them
/// is in the way. Floor decor lies on `Tile::Floor`; `Banner` and `Shelf` hang
/// on the face of a wall above a room.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Decor {
    None,
    /// A grave slab set into the floor.
    Slab,
    Candles,
    /// Cobwebs in a room's top corner, mirrored for the right-hand one.
    Cobweb {
        right: bool,
    },
    Rubble,
    /// A worn runner down the middle of a cellar hall.
    Rug,
    Mushrooms,
    Banner,
    /// A shelf of skulls cut into the wall.
    Shelf,
    /// An upright headstone.
    Headstone,
    /// A heap of bones and skulls.
    BonePile,
    /// A stray bone or skull.
    Bones,
    /// A goblin's iron-bound chest.
    Chest,
    /// A heap of coin.
    Coins,
    /// Gilt cups, one standing, one tipped over.
    Goblets,
    /// A burst grain sack.
    Sack,
    /// A rats' nest of straw and rags.
    Nest,
    /// A cracked clay urn, ichor dribbling down it.
    Urn,
    /// A puddle of slime.
    Ooze,
    Stalagmite,
    Boulder,
    /// An iron lantern on a post by the north road in town: cold until relit.
    Lantern {
        lit: bool,
    },
    /// The old well's winch in town: cracked and rotted until mended.
    Winch {
        mended: bool,
    },
    /// New timber steps at the foot of the bell tower.
    Steps,
    // Town furniture. Unlike the decor above, all of it stands in the way
    // (see `Decor::blocks`), and it stands on wooden boards or abbey flagstones.
    Table,
    Stool,
    Bed,
    Barrel,
    Crate,
    /// A stone hearth with a fire laid in it.
    Hearth,
    /// A bar or shop counter, a few set side by side.
    Counter,
    /// A shop's shelves of bottles and jars.
    Rack,
    /// A bench in the abbey's nave.
    Pew,
    /// The abbey's altar.
    Altar,
}

impl Decor {
    /// Whether this is furniture that stops anyone walking onto its tile.
    pub fn blocks(self) -> bool {
        !matches!(
            self,
            Decor::None
                | Decor::Slab
                | Decor::Candles
                | Decor::Cobweb { .. }
                | Decor::Rubble
                | Decor::Rug
                | Decor::Mushrooms
                | Decor::Banner
                | Decor::Shelf
                | Decor::Headstone
                | Decor::BonePile
                | Decor::Bones
                | Decor::Chest
                | Decor::Coins
                | Decor::Goblets
                | Decor::Sack
                | Decor::Nest
                | Decor::Urn
                | Decor::Ooze
                | Decor::Stalagmite
                | Decor::Boulder
                | Decor::Lantern { .. }
                | Decor::Winch { .. }
                | Decor::Steps
        )
    }
}

/// Whose haunt an area is furnished as. Monsters of the matching kind turn up
/// there more often than elsewhere (see `Game::populate`), so the furnishings
/// hint at what lives in a room without promising it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Haunt {
    /// Straw nests and burst sacks.
    Rats,
    /// Puddles of ooze and cracked urns.
    Slimes,
    /// A hoard of scavenged finery: a chest, coin, gilt cups.
    Goblins,
    /// Graves and bones, where the dead rise.
    Dead,
    /// A roost among stalagmites, littered with the bones of prey.
    Bats,
    /// A den of boulders and broken rock.
    Crawlers,
}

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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Theme {
    Town,
    /// Depth 1: the abbey's cellars. Big pillared halls, still almost homely.
    Undercroft,
    /// Depths 2 and 3: the wardens' burial halls, with niches cut into the walls.
    Crypt,
    /// Depths 4 and 5: the last of the stonework. Cramped bone rooms joined by
    /// long winding passages.
    Ossuary,
    /// Depth 6: the first natural rock below the crypts, mossy and damp.
    Caverns,
    /// Depth 7: caves half under black water, which slows anyone wading.
    DrownedCaves,
    /// Depth 8 and below: vast open dark where nothing grows.
    BlackHollows,
}

impl Theme {
    pub fn for_depth(depth: i32) -> Self {
        match depth {
            ..=0 => Theme::Town,
            1 => Theme::Undercroft,
            2..=3 => Theme::Crypt,
            4..=LAST_CRYPT => Theme::Ossuary,
            6 => Theme::Caverns,
            7 => Theme::DrownedCaves,
            _ => Theme::BlackHollows,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Town => "Hollowmere",
            Theme::Undercroft => "Undercroft",
            Theme::Crypt => "Crypt",
            Theme::Caverns => "Caverns",
            Theme::DrownedCaves => "Drowned Caves",
            Theme::Ossuary => "Ossuary",
            Theme::BlackHollows => "Black Hollows",
        }
    }

    /// Natural rock (dirt floors, rough walls) rather than dressed stone.
    pub fn is_cave(self) -> bool {
        matches!(self, Theme::Caverns | Theme::DrownedCaves | Theme::BlackHollows)
    }
}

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
    /// Town only: the wall the shop's sign hangs from, beside its door.
    pub shop_sign: IVec2,
    /// Town only: the wall the tavern's sign hangs from, beside its door.
    pub tavern_sign: IVec2,
    /// Town only: spots in the street that passers-by walk between.
    pub errands: Vec<IVec2>,
    /// Town only: the middle of the meadow where Pell's sheep graze.
    pub pasture: IVec2,
    /// Town only: the old well, which becomes a way down to the caverns once
    /// they have been reached through the crypts (see `Game::enter_level`).
    pub well: IVec2,
    /// The last crypt level only: the Warden's hall, as (min corner, size), an
    /// open room around the stair down where the Warden is met.
    pub hall: Option<(IVec2, IVec2)>,
    /// Worked-stone levels only: the rooms, as (min corner, size).
    pub rooms: Vec<(IVec2, IVec2)>,
    /// Monster closets, as (min corner, size): small dead-end chambers behind a
    /// one-tile mouth where a pack lies in wait (see `Game::populate`).
    pub closets: Vec<(IVec2, IVec2)>,
    /// Worked-stone levels only: the doors hung in some rooms' doorways.
    pub doors: Vec<Doorway>,
    pub decor: Vec<Decor>,
    /// Areas furnished as a creature's haunt, as (min corner, size, whose):
    /// themed rooms in the crypts, lairs in the caves, and dressed closets.
    /// Saves from before haunts existed load with none.
    #[serde(default)]
    pub haunts: Vec<(IVec2, IVec2, Haunt)>,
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
            shop_sign: IVec2::ZERO,
            tavern_sign: IVec2::ZERO,
            errands: Vec::new(),
            pasture: IVec2::ZERO,
            well: IVec2::ZERO,
            hall: None,
            rooms: Vec::new(),
            closets: Vec::new(),
            doors: Vec::new(),
            decor: vec![Decor::None; n],
            haunts: Vec::new(),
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

    /// Whether `p` lies in the Warden's hall.
    pub fn in_hall(&self, p: IVec2) -> bool {
        self.hall.is_some_and(|(min, size)| p.cmpge(min).all() && p.cmplt(min + size).all())
    }

    /// Whether `p` lies in a monster closet.
    pub fn in_closet(&self, p: IVec2) -> bool {
        self.closets.iter().any(|&(min, size)| p.cmpge(min).all() && p.cmplt(min + size).all())
    }

    /// Whose haunt `p` lies in, if anyone's.
    pub fn haunt(&self, p: IVec2) -> Option<Haunt> {
        self.haunts.iter().find(|&&(min, size, _)| p.cmpge(min).all() && p.cmplt(min + size).all()).map(|h| h.2)
    }

    /// The rooms kept as shrines, as (min corner, size): those with candles in a corner.
    pub fn shrine_rooms(&self) -> Vec<(IVec2, IVec2)> {
        let candles = |&p: &IVec2| self.decor(p) == Decor::Candles;
        let corners = |min: IVec2, size: IVec2| {
            let max = min + size - 1;
            [min, ivec2(max.x, min.y), ivec2(min.x, max.y), max]
        };
        self.rooms.iter().copied().filter(|&(min, size)| corners(min, size).iter().any(candles)).collect()
    }

    pub fn decor(&self, p: IVec2) -> Decor {
        if self.in_bounds(p) { self.decor[self.idx(p)] } else { Decor::None }
    }

    pub fn is_visible(&self, p: IVec2) -> bool {
        self.in_bounds(p) && self.visible[self.idx(p)]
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

    pub fn random_tile(&self, rng: &mut Rng, pred: impl Fn(Tile) -> bool) -> Option<IVec2> {
        (0..1000).map(|_| ivec2(rng.range(0, self.w), rng.range(0, self.h))).find(|&p| pred(self.tile(p)))
    }
}

pub fn generate(depth: i32, rng: &mut Rng) -> Map {
    if depth <= 0 {
        return town(rng);
    }
    let theme = Theme::for_depth(depth);
    // Most levels are laid out across the map: the way in near one edge, the
    // way down near the far one, so the straight route crosses the level and
    // the side rooms hang off it. Now and then the two fall where they may.
    let across = rng.chance(ACROSS_CHANCE).then(|| Vec2::from_angle(rng.f32() * std::f32::consts::TAU));
    let mut map = match theme {
        Theme::Undercroft => undercroft(rng, across),
        Theme::Crypt => crypt(rng, across),
        Theme::Ossuary => ossuary(rng, across),
        Theme::Caverns => caverns(rng, theme, &CAVERNS, across),
        Theme::DrownedCaves => caverns(rng, theme, &DROWNED, across),
        _ => caverns(rng, theme, &HOLLOWS, across),
    };

    // A ladder climbs back up from the start, with a rope to town beside it.
    // The stairs go on the reachable tile farthest from it, or across the map:
    // the farthest of the tiles nearest the start's mirror image.
    let dist = map.distances(map.start);
    let dry: Vec<usize> = (0..dist.len()).filter(|&i| dist[i] != i32::MAX && map.tiles[i] != Tile::Water).collect();
    let mirror = ivec2(map.w - 1, map.h - 1) - map.start;
    let gap = |i: usize| (map.pos(i) - mirror).as_vec2().length();
    let nearest = dry.iter().map(|&i| gap(i)).fold(f32::MAX, f32::min);
    let far = dry
        .iter()
        .copied()
        .filter(|&i| across.is_none() || gap(i) <= nearest + ACROSS_SLACK)
        .max_by_key(|&i| dist[i])
        .map(|i| map.pos(i))
        .unwrap_or(map.start);
    map.exit = far;
    if depth == LAST_CRYPT {
        warden_hall(&mut map);
    }
    map.set(map.exit, Tile::Stairs);
    map.set(map.start, Tile::StairsUp);
    map.rope = rope_spot(&map, &dist);
    map.set(map.rope, Tile::Rope);
    // Now and then a pack lies in wait in a closet off the beaten path.
    if rng.chance(CLOSET_CHANCE) {
        closet(&mut map, rng, &dist);
        if rng.chance(0.25) {
            closet(&mut map, rng, &dist);
        }
    }
    furnish(&mut map, rng);

    for v in map.variant.iter_mut() {
        *v = rng.range(0, 4) as u8;
    }
    hang_doors(&mut map, rng);
    map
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
        .unwrap_or(map.start)
}

pub const TOWN_W: i32 = 56;
pub const TOWN_H: i32 = 36;

/// Hollowmere: a village in a forest clearing around the ruined abbey whose
/// stair leads down into the Underkeep. The layout is fixed; the forest edge,
/// stray trees and the abbey's crumbling walls vary with the seed.
fn town(rng: &mut Rng) -> Map {
    let (w, h) = (TOWN_W, TOWN_H);
    let mut m = Map::filled_sized(w, h, Theme::Town);

    // A meadow ringed by ragged forest.
    for y in 0..h {
        for x in 0..w {
            let edge = x.min(y).min(w - 1 - x).min(h - 1 - y);
            let tree = edge < 2 || (edge == 2 && rng.chance(0.5)) || (edge == 3 && rng.chance(0.15));
            m.set(ivec2(x, y), if tree { Tile::Tree } else { Tile::Grass });
        }
    }

    // The ruined abbey, open to the south, with the stair down in its nave.
    building(&mut m, ivec2(19, 2), ivec2(36, 10), Tile::Floor, None);
    for x in 20..36 {
        for y in 3..10 {
            m.set(ivec2(x, y), Tile::Floor);
        }
    }
    for p in [ivec2(22, 5), ivec2(22, 7), ivec2(33, 5), ivec2(33, 7)] {
        m.set(p, Tile::Wall); // Pillars.
    }
    for y in 2..=10 {
        for x in 19..=36 {
            let p = ivec2(x, y);
            let corner = (x == 19 || x == 36) && (y == 2 || y == 10);
            if m.tile(p) == Tile::Wall && !corner && (x - 27).abs() > 2 && rng.chance(0.12) {
                m.set(p, Tile::Grass); // Crumbled stretches of wall.
            }
        }
    }
    m.exit = ivec2(28, 5);
    m.set(m.exit, Tile::Stairs);

    // The bell tower, still standing west of the ruin, with a ladder up to the
    // belfry where the great bell hangs (see `belfry`).
    let [min, max] = TOWER;
    building(&mut m, min, max, Tile::Floor, Some(ivec2(15, max.y)));
    m.tower = ivec2(15, 4);
    m.set(m.tower, Tile::TowerLadder);

    // Cobbled lanes: the road north to the abbey and a street across town.
    for y in 10..h {
        for x in 27..=28 {
            m.set(ivec2(x, y), Tile::Floor);
        }
    }
    for x in 5..=50 {
        for y in 20..=21 {
            m.set(ivec2(x, y), Tile::Floor);
        }
    }

    // Houses, each with a door onto the street. The shop's stands open, with
    // its sign hanging beside it.
    building(&mut m, ivec2(6, 13), ivec2(16, 18), Tile::Wood, Some(ivec2(11, 18))); // The shop.
    m.set(ivec2(11, 18), Tile::OpenDoor);
    m.shop_sign = ivec2(12, 18);
    building(&mut m, ivec2(39, 12), ivec2(47, 18), Tile::Wood, Some(ivec2(43, 18)));
    // The Hollow Mere, the tavern, stands open like the shop and hangs a sign of its own.
    building(&mut m, ivec2(39, 23), ivec2(47, 29), Tile::Wood, Some(ivec2(43, 23)));
    m.set(ivec2(43, 23), Tile::OpenDoor);
    m.tavern_sign = ivec2(44, 23);
    building(&mut m, ivec2(6, 24), ivec2(14, 30), Tile::Wood, Some(ivec2(10, 24)));

    // The well and the pond. The well is plain water until a rope is found in it.
    m.well = ivec2(31, 23);
    for (x, y) in [(31, 23), (32, 23), (31, 24), (32, 24)] {
        m.set(ivec2(x, y), Tile::Water);
    }
    for y in 24..=32 {
        for x in 15..=25 {
            let d = vec2((x as f32 - 20.0) / 3.6, (y as f32 - 28.0) / 2.3);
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

    m.start = ivec2(27, h - 5);
    m.npc_spots = vec![
        ivec2(11, 15), // Mara, in her shop.
        ivec2(25, 12), // Brother Edric, by the abbey.
        ivec2(30, 30), // Captain Hask, on the road in.
        ivec2(44, 20), // Pell, on the street.
        ivec2(24, 26), // Wren, by the pond.
        ivec2(43, 27), // Bram, in the gap of the bar in the tavern.
    ];
    // Passers-by go between the house doors, the shop, the well, the pond and
    // the abbey road; Pell's sheep graze the meadow by the road in, well away from the abbey.
    m.errands = vec![
        ivec2(11, 19),
        ivec2(43, 19),
        ivec2(43, 22),
        ivec2(10, 22),
        ivec2(30, 22),
        ivec2(20, 23),
        ivec2(27, 12),
        ivec2(15, 9),
        ivec2(50, 21),
        ivec2(28, 31),
    ];
    m.pasture = ivec2(35, 29);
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

/// Lantern posts either side of the north road, by row.
const LANTERN_ROWS: [i32; 4] = [12, 16, 25, 29];
/// Banners hang on the abbey's north wall at these columns once rehung, wherever the wall
/// still stands (the stretch within two tiles of the middle never crumbles).
const BANNER_COLUMNS: [i32; 5] = [23, 25, 27, 29, 31];

/// Where the lanterns stand along the north road (the tile of each post).
pub fn lantern_posts() -> impl Iterator<Item = IVec2> {
    LANTERN_ROWS.into_iter().flat_map(|y| [ivec2(26, y), ivec2(29, y)])
}

/// Dresses the town for what Hollowmere has been given. Safe to run again as more is
/// given, and on a town already dressed: each fixture is set outright from `fund`.
/// Everything is decor, so nothing here is in anyone's way.
pub fn restore_town(m: &mut Map, fund: &Fund) {
    if m.theme != Theme::Town {
        return;
    }
    // Fixtures go on `on` tiles that hold nothing that stands in the way.
    let set = |m: &mut Map, p: IVec2, d: Decor, on: &[Tile]| {
        if on.contains(&m.tile(p)) && !m.decor(p).blocks() {
            let i = m.idx(p);
            m.decor[i] = d;
        }
    };
    let lit = fund.restored(Restoration::Lanterns);
    for p in lantern_posts() {
        set(m, p, Decor::Lantern { lit }, &[Tile::Grass]);
    }
    let mended = fund.restored(Restoration::Winch);
    set(m, m.well + ivec2(1, -1), Decor::Winch { mended }, &[Tile::Grass]);
    let hung = fund.restored(Restoration::Banners);
    for x in BANNER_COLUMNS {
        let p = ivec2(x, 2);
        // Only on the face of a wall that still has the nave behind it.
        if m.tile(p + ivec2(0, 1)) == Tile::Floor {
            set(m, p, if hung { Decor::Banner } else { Decor::None }, &[Tile::Wall]);
        }
    }
    // The foot of the tower is choked with fallen planks until the stair is mended.
    let foot = TOWER[0] + ivec2(1, 1);
    let steps = fund.restored(Restoration::Stair);
    for p in [foot + ivec2(0, 1), foot + ivec2(0, 2), foot + ivec2(2, 2)] {
        set(m, p, if steps { Decor::None } else { Decor::Rubble }, &[Tile::Floor]);
    }
    set(m, foot, if steps { Decor::Steps } else { Decor::None }, &[Tile::Floor]);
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

/// Furnishes the town's buildings. Everything stands clear of the way in, and
/// each bar or counter has a gap where the keeper stands, so nobody is out of
/// reach: no tile is ever left walled in by furniture (see the connectivity test).
fn furnish_town(m: &mut Map, rng: &mut Rng) {
    use Decor::*;

    // Hollowmere Provisions: shelves of bottles and jars along the back wall,
    // Mara in the gap of her counter, and stock stacked by the doorway.
    lay(m, Rack, &[(7, 14), (8, 14), (9, 14), (10, 14), (12, 14), (13, 14), (14, 14), (15, 14)]);
    lay(m, Counter, &[(8, 15), (9, 15), (10, 15), (12, 15), (13, 15), (14, 15)]);
    lay(m, Barrel, &[(7, 15), (15, 15), (7, 17)]);
    lay(m, Crate, &[(15, 16), (15, 17), (14, 17)]);
    lay(m, Rug, &[(11, 16), (11, 17)]);
    lay(m, Candles, &[(9, 17)]);

    // The Hollow Mere: a hearth in the corner, two tables with stools, and the
    // bar across the back with kegs and bottles behind it.
    lay(m, Hearth, &[(40, 24)]);
    lay(m, Barrel, &[(46, 24), (40, 28), (41, 28), (45, 28), (46, 28)]);
    lay(m, Table, &[(41, 25), (45, 25)]);
    lay(m, Stool, &[(40, 25), (42, 25), (41, 24), (44, 25), (46, 25), (45, 24)]);
    lay(m, Counter, &[(40, 27), (41, 27), (42, 27), (44, 27), (45, 27), (46, 27)]);
    lay(m, Rack, &[(42, 28), (44, 28)]);
    lay(m, Rug, &[(43, 24), (43, 25), (43, 26)]);

    // Homes: a hearth, beds, a table and stools, and the household's stores.
    lay(m, Hearth, &[(46, 13)]);
    lay(m, Bed, &[(40, 13), (41, 13)]);
    lay(m, Table, &[(45, 16)]);
    lay(m, Stool, &[(44, 16), (46, 16), (45, 17)]);
    lay(m, Barrel, &[(40, 17)]);
    lay(m, Crate, &[(41, 17)]);
    lay(m, Rug, &[(43, 15), (43, 16), (43, 17)]);

    lay(m, Hearth, &[(13, 25)]);
    lay(m, Bed, &[(7, 25), (7, 26)]);
    lay(m, Table, &[(12, 28)]);
    lay(m, Stool, &[(11, 28), (13, 28), (12, 27)]);
    lay(m, Crate, &[(7, 29)]);
    lay(m, Barrel, &[(8, 29)]);
    lay(m, Rug, &[(10, 26), (10, 27), (10, 28)]);
    lay(m, Candles, &[(9, 25)]);

    // The bell tower's ground floor: a few stores and a candle by the ladder.
    lay(m, Crate, &[(14, 7)]);
    lay(m, Barrel, &[(16, 7)]);
    lay(m, Candles, &[(16, 4)]);

    // The abbey: an altar at the north end (its banners are Hollowmere's to rehang, see
    // `restore_town`), candles still lit
    // here and there, and pews either side of the nave, some of them broken
    // and fallen to rubble.
    lay(m, Altar, &[(28, 3)]);
    lay(m, Candles, &[(27, 3), (29, 3), (21, 4), (34, 4), (23, 8), (32, 8)]);
    for y in [6, 8] {
        for x in [24, 25, 26, 29, 30, 31] {
            lay(m, if rng.chance(0.2) { Rubble } else { Pew }, &[(x, y)]);
        }
    }
    for _ in 0..4 {
        lay(m, Rubble, &[(rng.range(20, 36), rng.range(3, 10))]);
    }
}

/// The bell tower's walls in town, corner to corner. The belfry sits on top.
pub const TOWER: [IVec2; 2] = [IVec2::new(13, 3), IVec2::new(17, 8)];

pub const BELFRY_W: i32 = 9;
pub const BELFRY_H: i32 = 7;

/// The top of the bell tower: a small plank floor with the great bell hanging
/// from its beam, the bell's rope below it, and a trapdoor back down. It isn't
/// part of the town map; `Game` swaps it in while the player is up here.
pub fn belfry() -> Map {
    let mut m = Map::filled_sized(BELFRY_W, BELFRY_H, Theme::Town);
    building(&mut m, IVec2::ZERO, ivec2(BELFRY_W - 1, BELFRY_H - 1), Tile::Wood, None);
    m.set(ivec2(4, 2), Tile::Bell);
    m.bell = ivec2(4, 3);
    m.set(m.bell, Tile::BellRope);
    m.start = ivec2(4, 5);
    m.set(m.start, Tile::Hatch);
    m.explored.fill(true);
    m
}

/// Walls around the rectangle `min..=max`, `floor` inside, and an optional door.
fn building(m: &mut Map, min: IVec2, max: IVec2, floor: Tile, door: Option<IVec2>) {
    for y in min.y..=max.y {
        for x in min.x..=max.x {
            let edge = x == min.x || x == max.x || y == min.y || y == max.y;
            m.set(ivec2(x, y), if edge { Tile::Wall } else { floor });
        }
    }
    if let Some(d) = door {
        m.set(d, Tile::Door);
    }
}

/// Room-size and layout knobs for the worked-stone levels.
struct Rooms {
    max: usize,
    w: (i32, i32),
    h: (i32, i32),
    /// Corridors wander through random waypoints instead of a single bend.
    winding: bool,
}

/// Rooms first, then corridors: each room is joined to the nearest room
/// already linked, and a few extra links between near neighbours make loops.
/// Returns the rooms as (min corner, size); the player starts in the first,
/// which on a level laid out `across` is the rearmost.
fn rooms_and_corridors(rng: &mut Rng, theme: Theme, spec: &Rooms, across: Option<Vec2>) -> (Map, Vec<(IVec2, IVec2)>) {
    let mut m = Map::filled(theme);
    let mut rooms: Vec<(IVec2, IVec2)> = Vec::new(); // (min corner, size)

    for _ in 0..600 {
        if rooms.len() >= spec.max {
            break;
        }
        let size = ivec2(rng.range(spec.w.0, spec.w.1), rng.range(spec.h.0, spec.h.1));
        let min = ivec2(rng.range(1, m.w - size.x - 1), rng.range(1, m.h - size.y - 1));
        let overlaps = rooms.iter().any(|&(o, s)| {
            min.x - 2 < o.x + s.x && o.x - 2 < min.x + size.x && min.y - 2 < o.y + s.y && o.y - 2 < min.y + size.y
        });
        if overlaps {
            continue;
        }
        for y in min.y..min.y + size.y {
            for x in min.x..min.x + size.x {
                m.set(ivec2(x, y), Tile::Floor);
            }
        }
        rooms.push((min, size));
    }

    let centre = |r: (IVec2, IVec2)| r.0 + r.1 / 2;
    if let Some(u) = across
        && let Some((back, _)) =
            along(u, rooms.iter().map(|&r| centre(r))).enumerate().min_by(|a, b| a.1.1.total_cmp(&b.1.1))
    {
        rooms.swap(0, back);
    }
    let gap = |a: (IVec2, IVec2), b: (IVec2, IVec2)| (centre(a) - centre(b)).abs().element_sum();
    let mut linked = vec![0];
    let mut links: Vec<(usize, usize)> = Vec::new();
    while linked.len() < rooms.len() {
        let (from, to) = linked
            .iter()
            .flat_map(|&i| (0..rooms.len()).filter(|j| !linked.contains(j)).map(move |j| (i, j)))
            .min_by_key(|&(i, j)| gap(rooms[i], rooms[j]))
            .expect("an unlinked room");
        corridor(&mut m, rng, centre(rooms[from]), centre(rooms[to]), spec.winding);
        links.push((from, to));
        linked.push(to);
    }
    // A few loops, each between a room and one of its nearer neighbours that
    // it isn't already joined to.
    for _ in 0..3 {
        let a = rng.range(0, rooms.len() as i32) as usize;
        let mut near: Vec<usize> =
            (0..rooms.len()).filter(|&b| b != a && !links.contains(&(a, b)) && !links.contains(&(b, a))).collect();
        near.sort_by_key(|&b| gap(rooms[a], rooms[b]));
        if let Some(&b) = near.get(rng.range(0, 3) as usize) {
            corridor(&mut m, rng, centre(rooms[a]), centre(rooms[b]), spec.winding);
            links.push((a, b));
        }
    }

    m.start = centre(rooms[0]);
    m.rooms = rooms.clone();
    (m, rooms)
}

/// The abbey's cellars: a handful of broad halls held up by rows of pillars.
fn undercroft(rng: &mut Rng, across: Option<Vec2>) -> Map {
    let spec = Rooms { max: 10, w: (8, 16), h: (6, 11), winding: false };
    let (mut m, rooms) = rooms_and_corridors(rng, Theme::Undercroft, &spec, across);
    for &(min, size) in &rooms {
        if size.x < 7 || size.y < 6 {
            continue;
        }
        // Pillars two tiles in from the walls, every third tile. Each stands
        // alone in open floor, so none can cut a path.
        for y in (min.y + 2..min.y + size.y - 2).step_by(3) {
            for x in (min.x + 2..min.x + size.x - 2).step_by(3) {
                let p = ivec2(x, y);
                if p != m.start && DIRS8.iter().all(|d| m.tile(p + *d) == Tile::Floor) {
                    m.set(p, Tile::Wall);
                }
            }
        }
    }
    for &(min, size) in rooms.iter().skip(1) {
        if rng.chance(0.15) {
            moss(&mut m, rng, min, size);
        }
    }
    m
}

fn crypt(rng: &mut Rng, across: Option<Vec2>) -> Map {
    let spec = Rooms { max: 14, w: (5, 13), h: (4, 9), winding: false };
    let (mut m, rooms) = rooms_and_corridors(rng, Theme::Crypt, &spec, across);

    for &(min, size) in rooms.iter().skip(1) {
        if rng.chance(0.25) {
            moss(&mut m, rng, min, size);
        } else if rng.chance(0.2) && size.x >= 7 && size.y >= 5 {
            // Flooded room: an elliptical pool in the middle.
            let c = min.as_vec2() + size.as_vec2() / 2.0;
            let r = size.as_vec2() / 2.0 - 1.0;
            for y in min.y..min.y + size.y {
                for x in min.x..min.x + size.x {
                    let d = (ivec2(x, y).as_vec2() + 0.5 - c) / r;
                    if d.length_squared() < 1.0 {
                        m.set(ivec2(x, y), Tile::Water);
                    }
                }
            }
        }
    }
    niches(&mut m, rng, &rooms, 0.35);
    m
}

/// The deepest stonework: many cramped rooms, long crooked passages, and
/// burial niches everywhere. Nothing grows and little water gets in.
fn ossuary(rng: &mut Rng, across: Option<Vec2>) -> Map {
    let spec = Rooms { max: 22, w: (3, 8), h: (3, 6), winding: true };
    let (mut m, rooms) = rooms_and_corridors(rng, Theme::Ossuary, &spec, across);
    niches(&mut m, rng, &rooms, 0.6);
    m
}

pub const HALL_SIZE: IVec2 = IVec2::new(15, 11);

/// Clears the Warden's hall: a wide, open room around the stair down, so the
/// Warden is met with space to dodge it. Four pillars stand in it, each alone
/// in open floor, to duck behind. The stair moves to the far side of the hall.
fn warden_hall(m: &mut Map) {
    let size = HALL_SIZE;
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
    for p in [ivec2(3, 3), ivec2(size.x - 4, 3), ivec2(3, size.y - 4), ivec2(size.x - 4, size.y - 4)] {
        m.set(min + p, Tile::Wall);
    }
    // The stair goes in the middle of whichever wall of the hall lies farthest
    // from the start, so the Warden stands guard with the hall spread before it.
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
/// A closet's mouth is at least this many steps from the arrival point.
const CLOSET_MIN_DIST: i32 = 14;

/// Cuts a monster closet into solid rock beside open floor: a chamber of two or
/// three tiles each way behind a one-tile mouth, out of sight until the player
/// stands in the doorway. Gives up quietly if no spot fits.
fn closet(m: &mut Map, rng: &mut Rng, dist: &[i32]) {
    for _ in 0..400 {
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
        if !solid || m.tile(mouth) != Tile::Wall {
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

/// Share of worked-stone rooms whose doorways get doors.
const DOOR_ROOMS: f32 = 0.35;
/// Share of doors left standing open when the level is made.
const DOORS_OPEN: f32 = 0.25;

/// Hangs doors in the doorways of some rooms. A room only gets them if every
/// way in is a plain one-tile gap in its wall, so a room with doors can only be
/// entered through them; one with a wider breach, or whose doorway would lead
/// straight into a monster closet or the Warden's hall, is left open.
fn hang_doors(m: &mut Map, rng: &mut Rng) {
    for (min, size) in m.rooms.clone() {
        if !rng.chance(DOOR_ROOMS) {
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
            if m.tile(p + out) == Tile::Wall {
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
            m.set(pos, if rng.chance(DOORS_OPEN) { Tile::OpenDoor } else { Tile::Door });
            let i = m.idx(pos);
            m.decor[i] = Decor::None;
            m.doors.push(Doorway { pos, tampered: false, closing: 0.0 });
        }
    }
}

/// How a worked-stone room is furnished.
#[derive(Clone, Copy)]
enum Furnishing {
    Bare,
    /// A runner down the hall (the undercroft's cellars).
    Rug,
    /// Candles in the corners under a banner.
    Shrine,
    /// Cobwebs and fallen stone: long forgotten.
    Webbed,
    /// Kept as some creature's haunt (see `dress`).
    Kept(Haunt),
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

/// Dresses each room by theme so rooms read apart, some of them as the haunts
/// of what lives down here, and scatters a little growth and fallen rock
/// through the caves, with a few lairs among it.
fn furnish(m: &mut Map, rng: &mut Rng) {
    use Furnishing::*;
    use Haunt::*;
    if m.theme.is_cave() {
        let mushrooms = match m.theme {
            Theme::Caverns => 0.05,
            Theme::DrownedCaves => 0.02,
            _ => 0.0,
        };
        for i in 0..m.tiles.len() {
            let p = m.pos(i);
            let walls = DIRS8.iter().filter(|&&d| m.tile(p + d) == Tile::Wall).count();
            if m.tiles[i] != Tile::Floor || walls < 3 {
                continue;
            }
            if rng.chance(mushrooms) {
                m.decor[i] = Decor::Mushrooms;
            } else if rng.chance(0.025) {
                m.decor[i] = Decor::Rubble;
            }
        }
        lairs(m, rng);
        return;
    }
    // The haunts lean towards whatever is commonest at these depths.
    let styles: &[(Furnishing, i32)] = match m.theme {
        Theme::Undercroft => &[(Rug, 4), (Shrine, 2), (Webbed, 2), (Bare, 2), (Kept(Rats), 2), (Kept(Slimes), 1)],
        Theme::Crypt => &[
            (Kept(Dead), 4),
            (Shrine, 2),
            (Webbed, 2),
            (Bare, 2),
            (Kept(Goblins), 2),
            (Kept(Rats), 1),
            (Kept(Slimes), 1),
        ],
        _ => &[
            (Kept(Dead), 5),
            (Shrine, 1),
            (Webbed, 2),
            (Bare, 1),
            (Kept(Goblins), 2),
            (Kept(Rats), 1),
            (Kept(Slimes), 1),
        ],
    };
    for (min, size) in m.rooms.clone() {
        let max = min + size - 1;
        let mid = min + size / 2;
        match weighted(rng, styles) {
            Bare => {}
            Rug => {
                for x in min.x + 1..max.x {
                    put(m, ivec2(x, mid.y), Decor::Rug);
                }
            }
            Shrine => {
                for p in [min, ivec2(max.x, min.y), ivec2(min.x, max.y), max] {
                    put(m, p, Decor::Candles);
                }
                hang(m, ivec2(mid.x, min.y - 1), Decor::Banner);
                if size.x >= 9 {
                    hang(m, ivec2(min.x + size.x / 4, min.y - 1), Decor::Banner);
                    hang(m, ivec2(max.x - size.x / 4, min.y - 1), Decor::Banner);
                }
            }
            Webbed => {
                put(m, min, Decor::Cobweb { right: false });
                put(m, ivec2(max.x, min.y), Decor::Cobweb { right: true });
                for _ in 0..rng.range(2, 5) {
                    put(m, min + ivec2(rng.range(0, size.x), rng.range(0, size.y)), Decor::Rubble);
                }
            }
            Kept(haunt) => {
                // A room the Warden's hall swallowed may have nowhere left to dress.
                if dress(m, rng, min, size, haunt) {
                    m.haunts.push((min, size, haunt));
                }
            }
        }
    }
}

/// Half the width of a cave lair.
const LAIR_REACH: i32 = 4;

/// Marks out a few lairs in the caves, well apart and away from the arrival
/// point, and dresses each as some creature's haunt.
fn lairs(m: &mut Map, rng: &mut Rng) {
    use Haunt::*;
    let kinds: &[(Haunt, i32)] = match m.theme {
        Theme::Caverns => &[(Bats, 3), (Slimes, 2), (Rats, 2), (Goblins, 2), (Dead, 1)],
        Theme::DrownedCaves => &[(Bats, 2), (Slimes, 3), (Rats, 1), (Goblins, 1), (Dead, 1)],
        _ => &[(Crawlers, 3), (Bats, 2), (Goblins, 1), (Slimes, 1), (Dead, 1)],
    };
    let dist = m.distances(m.start);
    let reach = IVec2::splat(LAIR_REACH);
    let mut centres: Vec<IVec2> = Vec::new();
    for _ in 0..rng.range(3, 6) {
        let spot = (0..60).find_map(|_| {
            let p = m.random_tile(rng, |t| t == Tile::Floor)?;
            let far = dist[m.idx(p)] != i32::MAX && dist[m.idx(p)] >= 12;
            let apart = centres.iter().all(|c| (*c - p).abs().max_element() > LAIR_REACH * 2);
            (far && apart && !m.in_hall(p) && !m.in_closet(p)).then_some(p)
        });
        let Some(c) = spot else { break };
        centres.push(c);
        let min = (c - reach).max(IVec2::ONE);
        let size = (c + reach + 1).min(ivec2(m.w - 1, m.h - 1)) - min;
        let haunt = weighted(rng, kinds);
        if dress(m, rng, min, size, haunt) {
            m.haunts.push((min, size, haunt));
        }
    }
}

/// Furnishes the area `min..min + size` as `haunt`'s. A room is laid out along
/// its walls; a lair or closet is strewn. Only bare floor is furnished. Returns
/// whether anything was placed.
pub fn dress(m: &mut Map, rng: &mut Rng, min: IVec2, size: IVec2, haunt: Haunt) -> bool {
    let furnished = |m: &Map| {
        (min.y - 1..min.y + size.y)
            .flat_map(|y| (min.x..min.x + size.x).map(move |x| ivec2(x, y)))
            .filter(|&p| m.decor(p) != Decor::None)
            .count()
    };
    let before = furnished(m);
    let room = m.rooms.contains(&(min, size));
    let max = min + size - 1;
    let mid = min + size / 2;
    let area = size.x * size.y;
    // Graves in the crypts' rooms, heaped bones in the ossuary's.
    let graves = room && rng.chance(if m.theme == Theme::Ossuary { 0.25 } else { 0.85 });
    let mut strew = |m: &mut Map, d: Decor, n: i32, by_wall: bool| scatter(m, rng, min, size, d, n, by_wall);
    match haunt {
        Haunt::Dead => {
            if graves {
                for y in (min.y + 1..max.y).step_by(2) {
                    for x in (min.x + 1..max.x).step_by(2) {
                        let stone = if (x * 7 + y * 3) % 5 < 2 { Decor::Headstone } else { Decor::Slab };
                        put(m, ivec2(x, y), stone);
                    }
                }
            } else {
                if room {
                    for x in (min.x..=max.x).filter(|x| (x - min.x) % 2 == 1) {
                        hang(m, ivec2(x, min.y - 1), Decor::Shelf);
                    }
                }
                strew(m, Decor::BonePile, 1 + area / 14, true);
                strew(m, Decor::Bones, area / 8, false);
            }
        }
        Haunt::Goblins => {
            if room {
                put(m, ivec2(mid.x, min.y), Decor::Chest);
                if size.y >= 5 && size.x >= 5 {
                    for y in min.y + 1..max.y {
                        put(m, ivec2(mid.x, y), Decor::Rug);
                    }
                }
            } else {
                strew(m, Decor::Chest, 1, true);
            }
            strew(m, Decor::Coins, (1 + area / 14).min(4), false);
            strew(m, Decor::Goblets, 1 + area / 30, false);
        }
        Haunt::Rats => {
            strew(m, Decor::Nest, 1 + area / 20, true);
            strew(m, Decor::Sack, 1 + area / 24, true);
            strew(m, Decor::Bones, area / 14, false);
        }
        Haunt::Slimes => {
            strew(m, Decor::Ooze, 2 + area / 10, false);
            strew(m, Decor::Urn, 1 + area / 20, true);
        }
        Haunt::Bats => {
            strew(m, Decor::Stalagmite, 2 + area / 10, true);
            strew(m, Decor::Bones, area / 12, false);
        }
        Haunt::Crawlers => {
            strew(m, Decor::Boulder, 2 + area / 12, true);
            strew(m, Decor::Rubble, area / 10, false);
        }
    }
    furnished(m) > before
}

/// Lays up to `n` of `d` on bare floor at random in the area `min..min + size`,
/// if `by_wall` only where a wall is beside it.
fn scatter(m: &mut Map, rng: &mut Rng, min: IVec2, size: IVec2, d: Decor, n: i32, by_wall: bool) {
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

/// Lays floor decor on bare floor outside the Warden's hall.
fn put(m: &mut Map, p: IVec2, d: Decor) {
    if m.tile(p) == Tile::Floor && m.decor(p) == Decor::None && !m.in_hall(p) {
        let i = m.idx(p);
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
        m.set(p, Tile::Grass);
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
            if m.tile(p) == Tile::Wall && solid && (p.x + p.y) % 2 == 0 && rng.chance(chance) {
                m.set(p, Tile::Floor);
            }
        }
    }
}

/// Corridor between two points: one L-bend, or a crooked chain of them.
fn corridor(m: &mut Map, rng: &mut Rng, a: IVec2, b: IVec2, winding: bool) {
    if !winding {
        tunnel(m, rng, a, b);
        return;
    }
    let mut from = a;
    for _ in 0..rng.range(1, 3) {
        let jitter = ivec2(rng.range(-8, 9), rng.range(-6, 7));
        let mid = ((from + b) / 2 + jitter).clamp(ivec2(1, 1), ivec2(m.w - 2, m.h - 2));
        tunnel(m, rng, from, mid);
        from = mid;
    }
    tunnel(m, rng, from, b);
}

/// Digs a corridor from `a` to `b` along the cheapest path. Open ground is
/// cheapest to reuse and fresh rock dearer, while rock beside open ground costs
/// far more, so a corridor joins or crosses those already dug rather than
/// running alongside them or along a room's wall. Turns cost a little, so it
/// runs straight where it can.
fn tunnel(m: &mut Map, rng: &mut Rng, a: IVec2, b: IVec2) {
    let open = |p: IVec2| m.tile(p) != Tile::Wall;
    let cost: Vec<i32> = (0..m.tiles.len())
        .map(|i| {
            let p = m.pos(i);
            if p.x < 1 || p.y < 1 || p.x > m.w - 2 || p.y > m.h - 2 {
                return i32::MAX;
            }
            if open(p) {
                return 2;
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

/// Knobs for the cellular-automata levels.
struct Caves {
    /// Chance each cell starts as rock; lower means bigger open chambers.
    fill: f32,
    /// (count range, steps per blob) for moss and for water.
    grass: ((i32, i32), (i32, i32)),
    water: ((i32, i32), (i32, i32)),
}

const CAVERNS: Caves = Caves { fill: 0.45, grass: ((4, 8), (30, 90)), water: ((2, 5), (20, 70)) };
/// Half the floor under black water.
const DROWNED: Caves = Caves { fill: 0.45, grass: ((1, 3), (20, 50)), water: ((8, 12), (70, 160)) };
/// Wide open dark, with only a little pale growth.
const HOLLOWS: Caves = Caves { fill: 0.41, grass: ((1, 3), (15, 40)), water: ((1, 3), (15, 40)) };

fn caverns(rng: &mut Rng, theme: Theme, spec: &Caves, across: Option<Vec2>) -> Map {
    loop {
        let mut m = Map::filled(theme);
        for y in 1..m.h - 1 {
            for x in 1..m.w - 1 {
                if !rng.chance(spec.fill) {
                    m.set(ivec2(x, y), Tile::Floor);
                }
            }
        }

        // Classic 4-5 rule; early passes also fill large open areas with pillars.
        for pass in 0..6 {
            let prev = m.tiles.clone();
            for y in 1..m.h - 1 {
                for x in 1..m.w - 1 {
                    let near = walls_around(&prev, x, y, 1);
                    let wall = near >= 5 || (pass < 4 && walls_around(&prev, x, y, 2) <= 2);
                    m.set(ivec2(x, y), if wall { Tile::Wall } else { Tile::Floor });
                }
            }
        }

        if keep_largest_region(&mut m) < (m.w * m.h) as usize * 35 / 100 {
            continue;
        }

        for _ in 0..rng.range(spec.grass.0.0, spec.grass.0.1) {
            drunk_blob(&mut m, rng, Tile::Grass, spec.grass.1);
        }
        for _ in 0..rng.range(spec.water.0.0, spec.water.0.1) {
            drunk_blob(&mut m, rng, Tile::Water, spec.water.1);
        }
        // Arrive against a mass of rock rather than out in the open, so the
        // level sign has darkness to sit in (the open hollows have little). On
        // a level laid out across, look only in the back fifth of the cave.
        let mut floor: Vec<IVec2> =
            (0..m.tiles.len()).filter(|&i| m.tiles[i] == Tile::Floor).map(|i| m.pos(i)).collect();
        if let Some(u) = across {
            let depth: Vec<(IVec2, f32)> = along(u, floor.iter().copied()).collect();
            let (lo, hi) = depth.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &(_, d)| (lo.min(d), hi.max(d)));
            floor = depth.into_iter().filter(|&(_, d)| d <= lo + (hi - lo) / 5.0).map(|(p, _)| p).collect();
        }
        m.start = (0..40)
            .map(|_| floor[rng.range(0, floor.len() as i32) as usize])
            .max_by_key(|&p| walls_around(&m.tiles, p.x, p.y, 6))
            .unwrap_or(ivec2(m.w / 2, m.h / 2));
        return m;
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
                for (i, t) in m.tiles.iter().enumerate() {
                    assert!(
                        !t.walkable() || dist[i] != i32::MAX,
                        "seed {seed} depth {depth}: unreachable tile at {:?}",
                        m.pos(i)
                    );
                }
            }
        }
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
    fn themes_follow_the_depth_bands() {
        let themes: Vec<Theme> = (0..=10).map(Theme::for_depth).collect();
        use Theme::*;
        #[rustfmt::skip]
        let expected = [Town, Undercroft, Crypt, Crypt, Ossuary, Ossuary, Caverns, DrownedCaves, BlackHollows, BlackHollows, BlackHollows];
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
            assert_eq!(m.tile(m.shop_sign), Tile::Wall, "seed {seed}: the shop sign hangs in the air");
            assert_eq!(m.tile(m.well), Tile::Water, "seed {seed}: the well is plain water until found");
            assert!(m.tile(m.well + ivec2(0, -1)).walkable(), "seed {seed}: no room beside the well");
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
            assert_eq!(m.tile(m.tavern_sign), Tile::Wall, "seed {seed}: the tavern sign hangs in the air");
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
                        // Every other gap in the wall is a niche, leading nowhere.
                        for p in others {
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
                let steps = m.distances(m.start)[m.idx(m.rope)];
                assert!((1..=2).contains(&steps), "seed {seed} depth {depth}: rope {steps} steps from the ladder");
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
    fn some_levels_have_a_monster_closet_behind_a_narrow_mouth() {
        let mut levels = 0;
        let mut with = 0;
        for seed in 0..40 {
            for depth in 1..=12 {
                let m = generate(depth, &mut Rng::new(seed * 100 + depth as u64));
                levels += 1;
                with += !m.closets.is_empty() as i32;
                let dist = m.distances(m.start);
                for &(min, size) in &m.closets {
                    assert!(size.cmpge(ivec2(2, 2)).all() && size.cmple(ivec2(3, 3)).all(), "closet of {size}");
                    // Every tile inside is open and reachable; exactly one tile
                    // of the ring around it is open: the mouth.
                    let ring: Vec<IVec2> = (min.y - 1..=min.y + size.y)
                        .flat_map(|y| (min.x - 1..=min.x + size.x).map(move |x| ivec2(x, y)))
                        .filter(|&p| !(p.cmpge(min).all() && p.cmplt(min + size).all()))
                        .collect();
                    let mouths: Vec<&IVec2> = ring.iter().filter(|&&p| m.tile(p).walkable()).collect();
                    assert_eq!(mouths.len(), 1, "seed {seed} depth {depth}: closet mouths {mouths:?}");
                    assert!(dist[m.idx(*mouths[0])] >= CLOSET_MIN_DIST, "seed {seed} depth {depth}: closet too near");
                    assert!(!m.in_hall(*mouths[0] + ivec2(1, 0)) || !m.in_hall(*mouths[0] - ivec2(1, 0)));
                }
            }
        }
        let share = with as f32 / levels as f32;
        assert!((0.15..=0.5).contains(&share), "{share:.2} of levels have a closet");
    }

    /// The furnishings that give a haunt away.
    fn marks(haunt: Haunt) -> &'static [Decor] {
        match haunt {
            Haunt::Rats => &[Decor::Nest, Decor::Sack],
            Haunt::Slimes => &[Decor::Ooze, Decor::Urn],
            Haunt::Goblins => &[Decor::Chest, Decor::Coins, Decor::Goblets],
            Haunt::Dead => &[Decor::Headstone, Decor::Slab, Decor::BonePile, Decor::Bones, Decor::Shelf],
            Haunt::Bats => &[Decor::Stalagmite, Decor::Bones],
            Haunt::Crawlers => &[Decor::Boulder, Decor::Rubble],
        }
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
                        .filter(|&p| marks(haunt).contains(&m.decor(p)))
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
        assert_eq!(seen.len(), 6, "every kind of haunt turns up somewhere: {seen:?}");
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
}
