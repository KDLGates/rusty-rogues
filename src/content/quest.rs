//! The story's quest: what stands in the way, what it leaves behind and how it
//! ends. The Underkeep has one quest, a chain of three milestones: a boss keeps
//! the stair at the bottom of the crypts (`Boss`), laying it to rest drops a relic
//! (`Relic`), and carrying that relic home to a place in town closes the story
//! (`Finale`). All of its numbers, names and words are here; how its beats play
//! out (the boss's fall, the bell's ringing) is the game's code, which asks this
//! data which creature, where and what.

use super::monsters::Kind;
use crate::lore;
use crate::sounds::Ambience;
use crate::tileset as ts;
use macroquad::prelude::IVec2;
use std::fmt;

/// A story event the player has reached. Dialogue and the shop are keyed on
/// these. Written as their id.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Milestone(pub &'static str);

/// The milestones of the built-in quest, in the order they are reached.
#[allow(non_upper_case_globals)]
impl Milestone {
    /// Defeated the Warden who haunts the deep crypt.
    pub const WardenLaidToRest: Milestone = Milestone("warden_laid_to_rest");
    /// Recovered the clapper of the abbey's silent bell.
    pub const BellClapperFound: Milestone = Milestone("bell_clapper_found");
    /// Rang the great bell again with its clapper.
    pub const BellRung: Milestone = Milestone("bell_rung");
}

impl fmt::Debug for Milestone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Milestone {
    pub fn id(self) -> &'static str {
        self.0
    }

    pub fn from_id(id: &str) -> Option<Milestone> {
        QUEST.milestones().into_iter().find(|m| m.0 == id)
    }
}

impl serde::Serialize for Milestone {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Milestone {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Milestone::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Milestone {id:?}")))
    }
}

pub struct Quest {
    pub id: &'static str,
    pub boss: Boss,
    pub relic: Relic,
    pub finale: Finale,
}

impl Quest {
    /// Every milestone of the quest, in order.
    pub fn milestones(&self) -> [Milestone; 3] {
        [self.boss.slain, self.relic.found, self.finale.reached]
    }
}

/// A boss that keeps the stair down on one level, in a hall of its own.
pub struct Boss {
    pub monster: Kind,
    /// The level whose stair it keeps.
    pub depth: i32,
    pub hall: Hall,
    /// Reached on its death, and it never returns afterwards.
    pub slain: Milestone,
    /// The level sign while it stands.
    pub sign: &'static [&'static str],
    /// The banner as it falls.
    pub fallen: &'static [&'static str],
    /// Log lines: trying the stair while it stands, its death, and what it drops.
    pub blocks: &'static str,
    pub laid_to_rest: &'static str,
    pub drop: &'static str,
    /// Gold it drops with the relic: this much plus this much per depth.
    pub gold: (i32, i32),
}

/// An open room around the stair, where the boss is met with space to dodge.
pub struct Hall {
    pub size: IVec2,
    /// Pillars stand this far in from each corner, each alone in open floor, to duck behind.
    pub pillars: i32,
    /// The sound that swells as the player nears it, while the boss still stands.
    pub ambience: Ambience,
}

/// What the boss leaves behind, carried home.
pub struct Relic {
    pub sprite: usize,
    /// Reached on taking it up.
    pub found: Milestone,
    pub taken: &'static str,
    /// The banner on taking it up, and the reminder in the HUD while it is carried.
    pub banner: &'static [&'static str],
    pub carried: &'static str,
}

/// How the story ends: the relic is brought to a place in town.
pub struct Finale {
    pub reached: Milestone,
    /// The card shown over the world once it is reached: a title, then lines.
    pub ending: &'static [&'static str],
}

pub static QUEST: Quest = Quest {
    id: "the_silent_bell",
    boss: Boss {
        monster: Kind::Warden,
        depth: crate::map::LAST_CRYPT,
        hall: Hall { size: IVec2::new(15, 11), pillars: 3, ambience: Ambience::WardenHall },
        slain: Milestone::WardenLaidToRest,
        sign: lore::WARDEN_SIGN,
        fallen: lore::WARDEN_FALLEN,
        blocks: lore::WARDEN_BLOCKS,
        laid_to_rest: lore::WARDEN_LAID_TO_REST,
        drop: lore::WARDEN_DROP,
        gold: (30, 3),
    },
    relic: Relic {
        sprite: ts::CLAPPER,
        found: Milestone::BellClapperFound,
        taken: lore::CLAPPER_TAKEN,
        banner: lore::CLAPPER_FOUND,
        carried: lore::CLAPPER_CARRIED,
    },
    finale: Finale { reached: Milestone::BellRung, ending: lore::ENDING },
};
