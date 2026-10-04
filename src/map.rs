//! Tile map and level generation.
//!
//! Depth 0 is the town of Hollowmere, laid out by hand. Odd depths are
//! rooms-and-corridors crypts; even depths are cellular-automata caverns. Both
//! get decorative grass and shallow water (which slows movement).

use crate::rng::Rng;
use macroquad::prelude::{IVec2, Rect, ivec2, vec2};
use std::collections::VecDeque;

pub const MAP_W: i32 = 72;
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Wall,
    Floor,
    Grass,
    Water,
    /// Leads down: the abbey stair in town, the way deeper in the dungeon.
    Stairs,
    /// The rope back up to town, at each dungeon level's arrival point.
    StairsUp,
    Tree,
    /// Wooden floorboards inside town buildings.
    Wood,
    Door,
    /// The rope of the abbey's great bell, in the town's bell tower.
    BellRope,
}

impl Tile {
    pub fn walkable(self) -> bool {
        !matches!(self, Tile::Wall | Tile::Tree)
    }

    pub fn opaque(self) -> bool {
        self == Tile::Wall
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Town,
    Crypt,
    Caverns,
}

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Theme::Town => "Hollowmere",
            Theme::Crypt => "Crypt",
            Theme::Caverns => "Caverns",
        }
    }
}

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
    /// Town only: home tiles for the townsfolk, in `townsfolk::ALL` order.
    pub npc_spots: Vec<IVec2>,
    /// Town only: where the great bell's rope hangs in the bell tower.
    pub bell: IVec2,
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
            npc_spots: Vec::new(),
            bell: IVec2::ZERO,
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

    pub fn is_visible(&self, p: IVec2) -> bool {
        self.in_bounds(p) && self.visible[self.idx(p)]
    }

    /// Terrain-only movement check. Diagonal steps may not cut wall corners.
    pub fn can_step(&self, from: IVec2, d: IVec2) -> bool {
        self.tile(from + d).walkable()
            && (d.x == 0
                || d.y == 0
                || (self.tile(from + ivec2(d.x, 0)).walkable() && self.tile(from + ivec2(0, d.y)).walkable()))
    }

    /// BFS step distance from `from` to every tile (`i32::MAX` if unreachable).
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
                if !self.can_step(p, dir) {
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
    let mut map = if depth % 2 == 1 { crypt(rng) } else { caverns(rng) };

    // Stairs go on the reachable tile farthest from the start, and a rope back
    // up to town hangs where the player arrives.
    let dist = map.distances(map.start);
    let far = (0..dist.len())
        .filter(|&i| dist[i] != i32::MAX && map.tiles[i] != Tile::Water)
        .max_by_key(|&i| dist[i])
        .map(|i| map.pos(i))
        .unwrap_or(map.start);
    map.set(far, Tile::Stairs);
    map.exit = far;
    map.set(map.start, Tile::StairsUp);

    for v in map.variant.iter_mut() {
        *v = rng.range(0, 4) as u8;
    }
    map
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

    // The bell tower, still standing west of the ruin, with the great bell's rope.
    building(&mut m, ivec2(13, 3), ivec2(17, 8), Tile::Floor, Some(ivec2(15, 8)));
    m.bell = ivec2(15, 5);
    m.set(m.bell, Tile::BellRope);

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

    // Houses, each with a door onto the street.
    building(&mut m, ivec2(6, 13), ivec2(16, 18), Tile::Wood, Some(ivec2(11, 18))); // The shop.
    building(&mut m, ivec2(39, 12), ivec2(47, 18), Tile::Wood, Some(ivec2(43, 18)));
    building(&mut m, ivec2(39, 23), ivec2(47, 29), Tile::Wood, Some(ivec2(43, 23)));
    building(&mut m, ivec2(6, 24), ivec2(14, 30), Tile::Wood, Some(ivec2(10, 24)));

    // The well and the pond.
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
    ];
    for p in m.npc_spots.clone() {
        if !m.tile(p).walkable() {
            m.set(p, Tile::Grass);
        }
    }

    // Fill any pockets the ragged forest edge sealed off.
    let dist = m.distances(m.start);
    for (tile, &d) in m.tiles.iter_mut().zip(&dist) {
        if tile.walkable() && d == i32::MAX {
            *tile = Tile::Tree;
        }
    }

    // Home turf: the whole town is known from the start.
    m.explored.fill(true);
    for v in m.variant.iter_mut() {
        *v = rng.range(0, 4) as u8;
    }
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

fn crypt(rng: &mut Rng) -> Map {
    let mut m = Map::filled(Theme::Crypt);
    let mut rooms: Vec<(IVec2, IVec2)> = Vec::new(); // (min corner, size)

    for _ in 0..400 {
        if rooms.len() >= 14 {
            break;
        }
        let size = ivec2(rng.range(5, 13), rng.range(4, 9));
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
        if let Some(&(pm, ps)) = rooms.last() {
            tunnel(&mut m, rng, pm + ps / 2, min + size / 2);
        }
        rooms.push((min, size));
    }

    // A few extra connections so the layout has loops.
    for _ in 0..3 {
        let a = rooms[rng.range(0, rooms.len() as i32) as usize];
        let b = rooms[rng.range(0, rooms.len() as i32) as usize];
        tunnel(&mut m, rng, a.0 + a.1 / 2, b.0 + b.1 / 2);
    }

    for &(min, size) in rooms.iter().skip(1) {
        if rng.chance(0.25) {
            // Mossy room.
            for _ in 0..size.x * size.y / 3 {
                let p = min + ivec2(rng.range(0, size.x), rng.range(0, size.y));
                m.set(p, Tile::Grass);
            }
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

    m.start = rooms[0].0 + rooms[0].1 / 2;
    m
}

/// L-shaped corridor between two points.
fn tunnel(m: &mut Map, rng: &mut Rng, a: IVec2, b: IVec2) {
    let corner = if rng.chance(0.5) { ivec2(b.x, a.y) } else { ivec2(a.x, b.y) };
    for (from, to) in [(a, corner), (corner, b)] {
        let step = (to - from).signum();
        let mut p = from;
        loop {
            if m.tile(p) == Tile::Wall {
                m.set(p, Tile::Floor);
            }
            if p == to {
                break;
            }
            p += step;
        }
    }
}

fn caverns(rng: &mut Rng) -> Map {
    loop {
        let mut m = Map::filled(Theme::Caverns);
        for y in 1..m.h - 1 {
            for x in 1..m.w - 1 {
                if !rng.chance(0.45) {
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

        for _ in 0..rng.range(4, 8) {
            drunk_blob(&mut m, rng, Tile::Grass, (30, 90));
        }
        for _ in 0..rng.range(2, 5) {
            drunk_blob(&mut m, rng, Tile::Water, (20, 70));
        }
        m.start = m.random_tile(rng, |t| t == Tile::Floor).unwrap_or(ivec2(m.w / 2, m.h / 2));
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
            for depth in 1..=6 {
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

    #[test]
    fn town_is_connected_with_reachable_abbey_stair_and_townsfolk() {
        for seed in 0..10 {
            let m = generate(0, &mut Rng::new(seed));
            assert_eq!(m.theme, Theme::Town);
            assert_eq!(m.tile(m.exit), Tile::Stairs);
            let dist = m.distances(m.start);
            assert_ne!(dist[m.idx(m.exit)], i32::MAX, "seed {seed}: abbey stair unreachable");
            assert!(m.tile(m.exit + ivec2(0, 1)).walkable(), "seed {seed}: no room below the stair");
            assert_eq!(m.tile(m.bell), Tile::BellRope);
            assert_ne!(dist[m.idx(m.bell)], i32::MAX, "seed {seed}: bell rope unreachable");
            for &p in &m.npc_spots {
                assert_ne!(dist[m.idx(p)], i32::MAX, "seed {seed}: townsperson at {p} unreachable");
            }
            for (i, t) in m.tiles.iter().enumerate() {
                assert!(!t.walkable() || dist[i] != i32::MAX, "seed {seed}: pocket at {:?}", m.pos(i));
            }
        }
    }

    #[test]
    fn dungeon_levels_have_a_rope_up_at_the_start() {
        let mut rng = Rng::new(5);
        for depth in 1..=4 {
            let m = generate(depth, &mut rng);
            assert_eq!(m.tile(m.start), Tile::StairsUp);
            assert_eq!(m.tile(m.exit), Tile::Stairs);
        }
    }

    #[test]
    fn border_is_solid() {
        let mut rng = Rng::new(3);
        for depth in 1..=4 {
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
