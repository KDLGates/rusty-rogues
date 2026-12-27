//! Packs with something on their minds: how the encounters planned in `night.rs` are laid out on a level, and the
//! rules their creatures follow once the lamplighter walks in. A child of `game.rs`, so it shares its internals.
//!
//! The rules are few and each creature follows them on its own; what makes one fight unlike the next is how they
//! meet. A quarrel's din, a horn or a flare wakes sleepers. A runner fetches whoever is nearest, whether that is a
//! patrol, a second pack or a quarrel's survivors. A quarrel's blows are wound up like any other and land on
//! whoever stands where they were aimed, the lamplighter included.
//!
//! A level's encounters are cast from the creatures it was going to have anyway (`Game::populate`), never added on
//! top, so they change what a fight is like more than how much of it there is.

use super::*;
use crate::map::{Place, Want};
use crate::night::{Beat, Scheme};

/// Steps between one encounter and the next, and from where the lamplighter arrives.
const APART: i32 = 11;
const FROM_START: i32 = 9;
/// Tiles between the middle of a sleeping pack and the straight way from the ladder to the stair.
const OFF_WAY: i32 = 4;
/// Open tiles there must be around each creature's place.
const ELBOW_ROOM: usize = 5;
/// Steps between a lookout and the pack that answers it: another room, but not the far side of the level.
const ANSWER_AWAY: (i32, i32) = (9, 26);
/// Rivals stand and bristle until the lamplighter is this few steps off, so there is always a fight to walk in on.
const QUARREL_HEARD: i32 = 14;
/// How far off a rival will go for the other side.
const RIVAL_REACH: i32 = 9;
/// What a rival's blow does to the other side, as a share of what it would do to the lamplighter: a quarrel should
/// last long enough to be joined, avoided or used.
const RIVAL_BLOW: (i32, i32) = (1, 2);
/// Seconds a lookout takes over its call: time to reach it and stop it.
const CALL_TIME: f32 = 1.6;
/// Seconds creatures called or fetched to a fight keep after the lamplighter without seeing them.
const SUMMONED: f32 = 15.0;
/// A runner rouses everyone within this many tiles of where it was running to.
const FETCH_REACH: i32 = 5;
/// Nearer than this and there is no one worth running to; farther and they'd never be back in time.
const FETCH_AWAY: (i32, i32) = (6, 45);
/// How far each noise carries to sleepers, in tiles.
const BLOW_HEARD: i32 = 5;
const FLARE_HEARD: i32 = 8;
const HORN_HEARD: i32 = 16;
/// Seconds between a sleeper's snores.
const SNORE: f32 = 1.7;

/// What a creature is about in its pack's scheme.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Role {
    /// On one side or the other of a quarrel.
    Rival(u8),
    /// Will call the rest of its pack on seeing the lamplighter; then, or once struck, just one of them.
    Lookout,
    /// Will run for help once its pack is bloodied.
    Craven,
    /// On its way to fetch help, along `Actor::route`.
    Runner,
    /// Asleep.
    Sleeper,
    /// Nothing more to it than being one of the pack.
    Plain,
}

/// A creature's place in one of its level's encounters.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Part {
    /// Which of the level's encounters.
    pub pack: u8,
    pub role: Role,
}

/// How many creatures each part of a scheme gets at `depth`.
fn sizes(scheme: Scheme, depth: i32) -> Vec<usize> {
    let more = (depth / 5).min(2) as usize;
    match scheme {
        Scheme::Quarrel => vec![2 + more, 2 + more],
        Scheme::Horn => vec![2, 2 + more / 2],
        Scheme::Errand => vec![3 + more],
        Scheme::Sleepers => vec![3 + more],
    }
}

impl Game {
    // -------------------------------------------------------------- laying out

    /// Lays out this level's encounters, casting them from `roamers` (indices of creatures that could be anywhere).
    /// It rolls on dice of its own, so the rest of the level is as it would have been.
    pub(super) fn stage_night(&mut self, mut roamers: Vec<usize>, dist: &[i32]) {
        let beats = self.night().beats(self.town_seed, self.depth);
        let mut rng = Rng::new(self.town_seed ^ (self.depth as u64).wrapping_mul(LEVEL_SEED) ^ 0xBEA7);
        let mut taken: Vec<IVec2> = Vec::new();
        roamers.sort_by_key(|&i| self.actors[i].patrol);
        for (pack, beat) in beats.iter().enumerate() {
            self.stage(pack as u8, beat, &mut roamers, &mut taken, &mut rng, dist);
        }
    }

    /// The night this run is. A daily descent is always dealt from its seed.
    pub(super) fn night(&self) -> Night {
        if self.daily.is_some() { Night::Dealt } else { self.night.clone() }
    }

    /// Finds room for one encounter and moves enough of `roamers` there, recast to suit. Does nothing if the level
    /// hasn't the creatures or the room. Returns whether it was staged.
    fn stage(
        &mut self,
        pack: u8,
        beat: &Beat,
        roamers: &mut Vec<usize>,
        taken: &mut Vec<IVec2>,
        rng: &mut Rng,
        dist: &[i32],
    ) -> bool {
        let sizes = sizes(beat.scheme, self.depth);
        let need: usize = sizes.iter().sum();
        if roamers.len() < need {
            return false;
        }
        // Sleepers lie off the straight way down, so that leaving them be is always a choice.
        let way = if beat.scheme == Scheme::Sleepers { self.map.route(dist) } else { Vec::new() };
        let off_way = |i: usize| {
            let p = self.map.pos(i);
            way.iter().all(|&w| (w - p).abs().max_element() > OFF_WAY)
        };
        // A quarrel's two sides share a room; the lookout and those who answer it don't.
        let together = beat.scheme == Scheme::Quarrel;
        let size = if together { need + 2 } else { sizes[0] + 1 };
        let ok = |i: usize| dist[i] != i32::MAX && dist[i] >= FROM_START && off_way(i);
        // In the sort of place the scheme is best played in, which the floor was made to have; else wherever it fits.
        let Some(first) =
            self.camp_in(beat.scheme.wants(), size, taken, rng, ok).or_else(|| self.camp(size, taken, rng, None, ok))
        else {
            return false;
        };
        let mut camps = vec![first];
        if beat.scheme == Scheme::Horn {
            let from = self.map.distances(camps[0][0]);
            let (near, far) = ANSWER_AWAY;
            let Some(second) = self.camp(sizes[1] + 1, taken, rng, None, |i| {
                (near..=far).contains(&from[i]) && dist[i] != i32::MAX && dist[i] >= FROM_START
            }) else {
                return false;
            };
            camps.push(second);
        }
        taken.extend(camps.iter().map(|c| c[0]));
        if together {
            // Drawn up on either side of the camp, facing each other.
            let mut all = camps.remove(0);
            all.truncate(need + 2);
            let wide = |f: &dyn Fn(&IVec2) -> i32| all.iter().map(f).max().unwrap() - all.iter().map(f).min().unwrap();
            if wide(&|p| p.x) >= wide(&|p| p.y) {
                all.sort_by_key(|p| (p.x, p.y));
            } else {
                all.sort_by_key(|p| (p.y, p.x));
            }
            let right = all.split_off(all.len() - sizes[1]);
            camps = vec![all, right];
        }
        for (side, ((&kind, &size), camp)) in beat.cast.iter().zip(&sizes).zip(&camps).enumerate() {
            for (n, &at) in camp.iter().take(size).enumerate() {
                let role = match beat.scheme {
                    Scheme::Quarrel => Role::Rival(side as u8),
                    Scheme::Horn if side == 0 && n == 0 => Role::Lookout,
                    // The one farthest back, so it has a chance of getting away.
                    Scheme::Errand if n + 1 == size => Role::Craven,
                    Scheme::Sleepers => Role::Sleeper,
                    _ => Role::Plain,
                };
                // Patrollers keep to their rounds while there is anyone else to cast.
                let idle = roamers.iter().filter(|&&i| !self.actors[i].patrol).count();
                let among = if idle > 0 { idle } else { roamers.len() };
                let i = roamers.remove(rng.range(0, among as i32) as usize);
                let mut a = Actor::new(kind, at, self.depth);
                a.part = Some(Part { pack, role });
                a.flip = side == 1;
                self.actors[i] = a;
            }
            if beat.scheme == Scheme::Sleepers {
                // What they are asleep around: as much as a closet you can see into holds.
                let amount = rng.range(5, 15) + self.depth * 4;
                self.items.push(Item { kind: ItemKind::Gold(amount), pos: camp[size] });
            }
        }
        true
    }

    /// A `camp` in one of the level's places that suits `want`.
    fn camp_in(
        &self,
        want: Want,
        size: usize,
        taken: &[IVec2],
        rng: &mut Rng,
        ok: impl Fn(usize) -> bool,
    ) -> Option<Vec<IVec2>> {
        let mut places: Vec<&Place> = self.map.places.iter().filter(|p| p.suits(want)).collect();
        while !places.is_empty() {
            let place = places.swap_remove(rng.range(0, places.len() as i32) as usize);
            if let Some(camp) = self.camp(size, taken, rng, Some(place), &ok) {
                return Some(camp);
            }
        }
        None
    }

    /// Open floor for `size` creatures in one another's sight, the middle of it first: somewhere `ok` with room to
    /// spare, clear of the other encounters, and `within` a place if one is given.
    fn camp(
        &self,
        size: usize,
        taken: &[IVec2],
        rng: &mut Rng,
        within: Option<&Place>,
        ok: impl Fn(usize) -> bool,
    ) -> Option<Vec<IVec2>> {
        let free = |p: IVec2| {
            self.map.tile(p) == Tile::Floor
                && self.map.open(p)
                && !self.map.in_closet(p)
                && !self.map.in_hall(p)
                && self.map.decor(p) != Decor::Embers
                && self.occupant(p).is_none()
                && !self.items.iter().any(|it| it.pos == p)
                // Out on the floor, not plugging a doorway or a passage.
                && DIRS8.into_iter().filter(|&d| self.map.open(p + d)).count() >= ELBOW_ROOM
        };
        let (min, span) = within.map_or((IVec2::ZERO, ivec2(self.map.w, self.map.h)), |p| (p.min, p.size));
        for _ in 0..if within.is_some() { 60 } else { 600 } {
            let at = min + ivec2(rng.range(0, span.x), rng.range(0, span.y));
            if !free(at) || !ok(self.map.idx(at)) || taken.iter().any(|&t| (t - at).abs().max_element() < APART) {
                continue;
            }
            let mut spots: Vec<IVec2> = (-2..=2)
                .flat_map(|y| (-3..=3).map(move |x| at + ivec2(x, y)))
                .filter(|&p| free(p) && self.map.clear_line(at, p))
                .collect();
            if spots.len() >= size {
                spots.sort_by_key(|&p| ((p - at).length_squared(), p.y, p.x));
                return Some(spots);
            }
        }
        None
    }

    /// Told on first coming to a level: what sort of night it is, on the way in, or how the floor lies, then what
    /// can be heard on it.
    pub(super) fn tell_night(&mut self) {
        if self.depth == 1 {
            let night = self.night();
            self.log(format!("{}. {}", night.name(self.town_seed), night.omen(self.town_seed)), GOLD);
        } else if let Some(shape) = self.map.shape {
            self.log(shape.def().told, LIGHTGRAY);
        }
        let mut packs: Vec<(u8, &str)> = self.actors[1..]
            .iter()
            .filter_map(|a| a.part)
            .filter_map(|p| lore::pack_heard(p.role).map(|line| (p.pack, line)))
            .collect();
        packs.sort_unstable();
        packs.dedup();
        for (_, line) in packs {
            self.log(line, LIGHTGRAY);
        }
    }

    // -------------------------------------------------------------- sides

    fn role(&self, i: usize) -> Option<Role> {
        self.actors[i].part.map(|p| p.role)
    }

    fn set_role(&mut self, i: usize, role: Role) {
        if let Some(part) = &mut self.actors[i].part {
            part.role = role;
        }
    }

    /// Whether `i` and `j` would come to blows: the lamplighter and anything else, or two sides of a quarrel.
    pub(super) fn hostile(&self, i: usize, j: usize) -> bool {
        if i == 0 || j == 0 {
            return i != j;
        }
        match (self.actors[i].part, self.actors[j].part) {
            (Some(a), Some(b)) => {
                a.pack == b.pack && matches!((a.role, b.role), (Role::Rival(x), Role::Rival(y)) if x != y)
            }
            _ => false,
        }
    }

    /// The nearest creature on the other side of `i`'s quarrel, in its sight.
    fn rival(&self, i: usize) -> Option<usize> {
        let Some(Role::Rival(_)) = self.role(i) else { return None };
        let at = self.actors[i].pos;
        (1..self.actors.len())
            .filter(|&j| self.actors[j].alive && self.hostile(i, j))
            .map(|j| (j, self.actors[j].pos - at))
            .filter(|&(j, d)| d.abs().max_element() <= RIVAL_REACH && self.map.clear_line(at, self.actors[j].pos))
            .min_by_key(|&(_, d)| (d.abs().max_element(), d.length_squared()))
            .map(|(j, _)| j)
    }

    // -------------------------------------------------------------- behaviour

    /// Runs a sleeper: it breathes, and wakes if the lamplighter comes close enough to touch. Returns whether `i`
    /// is asleep.
    pub(super) fn sleep_on(&mut self, i: usize, dt: f32) -> bool {
        if self.role(i) != Some(Role::Sleeper) {
            return false;
        }
        let (pos, at) = (self.actors[i].pos, self.actors[i].draw);
        if (self.actors[0].pos - pos).abs().max_element() <= 1 && self.map.is_visible(pos) {
            self.wake_pack(i);
            return false;
        }
        // Each on its own beat, so that a pack doesn't snore as one.
        let beat = |t: f32| (t / SNORE + (pos.x * 7 + pos.y * 3) as f32 * 0.13).floor();
        if self.map.is_visible(pos) && beat(self.time) != beat(self.time - dt) {
            self.float_text(at, "z", SKYBLUE);
        }
        true
    }

    /// Wakes `i` and everyone asleep in its pack, who then come for the lamplighter after a moment's fumbling.
    pub(super) fn wake_pack(&mut self, i: usize) {
        let Some(Part { pack, .. }) = self.actors[i].part else { return };
        let woken: Vec<usize> = (1..self.actors.len())
            .filter(|&j| self.role(j) == Some(Role::Sleeper) && self.actors[j].part.is_some_and(|p| p.pack == pack))
            .collect();
        if woken.is_empty() {
            return;
        }
        for (n, &j) in woken.iter().enumerate() {
            self.set_role(j, Role::Plain);
            self.summon(j);
            let a = &mut self.actors[j];
            a.cooldown = a.cooldown.max(0.35 + 0.15 * n as f32);
        }
        self.sound_at(Sfx::Alert, self.actors[i].pos);
        self.log(lore::SLEEPERS_WAKE, ORANGE);
    }

    /// Something loud happens at `at`: sleepers within `reach` tiles wake.
    pub(super) fn noise(&mut self, at: IVec2, reach: i32) {
        for i in 1..self.actors.len() {
            if self.role(i) == Some(Role::Sleeper)
                && self.actors[i].alive
                && (self.actors[i].pos - at).abs().max_element() <= reach
            {
                self.wake_pack(i);
            }
        }
    }

    pub(super) fn flare_heard(&mut self) {
        self.noise(self.actors[0].pos, FLARE_HEARD);
    }

    /// Sets `i` after the lamplighter, seen or not.
    fn summon(&mut self, i: usize) {
        let a = &mut self.actors[i];
        (a.alert, a.lost) = (true, -SUMMONED);
        a.patrol = false;
        a.route.clear();
        let at = a.draw - vec2(0.0, 0.3);
        if self.map.is_visible(self.actors[i].pos) {
            self.float_text(at, "!", YELLOW);
        }
    }

    /// What `i` does this frame for its pack's sake, if anything. Returns whether that is all it does.
    pub(super) fn play_part(&mut self, i: usize, sees: bool, dt: f32) -> bool {
        match self.role(i) {
            Some(Role::Rival(_)) => self.quarrel(i, sees),
            Some(Role::Lookout) => self.call(i, sees, dt),
            Some(Role::Runner) => self.run_errand(i),
            _ => false,
        }
    }

    /// A rival squares up to the other side, unless the lamplighter is the nearer trouble.
    fn quarrel(&mut self, i: usize, sees: bool) -> bool {
        let Some(j) = self.rival(i) else { return false };
        let (pos, foe) = (self.actors[i].pos, self.actors[j].pos);
        let to = foe - pos;
        let gap = to.abs().max_element();
        if sees && (self.actors[0].pos - pos).abs().max_element() < gap {
            return false;
        }
        self.actors[i].flip = if to.x == 0 { self.actors[i].flip } else { to.x < 0 };
        let heard = self.flow[self.map.idx(pos)] <= QUARREL_HEARD;
        let stats = self.actors[i].kind.stats();
        if !heard {
            return true;
        }
        if gap <= 1 && self.map.can_step(pos, to) {
            if self.actors[i].cooldown <= stats.windup {
                self.actors[i].windup = stats.windup;
                self.actors[i].windup_dir = to;
            }
        } else if self.actors[i].cooldown <= 0.0 {
            let step = DIRS8
                .into_iter()
                .filter(|&d| self.map.can_step(pos, d) && self.occupant(pos + d).is_none())
                .min_by_key(|&d| (foe - pos - d).length_squared())
                .filter(|&d| (foe - pos - d).length_squared() < to.length_squared());
            if step.is_none_or(|d| !self.try_act(i, d)) {
                self.actors[i].cooldown = 0.2;
            }
        }
        true
    }

    /// A rival's blow lands on another: no business of the lamplighter's, beyond the noise of it.
    pub(super) fn rival_blow(&mut self, a: usize, t: usize) {
        let (lo, hi) = self.actors[a].atk;
        let (num, den) = RIVAL_BLOW;
        let dmg = (self.rng.range(lo, hi + 1) * num / den - self.actors[t].kind.shell()).max(1);
        let dir = (self.actors[t].pos - self.actors[a].pos).as_vec2().normalize_or_zero();
        self.actors[a].bump = dir * LUNGE;
        let target = &mut self.actors[t];
        target.hp -= dmg;
        target.flash = FLASH_WHITE + FLASH_RED;
        target.bump += dir * RECOIL;
        target.squash = dir;
        let (at, pos, hp, kind) = (target.draw, target.pos, target.hp, target.kind);
        self.sound_at(Sfx::Hit, pos);
        if self.map.is_visible(pos) {
            self.float_text(at, dmg.to_string(), LIGHTGRAY);
        }
        self.burst(at, kind.blood(), 4);
        self.noise(pos, BLOW_HEARD);
        if hp <= 0 {
            self.fell(t);
        }
    }

    /// A lookout that has seen the lamplighter calls the rest of its pack, wherever they are. A blow, or being
    /// driven back, stops it for good (see `struck`).
    fn call(&mut self, i: usize, sees: bool, dt: f32) -> bool {
        let (pos, at) = (self.actors[i].pos, self.actors[i].draw);
        if self.actors[i].call <= 0.0 {
            if !sees {
                return false;
            }
            self.actors[i].call = CALL_TIME;
            self.float_text(at - vec2(0.0, 0.3), lore::CALLING, ORANGE);
            self.sound_at(Sfx::Alert, pos);
            self.log(format!("The {} throws back its head to call.", self.actors[i].kind.stats().name), ORANGE);
            return true;
        }
        let before = self.actors[i].call;
        self.actors[i].call -= dt;
        // Rings spread from it, faster as the call builds.
        let ring = |left: f32| ((CALL_TIME - left) * (CALL_TIME - left) * 3.0).floor();
        if ring(before) != ring(before - dt) {
            for k in 0..12 {
                let angle = k as f32 / 12.0 * std::f32::consts::TAU;
                let vel = vec2(angle.cos(), angle.sin()) * 3.5;
                self.particles.push(Particle::dot(at + vec2(0.5, 0.4), vel, ORANGE, 0.35));
            }
        }
        if self.actors[i].call <= 0.0 {
            self.actors[i].call = 0.0;
            self.set_role(i, Role::Plain);
            let pack = self.actors[i].part.map(|p| p.pack);
            for j in 1..self.actors.len() {
                let a = &self.actors[j];
                if a.alive && !a.alert && a.part.map(|p| p.pack) == pack {
                    self.summon(j);
                }
            }
            self.noise(pos, HORN_HEARD);
            self.sound_at(Sfx::Alert, pos);
            self.shake = self.shake.max(0.12);
            self.log(lore::CALL_ANSWERED, RED);
        }
        true
    }

    /// `t` has been struck by the lamplighter, or driven back by the lamp: a call is cut short, a sleeper wakes
    /// with its pack, and a craven that has had enough runs.
    pub(super) fn struck(&mut self, t: usize) {
        match self.role(t) {
            Some(Role::Lookout) => {
                if self.actors[t].call > 0.0 {
                    let at = self.actors[t].draw - vec2(0.0, 0.3);
                    self.float_text(at, lore::CALL_CUT, GOLD);
                }
                self.actors[t].call = 0.0;
                self.set_role(t, Role::Plain);
            }
            Some(Role::Sleeper) => self.wake_pack(t),
            Some(Role::Craven) if self.actors[t].hp > 0 => self.break_off(t),
            _ => {}
        }
        self.unsettle(t);
        self.noise(self.actors[t].pos, BLOW_HEARD);
    }

    /// Whether `t` lies asleep, for the blow that finds it so.
    pub(super) fn asleep(&self, t: usize) -> bool {
        self.role(t) == Some(Role::Sleeper)
    }

    /// One of a pack has died: if there is a craven among the rest, it has seen enough.
    pub(super) fn pack_lost_one(&mut self, t: usize) {
        let Some(Part { pack, .. }) = self.actors[t].part else { return };
        let craven = (1..self.actors.len())
            .find(|&i| self.actors[i].alive && self.actors[i].part == Some(Part { pack, role: Role::Craven }));
        if let Some(i) = craven {
            self.break_off(i);
        }
    }

    /// Craven `i` runs for the nearest creatures that haven't noticed the lamplighter, if there are any to be had
    /// without running past the lamplighter. If not, it stays and fights.
    fn break_off(&mut self, i: usize) {
        let from = self.actors[i].pos;
        let dist = self.map.distances(from);
        let me = self.actors[0].pos;
        let mut help: Vec<IVec2> = (1..self.actors.len())
            .filter(|&j| {
                let a = &self.actors[j];
                a.alive && !a.alert && !a.lurking && !a.kind.swims() && !a.kind.stats().traits.sentinel
            })
            .map(|j| self.actors[j].pos)
            .filter(|&p| (FETCH_AWAY.0..=FETCH_AWAY.1).contains(&dist[self.map.idx(p)]))
            .collect();
        help.sort_by_key(|&p| (dist[self.map.idx(p)], p.y, p.x));
        self.set_role(i, Role::Plain);
        let way = help.into_iter().take(4).map(|p| self.way_to(from, p)).find(|way| {
            !way.is_empty()
                && way.iter().take(4).all(|&p| p != me && (p - me).length_squared() >= (from - me).length_squared())
        });
        let Some(way) = way else { return };
        self.set_role(i, Role::Runner);
        let a = &mut self.actors[i];
        // It knows well enough where the lamplighter is: noticing them now would only turn it round.
        (a.route, a.windup, a.alert, a.lost) = (way, 0.0, true, -SUMMONED);
        let (at, name) = (a.draw, a.kind.stats().name);
        self.float_text(at - vec2(0.0, 0.3), lore::RUNNING, ORANGE);
        self.log(format!("The {name} breaks off and runs for help!"), ORANGE);
    }

    /// A runner makes for whoever it means to fetch, and rouses everyone about when it gets there.
    fn run_errand(&mut self, i: usize) -> bool {
        if self.actors[i].cooldown > 0.0 {
            return true;
        }
        let pos = self.actors[i].pos;
        let next = self.actors[i].route.first().copied();
        let left = self.actors[i].route.len();
        if let Some(next) = next.filter(|&n| left > 2 && (n - pos).abs().max_element() == 1) {
            if next != self.actors[0].pos && self.try_act(i, next - pos) {
                if self.actors[i].pos == next {
                    self.actors[i].route.remove(0);
                }
                return true;
            }
            if self.occupant(next) != Some(0) {
                // Someone else in the way: wait a moment for them.
                self.actors[i].cooldown = 0.2;
                if self.rng.chance(0.8) {
                    return true;
                }
            }
        }
        // There, or stopped on the way: either way it is done with running.
        let there = left <= 2;
        self.set_role(i, Role::Plain);
        self.actors[i].route.clear();
        if !there {
            return false;
        }
        let mut fetched = 0;
        for j in 1..self.actors.len() {
            let a = &self.actors[j];
            if j == i || !a.alive || a.alert || a.lurking || a.submerged {
                continue;
            }
            if (a.pos - pos).abs().max_element() <= FETCH_REACH {
                if self.asleep(j) {
                    self.wake_pack(j);
                }
                self.summon(j);
                fetched += 1;
            }
        }
        self.summon(i);
        if fetched > 0 {
            self.sound_at(Sfx::Alert, pos);
            self.log(lore::HELP_FETCHED, RED);
        }
        true
    }

    // -------------------------------------------------------------- staging

    /// For looking at one encounter: goes down to the first level (from this one) that holds `scheme`, or stages it
    /// here if the night has none for a while, and stands a few paces off from it. Returns whether it could.
    pub fn visit_pack(&mut self, scheme: Scheme) -> bool {
        self.depth_at_least(1);
        let wanted = |role: Role| match scheme {
            Scheme::Quarrel => matches!(role, Role::Rival(_)),
            Scheme::Horn => role == Role::Lookout,
            Scheme::Errand => role == Role::Craven,
            Scheme::Sleepers => role == Role::Sleeper,
        };
        for _ in 0..12 {
            let at = self.actors[1..].iter().find(|a| a.part.is_some_and(|p| wanted(p.role))).map(|a| a.pos);
            let Some(at) = at else {
                self.descend_past();
                continue;
            };
            let dist = self.map.distances(at);
            let spot = (0..dist.len())
                .map(|i| (dist[i], self.map.pos(i)))
                .filter(|&(d, p)| {
                    (5..=6).contains(&d) && self.map.open(p) && self.occupant(p).is_none() && self.map.clear_line(p, at)
                })
                .min_by_key(|&(d, p)| (d, p.y, p.x));
            match spot {
                Some((_, p)) => {
                    self.arrive(p);
                    return true;
                }
                None => self.descend_past(),
            }
        }
        false
    }

    fn depth_at_least(&mut self, depth: i32) {
        while self.depth < depth {
            self.descend_past();
        }
    }

    /// Down a level, whatever stands in the way.
    fn descend_past(&mut self) {
        self.enter_level(self.depth + 1, Arrival::Ladder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A bare hall 30 tiles by 9 with the lamplighter at its west end, tough enough to watch.
    fn hall() -> Game {
        let mut g = Game::new(11);
        g.descend();
        g.actors.truncate(1);
        g.items.clear();
        g.messages.clear();
        g.map.ambushes.clear();
        for i in 0..g.map.tiles.len() {
            let p = g.map.pos(i);
            g.map.set(p, if (5..35).contains(&p.x) && (5..14).contains(&p.y) { Tile::Floor } else { Tile::Wall });
            g.map.set_decor(p, Decor::None);
        }
        g.actors[0].hp = 500;
        g.actors[0].max_hp = 500;
        g.arrive(ivec2(6, 9));
        g
    }

    fn add(g: &mut Game, kind: Kind, at: (i32, i32), pack: u8, role: Role) -> usize {
        let mut a = Actor::new(kind, ivec2(at.0, at.1), 1);
        a.part = Some(Part { pack, role });
        g.actors.push(a);
        g.actors.len() - 1
    }

    fn wait(g: &mut Game, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            g.update(DT, &Input::default());
        }
    }

    fn told(g: &Game, line: &str) -> bool {
        g.messages.iter().any(|m| m.text.contains(line))
    }

    #[test]
    fn a_quarrel_waits_for_an_audience_then_thins_itself_out() {
        let mut g = hall();
        g.actors[0].pos = ivec2(6, 9);
        for (x, side, kind) in [(26, 0, Kind::Slime), (30, 1, Kind::Goblin)] {
            for y in [8, 10] {
                add(&mut g, kind, (x, y), 0, Role::Rival(side));
            }
        }
        wait(&mut g, 5.0);
        assert!(g.actors[1..].iter().all(|a| a.hp == a.max_hp), "nobody fights with no one near to see");
        g.arrive(ivec2(17, 9));
        let (xp, kills) = (g.xp, g.kills);
        // From here on the lamplighter is only just out of their sight.
        g.map.visible.fill(false);
        for _ in 0..(60.0 / DT) as usize {
            g.update_monsters(DT);
            g.actors.retain(|a| a.alive);
        }
        let sides: Vec<Kind> = g.actors[1..].iter().map(|a| a.kind).collect();
        assert!(!sides.is_empty() && sides.iter().all(|&k| k == sides[0]), "one side is left standing: {sides:?}");
        assert_eq!((g.xp, g.kills), (xp, kills), "the lamplighter earns nothing by it");
    }

    #[test]
    fn a_quarrels_blow_lands_on_whoever_stands_there() {
        let mut g = hall();
        let a = add(&mut g, Kind::Goblin, (10, 9), 0, Role::Rival(0));
        add(&mut g, Kind::Slime, (11, 9), 0, Role::Rival(1));
        g.actors[a].windup = 0.01;
        g.actors[a].windup_dir = ivec2(1, 0);
        g.actors.remove(2);
        g.arrive(ivec2(11, 9));
        g.update_monsters(0.02);
        assert!(g.actors[0].hp < 500, "the blow meant for the slime found the lamplighter");
    }

    #[test]
    fn only_the_sides_of_one_quarrel_are_hostile() {
        let mut g = hall();
        let a = add(&mut g, Kind::Rat, (20, 6), 0, Role::Rival(0));
        let b = add(&mut g, Kind::Slime, (22, 6), 0, Role::Rival(1));
        let c = add(&mut g, Kind::Rat, (24, 6), 0, Role::Rival(0));
        let d = add(&mut g, Kind::Slime, (26, 6), 1, Role::Rival(1));
        let e = add(&mut g, Kind::Slime, (28, 6), 0, Role::Plain);
        assert!(g.hostile(a, b) && g.hostile(b, a) && g.hostile(0, a) && g.hostile(a, 0));
        assert!(!g.hostile(a, c) && !g.hostile(a, d) && !g.hostile(a, e));
    }

    #[test]
    fn a_lookout_left_alone_brings_the_rest_of_its_pack() {
        let mut g = hall();
        let l = add(&mut g, Kind::Goblin, (11, 9), 0, Role::Lookout);
        let far = add(&mut g, Kind::Slime, (33, 6), 0, Role::Plain);
        let other = add(&mut g, Kind::Slime, (33, 12), 1, Role::Plain);
        wait(&mut g, 0.2);
        assert!(g.actors[l].call > 0.0, "it calls as soon as it sees the lamplighter");
        assert!(!g.actors[far].alert);
        wait(&mut g, CALL_TIME);
        assert!(g.actors[far].alert && !g.actors[other].alert, "its own pack comes, and no one else");
        assert!(told(&g, "answered"));
        let away = |g: &Game| (g.actors[far].pos - g.actors[0].pos).abs().max_element();
        let before = away(&g);
        wait(&mut g, 6.0);
        assert!(away(&g) < before - 5, "it keeps coming though it can't see the lamplighter");
    }

    #[test]
    fn striking_a_lookout_cuts_its_call_short() {
        let mut g = hall();
        let l = add(&mut g, Kind::Slime, (7, 9), 0, Role::Lookout);
        let far = add(&mut g, Kind::Slime, (33, 6), 0, Role::Plain);
        g.actors[l].hp = 100;
        wait(&mut g, 0.2);
        assert!(g.actors[l].call > 0.0);
        g.attack(0, l);
        assert_eq!(g.actors[l].call, 0.0);
        wait(&mut g, CALL_TIME + 1.0);
        assert!(!g.actors[far].alert, "no one was called");
    }

    #[test]
    fn a_bloodied_pack_sends_for_whoever_is_nearest() {
        let mut g = hall();
        let fellow = add(&mut g, Kind::Goblin, (7, 9), 0, Role::Plain);
        let craven = add(&mut g, Kind::Goblin, (10, 9), 0, Role::Craven);
        let help = add(&mut g, Kind::Slime, (22, 9), 1, Role::Sleeper);
        let far = add(&mut g, Kind::Slime, (34, 9), 2, Role::Plain);
        g.actors[fellow].hp = 1;
        g.attack(0, fellow);
        assert_eq!(g.role(craven), Some(Role::Runner));
        // Only the running is in question here.
        g.actors[fellow].alive = false;
        for _ in 0..(8.0 / DT) as usize {
            g.update_monsters(DT);
        }
        let log: Vec<&str> = g.messages.iter().map(|m| m.text.as_str()).collect();
        assert!(
            told(&g, "Help has been found"),
            "{log:?}, the runner is at {} as {:?}",
            g.actors[craven].pos,
            g.role(craven)
        );
        assert_eq!(g.role(help), Some(Role::Plain), "even a sleeper is shaken awake");
        assert!(g.actors[help].alert && !g.actors[far].alert);
    }

    #[test]
    fn a_craven_with_no_one_to_run_to_stays_and_fights() {
        let mut g = hall();
        let craven = add(&mut g, Kind::Goblin, (7, 9), 0, Role::Craven);
        g.actors[craven].hp = 100;
        g.attack(0, craven);
        assert_eq!(g.role(craven), Some(Role::Plain));
    }

    #[test]
    fn sleepers_sleep_through_the_light_but_not_through_noise() {
        let mut g = hall();
        let a = add(&mut g, Kind::Goblin, (10, 9), 0, Role::Sleeper);
        let b = add(&mut g, Kind::Goblin, (11, 9), 0, Role::Sleeper);
        wait(&mut g, 4.0);
        assert!(g.asleep(a) && !g.actors[a].alert, "the lamp alone doesn't wake it");
        g.flare_heard();
        assert!(!g.asleep(a) && !g.asleep(b) && g.actors[b].alert);

        // Walking right up to one wakes the pack too.
        let mut g = hall();
        let a = add(&mut g, Kind::Goblin, (10, 9), 0, Role::Sleeper);
        g.arrive(ivec2(9, 9));
        wait(&mut g, 0.1);
        assert!(!g.asleep(a));
    }

    #[test]
    fn a_quarrel_wakes_the_sleepers_beside_it() {
        let mut g = hall();
        let a = add(&mut g, Kind::Slime, (15, 9), 0, Role::Rival(0));
        add(&mut g, Kind::Goblin, (16, 9), 0, Role::Rival(1));
        let s = add(&mut g, Kind::Rat, (18, 9), 1, Role::Sleeper);
        g.attack(a, a + 1);
        assert!(!g.asleep(s));
    }

    #[test]
    fn most_planned_encounters_find_room_and_cost_the_level_nothing() {
        let (mut planned, mut staged, mut suited) = (0, 0, 0);
        for seed in 0..24 {
            let mut g = Game::new(seed);
            for depth in 1..=9 {
                g.enter_level(depth, Arrival::Ladder);
                planned += g.night().beats(g.town_seed, depth).len();
                let mut packs: Vec<u8> = g.actors[1..].iter().filter_map(|a| a.part).map(|p| p.pack).collect();
                packs.sort_unstable();
                packs.dedup();
                staged += packs.len();
                for (n, beat) in g.night().beats(g.town_seed, depth).iter().enumerate() {
                    let at = g.actors[1..].iter().find(|a| a.part.is_some_and(|p| p.pack as usize == n)).map(|a| a.pos);
                    suited += at.is_some_and(|at| {
                        let near = |p: &Place| at.cmpge(p.min - 3).all() && at.cmplt(p.min + p.size + 3).all();
                        g.map.places.iter().any(|p| p.suits(beat.scheme.wants()) && near(p))
                    }) as usize;
                }
                for (i, a) in g.actors.iter().enumerate() {
                    assert!(g.map.open(a.pos), "seed {seed} depth {depth}: {:?} in a wall", a.kind);
                    assert!(g.actors[i + 1..].iter().all(|b| b.pos != a.pos), "two on a tile");
                }
            }
        }
        println!("{staged} of {planned} planned encounters staged, {suited} in the sort of place they need");
        assert!(suited * 100 >= planned * 75, "only {suited} of {planned} are where they play out best");
        assert!(staged * 100 >= planned * 85, "only {staged} of {planned} encounters found room");
    }

    #[test]
    fn a_daily_descents_encounters_are_the_same_for_everyone() {
        let packs = |dice: u64| {
            let mut g = Game::new(3);
            g.daily = Some(20_000);
            // A written night has no say in a daily descent.
            g.night = Night::named("still").unwrap();
            for depth in 1..=4 {
                for _ in 0..dice {
                    g.rng.next_u64();
                }
                g.enter_level(depth, Arrival::Ladder);
            }
            g.actors[1..].iter().map(|a| (a.kind, a.pos, a.part)).collect::<Vec<_>>()
        };
        assert_eq!(packs(0), packs(5));
    }

    #[test]
    fn encounters_survive_a_save() {
        let mut g = Game::new(8);
        g.night = Night::named("hunt").unwrap();
        g.enter_level(1, Arrival::Ladder);
        let parts = |g: &Game| g.actors.iter().map(|a| a.part).collect::<Vec<_>>();
        let back = crate::save::from_json(&crate::save::to_json(&g)).expect("loads");
        assert_eq!((parts(&back), &back.night), (parts(&g), &g.night));
        assert!(parts(&g).iter().any(|p| p.is_some()));
    }

    #[test]
    fn every_scheme_can_be_visited() {
        for scheme in Scheme::ALL {
            let mut g = Game::new(7);
            assert!(g.visit_pack(scheme), "{scheme:?}");
            wait(&mut g, 3.0);
        }
    }
}
