//! The journal page's contents: what the lamplighter would write down about the
//! run so far. It is plain data built from the game, so it can be tested; the
//! pause menu (`menu.rs`) lays it out.
//!
//! Each part of the run that has something to record adds a `Section` in
//! `sections`.

use crate::game::Game;
use crate::lore;
use crate::townsfolk::{Milestone, Slot};

pub struct Section {
    pub heading: &'static str,
    pub lines: Vec<String>,
}

/// The current objective: a short line, then a sentence on where to go.
pub fn objective(g: &Game) -> [&'static str; 2] {
    if g.has(Milestone::BellRung) {
        lore::OBJECTIVE_DEEPER
    } else if g.has(Milestone::BellClapperFound) {
        if g.depth == 0 { lore::OBJECTIVE_RING } else { lore::OBJECTIVE_RING_BELOW }
    } else if g.has(Milestone::WardenLaidToRest) {
        lore::OBJECTIVE_CLAPPER
    } else if g.deepest >= crate::content::quest::QUEST.boss.depth {
        lore::OBJECTIVE_WARDEN
    } else {
        lore::OBJECTIVE_DESCEND
    }
}

/// What the journal records, in order.
pub fn sections(g: &Game) -> Vec<Section> {
    let [goal, detail] = objective(g);
    let place = if g.depth == 0 {
        g.map.theme.name().to_string()
    } else {
        format!("Depth {}, the {}", g.depth, g.map.theme.name())
    };
    let gear = |slot, kit: &'static str| g.gear_name(slot).unwrap_or(kit);
    let drunk = g.potions_drunk;
    let mut all = vec![Section { heading: "Objective", lines: vec![goal.to_string(), detail.to_string()] }];
    if let (Some(duty), Some(charge)) = (g.duty_standing(), &g.map.charge) {
        let mut lines = vec![duty.line];
        if !duty.done {
            lines.push(charge.duty.def().how.to_string());
        }
        all.push(Section { heading: "This floor", lines });
    }
    all.push(Section {
        heading: "This run",
        lines: vec![
            format!("Now: {place}. Deepest reached: depth {}.", g.deepest),
            format!("Level {}, {} gold, {} slain.", g.level, g.gold, g.kills),
            format!(
                "Carrying {} {}; {drunk} drunk so far.",
                g.potions,
                if g.potions == 1 { "potion" } else { "potions" }
            ),
            format!(
                "Wielding: {}. Wearing: {}.",
                gear(Slot::Weapon, lore::KIT_WEAPON),
                gear(Slot::Armor, lore::KIT_ARMOR)
            ),
            match g.oil {
                Some(id) => format!("In the lamp: {}. {}", id.oil().name.to_lowercase(), id.oil().blurb),
                None => "In the lamp: plain oil.".to_string(),
            },
        ],
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    #[test]
    fn the_objective_follows_the_story() {
        let mut g = Game::new(3);
        assert_eq!(objective(&g), lore::OBJECTIVE_DESCEND);
        g.descend();
        assert_eq!(objective(&g), lore::OBJECTIVE_DESCEND, "still short of the Warden's depth");
        g.meet_boss();
        assert_eq!(objective(&g), lore::OBJECTIVE_WARDEN);
        // Laying the Warden to rest drops the clapper; the next step is to take it up.
        g.lay_boss_to_rest();
        assert_eq!(objective(&g), lore::OBJECTIVE_CLAPPER);
        g.milestones.push(Milestone::BellClapperFound);
        assert_eq!(objective(&g), lore::OBJECTIVE_RING_BELOW, "the clapper is carried up from the depths");
        g.climb_rope();
        assert_eq!(objective(&g), lore::OBJECTIVE_RING);
        g.milestones.push(Milestone::BellRung);
        assert_eq!(objective(&g), lore::OBJECTIVE_DEEPER);
    }

    #[test]
    fn the_journal_lists_the_run() {
        let g = Game::new(3);
        let s = sections(&g);
        assert_eq!(s[0].heading, "Objective");
        assert!(s.iter().all(|s| !s.lines.is_empty()));
        assert!(s[1].lines.iter().any(|l| l.contains("Hollowmere")));
    }
}
