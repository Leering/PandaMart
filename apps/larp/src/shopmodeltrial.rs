//! Loading test (a) of the study in shoponemodel.rs: does the title take a
//! type file of ours? The file says that `pm_test_a` is a model which looks
//! like a stock sheet. So it needs no mesh of ours. Steps A0 to A9, one line
//! each in the log. The first step that fails ends the test.
//!
//! Off unless `PANDAMART_ONE_MODEL=load` and `LARP_TEST_DND=1` are both set.
//! Also refused as long as a value is missing which only a measuring run can
//! give.
//!
//! Both sheets float over the hall floor of the test house, in the picture
//! that the survey takes of the hall. They come after the survey's own checks
//! and are gone again before it takes the next pictures of that floor.
//!
//! The title's two calls are made on its main thread, in front of the start of
//! its streaming tasks (`FRAME`). The second measuring run counted that step on
//! one thread only and without running tasks. Scripts run in a step of their
//! own behind it (0xB1AE00), so none runs either. Registering writes the table
//! of the type files' names. Another thread may read it meanwhile: the entry
//! is filled in first and joined to its list last (0x55AA720). Only a second
//! writer would do harm, because the list of free entries has no lock. New
//! names come when the title mounts archives. So the test waits until the
//! table has not changed for a while, and looks at it before and after.
//!
//! The title stops the game over a file that it cannot read. So its two calls
//! only take a `Checked` file, which shopmodelcheck.rs has let through just
//! before. And between the two calls the test asks the title itself whether it
//! took the file for a resource.
//!
//! The one file goes into a folder of its own in the test copy's data folder.
//! It stays there, because the title may read it again; the next start of the
//! test replaces it.

use std::ffi::{CStr, CString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::check::{self, Passed};
use super::checkdraw;
use super::types::{self, Definition, PLASTER, PLASTER_NAME, Stock, TypeFile, Values};
use super::{
    ARCHETYPES, Block, CLASSES, DRAWABLE, DRAWABLES, FRAME, FRAME_END, Host, IMAGE_SIZE, Memory,
    NO_SLOT, PHYSICS, STAMP, Title, asked, mm3,
};
use crate::modaddr::internal;
use crate::shop::joaat;

const NAME: &str = "pm_test_a";
pub(super) const FOLDER: &str = "onemodel-test";
/// Makes a file known: (where the index goes, path). Read at 0x258E470.
pub(super) const REGISTER: usize = 0x258_E470;
/// Asks for a known type file and keeps it: (path). Read at 0x5807DB0. It
/// looks the file up by its name and does nothing if there is none.
pub(super) const MOUNT: usize = 0x580_7DB0;
/// The store of the type files. +8 its first index, +0x48 how many it has,
/// +0x58 its first free slot, +0x80 its names, +0x9C the first free entry for
/// a name, +0xA0 how many names.
pub(super) const TYPES: usize = internal::TYPE_FILE_STORE.key();
/// Which files are resources: the pointer to one bit for each index
/// (0x4EFC8E0). The title loads any other file as plain bytes.
pub(super) const RESOURCES: usize = 0xABC_C5B0;
/// 1 while the title runs scripts (0x29ED00D).
pub(super) const SCRIPTS: usize = 0x98C_1938;
pub(super) const NO_INDEX: u32 = 0x0FFF_FFFF;
/// The title copies a path into 0x100 bytes (0x13DEF60).
pub(super) const LONGEST: usize = 0xFF;

/// How long the names of the type files must have been the same before steps
/// A0 and A1 (ms).
pub(super) const QUIET: u64 = 10_000;
/// The longest wait for that.
pub(super) const RESTLESS: u64 = 30_000;
/// For the file, and for its model to become known.
pub(super) const LOAD: u64 = 5_000;
/// For an object to stand.
pub(super) const STAND: u64 = 8_000;
/// How long both sheets stand at least, and until when after the checks of the
/// house. These end at about second 23 of a survey. Its picture of the hall
/// comes at 53.8 s, the next ones of that floor from 75.8 s on.
const HOLD: u64 = 10_000;
const UNTIL: u64 = 40_000;
/// The middles of the stock sheet and of ours: right of the entrance, into the
/// house, over the floor (m). Each is 1.22 m wide and 2.44 m deep.
const PLACES: [[f32; 3]; 2] = [[-1.4, 6.9, 0.47], [1.4, 6.9, 0.47]];
/// How far a corner of the box may be off.
pub(super) const CLOSE: f32 = 0.005;

/// The path of a file that the title may have. Only `look` makes one.
pub(super) struct Checked<'a>(&'a CStr);

impl<'a> Checked<'a> {
    /// Reads the file as it is on the disk now, and goes through it as the
    /// title's loader does.
    pub(super) fn look(path: &'a CStr) -> Result<(Self, Passed), String> {
        let name = path.to_str().map_err(|e| e.to_string())?;
        let bytes = std::fs::read(name).map_err(|e| format!("{name}: {e}"))?;
        let passed = if name.ends_with(".zdr") {
            checkdraw::drawable(&bytes).map(|d| d.passed)
        } else {
            check::types(&bytes)
        };
        let passed = passed.map_err(|why| format!("the title does not get the file: {why}"))?;
        Ok((Self(path), passed))
    }

    #[cfg(test)]
    pub(super) fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

/// The title's two functions.
pub(super) trait Loader {
    fn register(&self, image: usize, file: &Checked) -> u32;
    fn mount(&self, image: usize, file: &Checked);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub at: [f32; 3],
    /// Degrees.
    pub heading: f32,
}

/// What a new file changes in its store of the title, and needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Names {
    pub files: u32,
    pub names: u32,
    /// Neither the store nor its names have a free entry left. The title
    /// stops the game then (0x6DA397, 0x55AA769).
    full: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Look {
    Waiting,
    Stands([u64; 2]),
    Gone,
}

/// What needs the natives. Only ever on the mod's script thread.
pub(super) trait Scene {
    /// Where a point of the drawing is; none while there is no house or no
    /// object can be made.
    fn place(&self, drawn: [f32; 3]) -> Option<Spot>;
    fn make(&mut self, model: u64, spot: Spot);
    fn look(&self, model: u64, at: [f32; 3]) -> Look;
    fn remove(&mut self, model: u64, at: [f32; 3]);
    /// Whether the mod has seen that these are deleted. They are no longer
    /// counted then.
    fn settled(&mut self, entities: &[[u64; 2]]) -> bool;
    /// Whether the title knows the model, and knows it as an object.
    fn known(&self, model: u64) -> [bool; 2];
    fn size(&self, model: u64) -> Option<([f32; 3], [f32; 3])>;
    /// The first thing on the way, and where the ray meets it.
    fn hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<([u64; 2], [f32; 3])>;
    /// The height of the ground of the map on the way.
    fn ground(&self, _from: [f32; 3], _to: [f32; 3]) -> Option<f32> {
        None
    }
    /// Where the player is. Their place is about 1 m above what they stand on.
    fn player(&self) -> Option<Spot> {
        None
    }
    /// Puts the player onto the ground at this place.
    fn put(&mut self, _on: Spot) {}
    /// Sends the player straight to a place, on foot.
    fn go(&mut self, _to: [f32; 3]) {}
    /// Whether a lamp of the house shines here now, or with None at its own
    /// place again.
    fn lamp(&mut self, _at: Option<[f32; 3]>) -> bool {
        false
    }
}

/// The number of files in a store as the script thread last saw it, since
/// when, how often it was another, and whether it has stopped changing.
pub(super) struct Watch {
    store: usize,
    pub names: Option<Names>,
    pub same: u64,
    changes: u32,
    pub rested: bool,
}

impl Watch {
    pub(super) fn new(store: usize) -> Self {
        Self {
            store,
            names: None,
            same: 0,
            changes: 0,
            rested: false,
        }
    }

    pub(super) fn look(&mut self, memory: &Memory<impl Host>, now: u64) {
        let names = count(memory, self.store);
        if names != self.names {
            self.names = names;
            self.same = now;
            self.changes += 1;
        }
        self.rested = names.is_some() && now >= self.same + QUIET;
    }

    /// Whether nothing has come for a while, up to now.
    pub(super) fn still(&self, memory: &Memory<impl Host>) -> bool {
        self.rested && count(memory, self.store) == self.names
    }

    pub(super) fn restless(&self) -> String {
        format!(
            "no {} s without a new file, {} changes, now {:?}",
            QUIET / 1000,
            self.changes,
            self.names
        )
    }
}

/// The type files' and the drawables' stores both have these.
fn count(memory: &Memory<impl Host>, store: usize) -> Option<Names> {
    let s = memory.block(memory.image, store, 0xA8)?;
    Some(Names {
        files: s.word(0x48),
        names: s.word(0xA0),
        full: s.word(0x58) == u32::MAX - 1 || s.word(0x9C) == u32::MAX,
    })
}

/// What the title does at this moment and may have done by the next frame.
pub(super) fn busy(memory: &Memory<impl Host>) -> Option<String> {
    let tasks = memory.running();
    if tasks != "0 and 0" {
        return Some(format!("tasks run: {tasks}"));
    }
    match memory.block(memory.image, SCRIPTS, 1).map(|b| b.byte(0)) {
        Some(0) => None,
        Some(_) => Some("scripts run".into()),
        None => Some("the title's mark for scripts cannot be read".into()),
    }
}

/// Why nothing may be written into the title's tables at this moment.
fn in_the_way(memory: &Memory<impl Host>, names: Option<Names>) -> Option<String> {
    let other = memory.host.calls().other;
    if other != 0 {
        return Some(format!("{other} frame steps ran on another thread"));
    }
    if let Some(why) = busy(memory) {
        return Some(why);
    }
    let full = names.is_none_or(|n| n.full);
    full.then(|| "the title has no room for another file".into())
}

/// The slot of a type file, by its name, as the title looks it up
/// (0x5807E28). `Err` if the memory cannot be read.
pub(super) fn type_file(
    memory: &Memory<impl Host>,
    name: &str,
) -> Result<Option<u32>, &'static str> {
    let look = || {
        let s = memory.block(memory.image, TYPES, 0x9C)?;
        let name = joaat(name.as_bytes());
        let bucket = name.checked_rem(s.word(0x98))? as usize;
        let mut at = memory.block(s.pointer(0x90), 4 * bucket, 4)?.word(0);
        for _ in 0..0x1_0000 {
            if at == u32::MAX {
                return Some(None);
            }
            let e = memory.block(s.pointer(0x80), 12 * at as usize, 12)?;
            if e.word(0) == name {
                return Some(Some(e.word(4)).filter(|&slot| slot != u32::MAX));
            }
            at = e.word(8);
        }
        None
    };
    look().ok_or("the names of the type store cannot be read")
}

/// The slot of a model file, by the key of its name (0x2226C20). `Err` if the
/// memory cannot be read.
pub(super) fn model_file(
    memory: &Memory<impl Host>,
    key: u64,
) -> Result<Option<u32>, &'static str> {
    let look = || {
        let s = memory.block(memory.image, DRAWABLES, 0x9C)?;
        let bucket = key.checked_rem(s.word(0x98).into())? as usize;
        let mut at = memory.block(s.pointer(0x90), 4 * bucket, 4)?.word(0);
        for _ in 0..0x1_0000 {
            if at == u32::MAX {
                return Some(None);
            }
            let e = memory.block(s.pointer(0x80), 16 * at as usize, 16)?;
            if e.long(0) == key {
                return Some(Some(e.word(8) & NO_SLOT).filter(|&slot| slot != NO_SLOT));
            }
            at = e.word(12);
        }
        None
    };
    look().ok_or("the names of the model store cannot be read")
}

/// Whether the title took the file with this index for a resource.
fn resource(memory: &Memory<impl Host>, index: u32) -> Option<bool> {
    let list = memory.block(memory.image, RESOURCES, 8)?.pointer(0);
    let n = index & NO_INDEX;
    let bits = memory.block(list, 4 * (n as usize >> 5), 4)?.word(0);
    Some(bits >> (n & 31) & 1 == 1)
}

/// Makes the title know a file, and looks before and after. Gives its slot;
/// `Err` has the number of the step that failed. Only from the title's frame
/// step. `find` looks the file up by its name.
pub(super) fn register(
    memory: &Memory<impl Host>,
    loader: &impl Loader,
    watch: &mut Watch,
    path: &CStr,
    steps: [&str; 2],
    find: impl Fn() -> Result<Option<u32>, &'static str>,
) -> Result<u32, (usize, String)> {
    let (host, before) = (memory.host, watch.names);
    if let Some(why) = in_the_way(memory, before) {
        return Err((0, why));
    }
    // The title stops the game if it already has the name.
    match find() {
        Ok(None) => {}
        Ok(Some(_)) => return Err((0, "the title already has the name".into())),
        Err(e) => return Err((0, e.into())),
    }
    let (file, _) = Checked::look(path).map_err(|why| (0, why))?;
    host.note(&format!(
        "{} registers the file now, on thread {}, {before:?}",
        steps[0],
        host.thread()
    ));
    let index = loader.register(memory.image, &file);
    if index == NO_INDEX {
        return Err((0, "the title does not take the file".into()));
    }
    host.note(&format!("{} passed: index {index:08X}", steps[0]));
    let first = memory.block(memory.image, watch.store + 8, 4);
    let slot = first.and_then(|first| index.checked_sub(first.word(0)));
    let slot = match (slot, find()) {
        (Some(a), Ok(Some(b))) if a == b => a,
        (slot, name) => return Err((1, format!("slot {slot:X?} by index, {name:X?} by name"))),
    };
    let after = count(memory, watch.store);
    let one_more =
        |b: Names| after.is_some_and(|a| (a.files, a.names) == (b.files + 1, b.names + 1));
    if !before.is_some_and(one_more) {
        return Err((1, format!("not one more file and name, but {after:?}")));
    }
    let resource = resource(memory, index);
    if resource != Some(true) {
        let why = format!("the title does not take it for a resource: {resource:?}");
        return Err((1, why));
    }
    // This change is ours: nobody has to wait for it.
    watch.names = after;
    host.note(&format!(
        "{} passed: slot {slot:X}, {after:?}, a resource for the title",
        steps[1]
    ));
    Ok(slot)
}

/// What is wrong with a model of ours in the title's list. `slot`: of its
/// model file.
pub(super) fn not_ours(
    memory: &Memory<impl Host>,
    name: &str,
    slot: u32,
    a: &Block,
) -> Option<String> {
    let Some(store) = memory.block(memory.image, DRAWABLES + 0xC, 4) else {
        return Some("the store of the models cannot be read".into());
    };
    let asset = (store.word(0) & 0x3F) << 22 | slot;
    let kind = a.byte(0x84) & (7 | PHYSICS);
    let good = a.long(0x60) == mm3(name)
        && a.word(0x58) == asset
        && kind == DRAWABLE | PHYSICS
        && a.word(0x90) == 0x10
        // No file of its own for rays: the title then makes it.
        && a.word(0x78) & NO_SLOT == NO_SLOT;
    (!good).then(|| format!("+58 should be {asset:08X}"))
}

pub(super) fn archetype(memory: &Memory<impl Host>, key: u64) -> Option<Block> {
    let slot = memory.archetype_slot(key)?;
    memory.block(memory.object(ARCHETYPES, slot)?, 0, 0xA8)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Until the house stands and nothing registers files any more.
    Quiet,
    /// A0: the stock sheet has been asked for.
    Stock,
    /// A1 and A2, in the title's frame step.
    Register,
    /// A3, there too; then until the file is there.
    Mount,
    Loading,
    /// A4 and A5.
    Archetype,
    /// A6 and A7.
    Own,
    /// A8 has passed: for the picture.
    Hold,
    /// Both go: for A9, or after a failed step.
    Away,
    Over,
}

struct Trial {
    image: usize,
    path: CString,
    stock: Values,
    model: Definition,
    step: Step,
    /// When this step began, as the script thread knows it.
    since: Option<u64>,
    /// When there was a checked house for the first time.
    house: u64,
    failed: bool,
    watch: Watch,
    spots: [Spot; 2],
    /// Our two objects, for A9.
    entities: [[u64; 2]; 2],
    slot: u32,
}

/// The path as the title takes it: UTF-8, of which it makes the wide path for
/// Windows itself (0x11348F0). Before that it goes through the bytes and only
/// changes `A` to `Z` and `\` (0x5515B40), so every other letter stays.
///
/// `G:` and `T:` are drives that the host makes up for the title (run.rs), and a
/// path that begins with one never gets to the player's own drive. With `\\.\` in
/// front neither the host nor the title (0x968490) sees a letter there, and for
/// Windows it is the same file. `every`: also for all other letters.
pub(in super::super) fn title_path(file: &Path, every: bool) -> Result<CString, String> {
    let path = file.to_str().ok_or("the path is not valid Unicode")?;
    let hidden = match path.as_bytes() {
        [b'G' | b'g' | b'T' | b't', b':', ..] => true,
        [letter, b':', ..] => every && letter.is_ascii_alphabetic(),
        _ => false,
    };
    let path = [if hidden { r"\\.\" } else { "" }, path].concat();
    if path.len() > LONGEST {
        return Err(format!(
            "the path has {} bytes, the title takes {LONGEST}",
            path.len()
        ));
    }
    CString::new(path).map_err(|e| e.to_string())
}

/// The data folder of a test copy: `larp-data\vk-...`, as its scripts make
/// it. The data folder of a player's copy never looks like that.
pub(super) fn of_a_test_copy(dir: &Path) -> bool {
    dir.is_absolute()
        && dir
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("vk-"))
        && dir.parent().is_some_and(|d| d.ends_with("larp-data"))
        && dir.is_dir()
}

/// The file in a folder of its own below `dir`, instead of one left there.
pub(super) fn put_file(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    if !of_a_test_copy(dir) {
        return Err(format!(
            "LARP_DATA_DIR is no test copy's folder: {}",
            dir.display()
        ));
    }
    let folder = dir.join(FOLDER);
    let file = folder.join(name);
    let write = || {
        std::fs::create_dir_all(&folder)?;
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?
            .write_all(bytes)?;
        std::fs::read(&file)
    };
    match write() {
        Ok(found) if found == bytes => Ok(file),
        Ok(_) => Err(format!("{} came back changed", file.display())),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

impl Trial {
    /// None if nobody asked for it.
    fn begin(host: &impl Host, image: usize, stock: &Stock) -> Option<Result<Self, String>> {
        asked(host, "load").then(|| {
            if asked(host, "measure") {
                return Err("the full measuring needs a run of its own".into());
            }
            let build = Memory { host, image }.build();
            if build != Some((STAMP, IMAGE_SIZE)) {
                return Err(format!("another build of the title: {build:X?}"));
            }
            let stock = stock.complete()?;
            let model = Definition::like(NAME, PLASTER_NAME, &stock)?;
            let bytes = types::checked(&TypeFile {
                name: joaat(NAME.as_bytes()),
                models: vec![model.clone()],
            })?;
            let dir = host
                .var("LARP_DATA_DIR")
                .ok_or("LARP_DATA_DIR, the test copy's own folder, is not set")?;
            let file = put_file(Path::new(&dir), &format!("{NAME}.ztyp"), &bytes)?;
            let name = title_path(&file, false)?;
            let (_, passed) = Checked::look(&name)?;
            host.say(&format!(
                "load: on, title calls in the frame step at title+{FRAME:x}; {} bytes in {}",
                bytes.len(),
                file.display()
            ));
            host.say(&format!(
                "load: the check lets the file through, {passed:X?}"
            ));
            Ok(Self {
                image,
                path: name,
                stock,
                model,
                step: Step::Quiet,
                since: None,
                house: 0,
                failed: false,
                watch: Watch::new(TYPES),
                spots: [Spot {
                    at: [0.; 3],
                    heading: 0.,
                }; 2],
                entities: [[0; 2]; 2],
                slot: 0,
            })
        })
    }

    fn next(&mut self, step: Step) {
        self.step = step;
        self.since = None;
    }

    fn fail(&mut self, host: &impl Host, step: &str, why: &str) {
        host.say(&format!("{step} FAILED: {why}; stopped"));
        self.failed = true;
        self.next(Step::Away);
    }

    /// Steps A1 to A3: the calls that change something in the title. Only from
    /// its frame step.
    fn load(&mut self, host: &impl Host, loader: &impl Loader) {
        let memory = Memory {
            host,
            image: self.image,
        };
        match self.step {
            Step::Register => {
                // Else the script thread goes on waiting, or gives up.
                if !self.watch.still(&memory) {
                    return;
                }
                let find = || type_file(&memory, NAME);
                let steps = ["A1", "A2"];
                match register(&memory, loader, &mut self.watch, &self.path, steps, find) {
                    Ok(slot) => self.slot = slot,
                    Err((step, why)) => return self.fail(host, steps[step], &why),
                }
                self.next(Step::Mount);
            }
            Step::Mount => {
                let file = match Checked::look(&self.path) {
                    Ok((file, _)) => file,
                    Err(why) => return self.fail(host, "A3", &why),
                };
                host.say(&format!(
                    "A3 asks for the file now, on thread {}",
                    host.thread()
                ));
                loader.mount(self.image, &file);
                self.next(Step::Loading);
            }
            _ => {}
        }
    }

    /// The stock sheet as it stands against the numbers in our file.
    fn differs(&self, a: &Block) -> Option<String> {
        let v = &self.stock;
        let same = a.word(0x68) == v.name32
            && a.byte(0x84) == v.kind
            && a.floats::<1>(0x3C) == [v.lod]
            && a.floats::<1>(0x4C) == [v.hd]
            && a.floats(0x20) == v.sphere
            && a.floats(0x30) == v.min
            && a.floats(0x40) == v.max;
        (!same).then(|| format!("the stock sheet has other numbers now: {}", words(a)))
    }

    /// On the mod's script thread.
    fn script(&mut self, host: &impl Host, scene: &mut impl Scene, now: u64) {
        if self.step == Step::Over {
            return;
        }
        let since = *self.since.get_or_insert(now);
        let memory = Memory {
            host,
            image: self.image,
        };
        if matches!(self.step, Step::Quiet | Step::Stock | Step::Register) {
            self.watch.look(&memory, now);
        }
        let [stock, own] = [self.model.file, self.model.key];
        match self.step {
            Step::Quiet => {
                let [Some(a), Some(b)] = PLACES.map(|p| scene.place(p)) else {
                    self.since = None;
                    return;
                };
                if self.watch.rested {
                    self.house = since;
                    self.spots = [a, b];
                    scene.make(stock, a);
                    self.next(Step::Stock);
                } else if now >= since + RESTLESS {
                    self.fail(host, "A0", &self.watch.restless());
                }
            }
            Step::Stock => match scene.look(stock, self.spots[0].at) {
                Look::Stands(entity) => {
                    self.entities[0] = entity;
                    let Some(a) = archetype(&memory, stock) else {
                        self.fail(host, "A0", "the archetype of the stock sheet is not found");
                        return;
                    };
                    if let Some(why) = self.differs(&a) {
                        return self.fail(host, "A0", &why);
                    }
                    for (class, wanted) in CLASSES.iter().zip(self.stock.keys) {
                        let found = memory.signature(*class);
                        if found != "none" && found != format!("{wanted:08X}") {
                            let why = format!("class {class:08X} has the key {found}");
                            return self.fail(host, "A0", &why);
                        }
                    }
                    host.say(&format!(
                        "A0 passed: the stock sheet stands at {:?}, {entity:X?}; {}",
                        self.spots[0].at,
                        words(&a)
                    ));
                    self.next(Step::Register);
                }
                Look::Waiting if now < since + STAND => {}
                other => self.fail(host, "A0", &format!("no stock sheet: {other:?}")),
            },
            Step::Register if !self.watch.rested => {
                if now >= since + RESTLESS {
                    self.fail(host, "A1", &self.watch.restless());
                }
            }
            Step::Register | Step::Mount => {
                if now >= since.max(self.watch.same + QUIET) + LOAD {
                    let step = if self.step == Step::Register {
                        "A1"
                    } else {
                        "A3"
                    };
                    self.fail(host, step, "the title's frame step did not run");
                }
            }
            Step::Loading => {
                if memory.object(TYPES, self.slot).is_some() {
                    host.say(&format!("A3 passed: loaded within {} ms", now - since));
                    self.next(Step::Archetype);
                } else if now >= since + LOAD {
                    self.fail(host, "A3", "the file is not loaded");
                }
            }
            Step::Archetype => {
                let Some(a) = archetype(&memory, own) else {
                    if now >= since + LOAD {
                        self.fail(host, "A4", "the title does not know the model");
                    }
                    return;
                };
                if a.long(0x60) != own {
                    let why = format!("another model in its place: {}", words(&a));
                    return self.fail(host, "A4", &why);
                }
                host.say(&format!("A4 passed after {} ms", now - since));
                let of_stock = archetype(&memory, stock);
                let asset = of_stock.as_ref().map(|s| s.word(0x58));
                let line = format!(
                    "ours {}; stock {}",
                    words(&a),
                    of_stock.as_ref().map_or_else(|| "bad".into(), words)
                );
                // The bit 8 comes only with the first load (0x959D8, 0xE48A91).
                let kind = |k: u8| k & (7 | PHYSICS);
                if asset != Some(a.word(0x58)) || kind(a.byte(0x84)) != kind(self.stock.kind) {
                    return self.fail(host, "A5", &line);
                }
                host.say(&format!("A5 passed: {line}"));
                let known = scene.known(own);
                if known != [true; 2] {
                    return self.fail(host, "A6", &format!("in the image, an object: {known:?}"));
                }
                host.say("A6 passed");
                scene.make(own, self.spots[1]);
                self.next(Step::Own);
            }
            Step::Own => match scene.look(own, self.spots[1].at) {
                Look::Stands(entity) => {
                    host.say(&format!(
                        "A7 passed: our sheet stands at {:?} after {} ms, {entity:X?}",
                        self.spots[1].at,
                        now - since
                    ));
                    self.entities[1] = entity;
                    let size = scene.size(own);
                    let close = size.is_some_and(|(min, max)| {
                        (0..3).all(|i| {
                            (min[i] - self.stock.min[i]).abs() <= CLOSE
                                && (max[i] - self.stock.max[i]).abs() <= CLOSE
                        })
                    });
                    let [x, y, z] = self.spots[1].at;
                    let hit = scene.hit([x, y, z + 0.4], [x, y, z - 0.2]).map(|h| h.0);
                    let line = format!("size {size:?}, a ray down meets {hit:X?}");
                    if !close || hit != Some(entity) {
                        return self.fail(host, "A8", &line);
                    }
                    host.say(&format!(
                        "A8 passed: {line}. Both stay for the picture, {} s",
                        (self.house + UNTIL).max(now + HOLD).saturating_sub(now) / 1000
                    ));
                    self.next(Step::Hold);
                }
                Look::Waiting if now < since + STAND => {}
                other => self.fail(host, "A7", &format!("no object: {other:?}")),
            },
            Step::Hold => {
                if now >= (since + HOLD).max(self.house + UNTIL) {
                    self.next(Step::Away);
                }
            }
            Step::Away if since == now => {
                scene.remove(stock, self.spots[0].at);
                scene.remove(own, self.spots[1].at);
            }
            Step::Away => {
                let left = [stock, own]
                    .iter()
                    .zip(self.spots)
                    .filter(|(model, spot)| scene.look(**model, spot.at) != Look::Gone)
                    .count();
                // Down to the floor.
                let hits = [0, 1].map(|i: usize| {
                    let [x, y, z] = self.spots[i].at;
                    let stood = self.entities[i][0] != 0;
                    stood
                        .then(|| scene.hit([x, y, z + 0.4], [x, y, z - 0.7]))?
                        .map(|h| h.0)
                });
                let met = (0..2).any(|i| hits[i] == Some(self.entities[i]));
                let line = format!("{left} objects left, rays down meet {hits:X?}");
                if left == 0 && !met && scene.settled(&self.entities) {
                    if !self.failed {
                        host.say(&format!("A9 passed: {line}"));
                        host.say("test (a) is over: A0 to A9 passed");
                    }
                    self.next(Step::Over);
                } else if now >= since + STAND {
                    if !self.failed {
                        self.fail(host, "A9", &line);
                    }
                    self.next(Step::Over);
                }
            }
            Step::Over => {}
        }
    }
}

/// The fields that A5 compares.
pub(super) fn words(a: &Block) -> String {
    format!(
        "+50 {:016X}, +58 {:08X}, +84 {:02X}, +90 {:08X}, +99 {:02X}",
        a.long(0x50),
        a.word(0x58),
        a.byte(0x84),
        a.word(0x90),
        a.byte(0x99)
    )
}

impl Loader for Title {
    fn register(&self, image: usize, file: &Checked) -> u32 {
        let mut index = NO_INDEX;
        // SAFETY: this exact build (`begin` checks it), mapped at `image`.
        // The function writes one index and copies the path, which ends with
        // a zero and is shorter than its buffer. `load` is only called in the
        // title's frame step, and has looked that nobody else writes there.
        unsafe {
            let call: extern "win64" fn(*mut u32, *const std::ffi::c_char) =
                std::mem::transmute(image + REGISTER);
            call(&mut index, file.0.as_ptr());
        }
        index
    }
    fn mount(&self, image: usize, file: &Checked) {
        // SAFETY: as above. The function only reads the path.
        unsafe {
            let call: extern "win64" fn(*const std::ffi::c_char) =
                std::mem::transmute(image + MOUNT);
            call(file.0.as_ptr());
        }
    }
}

/// The rooms' own objects and natives.
pub(super) struct Stage<'a> {
    pub image: usize,
    /// The title's own PLAYER_PED_ID.
    pub handler: usize,
    pub rooms: &'a mut super::super::Rooms,
    pub now: u64,
}

impl Stage<'_> {
    fn ped(&self) -> Option<[u64; 2]> {
        // SAFETY: `tick`'s contract; it takes nothing.
        let ped = unsafe { super::super::call(self.handler, &[]) };
        (ped[0] != 0 || ped[1] != 0).then_some([ped[0], ped[1]])
    }
}

impl Scene for Stage<'_> {
    fn place(&self, drawn: [f32; 3]) -> Option<Spot> {
        self.rooms.maker.as_ref()?;
        let (at, heading) = self.rooms.mansion.as_ref()?.stood(drawn)?;
        Some(Spot { at, heading })
    }
    fn make(&mut self, model: u64, spot: Spot) {
        self.rooms.props.push(super::super::Prop::new(
            model,
            spot.at,
            spot.heading,
            true,
            None,
            u64::MAX,
            self.now,
        ));
    }
    fn look(&self, model: u64, at: [f32; 3]) -> Look {
        use super::super::PropState;
        let found = self.rooms.props.iter().find(|p| ours(p, model, at));
        found.map_or(Look::Gone, |p| match p.state {
            PropState::Asked | PropState::Making | PropState::Late => Look::Waiting,
            PropState::Made => Look::Stands(p.entity),
            PropState::Failed | PropState::Deleted => Look::Gone,
        })
    }
    fn remove(&mut self, model: u64, at: [f32; 3]) {
        for p in self.rooms.props.iter_mut().filter(|p| ours(p, model, at)) {
            p.until = self.now;
        }
    }
    fn settled(&mut self, entities: &[[u64; 2]]) -> bool {
        // The mod looks 1.5 s after each delete whether the object is gone.
        let r = &mut *self.rooms;
        if r.going.iter().any(|g| entities.contains(&g.0)) {
            return false;
        }
        // The survey counts the objects of the house by these two numbers.
        let ours = entities.iter().filter(|e| e[0] != 0).count() as u32;
        r.made = r.made.saturating_sub(ours);
        r.deleted = r.deleted.saturating_sub(ours);
        true
    }
    fn known(&self, model: u64) -> [bool; 2] {
        use super::super::{IS_MODEL_AN_OBJECT, IS_MODEL_IN_CDIMAGE, call};
        // SAFETY: `tick`'s contract; both take a model key.
        [IS_MODEL_IN_CDIMAGE, IS_MODEL_AN_OBJECT]
            .map(|native| unsafe { call(self.image + native, &[model])[0] & 0xFF != 0 })
    }
    fn size(&self, model: u64) -> Option<([f32; 3], [f32; 3])> {
        // SAFETY: `tick`'s contract.
        unsafe { super::super::measured_box(self.image, model, 100.) }
    }
    fn hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<([u64; 2], [f32; 3])> {
        // SAFETY: `tick`'s contract.
        unsafe { super::super::building::contact(self.image, from, to) }
    }
    fn ground(&self, from: [f32; 3], to: [f32; 3]) -> Option<f32> {
        // SAFETY: `tick`'s contract. 1 is the map.
        let hit = unsafe { super::super::ray(self.image, from, to, 1) };
        hit.map(|h| h.1[2])
    }
    fn player(&self) -> Option<Spot> {
        use super::super::{GET_ENTITY_COORDS, GET_ENTITY_HEADING, call, unplace};
        let ped = self.ped()?;
        // SAFETY: `tick`'s contract; both take an entity.
        unsafe {
            let at = unplace(&call(self.image + GET_ENTITY_COORDS, &[ped[0], ped[1], 1]));
            let heading = call(self.image + GET_ENTITY_HEADING, &ped)[0] as u32;
            Some(Spot {
                at,
                heading: f32::from_bits(heading),
            })
        }
    }
    fn put(&mut self, on: Spot) {
        let [x, y, z] = on.at;
        if let Some(ped) = self.ped() {
            // SAFETY: `tick`'s contract.
            unsafe { super::super::put(self.image, ped, [x, y, z, on.heading]) };
        }
    }
    fn go(&mut self, to: [f32; 3]) {
        if let Some(ped) = self.ped() {
            // SAFETY: `tick`'s contract; the task ends by itself after 10 s.
            unsafe { super::super::mansiontrial::Trial::direct(self.image, ped, to, 10_000) };
        }
    }
    fn lamp(&mut self, at: Option<[f32; 3]>) -> bool {
        super::super::mansiontrial::lend_lamp(at)
    }
}

/// A test prop of this model in this very place: never one of a room.
fn ours(p: &super::super::Prop, model: u64, at: [f32; 3]) -> bool {
    p.model == model && p.at == at && p.room.is_none() && p.extra.is_none()
}

static ON: AtomicBool = AtomicBool::new(false);
static TRIAL: Mutex<Option<Trial>> = Mutex::new(None);

/// Once, with the title mapped at `image`.
pub(super) fn install(image: usize) {
    super::own::install(image);
    super::maker::install(image);
    match Trial::begin(&Title, image, &PLASTER) {
        None => {}
        Some(Err(why)) => Title.say(&format!("load: refused, {why}")),
        Some(Ok(trial)) => {
            if let Err(e) = Title.hook(image + FRAME, image + FRAME_END) {
                Title.say(&format!("load: refused, the title's frame step: {e}"));
                return;
            }
            *TRIAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(trial);
            ON.store(true, Ordering::Release);
        }
    }
}

/// In front of the title's frame step. Never waits.
pub(super) fn on_frame() {
    super::own::on_frame();
    super::maker::on_frame();
    if ON.load(Ordering::Acquire)
        && let Ok(mut guard) = TRIAL.try_lock()
        && let Some(trial) = guard.as_mut()
    {
        trial.load(&Title, &Title);
    }
}

/// From the rooms' work.
///
/// # Safety
/// On the hook's script thread, inside a native call, with the title mapped at
/// `image`. `handler` is the title's own PLAYER_PED_ID.
pub(in super::super) unsafe fn tick(
    image: usize,
    handler: usize,
    rooms: &mut super::super::Rooms,
    now: u64,
) {
    // SAFETY: this function's own contract.
    unsafe { super::own::tick(image, handler, rooms, now) };
    if !ON.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut guard) = TRIAL.try_lock() else {
        return;
    };
    if let Some(trial) = guard.as_mut() {
        let mut stage = Stage {
            image,
            handler,
            rooms,
            now,
        };
        trial.script(&Title, &mut stage, now);
        if trial.step == Step::Over {
            ON.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::types::tests::{made_up, unmeasured};
    use super::super::{ARCHETYPE_KEYS, Calls, TASKS, mm3};
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    const IMAGE: usize = 0x1_4000_0000;
    const HEAP: usize = 0x2_0000_0000;
    const SLOT: u32 = 5;
    const FIRST: u32 = 0x1000;

    /// What goes wrong in the made-up title.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Break {
        Nothing,
        NoStock,
        OtherStock,
        OtherKey,
        NameTaken,
        NotRegistered,
        OtherIndex,
        NoResource,
        NoFrame,
        NotLoaded,
        NoArchetype,
        OtherArchetype,
        OtherAsset,
        NotAnObject,
        NotMade,
        OtherSize,
        NoCollision,
        Restless,
        TasksRun,
        ScriptsRun,
        TwoThreads,
        Full,
        AnotherWriter,
        NotRemoved,
        StillSolid,
    }

    /// A title made up of the few tables that the trial looks at.
    struct World {
        wrong: Break,
        vars: Vec<(&'static str, String)>,
        parts: RefCell<BTreeMap<usize, Vec<u8>>>,
        lines: RefCell<Vec<String>>,
        calls: RefCell<Vec<&'static str>>,
        thread: Cell<u32>,
    }

    impl World {
        fn new(wrong: Break, dir: &Path) -> Self {
            let w = Self {
                wrong,
                vars: vec![
                    ("PANDAMART_ONE_MODEL", "load".into()),
                    ("LARP_TEST_DND", "1".into()),
                    ("LARP_DATA_DIR", dir.to_str().unwrap().into()),
                ],
                parts: RefCell::default(),
                lines: RefCell::default(),
                calls: RefCell::default(),
                thread: Cell::new(1),
            };
            w.put(IMAGE + 0x3C, &0x100u32.to_le_bytes());
            let mut head = vec![0; 0x54];
            head[..4].copy_from_slice(b"PE\0\0");
            head[8..12].copy_from_slice(&STAMP.to_le_bytes());
            head[0x50..].copy_from_slice(&IMAGE_SIZE.to_le_bytes());
            w.put(IMAGE + 0x100, &head);
            // Type files: no name known, none loaded.
            w.table(TYPES, 0xA8, HEAP);
            w.word(IMAGE + TYPES + 0x48, 300);
            w.word(IMAGE + TYPES + 0xA0, 290);
            if wrong == Break::Full {
                w.word(IMAGE + TYPES + 0x9C, u32::MAX);
            }
            // The streaming tasks only run if the case is about that.
            for (i, (group, flag)) in TASKS.into_iter().enumerate() {
                let at = HEAP + 0xA000 + 0x1000 * i;
                w.put(IMAGE + group, &at.to_le_bytes());
                w.put(at, &vec![0; flag + 1]);
                w.write(at + flag, &[u8::from(wrong == Break::TasksRun && i == 1)]);
            }
            w.put(IMAGE + SCRIPTS, &[u8::from(wrong == Break::ScriptsRun)]);
            w.word(IMAGE + TYPES + 8, FIRST);
            w.put(IMAGE + RESOURCES, &(HEAP + 0xD000).to_le_bytes());
            w.put(HEAP + 0xD000, &[0; 0x400]);
            w.long(IMAGE + TYPES + 0x80, HEAP + 0x5000);
            w.long(IMAGE + TYPES + 0x90, HEAP + 0x6000);
            w.word(IMAGE + TYPES + 0x98, 1);
            w.put(HEAP + 0x5000, &[0; 24]);
            w.put(HEAP + 0x6000, &u32::MAX.to_le_bytes());
            // Archetypes: one bucket, the stock sheet in slot 1.
            w.table(ARCHETYPES, 0x68, HEAP + 0x1_0000);
            w.put(IMAGE + ARCHETYPE_KEYS, &[0; 0x58]);
            w.word(IMAGE + ARCHETYPE_KEYS + 4, 1);
            w.long(IMAGE + ARCHETYPE_KEYS + 0x10, HEAP + 0x7000);
            w.long(IMAGE + ARCHETYPE_KEYS + 0x20, HEAP + 0x8000);
            w.put(HEAP + 0x7000, &[0; 16]);
            w.put(HEAP + 0x8000, &[0; 8]);
            w.archetype(1, mm3(PLASTER_NAME));
            if wrong == Break::OtherStock {
                w.word(HEAP + 0x2_1000 + 0x3C, 1f32.to_bits());
            }
            if wrong == Break::NameTaken {
                w.name(SLOT);
            }
            // The table of class keys, empty but for the case of a wrong one.
            w.put(IMAGE + super::super::SIGNATURES, &[0; 16]);
            w.word(IMAGE + super::super::SIGNATURES, 1);
            w.long(IMAGE + super::super::SIGNATURES + 8, HEAP + 0x9000);
            w.put(HEAP + 0x9000, &[0; 8]);
            if wrong == Break::OtherKey {
                w.word(HEAP + 0x9000, CLASSES[1]);
                w.word(HEAP + 0x9004, 77);
            }
            w
        }
        /// A store with eight entries of 16 bytes at `heap`.
        fn table(&self, store: usize, len: usize, heap: usize) {
            self.put(IMAGE + store, &vec![0; len]);
            self.long(IMAGE + store + 0x38, heap);
            self.word(IMAGE + store + 0x40, 16);
            self.long(IMAGE + store + 0x60, heap + 0x800);
            self.put(heap, &[0; 16 * 8]);
            self.put(heap + 0x800, &[0]);
        }
        fn fill(&self, heap: usize, slot: u32, object: usize) {
            self.long(heap + 16 * slot as usize, object);
            let used = self.read(heap + 0x800, 1).unwrap()[0];
            self.write(heap + 0x800, &[used | 1 << slot]);
        }
        fn archetype(&self, slot: u32, key: u64) {
            let v = made_up().complete().unwrap();
            let at = HEAP + 0x2_0000 + 0x1000 * slot as usize;
            self.put(at, &[0; 0xA8]);
            self.long(at + 0x60, key as usize);
            self.word(at + 0x58, 0x0140_0009);
            self.word(at + 0x68, v.name32);
            self.write(at + 0x84, &[v.kind]);
            for (to, list) in [
                (0x20, &v.sphere[..]),
                (0x30, &v.min[..]),
                (0x3C, &[v.lod]),
                (0x40, &v.max[..]),
                (0x4C, &[v.hd]),
            ] {
                for (i, n) in list.iter().enumerate() {
                    self.word(at + to + 4 * i, n.to_bits());
                }
            }
            self.fill(HEAP + 0x1_0000, slot, at);
            let bucket = IMAGE + ARCHETYPE_KEYS + 0xC;
            let count = self.read(bucket, 4).unwrap()[0];
            self.long(HEAP + 0x7000 + 8 * usize::from(count), key as usize);
            self.word(HEAP + 0x8000 + 4 * usize::from(count), slot);
            self.word(bucket, u32::from(count) + 1);
        }
        fn name(&self, slot: u32) {
            self.word(HEAP + 0x6000, 1);
            self.word(HEAP + 0x5000 + 12, joaat(NAME.as_bytes()));
            self.word(HEAP + 0x5000 + 16, slot);
            self.word(HEAP + 0x5000 + 20, u32::MAX);
        }
        fn put(&self, at: usize, bytes: &[u8]) {
            self.parts.borrow_mut().insert(at, bytes.to_vec());
        }
        fn write(&self, at: usize, bytes: &[u8]) {
            let mut parts = self.parts.borrow_mut();
            let (start, part) = parts.range_mut(..=at).next_back().unwrap();
            part[at - start..at - start + bytes.len()].copy_from_slice(bytes);
        }
        fn word(&self, at: usize, v: u32) {
            self.write(at, &v.to_le_bytes());
        }
        fn long(&self, at: usize, v: usize) {
            self.write(at, &v.to_le_bytes());
        }
    }

    impl Host for World {
        fn var(&self, name: &str) -> Option<String> {
            let found = self.vars.iter().find(|v| v.0 == name);
            found.map(|v| v.1.clone())
        }
        fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
            let parts = self.parts.borrow();
            let (start, bytes) = parts.range(..=at).next_back()?;
            bytes
                .get(at - start..(at - start).checked_add(len)?)
                .map(<[u8]>::to_vec)
        }
        fn say(&self, line: &str) {
            self.lines.borrow_mut().push(line.to_owned());
        }
        fn hook(&self, _: usize, _: usize) -> Result<(), String> {
            unreachable!()
        }
        fn thread(&self) -> u32 {
            self.thread.get()
        }
        fn calls(&self) -> Calls {
            Calls {
                other: u64::from(self.wrong == Break::TwoThreads),
                ..Calls::default()
            }
        }
    }

    impl Loader for World {
        fn register(&self, image: usize, file: &Checked) -> u32 {
            assert_eq!(image, IMAGE);
            self.calls.borrow_mut().push("register");
            if self.wrong == Break::NotRegistered {
                return NO_INDEX;
            }
            // As the title would: open the file at this very path.
            let bytes = std::fs::read(file.0.to_str().unwrap()).unwrap();
            let file = types::read(&bytes).unwrap();
            assert_eq!(file.name, joaat(b"pm_test_a"));
            assert_eq!(file.models[0].key, mm3("pm_test_a"));
            self.name(SLOT);
            let more = 1 + u32::from(self.wrong == Break::AnotherWriter);
            self.word(IMAGE + TYPES + 0x48, 300 + more);
            self.word(IMAGE + TYPES + 0xA0, 290 + more);
            let bit = u32::from(self.wrong != Break::NoResource) << ((FIRST + SLOT) & 31);
            self.word(HEAP + 0xD000 + (FIRST + SLOT) as usize / 32 * 4, bit);
            FIRST + SLOT + u32::from(self.wrong == Break::OtherIndex)
        }
        fn mount(&self, _: usize, _: &Checked) {
            self.calls.borrow_mut().push("mount");
            if self.wrong == Break::NotLoaded {
                return;
            }
            self.fill(HEAP, SLOT, HEAP + 0x4000);
            if self.wrong == Break::NoArchetype {
                return;
            }
            self.archetype(2, mm3(NAME));
            let at = HEAP + 0x2_2000;
            match self.wrong {
                Break::OtherArchetype => self.long(at + 0x60, 1),
                Break::OtherAsset => self.word(at + 0x58, 0x003F_FFFF),
                _ => {}
            }
        }
    }

    struct Stand {
        wrong: Break,
        props: Vec<(u64, [f32; 3])>,
        made: usize,
        /// How often `settled` was asked, and for which objects it was so.
        asked: u32,
        settled: Option<Vec<[u64; 2]>>,
    }

    impl Scene for Stand {
        fn place(&self, drawn: [f32; 3]) -> Option<Spot> {
            let y = if drawn == PLACES[0] { 20. } else { 22. };
            Some(Spot {
                at: [10., y, 30.],
                heading: 90.,
            })
        }
        fn make(&mut self, model: u64, spot: Spot) {
            self.props.push((model, spot.at));
            self.made += 1;
        }
        fn look(&self, model: u64, at: [f32; 3]) -> Look {
            let gone = match self.wrong {
                Break::NoStock => mm3(PLASTER_NAME),
                Break::NotMade => mm3(NAME),
                _ => 0,
            };
            match self.props.iter().position(|p| *p == (model, at)) {
                Some(_) if model == gone => Look::Waiting,
                Some(i) => Look::Stands([i as u64 + 1, 9]),
                None => Look::Gone,
            }
        }
        fn remove(&mut self, model: u64, at: [f32; 3]) {
            if self.wrong != Break::NotRemoved {
                self.props.retain(|p| *p != (model, at));
            }
        }
        fn settled(&mut self, entities: &[[u64; 2]]) -> bool {
            assert!(self.props.is_empty());
            self.asked += 1;
            if self.asked == 15 {
                self.settled = Some(entities.to_vec());
            }
            self.asked >= 15
        }
        fn known(&self, _: u64) -> [bool; 2] {
            [true, self.wrong != Break::NotAnObject]
        }
        fn size(&self, _: u64) -> Option<([f32; 3], [f32; 3])> {
            let v = made_up().complete().unwrap();
            let more = if self.wrong == Break::OtherSize {
                0.01
            } else {
                0.
            };
            Some((v.min, v.max.map(|m| m + more)))
        }
        fn hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<([u64; 2], [f32; 3])> {
            let found = self.props.iter().position(|p| p.1[..2] == from[..2]);
            let Some(i) = found else {
                let still = self.wrong == Break::StillSolid && from[1] == 22.;
                return Some((if still { [2, 9] } else { [77, 9] }, to));
            };
            assert!(from[2] > self.props[i].1[2] && self.props[i].1[2] > to[2]);
            (self.wrong != Break::NoCollision).then_some(([i as u64 + 1, 9], from))
        }
    }

    /// The folder of a test copy, one for each test, gone at its end.
    pub(in super::super) struct Folder(pub PathBuf);

    impl Folder {
        pub(in super::super) fn new(name: &str) -> Self {
            let top = std::env::temp_dir().join(format!("pm-trial-{}-{name}", std::process::id()));
            let dir = top.join("larp-data").join("vk-test");
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.ancestors().nth(2).unwrap());
        }
    }

    /// Names of a folder that a player may have.
    pub(in super::super) const FOLDERS: [&str; 7] = [
        "[1] 100% x",
        "Zoë Müller",
        "ÜBUNG",
        "Привет",
        "日本語",
        "🏠",
        "A.b Ü.ж",
    ];

    /// The title keeps a path in small letters and with `/` (0x5515B40), takes
    /// the name behind the last `/` (0x9ED4D0) and gives Windows the rest with
    /// `\` again (0x54F8A70).
    fn as_the_title(path: &CStr) -> (String, String) {
        let small = |b: &u8| match b {
            b'\\' => b'/',
            b => b.to_ascii_lowercase(),
        };
        let kept: Vec<u8> = path.to_bytes().iter().map(small).collect();
        let kept = String::from_utf8(kept).unwrap();
        let name = kept.rsplit('/').next().unwrap().to_owned();
        (kept.replace('/', "\\"), name)
    }

    #[test]
    fn the_title_finds_a_file_below_a_folder_of_any_name() {
        const FILE: &str = "pm_0123456789abcdef_0.ztyp";
        let top = Folder::new("names");
        for folder in FOLDERS {
            let dir = top.0.join(folder);
            std::fs::create_dir(&dir).unwrap();
            let file = dir.join(FILE);
            std::fs::write(&file, folder).unwrap();
            let path = title_path(&file, false).unwrap();
            assert_eq!(path.to_str().unwrap(), file.to_str().unwrap());
            let (opened, name) = as_the_title(&path);
            assert_eq!(name, FILE);
            assert_eq!(std::fs::read(&opened).unwrap(), folder.as_bytes());
            // A capital letter that is not one of A to Z stays one.
            assert_eq!(opened.contains('Ü'), folder.contains('Ü'), "{opened}");
        }
    }

    /// The title has 256 bytes for a path, whatever the letters are.
    #[test]
    fn a_path_is_measured_in_bytes() {
        for letter in ["a", "ü", "Ж", "語", "🏠"] {
            let of = |n: usize| {
                let path = format!("C:\\{}", letter.repeat(n));
                title_path(Path::new(&path), false)
            };
            let most = (LONGEST - 3) / letter.len();
            assert_eq!(of(most).unwrap().as_bytes().len(), 3 + most * letter.len());
            let why = of(most + 1).unwrap_err();
            assert!(why.contains("bytes, the title takes 255"), "{why}");
        }
    }

    /// Windows takes half a letter in a name, and UTF-8 has none.
    #[cfg(windows)]
    #[test]
    fn a_path_that_is_no_text_is_refused() {
        use std::os::windows::ffi::OsStringExt;
        let half = std::ffi::OsString::from_wide(&[0x43, 0x3A, 0x5C, 0xD83C]);
        assert!(title_path(Path::new(&half), false).is_err());
    }

    #[test]
    fn only_the_two_drives_of_the_host_get_another_path() {
        let of = |path: &str, every| {
            let path = title_path(Path::new(path), every);
            path.map(|p| p.into_string().unwrap())
        };
        for letter in ('A'..='Z').chain('a'..='z') {
            for rest in [r"\Games\Zoë\a.ztyp", "/games/a.ztyp"] {
                let path = format!("{letter}:{rest}");
                let other = format!(r"\\.\{path}");
                let hidden = "GTgt".contains(letter);
                let wanted = if hidden { &other } else { &path };
                assert_eq!(of(&path, false).as_ref(), Ok(wanted));
                assert_eq!(of(&path, true).as_ref(), Ok(&other));
            }
        }
        // No drive in front, so it stays in a test too.
        for path in [
            r"\\server\share\a.ztyp",
            r"\\?\C:\a.ztyp",
            r"\\.\G:\a.ztyp",
            r"Games\G:\a.ztyp",
            r"1:\a.ztyp",
            r"ü:\a.ztyp",
            "",
        ] {
            assert_eq!(of(path, false), Ok(path.into()));
            assert_eq!(of(path, true), Ok(path.into()));
        }
        // What stands in front counts.
        let long = |letter: char, n: usize| format!(r"{letter}:\{}", "a".repeat(n - 3));
        assert!(of(&long('C', 255), false).is_ok());
        assert!(of(&long('G', 251), false).is_ok());
        assert!(of(&long('G', 252), false).is_err());
    }

    /// Windows opens the same file with it, also after what the title does.
    #[cfg(windows)]
    #[test]
    fn the_other_path_is_the_same_file() {
        let top = Folder::new("device");
        for folder in FOLDERS {
            let file = top.0.join(format!("{folder}.ztyp"));
            std::fs::write(&file, folder).unwrap();
            let path = title_path(&file, true).unwrap();
            assert!(path.to_str().unwrap().starts_with(r"\\.\"));
            let (opened, _) = as_the_title(&path);
            assert!(opened.starts_with(r"\\.\"), "{opened}");
            assert_eq!(std::fs::read(&opened).unwrap(), folder.as_bytes());
        }
    }

    fn run(wrong: Break) -> (World, Stand) {
        let dir = Folder::new(&format!("{wrong:?}"));
        let world = World::new(wrong, &dir.0);
        let mut scene = Stand {
            wrong,
            props: Vec::new(),
            made: 0,
            asked: 0,
            settled: None,
        };
        let mut trial = Trial::begin(&world, IMAGE, &made_up()).unwrap().unwrap();
        for now in (0..120_000).step_by(100) {
            if wrong != Break::NoFrame {
                world.thread.set(2);
                trial.load(&world, &world);
                world.thread.set(1);
            }
            if wrong == Break::Restless {
                world.word(IMAGE + TYPES + 0x48, 300 + now as u32 / 9_000);
            }
            if world.calls.borrow().is_empty() {
                assert!(!matches!(trial.step, Step::Mount | Step::Loading));
            }
            trial.script(&world, &mut scene, now);
            if trial.step == Step::Over {
                assert!(scene.asked <= 15, "asked again after it was so");
                return (world, scene);
            }
        }
        panic!("the trial never ends");
    }

    #[test]
    fn all_steps_pass_in_their_order_in_the_frame_step() {
        let (world, scene) = run(Break::Nothing);
        let lines = world.lines.borrow();
        let starts: Vec<_> = lines
            .iter()
            .map(|l| l.split([':', ' ']).next().unwrap())
            .collect();
        assert_eq!(
            starts,
            [
                "load", "load", "A0", "A1", "A1", "A2", "A3", "A3", "A4", "A5", "A6", "A7", "A8",
                "A9", "test"
            ],
            "{lines:#?}"
        );
        assert!(lines[3].contains("on thread 2, Some(Names { files: 300, names: 290,"));
        assert!(lines[5].contains("Names { files: 301, names: 291,"));
        assert!(lines[6].ends_with("on thread 2"));
        assert!(
            lines[12].ends_with("Both stay for the picture, 29 s"),
            "{lines:#?}"
        );
        assert!(lines[13].starts_with("A9 passed: 0 objects left, rays down meet"));
        assert_eq!(*world.calls.borrow(), ["register", "mount"]);
        assert_eq!(scene.made, 2);
        assert!(scene.props.is_empty(), "both sheets are taken away");
        assert_eq!(scene.settled, Some(vec![[1, 9], [2, 9]]));
    }

    #[test]
    fn it_waits_until_no_type_file_has_come_for_a_while() {
        let dir = Folder::new("waits");
        let world = World::new(Break::Nothing, &dir.0);
        let mut scene = Stand {
            wrong: Break::Nothing,
            props: Vec::new(),
            made: 0,
            asked: 0,
            settled: None,
        };
        let mut trial = Trial::begin(&world, IMAGE, &made_up()).unwrap().unwrap();
        // The last file comes between A0 and the title's next frame step.
        let mut last = 0;
        for now in (0..60_000).step_by(100) {
            trial.script(&world, &mut scene, now);
            if trial.step == Step::Register && last == 0 {
                world.word(IMAGE + TYPES + 0xA0, 280);
                last = now;
            }
            trial.load(&world, &world);
            if !world.calls.borrow().is_empty() {
                assert!(
                    (last + QUIET..last + QUIET + 300).contains(&now),
                    "{last} {now}"
                );
                return;
            }
        }
        panic!("never registered");
    }

    #[test]
    fn both_sheets_are_in_the_picture_of_the_hall() {
        // The camera of the survey in the drawing: 1.65 m over the floor, 1.2 m
        // behind the entrance, 0.9 degrees down. 854 is its focal length in
        // pixels of the picture of 1280 x 720, measured in the second run's.
        let v = PLASTER.complete().unwrap();
        let on_screen = |[x, y, z]: [f32; 3]| {
            let (deep, up) = (y - 1.2, z - 1.65);
            let [x, y] = [640. + 854. * x / deep, 360. - 854. * (up / deep + 0.0158)];
            assert!((0. ..1280.).contains(&x) && (0. ..720.).contains(&y));
            [x, y]
        };
        let [stock, ours] = PLACES.map(|[x, y, z]| {
            let corner = |i: usize, j: usize| {
                on_screen([
                    x + [v.min[0], v.max[0]][i],
                    y + [v.min[1], v.max[1]][j],
                    z + v.max[2],
                ])
            };
            [corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)]
        });
        // Each at least 200 pixels wide and 50 high, and well apart.
        for s in [stock, ours] {
            assert!(s[1][0] - s[0][0] > 200. && s[0][1] - s[2][1] > 50., "{s:?}");
        }
        assert!(ours[2][0] - stock[3][0] > 150.);
    }

    #[test]
    fn the_first_failed_step_ends_the_test() {
        for (wrong, step, calls) in [
            (Break::NoStock, "A0", 0),
            (Break::OtherStock, "A0", 0),
            (Break::OtherKey, "A0", 0),
            (Break::NameTaken, "A1", 0),
            (Break::NotRegistered, "A1", 1),
            (Break::OtherIndex, "A2", 1),
            (Break::NoResource, "A2", 1),
            (Break::NotLoaded, "A3", 2),
            (Break::NoArchetype, "A4", 2),
            (Break::OtherArchetype, "A4", 2),
            (Break::OtherAsset, "A5", 2),
            (Break::NotAnObject, "A6", 2),
            (Break::NotMade, "A7", 2),
            (Break::OtherSize, "A8", 2),
            (Break::NoCollision, "A8", 2),
            (Break::Restless, "A0", 0),
            (Break::TasksRun, "A1", 0),
            (Break::ScriptsRun, "A1", 0),
            (Break::TwoThreads, "A1", 0),
            (Break::Full, "A1", 0),
            (Break::AnotherWriter, "A2", 1),
            (Break::NotRemoved, "A9", 2),
            (Break::StillSolid, "A9", 2),
        ] {
            let (world, scene) = run(wrong);
            let lines = world.lines.borrow();
            let last = lines.last().unwrap();
            assert!(
                last.starts_with(&format!("{step} FAILED")) && last.ends_with("; stopped"),
                "{wrong:?}: {lines:#?}"
            );
            assert_eq!(world.calls.borrow().len(), calls, "{wrong:?}");
            assert_eq!(lines.iter().filter(|l| l.contains("FAILED")).count(), 1);
            assert_eq!(scene.props.is_empty(), wrong != Break::NotRemoved);
            let left = matches!(wrong, Break::NotRemoved | Break::StillSolid);
            assert_eq!(scene.settled.is_none(), left, "{wrong:?}");
            // Every object that stood is taken out of the survey's count.
            let counted = scene.settled.clone().unwrap_or_default();
            let made = match wrong {
                Break::Restless | Break::NoStock => 0,
                Break::NotRemoved | Break::StillSolid => 0,
                Break::OtherSize | Break::NoCollision => 2,
                _ => 1,
            };
            assert_eq!(
                counted.iter().filter(|e| e[0] != 0).count(),
                made,
                "{wrong:?}"
            );
        }
        let (world, _) = run(Break::NoFrame);
        assert!(world.calls.borrow().is_empty());
        assert!(world.lines.borrow().last().unwrap().contains("did not run"));
    }

    #[test]
    fn it_refuses_before_any_file_while_something_is_not_measured() {
        let dir = Folder::new("refuses");
        let world = World::new(Break::Nothing, &dir.0);
        let e = Trial::begin(&world, IMAGE, &unmeasured()).unwrap().err();
        assert!(e.unwrap().starts_with("not measured: keys (M11), flags"));
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0);
        assert!(world.lines.borrow().is_empty());
        // The sheet itself is measured since the first run.
        assert!(Trial::begin(&world, IMAGE, &PLASTER).unwrap().is_ok());
        assert!(world.lines.borrow()[0].contains(" 1392 bytes in "));
        assert_eq!(
            world.lines.borrow()[1],
            "load: the check lets the file through, Passed { version: 1, pieces: [560], pointers: B, ids: 3, models: 1 }"
        );
    }

    /// The file is good at the start and bad when its turn comes: neither of
    /// the title's functions may be called with it.
    #[test]
    fn a_file_that_does_not_pass_never_gets_to_the_title() {
        for (name, before, step) in [
            ("bad-1", Step::Register, "A1"),
            ("bad-3", Step::Mount, "A3"),
        ] {
            let dir = Folder::new(name);
            let world = World::new(Break::Nothing, &dir.0);
            let mut scene = Stand {
                wrong: Break::Nothing,
                props: Vec::new(),
                made: 0,
                asked: 0,
                settled: None,
            };
            let mut trial = Trial::begin(&world, IMAGE, &made_up()).unwrap().unwrap();
            let path = trial.path.to_str().unwrap().to_owned();
            let mut bytes = std::fs::read(&path).unwrap();
            // As the file of the first test, which stopped the game.
            (bytes[4], bytes[12]) = (0, 0);
            let mut calls = 0;
            for now in (0..60_000).step_by(100) {
                if trial.step == before {
                    std::fs::write(&path, &bytes).unwrap();
                    calls = world.calls.borrow().len();
                }
                trial.load(&world, &world);
                trial.script(&world, &mut scene, now);
                if trial.step == Step::Over {
                    break;
                }
            }
            assert_eq!(trial.step, Step::Over);
            let lines = world.lines.borrow();
            let last = lines.last().unwrap();
            assert!(
                last.starts_with(&format!(
                    "{step} FAILED: the title does not get the file: version 0: "
                )) && last.ends_with("stops at 4DA6315; stopped"),
                "{lines:#?}"
            );
            assert_eq!(world.calls.borrow().len(), calls);
            assert_eq!(calls, usize::from(before == Step::Mount));
            assert!(scene.props.is_empty());
        }
    }

    #[test]
    fn it_needs_both_variables_the_build_and_the_folder() {
        let dir = Folder::new("needs");
        let begin = |change: fn(&mut World)| {
            let mut w = World::new(Break::Nothing, &dir.0);
            change(&mut w);
            Trial::begin(&w, IMAGE, &made_up()).map(|r| r.err().unwrap())
        };
        let e = begin(|w| w.vars[0].1 = "load+measure".into()).unwrap();
        assert!(e.contains("a run of its own"));
        assert_eq!(begin(|w| w.vars[0].1 = "measure".into()), None);
        assert_eq!(begin(|w| w.vars[0].1 = "LOAD".into()), None);
        assert_eq!(begin(|w| w.vars[1].1 = "0".into()), None);
        assert_eq!(begin(|w| w.vars.clear()), None);
        let e = begin(|w| w.word(IMAGE + 0x108, 1)).unwrap();
        assert!(e.contains("another build"));
        assert!(begin(|w| w.vars.truncate(2)).unwrap().contains("not set"));
        // A player's own data folder is refused, even with both variables set.
        let player = dir.0.with_file_name("player");
        std::fs::create_dir(&player).unwrap();
        for bad in [
            "",
            "larp-data/vk-test",
            "C:/no/such/larp-data/vk-here",
            player.to_str().unwrap(),
            dir.0.parent().unwrap().to_str().unwrap(),
        ] {
            let mut w = World::new(Break::Nothing, &dir.0);
            w.vars[2].1 = bad.into();
            let e = Trial::begin(&w, IMAGE, &made_up()).unwrap().err().unwrap();
            assert!(e.contains("is no test copy's folder"), "{e}");
        }
        for unused in [&dir.0, &player] {
            assert_eq!(std::fs::read_dir(unused).unwrap().count(), 0);
        }
    }

    #[test]
    fn a_file_left_behind_is_replaced_and_nothing_else_is_touched() {
        let dir = Folder::new("left");
        let other = dir.0.join(FOLDER).join("other.txt");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, "stays").unwrap();
        let first = put_file(&dir.0, "pm_test_a.ztyp", b"a longer first content").unwrap();
        let second = put_file(&dir.0, "pm_test_a.ztyp", b"second").unwrap();
        assert_eq!(first, second);
        assert_eq!(std::fs::read(&second).unwrap(), b"second");
        assert_eq!(std::fs::read(&other).unwrap(), b"stays");
    }

    #[test]
    fn the_real_entry_points_do_nothing_by_default() {
        install(IMAGE);
        assert!(!ON.load(Ordering::Acquire));
        on_frame();
        assert!(TRIAL.lock().unwrap().is_none());
    }
}
