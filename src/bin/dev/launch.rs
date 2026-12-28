//! What the launcher offers and the command line it turns a choice into. Nothing here touches the window or
//! the file system, so it is all tested.
//!
//! Kits come from `checkpoint::ALL`, so a new checkpoint shows up here on its own. Scenes are listed below:
//! only ones that leave the game running, since a held scene (`--fall`, `--lake`, `--flare`) freezes time
//! for a screenshot and would just look like a hung window.

use crate::checkpoint;
use serde::{Deserialize, Serialize};

/// A place or moment to start in, as the command-line flags that stage it.
pub struct Scene {
    pub label: &'static str,
    pub args: &'static [&'static str],
}

/// The scenes on offer, in the order the launcher cycles through them. The first is "no scene".
pub const SCENES: &[Scene] = &[
    Scene { label: "None (play on from the start)", args: &[] },
    Scene { label: "Warden's hall, a few paces off", args: &["--warden"] },
    Scene { label: "Ambush at the first monster closet", args: &["--closet"] },
    Scene { label: "Near two packs quarrelling", args: &["--pack", "quarrel"] },
    Scene { label: "Near a lookout and its pack", args: &["--pack", "horn"] },
    Scene { label: "Near a pack with a runner", args: &["--pack", "errand"] },
    Scene { label: "Near a sleeping pack", args: &["--pack", "sleepers"] },
    Scene { label: "Beside a cold brazier", args: &["--brazier"] },
    Scene { label: "Beside a lit brazier", args: &["--brazier", "lit"] },
    Scene { label: "Beside a chest", args: &["--chest"] },
    Scene { label: "Beside a chest, storm oil in the lamp", args: &["--chest", "--oil", "storm"] },
    Scene { label: "At the head of the stair down", args: &["--stair"] },
    Scene { label: "Beside an ember crack", args: &["--embers"] },
    Scene { label: "Before a cracked wall", args: &["--secret"] },
    Scene { label: "Full pouch of curios", args: &["--curios"] },
    Scene { label: "Near a torn page in a shrine", args: &["--page"] },
    Scene { label: "In front of a shut door", args: &["--door"] },
    Scene { label: "Up in the belfry", args: &["--belfry"] },
    Scene { label: "Home, badly hurt, with the town talking", args: &["--deeds", "near_death,lit,new_depth"] },
    Scene { label: "Mara's shop open", args: &["--shop"] },
    Scene { label: "Giving to Hollowmere's restoration", args: &["--fund"] },
    Scene { label: "The death screen", args: &["--die"] },
    Scene { label: "The braziers of floor 1, to be lit", args: &["--duty", "1"] },
    Scene { label: "The walking dead man of floor 2", args: &["--duty", "2"] },
    Scene { label: "The walking dead man, by his niche", args: &["--duty", "2", "--near"] },
    Scene { label: "The sluice wheels of floor 3", args: &["--duty", "3"] },
    Scene { label: "The well's foot, carrying the clapper", args: &["--well"] },
    Scene { label: "The Warden's key and the sleeping dead, floor 4", args: &["--duty", "4"] },
];

/// Everything the launcher lets you choose. Saved between launches, so the next one starts as the last ended.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Choices {
    /// A checkpoint's name; `None` is a new run from town. Stored by name so reordering the table is safe.
    pub kit: Option<String>,
    /// Levels below town to start (a kit sets its own depth).
    pub depth: u32,
    /// Digits of a fixed seed, empty for a random one.
    pub seed: String,
    /// An index into `SCENES`.
    pub scene: usize,
    /// Start with the miniature lens off.
    pub flat: bool,
    /// Draw figures with their dark outline.
    pub outline: bool,
    /// More flags, typed as on a command line; double quotes keep a `--play "s:20 .:15"` script whole.
    pub extra: String,
    /// Run `cargo run --release` instead of the built game, so the game is never stale. Only when a source
    /// checkout is found.
    pub build_first: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Choices {
            kit: None,
            depth: 0,
            seed: String::new(),
            scene: 0,
            flat: false,
            outline: false,
            extra: String::new(),
            build_first: true,
        }
    }
}

impl Choices {
    /// The checkpoint chosen, if the name still names one.
    pub fn kit(&self) -> Option<&'static checkpoint::Checkpoint> {
        self.kit.as_deref().and_then(checkpoint::by_name)
    }

    /// Steps the kit through "none" then each checkpoint, wrapping.
    pub fn step_kit(&mut self, by: i32) {
        let slots = checkpoint::ALL.len() as i32 + 1;
        let now =
            self.kit().and_then(|k| checkpoint::ALL.iter().position(|c| c.name == k.name)).map_or(0, |i| i as i32 + 1);
        let next = (now + by).rem_euclid(slots);
        self.kit = (next > 0).then(|| checkpoint::ALL[next as usize - 1].name.to_owned());
    }

    pub fn step_scene(&mut self, by: i32) {
        self.scene = (self.scene as i32 + by).rem_euclid(SCENES.len() as i32) as usize;
    }

    pub fn scene(&self) -> &'static Scene {
        SCENES.get(self.scene).unwrap_or(&SCENES[0])
    }

    /// The arguments to pass the game.
    pub fn args(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        let mut push = |parts: &[&str]| args.extend(parts.iter().map(|s| s.to_string()));
        if let Some(kit) = self.kit() {
            push(&["--kit", kit.name]);
        } else if self.depth > 0 {
            push(&["--depth", &self.depth.to_string()]);
        }
        if !self.seed.is_empty() {
            push(&["--seed", &self.seed]);
        }
        push(self.scene().args);
        if self.flat {
            push(&["--flat"]);
        }
        if self.outline {
            push(&["--outline"]);
        }
        args.extend(split_args(&self.extra));
        args
    }
}

/// Splits typed text into arguments on spaces, keeping what is inside double quotes together.
pub fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(word);
    }
    out
}

/// A command line as one might type it, for showing in the window.
pub fn display(program: &str, args: &[String]) -> String {
    let mut out = program.to_owned();
    for a in args {
        out.push(' ');
        if a.is_empty() || a.contains(' ') {
            out.push_str(&format!("\"{a}\""));
        } else {
            out.push_str(a);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The flags the game recognises, read from its own source so a rename there fails here.
    const GAME_SOURCE: &str = include_str!("../../main.rs");
    /// The scene flags are read in `scene.rs`, which `main.rs` and `batch.rs` share.
    const SCENE_SOURCE: &str = include_str!("../../scene.rs");

    fn flags_in(args: &[&str]) -> Vec<String> {
        args.iter().filter(|a| a.starts_with("--")).map(|a| a.to_string()).collect()
    }

    #[test]
    fn every_flag_offered_is_one_the_game_reads() {
        let mut flags: Vec<String> = SCENES.iter().flat_map(|s| flags_in(s.args)).collect();
        flags.extend(["--kit", "--depth", "--seed", "--flat", "--outline"].map(String::from));
        for flag in flags {
            let quoted = format!("\"{flag}\"");
            assert!(GAME_SOURCE.contains(&quoted) || SCENE_SOURCE.contains(&quoted), "the game doesn't read {flag}");
        }
    }

    #[test]
    fn scenes_keep_the_game_running() {
        // These hold the frame still for a screenshot; offered in a window they'd look like a hang.
        for held in ["--fall", "--lake", "--shock", "--flare", "--drink", "--slag", "--brood", "--dying"] {
            assert!(SCENES.iter().all(|s| !s.args.contains(&held)), "{held} freezes the game");
        }
        assert!(SCENES[0].args.is_empty(), "the first scene is no scene");
    }

    #[test]
    fn plain_choices_pass_nothing() {
        assert!(Choices::default().args().is_empty());
    }

    #[test]
    fn a_kit_replaces_depth() {
        let mut c = Choices { depth: 4, ..Choices::default() };
        assert_eq!(c.args(), ["--depth", "4"]);
        c.kit = Some("mid".into());
        assert_eq!(c.args(), ["--kit", "mid"]);
    }

    #[test]
    fn choices_become_flags() {
        let c = Choices {
            kit: Some("late".into()),
            seed: "7".into(),
            scene: 1,
            flat: true,
            outline: true,
            extra: "--play \"s:20 .:15\" --at 11,20".into(),
            ..Choices::default()
        };
        assert_eq!(
            c.args(),
            ["--kit", "late", "--seed", "7", "--warden", "--flat", "--outline", "--play", "s:20 .:15", "--at", "11,20"]
        );
    }

    #[test]
    fn a_kit_that_is_gone_is_just_no_kit() {
        let c = Choices { kit: Some("no-such-kit".into()), ..Choices::default() };
        assert!(c.kit().is_none());
        assert!(c.args().is_empty());
    }

    #[test]
    fn every_kit_can_be_reached_and_the_cycle_closes() {
        let mut c = Choices::default();
        let mut seen = Vec::new();
        for _ in 0..checkpoint::ALL.len() {
            c.step_kit(1);
            seen.push(c.kit().expect("a kit").name);
        }
        let all: Vec<_> = checkpoint::ALL.iter().map(|k| k.name).collect();
        assert_eq!(seen, all);
        c.step_kit(1);
        assert!(c.kit.is_none(), "one more step is back to a new run");
        c.step_kit(-1);
        assert_eq!(c.kit().map(|k| k.name), all.last().copied());
    }

    #[test]
    fn scenes_wrap_both_ways() {
        let mut c = Choices::default();
        c.step_scene(-1);
        assert_eq!(c.scene, SCENES.len() - 1);
        c.step_scene(1);
        assert_eq!(c.scene, 0);
    }

    #[test]
    fn splitting_handles_quotes_and_spaces() {
        assert_eq!(split_args("  --a   b "), ["--a", "b"]);
        assert_eq!(split_args("--play \"a b\" c"), ["--play", "a b", "c"]);
        assert_eq!(split_args("\"\""), [""]);
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn display_quotes_what_needs_it() {
        let args = ["--play".to_owned(), "s:20 .:15".to_owned()];
        assert_eq!(display("game", &args), "game --play \"s:20 .:15\"");
    }

    #[test]
    fn saved_choices_survive_a_round_trip_and_old_files_load() {
        let c = Choices { kit: Some("deep".into()), seed: "12".into(), scene: 3, ..Choices::default() };
        let text = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Choices>(&text).unwrap(), c);
        // Fields added later fall back to their defaults.
        assert_eq!(serde_json::from_str::<Choices>("{\"seed\":\"5\"}").unwrap().seed, "5");
    }
}
