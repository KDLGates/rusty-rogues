//! Captain Hask's bounties: one short task at a time for the next trip below,
//! paid in gold at his hands once it is done and the lamplighter is back.
//!
//! This holds the data and the words; `Game` decides what is on offer (from the
//! levels the player has been to) and notices when a task is done.

use crate::townsfolk::{Choice, Goto};
use serde::{Deserialize, Serialize};

/// What Hask asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Task {
    /// Kill the whole pack in closet number `closet` (an index into the level's
    /// `Map::closets`) on `depth`.
    ClearCloset { depth: i32, closet: u8 },
    /// Light every cold brazier on `depth`.
    LightBraziers { depth: i32 },
    /// Go down to `depth`, then come back to Hollowmere without drinking a potion.
    NoDrink { depth: i32 },
    /// Go down to `depth`, then come back to Hollowmere, and tell Hask what the
    /// lanterns' light shows of it. Posted once the north-road lanterns are lit.
    Scout { depth: i32 },
    /// Go down to `depth`, then come back to Hollowmere without taking a blow.
    /// Posted once the bell tower's stair is mended.
    Unscathed { depth: i32 },
}

impl Task {
    /// Gold paid for the task.
    pub fn reward(self) -> i32 {
        match self {
            Task::ClearCloset { depth, .. } => 20 + 12 * depth,
            Task::LightBraziers { depth } => 30 + 12 * depth,
            Task::NoDrink { depth } => 30 + 15 * depth,
            Task::Scout { depth } => 15 + 10 * depth,
            Task::Unscathed { depth } => 40 + 20 * depth,
        }
    }

    /// What Hask says when he posts it.
    fn pitch(self) -> String {
        match self {
            Task::ClearCloset { depth, .. } => format!(
                "There's a pack bedded down in a closet on depth {depth}, and they'll not shift on their own. \
                 Walled in, like as not: listen for them, and look for dust off the stones. Clear them out, every last one."
            ),
            Task::LightBraziers { depth } => format!(
                "The wardens kept braziers burning down there, and they've stood cold since the bells stopped. \
                 Light every one on depth {depth}. You're the lamplighter; it's the work you're for."
            ),
            Task::NoDrink { depth } => format!(
                "A test of nerve, then. Go down to depth {depth} and come back up without touching a potion. \
                 Pride is the only medicine I trust."
            ),
            Task::Scout { depth } => format!(
                "The road lanterns burn again and I can see further for it. Go down to depth {depth} and come back \
                 and tell me what's there."
            ),
            Task::Unscathed { depth } => format!(
                "The tower stair is sound, and a watchman should be too. Go down to depth {depth} and come back up \
                 without a mark on you."
            ),
        }
    }

    /// What Hask says while it is under way.
    fn reminder(self) -> String {
        match self {
            Task::ClearCloset { depth, .. } => {
                format!("The closet on depth {depth}. That pack's still breathing, last I heard. Go and put it right.")
            }
            Task::LightBraziers { depth } => {
                format!("The braziers on depth {depth}, every one. A cold one left behind is a job half done.")
            }
            Task::NoDrink { depth } => {
                format!("Depth {depth} and back, and not a drop of potion on the way. Don't make a liar of yourself.")
            }
            Task::Scout { depth } => format!("Depth {depth} and back, and tell me what you saw. Keep your eyes open."),
            Task::Unscathed { depth } => {
                format!("Depth {depth} and back with your hide whole. One blow and the job's off.")
            }
        }
    }

    /// The task in a few words, for the stats panel and the log.
    pub fn short(self) -> String {
        match self {
            Task::ClearCloset { depth, .. } => format!("Clear the closet on depth {depth}"),
            Task::LightBraziers { depth } => format!("Light every brazier on depth {depth}"),
            Task::NoDrink { depth } => format!("Depth {depth} and back, no potions"),
            Task::Scout { depth } => format!("Scout depth {depth} and back"),
            Task::Unscathed { depth } => format!("Depth {depth} and back, unhurt"),
        }
    }
}

impl Task {
    /// Whether the task is hard enough that Hask adds a curio to the gold.
    pub fn earns_curio(self) -> bool {
        match self {
            Task::ClearCloset { depth, .. } | Task::LightBraziers { depth } => depth >= 3,
            Task::NoDrink { depth } => depth >= 4,
            Task::Scout { .. } => false,
            Task::Unscathed { depth } => depth >= 3,
        }
    }

    /// Shorter still, for the stats panel.
    pub fn brief(self) -> String {
        match self {
            Task::ClearCloset { depth, .. } => format!("clear closet, depth {depth}"),
            Task::LightBraziers { depth } => format!("light braziers, depth {depth}"),
            Task::NoDrink { depth } => format!("no potions to depth {depth}"),
            Task::Scout { depth } => format!("scout depth {depth}"),
            Task::Unscathed { depth } => format!("unhurt to depth {depth}"),
        }
    }
}

/// How far along a bounty is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stage {
    /// Posted but not taken up. Lapses when the lamplighter next comes back to town.
    Offered,
    /// Under way.
    Taken,
    /// Done, and owed to the lamplighter at Hask's hands.
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Bounty {
    pub task: Task,
    pub reward: i32,
    pub stage: Stage,
    /// For the trips (`NoDrink`, `Scout`, `Unscathed`): whether the lamplighter has got down to the depth asked.
    #[serde(default)]
    pub reached: bool,
    /// For `Task::Unscathed`: `Game::hits_taken` when it was taken up; any more is a blow.
    #[serde(default)]
    pub hits: u32,
    /// Whether a curio is owed besides the gold, from the old watch's stores.
    #[serde(default)]
    pub curio: bool,
}

impl Bounty {
    pub fn offer(task: Task) -> Self {
        Self { task, reward: task.reward(), stage: Stage::Offered, reached: false, hits: 0, curio: task.earns_curio() }
    }
}

/// What Hask says and the replies on offer, for a bounty at its `stage`.
pub struct Talk {
    pub text: String,
    pub choices: &'static [Choice],
}

const TAKE: Choice = Choice { label: "I'll take it.", goto: Goto::Accept };
const NOT_NOW: Choice = Choice { label: "Not this time.", goto: Goto::End };
const PAID: Choice = Choice { label: "Thank you, Captain.", goto: Goto::Collect };
const UNDERSTOOD: Choice = Choice { label: "Understood.", goto: Goto::End };

const OFFER: &[Choice] = &[TAKE, NOT_NOW];
const COLLECT: &[Choice] = &[PAID];
const LEAVE: &[Choice] = &[UNDERSTOOD];

/// What Hask has to say about `bounty`, which is the one he has for the lamplighter.
pub fn talk(bounty: &Bounty) -> Talk {
    let gold = bounty.reward;
    match bounty.stage {
        Stage::Offered => {
            let curio =
                if bounty.curio { " And, for a job this hard, a trinket from the old watch's stores." } else { "" };
            let text = format!("{} {gold} gold, and I pay on the day.{curio}", bounty.task.pitch());
            Talk { text, choices: OFFER }
        }
        Stage::Taken => Talk { text: bounty.task.reminder(), choices: LEAVE },
        Stage::Done => {
            let curio = if bounty.curio { " And the trinket I promised, out of the old watch's chest." } else { "" };
            Talk {
                text: format!("Well, that's the work done, and done properly. {gold} gold, as I said.{curio}"),
                choices: COLLECT,
            }
        }
    }
}

/// Said when he has nothing to post.
pub fn nothing_to_post() -> Talk {
    Talk {
        text: "Nothing to post just now. Go below, or lay in a potion, and ask me again.".to_string(),
        choices: LEAVE,
    }
}

/// Said as the lamplighter takes the job.
pub fn accepted(bounty: &Bounty) -> Talk {
    Talk { text: format!("Good. {}", bounty.task.reminder()), choices: LEAVE }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_TASKS: [Task; 5] = [
        Task::ClearCloset { depth: 3, closet: 0 },
        Task::LightBraziers { depth: 2 },
        Task::NoDrink { depth: 2 },
        Task::Scout { depth: 2 },
        Task::Unscathed { depth: 2 },
    ];

    #[test]
    fn every_stage_has_something_to_say_and_a_way_out() {
        for task in ALL_TASKS {
            for stage in [Stage::Offered, Stage::Taken, Stage::Done] {
                let t = talk(&Bounty { stage, ..Bounty::offer(task) });
                assert!(!t.text.is_empty() && !t.choices.is_empty());
            }
            assert!(Bounty::offer(task).reward > 0);
        }
    }

    #[test]
    fn deeper_pays_more() {
        let kinds: [fn(i32) -> Task; 5] = [
            |depth| Task::ClearCloset { depth, closet: 0 },
            |depth| Task::LightBraziers { depth },
            |depth| Task::NoDrink { depth },
            |depth| Task::Scout { depth },
            |depth| Task::Unscathed { depth },
        ];
        for task in kinds {
            assert!(task(4).reward() > task(1).reward());
        }
    }
}
