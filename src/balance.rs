//! Simulated runs that measure the difficulty curve. A simple bot plays the real
//! simulation in one of two styles, and the tests check that a player who clears
//! most of each level descends steadily while one who runs from stairs to stairs
//! falls behind. Run `cargo test balance -- --nocapture` to see the numbers.

use super::*;

const SIM_DT: f32 = 1.0 / 30.0;
const SEEDS: u64 = 24;
/// Sim seconds a run may last before it is cut off.
const RUN_TIME: f32 = 3000.0;
/// Deepest level a run aims for.
const GOAL: i32 = 20;
/// Fraction of a level's starting monsters a clearer kills before moving on.
const CLEAR_SHARE: f32 = 0.75;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    /// Hunts down most of the monsters on each level, then takes the stairs.
    Clear,
    /// Heads straight for the stairs, fighting only what gets in the way.
    Dive,
}

struct Outcome {
    /// Deepest level reached.
    depth: i32,
    died: bool,
    level: i32,
}

/// Plays one run in `style` and reports how deep it got.
fn play(seed: u64, style: Style) -> Outcome {
    let mut g = Game::new(seed);
    g.descend();
    let mut target_field: Option<(IVec2, Vec<i32>)> = None;
    let mut level_monsters = g.actors.len() - 1;
    let mut level_depth = g.depth;
    let mut repath = 0;
    while g.time < RUN_TIME && !g.dead && g.depth < GOAL {
        if g.depth != level_depth {
            level_depth = g.depth;
            level_monsters = g.actors.len() - 1;
            target_field = None;
        }
        let p = g.actors[0].pos;
        let mut input = Input::default();
        let (hp, max) = (g.actors[0].hp, g.actors[0].max_hp);
        input.quaff = hp * 5 < max * 2 && g.potions > 0 && g.actors[0].cooldown <= 0.0;

        let remaining = g.actors.len() - 1;
        let cleared = level_monsters - remaining.min(level_monsters);
        let hunting = style == Style::Clear && (cleared as f32) < CLEAR_SHARE * level_monsters as f32 && remaining > 0;

        // Fight anything adjacent first (a diver only if it blocks the way, below).
        let adjacent = (1..g.actors.len()).find(|&i| (g.actors[i].pos - p).abs().max_element() <= 1);
        if style == Style::Clear
            && let Some(i) = adjacent
        {
            input.dir = g.actors[i].pos - p;
        } else {
            let target = if hunting {
                g.actors[1..].iter().map(|a| a.pos).min_by_key(|&m| (m - p).abs().max_element()).unwrap()
            } else {
                g.map.exit
            };
            if p == target && !hunting {
                shop(&mut g);
                input.descend = true;
            } else {
                repath -= 1;
                let stale = target_field.as_ref().is_none_or(|(t, _)| *t != target && (repath <= 0 || !hunting));
                if stale {
                    target_field = Some((target, g.map.distances(target)));
                    repath = 15;
                }
                let field = &target_field.as_ref().unwrap().1;
                input.dir = DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_step(p, d))
                    .min_by_key(|&d| field[g.map.idx(p + d)])
                    .unwrap_or(IVec2::ZERO);
            }
        }
        g.update(SIM_DT, &input);
    }
    Outcome { depth: g.deepest, died: g.dead, level: g.level }
}

/// Buys the next gear tier when affordable, then tops up potions. Shopping is
/// done in place at each stairs, standing in for a trip up the rope.
fn shop(g: &mut Game) {
    loop {
        let next = [Slot::Weapon, Slot::Armor]
            .into_iter()
            .filter_map(|slot| {
                let tier = if slot == Slot::Weapon { g.weapon } else { g.armor };
                townsfolk::GEAR.iter().position(|gear| gear.slot == slot && gear.tier == tier + 1)
            })
            .min_by_key(|&i| townsfolk::GEAR[i].price);
        match next {
            Some(i) if g.stock(Ware::Gear(i)) == Stock::Available => {
                let _ = g.buy(Ware::Gear(i));
            }
            _ => break,
        }
    }
    while g.potions < 3 && g.stock(Ware::Potion) == Stock::Available {
        let _ = g.buy(Ware::Potion);
    }
}

fn report(style: Style) -> Vec<i32> {
    let runs: Vec<Outcome> = (0..SEEDS).map(|s| play(s, style)).collect();
    let depths: Vec<i32> = runs.iter().map(|o| o.depth).collect();
    let levels: Vec<i32> = runs.iter().map(|o| o.level).collect();
    let deaths = runs.iter().filter(|o| o.died).count();
    println!("{style:?}: depths {depths:?}, levels {levels:?}, {deaths}/{SEEDS} died");
    depths
}

fn median(depths: &[i32]) -> i32 {
    let mut v = depths.to_vec();
    v.sort_unstable();
    v[v.len() / 2]
}

/// The curve as tuned: clearing bots die around depth 12 and divers around
/// depth 7. The bounds leave a few levels of slack for changes to combat feel.
#[test]
fn clearing_levels_pays_and_diving_falls_behind() {
    let (clear, dive) = (report(Style::Clear), report(Style::Dive));
    let (c, d) = (median(&clear), median(&dive));
    let share = |depths: &[i32], min: i32| depths.iter().filter(|&&x| x >= min).count() as f32 / depths.len() as f32;
    println!("median depth: clear {c}, dive {d}");
    assert!((9..=15).contains(&c), "clearers should die in the deep caverns, not at depth {c}");
    assert!(c - d >= 3, "diving (median {d}) should fall well behind clearing (median {c})");
    assert!(share(&clear, 8) >= 0.66, "most clearers should reach depth 8");
    assert!(share(&dive, 10) <= 0.25, "few divers should reach depth 10");
}
