//! Setting up a scene from command-line flags, and stepping it, with no window.
//!
//! `main.rs` (one interactive run, or one scene in a window) and `batch.rs` (many scenes in one process, with or
//! without a window) share this, so a flag means the same thing everywhere. Nothing here may call macroquad input,
//! window or drawing functions: a headless batch runs it without a window.

use crate::bot::Bot;
use crate::content::shapes::Shape;
use crate::game::{Game, Input, Kind};
use crate::night::{Night, Scheme, Script, shape_fits};
use crate::townsfolk::Milestone;
use crate::{checkpoint, class, loadout, menu, oil, profile, restore};
use macroquad::prelude::{IVec2, ivec2};

/// Seconds per simulated frame in a scripted run: 60 a second whatever the machine's speed.
pub const FRAME: f32 = 1.0 / 60.0;

/// Frames a scene with no `--play` script is held for before it is captured.
pub const HOLD: usize = 90;

/// Flags that say who the lamplighter is, who is about and who plays. A run with any of them starts straight away, and never
/// writes the profile (nor the save, unless `--save` names one): it wasn't earned.
pub const SETUP_FLAGS: &[&str] = &[
    "--class",
    "--level",
    "--hp",
    "--potions",
    "--gold",
    "--carry",
    "--oil",
    "--milestone",
    "--clear",
    "--spawn",
    "--bot",
    "--night",
    "--pack",
    "--shape",
    "--duty",
    "--from",
];

/// A command line, or one line of a batch file.
pub struct Args(Vec<String>);

impl Args {
    pub fn from_env() -> Self {
        Self(std::env::args().skip(1).collect())
    }

    /// Splits `line` on spaces; a `"double quoted"` stretch (a `--play` script, a path with spaces) is one word.
    pub fn parse(line: &str) -> Self {
        let mut words = Vec::new();
        let (mut word, mut quoted, mut started) = (String::new(), false, false);
        for c in line.chars() {
            match c {
                '"' => {
                    quoted = !quoted;
                    started = true;
                }
                ' ' | '\t' if !quoted => {
                    if started {
                        words.push(std::mem::take(&mut word));
                    }
                    started = false;
                }
                _ => {
                    word.push(c);
                    started = true;
                }
            }
        }
        if started {
            words.push(word);
        }
        Self(words)
    }

    /// These flags, then `later`'s: where both give a flag, `later`'s value wins.
    pub fn then(&self, later: &Args) -> Args {
        Args(self.0.iter().chain(&later.0).cloned().collect())
    }

    /// Value following `flag`, e.g. `--seed 42`. The last one given wins.
    pub fn value(&self, flag: &str) -> Option<String> {
        self.0.iter().rposition(|a| a == flag).and_then(|i| self.0.get(i + 1).cloned())
    }

    /// Every value following `flag`, in order, for a flag that may be given more than once (`--spawn`).
    pub fn values(&self, flag: &str) -> Vec<String> {
        self.0.windows(2).filter(|w| w[0] == flag).map(|w| w[1].clone()).collect()
    }

    pub fn has(&self, flag: &str) -> bool {
        self.0.iter().any(|a| a == flag)
    }

    pub fn number<T: std::str::FromStr>(&self, flag: &str) -> Option<T> {
        self.value(flag).and_then(|s| s.parse().ok())
    }
}

/// Parses a `--play` script into one `Input` per frame: tokens like `s:20 sd:30 .:15 q:1`, each some of `wasd`
/// (held for the whole token) or `q` (quaff), `f` (flare), `e` (stairs) (pressed on the token's first frame) or `.`
/// (nothing), then `:` and a number of frames at 60 a second.
pub fn parse_script(script: &str) -> Vec<Input> {
    let mut frames = Vec::new();
    for token in script.split([' ', ',']).filter(|t| !t.is_empty()) {
        let (keys, count) = token.split_once(':').unwrap_or((token, "1"));
        let count: usize = count.parse().unwrap_or(1);
        let mut input = Input::default();
        for key in keys.chars() {
            match key {
                'w' => input.dir.y -= 1,
                's' => input.dir.y += 1,
                'a' => input.dir.x -= 1,
                'd' => input.dir.x += 1,
                'q' => input.quaff = true,
                'f' => input.flare = true,
                'e' => input.descend = true,
                _ => {}
            }
        }
        let held = Input { quaff: false, flare: false, descend: false, ..input };
        for n in 0..count {
            frames.push(if n == 0 { input } else { held });
        }
    }
    frames
}

/// What a scene is played for: it ends as soon as this is so (or when its frames run out), and its report says
/// whether it was reached and how many frames it took. `--until dead|clear|boss|duty|depth:N|level:N`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    /// The lamplighter has died.
    Dead,
    /// No creature is left on the level.
    Clear,
    /// The Warden has been laid to rest.
    Boss,
    /// The lamplighter has reached this depth.
    Depth(i32),
    /// The lamplighter has reached this level.
    Level(i32),
    /// The floor's duty is done (see `content::duties`).
    Duty,
}

impl Goal {
    pub fn parse(text: &str) -> Result<Goal, String> {
        let bad = || format!("--until {text:?}: the goals are dead, clear, boss, duty, depth:N and level:N");
        match text.split_once(':') {
            None => match text {
                "dead" => Ok(Goal::Dead),
                "clear" => Ok(Goal::Clear),
                "boss" => Ok(Goal::Boss),
                "duty" => Ok(Goal::Duty),
                _ => Err(bad()),
            },
            Some((kind, n)) => match (kind, n.parse()) {
                ("depth", Ok(n)) => Ok(Goal::Depth(n)),
                ("level", Ok(n)) => Ok(Goal::Level(n)),
                _ => Err(bad()),
            },
        }
    }

    pub fn reached(self, g: &Game) -> bool {
        match self {
            Goal::Dead => g.dead,
            // A creature that can't be put down for good doesn't count.
            Goal::Clear => g.actors[1..].iter().all(|a| !a.alive || a.restless().is_some()),
            Goal::Duty => g.map.charge.as_ref().is_some_and(|c| c.done),
            Goal::Boss => g.has(crate::content::quest::QUEST.boss.slain),
            Goal::Depth(n) => g.depth >= n,
            Goal::Level(n) => g.level >= n,
        }
    }
}

/// A run set up as the flags describe, and what it takes to play it out.
pub struct Scene {
    pub game: Game,
    pub settings: menu::Settings,
    /// `--play`: the inputs, one per frame, in place of the keyboard.
    pub script: Option<Vec<Input>>,
    /// The scene is held still (a fall, a lake, a flare burst, a drink): the clock isn't run.
    pub frozen: bool,
    /// `--dying` and `--die`: how long after the killing blow to hold the death scene.
    pub dying_at: Option<f32>,
    /// Frames played so far.
    pub played: usize,
    /// `--bot`: who decides the inputs, in place of a script or the keyboard.
    pub bot: Option<Bot>,
    /// `--until`: what the scene is played for.
    pub goal: Option<Goal>,
}

impl Scene {
    /// How many frames the scene plays: the script's length, or `--hold` (default `HOLD`) with no script. A frozen
    /// scene plays none.
    pub fn length(&self, args: &Args) -> usize {
        match (&self.script, self.frozen) {
            (_, true) => 0,
            (Some(script), _) => script.len(),
            // A bot plays until it dies or gets there, for ten minutes at most unless told otherwise; otherwise,
            // with a goal to reach, a minute.
            (None, _) if self.bot.is_some() => args.number("--hold").unwrap_or(10 * 60 * 60),
            (None, _) => args.number("--hold").unwrap_or(if self.goal.is_some() { 60 * 60 } else { HOLD }),
        }
    }

    /// Plays one frame: the script's next input (nothing past its end), the death scene's hold, and the bookkeeping
    /// the window's loop would do with what the run raised, so a long run doesn't pile it up.
    pub fn step(&mut self) {
        if !self.frozen {
            self.game.hit_feel = self.settings.screen_shake;
            let input = match &mut self.bot {
                Some(bot) => {
                    // It has nothing to say to the townspeople it bumps into.
                    self.game.talk = None;
                    bot.decide(&mut self.game)
                }
                None => self.script.as_ref().and_then(|s| s.get(self.played)).copied().unwrap_or_default(),
            };
            self.game.update(FRAME, &input);
            self.played += 1;
        }
        if let Some(age) = self.dying_at {
            self.game.hold_dying(age);
        }
        self.game.sounds.clear();
        self.game.events.clear();
    }

    /// Whether the goal, if there is one, has been reached.
    pub fn done(&self) -> bool {
        self.goal.is_some_and(|g| g.reached(&self.game))
    }

    /// Whether there is nothing more to play for: the goal is reached, or it can't be now the lamplighter is dead.
    pub fn finished(&self) -> bool {
        self.done() || ((self.goal.is_some() || self.bot.is_some()) && self.game.dead && self.dying_at.is_none())
    }

    /// One line on where the run stands, for a batch's report.
    pub fn result(&self) -> String {
        let g = &self.game;
        let end = match (g.dead, g.slain_by) {
            (true, Some(by)) => format!("dead by {}", by.named()),
            (true, None) => "dead".to_owned(),
            _ => "alive".to_owned(),
        };
        let goal = match self.goal {
            Some(goal) if self.done() => format!("goal {goal:?} reached after {} frames, ", self.played),
            Some(goal) => format!("goal {goal:?} NOT reached in {} frames, ", self.played),
            None => String::new(),
        };
        format!("{goal}{end}, depth {} (deepest {}), level {}, {}", g.depth, g.deepest, g.level, g.status())
    }
}

/// `kind[*count][@dx,dy]`, as `--spawn` takes it.
fn parse_spawn(spec: &str) -> Result<(Kind, usize, Option<IVec2>), String> {
    let (rest, offset) = match spec.split_once('@') {
        Some((rest, at)) => {
            let xy = at.split_once(',').and_then(|(x, y)| Some(ivec2(x.parse().ok()?, y.parse().ok()?)));
            (rest, Some(xy.ok_or_else(|| format!("--spawn {spec}: the offset is @dx,dy"))?))
        }
        None => (spec, None),
    };
    let (name, count) = match rest.split_once('*') {
        Some((name, n)) => (name, n.parse().map_err(|_| format!("--spawn {spec}: the count is *N"))?),
        None => (rest, 1),
    };
    let kind = loadout::kind_named(name)
        .ok_or_else(|| format!("--spawn {spec}: no creature {name:?}; they are: {}", loadout::kind_names()))?;
    Ok((kind, count, offset))
}

/// Sets up the scene `args` describe, on `seed`, reading what Hollowmere has been given and Edric's records from
/// `profile`. Errs with a message for a flag it can't honour.
pub fn build(args: &Args, profile: &profile::Profile, seed: u64) -> Result<Scene, String> {
    // `--class <id>`: play as that class (see `class::ALL`).
    let mut game = match args.value("--class") {
        Some(id) => Game::with_class(
            seed,
            class::by_id(&id).ok_or_else(|| {
                let all: Vec<&str> = class::ALL.iter().map(|c| c.id).collect();
                format!("No class {id:?}; the classes are: {}", all.join(", "))
            })?,
        ),
        None => Game::new(seed),
    };
    // `--night <id | file.json>`: which night the run is (see `content::nights`), or one written out floor by floor
    // (see `night::Script`).
    if let Some(name) = args.value("--night") {
        game.night = if name.ends_with(".json") {
            let json = std::fs::read_to_string(&name).map_err(|e| format!("--night {name}: {e}"))?;
            Night::Written(Script::parse(&json).map_err(|e| format!("--night {name}: {e}"))?)
        } else {
            Night::named(&name)?
        };
    }
    // `--shape <id>`: lay out every floor it suits that way (see `content::shapes`).
    if let Some(name) = args.value("--shape") {
        let ids: Vec<&str> = Shape::all().map(|s| s.id()).collect();
        let shape = Shape::from_id(&name).ok_or(format!("No shape {name:?}; the shapes are: {}", ids.join(", ")))?;
        if let Some(depth) = args.number::<i32>("--depth") {
            shape_fits(shape, depth).map_err(|e| format!("--shape {name}: {e}"))?;
        }
        game.shape = Some(shape);
    }
    // Edric's records live in the profile; the run works on a copy of them.
    game.records = profile.records.clone();
    // `--from <file>`: the run saved there, as `serve` keeps it, in place of a new one. The flags below act on it.
    if let Some(path) = args.value("--from") {
        let json = std::fs::read_to_string(&path).map_err(|e| format!("--from {path}: {e}"))?;
        let state: crate::serve::State = serde_json::from_str(&json).map_err(|e| format!("--from {path}: {e}"))?;
        game = crate::save::from_json(&state.game).map_err(|e| format!("--from {path}: {e}"))?;
    }
    // `--depth <n>`: start n levels below town, handy for checking the generators.
    for _ in 0..args.number("--depth").unwrap_or(0) {
        game.descend();
    }
    // `--kit <name>`: a typical character for a point in a run (see `checkpoint::ALL`), standing at its
    // depth. Other scene flags then act from there, e.g. `--kit late --warden` or `--kit mid --closet`.
    let kit_run = args.has("--kit") || args.has("--play");
    if let Some(name) = args.value("--kit") {
        match checkpoint::by_name(&name) {
            Some(at) => game.start_at(at),
            None => return Err(format!("No kit called {name:?}; the kits are: {}", checkpoint::names())),
        }
    }
    // What Hollowmere has been given lives in the profile, not the run.
    game.set_fund(profile.fund.clone());
    // `--restored <names|all>`: Hollowmere restored as far as the named pieces (lanterns,
    // winch, banners, stair).
    if let Some(names) = args.value("--restored") {
        game.set_fund(restore::Fund::from_names(&names));
    }
    // The lamplighter, as the goal needs: `--level N` (full health at that level's strength), `--potions N`, `--gold N`,
    // `--oil NAME`: that oil in the lamp (ember, frost, storm or grave).
    if let Some(name) = args.value("--oil") {
        game.oil = Some(
            oil::OilId::named(&name)
                .ok_or_else(|| format!("No oil {name:?}; the oils are: {:?}", oil::ALL.map(|o| o.id)))?,
        );
    }
    // `--carry curio,curio` (the whole pouch; see `loadout::curio_names`) and `--milestone id,id` (story reached, e.g. bell_rung).
    // These come after `--kit`, so they adjust it. `--gear W,A` (below) sets weapon and armour tiers.
    if let Some(level) = args.number::<i32>("--level") {
        game.set_level(level.max(1));
    }
    if let Some(n) = args.number::<i32>("--potions") {
        game.potions = n.clamp(0, game.potion_cap());
    }
    if let Some(n) = args.number("--gold") {
        game.gold = n;
    }
    if args.has("--carry") {
        game.curios.clear();
    }
    for list in args.values("--carry") {
        for name in list.split(',').filter(|n| !n.is_empty()) {
            let id = loadout::curio_named(name)
                .ok_or_else(|| format!("No curio {name:?}; the curios are: {}", loadout::curio_names()))?;
            if !game.carry_curio(id) {
                return Err(format!("--carry {name}: named twice, or more than the pouch holds"));
            }
        }
    }
    for list in args.values("--milestone") {
        for id in list.split(',').filter(|n| !n.is_empty()) {
            let m = Milestone::from_id(id).ok_or_else(|| format!("No milestone {id:?}"))?;
            game.grant_milestone(m);
        }
    }
    // `--warden`: stand in the Warden's hall, a few paces from the Warden.
    // Without a `--kit`, as a clearing player meets it (level 4, tier 2 gear), not as a level 1 character.
    if args.has("--warden") {
        if !kit_run {
            game.start_at(checkpoint::by_name("warden").expect("the warden checkpoint"));
        }
        game.meet_boss();
    }
    // `--well`: at the old well's foot with the clapper in hand.
    if args.has("--well") {
        game.stage_well();
    }
    // `--fall <secs>`: lay the Warden to rest and hold the scene that many seconds later.
    // With `--take`, then step onto the clapper and hold that moment instead.
    let fall: Option<f32> = args.number("--fall");
    if let Some(secs) = fall {
        game.meet_boss();
        game.lay_boss_to_rest();
        for _ in 0..(secs / FRAME).round() as u32 {
            game.update(FRAME, &Input::default());
        }
        if args.has("--take") {
            game.take_relic_for_screenshot();
            for _ in 0..20 {
                game.update(FRAME, &Input::default());
            }
        }
    }
    // `--slag <secs>` / `--brood <secs>`: face a slagspitter or a hollow-mother 5 paces off
    // and hold the scene that many seconds after its first lob or sac.
    let deep: Option<(Kind, f32)> = [("--slag", Kind::Slagspitter), ("--brood", Kind::HollowMother)]
        .into_iter()
        .find_map(|(flag, kind)| args.number(flag).map(|secs| (kind, secs)));
    if let Some((kind, secs)) = deep {
        game.face_deep_monster(kind);
        for _ in 0..(secs / FRAME).round() as u32 {
            game.update(FRAME, &Input::default());
        }
    }
    // `--pack <scheme>`: stand a few paces from the first encounter of that scheme, here or below.
    if let Some(name) = args.value("--pack") {
        let scheme = Scheme::from_id(&name).ok_or_else(|| {
            let ids: Vec<&str> = Scheme::ALL.iter().map(|s| s.id()).collect();
            format!("No scheme {name:?}; the schemes are: {}", ids.join(", "))
        })?;
        if !game.visit_pack(scheme) {
            return Err(format!("--pack {name}: this run has none within reach"));
        }
    }
    // `--duty N`: stand where depth N's duty begins; `--duty N --near`: where it ends, by the niche (see `content::duties`).
    if let Some(depth) = args.number("--duty") {
        game.stage_duty(depth, args.has("--near")).map_err(|e| format!("--duty: {e}"))?;
    }
    // `--closet`: stand before the first walled-up monster closet below, as its pack springs.
    if args.has("--closet") {
        game.peek_into_closet();
    }
    // `--brazier [lit] [--far]`: stand beside the first brazier below (or `--far`, in its sight a few
    // tiles off), cold or with every one on the level lit.
    if args.has("--brazier") {
        game.peek_at_brazier(args.value("--brazier").as_deref() == Some("lit"), args.has("--far"));
    }
    // `--chest`: stand beside the first chest below.
    if args.has("--chest") {
        game.peek_at_chest();
    }
    // `--stair`: stand at the head of the stair down.
    if args.has("--stair") {
        game.peek_at_stair();
    }
    // `--embers`: stand beside the Black Hollows' nearest ember crack.
    if args.has("--embers") {
        game.peek_at_embers();
    }
    // `--flare`: surround the lamplighter with monsters, raise the lamp flare and hold the burst.
    let flare = args.has("--flare");
    if flare {
        game.stage_flare();
    }
    // `--secret [hits]`: stand before the first cracked wall below, struck that many times.
    if args.has("--secret") {
        game.peek_at_secret(args.number("--secret").unwrap_or(0));
    }
    // `--curios [cursed]`: carry a full pouch of curios, with another lying underfoot; or one
    // ordinary and one cursed, with a cursed one underfoot.
    if args.has("--curios") {
        if args.value("--curios").as_deref() == Some("cursed") {
            game.show_cursed_curios();
        } else {
            game.show_curios();
        }
    }
    // `--haunt <n>`: stand in the middle of the nth creature's haunt on this level.
    if let Some(n) = args.number("--haunt") {
        game.visit_haunt(n);
    }
    // `--page`: stand near the first torn page lying in a shrine below.
    if args.has("--page") {
        game.peek_at_page();
    }
    // `--door`: stand in front of the first shut door below.
    if args.has("--door") {
        game.peek_at_door();
    }
    // `--at <x>,<y>`: stand on that tile instead, e.g. by the shop at 11,20.
    if let Some((x, y)) = args.value("--at").as_deref().and_then(|s| s.split_once(','))
        && let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>())
    {
        let at = ivec2(x, y);
        if !game.map.open(at) {
            return Err(format!("--at {x},{y}: that tile isn't open ground on depth {}", game.depth));
        }
        game.arrive(at);
    }
    // `--lake`: stand by the first lake with an eel, time stopped. `--shock` wades
    // out and holds the eel half way through charging its shock.
    let shock_shot = args.has("--shock");
    let lake_shot = shock_shot || args.has("--lake");
    if lake_shot {
        game.meet_eel(shock_shot);
    }
    // `--belfry`: climb the bell tower into the belfry.
    if args.has("--belfry") {
        game.climb_tower();
    }
    // `--deeds <a,b>`: home from a trip the town has something to say about (see `deeds::Fact`: `near_death`,
    // `lit`, `known_bold`, ...). `--at` then stands you by whoever should say it.
    if let Some(deeds) = args.value("--deeds") {
        game.stage_deeds(&deeds)?;
    }
    // `--talk <n>` / `--shop`: open a conversation with townsperson n, or Mara's shop.
    if let Some(who) = args.number("--talk") {
        game.open_talk(who, false);
    }
    if args.has("--shop") {
        game.open_talk(0, true);
    }
    // `--clear`: send every creature on the level away. `--spawn <kind>[*count][@dx,dy]` (repeatable): set that
    // creature down as near as can be to that offset from the lamplighter (three paces east if none), awake unless
    // `--unaware`. Names are monster ids (see `loadout::kind_names`). Both act wherever the lamplighter now stands.
    if args.has("--clear") {
        game.clear_monsters();
    }
    for spec in args.values("--spawn") {
        let (kind, count, offset) = parse_spawn(&spec)?;
        if game.place_monsters(kind, count, offset, !args.has("--unaware")) < count {
            return Err(format!("--spawn {spec}: no room for them on depth {}", game.depth));
        }
    }
    // `--clash <kind>:<stage>`: a monster beside you, at a stage of a fight (see `Game::stage_clash`).
    if let Some(clash) = args.value("--clash")
        && let Some((kind, stage)) = clash.split_once(':')
    {
        game.stage_clash(kind, stage);
    }
    // `--gear <weapon>,<armor>`: wear those tiers from Mara's shop (0 is the starting kit).
    if let Some((w, a)) = args.value("--gear").as_deref().and_then(|s| s.split_once(','))
        && let (Ok(w), Ok(a)) = (w.parse(), a.parse())
    {
        game.weapon = w;
        game.armor = a;
    }
    // `--drink`: hold the player a moment into drinking a potion.
    let drinking = args.has("--drink");
    if drinking {
        game.drink_for_screenshot();
        for _ in 0..24 {
            game.update(FRAME, &Input::default());
        }
    }
    // `--fund`: open the window for giving to Hollowmere's restoration.
    if args.has("--fund") {
        game.open_fund();
    }
    // `--hp <n|n%>`: start hurt, at that health (or that share of the most there is).
    if let Some(text) = args.value("--hp") {
        let max = game.actors[0].max_hp;
        let hp = match text.strip_suffix('%') {
            Some(pct) => pct.parse::<i32>().ok().map(|p| max * p / 100),
            None => text.parse().ok(),
        };
        game.set_health(hp.ok_or_else(|| format!("--hp {text:?}: a number of health, or a percentage like 50%"))?);
    }
    let mut settings = menu::Settings::default();
    apply_view_flags(args, &mut settings);
    // `--time <secs>`: set the clock, to catch a moment of the ambient motion on a screenshot.
    if let Some(secs) = args.number("--time") {
        game.time = secs;
    }
    // `--die`: end the run where it stands, with the death card up. `--dying <secs>` holds
    // the death scene that long after the blow instead (slow motion, then the lamp guttering).
    let mut dying_at = args.number::<f32>("--dying");
    if args.has("--die") {
        dying_at = dying_at.or(Some(f32::MAX));
    }
    if dying_at.is_some() {
        game.die();
    }
    let script = args.value("--play").map(|s| parse_script(&s));
    let frozen = fall.is_some() || deep.is_some() || lake_shot || drinking || flare;
    // `--bot <style>[:skilled]`: the balance bot plays, from wherever the flags above left the lamplighter (see `bot.rs`).
    let bot = args.has("--bot").then(|| Bot::parse(&args.value("--bot").unwrap_or_default(), &game)).transpose()?;
    if bot.is_some() && script.is_some() {
        return Err("--bot and --play both say what the lamplighter does: give one".to_owned());
    }
    let goal = args.value("--until").map(|g| Goal::parse(&g)).transpose()?;
    Ok(Scene { game, settings, script, frozen, dying_at, played: 0, bot, goal })
}

/// The flags that say how the picture is drawn. A run given one of them leaves the kept settings as
/// they are (see `settings_file`).
pub const VIEW_FLAGS: &[&str] = &["--flat", "--outline", "--text", "--dark"];

/// `--flat`: start with the miniature lens off. `--outline`: draw figures with their dark outline, as
/// the Outlines option does. `--text N`: the interface size, an index into `ui::SIZES` (0 normal,
/// 1 large, 2 huge). `--dark K`: the scene at night beyond the lamp, from 0 to 1.
pub fn apply_view_flags(args: &Args, settings: &mut menu::Settings) {
    if args.has("--flat") {
        settings.tilt_shift = false;
    }
    if args.has("--outline") {
        settings.outlines = true;
    }
    if let Some(size) = args.number("--text") {
        settings.text_size = size;
    }
    if let Some(night) = args.number("--dark") {
        settings.night = night;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_splits_on_spaces_and_keeps_quoted_words_whole() {
        let a = Args::parse(r#"--seed 7  --play "a:40 .:60"  --film "my dir/x" --hold"#);
        assert_eq!(a.value("--seed").as_deref(), Some("7"));
        assert_eq!(a.value("--play").as_deref(), Some("a:40 .:60"));
        assert_eq!(a.value("--film").as_deref(), Some("my dir/x"));
        assert!(a.has("--hold") && !a.has("--nope"));
        assert_eq!(a.number::<usize>("--seed"), Some(7));
    }

    #[test]
    fn a_later_flag_overrides_an_earlier_one() {
        let defaults = Args::parse("--seed 1 --kit mid");
        let line = Args::parse("--seed 9");
        let all = defaults.then(&line);
        assert_eq!(all.number::<u64>("--seed"), Some(9));
        assert_eq!(all.value("--kit").as_deref(), Some("mid"));
    }

    fn play(line: &str) -> String {
        let args = Args::parse(line);
        let mut scene = build(&args, &profile::Profile::default(), args.number("--seed").unwrap_or(1)).unwrap();
        for _ in 0..scene.length(&args) {
            scene.step();
        }
        scene.result()
    }

    /// Restarting in place is the point of a batch: the same flags give the same run however many came before.
    #[test]
    fn a_scene_plays_out_the_same_after_others_have_run() {
        let line = "--seed 7 --kit warden --warden --play \"a:40 s:30 .:60\"";
        let first = play(line);
        play("--seed 3 --kit late --play \"d:200\"");
        play("--seed 4 --depth 2 --hold 30");
        assert_eq!(play(line), first);
    }

    #[test]
    fn a_script_is_played_frame_by_frame_and_then_the_scene_goes_on() {
        let args = Args::parse("--kit crypt --play \"d:10 .:5\"");
        let mut scene = build(&args, &profile::Profile::default(), 1).unwrap();
        assert_eq!(scene.length(&args), 15);
        for _ in 0..20 {
            scene.step();
        }
        assert_eq!(scene.played, 20);
    }

    #[test]
    fn a_frozen_scene_plays_no_frames() {
        let args = Args::parse("--fall 1");
        let scene = build(&args, &profile::Profile::default(), 1).unwrap();
        assert!(scene.frozen);
        assert_eq!(scene.length(&args), 0);
    }

    fn scene(line: &str) -> Result<Scene, String> {
        let args = Args::parse(line);
        build(&args, &profile::Profile::default(), args.number("--seed").unwrap_or(1))
    }

    #[test]
    fn a_scene_states_who_the_lamplighter_is_and_who_is_about() {
        let s = scene(
            "--seed 5 --kit mid --level 9 --potions 2 --gold 123 --carry wick-ash --hp 50% --clear \
             --spawn skeleton*2 --spawn rat@-2,0 --milestone bell_rung",
        )
        .unwrap();
        let g = &s.game;
        assert_eq!((g.depth, g.level, g.potions, g.gold), (8, 9, 2, 123));
        assert_eq!(g.curios, [crate::curio::CurioId::WickAsh]);
        assert_eq!(g.actors[0].hp, g.actors[0].max_hp / 2);
        assert_eq!(g.actors.len(), 4, "the lamplighter, two skeletons and a rat");
        assert!(g.has(Milestone::BellRung));
        // --kit mid gives tier 3 gear; --gear overrides it.
        let s = scene("--kit mid --gear 1,2").unwrap();
        assert_eq!((s.game.weapon, s.game.armor), (1, 2));
    }

    #[test]
    fn a_scene_that_cannot_be_set_up_says_why() {
        for (line, words) in [
            ("--spawn nonsuch", "no creature"),
            ("--spawn rat@x", "dx,dy"),
            ("--carry nonsuch", "No curio"),
            ("--milestone nonsuch", "No milestone"),
            ("--class nonsuch", "No class"),
            ("--at 0,0", "open ground"),
            ("--hp lots", "--hp"),
            ("--until never", "--until"),
        ] {
            let err = scene(line).err().unwrap_or_else(|| panic!("{line} should fail"));
            assert!(err.contains(words), "{line}: {err}");
        }
    }

    #[test]
    fn a_goal_ends_the_scene_when_it_is_reached() {
        assert_eq!(Goal::parse("depth:4"), Ok(Goal::Depth(4)));
        assert!(Goal::parse("depth:x").is_err());
        let s = scene("--depth 2 --clear --until clear").unwrap();
        assert!(s.done() && s.finished());
        assert!(s.result().contains("reached"));
        let s = scene("--depth 2 --until depth:3").unwrap();
        assert!(!s.done() && s.result().contains("NOT reached"));
        // With a goal, a hold longer than a screenshot's.
        assert_eq!(s.length(&Args::parse("--until depth:3")), 3600);
        assert_eq!(s.length(&Args::parse("--until depth:3 --hold 50")), 50);
    }

    /// Plays `line` out as a batch would.
    fn play_out(line: &str) -> Scene {
        let mut s = scene(line).unwrap();
        for _ in 0..s.length(&Args::parse(line)) {
            s.step();
            if s.finished() {
                break;
            }
        }
        s
    }

    #[test]
    fn a_bot_plays_a_scene_to_its_goal() {
        let line = "--seed 5 --kit mid --clear --spawn rat*2 --bot clear-all --until clear";
        let s = play_out(line);
        assert!(s.done() && !s.game.dead, "{}", s.result());
        assert_eq!(play_out(line).result(), s.result(), "the same seed plays out the same");
    }

    #[test]
    fn a_bot_finds_its_way_from_the_town_down_the_stair() {
        for seed in 1..=8 {
            let s = play_out(&format!("--seed {seed} --bot dive --until depth:1"));
            assert!(s.done(), "seed {seed}: {}", s.result());
        }
    }

    #[test]
    fn a_bot_is_asked_for_by_style_and_does_not_share_the_controls() {
        assert!(scene("--bot explore:skilled").unwrap().bot.is_some());
        for (line, words) in [
            ("--bot", "styles"),
            ("--bot lazy", "styles"),
            ("--bot dive:drunk", "styles"),
            ("--bot dive --play a:3", "both"),
        ] {
            assert!(scene(line).err().is_some_and(|e| e.contains(words)), "{line}");
        }
    }

    #[test]
    fn a_death_ends_a_scene_that_had_a_goal() {
        let mut s = scene("--depth 1 --clear --spawn rat*3 --hp 1 --until level:5 --play \".:600\"").unwrap();
        for _ in 0..600 {
            if s.finished() {
                break;
            }
            s.step();
        }
        assert!(s.game.dead && s.finished() && s.played < 600);
    }

    #[test]
    fn an_unknown_kit_is_an_error_not_an_exit() {
        let args = Args::parse("--kit nonsuch");
        assert!(build(&args, &profile::Profile::default(), 1).is_err());
    }
}
