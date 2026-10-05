//! Creatures: the player, the monsters of the Underkeep and the boss. Everything
//! about one is a field of its `MonsterDef`: its numbers, how it moves and looks,
//! where it spawns, and the abilities it has. The simulation asks the definition
//! rather than comparing against a particular creature, so a new creature is a
//! new row in `MONSTERS` (plus a sprite and, for a new death cry, a sound).

use crate::lore;
use crate::sounds::Sfx;
use crate::tileset as ts;
use macroquad::prelude::Color;
use std::fmt;

/// Sight radius of the player's lantern, in tiles.
pub const FOV_RADIUS: i32 = 9;

/// A creature in `MONSTERS`, by position. Handles are what actors and saves refer
/// to; `Kind::id` is the stable name to write to disk.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kind(u8);

/// The built-in creatures, named so code and tests can say `Kind::Rat`. They must
/// stay in `MONSTERS` order (a test checks).
#[allow(non_upper_case_globals)]
impl Kind {
    pub const Player: Kind = Kind(0);
    pub const Rat: Kind = Kind(1);
    pub const Slime: Kind = Kind(2);
    pub const Goblin: Kind = Kind(3);
    pub const Skeleton: Kind = Kind(4);
    pub const Gloamwing: Kind = Kind(5);
    pub const Cragback: Kind = Kind(6);
    /// The boss of the deep crypt. Never spawned at random: see `content::quest`.
    pub const Warden: Kind = Kind(7);
}

impl fmt::Debug for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl Kind {
    pub fn stats(self) -> &'static MonsterDef {
        &MONSTERS[self.0 as usize]
    }

    pub fn id(self) -> &'static str {
        self.stats().id
    }

    pub fn from_id(id: &str) -> Option<Kind> {
        MONSTERS.iter().position(|m| m.id == id).map(|i| Kind(i as u8))
    }

    /// Every creature that can appear at random on `depth`, in table order.
    pub fn spawnable(depth: i32) -> impl Iterator<Item = Kind> {
        (0..MONSTERS.len() as u8).map(Kind).filter(move |k| k.stats().spawn.is_some_and(|s| s.min_depth <= depth))
    }

    /// Damage its hide or shell turns from every blow it takes (a hit always does at least 1).
    pub fn shell(self) -> i32 {
        self.stats().traits.shell
    }

    /// Too massive to be knocked back.
    pub fn holds_ground(self) -> bool {
        self.stats().traits.holds_ground
    }

    /// Casts a chain at a distant foe to drag them in (see `Game::cast_chain`).
    pub fn casts_chain(self) -> bool {
        self.stats().traits.chain.is_some()
    }

    /// Every few seconds, up close, sweeps a wide arc (see `Game::heave`).
    pub fn cleaves(self) -> bool {
        self.stats().traits.cleave.is_some()
    }

    /// Darts back out of reach after each bite, so it has to be caught as it comes in.
    pub fn flits(self) -> bool {
        self.stats().traits.flits
    }

    pub fn death_sound(self) -> Sfx {
        self.stats().death
    }

    pub fn blood(self) -> Color {
        self.stats().blood
    }
}

/// When and how often a creature turns up at random, and where its toughness
/// starts to grow: each level below `min_depth` adds to its health and damage.
#[derive(Clone, Copy)]
pub struct Spawn {
    pub min_depth: i32,
    pub weight: i32,
}

/// How a creature is animated while it moves.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Two walk frames, alternating by stride.
    Walk,
    /// Always on the wing: base, wings up, base, wings down.
    Wingbeat,
}

/// A chain the creature casts at a distant foe: it swings the chain overhead for
/// `windup` seconds along a straight line out to `reach` tiles, then lashes it
/// along that line. A foe still on the line is bitten for `1 / share` of a normal
/// blow and dragged to the caster's feet, staggered for `stagger` seconds.
#[derive(Clone, Copy)]
pub struct ChainSpec {
    pub windup: f32,
    pub reach: i32,
    pub cooldown: f32,
    pub share: i32,
    pub stagger: f32,
    /// Seconds after spawning before the first cast.
    pub first: f32,
    /// What the log says when it catches someone.
    pub catch: &'static str,
    /// Heard as the swing starts.
    pub sound: Sfx,
}

/// A cleave: up close it heaves its weapon back for `windup` seconds, then sweeps
/// the tile it aims at and the two beside it for `damage` (numerator, denominator)
/// of a normal blow, throwing a foe still in the arc back a pace and staggering
/// them for `stagger` seconds.
#[derive(Clone, Copy)]
pub struct CleaveSpec {
    pub windup: f32,
    pub cooldown: f32,
    pub damage: (i32, i32),
    pub stagger: f32,
    pub first: f32,
    pub catch: &'static str,
    pub sound: Sfx,
}

/// What sets a creature apart in a fight and in how it behaves.
#[derive(Clone, Copy)]
pub struct Traits {
    pub shell: i32,
    pub holds_ground: bool,
    pub flits: bool,
    /// Once roused it never loses the trail.
    pub relentless: bool,
    /// Stands its post until roused, and returns there, healed, when the player
    /// comes back to its level.
    pub sentinel: bool,
    pub chain: Option<ChainSpec>,
    pub cleave: Option<CleaveSpec>,
}

const PLAIN: Traits = Traits {
    shell: 0,
    holds_ground: false,
    flits: false,
    relentless: false,
    sentinel: false,
    chain: None,
    cleave: None,
};

pub struct MonsterDef {
    /// Stable name, for saves and lookups.
    pub id: &'static str,
    /// What the log calls it.
    pub name: &'static str,
    pub sprite: usize,
    pub hp: i32,
    pub atk: (i32, i32),
    /// Seconds per tile moved.
    pub move_delay: f32,
    /// Seconds of recovery after an attack.
    pub attack_delay: f32,
    /// Seconds a monster winds up before it strikes, telegraphing the blow. The
    /// wind-up overlaps the end of its recovery, so it doesn't slow its attacks.
    pub windup: f32,
    pub sight: i32,
    pub xp: i32,
    /// `None` for creatures that are never rolled for at random.
    pub spawn: Option<Spawn>,
    pub blood: Color,
    pub death: Sfx,
    pub motion: Motion,
    /// Drawn this many times its tile.
    pub scale: f32,
    /// The title over its health bar across the screen, for bosses; the rest
    /// get a small bar over their heads once wounded.
    pub boss: Option<&'static str>,
    pub traits: Traits,
}

const fn red() -> Color {
    Color::from_rgba(190, 30, 40, 255)
}

pub static MONSTERS: [MonsterDef; 8] = [
    MonsterDef {
        id: "player",
        name: "you",
        sprite: ts::PLAYER,
        hp: 30,
        atk: (2, 5),
        move_delay: 0.13,
        attack_delay: 0.32,
        windup: 0.0,
        sight: FOV_RADIUS,
        xp: 0,
        spawn: None,
        blood: red(),
        death: Sfx::RatDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        traits: PLAIN,
    },
    MonsterDef {
        id: "rat",
        name: "rat",
        sprite: ts::RAT,
        hp: 4,
        atk: (1, 2),
        move_delay: 0.2,
        attack_delay: 0.6,
        windup: 0.22,
        sight: 7,
        xp: 1,
        spawn: Some(Spawn { min_depth: 1, weight: 4 }),
        blood: red(),
        death: Sfx::RatDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        traits: PLAIN,
    },
    MonsterDef {
        id: "slime",
        name: "slime",
        sprite: ts::SLIME,
        hp: 10,
        atk: (2, 3),
        move_delay: 0.55,
        attack_delay: 1.0,
        windup: 0.45,
        sight: 5,
        xp: 2,
        spawn: Some(Spawn { min_depth: 1, weight: 3 }),
        blood: Color::from_rgba(100, 200, 90, 255),
        death: Sfx::SlimeDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        traits: PLAIN,
    },
    MonsterDef {
        id: "goblin",
        name: "goblin",
        sprite: ts::GOBLIN,
        hp: 9,
        atk: (2, 4),
        move_delay: 0.3,
        attack_delay: 0.75,
        windup: 0.3,
        sight: 8,
        xp: 3,
        spawn: Some(Spawn { min_depth: 2, weight: 3 }),
        blood: red(),
        death: Sfx::GoblinDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        traits: PLAIN,
    },
    MonsterDef {
        id: "skeleton",
        name: "skeleton",
        sprite: ts::SKELETON,
        hp: 15,
        atk: (3, 6),
        move_delay: 0.36,
        attack_delay: 0.9,
        windup: 0.38,
        sight: 9,
        xp: 5,
        spawn: Some(Spawn { min_depth: 3, weight: 3 }),
        blood: Color::from_rgba(230, 230, 220, 255),
        death: Sfx::SkeletonDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        traits: PLAIN,
    },
    MonsterDef {
        id: "gloamwing",
        name: "gloamwing",
        sprite: ts::GLOAMWING,
        hp: 12,
        atk: (3, 6),
        move_delay: 0.15,
        attack_delay: 0.8,
        windup: 0.2,
        sight: 10,
        xp: 6,
        spawn: Some(Spawn { min_depth: 6, weight: 3 }),
        blood: red(),
        death: Sfx::GloamwingDeath,
        motion: Motion::Wingbeat,
        scale: 1.0,
        boss: None,
        traits: Traits { flits: true, ..PLAIN },
    },
    MonsterDef {
        id: "cragback",
        name: "cragback",
        sprite: ts::CRAGBACK,
        hp: 28,
        atk: (5, 9),
        move_delay: 0.5,
        attack_delay: 1.2,
        windup: 0.5,
        sight: 6,
        xp: 10,
        spawn: Some(Spawn { min_depth: 8, weight: 2 }),
        blood: Color::from_rgba(120, 112, 96, 255),
        death: Sfx::CragbackDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        traits: Traits { shell: 2, ..PLAIN },
    },
    MonsterDef {
        id: "warden",
        name: "Warden",
        sprite: ts::WARDEN,
        hp: 160,
        atk: (7, 13),
        move_delay: 0.42,
        attack_delay: 1.0,
        windup: 0.55,
        sight: 10,
        xp: 40,
        spawn: None,
        blood: Color::from_rgba(230, 230, 220, 255),
        death: Sfx::WardenDeath,
        motion: Motion::Walk,
        scale: 1.5,
        boss: Some("THE WARDEN"),
        traits: Traits {
            holds_ground: true,
            relentless: true,
            sentinel: true,
            chain: Some(ChainSpec {
                windup: 0.4,
                reach: 5,
                cooldown: 3.5,
                share: 3,
                stagger: 0.3,
                first: 1.5,
                catch: lore::WARDEN_CHAINED,
                sound: Sfx::WardenChain,
            }),
            cleave: Some(CleaveSpec {
                windup: 0.4,
                cooldown: 4.0,
                damage: (3, 2),
                stagger: 0.3,
                first: 1.5,
                catch: lore::WARDEN_CLEAVED,
                sound: Sfx::WardenCleave,
            }),
            ..PLAIN
        },
    },
];
