//! The keys that work the shop and its editors, for the hosts that give the
//! mod the keyboard itself: PengVIn, and a native port of the title. (Under
//! VODKA the keys arrive as the pad they are bound to.)

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use crate::settings::menu;
use crate::settings::shop::furniture;

/// The keys (Windows key codes) that work the shop as the pad's buttons do.
pub(super) const KEYS: [(u8, u32); 20] = [
    (0x26, menu::UP),
    (0x28, menu::DOWN),
    (0x25, menu::LEFT),
    (0x27, menu::RIGHT),
    (0x0d, menu::CONFIRM),
    (0x20, menu::CONFIRM),
    (0x08, menu::BACK),
    (0x1b, menu::BACK),
    (0x51, menu::PREV_PAGE), // Q
    (0x45, menu::NEXT_PAGE), // E
    (0x59, menu::SHOP_KEY),  // Y
    (0x58, menu::EDIT_FURNITURE), // X
    // Editor controls have no menu action. Track them for key releases.
    (0x57, 0), (0x41, 0), (0x53, 0), (0x44, 0), // WASD
    (0x09, 0), (0x11, 0), (0x43, 0), (0x46, 0), // Tab, Ctrl, C, F
];

/// The keys down, a bit for each of [`KEYS`].
pub(super) static DOWN: AtomicU32 = AtomicU32::new(0);

pub(super) fn stamp() -> u64 {
    static STARTED: OnceLock<Instant> = OnceLock::new();
    STARTED.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}

pub(super) fn actions(down: u32) -> u32 {
    KEYS.iter().enumerate().filter(|(i, _)| down & 1 << i != 0).fold(0, |held, (_, (_, action))| held | action)
}

/// The keys that stand for `buttons` in the title's own phone.
pub(super) fn title_keys(buttons: u32) -> impl Iterator<Item = u8> {
    [(super::UP, 0x26), (super::DOWN, 0x28), (super::LEFT, 0x25), (super::RIGHT, 0x27), (super::A, 0x0d), (super::B, 0x08)]
        .into_iter()
        .filter(move |(button, _)| buttons & button != 0)
        .map(|(_, vk)| vk)
}

// Only feed virtual buttons to the editor. Once capture ends, the physical
// pad and title receive their normal inputs, even on a timeout.
pub(super) fn editor_input(buttons: u32, stick: [f32; 2]) -> (u32, [f32; 2]) {
    let down = DOWN.load(Ordering::Relaxed);
    if down == 0 || !furniture::capturing() {
        return (buttons, stick);
    }
    edit_keys(buttons, stick, down)
}

fn edit_keys(mut buttons: u32, mut stick: [f32; 2], down: u32) -> (u32, [f32; 2]) {
    let mut movement = [0i8; 2];
    for (i, &(vk, _)) in KEYS.iter().enumerate() {
        if down & (1 << i) == 0 {
            continue;
        }
        match vk {
            0x57 => movement[1] += 1,
            0x41 => movement[0] -= 1,
            0x53 => movement[1] -= 1,
            0x44 => movement[0] += 1,
            0x26 => buttons |= super::UP,
            0x28 => buttons |= super::DOWN,
            0x25 => buttons |= super::LEFT,
            0x27 => buttons |= super::RIGHT,
            0x0d | 0x20 => buttons |= super::A,
            0x08 | 0x1b => buttons |= super::B,
            0x58 => buttons |= super::X,
            0x46 | 0x59 => buttons |= super::Y,
            0x09 => buttons |= super::LEFT_SHOULDER,
            0x51 => buttons |= super::RIGHT_SHOULDER,
            0x11 => buttons |= 0x1000, // LS
            0x43 => buttons |= 0x2000, // RS
            _ => {}
        }
    }
    if movement != [0, 0] {
        stick = movement.map(f32::from);
    }
    (buttons, stick)
}

#[test]
fn a_key_is_the_button_it_stands_for() {
    assert_eq!(actions(0), 0);
    assert_eq!(actions(1 | 1 << 4), menu::UP | menu::CONFIRM);
    assert_eq!(actions(1 << 10), menu::SHOP_KEY);
}

#[test]
fn keyboard_tracks_editor_prompts_without_generating_menu_input() {
    let bit = |key| 1u32 << KEYS.iter().position(|&(vk, _)| vk == key).unwrap();
    let movement = bit(0x57) | bit(0x44) | bit(0x09) | bit(0x11);
    assert_eq!(actions(movement), 0);
    assert_eq!(edit_keys(0, [0.0; 2], movement), (super::LEFT_SHOULDER | 0x1000, [1.0, 1.0]));
    assert_eq!(edit_keys(super::A, [0.5, 0.0], bit(0x58)), (super::A | super::X, [0.5, 0.0]));
    assert_eq!(actions(bit(0x58)), menu::EDIT_FURNITURE);
}
