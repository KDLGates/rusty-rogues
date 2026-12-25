//! Nights: what sort of trouble a run is made of. Every run is one night, drawn from
//! its seed, and the night leans the encounters below towards some schemes and away
//! from others (see `night.rs` for how a floor's encounters are dealt, and
//! `packs.rs` for how each scheme plays out). A night may turn part-way down.
//!
//! A new night is a new row in `NIGHTS`.

use crate::night::Scheme;

/// How a night leans from some depth down: each scheme's weight in the draw.
pub struct Turn {
    pub from: i32,
    pub lean: &'static [(Scheme, i32)],
}

pub struct NightDef {
    /// Stable name, for saves, `--night` and written nights.
    pub id: &'static str,
    pub name: &'static str,
    /// Told as the lamplighter first goes below: a hint of what the night holds.
    pub omen: &'static str,
    /// In order of depth, the first from depth 1.
    pub turns: &'static [Turn],
}

use Scheme::{Errand, Horn, Quarrel, Sleepers};

#[rustfmt::skip]
pub const NIGHTS: &[NightDef] = &[
    NightDef {
        id: "restless",
        name: "The Restless Night",
        omen: "No two halls below are of one mind tonight.",
        turns: &[Turn { from: 1, lean: &[(Quarrel, 1), (Horn, 1), (Errand, 1), (Sleepers, 1)] }],
    },
    NightDef {
        id: "quarrels",
        name: "The Quarrelling Night",
        omen: "They are at each other's throats below tonight.",
        turns: &[Turn { from: 1, lean: &[(Quarrel, 6), (Horn, 1), (Errand, 2), (Sleepers, 1)] }],
    },
    NightDef {
        id: "hunt",
        name: "The Hunting Night",
        omen: "Something calls below tonight, and something else answers.",
        turns: &[Turn { from: 1, lean: &[(Quarrel, 1), (Horn, 6), (Errand, 2), (Sleepers, 1)] }],
    },
    NightDef {
        id: "still",
        name: "The Still Night",
        omen: "It is too quiet below tonight. Tread softly.",
        turns: &[Turn { from: 1, lean: &[(Quarrel, 1), (Horn, 1), (Errand, 1), (Sleepers, 6)] }],
    },
    NightDef {
        id: "telltale",
        name: "The Telltale Night",
        omen: "Word travels fast below tonight. Let nothing get away.",
        turns: &[Turn { from: 1, lean: &[(Quarrel, 1), (Horn, 2), (Errand, 6), (Sleepers, 2)] }],
    },
    NightDef {
        id: "false-calm",
        name: "The False Calm",
        omen: "The night begins quietly. It will not end so.",
        turns: &[
            Turn { from: 1, lean: &[(Sleepers, 5), (Errand, 1), (Quarrel, 1)] },
            Turn { from: 4, lean: &[(Horn, 5), (Errand, 3), (Quarrel, 1)] },
        ],
    },
    NightDef {
        id: "truce",
        name: "The Long Truce",
        omen: "They are fighting each other below. Pray they do not stop.",
        turns: &[
            Turn { from: 1, lean: &[(Quarrel, 6), (Sleepers, 1)] },
            Turn { from: 4, lean: &[(Errand, 4), (Horn, 4)] },
        ],
    },
];
