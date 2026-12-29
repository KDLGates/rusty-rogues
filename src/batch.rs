//! Many scripted scenes in one process: `--batch FILE`, with a window (one, kept open) or without (`--headless`).
//!
//! Starting the game once per scene pays for the window, the tileset, the audio and a focus-stealing pop-up every
//! time, so a bot or a person sweeping a fight over many seeds and scripts hands them over in one file instead. Each
//! line is the flags of one scene (`--seed 7 --kit warden --warden --play "a:40 .:60"`), added after any flags given
//! on the command line itself, which act as defaults for every line; a later flag overrides an earlier one, and blank
//! lines and `#` lines are skipped. A scene's run restarts in place from those flags, so the same seed and script
//! play out the same as a fresh launch.
//!
//! * Headless (`--headless`, with or without `--batch`) opens no window and loads no art or sound: it plays each
//!   scene's frames as fast as the simulation goes, prints `--every N` status lines, and one `RESULT` line each.
//!   `--screenshot` and `--film` need a window and are skipped.
//! * With a window, each scene is simulated up to the next frame to capture and drawn only then, so a scene costs
//!   its captures and not its length: `--screenshot PATH` saves the frame after the last input, `--film DIR --every N`
//!   a frame every N on the way (6 by default). Per-line paths mean no scene overwrites another.
//!
//! A scene says who the lamplighter is and who is about (`--level`, `--hp`, `--carry`, `--spawn`, `--clear`, ...) and
//! what it is played for (`--until`): see `scene::build`, and `RESULT` says whether the goal was reached.
//!
//! A scene with no `--play` is held for `--hold` frames (90 by default). `--menu` pages are the interactive loop's
//! and aren't run here. The exit status is the number of scenes that couldn't be set up (at most 100).

use crate::scene::{self, Args, Scene};
use crate::{profile, render, talk, tileset};

/// The scenes to run: one per line of the `--batch` file, or the command line alone.
fn scenes(args: &Args) -> Result<Vec<(String, Args)>, String> {
    let Some(file) = args.value("--batch") else {
        return Ok(vec![("command line".to_owned(), Args::parse(""))]);
    };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("Couldn't read the batch file {file}: {e}"))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| (l.to_owned(), Args::parse(l)))
        .collect())
}

/// Sets one scene up from the defaults and its own flags.
fn set_up(label: &str, defaults: &Args, own: &Args, profile: &profile::Profile) -> Result<(Scene, Args), String> {
    let all = defaults.then(own);
    if all.has("--menu") {
        return Err(format!("{label}: --menu is for the interactive loop, not a batch"));
    }
    // A batch is for repeatable runs: without a seed, the same one every time.
    let scene = scene::build(&all, profile, all.number("--seed").unwrap_or(1)).map_err(|e| format!("{label}: {e}"))?;
    Ok((scene, all))
}

fn report(label: &str, scene: &Scene) {
    println!("RESULT {label}\n    {}", scene.result());
}

fn finish(failed: usize) -> i32 {
    failed.min(100) as i32
}

/// `--headless`: every scene, no window.
pub fn headless(args: &Args) -> i32 {
    let list = match scenes(args) {
        Ok(list) => list,
        Err(why) => {
            eprintln!("{why}");
            return 2;
        }
    };
    let profile = profile::ProfileFile::new(args.value("--profile")).load();
    let mut failed = 0;
    for (label, own) in &list {
        let (mut scene, all) = match set_up(label, args, own, &profile) {
            Ok(set) => set,
            Err(why) => {
                eprintln!("{why}");
                failed += 1;
                continue;
            }
        };
        if all.has("--screenshot") || all.has("--film") {
            eprintln!("{label}: --screenshot and --film need a window; this scene is only played and reported");
        }
        let every: Option<usize> = all.number("--every");
        let length = scene.length(&all);
        for frame in 1..=length {
            scene.step();
            if scene.finished() {
                break;
            }
            if let Some(every) = every
                && frame % every.max(1) == 0
            {
                println!("{frame:4}: {}", scene.game.status());
            }
        }
        if length == 0 {
            scene.step();
        }
        report(label, &scene);
    }
    finish(failed)
}

fn draw(scene: &mut Scene, tiles: &tileset::Tileset, portraits: &talk::Portraits, post: &mut crate::post::Post) {
    render::draw(&scene.game, tiles, &scene.settings, post, false);
    if scene.game.talk.is_some() {
        crate::ui::in_menu(|| talk::frame(&mut scene.game, tiles, portraits));
    }
}

/// Every scene in the one window that is already open.
pub async fn windowed(args: &Args, tiles: &tileset::Tileset) -> i32 {
    let portraits = talk::Portraits::load();
    use macroquad::prelude::{is_quit_requested, next_frame};
    let list = match scenes(args) {
        Ok(list) => list,
        Err(why) => {
            eprintln!("{why}");
            return 2;
        }
    };
    let profile = profile::ProfileFile::new(args.value("--profile")).load();
    let mut post = crate::post::Post::new();
    let mut failed = 0;
    for (label, own) in &list {
        let (mut scene, all) = match set_up(label, args, own, &profile) {
            Ok(set) => set,
            Err(why) => {
                eprintln!("{why}");
                failed += 1;
                continue;
            }
        };
        let (every, film, shot) =
            (all.number("--every").unwrap_or(6usize).max(1), all.value("--film"), all.value("--screenshot"));
        let length = scene.length(&all);
        if length == 0 {
            scene.step();
        }
        while scene.played < length && !scene.finished() {
            // Only the frames to be kept are drawn; the ones between are just played.
            let to = (scene.played + every).min(length);
            while scene.played < to && !scene.finished() {
                scene.step();
            }
            if let Some(dir) = &film {
                draw(&mut scene, tiles, &portraits, &mut post);
                let _ = std::fs::create_dir_all(dir);
                crate::save_screenshot(&format!("{dir}/f{:04}.png", scene.played));
                println!("{:4}: {}", scene.played, scene.game.status());
                next_frame().await;
            }
        }
        if let Some(path) = &shot {
            // Two frames, so what settles over one (the lens, the smoke) has.
            draw(&mut scene, tiles, &portraits, &mut post);
            next_frame().await;
            draw(&mut scene, tiles, &portraits, &mut post);
            crate::save_screenshot(path);
            next_frame().await;
        }
        report(label, &scene);
        if is_quit_requested() {
            break;
        }
    }
    finish(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_file_is_one_scene_per_line_without_comments() {
        let path = std::env::temp_dir().join(format!("rr-batch-{}.txt", std::process::id()));
        std::fs::write(&path, "# sweep\n\n--seed 1 --kit mid\n  --seed 2 --play \"a:3\"  \n").unwrap();
        let args = Args::parse(&format!("--batch \"{}\" --headless", path.display()));
        let list = scenes(&args).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].1.value("--play").as_deref(), Some("a:3"));
    }

    #[test]
    fn menus_are_not_a_batch_scene_and_flags_default_from_the_command_line() {
        let defaults = Args::parse("--kit mid");
        let profile = profile::Profile::default();
        assert!(set_up("x", &defaults, &Args::parse("--menu help"), &profile).is_err());
        let (scene, all) = set_up("x", &defaults, &Args::parse("--seed 5"), &profile).unwrap();
        assert_eq!(all.value("--kit").as_deref(), Some("mid"));
        assert_eq!(scene.game.depth, 8);
    }
}
