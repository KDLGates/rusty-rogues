//! Setting up a scene from command-line flags, and stepping it, with no window.
//!
//! `main.rs` (one interactive run, or one scene in a window) and `batch.rs` (many scenes in one process, with or
//! without a window) share this, so a flag means the same thing everywhere. Nothing here may call macroquad input,
//! window or drawing functions: a headless batch runs it without a window.

use crate::game::{Game, Input, Kind};
use crate::{checkpoint, menu, oil, profile, restore};

/// Seconds per simulated frame in a scripted run: 60 a second whatever the machine's speed.
pub const FRAME: f32 = 1.0 / 60.0;

/// Frames a scene with no `--play` script is held for before it is captured.
pub const HOLD: usize = 90;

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
}

impl Scene {
    /// How many frames the scene plays: the script's length, or `--hold` (default `HOLD`) with no script. A frozen
    /// scene plays none.
    pub fn length(&self, args: &Args) -> usize {
        match (&self.script, self.frozen) {
            (_, true) => 0,
            (Some(script), _) => script.len(),
            (None, _) => args.number("--hold").unwrap_or(HOLD),
        }
    }

    /// Plays one frame: the script's next input (nothing past its end), the death scene's hold, and the bookkeeping
    /// the window's loop would do with what the run raised, so a long run doesn't pile it up.
    pub fn step(&mut self) {
        if !self.frozen {
            self.game.hit_feel = self.settings.screen_shake;
            let input = self.script.as_ref().and_then(|s| s.get(self.played)).copied().unwrap_or_default();
            self.game.update(FRAME, &input);
            self.played += 1;
        }
        if let Some(age) = self.dying_at {
            self.game.hold_dying(age);
        }
        self.game.sounds.clear();
        self.game.events.clear();
    }

    /// One line on where the run stands, for a batch's report.
    pub fn result(&self) -> String {
        let g = &self.game;
        let end = match (g.dead, g.slain_by) {
            (true, Some(by)) => format!("dead by {}", by.named()),
            (true, None) => "dead".to_owned(),
            _ => "alive".to_owned(),
        };
        format!("{end}, depth {} (deepest {}), level {}, {}", g.depth, g.deepest, g.level, g.status())
    }
}

/// Sets up the scene `args` describe, on `seed`, reading what Hollowmere has been given and Edric's records from
/// `profile`. Errs with a message for a flag it can't honour.
pub fn build(args: &Args, profile: &profile::Profile, seed: u64) -> Result<Scene, String> {
    let mut game = Game::new(seed);
    // Edric's records live in the profile; the run works on a copy of them.
    game.records = profile.records.clone();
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
    // winch, banners, stair), for a screenshot.
    if args.has("--screenshot")
        && let Some(names) = args.value("--restored")
    {
        game.set_fund(restore::Fund::from_names(&names));
    }
    // `--warden`: stand in the Warden's hall, a few paces from the Warden.
    // Without a `--kit`, as a clearing player meets it (level 4, tier 2 gear), not as a level 1 character.
    if args.has("--warden") {
        if !kit_run {
            game.start_at(checkpoint::by_name("warden").expect("the warden checkpoint"));
        }
        game.meet_boss();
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
    // `--closet`: stand in the mouth of the first monster closet below.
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
    // `--oil <name>`: with that oil (ember, frost, storm or grave) in the lamp.
    if let Some(id) = args.value("--oil").as_deref().and_then(oil::OilId::named) {
        game.oil = Some(id);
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
    // `--curios`: carry a full pouch of curios, with another lying underfoot.
    if args.has("--curios") {
        game.show_curios();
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
        && let (Ok(x), Ok(y)) = (x.parse(), y.parse())
    {
        game.arrive(macroquad::prelude::ivec2(x, y));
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
    // `--talk <n>` / `--shop`: open a conversation with townsperson n, or Mara's shop.
    if let Some(who) = args.number("--talk") {
        game.open_talk(who, false);
    }
    if args.has("--shop") {
        game.open_talk(0, true);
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
    // `--flat`: start with the miniature lens off. `--outline`: draw figures with their dark
    // outline, as the Outlines option does.
    let settings =
        menu::Settings { tilt_shift: !args.has("--flat"), outlines: args.has("--outline"), ..Default::default() };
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
    Ok(Scene { game, settings, script, frozen, dying_at, played: 0 })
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

    #[test]
    fn an_unknown_kit_is_an_error_not_an_exit() {
        let args = Args::parse("--kit nonsuch");
        assert!(build(&args, &profile::Profile::default(), 1).is_err());
    }
}
