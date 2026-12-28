//! The duties of the grave-wardens' nightly round: one thing to be done on a floor besides getting off it. A floor's
//! duty is a row in `DUTIES`; `duty.rs` lays it out, keeps count of it and pays for it. It is always optional: the
//! stair stays open, and leaving the duty undone is the harder way down.

use super::monsters::Kind;
use crate::lore;

/// A duty in `DUTIES`, by position. Saves write its id.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Duty(u8);

/// What has to be done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    /// Light every brazier on the floor.
    Braziers,
    /// One of the dead walks: lead `walker` to the empty niche with his name over it, and lay him to rest there.
    Return { walker: Kind },
    /// Take the key from the far end of a hall of sleeping dead and get it to the barred stair. Each heap of bones is
    /// one of `risers`, and they get up, nearest first, once the key leaves its place. The stair can also be beaten open.
    Key { riser: Kind },
    /// The floor is half under water. Turn both iron wheels, each of which drains its share.
    Sluices,
}

pub struct DutyDef {
    /// Stable name, for saves and lookups.
    pub id: &'static str,
    /// The floor it is done on.
    pub depth: i32,
    pub task: Task,
    /// Gold paid as it is done, on top of the stair being shown and a little health.
    pub gold: i32,
    /// Told on first coming to the floor.
    pub told: &'static str,
    /// The line on screen while there is work to do, and once there is none.
    pub goal: &'static str,
    pub done: &'static str,
    /// The journal's word on how to go about it.
    pub how: &'static str,
    /// Who waits beside the boss if it was left undone.
    pub guard: Kind,
}

pub static DUTIES: [DutyDef; 4] = [
    DutyDef {
        id: "braziers",
        depth: 1,
        task: Task::Braziers,
        gold: 15,
        told: lore::DUTY_BRAZIERS_TOLD,
        goal: "Light the braziers",
        done: "Braziers lit",
        how: lore::DUTY_BRAZIERS_HOW,
        guard: Kind::Goblin,
    },
    DutyDef {
        id: "return",
        depth: 2,
        task: Task::Return { walker: Kind::Restless },
        gold: 30,
        told: lore::DUTY_RETURN_TOLD,
        goal: "Lead the dead man to his niche",
        done: "The dead man is at rest",
        how: lore::DUTY_RETURN_HOW,
        guard: Kind::Restless,
    },
    DutyDef {
        id: "sluices",
        depth: 3,
        task: Task::Sluices,
        gold: 35,
        told: lore::DUTY_SLUICE_TOLD,
        goal: "Turn the sluice wheels",
        done: "The crypt is drained",
        how: lore::DUTY_SLUICE_HOW,
        guard: Kind::Slime,
    },
    DutyDef {
        id: "key",
        depth: 4,
        task: Task::Key { riser: Kind::Skeleton },
        gold: 40,
        told: lore::DUTY_KEY_TOLD,
        goal: "Take the Warden's key",
        done: "You have the Warden's key",
        how: lore::DUTY_KEY_HOW,
        guard: Kind::Skeleton,
    },
];

impl Duty {
    pub fn def(self) -> &'static DutyDef {
        &DUTIES[self.0 as usize]
    }

    /// The duty of the floor at `depth`, if it has one.
    pub fn of(depth: i32) -> Option<Duty> {
        DUTIES.iter().position(|d| d.depth == depth).map(|i| Duty(i as u8))
    }

    pub fn from_id(id: &str) -> Option<Duty> {
        DUTIES.iter().position(|d| d.id == id).map(|i| Duty(i as u8))
    }
}

impl std::fmt::Debug for Duty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.def().id)
    }
}

impl serde::Serialize for Duty {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.def().id)
    }
}

impl<'de> serde::Deserialize<'de> for Duty {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Duty::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown Duty {id:?}")))
    }
}
