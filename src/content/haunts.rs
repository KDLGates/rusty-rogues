//! Haunts: the way an area is furnished as some creature's home. Monsters of the
//! matching kind turn up there more often than elsewhere (see `Game::populate`),
//! so the furnishings hint at what lives in a room without promising it.
//!
//! A haunt is a list of furnishing steps (`props::Part`), and which creature keeps
//! it is the creature's own `MonsterDef::haunt`. Themes choose which haunts their
//! rooms and lairs are given (see `themes::Style` and `themes::Lairs`).

use super::props::{Along, Corner, Decor, Part};
use std::fmt;

/// A haunt in `HAUNTS`, by position.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Haunt(u8);

/// The built-in haunts, named for use in code and tests; they must stay in
/// `HAUNTS` order (a test checks).
#[allow(non_upper_case_globals)]
impl Haunt {
    /// Straw nests and burst sacks.
    pub const Rats: Haunt = Haunt(0);
    /// Puddles of ooze and cracked urns.
    pub const Slimes: Haunt = Haunt(1);
    /// A hoard of scavenged finery: coin and gilt cups, and the likeliest place for a chest.
    pub const Goblins: Haunt = Haunt(2);
    /// Graves and bones, where the dead rise.
    pub const Dead: Haunt = Haunt(3);
    /// A roost among stalagmites, littered with the bones of prey.
    pub const Bats: Haunt = Haunt(4);
    /// A den of boulders and broken rock.
    pub const Crawlers: Haunt = Haunt(5);
}

impl fmt::Debug for Haunt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl Haunt {
    pub fn def(self) -> &'static HauntDef {
        &HAUNTS[self.0 as usize]
    }

    pub fn id(self) -> &'static str {
        self.def().id
    }

    pub fn from_id(id: &str) -> Option<Haunt> {
        HAUNTS.iter().position(|h| h.id == id).map(|i| Haunt(i as u8))
    }

    pub fn all() -> impl Iterator<Item = Haunt> {
        (0..HAUNTS.len() as u8).map(Haunt)
    }
}

impl serde::Serialize for Haunt {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Haunt {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Haunt::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Haunt {id:?}")))
    }
}

pub struct HauntDef {
    /// Stable name, for saves and lookups.
    pub id: &'static str,
    /// Instead of everything else, in a room that keeps graves (the room's theme says how
    /// often that is).
    pub graves: &'static [Part],
    /// What a room is laid out with, along its walls and down its middle.
    pub in_room: &'static [Part],
    /// What a lair or closet is strewn with, having no walls of its own to lay along.
    pub in_lair: &'static [Part],
    /// What goes everywhere.
    pub always: &'static [Part],
    /// Its keepers hoard: a level's chest, if it has one, stands here for choice.
    pub hoard: bool,
}

impl HauntDef {
    /// The furnishings that give this haunt away.
    pub fn marks(&self) -> impl Iterator<Item = Decor> + '_ {
        [self.graves, self.in_room, self.in_lair, self.always].into_iter().flatten().flat_map(|p| p.decors())
    }
}

const fn strew(decor: Decor, base: i32, per: i32, cap: i32, by_wall: bool) -> Part {
    Part::Strew { decor, base, per, cap, by_wall }
}

/// The order of this table is part of how levels are made: see `Haunt`.
pub static HAUNTS: [HauntDef; 6] = [
    HauntDef {
        id: "rats",
        graves: &[],
        in_room: &[],
        in_lair: &[],
        always: &[
            strew(Decor::Nest, 1, 20, 0, true),
            strew(Decor::Sack, 1, 24, 0, true),
            strew(Decor::Bones, 0, 14, 0, false),
        ],
        hoard: false,
    },
    HauntDef {
        id: "slimes",
        graves: &[],
        in_room: &[],
        in_lair: &[],
        always: &[strew(Decor::Ooze, 2, 10, 0, false), strew(Decor::Urn, 1, 20, 0, true)],
        hoard: false,
    },
    HauntDef {
        id: "goblins",
        graves: &[],
        in_room: &[
            Part::At { decor: Decor::Goblets, corner: Corner::TopMiddle },
            Part::Column { decor: Decor::RugDown, min_room: (5, 5) },
        ],
        in_lair: &[strew(Decor::Goblets, 1, 0, 0, true)],
        always: &[strew(Decor::Coins, 1, 14, 4, false), strew(Decor::Goblets, 1, 30, 0, false)],
        hoard: true,
    },
    HauntDef {
        id: "dead",
        graves: &[Part::Graves { plain: Decor::Slab, carved: Decor::Headstone }],
        in_room: &[Part::Hang { decor: Decor::Shelf, along: Along::Alternate, min_width: 0 }],
        in_lair: &[],
        always: &[strew(Decor::BonePile, 1, 14, 0, true), strew(Decor::Bones, 0, 8, 0, false)],
        hoard: false,
    },
    HauntDef {
        id: "bats",
        graves: &[],
        in_room: &[],
        in_lair: &[],
        always: &[strew(Decor::Stalagmite, 2, 10, 0, true), strew(Decor::Bones, 0, 12, 0, false)],
        hoard: false,
    },
    HauntDef {
        id: "crawlers",
        graves: &[],
        in_room: &[],
        in_lair: &[],
        always: &[strew(Decor::Boulder, 2, 12, 0, true), strew(Decor::Rubble, 0, 10, 0, false)],
        hoard: false,
    },
];
