//! Gamepad input, through gilrs. Like `audio.rs`, this is part of the shell around the
//! game: `Game::update` still only sees an `Input`, and the menus a `Keys`, which merge in
//! what the pad did this frame.
//!
//! The main loop calls `poll` once a frame. The rest of the code asks the module-level
//! functions (`dir`, `pressed`, `nav`), so no pad handle has to be threaded through the menus.
//! Buttons are named by position, as gilrs reports them: A is the bottom face button
//! whatever is printed on it.
//!
//! | Pad                   | Play                         | Menus and talk        |
//! |-----------------------|------------------------------|-----------------------|
//! | Left stick or D-pad   | move and attack              | select, change a value|
//! | A (bottom)            | stairs, ladders, ropes; new run after death | choose |
//! | B (right)             |                              | back                  |
//! | X (left)              | drink a potion               |                       |
//! | Y (top)               | raise the lamp flare         |                       |
//! | LB / RB               | zoom out / in                |                       |
//! | Back / Select         | toggle the minimap           |                       |
//! | Start                 | open the menu                | back                  |

use gilrs::{Axis, EventType, Gilrs};
use macroquad::prelude::*;
use std::cell::RefCell;

/// A game action a pad button can trigger.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    /// A: stairs and the like in play, "choose" in menus.
    Confirm,
    /// B: back out of menus and conversations.
    Back,
    /// X: drink a potion.
    Quaff,
    /// Y: raise the lamp flare.
    Flare,
    /// Start: the menu, or back out of it.
    Menu,
    /// Back/Select: the minimap.
    Map,
    ZoomIn,
    ZoomOut,
}

impl Button {
    fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// How far a stick must lean before it counts.
const DEADZONE: f32 = 0.4;
/// A stick's leaning counts toward an axis once that axis is this share of its length
/// (the sine of 22.5 degrees), which makes eight equal directions.
const OCTANT: f32 = 0.38;
/// How long a held direction waits before it repeats in a menu, then how often it repeats.
const REPEAT_DELAY: f32 = 0.4;
const REPEAT_EVERY: f32 = 0.11;

/// What the pads are doing, free of any device so it can be tested.
#[derive(Default)]
pub struct Pad {
    /// Left stick, with y down as on screen.
    stick: Vec2,
    /// D-pad as buttons: up, down, left, right.
    dpad: [bool; 4],
    /// D-pad as axes, which some pads report instead; y down.
    hat: Vec2,
    /// Buttons that went down since `begin`.
    pressed: u16,
    /// The one direction a menu moves this frame, repeating while held.
    nav: IVec2,
    held_nav: IVec2,
    repeat_in: f32,
    /// The pad, not the keyboard or mouse, was used last.
    active: bool,
}

impl Pad {
    /// Starts a frame: last frame's presses are forgotten.
    pub fn begin(&mut self) {
        self.pressed = 0;
    }

    pub fn press(&mut self, b: Button) {
        self.pressed |= b.bit();
        self.active = true;
    }

    /// Sets the left stick; `y` is up-positive, as gilrs gives it.
    pub fn set_stick(&mut self, x: f32, y: f32) {
        self.stick = vec2(x, -y);
        self.active |= self.stick.length() >= DEADZONE;
    }

    /// Sets a D-pad direction: 0 up, 1 down, 2 left, 3 right.
    pub fn set_dpad(&mut self, which: usize, down: bool) {
        self.dpad[which] = down;
        self.active |= down;
    }

    /// Sets a D-pad axis, `x` right-positive or `y` up-positive.
    pub fn set_hat(&mut self, x: Option<f32>, y: Option<f32>) {
        if let Some(x) = x {
            self.hat.x = x;
        }
        if let Some(y) = y {
            self.hat.y = -y;
        }
        self.active |= self.hat.length() >= 0.5;
    }

    /// Lets go of everything, for a pad that has gone away.
    pub fn clear(&mut self) {
        *self = Self { active: self.active, ..Self::default() };
    }

    /// Hands the screen back to the keyboard and mouse.
    pub fn deactivate(&mut self) {
        self.active = false;
    }

    /// Ends the frame's input: works out the menu direction after `dt` seconds.
    pub fn settle(&mut self, dt: f32) {
        let want = self.cardinal();
        self.nav = IVec2::ZERO;
        if want != self.held_nav {
            self.held_nav = want;
            self.repeat_in = REPEAT_DELAY;
            self.nav = want;
        } else if want != IVec2::ZERO {
            self.repeat_in -= dt;
            if self.repeat_in <= 0.0 {
                self.repeat_in += REPEAT_EVERY;
                self.nav = want;
            }
        }
    }

    /// The held direction, eight ways: the D-pad if it's down, else the stick.
    pub fn dir(&self) -> IVec2 {
        let dpad = ivec2(self.dpad[3] as i32 - self.dpad[2] as i32, self.dpad[1] as i32 - self.dpad[0] as i32);
        let hat = ivec2(
            if self.hat.x.abs() >= 0.5 { self.hat.x.signum() as i32 } else { 0 },
            if self.hat.y.abs() >= 0.5 { self.hat.y.signum() as i32 } else { 0 },
        );
        let pad = (dpad + hat).clamp(IVec2::splat(-1), IVec2::splat(1));
        if pad != IVec2::ZERO {
            return pad;
        }
        let len = self.stick.length();
        if len < DEADZONE {
            return IVec2::ZERO;
        }
        let lean = |v: f32| if v.abs() / len >= OCTANT { v.signum() as i32 } else { 0 };
        ivec2(lean(self.stick.x), lean(self.stick.y))
    }

    /// `dir` cut to a single axis for menus: the stronger one, vertical on a tie.
    fn cardinal(&self) -> IVec2 {
        let d = self.dir();
        if d.x == 0 || d.y == 0 {
            return d;
        }
        let from_dpad = self.dpad.iter().any(|&b| b) || self.hat.length() >= 0.5;
        if from_dpad || self.stick.y.abs() >= self.stick.x.abs() { ivec2(0, d.y) } else { ivec2(d.x, 0) }
    }

    pub fn pressed(&self, b: Button) -> bool {
        self.pressed & b.bit() != 0
    }

    pub fn nav(&self) -> IVec2 {
        self.nav
    }

    pub fn active(&self) -> bool {
        self.active
    }
}

/// The pads' state and the gilrs context that feeds it.
struct Shell {
    pad: Pad,
    /// `None` until the first poll; `Some(None)` where no gamepad support is to be had.
    gilrs: Option<Option<Gilrs>>,
}

thread_local! {
    static SHELL: RefCell<Shell> = RefCell::new(Shell { pad: Pad::default(), gilrs: None });
}

/// Lets go of the gamepad context. Call it before the main loop ends: gilrs stops and joins its reader thread when
/// dropped, and left to the thread-local's own destructor as the process winds down that join can panic (on Windows
/// it aborted with 0xC0000409 after `--play`, the one run that polls pads and then leaves by itself).
pub fn close() {
    // Taken out first so that the drop (a thread join) runs outside the borrow.
    let gilrs = SHELL.with_borrow_mut(|s| s.gilrs.replace(None));
    drop(gilrs);
}

fn button_of(b: gilrs::Button) -> Option<Button> {
    use gilrs::Button as B;
    Some(match b {
        B::South => Button::Confirm,
        B::East => Button::Back,
        B::West => Button::Quaff,
        B::North => Button::Flare,
        B::Start => Button::Menu,
        B::Select => Button::Map,
        B::LeftTrigger => Button::ZoomOut,
        B::RightTrigger => Button::ZoomIn,
        _ => return None,
    })
}

fn dpad_of(b: gilrs::Button) -> Option<usize> {
    use gilrs::Button as B;
    match b {
        B::DPadUp => Some(0),
        B::DPadDown => Some(1),
        B::DPadLeft => Some(2),
        B::DPadRight => Some(3),
        _ => None,
    }
}

/// Reads what the pads did since the last call. Call once a frame, with its length.
pub fn poll(dt: f32) {
    SHELL.with_borrow_mut(|shell| {
        let Shell { pad, gilrs } = shell;
        pad.begin();
        // Using the keyboard or mouse takes the hints back, unless a pad speaks up below.
        if get_last_key_pressed().is_some()
            || is_mouse_button_pressed(MouseButton::Left)
            || mouse_delta_position() != Vec2::ZERO
        {
            pad.deactivate();
        }
        // A machine with no gamepad support (no udev, say) just plays on the keyboard.
        let Some(gilrs) = gilrs.get_or_insert_with(|| Gilrs::new().ok()) else { return };
        let (mut stick_x, mut stick_y) = (None, None);
        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::ButtonPressed(b, _) => {
                    if let Some(b) = button_of(b) {
                        pad.press(b);
                    }
                    if let Some(i) = dpad_of(b) {
                        pad.set_dpad(i, true);
                    }
                }
                EventType::ButtonReleased(b, _) => {
                    if let Some(i) = dpad_of(b) {
                        pad.set_dpad(i, false);
                    }
                }
                EventType::AxisChanged(Axis::LeftStickX, v, _) => stick_x = Some(v),
                EventType::AxisChanged(Axis::LeftStickY, v, _) => stick_y = Some(v),
                EventType::AxisChanged(Axis::DPadX, v, _) => pad.set_hat(Some(v), None),
                EventType::AxisChanged(Axis::DPadY, v, _) => pad.set_hat(None, Some(v)),
                EventType::Disconnected => pad.clear(),
                _ => {}
            }
        }
        if stick_x.is_some() || stick_y.is_some() {
            pad.set_stick(stick_x.unwrap_or(pad.stick.x), stick_y.unwrap_or(-pad.stick.y));
        }
        pad.settle(dt);
    });
}

/// The direction held on the pad, eight ways.
pub fn dir() -> IVec2 {
    SHELL.with_borrow(|s| s.pad.dir())
}

/// The direction a menu should step this frame, repeating while it's held.
pub fn nav() -> IVec2 {
    SHELL.with_borrow(|s| s.pad.nav())
}

/// Whether `b` went down this frame.
pub fn pressed(b: Button) -> bool {
    SHELL.with_borrow(|s| s.pad.pressed(b))
}

/// Whether the player is on the pad, rather than the keyboard or mouse.
pub fn active() -> bool {
    SHELL.with_borrow(|s| s.pad.active())
}

/// Picks the on-screen hint to match whatever the player is using.
pub fn hint<'a>(keyboard: &'a str, pad: &'a str) -> &'a str {
    if active() { pad } else { keyboard }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaning(x: f32, y: f32) -> Pad {
        let mut p = Pad::default();
        p.set_stick(x, y);
        p
    }

    #[test]
    fn stick_has_a_deadzone() {
        assert_eq!(leaning(0.2, -0.3).dir(), IVec2::ZERO);
        assert_eq!(leaning(0.0, 0.0).dir(), IVec2::ZERO);
    }

    #[test]
    fn stick_makes_eight_directions() {
        // gilrs y is up-positive; the game's is down-positive.
        assert_eq!(leaning(1.0, 0.0).dir(), ivec2(1, 0));
        assert_eq!(leaning(-1.0, 0.1).dir(), ivec2(-1, 0));
        assert_eq!(leaning(0.0, 1.0).dir(), ivec2(0, -1));
        assert_eq!(leaning(0.05, -1.0).dir(), ivec2(0, 1));
        assert_eq!(leaning(0.7, 0.7).dir(), ivec2(1, -1));
        assert_eq!(leaning(-0.7, -0.7).dir(), ivec2(-1, 1));
        assert_eq!(leaning(0.9, 0.3).dir(), ivec2(1, 0));
    }

    #[test]
    fn dpad_beats_stick_and_diagonals_combine() {
        let mut p = leaning(-1.0, 0.0);
        p.set_dpad(3, true);
        assert_eq!(p.dir(), ivec2(1, 0));
        p.set_dpad(0, true);
        assert_eq!(p.dir(), ivec2(1, -1));
        p.set_dpad(3, false);
        p.set_dpad(0, false);
        assert_eq!(p.dir(), ivec2(-1, 0));
    }

    #[test]
    fn dpad_axes_count_too() {
        let mut p = Pad::default();
        p.set_hat(Some(-1.0), None);
        p.set_hat(None, Some(1.0));
        assert_eq!(p.dir(), ivec2(-1, -1));
        p.set_hat(Some(0.0), Some(0.0));
        assert_eq!(p.dir(), IVec2::ZERO);
    }

    #[test]
    fn buttons_register_for_one_frame() {
        let mut p = Pad::default();
        p.begin();
        p.press(Button::Confirm);
        p.press(Button::Quaff);
        assert!(p.pressed(Button::Confirm) && p.pressed(Button::Quaff));
        assert!(!p.pressed(Button::Back) && !p.pressed(Button::Flare));
        p.begin();
        assert!(!p.pressed(Button::Confirm));
    }

    #[test]
    fn menus_step_once_then_repeat_while_held() {
        let mut p = Pad::default();
        p.set_dpad(1, true);
        p.settle(0.016);
        assert_eq!(p.nav(), ivec2(0, 1), "steps at once");
        let mut steps = 0;
        // Holding for a second: one step, then the delay, then repeats.
        for _ in 0..62 {
            p.settle(0.016);
            steps += (p.nav() != IVec2::ZERO) as i32;
        }
        assert!((5..=7).contains(&steps), "repeated {steps} times");
        // Letting go and pressing again steps at once.
        p.set_dpad(1, false);
        p.settle(0.016);
        assert_eq!(p.nav(), IVec2::ZERO);
        p.set_dpad(1, true);
        p.settle(0.016);
        assert_eq!(p.nav(), ivec2(0, 1));
    }

    #[test]
    fn menus_take_the_stronger_axis_of_a_diagonal() {
        assert_eq!(leaning(0.8, 0.7).cardinal(), ivec2(1, 0));
        assert_eq!(leaning(0.6, -0.8).cardinal(), ivec2(0, 1));
        let mut p = Pad::default();
        p.set_dpad(0, true);
        p.set_dpad(2, true);
        assert_eq!(p.cardinal(), ivec2(0, -1));
    }

    #[test]
    fn using_the_pad_flags_it_active_until_the_keyboard_takes_over() {
        let mut p = Pad::default();
        assert!(!p.active());
        p.set_stick(0.1, 0.0);
        assert!(!p.active(), "drift in the deadzone isn't use");
        p.press(Button::Menu);
        assert!(p.active());
        p.deactivate();
        assert!(!p.active());
        p.clear();
        assert!(!p.active());
    }

    #[test]
    fn a_vanished_pad_lets_go() {
        let mut p = leaning(1.0, 0.0);
        p.set_dpad(2, true);
        p.clear();
        assert_eq!(p.dir(), IVec2::ZERO);
    }

    #[test]
    fn closing_lets_go_of_the_context_and_may_be_repeated() {
        // `poll` needs a window, so stand in for it: a context that was opened, or never was.
        SHELL.with_borrow_mut(|s| s.gilrs = Some(Gilrs::new().ok()));
        close();
        assert!(SHELL.with_borrow(|s| matches!(s.gilrs, Some(None))), "nothing is held once closed");
        close();
        assert!(SHELL.with_borrow(|s| matches!(s.gilrs, Some(None))));
    }
}
