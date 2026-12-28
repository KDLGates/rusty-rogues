//! A run driven from outside, a request at a time: `--serve`. The evaluation framework in `eval/` plays the game through
//! it, from any scene, back and forth in time.
//!
//! Each line on standard input is one JSON request and gets one line of JSON back, in order: an answer, or `{"error": why}`.
//!
//! * `{"open": "--seed 7 --kit warden --bot clear"}` sets a scene up from its flags (see `scene::build`).
//! * `{"step": 60}` plays that many frames, and answers with what happened in them.
//! * `"save"` answers with the whole run, the bot's memory included; `{"load": <that>}` goes back to it.
//! * `{"play": "a:40 .:60"}` gives inputs that take the bot's place until they run out (see `scene::parse_script`).
//! * `{"bot": "dive"}` hands the controls to another bot, and `{"bot": "none"}` to nobody.
//! * `"look"` answers with where things stand.
//!
//! Headless: nothing here may call macroquad input, window or drawing functions.

use crate::bot::Bot;
use crate::game::{Game, Input, Moment};
use crate::scene::{self, Args, FRAME, Scene};
use crate::{profile, save};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// How near a creature that has noticed the lamplighter counts as pressing it, in tiles.
const NEAR: i32 = 6;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Request {
    Open(String),
    Step(usize),
    Save,
    Load(Box<State>),
    Play(String),
    Bot(String),
    Look,
}

/// Everything a run needs to go on as it would have.
#[derive(Serialize, Deserialize)]
pub struct State {
    /// As `save::to_json` writes it.
    pub game: String,
    moment: Moment,
    bot: Option<Bot>,
    /// The flags the scene was set up with: its goal comes from them.
    flags: String,
    played: usize,
    /// Inputs given from outside and not played yet, last first.
    queued: Vec<Input>,
}

/// What the last frame left, to tell what the next one did.
struct Before {
    depth: i32,
    hp: i32,
    level: i32,
    kills: i32,
    hits: u32,
    drunk: u32,
    flare_ready: f32,
    milestones: usize,
}

impl Before {
    fn of(g: &Game) -> Self {
        Self {
            depth: g.depth,
            hp: g.actors[0].hp,
            level: g.level,
            kills: g.kills,
            hits: g.hits_taken,
            drunk: g.potions_drunk,
            flare_ready: g.flare_ready,
            milestones: g.milestones.len(),
        }
    }
}

struct Session {
    scene: Scene,
    flags: String,
    queued: Vec<Input>,
}

impl Session {
    fn open(flags: &str) -> Result<Self, String> {
        let args = Args::parse(flags);
        let scene = scene::build(&args, &profile::Profile::default(), args.number("--seed").unwrap_or(1))?;
        Ok(Self { scene, flags: flags.to_owned(), queued: Vec::new() })
    }

    fn save(&self) -> State {
        State {
            game: save::to_json(&self.scene.game),
            moment: self.scene.game.moment(),
            bot: self.scene.bot.clone(),
            flags: self.flags.clone(),
            played: self.scene.played,
            queued: self.queued.clone(),
        }
    }

    fn load(state: State) -> Result<Self, String> {
        let mut to = Self::open(&state.flags)?;
        to.scene.game = save::from_json(&state.game)?;
        to.scene.game.resume(state.moment);
        to.scene.bot = state.bot;
        to.scene.played = state.played;
        to.queued = state.queued;
        Ok(to)
    }

    fn over(&self) -> Option<Value> {
        let g = &self.scene.game;
        if g.dead {
            let by = g.slain_by.map_or("the dark".to_owned(), |k| k.named());
            return Some(json!({"win": false, "why": format!("slain by {by} on depth {}", g.depth)}));
        }
        self.scene.done().then(|| json!({"win": true, "why": format!("reached the goal on depth {}", g.depth)}))
    }

    /// Plays one frame, adding what it did to `events`.
    fn frame(&mut self, events: &mut Vec<Value>) {
        let was = Before::of(&self.scene.game);
        match self.queued.pop() {
            Some(input) => {
                let bot = self.scene.bot.take();
                self.scene.script = Some(vec![input]);
                let played = std::mem::take(&mut self.scene.played);
                self.scene.step();
                self.scene.played += played;
                self.scene.script = None;
                self.scene.bot = bot;
            }
            None => self.scene.step(),
        }
        let g = &self.scene.game;
        let t = self.scene.played as f32 * FRAME;
        let mut add = |kind: &str, weight: u8, text: String| {
            events.push(json!({"t": t, "kind": kind, "weight": weight, "text": text}));
        };
        let max = g.actors[0].max_hp.max(1);
        if g.depth != was.depth {
            add("depth", 1, format!("came to depth {}", g.depth));
        }
        if g.hits_taken > was.hits {
            let lost = (was.hp - g.actors[0].hp).max(0);
            let share = lost as f32 / max as f32;
            let weight = if share >= 0.3 { 2 } else { u8::from(share >= 0.15) };
            add("hit", weight, format!("hit for {lost} of {max}"));
        }
        if g.potions_drunk > was.drunk {
            add("potion", 1, format!("drinks a potion, {} left", g.potions));
        }
        if g.flare_ready > was.flare_ready {
            add("flare", 1, "raises the flare".to_owned());
        }
        if g.kills > was.kills {
            add("kill", 0, "a kill".to_owned());
        }
        if g.level > was.level {
            add("level", 1, format!("grows to level {}", g.level));
        }
        for m in &g.milestones[was.milestones.min(g.milestones.len())..] {
            add("story", 3, format!("story: {}", m.id()));
        }
        for m in g.messages.iter().filter(|m| m.age <= 0.0) {
            add("message", 0, m.text.clone());
        }
    }

    fn look(&self) -> Value {
        let g = &self.scene.game;
        let me = &g.actors[0];
        let near = g.actors[1..]
            .iter()
            .filter(|a| a.alive && a.alert && !a.quiet() && (a.pos - me.pos).abs().max_element() <= NEAR)
            .count();
        json!({
            "health": if g.dead { 0.0 } else { (me.hp as f32 / me.max_hp.max(1) as f32).clamp(0.0, 1.0) },
            "near": near, "depth": g.depth, "level": g.level, "potions": g.potions, "gold": g.gold, "kills": g.kills,
        })
    }

    fn step(&mut self, frames: usize) -> Value {
        let mut events = Vec::new();
        for _ in 0..frames {
            if self.over().is_some() {
                break;
            }
            self.frame(&mut events);
        }
        self.stand(events)
    }

    /// Where things stand, with what has just happened.
    fn stand(&self, events: Vec<Value>) -> Value {
        json!({
            "now": self.scene.played, "over": self.over(), "look": self.look(), "events": events,
            "text": self.scene.game.status(),
        })
    }
}

/// Answers one request.
fn answer(session: &mut Option<Session>, line: &str) -> Result<Value, String> {
    let request: Request = serde_json::from_str(line).map_err(|e| format!("Not a request: {e}"))?;
    match request {
        Request::Open(flags) => *session = Some(Session::open(&flags)?),
        Request::Load(state) => *session = Some(Session::load(*state)?),
        other => {
            let s = session.as_mut().ok_or("No run is open")?;
            match other {
                Request::Step(frames) => return Ok(s.step(frames)),
                Request::Save => return serde_json::to_value(s.save()).map_err(|e| e.to_string()),
                Request::Play(script) => {
                    s.queued = scene::parse_script(&script);
                    s.queued.reverse();
                }
                Request::Bot(name) => {
                    s.scene.bot = if name == "none" { None } else { Some(Bot::parse(&name, &s.scene.game)?) };
                }
                Request::Look | Request::Open(_) | Request::Load(_) => {}
            }
        }
    }
    Ok(session.as_ref().ok_or("No run is open")?.stand(Vec::new()))
}

/// `--serve`: answers requests until there are no more.
pub fn run() -> i32 {
    let mut session = None;
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return 1 };
        if line.trim().is_empty() {
            continue;
        }
        let reply = answer(&mut session, &line).unwrap_or_else(|why| json!({"error": why}));
        if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
            return 1;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(s: &mut Option<Session>, request: Value) -> Value {
        answer(s, &request.to_string()).unwrap()
    }

    #[test]
    fn a_run_goes_on_from_a_save_as_it_would_have() {
        for (seed, scene) in (1..=6).flat_map(|seed| {
            ["--bot clear", "--kit warden --warden --bot clear-all:skilled", "--kit caverns --bot explore"]
                .map(|scene| (seed, scene))
        }) {
            let flags = format!("--seed {seed} {scene}");
            let mut s = None;
            ask(&mut s, json!({"open": flags}));
            for part in 1..=5 {
                ask(&mut s, json!({"step": 370}));
                let kept = ask(&mut s, json!("save"));
                let first = ask(&mut s, json!({"step": 900}));
                ask(&mut s, json!({"load": kept}));
                assert_eq!(ask(&mut s, json!({"step": 900})), first, "{flags}, save {part}");
            }
        }
    }

    #[test]
    fn inputs_from_outside_take_the_bots_place_and_then_give_it_back() {
        let mut s = None;
        ask(&mut s, json!({"open": "--seed 3 --kit crypt --clear --bot dive"}));
        ask(&mut s, json!({"play": ".:30"}));
        let at = s.as_ref().unwrap().scene.game.actors[0].pos;
        assert_eq!(ask(&mut s, json!({"step": 30}))["now"], 30);
        assert_eq!(s.as_ref().unwrap().scene.game.actors[0].pos, at, "it stood still as told");
        ask(&mut s, json!({"step": 120}));
        assert_ne!(s.as_ref().unwrap().scene.game.actors[0].pos, at, "the bot walks on");
    }

    #[test]
    fn what_cannot_be_done_is_said() {
        let mut s = None;
        for bad in [r#"{"step": 1}"#, r#"{"open": "--kit nonsuch"}"#, "what", r#"{"bot": "lazy"}"#] {
            assert!(answer(&mut s, bad).is_err(), "{bad}");
        }
    }
}
