//! Warn outside DllMain, even if the shop never gets a script tick.
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::{Once, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN,
    GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
};
use windows_sys::Win32::System::ProcessStatus::EnumProcessModules;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW,
};
use windows_sys::core::{s, w};

fn is_vicehook(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("ViceHook.dll"))
}

fn standalone() -> Option<(PathBuf, Module)> {
    loaded(false)
}

/// The loaded ViceHook.dll that is VISE's compatibility bridge (`bridge`), or
/// the one that is not.
fn loaded(bridge: bool) -> Option<(PathBuf, Module)> {
    // The common case needs no enumeration. A positive basename lookup alone
    // is ambiguous: VISE can load a second DLL with exactly the same name.
    // SAFETY: static terminated name, borrowed handle used only for a null check.
    if unsafe { GetModuleHandleW(w!("ViceHook.dll")) }.is_null() {
        return None;
    }
    // SAFETY: pseudo-handle for our own process.
    let process = unsafe { GetCurrentProcess() };
    let mut modules = vec![null_mut(); 256];
    loop {
        let mut needed = 0;
        let bytes = std::mem::size_of_val(modules.as_slice()) as u32;
        // SAFETY: the buffer holds exactly 'bytes' bytes of module handles.
        if unsafe { EnumProcessModules(process, modules.as_mut_ptr(), bytes, &mut needed) } == 0 {
            return None;
        }
        let count = needed as usize / std::mem::size_of::<HMODULE>();
        if count <= modules.len() {
            modules.truncate(count);
            break;
        }
        modules.resize(count, null_mut());
    }

    let mut file = vec![0u16; 32_768];
    for module in modules {
        // SAFETY: Windows validates the handle and writes into our wide buffer.
        let n =
            unsafe { GetModuleFileNameW(module, file.as_mut_ptr(), file.len() as u32) } as usize;
        if n == 0 || n >= file.len() {
            continue;
        }
        let path = PathBuf::from(String::from_utf16_lossy(&file[..n]));
        if !is_vicehook(&path) {
            continue;
        }
        // Hold this exact loaded copy while checking VISE's bridge entry point.
        // Inspect loaded modules only.
        let mut held = null_mut();
        // SAFETY: the complete path fits, including the terminating NUL.
        if unsafe { GetModuleHandleExW(0, file.as_ptr(), &mut held) } == 0 {
            continue;
        }
        let host = Module(held);
        // SAFETY: the module reference lives until dropped or registered.
        if held == module && unsafe { GetProcAddress(held, s!("vise_compat_vicehook_init")) }.is_some() == bridge {
            return Some((path, host));
        }
    }
    None
}

// Standalone ViceHook script API adapted from Solilord's PandaMart PR #2.
// VISE's compatibility shim is deliberately excluded by standalone(). It
// carries the same script API for the mods VISE runs, and is asked for only
// when neither our own hook nor the script observer can be placed.
type Register = unsafe extern "C" fn(HMODULE, extern "C" fn());
type Wait = unsafe extern "C" fn(u32);
type Init = unsafe extern "C" fn(u64);
type Call = unsafe extern "C" fn() -> *const u64;

#[derive(Clone, Copy)]
struct Api {
    wait: Wait,
    init: Init,
    call: Call,
}

static API: OnceLock<Api> = OnceLock::new();
static FIRST_UPDATE: AtomicBool = AtomicBool::new(false);
/// VISE's bridge, once the shop has asked for it.
static BRIDGE: OnceLock<(Register, Api)> = OnceLock::new();
/// VISE loads its bridge on a thread of its own, maybe after us.
const BRIDGE_WAIT: Duration = Duration::from_secs(60);

struct Module(HMODULE);

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: this balances the reference obtained by GetModuleHandleExW.
        unsafe { FreeLibrary(self.0) };
    }
}

fn player() -> [u64; 2] {
    // SAFETY: requested on the host script fiber.
    API.get().map_or([0; 2], |api| unsafe { ask_player(api) })
}

/// # Safety
/// On the host script fiber, with that host's functions.
unsafe fn ask_player(api: &Api) -> [u64; 2] {
    // SAFETY: by contract. PLAYER_PED_ID returns a two-cell handle. Copy it
    // before any subsequent host request.
    unsafe {
        (api.init)(0x6471_f11f_f69d_8a77);
        let result = (api.call)();
        if result.is_null() { [0; 2] } else { [*result, *result.add(1)] }
    }
}

/// Which start of the script gives the updates. A host may start it again
/// after ending the first one without a word, or twice by mistake: only the
/// newest works, so there is never a second update beside the first.
struct Starts(AtomicU64);

impl Starts {
    fn enter(&self) -> u64 {
        self.0.fetch_add(1, Ordering::AcqRel) + 1
    }

    fn turn(&self, mine: u64, update: impl FnOnce()) {
        if self.0.load(Ordering::Acquire) == mine {
            update();
        }
    }
}

static STARTS: Starts = Starts(AtomicU64::new(0));

extern "C" fn script() {
    let Some(api) = API.get() else { return };
    let mine = STARTS.enter();
    tracing::info!("ViceHook: PandaMart script start {mine}");
    loop {
        STARTS.turn(mine, || {
            crate::shop::host_tick();
            if !FIRST_UPDATE.load(Ordering::Relaxed) {
                FIRST_UPDATE.store(true, Ordering::Release);
                tracing::info!("ViceHook: first PandaMart update completed");
            }
        });
        // SAFETY: yield from the script fiber, once per update.
        unsafe { (api.wait)(0) };
    }
}

/// Asks `find` until it answers or `again` says to stop.
fn poll<T>(mut find: impl FnMut() -> Option<T>, mut again: impl FnMut() -> bool) -> Option<T> {
    loop {
        if let Some(found) = find() {
            return Some(found);
        }
        if !again() {
            return None;
        }
    }
}

/// The shop's spare host: VISE's bridge with a complete script API. Only
/// looks for it; `start_on_bridge` registers the script.
fn ask_bridge() -> Option<fn() -> [u64; 2]> {
    let start = Instant::now();
    let found = poll(|| loaded(true), || {
        std::thread::sleep(Duration::from_millis(250));
        start.elapsed() < BRIDGE_WAIT
    });
    let Some((_, host)) = found else {
        tracing::warn!("ViceHook: VISE's compatibility bridge was not loaded within {} s", BRIDGE_WAIT.as_secs());
        return None;
    };
    let Some(found) = exports(&host) else {
        tracing::warn!("ViceHook: VISE's compatibility bridge has no complete script API");
        return None;
    };
    if BRIDGE.set(found).is_err() {
        return None;
    }
    // Keep our reference as long as the callback can call the bridge.
    std::mem::forget(host);
    tracing::info!("ViceHook: VISE's compatibility bridge has the script API");
    Some(player)
}

fn start_on_bridge() -> bool {
    let Some(&(register, api)) = BRIDGE.get() else { return false };
    let Some(module) = pin() else { return false };
    if API.set(api).is_err() {
        return false;
    }
    if let Err(error) = monitor_start() {
        tracing::warn!("ViceHook: could not monitor script startup: {error}");
        return false;
    }
    tracing::info!("ViceHook: requesting PandaMart script updates through VISE's bridge");
    // SAFETY: our module is pinned and both API and shop are initialized.
    unsafe { register(module, script) };
    true
}

/// Our own module, kept loaded: the registered script stays for the lifetime
/// of this process.
fn pin() -> Option<HMODULE> {
    let mut module = null_mut();
    // SAFETY: FROM_ADDRESS identifies the owner of the function pointer.
    let ok = unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
        script as *const () as *const u16, &mut module) };
    (ok != 0).then_some(module)
}

fn overdue(completed: bool, since_start: Duration, in_world: Option<Duration>) -> bool {
    !completed && (since_start >= Duration::from_secs(180)
        || in_world.is_some_and(|t| t >= Duration::from_secs(15)))
}

fn monitor_start() -> std::io::Result<()> {
    // The host's registration function has no return value. Do not treat
    // registration as proof of life, or wait on the script thread itself.
    let start = Instant::now();
    std::thread::Builder::new().name("PandaMart startup".into()).spawn(move || {
        loop {
            let completed = FIRST_UPDATE.load(Ordering::Acquire);
            if completed { return; }
            if overdue(completed, start.elapsed(), larp_gpu::frametimes::world_began_at().map(|t| t.elapsed())) {
                if !FIRST_UPDATE.load(Ordering::Acquire) {
                    tracing::warn!("ViceHook: timed out waiting for the first PandaMart update");
                    warn_if_loaded();
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    })?;
    Ok(())
}

fn exports(host: &Module) -> Option<(Register, Api)> {
    // SAFETY: the standalone host is held throughout lookup. Resolve the
    // complete script ABI before changing PandaMart's update source.
    unsafe {
        let register = GetProcAddress(host.0, s!("scriptRegister"))?;
        let wait = GetProcAddress(host.0, s!("scriptWait"))?;
        let init = GetProcAddress(host.0, s!("nativeInit"))?;
        let call = GetProcAddress(host.0, s!("nativeCall"))?;
        Some((std::mem::transmute::<_, Register>(register), Api {
            wait: std::mem::transmute::<_, Wait>(wait),
            init: std::mem::transmute::<_, Init>(init),
            call: std::mem::transmute::<_, Call>(call),
        }))
    }
}

/// Report incompatible modules even if the title never reaches setup.
/// Compatible hosts still need to demonstrate a live update after startup.
pub(super) fn check_api() {
    if let Some((_, host)) = standalone() && exports(&host).is_none() {
        warn_if_loaded();
    }
}

/// The update source in use, for the log. No host is required.
pub(super) fn route() -> &'static str {
    if crate::shop::observing() {
        return "script observer, another mod hooks the player native";
    }
    if BRIDGE.get().is_some() && API.get().is_some() {
        return if FIRST_UPDATE.load(Ordering::Acquire) {
            "script on VISE's ViceHook bridge"
        } else {
            "script on VISE's ViceHook bridge, no update yet"
        };
    }
    route_name(API.get().is_some(), standalone().is_some())
}

fn route_name(registered: bool, host_loaded: bool) -> &'static str {
    match (registered, host_loaded) {
        (true, _) => "ViceHook script",
        (false, false) => "own hook",
        (false, true) => "own hook, standalone ViceHook now visible",
    }
}

pub(super) fn install(base: usize) -> bool {
    let Some((_, host)) = standalone() else {
        crate::shop::offer_spare_host(ask_bridge);
        let ok = crate::shop::install(base, None) && (!crate::shop::wants_host() || start_on_bridge());
        // Also catch a standalone copy loaded during installation.
        warn_if_loaded();
        return ok;
    };
    let Some((register, api)) = exports(&host) else {
        tracing::warn!("ViceHook: incomplete script API");
        warn_if_loaded();
        return false;
    };
    let Some(module) = pin() else {
        warn_if_loaded();
        return false;
    };
    if API.set(api).is_err() || !crate::shop::install(base, Some(player)) {
        warn_if_loaded();
        return false;
    }
    if let Err(error) = monitor_start() {
        tracing::warn!("ViceHook: could not monitor script startup: {error}");
        warn_if_loaded();
        return false;
    }
    // Keep our reference as long as the registered callback can call the
    // host. No additional DLL is loaded and no second player hook is used.
    std::mem::forget(host);
    tracing::info!("ViceHook: requesting PandaMart script updates");
    // SAFETY: our module is pinned and both API and shop are initialized.
    unsafe { register(module, script) };
    true
}

const FIX: &str = "Close the game. In VODKA's Mods tab, disable only this copy of ViceHook.dll. Restart the game.\n\nIf you use VISE, keep its ViceHook compatibility bridge enabled.";

pub(super) fn warn_if_loaded() {
    static WARNED: Once = Once::new();
    if WARNED.is_completed() {
        return;
    }
    let Some((path, _host)) = standalone() else { return };
    WARNED.call_once(|| {
        tracing::warn!("PandaMart could not confirm startup with standalone ViceHook.dll ({}). {FIX}", path.display());
        // A player can dismiss the dialog at any time without blocking startup.
        if let Err(e) = std::thread::Builder::new().name("PandaMart warning".into()).spawn(move || {
            let text: Vec<u16> = format!(
                "PandaMart could not confirm startup with standalone ViceHook.dll. The phone app may not open.\n\n{}\n\n{FIX}",
                path.display()
            ).encode_utf16().chain(Some(0)).collect();
            // SAFETY: both strings are terminated and live for the whole call.
            let result = unsafe {
                MessageBoxW(null_mut(), text.as_ptr(), w!("PandaMart - ViceHook conflict"),
                    MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST)
            };
            if result == 0 {
                tracing::warn!("PandaMart could not display the ViceHook warning: {}", std::io::Error::last_os_error());
            }
        }) {
            tracing::warn!("PandaMart could not start the ViceHook warning: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visible_host_does_not_prove_registration() {
        assert_eq!(route_name(false, false), "own hook");
        assert_eq!(route_name(false, true), "own hook, standalone ViceHook now visible");
        assert_eq!(route_name(true, true), "ViceHook script");
    }

    /// A host with two starts of the script: every round one update, always
    /// the newest start's, and none for a start that never entered.
    #[test]
    fn a_second_script_start_takes_over_and_never_doubles_the_updates() {
        let starts = Starts(AtomicU64::new(0));
        let updates = std::cell::RefCell::new(Vec::new());
        let round = |scripts: &[u64]| {
            for &mine in scripts {
                starts.turn(mine, || updates.borrow_mut().push(mine));
            }
        };
        round(&[1]);
        assert!(updates.borrow().is_empty(), "not started");
        let first = starts.enter();
        round(&[first]);
        round(&[first]);
        assert_eq!(updates.take(), [first, first]);
        let second = starts.enter();
        round(&[first, second]);
        round(&[second, first]);
        // The first one ended by the host: the second goes on alone.
        round(&[second]);
        assert_eq!(updates.take(), [second; 3]);
    }

    #[test]
    fn the_bridge_is_waited_for_and_given_up() {
        let mut asked = 0;
        let found = poll(|| { asked += 1; (asked == 3).then_some(asked) }, || true);
        assert_eq!(found, Some(3));
        assert_eq!(poll(|| Some(1), || panic!("no wait for what is there")), Some(1));
        let mut left = 4;
        assert_eq!(poll(|| None::<u32>, || { left -= 1; left > 0 }), None);
        assert_eq!(left, 0);
    }

    #[test]
    fn the_player_is_asked_by_its_native_and_a_missing_answer_is_no_player() {
        static ASKED: AtomicU64 = AtomicU64::new(0);
        static PLAYER: [u64; 2] = [7, 9];
        unsafe extern "C" fn wait(_ms: u32) {}
        unsafe extern "C" fn init(native: u64) {
            ASKED.store(native, Ordering::Relaxed);
        }
        unsafe extern "C" fn answer() -> *const u64 {
            PLAYER.as_ptr()
        }
        unsafe extern "C" fn nothing() -> *const u64 {
            std::ptr::null()
        }
        // SAFETY: the functions above, which stand for the host's.
        unsafe {
            assert_eq!(ask_player(&Api { wait, init, call: answer }), PLAYER);
            assert_eq!(ASKED.load(Ordering::Relaxed), 0x6471_f11f_f69d_8a77);
            assert_eq!(ask_player(&Api { wait, init, call: nothing }), [0; 2]);
        }
    }

    #[test]
    fn registration_alone_cannot_silence_startup_failure() {
        let t = Duration::from_secs;
        assert!(!overdue(false, t(40), None));
        assert!(!overdue(false, t(100), Some(t(14))));
        assert!(overdue(false, t(100), Some(t(15))));
        assert!(overdue(false, t(180), None));
        assert!(!overdue(true, t(200), Some(t(50))));
    }

    #[test]
    fn vicehook_matches_only_the_exact_module_name() {
        assert!(is_vicehook(Path::new(r"D:\custom mods\vIcEhOoK.DlL")));
        for other in [
            "ViceHook.dll.off",
            "old-ViceHook.dll",
            "ViceHook.asi",
            "vise_core.dll",
            "ViceHook.dll/other.dll",
        ] {
            assert!(!is_vicehook(Path::new(other)), "{other}");
        }
    }
}
