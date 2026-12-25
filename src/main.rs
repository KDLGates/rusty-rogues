mod abilities;
mod ambient;
mod audio;
mod bounty;
mod checkpoint;
#[cfg(test)]
mod checkpoint_tests;
mod class;
mod content;
mod curio;
mod fov;
mod game;
mod gamepad;
mod journal;
mod lore;
mod map;
mod menu;
mod notebook;
mod post;
mod profile;
mod records;
mod render;
mod restore;
mod rng;
mod save;
mod sound_file;
mod sounds;
mod talk;
mod tileset;
mod townsfolk;
mod ui;
mod vow;
mod voxel;

use macroquad::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn conf() -> Conf {
    Conf {
        window_title: lore::GAME_NAME.to_owned(),
        window_width: 1280,
        window_height: 800,
        window_resizable: true,
        ..Default::default()
    }
}

/// Value following `flag` on the command line, e.g. `--seed 42`.
fn arg_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

/// Parses a `--play` script into one `Input` per frame: tokens like `s:20 sd:30 .:15 q:1`, each some of `wasd`
/// (held for the whole token) or `q` (quaff), `f` (flare), `e` (stairs) (pressed on the token's first frame) or `.`
/// (nothing), then `:` and a number of frames at 60 a second.
fn parse_script(script: &str) -> Vec<game::Input> {
    let mut frames = Vec::new();
    for token in script.split([' ', ',']).filter(|t| !t.is_empty()) {
        let (keys, count) = token.split_once(':').unwrap_or((token, "1"));
        let count: usize = count.parse().unwrap_or(1);
        let mut input = game::Input::default();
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
        let held = game::Input { quaff: false, flare: false, descend: false, ..input };
        for n in 0..count {
            frames.push(if n == 0 { input } else { held });
        }
    }
    frames
}

/// Flags that set up a particular scene. They start straight in a new run rather
/// than at the title screen with any saved run.
const SCENE_FLAGS: [&str; 23] = [
    "--depth",
    "--play",
    "--kit",
    "--warden",
    "--fall",
    "--closet",
    "--lake",
    "--shock",
    "--at",
    "--belfry",
    "--talk",
    "--shop",
    "--fund",
    "--menu",
    "--die",
    "--page",
    "--flare",
    "--secret",
    "--curios",
    "--slag",
    "--brood",
    "--brazier",
    "--embers",
];

fn save_screenshot(path: &str) {
    let mut img = get_screen_data();
    // The framebuffer's alpha isn't meaningful; make the PNG fully opaque.
    for px in img.bytes.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    img.export_png(path);
}

#[macroquad::main(conf)]
async fn main() {
    if std::env::args().any(|a| a == "--export-tileset") {
        tileset::save_png(&tileset::Tileset::load().image, "tileset.png");
        println!("Wrote tileset.png (copy it to assets/tileset.png to customize)");
        return;
    }

    let mut tiles = tileset::Tileset::load();
    let mut audio = audio::Audio::load().await;
    println!("{}", audio.describe());
    let seed = arg_value("--seed")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1));
    println!("seed: {seed}");
    let mut game = game::Game::new(seed);
    // `--screenshot <path>`: render for a moment, save a frame, and exit. It never
    // writes or deletes a save, and loads one only if `--save` names it.
    let auto_shot = arg_value("--screenshot");
    // `--save <path>`: keep the run there instead of the per-user data directory.
    let save_path = arg_value("--save");
    let scene =
        SCENE_FLAGS.iter().any(|f| std::env::args().any(|a| a == *f)) || (auto_shot.is_some() && save_path.is_none());
    let saves = save::SaveFile::new(save_path.clone());
    // `--kit` and `--play` are for trying a fight, not for keeping: it leaves the save and the profile alone unless
    // `--save` names a place for the run.
    let kit_run = arg_value("--kit").is_some() || arg_value("--play").is_some();
    let can_save = auto_shot.is_none() && (!kit_run || save_path.is_some());
    // `--profile <path>`: keep the profile (run history, records) there instead of beside the
    // save. Screenshots read it but never write it.
    let profile_file = profile::ProfileFile::new(arg_value("--profile"));
    let mut profile = profile_file.load();
    let save_profile = |profile: &profile::Profile| {
        if can_save
            && !kit_run
            && let Err(e) = profile_file.write(profile)
        {
            eprintln!("Couldn't save the profile: {e}");
        }
    };
    // Edric's records live in the profile; the run works on a copy of them.
    game.records = profile.records.clone();
    // `--depth <n>`: start n levels below town, handy for checking the generators.
    let depth: i32 = arg_value("--depth").and_then(|s| s.parse().ok()).unwrap_or(0);
    for _ in 0..depth {
        game.descend();
    }
    // `--kit <name>`: a typical character for a point in a run (see `checkpoint::ALL`), standing at its
    // depth. Other scene flags then act from there, e.g. `--kit late --warden` or `--kit mid --closet`.
    if let Some(name) = arg_value("--kit") {
        match checkpoint::by_name(&name) {
            Some(at) => game.start_at(at),
            None => {
                eprintln!("No kit called {name:?}; the kits are: {}", checkpoint::names());
                std::process::exit(2);
            }
        }
    }
    // What Hollowmere has been given lives in the profile, not the run.
    game.set_fund(profile.fund.clone());
    // `--restored <names|all>`: Hollowmere restored as far as the named pieces (lanterns,
    // winch, banners, stair), for a screenshot.
    if auto_shot.is_some()
        && let Some(names) = arg_value("--restored")
    {
        game.set_fund(restore::Fund::from_names(&names));
    }
    // `--warden`: stand in the Warden's hall, a few paces from the Warden.
    // Without a `--kit`, as a clearing player meets it (level 4, tier 2 gear), not as a level 1 character.
    if std::env::args().any(|a| a == "--warden") {
        if !kit_run {
            game.start_at(checkpoint::by_name("warden").expect("the warden checkpoint"));
        }
        game.meet_boss();
    }
    // `--fall <secs>`: lay the Warden to rest and hold the scene that many seconds later.
    // With `--take`, then step onto the clapper and hold that moment instead.
    let fall: Option<f32> = arg_value("--fall").and_then(|s| s.parse().ok());
    if let Some(secs) = fall {
        game.meet_boss();
        game.lay_boss_to_rest();
        let step = 1.0 / 60.0;
        for _ in 0..(secs / step).round() as u32 {
            game.update(step, &game::Input::default());
        }
        if std::env::args().any(|a| a == "--take") {
            game.take_relic_for_screenshot();
            for _ in 0..20 {
                game.update(step, &game::Input::default());
            }
        }
    }
    // `--slag <secs>` / `--brood <secs>`: face a slagspitter or a hollow-mother 5 paces off
    // and hold the scene that many seconds after its first lob or sac.
    let deep: Option<(game::Kind, f32)> = [("--slag", game::Kind::Slagspitter), ("--brood", game::Kind::HollowMother)]
        .into_iter()
        .find_map(|(flag, kind)| arg_value(flag).and_then(|s| s.parse().ok()).map(|secs| (kind, secs)));
    if let Some((kind, secs)) = deep {
        game.face_deep_monster(kind);
        let step = 1.0 / 60.0;
        for _ in 0..(secs / step).round() as u32 {
            game.update(step, &game::Input::default());
        }
    }
    // `--closet`: stand in the mouth of the first monster closet below.
    if std::env::args().any(|a| a == "--closet") {
        game.peek_into_closet();
    }
    // `--brazier [lit] [--far]`: stand beside the first brazier below (or `--far`, in its sight a few
    // tiles off), cold or with every one on the level lit.
    if std::env::args().any(|a| a == "--brazier") {
        game.peek_at_brazier(arg_value("--brazier").as_deref() == Some("lit"), std::env::args().any(|a| a == "--far"));
    }
    // `--embers`: stand beside the Black Hollows' nearest ember crack.
    if std::env::args().any(|a| a == "--embers") {
        game.peek_at_embers();
    }
    // `--flare`: surround the lamplighter with monsters, raise the lamp flare and hold the burst.
    let flare = std::env::args().any(|a| a == "--flare");
    if flare {
        game.stage_flare();
    }
    // `--secret [hits]`: stand before the first cracked wall below, struck that many times.
    if std::env::args().any(|a| a == "--secret") {
        game.peek_at_secret(arg_value("--secret").and_then(|s| s.parse().ok()).unwrap_or(0));
    }
    // `--curios`: carry a full pouch of curios, with another lying underfoot.
    if std::env::args().any(|a| a == "--curios") {
        game.show_curios();
    }
    // `--haunt <n>`: stand in the middle of the nth creature's haunt on this level.
    if let Some(n) = arg_value("--haunt").and_then(|s| s.parse().ok()) {
        game.visit_haunt(n);
    }
    // `--page`: stand near the first torn page lying in a shrine below.
    if std::env::args().any(|a| a == "--page") {
        game.peek_at_page();
    }
    // `--door`: stand in front of the first shut door below.
    if std::env::args().any(|a| a == "--door") {
        game.peek_at_door();
    }
    // `--at <x>,<y>`: stand on that tile instead, e.g. by the shop at 11,20.
    if let Some((x, y)) = arg_value("--at").as_deref().and_then(|s| s.split_once(','))
        && let (Ok(x), Ok(y)) = (x.parse(), y.parse())
    {
        game.arrive(macroquad::prelude::ivec2(x, y));
    }
    // `--lake`: stand by the first lake with an eel, time stopped. `--shock` wades
    // out and holds the eel half way through charging its shock.
    let shock_shot = std::env::args().any(|a| a == "--shock");
    let lake_shot = shock_shot || std::env::args().any(|a| a == "--lake");
    if lake_shot {
        game.meet_eel(shock_shot);
    }
    // `--belfry`: climb the bell tower into the belfry.
    if std::env::args().any(|a| a == "--belfry") {
        game.climb_tower();
    }
    // `--talk <n>` / `--shop`: open a conversation with townsperson n, or Mara's shop.
    if let Some(who) = arg_value("--talk").and_then(|s| s.parse().ok()) {
        game.open_talk(who, false);
    }
    if std::env::args().any(|a| a == "--shop") {
        game.open_talk(0, true);
    }
    // `--clash <kind>:<stage>`: a monster beside you, at a stage of a fight (see `Game::stage_clash`).
    if let Some(clash) = arg_value("--clash")
        && let Some((kind, stage)) = clash.split_once(':')
    {
        game.stage_clash(kind, stage);
    }
    // `--gear <weapon>,<armor>`: wear those tiers from Mara's shop (0 is the starting kit).
    if let Some((w, a)) = arg_value("--gear").as_deref().and_then(|s| s.split_once(','))
        && let (Ok(w), Ok(a)) = (w.parse(), a.parse())
    {
        game.weapon = w;
        game.armor = a;
    }
    // `--drink`: hold the player a moment into drinking a potion.
    let drinking = std::env::args().any(|a| a == "--drink");
    if drinking {
        game.drink_for_screenshot();
        for _ in 0..24 {
            game.update(1.0 / 60.0, &game::Input::default());
        }
    }
    // `--fund`: open the window for giving to Hollowmere's restoration.
    if std::env::args().any(|a| a == "--fund") {
        game.open_fund();
    }
    // `--flat`: start with the miniature lens off. `--outline`: draw figures with their dark
    // outline, as the Outlines option does.
    let mut settings = menu::Settings {
        tilt_shift: !std::env::args().any(|a| a == "--flat"),
        outlines: std::env::args().any(|a| a == "--outline"),
        // `--text N`: the interface size, an index into `ui::SIZES` (0 normal, 1 large, 2 huge).
        text_size: arg_value("--text").and_then(|s| s.parse().ok()).unwrap_or(ui::DEFAULT_SIZE),
        ..Default::default()
    };
    // `--time <secs>`: set the clock, to catch a moment of the ambient motion on a screenshot.
    if let Some(secs) = arg_value("--time").and_then(|s| s.parse().ok()) {
        game.time = secs;
    }
    let mut post = post::Post::new();
    // `--die`: end the run where it stands, with the death card up. `--dying <secs>` holds
    // the death scene that long after the blow instead (slow motion, then the lamp guttering).
    let mut dying_at = arg_value("--dying").and_then(|s| s.parse::<f32>().ok());
    if std::env::args().any(|a| a == "--die") {
        dying_at = dying_at.or(Some(f32::MAX));
    }
    if dying_at.is_some() {
        game.die();
    }
    // `--play <script>`: feed the run these inputs, 60 frames a second whatever the machine's speed, in place of
    // the keyboard (see `parse_script`). The same seed and script always play out the same, so a fight can be
    // judged a few beats at a time: add to the script and run again. With `--screenshot` the frame after the last
    // input is saved; with `--film <dir> [--every N]` a frame every N (default 6) is saved on the way.
    let script = arg_value("--play").map(|s| parse_script(&s));
    let film = arg_value("--film");
    let every: usize = arg_value("--every").and_then(|s| s.parse().ok()).unwrap_or(6);
    let mut played = 0usize;
    let mut menu = menu::Menu::new();
    menu.vows = profile.vows.clone();
    // `--menu <page>`: open the menu at a page (main, class, journal, feats, records, pages, help, controls, options,
    // dev), or
    // the title screen: `title` as for a fresh run, `resume` over a suspended one.
    match arg_value("--menu").as_deref() {
        Some("resume") => menu.show_title(true),
        Some("daily") => menu.show_daily(),
        Some("pages") => menu.show_records(1),
        Some(name) => menu.show(menu::Page::from_name(name).unwrap_or(menu::Page::Main)),
        None => {}
    }
    // An unplayed run waiting behind the title screen, which "New Run" starts as it is.
    let mut fresh = false;
    if !scene {
        // A normal launch opens on the title screen, over the saved run if there is one.
        match saves.load() {
            save::Load::Run(saved) => {
                let records = std::mem::take(&mut game.records);
                game = *saved;
                game.records = records;
                game.set_fund(profile.fund.clone());
                menu.show_title(true);
            }
            save::Load::Discarded(why) => {
                menu.notice = Some(why);
                fresh = true;
                menu.show_title(false);
            }
            save::Load::Nothing => {
                fresh = true;
                menu.show_title(false);
            }
        }
    }
    let save_run = |game: &game::Game| -> Result<(), String> {
        if !can_save {
            return Ok(());
        }
        saves.write(game).map_err(|e| {
            eprintln!("Couldn't save the run: {e}");
            format!("Couldn't save the run: {e}")
        })
    };
    let mut was_dead = game.dead;
    let mut frames = 0;
    // Closing the window saves the run first.
    prevent_quit();

    loop {
        // Clamp so a hitch (e.g. window drag) doesn't fast-forward the simulation.
        let dt = get_frame_time().min(0.05);
        if auto_shot.is_none() {
            gamepad::poll(get_frame_time());
        }
        if menu.open {
            // The game is paused while the menu is up.
            render::draw(&game, &tiles, &settings, &mut post, menu.on_title());
            match menu.frame(&game, &profile, &tiles, &mut settings, tiles.describe(), &audio.describe()) {
                menu::Action::Resume => {}
                action @ (menu::Action::NewRun(_) | menu::Action::NewDaily(_)) => {
                    let (chosen, daily) = match action {
                        menu::Action::NewDaily(chosen) => (chosen, Some(profile::today())),
                        menu::Action::NewRun(chosen) => (chosen, None),
                        _ => unreachable!(),
                    };
                    let class = &class::ALL[chosen];
                    // Vows are open once the bell has rung; the ones sworn are remembered.
                    let vows = if profile.bell_rung { menu.vows.clone() } else { Vec::new() };
                    // A run walked away from is recorded as given up.
                    if !fresh && !game.dead && game.deepest > 0 {
                        profile.record_run(game.run_record(profile::today()));
                    }
                    profile.vows = vows.clone();
                    save_profile(&profile);
                    // An unplayed run is kept if it's already as the class chosen.
                    if !fresh || game.class().id != class.id || daily.is_some() || !vows.is_empty() {
                        game.restart_with(class, game::Setup { daily, vows });
                    }
                    fresh = false;
                    if can_save {
                        saves.delete();
                    }
                }
                menu::Action::SaveAndQuit => {
                    // Back to the title screen, with the run suspended beneath it.
                    menu.show_title(true);
                    menu.notice = save_run(&game).err();
                }
                menu::Action::ReloadSounds => {
                    audio.stop_all();
                    audio = audio::Audio::load().await;
                }
                menu::Action::RegenerateAssets => {
                    tiles = tileset::Tileset::regenerate();
                    if !fresh && !game.dead && game.deepest > 0 {
                        profile.record_run(game.run_record(profile::today()));
                        save_profile(&profile);
                    }
                    game.restart();
                }
                menu::Action::Quit => break,
                menu::Action::None => {}
            }
        } else if game.talk.is_some() {
            // Conversations and the shop pause the game too.
            render::draw(&game, &tiles, &settings, &mut post, false);
            talk::frame(&mut game, &tiles);
        } else {
            if is_key_pressed(KeyCode::Escape) || gamepad::pressed(gamepad::Button::Menu) {
                // After death, Esc brings up the title screen over the ended run.
                if game.dead {
                    menu.show_title(false);
                } else {
                    menu.show(menu::Page::Main);
                }
                menu.sounds.push(sounds::Sfx::MenuConfirm);
            } else if fall.is_none() && deep.is_none() && !lake_shot && !drinking && !flare {
                settings.hotkeys();
                game.hit_feel = settings.screen_shake;
                match &script {
                    Some(frames) => {
                        game.update(1.0 / 60.0, frames.get(played).unwrap_or(&game::Input::default()));
                        played += 1;
                    }
                    None => game.update(dt, &game::Input::read()),
                }
            }
            if let Some(age) = dying_at {
                game.hold_dying(age);
            }
            render::draw(&game, &tiles, &settings, &mut post, false);
        }

        // Hints and feats the run came to, weighed against what this player has seen and done.
        for event in std::mem::take(&mut game.events) {
            match event {
                notebook::Event::Hint(hint) => {
                    if let Some(text) = profile.notebook.notice(hint) {
                        game.show_hint(text);
                    }
                }
                notebook::Event::Feat(feat) => {
                    if profile.notebook.earn(feat) {
                        game.show_feat(feat);
                    }
                }
            }
        }
        if profile.notebook.take_dirty() {
            save_profile(&profile);
        }

        // Death ends the run for good; arriving somewhere new saves it.
        if game.dead && !was_dead && can_save {
            saves.delete();
        }
        if game.dead && !was_dead && !fresh {
            profile.record_run(game.run_record(profile::today()));
            save_profile(&profile);
        }
        was_dead = game.dead;
        // What was given to Hollowmere stays given, so it goes to the profile at once.
        if std::mem::take(&mut game.fund_changed) {
            profile.fund = game.fund.clone();
            save_profile(&profile);
        }
        // Edric's records are kept in the profile; the run works on a copy, written back as it changes.
        if game.records.take_dirty() {
            profile.records = game.records.clone();
            save_profile(&profile);
        }
        // Ringing the great bell opens the vows, for this run and every one after.
        if game.has(townsfolk::Milestone::BellRung) && profile.note_bell() {
            save_profile(&profile);
        }
        if std::mem::take(&mut game.checkpoint) && !fresh && !game.dead {
            let _ = save_run(&game);
        }
        if is_quit_requested() {
            if !fresh && !game.dead {
                let _ = save_run(&game);
            }
            break;
        }

        for sfx in menu.sounds.drain(..) {
            audio.play(sfx, 1.0, &settings);
        }
        for (sfx, gain) in game.sounds.drain(..) {
            audio.play(sfx, gain, &settings);
        }
        audio.update(&game.ambience(), &settings, get_frame_time());

        frames += 1;
        if let Some(frames_of_script) = &script {
            if let Some(dir) = &film
                && played.is_multiple_of(every)
                && played <= frames_of_script.len()
            {
                let _ = std::fs::create_dir_all(dir);
                save_screenshot(&format!("{dir}/f{played:04}.png"));
                println!("{played:4}: {}", game.status());
            }
            if let Some(path) = &auto_shot
                && played > frames_of_script.len() + 1
            {
                save_screenshot(path);
                break;
            }
            if film.is_some() && auto_shot.is_none() && played > frames_of_script.len() {
                break;
            }
        } else if let Some(path) = &auto_shot
            && frames == 90
        {
            save_screenshot(path);
            break;
        }
        if is_key_pressed(KeyCode::F12) {
            let path = format!("screenshot-{}.png", game.time as u32);
            save_screenshot(&path);
            println!("Saved {path}");
        }
        next_frame().await;
    }
    // Before the thread-locals are torn down at exit; see `gamepad::close`.
    gamepad::close();
}
