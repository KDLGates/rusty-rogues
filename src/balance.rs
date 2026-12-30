//! Simulated runs that measure the difficulty curve. A simple bot plays the real
//! simulation (its decisions are in `bot.rs`) in one of a few styles, and the tests check that a player who clears
//! most of each level descends steadily while one who runs from stairs to stairs
//! falls behind. Run `cargo test balance -- --nocapture` to see the numbers.

use super::*;
use crate::bot::{Bot, Policy, REACTION, SKILLED, Style, TUNED};
use crate::checkpoint;

const SIM_DT: f32 = 1.0 / 30.0;
const SEEDS: u64 = 32;
/// Seeds for telling the styles apart: a style's mean over 32 runs swings by about half a level
/// either way on luck alone, as much as the gaps the test looks for.
const STYLE_SEEDS: u64 = 96;
/// Sim seconds a run may last before it is cut off.
const RUN_TIME: f32 = 3000.0;
/// Deepest level a run aims for.
const GOAL: i32 = 20;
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
    /// Blows taken and potions drunk so far this run.
    hits: u32,
    drunk: u32,
}

/// Plays one run in `style` and reports how deep it got.
fn play(seed: u64, style: Style, policy: Policy) -> Outcome {
    play_from(seed, style, policy, None)
}

/// Plays a run from the first level, or from `start`'s checkpoint.
fn play_from(seed: u64, style: Style, policy: Policy, start: Option<&checkpoint::Checkpoint>) -> Outcome {
    play_game(Game::new(seed), style, policy, start)
}

/// Plays a run already set up in town, as `play_from` does.
fn play_game(mut g: Game, style: Style, policy: Policy, start: Option<&checkpoint::Checkpoint>) -> Outcome {
    match start {
        Some(at) => g.start_at(at),
        None => g.descend(),
    }
    let first_depth = g.depth;
    let mut bot = Bot::new(style, policy, &g);
    let mut level_depth = g.depth;
    let (mut found, mut at_warden) = (0, None);
    let mut arrivals: Vec<Arrival> = Vec::new();
    while g.time < RUN_TIME && !g.dead && g.depth < GOAL {
        if g.depth != level_depth {
            level_depth = g.depth;
            if g.depth == QUEST.boss.depth && at_warden.is_none() {
                at_warden = Some(g.potions);
            }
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
                    hits: g.hits_taken,
                    drunk: g.potions_drunk,
                });
            }
        }
        let input = bot.decide(&mut g);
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

fn report(style: Style) -> (Vec<i32>, Vec<i32>) {
    report_over(style, SEEDS)
}

/// `report` over any number of seeds, shared out between a few threads.
fn report_over(style: Style, seeds: u64) -> (Vec<i32>, Vec<i32>) {
    let share = seeds.div_ceil(4).max(1);
    let runs: Vec<Outcome> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..seeds)
            .step_by(share as usize)
            .map(|from| {
                let mine = from..(from + share).min(seeds);
                scope.spawn(move || mine.map(|s| play(s, style, TUNED)).collect::<Vec<Outcome>>())
            })
            .collect();
        hands.into_iter().flat_map(|h| h.join().expect("a run panicked")).collect()
    });
    let depths: Vec<i32> = runs.iter().map(|o| o.depth).collect();
    let levels: Vec<i32> = runs.iter().map(|o| o.level).collect();
    let deaths = runs.iter().filter(|o| o.died).count();
    println!("{style:?}: depths {depths:?}, levels {levels:?}, {deaths}/{seeds} died");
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
    let ((all, _), (explore, _), (dive, _)) =
        (report_over(Style::ClearAll, STYLE_SEEDS), report_over(Style::Explore, STYLE_SEEDS), report(Style::Dive));
    let mean = |depths: &[i32]| depths.iter().sum::<i32>() as f32 / depths.len() as f32;
    let (a, e, d) = (mean(&all), mean(&explore), mean(&dive));
    println!("mean depth: clear all {a:.1}, explore {e:.1}, dive {d:.1}");
    assert!(e - d >= 2.5, "exploring (mean {e:.1}) should go well past diving (mean {d:.1})");
    assert!(a - e >= 0.5, "clearing everything (mean {a:.1}) should go a little past exploring (mean {e:.1})");
    assert!(median(&all) <= 14, "even clearing everything should be hard, but its median run reached {}", median(&all));
}

/// How far clearing and exploring runs get plain, and with each lamp oil from the first level on, which is far
/// more of it than a real run sees. `cargo test oil_report -- --ignored --nocapture`
#[test]
#[ignore]
fn oil_report() {
    const RUNS: u64 = 48;
    let oils = std::iter::once(None).chain(crate::oil::ALL.iter().map(|o| Some(o.id)));
    let cases: Vec<(Style, Option<OilId>)> =
        oils.flat_map(|oil| [Style::Explore, Style::Clear].map(|style| (style, oil))).collect();
    std::thread::scope(|s| {
        for (style, oil) in cases {
            s.spawn(move || {
                let run = |seed| {
                    let mut g = Game::new(seed);
                    g.oil = oil;
                    play_game(g, style, TUNED, None).depth
                };
                let depths: Vec<i32> = (0..RUNS).map(run).collect();
                let mean = depths.iter().sum::<i32>() as f32 / RUNS as f32;
                println!("{style:?} with {oil:?}: mean depth {mean:.1}, median {}", median(&depths));
            });
        }
    });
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

/// The checkpoint rows are measured from played runs, so they go stale when the curve moves. Every
/// checkpoint that enough clearing runs reach must sit within a level and a gear tier of their median.
#[test]
fn checkpoints_match_a_played_run() {
    let runs: Vec<Outcome> = (0..SEEDS).map(|s| play(s, Style::Clear, TUNED)).collect();
    let mut checked = 0;
    for at in checkpoint::ALL {
        let seen: Vec<&Arrival> = runs.iter().filter_map(|o| o.arrivals.iter().find(|a| a.depth == at.depth)).collect();
        if seen.len() < 6 {
            continue;
        }
        let med = |f: &dyn Fn(&Arrival) -> i32| {
            let mut v: Vec<i32> = seen.iter().map(|a| f(a)).collect();
            v.sort_unstable();
            v[v.len() / 2]
        };
        let (level, weapon, armor) = (med(&|a| a.level), med(&|a| a.weapon as i32), med(&|a| a.armor as i32));
        println!(
            "{} (d{}): kit lvl {} w{} a{}, played lvl {level} w{weapon} a{armor}",
            at.name, at.depth, at.level, at.weapon, at.armor
        );
        assert!((at.level - level).abs() <= 1, "{}: level {} but runs arrive at {level}", at.name, at.level);
        assert!(
            (at.weapon as i32 - weapon).abs() <= 1,
            "{}: weapon tier {} but runs wear {weapon}",
            at.name,
            at.weapon
        );
        assert!((at.armor as i32 - armor).abs() <= 1, "{}: armor tier {} but runs wear {armor}", at.name, at.armor);
        checked += 1;
    }
    assert!(checked >= 4, "only {checked} checkpoints were reached often enough to check");
}

/// One on one, a checkpoint's character against each ordinary creature at that depth: blows to kill, blows taken to
/// die, and the share of health a kill costs if nobody dodges. `cargo test matchups -- --ignored --nocapture`
#[test]
#[ignore]
fn matchups() {
    for at in checkpoint::ALL {
        let mut g = Game::new(1);
        g.start_at(at);
        let p = &g.actors[0];
        let (lo, hi) = (p.atk.0 + g.gear_bonus(Slot::Weapon), p.atk.1 + g.gear_bonus(Slot::Weapon));
        let (armor, hp) = (g.gear_bonus(Slot::Armor), p.max_hp);
        println!("{} d{}: {hp} HP, hits {lo}-{hi}, armor {armor}", at.name, at.depth);
        for kind in Kind::all().filter(|k| k.stats().spawn.is_some()) {
            let a = Actor::new(kind, IVec2::ZERO, at.depth);
            let shell = kind.shell();
            let mine = ((lo + hi) as f32 / 2.0 - shell as f32).max(1.0);
            let blows = (a.max_hp as f32 / mine).ceil();
            let s = kind.stats();
            let theirs = ((a.atk.0 + a.atk.1) as f32 / 2.0 - armor as f32).max(1.0);
            let swing = s.attack_delay + s.windup;
            // The monster swings every `swing` seconds; the player every ~0.45 s (see the player's cooldown).
            let ttk = blows * 0.45;
            let taken = (ttk / swing).floor() * theirs;
            println!(
                "    {:<12} {:>3} hp, hit {}-{}  | {blows:>2.0} blows ({ttk:.1}s), {theirs:.0}/hit every {swing:.2}s -> costs {taken:.0} HP ({:.0}% of health)",
                kind.named(),
                a.max_hp,
                a.atk.0,
                a.atk.1,
                100.0 * taken / hp as f32
            );
        }
    }
}

/// Monsters on a level by depth, and the biggest closet pack: how crowded the deep levels are.
/// `cargo test crowding -- --ignored --nocapture`
#[test]
#[ignore]
fn crowding() {
    for depth in [1, 3, 5, 6, 8, 10, 12, 14, 16] {
        let mut counts = Vec::new();
        let mut packs = Vec::new();
        for seed in 0..16 {
            let mut g = Game::new(seed);
            let mut at = checkpoint::Checkpoint {
                name: "x",
                blurb: "x",
                depth,
                level: 1,
                gold: 0,
                potions: 0,
                weapon: 0,
                armor: 0,
                curios: 0,
            };
            at.depth = depth;
            g.start_at(&at);
            counts.push(g.actors.len() - 1);
            let mut by_closet: BTreeMap<usize, usize> = BTreeMap::new();
            for a in &g.actors[1..] {
                if let Some(c) = a.closet {
                    *by_closet.entry(c).or_default() += 1;
                }
            }
            packs.push(by_closet.values().copied().max().unwrap_or(0));
        }
        counts.sort_unstable();
        packs.sort_unstable();
        println!(
            "d{depth:<2} monsters per level: min {} median {} max {}; biggest closet pack: median {} max {}",
            counts[0], counts[8], counts[15], packs[8], packs[15]
        );
    }
}

/// What buys the late game its survival? From one checkpoint, change one thing about the character and see how far
/// a clearing bot gets. `cargo test lever_report -- --ignored --nocapture`
#[test]
#[ignore]
fn lever_report() {
    let base = checkpoint::by_name("deep").unwrap();
    let with = |f: &dyn Fn(&mut checkpoint::Checkpoint)| {
        let mut c = checkpoint::Checkpoint { ..*base };
        f(&mut c);
        c
    };
    let variants: Vec<(&str, checkpoint::Checkpoint)> = vec![
        ("as is", with(&|_| {})),
        ("+3 levels", with(&|c| c.level += 3)),
        ("+6 levels", with(&|c| c.level += 6)),
        ("tier 5 gear", with(&|c| (c.weapon, c.armor) = (5, 5))),
        ("5 potions", with(&|c| c.potions = 5)),
        ("tier 5 + 5 potions + 3 levels", with(&|c| (c.weapon, c.armor, c.potions, c.level) = (5, 5, 5, c.level + 3))),
        ("no gear", with(&|c| (c.weapon, c.armor) = (0, 0))),
    ];
    println!("== from '{}' (d{}), clearing bot, {SEEDS} seeds", base.name, base.depth);
    for (label, at) in &variants {
        for (who, policy) in [("tuned", TUNED), ("skilled", SKILLED)] {
            let runs: Vec<Outcome> = (0..SEEDS).map(|s| play_from(s, Style::Clear, policy, Some(at))).collect();
            let mut gained: Vec<i32> = runs.iter().map(|o| o.depth - o.started_at).collect();
            gained.sort_unstable();
            let mut times: Vec<f32> = runs.iter().map(|o| o.time).collect();
            times.sort_by(f32::total_cmp);
            let mean = gained.iter().sum::<i32>() as f32 / gained.len() as f32;
            println!(
                "{label:<32} {who:<8} levels gained mean {mean:.1} median {}  survived {:.0}s (median)",
                gained[gained.len() / 2],
                times[times.len() / 2]
            );
        }
    }
}

/// Where a clearing run spends its health: for each depth, how many runs reach it, how many of those die on it,
/// and what the survivors pay to clear it (seconds, blows taken, potions drunk). Spikes are the hard levels.
/// `cargo test depth_curve -- --ignored --nocapture`
#[test]
#[ignore]
fn depth_curve() {
    for (who, policy) in [("tuned", TUNED), ("skilled", SKILLED)] {
        let runs: Vec<Outcome> = (0..SEEDS).map(|s| play(s, Style::Clear, policy)).collect();
        println!("== {who} bot, clearing style, {SEEDS} seeds");
        for depth in 2..=15 {
            let reached: Vec<&Outcome> = runs.iter().filter(|o| o.depth >= depth).collect();
            if reached.len() < 3 {
                break;
            }
            let died_here = runs.iter().filter(|o| o.died && o.depth == depth).count();
            // Cost of the level below this one, for those who went on down.
            let mut cost: Vec<(f32, u32, u32)> = runs
                .iter()
                .filter_map(|o| {
                    let here = o.arrivals.iter().find(|a| a.depth == depth)?;
                    let next = o.arrivals.iter().find(|a| a.depth == depth + 1)?;
                    Some((next.time - here.time, next.hits - here.hits, next.drunk - here.drunk))
                })
                .collect();
            let med = |f: &dyn Fn(&(f32, u32, u32)) -> f32, v: &mut Vec<(f32, u32, u32)>| {
                v.sort_by(|a, b| f(a).total_cmp(&f(b)));
                v.get(v.len() / 2).map_or(0.0, f)
            };
            println!(
                "d{depth:<2} reached {:>2}  died here {died_here:>2}  survivors' level cost: {:>3.0}s, {:>2.0} blows taken, {:.0} potions (n={})",
                reached.len(),
                med(&|c| c.0, &mut cost),
                med(&|c| c.1 as f32, &mut cost),
                med(&|c| c.2 as f32, &mut cost),
                cost.len()
            );
        }
    }
}

/// A player who reads the telegraphs (steps out of a wound-up blow, then punishes the whiff) should do better than
/// the bot that never dodges, but skill alone must not make the game easy: even they die in the deep caverns.
#[test]
fn reading_telegraphs_helps_but_does_not_make_it_easy() {
    let depths = |policy: Policy| -> Vec<i32> {
        let share = |from: u64| (from..STYLE_SEEDS).step_by(2).map(|s| play(s, Style::Clear, policy).depth).collect();
        std::thread::scope(|scope| {
            let odd = scope.spawn(move || -> Vec<i32> { share(1) });
            let even: Vec<i32> = share(0);
            [even, odd.join().expect("a run panicked")].concat()
        })
    };
    let mean = |d: &[i32]| d.iter().sum::<i32>() as f32 / d.len() as f32;
    let (plain, skilled) = std::thread::scope(|scope| {
        let plain = scope.spawn(|| depths(TUNED));
        let skilled = depths(SKILLED);
        (plain.join().expect("a run panicked"), skilled)
    });
    println!(
        "clear: plain mean {:.1} median {}, skilled mean {:.1} median {}",
        mean(&plain),
        median(&plain),
        mean(&skilled),
        median(&skilled)
    );
    assert!(
        mean(&skilled) >= mean(&plain) + 1.0,
        "dodging should be worth at least a level of depth ({:.1} vs {:.1})",
        mean(&skilled),
        mean(&plain)
    );
    assert!(median(&skilled) <= 16, "a skilled clearer's median run reached depth {}", median(&skilled));
}

/// One line per policy for judging a change to the deep game: natural clearing runs, then what the deep and late
/// checkpoints go on to, as they are and with everything bought (tier 5, five potions, three more levels).
/// `cargo test wall_report -- --ignored --nocapture`
#[test]
#[ignore]
fn wall_report() {
    let mean = |v: &[i32]| v.iter().sum::<i32>() as f32 / v.len() as f32;
    let loaded = |name: &str| {
        let mut c = checkpoint::Checkpoint { ..*checkpoint::by_name(name).unwrap() };
        (c.weapon, c.armor, c.potions, c.level) = (5, 5, 5, c.level + 3);
        c
    };
    for (who, policy) in [("plain", TUNED), ("skilled", SKILLED)] {
        let mut natural: Vec<i32> = (0..SEEDS).map(|s| play(s, Style::Clear, policy).depth).collect();
        let mut all: Vec<i32> = (0..SEEDS).map(|s| play(s, Style::ClearAll, policy).depth).collect();
        let gains = |at: &checkpoint::Checkpoint| -> f32 {
            mean(&(0..SEEDS).map(|s| play_from(s, Style::Clear, policy, Some(at)).depth - at.depth).collect::<Vec<_>>())
        };
        let deep = checkpoint::by_name("deep").unwrap();
        let late = checkpoint::by_name("late").unwrap();
        println!(
            "WALL {who:<7} clear mean {:.1} median {} | clear-all mean {:.1} median {} | levels gained: deep {:.1} (loaded {:.1}), late {:.1} (loaded {:.1})",
            mean(&natural),
            median(&natural),
            mean(&all),
            median(&all),
            gains(deep),
            gains(&loaded("deep")),
            gains(late),
            gains(&loaded("late")),
        );
        natural.clear();
        all.clear();
    }
}

/// The gap between a player who reads telegraphs and one who trades blows, on more seeds than the gates use (set
/// `GAP_SEEDS`, default 64): mean and median depth for clearing and for clearing everything.
/// `cargo test gap_report -- --ignored --nocapture`
#[test]
#[ignore]
fn gap_report() {
    let seeds: u64 = std::env::var("GAP_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(64);
    let mean = |v: &[i32]| v.iter().sum::<i32>() as f32 / v.len() as f32;
    for style in [Style::Clear, Style::ClearAll] {
        let run = |policy: Policy| -> Vec<i32> { (0..seeds).map(|s| play(s, style, policy).depth).collect() };
        let (plain, skilled) = (run(TUNED), run(SKILLED));
        println!(
            "GAP {style:?} ({seeds} seeds): plain mean {:.1} median {}, skilled mean {:.1} median {}, gap {:.1}",
            mean(&plain),
            median(&plain),
            mean(&skilled),
            median(&skilled),
            mean(&skilled) - mean(&plain)
        );
    }
}

/// How deep the bot gets on each night (`content::nights`): a night should change what a run is like, not decide
/// how far it goes. `NIGHT_SEEDS=96 cargo test night_report -- --ignored --nocapture`
#[test]
#[ignore]
fn night_report() {
    let seeds: u64 = std::env::var("NIGHT_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(48);
    std::thread::scope(|scope| {
        for night in crate::content::nights::NIGHTS {
            scope.spawn(move || {
                let mean = |style: Style, policy: Policy| {
                    let run = |s| {
                        let mut g = Game::new(s);
                        g.night = Night::named(night.id).unwrap();
                        play_game(g, style, policy, None).depth
                    };
                    (0..seeds).map(run).sum::<i32>() as f32 / seeds as f32
                };
                println!(
                    "NIGHT {:<11} ({seeds} seeds): explore {:.1}, clear {:.1}, skilled clear {:.1}",
                    night.id,
                    mean(Style::Explore, TUNED),
                    mean(Style::Clear, TUNED),
                    mean(Style::Clear, SKILLED)
                );
            });
        }
    });
}

/// How deep the bot gets when every floor that can takes one shape (`content::shapes`): shapes should ask for
/// different play, and none should be a gift or a sentence. `SHAPE_SEEDS=96 cargo test shape_depths -- --ignored --nocapture`
#[test]
#[ignore]
fn shape_depths() {
    let seeds: u64 = std::env::var("SHAPE_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(48);
    std::thread::scope(|scope| {
        for shape in Shape::all() {
            scope.spawn(move || {
                let mean = |style: Style| {
                    let run = |s| {
                        let mut g = Game::new(s);
                        g.shape = Some(shape);
                        play_game(g, style, TUNED, None).depth
                    };
                    (0..seeds).map(run).sum::<i32>() as f32 / seeds as f32
                };
                println!(
                    "SHAPE {:<10} ({seeds} seeds): dive {:.1}, explore {:.1}, clear {:.1}",
                    shape.id(),
                    mean(Style::Dive),
                    mean(Style::Explore),
                    mean(Style::Clear)
                );
            });
        }
    });
}

/// How deep the bot gets carrying each cursed curio from the first step, against nothing: a curse should be a
/// trade, not a gift or a sentence. `CURSE_SEEDS=64 cargo test curse_report -- --ignored --nocapture`
#[test]
#[ignore]
fn curse_report() {
    let seeds: u64 = std::env::var("CURSE_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(48);
    let cursed = curio::ALL.iter().filter(|c| c.curse.is_some()).map(|c| vec![c.id]);
    std::thread::scope(|scope| {
        for held in std::iter::once(Vec::new()).chain(cursed) {
            scope.spawn(move || {
                let mean = |policy: Policy| {
                    let run = |s| {
                        let mut g = Game::new(s);
                        g.curios = held.clone();
                        play_game(g, Style::Clear, policy, None).depth
                    };
                    (0..seeds).map(run).sum::<i32>() as f32 / seeds as f32
                };
                println!("CURSE {held:?} ({seeds} seeds): plain {:.1}, skilled {:.1}", mean(TUNED), mean(SKILLED));
            });
        }
    });
}

/// `--play` without a window, for machines that can't open one: plays `SCRIPT` (see `parse_script` in main.rs) from
/// the `KIT` checkpoint (and `WARDEN=1` to stand in the Warden's hall) on `SEED`, printing `Game::status` every
/// `EVERY` frames from frame `FROM`. `SCRIPT="a:40 .:60" KIT=warden WARDEN=1 cargo test trace_script -- --ignored --nocapture`
#[test]
#[ignore]
fn trace_script() {
    let var = |k: &str| std::env::var(k).ok();
    let num = |k: &str, d: usize| var(k).and_then(|s| s.parse().ok()).unwrap_or(d);
    let mut g = Game::new(num("SEED", 7) as u64);
    if let Some(at) = var("KIT").and_then(|k| checkpoint::by_name(&k)) {
        g.start_at(at);
    }
    if var("WARDEN").is_some() {
        g.meet_boss();
    }
    let (every, from) = (num("EVERY", 10), num("FROM", 0));
    for (n, input) in crate::scene::parse_script(&var("SCRIPT").unwrap_or_default()).iter().enumerate() {
        g.update(1.0 / 60.0, input);
        if (n + 1) % every == 0 && n + 1 >= from {
            println!("TRACE {:4}: {}", n + 1, g.status());
        }
    }
}

/// The step toward standing with a pillar between the lamplighter and foe `w`, while its mail is whole.
fn lure(g: &Game, w: usize, marked: &impl Fn(IVec2) -> bool) -> Option<IVec2> {
    g.mail(w)?;
    let p = g.actors[0].pos;
    if g.lures(w, p) {
        return Some(IVec2::ZERO);
    }
    let from = g.map.distances(p);
    let spot = (0..g.map.tiles.len())
        .map(|i| g.map.pos(i))
        .filter(|&q| g.map.tile(q).walkable() && from[g.map.idx(q)] != i32::MAX && g.occupant(q).is_none())
        .filter(|&q| g.lures(w, q))
        .min_by_key(|&q| from[g.map.idx(q)])?;
    let to = g.map.distances(spot);
    DIRS8
        .into_iter()
        .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !marked(p + d))
        .min_by_key(|&d| to[g.map.idx(p + d)])
}

/// How a level 4 lamplighter fares against the Warden alone (its hall emptied of guards), standing and trading blows
/// against stepping out of each blow once it is seen winding up and striking into the opening it leaves. Returns, per
/// seed, (won, damage taken, seconds).
fn warden_fight(seed: u64, dodge: bool, bait: bool) -> (bool, i32, f32) {
    let mut g = Game::new(seed);
    g.start_at(checkpoint::by_name("warden").unwrap());
    g.meet_boss();
    g.actors.retain(|a| a.kind == Kind::Player || a.kind == QUEST.boss.monster);
    for a in g.actors.iter_mut().skip(1) {
        a.alert = true;
    }
    let mut taken = 0;
    let (blow, chain_w, cleave_w) = (Kind::Warden.stats().windup, warden_chain().windup, warden_cleave().windup);
    let mut t = 0.0;
    while t < 90.0 && !g.dead && g.boss_alive() {
        let p = g.actors[0].pos;
        let w = g.actors.iter().position(|a| a.kind == QUEST.boss.monster).unwrap();
        let foe = &g.actors[w];
        let to = foe.pos - p;
        let mut input = Input::default();
        let hp = g.actors[0].hp as f32 / g.actors[0].max_hp as f32;
        // Marked tiles: where a blow, a chain or a cleave will land, once it has been winding up for a reaction time.
        let marked = |at: IVec2| {
            (foe.windup > 0.0 && foe.windup < blow - REACTION && foe.pos + foe.windup_dir == at)
                || (foe.chain > 0.0 && foe.chain < chain_w - REACTION && foe.chain_path.contains(&at))
                || (foe.cleave > 0.0 && foe.cleave < cleave_w - REACTION && foe.cleave_arc.contains(&at))
                || foe.rage.as_ref().is_some_and(|r| r.timer < RAGE_WARNING - REACTION && r.marks.contains(&at))
        };
        if hp < 0.35 && g.potions > 0 && g.drinking <= 0.0 && g.queasy <= 0.0 && (!dodge || foe.exposed > 1.0) {
            input.quaff = true;
        } else if let Some(d) = bait.then(|| lure(&g, w, &marked)).flatten().filter(|_| !marked(p)) {
            input.dir = d;
        } else if dodge && marked(p) {
            input.dir = DIRS8
                .into_iter()
                .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !marked(p + d))
                .min_by_key(|&d| (foe.pos - (p + d)).abs().max_element())
                .unwrap_or(IVec2::ZERO);
        } else {
            // Strike when beside it, otherwise close in.
            input.dir = to.signum();
        }
        let before = g.actors[0].hp;
        g.update(SIM_DT, &input);
        taken += (before - g.actors[0].hp).max(0);
        t += SIM_DT;
    }
    (!g.boss_alive(), taken, t)
}

/// The Warden fight both ways. `cargo test warden_both_ways -- --ignored --nocapture`
#[test]
#[ignore]
fn warden_both_ways() {
    for (label, dodge, bait) in [("trading", false, false), ("dodging", true, false), ("pillars", true, true)] {
        let runs: Vec<(bool, i32, f32)> = (0..32).map(|s| warden_fight(s, dodge, bait)).collect();
        let won = runs.iter().filter(|r| r.0).count();
        let lost: f32 = runs.iter().map(|r| r.1 as f32).sum::<f32>() / 32.0;
        let secs: f32 = runs.iter().map(|r| r.2).sum::<f32>() / 32.0;
        println!("WARDEN {label}: won {won}/32, mean damage taken {lost:.0} (of 66 health), mean {secs:.0}s");
    }
}

/// Standing and trading blows with the Warden must cost real health, and stepping out of its blows and striking into
/// the opening must cost far less: the opening is worth using.
#[test]
fn dodging_the_warden_beats_trading_blows_with_it() {
    let mean = |dodge: bool| (0..16).map(|s| warden_fight(s, dodge, false).1 as f32).sum::<f32>() / 16.0;
    let (trading, dodging) = (mean(false), mean(true));
    println!("damage taken from the Warden alone: trading {trading:.0}, dodging {dodging:.0}");
    assert!(trading >= 35.0, "trading blows should cost more than half a level 4 lamplighter's health ({trading:.0})");
    assert!(dodging * 3.0 <= trading, "dodging should cost a third of trading or less ({dodging:.0} vs {trading:.0})");
}
