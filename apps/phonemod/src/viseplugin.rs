//! PandaMart as a VISE plugin. VISE calls `vise_plugin_init`; from then on
//! the mod may start (front.rs), and only then. This file keeps what VISE
//! gave (the ABI numbers, the table's size, the capabilities, the game
//! image), says whether that fits this PandaMart, reads VISE's list of
//! natives from beside the `vise_core.dll` that is loaded, and places every
//! detour of the mod through VISE's `register_hook`.
//!
//! What VISE's version is, for the player: the two ABI numbers of the host
//! table and its capabilities. Not the version text of vise_core's log
//! (0.9.8 writes 0.7.1 there) and not the "abi" text of vise-bundle.json
//! ("1.1" for 1.10).
//!
//! Types after VISE's public header vise.h (ABI 1.10, MIT License,
//! Copyright (c) 2026 letilav0; crates\modsig\VISE-NOTICE.txt).

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use larp_loader::DetourError;

use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleHandleExW,
    GetModuleHandleW, GetProcAddress,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::core::{s, w};

pub(crate) mod native_input;

const OK: i32 = 0;
const ERR_NOT_SUPPORTED: i32 = 3;
const ERR_UNAVAILABLE: i32 = 7;
const LOG_INFO: i32 = 2;
const LOG_WARN: i32 = 3;
/// What the mod uses of the host table: up to `unregister_hook` (ABI 1.6).
const ABI_MAJOR: u16 = 1;
const ABI_MINOR_USED: u16 = 6;
/// The ABI minor of VISE 0.9.8, the oldest VISE the mod starts with.
pub const ABI_MINOR_NEEDED: u16 = 10;
const CAPABILITIES: [&str; 8] = ["natives", "events", "fibers", "overlay_draw", "keyboard", "pause_menu", "hooks", "log_read"];

#[repr(C)]
#[derive(Clone, Copy)]
struct View {
    data: *const u8,
    len: usize,
}

impl View {
    const fn of(text: &'static str) -> View {
        View { data: text.as_ptr(), len: text.len() }
    }
}

/// `vise_handle_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Handle {
    id: u32,
    generation: u32,
}

/// `vise_hook_desc_v1`.
#[repr(C)]
struct HookDesc {
    size: u32,
    flags: u32,
    target_rva: u64,
    detour: *const c_void,
    original: *mut *mut c_void,
    expected: *const u8,
    expected_len: u32,
    reserved: u32,
}

/// `vise_host_api_v1` of ABI 1.10: every slot, the ones the mod does not
/// call as plain addresses.
#[repr(C)]
pub struct Host {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    ctx: *mut c_void,
    log: Option<unsafe extern "C" fn(*mut c_void, i32, View)>,
    register_tick: Option<unsafe extern "C" fn(*mut c_void, extern "C" fn(*mut c_void, f64), *mut c_void, *mut Handle) -> i32>,
    unregister_tick: Option<unsafe extern "C" fn(*mut c_void, Handle) -> i32>,
    query_capability: Option<unsafe extern "C" fn(*mut c_void, View, *mut i32) -> i32>,
    register_ui: usize,
    unregister_ui: usize,
    invoke_native: Option<unsafe extern "C" fn(*mut c_void, u64, *mut native_input::Call) -> i32>,
    invoke_interface: usize,
    resolve_native_name: Option<unsafe extern "C" fn(*mut c_void, View, *mut u64) -> i32>,
    is_menu_open: Option<unsafe extern "C" fn(*mut c_void, *mut i32) -> i32>,
    target_image: Option<unsafe extern "C" fn(*mut c_void, *mut TargetImage) -> i32>,
    // ABI 1.3: events. 1.4: scripts, HUD, keys. 1.5: pause menu.
    events: [usize; 3],
    scripts_hud_keys: [usize; 7],
    pause_menu: [usize; 4],
    // ABI 1.6.
    register_hook: Option<unsafe extern "C" fn(*mut c_void, *const HookDesc, *mut Handle) -> i32>,
    unregister_hook: Option<unsafe extern "C" fn(*mut c_void, Handle) -> i32>,
    // ABI 1.7.
    read_log: usize,
}

/// Where the host table's first part ends: what `target_image` needs.
const HEAD: usize = std::mem::offset_of!(Host, events);
/// What the table must cover for the hooks.
const WITH_HOOKS: usize = std::mem::offset_of!(Host, read_log);

/// `vise_target_image_info_v1`.
#[repr(C)]
struct TargetImage {
    size: u32,
    coff_timestamp: u32,
    base_address: u64,
    image_size: u64,
    build: View,
}

/// `vise_plugin_info_v1`.
#[repr(C)]
pub struct Info {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    name: View,
    version: View,
    author: View,
}

/// `vise_core_status_info_t`, as visephone.rs reads it.
#[repr(C)]
#[derive(Default)]
struct CoreStatus {
    size: u32,
    state: i32,
    loaded_plugins: u32,
    failed_plugins: u32,
    image: u64,
    ticks: u64,
    watch: u32,
    reserved: u32,
}

/// What VISE gave at `vise_plugin_init`.
#[derive(Debug, Clone)]
struct Seen {
    table_size: u32,
    abi: (u16, u16),
    capabilities: Vec<(&'static str, Option<bool>)>,
    /// time stamp, base, size, build; or VISE's status when it gave none.
    image: Result<(u32, u64, u64, String), String>,
    thread: u32,
    same_thread_as_attach: bool,
    since_attach_ms: u128,
    title_mapped: Option<usize>,
    /// VISE's state and script ticks at that moment.
    core: Option<(i32, u64)>,
    pinned: bool,
    /// Whether the table has both hook functions.
    hook_calls: bool,
    /// How long the game had run when VISE called.
    game_age: Option<Duration>,
}

static SEEN: OnceLock<Seen> = OnceLock::new();
static ATTACHED: OnceLock<(Instant, u32)> = OnceLock::new();
static REPORTED: AtomicBool = AtomicBool::new(false);
/// VISE's host table, kept from the entry on: VISE hands the same table to
/// the shutdown call, so it lives as long as the plugin.
static HOST: AtomicPtr<Host> = AtomicPtr::new(std::ptr::null_mut());
/// How often VISE called the entry of this copy.
static ENTRIES: AtomicU32 = AtomicU32::new(0);
/// VISE took the plugin's hooks away (shutdown, reload).
static SHUT: AtomicBool = AtomicBool::new(false);
/// The hooks VISE placed for the mod: the function's offset and VISE's handle.
static HOOKS: Mutex<Vec<(u64, Handle)>> = Mutex::new(Vec::new());
/// How many hooks VISE refused.
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// A process older than this when VISE calls gets a warning in the log.
/// It is no reason to stay off: the age of the process does not say that
/// the game world has begun (a menu, a slow first start), and the mod can
/// read nothing of the title before its hooks that would say so.
pub const OLD_PROCESS: Duration = Duration::from_secs(180);

/// Why the mod stays off, for the choice of the player's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Misfit {
    /// VISE is older than 0.9.8 (text 1).
    Older(String),
    /// VISE and this PandaMart do not fit (text 2).
    Other(String),
}

/// Whether VISE has called the entry of this copy and this copy is the one
/// that runs.
pub fn entered() -> bool {
    SEEN.get().is_some()
}

/// How long this process has run.
fn game_age() -> Option<Duration> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut made, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: our own process and four cells of ours.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut made, &mut exit, &mut kernel, &mut user) } == 0 {
        return None;
    }
    // 100 ns since 1601; the Unix epoch is 11,644,473,600 s later.
    let made = (u64::from(made.dwHighDateTime) << 32 | u64::from(made.dwLowDateTime)) / 10_000_000;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() + 11_644_473_600;
    Some(Duration::from_secs(now.saturating_sub(made)))
}

/// From `DllMain`: when and on which thread this DLL was loaded.
pub fn attached() {
    // SAFETY: no arguments, no failure.
    let _ = ATTACHED.set((Instant::now(), unsafe { GetCurrentThreadId() }));
}

fn core_status() -> Option<(i32, u64)> {
    // SAFETY: a borrowed handle of a loaded module, used at once; the
    // status call fills at most the size it is given.
    unsafe {
        let core = GetModuleHandleW(w!("vise_core.dll"));
        if core.is_null() {
            return None;
        }
        let get = GetProcAddress(core, s!("vise_core_get_status"))?;
        let get: unsafe extern "C" fn(*mut CoreStatus) -> i32 = std::mem::transmute(get);
        let mut status = CoreStatus { size: size_of::<CoreStatus>() as u32, ..CoreStatus::default() };
        (get(&mut status) == 1 && status.size >= 32).then_some((status.state, status.ticks))
    }
}

/// Keeps this DLL loaded for the life of the process: its hooks and threads
/// do not stand an unload, so a plugin reload must not take it away.
fn pin() -> bool {
    let mut module = std::ptr::null_mut();
    // SAFETY: the address of a function of this DLL names its module.
    unsafe {
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, pin as *const () as *const u16, &mut module) != 0
    }
}

/// # Safety
/// `host` is VISE's host table: readable for the `size` it states.
unsafe fn look(host: *const Host) -> Seen {
    // SAFETY: by contract; each slot is read only when the stated size covers it.
    unsafe {
        let size = (*host).size as usize;
        let has = |end: usize| size >= end;
        let ctx = (*host).ctx;
        let capabilities = CAPABILITIES
            .iter()
            .map(|&name| {
                let mut present = 0;
                let answer = if has(std::mem::offset_of!(Host, register_ui)) {
                    (*host).query_capability.and_then(|q| (q(ctx, View::of(name), &mut present) == OK).then_some(present != 0))
                } else {
                    None
                };
                (name, answer)
            })
            .collect();
        let image = if has(HEAD) {
            match (*host).target_image {
                Some(target) => {
                    let mut t = TargetImage { size: size_of::<TargetImage>() as u32, coff_timestamp: 0, base_address: 0, image_size: 0, build: View { data: std::ptr::null(), len: 0 } };
                    match target(ctx, &mut t) {
                        OK => {
                            let build = if t.build.data.is_null() || t.build.len > 64 {
                                String::new()
                            } else {
                                String::from_utf8_lossy(std::slice::from_raw_parts(t.build.data, t.build.len)).into_owned()
                            };
                            Ok((t.coff_timestamp, t.base_address, t.image_size, build))
                        }
                        status => Err(format!("target_image answered status {status}")),
                    }
                }
                None => Err("the table has no target_image".into()),
            }
        } else {
            Err(format!("the table is {size} bytes, too short for target_image"))
        };
        let thread = GetCurrentThreadId();
        let attach = ATTACHED.get();
        Seen {
            table_size: (*host).size,
            abi: ((*host).abi_major, (*host).abi_minor),
            capabilities,
            image,
            thread,
            same_thread_as_attach: attach.is_some_and(|a| a.1 == thread),
            since_attach_ms: attach.map_or(0, |a| a.0.elapsed().as_millis()),
            title_mapped: larp_hle::title::find(),
            core: core_status(),
            pinned: pin(),
            hook_calls: has(WITH_HOOKS) && (*host).register_hook.is_some() && (*host).unregister_hook.is_some(),
            game_age: game_age(),
        }
    }
}

/// Whether what VISE gave fits this PandaMart; `title` is the image the mod
/// found. Decided by numbers and answers only: the ABI pair, the table's
/// size, the capabilities, the image.
fn judge(seen: &Seen, title: usize) -> Result<(), Misfit> {
    let (major, minor) = seen.abi;
    if major != ABI_MAJOR {
        return Err(Misfit::Other(format!("VISE's ABI is {major}.{minor}; this PandaMart is written for ABI {ABI_MAJOR}")));
    }
    if minor < ABI_MINOR_NEEDED {
        return Err(Misfit::Older(format!("VISE's ABI is {major}.{minor}; VISE 0.9.8 has {ABI_MAJOR}.{ABI_MINOR_NEEDED}")));
    }
    if !seen.hook_calls {
        return Err(Misfit::Other(format!("VISE's host table ({} bytes) has no hook functions", seen.table_size)));
    }
    for needed in ["hooks", "natives"] {
        if !seen.capabilities.contains(&(needed, Some(true))) {
            return Err(Misfit::Other(format!("VISE does not offer '{needed}' in this game")));
        }
    }
    match &seen.image {
        Err(why) => return Err(Misfit::Other(format!("VISE names no game image: {why}"))),
        Ok((_, base, _, _)) if *base as usize != title => {
            return Err(Misfit::Other(format!("VISE's game image is at {base:#x}, the mod's at {title:#x}")));
        }
        Ok(_) => {}
    }
    Ok(())
}

/// How old the process was when VISE called, if that is long.
pub fn called_late() -> Option<Duration> {
    SEEN.get().and_then(|s| s.game_age).filter(|age| *age > OLD_PROCESS)
}

/// Whether the VISE that called fits; `title` is the image the mod found.
pub fn fits(title: usize) -> Result<(), Misfit> {
    judge(SEEN.get().ok_or_else(|| Misfit::Older("VISE has not called the plugin".into()))?, title)
}

fn status_text(status: i32) -> &'static str {
    match status {
        1 => "VISE calls the request invalid (the function's place or the hook is not code of the game)",
        3 => "the function's first instructions cannot be moved (vise.log says why)",
        4 => "another plugin already hooks this function",
        5 => "VISE has no free hook, or no memory near the function",
        6 => "the function does not start with the expected bytes",
        7 => "the hook could not be written in two seconds of tries",
        _ => "VISE answered with a status this PandaMart does not know",
    }
}

/// Every detour of the mod, placed by VISE (`larp_loader::set_hook_host`).
/// `original` gets VISE's way to call the function as it was, before the
/// hook is live.
///
/// # Safety
/// `target` is the start of a function of the game image VISE named;
/// `hook` has its signature and calling convention.
pub unsafe fn hook(target: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    let host = HOST.load(Ordering::Acquire);
    let base = SEEN.get().and_then(|s| s.image.as_ref().ok()).map(|i| i.1 as usize);
    let (Some(base), false, false) = (base, host.is_null(), SHUT.load(Ordering::Acquire)) else {
        return Err(DetourError::Vise(target, "VISE's plugin entry has not been called, or VISE shut the plugin down"));
    };
    let Some(rva) = target.checked_sub(base) else {
        return Err(DetourError::Vise(target, "the function lies before the game image"));
    };
    let desc = HookDesc {
        size: size_of::<HookDesc>() as u32,
        flags: 0,
        target_rva: rva as u64,
        detour: hook as *const c_void,
        // An AtomicUsize is one pointer-sized cell: VISE writes the address there.
        original: original.as_ptr().cast(),
        expected: std::ptr::null(),
        expected_len: 0,
        reserved: 0,
    };
    // SAFETY: the table was checked to cover the hook functions (`judge`,
    // before front.rs sets this as the hook host) and lives as long as the
    // plugin; the descriptor and the handle are ours for the call.
    let status = unsafe {
        let Some(register) = (*host).register_hook else {
            return Err(DetourError::Vise(target, "VISE's host table has no hook function"));
        };
        let mut handle = Handle::default();
        let mut status = register((*host).ctx, &desc, &mut handle);
        // "Could not be written just now; retry" (vise.h).
        for _ in 0..40 {
            if status != ERR_UNAVAILABLE {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
            status = register((*host).ctx, &desc, &mut handle);
        }
        if status == OK {
            HOOKS.lock().unwrap_or_else(|e| e.into_inner()).push((rva as u64, handle));
        }
        status
    };
    if status == OK {
        tracing::info!("vise hook: title+{rva:#x} hooked through VISE");
        Ok(())
    } else {
        REFUSED.fetch_add(1, Ordering::AcqRel);
        tracing::warn!("vise hook: title+{rva:#x} not hooked: status {status}, {}", status_text(status));
        Err(DetourError::Vise(target, status_text(status)))
    }
}

/// Takes back every hook VISE placed for the mod (a start that failed
/// half-way). A hook VISE cannot take back just now stays, and its detour
/// passes through once the mod is off. Returns how many were taken back and
/// how many stay.
pub fn unhook_all() -> (usize, usize) {
    let host = HOST.load(Ordering::Acquire);
    let mut hooks = HOOKS.lock().unwrap_or_else(|e| e.into_inner());
    let before = hooks.len();
    if host.is_null() {
        return (0, before);
    }
    hooks.retain(|&(rva, handle)| {
        // SAFETY: as in `hook`; the handle is one VISE gave for this plugin.
        let status = unsafe { (*host).unregister_hook.map_or(ERR_NOT_SUPPORTED, |unregister| unregister((*host).ctx, handle)) };
        if status != OK {
            tracing::warn!("vise hook: title+{rva:#x} not taken back (status {status}): it stays and passes through");
        }
        status != OK
    });
    (before - hooks.len(), hooks.len())
}

/// How many hooks VISE holds for the mod.
pub fn hooks_placed() -> usize {
    HOOKS.lock().unwrap_or_else(|e| e.into_inner()).len()
}

/// How many hooks VISE refused to place.
pub fn hooks_refused() -> u32 {
    REFUSED.load(Ordering::Acquire)
}

/// Whether VISE has taken the plugin's hooks away since the start.
pub fn shut_down() -> bool {
    SHUT.load(Ordering::Acquire)
}

/// VISE's plugin entry. The first call of a game makes this copy the one
/// that runs (if no other copy runs yet) and keeps the host table; the mod's
/// own thread then decides whether it fits and starts (front.rs). A second
/// call in the same game (a plugin reload) is refused: the mod's state and
/// its threads do not stand a second start.
///
/// # Safety
/// Called by VISE with its host table and a plugin info to fill.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_init(host: *const Host, info: *mut Info) -> i32 {
    static NAME: &str = "PandaMart";
    static VERSION: &str = env!("CARGO_PKG_VERSION");
    if !info.is_null() {
        // SAFETY: VISE's own struct to fill; the texts live as long as the DLL.
        unsafe {
            (*info).size = size_of::<Info>() as u32;
            (*info).abi_major = ABI_MAJOR;
            (*info).abi_minor = ABI_MINOR_USED;
            (*info).name = View::of(NAME);
            (*info).version = View::of(VERSION);
            (*info).author = View::of(NAME);
        }
    }
    if host.is_null() {
        return OK;
    }
    std::panic::catch_unwind(|| {
        // SAFETY: the size and the two ABI numbers are the table's first 8 bytes.
        let (size, ctx_end) = unsafe { ((*host).size as usize, std::mem::offset_of!(Host, register_tick)) };
        if size < ctx_end {
            return OK;
        }
        // SAFETY: the table covers `log`.
        let say = |level: i32, text: &str| unsafe {
            if let Some(log) = (*host).log {
                log((*host).ctx, level, View { data: text.as_ptr(), len: text.len() });
            }
        };
        if ENTRIES.fetch_add(1, Ordering::AcqRel) > 0 {
            say(LOG_WARN, "PandaMart: VISE called this plugin a second time in one game. PandaMart does not start twice: start the game again to load it anew.");
            tracing::warn!("vise plugin: VISE called the entry a second time in this game: refused, nothing started twice");
            return ERR_NOT_SUPPORTED;
        }
        if !crate::front::claim() {
            say(LOG_WARN, "PandaMart: another copy of PandaMart runs in this game already. This copy stays off; phonemod.log of the running one names both. Remove one of the two.");
            return OK;
        }
        // SAFETY: by contract.
        let seen = unsafe { look(host) };
        say(LOG_INFO, &format!(
            "PandaMart: loaded as a plugin (ABI {}.{}, table {} bytes). phonemod.log says whether it started.",
            seen.abi.0, seen.abi.1, seen.table_size
        ));
        HOST.store(host.cast_mut(), Ordering::Release);
        // Register on the VISE loader thread. The callback remains dormant until
        // front.rs has checked the game and confirmed a missing GameInput import.
        if size >= size_of::<Host>() && native_input::supported(&seen) {
            // SAFETY: VISE supplied a complete table for this plugin.
            if !native_input::register(unsafe { &*host }) {
                say(LOG_WARN, "PandaMart: Native phone controls unavailable from the current VISE host");
            }
        }
        let _ = SEEN.set(seen);
        OK
    })
    .unwrap_or(OK)
}

/// VISE's optional shutdown call. By then VISE has taken the plugin's hooks
/// away (vise.h), so the mod has no update and no phone hook left. What it
/// holds in memory stays as it is, and a save of the title still writes it.
///
/// # Safety
/// Called by VISE with the host table it gave to the entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_shutdown(_host: *const Host) {
    let _ = std::panic::catch_unwind(|| {
        if !SHUT.swap(true, Ordering::AcqRel) && entered() {
            if !_host.is_null() && native_input::registered() {
                // SAFETY: the registered callback used this host table during init.
                native_input::unregister(unsafe { &*_host });
            }
            HOOKS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            tracing::warn!("vise plugin: VISE shut the plugin down and took its hooks away. PandaMart does nothing more in this game; start the game again.");
        }
    });
}

/// The folder of the `vise_core.dll` loaded in this process.
pub fn core_folder() -> Option<PathBuf> {
    // SAFETY: a borrowed handle, used at once for its file name.
    let core = unsafe { GetModuleHandleW(w!("vise_core.dll")) };
    if core.is_null() {
        return None;
    }
    larp_hle::runtime::image_path(core as usize)?.parent().map(PathBuf::from)
}

/// The list to read: `natives.<build>.json` for the build VISE named, else
/// the only `natives.*.json` there is.
fn list_file(profiles: &std::path::Path, build: Option<&str>) -> Result<PathBuf, String> {
    if let Some(build) = build.filter(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')) {
        return Ok(profiles.join(format!("natives.{build}.json")));
    }
    let mut lists: Vec<PathBuf> = std::fs::read_dir(profiles)
        .map_err(|e| format!("{}: {e}", profiles.display()))?
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("natives.") && n.ends_with(".json")))
        .collect();
    match lists.len() {
        1 => Ok(lists.remove(0)),
        n => Err(format!("{n} lists of natives in {} and no build named by VISE", profiles.display())),
    }
}

/// VISE's list of natives for the game it runs in: `natives.<build>.json`
/// in the `profiles` folder beside the `vise_core.dll` loaded in this
/// process, and no other file. With it: the file's path.
pub fn list() -> Result<(PathBuf, modsig::vise::List), String> {
    let build = SEEN.get().and_then(|s| s.image.as_ref().ok()).map(|i| i.3.as_str());
    let folder = core_folder().ok_or_else(|| "vise_core.dll is not loaded".to_string())?;
    let file = list_file(&folder.join("profiles"), build)?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let list = modsig::vise::read(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok((file, list))
}

/// Writes to phonemod.log, once, what VISE gave. Call before the decision
/// whether it fits. False when VISE has not called the plugin entry.
pub fn report(title: usize) -> bool {
    let Some(seen) = SEEN.get() else { return false };
    if REPORTED.swap(true, Ordering::AcqRel) {
        return true;
    }
    let capabilities: Vec<String> = seen.capabilities.iter().map(|(n, a)| format!("{n} {}", match a { Some(true) => "yes", Some(false) => "no", None => "not answered" })).collect();
    tracing::info!("vise plugin: ABI {}.{}, host table {} bytes; capabilities: {}", seen.abi.0, seen.abi.1, seen.table_size, capabilities.join(", "));
    match &seen.image {
        Ok((stamp, base, size, build)) => tracing::info!(
            "vise plugin: game image at {base:#x}, {size} bytes, time stamp {stamp:#x}, build '{build}'; the title the mod found is at {title:#x} ({})",
            if *base as usize == title { "the same" } else { "NOT the same" }
        ),
        Err(why) => tracing::warn!("vise plugin: no game image from VISE: {why}"),
    }
    tracing::info!(
        "vise plugin: entry called on thread {} ({}), {} ms after this DLL was loaded and {} after the game started; title image mapped then: {}; VISE then: {}; this DLL pinned against unload: {}",
        seen.thread,
        if seen.same_thread_as_attach { "the thread that loaded the DLL" } else { "another thread than the one that loaded the DLL" },
        seen.since_attach_ms,
        seen.game_age.map_or("an unknown time".into(), |age| format!("{} s", age.as_secs())),
        seen.title_mapped.map_or("no".into(), |b| format!("yes, at {b:#x}")),
        seen.core.map_or("no status".into(), |(state, ticks)| format!("state {state}, {ticks} script ticks")),
        if seen.pinned { "yes" } else { "no" },
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The layouts vise.h gives for a 64-bit build.
    #[test]
    fn the_structs_have_the_headers_sizes() {
        assert_eq!(std::mem::offset_of!(Host, ctx), 8);
        assert_eq!(std::mem::offset_of!(Host, log), 16);
        assert_eq!(std::mem::offset_of!(Host, query_capability), 40);
        assert_eq!(std::mem::offset_of!(Host, invoke_native), 64);
        assert_eq!(std::mem::offset_of!(Host, target_image), 96);
        assert_eq!(HEAD, 104);
        // 14 slots of ABI 1.3 to 1.5, then the two hook functions and the log reader.
        assert_eq!(std::mem::offset_of!(Host, register_hook), 216);
        assert_eq!(std::mem::offset_of!(Host, unregister_hook), 224);
        assert_eq!(WITH_HOOKS, 232);
        // The table VISE 0.9.8 hands over is 240 bytes (run of 2026-12-23).
        assert_eq!(size_of::<Host>(), 240);
        assert_eq!(size_of::<HookDesc>(), 48);
        assert_eq!(size_of::<Handle>(), 8);
        assert_eq!(size_of::<TargetImage>(), 40);
        assert_eq!(size_of::<Info>(), 56);
        assert_eq!(size_of::<CoreStatus>(), 40);
    }

    unsafe extern "C" fn capability(_: *mut c_void, name: View, out: *mut i32) -> i32 {
        // SAFETY: the test's own view and out cell.
        unsafe {
            let name = std::slice::from_raw_parts(name.data, name.len);
            *out = i32::from(name == b"hooks" || name == b"natives");
        }
        OK
    }

    unsafe extern "C" fn image(_: *mut c_void, out: *mut TargetImage) -> i32 {
        static BUILD: &str = "1.0.2.1";
        // SAFETY: the caller's struct.
        unsafe {
            (*out).coff_timestamp = 0x6af7_83d4;
            (*out).base_address = 0x7ff6_0000_0000;
            (*out).image_size = 184_995_840;
            (*out).build = View::of(BUILD);
        }
        OK
    }

    pub(super) fn host(size: usize) -> Host {
        Host {
            size: size as u32, abi_major: 1, abi_minor: 10, ctx: std::ptr::null_mut(), log: None,
            register_tick: None, unregister_tick: None, query_capability: Some(capability), register_ui: 0, unregister_ui: 0,
            invoke_native: None, invoke_interface: 0, resolve_native_name: None, is_menu_open: None, target_image: Some(image),
            events: [0; 3], scripts_hud_keys: [0; 7], pause_menu: [0; 4],
            register_hook: Some(register), unregister_hook: Some(unregister), read_log: 0,
        }
    }

    /// What the test's `register` answers, and what it was asked.
    static ANSWERS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    static ASKED: Mutex<Vec<(u64, usize)>> = Mutex::new(Vec::new());

    unsafe extern "C" fn register(_: *mut c_void, desc: *const HookDesc, out: *mut Handle) -> i32 {
        // SAFETY: the descriptor and handle of `hook`.
        unsafe {
            assert_eq!((*desc).size, 48);
            assert_eq!(((*desc).flags, (*desc).reserved, (*desc).expected_len), (0, 0, 0));
            ASKED.lock().unwrap().push(((*desc).target_rva, (*desc).detour as usize));
            let status = ANSWERS.lock().unwrap().pop().unwrap_or(OK);
            if status == OK {
                *(*desc).original = 0x1234_5678usize as *mut c_void;
                *out = Handle { id: 7, generation: 1 };
            }
            status
        }
    }

    unsafe extern "C" fn unregister(_: *mut c_void, handle: Handle) -> i32 {
        assert_eq!((handle.id, handle.generation), (7, 1));
        OK
    }

    #[test]
    fn a_full_table_is_read_and_a_short_one_is_not_read_past_its_end() {
        // SAFETY: tables of this test, read within their stated sizes.
        let full = unsafe { look(&host(size_of::<Host>())) };
        assert!(full.hook_calls);
        assert_eq!(full.abi, (1, 10));
        assert_eq!(full.image.as_ref().unwrap().3, "1.0.2.1");
        assert!(full.capabilities.contains(&("hooks", Some(true))));
        assert!(full.capabilities.contains(&("fibers", Some(false))));
        // SAFETY: as above.
        let short = unsafe { look(&host(std::mem::offset_of!(Host, target_image))) };
        assert!(short.image.is_err());
        assert!(!short.hook_calls);
        // SAFETY: as above. A table that ends before the hook functions.
        assert!(!unsafe { look(&host(WITH_HOOKS - 8)) }.hook_calls);
        assert!(short.capabilities.contains(&("hooks", Some(true))));
        // SAFETY: as above.
        let shorter = unsafe { look(&host(std::mem::offset_of!(Host, query_capability))) };
        assert!(shorter.capabilities.iter().all(|c| c.1.is_none()));
    }

    fn seen() -> Seen {
        // SAFETY: a table of this test.
        let mut seen = unsafe { look(&host(size_of::<Host>())) };
        seen.game_age = Some(Duration::from_secs(12));
        seen
    }
    const TITLE: usize = 0x7ff6_0000_0000;

    #[test]
    fn native_input_requires_a_known_native_image_and_vise_abi() {
        let mut s = seen();
        s.abi = (1, 11);
        assert!(!native_input::supported(&s)); // Legacy, even on a recent VISE
        s.image.as_mut().unwrap().2 = 185_020_416;
        assert!(native_input::supported(&s));
        s.abi.1 = 10;
        assert!(!native_input::supported(&s));
        s.abi.1 = 11;
        s.image.as_mut().unwrap().0 ^= 1;
        assert!(!native_input::supported(&s));
        s.image.as_mut().unwrap().0 ^= 1;
        s.image.as_mut().unwrap().3 = "unknown".into();
        assert!(!native_input::supported(&s));
    }

    #[test]
    fn vise_0_9_8_fits_and_each_other_case_gets_its_text() {
        assert_eq!(judge(&seen(), TITLE), Ok(()));
        // A newer VISE of the same ABI major fits by its numbers.
        let mut newer = seen();
        newer.abi = (1, 14);
        newer.table_size = 400;
        assert_eq!(judge(&newer, TITLE), Ok(()));
        // Older than 0.9.8: text 1.
        let mut older = seen();
        older.abi = (1, 9);
        assert!(matches!(judge(&older, TITLE), Err(Misfit::Older(_))));
        // Everything else that does not fit: text 2.
        let mut major = seen();
        major.abi = (2, 0);
        assert!(matches!(judge(&major, TITLE), Err(Misfit::Other(_))));
        let mut no_calls = seen();
        no_calls.hook_calls = false;
        assert!(matches!(judge(&no_calls, TITLE), Err(Misfit::Other(_))));
        let mut no_hooks = seen();
        no_hooks.capabilities.retain(|c| c.0 != "hooks");
        no_hooks.capabilities.push(("hooks", Some(false)));
        assert!(matches!(judge(&no_hooks, TITLE), Err(Misfit::Other(_))));
        let mut no_image = seen();
        no_image.image = Err("status 7".into());
        assert!(matches!(judge(&no_image, TITLE), Err(Misfit::Other(_))));
        assert!(matches!(judge(&seen(), TITLE + 0x1000), Err(Misfit::Other(_))));
        // An old process whose world has not begun fits: the age of the
        // process is no evidence of the world.
        let mut old = seen();
        old.game_age = Some(OLD_PROCESS + Duration::from_secs(3_600));
        assert_eq!(judge(&old, TITLE), Ok(()));
        // The age is not known: fits as well.
        let mut unknown = seen();
        unknown.game_age = None;
        assert_eq!(judge(&unknown, TITLE), Ok(()));
    }

    /// One test for the statics of this file: before VISE's call no hook is
    /// placed; after it each goes to VISE by its offset; a refusal comes
    /// back as an error and is not kept; "retry" is retried; all are taken
    /// back together.
    #[test]
    fn hooks_go_through_vise_or_nowhere() {
        static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
        // SAFETY: nothing is called: no host is set.
        let early = unsafe { hook(TITLE + 0x10, 0x55, &ORIGINAL) };
        assert!(matches!(early, Err(DetourError::Vise(_, _))));
        assert!(ASKED.lock().unwrap().is_empty());

        let table: &'static Host = Box::leak(Box::new(host(size_of::<Host>())));
        HOST.store(std::ptr::from_ref(table).cast_mut(), Ordering::Release);
        let _ = SEEN.set(seen());
        // SAFETY: the test's table answers; no code is changed.
        unsafe {
            assert_eq!(hook(TITLE + 0x4504480, 0x55, &ORIGINAL), Ok(()));
            assert_eq!(ORIGINAL.load(Ordering::Acquire), 0x1234_5678);
            assert_eq!(ASKED.lock().unwrap().last(), Some(&(0x4504480, 0x55)));
            // Another plugin has the function: an error, and no fallback.
            ANSWERS.lock().unwrap().push(4);
            assert!(matches!(hook(TITLE + 0x20, 0x55, &ORIGINAL), Err(DetourError::Vise(_, why)) if why.contains("another plugin")));
            // "Retry" once, then placed.
            ANSWERS.lock().unwrap().extend([OK, ERR_UNAVAILABLE]);
            assert_eq!(hook(TITLE + 0x30, 0x55, &ORIGINAL), Ok(()));
            // A function before the image is not asked for.
            assert!(hook(TITLE - 8, 0x55, &ORIGINAL).is_err());
        }
        assert_eq!(hooks_placed(), 2);
        assert_eq!(hooks_refused(), 1);
        assert_eq!(unhook_all(), (2, 0));
        assert_eq!(hooks_placed(), 0);
    }

    #[test]
    fn the_list_is_the_one_of_the_build_vise_named() {
        let p = std::path::Path::new(r"C:\x\profiles");
        assert_eq!(list_file(p, Some("1.0.2.1")).unwrap(), p.join("natives.1.0.2.1.json"));
        // A build text that is not a plain name is not put into a path.
        assert!(list_file(p, Some(r"..\..\x")).is_err());
    }
}
