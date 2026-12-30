//! The DLL's start: settings, log, the title, the addresses, the hooks.

use std::path::{Path, PathBuf};
use std::time::Instant;
#[cfg(windows)]
use std::time::Duration;

/// Called from `DllMain`: the settings go into the environment now (the
/// mod's files read their switches there), the rest on a thread of its own.
/// The mod itself starts only when VISE calls this DLL as its plugin (`run`).
#[cfg(windows)]
pub fn attach(module: usize) {
    let file = larp_hle::runtime::image_path(module);
    // Every copy of this DLL in the game writes its file name here, so that
    // the one that runs can name the others in its log.
    if let Some(path) = &file {
        let mut copies = std::env::var_os(COPIES).unwrap_or_default();
        if !copies.is_empty() {
            copies.push("|");
        }
        copies.push(path);
        // SAFETY: in DllMain, as the settings below.
        unsafe { std::env::set_var(COPIES, copies) };
    }
    let _ = OWN_FILE.set(file);
    let own = dll_dir(module).unwrap_or_else(|| PathBuf::from("."));
    // The folders people who play already have, however this DLL was loaded.
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let earlier = crate::folders::earlier_places(&own, exe.as_deref());
    let files = crate::folders::choose(&own, &earlier, &crate::folders::SETTINGS, |p| p.exists());
    let saves = crate::folders::choose(&own, &earlier, &crate::folders::SAVES, |p| p.exists());
    let dir = files.folder.clone();
    let _ = FOLDERS.set((files, saves));
    // The settings of the copy loaded first, as before: a later copy leaves
    // the environment alone.
    if std::env::var_os(SETTINGS_BY).is_none() {
        // SAFETY: in DllMain, while the loader loads its mods.
        unsafe { std::env::set_var(SETTINGS_BY, own.as_os_str()) };
        apply_settings(&dir);
    }
    let _ = std::thread::Builder::new().name("phonemod".into()).spawn(move || run(&dir));
}

/// Every copy of this DLL in the game writes its file name here, `|` between.
#[cfg(windows)]
const COPIES: &str = "PHONEMOD_COPIES";
/// The folder of the copy whose settings went into the environment.
#[cfg(windows)]
const SETTINGS_BY: &str = "PHONEMOD_SETTINGS_BY";
#[cfg(windows)]
static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
static OWN_FILE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();

#[cfg(windows)]
fn claim_name() -> Vec<u16> {
    format!("Local\\phonemod-{}", std::process::id()).encode_utf16().chain(Some(0)).collect()
}

/// Makes this copy the one copy of PandaMart that runs in this game. True
/// when it is; false when another copy was first. Called when VISE calls
/// this copy as its plugin, and by a copy that VISE never called when it
/// has to tell the player so.
#[cfg(windows)]
pub fn claim() -> bool {
    use std::sync::atomic::Ordering;
    if FIRST.load(Ordering::Acquire) {
        return true;
    }
    let name = claim_name();
    // SAFETY: a named mutex of our own, kept for the process's life.
    let first = unsafe {
        let m = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !m.is_null() && windows_sys::Win32::Foundation::GetLastError() != windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS
    };
    if first {
        FIRST.store(true, Ordering::Release);
    }
    first
}

/// Whether another copy of this DLL is the one that runs.
#[cfg(windows)]
fn claimed_elsewhere() -> bool {
    if FIRST.load(std::sync::atomic::Ordering::Acquire) {
        return false;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name = claim_name();
    // SAFETY: a look for the named mutex; the handle is closed at once, the
    // copy that made it keeps its own.
    unsafe {
        let m = windows_sys::Win32::System::Threading::OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
        if m.is_null() {
            return false;
        }
        windows_sys::Win32::Foundation::CloseHandle(m);
        true
    }
}

/// Says once for each other copy of this DLL in the game that it stays off
/// and why this one runs.
#[cfg(windows)]
fn name_other_copies(why_this_one: &str) {
    static SAID: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let Some(copies) = std::env::var_os(COPIES) else { return };
    let own = OWN_FILE.get().and_then(|f| f.as_deref());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    for other in copies.to_string_lossy().split('|').map(PathBuf::from) {
        if Some(other.as_path()) == own || said.contains(&other) {
            continue;
        }
        tracing::warn!(
            "phonemod: two copies of PandaMart are in this game. This one runs because {why_this_one}; {} stays off. Remove one of the two.",
            other.display()
        );
        said.push(other);
    }
}

/// The texts for the player when the mod stays off (STYLE.md: what
/// happened, then what to do).
#[cfg(windows)]
pub(crate) mod texts {
    pub const NO_VISE: &str = "PandaMart is off. It needs VISE 0.9.8 or newer. Install it and start the game again.";
    pub const NO_FIT: &str = "PandaMart is off. The installed VISE does not fit this PandaMart. Update both. Your homes, money and businesses stay in your save.";
    pub const WRONG_FOLDER: &str = "PandaMart is off. Its file is in the wrong folder. Move it to VISE's plugins folder and start the game again.";
    pub const HOOK_REFUSED: &str = "PandaMart is off. VISE could not place one of PandaMart's hooks in the game. vise.log says why. Your homes, money and businesses stay in your save.";
}

/// The text when VISE would not place a hook. The VISE is the right one then:
/// `holder` is the other mod's hook found in its place, if there is one.
#[cfg(windows)]
fn refused_text(holder: Option<&crate::shop::entry_hook::Holder>) -> String {
    let Some(holder) = holder else { return texts::HOOK_REFUSED.to_owned() };
    let (who, what) = match &holder.module {
        Some(name) => (name.clone(), format!("Turn {name} off")),
        None => ("Another mod".to_owned(), "Turn your other mods off one by one to find it".to_owned()),
    };
    format!("PandaMart is off. {who} already hooks a game function that PandaMart needs. {what} and start the game again. Your homes, money and businesses stay in your save.")
}

/// The text and the reason for a copy that VISE has not called `after`
/// seconds after the game appeared. `core` is the folder of the loaded
/// vise_core.dll, `own` the folder of this copy, `file` its path for the log.
#[cfg(windows)]
fn uncalled(core: Option<&Path>, own: Option<&Path>, file: &str, after: u64) -> (&'static str, String) {
    let Some(core) = core else {
        return (texts::NO_VISE, format!("no vise_core.dll is loaded {after} s after the game appeared, so nothing has called {file} as a plugin"));
    };
    let plugins = core.join("plugins");
    // Windows paths: the same folder whatever the case of its letters.
    let same = |a: &Path, b: &Path| a.as_os_str().to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(b.as_os_str().to_string_lossy().trim_end_matches('\\'));
    if own.is_some_and(|own| same(own, &plugins)) {
        // The file is where VISE loads its plugins from, and VISE did not
        // call it: VISE would not load it, or its plugins are switched off.
        return (texts::NO_FIT, format!("VISE is loaded from {} and has not called {file} as its plugin {after} s after the game appeared, though the file is in its plugins folder {}. vise.log in {} says why", core.display(), plugins.display(), core.display()));
    }
    (texts::WRONG_FOLDER, format!("VISE is loaded in this game and has not called {file} as its plugin {after} s after the game appeared. Move {file} to the plugins folder {}", plugins.display()))
}

/// Shows `text` to the player in a message box of its own thread, once per
/// game start whatever the text, and writes it to the log with `why`.
#[cfg(windows)]
fn tell_player(text: &str, why: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};
    static TOLD: std::sync::Once = std::sync::Once::new();
    // Our automated runs set LARP_TEST_DND=1: no window may come up in
    // them, so the text stands in the log only.
    if std::env::var("LARP_TEST_DND").as_deref() == Ok("1") {
        tracing::warn!("phonemod: off: {why}. A player would be shown (no box in a test run, LARP_TEST_DND=1): {text}");
        return;
    }
    tracing::warn!("phonemod: off: {why}. Shown to the player: {text}");
    let text = text.to_owned();
    TOLD.call_once(|| {
        // The player can close the box at any time; the game does not wait for it.
        let shown = std::thread::Builder::new().name("PandaMart notice".into()).spawn(move || {
            let wide = |t: &str| t.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
            let (body, title) = (wide(&text), wide("PandaMart"));
            // SAFETY: both strings are terminated and live for the whole call.
            let result = unsafe { MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST) };
            if result == 0 {
                tracing::warn!("phonemod: the notice could not be shown: {}", std::io::Error::last_os_error());
            }
        });
        if let Err(e) = shown {
            tracing::warn!("phonemod: the notice could not be started: {e}");
        }
    });
}

/// The mod stays off: no name gives an address from now on, and the player
/// is told once.
#[cfg(windows)]
fn stay_off(text: &'static str, why: &str) {
    crate::modaddr::refuse_all();
    tell_player(text, why);
}

#[cfg(windows)]
fn dll_dir(module: usize) -> Option<PathBuf> {
    larp_hle::runtime::image_path(module).and_then(|p| p.parent().map(Path::to_path_buf))
}

/// The settings read through [`larp_core::given`].
#[cfg(target_os = "linux")]
const SETTINGS: [&str; 11] = [
    "LARP_SHOP", "LARP_SHOP_PICTURES", "LARP_PANDAMART_INI", "PHONEMOD_CRUISE_DECKS",
    "PHONEMOD_CRUISE_WALKWAYS", "PHONEMOD_CRUISE_CAR", "PHONEMOD_CRUISE_FORE",
    "PHONEMOD_CRUISE_NATIVE_WALK", "LARP_PANDAMART_LANG", "PHONEMOD_LANG", "LARP_GAME_LANGUAGE",
];

/// `phonemod.ini` beside the DLL: `NAME=value` lines for the mod's
/// switches (`LARP_*`, `PHONEMOD_*`; `#` starts a comment). A name already
/// set in the environment keeps its value. The shop is on unless the file
/// or the environment says `LARP_SHOP=0`. The window fallback uses Y on the phone home screen.
fn apply_settings(dir: &Path) {
    // Ship the walkable beta in the DLL. Keep the loader's original
    // surface and allow the normal environment or file overrides.
    // On Linux the host puts the page on the phone's own screen (phonelayer.rs).
    let mut pairs: Vec<(String, String)> = [
        "LARP_SHOP", #[cfg(windows)] "PHONEMOD_PHONE_SCREEN", "PHONEMOD_CRUISE_DECKS",
        "PHONEMOD_CRUISE_WALKWAYS", "PHONEMOD_CRUISE_CAR", "PHONEMOD_CRUISE_FORE",
    ].into_iter().map(|key| (key.to_owned(), "1".to_owned())).collect();
    for (key, name) in [("LARP_SHOP_PICTURES", "catalog"), ("LARP_PANDAMART_INI", "pandamart.ini")] {
        let path = dir.join(name);
        if path.exists() { pairs.push((key.into(), path.to_string_lossy().into_owned())); }
    }
    if let Ok(text) = std::fs::read_to_string(dir.join("phonemod.ini")) {
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                if k.starts_with("LARP_") || k.starts_with("PHONEMOD_") {
                    pairs.retain(|(n, _)| n != k);
                    pairs.push((k.to_owned(), v.trim().to_owned()));
                }
            }
        }
    }
    #[cfg(windows)]
    for (k, v) in pairs {
        if std::env::var_os(&k).is_none() {
            // SAFETY: in DllMain, while the loader loads its mods.
            unsafe { std::env::set_var(k, v) };
        }
    }
    // PengVIn's threads already run: the environment stays as it is.
    #[cfg(target_os = "linux")]
    {
        for (k, _) in pairs.iter().filter(|(k, _)| !SETTINGS.contains(&k.as_str())) {
            tracing::warn!("phonemod.ini: {k} has no effect here; a test switch is read from the environment");
        }
        larp_core::given::set(pairs.into_iter().collect());
    }
}

/// Where the log, the per-save files and the panel dumps go: the loader's
/// data folder when the environment names one (`LARP_DATA_DIR`: per test
/// run in our harness), else the DLL's own folder.
fn home(dir: &Path) -> PathBuf {
    if let Some(data) = std::env::var_os("LARP_DATA_DIR") {
        return PathBuf::from(data);
    }
    #[cfg(windows)]
    if let Some((_, saves)) = FOLDERS.get() {
        return saves.folder.clone();
    }
    dir.to_path_buf()
}

/// The folders chosen at the DLL's load: the settings' and the saves'.
#[cfg(windows)]
static FOLDERS: std::sync::OnceLock<(crate::folders::Chosen, crate::folders::Chosen)> = std::sync::OnceLock::new();

#[cfg(windows)]
fn init_log(dir: &Path) {
    let path = std::env::var_os("PHONEMOD_LOG").map_or_else(|| home(dir).join("phonemod.log"), PathBuf::from);
    if let Ok(file) = std::fs::File::create(&path) {
        let _ = tracing_subscriber::fmt().with_writer(std::sync::Mutex::new(file)).with_ansi(false).with_target(true).try_init();
    }
}

#[cfg(windows)]
fn os_locale() -> Option<String> {
    let mut buf = [0u16; 85];
    // SAFETY: the OS receives the capacity in wide characters, including NUL.
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..(n as usize - 1).min(buf.len())]))
}

#[cfg(target_os = "linux")]
fn os_locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(|key|
        std::env::var(key).ok().filter(|value| !value.trim().is_empty()))
}

fn init_language(dir: &Path) {
    let locale = os_locale();
    let lang = larp_i18n::init_with(Some(dir), locale.as_deref(), larp_core::given::var);
    let (skipped, repeated) = larp_i18n::stats();
    tracing::info!("phonemod: language {} ({}), {skipped} unread catalog rows, {repeated} repeated", lang.tag(), lang.name());
}

/// How long after the title appeared a copy that VISE has not called waits
/// before it tells the player that VISE is missing.
#[cfg(windows)]
const NO_VISE_AFTER: Duration = Duration::from_secs(180);

#[cfg(windows)]
fn log_start(dir: &Path) {
    init_log(dir);
    init_language(dir);
    tracing::info!("phonemod {}: loaded", env!("CARGO_PKG_VERSION"));
    tracing::info!(
        "phonemod: this copy is {}; its files are read from {} and its data kept in {}",
        OWN_FILE.get().and_then(|f| f.as_deref()).map_or("unknown".into(), |f| f.display().to_string()),
        dir.display(),
        home(dir).display()
    );
    if let Some((files, saves)) = FOLDERS.get() {
        tracing::info!("phonemod: settings and pictures from {} ({})", files.folder.display(), files.why);
        if std::env::var_os("LARP_DATA_DIR").is_none() {
            tracing::info!("phonemod: saves and this log in {} ({})", saves.folder.display(), saves.why);
        }
    }
    if let Some(by) = std::env::var_os(SETTINGS_BY).filter(|by| dll_dir_of_own().is_some_and(|own| own.as_os_str() != by)) {
        tracing::warn!("phonemod: the settings in the environment were put there by the copy in {}, which was loaded first", PathBuf::from(by).display());
    }
}

#[cfg(windows)]
fn dll_dir_of_own() -> Option<PathBuf> {
    OWN_FILE.get().and_then(|f| f.as_deref()).and_then(|f| f.parent().map(Path::to_path_buf))
}

#[cfg(windows)]
fn run(dir: &Path) {
    // The mod starts only as VISE's plugin. Until VISE calls, this copy
    // writes nothing: not its log either, which another copy may own.
    let mut title_since: Option<Instant> = None;
    loop {
        if crate::viseplugin::entered() {
            break;
        }
        if claimed_elsewhere() {
            return;
        }
        if title_since.is_none() && larp_hle::title::find().is_some() {
            title_since = Some(Instant::now());
        }
        if title_since.is_some_and(|since| since.elapsed() >= NO_VISE_AFTER) {
            if claim() {
                log_start(dir);
                name_other_copies("it was the first to see that VISE loaded none of them");
                let file = OWN_FILE.get().and_then(|f| f.as_deref()).map_or("this DLL".into(), |f| f.display().to_string());
                if std::env::var("LARP_SHOP").as_deref() != Ok("1") {
                    crate::modaddr::refuse_all();
                    tracing::info!("phonemod: off (LARP_SHOP is not 1)");
                } else {
                    let (text, why) = uncalled(crate::viseplugin::core_folder().as_deref(), dll_dir_of_own().as_deref(), &file, NO_VISE_AFTER.as_secs());
                    stay_off(text, &why);
                }
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    const RUNS: &str = "VISE loaded it as its plugin";
    log_start(dir);
    name_other_copies(RUNS);
    if std::env::var("LARP_SHOP").as_deref() != Ok("1") {
        crate::modaddr::refuse_all();
        tracing::info!("phonemod: off (LARP_SHOP is not 1)");
        return;
    }
    let started = Instant::now();
    // Wait until the title and its mods have loaded before selecting a script host.
    let mut next_check = Duration::ZERO;
    let base = loop {
        if started.elapsed() >= next_check {
            crate::vicehook::check_api();
            next_check = started.elapsed() + Duration::from_secs(1);
        }
        if let Some(b) = larp_hle::title::find() {
            break b;
        }
        if started.elapsed() > Duration::from_secs(600) {
            crate::vicehook::warn_if_loaded();
            crate::modaddr::refuse_all();
            tracing::warn!("phonemod: no title image appeared in 10 minutes: off");
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let file = larp_hle::runtime::image_path(base);
    tracing::info!("phonemod: the title is at {base:#x} after {} ms ({})", started.elapsed().as_millis(), file.as_deref().map_or("no file".into(), |f| f.display().to_string()));
    // What VISE gave, and whether it fits. Nothing of the game is touched
    // before this is decided: no hook, no pad or save wrap, no saves folder.
    crate::viseplugin::report(base);
    if let Err(misfit) = crate::viseplugin::fits(base) {
        use crate::viseplugin::Misfit;
        match misfit {
            Misfit::Older(why) => stay_off(texts::NO_VISE, &why),
            Misfit::Other(why) => stay_off(texts::NO_FIT, &why),
        }
        return;
    }
    if let Some(age) = crate::viseplugin::called_late() {
        tracing::warn!("phonemod: VISE called the plugin {} s after the process started. The mod starts all the same; if the game world had begun by then, a save loaded before this moment was not seen by the mod", age.as_secs());
    }
    // The natives come from VISE's list, each checked in the title; the mod
    // does not search the title for them.
    let (list_file, list) = match crate::viseplugin::list() {
        Ok(found) => found,
        Err(why) => {
            stay_off(texts::NO_FIT, &format!("VISE's list of natives could not be read: {why}"));
            return;
        }
    };
    tracing::info!("vise list: {} (build '{}', {} natives)", list_file.display(), list.build, list.by_name.len());
    crate::modaddr::set_in_dll(crate::world::tick);
    if let Err(e) = crate::modaddr::init_from_list(base, file.as_deref(), &list) {
        crate::vicehook::warn_if_loaded();
        stay_off(texts::NO_FIT, &e);
        return;
    }
    // From here on every detour of the mod is placed by VISE, or not at all.
    if !larp_loader::set_hook_host(crate::viseplugin::hook) {
        stay_off(texts::NO_FIT, "the mod's hooks could not be handed to VISE");
        return;
    }
    name_other_copies(RUNS);
    match larp_hle::input::install(base) {
        Ok(()) => {
            if crate::shopphonepage::enable_test_dnd() {
                larp_hle::input::set_test_call_clock(crate::shopphonepage::test_call_age);
            }
        }
        Err(e) => tracing::warn!("phonemod: input: {e}; the shop page cannot be opened from the pad"),
    }
    if let Ok(d) = std::env::var("PHONEMOD_PANEL_DUMP") {
        larp_hle::overlay::dump_to(home(dir).join(d));
    }
    crate::shopmoney::buckme::compat::detect(dir, &home(dir));
    match larp_hle::modules::xgamesave::install(base, home(dir).join("phonemod-saves")) {
        Ok(()) => {}
        Err(e) => tracing::warn!("phonemod: saves: {e}; businesses and the empire are not kept per save"),
    }
    if !crate::vicehook::install(base) {
        // All or nothing: the hooks placed before the failure are taken
        // back, and what cannot be taken back passes through from now on
        // (modsave's save callback, the gym's three natives).
        crate::modaddr::refuse_all();
        let (back, stay) = crate::viseplugin::unhook_all();
        let why = format!("the shop did not start; {back} hooks taken back, {stay} stay and pass through");
        // A hook VISE would not place: the player learns whose hook is in
        // the way. Any other failure stays in the log, as before.
        // (With another mod's hook found first, VISE is not even asked.)
        match (crate::viseplugin::hooks_refused(), crate::shop::holder()) {
            (0, None) => tracing::warn!("phonemod: off: {why}"),
            (refused, _) => tell_player(&refused_text(crate::shop::holder()), &format!("VISE refused {refused} of the mod's hooks, and {why}")),
        }
        return;
    }
    tracing::info!(
        "phonemod: on after {} ms; {} hooks placed through VISE; {}",
        started.elapsed().as_millis(),
        crate::viseplugin::hooks_placed(),
        crate::modaddr::summary()
    );
    // The page on the phone's own screen (PHONEMOD_PHONE_SCREEN=1), once the
    // loader's device exists: after the world began.
    #[cfg(windows)]
    larp_gpu::phonescreen::set_on_phone(std::env::var("PHONEMOD_PHONE_SCREEN").as_deref() == Ok("1"));
    if std::env::var("PHONEMOD_PHONE_SCREEN").as_deref() == Ok("1") {
        while larp_gpu::frametimes::world_began_at().is_none() {
            std::thread::sleep(Duration::from_secs(1));
        }
        if let Err(e) = larp_hle::phonescreen::install() {
            tracing::warn!("phonemod: phone screen: {e}; the page stays in its window");
            #[cfg(windows)]
            larp_gpu::phonescreen::set_on_phone(false);
        }
    }
    // The input counts now and then, for the log.
    for minute in 0u32.. {
        // In the first minute look every second for another copy.
        for _ in 0..60 {
            std::thread::sleep(Duration::from_secs(1));
            if minute == 0 {
                name_other_copies(RUNS);
            }
        }
        if crate::viseplugin::shut_down() {
            tracing::warn!("phonemod: VISE shut the plugin down; the log ends here");
            return;
        }
        let (reads, changed) = larp_hle::input::counts();
        tracing::info!("phonemod: {reads} pad reads seen, {changed} changed for the shop; {} pages copied to the phone; {}", larp_hle::phonescreen::copies(), crate::modaddr::summary());
        if std::env::var("PHONEMOD_PHONE_SCREEN").as_deref() == Ok("1") {
            tracing::info!("phone screen: {}", larp_hle::phonescreen::seen());
        }
    }
}

/// The mod started for the title mapped at `base`, before any of its code
/// runs. `dir` is the mod's folder, `data` the one the host keeps its files
/// in. False: it stays off, and the log says why.
#[cfg(target_os = "linux")]
pub fn start(dir: &Path, data: &Path, base: usize) -> bool {
    let started = Instant::now();
    apply_settings(dir);
    init_language(dir);
    tracing::info!("phonemod {}: loaded from {}; the title is at {base:#x}", env!("CARGO_PKG_VERSION"), dir.display());
    if larp_core::given::var("LARP_SHOP").as_deref() != Some("1") {
        tracing::info!("phonemod: off (LARP_SHOP is not 1)");
        return true;
    }
    crate::modaddr::set_in_dll(crate::world::tick);
    if let Err(e) = crate::modaddr::init(base, larp_hle::runtime::image_path(base).as_deref(), true) {
        tracing::error!("phonemod: off: {e}");
        return false;
    }
    if !larp_gpu::phonescreen::text::available() {
        tracing::warn!("phonemod: no font found: the shop's pages have no text");
    }
    if let Ok(d) = std::env::var("PHONEMOD_PANEL_DUMP") {
        larp_hle::overlay::dump_to(home(data).join(d));
    }
    crate::shopmoney::buckme::compat::detect(dir, &home(data));
    if let Err(e) = larp_hle::modules::xgamesave::install(base, home(data).join("phonemod-saves")) {
        tracing::warn!("phonemod: saves: {e}; businesses and the empire are not kept per save");
    }
    if !crate::shop::install(base, None) {
        tracing::error!("phonemod: off: the shop did not start");
        return false;
    }
    tracing::info!("phonemod: on after {} ms; {}", started.elapsed().as_millis(), crate::modaddr::summary());
    true
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// A refused hook is no version that does not fit, and the text must not
    /// send the player to update (issues #36 to #48).
    #[test]
    fn a_refused_hook_names_its_cause_and_not_a_version() {
        use crate::shop::entry_hook::Holder;
        let named = refused_text(Some(&Holder { module: Some("trainer.dll".into()) }));
        assert!(named.contains("trainer.dll already hooks") && named.contains("Turn trainer.dll off"), "{named}");
        let unnamed = refused_text(Some(&Holder { module: None }));
        assert!(unnamed.contains("Another mod already hooks"), "{unnamed}");
        let other = refused_text(None);
        assert!(other.contains("vise.log"), "{other}");
        for text in [named, unnamed, other] {
            assert!(!text.contains("Update") && !text.contains("does not fit"), "{text}");
        }
    }

    /// A copy that VISE has not called: without VISE the player is told to
    /// install it, with the file outside VISE's plugins folder where it
    /// belongs, and with the file already there that VISE does not fit.
    #[test]
    fn an_uncalled_copy_gets_the_text_for_where_its_file_lies() {
        let core = Path::new(r"D:\game\vise");
        let mods = Path::new(r"D:\game\mods");
        let (text, why) = uncalled(None, Some(mods), r"D:\game\mods\phonemod.dll", 180);
        assert_eq!(text, texts::NO_VISE);
        assert!(why.contains("no vise_core.dll is loaded 180 s") && why.contains(r"D:\game\mods\phonemod.dll"), "{why}");

        let (text, why) = uncalled(Some(core), Some(mods), r"D:\game\mods\phonemod.dll", 180);
        assert_eq!(text, texts::WRONG_FOLDER);
        assert!(why.contains(r"Move D:\game\mods\phonemod.dll to the plugins folder D:\game\vise\plugins"), "{why}");

        // In the plugins folder, whatever the case of the letters or a
        // backslash at the end: the folder is not wrong.
        for own in [r"D:\game\vise\plugins", r"d:\GAME\Vise\Plugins\"] {
            let (text, why) = uncalled(Some(core), Some(Path::new(own)), r"D:\game\vise\plugins\phonemod.asi", 180);
            assert_eq!(text, texts::NO_FIT, "{own}");
            assert!(why.contains(r"though the file is in its plugins folder D:\game\vise\plugins") && why.contains("vise.log"), "{why}");
        }
        // A folder below plugins is not the plugins folder, and a copy that
        // does not know its own folder is told where the file belongs.
        assert_eq!(uncalled(Some(core), Some(Path::new(r"D:\game\vise\plugins\sub")), "x", 180).0, texts::WRONG_FOLDER);
        assert_eq!(uncalled(Some(core), None, "this DLL", 180).0, texts::WRONG_FOLDER);
    }
}
