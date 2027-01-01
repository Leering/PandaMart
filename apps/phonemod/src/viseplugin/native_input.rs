//! VODKA Native has no GameInput import. Read the game's mapped menu actions
//! on the VISE script tick, only while this plugin owns a hosted phone page.
//! Keep the existing menu's edge detection, repeat and purchase protection.
use super::{HOST, Handle, Host, OK, SHUT, Seen, View};
use larp_hle::settings::{menu, shop};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

// VISE 1.2.6 sdk/include/vise.h, vise_native_ctx_v1.
#[derive(Default)]
#[repr(C)]
pub(super) struct Call {
    size: u32,
    argc: u32,
    returned: u32,
    flags: u32,
    args: [u64; 32],
    results: [u64; 4],
}

// GTA VI 1.0.2.1 action families from VISE's scripts/lib/ui_kit_game.luau.
// Each row is one logical button, even if several families fire together.
const BUTTONS: [(u32, [u32; 3]); 10] = [
    (menu::UP, [0x911CB09E, 0x0DC15ADD, 0x6319DB71]),
    (menu::DOWN, [0x4403F97F, 0xB1DA5574, 0x05CA7C52]),
    (menu::LEFT, [0xAD7FCC5B, 0x1AF81D9E, 0xA65EBAB4]),
    (menu::RIGHT, [0x65F9EC5B, 0x82A9B758, 0xDEB34313]),
    (menu::CONFIRM, [0x43DBF61F, 0x37933367, 0xC7B5340A]),
    (menu::BACK, [0x308588E6, 0x22A3B800, 0x156F7119]),
    (menu::EDIT_FURNITURE, [0xFBD7B3E6, 0xA4DB0458, 0x6DB8C62F]),
    (menu::SHOP_KEY, [0xD596CFB0, 0x771D6E13, 0x7C0162C0]),
    (menu::PREV_PAGE, [0xCBD5B26E, 0xE624C062, 0xE885EF16]),
    (menu::NEXT_PAGE, [0x110AD1D2, 0x91E9231C, 0x17BEC168]),
];
const PHONE: u32 = 0x4CF871D0;

struct Binding {
    handle: Handle,
    read: u64,
    disable: u64,
}

static BINDING: OnceLock<Binding> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);

pub(super) fn supported(seen: &Seen) -> bool {
    seen.abi.0 == 1
        && seen.abi.1 >= 11
        && matches!(&seen.image, Ok((0x6af7_83d4, _, 185_020_416, build)) if build == "1.0.2.1")
}

pub(super) fn register(host: &Host) -> bool {
    let (Some(add), Some(resolve), Some(_), Some(_), Some(_)) = (
        host.register_tick,
        host.resolve_native_name,
        host.invoke_native,
        host.unregister_tick,
        host.is_menu_open,
    ) else {
        return false;
    };
    let mut binding = Binding {
        handle: Handle::default(),
        read: 0,
        disable: 0,
    };
    // SAFETY: the plugin is starting. Each result points to a live local.
    unsafe {
        if resolve(
            host.ctx,
            View::of("PAD::IS_CONTROL_PRESSED"),
            &mut binding.read,
        ) != OK
            || resolve(
                host.ctx,
                View::of("PAD::DISABLE_CONTROL_ACTION"),
                &mut binding.disable,
            ) != OK
            || binding.read == 0
            || binding.disable == 0
            || add(host.ctx, tick, std::ptr::null_mut(), &mut binding.handle) != OK
        {
            return false;
        }
    }
    BINDING.set(binding).is_ok()
}

pub(super) fn registered() -> bool {
    BINDING.get().is_some()
}

pub(crate) fn activate(base: usize) -> bool {
    // Never compete with a present but partially installed GameInput wrapper.
    if !registered()
        || SHUT.load(Ordering::Acquire)
        || larp_hle::title::import_slot_or(base, "gameinput.dll", "GameInputCreate", Some(1))
            .is_some()
    {
        return false;
    }
    shop::set_phone_only_input(true);
    ENABLED.store(true, Ordering::Release);
    true
}

pub(super) fn unregister(host: &Host) {
    if ENABLED.swap(false, Ordering::AcqRel) {
        menu::release_native_phone();
        shop::set_phone_only_input(false);
    }
    if let (Some(binding), Some(remove)) = (BINDING.get(), host.unregister_tick) {
        // SAFETY: the handle and context belong to this plugin.
        unsafe { remove(host.ctx, binding.handle) };
    }
}

fn foreground() -> bool {
    let mut owner = 0;
    // SAFETY: Windows fills the local PID if a window is active.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut owner) };
    owner == std::process::id()
}

fn keys(mut down: impl FnMut(u16) -> bool) -> u32 {
    // Also let a keyboard navigate when a virtual controller is absent.
    let mut mask = 0;
    for (vk, button) in [
        (VK_UP, menu::UP),
        (VK_DOWN, menu::DOWN),
        (VK_LEFT, menu::LEFT),
        (VK_RIGHT, menu::RIGHT),
        (VK_RETURN, menu::CONFIRM),
        (VK_BACK, menu::BACK),
    ] {
        if down(vk) {
            mask |= button;
        }
    }
    mask
}

fn sample(mut read: impl FnMut(u32) -> Option<bool>, keyboard: u32) -> Option<u32> {
    let mut held = keyboard;
    for (button, family) in BUTTONS {
        for action in family {
            if read(action)? {
                held |= button;
                break;
            }
        }
    }
    Some(held)
}

#[derive(Default)]
struct State {
    armed: bool,
    stamp: u64,
}

impl State {
    fn release(&mut self) {
        if self.armed {
            menu::release_native_phone();
            self.armed = false;
        }
    }

    fn frame(&mut self, held: u32) -> menu::Share {
        // Do not turn the press that opened the tile, or a button held on
        // returning from another window, into a purchase or navigation.
        self.armed |= held == 0;
        if !self.armed {
            return menu::Share::Nothing;
        }
        self.stamp = self.stamp.saturating_add(1);
        let share = menu::input(held, held != 0, self.stamp, [0.0; 2]);
        if !menu::native_phone_active() {
            self.release();
        }
        share
    }

    fn update(
        &mut self,
        host: &Host,
        binding: &Binding,
        focused: impl FnOnce() -> bool,
        keyboard: impl FnOnce() -> u32,
    ) -> Option<()> {
        if !menu::native_phone_active() || !focused() {
            self.release();
            return Some(());
        }
        let mut busy = 0;
        // SAFETY: only called from a VISE tick, with a writable local result.
        if unsafe { host.is_menu_open?(host.ctx, &mut busy) } != OK || busy != 0 {
            self.release();
            return Some(());
        }
        let invoke = host.invoke_native?;
        let call = |hash, action: u32, argc| {
            let mut ctx = Call {
                size: size_of::<Call>() as u32,
                argc,
                ..Call::default()
            };
            ctx.args[1] = u64::from(action); // PAD 0, action, optional false
            // SAFETY: both signatures match VISE's 1.0.2.1 UI kit and the
            // interface fills at most four result slots in the local context.
            if unsafe { invoke(host.ctx, hash, &mut ctx) } != OK || (argc == 2 && ctx.returned == 0)
            {
                return None;
            }
            Some(ctx.results[0] & 0xff != 0)
        };
        let held = sample(|action| call(binding.read, action, 2), keyboard())?;
        if self.frame(held) == menu::Share::Nothing {
            // Read first, then suppress the same controls on the stock phone
            // for this frame only, as Parq does. Never alter global bindings.
            for (_, family) in BUTTONS {
                for action in family {
                    call(binding.disable, action, 3)?;
                }
            }
            call(binding.disable, PHONE, 3)?;
        }
        Some(())
    }
}

extern "C" fn tick(_: *mut c_void, _: f64) {
    static STATE: Mutex<State> = Mutex::new(State {
        armed: false,
        stamp: 0,
    });
    if !ENABLED.load(Ordering::Acquire) || SHUT.load(Ordering::Acquire) {
        return;
    }
    let ok = std::panic::catch_unwind(|| {
        let Ok(mut state) = STATE.try_lock() else {
            return Some(());
        };
        // SAFETY: the table stays live for every callback registered with it.
        let host = unsafe { HOST.load(Ordering::Acquire).as_ref()? };
        let result = state.update(host, BINDING.get()?, foreground, || {
            // SAFETY: only the six named menu keys while our page has focus.
            keys(|vk| unsafe { GetAsyncKeyState(i32::from(vk)) < 0 })
        });
        if result.is_none() {
            state.release();
        }
        result
    });
    if !matches!(ok, Ok(Some(()))) && !FAILED.swap(true, Ordering::AcqRel) {
        tracing::warn!("PandaMart: VISE Native phone input could not complete a script tick");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe {
        tick: Option<extern "C" fn(*mut c_void, f64)>,
        busy: bool,
        pressed: u32,
        reads: usize,
        blocked: usize,
        removed: bool,
    }

    unsafe extern "C" fn add(
        ctx: *mut c_void,
        callback: extern "C" fn(*mut c_void, f64),
        _: *mut c_void,
        out: *mut Handle,
    ) -> i32 {
        unsafe {
            (*ctx.cast::<Probe>()).tick = Some(callback);
            *out = Handle {
                id: 12,
                generation: 1,
            };
        }
        OK
    }
    unsafe extern "C" fn remove(ctx: *mut c_void, h: Handle) -> i32 {
        unsafe { (*ctx.cast::<Probe>()).removed = h.id == 12 && h.generation == 1 };
        OK
    }
    unsafe extern "C" fn resolve(_: *mut c_void, name: View, out: *mut u64) -> i32 {
        unsafe {
            *out = match std::slice::from_raw_parts(name.data, name.len) {
                b"PAD::IS_CONTROL_PRESSED" => 1,
                b"PAD::DISABLE_CONTROL_ACTION" => 2,
                _ => return 3,
            };
        }
        OK
    }
    unsafe extern "C" fn busy(ctx: *mut c_void, out: *mut i32) -> i32 {
        unsafe { *out = i32::from((*ctx.cast::<Probe>()).busy) };
        OK
    }
    unsafe extern "C" fn invoke(ctx: *mut c_void, id: u64, call: *mut Call) -> i32 {
        let (p, c) = unsafe { (&mut *ctx.cast::<Probe>(), &mut *call) };
        if c.size != 304 || c.flags != 0 || c.args[0] != 0 || c.args[2] != 0 {
            return 1;
        }
        match (id, c.argc) {
            (1, 2) => {
                p.reads += 1;
                c.returned = 1;
                c.results[0] = u64::from(c.args[1] == u64::from(p.pressed));
            }
            (2, 3) => p.blocked += 1,
            _ => return 1,
        }
        OK
    }

    #[test]
    fn native_layout_and_all_action_families_match_the_three_groups() {
        assert_eq!(size_of::<Call>(), 304);
        assert_eq!(std::mem::offset_of!(Call, args), 16);
        assert_eq!(std::mem::offset_of!(Call, results), 272);
        for (button, family) in BUTTONS {
            for id in family {
                assert_eq!(sample(|h| Some(h == id), 0), Some(button));
            }
            assert_eq!(sample(|h| Some(family.contains(&h)), button), Some(button));
        }
        assert_eq!(sample(|_| None, menu::CONFIRM), None);
        assert_eq!(keys(|vk| vk == VK_RETURN), menu::CONFIRM);
        assert_eq!(keys(|vk| vk == VK_BACK), menu::BACK);
    }

    #[test]
    fn hosted_phone_rejects_carried_confirm_then_accepts_a_move_and_back() {
        let mut host = super::super::tests::host(size_of::<Host>());
        let mut p = Probe::default();
        host.ctx = std::ptr::from_mut(&mut p).cast();
        host.register_tick = Some(add);
        host.unregister_tick = Some(remove);
        host.resolve_native_name = Some(resolve);
        host.invoke_native = Some(invoke);
        host.is_menu_open = Some(busy);
        assert!(register(&host));
        p.tick.unwrap()(std::ptr::null_mut(), 1.0 / 60.0); // inert until confirmed Native
        let binding = BINDING.get().unwrap();
        assert_eq!((p.reads, p.blocked), (0, 0));
        larp_gpu::phonescreen::watch(true);
        shop::offer(vec![shop::Entry {
            key: 1,
            name: "Test car".into(),
        }]);
        shop::describe(vec![shop::Detail {
            key: 1,
            name: None,
            group: "Cars".into(),
            icon: 'C',
            about: String::new(),
            picture: None,
            picture2: None,
            parent: None,
        }]);
        shop::set_vise_app(Some(1234), true);
        shop::vise_lifecycle(true, false);
        shop::set_screen(shop::Screen::Home);
        shop::launch_vise_app(1234);
        assert!(shop::phone_page_open());
        let mut state = State::default();
        let first = shop::phone_app();
        for _ in 0..3 {
            assert_eq!(state.frame(menu::CONFIRM), menu::Share::Nothing);
        }
        assert_eq!(shop::phone_app(), first);
        p.busy = true;
        state
            .update(
                &host,
                binding,
                || true,
                || panic!("VISE menu captured input"),
            )
            .unwrap();
        p.busy = false;
        assert_eq!((p.reads, p.blocked), (0, 0));
        state.update(&host, binding, || true, || 0).unwrap();
        assert_eq!((p.reads, p.blocked), (30, 31));
        p.pressed = 0x4403F97F;
        state
            .update(&host, binding, || true, || keys(|vk| vk == VK_DOWN))
            .unwrap();
        assert_ne!(shop::phone_app(), first);
        assert_eq!(p.blocked, 62);
        p.pressed = 0;
        state.frame(0);
        // A disabled owned item with only the furniture action. This must
        // remain in the catalogue, never transfer input to the editor.
        shop::set_phone_only_input(true);
        shop::set_live(
            vec![(
                1,
                shop::Live {
                    disabled: true,
                    edit_furniture: true,
                    ..Default::default()
                },
            )],
            None,
        );
        state.frame(menu::UP);
        state.frame(0);
        for expected in ["List", "Item", "Item"] {
            std::thread::sleep(std::time::Duration::from_millis(260)); // real confirm debounce
            state.frame(keys(|vk| vk == VK_RETURN));
            state.frame(0);
            assert_eq!(shop::phone_app().1, expected);
            assert!(menu::native_phone_active());
        }
        for expected in ["List", "Home"] {
            state.frame(menu::BACK);
            state.frame(0);
            assert_eq!(shop::phone_app().1, expected);
        }
        shop::set_phone_only_input(false);
        assert_eq!(state.frame(keys(|vk| vk == VK_BACK)), menu::Share::Nothing);
        assert!(!shop::phone_page_open());
        assert!(!state.armed && !menu::native_phone_active());
        shop::launch_vise_app(1234);
        assert!(menu::native_phone_active());
        state.frame(menu::BACK); // held from the last app
        assert!(shop::phone_page_open());
        state.frame(0);
        state
            .update(&host, binding, || false, || panic!("lost focus"))
            .unwrap();
        assert!(!state.armed);
        state.frame(menu::BACK);
        assert!(shop::phone_page_open());
        state.frame(0);
        state.frame(menu::BACK);
        assert!(!state.armed && !shop::phone_page_open());
        shop::launch_vise_app(1234);
        state.frame(0);
        shop::vise_lifecycle(true, true);
        assert!(!menu::native_phone_active());
        let reads = p.reads;
        state
            .update(&host, binding, || panic!("foreign overlay"), || 0)
            .unwrap();
        assert_eq!(p.reads, reads);
        shop::launch_vise_app(1234);
        assert!(!shop::phone_page_open());
        shop::set_screen(shop::Screen::Away);
        shop::vise_lifecycle(false, false);
        shop::set_vise_app(None, false);
        larp_gpu::phonescreen::watch(false);
        unregister(&host);
        assert!(p.removed);
    }
}
