//! The development launcher: a small window for starting Rusty Rogues from a kit (a typical character at some
//! depth), a scene, a seed or any other flag, without typing a command line. Build it with the game
//! (`cargo build --release`) and run `rusty-rogues-dev`; the regular game never offers any of this.
//!
//! It starts the game as a separate program, so it stays open and comes back when the game closes, ready for the
//! next try. The kit list is the game's own table (`checkpoint.rs`, included here), so a new checkpoint appears
//! with no change to the launcher. What was last chosen is remembered in `cache/dev-launcher.json`.

// No console flash when double-clicked; the game and cargo open their own.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// The table is data; the launcher uses only part of it.
#[allow(dead_code)]
#[path = "../../checkpoint.rs"]
mod checkpoint;
mod launch;

use launch::{Choices, display};
use macroquad::prelude::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

const BG: Color = Color::new(0.07, 0.06, 0.08, 1.0);
const GOLD: Color = Color::new(0.95, 0.78, 0.4, 1.0);
const BODY: Color = Color::new(0.82, 0.8, 0.78, 1.0);
const DIM: Color = Color::new(0.5, 0.48, 0.47, 1.0);
const GOOD: Color = Color::new(0.55, 0.85, 0.55, 1.0);
const BAD: Color = Color::new(0.95, 0.5, 0.45, 1.0);

fn conf() -> Conf {
    Conf {
        window_title: "Rusty Rogues - Development Launcher".to_owned(),
        window_width: 1000,
        window_height: 680,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Kit,
    Depth,
    Seed,
    Scene,
    Flat,
    Outline,
    Extra,
    Build,
    Launch,
    Regular,
}

const ROWS: [Row; 10] = [
    Row::Kit,
    Row::Depth,
    Row::Seed,
    Row::Scene,
    Row::Flat,
    Row::Outline,
    Row::Extra,
    Row::Build,
    Row::Launch,
    Row::Regular,
];

/// Where the game and its `assets/` are.
struct Places {
    /// Where the game is run from: it finds `assets/` and `cache/` relative to it.
    root: PathBuf,
    /// The built game, beside this program.
    game: PathBuf,
    /// A source checkout is here, so cargo can be asked to build.
    source: bool,
}

fn find_places() -> Places {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let game = dir.join(format!("rusty-rogues{}", std::env::consts::EXE_SUFFIX));
    // From `target/release` up to the checkout, or the folder it was run from, or one a release was unpacked into.
    let root = dir
        .ancestors()
        .take(4)
        .map(Path::to_path_buf)
        .chain(std::env::current_dir().ok())
        .find(|d| d.join("assets").is_dir())
        .unwrap_or(dir);
    let source = root.join("Cargo.toml").is_file() && root.join("src").join("main.rs").is_file();
    Places { root, game, source }
}

fn choices_path(places: &Places) -> PathBuf {
    places.root.join("cache").join("dev-launcher.json")
}

fn load_choices(places: &Places) -> Choices {
    std::fs::read_to_string(choices_path(places)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_choices(places: &Places, choices: &Choices) {
    let path = choices_path(places);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(choices) {
        let _ = std::fs::write(path, text);
    }
}

/// The program and arguments that start the game with `args`.
fn command_for(places: &Places, build_first: bool, args: &[String]) -> (String, Vec<String>) {
    if build_first && places.source {
        let mut all: Vec<String> = ["run", "--bin", "rusty-rogues"].map(String::from).to_vec();
        if !cfg!(debug_assertions) {
            all.push("--release".into());
        }
        all.push("--".into());
        all.extend(args.iter().cloned());
        ("cargo".into(), all)
    } else {
        (places.game.display().to_string(), args.to_vec())
    }
}

fn start(places: &Places, build_first: bool, args: &[String]) -> Result<Child, String> {
    let (program, all) = command_for(places, build_first, args);
    let run = |program: &str, all: &[String]| Command::new(program).args(all).current_dir(&places.root).spawn();
    match run(&program, &all) {
        Ok(child) => Ok(child),
        // No cargo on the path: the built game will do.
        Err(_) if program == "cargo" && places.game.is_file() => {
            run(&places.game.display().to_string(), args).map_err(|e| e.to_string())
        }
        Err(e) if program == "cargo" => {
            Err(format!("Couldn't run cargo ({e}); build the game with `cargo build --release` first."))
        }
        Err(e) => Err(format!("Couldn't start {program}: {e}. Build it with `cargo build --release`.")),
    }
}

/// True on the frame a key goes down, and again while it is held, for editing text.
fn typed(key: KeyCode, held: &mut f32) -> bool {
    if is_key_pressed(key) {
        *held = 0.0;
        return true;
    }
    if is_key_down(key) {
        let before = *held;
        *held += get_frame_time();
        return before > 0.4 && (*held * 30.0) as i32 != (before * 30.0) as i32;
    }
    *held = 0.0;
    false
}

fn save_screenshot(path: &str) {
    let mut img = get_screen_data();
    for px in img.bytes.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    img.export_png(path);
}

fn arg_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn label(row: Row) -> &'static str {
    match row {
        Row::Kit => "Kit",
        Row::Depth => "Depth",
        Row::Seed => "Seed",
        Row::Scene => "Scene",
        Row::Flat => "Lens",
        Row::Outline => "Outlines",
        Row::Extra => "More flags",
        Row::Build => "Build first",
        Row::Launch => "",
        Row::Regular => "",
    }
}

/// The text shown for a row's value, and whether it is in effect.
fn value(row: Row, c: &Choices, places: &Places) -> (String, bool) {
    match row {
        Row::Kit => (
            c.kit().map_or("None (a new run from town)".to_owned(), |k| {
                format!("{}  (depth {}, level {})", k.name, k.depth, k.level)
            }),
            true,
        ),
        Row::Depth if c.kit().is_some() => ("set by the kit".to_owned(), false),
        Row::Depth => (if c.depth == 0 { "Town".to_owned() } else { c.depth.to_string() }, true),
        Row::Seed => (if c.seed.is_empty() { "random".to_owned() } else { c.seed.clone() }, true),
        Row::Scene => (c.scene().label.to_owned(), true),
        Row::Flat => (if c.flat { "flat (tilt-shift off)" } else { "tilt-shift on" }.to_owned(), true),
        Row::Outline => (if c.outline { "on" } else { "off" }.to_owned(), true),
        Row::Extra => (c.extra.clone(), true),
        Row::Build if !places.source => ("no source here: using the built game".to_owned(), false),
        Row::Build => (
            if c.build_first { "yes (cargo run, so it is never stale)" } else { "no (use the built game)" }.to_owned(),
            true,
        ),
        Row::Launch => ("Launch the game with these choices".to_owned(), true),
        Row::Regular => ("Play the regular game (title screen, no options)".to_owned(), true),
    }
}

/// What a row's blurb says under the list when it is selected.
fn hint(row: Row, c: &Choices) -> String {
    match row {
        Row::Kit => c.kit().map_or(
            "Left/Right to pick a typical character for a point in a run (gear, level, potions, curios).".to_owned(),
            |k| k.blurb.to_owned(),
        ),
        Row::Depth => "Left/Right: start that many levels below town. A kit sets its own depth.".to_owned(),
        Row::Seed => "Type digits for a fixed seed, so a level or fight plays out the same each time. Empty is random."
            .to_owned(),
        Row::Scene => "Left/Right: stand somewhere particular instead of the start.".to_owned(),
        Row::Flat => "Left/Right: the miniature lens can also be toggled in the game's options.".to_owned(),
        Row::Outline => "Left/Right: draw figures with their dark outline.".to_owned(),
        Row::Extra => {
            "Any other flags, as on a command line: --play \"s:20 .:15\" --film dir --clash skeleton:windup".to_owned()
        }
        Row::Build => "On: runs `cargo run --release` each time, a moment when nothing changed.".to_owned(),
        Row::Launch | Row::Regular => {
            "Enter to start. Kit and scene runs never write the save or the profile.".to_owned()
        }
    }
}

fn text_row(row: Row) -> bool {
    matches!(row, Row::Seed | Row::Extra)
}

/// Changes a row's value one step, `by` +1 or -1.
fn step(row: Row, c: &mut Choices, by: i32) {
    match row {
        Row::Kit => c.step_kit(by),
        Row::Depth if c.kit().is_none() => c.depth = (c.depth as i32 + by).clamp(0, 30) as u32,
        Row::Scene => c.step_scene(by),
        Row::Flat => c.flat = !c.flat,
        Row::Outline => c.outline = !c.outline,
        Row::Build => c.build_first = !c.build_first,
        _ => {}
    }
}

#[macroquad::main(conf)]
async fn main() {
    let places = find_places();
    let mut choices = load_choices(&places);
    let shot = arg_value("--shot");
    if let Some(kit) = arg_value("--kit") {
        choices.kit = Some(kit);
    }
    let mut row: usize = arg_value("--row").and_then(|s| s.parse().ok()).unwrap_or(0).min(ROWS.len() - 1);
    let mut running: Option<Child> = None;
    let mut status: (String, Color) = (String::new(), BODY);
    let mut held = 0.0f32;
    let mut frames = 0;

    loop {
        clear_background(BG);
        let (w, _h) = (screen_width(), screen_height());

        // The game, if one is running, is the only thing going on.
        if let Some(child) = &mut running
            && let Ok(Some(code)) = child.try_wait()
        {
            running = None;
            status = if code.success() {
                ("The game closed. Pick again and launch.".to_owned(), BODY)
            } else {
                (format!("The game stopped with {code}; any messages are in its window or console."), BAD)
            };
        }
        let idle = running.is_none();

        if idle {
            if is_key_pressed(KeyCode::Escape) {
                break;
            }
            if is_key_pressed(KeyCode::Down) || (is_key_pressed(KeyCode::Tab) && !is_key_down(KeyCode::LeftShift)) {
                row = (row + 1) % ROWS.len();
            }
            if is_key_pressed(KeyCode::Up) || (is_key_pressed(KeyCode::Tab) && is_key_down(KeyCode::LeftShift)) {
                row = (row + ROWS.len() - 1) % ROWS.len();
            }
            let current = ROWS[row];
            if !text_row(current) {
                if is_key_pressed(KeyCode::Right) {
                    step(current, &mut choices, 1);
                }
                if is_key_pressed(KeyCode::Left) {
                    step(current, &mut choices, -1);
                }
            }
            if text_row(current) {
                while let Some(ch) = get_char_pressed() {
                    if ch.is_control() {
                        continue;
                    }
                    match current {
                        Row::Seed if ch.is_ascii_digit() && choices.seed.len() < 19 => choices.seed.push(ch),
                        Row::Extra if choices.extra.len() < 200 => choices.extra.push(ch),
                        _ => {}
                    }
                }
                if typed(KeyCode::Backspace, &mut held) {
                    match current {
                        Row::Seed => {
                            choices.seed.pop();
                        }
                        _ => {
                            choices.extra.pop();
                        }
                    }
                }
            } else {
                while get_char_pressed().is_some() {}
            }
        } else {
            while get_char_pressed().is_some() {}
        }

        // Draw the list, noting where the mouse is.
        draw_text("Rusty Rogues", 40.0, 56.0, 48.0, GOLD);
        draw_text("Development Launcher", 40.0, 88.0, 28.0, BODY);
        let (mx, my) = mouse_position();
        let (left, right) = (is_mouse_button_pressed(MouseButton::Left), is_mouse_button_pressed(MouseButton::Right));
        let mut launch: Option<bool> = None;
        for (i, &r) in ROWS.iter().enumerate() {
            let y = 140.0 + i as f32 * 40.0 + if i >= 8 { 16.0 } else { 0.0 };
            let (text, live) = value(r, &choices, &places);
            let hovered = idle && mx > 30.0 && mx < w - 30.0 && my > y - 28.0 && my < y + 10.0;
            if hovered && (left || right) {
                row = i;
                match r {
                    Row::Launch if left => launch = Some(true),
                    Row::Regular if left => launch = Some(false),
                    r if !text_row(r) => step(r, &mut choices, if right { -1 } else { 1 }),
                    _ => {}
                }
            }
            let selected = row == i;
            if selected {
                draw_rectangle(30.0, y - 28.0, w - 60.0, 38.0, Color::new(0.2, 0.17, 0.12, 1.0));
                draw_rectangle(30.0, y - 28.0, 4.0, 38.0, GOLD);
            } else if hovered {
                draw_rectangle(30.0, y - 28.0, w - 60.0, 38.0, Color::new(0.12, 0.11, 0.12, 1.0));
            }
            let color = if !live {
                DIM
            } else if selected {
                GOLD
            } else {
                BODY
            };
            if matches!(r, Row::Launch | Row::Regular) {
                draw_text(&text, 50.0, y, 28.0, if selected { GOLD } else { GOOD });
                continue;
            }
            draw_text(label(r), 50.0, y, 28.0, if selected { GOLD } else { DIM });
            let mut shown = text;
            if selected && text_row(r) && (get_time() * 2.0) as i32 % 2 == 0 {
                shown.push('_');
            }
            if text_row(r) && shown.is_empty() {
                shown.push_str("(none)");
            }
            draw_text(&shown, 240.0, y, 28.0, color);
            if selected && !text_row(r) && live && !matches!(r, Row::Build)
                || selected && r == Row::Build && places.source
            {
                draw_text("<  >", w - 110.0, y, 28.0, DIM);
            }
        }
        if idle && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter)) {
            match ROWS[row] {
                Row::Regular => launch = Some(false),
                _ => launch = Some(true),
            }
        }

        // What it will run, and what the selected row does.
        let args = choices.args();
        let (program, all) = command_for(&places, choices.build_first, &args);
        let shown = match (program.as_str(), places.source && choices.build_first) {
            ("cargo", true) => display("cargo", &all),
            _ => display("rusty-rogues", &args),
        };
        draw_text(hint(ROWS[row], &choices), 40.0, 578.0, 22.0, BODY);
        draw_text(format!("> {shown}"), 40.0, 608.0, 20.0, DIM);
        let (note, note_color) = if running.is_some() {
            ("The game is running. Close it to come back here.".to_owned(), GOOD)
        } else if status.0.is_empty() {
            ("Up/Down choose, Left/Right change, Enter launches, Esc quits.".to_owned(), DIM)
        } else {
            status.clone()
        };
        draw_text(&note, 40.0, 640.0, 22.0, note_color);

        if let Some(with_options) = launch {
            let run_args = if with_options { choices.args() } else { Vec::new() };
            match start(&places, with_options && choices.build_first, &run_args) {
                Ok(child) => {
                    running = Some(child);
                    status = (String::new(), BODY);
                    if shot.is_none() {
                        save_choices(&places, &choices);
                    }
                }
                Err(e) => status = (e, BAD),
            }
        }

        frames += 1;
        if let Some(path) = &shot
            && frames == 5
        {
            save_screenshot(path);
            break;
        }
        next_frame().await;
    }
    // Leave the game to finish on its own if the window is closed while it runs.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(source: bool) -> Places {
        Places { root: std::env::temp_dir(), game: PathBuf::from("/games/rusty-rogues"), source }
    }

    #[test]
    fn it_runs_the_built_game_when_there_is_no_source_or_building_is_off() {
        let args = vec!["--kit".to_owned(), "mid".to_owned()];
        for (source, build) in [(false, true), (true, false), (false, false)] {
            let (program, all) = command_for(&places(source), build, &args);
            assert_eq!(program, "/games/rusty-rogues");
            assert_eq!(all, args);
        }
    }

    #[test]
    fn it_asks_cargo_for_the_game_not_the_launcher() {
        let args = vec!["--kit".to_owned(), "mid".to_owned()];
        let (program, all) = command_for(&places(true), true, &args);
        assert_eq!(program, "cargo");
        // `cargo run` alone would pick the launcher's own package default; the game is named, and the arguments
        // for it come after `--`.
        let dashes = all.iter().position(|a| a == "--").expect("a separator");
        assert_eq!(all[..3], ["run", "--bin", "rusty-rogues"]);
        assert_eq!(all[dashes + 1..], args[..]);
    }

    #[cfg(unix)]
    #[test]
    fn it_starts_the_program_and_says_when_it_cannot() {
        let mut ok = places(false);
        ok.game = PathBuf::from("/bin/true");
        let status = start(&ok, false, &[]).expect("starts").wait().expect("exits");
        assert!(status.success());

        let mut missing = places(false);
        missing.game = PathBuf::from("/no/such/rusty-rogues");
        let err = start(&missing, false, &[]).expect_err("nothing to run");
        assert!(err.contains("cargo build --release"), "{err}");
    }

    #[test]
    fn the_rows_are_all_reachable_and_unique() {
        for (i, a) in ROWS.iter().enumerate() {
            assert!(ROWS[i + 1..].iter().all(|b| a != b));
        }
        assert!(ROWS.contains(&Row::Launch));
    }
}
