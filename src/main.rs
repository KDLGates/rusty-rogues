mod audio;
mod class;
mod fov;
mod game;
mod journal;
mod lore;
mod map;
mod menu;
mod notebook;
mod post;
mod render;
mod rng;
mod save;
mod sound_file;
mod sounds;
mod talk;
mod tileset;
mod townsfolk;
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

/// Flags that set up a particular scene. They start straight in a new run rather
/// than at the title screen with any saved run.
const SCENE_FLAGS: [&str; 10] =
    ["--depth", "--warden", "--fall", "--closet", "--at", "--belfry", "--talk", "--shop", "--menu", "--die"];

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
    let saves = save::SaveFile::new(save_path);
    // `--notebook <path>`: keep the hints seen and feats earned there. Screenshots read it
    // if named and never write it.
    let notebook_file = notebook::NotebookFile::new(arg_value("--notebook"));
    let mut notebook = if auto_shot.is_some() && arg_value("--notebook").is_none() {
        notebook::Notebook::default()
    } else {
        notebook_file.load()
    };
    let can_save = auto_shot.is_none();
    // `--depth <n>`: start n levels below town, handy for checking the generators.
    let depth: i32 = arg_value("--depth").and_then(|s| s.parse().ok()).unwrap_or(0);
    for _ in 0..depth {
        game.descend();
    }
    // `--warden`: stand in the Warden's hall, a few paces from the Warden.
    if std::env::args().any(|a| a == "--warden") {
        game.meet_warden();
    }
    // `--fall <secs>`: lay the Warden to rest and hold the scene that many seconds later.
    // With `--take`, then step onto the clapper and hold that moment instead.
    let fall: Option<f32> = arg_value("--fall").and_then(|s| s.parse().ok());
    if let Some(secs) = fall {
        game.meet_warden();
        game.lay_warden_to_rest();
        let step = 1.0 / 60.0;
        for _ in 0..(secs / step).round() as u32 {
            game.update(step, &game::Input::default());
        }
        if std::env::args().any(|a| a == "--take") {
            game.take_clapper_for_screenshot();
            for _ in 0..20 {
                game.update(step, &game::Input::default());
            }
        }
    }
    // `--closet`: stand in the mouth of the first monster closet below.
    if std::env::args().any(|a| a == "--closet") {
        game.peek_into_closet();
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
    // `--flat`: start with the miniature lens off.
    let mut settings = menu::Settings { tilt_shift: !std::env::args().any(|a| a == "--flat"), ..Default::default() };
    let mut post = post::Post::new();
    // `--die`: end the run where it stands.
    if std::env::args().any(|a| a == "--die") {
        game.die();
    }
    let mut menu = menu::Menu::new();
    // `--menu <page>`: open the menu at a page (main, class, journal, feats, help, controls, options, dev), or
    // the title screen: `title` as for a fresh run, `resume` over a suspended one.
    match arg_value("--menu").as_deref() {
        Some("resume") => menu.show_title(true),
        Some(name) => menu.show(menu::Page::from_name(name).unwrap_or(menu::Page::Main)),
        None => {}
    }
    // An unplayed run waiting behind the title screen, which "New Run" starts as it is.
    let mut fresh = false;
    if !scene {
        // A normal launch opens on the title screen, over the saved run if there is one.
        match saves.load() {
            save::Load::Run(saved) => {
                game = *saved;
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
        if menu.open {
            // The game is paused while the menu is up.
            render::draw(&game, &tiles, &settings, &mut post, menu.on_title());
            match menu.frame(&game, &tiles, &mut settings, &notebook, tiles.describe(), &audio.describe()) {
                menu::Action::Resume => {}
                menu::Action::NewRun(chosen) => {
                    // An unplayed run is kept if it's already as the class chosen.
                    let class = &class::ALL[chosen];
                    if !fresh || game.class().id != class.id {
                        game.restart_as(class);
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
            if is_key_pressed(KeyCode::Escape) {
                // After death, Esc brings up the title screen over the ended run.
                if game.dead {
                    menu.show_title(false);
                } else {
                    menu.show(menu::Page::Main);
                }
                menu.sounds.push(sounds::Sfx::MenuConfirm);
            } else if fall.is_none() {
                settings.hotkeys();
                game.update(dt, &game::Input::read());
            }
            render::draw(&game, &tiles, &settings, &mut post, false);
        }

        // Hints and feats the run came to, weighed against what this player has seen and done.
        for event in std::mem::take(&mut game.events) {
            match event {
                notebook::Event::Hint(hint) => {
                    if let Some(text) = notebook.notice(hint) {
                        game.show_hint(text);
                    }
                }
                notebook::Event::Feat(feat) => {
                    if notebook.earn(feat) {
                        game.show_feat(feat);
                    }
                }
            }
        }
        if notebook.take_dirty()
            && can_save
            && let Err(e) = notebook_file.write(&notebook)
        {
            eprintln!("Couldn't save the notebook: {e}");
        }

        // Death ends the run for good; arriving somewhere new saves it.
        if game.dead && !was_dead && can_save {
            saves.delete();
        }
        was_dead = game.dead;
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
        if let Some(path) = &auto_shot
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
}
