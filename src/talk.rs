//! Conversation and shop windows. Immediate-mode like the menu: each frame
//! handles input and draws. The game is paused while either is open.

use crate::game::{Game, Stock, WARES, Ware};
use crate::gamepad;
use crate::menu::{BODY_TEXT, DIM_TEXT, GOLD_TEXT, Keys, PAD, centered, footer, panel, wrap};
use crate::render::shadow_text;
use crate::restore;
use crate::sounds::Sfx;
use crate::tileset::Tileset;
use crate::townsfolk::{self, Slot};
use crate::ui::{self, measure_text, mouse_position, screen_height, screen_width};
use macroquad::prelude::*;

const NUMBER_KEYS: [KeyCode; 9] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
];

/// The conversation portraits, one for each of `townsfolk::ALL` in order.
pub struct Portraits(Vec<Texture2D>);

impl Portraits {
    pub fn load() -> Self {
        let load = |person: &townsfolk::Townsperson| {
            let texture = Texture2D::from_file_with_format(person.portrait, Some(ImageFormat::Png));
            texture.set_filter(FilterMode::Nearest);
            texture
        };
        Self(townsfolk::ALL.iter().map(load).collect())
    }
}

pub fn frame(g: &mut Game, tiles: &Tileset, portraits: &Portraits) {
    let Some(talk) = &g.talk else { return };
    if talk.shopping {
        shop(g, tiles);
    } else if talk.funding {
        fund(g);
    } else {
        conversation(g, portraits);
    }
}

/// Selection changes from the mouse only when it actually moves, so a resting
/// cursor doesn't fight the keyboard.
fn mouse_moved() -> bool {
    mouse_delta_position() != Vec2::ZERO
}

fn conversation(g: &mut Game, portraits: &Portraits) {
    let keys = Keys::read();
    let talk = g.talk.as_ref().expect("conversation open");
    let person = talk.person();
    let face = &portraits.0[talk.who];
    let text = talk.text(g.deepest);
    let labels: Vec<String> = if talk.choices().is_empty() {
        vec!["Continue".into()]
    } else {
        talk.choices().iter().map(|c| c.label.to_string()).collect()
    };
    let mut selected = talk.selected.min(labels.len() - 1);

    if keys.back {
        return g.end_talk();
    }
    if keys.up {
        selected = (selected + labels.len() - 1) % labels.len();
    }
    if keys.down {
        selected = (selected + 1) % labels.len();
    }
    let mut chosen = keys.confirm.then_some(selected);
    for (i, k) in NUMBER_KEYS.iter().enumerate().take(labels.len()) {
        if is_key_pressed(*k) {
            chosen = Some(i);
        }
    }

    // Layout: a box along the bottom of the screen with a portrait on the left.
    let (sw, sh) = (screen_width(), screen_height());
    let w = (sw - 32.0).min(880.0);
    let scale = ui::whole(3.0);
    let portrait = face.width() * scale;
    let text_x = PAD + portrait + 24.0;
    let lines: Vec<String> = text.lines().flat_map(|l| wrap(l, w - text_x - PAD, 22.0)).collect();
    let row_h = 32.0;
    let h = 64.0 + lines.len() as f32 * 28.0 + 12.0 + labels.len() as f32 * row_h + 48.0;
    let (x, y) = ((sw - w) / 2.0, sh - h - 24.0);
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.25));
    draw_rectangle(x + 6.0, y + 8.0, w, h, Color::new(0.0, 0.0, 0.0, 0.5));
    draw_rectangle(x, y, w, h, Color::new(0.07, 0.065, 0.09, 0.97));
    draw_rectangle_lines(x, y, w, h, 2.0, Color::new(0.95, 0.78, 0.4, 0.35));

    // Portrait.
    let (px, py) = (x + PAD, y + 24.0);
    let size = DrawTextureParams { dest_size: Some(vec2(portrait, portrait)), ..Default::default() };
    draw_texture_ex(face, px, py, WHITE, size);
    draw_rectangle_lines(px - 2.0, py - 2.0, portrait + 4.0, portrait + 4.0, 4.0, Color::new(0.95, 0.78, 0.4, 0.5));

    shadow_text(person.name, x + text_x, y + 46.0, 28.0, GOLD_TEXT);
    let name_w = measure_text(person.name, None, 28, 1.0).width;
    shadow_text(person.role, x + text_x + name_w + 14.0, y + 46.0, 18.0, DIM_TEXT);
    let mut ty = y + 64.0;
    for line in &lines {
        ty += 28.0;
        shadow_text(line, x + text_x, ty, 22.0, BODY_TEXT);
    }

    // Replies.
    let mouse: Vec2 = mouse_position().into();
    let rows_y = ty + 16.0;
    for (i, label) in labels.iter().enumerate() {
        let rect = Rect::new(x + text_x - 12.0, rows_y + i as f32 * row_h, w - text_x - PAD + 12.0, row_h);
        if rect.contains(mouse) {
            if mouse_moved() {
                selected = i;
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                chosen = Some(i);
            }
        }
        let active = i == selected;
        if active {
            draw_rectangle(rect.x, rect.y + 2.0, rect.w, rect.h - 4.0, Color::new(1.0, 0.85, 0.5, 0.08));
            draw_rectangle(rect.x, rect.y + 2.0, 3.0, rect.h - 4.0, GOLD_TEXT);
        }
        let color = if active { GOLD_TEXT } else { BODY_TEXT };
        shadow_text(&format!("{}. {label}", i + 1), rect.x + 14.0, rect.y + row_h * 0.5 + 7.0, 22.0, color);
    }
    footer(
        x,
        y,
        w,
        h,
        gamepad::hint("W/S: select   Enter or 1-9: reply   Esc: leave", "D-pad: select   A: reply   B: leave"),
    );

    if let Some(talk) = &mut g.talk
        && talk.selected != selected
    {
        talk.selected = selected;
        g.sounds.push((Sfx::MenuMove, 1.0));
    }
    if let Some(i) = chosen {
        g.talk_choose(i);
    }
}

fn shop(g: &mut Game, tiles: &Tileset) {
    let keys = Keys::read();
    // Q leaves too, like Esc.
    if keys.back || is_key_pressed(KeyCode::Q) {
        return g.end_talk();
    }
    let mut selected = g.talk.as_ref().map_or(0, |t| t.selected);
    if keys.up {
        selected = (selected + WARES.len() - 1) % WARES.len();
    }
    if keys.down {
        selected = (selected + 1) % WARES.len();
    }
    let mut chosen = keys.confirm.then_some(selected);

    let sw = screen_width();
    let w = (sw - 32.0).min(800.0);
    // The shelf is long enough now that rows shrink to fit a short window.
    let row_h = ((screen_height() - 240.0) / WARES.len() as f32).clamp(40.0, 58.0);
    let k = row_h / 58.0;
    let h = 132.0 + WARES.len() as f32 * row_h + 92.0;
    let (x, y) = panel(w, h);
    centered(&townsfolk::SHOP_NAME.to_uppercase(), x, w, y + 46.0, 30.0, GOLD_TEXT);
    let purse = format!("Gold: {}", g.gold);
    let pw = measure_text(&purse, None, 22, 1.0).width;
    shadow_text(&purse, x + w - PAD - pw, y + 88.0, 22.0, GOLD_TEXT);
    let kit = format!(
        "Wielding: {}   Wearing: {}",
        g.gear_name(Slot::Weapon).unwrap_or("Lamp-hook"),
        g.gear_name(Slot::Armor).unwrap_or("Work clothes")
    );
    shadow_text(&kit, x + PAD, y + 88.0, 18.0, DIM_TEXT);
    draw_rectangle(x + PAD, y + 104.0, w - 2.0 * PAD, 1.0, Color::new(0.95, 0.78, 0.4, 0.25));

    let mouse: Vec2 = mouse_position().into();
    let rows_y = y + 116.0;
    for (i, &ware) in WARES.iter().enumerate() {
        let rect = Rect::new(x + PAD, rows_y + i as f32 * row_h, w - 2.0 * PAD, row_h);
        if rect.contains(mouse) {
            if mouse_moved() {
                selected = i;
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                selected = i;
                chosen = Some(i);
            }
        }
        let active = i == selected;
        if active {
            draw_rectangle(rect.x, rect.y + 3.0, rect.w, rect.h - 6.0, Color::new(1.0, 0.85, 0.5, 0.08));
            draw_rectangle(rect.x, rect.y + 3.0, 3.0, rect.h - 6.0, GOLD_TEXT);
        }
        let stock = g.stock(ware);
        // Higher tiers get a steely, then a silvery, tint on the shared icon.
        let icon_tint = match ware {
            Ware::Gear(j) if townsfolk::GEAR[j].tier >= 5 => Color::new(1.0, 0.95, 0.75, 1.0),
            Ware::Gear(j) if townsfolk::GEAR[j].tier >= 3 => Color::new(0.9, 0.97, 1.0, 1.0),
            Ware::Gear(j) if townsfolk::GEAR[j].tier == 2 => Color::new(0.8, 0.88, 1.0, 1.0),
            _ => WHITE,
        };
        tiles.draw(ware.sprite(), rect.x + 14.0, rect.y + 13.0 * k, 4.0 * k, icon_tint, false);

        let dim = matches!(stock, Stock::Owned | Stock::Locked(_) | Stock::Foresworn | Stock::Full);
        let name_color = if dim {
            DIM_TEXT
        } else if active {
            GOLD_TEXT
        } else {
            BODY_TEXT
        };
        shadow_text(ware.name(), rect.x + 62.0 * k.max(0.8), rect.y + 26.0 * k, 22.0, name_color);
        shadow_text(ware.blurb(), rect.x + 62.0 * k.max(0.8), rect.y + 47.0 * k, 18.0, DIM_TEXT);

        let (status, color) = match stock {
            Stock::Owned => ("Owned".to_string(), Color::new(0.5, 0.8, 0.5, 1.0)),
            Stock::Full => ("Full".to_string(), Color::new(0.5, 0.8, 0.5, 1.0)),
            Stock::Locked(needed) => (format!("Needs {needed}"), DIM_TEXT),
            Stock::Foresworn => ("Foresworn".to_string(), DIM_TEXT),
            Stock::TooDear => (format!("{} gold", g.price(ware)), Color::new(0.85, 0.35, 0.3, 1.0)),
            Stock::Available => (format!("{} gold", g.price(ware)), GOLD_TEXT),
        };
        let sw = measure_text(&status, None, 20, 1.0).width;
        let sx = rect.x + rect.w - sw - 12.0;
        // The potion's price moves up to leave room for the count beneath it.
        let status_y = rect.y + if ware == Ware::Potion { 25.0 } else { 35.0 } * k;
        shadow_text(&status, sx, status_y, 20.0, color);
        if ware == Ware::Potion {
            let held = format!("Carrying {}/{}", g.potions, g.potion_cap());
            let hw = measure_text(&held, None, 18, 1.0).width;
            shadow_text(&held, rect.x + rect.w - hw - 12.0, rect.y + 52.0 * k, 18.0, DIM_TEXT);
        }
        // After the Warden, the list price sits struck through beside Mara's discounted one.
        if matches!(stock, Stock::TooDear | Stock::Available) && g.price(ware) != ware.price() {
            let list = ware.price().to_string();
            let lw = measure_text(&list, None, 18, 1.0).width;
            let lx = sx - lw - 10.0;
            shadow_text(&list, lx, status_y, 18.0, DIM_TEXT);
            draw_rectangle(lx - 1.0, status_y - 6.0 * k, lw + 2.0, 1.5, DIM_TEXT);
        }
    }

    let talk = g.talk.as_ref().expect("shop open");
    if let Some((notice, ok)) = &talk.notice {
        let color = if *ok { Color::new(0.55, 0.85, 0.55, 1.0) } else { Color::new(0.9, 0.45, 0.4, 1.0) };
        centered(notice, x, w, rows_y + WARES.len() as f32 * row_h + 30.0, 20.0, color);
    }
    footer(
        x,
        y,
        w,
        h,
        gamepad::hint("W/S: select   Enter, E or click: buy   Esc or Q: leave", "D-pad: select   A: buy   B: leave"),
    );

    if let Some(i) = chosen {
        let result = g.buy(WARES[i]);
        if let Some(talk) = &mut g.talk {
            talk.notice = Some(match result {
                Ok(text) => (text, true),
                Err(text) => (text, false),
            });
        }
    }
    if let Some(talk) = &mut g.talk
        && talk.selected != selected
    {
        talk.selected = selected;
        g.sounds.push((Sfx::MenuMove, 1.0));
    }
}

/// The window for giving gold to Hollowmere's restoration: the four pieces of the
/// town, how much of each has been given, and what the selected one is.
fn fund(g: &mut Game) {
    let keys = Keys::read();
    if keys.back || is_key_pressed(KeyCode::Q) {
        return g.end_talk();
    }
    let count = restore::ALL.len();
    let mut selected = g.talk.as_ref().map_or(0, |t| t.selected);
    if keys.up {
        selected = (selected + count - 1) % count;
    }
    if keys.down {
        selected = (selected + 1) % count;
    }
    let mut chosen = keys.confirm.then_some(selected);

    let sw = screen_width();
    let w = (sw - 32.0).min(800.0);
    let row_h = 52.0;
    let about = format!("{} {}", restore::ALL[selected].blurb, restore::ALL[selected].unlocks.line());
    let blurb_lines = wrap(&about, w - 2.0 * PAD, 18.0);
    let h = 132.0 + count as f32 * row_h + 28.0 + blurb_lines.len() as f32 * 22.0 + 92.0;
    let (x, y) = panel(w, h);
    centered("HOLLOWMERE'S RESTORATION", x, w, y + 46.0, 30.0, GOLD_TEXT);
    let purse = format!("Gold: {}", g.gold);
    let pw = measure_text(&purse, None, 22, 1.0).width;
    shadow_text(&purse, x + w - PAD - pw, y + 88.0, 22.0, GOLD_TEXT);
    let given = format!("Restored: {} of {count}", g.fund.restored_count());
    shadow_text(&given, x + PAD, y + 88.0, 18.0, DIM_TEXT);
    draw_rectangle(x + PAD, y + 104.0, w - 2.0 * PAD, 1.0, Color::new(0.95, 0.78, 0.4, 0.25));

    let mouse: Vec2 = mouse_position().into();
    let rows_y = y + 116.0;
    for (i, info) in restore::ALL.iter().enumerate() {
        let rect = Rect::new(x + PAD, rows_y + i as f32 * row_h, w - 2.0 * PAD, row_h);
        if rect.contains(mouse) {
            if mouse_moved() {
                selected = i;
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                selected = i;
                chosen = Some(i);
            }
        }
        let active = i == selected;
        if active {
            draw_rectangle(rect.x, rect.y + 3.0, rect.w, rect.h - 6.0, Color::new(1.0, 0.85, 0.5, 0.08));
            draw_rectangle(rect.x, rect.y + 3.0, 3.0, rect.h - 6.0, GOLD_TEXT);
        }
        let done = g.fund.restored(info.which);
        let name_color = if done {
            DIM_TEXT
        } else if active {
            GOLD_TEXT
        } else {
            BODY_TEXT
        };
        shadow_text(info.name, rect.x + 14.0, rect.y + 24.0, 22.0, name_color);
        // A bar of what has been given, then the sum.
        let (bar_x, bar_y, bar_w) = (rect.x + 14.0, rect.y + 34.0, rect.w - 150.0);
        draw_rectangle(bar_x, bar_y, bar_w, 7.0, Color::new(0.0, 0.0, 0.0, 0.45));
        let frac = g.fund.given(info.which) as f32 / info.cost as f32;
        let fill = if done { Color::new(0.5, 0.8, 0.5, 1.0) } else { Color::new(0.95, 0.78, 0.4, 1.0) };
        draw_rectangle(bar_x, bar_y, bar_w * frac, 7.0, fill);
        let (status, color) = if done {
            ("Restored".to_string(), Color::new(0.5, 0.8, 0.5, 1.0))
        } else {
            (format!("{} / {}", g.fund.given(info.which), info.cost), GOLD_TEXT)
        };
        let st = measure_text(&status, None, 20, 1.0).width;
        shadow_text(&status, rect.x + rect.w - st - 12.0, rect.y + 36.0, 20.0, color);
    }

    let mut ty = rows_y + count as f32 * row_h + 18.0;
    for line in &blurb_lines {
        ty += 22.0;
        shadow_text(line, x + PAD, ty, 18.0, DIM_TEXT);
    }
    let talk = g.talk.as_ref().expect("fund open");
    if let Some((notice, ok)) = &talk.notice {
        let color = if *ok { Color::new(0.55, 0.85, 0.55, 1.0) } else { Color::new(0.9, 0.45, 0.4, 1.0) };
        centered(notice, x, w, ty + 34.0, 20.0, color);
    }
    footer(x, y, w, h, &format!("W/S: select   Enter, E or click: give {} gold   Esc or Q: leave", restore::STEP));

    if let Some(i) = chosen {
        let result = g.donate(restore::ALL[i].which);
        if let Some(talk) = &mut g.talk {
            talk.notice = Some(match result {
                Ok(text) => (text, true),
                Err(text) => (text, false),
            });
        }
    }
    if let Some(talk) = &mut g.talk
        && talk.selected != selected
    {
        talk.selected = selected;
        g.sounds.push((Sfx::MenuMove, 1.0));
    }
}
