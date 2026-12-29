mod abilities;
mod ambient;
mod audio;
mod batch;
mod bot;
mod bounty;
mod checkpoint;
#[cfg(test)]
mod checkpoint_tests;
mod class;
mod conductor;
mod content;
mod curio;
mod deeds;
mod door;
mod figure;
mod fov;
mod game;
mod gamepad;
mod journal;
mod loadout;
mod lore;
mod map;
mod masonry;
mod menu;
mod music;
mod night;
mod notebook;
mod oil;
mod post;
mod profile;
mod records;
mod render;
mod restore;
mod rng;
mod save;
mod scene;
mod sculpt;
mod serve;
mod settings_file;
mod slots;
mod sound_file;
mod sounds;
mod start;
mod synth;
mod talk;
mod tileset;
mod townsfolk;
mod ui;
mod vow;
mod voxel;

use macroquad::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// The options the player left, for a launch that plays in the window. Screenshots and batches
/// start from the defaults, so what they draw doesn't depend on the machine.
fn kept_settings() -> Option<menu::Settings> {
    let args = scene::Args::from_env();
    let played = !["--screenshot", "--batch", "--export-tileset"].iter().any(|f| args.has(f));
    played.then(|| settings_file::load(&settings_file::path()))
}

fn conf() -> Conf {
    let (window_width, window_height) = menu::WINDOW_SIZE;
    Conf {
        window_title: lore::GAME_NAME.to_owned(),
        window_width,
        window_height,
        window_resizable: true,
        fullscreen: kept_settings().is_some_and(|s| s.fullscreen),
        ..Default::default()
    }
}

/// Value following `flag` on the command line, e.g. `--seed 42`.
fn arg_value(flag: &str) -> Option<String> {
    scene::Args::from_env().value(flag)
}

/// Flags that set up a particular scene. They start straight in a new run rather
/// than at the title screen with any saved run.
const SCENE_FLAGS: &[&str] = &[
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
    "--chest",
    "--stair",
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

/// Puts the run saved in a profile in play beneath the title screen, or leaves `game`, a fresh
/// one, there. Returns whether what's there is unplayed.
fn open_run(
    file: &save::SaveFile,
    profile: &profile::Profile,
    game: &mut game::Game,
    notice: &mut Option<String>,
) -> bool {
    match file.load() {
        save::Load::Run(saved) => {
            let records = std::mem::take(&mut game.records);
            *game = *saved;
            game.records = records;
            game.set_fund(profile.fund.clone());
            game.set_bell(profile.bell_rung);
            false
        }
        save::Load::Discarded(why) => {
            *notice = Some(why);
            true
        }
        save::Load::Nothing => true,
    }
}

fn main() {
    let args = scene::Args::from_env();
    // `--serve`: a run driven from outside, a request at a time, with no window (see `serve`).
    if args.has("--serve") {
        std::process::exit(serve::run());
    }
    // `--headless`: scenes are played and reported with no window at all (see `batch`).
    if args.has("--headless") {
        std::process::exit(batch::headless(&args));
    }
    macroquad::Window::from_config(conf(), window_main());
}

async fn window_main() {
    if std::env::args().any(|a| a == "--export-tileset") {
        tileset::save_png(&tileset::Tileset::load().image, "tileset.png");
        println!("Wrote tileset.png (copy it to assets/tileset.png to customize)");
        return;
    }

    let mut tiles = tileset::Tileset::load();
    let portraits = talk::Portraits::load();
    // `--batch <file>`: every scene in the file, played one after another in this window (see `batch`).
    if let Some(_file) = arg_value("--batch") {
        let code = batch::windowed(&scene::Args::from_env(), &tiles).await;
        std::process::exit(code);
    }
    let mut audio = audio::Audio::load().await;
    let mut music = music::Music::default();
    println!("{}", audio.describe());
    let seed = arg_value("--seed")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1));
    println!("seed: {seed}");
    // `--screenshot <path>`: render for a moment, save a frame, and exit. It never
    // writes or deletes a save, and loads one only if `--save` names it.
    let auto_shot = arg_value("--screenshot");
    // `--save <path>`: keep the run there instead of the per-user data directory.
    let save_path = arg_value("--save");
    let scene = SCENE_FLAGS.iter().chain(scene::SETUP_FLAGS).any(|f| std::env::args().any(|a| a == *f))
        || (auto_shot.is_some() && save_path.is_none());
    // Three profiles, each a run and what is kept between runs. `--save` and `--profile` name the first one's files.
    let slots = slots::Slots::new(save_path.clone(), arg_value("--profile"));
    let mut slot = slots.last();
    // `--kit`, `--play` and a stated setup are for trying a fight, not for keeping: the run leaves the save and the profile alone unless
    // `--save` names a place for the run.
    let kit_run = arg_value("--kit").is_some()
        || arg_value("--play").is_some()
        || scene::SETUP_FLAGS.iter().any(|f| std::env::args().any(|a| a == *f));
    let can_save = auto_shot.is_none() && (!kit_run || save_path.is_some());
    // `--profile <path>`: keep the profile (run history, records) there instead of beside the
    // save. Screenshots read it but never write it.
    let mut profile = slots.profile(slot).load();
    let writes_profile = can_save && !kit_run;
    let save_profile = |slot: usize, profile: &profile::Profile| {
        if writes_profile && let Err(e) = slots.profile(slot).write(profile) {
            eprintln!("Couldn't save the profile: {e}");
        }
    };
    let args = scene::Args::from_env();
    // `--depth`, `--kit`, `--warden` and the other scene flags set the run up (see `scene::build`).
    let scene::Scene { mut game, mut settings, script, mut bot, frozen, dying_at, .. } =
        scene::build(&args, &profile, seed).unwrap_or_else(|why| {
            eprintln!("{why}");
            std::process::exit(2);
        });
    // The options as they were left, under whatever view flags this launch was given. A change is
    // written back, unless a flag is standing in for one of them.
    let mut kept = kept_settings();
    if let Some(left) = &kept {
        settings = left.clone();
        scene::apply_view_flags(&args, &mut settings);
    }
    if scene::VIEW_FLAGS.iter().any(|f| args.has(f)) {
        kept = None;
    }
    let mut post = post::Post::new();
    // `--play <script>`: feed the run these inputs, 60 frames a second whatever the machine's speed, in place of
    // the keyboard (see `parse_script`). The same seed and script always play out the same, so a fight can be
    // judged a few beats at a time: add to the script and run again. With `--screenshot` the frame after the last
    // input is saved; with `--film <dir> [--every N]` a frame every N (default 6) is saved on the way.
    let film = arg_value("--film");
    let every: usize = arg_value("--every").and_then(|s| s.parse().ok()).unwrap_or(6);
    let mut played = 0usize;
    let mut menu = menu::Menu::new();
    menu.vows = profile.vows.clone();
    // `--menu <page>`: open the menu at a page (main, class, journal, trinkets, feats, records, pages, help, controls, options,
    // dev), or
    // the title screen: `title` as for a fresh run, `resume` over a suspended one.
    match arg_value("--menu").as_deref() {
        Some("resume") => {
            menu.set_profiles(slot, slots.cards(slot, &profile, Some(&game)));
            menu.show_title();
        }
        Some(name @ ("title" | "copy" | "delete" | "class" | "act")) => {
            menu.set_profiles(slot, slots.cards(slot, &profile, None));
            menu.show(menu::Page::from_name(name).unwrap_or(menu::Page::Title));
        }
        Some("daily") => menu.show_daily(),
        Some("pages") => menu.show_records(1),
        Some(name) => menu.show(menu::Page::from_name(name).unwrap_or(menu::Page::Main)),
        None => {}
    }
    // An unplayed run waiting behind the title screen, which "New Run" starts as it is.
    let mut fresh = false;
    if !scene {
        // A normal launch opens on the title screen, over the saved run if there is one.
        fresh = open_run(&slots.save(slot), &profile, &mut game, &mut menu.notice);
        menu.set_profiles(slot, slots.cards(slot, &profile, (!fresh).then_some(&game)));
        menu.show_title();
    }
    let save_run = |slot: usize, game: &game::Game| -> Result<(), String> {
        if !can_save {
            return Ok(());
        }
        slots.save(slot).write(game).map_err(|e| {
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
        // A profile was opened, or emptied: load it, and what lies beneath the title screen with it.
        let mut reopen = false;
        if menu.open {
            // The game is paused while the menu is up.
            render::draw(&game, &tiles, &settings, &mut post, menu.on_title());
            let action =
                ui::in_menu(|| menu.frame(&game, &profile, &tiles, &mut settings, tiles.describe(), &audio.describe()));
            match action {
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
                    save_profile(slot, &profile);
                    // An unplayed run is kept if it's already as the class chosen.
                    if !fresh
                        || game.class().id != class.id
                        || game.start != menu.start.id
                        || daily.is_some()
                        || !vows.is_empty()
                    {
                        game.restart_with(class, game::Setup { start: menu.start, daily, vows });
                    }
                    fresh = false;
                    if can_save {
                        slots.save(slot).delete();
                    }
                }
                menu::Action::OpenProfile(_) | menu::Action::CopyProfile(_) | menu::Action::DeleteProfile
                    if !writes_profile =>
                {
                    menu.notice = Some("Profiles are left alone in a run set up from the command line.".to_string());
                }
                menu::Action::OpenProfile(to) => {
                    // The run left behind is normally saved already; make sure, or stay with it.
                    let left = if fresh || game.dead { Ok(()) } else { save_run(slot, &game) };
                    if let Err(why) = left {
                        menu.notice = Some(why);
                    } else {
                        slot = to;
                        slots.set_last(slot);
                        reopen = true;
                    }
                }
                menu::Action::CopyProfile(to) => {
                    menu.notice = Some(match slots.copy(slot, to) {
                        Ok(()) => format!("Copied to profile {}.", to + 1),
                        Err(e) => format!("Couldn't copy the profile: {e}"),
                    });
                    let run = (!fresh && !game.dead).then_some(&game);
                    menu.set_profiles(slot, slots.cards(slot, &profile, run));
                }
                menu::Action::DeleteProfile => {
                    menu.notice = Some(match slots.delete(slot) {
                        Ok(()) => format!("Profile {} deleted.", slot + 1),
                        Err(e) => format!("Couldn't delete the profile: {e}"),
                    });
                    reopen = true;
                }
                menu::Action::SaveAndQuit => {
                    // Back to the title screen, with the run suspended beneath it.
                    menu.notice = save_run(slot, &game).err();
                    menu.set_profiles(slot, slots.cards(slot, &profile, Some(&game)));
                    menu.show_title();
                }
                menu::Action::DropCurio(id) => game.drop_curio(id),
                menu::Action::ReloadSounds => {
                    audio.stop_all();
                    audio = audio::Audio::load().await;
                }
                menu::Action::RegenerateAssets => {
                    tiles = tileset::Tileset::regenerate();
                    if !fresh && !game.dead && game.deepest > 0 {
                        profile.record_run(game.run_record(profile::today()));
                        save_profile(slot, &profile);
                    }
                    game.restart();
                }
                menu::Action::Quit => break,
                menu::Action::None => {}
            }
        } else if game.talk.is_some() && bot.is_none() {
            // Conversations and the shop pause the game too.
            render::draw(&game, &tiles, &settings, &mut post, false);
            ui::in_menu(|| talk::frame(&mut game, &tiles, &portraits));
        } else {
            if is_key_pressed(KeyCode::Escape) || gamepad::pressed(gamepad::Button::Menu) {
                // After death, Esc brings up the title screen over the ended run.
                if game.dead {
                    menu.set_profiles(slot, slots.cards(slot, &profile, None));
                    menu.show_title();
                } else {
                    menu.show(menu::Page::Main);
                }
                menu.sounds.push(sounds::Sfx::MenuConfirm);
            } else if !game.dead && !frozen && script.is_none() && is_key_pressed(KeyCode::T) {
                menu.show_trinkets();
                menu.sounds.push(sounds::Sfx::MenuConfirm);
            } else if !frozen {
                settings.hotkeys();
                game.hit_feel = settings.screen_shake;
                match (&mut bot, &script) {
                    // `--bot`: watch the bot play, at the pace a scene is simulated (see `Scene::step`).
                    (Some(bot), _) => {
                        game.talk = None;
                        let input = bot.decide(&mut game);
                        game.update(scene::FRAME, &input);
                    }
                    (None, Some(frames)) => {
                        game.update(1.0 / 60.0, frames.get(played).unwrap_or(&game::Input::default()));
                        played += 1;
                    }
                    (None, None) => game.update(dt, &game::Input::read()),
                }
            }
            if let Some(age) = dying_at {
                game.hold_dying(age);
            }
            render::draw(&game, &tiles, &settings, &mut post, false);
        }

        if reopen {
            profile = slots.profile(slot).load();
            game.records = profile.records.clone();
            game.set_fund(profile.fund.clone());
            game.set_bell(profile.bell_rung);
            game.restart_with(class::DEFAULT, game::Setup::default());
            fresh = open_run(&slots.save(slot), &profile, &mut game, &mut menu.notice);
            menu.vows = profile.vows.clone();
            menu.start = start::DEFAULT;
            menu.set_profiles(slot, slots.cards(slot, &profile, (!fresh).then_some(&game)));
            menu.show_title();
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
            save_profile(slot, &profile);
        }

        // Death ends the run for good; arriving somewhere new saves it.
        if game.dead && !was_dead && can_save {
            slots.save(slot).delete();
        }
        if game.dead && !was_dead && !fresh {
            profile.record_run(game.run_record(profile::today()));
            save_profile(slot, &profile);
        }
        was_dead = game.dead;
        // What was given to Hollowmere stays given, so it goes to the profile at once.
        if std::mem::take(&mut game.fund_changed) {
            profile.fund = game.fund.clone();
            save_profile(slot, &profile);
        }
        // Edric's records are kept in the profile; the run works on a copy, written back as it changes.
        if game.records.take_dirty() {
            profile.records = game.records.clone();
            save_profile(slot, &profile);
        }
        // Ringing the great bell opens the vows, for this run and every one after.
        if game.has(townsfolk::Milestone::BellRung) && profile.note_bell() {
            save_profile(slot, &profile);
        }
        if std::mem::take(&mut game.checkpoint) && !fresh && !game.dead {
            let _ = save_run(slot, &game);
        }
        if is_quit_requested() {
            if !fresh && !game.dead {
                let _ = save_run(slot, &game);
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
        // A screenshot is silent, so it needn't wait for the music to be written.
        if auto_shot.is_none() {
            // The title screen has the town's music, whatever run lies beneath it.
            let mood = if menu.on_title() { conductor::Mood::title() } else { game.mood() };
            music.update(&mood, settings.music_level(), get_frame_time()).await;
        }

        if let Some(left) = &mut kept
            && *left != settings
        {
            left.clone_from(&settings);
            if let Err(e) = settings_file::write(&settings_file::path(), left) {
                eprintln!("Couldn't save the settings: {e}");
            }
        }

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
