//! A floor's duty (see `content::duties`): how it is laid out, what counts as done, and what it pays. A child of
//! `game.rs`, so it shares its internals.
//!
//! The walking dead man is the one creature here that can't be beaten. Struck down he lies still a while, then gets
//! up whole. He is slow and hits very hard, and loses the lamplighter who gets too far ahead; brought within sight
//! of the niche with his name over it, he goes to it by himself and stands there a few moments. That is the time to
//! kneel beside him.

use super::*;
use crate::content::duties::{Duty, Task};
use crate::content::monsters::Restless;

/// How near his niche a walker has to come, in tiles, to know it for his own.
const KNOWN: i32 = 3;
/// Steps from the ladder to the niche, at least, and from the niche to where its walker starts.
const FROM_START: i32 = 10;
const ASTRAY: (i32, i32) = (12, 34);
/// Open tiles there must be about where the walker starts, so that he doesn't plug a passage.
const ELBOW_ROOM: usize = 5;
/// Heaps of bones that rise, at most.
const HEAPS: usize = 8;
/// Courses of brick it takes to seal the open niche.
const COURSES: u8 = 3;
/// Seconds the first candle of the long dusk lasts.
const DUSK_SECS: f32 = 45.0;
/// Share of a flooded room's floor that lies under water.
const FLOODED: f32 = 0.8;
/// Blows it takes to beat the barred stair open.
pub const BAR_BLOWS: u8 = 10;
/// Seconds between one heap rising and the next.
const RISE_EVERY: f32 = 0.9;
/// Seconds before he gets up that he begins to stir.
pub const STIRS: f32 = 2.0;

/// A floor's duty and how it stands.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Charge {
    pub duty: Duty,
    pub done: bool,
    /// The empty niche, if the duty has one.
    pub niche: Option<IVec2>,
    /// The name cut over it, as an index into `lore::NICHE_NAMES`.
    pub name: usize,
    /// The lamplighter has seen the niche, and so knows where to go.
    pub found: bool,
    /// Bone heaps still asleep.
    #[serde(default)]
    pub heaps: Vec<IVec2>,
    /// Blows left on the bars over the stair; 0 is open.
    #[serde(default)]
    pub bars: u8,
    /// Seconds until the next heap rises, once they have been woken for good.
    #[serde(default)]
    pub rising: Option<f32>,
    #[serde(default)]
    pub sluices: Vec<Sluice>,
    /// Courses laid over the open niche.
    #[serde(default)]
    pub courses: u8,
    /// Seconds before the long dusk's flames all go out again.
    #[serde(default)]
    pub left: f32,
}

/// An iron wheel, and the water it holds up.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Sluice {
    pub wheel: IVec2,
    pub water: Vec<IVec2>,
    pub turned: bool,
}

/// What there is to be done about a floor's duty just now, for the line on screen.
#[derive(Clone, PartialEq, Debug)]
pub struct Standing {
    pub line: String,
    pub done: bool,
    /// Something to be done at once, while it lasts.
    pub pressing: bool,
}

impl Charge {
    /// Whose niche it is.
    pub fn name(&self) -> &'static str {
        lore::NICHE_NAMES[self.name % lore::NICHE_NAMES.len()]
    }
}

impl Actor {
    /// Struck down, or standing quiet in its niche: no danger to anyone for now.
    pub fn quiet(&self) -> bool {
        self.down > 0.0 || self.settled > 0.0
    }

    /// Out of reach of every blow and burst: under the water, or lying on the floor.
    pub(super) fn beneath_notice(&self) -> bool {
        self.submerged || self.down > 0.0
    }

    /// How hard a creature that is about to get up is stirring, from 0 to 1.
    pub fn stirring(&self) -> f32 {
        if self.down > 0.0 { (1.0 - self.down / STIRS).max(0.0) } else { 0.0 }
    }

    pub fn restless(&self) -> Option<&'static Restless> {
        self.kind.stats().traits.restless.as_ref()
    }
}

impl Game {
    /// Gives a new level its duty. It rolls on dice of its own, so the rest of the level is as it would have been.
    pub(super) fn lay_duty(&mut self, dist: &[i32]) {
        let drawn = if self.veteran { Duty::drawn(self.depth, self.town_seed) } else { Duty::of(self.depth) };
        let Some(duty) = drawn else { return };
        let mut rng = Rng::new(self.town_seed ^ (self.depth as u64).wrapping_mul(LEVEL_SEED) ^ 0xD07E);
        let mut charge = Charge {
            duty,
            done: false,
            niche: None,
            name: 0,
            found: false,
            heaps: Vec::new(),
            bars: 0,
            rising: None,
            sluices: Vec::new(),
            courses: 0,
            left: 0.0,
        };
        match duty.def().task {
            Task::Braziers if self.map.braziers.is_empty() => return,
            Task::Braziers => {}
            Task::Dusk if self.map.braziers.len() < 2 => return,
            Task::Dusk => {}
            Task::Seal { .. } => {
                let Some(&niche) = self.map.niche_spots(dist, FROM_START, &mut rng).first() else { return };
                self.map.cut_niche(niche);
                charge.niche = Some(niche);
                charge.name = rng.range(0, lore::NICHE_NAMES.len() as i32) as usize;
            }
            Task::Return { walker } => {
                // A few niches might suit; take the first with somewhere for him to have strayed to.
                let laid = self.map.niche_spots(dist, FROM_START, &mut rng).into_iter().find_map(|niche| {
                    let away = self.map.distances(niche + ivec2(0, 1));
                    self.strayed(&away, dist, &mut rng).map(|at| (niche, at))
                });
                let Some((niche, at)) = laid else { return };
                self.map.cut_niche(niche);
                self.actors.push(Actor::new(walker, at, self.depth));
                charge.niche = Some(niche);
                charge.name = rng.range(0, lore::NICHE_NAMES.len() as i32) as usize;
            }
            Task::Sluices => {
                let Some(sluices) = self.flood(dist, &mut rng) else { return };
                charge.sluices = sluices;
            }
            Task::Key { .. } => {
                let Some(key) = self.hang_key(dist, &mut rng) else { return };
                charge.heaps = self.heap_bones(dist, key, &mut rng);
                charge.bars = BAR_BLOWS;
            }
        }
        self.map.charge = Some(charge);
    }

    /// Where a walker has got to: open floor some way from his niche (`away`) and from the ladder (`dist`).
    fn strayed(&self, away: &[i32], dist: &[i32], rng: &mut Rng) -> Option<IVec2> {
        let spots: Vec<IVec2> = (0..away.len())
            .filter(|&i| (ASTRAY.0..=ASTRAY.1).contains(&away[i]) && dist[i] >= FROM_START && dist[i] != i32::MAX)
            .map(|i| self.map.pos(i))
            .filter(|&p| {
                self.map.tile(p) == Tile::Floor
                    && self.map.open(p)
                    && !self.map.in_closet(p)
                    && !self.map.in_hall(p)
                    && self.occupant(p).is_none()
                    && !self.items.iter().any(|it| it.pos == p)
                    && DIRS8.into_iter().filter(|&d| self.map.open(p + d)).count() >= ELBOW_ROOM
            })
            .collect();
        (!spots.is_empty()).then(|| spots[rng.range(0, spots.len() as i32) as usize])
    }

    /// Floods the rooms of each half of the floor and stands a wheel for each, out of the water and across the floor
    /// from what it drains.
    fn flood(&mut self, dist: &[i32], rng: &mut Rng) -> Option<Vec<Sluice>> {
        let mid = self.map.rooms.iter().map(|&(o, s)| o.x * 2 + s.x).sum::<i32>() / self.map.rooms.len().max(1) as i32;
        let mut pools = [Vec::new(), Vec::new()];
        for &(min, size) in &self.map.rooms.clone() {
            let side = usize::from(min.x * 2 + size.x > mid);
            for y in min.y..min.y + size.y {
                for x in min.x..min.x + size.x {
                    let p = ivec2(x, y);
                    let clear =
                        [self.map.start, self.map.rope, self.map.exit].iter().all(|&q| (q - p).abs().max_element() > 2);
                    if self.map.tile(p) == Tile::Floor
                        && dist[self.map.idx(p)] != i32::MAX
                        && self.map.decor(p) == map::Decor::None
                        && !self.map.in_closet(p)
                        && !self.map.in_hall(p)
                        // A cracked wall keeps a dry floor before it.
                        && self.map.secrets.iter().all(|s| (s.pos - p).abs().max_element() > 1)
                        && clear
                        && rng.chance(FLOODED)
                    {
                        pools[side].push(p);
                    }
                }
            }
        }
        if pools.iter().any(Vec::is_empty) {
            return None;
        }
        let mut sluices: Vec<Sluice> = Vec::new();
        for side in 0..2 {
            // Dry, reachable floor, as far from its own water as can be had.
            let wet: Vec<IVec2> = pools.concat();
            let from = self.map.distances(pools[side][pools[side].len() / 2]);
            let spots: Vec<IVec2> = (0..from.len())
                .map(|i| self.map.pos(i))
                .filter(|&p| {
                    let i = self.map.idx(p);
                    self.map.tile(p) == Tile::Floor
                        && self.map.decor(p) == map::Decor::None
                        && !wet.contains(&p)
                        && !self.map.in_closet(p)
                        && !self.map.in_hall(p)
                        && dist[i] >= 4
                        && dist[i] != i32::MAX
                        && from[i] != i32::MAX
                        // Clear of anything else that Space would see to first.
                        && DIRS8.iter().all(|&d| self.map.chest_near(p + d).is_none())
                        && self.map.braziers.iter().all(|&b| (b - p).abs().max_element() > 2)
                        && [self.map.start, self.map.rope, self.map.exit]
                            .iter()
                            .all(|&q| (q - p).abs().max_element() > 2)
                        && sluices.iter().all(|s| (s.wheel - p).abs().max_element() > 6)
                        && self.occupant(p).is_none()
                        && !self.items.iter().any(|it| it.pos == p)
                })
                .collect();
            let best = spots.iter().map(|&p| from[self.map.idx(p)]).max()?;
            let far: Vec<IVec2> = spots.into_iter().filter(|&p| from[self.map.idx(p)] * 4 >= best * 3).collect();
            let wheel = far[rng.range(0, far.len() as i32) as usize];
            sluices.push(Sluice { wheel, water: pools[side].clone(), turned: false });
        }
        for &p in sluices.iter().flat_map(|s| &s.water) {
            self.map.set(p, Tile::Water);
        }
        Some(sluices)
    }

    /// The wheel still to be turned within reach of `p`.
    pub(crate) fn wheel_near(&self, p: IVec2) -> Option<IVec2> {
        let sluices = &self.duty_undone()?.sluices;
        sluices.iter().find(|s| !s.turned && (s.wheel - p).abs().max_element() <= 1).map(|s| s.wheel)
    }

    /// The wheel at `at` goes round and its water runs away. The last one finishes the duty.
    fn turn_wheel(&mut self, at: IVec2) {
        let Some(charge) = self.map.charge.as_mut() else { return };
        let Some(sluice) = charge.sluices.iter_mut().find(|s| s.wheel == at && !s.turned) else { return };
        sluice.turned = true;
        let water = std::mem::take(&mut sluice.water);
        let all = charge.sluices.iter().all(|s| s.turned);
        for p in water {
            if self.map.tile(p) == Tile::Water {
                self.map.set(p, Tile::Floor);
            }
        }
        self.sound(Sfx::DoorOpen);
        self.shake = self.shake.max(0.15);
        self.noise(at, 10);
        self.log(lore::DUTY_SLUICE_TURNED, ORANGE);
        self.refresh_view();
        if all {
            self.finish_duty();
        }
    }

    /// Called on taking the stair down: a duty still undone is remembered.
    pub(super) fn leave_duty(&mut self) {
        if self.duty_undone().is_some() && !self.left_undone.contains(&self.depth) {
            self.left_undone.push(self.depth);
        }
    }

    /// One of the dead beside `post` for each duty left undone above.
    pub(super) fn post_the_undone(&mut self, post: IVec2) {
        let guards: Vec<Kind> = self
            .left_undone
            .iter()
            .filter_map(|&d| {
                let laid = self.levels.get(&d).and_then(|l| l.map.charge.as_ref()).map(|c| c.duty);
                laid.or_else(|| Duty::of(d))
            })
            .map(|duty| duty.def().guard)
            .collect();
        let mut posted = false;
        for kind in guards {
            let spot = (0..self.map.tiles.len())
                .map(|i| self.map.pos(i))
                .filter(|&p| {
                    self.map.in_hall(p)
                        && self.map.tile(p) == Tile::Floor
                        && self.occupant(p).is_none()
                        && (p - post).abs().max_element() >= 2
                })
                .min_by_key(|&p| ((p - post).length_squared(), p.y, p.x));
            if let Some(p) = spot {
                let guard = Actor::new(kind, p, self.depth);
                self.actors.push(guard);
                posted = true;
            }
        }
        if posted {
            self.log(lore::WARDEN_NOT_ALONE, ORANGE);
        }
    }

    /// Lays the key in the room furthest off both the ladder and the stair, and returns where.
    fn hang_key(&mut self, dist: &[i32], rng: &mut Rng) -> Option<IVec2> {
        let from_exit = self.map.distances(self.map.exit);
        let free = |g: &Game, p: IVec2| {
            g.map.tile(p) == Tile::Floor
                && g.map.open(p)
                && g.map.decor(p) == map::Decor::None
                && !g.map.in_closet(p)
                && !g.map.in_hall(p)
                && g.occupant(p).is_none()
                && !g.items.iter().any(|it| it.pos == p)
                && dist[g.map.idx(p)] != i32::MAX
        };
        let spots: Vec<IVec2> = (0..from_exit.len()).map(|i| self.map.pos(i)).filter(|&p| free(self, p)).collect();
        let worth = |p: IVec2| dist[self.map.idx(p)].min(from_exit[self.map.idx(p)]);
        let best = spots.iter().map(|&p| worth(p)).max()?;
        let far: Vec<IVec2> = spots.into_iter().filter(|&p| worth(p) * 4 >= best * 3).collect();
        let at = far[rng.range(0, far.len() as i32) as usize];
        self.items.push(Item { kind: ItemKind::Key, pos: at });
        Some(at)
    }

    /// Lays the heaps that will rise: round the key and along the way from it back to the stair.
    fn heap_bones(&mut self, dist: &[i32], key: IVec2, rng: &mut Rng) -> Vec<IVec2> {
        let from_key = self.map.distances(key);
        let mut spots: Vec<IVec2> = (0..from_key.len())
            .filter(|&i| (2..=24).contains(&from_key[i]) && dist[i] >= 6 && dist[i] != i32::MAX)
            .map(|i| self.map.pos(i))
            .filter(|&p| {
                self.map.tile(p) == Tile::Floor
                    && self.map.decor(p) == map::Decor::None
                    && !self.map.in_closet(p)
                    && !self.map.in_hall(p)
                    && DIRS8.into_iter().filter(|&d| self.map.open(p + d)).count() >= 3
            })
            .collect();
        let mut heaps: Vec<IVec2> = Vec::new();
        while heaps.len() < HEAPS && !spots.is_empty() {
            let p = spots.swap_remove(rng.range(0, spots.len() as i32) as usize);
            // Spread out, so that they don't get up in a huddle.
            if heaps.iter().all(|&q| (p - q).abs().max_element() > 1) {
                self.map.set_decor(p, map::Decor::Bones);
                heaps.push(p);
            }
        }
        heaps
    }

    /// Whether the stair down is barred.
    pub fn barred(&self) -> bool {
        self.map.charge.as_ref().is_some_and(|c| c.bars > 0)
    }

    /// One blow on the bars over the stair. Each wakes the nearest heap.
    pub(super) fn strike_bars(&mut self) {
        if self.actors[0].cooldown > 0.0 {
            return;
        }
        self.actors[0].cooldown = 0.45;
        let Some(charge) = self.map.charge.as_mut() else { return };
        charge.bars = charge.bars.saturating_sub(1);
        let broken = charge.bars == 0;
        self.sound(Sfx::Deflect);
        self.shake = self.shake.max(0.12);
        self.noise(self.actors[0].pos, 8);
        self.rise_one();
        self.log(if broken { lore::DUTY_BAR_BROKEN } else { lore::DUTY_BAR_BLOW }, ORANGE);
    }

    /// Takes the key: the bars are open to it, the duty is done, and the dead begin to get up.
    pub(super) fn take_key(&mut self) {
        let Some(charge) = self.map.charge.as_mut() else { return };
        charge.bars = 0;
        charge.rising = Some(RISE_EVERY);
        self.log(lore::DUTY_KEY_TAKEN, ORANGE);
        self.finish_duty();
    }

    /// Gets the sleeping dead up one by one, once the key has gone.
    pub(super) fn update_duty(&mut self, dt: f32) {
        self.update_dusk(dt);
        let Some(charge) = self.map.charge.as_mut() else { return };
        let Some(wait) = charge.rising.as_mut() else { return };
        *wait -= dt;
        if *wait > 0.0 {
            return;
        }
        *wait = RISE_EVERY;
        if !self.rise_one()
            && let Some(c) = self.map.charge.as_mut().filter(|c| c.heaps.is_empty())
        {
            c.rising = None;
        }
    }

    /// The long dusk: once one flame is lit the rest must follow before it dies.
    fn update_dusk(&mut self, dt: f32) {
        if self.duty_undone().is_none_or(|c| c.duty.def().task != Task::Dusk) || self.map.braziers_lit().0 == 0 {
            return;
        }
        let Some(charge) = self.map.charge.as_mut() else { return };
        if charge.left <= 0.0 {
            charge.left = DUSK_SECS;
            return;
        }
        charge.left -= dt;
        if charge.left > 0.0 {
            return;
        }
        for b in self.map.braziers.clone() {
            self.map.set_decor(b, map::Decor::BrazierCold);
        }
        self.sound(Sfx::Denied);
        self.log(lore::DUTY_DUSK_OUT, ORANGE);
        self.refresh_view();
    }

    /// The niche still open beside `p`, to brick up.
    pub(crate) fn breach_near(&self, p: IVec2) -> Option<IVec2> {
        let charge = self.duty_undone().filter(|c| matches!(c.duty.def().task, Task::Seal { .. }))?;
        charge.niche.filter(|&n| (n - p).abs().max_element() <= 1)
    }

    /// One course laid, and something comes through what is left of the gap.
    fn lay_course(&mut self) {
        let Some(charge) = self.map.charge.as_mut() else { return };
        let (Task::Seal { riser }, Some(niche)) = (charge.duty.def().task, charge.niche) else { return };
        charge.courses += 1;
        let courses = charge.courses;
        self.sound(Sfx::DoorOpen);
        self.noise(niche, 8);
        if courses >= COURSES {
            self.map.set_decor(niche, map::Decor::Rested);
            self.log(lore::DUTY_SEAL_SHUT, GOLD);
            self.finish_duty();
            return;
        }
        self.log(lore::DUTY_SEAL_COURSE, ORANGE);
        let spot = DIRS8
            .into_iter()
            .map(|d| niche + d)
            .find(|&p| self.map.open(p) && self.occupant(p).is_none() && p != self.actors[0].pos);
        if let Some(at) = spot {
            let mut a = Actor::new(riser, at, self.depth);
            a.alert = true;
            a.cooldown = 1.0;
            self.actors.push(a);
            self.sound_at(Sfx::RestlessRise, at);
        }
    }

    /// The heap nearest the lamplighter gets up, if one has room to. Whether one did.
    fn rise_one(&mut self) -> bool {
        let Some(charge) = &self.map.charge else { return false };
        let Task::Key { riser } = charge.duty.def().task else { return false };
        let me = self.actors[0].pos;
        let away = self.map.distances(me);
        let next = charge
            .heaps
            .iter()
            .copied()
            .filter(|&p| self.occupant(p).is_none())
            .min_by_key(|&p| (away[self.map.idx(p)], p.x, p.y));
        let Some(at) = next else { return false };
        if let Some(c) = self.map.charge.as_mut() {
            c.heaps.retain(|&p| p != at);
        }
        self.map.set_decor(at, map::Decor::None);
        let mut a = Actor::new(riser, at, self.depth);
        a.alert = true;
        a.cooldown = 1.0;
        let draw = a.draw;
        self.actors.push(a);
        self.sound_at(Sfx::RestlessRise, at);
        self.burst(draw, riser.blood(), 6);
        true
    }

    /// Told on first coming to the floor.
    pub(super) fn tell_duty(&mut self) {
        if let Some(charge) = &self.map.charge {
            self.log(charge.duty.def().told, GOLD);
        }
    }

    /// Whether this floor's duty is there to be done and hasn't been.
    pub fn duty_undone(&self) -> Option<&Charge> {
        self.map.charge.as_ref().filter(|c| !c.done)
    }

    /// The line on screen for this floor's duty.
    pub fn duty_standing(&self) -> Option<Standing> {
        let charge = self.map.charge.as_ref()?;
        let def = charge.duty.def();
        if charge.done {
            return Some(Standing { line: def.done.to_string(), done: true, pressing: false });
        }
        let mut pressing = false;
        let line = match def.task {
            Task::Braziers => {
                let (lit, all) = self.map.braziers_lit();
                format!("{}: {lit} of {all}", def.goal)
            }
            Task::Return { .. } => {
                pressing = self.at_his_niche().is_some();
                if pressing { lore::DUTY_KNEEL.to_string() } else { def.goal.to_string() }
            }
            Task::Key { .. } => def.goal.to_string(),
            Task::Seal { .. } => format!("{}: {} of {COURSES}", def.goal, charge.courses),
            Task::Dusk => {
                let (lit, all) = self.map.braziers_lit();
                pressing = lit > 0;
                if pressing {
                    format!("{lit} of {all} lit, {:.0}s", charge.left.ceil())
                } else {
                    format!("{}: {lit} of {all}", def.goal)
                }
            }
            Task::Sluices => {
                let turned = charge.sluices.iter().filter(|s| s.turned).count();
                format!("{}: {turned} of {}", def.goal, charge.sluices.len())
            }
        };
        Some(Standing { line, done: false, pressing })
    }

    /// The walker standing in his niche, if he is.
    fn at_his_niche(&self) -> Option<usize> {
        let niche = self.duty_undone()?.niche?;
        self.actors.iter().position(|a| a.alive && a.settled > 0.0 && a.pos == niche)
    }

    /// The niche beside `p` with its walker in it, to kneel at.
    pub(super) fn niche_to_kneel_at(&self, p: IVec2) -> Option<IVec2> {
        self.at_his_niche().map(|i| self.actors[i].pos).filter(|&n| (n - p).abs().max_element() <= 1)
    }

    /// The kneel is done: whatever the lamplighter knelt to is seen to.
    pub(super) fn finish_kneel(&mut self, at: IVec2) {
        match self.at_his_niche() {
            Some(i) if self.actors[i].pos == at => self.lay_to_rest(i),
            _ if self.wheel_near(at) == Some(at) => self.turn_wheel(at),
            _ if self.breach_near(at) == Some(at) => self.lay_course(),
            _ if self.map.decor(at) == map::Decor::BrazierCold => self.light_brazier(at),
            _ => {}
        }
    }

    /// The evening prayer is said over walker `i`, and he lies down for good. It is no kill: it teaches nothing about
    /// fighting, and so earns no experience.
    fn lay_to_rest(&mut self, i: usize) {
        let (niche, draw) = (self.actors[i].pos, self.actors[i].draw);
        self.actors[i].alive = false;
        self.map.set_decor(niche, map::Decor::Rested);
        self.sound(Sfx::LaidToRest);
        for k in 0..BRAZIER_SPARKS {
            let angle = k as f32 / BRAZIER_SPARKS as f32 * std::f32::consts::TAU;
            let vel = vec2(angle.cos() * 0.8, angle.sin() * 0.4) - vec2(0.0, 1.4);
            self.particles.push(Particle::dot(draw + vec2(0.5, 0.5), vel, GOLD, 1.1));
        }
        let name = self.map.charge.as_ref().map_or("", Charge::name);
        self.log(format!("You say the evening prayer over {name}. He lies down, and is still."), GOLD);
        self.finish_duty();
    }

    /// The floor's duty is done: the way down shows itself, and there is a little health and gold in it.
    pub(super) fn finish_duty(&mut self) {
        let Some(charge) = self.map.charge.as_mut().filter(|c| !c.done) else { return };
        charge.done = true;
        let depth = self.depth;
        self.left_undone.retain(|&d| d != depth);
        let gold = charge.duty.def().gold;
        let def = charge.duty.def();
        let braziers = matches!(def.task, Task::Braziers | Task::Dusk);
        self.news.push(def.id.to_string());
        self.gold += gold;
        self.sound(Sfx::Coin);
        let me = self.actors[0].draw;
        self.float_text(me - vec2(0.0, 0.4), format!("+{gold}g"), GOLD);
        // The last brazier has already shown the way (see `light_brazier`).
        let heal = if braziers { 0 } else { self.show_the_way() };
        let and_heal = if heal > 0 { format!(", +{heal} HP") } else { String::new() };
        self.log(format!("{} (+{gold} gold{and_heal})", lore::DUTY_PAID), GOLD);
    }

    /// Shows the stair down on the map and steadies the lamplighter. Returns the health given back.
    pub(super) fn show_the_way(&mut self) -> i32 {
        let exit = self.map.exit;
        for d in DIRS8.into_iter().chain([IVec2::ZERO]) {
            let q = exit + d;
            if self.map.in_bounds(q) {
                let i = self.map.idx(q);
                self.map.explored[i] = true;
            }
        }
        let p = &mut self.actors[0];
        let heal = (p.max_hp * BRAZIER_HEAL.0 / BRAZIER_HEAL.1).max(4).min(p.max_hp - p.hp);
        p.hp += heal;
        let me = p.draw;
        if heal > 0 {
            self.float_text(me, format!("+{heal}"), GREEN);
        }
        heal
    }

    /// Where lighting the braziers is the floor's duty, each one lit at `at` puts the nearest cold one not yet seen on
    /// the map, so that the last of them needn't be hunted for.
    pub(super) fn show_next_brazier(&mut self, at: IVec2) {
        if self.duty_undone().is_none_or(|c| !matches!(c.duty.def().task, Task::Braziers | Task::Dusk)) {
            return;
        }
        let away = self.map.distances(self.actors[0].pos);
        // A brazier can't be walked onto, so it is as far off as the nearest tile beside it.
        let steps = |b: IVec2| DIRS8.iter().map(|&d| away[self.map.idx(b + d)]).min().unwrap_or(i32::MAX);
        let next = self.map.braziers.iter().copied().filter(|&b| {
            b != at && self.map.decor(b) == map::Decor::BrazierCold && !self.map.explored[self.map.idx(b)]
        });
        let Some(next) = next.min_by_key(|&b| (steps(b), b.x, b.y)) else { return };
        let i = self.map.idx(next);
        self.map.explored[i] = true;
        self.log(lore::DUTY_BRAZIERS_NEXT, GOLD);
    }

    /// Notices the niche the first time it comes into view.
    pub(super) fn look_for_niche(&mut self) {
        let Some(charge) = &self.map.charge else { return };
        let Some(niche) = charge.niche.filter(|&n| !charge.found && self.map.is_visible(n)) else { return };
        let name = charge.name();
        if let Some(charge) = &mut self.map.charge {
            charge.found = true;
        }
        // The name is on the wall at the back, which can't be seen from the side.
        for d in [ivec2(-1, -1), ivec2(0, -1), ivec2(1, -1)] {
            let i = self.map.idx(niche + d);
            self.map.explored[i] = true;
        }
        self.sound(Sfx::Talk);
        self.float_text(niche.as_vec2() - vec2(0.0, 1.0), name, GOLD);
        self.log(format!("An empty niche, and a name cut over it: {name}."), GOLD);
    }

    // -------------------------------------------------------------- the walker

    /// Blows can't put a restless one down for good. He falls, and lies where he fell a while.
    pub(super) fn lay_low(&mut self, i: usize, restless: &Restless) {
        let a = &mut self.actors[i];
        a.down = restless.rises;
        a.settled = 0.0;
        a.hp = 0;
        a.windup = 0.0;
        a.exposed = 0.0;
        a.alert = false;
        a.oiled = Oiled::default();
        a.slowed = 0.0;
        let (at, pos, kind) = (a.draw, a.pos, a.kind);
        self.sound_at(kind.death_sound(), pos);
        self.burst(at, kind.blood(), 10);
        self.death_flair(at, kind);
        self.shake = self.shake.max(0.12);
        self.log(lore::RESTLESS_FALLS, LIGHTGRAY);
    }

    /// Runs what only a restless one does: lying where he fell, getting up, and standing in his niche. Returns
    /// whether that is all he does this frame.
    pub(super) fn lie_or_stand(&mut self, i: usize, dt: f32) -> bool {
        if self.actors[i].down > 0.0 {
            let left = self.actors[i].down - dt;
            // Nobody gets up under someone's feet.
            let clear = self.occupant(self.actors[i].pos).is_none();
            self.actors[i].down = if clear { left } else { left.max(STIRS * 0.25) };
            if self.actors[i].down <= 0.0 {
                self.get_up(i);
            }
            return true;
        }
        if self.actors[i].settled > 0.0 {
            // He waits while he is prayed over.
            if self.kneeling_at() != Some(self.actors[i].pos) {
                self.actors[i].settled -= dt;
                if self.actors[i].settled <= 0.0 {
                    self.actors[i].settled = 0.0;
                    self.actors[i].alert = true;
                    self.actors[i].cooldown = 0.6;
                    self.log(lore::RESTLESS_TURNS, ORANGE);
                    self.sound_at(Sfx::RestlessRise, self.actors[i].pos);
                }
            }
            return true;
        }
        false
    }

    fn get_up(&mut self, i: usize) {
        let near = (self.actors[i].pos - self.actors[0].pos).abs().max_element() <= self.actors[i].kind.stats().sight;
        let a = &mut self.actors[i];
        a.down = 0.0;
        a.hp = a.max_hp;
        a.cooldown = 0.8;
        a.lost = 0.0;
        let (at, pos) = (a.draw, a.pos);
        self.sound_at(Sfx::RestlessRise, pos);
        self.burst(at, self.actors[i].kind.blood(), 6);
        if near {
            self.log(lore::RESTLESS_RISES, ORANGE);
        }
    }

    /// Near his own niche a walker leaves the lamplighter be and goes to it, unless someone is in the way. Returns
    /// whether he is seeing to that.
    pub(super) fn go_to_niche(&mut self, i: usize) -> bool {
        let Some(restless) = self.actors[i].restless() else { return false };
        let Some(niche) = self.duty_undone().and_then(|c| c.niche) else { return false };
        let pos = self.actors[i].pos;
        if !self.actors[i].alert
            || (niche - pos).abs().max_element() > KNOWN
            || self.occupant(niche).is_some_and(|j| j != i)
        {
            return false;
        }
        let way = self.way_to(pos, niche);
        // Round the corner of a wall is not near.
        let Some(&next) = way.first().filter(|_| way.len() as i32 <= KNOWN + 1) else { return false };
        if self.occupant(next).is_some() {
            return false;
        }
        if self.actors[i].cooldown > 0.0 {
            return true;
        }
        if self.try_act(i, next - pos) && next == niche {
            self.actors[i].settled = restless.stands;
            self.sound_at(Sfx::RestlessRise, niche);
            self.log(lore::RESTLESS_SETTLES, GOLD);
        }
        true
    }

    /// Struck while he stood in his niche, he turns back to the fight.
    pub(super) fn unsettle(&mut self, i: usize) {
        self.actors[i].settled = 0.0;
    }

    // -------------------------------------------------------------- staging

    /// `--duty`: goes down to `depth`'s duty and stands where it begins: by the first cold brazier, or a few paces
    /// from the walker with his niche known. With `near`, both the lamplighter and he are a few steps from the niche.
    pub fn stage_duty(&mut self, depth: i32, near: bool) -> Result<(), String> {
        let duty = Duty::of(depth).ok_or(format!("depth {depth} has no duty"))?;
        if self.depth > depth {
            return Err(format!("the duty of depth {depth} is above"));
        }
        while self.depth < depth {
            self.descend();
        }
        match duty.def().task {
            // Only drawn after a first bell, so no floor's `--duty` reaches them.
            Task::Seal { .. } | Task::Dusk => return Err("a later duty has no staging".into()),
            Task::Sluices => {
                let wheel = self.map.charge.as_ref().and_then(|c| c.sluices.first()).ok_or("no wheel here")?.wheel;
                let from = self.map.distances(wheel);
                let want = if near { 1 } else { 5 };
                let spot = (0..from.len())
                    .filter(|&i| (want..want + 3).contains(&from[i]))
                    .map(|i| self.map.pos(i))
                    .filter(|&p| self.map.open(p) && self.occupant(p).is_none())
                    .min_by_key(|&p| from[self.map.idx(p)]);
                let p = spot.ok_or("nowhere to stand by the wheel")?;
                (self.actors[0].pos, self.actors[0].draw) = (p, p.as_vec2());
                self.camera = p.as_vec2();
                self.refresh_view();
            }
            Task::Key { .. } => {
                let key =
                    self.items.iter().find(|it| it.kind == ItemKind::Key).map(|it| it.pos).ok_or("no key here")?;
                let from_key = self.map.distances(key);
                let want = if near { 1 } else { 5 };
                let spot = (0..from_key.len())
                    .filter(|&i| from_key[i] == want)
                    .map(|i| self.map.pos(i))
                    .find(|&p| self.map.tile(p) == Tile::Floor && self.map.open(p) && self.occupant(p).is_none());
                let p = spot.ok_or("nowhere to stand by the key")?;
                (self.actors[0].pos, self.actors[0].draw) = (p, p.as_vec2());
                self.camera = p.as_vec2();
                self.refresh_view();
            }
            Task::Braziers => self.peek_at_brazier(false, false),
            Task::Return { walker } => {
                let niche = self.map.charge.as_ref().and_then(|c| c.niche).ok_or("this floor has no niche")?;
                let i = self.actors.iter().position(|a| a.kind == walker).ok_or("nobody walks here")?;
                let front = niche + ivec2(0, 1);
                // He is a few steps off, in sight of where the lamplighter stands; `near`, both are by the niche.
                let spots = |g: &Game, from: IVec2, sees: IVec2, steps: [i32; 3]| {
                    let away = g.map.distances(from);
                    let free = |p: IVec2| g.map.tile(p) == Tile::Floor && g.map.open(p) && g.occupant(p).is_none();
                    steps.into_iter().find_map(|n| {
                        let at = (0..away.len()).filter(|&k| away[k] == n).map(|k| g.map.pos(k));
                        at.filter(|&p| free(p) && g.map.clear_line(p, sees))
                            .max_by_key(|&p| (p - sees).length_squared())
                    })
                };
                if near && let Some(p) = spots(self, front, front, [4, 5, 6]) {
                    (self.actors[i].pos, self.actors[i].draw) = (p, p.as_vec2());
                }
                let him = self.actors[i].pos;
                let spot = if near { spots(self, front, him, [2, 1, 3]) } else { spots(self, him, him, [5, 4, 3]) };
                if let Some(p) = spot {
                    let me = &mut self.actors[0];
                    (me.pos, me.draw) = (p, p.as_vec2());
                    self.camera = p.as_vec2();
                }
                self.refresh_view();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::{Bot, Style, TUNED};

    const DT: f32 = 1.0 / 60.0;
    const USE: Input =
        Input { dir: IVec2::ZERO, quaff: false, flare: false, descend: true, restart: false, pick: None };

    fn idle(g: &mut Game, secs: f32) {
        for _ in 0..(secs / DT).round() as i32 {
            g.update(DT, &Input::default());
        }
    }

    /// Plays on without input until `done`, for `secs` at most.
    fn wait(g: &mut Game, secs: f32, done: impl Fn(&Game) -> bool) -> bool {
        for _ in 0..(secs / DT) as i32 {
            if done(g) {
                return true;
            }
            g.update(DT, &Input::default());
        }
        done(g)
    }

    /// Floor 2 with nobody about but the walker, who stands a few steps from his niche, and where that is.
    fn by_the_niche(seed: u64) -> (Game, IVec2) {
        let mut g = Game::new(seed);
        g.stage_duty(2, true).unwrap();
        g.actors.retain(|a| a.kind == Kind::Player || a.kind == Kind::Restless);
        g.map.ambushes.clear();
        let niche = g.map.charge.as_ref().unwrap().niche.unwrap();
        (g, niche)
    }

    #[test]
    fn every_floor_with_a_duty_can_be_given_it() {
        for seed in 0..80 {
            let mut g = Game::new(seed);
            for depth in 1..=4 {
                g.descend();
                assert_eq!(g.map.charge.as_ref().map(|c| c.duty), Duty::of(depth), "seed {seed} depth {depth}");
                let Some(charge) = &g.map.charge else { continue };
                assert!(!charge.done);
                let Some(niche) = charge.niche else { continue };
                let dist = g.map.distances(g.map.start);
                assert_ne!(dist[g.map.idx(niche)], i32::MAX, "seed {seed}: the niche can be walked into");
                assert_ne!(dist[g.map.idx(g.map.exit)], i32::MAX);
                let ways = DIRS8.iter().filter(|&&d| g.map.tile(niche + d).walkable() && d.x * d.y == 0).count();
                assert_eq!(ways, 1, "seed {seed}: rock on three sides");
                let walkers: Vec<&Actor> = g.actors.iter().filter(|a| a.restless().is_some()).collect();
                assert_eq!(walkers.len(), 1);
                assert!(dist[g.map.idx(walkers[0].pos)] >= FROM_START);
            }
        }
    }

    #[test]
    fn a_duty_leaves_the_rest_of_the_floor_as_it_was() {
        // The same floor of the same daily descent is the same for everyone.
        let floor = |n: usize| {
            let mut g = Game::new(9);
            g.daily = Some(20_000);
            for _ in 0..n * 40 {
                g.rng.next_u64();
            }
            g.descend();
            g.descend();
            (g.map.charge.clone(), g.actors[1..].iter().map(|a| (a.kind, a.pos)).collect::<Vec<_>>())
        };
        assert_eq!(floor(0), floor(3));
    }

    #[test]
    fn lighting_every_brazier_on_the_first_floor_pays() {
        let mut g = Game::new(5);
        g.stage_duty(1, false).unwrap();
        g.actors.truncate(1);
        let all = g.map.braziers.len();
        assert_eq!(g.duty_standing().unwrap().line, format!("Light the braziers: 0 of {all}"));
        let gold = g.gold;
        for b in g.map.braziers.clone() {
            assert_eq!(g.gold, gold, "not until the last");
            g.stand_beside(b);
            g.update(DT, &USE);
            idle(&mut g, KNEEL_TIME + 0.2);
        }
        let standing = g.duty_standing().unwrap();
        assert!(standing.done && standing.line == "Braziers lit", "{standing:?}");
        assert_eq!(g.gold, gold + g.map.charge.as_ref().unwrap().duty.def().gold);
        assert!(g.map.explored[g.map.idx(g.map.exit)]);
        // Once.
        g.finish_duty();
        assert_eq!(g.gold, gold + 15);
    }

    #[test]
    fn each_brazier_lit_shows_where_another_stands() {
        for seed in 0..20 {
            let mut g = Game::new(seed);
            g.stage_duty(1, false).unwrap();
            g.actors.truncate(1);
            g.map.explored.fill(false);
            let known = |g: &Game| g.map.braziers.iter().filter(|&&b| g.map.explored[g.map.idx(b)]).count();
            let all = g.map.braziers.len();
            // From the first one lit, there is always a next to go to until none is left.
            let mut at = g.map.braziers[0];
            for lit in 1..=all {
                let (i, before) = (g.map.idx(at), known(&g));
                g.map.explored[i] = true;
                g.light_brazier(at);
                assert_eq!(g.map.braziers_lit().0, lit, "seed {seed}");
                let cold = |b: &&IVec2| g.map.decor(**b) == map::Decor::BrazierCold;
                let next = g.map.braziers.iter().filter(cold).find(|&&b| g.map.explored[g.map.idx(b)]).copied();
                assert_eq!(next.is_some(), lit < all, "seed {seed}: {lit} of {all}, {before} known");
                at = next.unwrap_or(at);
            }
        }
        // Elsewhere braziers are a side trip, and are left to be found.
        let mut g = Game::new(3);
        for _ in 0..3 {
            g.descend();
        }
        g.map.explored.fill(false);
        g.light_brazier(g.map.braziers[0]);
        assert!(g.map.explored.iter().all(|&e| !e));
    }

    #[test]
    fn the_walking_dead_man_gets_up_again_and_pays_nothing() {
        let (mut g, _) = by_the_niche(3);
        let (xp, kills) = (g.xp, g.kills);
        for _ in 0..3 {
            let i = g.actors.iter().position(|a| a.restless().is_some()).unwrap();
            let at = g.actors[i].pos;
            g.kill(i);
            assert!(g.actors[i].down > 0.0 && g.actors[i].alive);
            assert_eq!(g.occupant(at), None, "he can be stepped over");
            assert!(!g.duty_undone().unwrap().done);
            // While he lies there nothing more can be done to him, and he does nothing.
            g.actors[0].pos = at;
            let hp = g.actors[0].hp;
            g.flare_ready = 0.0;
            g.flare();
            let i = g.actors.iter().position(|a| a.restless().is_some()).unwrap();
            assert_eq!(g.actors[i].hp, 0);
            idle(&mut g, 11.0);
            assert!(g.actors[1].down > 0.0, "nobody gets up under someone's feet");
            assert_eq!(g.actors[0].hp, hp);
            let aside = DIRS8.into_iter().map(|d| at + d * 2).find(|&q| g.map.open(q)).unwrap();
            g.actors[0].pos = aside;
            assert!(wait(&mut g, 3.0, |g| g.actors[1].down <= 0.0));
            assert_eq!(g.actors[1].hp, g.actors[1].max_hp, "whole again");
            g.actors[0].hp = g.actors[0].max_hp;
        }
        assert_eq!((g.xp, g.kills), (xp, kills));
        assert!(g.items.iter().all(|it| it.pos != g.actors[1].pos));
    }

    #[test]
    fn led_to_his_niche_and_prayed_over_he_rests() {
        for seed in [3, 7, 21, 40] {
            let (mut g, niche) = by_the_niche(seed);
            assert!(wait(&mut g, 12.0, |g| g.actors[1].settled > 0.0), "seed {seed}: he knows his own niche");
            assert_eq!(g.actors[1].pos, niche);
            assert!(g.duty_standing().unwrap().pressing);
            let hp = g.actors[0].hp;
            g.stand_beside(niche);
            g.actors[0].cooldown = 0.0;
            let gold = g.gold;
            g.update(DT, &USE);
            assert_eq!(g.kneeling_at(), Some(niche));
            idle(&mut g, KNEEL_TIME + 0.1);
            assert_eq!(g.actors.len(), 1, "seed {seed}: he is gone from among the living");
            assert_eq!(g.map.decor(niche), map::Decor::Rested);
            assert!(g.map.charge.as_ref().unwrap().done && g.gold > gold && g.actors[0].hp >= hp);
            assert!(g.map.explored[g.map.idx(g.map.exit)]);
            assert_eq!((g.xp, g.kills), (0, 0));
        }
    }

    #[test]
    fn he_does_not_stand_there_for_ever() {
        let (mut g, niche) = by_the_niche(3);
        assert!(wait(&mut g, 12.0, |g| g.actors[1].settled > 0.0));
        assert!(wait(&mut g, 9.0, |g| g.actors[1].settled <= 0.0));
        assert!(g.actors[1].alert, "he turns back to the lamp");
        // A blow turns him at once, and breaks no prayer that wasn't begun.
        g.actors[1].settled = 5.0;
        g.actors[1].pos = niche;
        g.attack(0, 1);
        assert!(g.actors[1].settled <= 0.0);
    }

    #[test]
    fn a_blow_breaks_the_prayer() {
        let (mut g, niche) = by_the_niche(3);
        assert!(wait(&mut g, 12.0, |g| g.actors[1].settled > 0.0));
        g.stand_beside(niche);
        g.actors[0].cooldown = 0.0;
        g.update(DT, &USE);
        g.actors.push(Actor::new(Kind::Rat, g.actors[0].pos + ivec2(0, 1), 2));
        g.attack(2, 0);
        assert!(g.kneeling_at().is_none());
        assert!(g.messages.iter().any(|m| m.text.contains("goes unsaid")));
    }

    #[test]
    fn he_loses_a_lamplighter_who_gets_far_ahead() {
        let mut g = Game::new(3);
        g.stage_duty(2, false).unwrap();
        g.actors.retain(|a| a.kind == Kind::Player || a.kind == Kind::Restless);
        assert!(wait(&mut g, 1.0, |g| g.actors[1].alert), "he sees the lamp");
        g.actors[0].pos = g.map.start;
        idle(&mut g, 6.0);
        assert!(!g.actors[1].alert);
        let at = g.actors[1].pos;
        idle(&mut g, 5.0);
        assert_eq!(g.actors[1].pos, at, "he waits where he lost it");
    }

    #[test]
    fn a_duty_is_kept_with_the_floor_and_the_save() {
        let (mut g, niche) = by_the_niche(3);
        g.actors[1].down = 5.0;
        g.actors[1].hp = 0;
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(g.map.charge.as_ref().unwrap().niche, Some(niche));
        assert!(g.actors[1].down > 4.0);
        g.enter_level(1, Arrival::StairsDown);
        g.enter_level(2, Arrival::Ladder);
        assert!(g.duty_undone().is_some());
        assert_eq!(g.actors.iter().filter(|a| a.restless().is_some()).count(), 1);
        // A floor saved before there were duties simply has none.
        let mut old = serde_json::to_value(&g.map).unwrap();
        old.as_object_mut().unwrap().remove("charge");
        assert!(serde_json::from_value::<Map>(old).unwrap().charge.is_none());
    }

    #[test]
    fn the_bot_does_its_duties() {
        let (mut braziers, mut returned, runs) = (0, 0, 24);
        for seed in 0..runs {
            for (depth, tally) in [(1, &mut braziers), (2, &mut returned)] {
                let mut g = Game::new(seed);
                (0..depth).for_each(|_| g.descend());
                g.set_level(4);
                let mut bot = Bot::new(Style::Clear, TUNED, &g);
                for _ in 0..30 * 400 {
                    let input = bot.decide(&mut g);
                    if input.descend && g.actors[0].pos == g.map.exit || g.dead {
                        break;
                    }
                    g.update(1.0 / 30.0, &input);
                }
                *tally += g.map.charge.as_ref().is_some_and(|c| c.done) as u64;
            }
        }
        println!("of {runs}: braziers {braziers}, dead man {returned}");
        assert!(braziers * 4 >= runs * 3 && returned * 2 >= runs, "braziers {braziers}, dead man {returned} of {runs}");
    }

    #[test]
    fn turning_both_wheels_drains_the_floor() {
        for seed in 0..20 {
            let mut g = Game::new(seed);
            g.stage_duty(3, false).unwrap();
            g.actors.truncate(1);
            g.map.ambushes.clear();
            let wet = |g: &Game| g.map.tiles.iter().filter(|&&t| t == Tile::Water).count();
            let sluices = g.map.charge.as_ref().unwrap().sluices.clone();
            assert_eq!(sluices.len(), 2, "seed {seed}");
            let dist = g.map.distances(g.map.start);
            for s in &sluices {
                assert_ne!(dist[g.map.idx(s.wheel)], i32::MAX, "seed {seed}: the wheel can be walked to");
            }
            let before = wet(&g);
            for (n, s) in sluices.iter().enumerate() {
                assert!(!g.duty_standing().unwrap().done);
                g.stand_beside(s.wheel);
                g.actors[0].cooldown = 0.0;
                g.update(DT, &USE);
                idle(&mut g, KNEEL_TIME + 0.2);
                let line = g.duty_standing().unwrap();
                let turned = g.map.charge.as_ref().unwrap().sluices[n].turned;
                assert!(turned && wet(&g) < before, "seed {seed} wheel {n}: {line:?}");
            }
            assert!(g.duty_standing().unwrap().done, "seed {seed}");
            assert_eq!(wet(&g), before - sluices.iter().map(|s| s.water.len()).sum::<usize>());
        }
    }

    #[test]
    fn each_duty_left_undone_waits_beside_the_warden() {
        for seed in 0..10 {
            let mut alone = Game::new(seed);
            let mut skipper = Game::new(seed);
            for g in [&mut alone, &mut skipper] {
                for _ in 0..4 {
                    g.descend();
                }
            }
            skipper.left_undone = vec![1, 2, 3, 4];
            alone.descend();
            skipper.descend();
            let in_hall = |g: &Game| g.actors[1..].iter().filter(|a| g.map.in_hall(a.pos)).count();
            assert_eq!(in_hall(&skipper), in_hall(&alone) + 4, "seed {seed}");
        }
    }

    #[test]
    fn taking_the_stair_leaves_the_duty_undone() {
        let mut g = Game::new(3);
        g.descend();
        g.actors.truncate(1);
        let exit = g.map.exit;
        (g.actors[0].pos, g.actors[0].draw, g.actors[0].cooldown) = (exit, exit.as_vec2(), 0.0);
        g.update(DT, &USE);
        assert_eq!((g.depth, g.left_undone.clone()), (2, vec![1]));
    }

    #[test]
    fn after_the_bell_the_later_duties_can_be_drawn_and_done() {
        let drawn = |id: &str| {
            (0..400u64).find_map(|seed| {
                let depth = (2..=4).find(|&d| Duty::drawn(d, seed).is_some_and(|duty| duty.def().id == id))?;
                Some((seed, depth))
            })
        };
        for id in ["seal", "dusk"] {
            assert!(drawn(id).is_some(), "{id}");
        }
        let mut sealed = 0;
        for seed in 0..60 {
            let mut g = Game::new(seed);
            g.veteran = true;
            let Some(depth) = (2..=4).find(|&d| Duty::drawn(d, g.town_seed).is_some_and(|x| x.def().id == "seal"))
            else {
                continue;
            };
            while g.depth < depth {
                g.descend();
            }
            let Some(niche) = g.map.charge.as_ref().and_then(|c| c.niche) else { continue };
            g.actors.truncate(1);
            for _ in 0..COURSES {
                g.actors.truncate(1);
                g.stand_beside(niche);
                g.actors[0].cooldown = 0.0;
                g.update(DT, &USE);
                idle(&mut g, KNEEL_TIME + 0.2);
            }
            assert!(g.duty_standing().unwrap().done, "seed {seed}");
            assert_eq!(g.news, ["seal"]);
            sealed += 1;
        }
        assert!(sealed > 3, "only {sealed} floors asked for a niche sealed");
    }

    #[test]
    fn the_long_dusk_goes_dark_if_it_is_not_finished_in_time() {
        let mut g = Game::new(1);
        g.descend();
        let charge = g.map.charge.as_mut().expect("floor 1 has a duty");
        charge.duty = Duty::from_id("dusk").unwrap();
        if g.map.braziers.len() < 2 {
            return;
        }
        g.actors.truncate(1);
        let first = g.map.braziers[0];
        g.map.set_decor(first, map::Decor::BrazierLit);
        idle(&mut g, DUSK_SECS + 1.0);
        assert_eq!(g.map.braziers_lit().0, 0);
    }

    #[test]
    fn the_key_opens_the_way_and_the_bones_get_up() {
        for seed in 0..20 {
            let mut g = Game::new(seed);
            g.stage_duty(4, true).unwrap();
            g.actors.truncate(1);
            g.map.ambushes.clear();
            assert!(g.barred(), "seed {seed}");
            let heaps = g.map.charge.as_ref().unwrap().heaps.len();
            assert!(heaps >= 3, "seed {seed}: only {heaps} heaps");
            let key = g.items.iter().find(|it| it.kind == ItemKind::Key).unwrap().pos;
            g.actors[0].pos = key;
            g.on_player_moved();
            assert!(!g.barred() && g.duty_standing().unwrap().done);
            g.actors[0].max_hp = 9999;
            g.actors[0].hp = 9999;
            idle(&mut g, RISE_EVERY * (heaps as f32 + 2.0));
            assert_eq!(g.map.charge.as_ref().unwrap().heaps.len(), 0, "seed {seed}");
            assert_eq!(g.actors.len(), heaps + 1);
        }
    }

    #[test]
    fn the_bars_can_be_beaten_open_and_every_blow_wakes_one() {
        let mut g = Game::new(3);
        g.stage_duty(4, false).unwrap();
        g.actors.truncate(1);
        g.map.ambushes.clear();
        g.actors[0].max_hp = 9999;
        g.actors[0].hp = 9999;
        let exit = g.map.exit;
        g.actors[0].pos = exit;
        let heaps = g.map.charge.as_ref().unwrap().heaps.len();
        for blow in 0..BAR_BLOWS {
            assert!(g.barred() && g.depth == 4, "blow {blow}");
            g.actors[0].pos = exit;
            g.actors[0].cooldown = 0.0;
            g.update(DT, &USE);
        }
        assert!(!g.barred());
        assert_eq!(g.actors.len() - 1, heaps.min(BAR_BLOWS as usize));
        assert!(!g.duty_standing().unwrap().done, "beating it down is no duty done");
        g.actors.truncate(1);
        g.update(DT, &USE);
        assert_eq!(g.depth, 5);
    }
}
