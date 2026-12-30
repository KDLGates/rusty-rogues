//! A bot that plays the game by deciding its own inputs, as a player would: it fights what is in reach, drinks when
//! hurt, raises the flare when crowded, picks up loot, and takes the stairs when it has done what its style asks.
//!
//! `balance.rs` measures the difficulty curve with it, and `--bot STYLE` lets it play any scene (see `scene.rs`), so the
//! two always play alike. It is a yardstick, not a good player: see `Policy`. Change how it plays and the balance
//! gates move, so rerun `cargo test balance`.
//!
//! Headless like `game.rs`: nothing here may call macroquad input, window or drawing functions.

use crate::content::duties;
use crate::game::RAGE_WARNING;
use crate::game::{Actor, Game, Input, ItemKind, Kind, Stock, Ware};
use crate::map::DIRS8;
use crate::townsfolk::{self, Slot};
use macroquad::prelude::IVec2;
use serde::{Deserialize, Serialize};

/// Seconds a player takes to react to a telegraph.
pub const REACTION: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Style {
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
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Policy {
    /// Drink a potion below this fraction of health.
    pub quaff_below: f32,
    /// Fraction of a level's starting monsters a clearer kills before moving on.
    pub clear_share: f32,
    /// Detour for gold and potions up to this many steps away.
    pub loot_range: i32,
    /// Below this fraction of health with no potions left, stop hunting and make
    /// for the stairs (and the shop).
    pub disengage_below: f32,
    /// When two or more monsters are in reach, step to where fewer can reach.
    pub back_off: bool,
    /// Raise the lamp flare when crowded, or when hurt enough to want a potion with a foe at hand.
    pub flare: bool,
    /// Play the openings: step out of a blow once it is seen winding up (after `REACTION`), then hit
    /// the monster that whiffed first; and get to a lookout in time to cut its call short. What a player who
    /// reads the telegraphs does.
    pub dodge: bool,
}

pub const TUNED: Policy = Policy {
    quaff_below: 0.57,
    clear_share: 0.75,
    loot_range: 7,
    disengage_below: 0.48,
    back_off: false,
    flare: true,
    dodge: false,
};

/// `TUNED`'s reflexes, with the telegraphs read: the play a good player is capable of, and the bound on how
/// far skill alone takes a run.
pub const SKILLED: Policy = Policy { dodge: true, ..TUNED };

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

impl Style {
    /// Every style, by the name `--bot` takes.
    pub const ALL: [(&'static str, Style); 4] =
        [("clear", Style::Clear), ("clear-all", Style::ClearAll), ("explore", Style::Explore), ("dive", Style::Dive)];
}

/// The bot at play: how it plays, and where it is headed. It can be kept with a run (see `serve`).
#[derive(Clone, Serialize, Deserialize)]
pub struct Bot {
    style: Style,
    policy: Policy,
    /// Where it is walking to, and every tile's distance from there.
    target_field: Option<(IVec2, Vec<i32>)>,
    /// How many monsters the level had when the bot came to it.
    level_monsters: usize,
    level_depth: i32,
    /// Decisions left before it may change its mind about which monster to hunt.
    repath: i32,
    /// When, on this level, it set about the floor's duty.
    duty_since: Option<f32>,
    /// Where it waits for a walker it is leading home (see `Bot::duty`).
    wait_at: Option<IVec2>,
}

/// Seconds the bot gives a floor's duty before it leaves it undone.
const DUTY_PATIENCE: f32 = 90.0;

/// What the bot does next about a floor's duty.
enum Chore {
    /// Walk here.
    Go(IVec2),
    /// Kneel to what is beside it, or go on kneeling.
    Kneel,
    /// Stand still a moment.
    Wait,
}

impl Bot {
    /// A bot to play `g` from where it stands.
    pub fn new(style: Style, policy: Policy, g: &Game) -> Self {
        Self {
            style,
            policy: policy.for_style(style),
            target_field: None,
            level_monsters: foes(g).count(),
            level_depth: g.depth,
            repath: 0,
            duty_since: None,
            wait_at: None,
        }
    }

    /// The bot `--bot` asks for: a style, with `:skilled` to have it read telegraphs, e.g. `clear-all:skilled`.
    pub fn parse(text: &str, g: &Game) -> Result<Self, String> {
        let (name, policy) = match text.split_once(':') {
            None => (text, TUNED),
            Some((name, "skilled")) => (name, SKILLED),
            Some(_) => ("", TUNED),
        };
        match Style::ALL.iter().find(|(n, _)| *n == name) {
            Some(&(_, style)) => Ok(Self::new(style, policy, g)),
            None => {
                let names: Vec<&str> = Style::ALL.iter().map(|(n, _)| *n).collect();
                Err(format!("--bot {text:?}: the styles are {}, each with an optional :skilled", names.join(", ")))
            }
        }
    }

    /// What it does next. On the stairs down it also shops, in place (see `shop`), which is why it needs the game itself.
    pub fn decide(&mut self, g: &mut Game) -> Input {
        if g.depth != self.level_depth {
            self.level_depth = g.depth;
            self.level_monsters = foes(g).count();
            self.target_field = None;
            (self.duty_since, self.wait_at) = (None, None);
        }
        let p = g.actors[0].pos;
        let mut input = Input::default();
        let health = g.actors[0].hp as f32 / g.actors[0].max_hp as f32;
        let (pressed, hurt) = (in_reach(g, p), health < self.policy.quaff_below);
        input.flare =
            self.policy.flare && (pressed >= 2 || (hurt && pressed >= 1)) && g.flare_ready <= 0.0 && g.drinking <= 0.0;
        input.quaff = health < self.policy.quaff_below && g.potions > 0 && g.drinking <= 0.0 && g.queasy <= 0.0;

        let remaining = foes(g).count();
        let cleared = self.level_monsters - remaining.min(self.level_monsters);
        let spent = g.potions == 0 && health < self.policy.disengage_below;
        let hunting =
            !spent && (cleared as f32) < self.policy.clear_share * self.level_monsters as f32 && remaining > 0;
        let chore = if hunting || spent { None } else { self.duty(g) };
        // `flow` is the distance to the player along open ground.
        let steps = |at: IVec2| g.flow[g.map.idx(at)];
        // What is walled up in a closet is got at by walking up to its wall.
        let way_to = |at: IVec2| {
            let inside = |n: usize| {
                let (min, size) = g.map.closets[n];
                at.cmpge(min).all() && at.cmplt(min + size).all()
            };
            g.map.ambushes.iter().find(|a| inside(a.closet)).map_or(at, |a| a.front[0])
        };

        // Next to something: the one left open by a whiffed blow first.
        let adjacent = (1..g.actors.len())
            .filter(|&i| (g.actors[i].pos - p).abs().max_element() <= 1 && !g.actors[i].quiet())
            // It doesn't trade blows with the one it is leading home.
            .filter(|&i| chore.is_none() || g.actors[i].restless().is_none())
            .max_by_key(|&i| g.actors[i].exposed > 0.0);
        let crowded = self.policy.back_off && in_reach(g, p) >= 2;
        let escape = crowded
            .then(|| {
                DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none())
                    .min_by_key(|&d| in_reach(g, p + d))
                    .filter(|&d| in_reach(g, p + d) < in_reach(g, p))
            })
            .flatten();
        // A chain's path, a cleave's arc and an eel's lake redden before they land: once a player
        // would have reacted, step out of them.
        let marked = |at: IVec2| {
            g.actors[1..].iter().any(|a| {
                (a.chain > 0.0
                    && a.chain < a.kind.stats().traits.chain.map_or(0.0, |c| c.windup) - REACTION
                    && a.chain_path.contains(&at))
                    || (a.cleave > 0.0
                        && a.cleave < a.kind.stats().traits.cleave.map_or(0.0, |c| c.windup) - REACTION
                        && a.cleave_arc.contains(&at))
                    || a.rage.as_ref().is_some_and(|r| r.timer < RAGE_WARNING - REACTION && r.marks.contains(&at))
                    || (a.shock > 0.0
                        && a.shock < a.kind.stats().traits.shock.map_or(0.0, |c| c.windup) - REACTION
                        && a.shock_area.contains(&at))
            })
        };
        let sidestep = marked(p)
            .then(|| {
                let open = |d: &IVec2| g.map.can_step(p, *d) && g.occupant(p + *d).is_none();
                let clear = DIRS8.into_iter().filter(open).find(|&d| !marked(p + d));
                // Deep in a wide patch, head for the side with clear ground beyond.
                clear.or_else(|| DIRS8.into_iter().filter(open).find(|&d| !marked(p + d * 2)))
            })
            .flatten();
        // A blow seen winding up at this tile, once there is time to react: step out of its way, to
        // somewhere no other blow is aimed, preferring the spot fewest foes can reach.
        let aimed = |at: IVec2| g.actors[1..].iter().any(|a| a.windup > 0.0 && a.pos + a.windup_dir == at);
        let seen = g.actors[1..]
            .iter()
            .any(|a| a.windup > 0.0 && a.pos + a.windup_dir == p && a.windup < a.kind.stats().windup - REACTION);
        let dodge = (self.policy.dodge && seen)
            .then(|| {
                DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !aimed(p + d) && !marked(p + d))
                    .min_by_key(|&d| in_reach(g, p + d))
            })
            .flatten();
        // A lookout calling its pack in: whoever reads the telegraphs gets to it while there is time, or lets it be.
        let caller = self
            .policy
            .dodge
            .then(|| {
                g.actors[1..]
                    .iter()
                    .filter(|a| a.alive && a.call > REACTION && g.map.is_visible(a.pos))
                    .map(|a| a.pos)
                    .filter(|&at| steps(at) as f32 * Kind::Player.stats().move_delay < 1.2)
                    .min_by_key(|&at| steps(at))
            })
            .flatten();
        let to_caller = caller.and_then(|at| {
            let next = |d: &IVec2| g.map.can_step(p, *d) && g.occupant(p + *d).is_none_or(|i| g.actors[i].pos == at);
            DIRS8.into_iter().filter(next).min_by_key(|&d| ((p + d - at).length_squared(), d.x, d.y))
        });
        // A foe whose own hall can be brought down on it: put a pillar between, and wait for the cast.
        let lure = (1..g.actors.len())
            .find(|&i| g.actors[i].alive && g.actors[i].alert && g.mail(i).is_some())
            .filter(|_| adjacent.is_none_or(|j| g.mail(j).is_some()))
            .and_then(|w| {
                if g.lures(w, p) {
                    return Some(IVec2::ZERO);
                }
                let from = g.map.distances(p);
                let spot = (0..g.map.tiles.len())
                    .map(|i| g.map.pos(i))
                    .filter(|&q| g.map.tile(q).walkable())
                    .filter(|&q| from[g.map.idx(q)] != i32::MAX && g.occupant(q).is_none() && g.lures(w, q))
                    .min_by_key(|&q| from[g.map.idx(q)])?;
                let to = g.map.distances(spot);
                DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_step(p, d) && g.occupant(p + d).is_none() && !marked(p + d))
                    .min_by_key(|&d| to[g.map.idx(p + d)])
            });
        if let Some(d) = sidestep {
            input.dir = d;
        } else if let Some(d) = dodge {
            input.dir = d;
        } else if let Some(d) = lure {
            input.dir = d;
        } else if let Some(d) = to_caller {
            input.dir = d;
        } else if let Some(d) = escape {
            input.dir = d;
        } else if self.style != Style::Dive
            && let Some(i) = adjacent
        {
            // Fight anything in reach first (a diver only if it blocks the way, below).
            input.dir = g.actors[i].pos - p;
        } else if let Some(chest) = g.map.chest_near(p) {
            input.dir = chest - p;
        } else if let Some(Chore::Kneel) = chore {
            input.descend = g.kneeling_at().is_none();
        } else if let Some(Chore::Wait) = chore {
            // Nothing: it lets him come.
        } else {
            let chests: Vec<IVec2> = (0..g.map.decor.len())
                .filter(|&i| g.map.decor[i].def().opens.is_some())
                .map(|i| g.map.pos(i))
                .collect();
            let loot = g
                .items
                .iter()
                // A full pack leaves potions where they lie.
                .filter(|it| it.kind != ItemKind::Potion || g.potions < g.potion_cap())
                // Torn pages are for the records, not the run: the bot has no use for them.
                .filter(|it| it.kind != ItemKind::Page)
                // The clapper is the story's, and it dives past it.
                .filter(|it| it.kind != ItemKind::Relic)
                // Curios that would have to be chosen (cursed, or with a full pouch) it leaves.
                .filter(|it| !matches!(it.kind, ItemKind::Curio(id) if id.cursed() || !g.pouch_has_room()))
                // One oil is as good as another to it, and swapping them would never end.
                .filter(|it| !matches!(it.kind, ItemKind::Oil(_)))
                .map(|it| it.pos)
                // A chest is opened from beside it.
                .chain(chests.iter().flat_map(|&c| DIRS8.map(|d| c + d)).filter(|&at| g.map.open(at)))
                .filter(|&at| steps(at) <= self.policy.loot_range)
                .min_by_key(|&at| steps(at));
            // An explorer also looks into each closet it hasn't seen inside.
            let closet = (self.style == Style::Explore)
                .then(|| {
                    g.map
                        .closets
                        .iter()
                        .map(|&(min, size)| min + size / 2)
                        .filter(|&at| !g.map.explored[g.map.idx(at)])
                        .map(way_to)
                        .filter(|&at| steps(at) != i32::MAX)
                        .min_by_key(|&at| steps(at))
                })
                .flatten();
            // Not with a dead man at its heels: loot can wait until he is home.
            let leading = self.wait_at.is_some();
            let target = if let Some(at) = loot.or(closet).filter(|_| !leading) {
                at
            } else if hunting {
                foes(g).map(|a| way_to(a.pos)).min_by_key(|&m| steps(m)).unwrap()
            } else if let Some(Chore::Go(at)) = chore {
                at
            } else {
                g.map.exit
            };
            if p == g.map.exit && target == g.map.exit {
                shop(g);
                input.descend = true;
            } else {
                self.repath -= 1;
                let stale =
                    self.target_field.as_ref().is_none_or(|(t, _)| *t != target && (self.repath <= 0 || !hunting));
                if stale {
                    self.target_field = Some((target, g.map.distances(target)));
                    self.repath = 15;
                }
                let field = &self.target_field.as_ref().unwrap().1;
                // Through shut doors too: walking into one opens it.
                input.dir = DIRS8
                    .into_iter()
                    .filter(|&d| g.map.can_path(p, d))
                    .min_by_key(|&d| field[g.map.idx(p + d)])
                    .unwrap_or(IVec2::ZERO);
            }
        }
        input
    }

    /// The next thing to do about the floor's duty, if there is one it hasn't done or given up on. A diver never stops
    /// for one. It knows where everything is, as it does when hunting.
    fn duty(&mut self, g: &Game) -> Option<Chore> {
        if self.style == Style::Dive {
            return None;
        }
        let charge = g.duty_undone()?;
        if g.time - *self.duty_since.get_or_insert(g.time) > DUTY_PATIENCE {
            self.wait_at = None;
            return None;
        }
        let me = g.actors[0].pos;
        let steps = |at: IVec2| g.flow[g.map.idx(at)];
        let beside = |at: IVec2| {
            DIRS8
                .map(|d| at + d)
                .into_iter()
                .filter(|&q| g.map.open(q) && steps(q) != i32::MAX)
                .min_by_key(|&q| steps(q))
        };
        match charge.duty.def().task {
            duties::Task::Sluices => {
                if g.kneeling_at().is_some() || g.wheel_near(me).is_some() {
                    return Some(Chore::Kneel);
                }
                let wheels = charge.sluices.iter().filter(|s| !s.turned);
                wheels.filter_map(|s| beside(s.wheel)).min_by_key(|&q| steps(q)).map(Chore::Go)
            }
            duties::Task::Key { .. } => {
                let key = g.items.iter().find(|it| it.kind == ItemKind::Key)?;
                Some(Chore::Go(key.pos))
            }
            duties::Task::Seal { .. } => {
                if g.kneeling_at().is_some() || g.breach_near(me).is_some() {
                    return Some(Chore::Kneel);
                }
                beside(charge.niche?).map(Chore::Go)
            }
            duties::Task::Braziers | duties::Task::Dusk => {
                if g.kneeling_at().is_some() || g.map.cold_brazier_near(me).is_some() {
                    return Some(Chore::Kneel);
                }
                let cold = g.map.braziers.iter().filter(|&&b| g.map.decor(b).def().light.is_none());
                cold.filter_map(|&b| beside(b)).min_by_key(|&q| steps(q)).map(Chore::Go)
            }
            duties::Task::Return { walker } => {
                let niche = charge.niche?;
                let him = g.actors[1..].iter().find(|a| a.alive && a.kind == walker)?;
                if him.settled > 0.0 {
                    let near = (niche - me).abs().max_element() <= 1;
                    return if near { Some(Chore::Kneel) } else { beside(niche).map(Chore::Go) };
                }
                if him.down > 0.0 {
                    return Some(Chore::Wait);
                }
                let gap = steps(him.pos);
                if !him.alert || gap > 5 {
                    // Within his sight, but no nearer than it need be.
                    self.wait_at = None;
                    return Some(Chore::Go(him.pos));
                }
                // Past the niche, so that he comes to it first; it waits there, and moves off if he comes on.
                let spot = self.wait_at.filter(|&w| (w - him.pos).abs().max_element() > 2).or_else(|| {
                    let from_him = g.map.distances(him.pos);
                    let front = niche + IVec2::new(0, 1);
                    (0..from_him.len())
                        .map(|i| g.map.pos(i))
                        .filter(|&q| (2..=3).contains(&(q - front).abs().max_element()) && g.map.open(q))
                        .filter(|&q| g.map.clear_line(q, front) && from_him[g.map.idx(q)] != i32::MAX)
                        .max_by_key(|&q| (from_him[g.map.idx(q)], q.x, q.y))
                })?;
                self.wait_at = Some(spot);
                // Never so far ahead that he loses the trail.
                if me == spot || gap > 3 { Some(Chore::Wait) } else { Some(Chore::Go(spot)) }
            }
        }
    }
}

/// The creatures there is any use in fighting: not one that only gets up again.
fn foes(g: &Game) -> impl Iterator<Item = &Actor> {
    g.actors[1..].iter().filter(|a| a.restless().is_none())
}

/// Monsters within reach of `at`.
fn in_reach(g: &Game, at: IVec2) -> usize {
    g.actors[1..].iter().filter(|a| !a.quiet() && (a.pos - at).abs().max_element() <= 1).count()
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
