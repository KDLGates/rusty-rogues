//! The options as the player left them, kept in `settings.json` in the data directory. One file for
//! the whole installation, not one per save profile: fullscreen and volume belong to the machine.

use crate::menu::Settings;
use crate::save;
use crate::slots::write_whole;
use std::io;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "settings.json";

pub fn path() -> PathBuf {
    save::data_dir().join(FILE_NAME)
}

/// The settings kept at `path`; the defaults if there are none or they can't be read.
pub fn load(path: &Path) -> Settings {
    let kept = std::fs::read_to_string(path).ok().and_then(|json| serde_json::from_str::<Settings>(&json).ok());
    kept.unwrap_or_default().clamped()
}

pub fn write(path: &Path, settings: &Settings) -> io::Result<()> {
    write_whole(path, &serde_json::to_string_pretty(settings).expect("settings always serialize"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct File(PathBuf);

    impl File {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("rusty-rogues-{name}-{}.json", std::process::id())))
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn settings_come_back_as_they_were_left() {
        let file = File::new("settings");
        assert!(load(&file.0) == Settings::default());
        let left =
            Settings { fullscreen: true, zoom: 5.0, master: 0.3, minimap: false, text_size: 2, ..Default::default() };
        write(&file.0, &left).unwrap();
        assert!(load(&file.0) == left);
    }

    #[test]
    fn a_partial_or_damaged_file_falls_back_to_the_defaults() {
        let file = File::new("settings-damaged");
        std::fs::write(&file.0, r#"{"fullscreen": true, "zoom": 90, "text_size": 7, "gone": 1}"#).unwrap();
        let s = load(&file.0);
        assert!(s.fullscreen && s.minimap);
        assert!(s.zoom <= 8.0 && s.text_size < crate::ui::SIZES.len());
        std::fs::write(&file.0, "{").unwrap();
        assert!(load(&file.0) == Settings::default());
    }
}
