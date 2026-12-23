//! What happens after the title crashed on a model of ours. A bought house is
//! made again at every start near it, so the game would crash each time.
//!
//! A small file says that the floors of a house are on their way. It is on the
//! disk before the title gets their models, for every house anew, and it goes
//! when the floors have stood for `RESTS`. If a start finds it, the session
//! before did not come that far. After `STRIKES` such sessions in a row no house
//! is made by itself any more. The player holds the button for one more try, and
//! that counts for the rest of the session. Another version of PandaMart or
//! another build of the game begins anew.
//!
//! Single parts are no way out after a crash. A house may be too large for them.
//!
//! When the player loads a save, the title makes its world anew and knows our
//! models from before. Nobody has tried that. So the file comes back then too.
//!
//! A game that is closed in the middle of it has not crashed. The window hears
//! of it before the game ends, and then the file goes. The window hears nothing
//! if something ends the process from outside, if the power fails, or if the
//! title starts itself anew. That looks like a crash.

use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::super::mansiontrial::models::{Fail, Passes};
use super::{Host, Memory};

/// Beside the mod's own saves.
const NAME: &str = "house-loading.txt";
const HEAD: &str = "PandaMart 1, the floors of a home";
/// So long nothing may happen until the file goes (ms of passes). A crash can
/// come with the first frames which show a floor.
const RESTS: u64 = 30_000;
/// One crash can have any reason, and the next start tries again. A bought house
/// begins at every start near it, so with more of them the mod would keep the
/// player out of the game.
const STRIKES: u32 = 2;
/// The game ends within a second or two after its window was closed. If it is
/// still there after this time, it goes on.
const ENDS: u64 = 10_000;
/// Without a frame for so long the title hangs, and its player closes it.
const HANGS: u64 = 5_000;

/// What the file says.
struct Note {
    build: String,
    /// So many sessions in a row ended before their floors stood.
    failed: u32,
    /// Floors are on their way.
    open: bool,
}

impl Note {
    fn text(&self) -> String {
        let state = if self.open { "loading" } else { "stopped" };
        let (build, failed) = (&self.build, self.failed);
        format!("{HEAD}\nbuild {build}\nfailed {failed}\n{state}\n")
    }

    /// None if it is not to the letter what `text` writes.
    fn of(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines().skip(1);
        let note = Self {
            build: lines.next()?.strip_prefix("build ")?.into(),
            failed: lines.next()?.strip_prefix("failed ")?.parse().ok()?,
            open: lines.next()? == "loading",
        };
        (note.text() == text).then_some(note)
    }
}

pub(super) struct Guard {
    file: PathBuf,
    /// The version of PandaMart and the build of the game.
    build: String,
    failed: u32,
    /// The player wants a house whatever happened before.
    dared: bool,
    /// The file is there and says that floors are on their way.
    set: bool,
    /// This session has made models.
    used: bool,
    passes: Passes,
    time: u64,
    /// When something happened last that a crash can come from.
    last: u64,
    /// When the window was closed.
    closed: Option<u64>,
}

impl Guard {
    /// At the start of the game, with a line for the log if there was a crash.
    pub fn open(dir: &Path, build: String) -> (Self, Option<String>) {
        let mut guard = Self {
            file: dir.join(NAME),
            build,
            failed: 0,
            dared: false,
            set: false,
            used: false,
            passes: Passes::default(),
            time: 0,
            last: 0,
            closed: None,
        };
        let note = match std::fs::read(&guard.file) {
            Ok(bytes) => Note::of(&bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => return (guard, None),
            Err(e) => {
                tracing::warn!("house: {NAME} cannot be read: {e}");
                None
            }
        };
        let open = match note {
            // It says nothing about this one.
            Some(note) if note.build != guard.build => false,
            Some(note) => {
                guard.failed = note.failed;
                note.open
            }
            // One that is empty or damaged was being written when the session
            // ended.
            None => true,
        };
        if open {
            guard.failed = guard.failed.saturating_add(1);
            // Without it the next start finds what this one has found.
            if let Err(e) = guard.write(false) {
                tracing::warn!("house: {NAME} cannot be written: {e}");
            }
        }
        let line = match guard.failed {
            0 => None,
            1 => Some(
                "the game ended once while the floors of a home loaded, and gets them again".into(),
            ),
            n => Some(format!(
                "the game ended {n} times in a row while the floors of a home loaded, so it gets none before the player asks for a home"
            )),
        };
        (guard, line)
    }

    /// It is on the disk when this comes back.
    fn write(&self, open: bool) -> io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let note = Note {
            build: self.build.clone(),
            failed: self.failed,
            open,
        };
        let mut file = std::fs::File::create(&self.file)?;
        file.write_all(note.text().as_bytes())?;
        file.sync_all()
    }

    /// As it was before the floors.
    fn rest(&mut self) -> io::Result<()> {
        if self.failed > 0 {
            self.write(false)?;
        } else if let Err(e) = std::fs::remove_file(&self.file)
            && e.kind() != ErrorKind::NotFound
        {
            self.write(false)?;
        }
        self.set = false;
        Ok(())
    }

    /// The player holds the button for a house.
    pub fn dare(&mut self) {
        if self.failed >= STRIKES && !self.dared {
            tracing::info!(
                "house: the player asks for a home after {} crashes",
                self.failed
            );
        }
        self.dared = true;
    }

    /// Before the title gets a model of ours, and before an object of one is
    /// made. Without the file there must be no models.
    pub fn begin(&mut self) -> Result<(), Fail> {
        if self.failed >= STRIKES && !self.dared {
            return Err(Fail::Crashed);
        }
        (self.used, self.last) = (true, self.time);
        if self.set || self.closed.is_some() {
            return Ok(());
        }
        if let Err(e) = self.write(true) {
            // Half of it would count at the next start.
            let _ = self.rest();
            return Err(format!("{NAME} cannot be written: {e}").into());
        }
        self.set = true;
        tracing::info!("house: the guard is set, {NAME} is on the disk");
        Ok(())
    }

    /// Once a pass. `floors` says whether all floors of the house stand, None
    /// without a house of models. `loaded` is false while a save loads.
    pub fn pass(&mut self, floors: Option<bool>, loaded: bool, now: u64) -> Result<(), Fail> {
        self.time = self.passes.on(now);
        self.closed = self.closed.filter(|t| self.time < t + ENDS);
        if floors == Some(false) {
            self.begin()?;
        }
        if !loaded {
            self.last = self.time;
        }
        if self.set && self.time >= self.last + RESTS {
            // The player may have left before the floors stood. That proves
            // nothing.
            if floors == Some(true) {
                self.failed = 0;
            }
            let why = match floors {
                Some(true) => "the floors have stood for 30 s",
                _ => "no floors are on their way any more",
            };
            match self.rest() {
                Ok(()) => tracing::info!("house: the guard is off, {why}"),
                Err(e) => {
                    tracing::warn!("house: {NAME} stays: {e}");
                    self.last = self.time;
                }
            }
        }
        Ok(())
    }

    /// A save loads, and the title has not got its data yet.
    pub fn load(&mut self) {
        if self.used
            && let Err(why) = self.begin()
        {
            tracing::warn!("house: a save loads without the guard: {why}");
        }
    }

    /// The player closes the game.
    pub fn close(&mut self) {
        self.closed = Some(self.time);
        if !self.set {
            return;
        }
        match self.rest() {
            Ok(()) => tracing::info!("house: the guard is off, the game is closed"),
            Err(e) => tracing::warn!("house: {NAME} stays: {e}"),
        }
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleExW(flags: u32, of: usize, module: *mut usize) -> i32;
    fn GetCurrentProcessId() -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(each: unsafe extern "system" fn(usize, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(window: usize, process: *mut u32) -> u32;
    fn GetWindow(window: usize, which: u32) -> usize;
    fn GetClientRect(window: usize, rect: *mut [i32; 4]) -> i32;
    fn IsWindow(window: usize) -> i32;
    fn IsWindowVisible(window: usize) -> i32;
    fn GetWindowLongPtrW(window: usize, index: i32) -> isize;
    fn SetWindowLongPtrW(window: usize, index: i32, to: isize) -> isize;
    fn CallWindowProcW(of: isize, window: usize, message: u32, w: usize, l: isize) -> isize;
}

/// The stamps and sizes in the heads of our own module and of the title. Every
/// build of PandaMart has another one. Its version number does not change.
pub(super) fn build(host: &impl Host, image: usize) -> String {
    /// `GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS`, and the count stays.
    const OF_ADDRESS: u32 = 4 | 2;
    let mut own = 0;
    // SAFETY: an address in our own code, and room for the answer.
    unsafe { GetModuleHandleExW(OF_ADDRESS, on_frame as *const () as usize, &mut own) };
    [own, image]
        .map(|image| match (Memory { host, image }).build() {
            Some((stamp, size)) => format!("{stamp:08X}{size:08X}"),
            None => "unknown".into(),
        })
        .join(" ")
}

static GUARD: Mutex<Option<Guard>> = Mutex::new(None);
/// When the title came to its last frame.
static FRAME: AtomicU64 = AtomicU64::new(0);
/// The game's window with our procedure in front, and its own procedure.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static BEFORE: AtomicIsize = AtomicIsize::new(0);

fn held() -> MutexGuard<'static, Option<Guard>> {
    GUARD.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn install(guard: Guard) {
    *held() = Some(guard);
    larp_hle::modules::xgamesave::on_load(|| {
        held().as_mut().into_iter().for_each(Guard::load);
    });
}

/// See `Guard::begin`. On any thread. It can take some milliseconds.
pub(super) fn begin() -> Result<(), Fail> {
    held().as_mut().ok_or("there is no guard")?.begin()
}

/// See `Guard::dare`. On the script thread.
pub(super) fn dare() {
    held().as_mut().into_iter().for_each(Guard::dare);
}

/// See `Guard::pass`. On the script thread.
pub(super) fn pass(floors: Option<bool>, loaded: bool, now: u64) -> Result<(), Fail> {
    let (done, set) = match held().as_mut() {
        None => return Ok(()),
        Some(guard) => (guard.pass(floors, loaded, now), guard.set),
    };
    if set {
        // SAFETY: only asks for windows of this process.
        let known = unsafe { IsWindow(WINDOW.load(Ordering::Relaxed)) != 0 };
        if !known && let Some(window) = game_window() {
            listen(window);
        }
    }
    done
}

/// In every frame of the title.
pub(super) fn on_frame() {
    FRAME.store(crate::shop::now_ms(), Ordering::Relaxed);
}

/// The largest window of this process that belongs to no other one.
fn game_window() -> Option<usize> {
    const OWNER: u32 = 4;
    unsafe extern "system" fn each(window: usize, data: isize) -> i32 {
        let (mut process, mut rect) = (0, [0; 4]);
        // SAFETY: questions about a window which Windows has just named. `data`
        // is the pair below.
        unsafe {
            let best = &mut *(data as *mut (i64, usize));
            GetWindowThreadProcessId(window, &mut process);
            let ours = process == GetCurrentProcessId() && GetWindow(window, OWNER) == 0;
            if ours && IsWindowVisible(window) != 0 && GetClientRect(window, &mut rect) != 0 {
                let area = i64::from(rect[2]) * i64::from(rect[3]);
                *best = (*best).max((area, window));
            }
        }
        1
    }
    let mut best = (0, 0);
    // SAFETY: `each` has the right shape, and `best` outlives the call.
    unsafe { EnumWindows(each, &raw mut best as isize) };
    (best.0 > 0).then_some(best.1)
}

/// Puts `heard` in front of the procedure of a window, once.
fn listen(window: usize) {
    const PROCEDURE: i32 = -4;
    // SAFETY: a window of this process. Its own procedure is stored before ours
    // can run, and ours gives every message on to it.
    unsafe {
        BEFORE.store(GetWindowLongPtrW(window, PROCEDURE), Ordering::Release);
        if SetWindowLongPtrW(window, PROCEDURE, heard as *const () as isize) != 0 {
            WINDOW.store(window, Ordering::Release);
        }
    }
}

/// Whether the window hears that the game ends: closed by the player, by the
/// task manager or another program, or with the end of the Windows session.
fn ends(message: u32, w: usize) -> bool {
    const CLOSE: u32 = 0x0010;
    const END_SESSION: u32 = 0x0016;
    const SYSTEM: u32 = 0x0112;
    const SYSTEM_CLOSE: usize = 0xF060;
    match message {
        CLOSE => true,
        END_SESSION => w != 0,
        SYSTEM => w & 0xFFF0 == SYSTEM_CLOSE,
        _ => false,
    }
}

unsafe extern "system" fn heard(window: usize, message: u32, w: usize, l: isize) -> isize {
    if ends(message, w) {
        close(crate::shop::now_ms());
    }
    // SAFETY: the window's own procedure, with what came in.
    unsafe { CallWindowProcW(BEFORE.load(Ordering::Acquire), window, message, w, l) }
}

/// The window was closed. The file stays if the title hangs, since a model of
/// ours may be the reason.
fn close(now: u64) {
    if now > FRAME.load(Ordering::Relaxed) + HANGS {
        return;
    }
    held().as_mut().into_iter().for_each(Guard::close);
}

#[cfg(test)]
mod tests {
    use super::super::trial::tests::Folder;
    use super::*;

    const BUILD: &str = "6B2B519C09A1B000 6AF783D40B06D000";
    const LATER: &str = "6B2C000009A1B000 6AF783D40B06D000";

    fn open(dir: &Folder, build: &str) -> Guard {
        Guard::open(&dir.0, build.into()).0
    }

    /// What a start says about the ones before.
    fn said(dir: &Folder, build: &str) -> String {
        Guard::open(&dir.0, build.into()).1.unwrap_or_default()
    }

    const ONCE: &str = "the game ended once while";

    /// What the file says, without its head.
    fn file(dir: &Folder) -> Option<String> {
        let text = std::fs::read_to_string(dir.0.join(NAME)).ok()?;
        let text = text.strip_prefix(&format!("{HEAD}\nbuild ")).unwrap();
        Some(text.split_once('\n').unwrap().1.replace('\n', " "))
    }

    /// Passes for so many seconds.
    fn wait(g: &mut Guard, now: &mut u64, floors: Option<bool>, loaded: bool, seconds: u64) {
        for _ in 0..seconds * 10 {
            *now += 100;
            g.pass(floors, loaded, *now).unwrap();
        }
    }

    /// A session in which floors stand for long enough.
    fn stand(mut g: Guard) {
        let mut now = 0;
        g.begin().unwrap();
        wait(&mut g, &mut now, Some(false), true, 1);
        wait(&mut g, &mut now, Some(true), true, 31);
    }

    /// Starts one session. It ends in the middle of a house if it may make one.
    fn crash(dir: &Folder, build: &str) -> Result<(), Fail> {
        open(dir, build).begin()
    }

    #[test]
    fn after_two_crashes_in_a_row_only_the_player_begins() {
        let dir = Folder::new("guard-row");
        assert_eq!(crash(&dir, BUILD), Ok(()));
        assert_eq!(file(&dir).unwrap(), "failed 0 loading ");
        assert!(said(&dir, BUILD).starts_with(ONCE));
        assert_eq!(file(&dir).unwrap(), "failed 1 stopped ");
        // The next start tries again. This time the floors stand, so the row is
        // over.
        stand(open(&dir, BUILD));
        assert_eq!(file(&dir), None);
        assert_eq!(crash(&dir, BUILD), Ok(()));
        // The player leaves before the floors stand. That proves nothing.
        let mut g = open(&dir, BUILD);
        g.begin().unwrap();
        wait(&mut g, &mut 0, None, true, 31);
        assert_eq!(file(&dir).unwrap(), "failed 1 stopped ");
        assert_eq!(crash(&dir, BUILD), Ok(()));
        assert_eq!(file(&dir).unwrap(), "failed 1 loading ");
        // The third start gets no model, and neither do all others.
        for _ in 0..3 {
            assert!(said(&dir, BUILD).starts_with("the game ended 2 times in a row while"));
            let mut g = open(&dir, BUILD);
            for no in [g.begin(), g.pass(Some(false), true, 100)] {
                assert_eq!(no, Err(Fail::Crashed));
            }
            g.load();
            wait(&mut g, &mut 100, None, true, 31);
            assert_eq!(file(&dir).unwrap(), "failed 2 stopped ");
        }
        // The player asks for a home, and the game crashes once more.
        let mut g = open(&dir, BUILD);
        g.dare();
        assert_eq!(g.begin(), Ok(()));
        assert_eq!(file(&dir).unwrap(), "failed 2 loading ");
        assert!(said(&dir, BUILD).starts_with("the game ended 3 times in a row while"));
        assert_eq!(crash(&dir, BUILD), Err(Fail::Crashed));
        // They ask again, and this time the floors stand.
        let mut g = open(&dir, BUILD);
        g.dare();
        stand(g);
        assert_eq!((file(&dir), said(&dir, BUILD)), (None, String::new()));
        assert_eq!(crash(&dir, BUILD), Ok(()));
    }

    #[test]
    fn another_build_begins_anew() {
        let dir = Folder::new("guard-build");
        assert_eq!(crash(&dir, BUILD), Ok(()));
        assert_eq!(crash(&dir, BUILD), Ok(()));
        // As long as the new one has made no house, the old one knows its row.
        assert_eq!(said(&dir, LATER), "");
        assert_eq!(crash(&dir, BUILD), Err(Fail::Crashed));
        assert_eq!(crash(&dir, LATER), Ok(()));
        assert_eq!(file(&dir).unwrap(), "failed 0 loading ");
        assert_eq!(said(&dir, BUILD), "");
        assert!(said(&dir, LATER).starts_with(ONCE));
    }

    #[test]
    fn the_file_goes_when_the_floors_have_stood_for_half_a_minute() {
        let dir = Folder::new("guard-stand");
        let mut g = open(&dir, BUILD);
        let mut now = 0;
        wait(&mut g, &mut now, None, true, 100);
        assert_eq!(file(&dir), None, "nobody has a house");
        // The first one, and the same house at another visit.
        for _ in 0..2 {
            g.begin().unwrap();
            assert!(file(&dir).is_some());
            // The title loads the models. It is asked in each pass.
            for _ in 0..400 {
                g.begin().unwrap();
                wait(&mut g, &mut now, None, true, 1);
            }
            wait(&mut g, &mut now, Some(false), true, 100);
            wait(&mut g, &mut now, Some(true), true, 28);
            // Without a pass for an hour nothing was seen.
            now += 3_600_000;
            g.pass(Some(true), true, now).unwrap();
            // That was one second, so the next one is the thirtieth.
            assert!(file(&dir).is_some());
            wait(&mut g, &mut now, Some(true), true, 1);
            assert_eq!(file(&dir), None);
            wait(&mut g, &mut now, Some(true), true, 100);
            assert_eq!(file(&dir), None);
        }
        // A floor gets lost and is made again.
        g.pass(Some(false), true, now + 100).unwrap();
        assert!(file(&dir).is_some());
    }

    #[test]
    fn what_is_left_of_a_file_counts_as_a_crash() {
        let dir = Folder::new("guard-damaged");
        let whole = |failed, open| {
            let build = BUILD.into();
            let note = Note {
                build,
                failed,
                open,
            };
            note.text()
        };
        let good = whole(0, true);
        let damaged = [
            Vec::new(),
            b"\n".to_vec(),
            good.as_bytes()[..good.len() - 1].to_vec(),
            good.as_bytes()[..20].to_vec(),
            good.replace("loading", "loadin").into_bytes(),
            good.replace("failed 0", "failed -1").into_bytes(),
            good.replace("failed 0", "failed 99999999999").into_bytes(),
            good.replace('\n', "\r\n").into_bytes(),
            good.replace("PandaMart 1", "PandaMart 2").into_bytes(),
            vec![0; good.len()],
            vec![0xFF; 3_000],
        ];
        for bytes in damaged {
            std::fs::write(dir.0.join(NAME), &bytes).unwrap();
            assert!(said(&dir, BUILD).starts_with(ONCE), "{bytes:?}");
            assert_eq!(file(&dir).unwrap(), "failed 1 stopped ");
            assert_eq!(crash(&dir, BUILD), Ok(()), "{bytes:?}");
        }
        // These are whole.
        for (failed, loading, fine) in [
            (0, false, true),
            (0, true, true),
            (1, false, true),
            (2, false, false),
            (1, true, false),
            (u32::MAX, true, false),
        ] {
            std::fs::write(dir.0.join(NAME), whole(failed, loading)).unwrap();
            assert_eq!(crash(&dir, BUILD).is_ok(), fine, "{failed} {loading}");
        }
    }

    #[test]
    fn without_the_file_there_are_no_models() {
        let dir = Folder::new("guard-write");
        let refused = |mut g: Guard| {
            for why in [g.begin(), g.pass(Some(false), true, 100)] {
                assert!(matches!(why, Err(Fail::Once(w)) if w.contains("cannot be written")));
            }
            // Without floors there is nothing to complain about.
            g.pass(None, true, 200).unwrap();
            g
        };
        // The folder is not there yet. It is made.
        let new = dir.0.join("saves");
        let mut g = Guard::open(&new, BUILD.into()).0;
        g.begin().unwrap();
        assert!(new.join(NAME).exists());
        // Its name belongs to a file.
        refused(Guard::open(&new.join(NAME), BUILD.into()).0);
        // The file is there, and nobody may write it.
        let path = dir.0.join(NAME);
        std::fs::write(&path, "").unwrap();
        assert_eq!(open(&dir, BUILD).failed, 1);
        let only_read = |on| {
            let mut may = std::fs::metadata(&path).unwrap().permissions();
            may.set_readonly(on);
            std::fs::set_permissions(&path, may).unwrap();
        };
        only_read(true);
        let mut g = refused(open(&dir, BUILD));
        only_read(false);
        assert_eq!(file(&dir).unwrap(), "failed 1 stopped ");
        // The next try of the same session can write it.
        assert_eq!(g.begin(), Ok(()));
        assert_eq!(file(&dir).unwrap(), "failed 1 loading ");
        // It cannot even be read.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert_eq!(refused(open(&dir, BUILD)).failed, 1);
    }

    #[test]
    fn another_load_brings_the_file_back() {
        let dir = Folder::new("guard-load");
        let mut g = open(&dir, BUILD);
        let mut now = 0;
        // The first load of a session. The title knows nothing of ours.
        g.load();
        wait(&mut g, &mut now, None, false, 20);
        assert_eq!(file(&dir), None);
        g.begin().unwrap();
        wait(&mut g, &mut now, Some(true), true, 31);
        assert_eq!(file(&dir), None);
        // Another one. No house of ours is near where it leads to.
        g.load();
        assert_eq!(file(&dir).unwrap(), "failed 0 loading ");
        wait(&mut g, &mut now, None, false, 40);
        wait(&mut g, &mut now, None, true, 29);
        assert!(file(&dir).is_some());
        wait(&mut g, &mut now, None, true, 1);
        assert_eq!(file(&dir), None);
        // And one that ends beside the house.
        g.load();
        wait(&mut g, &mut now, None, false, 5);
        wait(&mut g, &mut now, None, true, 20);
        g.begin().unwrap();
        wait(&mut g, &mut now, Some(false), true, 20);
        wait(&mut g, &mut now, Some(true), true, 29);
        assert!(file(&dir).is_some());
        wait(&mut g, &mut now, Some(true), true, 1);
        assert_eq!(file(&dir), None);
        // The title crashes in the middle of the next one.
        g.load();
        drop(g);
        assert_eq!(open(&dir, BUILD).failed, 1);
    }

    #[test]
    fn a_game_that_is_closed_has_not_crashed() {
        let dir = Folder::new("guard-closed");
        let mut g = open(&dir, BUILD);
        g.begin().unwrap();
        g.close();
        assert_eq!(file(&dir), None);
        // The last passes before its end do not bring the file back.
        let mut now = 0;
        wait(&mut g, &mut now, Some(false), true, 2);
        g.begin().unwrap();
        g.load();
        assert_eq!(file(&dir), None);
        // The game did not end after all.
        wait(&mut g, &mut now, Some(false), true, 9);
        assert!(file(&dir).is_some());
        drop(g);
        assert_eq!(open(&dir, BUILD).failed, 1);
        // It takes nothing back either.
        let mut g = open(&dir, BUILD);
        g.begin().unwrap();
        g.close();
        assert_eq!(file(&dir).unwrap(), "failed 1 stopped ");
        assert_eq!(open(&dir, BUILD).failed, 1);
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        #[allow(clippy::too_many_arguments)]
        fn CreateWindowExW(
            more: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            place: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: usize,
            menu: usize,
            instance: usize,
            data: usize,
        ) -> usize;
        fn SendMessageW(window: usize, message: u32, w: usize, l: isize) -> isize;
    }

    /// The only test with the guard and the window of the session.
    #[test]
    fn the_window_tells_the_guard_of_the_session() {
        const CLOSE: u32 = 0x10;
        for (message, w, end) in [
            (CLOSE, 0, true),
            (0x112, 0xF060, true),
            (0x112, 0xF063, true),
            (0x112, 0xF020, false),
            (0x16, 1, true),
            (0x16, 0, false),
            (0x11, 1, false),
            (0x100, 0xF060, false),
        ] {
            assert_eq!(ends(message, w), end, "{message:x} {w:x}");
        }
        assert_eq!(begin(), Err("there is no guard".into()));
        assert_eq!(pass(Some(false), true, 100), Ok(()));
        let dir = Folder::new("guard-window");
        install(open(&dir, BUILD));
        // Hidden, so `pass` does not find it by itself.
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a plain window of a class that Windows has, of this thread.
        let window = unsafe {
            let (name, own) = (class.as_ptr(), 0);
            CreateWindowExW(0, name, name, 0, 0, 0, 90, 90, own, 0, 0, 0)
        };
        assert_ne!(window, 0);
        listen(window);
        assert_eq!(WINDOW.load(Ordering::Relaxed), window);
        begin().unwrap();
        pass(Some(false), true, 100).unwrap();
        assert_eq!(file(&dir).unwrap(), "failed 0 loading ");
        // The title has not come to a frame for a while.
        on_frame();
        close(FRAME.load(Ordering::Relaxed) + HANGS + 1);
        assert!(file(&dir).is_some());
        // SAFETY: the window from above.
        unsafe { SendMessageW(window, 0x16, 0, 0) };
        assert!(file(&dir).is_some());
        on_frame();
        // SAFETY: as before. Its own procedure destroys it.
        let left = unsafe {
            SendMessageW(window, CLOSE, 0, 0);
            IsWindow(window)
        };
        assert_eq!((file(&dir), left), (None, 0));
        *held() = None;
    }

    #[test]
    fn every_build_has_a_name_of_its_own() {
        let mut own = 0;
        // SAFETY: as in `build`.
        unsafe { GetModuleHandleExW(6, on_frame as *const () as usize, &mut own) };
        let name = build(&super::super::Title, own);
        let (a, b) = name.split_once(' ').unwrap();
        assert!(a == b && a.len() == 16, "{name}");
        assert!(build(&super::super::Title, 0x1_0000).ends_with(" unknown"));
    }
}
