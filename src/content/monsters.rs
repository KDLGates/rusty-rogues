//! Creatures: the player, the monsters of the Underkeep and the boss. Everything
//! about one is a field of its `MonsterDef`: its numbers, how it moves and looks,
//! where it spawns, and the abilities it has. The simulation asks the definition
//! rather than comparing against a particular creature, so a new creature is a
//! new row in `MONSTERS` (plus a sprite and, for a new death cry, a sound).

use super::haunts::Haunt;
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
    /// Lives in cavern lakes and never leaves the water: see `Lair`.
    pub const Eel: Kind = Kind(7);
    /// The boss of the deep crypt. Never spawned at random: see `content::quest`.
    pub const Warden: Kind = Kind(8);
    /// From depth 10: a squat thing of the heat that lobs molten slag in an arc.
    pub const Slagspitter: Kind = Kind(9);
    /// From depth 12: lays egg-sacs that hatch into mites unless broken first.
    pub const HollowMother: Kind = Kind(10);
    /// Laid by a hollow-mother. Never spawned at random; hatches into mites.
    pub const EggSac: Kind = Kind(11);
    /// Hatches from an egg-sac. Never spawned at random.
    pub const Mite: Kind = Kind(12);
    /// One of the dead, out of his niche. Never spawned at random: see `content::duties`.
    pub const Restless: Kind = Kind(13);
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

    /// Every creature there is, in table order.
    pub fn all() -> impl Iterator<Item = Kind> {
        (0..MONSTERS.len() as u8).map(Kind)
    }

    /// Every creature that can appear at random on `depth`, in table order.
    pub fn spawnable(depth: i32) -> impl Iterator<Item = Kind> {
        (0..MONSTERS.len() as u8).map(Kind).filter(move |k| k.stats().spawn.is_some_and(|s| s.min_depth <= depth))
    }

    /// The kind of haunt it keeps, if any.
    pub fn haunt(self) -> Option<Haunt> {
        self.stats().haunt
    }

    /// Who keeps a haunt of this kind.
    pub fn keeper(haunt: Haunt) -> Kind {
        (0..MONSTERS.len() as u8).map(Kind).find(|k| k.haunt() == Some(haunt)).expect("every haunt has a keeper")
    }

    /// How a death at its hands is told: "a rat", "an eel", "the Warden" (a boss is named).
    pub fn named(self) -> String {
        let def = self.stats();
        match def.name.chars().next() {
            _ if def.boss.is_some() => format!("the {}", def.name),
            Some('a' | 'e' | 'i' | 'o' | 'u') => format!("an {}", def.name),
            _ => format!("a {}", def.name),
        }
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

    /// Never leaves the water, and swims without wading's slowdown.
    pub fn swims(self) -> bool {
        self.stats().traits.swims.is_some()
    }

    /// Charges the water it swims in and shocks everything wading there.
    pub fn shocks(self) -> bool {
        self.stats().traits.shock.is_some()
    }

    /// Lobs molten slag at a distant foe (see `Game::start_lob`).
    pub fn lobs(self) -> bool {
        self.stats().traits.lob.is_some()
    }

    /// Lays egg-sacs while its foe is in sight (see `Game::start_lay`).
    pub fn lays_eggs(self) -> bool {
        self.stats().traits.lay.is_some()
    }

    /// Part of a brood: worth nothing to slay, so whatever lays it can't be farmed.
    pub fn is_brood(self) -> bool {
        self.stats().traits.brood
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

impl serde::Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Kind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Kind::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Kind {id:?}")))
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
    /// The chain goes through one of the hall's pillars, and brings it down on the caster.
    pub topple: Option<Topple>,
}

/// A caster whose weakness is the pillars of its own hall. While any stands its mail turns blows, and only a falling
/// pillar hurts it badly. Once the last is down, blows land whole.
#[derive(Clone, Copy)]
pub struct Topple {
    /// A pillar takes 1 / `crush` of its full health.
    pub crush: i32,
    /// Blows do 1 / `mail` of their damage while it is on its feet.
    pub mail: i32,
    /// Seconds it lies open under a pillar, if the chain that brought it down caught no one.
    pub reel: f32,
    /// Seconds of fighting with every pillar standing before it brings one down itself.
    pub patience: f32,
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

/// A creature that lives in water and never leaves it. It starts out submerged,
/// unseen and unattackable, and breaks the surface when the player comes within
/// `surface_range` tiles.
#[derive(Clone, Copy)]
pub struct Swim {
    pub surface_range: i32,
}

/// A shock: the creature charges the water it swims in for `windup` seconds, the
/// whole telegraphed area lit, then discharges through it, hurting a foe still
/// wading there for `damage` (numerator, denominator) of a normal blow and
/// stunning them for `stagger` seconds. A lake of `small_lake` tiles or fewer is
/// shocked from end to end; in a bigger one it reaches `radius` tiles.
#[derive(Clone, Copy)]
pub struct ShockSpec {
    pub windup: f32,
    pub cooldown: f32,
    pub radius: i32,
    pub small_lake: usize,
    pub damage: (i32, i32),
    pub stagger: f32,
    /// Seconds after spawning before the first charge.
    pub first: f32,
    /// What the log says when it hurts someone.
    pub catch: &'static str,
    /// Heard as the charge begins, and as it discharges.
    pub charge: Sfx,
    pub discharge: Sfx,
}

/// A lob: the creature throws a glob of slag at a foe in view, `range` tiles away at
/// most and not next to it. The glob takes `windup` seconds in the air, the landing
/// tiles glowing for all of it, then hits the tile it was aimed at for `damage`
/// (numerator, denominator) of a normal blow and spatters the four tiles beside it
/// for `spatter`. It holds its ground while it has a shot, so the foe must come to it.
#[derive(Clone, Copy)]
pub struct LobSpec {
    pub windup: f32,
    pub range: i32,
    pub cooldown: f32,
    pub damage: (i32, i32),
    pub spatter: (i32, i32),
    /// Seconds after spawning before the first lob.
    pub first: f32,
    /// What the log says when it hurts someone.
    pub catch: &'static str,
    /// Heard as the glob is thrown, and as it lands.
    pub throw: Sfx,
    pub impact: Sfx,
}

/// Laying: the creature spends `time` seconds straining, then sets down a `sac` on a
/// free tile beside it nearest the foe, unless it already has `brood_max` of them
/// within `brood_range` tiles. Then it waits `cooldown` seconds to lay another.
#[derive(Clone, Copy)]
pub struct LaySpec {
    pub time: f32,
    pub cooldown: f32,
    pub brood_max: usize,
    pub brood_range: i32,
    pub first: f32,
    pub sac: Kind,
    /// What the log says when one is laid in view.
    pub laid: &'static str,
    pub sound: Sfx,
}

/// Hatching: left alone for `after` seconds, the creature splits open and `count`
/// of `brood` pour out, alert: one onto its tile, the rest into free tiles beside it.
#[derive(Clone, Copy)]
pub struct HatchSpec {
    pub after: f32,
    pub brood: Kind,
    pub count: usize,
    /// What the log says when it splits in view.
    pub split: &'static str,
    pub sound: Sfx,
}

/// One of the dead who can't rest: struck down, he gets up again, whole, `rises` seconds later. Near the niche
/// that is his he goes to it and stands there for `stands` seconds, when he can be laid to rest.
#[derive(Clone, Copy)]
pub struct Restless {
    pub rises: f32,
    pub stands: f32,
    /// How he looks lying where he fell.
    pub fallen: usize,
}

/// A creature that is set about the level on top of its usual monsters rather than
/// drawn from the general pool, so it never displaces what would have been there:
/// from `min_depth` down, each level holds `base` of them, and one more for every
/// `step` levels below that.
#[derive(Clone, Copy)]
pub struct Deep {
    pub min_depth: i32,
    pub base: i32,
    pub step: i32,
}

/// Where a creature is set at random when a level is populated, apart from the
/// general pool: in the bodies of water. A lake of at least `min_water` tiles
/// holds one, and another for every `per_tiles` tiles, up to `1 + more` in all;
/// each is there with chance `often` on the levels down to `until` and `seldom`
/// below, never on those above `min_depth`, and never within `away` steps of
/// where the player arrives.
#[derive(Clone, Copy)]
pub struct Lair {
    pub min_depth: i32,
    pub min_water: usize,
    pub per_tiles: usize,
    pub more: usize,
    pub until: i32,
    pub often: f32,
    pub seldom: f32,
    pub away: i32,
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
    pub swims: Option<Swim>,
    pub shock: Option<ShockSpec>,
    pub lob: Option<LobSpec>,
    pub lay: Option<LaySpec>,
    pub hatch: Option<HatchSpec>,
    /// Part of a brood: slaying it earns nothing (no kill, XP or loot).
    pub brood: bool,
    /// Can't be put down by force (see `duty.rs`).
    pub restless: Option<Restless>,
}

const PLAIN: Traits = Traits {
    shell: 0,
    holds_ground: false,
    flits: false,
    relentless: false,
    sentinel: false,
    chain: None,
    cleave: None,
    swims: None,
    shock: None,
    lob: None,
    lay: None,
    hatch: None,
    brood: false,
    restless: None,
};

/// What a particle is drawn as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bit {
    /// A square speck.
    Dot,
    /// A sliver, long along its flight: bone, feather or scrap.
    Shard,
    /// A round drop that stays a drop.
    Blob,
    /// A soft cloud that swells and thins as it fades: fur, dust.
    Puff,
}

/// A burst of one sort of bit flung out as a creature dies, on top of the spray
/// of its blood: `count` bits in any of `colors`, at speeds from `speed.0` to
/// `speed.1`, living about `life` seconds, `size` across (in zoom units) and
/// shedding speed at `drag` per second. See `Game::death_flair`.
#[derive(Clone, Copy)]
pub struct Spray {
    pub count: usize,
    pub bit: Bit,
    pub colors: &'static [Color],
    pub speed: (f32, f32),
    pub life: f32,
    pub size: f32,
    pub drag: f32,
}

/// The marks a kill leaves on the floor, drawn by `render::remains_marks`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stain {
    /// A few bones and a skull.
    Bones,
    /// A great dark stain strewn with bones.
    Boneyard,
    /// A green puddle.
    Puddle,
    /// A red smear, tufts of fur and a bare tail.
    Fur,
    /// A dark splatter and a scrap of kit.
    Splat,
    /// Dark feathers.
    Feathers,
    /// Chips of stone and grit.
    Rubble,
}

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
    /// Seconds an alert monster keeps hunting after it last saw the player, before it gives up
    /// the trail. Rats lose you fast; skeletons stay on your heels.
    pub memory: f32,
    pub xp: i32,
    /// `None` for creatures that are never rolled for at random.
    pub spawn: Option<Spawn>,
    /// Where it is set in the water instead.
    pub lair: Option<Lair>,
    /// Where it is set on top of the level's usual monsters.
    pub deep: Option<Deep>,
    /// The kind of haunt it keeps (see `haunts`), where the dungeon is furnished as its home.
    pub haunt: Option<Haunt>,
    pub blood: Color,
    /// How it comes apart when killed, beyond its blood.
    pub gore: &'static [Spray],
    /// What it leaves where it dies, if anything.
    pub stain: Option<Stain>,
    pub death: Sfx,
    pub motion: Motion,
    /// Drawn this many times its tile.
    pub scale: f32,
    /// The title over its health bar across the screen, for bosses; the rest
    /// get a small bar over their heads once wounded.
    pub boss: Option<&'static str>,
    /// How much it toughens for every level below where it first turns up.
    pub growth: Growth,
    pub traits: Traits,
}

/// What a creature gains for every level below `MonsterDef::native_depth`: hit points, and attack in
/// thirds of a point (so a fast hitter can grow by less than one a level).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Growth {
    pub hp: i32,
    pub atk_thirds: i32,
}

impl Growth {
    /// What most creatures gain.
    pub const STANDARD: Growth = Growth { hp: 6, atk_thirds: 6 };
}

impl MonsterDef {
    /// The depth below which it grows tougher with every level: where it first
    /// turns up, in the general pool, in the water or deep down.
    pub fn native_depth(&self) -> Option<i32> {
        self.spawn.map(|s| s.min_depth).or(self.lair.map(|l| l.min_depth)).or(self.deep.map(|d| d.min_depth))
    }
}

const fn red() -> Color {
    Color::from_rgba(190, 30, 40, 255)
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

const BONE: &[Color] = &[rgb(232, 226, 204), rgb(200, 192, 168), rgb(150, 144, 128)];

/// Bone shards and a puff of dust, for the dead.
const BONES: &[Spray] = &[
    Spray { count: 11, bit: Bit::Shard, colors: BONE, speed: (2.0, 5.5), life: 0.8, size: 3.0, drag: 4.0 },
    Spray {
        count: 5,
        bit: Bit::Puff,
        colors: &[rgb(120, 116, 108)],
        speed: (0.6, 1.8),
        life: 0.7,
        size: 3.0,
        drag: 5.0,
    },
];

/// Scraps of a winding sheet, and dust.
const LINEN: &[Spray] = &[
    Spray {
        count: 8,
        bit: Bit::Shard,
        colors: &[rgb(214, 204, 176), rgb(150, 138, 112)],
        speed: (1.0, 3.0),
        life: 0.8,
        size: 2.0,
        drag: 5.0,
    },
    Spray {
        count: 6,
        bit: Bit::Puff,
        colors: &[rgb(150, 142, 128)],
        speed: (0.6, 1.8),
        life: 0.8,
        size: 3.0,
        drag: 5.0,
    },
];

const ICHOR: &[Color] = &[rgb(100, 200, 90), rgb(150, 230, 120), rgb(70, 150, 70)];
const FUR: &[Color] = &[rgb(150, 124, 98), rgb(112, 88, 66), rgb(88, 70, 56)];
const PLUME: &[Color] = &[rgb(62, 44, 84), rgb(96, 76, 120), rgb(40, 30, 56)];
const GRIT: &[Color] = &[rgb(120, 112, 96), rgb(150, 142, 124), rgb(88, 82, 70)];
const SLAG: &[Color] = &[rgb(255, 170, 60), rgb(240, 110, 30), rgb(120, 70, 50)];
const YOLK: &[Color] = &[rgb(222, 212, 150), rgb(190, 178, 110), rgb(150, 140, 86)];
const SPLASH: &[Color] = &[rgb(150, 206, 232), rgb(210, 240, 250), rgb(90, 150, 200)];

pub static MONSTERS: [MonsterDef; 14] = [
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
        memory: 0.0,
        xp: 0,
        spawn: None,
        lair: None,
        deep: None,
        haunt: None,
        blood: red(),
        gore: &[],
        stain: None,
        death: Sfx::RatDeath,
        motion: Motion::Walk,
        scale: 1.12,
        boss: None,
        growth: Growth::STANDARD,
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
        memory: 2.0,
        xp: 1,
        spawn: Some(Spawn { min_depth: 1, weight: 4 }),
        lair: None,
        deep: None,
        haunt: Some(Haunt::Rats),
        blood: red(),
        gore: &[
            Spray { count: 7, bit: Bit::Puff, colors: FUR, speed: (0.8, 2.4), life: 0.7, size: 3.0, drag: 6.0 },
            Spray { count: 5, bit: Bit::Dot, colors: &[red()], speed: (1.5, 3.5), life: 0.4, size: 1.0, drag: 5.0 },
        ],
        stain: Some(Stain::Fur),
        death: Sfx::RatDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth { hp: 3, atk_thirds: 1 },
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
        memory: 3.0,
        xp: 2,
        spawn: Some(Spawn { min_depth: 1, weight: 3 }),
        lair: None,
        deep: None,
        haunt: Some(Haunt::Slimes),
        blood: Color::from_rgba(100, 200, 90, 255),
        gore: &[
            Spray { count: 10, bit: Bit::Blob, colors: ICHOR, speed: (0.8, 3.2), life: 0.8, size: 2.0, drag: 7.0 },
            Spray { count: 5, bit: Bit::Dot, colors: ICHOR, speed: (2.0, 4.0), life: 0.5, size: 1.0, drag: 5.0 },
        ],
        stain: Some(Stain::Puddle),
        death: Sfx::SlimeDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth { hp: 3, atk_thirds: 1 },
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
        memory: 5.0,
        xp: 3,
        spawn: Some(Spawn { min_depth: 2, weight: 3 }),
        lair: None,
        deep: None,
        haunt: Some(Haunt::Goblins),
        blood: red(),
        gore: &[
            Spray { count: 10, bit: Bit::Dot, colors: &[red()], speed: (1.5, 4.5), life: 0.55, size: 1.0, drag: 5.0 },
            Spray {
                count: 4,
                bit: Bit::Shard,
                colors: &[rgb(96, 78, 52), rgb(70, 110, 60)],
                speed: (1.5, 3.5),
                life: 0.6,
                size: 2.0,
                drag: 5.0,
            },
        ],
        stain: Some(Stain::Splat),
        death: Sfx::GoblinDeath,
        motion: Motion::Walk,
        scale: 0.85,
        boss: None,
        growth: Growth { hp: 5, atk_thirds: 8 },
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
        memory: 7.0,
        xp: 5,
        spawn: Some(Spawn { min_depth: 3, weight: 3 }),
        lair: None,
        deep: None,
        haunt: Some(Haunt::Dead),
        blood: Color::from_rgba(230, 230, 220, 255),
        gore: BONES,
        stain: Some(Stain::Bones),
        death: Sfx::SkeletonDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth { hp: 6, atk_thirds: 7 },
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
        memory: 4.0,
        xp: 6,
        spawn: Some(Spawn { min_depth: 6, weight: 3 }),
        lair: None,
        deep: None,
        haunt: Some(Haunt::Bats),
        blood: red(),
        gore: &[
            Spray { count: 9, bit: Bit::Shard, colors: PLUME, speed: (1.0, 3.0), life: 1.0, size: 3.0, drag: 2.5 },
            Spray { count: 4, bit: Bit::Dot, colors: &[red()], speed: (1.5, 3.0), life: 0.4, size: 1.0, drag: 5.0 },
        ],
        stain: Some(Stain::Feathers),
        death: Sfx::GloamwingDeath,
        motion: Motion::Wingbeat,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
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
        memory: 6.0,
        xp: 10,
        spawn: Some(Spawn { min_depth: 8, weight: 2 }),
        lair: None,
        deep: None,
        haunt: Some(Haunt::Crawlers),
        blood: Color::from_rgba(120, 112, 96, 255),
        gore: &[
            Spray { count: 14, bit: Bit::Dot, colors: GRIT, speed: (2.5, 6.0), life: 0.55, size: 1.0, drag: 6.0 },
            Spray { count: 4, bit: Bit::Blob, colors: GRIT, speed: (1.0, 3.0), life: 0.6, size: 2.0, drag: 6.0 },
        ],
        stain: Some(Stain::Rubble),
        death: Sfx::CragbackDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits { shell: 2, ..PLAIN },
    },
    MonsterDef {
        id: "eel",
        name: "eel",
        sprite: ts::EEL,
        hp: 18,
        atk: (3, 6),
        move_delay: 0.2,
        attack_delay: 0.9,
        windup: 0.3,
        sight: 9,
        memory: 5.0,
        xp: 8,
        spawn: None,
        lair: Some(Lair {
            min_depth: 6,
            min_water: 12,
            per_tiles: 90,
            more: 2,
            until: 8,
            often: 0.85,
            seldom: 0.2,
            away: 6,
        }),
        deep: None,
        haunt: None,
        blood: Color::from_rgba(90, 170, 190, 255),
        gore: &[
            Spray { count: 10, bit: Bit::Blob, colors: SPLASH, speed: (1.5, 4.0), life: 0.6, size: 2.0, drag: 5.0 },
            Spray {
                count: 6,
                bit: Bit::Dot,
                colors: &[rgb(190, 245, 255)],
                speed: (2.0, 5.0),
                life: 0.35,
                size: 1.0,
                drag: 5.0,
            },
        ],
        stain: None,
        death: Sfx::EelDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits {
            swims: Some(Swim { surface_range: 2 }),
            shock: Some(ShockSpec {
                windup: 1.0,
                cooldown: 5.0,
                radius: 4,
                small_lake: 30,
                damage: (3, 2),
                stagger: 0.35,
                first: 1.0,
                catch: lore::EEL_SHOCKED,
                charge: Sfx::EelCharge,
                discharge: Sfx::EelShock,
            }),
            ..PLAIN
        },
    },
    MonsterDef {
        id: "warden",
        name: "Warden",
        sprite: ts::WARDEN,
        hp: 160,
        atk: (9, 16),
        move_delay: 0.42,
        attack_delay: 1.0,
        windup: 0.55,
        sight: 10,
        memory: 5.0,
        xp: 40,
        spawn: None,
        lair: None,
        deep: None,
        haunt: None,
        blood: Color::from_rgba(230, 230, 220, 255),
        gore: BONES,
        stain: Some(Stain::Boneyard),
        death: Sfx::WardenDeath,
        motion: Motion::Walk,
        scale: 1.5,
        boss: Some("THE WARDEN"),
        growth: Growth::STANDARD,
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
                topple: Some(Topple { crush: 5, mail: 4, reel: 1.2, patience: 7.0 }),
            }),
            cleave: Some(CleaveSpec {
                windup: 0.4,
                cooldown: 4.0,
                damage: (2, 1),
                stagger: 0.3,
                first: 1.5,
                catch: lore::WARDEN_CLEAVED,
                sound: Sfx::WardenCleave,
            }),
            ..PLAIN
        },
    },
    MonsterDef {
        id: "slagspitter",
        name: "slagspitter",
        sprite: ts::SLAGSPITTER,
        hp: 30,
        atk: (9, 12),
        move_delay: 0.5,
        attack_delay: 1.1,
        windup: 0.4,
        sight: 9,
        memory: 5.0,
        xp: 8,
        spawn: None,
        lair: None,
        deep: Some(Deep { min_depth: 10, base: 2, step: 3 }),
        haunt: None,
        blood: Color::from_rgba(240, 130, 40, 255),
        gore: &[
            Spray { count: 10, bit: Bit::Blob, colors: SLAG, speed: (1.5, 4.0), life: 0.6, size: 2.0, drag: 4.0 },
            Spray { count: 8, bit: Bit::Shard, colors: GRIT, speed: (2.0, 5.0), life: 0.7, size: 2.0, drag: 4.0 },
        ],
        stain: Some(Stain::Rubble),
        death: Sfx::SlagspitterDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits {
            lob: Some(LobSpec {
                windup: 0.9,
                range: 7,
                cooldown: 3.0,
                damage: (3, 2),
                spatter: (1, 2),
                first: 1.0,
                catch: lore::SLAG_SPLASHED,
                throw: Sfx::SlagLob,
                impact: Sfx::SlagImpact,
            }),
            ..PLAIN
        },
    },
    MonsterDef {
        id: "hollow-mother",
        name: "hollow-mother",
        sprite: ts::HOLLOW_MOTHER,
        hp: 56,
        atk: (12, 16),
        move_delay: 0.6,
        attack_delay: 1.3,
        windup: 0.5,
        sight: 7,
        memory: 6.0,
        xp: 10,
        spawn: None,
        lair: None,
        deep: Some(Deep { min_depth: 12, base: 1, step: 3 }),
        haunt: None,
        blood: Color::from_rgba(206, 196, 130, 255),
        gore: &[
            Spray { count: 12, bit: Bit::Blob, colors: YOLK, speed: (1.5, 4.0), life: 0.7, size: 3.0, drag: 4.0 },
            Spray { count: 6, bit: Bit::Shard, colors: BONE, speed: (2.0, 4.5), life: 0.7, size: 2.0, drag: 4.0 },
        ],
        stain: Some(Stain::Splat),
        death: Sfx::HollowMotherDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits {
            lay: Some(LaySpec {
                time: 0.7,
                cooldown: 6.0,
                brood_max: 3,
                brood_range: 8,
                first: 2.0,
                sac: Kind::EggSac,
                laid: lore::SAC_LAID,
                sound: Sfx::SacHatch,
            }),
            ..PLAIN
        },
    },
    MonsterDef {
        id: "egg-sac",
        name: "egg-sac",
        sprite: ts::EGG_SAC,
        hp: 2,
        atk: (0, 0),
        move_delay: 1.0,
        attack_delay: 1.0,
        windup: 0.0,
        sight: 0,
        memory: 0.0,
        xp: 0,
        spawn: None,
        lair: None,
        deep: None,
        haunt: None,
        blood: Color::from_rgba(206, 196, 130, 255),
        gore: &[Spray { count: 10, bit: Bit::Blob, colors: YOLK, speed: (1.0, 3.0), life: 0.6, size: 2.0, drag: 4.0 }],
        stain: Some(Stain::Puddle),
        death: Sfx::EggBreak,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits {
            brood: true,
            hatch: Some(HatchSpec {
                after: 4.0,
                brood: Kind::Mite,
                count: 2,
                split: lore::SAC_HATCHED,
                sound: Sfx::SacHatch,
            }),
            ..PLAIN
        },
    },
    MonsterDef {
        id: "mite",
        name: "mite",
        sprite: ts::MITE,
        hp: 2,
        atk: (1, 2),
        move_delay: 0.1,
        attack_delay: 0.5,
        windup: 0.14,
        sight: 10,
        memory: 4.0,
        xp: 0,
        spawn: None,
        lair: None,
        deep: None,
        haunt: None,
        blood: Color::from_rgba(206, 196, 130, 255),
        gore: &[Spray { count: 6, bit: Bit::Dot, colors: YOLK, speed: (1.5, 3.5), life: 0.45, size: 1.0, drag: 5.0 }],
        stain: Some(Stain::Splat),
        death: Sfx::RatDeath,
        motion: Motion::Walk,
        scale: 1.0,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits { brood: true, ..PLAIN },
    },
    MonsterDef {
        id: "restless",
        name: "walking dead man",
        sprite: ts::RESTLESS,
        hp: 24,
        atk: (9, 13),
        // Slow enough to lead, and to lose.
        move_delay: 0.46,
        attack_delay: 1.7,
        windup: 0.7,
        sight: 8,
        memory: 4.0,
        xp: 0,
        spawn: None,
        lair: None,
        deep: None,
        haunt: None,
        blood: rgb(150, 142, 128),
        gore: LINEN,
        stain: None,
        death: Sfx::SkeletonDeath,
        motion: Motion::Walk,
        scale: 1.2,
        boss: None,
        growth: Growth::STANDARD,
        traits: Traits { restless: Some(Restless { rises: 3.0, stands: 7.0, fallen: ts::RESTLESS_FALLEN }), ..PLAIN },
    },
];
