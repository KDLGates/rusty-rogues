//! The bell's clapper: it falls down the stair from the Warden, is carried in both hands to the foot of the old well
//! on depth `WELL_DEPTH`, and is hauled up from there while the caves come for the noise. A child of `game.rs`.

use super::*;

/// The floor where the old well's shaft comes down.
pub const WELL_DEPTH: i32 = 7;
/// Seconds the town needs to haul the clapper up.
pub const HAUL_SECS: f32 = 50.0;
/// Seconds left when a lamp at the top lights the shaft.
const LIGHT_SECS: f32 = 10.0;
/// Seconds between the things that come for the noise.
const WAVE_SECS: f32 = 5.0;
/// No more come while this many are about the shaft.
const CROWD: usize = 6;
/// How far the water round the rock reaches from the shaft, and how far the rock itself does.
const POOL: i32 = 4;
const ROCK: i32 = 2;
/// Set down on something, it hits this many times as hard as the heaviest blow.
const SMASH: i32 = 3;

/// Where the clapper is, until the town has it (`Game::carrying_relic` takes over from there).
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub enum Clapper {
    /// Still the Warden's, or lying as an item on some floor.
    #[default]
    Elsewhere,
    /// Gone down the stair: it lies at the ladder of the floor below the Warden's.
    Fallen,
    /// Rolled into the stream: it lies in the water under the well.
    Sunk,
    /// In the lamplighter's arms.
    Held,
    /// On the rope: seconds hauled, and seconds until something else comes.
    Hauling { secs: f32, next: f32 },
    /// Up.
    Home,
}

impl Game {
    /// Whether both hands are on the clapper: no blows, no flare, and a slow walk.
    pub fn hands_full(&self) -> bool {
        self.clapper == Clapper::Held
    }

    /// The HUD's word on the clapper, while there is something to be done with it.
    pub fn clapper_line(&self) -> Option<String> {
        match self.clapper {
            Clapper::Held => Some(format!("Carry it to the old well, depth {WELL_DEPTH}")),
            Clapper::Hauling { secs, .. } => {
                let left = (HAUL_SECS - secs).ceil().max(0.0);
                Some(if self.rope_fouled() {
                    format!("Clear the rope! {left:.0}s")
                } else {
                    format!("Hold the well: {left:.0}s")
                })
            }
            _ => None,
        }
    }

    /// Cuts the well's foot round the stair: black water, a rock in it under the shaft, and one causeway out.
    pub(super) fn lay_well_foot(&mut self) {
        let edge = ivec2(self.map.w - 2, self.map.h - 2);
        let c = self.map.exit.clamp(ivec2(POOL + 1, POOL + 1), edge - ivec2(POOL, POOL));
        // The causeway runs out on whichever side faces the way in.
        let to = self.map.start - c;
        let out = if to.x.abs() > to.y.abs() { ivec2(to.x.signum(), 0) } else { ivec2(0, to.y.signum()) };
        for y in -POOL..=POOL {
            for x in -POOL..=POOL {
                let d = ivec2(x, y);
                let p = c + d;
                if matches!(self.map.tile(p), Tile::Stairs | Tile::StairsUp | Tile::Rope) {
                    continue;
                }
                let along = d.x * out.x + d.y * out.y;
                let causeway = along > 0 && d.x * out.y - d.y * out.x == 0;
                let dry = x.abs().max(y.abs()) <= ROCK || causeway;
                self.map.set(p, if dry { Tile::Floor } else { Tile::Water });
                self.map.set_decor(p, map::Decor::None);
            }
        }
        self.map.shaft = Some(c);
        self.actors.retain(|a| a.kind == Kind::Player || (a.pos - c).abs().max_element() > POOL);
    }

    /// Called on coming to a floor: the clapper is laid where it came to rest.
    pub(super) fn lay_clapper(&mut self) {
        let at = match (self.clapper, self.depth) {
            (Clapper::Fallen, d) if d == QUEST.boss.depth + 1 => {
                let start = self.map.start;
                DIRS8.into_iter().map(|d| start + d).find(|&p| self.map.tile(p) == Tile::Floor)
            }
            (Clapper::Sunk, WELL_DEPTH) => self
                .map
                .shaft
                .and_then(|c| DIRS8.into_iter().map(|d| c + d * (ROCK + 1)).find(|&p| self.map.tile(p) == Tile::Water)),
            _ => return,
        };
        let Some(pos) = at else { return };
        self.items.push(Item { kind: ItemKind::Relic, pos });
        self.clapper = Clapper::Elsewhere;
    }

    /// What Space does about the clapper, if anything.
    pub(super) fn handle_clapper(&mut self) -> bool {
        let me = self.actors[0].pos;
        if !self.hands_full() {
            let near = |it: &Item| it.kind == ItemKind::Relic && (it.pos - me).abs().max_element() <= 1;
            let Some(k) = self.items.iter().position(near) else { return false };
            self.items.remove(k);
            self.clapper = Clapper::Held;
            self.sound(Sfx::Clapper);
            self.log(lore::CLAPPER_LIFTED, GOLD);
            return true;
        }
        if self.map.shaft.is_some_and(|c| (c - me).abs().max_element() <= 1) {
            self.clapper = Clapper::Hauling { secs: 0.0, next: WAVE_SECS * 0.5 };
            self.sound(Sfx::Rope);
            self.shake = self.shake.max(0.2);
            self.noise(me, 12);
            self.wake_the_eel();
            self.log(lore::HAUL_BEGINS, GOLD);
            return true;
        }
        match self.map.tile(me) {
            // It goes down the stair with whoever carries it.
            Tile::Stairs => return false,
            Tile::StairsUp | Tile::Rope => {
                self.sound(Sfx::Denied);
                self.log(lore::CLAPPER_TOO_HEAVY, GRAY);
                return true;
            }
            _ => {}
        }
        let foe = (1..self.actors.len()).find(|&i| {
            let a = &self.actors[i];
            a.alive && a.down <= 0.0 && !a.beneath_notice() && (a.pos - me).abs().max_element() <= 1
        });
        let water = [ivec2(0, -1), ivec2(1, 0), ivec2(0, 1), ivec2(-1, 0)]
            .into_iter()
            .map(|d| me + d)
            .find(|&p| self.map.tile(p) == Tile::Water);
        let at = if let Some(i) = foe {
            let pos = self.actors[i].pos;
            let dmg = (self.actors[0].atk.1 + self.gear_bonus(Slot::Weapon)) * SMASH;
            self.actors[i].hp -= dmg;
            self.float_text(self.actors[i].draw, format!("{dmg}"), GOLD);
            if self.actors[i].hp <= 0 {
                self.kill(i);
            }
            self.log(lore::CLAPPER_SMASH, ORANGE);
            pos
        } else if water.is_some() && self.depth == QUEST.boss.depth + 1 {
            self.clapper = Clapper::Sunk;
            self.sound(Sfx::Splash);
            self.log(lore::CLAPPER_ROLLED, SKYBLUE);
            return true;
        } else {
            me
        };
        self.items.push(Item { kind: ItemKind::Relic, pos: at });
        self.clapper = Clapper::Elsewhere;
        self.sound(Sfx::Clapper);
        self.shake = self.shake.max(0.25);
        self.noise(at, 10);
        true
    }

    /// What lives under the well comes up on the far side of the rock from the causeway.
    fn wake_the_eel(&mut self) {
        let Some(c) = self.map.shaft else { return };
        let deep = [ivec2(0, -1), ivec2(1, 0), ivec2(0, 1), ivec2(-1, 0)]
            .map(|d| c + d * (POOL - 1))
            .into_iter()
            .find(|&p| self.map.tile(p) == Tile::Water && self.occupant(p).is_none());
        if let Some(p) = deep {
            let eel = Actor::new(Kind::Eel, p, self.depth);
            self.actors.push(eel);
        }
    }

    /// Whether something clings to the rope and stops the haul.
    fn rope_fouled(&self) -> bool {
        let Some(c) = self.map.shaft else { return false };
        self.actors[1..].iter().any(|a| a.alive && a.kind == Kind::Gloamwing && (a.pos - c).abs().max_element() <= 1)
    }

    /// Runs the haul while the lamplighter holds the well.
    pub(super) fn update_haul(&mut self, dt: f32) {
        let Clapper::Hauling { mut secs, mut next } = self.clapper else { return };
        let Some(c) = self.map.shaft.filter(|_| self.depth == WELL_DEPTH) else { return };
        next -= dt;
        if next <= 0.0 {
            next = WAVE_SECS;
            self.come_for_the_noise(c);
        }
        if !self.rope_fouled() {
            let before = secs;
            secs += dt;
            if before < HAUL_SECS - LIGHT_SECS && secs >= HAUL_SECS - LIGHT_SECS {
                self.log(lore::HAUL_LIGHT, GOLD);
            }
        }
        if secs < HAUL_SECS {
            self.clapper = Clapper::Hauling { secs, next };
            return;
        }
        self.clapper = Clapper::Home;
        self.take_relic();
        // The rope comes back down for the lamplighter.
        if self.map.tile(c) != Tile::Stairs {
            self.map.set(c, Tile::Rope);
            self.map.rope = c;
        }
        self.log(lore::HAUL_DONE, GOLD);
        self.refresh_view();
    }

    /// One thing more: a gloamwing to the rope, or something wading in.
    fn come_for_the_noise(&mut self, c: IVec2) {
        let near = |a: &&Actor| a.alive && (a.pos - c).abs().max_element() <= POOL + 1;
        if self.actors[1..].iter().filter(near).count() >= CROWD {
            return;
        }
        let wings = !self.rope_fouled() && self.rng.chance(0.5);
        let ring = if wings { 1 } else { POOL };
        let spots: Vec<IVec2> = (-ring..=ring)
            .flat_map(|y| (-ring..=ring).map(move |x| ivec2(x, y)))
            .filter(|d| d.x.abs().max(d.y.abs()) == ring)
            .map(|d| c + d)
            .filter(|&p| self.map.tile(p).walkable() && self.occupant(p).is_none())
            .collect();
        if spots.is_empty() {
            return;
        }
        let pos = spots[self.rng.range(0, spots.len() as i32) as usize];
        let kind = if wings { Kind::Gloamwing } else { self.pick_monster() };
        let mut a = Actor::new(kind, pos, self.depth);
        a.alert = true;
        a.cooldown = 1.0;
        self.actors.push(a);
        if wings {
            self.log(lore::HAUL_FOULED, ORANGE);
        }
    }

    /// Goes to the well's foot with the clapper in hand, a few paces from the shaft (for `--well`).
    pub fn stage_well(&mut self) {
        while self.depth < WELL_DEPTH {
            self.descend();
        }
        let Some(c) = self.map.shaft else { return };
        self.reach(QUEST.boss.slain);
        self.clapper = Clapper::Held;
        let spot = DIRS8.into_iter().map(|d| c + d).find(|&p| self.map.open(p) && self.occupant(p).is_none());
        if let Some(p) = spot {
            (self.actors[0].pos, self.actors[0].draw) = (p, p.as_vec2());
            self.camera = p.as_vec2();
            self.refresh_view();
        }
    }

    #[cfg(test)]
    fn lifted_at_the_well(seed: u64) -> (Game, IVec2) {
        let mut g = Game::new(seed);
        g.stage_well();
        let c = g.map.shaft.expect("a shaft");
        (g, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const USE: Input =
        Input { dir: IVec2::ZERO, quaff: false, flare: false, descend: true, restart: false, pick: None };

    #[test]
    fn the_well_can_be_reached_on_foot() {
        for seed in 0..30 {
            let (g, c) = Game::lifted_at_the_well(seed);
            let dist = g.map.distances(g.map.start);
            assert_ne!(dist[g.map.idx(c)], i32::MAX, "seed {seed}");
            assert_ne!(dist[g.map.idx(g.map.exit)], i32::MAX, "seed {seed}: the stair");
        }
    }

    #[test]
    fn full_hands_cannot_strike_or_climb_and_the_clapper_can_be_set_down() {
        let (mut g, _) = Game::lifted_at_the_well(3);
        g.actors.truncate(1);
        let start = g.map.start;
        (g.actors[0].pos, g.actors[0].draw, g.actors[0].cooldown) = (start, start.as_vec2(), 0.0);
        g.update(DT, &USE);
        assert_eq!((g.depth, g.clapper), (WELL_DEPTH, Clapper::Held), "too heavy for the ladder");
        assert_eq!(g.flare(), 0);
        assert!(g.flare_ready <= 0.0);

        let p = DIRS8.into_iter().map(|d| start + d).find(|&p| g.map.tile(p) == Tile::Floor).unwrap();
        (g.actors[0].pos, g.actors[0].draw, g.actors[0].cooldown) = (p, p.as_vec2(), 0.0);
        if g.map.shaft.is_some_and(|c| (c - p).abs().max_element() <= 1) || g.map.tile(p) != Tile::Floor {
            return;
        }
        g.update(DT, &USE);
        assert!(!g.hands_full());
        assert!(g.items.iter().any(|it| it.kind == ItemKind::Relic && it.pos == p));
        g.actors[0].cooldown = 0.0;
        g.update(DT, &USE);
        assert!(g.hands_full());
    }

    #[test]
    fn holding_the_well_gets_the_clapper_home() {
        let (mut g, c) = Game::lifted_at_the_well(5);
        let rope = g.map.rope;
        g.actors[0].cooldown = 0.0;
        g.update(DT, &USE);
        assert!(matches!(g.clapper, Clapper::Hauling { .. }), "{:?}", g.clapper);
        let mut fouled = false;
        for _ in 0..((HAUL_SECS * 3.0) / DT) as usize {
            // Stand unhurt, and knock the gloamwings off now and then.
            g.actors[0].hp = 10_000;
            g.actors[0].cooldown = 1.0;
            if g.rope_fouled() {
                fouled = true;
                g.actors.truncate(1);
            }
            g.update(DT, &Input::default());
        }
        assert!(fouled, "something should cling to the rope");
        assert_eq!(g.clapper, Clapper::Home);
        assert!(g.carrying_relic());
        // Where the shaft comes down on the stair itself, the stair stays and the rope hangs where it did.
        let on_stair = c == g.map.exit;
        let ends = if on_stair { (rope, Tile::Stairs) } else { (c, Tile::Rope) };
        assert_eq!((g.map.rope, g.map.tile(c)), ends);
    }
}
