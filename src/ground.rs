//! The ground of a floor: rooms, passages and caves arranged to a `Shape`, and what sort of places that leaves. A
//! child of `map.rs`, which furnishes what is made here.
//!
//! A floor is made to a `Brief`: the shape it takes, and the kinds of place it must hold for what is planned there
//! (see `night.rs`). The generators don't build such places on purpose. They make a floor, `survey` finds what is on
//! it, and another is made if something is wanting, so any generator serves any plan.

use super::*;
use crate::content::shapes::{Ground, Outline, Rock, Rooms, Shape, Stone, StonePlan};

/// How many floors are made in search of one that has all it should. The best of them is kept.
const TRIES: usize = 8;

/// What a floor is to be.
#[derive(Clone, PartialEq, Debug)]
pub struct Brief {
    pub shape: Shape,
    /// The kinds of place it needs, one for each time a kind is listed.
    pub wants: Vec<Want>,
}

impl Brief {
    /// Any shape that suits `theme`, as the dice fall, with nothing asked of it.
    pub fn any(theme: Theme, rng: &mut Rng) -> Brief {
        Brief { shape: weighted(rng, theme.def().shapes), wants: Vec::new() }
    }
}

/// A kind of place something can be set in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// Room to move, more than one way in, and the way down need not cross it.
    Arena,
    /// One narrow way in, and nothing beyond it.
    Nook,
    /// Somewhere that can be left one way and come back to by another.
    Loop,
}

/// A roomy part of a floor: a room, or a stretch of open cave. These are the facts a planner needs to choose where
/// something should happen, whatever it is; they are taken once, before the floor is furnished.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Place {
    pub min: IVec2,
    pub size: IVec2,
    /// Open floor in it, in tiles.
    pub floor: i32,
    /// Ways in, a wide one counting for more.
    pub ways: i32,
    /// It lies on a circuit.
    pub looped: bool,
    /// The way from the ladder to the stair can't be walked without crossing it.
    pub choke: bool,
    /// Steps from the ladder.
    pub away: i32,
}

/// Every this many tiles of a wide opening is another way in.
const WIDE: i32 = 8;
/// Nearer the ladder than this and nothing can be set there.
const NEAREST: i32 = 9;

impl Place {
    pub fn suits(&self, want: Want) -> bool {
        self.away >= NEAREST
            && match want {
                Want::Arena => self.ways >= 2 && !self.choke && self.floor >= 30,
                Want::Nook => self.ways == 1 && !self.choke && self.floor >= 12,
                Want::Loop => self.looped && self.floor >= 15,
            }
    }
}

/// How many of `wants` can be met at once, each in a place of its own.
fn met(places: &[Place], wants: &[Want]) -> usize {
    let mut taken = Vec::new();
    // The hardest to please choose first: those with the fewest places that would do.
    let mut wants = wants.to_vec();
    wants.sort_by_key(|&w| places.iter().filter(|p| p.suits(w)).count());
    for want in wants {
        if let Some(n) = (0..places.len()).find(|n| !taken.contains(n) && places[*n].suits(want)) {
            taken.push(n);
        }
    }
    taken.len()
}

/// Makes a floor to `brief`: the ground, the ways in and out, and the boss's hall if it is held there.
pub(super) fn break_ground(brief: &Brief, depth: i32, rng: &mut Rng) -> Map {
    let mut best: Option<(usize, Map)> = None;
    for _ in 0..TRIES {
        let mut m = lay_out(brief.shape, depth, rng);
        m.places = survey(&m);
        let met = met(&m.places, &brief.wants);
        if met == brief.wants.len() {
            return m;
        }
        if best.as_ref().is_none_or(|&(most, _)| met > most) {
            best = Some((met, m));
        }
    }
    best.expect("at least one try").1
}

fn lay_out(shape: Shape, depth: i32, rng: &mut Rng) -> Map {
    let theme = Theme::for_depth(depth);
    // Most levels are laid out across the map: the way in near one edge, the
    // way down near the far one, so the straight route crosses the level and
    // the side rooms hang off it. Now and then the two fall where they may.
    let across = if runs_lengthwise(shape) {
        // End to end, more often the long way than the short.
        let along = if rng.chance(0.7) { Vec2::X } else { Vec2::Y };
        Some(if rng.chance(0.5) { along } else { -along })
    } else {
        rng.chance(ACROSS_CHANCE).then(|| Vec2::from_angle(rng.f32() * std::f32::consts::TAU))
    };
    let mut map = match (&theme.def().layout, &shape.def().ground) {
        (Layout::Rooms(spec), Ground::Stone(stone)) => rooms_level(rng, theme, spec, stone, across),
        (Layout::Caves(spec), Ground::Rock(rock)) => caverns(rng, theme, spec, *rock, across),
        _ => unreachable!("{shape:?} doesn't suit {theme:?}: see ThemeDef::shapes"),
    };
    map.shape = Some(shape);

    // The stairs go on the reachable tile farthest from the ladder, or across the map:
    // the farthest of the tiles nearest the start's mirror image.
    let dist = map.distances(map.start);
    // On worked stone it is in a room, never half way along a passage.
    let roomy =
        |p: IVec2| map.rooms.is_empty() || map.rooms.iter().any(|&(o, s)| p.cmpge(o).all() && p.cmplt(o + s).all());
    let dry: Vec<usize> =
        (0..dist.len()).filter(|&i| dist[i] != i32::MAX && map.tiles[i] != Tile::Water && roomy(map.pos(i))).collect();
    let mirror = ivec2(map.w - 1, map.h - 1) - map.start;
    let gap = |i: usize| (map.pos(i) - mirror).as_vec2().length();
    let nearest = dry.iter().map(|&i| gap(i)).fold(f32::MAX, f32::min);
    map.exit = dry
        .iter()
        .copied()
        .filter(|&i| across.is_none() || gap(i) <= nearest + ACROSS_SLACK)
        .max_by_key(|&i| dist[i])
        .map(|i| map.pos(i))
        .unwrap_or(map.start);
    if depth == QUEST.boss.depth {
        boss_hall(&mut map, &QUEST.boss.hall);
    }
    map
}

/// Whether a shape has two ends, for the ladder and the stair to stand at.
fn runs_lengthwise(shape: Shape) -> bool {
    match &shape.def().ground {
        Ground::Stone(stone) => matches!(stone.plan, StonePlan::Gallery | StonePlan::Wings),
        Ground::Rock(rock) => *rock == Rock::Gorge,
    }
}

// ------------------------------------------------------------------ worked stone

/// A room, as (min corner, size).
type Room = (IVec2, IVec2);

fn centre(r: Room) -> IVec2 {
    r.0 + r.1 / 2
}

/// Whether two rooms are less than `gap` tiles apart.
fn crowds(a: Room, b: Room, gap: i32) -> bool {
    (a.0 - gap).cmplt(b.0 + b.1).all() && (b.0 - gap).cmplt(a.0 + a.1).all()
}

/// Steps from one room to another, wall to wall: 0 if they overlap or touch.
fn apart(a: Room, b: Room) -> i32 {
    (a.0 - b.0 - b.1).max(b.0 - a.0 - a.1).max(IVec2::ZERO).element_sum()
}

/// The hall a gallery's rooms open off, the length of the map along `u`: the rectangle it takes up, and the stretches
/// of floor in it, each a step to one side of the last.
fn gallery(rng: &mut Rng, u: Vec2) -> (Room, Vec<Room>) {
    let (long, wide) = (rng.range(74, 84), 9);
    let lengthwise = u.x != 0.0;
    let (span, breadth) = if lengthwise { (MAP_W, MAP_H) } else { (MAP_H, MAP_W) };
    let len = span * long / 100;
    let (at, aside) = ((span - len) / 2, (breadth - wide) / 2 + rng.range(-5, 6));
    let turned = |x: i32, y: i32| if lengthwise { ivec2(x, y) } else { ivec2(y, x) };
    let stretches = rng.range(2, 4);
    let mut side = rng.range(0, 2);
    let mut floors = Vec::new();
    for n in 0..stretches {
        let (from, to) = (len * n / stretches, len * (n + 1) / stretches);
        // It runs on past the next one's beginning, so the two open wide on each other.
        let over = if n + 1 < stretches { 4 } else { 0 };
        let w = rng.range(4, 6);
        let off = if side == 0 { 0 } else { wide - w };
        floors.push((turned(at + from, aside + off), turned(to - from + over, w)));
        side = 1 - side;
        // Where two stretches stand either side of the middle, a landing joins them.
        if over > 0 {
            floors.push((turned(at + to, aside), turned(over, wide)));
        }
    }
    ((turned(at, aside), turned(len, wide)), floors)
}

/// Cuts a room to an outline within the rectangle it takes up. What is left always hangs together, middle and all.
fn cut(m: &mut Map, rng: &mut Rng, (min, size): Room, outline: Outline) {
    let mid = size / 2;
    let small = size.min_element() < 5;
    let mut keep = vec![true; (size.x * size.y) as usize];
    let mut trim = |lose: &dyn Fn(IVec2) -> bool| {
        for d in inside((IVec2::ZERO, size)) {
            if lose(d) {
                keep[(d.y * size.x + d.x) as usize] = false;
            }
        }
    };
    match outline {
        Outline::Square => {}
        _ if small => {}
        Outline::Joined => {
            // Each hall is about half the room's breadth, and lies to one side of the middle or the other, or on it.
            let mut hall = |across: i32, middle: i32| {
                let wide = rng.range((across * 2 / 5).max(3), (across * 3 / 5).max(3) + 1);
                let lo = (middle - wide + 1).max(0);
                let hi = middle.min(across - wide);
                let from = if rng.chance(0.7) { if rng.chance(0.5) { lo } else { hi } } else { rng.range(lo, hi + 1) };
                from..from + wide
            };
            let (row, column) = (hall(size.y, mid.y), hall(size.x, mid.x));
            trim(&|d| !row.contains(&d.y) && !column.contains(&d.x));
        }
        Outline::Round => {
            let (c, r) = ((size - 1).as_vec2() / 2.0, size.as_vec2() / 2.0 + 0.1);
            trim(&|d| ((d.as_vec2() - c) / r).length_squared() > 1.0);
        }
        Outline::Canted => {
            let cant = rng.range(1, (size.min_element() / 3).max(2) + 1);
            trim(&|d| {
                let e = d.min(size - 1 - d);
                e.x + e.y < cant
            });
        }
        Outline::Fallen => {
            // How far each wall has come in, wavering as it goes, and a heap in one corner.
            let mut worn = |along: i32, deep: i32| -> Vec<i32> {
                let mut depth = rng.range(0, 2);
                let mut step = |depth: &mut i32| {
                    *depth = (*depth + rng.range(-1, 2)).clamp(0, deep);
                    *depth
                };
                (0..along).map(|_| step(&mut depth)).collect()
            };
            let deep = |across: i32| (across / 4).min(2);
            let (top, bottom) = (worn(size.x, deep(size.y)), worn(size.x, deep(size.y)));
            let (left, right) = (worn(size.y, deep(size.x)), worn(size.y, deep(size.x)));
            let heap = ivec2(rng.range(0, 2), rng.range(0, 2)) * (size - 1);
            let reach = size.min_element() as f32 * (0.35 + rng.f32() * 0.25);
            trim(&|d| {
                let e = size - 1 - d;
                d.y < top[d.x as usize]
                    || e.y < bottom[d.x as usize]
                    || d.x < left[d.y as usize]
                    || e.x < right[d.y as usize]
                    || (d - heap).as_vec2().length() < reach
            });
        }
    }
    // The middle and all round it stay, and with them whatever they still join.
    let mut next: Vec<IVec2> = vec![mid];
    for d in inside((mid - 1, IVec2::splat(3))).filter(|d| d.cmpge(IVec2::ZERO).all() && d.cmplt(size).all()) {
        keep[(d.y * size.x + d.x) as usize] = true;
    }
    while let Some(d) = next.pop() {
        if d.cmplt(IVec2::ZERO).any() || d.cmpge(size).any() || !keep[(d.y * size.x + d.x) as usize] {
            continue;
        }
        keep[(d.y * size.x + d.x) as usize] = false;
        m.set(min + d, Tile::Floor);
        next.extend(DIRS8[..4].iter().map(|&s| d + s));
    }
}

/// How far a passage tile must be from every room to have a halt cut there, how big halts are, and the most a floor has.
const HALT_AWAY: i32 = 5;
const HALT: (i32, i32) = (4, 7);
const HALTS: usize = 3;

/// Breaks the longest bare passages with a small chamber on the way, and returns them.
fn halts(m: &mut Map, rng: &mut Rng, rooms: &[Room], outlines: &[(Outline, i32)]) -> Vec<Room> {
    let mut found: Vec<Room> = Vec::new();
    let passages: Vec<IVec2> = (0..m.tiles.len()).filter(|&i| m.tiles[i] == Tile::Floor).map(|i| m.pos(i)).collect();
    for _ in 0..200 {
        if found.len() == HALTS || passages.is_empty() {
            break;
        }
        let at = passages[rng.range(0, passages.len() as i32) as usize];
        let size = ivec2(rng.range(HALT.0, HALT.1), rng.range(HALT.0, HALT.1));
        let r: Room = (at - size / 2, size);
        let on_map = r.0.cmpgt(IVec2::ONE).all() && (r.0 + r.1).cmplt(ivec2(m.w, m.h) - 1).all();
        if on_map && rooms.iter().chain(&found).all(|&o| apart(r, o) >= HALT_AWAY) {
            let outline = weighted(rng, outlines);
            cut(m, rng, r, outline);
            found.push(r);
        }
    }
    found
}

/// How far off its nearest neighbour a room may stand, wall to wall.
const NEIGHBOURS: i32 = 6;

/// Rooms first, then corridors, to the shape's plan. Returns the map with its rooms;
/// the player starts in the first, which on a level laid out `across` is the rearmost.
fn rooms_and_corridors(rng: &mut Rng, theme: Theme, spec: &RoomsSpec, stone: &Stone, across: Option<Vec2>) -> Map {
    let mut m = Map::filled(theme);
    let own = Rooms { max: spec.max, w: spec.w, h: spec.h };
    let sizes = stone.rooms.as_ref().unwrap_or(&own);
    let middle = ivec2(m.w, m.h) / 2;
    let u = across.unwrap_or(Vec2::X);
    // No two rings bend alike.
    let bend = vec2(rng.range(29, 42) as f32, rng.range(28, 40) as f32) / 100.0;

    // What no other room may stand on, and where rooms may go besides.
    let hall = (stone.plan == StonePlan::Gallery).then(|| gallery(rng, u));
    let (hall, stretches) = hall.unzip();
    let mut rooms: Vec<Room> = Vec::new();
    if stone.plan == StonePlan::Ring {
        let size = ivec2(rng.range(7, 13), rng.range(6, 10));
        rooms.push((middle - size / 2 + ivec2(rng.range(-4, 5), rng.range(-2, 3)), size));
    }
    let fits = |r: Room| match stone.plan {
        StonePlan::Scattered | StonePlan::Gallery => true,
        StonePlan::Ring => {
            let off = (centre(r) - middle).as_vec2() / (vec2(m.w as f32, m.h as f32) * bend);
            (0.8..=1.25).contains(&off.length())
        }
        // Solid rock down the middle.
        StonePlan::Wings => {
            let half = (r.1.as_vec2() / 2.0).dot(u.abs());
            ((centre(r) - middle).as_vec2().dot(u)).abs() > half + 3.0
        }
    };
    for _ in 0..600 {
        if rooms.len() >= sizes.max {
            break;
        }
        let size = ivec2(rng.range(sizes.w.0, sizes.w.1), rng.range(sizes.h.0, sizes.h.1));
        let r = (ivec2(rng.range(1, m.w - size.x - 1), rng.range(1, m.h - size.y - 1)), size);
        // Each is set down close by another, so that the floor is rooms more than the ways between them.
        let close = |o: &Room| apart(r, *o) <= NEIGHBOURS;
        let side = |r: &Room| (centre(*r) - middle).as_vec2().dot(u) < 0.0;
        let placed = match stone.plan {
            StonePlan::Scattered => rooms.is_empty() || rooms.iter().any(close),
            StonePlan::Gallery => hall.iter().any(close),
            StonePlan::Ring => true,
            // Each wing grows from a room of its own.
            StonePlan::Wings => {
                let mut wing = rooms.iter().filter(|o| side(o) == side(&r)).peekable();
                wing.peek().is_none() || wing.any(close)
            }
        };
        if fits(r) && placed && !rooms.iter().chain(&hall).any(|&o| crowds(r, o, 2)) {
            rooms.push(r);
        }
    }
    for &room in &rooms {
        let outline = weighted(rng, spec.outlines);
        cut(&mut m, rng, room, outline);
    }
    for &(min, size) in stretches.iter().flatten() {
        fill(&mut m, min, min + size - 1, Tile::Floor);
    }

    // The room in the middle of a ring is never where one arrives.
    let heart = (stone.plan == StonePlan::Ring).then(|| rooms.remove(0));
    if let Some(u) = across
        && let Some((back, _)) =
            along(u, rooms.iter().map(|&r| centre(r))).enumerate().min_by(|a, b| a.1.1.total_cmp(&b.1.1))
    {
        rooms.swap(0, back);
    }

    let gap = |a: usize, b: usize| (centre(rooms[a]) - centre(rooms[b])).abs().element_sum();
    let everyone: Vec<usize> = (0..rooms.len()).collect();
    let mut links: Vec<(usize, usize)> = Vec::new();
    match stone.plan {
        StonePlan::Scattered => links = joined(&everyone, gap),
        StonePlan::Gallery => {
            let (min, size) = hall.expect("a gallery has its hall");
            for &r in &rooms {
                let door = inside((min, size))
                    .filter(|&p| stretches.iter().flatten().any(|&(o, s)| p.cmpge(o).all() && p.cmplt(o + s).all()))
                    .min_by_key(|&p| (p - centre(r)).abs().element_sum())
                    .expect("a hall has a floor");
                corridor(&mut m, rng, centre(r), door, spec.winding);
            }
        }
        StonePlan::Ring => {
            let angle = |r: usize| {
                let v = (centre(rooms[r]) - middle).as_vec2();
                v.y.atan2(v.x)
            };
            let mut round = everyone.clone();
            round.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
            links = round.iter().copied().zip(round.iter().copied().cycle().skip(1)).filter(|(a, b)| a != b).collect();
        }
        StonePlan::Wings => {
            let side = |&r: &usize| (centre(rooms[r]) - middle).as_vec2().dot(u) < 0.0;
            let (near, far): (Vec<usize>, Vec<usize>) = everyone.iter().partition(|r| side(r));
            links = joined(&near, gap);
            links.extend(joined(&far, gap));
            // Two crossings, as far apart as the rooms allow, each between the pair of rooms nearest one side.
            let edge = u.perp().abs();
            for edge in [edge, -edge] {
                let nearest = near
                    .iter()
                    .flat_map(|&a| far.iter().map(move |&b| (a, b)))
                    .min_by_key(|&(a, b)| {
                        let aside = (centre(rooms[a]) + centre(rooms[b])).as_vec2().dot(edge);
                        gap(a, b) * 2 + aside as i32
                    })
                    .filter(|l| !links.contains(l));
                links.extend(nearest);
            }
        }
    }
    for (a, b) in links.iter().copied() {
        corridor(&mut m, rng, centre(rooms[a]), centre(rooms[b]), spec.winding);
    }
    // A few loops, each between a room and one of its nearer neighbours that
    // it isn't already joined to, by a way of its own.
    for _ in 0..stone.loops {
        let a = rng.range(0, rooms.len() as i32) as usize;
        let same_side = |b: usize| {
            let off = |r: usize| (centre(rooms[r]) - middle).as_vec2().dot(u);
            stone.plan != StonePlan::Wings || off(a) * off(b) > 0.0
        };
        let mut near: Vec<usize> = (0..rooms.len())
            .filter(|&b| b != a && !links.contains(&(a, b)) && !links.contains(&(b, a)) && same_side(b))
            .collect();
        near.sort_by_key(|&b| gap(a, b));
        if let Some(&b) = near.get(rng.range(0, 3) as usize) {
            links.push((a, b));
            tunnel(&mut m, rng, centre(rooms[a]), centre(rooms[b]), APART);
        }
    }
    if let Some(heart) = heart {
        // One way in, from whichever room is nearest but the arrival room.
        let from = rooms.iter().skip(1).min_by_key(|&&r| (centre(r) - centre(heart)).abs().element_sum());
        corridor(&mut m, rng, centre(*from.unwrap_or(&rooms[0])), centre(heart), false);
    }

    m.start = centre(rooms[0]);
    rooms.extend(heart);
    rooms.extend(hall);
    let halts = halts(&mut m, rng, &rooms, spec.outlines);
    rooms.extend(halts);
    m.rooms = rooms;
    m
}

/// Links that join all of `rooms`, each room to the nearest already linked.
fn joined(rooms: &[usize], gap: impl Fn(usize, usize) -> i32) -> Vec<(usize, usize)> {
    let mut linked: Vec<usize> = rooms.first().copied().into_iter().collect();
    let mut links = Vec::new();
    while linked.len() < rooms.len() {
        let (from, to) = linked
            .iter()
            .flat_map(|&i| rooms.iter().filter(|j| !linked.contains(j)).map(move |&j| (i, j)))
            .min_by_key(|&(i, j)| gap(i, j))
            .expect("an unlinked room");
        links.push((from, to));
        linked.push(to);
    }
    links
}

/// How a room's pillars stand.
#[derive(Clone, Copy)]
enum Stand {
    /// Row on row.
    Rows,
    /// Down either side, the middle open.
    Aisle,
    /// Row on row once; some have fallen.
    Ruined,
}

/// A worked-stone level to `spec`: rooms and corridors, then pillars in the
/// rooms big enough, moss or a flood in each room but the first, and burial niches.
fn rooms_level(rng: &mut Rng, theme: Theme, spec: &RoomsSpec, stone: &Stone, across: Option<Vec2>) -> Map {
    let mut m = rooms_and_corridors(rng, theme, spec, stone, across);
    let rooms = m.rooms.clone();
    if let Some(pillars) = &spec.pillars {
        for &(min, size) in &rooms {
            if size.x < pillars.min_room.0 || size.y < pillars.min_room.1 {
                continue;
            }
            let inset = pillars.inset + rng.range(0, 2);
            let step = pillars.step + rng.range(0, 2) as usize;
            let stand = weighted(rng, &[(Stand::Rows, 3), (Stand::Aisle, 3), (Stand::Ruined, 2)]);
            let (lo, hi) = (min + inset, min + size - inset);
            let wide = size.x >= size.y;
            for y in (lo.y..hi.y).step_by(step) {
                for x in (lo.x..hi.x).step_by(step) {
                    let p = ivec2(x, y);
                    // An aisle keeps the two outermost rows along the room.
                    let (k, last) = if wide { (y - lo.y, hi.y - 1 - y) } else { (x - lo.x, hi.x - 1 - x) };
                    let stands = match stand {
                        Stand::Rows => true,
                        Stand::Aisle => k == 0 || last < step as i32,
                        Stand::Ruined => rng.chance(0.55),
                    };
                    // Each pillar stands alone in open floor, so none can cut a path.
                    if stands && p != m.start && DIRS8.iter().all(|d| m.tile(p + *d) == Tile::Floor) {
                        m.set(p, Tile::Wall);
                    }
                }
            }
        }
    }
    for &(min, size) in rooms.iter().skip(1) {
        if spec.moss.is_some_and(|chance| rng.chance(chance)) {
            moss(&mut m, rng, min, size);
        } else if spec.flood.is_some_and(|chance| rng.chance(chance)) && size.x >= 7 && size.y >= 5 {
            // Flooded room: an elliptical pool in the middle.
            let c = min.as_vec2() + size.as_vec2() / 2.0;
            let r = size.as_vec2() / 2.0 - 1.0;
            for y in min.y..min.y + size.y {
                for x in min.x..min.x + size.x {
                    let d = (ivec2(x, y).as_vec2() + 0.5 - c) / r;
                    if d.length_squared() < 1.0 && m.tile(ivec2(x, y)) == Tile::Floor {
                        m.set(ivec2(x, y), Tile::Water);
                    }
                }
            }
        }
    }
    if let Some(chance) = spec.niches {
        niches(&mut m, rng, &rooms, chance);
    }
    m
}

// ------------------------------------------------------------------ caves

/// Least share of the map a cave must take up, by how it is hollowed out.
fn least_open(rock: Rock) -> usize {
    match rock {
        Rock::Open | Rock::Round | Rock::Mere => 35,
        Rock::Gorge | Rock::Chambers => 24,
    }
}

/// Where a cave's rock is thinner or thicker than its theme has it, as a chance for each tile to start as rock, and
/// the hollows it was thinned around.
struct Lode {
    fill: Vec<f32>,
    hollows: Vec<(Vec2, f32)>,
}

/// Rock that hardly ever wears away.
const SOLID: f32 = 0.66;

fn lode(rock: Rock, spec: &CavesSpec, u: Vec2, rng: &mut Rng) -> Lode {
    let middle = vec2(MAP_W as f32, MAP_H as f32) / 2.0;
    let thin = spec.fill - 0.07;
    let mut hollows: Vec<(Vec2, f32)> = Vec::new();
    let lay = |rate: &dyn Fn(Vec2) -> f32| -> Vec<f32> {
        (0..MAP_W * MAP_H).map(|i| rate(vec2((i % MAP_W) as f32, (i / MAP_W) as f32))).collect()
    };
    let fill = match rock {
        Rock::Open => lay(&|_| spec.fill),
        Rock::Round => {
            let r = vec2(rng.range(13, 18) as f32, rng.range(7, 10) as f32);
            let at = middle + vec2(rng.range(-4, 5) as f32, rng.range(-3, 4) as f32);
            lay(&|p| if ((p - at) / r).length() < 1.0 { SOLID + 0.2 } else { spec.fill - 0.02 })
        }
        Rock::Mere => {
            hollows.push((middle + vec2(rng.range(-5, 6) as f32, rng.range(-3, 4) as f32), 11.0));
            let (at, r) = hollows[0];
            lay(&|p| if ((p - at) / vec2(1.5, 1.0)).length() < r { thin - 0.05 } else { spec.fill })
        }
        Rock::Gorge => {
            let (v, turns) = (u.perp(), 0.8 + rng.f32() * 0.8);
            let (phase, half) = (rng.f32() * std::f32::consts::TAU, 6.0 + rng.f32() * 2.0);
            let span = middle.dot(u.abs());
            let sway = middle.dot(v.abs()) * 0.5;
            let bed = |t: f32| (t / span * std::f32::consts::PI * turns + phase).sin() * sway;
            // Pockets off it, by turns to one side and the other.
            for n in 0..5 {
                let t = (n as f32 / 4.0 * 1.6 - 0.8) * span;
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let off = bed(t) + side * (half + 4.0);
                hollows.push((middle + u * t + v * off, 5.5));
            }
            lay(&|p| {
                let (t, off) = ((p - middle).dot(u), (p - middle).dot(v));
                let pocket = hollows.iter().any(|&(c, r)| (p - c).length() < r);
                if (off - bed(t)).abs() < half || pocket { thin } else { SOLID }
            })
        }
        Rock::Chambers => {
            for _ in 0..400 {
                let r = 6.0 + rng.f32() * 3.5;
                let c = vec2(rng.f32() * MAP_W as f32, rng.f32() * MAP_H as f32);
                let inside = c.x > r && c.y > r && c.x < MAP_W as f32 - r && c.y < MAP_H as f32 - r;
                if inside && hollows.len() < 9 && hollows.iter().all(|&(o, s)| (o - c).length() > r + s + 2.0) {
                    hollows.push((c, r));
                }
            }
            lay(&|p| if hollows.iter().any(|&(c, r)| (p - c).length() < r) { thin } else { SOLID + 0.1 })
        }
    };
    Lode { fill, hollows }
}

fn caverns(rng: &mut Rng, theme: Theme, spec: &CavesSpec, rock: Rock, across: Option<Vec2>) -> Map {
    loop {
        let mut m = Map::filled(theme);
        let lode = lode(rock, spec, across.unwrap_or(Vec2::X), rng);
        for y in 1..m.h - 1 {
            for x in 1..m.w - 1 {
                let p = ivec2(x, y);
                if !rng.chance(lode.fill[m.idx(p)]) {
                    m.set(p, Tile::Floor);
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

        if rock == Rock::Chambers {
            join_hollows(&mut m, rng, &lode.hollows);
        }
        if keep_largest_region(&mut m) < (m.w * m.h) as usize * least_open(rock) / 100 {
            continue;
        }

        for _ in 0..POCKETS {
            pocket(&mut m, rng);
        }
        if rock == Rock::Mere {
            flood_hollow(&mut m, rng, lode.hollows[0]);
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

/// Wears narrow, crooked ways between a cave's hollows: enough to join them all, and a couple more.
fn join_hollows(m: &mut Map, rng: &mut Rng, hollows: &[(Vec2, f32)]) {
    let everyone: Vec<usize> = (0..hollows.len()).collect();
    let gap = |a: usize, b: usize| (hollows[a].0 - hollows[b].0).length() as i32;
    let mut links = joined(&everyone, gap);
    for _ in 0..3 {
        let a = rng.range(0, hollows.len() as i32) as usize;
        let next = (0..hollows.len())
            .filter(|&b| b != a && !links.contains(&(a, b)) && !links.contains(&(b, a)))
            .min_by_key(|&b| gap(a, b));
        links.extend(next.map(|b| (a, b)));
    }
    for (a, b) in links {
        let (mut at, to) = (hollows[a].0, hollows[b].0);
        // It strays, but always more towards the far end than away.
        for _ in 0..400 {
            if (to - at).length() < 1.5 {
                break;
            }
            let stray = Vec2::from_angle(rng.f32() * std::f32::consts::TAU) * 0.8;
            at = (at + ((to - at).normalize() + stray).normalize_or_zero())
                .clamp(vec2(2.0, 2.0), vec2(m.w as f32 - 4.0, m.h as f32 - 4.0));
            let p = at.as_ivec2();
            fill(m, p, p + 1, Tile::Floor);
        }
    }
}

/// How many pockets a cave gets, where there is rock enough for them.
const POCKETS: usize = 3;

/// Hollows a small cave out of solid rock, with one narrow way in from the nearest open ground.
fn pocket(m: &mut Map, rng: &mut Rng) {
    let around: Room = (-1 - STRETCH / 2, STRETCH + 2);
    for _ in 0..300 {
        let at = ivec2(rng.range(6, m.w - 6), rng.range(5, m.h - 5));
        if inside(around).any(|d| m.tile(at + d) != Tile::Wall) {
            continue;
        }
        let nearest = (0..m.tiles.len())
            .filter(|&i| m.tiles[i] == Tile::Floor)
            .map(|i| m.pos(i))
            .min_by_key(|&p| (p - at).length_squared());
        let Some(mouth) = nearest else { return };
        for d in inside((-STRETCH / 2, STRETCH)) {
            if (d.as_vec2() / (STRETCH.as_vec2() / 2.0)).length() < 0.95 + rng.f32() * 0.15 {
                m.set(at + d, Tile::Floor);
            }
        }
        tunnel(m, rng, at, mouth, REUSE);
        return;
    }
}

/// Fills a hollow with one wide pool, whatever rock stood in it, leaving the shore as it was and room for an islet.
fn flood_hollow(m: &mut Map, rng: &mut Rng, (at, r): (Vec2, f32)) {
    let islet = at + vec2(rng.range(-5, 6) as f32, rng.range(-3, 4) as f32);
    let (a, b) = (rng.f32() * std::f32::consts::TAU, rng.f32() * std::f32::consts::TAU);
    for i in 0..m.tiles.len() {
        let p = m.pos(i);
        let off = (p.as_vec2() - at) / vec2(1.4, 0.9);
        let turn = off.y.atan2(off.x);
        let shore = r - 1.5 + (turn * 2.0 + a).sin() + (turn * 5.0 + b).sin() * 0.7;
        if off.length() < shore && (p.as_vec2() - islet).length() > 2.3 {
            m.set(p, Tile::Water);
        }
    }
}

// ------------------------------------------------------------------ taking stock

/// How big a stretch of open cave counts as a place.
const STRETCH: IVec2 = ivec2(9, 7);
/// At most this many of the most enclosed stretches of a cave are looked at, and as many of the most open.
const STRETCHES: usize = 7;

/// The places on a floor: its rooms, or stretches of its cave.
pub(super) fn survey(m: &Map) -> Vec<Place> {
    let spots = if m.theme.is_cave() { stretches(m) } else { m.rooms.clone() };
    let dist = m.distances(m.start);
    let clear = |(min, size): Room| {
        let inside = |p: IVec2| p.cmpge(min).all() && p.cmplt(min + size).all();
        !inside(m.start) && !inside(m.exit) && m.hall.is_none_or(|hall| !crowds((min, size), hall, 0))
    };
    spots.into_iter().filter(|&r| clear(r)).filter_map(|r| look_over(m, r, &dist)).collect()
}

/// The most open and the most enclosed parts of a cave, clear of one another.
fn stretches(m: &Map) -> Vec<Room> {
    let mut spots: Vec<(i32, IVec2)> = Vec::new();
    for y in 1..m.h - STRETCH.y {
        for x in 1..m.w - STRETCH.x {
            let min = ivec2(x, y);
            if inside((min, STRETCH)).filter(|&p| m.tile(p) == Tile::Floor).count() as i32 * 10
                >= STRETCH.x * STRETCH.y * 7
            {
                spots.push((rim((min, STRETCH)).filter(|&p| m.tile(p).walkable()).count() as i32, min));
            }
        }
    }
    spots.sort_by_key(|&(ways, min)| (ways, min.y, min.x));
    let mut found: Vec<Room> = Vec::new();
    let enclosed = spots.iter();
    for (n, from) in [enclosed.clone().collect::<Vec<_>>(), enclosed.rev().collect()].into_iter().enumerate() {
        for &&(_, min) in &from {
            if found.len() >= STRETCHES * (n + 1) {
                break;
            }
            if !found.iter().any(|&o| crowds((min, STRETCH), o, 1)) {
                found.push((min, STRETCH));
            }
        }
    }
    found
}

fn inside((min, size): Room) -> impl Iterator<Item = IVec2> {
    (0..size.y).flat_map(move |y| (0..size.x).map(move |x| min + ivec2(x, y)))
}

/// The tiles just outside a room, in order round it, corners left out.
fn rim((min, size): Room) -> impl Iterator<Item = IVec2> {
    let top = (0..size.x).map(move |x| min + ivec2(x, -1));
    let right = (0..size.y).map(move |y| min + ivec2(size.x, y));
    let bottom = (0..size.x).rev().map(move |x| min + ivec2(x, size.y));
    let left = (0..size.y).rev().map(move |y| min + ivec2(-1, y));
    top.chain(right).chain(bottom).chain(left)
}

/// What sort of place `room` is, or nothing if it can't be reached.
fn look_over(m: &Map, room: Room, dist: &[i32]) -> Option<Place> {
    let floor = inside(room).filter(|&p| m.tile(p) == Tile::Floor).count() as i32;
    let away = inside(room).map(|p| dist[m.idx(p)]).min().filter(|&d| d != i32::MAX)?;
    // The floor as it would be with this place shut: which parts of the rest hang together?
    let mut part = vec![0; m.tiles.len()];
    for p in inside(room) {
        part[m.idx(p)] = -1;
    }
    let mut parts = 0;
    let mut flood = |from: IVec2, part: &mut Vec<i32>| {
        if part[m.idx(from)] != 0 {
            return;
        }
        parts += 1;
        part[m.idx(from)] = parts;
        let mut next = vec![from];
        while let Some(p) = next.pop() {
            for d in &DIRS8[..4] {
                let q = p + *d;
                if m.tile(q).walkable() && part[m.idx(q)] == 0 {
                    part[m.idx(q)] = parts;
                    next.push(q);
                }
            }
        }
    };
    flood(m.start, &mut part);
    // Openings: runs of open tiles round the rim. A run may wrap past the first tile, so begin on a wall.
    let rim: Vec<IVec2> = rim(room).collect();
    let open: Vec<bool> = rim.iter().map(|&p| m.tile(p).walkable()).collect();
    let first = open.iter().position(|&o| !o).unwrap_or(0);
    let mut openings: Vec<(IVec2, i32)> = Vec::new();
    let mut was = false;
    for n in (0..rim.len()).map(|n| (first + n) % rim.len()) {
        match (open[n], was) {
            (true, true) => openings.last_mut().expect("a run begun").1 += 1,
            (true, false) => openings.push((rim[n], 1)),
            _ => {}
        }
        was = open[n];
    }
    // A burial niche is a hole in the wall, not a way in.
    openings.retain(|&(p, wide)| wide > 1 || DIRS8[..4].iter().filter(|&&d| m.tile(p + d).walkable()).count() > 1);
    for &(p, _) in &openings {
        flood(p, &mut part);
    }
    let leads: Vec<i32> = openings.iter().map(|&(p, _)| part[m.idx(p)]).collect();
    Some(Place {
        min: room.0,
        size: room.1,
        floor,
        ways: openings.iter().map(|&(_, wide)| 1 + wide / WIDE).sum(),
        looped: openings.iter().any(|&(_, wide)| wide >= WIDE)
            || leads.iter().enumerate().any(|(n, l)| leads[..n].contains(l)),
        choke: part[m.idx(m.exit)] != part[m.idx(m.start)],
        away,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every shape with a depth it turns up at.
    fn shapes() -> Vec<(Shape, i32)> {
        Shape::all()
            .flat_map(|s| {
                (1..=8).filter(move |&d| Theme::for_depth(d).def().shapes.iter().any(|x| x.0 == s)).map(move |d| (s, d))
            })
            .collect()
    }

    fn floor(shape: Shape, depth: i32, seed: u64) -> Map {
        generate_to(&Brief { shape, wants: Vec::new() }, depth, &mut Rng::new(seed))
    }

    fn drawn(m: &Map) -> String {
        let route = m.route(&m.distances(m.start));
        let mut s = String::new();
        for y in 0..m.h {
            for x in 0..m.w {
                let p = ivec2(x, y);
                s.push(match m.tile(p) {
                    _ if p == m.start => '<',
                    _ if p == m.exit => '>',
                    Tile::Wall => ' ',
                    _ if route.contains(&p) => '*',
                    Tile::Water => '~',
                    Tile::Door => '+',
                    _ => '.',
                });
            }
            s.push('\n');
        }
        s
    }

    /// Steps from the ladder to the stair, and whether they'd still be joined with any one room on the way shut.
    fn way(m: &Map) -> (i32, bool) {
        (m.distances(m.start)[m.idx(m.exit)], !m.places.iter().any(|p| p.choke))
    }

    #[test]
    fn every_shape_makes_whole_floors_that_can_be_crossed() {
        for (shape, depth) in shapes() {
            for seed in 0..12 {
                let m = floor(shape, depth, seed);
                assert_eq!(m.shape, Some(shape));
                let dist = m.distances(m.start);
                assert!(dist[m.idx(m.exit)] != i32::MAX, "{shape:?} depth {depth} seed {seed}: no way down");
                assert!(dist[m.idx(m.exit)] >= 20, "{shape:?} depth {depth} seed {seed}: the stair is at hand");
                assert!(!m.places.is_empty(), "{shape:?} depth {depth} seed {seed}: nowhere to set anything");
                for p in &m.places {
                    assert!(p.away > 0 && p.floor > 0, "{shape:?} depth {depth} seed {seed}: {p:?}");
                    let holds = |q: IVec2| q.cmpge(p.min).all() && q.cmplt(p.min + p.size).all();
                    assert!(!holds(m.start) && !holds(m.exit));
                }
            }
        }
    }

    /// What each shape is for, over many floors: a ring always has two ways to the stair, a gallery is strung along
    /// its hall, wings meet at few places, and so on.
    #[test]
    fn shapes_are_unlike_one_another() {
        const N: u64 = 24;
        let floors = |shape: Shape, depth: i32| (0..N).map(|s| floor(shape, depth, s)).collect::<Vec<Map>>();
        let share = |of: &[Map], is: &dyn Fn(&Map) -> bool| of.iter().filter(|m| is(m)).count() as f32 / N as f32;
        let two_ways = |m: &Map| way(m).1;
        assert!(share(&floors(Shape::Ring, 1), &two_ways) > 0.8);
        assert!(share(&floors(Shape::Gallery, 1), &two_ways) < 0.2, "the hall is the way down");
        let long = |m: &Map| m.rooms.iter().any(|r| r.1.max_element() >= 34);
        assert!(share(&floors(Shape::Gallery, 2), &long) == 1.0);
        assert!(share(&floors(Shape::Scattered, 2), &long) == 0.0);
        let rooms = |s: Shape, d: i32| floors(s, d).iter().map(|m| m.rooms.len()).sum::<usize>() as u64 / N;
        assert!(rooms(Shape::Halls, 1) <= 6 && rooms(Shape::Warren, 2) >= 18);
        let count = |m: &Map, t: Tile| m.tiles.iter().filter(|&&x| x == t).count();
        let wet = |s: Shape| floors(s, 6).iter().map(|m| count(m, Tile::Water)).sum::<usize>();
        assert!(wet(Shape::Mere) > 2 * wet(Shape::Open));
        let rock = |s: Shape| floors(s, 6).iter().map(|m| count(m, Tile::Wall)).sum::<usize>();
        assert!(rock(Shape::Gorge) > rock(Shape::Open) && rock(Shape::Chambers) > rock(Shape::Round));
    }

    #[test]
    fn floors_have_the_places_their_plan_needs() {
        let (mut wanted, mut held) = (0, 0);
        for seed in 0..12 {
            for depth in 1..=8 {
                let brief = crate::night::Night::Dealt.brief(seed, depth);
                let m = generate_to(&brief, depth, &mut Rng::new(seed));
                wanted += brief.wants.len();
                held += met(&m.places, &brief.wants);
            }
        }
        println!("{held} of {wanted} places a plan needs are there");
        assert!(held * 100 >= wanted * 90, "only {held} of {wanted}");
    }

    #[test]
    fn a_place_knows_how_it_is_reached() {
        // The ladder's room, a hall on a circuit, and a cell off the circuit's far side.
        let mut m = Map::filled(Theme::for_depth(1));
        let rooms = [(ivec2(2, 2), ivec2(6, 6)), (ivec2(20, 2), ivec2(8, 6)), (ivec2(20, 20), ivec2(5, 5))];
        for (min, size) in rooms {
            fill(&mut m, min, min + size - 1, Tile::Floor);
        }
        for (a, b) in
            [((8, 4), (19, 4)), ((5, 8), (5, 14)), ((5, 14), (24, 14)), ((24, 8), (24, 14)), ((22, 14), (22, 19))]
        {
            fill(&mut m, IVec2::from(a), IVec2::from(b), Tile::Floor);
        }
        (m.start, m.exit) = (ivec2(4, 4), ivec2(12, 14));
        m.rooms = rooms.to_vec();
        let places = survey(&m);
        let [hall, cell] = places[..] else { panic!("the ladder's room is no place: {places:?}") };
        assert!(hall.ways == 2 && hall.looped && !hall.choke && hall.away == 16, "{hall:?}");
        assert!(hall.suits(Want::Arena) && hall.suits(Want::Loop) && !hall.suits(Want::Nook));
        assert!(cell.ways == 1 && !cell.looped && !cell.choke, "{cell:?}");
        assert!(cell.suits(Want::Nook) && !cell.suits(Want::Arena));
        // With the stair beyond it by the only road, the hall is a choke.
        m.exit = ivec2(24, 11);
        fill(&mut m, ivec2(5, 8), ivec2(5, 14), Tile::Wall);
        assert!(survey(&m)[0].choke);
        assert_eq!(met(&places, &[Want::Loop, Want::Arena, Want::Nook]), 2, "one place can't serve twice");
    }

    /// Floors of every shape drawn in letters, for looking at: `SHAPE=ring cargo test floor_plans -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn floor_plans() {
        let only = std::env::var("SHAPE").ok();
        let mut seen = HashSet::new();
        for (shape, depth) in shapes() {
            if only.as_deref().map_or(seen.insert(shape), |o| o == shape.id()) {
                let m = floor(shape, depth, 3);
                println!("{} at depth {depth}, {:?}\n{}", shape.id(), way(&m), drawn(&m));
            }
        }
    }

    /// What each shape is like to walk, over many floors: `cargo test shape_report -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn shape_report() {
        const N: u64 = 60;
        println!("shape       depth  steps down  no choke  arenas  nooks  loops  floor   ms");
        for (shape, depth) in shapes() {
            let begun = std::time::Instant::now();
            let floors: Vec<Map> = (0..N).map(|s| floor(shape, depth, s)).collect();
            let ms = begun.elapsed().as_secs_f64() * 1000.0 / N as f64;
            let mean = |f: &dyn Fn(&Map) -> f64| floors.iter().map(f).sum::<f64>() / N as f64;
            let count = |w: Want| mean(&move |m| m.places.iter().filter(|p| p.suits(w)).count() as f64);
            println!(
                "{:<11} {depth:>5}  {:>10.0}  {:>8.2}  {:>6.1}  {:>5.1}  {:>5.1}  {:>5.0}  {ms:>3.1}",
                shape.id(),
                mean(&|m| way(m).0 as f64),
                mean(&|m| way(m).1 as u8 as f64),
                count(Want::Arena),
                count(Want::Nook),
                count(Want::Loop),
                mean(&|m| m.tiles.iter().filter(|t| t.walkable()).count() as f64),
            );
        }
    }
}
