//! Vows: handicaps the lamplighter may swear before a descent, offered once the
//! great bell has been rung. They are plain data, like `class::ALL`: a new vow is a
//! variant of `Vow`, an entry in `ALL`, and the rule it bends where the game checks
//! `Game::vowed`.
//!
//! A vow only ever makes a run harder, never easier, and is marked on the run's line
//! in the history (see `profile.rs`).

use serde::{Deserialize, Serialize};

/// Kept by name in saves and in the profile, so never rename a shipped variant.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Vow {
    /// Mara's shop sells no potions.
    DryFlask,
    /// The Warden is roused the moment the lamplighter reaches its floor.
    WakingChain,
}

pub struct Info {
    pub vow: Vow,
    pub name: &'static str,
    /// A few lowercase words, for the history line.
    pub tag: &'static str,
    /// What it asks of the lamplighter.
    pub blurb: &'static str,
    /// The line in the log as the run begins.
    pub oath: &'static str,
}

pub const ALL: [Info; 2] = [
    Info {
        vow: Vow::DryFlask,
        name: "Dry Flask",
        tag: "dry flask",
        blurb: "Mara's shop will sell you no potions. You have only what the dark gives up.",
        oath: "You swear off Mara's potions.",
    },
    Info {
        vow: Vow::WakingChain,
        name: "Waking Chain",
        tag: "roused Warden",
        blurb: "The Warden is roused the moment you reach its floor, and will not rest until one of you falls.",
        oath: "You swear the Warden will not wait for you.",
    },
];

impl Vow {
    pub fn info(self) -> &'static Info {
        ALL.iter().find(|i| i.vow == self).expect("every vow has an entry in ALL")
    }
}
