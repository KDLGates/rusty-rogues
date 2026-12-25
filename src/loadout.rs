//! Setting a run up for a purpose beyond a kit: who the lamplighter is (level, health, purse, curios, milestones
//! reached) and who is about (the level emptied, or particular opponents set down where they are wanted). `scene.rs`
//! reads the flags for these; a scene is a goal's setup, such as "level 9, half health, a cragback two paces east".
//!
//! Headless like `game.rs`: nothing here may call macroquad input, window or drawing functions.

use crate::curio::{self, CurioId};
use crate::game::{Actor, Game, Kind};
use crate::townsfolk::Milestone;
use macroquad::prelude::{IVec2, ivec2};

/// The creature called `name`, by its id or its name in the game ("rat", "cragback").
pub fn kind_named(name: &str) -> Option<Kind> {
    let name = name.trim().to_lowercase();
    Kind::all().find(|k| *k != Kind::Player && (k.id() == name || k.stats().name.to_lowercase() == name))
}

/// Every creature a scene can set down, for a usage message.
pub fn kind_names() -> String {
    Kind::all().filter(|k| *k != Kind::Player).map(|k| k.id()).collect::<Vec<_>>().join(", ")
}

/// The curio called `name`, ignoring case, spaces, hyphens and underscores ("wick-ash", "WickAsh").
pub fn curio_named(name: &str) -> Option<CurioId> {
    let flat = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let want = flat(name);
    curio::ALL.iter().find(|c| flat(&format!("{:?}", c.id)) == want).map(|c| c.id)
}

pub fn curio_names() -> String {
    curio::ALL.iter().map(|c| format!("{:?}", c.id)).collect::<Vec<_>>().join(", ")
}

impl Game {
    /// Sets health to `hp`, at least 1 and at most the most the lamplighter can have.
    pub fn set_health(&mut self, hp: i32) {
        let p = &mut self.actors[0];
        p.hp = hp.clamp(1, p.max_hp);
    }

    /// Puts `id` in the pouch. Returns false if it is already there or the pouch is full.
    pub fn carry_curio(&mut self, id: CurioId) -> bool {
        if self.curios.len() >= curio::MAX_CARRIED || self.curios.contains(&id) {
            return false;
        }
        self.curios.push(id);
        true
    }

    /// Notes that `m` has been reached, as if the run had got there.
    pub fn grant_milestone(&mut self, m: Milestone) {
        if !self.has(m) {
            self.milestones.push(m);
        }
    }

    /// Sends away every creature on the level but the lamplighter.
    pub fn clear_monsters(&mut self) {
        self.actors.truncate(1);
    }

    /// Sets `count` of `kind` down on open ground as near as can be to `offset` from the lamplighter (three paces east
    /// if none), awake and ready for a fight if `alert`. Returns how many found room.
    pub fn place_monsters(&mut self, kind: Kind, count: usize, offset: Option<IVec2>, alert: bool) -> usize {
        let me = self.actors[0].pos;
        let want = me + offset.unwrap_or(ivec2(3, 0));
        let mut placed = 0;
        for _ in 0..count {
            let spot = (0..self.map.tiles.len())
                .map(|i| self.map.pos(i))
                .filter(|&p| {
                    p != me
                        && self.map.open(p)
                        && self.map.tile(p) != crate::map::Tile::Water
                        && self.occupant(p).is_none()
                })
                // Nearest the wanted tile; of those, the ones the lamplighter can see first.
                .min_by_key(|&p| ((p - want).length_squared(), !self.map.clear_line(me, p), p.y, p.x));
            let Some(at) = spot else { break };
            let mut m = Actor::new(kind, at, self.depth);
            m.alert = alert;
            m.flip = at.x < me.x;
            self.actors.push(m);
            placed += 1;
        }
        placed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creatures_and_curios_are_found_by_name() {
        assert_eq!(kind_named("Rat"), Some(Kind::Rat));
        assert!(kind_named("player").is_none() && kind_named("nonsuch").is_none());
        assert!(kind_named("skeleton").is_some());
        assert_eq!(curio_named("wick-ash"), Some(CurioId::WickAsh));
        assert_eq!(curio_named("Rat bone charm"), Some(CurioId::RatBoneCharm));
        assert!(curio_named("nope").is_none());
    }

    #[test]
    fn monsters_are_set_down_beside_the_lamplighter_awake() {
        let mut g = Game::new(5);
        g.descend();
        g.clear_monsters();
        assert_eq!(g.actors.len(), 1);
        let me = g.actors[0].pos;
        assert_eq!(g.place_monsters(Kind::Rat, 3, None, true), 3);
        assert_eq!(g.actors.len(), 4);
        let mut spots: Vec<IVec2> = g.actors[1..].iter().map(|a| a.pos).collect();
        spots.sort_by_key(|p| (p.x, p.y));
        spots.dedup();
        assert_eq!(spots.len(), 3, "each on a tile of its own");
        for a in &g.actors[1..] {
            assert!(a.alert && a.pos != me && (a.pos - me).abs().max_element() <= 6);
        }
    }

    #[test]
    fn a_wanted_offset_is_honoured_where_the_ground_is_open() {
        let mut g = Game::new(5);
        g.descend();
        g.clear_monsters();
        let me = g.actors[0].pos;
        let want =
            (-2..=2).flat_map(|x| (-2..=2).map(move |y| ivec2(x, y))).find(|&d| g.map.open(me + d) && d != IVec2::ZERO);
        let d = want.expect("open ground near the stair");
        g.place_monsters(Kind::Rat, 1, Some(d), false);
        assert_eq!(g.actors[1].pos, me + d);
        assert!(!g.actors[1].alert);
    }

    #[test]
    fn level_health_and_curios_can_be_set_on_their_own() {
        let mut g = Game::new(5);
        g.set_level(9);
        assert_eq!(g.level, 9);
        assert_eq!(g.actors[0].hp, g.actors[0].max_hp);
        let max = g.actors[0].max_hp;
        g.set_health(1000);
        assert_eq!(g.actors[0].hp, max);
        g.set_health(0);
        assert_eq!(g.actors[0].hp, 1);
        assert!(g.carry_curio(CurioId::WickAsh));
        assert!(!g.carry_curio(CurioId::WickAsh), "not the same twice");
        assert!(g.carry_curio(CurioId::WellBucket) && g.carry_curio(CurioId::NaveRibbon));
        assert!(!g.carry_curio(CurioId::PellsFleece), "the pouch holds three");
    }
}
