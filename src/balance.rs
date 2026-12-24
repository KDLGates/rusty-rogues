//! Simulated runs that measure the difficulty curve. A simple bot plays the real
//! simulation in one of two styles, and the tests check that a player who clears
//! most of each level descends steadily while one who runs from stairs to stairs
//! falls behind. Run `cargo test balance -- --nocapture` to see the numbers.

use super::*;
use crate::checkpoint;

const SIM_DT: f32 = 1.0 / 30.0;
const SEEDS: u64 = 32;
/// Sim seconds a run may last before it is cut off.
const RUN_TIME: f32 = 3000.0;
/// Deepest level a run aims for.
const GOAL: i32 = 20;
/// Seconds a player takes to react to a telegraph.
const REACTION: f32 = 0.2;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    /// Hunts down every monster on each level, then takes the stairs.
    ClearAll,
    /// Hunts down most of the monsters on each level, then takes the stairs.
    Clear,
    /// Looks into every corner, closet and side room for loot on the way to
    /// the stairs, fighting whatever it meets there but hunting nothing down.
    Explore,
    /// Heads straight for the stairs, fighting only what gets in the way.
    Dive,
}

/// How the bot plays. `TUNED`'s reflexes came from `tune_bot`, a random search
/// that keeps whichever knobs play clearing runs deepest on a separate set of
/// seeds. `clear_share` is fixed at "most but not all" of each level.
#[derive(Clone, Copy, Debug)]
struct Policy {
    /// Drink a potion below this fraction of health.
    quaff_below: f32,
    /// Fraction of a level's starting monsters a clearer kills before moving on.
    clear_share: f32,
    /// Detour for gold and potions up to this many steps away.
    loot_range: i32,
    /// Below this fraction of health with no potions left, stop hunting and make
    /// for the stairs (and the shop).
    disengage_below: f32,
    /// When two or more monsters are in reach, step to where fewer can reach.
    back_off: bool,
    /// Raise the lamp flare when crowded, or when hurt enough to want a potion with a foe at hand.
    flare: bool,
    /// Play the openings: step out of a blow once it is seen winding up (after `REACTION`), then hit
    /// the monster that whiffed first. What a player who reads the telegraphs does.
    dodge: bool,
}

const TUNED: Policy =
    Policy { quaff_below: 0.57, clear_share: 0.75, loot_range: 7, disengage_below: 0.48, back_off: false, flare: true, dodge: false };

/// `TUNED`'s reflexes, with the telegraphs read: the play a good player is capable of, and the bound on how
/// far skill alone takes a run.
const SKILLED: Policy = Policy { dodge: true, ..TUNED };

impl Policy {
    fn for_style(self, style: Style) -> Self {
        match style {
            Style::Clear => self,
            Style::ClearAll => Self { clear_share: 1.0, ..self },
            Style::Explore => Self { clear_share: 0.0, loot_range: 1000, ..self },
            // A diver uses the same reflexes but never hunts, and only grabs loot on its way.
            Style::Dive => Self { clear_share: 0.0, loot_range: self.loot_range.min(3), ..self },
        }
    }
}

struct Outcome {
    /// Deepest level reached.
    depth: i32,
    died: bool,
    level: i32,
    /// Potions picked up off the floor or from kills (not bought).
    found: i32,
    /// Potions in hand on first arriving at the Warden's level, if reached.
    at_warden: Option<i32>,
    /// What the bot carried on first arriving at each depth, in order.
    arrivals: Vec<Arrival>,
    /// The depth the run began on.
    started_at: i32,
    /// What dealt the last blow, if the run ended in a death.
    killer: Option<String>,
    /// Sim seconds the run lasted.
    time: f32,
}

/// A character as it first arrives on a depth: what a checkpoint (`checkpoint.rs`) is measured from.
struct Arrival {
    depth: i32,
    level: i32,
    max_hp: i32,
    gold: i32,
    potions: i32,
    weapon: u8,
    armor: u8,
    curios: usize,
    time: f32,
}

/// Monsters within reach of `at`.
fn in_reach(g: &Game, at: IVec2) -> usize {
    g.actors[1..].iter().filter(|a| (a.pos - at).abs().max_element() <= 1).count()
}

/// Plays one run in `style` and reports how deep it got.
fn play(seed: u64, style: Style, policy: Policy) -> Outcome {
    play_from(seed, style, policy, None)
}

/// Plays a run from the first level, or from `start`'s checkpoint.
fn play_from(seed: u64, style: Style, policy: Policy, start: Option<&checkpoint::Checkpoint>) -> Outcome {
    let policy = policy.for_style(style);
    let mut g = Game::new(seed);
    match start {
        Some(at) => g.start_at(at),
        None => g.descend(),
    }
    let first_depth = g.depth;
    let mut target_field: Option<(IVec2, Vec<i32>)> = None;
    let mut level_monsters = g.actors.len() - 1;
    let mut level_depth = g.depth;
    let mut repath = 0;
    let (mut found, mut at_warden) = (0, None);
    let mut arrivals: Vec<Arrival> = Vec::new();
    while g.time < RUN_TIME && !g.dead && g.depth < GOAL {
        if g.depth != level_depth {
            level_depth = g.depth;
            if g.depth == QUEST.boss.depth && at_warden.is_none() {
                at_warden = Some(g.potions);
            }
            level_monsters = g.actors.len() - 1;
            target_field = None;
            if arrivals.last().is_none_or(|a| a.depth < g.depth) {
                arrivals.push(Arrival {
                    depth: g.depth,
                    level: g.level,
                    max_hp: g.actors[0].max_hp,
                    gold: g.gold,
                    potions: g.potions,
                    weapon: g.weapon,
                    armor: g.armor,
                    curios: g.curios.len(),
                    time: g.time,
                });
            }
        }
        let p = g.actors[0].pos;
        let mut input = Input::default();
        let health = g.actors[0].hp as f32 / g.actors[0].max_hp as f32;
        let (pressed, hurt) = (in_reach(&g, p), health < policy.quaff_below);
        input.flare =
            policy.flare && (pressed >= 2 || (hurt && pressed >= 1)) && g.flare_ready <= 0.0 && g.drinking <= 0.0;
        input.quaff = health < policy.quaff_below && g.potions > 0 && g.drinking <= 0.0 && g.queasy <= 0.0;

        let remaining = g.actors.len() - 1;
        let cleared = level_monsters - remaining.min(level_monsters);
        let spent = g.potions == 0 && health < policy.disengage_below;
        let hunting = !spent && (cleared as f32) < policy.clear_share * level_monsters as f32 && remaining > 0;
        // `flow` is the distance to the player along open ground.
        let steps = |at: IVec2| g.flow[g.map.idx(at)];

        // Next to something: the one left open by a whiffed blow first.
        let adjacent = (1..g.actors.len())
            .filter(|&i| (g.actors[i].pos - p).abs().max_element() <= 1)
            .max_by_key(|&i| g.actors[i].exposed > 0.0);
        let crowded = policy.back_off && in_reach(&g, p) >= 2;
        let escape = crowded
            .then(|| {
                DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none())
                    .min_by_key(|&d| in_reach(&g, p + d))
                    .filter(|&d| in_reach(&g, p + d) < in_reach(&g, p))
            })
            .flatten();
        // A chain's path, a cleave's arc and an eel's lake redden before they land: once a player
        // would have reacted, step out of them.
        let marked = |at: IVec2| {
            g.actors[1..].iter().any(|a| {
                (a.chain > 0.0 && a.chain < warden_chain().windup - REACTION && a.chain_path.contains(&at))
                    || (a.cleave > 0.0 && a.cleave < warden_cleave().windup - REACTION && a.cleave_arc.contains(&at))
                    || (a.shock > 0.0 && a.shock < eel_shock().windup - REACTION && a.shock_area.contains(&at))
            })
        };
        let sidestep = marked(p)
            .then(|| DIRS8.into_iter().find(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !marked(p + d)))
            .flatten();
        // A blow seen winding up at this tile, once there is time to react: step out of its way, to
        // somewhere no other blow is aimed, preferring the spot fewest foes can reach.
        let aimed = |at: IVec2| g.actors[1..].iter().any(|a| a.windup > 0.0 && a.pos + a.windup_dir == at);
        let seen = g.actors[1..]
            .iter()
            .any(|a| a.windup > 0.0 && a.pos + a.windup_dir == p && a.windup < a.kind.stats().windup - REACTION);
        let dodge = (policy.dodge && seen)
            .then(|| {
                DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !aimed(p + d) && !marked(p + d))
                    .min_by_key(|&d| in_reach(&g, p + d))
            })
            .flatten();
        if let Some(d) = sidestep {
            input.dir = d;
        } else if let Some(d) = dodge {
            input.dir = d;
        } else if let Some(d) = escape {
            input.dir = d;
        } else if style != Style::Dive
            && let Some(i) = adjacent
        {
            // Fight anything in reach first (a diver only if it blocks the way, below).
            input.dir = g.actors[i].pos - p;
        } else {
            let loot = g
                .items
                .iter()
                // A full pack leaves potions where they lie.
                .filter(|it| it.kind != ItemKind::Potion || g.potions < g.potion_cap())
                // Torn pages are for the records, not the run: the bot has no use for them.
                .filter(|it| it.kind != ItemKind::Page)
                .map(|it| it.pos)
                .filter(|&at| steps(at) <= policy.loot_range)
                .min_by_key(|&at| steps(at));
            // An explorer also looks into each closet it hasn't seen inside.
            let closet = (style == Style::Explore)
                .then(|| {
                    g.map
                        .closets
                        .iter()
                        .map(|&(min, size)| min + size / 2)
                        .filter(|&at| !g.map.explored[g.map.idx(at)] && steps(at) != i32::MAX)
                        .min_by_key(|&at| steps(at))
                })
                .flatten();
            let target = if let Some(at) = loot.or(closet) {
                at
            } else if hunting {
                g.actors[1..].iter().map(|a| a.pos).min_by_key(|&m| steps(m)).unwrap()
            } else {
                g.map.exit
            };
            if p == g.map.exit && target == g.map.exit {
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
                // Through shut doors too: walking into one opens it.
                input.dir = DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_path(p, d))
                    .min_by_key(|&d| field[g.map.idx(p + d)])
                    .unwrap_or(IVec2::ZERO);
            }
        }
        let (potions, drinking) = (g.potions, g.drinking > 0.0);
        g.update(SIM_DT, &input);
        let drank = !drinking && g.drinking > 0.0;
        found += (g.potions - potions + drank as i32).max(0);
    }
    Outcome {
        depth: g.deepest,
        died: g.dead,
        level: g.level,
        found,
        at_warden,
        arrivals,
        started_at: first_depth,
        killer: g.slain_by.filter(|_| g.dead).map(Kind::named),
        time: g.time,
    }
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

fn report(style: Style) -> (Vec<i32>, Vec<i32>) {
    let runs: Vec<Outcome> = (0..SEEDS).map(|s| play(s, style, TUNED)).collect();
    let depths: Vec<i32> = runs.iter().map(|o| o.depth).collect();
    let levels: Vec<i32> = runs.iter().map(|o| o.level).collect();
    let deaths = runs.iter().filter(|o| o.died).count();
    println!("{style:?}: depths {depths:?}, levels {levels:?}, {deaths}/{SEEDS} died");
    let found = runs.iter().map(|o| o.found).sum::<i32>() as f32 / runs.iter().map(|o| o.depth).sum::<i32>() as f32;
    let held: Vec<i32> = runs.iter().filter_map(|o| o.at_warden).collect();
    let held = held.iter().sum::<i32>() as f32 / held.len().max(1) as f32;
    println!("{style:?}: {found:.2} potions found per level, {held:.1} in hand on reaching the Warden");
    (depths, levels)
}

fn median(depths: &[i32]) -> i32 {
    let mut v = depths.to_vec();
    v.sort_unstable();
    v[v.len() / 2]
}

/// The curve as tuned: clearing bots (which drink when hurt) die around depth 11 at about level 10, though
/// nearly half fall to the Warden on depth 5, where all divers die. The bounds leave a few levels of slack for
/// changes to combat feel.
#[test]
fn clearing_levels_pays_and_diving_falls_behind() {
    let ((clear, clear_levels), (dive, _)) = (report(Style::Clear), report(Style::Dive));
    let (c, d) = (median(&clear), median(&dive));
    let share = |depths: &[i32], min: i32| depths.iter().filter(|&&x| x >= min).count() as f32 / depths.len() as f32;
    let mean = |depths: &[i32]| depths.iter().sum::<i32>() as f32 / depths.len() as f32;
    println!("median depth: clear {c}, dive {d}; mean clear {:.1}, dive {:.1}", mean(&clear), mean(&dive));
    assert!((9..=13).contains(&c), "clearers should die in the deep caverns, not at depth {c}");
    let l = median(&clear_levels);
    assert!(l <= 11, "levelling should stay slow: clearers reached a median of level {l}");
    assert!(c - d >= 3, "diving (median {d}) should fall well behind clearing (median {c})");
    assert!(share(&clear, 8) >= 0.5, "at least half of clearers should get past the Warden to depth 8");
    assert!(share(&dive, 10) <= 0.25, "few divers should reach depth 10");
}

/// How a level is played sets how hard the run is: diving from the way in to
/// the way down across the map is hard, looking into the side rooms and closets
/// on the way is middling, and clearing every level is a little easier. None of
/// them is easy: every style dies in the caverns at the latest.
#[test]
fn diving_is_hard_exploring_middling_and_clearing_a_little_easier() {
    let ((all, _), (explore, _), (dive, _)) = (report(Style::ClearAll), report(Style::Explore), report(Style::Dive));
    let mean = |depths: &[i32]| depths.iter().sum::<i32>() as f32 / depths.len() as f32;
    let (a, e, d) = (mean(&all), mean(&explore), mean(&dive));
    println!("mean depth: clear all {a:.1}, explore {e:.1}, dive {d:.1}");
    assert!(e - d >= 2.5, "exploring (mean {e:.1}) should go well past diving (mean {d:.1})");
    assert!(a - e >= 0.5, "clearing everything (mean {a:.1}) should go a little past exploring (mean {e:.1})");
    assert!(median(&all) <= 14, "even clearing everything should be hard, but its median run reached {}", median(&all));
}

/// Random search over the bot's knobs, scored by mean clearing depth on seeds
/// the balance test doesn't use. Slow, so run it by hand when the game changes:
/// `cargo test tune_bot -- --ignored --nocapture`, then copy the winner into `TUNED`.
#[test]
#[ignore]
fn tune_bot() {
    let score = |policy: Policy| (1000..1016).map(|s| play(s, Style::Clear, policy).depth).sum::<i32>() as f32 / 16.0;
    let mut rng = Rng::new(42);
    let mut best = (score(TUNED), TUNED);
    println!("start {:.2} {:?}", best.0, best.1);
    for _ in 0..48 {
        let candidate = Policy {
            quaff_below: 0.2 + rng.f32() * 0.5,
            // The clearing style is the point of the test, so this stays fixed.
            clear_share: TUNED.clear_share,
            loot_range: rng.range(0, 25),
            disengage_below: rng.f32() * 0.6,
            back_off: rng.chance(0.5),
            flare: true,
            dodge: false,
        };
        let s = score(candidate);
        if s > best.0 {
            best = (s, candidate);
            println!("better {s:.2} {candidate:?}");
        }
    }
    println!("best {:.2} {:?}", best.0, best.1);
}

/// Prints the median character on arriving at each depth, for each style: the numbers a checkpoint is set from.
/// `cargo test arrival_profile -- --ignored --nocapture`
#[test]
#[ignore]
fn arrival_profile() {
    for style in [Style::Explore, Style::Clear, Style::ClearAll] {
        let runs: Vec<Outcome> = (0..SEEDS).map(|s| play(s, style, TUNED)).collect();
        println!("{style:?}: median character on first arriving at each depth (n = runs that got there)");
        for depth in 2..=18 {
            let at: Vec<&Arrival> = runs.iter().filter_map(|o| o.arrivals.iter().find(|a| a.depth == depth)).collect();
            if at.len() < 4 {
                break;
            }
            let med = |f: &dyn Fn(&Arrival) -> i64| {
                let mut v: Vec<i64> = at.iter().map(|a| f(a)).collect();
                v.sort_unstable();
                v[v.len() / 2]
            };
            println!(
                "  d{depth:<2} n={:<2} lvl {:<2} hp {:<3} gold {:<4} pots {} wpn {} arm {} curios {} t {}s",
                at.len(),
                med(&|a| a.level as i64),
                med(&|a| a.max_hp as i64),
                med(&|a| a.gold as i64),
                med(&|a| a.potions as i64),
                med(&|a| a.weapon as i64),
                med(&|a| a.armor as i64),
                med(&|a| a.curios as i64),
                med(&|a| a.time as i64),
            );
        }
    }
}

/// How far the bot goes from each checkpoint, with and without reading the telegraphs, and what ends it.
/// `cargo test checkpoint_report -- --ignored --nocapture`
#[test]
#[ignore]
fn checkpoint_report() {
    for (label, policy) in [("tuned", TUNED), ("skilled", SKILLED)] {
        println!("== {label} bot, clearing style, from each checkpoint ({SEEDS} seeds)");
        for at in checkpoint::ALL {
            let runs: Vec<Outcome> = (0..SEEDS).map(|s| play_from(s, Style::Clear, policy, Some(at))).collect();
            let mut gained: Vec<i32> = runs.iter().map(|o| o.depth - o.started_at).collect();
            gained.sort_unstable();
            let died = runs.iter().filter(|o| o.died).count();
            let mut killers: Vec<(String, usize)> = Vec::new();
            for k in runs.iter().filter_map(|o| o.killer.clone()) {
                match killers.iter_mut().find(|(n, _)| *n == k) {
                    Some((_, n)) => *n += 1,
                    None => killers.push((k, 1)),
                }
            }
            killers.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            let mut times: Vec<f32> = runs.iter().map(|o| o.time).collect();
            times.sort_by(f32::total_cmp);
            println!(
                "{:<8} d{:<2} levels gained: p25 {:>2} median {:>2} p75 {:>2}  died {:>2}/{SEEDS}  median {:.0}s  killers {:?}",
                at.name,
                at.depth,
                gained[SEEDS as usize / 4],
                gained[SEEDS as usize / 2],
                gained[SEEDS as usize * 3 / 4],
                died,
                times[SEEDS as usize / 2],
                killers.iter().take(4).collect::<Vec<_>>()
            );
        }
    }
}
