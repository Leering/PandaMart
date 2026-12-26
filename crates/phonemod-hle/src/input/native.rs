//! Input in a native port of the title, which has no GameInput: the port puts
//! one pad, made of every controller and bound key, into the title's own pad
//! object once a frame, and the keys that are down into the title's key table
//! before that. For a pad that is there, setting the right stick is the last
//! thing done to its object: behind that call the whole reading lies there,
//! for the shop to see first and for the title to get what the shop leaves it.
//! For a pad that is not there, the object is put to rest instead. That is so
//! while a mod has the keyboard and the mouse (TrueKeys): the shop then has
//! the keys alone, as it does under PengVIn without a pad.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use super::keys::{DOWN, KEYS, actions, stamp, title_keys};
use super::{GamepadState, furniture, give};
use crate::settings::menu;

/// The title's functions that are hooked and the data the hooks read, as
/// addresses in the running title.
#[derive(Clone, Copy)]
pub struct NativePad {
    /// Sets the right stick of a pad object.
    pub right_stick: usize,
    /// Puts a pad object to rest.
    pub at_rest: usize,
    /// Two tables of a byte for each Windows key code, the top bit set while it is down.
    pub key_tables: usize,
    /// Which of the two holds.
    pub key_table_shown: usize,
}

static TITLE: OnceLock<NativePad> = OnceLock::new();
static RIGHT_STICK: AtomicUsize = AtomicUsize::new(0);
static AT_REST: AtomicUsize = AtomicUsize::new(0);

type SetRightStick = unsafe extern "system" fn(*mut u8, f32, f32);
type PutToRest = unsafe extern "system" fn(*mut u8);

/// How the two functions begin: the first up to its first field, the second
/// up to the call of what puts the levels to rest.
const RIGHT_STICK_ENTRY: &[u8] = b"\x56\x48\x83\xEC\x60\xC5\x78\x29\x44\x24\x50\xC5\xF8\x29\x7C\x24\x40\xC5\xF8\x29\x74\x24\x30\xC5\xF8\x28\xF9\xC5\xFA\x10\x81\xE4\x01\x00\x00";
const AT_REST_ENTRY: &[u8] = b"\x56\x48\x83\xEC\x20\x48\x89\xCE\xE8";

// A pad object's fields.
const PLAYER: usize = 0x2c;
const PRESSED: usize = 0x30;
/// Left x, left y, right x, right y; down is above zero.
const STICKS: usize = 0x38;
/// A float for each of the title's button numbers; the triggers are the first two.
const LEVELS: usize = 0x48;

/// The title's button numbers, and GameInput's bits for the same buttons.
const BUTTONS: [(u32, u32); 14] = [
    (2, super::LEFT_SHOULDER),
    (3, super::RIGHT_SHOULDER),
    (4, super::Y),
    (5, super::B),
    (6, super::A),
    (7, super::X),
    (8, 0x2), // View
    (9, 0x1000), // LS
    (10, 0x2000), // RS
    (11, 0x1), // Menu
    (12, super::UP),
    (13, super::RIGHT),
    (14, super::DOWN),
    (15, super::LEFT),
];

/// Hooks the title's two functions with `detour`, which gets the function,
/// the hook and where the way to the original goes.
pub fn install(title: NativePad, detour: impl Fn(usize, usize, &'static AtomicUsize) -> Result<(), String>) -> Result<(), String> {
    if [title.right_stick, title.at_rest, title.key_tables, title.key_table_shown].contains(&0) {
        return Err("the title's own pad was not found".to_owned());
    }
    // SAFETY: a function of the mapped title.
    let begins = |at: usize, entry: &[u8]| unsafe { std::slice::from_raw_parts(at as *const u8, entry.len()) } == entry;
    if !begins(title.right_stick, RIGHT_STICK_ENTRY) || !begins(title.at_rest, AT_REST_ENTRY) {
        return Err("the title's own pad has other code".to_owned());
    }
    let _ = TITLE.set(title);
    detour(title.at_rest, put_to_rest as *const () as usize, &AT_REST)?;
    detour(title.right_stick, right_stick_set as *const () as usize, &RIGHT_STICK)?;
    tracing::info!("input: no GameInput here: the pad and the keys come from the title's own pad object");
    Ok(())
}

fn to_gameinput(pressed: u32) -> u32 {
    BUTTONS.iter().filter(|(number, _)| pressed & 1 << number != 0).fold(0, |all, (_, bit)| all | bit)
}

fn to_title(buttons: u32) -> u32 {
    BUTTONS.iter().filter(|(_, bit)| buttons & bit != 0).fold(0, |all, (number, _)| all | 1 << number)
}

/// Which of [`KEYS`] the title's table shows down. It has Ctrl by its side.
fn down(table: &[u8]) -> u32 {
    let held = |vk: u8| table[usize::from(vk)] & 0x80 != 0;
    KEYS.iter().enumerate().filter(|&(_, &(vk, _))| held(vk) || (vk == 0x11 && (held(0xa2) || held(0xa3)))).fold(0, |all, (i, _)| all | 1 << i)
}

/// What the keys ask of the shop. F is the title's key for Y. A pad with a
/// button down goes first: with the port's own bindings it is the same press,
/// and the player's binding says which button it is.
fn asked(down: u32, buttons: u32) -> u32 {
    if buttons != 0 {
        return 0;
    }
    let f = KEYS.iter().position(|&(vk, _)| vk == 0x46).is_some_and(|i| down & 1 << i != 0);
    actions(down) | if f { menu::SHOP_KEY } else { 0 }
}

/// # Safety
/// `pad` is one of the title's pad objects, on the title's thread for them.
unsafe fn read(pad: *const u8) -> GamepadState {
    // SAFETY: the caller's object; the fields are aligned words of it.
    unsafe {
        let [left_x, left_y, right_x, right_y] = pad.add(STICKS).cast::<[f32; 4]>().read();
        let [left_trigger, right_trigger] = pad.add(LEVELS).cast::<[f32; 2]>().read();
        let buttons = to_gameinput(pad.add(PRESSED).cast::<u32>().read());
        GamepadState { buttons, left_trigger, right_trigger, left_x, left_y: -left_y, right_x, right_y: -right_y }
    }
}

/// # Safety
/// As [`read`].
unsafe fn write(pad: *mut u8, state: &GamepadState) {
    let pressed = to_title(state.buttons);
    // SAFETY: as in `read`.
    unsafe {
        pad.add(PRESSED).cast::<u32>().write(pressed);
        pad.add(STICKS).cast::<[f32; 4]>().write([state.left_x, -state.left_y, state.right_x, -state.right_y]);
        let levels = pad.add(LEVELS).cast::<f32>();
        levels.write(state.left_trigger);
        levels.add(1).write(state.right_trigger);
        for (number, _) in BUTTONS {
            levels.add(number as usize).write(if pressed & 1 << number != 0 { 1.0 } else { 0.0 });
        }
    }
}

/// The key table that holds. The port wrote it earlier in this frame, on the
/// same thread, and writes it anew in the next.
///
/// # Safety
/// On the title's thread for its pad objects.
unsafe fn shown(title: &NativePad) -> &'static mut [u8; 256] {
    // SAFETY: the title's word and its two tables.
    unsafe {
        let shown = AtomicU32::from_ptr(title.key_table_shown as *mut u32).load(Ordering::Acquire) & 1;
        &mut *((title.key_tables as *mut [u8; 256]).add(shown as usize))
    }
}

/// The title has the keys a second time, as a keyboard: none while the shop has them.
fn hide_keys(table: &mut [u8; 256]) {
    if menu::phone_owns_keys() || furniture::editor_owns_keys() {
        table.fill(0);
    }
}

/// Whether `pad` is the first player's: the port gives its one pad to that object.
///
/// # Safety
/// `pad` is null or one of the title's pad objects.
unsafe fn first_player(pad: *const u8) -> bool {
    // SAFETY: by contract.
    !pad.is_null() && unsafe { pad.add(PLAYER).cast::<u32>().read() } == 0
}

unsafe extern "system" fn right_stick_set(pad: *mut u8, x: f32, y: f32) {
    // SAFETY: the function we stand before, with its own arguments.
    unsafe { std::mem::transmute::<usize, SetRightStick>(RIGHT_STICK.load(Ordering::Acquire))(pad, x, y) };
    // SAFETY: the title's pad object, on its thread for them.
    unsafe {
        let Some(title) = TITLE.get().filter(|_| first_player(pad)) else { return };
        let table = shown(title);
        let keys = down(table);
        DOWN.store(keys, Ordering::Relaxed);
        let was = read(pad);
        let mut state = was;
        let _ = give(&mut state, stamp(), asked(keys, was.buttons));
        if state != was {
            write(pad, &state);
        }
        hide_keys(table);
    }
}

unsafe extern "system" fn put_to_rest(pad: *mut u8) {
    // SAFETY: the function we stand before, with its own argument.
    unsafe { std::mem::transmute::<usize, PutToRest>(AT_REST.load(Ordering::Acquire))(pad) };
    // SAFETY: the title's pad object, on its thread for them.
    let table = unsafe {
        let Some(title) = TITLE.get().filter(|_| first_player(pad)) else { return };
        shown(title)
    };
    let keys = down(table);
    DOWN.store(keys, Ordering::Relaxed);
    let mut state = GamepadState::default();
    let _ = give(&mut state, stamp(), asked(keys, 0));
    hide_keys(table);
    // The title reads no pad here: the shop's own presses for it go to it as keys.
    title_keys(state.buttons).for_each(|vk| table[usize::from(vk)] = 0x80);
}

#[cfg(test)]
fn table(keys: &[u8]) -> [u8; 256] {
    let mut table = [0; 256];
    keys.iter().for_each(|&vk| table[usize::from(vk)] = 0x80);
    table
}

#[test]
fn buttons_go_there_and_back() {
    for (number, bit) in BUTTONS {
        assert_eq!(to_gameinput(1 << number), bit);
        assert_eq!(to_title(bit), 1 << number);
    }
    assert_eq!(to_title(to_gameinput(u32::MAX)), 0xfffc);
}

#[test]
fn the_titles_key_table_works_the_shop() {
    let ask = |keys: &[u8], buttons| asked(down(&table(keys)), buttons);
    assert_eq!(ask(&[], 0), 0);
    assert_eq!(ask(&[0x28, 0x0d], 0), menu::DOWN | menu::CONFIRM);
    assert_eq!(ask(&[0x46], 0), menu::SHOP_KEY);
    assert_eq!(ask(&[0x57, 0xa0], 0), 0);
    // Q bound to RB: the pad's next page, not the key's previous one as well.
    assert_eq!(ask(&[0x51], super::RIGHT_SHOULDER), 0);
    assert_eq!(down(&table(&[0xa2])), down(&table(&[0x11])));
    assert_ne!(down(&table(&[0xa3])), 0);
}

#[test]
fn a_pad_object_is_read_and_written_whole() {
    let mut words = [0u32; 0x130];
    let pad = words.as_mut_ptr().cast::<u8>();
    let state = GamepadState { buttons: super::A | super::LEFT, left_trigger: 0.25, right_trigger: 1.0, left_x: 0.5, left_y: 1.0, right_x: -0.5, right_y: -1.0 };
    // SAFETY: a buffer as large as the fields need.
    unsafe {
        write(pad, &state);
        assert!(read(pad) == state);
        assert_eq!(pad.add(PRESSED).cast::<u32>().read(), 1 << 6 | 1 << 15);
        // The title has down above zero.
        assert_eq!(pad.add(STICKS + 4).cast::<f32>().read(), -1.0);
        assert_eq!(pad.add(LEVELS + 4 * 6).cast::<f32>().read(), 1.0);
        write(pad, &GamepadState::default());
        assert!(read(pad) == GamepadState::default());
    }
    assert!(words.iter().all(|&w| w == 0 || w == 0x8000_0000));
}
