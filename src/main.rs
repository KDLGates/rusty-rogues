mod audio;
mod fov;
mod game;
mod lore;
mod map;
mod menu;
mod post;
mod render;
mod rng;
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
    // `--flat`: start with the miniature lens off.
    let mut settings = menu::Settings { tilt_shift: !std::env::args().any(|a| a == "--flat"), ..Default::default() };
    let mut post = post::Post::new();
    let mut menu = menu::Menu::new();
    // `--menu <page>`: open the menu at a page (main, help, controls, options).
    if let Some(page) = arg_value("--menu").as_deref().and_then(menu::Page::from_name) {
        menu.show(page);
    }
    // `--screenshot <path>`: render for a moment, save a frame, and exit.
    let auto_shot = arg_value("--screenshot");
    let mut frames = 0;

    loop {
        // Clamp so a hitch (e.g. window drag) doesn't fast-forward the simulation.
        let dt = get_frame_time().min(0.05);
        if menu.open {
            // The game is paused while the menu is up.
            render::draw(&game, &tiles, &settings, &mut post);
            match menu.frame(&mut settings, tiles.describe(), &audio.describe()) {
                menu::Action::NewRun => game.restart(),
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
            render::draw(&game, &tiles, &settings, &mut post);
            talk::frame(&mut game, &tiles);
        } else {
            if is_key_pressed(KeyCode::Escape) {
                menu.show(menu::Page::Main);
                menu.sounds.push(sounds::Sfx::MenuConfirm);
            } else if fall.is_none() && !lake_shot {
                settings.hotkeys();
                game.update(dt, &game::Input::read());
            }
            render::draw(&game, &tiles, &settings, &mut post);
        }

        for sfx in menu.sounds.drain(..) {
            audio.play(sfx, 1.0, &settings);
        }
        for (sfx, gain) in game.sounds.drain(..) {
            audio.play(sfx, gain, &settings);
        }
        audio.update(game.ambience(), &settings, get_frame_time());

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
