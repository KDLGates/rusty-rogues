//! The title screen, the Esc menu (which pauses the game), and the view
//! settings they edit.
//!
//! Immediate-mode: each frame handles input and draws in one pass, so the
//! layout used for mouse hit-testing is exactly what's on screen.

use crate::class::{self, Class};
use crate::curio::{self, CurioId, Whereabouts};
use crate::game::Game;
use crate::gamepad::{self, Button};
use crate::journal;
use crate::lore;
use crate::notebook;
use crate::profile::{self, Profile};
use crate::records;
use crate::render::shadow_text;
use crate::sounds::Sfx;
use crate::tileset::{self as ts, TILE, Tileset};
use crate::vow::{self, Vow};
use macroquad::prelude::*;

const MIN_ZOOM: f32 = 2.0;
const MAX_ZOOM: f32 = 8.0;

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub zoom: f32,
    pub minimap: bool,
    pub screen_shake: bool,
    /// The miniature lens: tilt-shift blur, glow and richer colour.
    pub tilt_shift: bool,
    /// A one-pixel dark outline round creatures and people.
    pub outlines: bool,
    /// Drifting dust, drips, a passing bat, chimney smoke and moths.
    pub ambient: bool,
    pub fullscreen: bool,
    /// Interface size: an index into `ui::SIZES`. Larger reads better on a small screen.
    pub text_size: usize,
    /// Volumes from 0 to 1, in steps of 0.1.
    pub master: f32,
    pub effects: f32,
    pub ambience: f32,
    /// How the world is seen (see `render::Look`).
    pub look: crate::render::Look,
    /// How far the picture is darkened to night beyond the lamp, from 0 to 1.
    pub night: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            zoom: crate::tileset::DEFAULT_ZOOM,
            minimap: true,
            screen_shake: true,
            tilt_shift: true,
            outlines: false,
            ambient: true,
            fullscreen: false,
            text_size: crate::ui::DEFAULT_SIZE,
            master: 0.8,
            effects: 0.8,
            ambience: 0.6,
            look: crate::render::Look::default(),
            night: 0.0,
        }
    }
}

impl Settings {
    pub fn sfx_level(&self) -> f32 {
        self.master * self.effects
    }

    pub fn ambience_level(&self) -> f32 {
        self.master * self.ambience
    }

    /// In-game shortcuts for the view options.
    pub fn hotkeys(&mut self) {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_pressed(k));
        let wheel = mouse_wheel().1;
        if pressed(&[KeyCode::Equal, KeyCode::KpAdd]) || wheel > 0.0 || gamepad::pressed(Button::ZoomIn) {
            self.zoom_by(1.0);
        }
        if pressed(&[KeyCode::Minus, KeyCode::KpSubtract]) || wheel < 0.0 || gamepad::pressed(Button::ZoomOut) {
            self.zoom_by(-1.0);
        }
        if pressed(&[KeyCode::M, KeyCode::Tab]) || gamepad::pressed(Button::Map) {
            self.minimap = !self.minimap;
        }
        if pressed(&[KeyCode::F11]) {
            self.toggle_fullscreen();
        }
    }

    fn zoom_by(&mut self, d: f32) {
        self.zoom = (self.zoom + d).clamp(MIN_ZOOM, MAX_ZOOM);
    }

    fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        set_fullscreen(self.fullscreen);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// The title screen, over a suspended, fresh or ended run.
    Title,
    /// The pause menu.
    Main,
    /// Picking a class for a new run.
    Class,
    /// The current objective and how the run stands.
    Journal,
    /// The curios carried, seen this run and met before, with what each does.
    Trinkets,
    /// The feats on offer and which are earned.
    Feats,
    /// Swearing vows for a new run, from the class page.
    Vows,
    /// The record of past runs.
    History,
    Help,
    Controls,
    Options,
    /// Edric's records: the bestiary and the torn pages found.
    Records,
    Developer,
}

impl Page {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "title" => Page::Title,
            "main" => Page::Main,
            "class" => Page::Class,
            "journal" => Page::Journal,
            "trinkets" => Page::Trinkets,
            "feats" => Page::Feats,
            "vows" => Page::Vows,
            "history" => Page::History,
            "help" => Page::Help,
            "controls" => Page::Controls,
            "options" => Page::Options,
            "records" => Page::Records,
            "developer" | "dev" => Page::Developer,
            _ => return None,
        })
    }
}

pub enum Action {
    None,
    /// Leave the title screen for the run beneath it.
    Resume,
    /// Start a new run as `class::ALL[i]`, under the vows in `Menu::vows`.
    NewRun(usize),
    /// Start today's daily descent as `class::ALL[i]`, under the vows in `Menu::vows`.
    NewDaily(usize),
    /// Put a carried curio down.
    DropCurio(CurioId),
    SaveAndQuit,
    /// Load `assets/sounds/` again, picking up files added since startup.
    ReloadSounds,
    /// Clear the asset cache, regenerate the tileset, and start a new run.
    RegenerateAssets,
    Quit,
}

/// The choices on the pause menu and the title screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Entry {
    Resume,
    NewRun,
    Journal,
    Trinkets,
    Feats,
    Daily,
    History,
    Help,
    Controls,
    Options,
    Records,
    Developer,
    SaveAndQuit,
    Quit,
}

impl Entry {
    fn label(self) -> &'static str {
        match self {
            Entry::Resume => "Resume",
            Entry::NewRun => "New Run",
            Entry::Journal => "Journal",
            Entry::Trinkets => "Trinkets",
            Entry::Feats => "Feats",
            Entry::Daily => "Daily Descent",
            Entry::History => "Run History",
            Entry::Help => "How to Play",
            Entry::Controls => "Controls",
            Entry::Options => "Options",
            Entry::Records => "Edric's Records",
            Entry::Developer => "Developer",
            Entry::SaveAndQuit => "Save & Quit",
            Entry::Quit => "Quit",
        }
    }
}

const PAUSE_ENTRIES: [Entry; 9] = [
    Entry::Resume,
    Entry::Journal,
    Entry::Trinkets,
    Entry::Records,
    Entry::Help,
    Entry::Controls,
    Entry::Options,
    Entry::Developer,
    Entry::SaveAndQuit,
];

const ROW_H: f32 = 40.0;
pub(crate) const PAD: f32 = 32.0;
const HEADER_H: f32 = 84.0;
const FOOTER_H: f32 = 48.0;

pub(crate) const GOLD_TEXT: Color = Color::new(0.95, 0.78, 0.4, 1.0);
pub(crate) const BODY_TEXT: Color = Color::new(0.82, 0.8, 0.78, 1.0);
/// A cursed curio's name and what it costs.
pub(crate) const CURSE_TEXT: Color = Color::new(0.95, 0.42, 0.38, 1.0);
pub(crate) const DIM_TEXT: Color = Color::new(0.72, 0.7, 0.78, 1.0);

/// Keys relevant to menu navigation, sampled once per frame.
pub(crate) struct Keys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
}

impl Keys {
    pub fn read() -> Self {
        let p = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_pressed(k));
        let nav = gamepad::nav();
        Self {
            up: p(&[KeyCode::Up, KeyCode::W, KeyCode::Kp8]) || nav.y < 0,
            down: p(&[KeyCode::Down, KeyCode::S, KeyCode::Kp2]) || nav.y > 0,
            left: p(&[KeyCode::Left, KeyCode::A, KeyCode::Kp4]) || nav.x < 0,
            right: p(&[KeyCode::Right, KeyCode::D, KeyCode::Kp6]) || nav.x > 0,
            confirm: p(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space, KeyCode::E])
                || gamepad::pressed(Button::Confirm),
            back: p(&[KeyCode::Escape, KeyCode::Backspace])
                || gamepad::pressed(Button::Back)
                || gamepad::pressed(Button::Menu),
        }
    }
}

pub struct Menu {
    pub open: bool,
    /// Interface sounds requested this frame; the main loop plays them.
    pub sounds: Vec<Sfx>,
    page: Page,
    /// The page the others return to: the pause menu or the title screen.
    root: Page,
    /// Opened straight from play at one page, which closes back to it.
    direct: bool,
    /// The title screen offers to resume the run beneath it.
    resumable: bool,
    /// A line for the player on the title screen, such as why a save couldn't be loaded.
    pub notice: Option<String>,
    selected: usize,
    /// The class showing on the class page, an index into `class::ALL`.
    class: usize,
    /// The tab showing on the records page: 0 for the bestiary, 1 for the torn pages.
    records_tab: usize,
    /// The class page is for the daily descent.
    daily: bool,
    /// The vows to swear for the next run, picked on the vows page.
    pub vows: Vec<Vow>,
    /// How far the history is scrolled, in runs from the newest.
    scroll: usize,
    /// Mouse position last frame; `None` right after opening, so a resting
    /// cursor doesn't steal the selection.
    last_mouse: Option<Vec2>,
}

impl Menu {
    pub fn new() -> Self {
        Self {
            open: false,
            sounds: Vec::new(),
            page: Page::Main,
            root: Page::Main,
            direct: false,
            resumable: false,
            notice: None,
            selected: 0,
            class: 0,
            records_tab: 0,
            daily: false,
            vows: Vec::new(),
            scroll: 0,
            last_mouse: None,
        }
    }

    /// Opens the pause menu at `page`.
    pub fn show(&mut self, page: Page) {
        self.open = true;
        self.page = page;
        self.direct = false;
        self.root = if matches!(page, Page::Title | Page::Class | Page::Vows | Page::History | Page::Feats) {
            Page::Title
        } else {
            Page::Main
        };
        self.selected = 0;
        self.scroll = 0;
        self.last_mouse = None;
    }

    /// Opens the title screen, offering to resume the run beneath it if `resumable`
    /// (with Resume picked), else to start a new one.
    pub fn show_title(&mut self, resumable: bool) {
        self.show(Page::Title);
        self.resumable = resumable;
    }

    /// Opens the trinkets page from play; leaving it goes back to playing.
    pub fn show_trinkets(&mut self) {
        self.show(Page::Trinkets);
        self.direct = true;
    }

    /// Opens Edric's records at a tab (0 for the bestiary, 1 for the torn pages).
    pub fn show_records(&mut self, tab: usize) {
        self.show(Page::Records);
        self.records_tab = tab;
    }

    /// Opens the class page for the daily descent.
    pub fn show_daily(&mut self) {
        self.show(Page::Class);
        self.daily = true;
    }

    pub fn on_title(&self) -> bool {
        self.open && self.root == Page::Title
    }

    fn entries(&self) -> Vec<Entry> {
        match self.root {
            Page::Title => {
                let resume = self.resumable.then_some(Entry::Resume);
                resume
                    .into_iter()
                    .chain([
                        Entry::NewRun,
                        Entry::Daily,
                        Entry::History,
                        Entry::Records,
                        Entry::Feats,
                        Entry::Help,
                        Entry::Controls,
                        Entry::Options,
                        Entry::Quit,
                    ])
                    .collect()
            }
            _ => PAUSE_ENTRIES.to_vec(),
        }
    }

    /// Handles input for and draws the open menu over the (paused) game.
    /// `assets` and `sounds` describe the loaded tileset and sounds, for the
    /// developer page.
    pub fn frame(
        &mut self,
        game: &Game,
        profile: &Profile,
        tiles: &Tileset,
        settings: &mut Settings,
        assets: &str,
        sounds: &str,
    ) -> Action {
        let keys = Keys::read();
        let before = (self.open, self.page, self.selected, settings.clone());
        let (w, h) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.02, 0.02, 0.04, 0.72));
        let action = match self.page {
            Page::Title => self.title_page(&keys, game, profile),
            Page::Main => self.main_page(&keys),
            Page::Class => self.class_page(&keys, tiles, profile),
            Page::Journal => self.journal_page(&keys, game),
            Page::Trinkets => self.trinkets_page(&keys, tiles, game),
            Page::Feats => self.feats_page(&keys, profile),
            Page::Vows => self.vows_page(&keys),
            Page::History => self.history_page(&keys, profile),
            Page::Options => self.options_page(&keys, settings),
            Page::Records => self.records_page(&keys, game),
            Page::Help => self.help_page(&keys),
            Page::Controls => self.controls_page(&keys),
            Page::Developer => self.developer_page(&keys, assets, sounds),
        };
        self.last_mouse = Some(mouse_position().into());

        // Interface sounds, judged by what changed this frame.
        let cue = if keys.back {
            Some(Sfx::MenuBack)
        } else if (self.open, self.page) != (before.0, before.1) || *settings != before.3 {
            Some(Sfx::MenuConfirm)
        } else if self.selected != before.2 {
            Some(Sfx::MenuMove)
        } else {
            None
        };
        self.sounds.extend(cue);
        action
    }

    fn back_to_main(&mut self) {
        // Reselect the entry that led to this page.
        let from = match self.page {
            Page::Journal => Entry::Journal,
            Page::Trinkets => Entry::Trinkets,
            Page::Feats => Entry::Feats,
            Page::Help => Entry::Help,
            Page::Controls => Entry::Controls,
            Page::Options => Entry::Options,
            Page::Records => Entry::Records,
            Page::Developer => Entry::Developer,
            Page::Class if self.daily => Entry::Daily,
            Page::Class => Entry::NewRun,
            Page::History => Entry::History,
            Page::Vows | Page::Main | Page::Title => Entry::Resume,
        };
        self.page = self.root;
        self.selected = self.entries().iter().position(|&e| e == from).unwrap_or(0);
    }

    /// What picking `entry` on the pause menu or title screen does.
    fn choose(&mut self, entry: Entry) -> Action {
        match entry {
            Entry::Resume => {
                self.open = false;
                return Action::Resume;
            }
            Entry::NewRun | Entry::Daily => {
                self.class = self.class.min(class::ALL.len() - 1);
                self.daily = entry == Entry::Daily;
                self.goto(Page::Class);
            }
            Entry::Journal => self.goto(Page::Journal),
            Entry::Trinkets => self.goto(Page::Trinkets),
            Entry::Feats => self.goto(Page::Feats),
            Entry::History => {
                self.scroll = 0;
                self.goto(Page::History);
            }
            Entry::Help => self.goto(Page::Help),
            Entry::Controls => self.goto(Page::Controls),
            Entry::Options => self.goto(Page::Options),
            Entry::Records => self.goto(Page::Records),
            Entry::Developer => self.goto(Page::Developer),
            Entry::SaveAndQuit => return Action::SaveAndQuit,
            Entry::Quit => return Action::Quit,
        }
        Action::None
    }

    fn navigate(&mut self, keys: &Keys, count: usize) {
        if keys.up {
            self.selected = (self.selected + count - 1) % count;
        }
        if keys.down {
            self.selected = (self.selected + 1) % count;
        }
    }

    fn main_page(&mut self, keys: &Keys) -> Action {
        if keys.back {
            self.open = false;
            return Action::None;
        }
        let entries = self.entries();
        self.navigate(keys, entries.len());

        let pw = 420.0;
        let ph = 120.0 + entries.len() as f32 * ROW_H + FOOTER_H;
        let (x, y) = panel(pw, ph);
        // The game's name as the menu's title.
        centered(&lore::GAME_NAME.to_uppercase(), x, pw, y + 58.0, 44.0, GOLD_TEXT);
        centered("Paused", x, pw, y + 88.0, 20.0, DIM_TEXT);
        divider(x, pw, y + 104.0);

        let rows: Vec<(String, Option<String>)> = entries.iter().map(|e| (e.label().to_string(), None)).collect();
        let clicked = self.list(x + PAD, y + 116.0, pw - 2.0 * PAD, &rows);
        footer(
            x,
            y,
            pw,
            ph,
            gamepad::hint(
                "W/S or arrows: select   Enter: choose   Esc: resume",
                "D-pad: select   A: choose   B: resume",
            ),
        );

        match clicked.or(keys.confirm.then_some(self.selected)) {
            Some(i) => self.choose(entries[i]),
            None => Action::None,
        }
    }

    /// The title screen: the game's name over the run beneath, which is suspended
    /// (and can be resumed), fresh, or ended in death.
    fn title_page(&mut self, keys: &Keys, game: &Game, profile: &Profile) -> Action {
        // Esc returns to a run there is to return to: a suspended one, or the death screen.
        if keys.back && (self.resumable || game.dead) {
            self.open = false;
            return if self.resumable { Action::Resume } else { Action::None };
        }
        let entries = self.entries();
        self.navigate(keys, entries.len());

        let (w, h) = (screen_width(), screen_height());
        // Darker towards the top, behind the name.
        for i in 0..12 {
            let band = h * 0.5 / 12.0;
            let a = 0.3 * (1.0 - i as f32 / 12.0);
            draw_rectangle(0.0, i as f32 * band, w, band + 1.0, Color::new(0.0, 0.0, 0.02, a));
        }
        let name = lore::GAME_NAME.to_uppercase();
        let size = (96.0f32).min(96.0 * (w - 48.0) / measure_text(&name, None, 96, 1.0).width).floor();
        let mut y = (h * 0.24).max(size + 8.0);
        centered(&name, 0.0, w, y, size, GOLD_TEXT);
        y += 40.0;
        centered(lore::TITLE, 0.0, w, y, 22.0, DIM_TEXT);

        // What became of the run beneath.
        let summary =
            format!("Depth {}  -  Level {}  -  {} gold  -  {} kills", game.depth, game.level, game.gold, game.kills);
        y += 52.0;
        if game.dead {
            centered("YOU DIED", 0.0, w, y, 40.0, Color::new(0.9, 0.2, 0.2, 1.0));
            if let Some(cause) = game.cause_of_death() {
                centered(&cause, 0.0, w, y + 30.0, 22.0, BODY_TEXT);
            }
            centered(&summary, 0.0, w, y + 56.0, 20.0, DIM_TEXT);
            if profile.best_depth > 0 {
                let best = if game.deepest >= profile.best_depth {
                    format!("A new best: depth {}", game.deepest)
                } else {
                    format!("Best depth {}", profile.best_depth)
                };
                centered(&best, 0.0, w, y + 80.0, 18.0, GOLD_TEXT);
            }
        } else if self.resumable {
            centered("Run suspended", 0.0, w, y, 24.0, BODY_TEXT);
            centered(&summary, 0.0, w, y + 30.0, 20.0, DIM_TEXT);
        }

        let lw = 300.0;
        let list_y = (y + 100.0).max(h * 0.5).min(h - FOOTER_H - entries.len() as f32 * ROW_H - 24.0);
        let today = profile::date_string(profile::today());
        let rows: Vec<(String, Option<String>)> =
            entries.iter().map(|e| (e.label().to_string(), (*e == Entry::Daily).then(|| today.clone()))).collect();
        let clicked = self.list(((w - lw) / 2.0).round(), list_y, lw, &rows);
        if let Some(notice) = &self.notice {
            centered(notice, 0.0, w, list_y + entries.len() as f32 * ROW_H + 28.0, 18.0, GOLD_TEXT);
        }
        let hint = match (self.resumable, game.dead) {
            (true, _) => gamepad::hint(
                "W/S or arrows: select   Enter: choose   Esc: resume",
                "D-pad: select   A: choose   B: resume",
            ),
            (_, true) => gamepad::hint(
                "W/S or arrows: select   Enter: choose   Esc: back",
                "D-pad: select   A: choose   B: back",
            ),
            _ => gamepad::hint("W/S or arrows: select   Enter: choose", "D-pad: select   A: choose"),
        };
        centered(hint, 0.0, w, h - 18.0, 18.0, DIM_TEXT);

        match clicked.or(keys.confirm.then_some(self.selected)) {
            Some(i) => {
                self.notice = None;
                self.choose(entries[i])
            }
            None => Action::None,
        }
    }

    /// The class page: an overview of each class and what it starts with, and the
    /// way into a new run. Left and right switch class once there is more than one.
    fn class_page(&mut self, keys: &Keys, tiles: &Tileset, profile: &Profile) -> Action {
        if keys.back {
            self.back_to_main();
            return Action::None;
        }
        let count = class::ALL.len();
        self.class = (self.class + keys.right as usize + count - keys.left as usize) % count;
        // Vows open once the bell has been rung, between beginning and going back.
        let vows_open = profile.bell_rung;
        let row_count = if vows_open { 3 } else { 2 };
        self.navigate(keys, row_count);
        let class = &class::ALL[self.class];
        // The daily descent says which day's dungeon it is.
        let note_h = if self.daily { 44.0 } else { 0.0 };

        let pw = (screen_width() - 32.0).min(720.0);
        let inner = pw - 2.0 * PAD;
        // Shrink the text until the page fits the window.
        let mut size = 19.0;
        let (ops, content_h) = loop {
            let (ops, h) = class_layout(class, count, inner, size);
            let rows_h = row_count as f32 * ROW_H;
            if HEADER_H + h + note_h + rows_h + FOOTER_H <= screen_height() - 16.0 || size <= 13.0 {
                break (ops, h);
            }
            size -= 1.0;
        };
        let ph = HEADER_H + content_h + note_h + row_count as f32 * ROW_H + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title(if self.daily { "THE DAILY DESCENT" } else { "CHOOSE YOUR CALLING" }, x, y, pw);
        let top = y + HEADER_H;
        for op in &ops {
            let tx = if op.center {
                x + PAD + ((inner - measure_text(&op.text, None, op.size as u16, 1.0).width) / 2.0).round()
            } else {
                x + PAD + op.x
            };
            shadow_text(&op.text, tx, top + op.y, op.size, op.color);
        }
        // The class's figure beside its overview.
        let scale = 6.0;
        let sprite = ts::geared(class.sprite, class.start.weapon, class.start.armor, None);
        let (fx, fy) = (x + PAD + 4.0, top + size * 4.4);
        tiles.draw(sprite, fx, fy, scale, WHITE, false);
        // Below it, the figure as Mara's gear is bought, a tier at a time (if it has art for gear).
        // Every other tier, so the row stays beside the portrait and clear of the text: first, middle, last.
        let ladder: Vec<usize> =
            (1..ts::GEAR_TIERS as u8).step_by(2).map(|t| ts::geared(class.sprite, t, t, None)).collect();
        if ladder.iter().all(|&cell| cell != class.sprite) {
            let below = fy + TILE * scale;
            shadow_text("In Mara's gear", fx - 2.0, below + size * 1.1, size * 0.75, DIM_TEXT);
            for (i, &cell) in ladder.iter().enumerate() {
                tiles.draw(cell, fx - 2.0 + i as f32 * 33.0, below + size * 1.4, 4.0, WHITE, false);
            }
        }

        if self.daily {
            let day = profile::today();
            let best = profile.daily_best(day).map_or("none yet".to_string(), |d| format!("depth {d}"));
            let line =
                format!("{}  -  the same dungeon for all, today  -  your best: {best}", profile::date_string(day));
            centered(&line, x, pw, top + content_h + 24.0, 18.0, BODY_TEXT);
        }
        let vows = if self.vows.is_empty() { "None".to_string() } else { format!("{} sworn", self.vows.len()) };
        let mut rows = vec![("Begin".to_string(), None)];
        if vows_open {
            rows.push(("Vows".to_string(), Some(vows)));
        }
        rows.push(("Back".to_string(), None));
        let clicked = self.list(x + PAD, top + content_h + note_h, inner, &rows);
        let hint = if count > 1 {
            gamepad::hint(
                "A/D: class   W/S: select   Enter: choose   Esc: back",
                "D-pad: select or change class   A: choose   B: back",
            )
        } else {
            gamepad::hint("W/S: select   Enter: choose   Esc: back", "D-pad: select   A: choose   B: back")
        };
        footer(x, y, pw, ph, hint);
        match clicked.or(keys.confirm.then_some(self.selected)) {
            Some(0) => {
                self.open = false;
                if self.daily { Action::NewDaily(self.class) } else { Action::NewRun(self.class) }
            }
            Some(1) if vows_open => {
                self.goto(Page::Vows);
                Action::None
            }
            Some(_) => {
                self.back_to_main();
                Action::None
            }
            None => Action::None,
        }
    }

    /// The vows page: handicaps to swear for the next run, each a toggle.
    fn vows_page(&mut self, keys: &Keys) -> Action {
        let count = vow::ALL.len();
        let back = |menu: &mut Self| {
            // Return to the class page, on its Vows row.
            menu.goto(Page::Class);
            menu.selected = 1;
        };
        if keys.back {
            back(self);
            return Action::None;
        }
        self.navigate(keys, count + 1);
        let pw = (screen_width() - 32.0).min(640.0);
        let inner = pw - 2.0 * PAD;
        let blurb_size = 18.0;
        let blurb_h = vow::ALL.iter().map(|i| wrap(i.blurb, inner, blurb_size).len()).max().unwrap_or(1) as f32 * 24.0;
        let ph = HEADER_H + (count + 1) as f32 * ROW_H + blurb_h + 40.0 + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title("SWEAR VOWS", x, y, pw);
        let mut rows: Vec<(String, Option<String>)> = vow::ALL
            .iter()
            .map(|i| (i.name.to_string(), Some(if self.vows.contains(&i.vow) { "Sworn" } else { "-" }.to_string())))
            .collect();
        rows.push(("Done".to_string(), None));
        let clicked = self.list(x + PAD, y + HEADER_H, inner, &rows);
        let blurb_y = y + HEADER_H + rows.len() as f32 * ROW_H + 30.0;
        let text = match vow::ALL.get(self.selected) {
            Some(info) => info.blurb,
            None => "A vow is a handicap, sworn before the stair. It is marked on the run in your history.",
        };
        for (i, line) in wrap(text, inner, blurb_size).iter().enumerate() {
            shadow_text(line, x + PAD, blurb_y + i as f32 * 24.0, blurb_size, DIM_TEXT);
        }
        footer(x, y, pw, ph, "W/S: select   Enter: swear or forswear   Esc: back");
        match clicked.or(keys.confirm.then_some(self.selected)) {
            Some(i) if i < count => {
                let vow = vow::ALL[i].vow;
                match self.vows.iter().position(|&v| v == vow) {
                    Some(at) => {
                        self.vows.remove(at);
                    }
                    None => self.vows.push(vow),
                }
                self.sounds.push(Sfx::MenuConfirm);
            }
            Some(_) => back(self),
            None => {}
        }
        Action::None
    }

    /// The history page: past runs, newest first, and the best depth.
    fn history_page(&mut self, keys: &Keys, profile: &Profile) -> Action {
        if keys.back {
            self.back_to_main();
            return Action::None;
        }
        const RUN_H: f32 = 50.0;
        let runs = profile.history.len();
        let pw = (screen_width() - 32.0).min(760.0);
        let inner = pw - 2.0 * PAD;
        // As many runs as the window fits, up to ten.
        let room = screen_height() - 16.0 - HEADER_H - 56.0 - ROW_H - FOOTER_H;
        let shown = ((room / RUN_H) as usize).clamp(3, 10).min(runs.max(1));
        let list_h = shown as f32 * RUN_H;
        let ph = HEADER_H + 56.0 + list_h + ROW_H + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title("RUN HISTORY", x, y, pw);

        let max_scroll = runs.saturating_sub(shown);
        let wheel = mouse_wheel().1;
        if keys.up || wheel > 0.0 {
            self.scroll = self.scroll.saturating_sub(1);
        }
        if keys.down || wheel < 0.0 {
            self.scroll = (self.scroll + 1).min(max_scroll);
        }

        let summary = if runs == 0 {
            "No runs yet".to_string()
        } else {
            let daily = profile.daily_runs();
            let daily = if daily > 0 { format!("  -  {daily} daily") } else { String::new() };
            format!("Best depth {}  -  {runs} runs{daily}", profile.best_depth)
        };
        centered(&summary, x, pw, y + HEADER_H + 22.0, 20.0, GOLD_TEXT);
        let top = y + HEADER_H + 56.0;
        if runs == 0 {
            centered("Your first descent will be written here.", x, pw, top + 30.0, 18.0, DIM_TEXT);
        }
        for (i, run) in profile.history.iter().rev().skip(self.scroll).take(shown).enumerate() {
            let row_y = top + i as f32 * RUN_H;
            let head = format!(
                "{}    Depth {}    Level {}    {}",
                profile::date_string(run.day),
                run.depth,
                run.level,
                profile::clock(run.time)
            );
            shadow_text(&head, x + PAD, row_y + 20.0, 20.0, BODY_TEXT);
            shadow_text(&run.cause(), x + PAD, row_y + 40.0, 17.0, DIM_TEXT);
            let tags = run.tags().join("  -  ");
            let tw = measure_text(&tags, None, 17, 1.0).width;
            shadow_text(&tags, x + pw - PAD - tw, row_y + 40.0, 17.0, GOLD_TEXT);
            draw_rectangle(x + PAD, row_y + RUN_H - 3.0, inner, 1.0, Color::new(0.95, 0.78, 0.4, 0.12));
        }
        if max_scroll > 0 {
            let note = format!("{}-{} of {runs}", self.scroll + 1, self.scroll + shown);
            let nw = measure_text(&note, None, 18, 1.0).width;
            shadow_text(&note, x + pw - PAD - nw, y + HEADER_H + 22.0, 18.0, DIM_TEXT);
        }
        let panel_bottom = top + list_h;
        self.selected = 0;
        let rows = [("Back".to_string(), None)];
        let clicked = self.list(x + PAD, panel_bottom, inner, &rows);
        footer(x, y, pw, ph, if max_scroll > 0 { "W/S: scroll   Enter or Esc: back" } else { "Enter or Esc: back" });
        if clicked.is_some() || keys.confirm {
            self.back_to_main();
        }
        Action::None
    }

    fn goto(&mut self, page: Page) {
        self.page = page;
        self.selected = 0;
        self.scroll = 0;
    }

    fn options_page(&mut self, keys: &Keys, s: &mut Settings) -> Action {
        if keys.back {
            self.back_to_main();
            return Action::None;
        }
        const BACK: usize = 11;
        self.navigate(keys, BACK + 1);

        let on_off = |b: bool| Some(if b { "On" } else { "Off" }.to_string());
        let percent = |v: f32| Some(format!("<  {}%  >", (v * 100.0).round() as i32));
        let rows = vec![
            ("Zoom".to_string(), Some(format!("<  {}x  >", s.zoom as i32))),
            ("Master volume".to_string(), percent(s.master)),
            ("Effects volume".to_string(), percent(s.effects)),
            ("Ambience volume".to_string(), percent(s.ambience)),
            ("Minimap".to_string(), on_off(s.minimap)),
            ("Screen shake".to_string(), on_off(s.screen_shake)),
            ("Tilt-shift".to_string(), on_off(s.tilt_shift)),
            ("Outlines".to_string(), on_off(s.outlines)),
            ("Ambient motion".to_string(), on_off(s.ambient)),
            ("Fullscreen".to_string(), on_off(s.fullscreen)),
            (
                "Text size".to_string(),
                Some(format!("<  {}  >", crate::ui::SIZES[s.text_size.min(crate::ui::SIZES.len() - 1)].0)),
            ),
            ("Back".to_string(), None),
        ];
        let pw = 460.0;
        let ph = HEADER_H + rows.len() as f32 * ROW_H + FOOTER_H + 12.0;
        let (x, y) = panel(pw, ph);
        page_title("OPTIONS", x, y, pw);
        let clicked = self.list(x + PAD, y + HEADER_H, pw - 2.0 * PAD, &rows);
        footer(
            x,
            y,
            pw,
            ph,
            gamepad::hint(
                "W/S: select   A/D or Enter: change   Esc: back",
                "D-pad: select or change   A: change   B: back",
            ),
        );

        let activated = clicked.or(keys.confirm.then_some(self.selected));
        let step = keys.right as i32 - keys.left as i32;
        match self.selected {
            0 if step != 0 => s.zoom_by(step as f32),
            // Clicking or confirming zoom cycles through the levels.
            0 if activated.is_some() => s.zoom = if s.zoom >= MAX_ZOOM { MIN_ZOOM } else { s.zoom + 1.0 },
            1..=3 if step != 0 || activated.is_some() => {
                let volume = match self.selected {
                    1 => &mut s.master,
                    2 => &mut s.effects,
                    _ => &mut s.ambience,
                };
                // Arrows step by 10%; clicking or confirming cycles, wrapping to 0.
                let next = if step != 0 { *volume + step as f32 * 0.1 } else { (*volume + 0.1) % 1.05 };
                *volume = (next.clamp(0.0, 1.0) * 10.0).round() / 10.0;
            }
            4..=9 if step != 0 || activated.is_some() => match self.selected {
                4 => s.minimap = !s.minimap,
                5 => s.screen_shake = !s.screen_shake,
                6 => s.tilt_shift = !s.tilt_shift,
                7 => s.outlines = !s.outlines,
                8 => s.ambient = !s.ambient,
                _ => s.toggle_fullscreen(),
            },
            10 if step != 0 || activated.is_some() => {
                let n = crate::ui::SIZES.len() as i32;
                s.text_size = (s.text_size as i32 + if step != 0 { step } else { 1 }).rem_euclid(n) as usize;
            }
            BACK if activated.is_some() => self.back_to_main(),
            _ => {}
        }
        Action::None
    }

    /// Edric's records: the bestiary and the torn pages as two tabs, with the
    /// selected entry written out beside the list.
    fn records_page(&mut self, keys: &Keys, game: &Game) -> Action {
        if keys.back {
            self.back_to_main();
            return Action::None;
        }
        let records = &game.records;
        let beasts = records::beasts();
        let pages = lore::TORN_PAGES;
        let tabs = [
            format!("Bestiary  {}/{}", beasts.iter().filter(|(_, e)| records.kills_of(e.id) > 0).count(), beasts.len()),
            format!("Torn pages  {}/{}", pages.len() - records.pages_left(), pages.len()),
        ];

        let pw = (screen_width() - 32.0).min(900.0);
        let inner = pw - 2.0 * PAD;
        let list_w = (inner * 0.34).round();
        let detail_w = inner - list_w - 28.0;
        let (tab_h, row_h, size) = (40.0, 34.0, 18.0);

        // A/D or a click on a tab switches between them.
        let tab_rect = |i: usize| Rect::new(PAD + i as f32 * inner / 2.0, HEADER_H - 6.0, inner / 2.0, tab_h - 4.0);
        let tab = self.records_tab;
        if keys.left || keys.right {
            self.records_tab = 1 - tab;
            self.selected = 0;
        }
        let bestiary = self.records_tab == 0;

        // Every entry's text is laid out up front, on both tabs, so the panel keeps one size
        // as the selection moves and the tabs change.
        let beast_layouts: Vec<_> = beasts.iter().map(|b| beast_layout(b, records, detail_w, size)).collect();
        let page_layouts: Vec<_> = pages.iter().map(|p| page_layout(p, records, detail_w, size)).collect();
        let tallest = |layouts: &[(Vec<Op>, f32)]| layouts.iter().map(|l| l.1).fold(0.0, f32::max);
        let count = if bestiary { beasts.len() } else { pages.len() };
        self.selected = self.selected.min(count - 1);
        self.navigate(keys, count);
        let rows_h = beasts.len().max(pages.len()) as f32 * row_h;
        let content_h = rows_h.max(tallest(&beast_layouts)).max(tallest(&page_layouts));
        let ph = HEADER_H + tab_h + content_h + 16.0 + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title("EDRIC'S RECORDS", x, y, pw);
        for (i, label) in tabs.iter().enumerate() {
            let r = tab_rect(i);
            let (color, selected) = if i == self.records_tab { (GOLD_TEXT, true) } else { (DIM_TEXT, false) };
            centered(label, x + r.x, r.w, y + r.y + 24.0, 22.0, color);
            if selected {
                draw_rectangle(x + r.x + r.w * 0.2, y + r.y + 32.0, r.w * 0.6, 2.0, GOLD_TEXT);
            } else if is_mouse_button_pressed(MouseButton::Left)
                && Rect::new(x + r.x, y + r.y, r.w, r.h).contains(mouse_position().into())
            {
                self.records_tab = i;
                self.selected = 0;
            }
        }

        let top = y + HEADER_H + tab_h;
        let rows: Vec<(String, Option<String>)> = if bestiary {
            beasts
                .iter()
                .map(|(_, e)| match records.kills_of(e.id) {
                    0 => ("- - -".to_string(), None),
                    n => (e.name.to_string(), Some(n.to_string())),
                })
                .collect()
        } else {
            pages.iter().map(|p| (if records.has_page(p.id) { p.title } else { "- - -" }.to_string(), None)).collect()
        };
        self.list_sized(x + PAD, top, list_w, &rows, row_h, 20.0);
        let divider_x = x + PAD + list_w + 14.0;
        draw_rectangle(divider_x, top + 4.0, 1.0, content_h - 8.0, Color::new(0.95, 0.78, 0.4, 0.2));
        let layouts = if bestiary { &beast_layouts } else { &page_layouts };
        for op in &layouts[self.selected.min(count - 1)].0 {
            shadow_text(&op.text, divider_x + 14.0 + op.x, top + op.y, op.size, op.color);
        }
        footer(x, y, pw, ph, "A/D: bestiary or torn pages   W/S: select   Esc: back");
        Action::None
    }

    fn developer_page(&mut self, keys: &Keys, assets: &str, sounds: &str) -> Action {
        if keys.back {
            self.back_to_main();
            return Action::None;
        }
        self.navigate(keys, 3);
        let pw = (screen_width() - 32.0).min(560.0);
        let notes = [
            assets,
            "Generated assets are cached on first run and reused after. Regenerating deletes the cache, rolls new ones, and starts a new run.",
            sounds,
        ];
        let lines: Vec<String> = notes.iter().flat_map(|n| wrap(n, pw - 2.0 * PAD, 18.0)).collect();
        let text_h = lines.len() as f32 * 24.0 + 16.0;
        let ph = HEADER_H + text_h + 3.0 * ROW_H + FOOTER_H + 8.0;
        let (x, y) = panel(pw, ph);
        page_title("DEVELOPER", x, y, pw);
        for (i, line) in lines.iter().enumerate() {
            let color = if i == 0 || line.starts_with("Sounds:") { BODY_TEXT } else { DIM_TEXT };
            shadow_text(line, x + PAD, y + HEADER_H + 14.0 + i as f32 * 24.0, 18.0, color);
        }
        let rows = [
            ("Regenerate assets & restart".to_string(), None),
            ("Reload sounds".to_string(), None),
            ("Back".to_string(), None),
        ];
        let clicked = self.list(x + PAD, y + HEADER_H + text_h, pw - 2.0 * PAD, &rows);
        footer(
            x,
            y,
            pw,
            ph,
            gamepad::hint("W/S: select   Enter: choose   Esc: back", "D-pad: select   A: choose   B: back"),
        );
        match clicked.or(keys.confirm.then_some(self.selected)) {
            Some(0) => {
                self.open = false;
                Action::RegenerateAssets
            }
            Some(1) => Action::ReloadSounds,
            Some(2) => {
                self.back_to_main();
                Action::None
            }
            _ => Action::None,
        }
    }

    fn help_page(&mut self, keys: &Keys) -> Action {
        let sections = [("The Underkeep", lore::SETTING), ("Surviving", lore::TUTORIAL), ("Credits", lore::CREDITS)];
        self.text_page(keys, "HOW TO PLAY", &sections, false)
    }

    /// The journal: the objective and how the run stands, as `journal::sections` has it.
    fn journal_page(&mut self, keys: &Keys, game: &Game) -> Action {
        let sections = journal::sections(game);
        let paragraphs: Vec<(&str, Vec<&str>)> =
            sections.iter().map(|s| (s.heading, s.lines.iter().map(String::as_str).collect())).collect();
        let sections: Vec<(&str, &[&str])> = paragraphs.iter().map(|(h, p)| (*h, p.as_slice())).collect();
        // The objective's first line is the thing to do; the rest is detail.
        self.text_page(keys, "JOURNAL", &sections, true)
    }

    /// Headed text to read, always at a readable size: what doesn't fit the window goes on further
    /// pages. With `lead`, the first line under each heading stands out.
    fn text_page(&mut self, keys: &Keys, title: &str, sections: &[(&str, &[&str])], lead: bool) -> Action {
        let size = 20.0;
        let pw = (screen_width() - 32.0).min(860.0);
        let (layout, _) = layout_sections(sections, pw - 2.0 * PAD, size);
        let room = screen_height() - 16.0 - HEADER_H - ROW_H - FOOTER_H - size * 0.8;
        let pages = paginate(&layout, room, size * 1.4);

        let wheel = mouse_wheel().1;
        self.scroll = self.scroll.min(pages.len() - 1);
        if keys.up || keys.left || wheel > 0.0 {
            self.scroll = self.scroll.saturating_sub(1);
        } else if keys.down || keys.right || wheel < 0.0 {
            self.scroll = (self.scroll + 1).min(pages.len() - 1);
        }

        // Every page takes the tallest one's height, so the panel holds still as they turn.
        let page_h = |r: &std::ops::Range<usize>| layout[r.end - 1].1 - layout[r.start].1 + size * 1.4;
        let content_h = pages.iter().map(page_h).fold(0.0, f32::max) + size * 0.8;
        let ph = HEADER_H + content_h + ROW_H + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title(title, x, y, pw);
        let page = pages[self.scroll].clone();
        let shift = layout[page.start].1 - size * 1.4;
        for i in page {
            let (text, dy, heading) = &layout[i];
            let (s, c) = if *heading {
                (size * 1.15, GOLD_TEXT)
            } else if lead && i > 0 && layout[i - 1].2 {
                (size * 1.15, WHITE)
            } else {
                (size, BODY_TEXT)
            };
            shadow_text(text, x + PAD, y + HEADER_H + dy - shift, s, c);
        }
        let hint = if pages.len() > 1 {
            let note = format!("Page {} of {}", self.scroll + 1, pages.len());
            let nw = measure_text(&note, None, 18, 1.0).width;
            shadow_text(&note, x + pw - PAD - nw, y + 46.0, 18.0, DIM_TEXT);
            gamepad::hint("A/D or wheel: turn the page   Enter or Esc: back", "D-pad: turn the page   A or B: back")
        } else {
            back_hint()
        };
        self.back_row(keys, x, y + HEADER_H + content_h, pw, ph, hint)
    }

    /// The curios carried, seen lying about this run and met before: a list, and beside it
    /// what the one selected does, what it costs if it is cursed, and a way to put it down.
    fn trinkets_page(&mut self, keys: &Keys, tiles: &Tileset, game: &Game) -> Action {
        if keys.back || is_key_pressed(KeyCode::T) {
            if self.direct {
                self.open = false;
            } else {
                self.back_to_main();
            }
            return Action::None;
        }
        let known = game.known_curios();
        let count = known.len();
        self.selected = self.selected.min(count.saturating_sub(1));
        if count > 0 {
            self.navigate(keys, count);
        }

        let pw = (screen_width() - 32.0).min(960.0);
        let inner = pw - 2.0 * PAD;
        let list_w = (inner * 0.45).round();
        let detail_w = inner - list_w - 28.0;
        let (sub_h, row_h, size) = (34.0, 36.0, 20.0);
        // Every curio is laid out up front, so the panel keeps one size as the selection moves.
        let layouts: Vec<_> = known.iter().map(|&(id, at)| trinket_layout(id, at, game, detail_w, size)).collect();
        let tallest = layouts.iter().map(|l| l.1).fold(0.0, f32::max);
        let content_h = (count as f32 * row_h).max(tallest + ROW_H + 8.0).max(200.0);
        let ph = HEADER_H + sub_h + content_h + 16.0 + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title("TRINKETS", x, y, pw);
        let carried = game.curios.len();
        let tally = format!("Carrying {carried} of {}.  Met {count} of {}.", curio::MAX_CARRIED, curio::ALL.len());
        centered(&tally, x, pw, y + HEADER_H + 6.0, size, DIM_TEXT);
        let top = y + HEADER_H + sub_h;
        if count == 0 {
            for (i, line) in wrap(lore::NO_TRINKETS, inner, size + 2.0).iter().enumerate() {
                centered(line, x, pw, top + 60.0 + i as f32 * 28.0, size + 2.0, BODY_TEXT);
            }
            footer(x, y, pw, ph, gamepad::hint("Esc: back", "B: back"));
            return Action::None;
        }

        let rows: Vec<(String, Option<String>)> = known
            .iter()
            .map(|&(id, at)| {
                let place = match at {
                    Whereabouts::Carried => Some("carried".to_string()),
                    Whereabouts::Lying(depth) if depth == game.depth => Some("nearby".to_string()),
                    Whereabouts::Lying(0) => Some("in town".to_string()),
                    Whereabouts::Lying(depth) => Some(format!("depth {depth}")),
                    Whereabouts::Known => None,
                };
                (id.curio().name.to_string(), place)
            })
            .collect();
        self.list_sized(x + PAD, top, list_w, &rows, row_h, 20.0);
        let divider_x = x + PAD + list_w + 14.0;
        draw_rectangle(divider_x, top + 4.0, 1.0, content_h - 8.0, Color::new(0.95, 0.78, 0.4, 0.2));

        let (id, _) = known[self.selected];
        let left = divider_x + 14.0;
        tiles.draw(id.curio().sprite, left, top + 2.0, TRINKET_ICON / TILE, WHITE, false);
        for op in &layouts[self.selected].0 {
            shadow_text(&op.text, left + op.x, top + op.y, op.size, op.color);
        }
        let droppable = game.can_drop(id);
        let mut dropped = false;
        if droppable {
            let button = Rect::new(left, top + content_h - ROW_H, detail_w, ROW_H - 6.0);
            let over = button.contains(mouse_position().into());
            draw_rectangle(
                button.x,
                button.y,
                button.w,
                button.h,
                Color::new(1.0, 0.85, 0.5, if over { 0.2 } else { 0.1 }),
            );
            centered("Put it down", button.x, button.w, button.y + 23.0, 20.0, GOLD_TEXT);
            dropped = keys.confirm || (over && is_mouse_button_pressed(MouseButton::Left));
        }
        let hint = if droppable {
            gamepad::hint("W/S: select   Enter: put down   Esc: back", "D-pad: select   A: put down   B: back")
        } else {
            gamepad::hint("W/S: select   Esc: back", "D-pad: select   B: back")
        };
        footer(x, y, pw, ph, hint);
        if dropped {
            // It heads the list of what isn't carried now; follow it there, so that a second
            // press can't put down another.
            self.selected = carried - 1;
            return Action::DropCurio(id);
        }
        Action::None
    }

    /// The feats: what each asks, and whether it has been earned.
    fn feats_page(&mut self, keys: &Keys, profile: &Profile) -> Action {
        let notebook = &profile.notebook;
        let pw = (screen_width() - 32.0).min(640.0);
        let inner = pw - 2.0 * PAD;
        let size = 20.0;
        let line_h = size * 1.4;
        // (text, baseline below the top, colour, size, right-aligned)
        let mut ops = Vec::new();
        let mut dy = 12.0;
        for feat in notebook::FEATS {
            let (name, how) = lore::feat_text(feat);
            let earned = notebook.has(feat);
            dy += line_h + 8.0;
            let (color, mark) = if earned { (GOLD_TEXT, "Earned") } else { (BODY_TEXT, "Not yet") };
            ops.push((name.to_string(), dy, color, size, false));
            ops.push((mark.to_string(), dy, if earned { GOLD_TEXT } else { DIM_TEXT }, size - 2.0, true));
            for line in wrap(how, inner, size - 2.0) {
                dy += line_h;
                ops.push((line, dy, DIM_TEXT, size - 2.0, false));
            }
        }
        dy += line_h + 8.0;
        let seen = format!("Hints shown so far: {} of {}.", notebook.hints_seen(), notebook::HINTS.len());
        ops.push((seen, dy, DIM_TEXT, size - 2.0, false));
        let content_h = dy + 12.0;
        let ph = HEADER_H + content_h + ROW_H + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title("FEATS", x, y, pw);
        for (text, dy, color, s, right) in &ops {
            let tx = if *right { x + pw - PAD - measure_text(text, None, *s as u16, 1.0).width } else { x + PAD };
            shadow_text(text, tx, y + HEADER_H + dy, *s, *color);
        }
        self.back_row(keys, x, y + HEADER_H + content_h, pw, ph, back_hint())
    }

    fn controls_page(&mut self, keys: &Keys) -> Action {
        let pw = (screen_width() - 32.0).min(800.0);
        let line = 30.0;
        let controls = if gamepad::active() { lore::PAD_CONTROLS } else { lore::CONTROLS };
        let content_h = controls.len() as f32 * line + 8.0;
        let ph = HEADER_H + content_h + ROW_H + FOOTER_H;
        let (x, y) = panel(pw, ph);
        page_title("CONTROLS", x, y, pw);
        let keys_w = controls.iter().map(|(k, _)| measure_text(k, None, 20, 1.0).width).fold(0.0, f32::max);
        let split = x + PAD + keys_w + 28.0;
        for (i, (keys_text, action)) in controls.iter().enumerate() {
            let row_y = y + HEADER_H + i as f32 * line + 20.0;
            shadow_text(keys_text, x + PAD, row_y, 20.0, GOLD_TEXT);
            shadow_text(action, split, row_y, 20.0, BODY_TEXT);
        }
        self.back_row(keys, x, y + HEADER_H + content_h, pw, ph, back_hint())
    }

    /// A lone "Back" button plus footer, shared by the text pages.
    fn back_row(&mut self, keys: &Keys, x: f32, row_y: f32, pw: f32, ph: f32, hint: &str) -> Action {
        self.selected = 0;
        let rows = [("Back".to_string(), None)];
        let clicked = self.list(x + PAD, row_y, pw - 2.0 * PAD, &rows);
        let panel_y = row_y + ROW_H + FOOTER_H - ph;
        footer(x, panel_y, pw, ph, hint);
        if clicked.is_some() || keys.confirm || keys.back {
            self.back_to_main();
        }
        Action::None
    }

    /// Draws selectable rows (label, optional value) and handles the mouse.
    /// Returns the index of a row clicked this frame.
    fn list(&mut self, x: f32, y: f32, w: f32, rows: &[(String, Option<String>)]) -> Option<usize> {
        self.list_sized(x, y, w, rows, ROW_H, 24.0)
    }

    /// `list` with its own row height and text size, for denser pages.
    fn list_sized(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        rows: &[(String, Option<String>)],
        row_h: f32,
        size: f32,
    ) -> Option<usize> {
        let mouse: Vec2 = mouse_position().into();
        let moved = self.last_mouse.is_some_and(|last| last != mouse);
        let mut clicked = None;
        for (i, (label, value)) in rows.iter().enumerate() {
            let rect = Rect::new(x, y + i as f32 * row_h, w, row_h);
            if rect.contains(mouse) {
                if moved {
                    self.selected = i;
                }
                if is_mouse_button_pressed(MouseButton::Left) {
                    self.selected = i;
                    clicked = Some(i);
                }
            }
            let selected = self.selected == i;
            if selected {
                draw_rectangle(rect.x, rect.y + 3.0, rect.w, rect.h - 6.0, Color::new(1.0, 0.85, 0.5, 0.08));
                draw_rectangle(rect.x, rect.y + 3.0, 3.0, rect.h - 6.0, GOLD_TEXT);
            }
            let color = if selected { GOLD_TEXT } else { BODY_TEXT };
            let baseline = rect.y + rect.h * 0.5 + size / 3.0;
            shadow_text(label, rect.x + 18.0, baseline, size, color);
            if let Some(value) = value {
                let vw = measure_text(value, None, size as u16, 1.0).width;
                shadow_text(value, rect.x + rect.w - vw - 12.0, baseline, size, color);
            }
        }
        clicked
    }
}

/// A line of text placed on the class page: `y` is the baseline below the page's
/// top, `x` the offset from its left edge (unless `center`ed on the page).
struct Op {
    x: f32,
    y: f32,
    text: String,
    size: f32,
    color: Color,
    center: bool,
}

/// Lays out the class page's text at font `size`: the class and its overview, its
/// starting template, kit and traits. Returns the lines and the height used.
fn class_layout(class: &Class, count: usize, inner: f32, size: f32) -> (Vec<Op>, f32) {
    let mut ops = Vec::new();
    let mut y = 0.0;
    let line_h = size * 1.35;
    let put = |ops: &mut Vec<Op>, x: f32, y: f32, text: &str, size: f32, color: Color, center: bool| {
        ops.push(Op { x, y, text: text.to_string(), size, color, center });
    };

    // Which class, with arrows to the others once there are some.
    y += size * 1.9;
    let name = if count > 1 { format!("<   {}   >", class.name) } else { class.name.to_string() };
    put(&mut ops, 0.0, y, &name, size * 1.5, GOLD_TEXT, true);
    y += line_h;
    put(&mut ops, 0.0, y, class.role, size, DIM_TEXT, true);

    // Overview, with room for the class's figure on the left.
    let figure = 16.0 * 6.0 + 16.0;
    let top = y + size * 0.6;
    let mut text_y = top;
    for (i, paragraph) in class.overview.iter().enumerate() {
        if i > 0 {
            text_y += size * 0.5;
        }
        for line in wrap(paragraph, inner - figure, size) {
            text_y += line_h;
            put(&mut ops, figure, text_y, &line, size, BODY_TEXT, false);
        }
    }
    y = text_y.max(top + figure + size) + size * 0.5;

    // The starting template.
    y += size * 1.2;
    put(&mut ops, 0.0, y, "Starting template", size * 1.15, GOLD_TEXT, false);
    y += size * 0.35;
    let t = &class.start;
    let stats = [
        ("Health", t.hp.to_string()),
        ("Attack", format!("{}-{}", t.atk.0, t.atk.1)),
        ("Gold", t.gold.to_string()),
        ("Potions", t.potions.to_string()),
    ];
    for pair in stats.chunks(2) {
        y += line_h;
        for (i, (label, value)) in pair.iter().enumerate() {
            let x = i as f32 * inner * 0.5;
            put(&mut ops, x, y, label, size, DIM_TEXT, false);
            put(&mut ops, x + inner * 0.2, y, value, size, BODY_TEXT, false);
        }
    }
    y += line_h;
    let growth = format!("Each level: +{} health, +{} attack, and a full heal", t.hp_per_level, t.atk_per_level);
    put(&mut ops, 0.0, y, &growth, size, DIM_TEXT, false);
    for item in class.kit {
        y += line_h;
        put(&mut ops, 0.0, y, &format!("-  {item}"), size, BODY_TEXT, false);
    }

    // What sets it apart.
    y += size * 0.8;
    for (name, what) in class.traits {
        let lead = measure_text(name, None, size as u16, 1.0).width + 12.0;
        let lines = wrap(what, inner - lead, size);
        y += line_h;
        put(&mut ops, 0.0, y, name, size, GOLD_TEXT, false);
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                y += line_h;
            }
            put(&mut ops, lead, y, line, size, BODY_TEXT, false);
        }
    }
    (ops, y + size * 0.8)
}

/// Lays out one creature's entry in the bestiary at font `size`: what Edric has
/// written so far, and what is still to come. Returns the lines and the height used.
fn beast_layout(
    beast: &(crate::game::Kind, &lore::BeastEntry),
    records: &records::Records,
    width: f32,
    size: f32,
) -> (Vec<Op>, f32) {
    let (kind, e) = beast;
    let kills = records.kills_of(e.id);
    let mut ops = Vec::new();
    let line_h = size * 1.35;
    let mut y = size * 1.4;
    let put = |ops: &mut Vec<Op>, x: f32, y: f32, text: &str, size: f32, color: Color| {
        ops.push(Op { x, y, text: text.to_string(), size, color, center: false });
    };
    if kills == 0 {
        put(&mut ops, 0.0, y, "Not yet recorded", size * 1.3, GOLD_TEXT);
        for line in wrap("Slay one and Edric will write it up.", width, size) {
            y += line_h * 1.3;
            put(&mut ops, 0.0, y, &line, size, DIM_TEXT);
        }
        return (ops, y + size);
    }
    put(&mut ops, 0.0, y, e.name, size * 1.3, GOLD_TEXT);
    y += line_h * 0.9;
    let slain = if kills == 1 { "Slain once".to_string() } else { format!("Slain {kills} times") };
    put(&mut ops, 0.0, y, &slain, size * 0.9, DIM_TEXT);
    y += size * 0.3;
    for line in wrap(e.entry, width, size) {
        y += line_h;
        put(&mut ops, 0.0, y, &line, size, BODY_TEXT);
    }
    // Only creatures that can be slain over and over have more to learn.
    let Some((by, note)) = e.note else { return (ops, y + size) };
    y += size * 0.6;
    if kills >= lore::KILLS_FOR_NUMBERS {
        y += line_h;
        put(&mut ops, 0.0, y, "Its numbers", size * 1.1, GOLD_TEXT);
        for pair in records::numbers(*kind).chunks(2) {
            y += line_h;
            for (i, (label, value)) in pair.iter().enumerate() {
                let x = i as f32 * width * 0.5;
                put(&mut ops, x, y, label, size * 0.9, DIM_TEXT);
                put(&mut ops, x + width * 0.17, y, value, size * 0.9, BODY_TEXT);
            }
        }
        y += line_h * 0.9;
        put(
            &mut ops,
            0.0,
            y,
            "Each depth below its first adds 3 health and a little to its blows.",
            size * 0.8,
            DIM_TEXT,
        );
    } else {
        y += line_h;
        let wait = format!("Its numbers follow after {} kills ({kills} so far).", lore::KILLS_FOR_NUMBERS);
        put(&mut ops, 0.0, y, &wait, size, DIM_TEXT);
    }
    y += size * 0.6;
    if kills >= lore::KILLS_FOR_NOTE {
        y += line_h;
        put(&mut ops, 0.0, y, by, size * 1.1, GOLD_TEXT);
        for line in wrap(note, width, size) {
            y += line_h;
            put(&mut ops, 0.0, y, &line, size, BODY_TEXT);
        }
    } else {
        y += line_h;
        let wait = format!("A further line follows after {} kills.", lore::KILLS_FOR_NOTE);
        put(&mut ops, 0.0, y, &wait, size, DIM_TEXT);
    }
    (ops, y + size)
}

/// Lays out one torn page: its text once found, else a hint of where to look.
fn page_layout(page: &lore::TornPage, records: &records::Records, width: f32, size: f32) -> (Vec<Op>, f32) {
    let mut ops = Vec::new();
    let line_h = size * 1.35;
    let mut y = size * 1.4;
    let put = |ops: &mut Vec<Op>, y: f32, text: &str, size: f32, color: Color| {
        ops.push(Op { x: 0.0, y, text: text.to_string(), size, color, center: false });
    };
    let found = records.has_page(page.id);
    put(&mut ops, y, if found { page.title } else { "Not yet found" }, size * 1.3, GOLD_TEXT);
    let body = if found {
        page.text.to_string()
    } else {
        "A page of the wardens' records, torn out and left lying.".to_string()
    };
    for line in wrap(&body, width, size) {
        y += line_h;
        put(&mut ops, y, &line, size, if found { BODY_TEXT } else { DIM_TEXT });
    }
    y += line_h * 1.6;
    let hint = if page.from == page.to {
        format!("Lies in a shrine on depth {}.", page.from)
    } else {
        format!("Lies in a shrine on depths {} to {}.", page.from, page.to)
    };
    put(&mut ops, y, &hint, size * 0.9, DIM_TEXT);
    (ops, y + size)
}

/// The curio's picture on the trinkets page, in pixels.
const TRINKET_ICON: f32 = 56.0;

/// Lays out what the trinkets page says of a curio at font `size`: its name beside its
/// picture, what it does, what it costs, and where it is. Returns the lines and the height used.
fn trinket_layout(id: CurioId, at: Whereabouts, game: &Game, width: f32, size: f32) -> (Vec<Op>, f32) {
    let c = id.curio();
    let line_h = size * 1.35;
    let mut ops = Vec::new();
    let put = |ops: &mut Vec<Op>, x: f32, y: f32, text: &str, size: f32, color: Color| {
        ops.push(Op { x, y, text: text.to_string(), size, color, center: false });
    };
    let beside = TRINKET_ICON + 14.0;
    put(&mut ops, beside, 26.0, c.name, size * 1.25, if c.curse.is_some() { CURSE_TEXT } else { GOLD_TEXT });
    let place = match at {
        Whereabouts::Carried => "In your pouch".to_string(),
        Whereabouts::Lying(depth) if depth == game.depth => "Lying on this level".to_string(),
        Whereabouts::Lying(0) => "Lying in Hollowmere".to_string(),
        Whereabouts::Lying(depth) => format!("Lying on depth {depth}"),
        Whereabouts::Known => "Not found on this run".to_string(),
    };
    put(&mut ops, beside, 48.0, &place, size * 0.9, DIM_TEXT);
    let mut y = TRINKET_ICON + 8.0;
    for line in wrap(c.blurb, width, size) {
        y += line_h;
        put(&mut ops, 0.0, y, &line, size, BODY_TEXT);
    }
    if id == CurioId::PellsFleece && at == Whereabouts::Carried && !game.fleece_ready() {
        y += line_h;
        put(&mut ops, 0.0, y, "Spent on this level.", size, DIM_TEXT);
    }
    if let Some(cost) = c.curse {
        y += size * 0.5;
        for line in wrap(cost, width, size) {
            y += line_h;
            put(&mut ops, 0.0, y, &line, size, CURSE_TEXT);
        }
        y += size * 0.5;
        for line in wrap(lore::CURSED, width, size) {
            y += line_h;
            put(&mut ops, 0.0, y, &line, size, DIM_TEXT);
        }
    }
    (ops, y + size)
}

/// Draws a centered panel and returns its top-left corner.
pub(crate) fn panel(w: f32, h: f32) -> (f32, f32) {
    let x = ((screen_width() - w) / 2.0).round();
    let y = ((screen_height() - h) / 2.0).round().max(8.0);
    draw_rectangle(x + 6.0, y + 8.0, w, h, Color::new(0.0, 0.0, 0.0, 0.5));
    draw_rectangle(x, y, w, h, Color::new(0.07, 0.065, 0.09, 0.97));
    draw_rectangle_lines(x, y, w, h, 2.0, Color::new(0.95, 0.78, 0.4, 0.35));
    (x, y)
}

fn page_title(title: &str, x: f32, y: f32, pw: f32) {
    centered(title, x, pw, y + 48.0, 32.0, GOLD_TEXT);
    divider(x, pw, y + 66.0);
}

fn divider(x: f32, pw: f32, y: f32) {
    draw_rectangle(x + PAD, y, pw - 2.0 * PAD, 1.0, Color::new(0.95, 0.78, 0.4, 0.25));
}

pub(crate) fn footer(x: f32, y: f32, pw: f32, ph: f32, hint: &str) {
    centered(hint, x, pw, y + ph - 18.0, 18.0, DIM_TEXT);
}

pub(crate) fn centered(text: &str, x: f32, w: f32, baseline: f32, size: f32, color: Color) {
    let tw = measure_text(text, None, size as u16, 1.0).width;
    shadow_text(text, (x + (w - tw) / 2.0).round(), baseline, size, color);
}

/// Word-wraps headed sections of paragraphs. Returns (line, baseline offset,
/// is_heading) for each line, plus the total height.
fn layout_sections(sections: &[(&str, &[&str])], width: f32, size: f32) -> (Vec<(String, f32, bool)>, f32) {
    let mut out = Vec::new();
    let line_h = size * 1.35;
    let mut y = 0.0;
    for (si, (heading, paragraphs)) in sections.iter().enumerate() {
        if si > 0 {
            y += size * 0.8;
        }
        y += size * 1.4;
        out.push((heading.to_string(), y, true));
        y += size * 0.3;
        for (pi, paragraph) in paragraphs.iter().enumerate() {
            if pi > 0 {
                y += size * 0.5;
            }
            for line in wrap(paragraph, width, size) {
                y += line_h;
                out.push((line, y, false));
            }
        }
    }
    (out, y + size * 0.8)
}

/// Splits laid-out lines into pages at most `room` tall, where a page's first line takes `first`.
/// A heading is never left alone at the foot of a page. Always at least one page.
fn paginate(lines: &[(String, f32, bool)], room: f32, first: f32) -> Vec<std::ops::Range<usize>> {
    let mut pages = Vec::new();
    let mut start = 0;
    for i in 1..lines.len() {
        if lines[i].1 - lines[start].1 + first <= room {
            continue;
        }
        let cut = if i - 1 > start && lines[i - 1].2 { i - 1 } else { i };
        pages.push(start..cut);
        start = cut;
    }
    pages.push(start..lines.len());
    pages
}

/// The footer of a page with nothing to do but leave it.
fn back_hint() -> &'static str {
    gamepad::hint("Enter or Esc: back", "A or B: back")
}

pub(crate) fn wrap(text: &str, max_w: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && measure_text(&candidate, None, size as u16, 1.0).width > max_w {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_splits_into_pages_that_keep_every_line_and_no_stranded_heading() {
        let lines: Vec<_> = (0..40).map(|i| (format!("{i}"), i as f32 * 27.0, i % 7 == 0)).collect();
        for room in [30.0, 120.0, 216.0, 500.0, 5000.0] {
            let pages = paginate(&lines, room, 28.0);
            assert_eq!(pages.first().unwrap().start, 0);
            assert_eq!(pages.last().unwrap().end, lines.len());
            assert!(pages.windows(2).all(|w| w[0].end == w[1].start), "no line lost or repeated");
            for p in &pages {
                assert!(!p.is_empty());
                assert!(lines[p.end - 1].1 - lines[p.start].1 + 28.0 <= room.max(28.0), "page fits {room}");
                assert!(p.len() == 1 || !lines[p.end - 1].2, "heading stranded at {room}");
            }
        }
        assert_eq!(paginate(&lines, 5000.0, 28.0).len(), 1);
    }
}
