//! Pads and keys from PengVIn's host, on its input thread: every pad poll
//! (also while no pad is connected) and every key the title is to get.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::keys::{DOWN, KEYS, actions, stamp, title_keys};
use super::{GamepadState, give, note_walk};
use crate::settings::menu::{self, Share};
use crate::settings::shop::furniture;

/// The slot of the pad in use: the last one something was pressed on.
static SLOT: AtomicU32 = AtomicU32::new(0);
/// The menu has the keys now: the title gets none of [`KEYS`].
static TAKEN: AtomicBool = AtomicBool::new(false);

/// `down` without the keys let go unseen: the host keeps a key's release from
/// this mod while another one has the input.
fn held(down: u32, is_down: impl Fn(u8) -> bool) -> u32 {
    KEYS.iter().enumerate().filter(|(i, (vk, _))| down & 1 << i != 0 && is_down(*vk)).fold(0, |held, (i, _)| held | 1 << i)
}

/// Without a pad the menu's own presses for the title (the way to a car in
/// My Vehicles) go to it as keys; `buttons` are the ones it holds now.
fn press(buttons: u32) {
    static PRESSED: AtomicU32 = AtomicU32::new(0);
    let was = PRESSED.swap(buttons, Ordering::Relaxed);
    let Some(host) = larp_loader::host::get().filter(|_| was != buttons) else { return };
    for vk in title_keys(was & !buttons) {
        host.inject_key(vk, false);
    }
    for vk in title_keys(buttons & !was) {
        host.inject_key(vk, true);
    }
}

/// One poll of the pad in `slot`; `state` is what the title will read.
pub fn pad(slot: u32, connected: bool, state: &mut GamepadState) {
    if connected && state.buttons != 0 {
        SLOT.store(slot, Ordering::Relaxed);
    }
    if slot != SLOT.load(Ordering::Relaxed) {
        return;
    }
    if let Some(host) = larp_loader::host::get() {
        let down = DOWN.load(Ordering::Relaxed);
        DOWN.fetch_and(!(down & !held(down, |vk| host.is_key_down(vk))), Ordering::Relaxed);
    }
    // Without a pad the menu still sees the keys, polled as a pad is.
    let mut none = GamepadState::default();
    let share = give(if connected { state } else { &mut none }, stamp(), actions(DOWN.load(Ordering::Relaxed)));
    press(none.buttons);
    TAKEN.store(matches!(share, Share::Nothing | Share::Pad(_)), Ordering::Relaxed);
    if !connected {
        note_walk(None);
    }
}

/// A key went down or up; whether the title does not get it. A key the
/// title saw go down is always let go for it too.
pub fn key(vk: u8, down: bool, repeats: u16) -> bool {
    static SEEN: AtomicU32 = AtomicU32::new(0);
    let Some(bit) = KEYS.iter().position(|(k, _)| *k == vk).map(|i| 1u32 << i) else {
        return down && menu::phone_owns_keys();
    };
    if !down {
        DOWN.fetch_and(!bit, Ordering::Relaxed);
        return SEEN.fetch_and(!bit, Ordering::Relaxed) & bit == 0;
    }
    DOWN.fetch_or(bit, Ordering::Relaxed);
    let taken = TAKEN.load(Ordering::Relaxed) || menu::phone_owns_keys() || furniture::capturing();
    if !taken && repeats <= 1 {
        SEEN.fetch_or(bit, Ordering::Relaxed);
    }
    taken
}

#[test]
fn a_key_let_go_unseen_is_no_longer_held() {
    let (up, enter) = (1, 1 << 4);
    assert_eq!(held(up | enter, |vk| vk == 0x0d), enter);
    assert_eq!(held(enter, |_| true), enter);
}

#[test]
fn the_menus_presses_have_a_key_each() {
    let keys: Vec<u8> = title_keys(super::RIGHT | super::A).collect();
    assert_eq!(keys, [0x27, 0x0d]);
    assert_eq!(title_keys(0).count(), 0);
}

#[test]
fn back_has_one_key_in_the_titles_phone() {
    assert_eq!(title_keys(super::B).collect::<Vec<_>>(), [0x08]);
}
