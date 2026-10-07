//! Relighting Hollowmere: four pieces of the town that fell to ruin when the bells
//! stopped, and that the lamplighter can pay to mend. Gold given goes into a
//! fund that outlives the run (it is kept in the profile, not the save), so a
//! death costs the gold on the lamplighter but never what the town has been given.
//!
//! A restoration is variety, not power. Each one changes how Hollowmere looks
//! and what its people say, and opens one pool of finds for later runs (see
//! `Info::unlocks`); none of them makes the lamplighter stronger.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Restoration {
    /// The iron lanterns along the north road, cold since the bells stopped.
    Lanterns,
    /// The old well's winch.
    Winch,
    /// The banners that hung in the abbey's nave.
    Banners,
    /// The bell tower's stair.
    Stair,
}

pub const COUNT: usize = 4;

/// What a restoration opens for later runs. The curio and bounty tables gate
/// their entries on `Game::restored`; nothing here changes the lamplighter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pool {
    Curio,
    Bounty,
}

impl Pool {
    /// What the fund window says it opens.
    pub fn line(self) -> &'static str {
        match self {
            Pool::Curio => "Once done, a new curio can turn up below.",
            Pool::Bounty => "Once done, Captain Hask posts a new kind of bounty.",
        }
    }
}

pub struct Info {
    pub which: Restoration,
    /// Stable key in the profile; never change one once shipped.
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// What the log says when the last of the gold is given.
    pub done: &'static str,
    /// Gold that has to be given before the work is done.
    pub cost: i32,
    /// What it opens for later runs, which the curio and bounty tables gate on `Game::restored`.
    pub unlocks: Pool,
}

pub const ALL: [Info; COUNT] = [
    Info {
        which: Restoration::Lanterns,
        id: "lanterns",
        name: "Relight the north-road lanterns",
        blurb: "Iron lanterns line the road to the abbey. They have stood cold since the bells stopped.",
        done: "Hollowmere's road lanterns burn again, one after another, all the way up to the abbey.",
        cost: 60,
        unlocks: Pool::Bounty,
    },
    Info {
        which: Restoration::Winch,
        id: "winch",
        name: "Mend the well's winch",
        blurb: "The crank is cracked and the rope frayed through. Whatever fell down there is still down there.",
        done: "The winch turns again. The old well has a rope that holds.",
        cost: 100,
        unlocks: Pool::Curio,
    },
    Info {
        which: Restoration::Banners,
        id: "banners",
        name: "Rehang the abbey's banners",
        blurb: "The nave's banners came down in the dark winter. Brother Edric would see them up again.",
        done: "The banners hang in the abbey's nave once more, red against the stone.",
        cost: 160,
        unlocks: Pool::Curio,
    },
    Info {
        which: Restoration::Stair,
        id: "stair",
        name: "Repair the bell tower's stair",
        blurb: "Planks and rubble choke the foot of the tower. Someone has to clear it, and set new steps.",
        done: "The tower's stair is cleared and set with new steps, and the foot of the tower is clean.",
        cost: 220,
        unlocks: Pool::Bounty,
    },
];

/// How much one press of the key gives.
pub const STEP: i32 = 20;

impl Restoration {
    pub fn info(self) -> &'static Info {
        &ALL[self as usize]
    }

    pub fn cost(self) -> i32 {
        self.info().cost
    }
}

/// What Hollowmere has been given, by restoration id. It lives in the profile
/// and is handed to the `Game`, which reads it and adds to it but never saves it
/// with a run. Ids this build doesn't know (from a newer one) are kept and ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Fund(BTreeMap<String, i32>);

impl Fund {
    /// Gold given so far towards `r`, never more than its cost.
    pub fn given(&self, r: Restoration) -> i32 {
        self.0.get(r.info().id).copied().unwrap_or(0).clamp(0, r.cost())
    }

    pub fn remaining(&self, r: Restoration) -> i32 {
        r.cost() - self.given(r)
    }

    pub fn restored(&self, r: Restoration) -> bool {
        self.remaining(r) == 0
    }

    pub fn restored_count(&self) -> usize {
        ALL.iter().filter(|i| self.restored(i.which)).count()
    }

    /// Adds up to `gold` towards `r` and returns how much was taken: nothing
    /// past what the work still needs.
    pub fn give(&mut self, r: Restoration, gold: i32) -> i32 {
        let taken = gold.clamp(0, self.remaining(r));
        if taken > 0 {
            *self.0.entry(r.info().id.to_string()).or_insert(0) += taken;
        }
        taken
    }

    /// Everything done at once, for the `--restored` dev flag.
    pub fn complete() -> Self {
        Self(ALL.iter().map(|i| (i.id.to_string(), i.cost)).collect())
    }

    /// The restorations named in a comma-separated list (or `all`), done in full,
    /// for the `--restored` dev flag.
    pub fn from_names(names: &str) -> Self {
        if names == "all" {
            return Self::complete();
        }
        let mut fund = Self::default();
        for name in names.split(',') {
            if let Some(info) = ALL.iter().find(|i| i.id == name.trim()) {
                fund.give(info.which, info.cost);
            }
        }
        fund
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_enum_order_with_unique_ids() {
        for (i, info) in ALL.iter().enumerate() {
            assert_eq!(info.which as usize, i, "{} is out of order", info.id);
            assert!(info.cost > 0 && info.cost % STEP == 0, "{} costs {}", info.id, info.cost);
            assert!(ALL.iter().filter(|o| o.id == info.id).count() == 1, "{} is repeated", info.id);
        }
    }

    #[test]
    fn gifts_add_up_and_stop_at_the_cost() {
        let mut fund = Fund::default();
        let r = Restoration::Lanterns;
        assert_eq!(fund.give(r, STEP), STEP);
        assert_eq!((fund.given(r), fund.restored(r)), (STEP, false));
        assert_eq!(fund.give(r, 1000), r.cost() - STEP, "no more than the work needs");
        assert!(fund.restored(r));
        assert_eq!(fund.give(r, STEP), 0, "nothing to give to finished work");
        assert_eq!(fund.give(Restoration::Winch, -5), 0);
        assert_eq!(fund.restored_count(), 1);
    }

    #[test]
    fn the_fund_round_trips_and_shrugs_off_unknown_ids() {
        let mut fund = Fund::default();
        fund.give(Restoration::Winch, 40);
        let json = serde_json::to_string(&fund).unwrap();
        assert_eq!(json, r#"{"winch":40}"#);
        assert_eq!(serde_json::from_str::<Fund>(&json).unwrap(), fund);
        let newer: Fund = serde_json::from_str(r#"{"winch":40,"lantern-oil":5}"#).unwrap();
        assert_eq!(newer.given(Restoration::Winch), 40);
        assert_eq!(newer.restored_count(), 0);
    }

    #[test]
    fn dev_names_pick_restorations() {
        assert_eq!(Fund::from_names("all").restored_count(), COUNT);
        let some = Fund::from_names("winch, stair,nonsense");
        assert!(some.restored(Restoration::Winch) && some.restored(Restoration::Stair));
        assert!(!some.restored(Restoration::Lanterns));
    }
}
