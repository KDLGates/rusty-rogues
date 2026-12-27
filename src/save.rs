//! Saving a run between sessions. The run is written on Save & Quit, on closing
//! the window, and whenever the player arrives somewhere new; dying deletes it,
//! so a run can be suspended but never replayed from an earlier point.
//!
//! The save is JSON in the per-user data directory. A save the current build
//! can't read (from an older version, or damaged) is set aside rather than
//! crashing the game.

use crate::game::Game;
use crate::slots::write_whole;
use crate::start;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Bump when a change would make older saves load wrongly rather than fail to
/// load; saves of any other version are discarded.
const VERSION: u32 = 4;

pub const FILE_NAME: &str = "save.json";

#[derive(Serialize)]
struct Out<'a> {
    version: u32,
    game: &'a Game,
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Deserialize)]
struct In {
    game: Game,
}

pub fn to_json(game: &Game) -> String {
    serde_json::to_string(&Out { version: VERSION, game }).expect("a run always serializes")
}

/// Reads a run back, or says why it can't be.
pub fn from_json(json: &str) -> Result<Game, String> {
    let header: Header = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if header.version != VERSION {
        return Err(format!("save format {} (this build reads {VERSION})", header.version));
    }
    let mut run: In = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if !run.game.is_consistent() {
        return Err("the saved run doesn't hold together".to_string());
    }
    run.game.mend_well();
    Ok(run.game)
}

/// How a run stands, in the few numbers the title screen shows. The fields are named as
/// `Game`'s are, so they can be read out of a save without loading the rest.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Brief {
    pub depth: i32,
    pub level: i32,
    pub gold: i32,
    pub kills: i32,
    pub time: f32,
    #[serde(default)]
    pub daily: Option<u32>,
    #[serde(default = "start::default_id")]
    pub start: String,
}

impl Brief {
    pub fn of(g: &Game) -> Self {
        Self {
            depth: g.depth,
            level: g.level,
            gold: g.gold,
            kills: g.kills,
            time: g.time,
            daily: g.daily,
            start: g.start.clone(),
        }
    }
}

fn brief_from_json(json: &str) -> Option<Brief> {
    #[derive(Deserialize)]
    struct Peek {
        version: u32,
        game: Brief,
    }
    let peek: Peek = serde_json::from_str(json).ok()?;
    (peek.version == VERSION).then_some(peek.game)
}

/// What was found where the save should be.
pub enum Load {
    Nothing,
    Run(Box<Game>),
    /// There was a save, but it couldn't be read and has been removed; the
    /// reason is for the player.
    Discarded(String),
}

pub struct SaveFile {
    path: PathBuf,
}

impl SaveFile {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// How the run saved here stands, if there is one this build can resume. Unlike `load`
    /// it never removes a file it can't read.
    pub fn peek(&self) -> Option<Brief> {
        brief_from_json(&std::fs::read_to_string(&self.path).ok()?)
    }

    pub fn load(&self) -> Load {
        let Ok(json) = std::fs::read_to_string(&self.path) else { return Load::Nothing };
        match from_json(&json) {
            Ok(game) => Load::Run(Box::new(game)),
            Err(why) => {
                eprintln!("Discarding unreadable save {}: {why}", self.path.display());
                self.delete();
                Load::Discarded("Your saved run was from an older version and couldn't be resumed.".to_string())
            }
        }
    }

    /// Writes the run, replacing any earlier save only once the new one is complete.
    pub fn write(&self, game: &Game) -> std::io::Result<()> {
        write_whole(&self.path, &to_json(game))
    }

    pub fn delete(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Where per-user game data lives on this platform.
pub fn data_dir() -> PathBuf {
    let env = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))
    };
    let name = if cfg!(any(windows, target_os = "macos")) { "Rusty Rogues" } else { "rusty-rogues" };
    base.map_or_else(|| PathBuf::from("."), |b| b.join(name))
}

/// Saves colours as `[r, g, b, a]`, for `#[serde(with = "crate::save::color")]`.
pub mod color {
    use macroquad::color::Color;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(c: &Color, s: S) -> Result<S::Ok, S::Error> {
        [c.r, c.g, c.b, c.a].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        let [r, g, b, a] = <[f32; 4]>::deserialize(d)?;
        Ok(Color::new(r, g, b, a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curio::CurioId;
    use crate::game::Input;
    use crate::map::Secret;
    use macroquad::prelude::ivec2;

    /// A run some way in: a few levels deep, having been back up one, with
    /// monsters roused and time passed.
    fn run_in_progress() -> Game {
        let mut g = Game::new(11);
        g.descend();
        g.descend();
        g.descend();
        g.ascend();
        let input = Input { dir: ivec2(1, 0), ..Default::default() };
        for _ in 0..120 {
            g.update(1.0 / 60.0, &input);
        }
        g
    }

    #[test]
    fn a_saved_run_loads_exactly_as_it_was() {
        let g = run_in_progress();
        let json = to_json(&g);
        let loaded = from_json(&json).expect("loads");
        assert_eq!(to_json(&loaded), json, "nothing kept is lost or changed on the way through");
        assert_eq!((loaded.depth, loaded.player().pos, loaded.gold), (g.depth, g.player().pos, g.gold));
    }

    #[test]
    fn a_save_can_be_summed_up_without_loading_it() {
        let g = run_in_progress();
        let json = to_json(&g);
        assert_eq!(brief_from_json(&json), Some(Brief::of(&g)));
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v["game"].as_object_mut().unwrap().remove("start").is_some());
        let old = v.to_string();
        assert_eq!(brief_from_json(&old), Some(Brief::of(&g)), "older saves began where the first start does");
        assert_eq!(from_json(&old).expect("an older save loads").start, start::DEFAULT.id);
        v["version"] = 0.into();
        assert_eq!(brief_from_json(&v.to_string()), None, "another version's run can't be resumed");
    }

    #[test]
    fn doors_and_patrols_survive_a_save() {
        let mut g = (5..60)
            .map(|seed| {
                let mut g = Game::new(seed);
                for _ in 0..3 {
                    g.descend();
                }
                g
            })
            .find(|g| !g.map.doors.is_empty() && g.actors.iter().any(|a| a.patrol))
            .expect("a level with doors and a patroller to keep");
        // Mid-patrol, with a door opened by the player and another about to be shut.
        for _ in 0..600 {
            g.update(1.0 / 60.0, &Input::default());
        }
        g.map.doors[0].tampered = true;
        g.map.doors[0].closing = 1.5;
        let loaded = from_json(&to_json(&g)).expect("loads");
        assert_eq!(loaded.map.doors, g.map.doors);
        assert_eq!(loaded.map.tiles, g.map.tiles);
        assert!(loaded.actors.iter().filter(|a| a.patrol).count() == g.actors.iter().filter(|a| a.patrol).count());
        assert_eq!(to_json(&loaded), to_json(&g));
    }

    #[test]
    fn curios_and_cracked_walls_survive_a_save_and_old_saves_lack_them() {
        let mut g = Game::new(5);
        for _ in 0..3 {
            g.descend();
        }
        g.curios = vec![CurioId::PellsFleece, CurioId::CloversCollar];
        g.fleece_spent.push(g.depth);
        g.map.secrets.push(Secret { pos: ivec2(3, 3), hits: 2, cache: vec![ivec2(3, 2)] });
        g.items.push(crate::game::Item { kind: crate::game::ItemKind::Curio(CurioId::WardensKeys), pos: g.map.start });
        let json = to_json(&g);
        let loaded = from_json(&json).expect("loads");
        assert_eq!(loaded.curios, g.curios);
        assert_eq!(loaded.map.secrets, g.map.secrets);
        assert!(!loaded.fleece_ready() && loaded.has_curio(CurioId::CloversCollar));
        assert_eq!(to_json(&loaded), json);

        // A save from before curios has none of these fields, and still loads.
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let game = v["game"].as_object_mut().unwrap();
        for key in ["curios", "curios_found", "fleece_spent"] {
            assert!(game.remove(key).is_some(), "no {key} saved");
        }
        game["map"].as_object_mut().unwrap().remove("secrets");
        let old = from_json(&v.to_string()).expect("an older save loads");
        assert!(old.curios.is_empty() && old.map.secrets.is_empty());
    }

    #[test]
    fn a_loaded_run_plays_on() {
        let mut g = from_json(&to_json(&run_in_progress())).expect("loads");
        let input = Input { dir: ivec2(0, 1), ..Default::default() };
        for _ in 0..300 {
            g.update(1.0 / 60.0, &input);
        }
        g.descend();
        g.climb_rope();
        assert_eq!(g.depth, 0);
    }

    #[test]
    fn the_belfry_and_the_town_below_it_are_kept() {
        let mut g = Game::new(5);
        g.climb_tower();
        let mut loaded = from_json(&to_json(&g)).expect("loads");
        assert!(loaded.in_belfry());
        loaded.leave_belfry();
        assert_eq!(loaded.player().pos, loaded.map.tower);
    }

    #[test]
    fn saves_of_another_version_or_garbled_ones_are_refused() {
        let json = to_json(&Game::new(3));
        let older = json.replacen(&format!("\"version\":{VERSION}"), "\"version\":0", 1);
        assert!(from_json(&older).is_err());
        assert!(from_json(&json[..json.len() / 2]).is_err());
        // A field this build expects has gone missing, as when a newer build added it.
        assert!(from_json(&json.replacen("\"gold\":", "\"coins\":", 1)).is_err());
    }

    #[test]
    fn the_save_file_is_written_read_and_deleted() {
        let dir = std::env::temp_dir().join(format!("rusty-rogues-save-test-{}", std::process::id()));
        let file = SaveFile::at(dir.join("nested/save.json"));
        assert!(matches!(file.load(), Load::Nothing));
        let g = run_in_progress();
        file.write(&g).expect("writes");
        assert!(file.path.exists());
        let Load::Run(loaded) = file.load() else { panic!("loads") };
        assert_eq!(to_json(&loaded), to_json(&g));
        file.delete();
        assert!(!file.path.exists());

        std::fs::write(&file.path, "{\"version\":0}").unwrap();
        assert!(matches!(file.load(), Load::Discarded(_)));
        assert!(!file.path.exists(), "an unreadable save is set aside");
        let _ = std::fs::remove_dir_all(dir);
    }
}
