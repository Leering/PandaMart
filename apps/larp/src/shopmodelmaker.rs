//! Makes the floors of a drawn house models of ours and lets the title know
//! them. shopmansionfiles.rs calls it and writes the files. shophouse.rs decides
//! what comes after an `Err` from here: another try, or a house without models.
//!
//! On, unless `drawn_home_whole_floors` in pandamart.ini is 0. In a test run
//! (`LARP_TEST_DND=1`) `PANDAMART_ONE_MODEL` wins over that line: `house` turns
//! it on and any other word turns it off. The first line in the log says what
//! the session builds of, and why.
//!
//! Two threads work here. The mod's script thread asks (`ready`, `room`,
//! `known`), and the title's main thread makes the two calls into the title,
//! one in each frame at most, in front of its frame step. shopmodeltrial.rs
//! says why there. A file which nobody asks for any more is not handed over.
//!
//! The title stops the game if one of its tables of files is full (0x2226D47,
//! 0x6DA397, 0x55AA769). So `room` counts the free places before the first
//! file of each house. It never guesses: a count that cannot be read, or that
//! cannot be true, is an `Err` too. For all other crashes there is the file of
//! shopmodelguard.rs.

use std::ffi::CString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use super::super::mansiontrial::files::{self, Packer};
use super::super::mansiontrial::models::{Fail, Passes};
use super::guard::Guard;
use super::looks::{self, Looks, SHEETS};
use super::mesh::{Look, Storey};
use super::trial::{
    Checked, Loader, TYPES, Watch, archetype, busy, model_file, not_ours, register, title_path,
    type_file,
};
use super::{
    Block, DRAWABLES, FRAME, FRAME_END, Host, IMAGE_SIZE, Memory, STAMP, Title, asked, guard, hits,
    mm3, rays, stock,
};
use crate::modaddr::{Addr, vise};
use crate::shopconfig;

/// All houses of a session together take at most one in so many of the places
/// that were free at our first look.
///
/// THIS AND `RESERVE` ARE CHOSEN, NOT MEASURED. The title gives no place back
/// that we know of. In our runs it registered no file after its start, but
/// these were a few minutes long. Nobody has counted what comes later in the
/// story. So half stays for the title.
const SHARE: u32 = 2;
/// So many places always stay free. It only counts if there were fewer than
/// 1,000 at our first look: then the title itself is close to its limit, and
/// half of the rest could be too few for it. Chosen, see `SHARE`.
const RESERVE: u32 = 500;
/// The title's numbers for its files have 22 bits (0x2226D6D).
const MOST: u32 = 1 << 22;
/// How long until a stock model that is not there is asked for again (ms).
const AGAIN: u64 = 1_000;
/// How often the log gets the free places anyway (ms), so that its last lines
/// have them at the end of a run.
const COUNT: u64 = 60_000;
/// How long the title may take from the last of the three calls until it has
/// the model (ms). In 30 runs with 44 houses it took 1.5 s at most.
const TAKES: u64 = 10_000;
/// How long after a new object of ours the ray tracing is asked for it (ms).
const RAYS: u64 = 10_000;
/// REQUEST_MODEL (model). Holds it for the script that asks, until that ends.
const REQUEST_MODEL: Addr = vise::STREAMING::REQUEST_MODEL;
const STORES: [usize; 2] = [DRAWABLES, TYPES];

/// What needs the natives. Only ever on the mod's script thread.
pub(super) trait Natives {
    fn ask(&self, model: u64);
    /// Whether the title knows the model, and knows it as an object.
    fn known(&self, model: u64) -> [bool; 2];
}

/// The free places of a store, for its files and for their names.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Free([u32; 2]);

impl Free {
    fn least(self) -> u32 {
        self.0[0].min(self.0[1])
    }
}

/// Counts a chain of free entries of `size` bytes, each with the number of the
/// next one at `next`. `used` entries are in use. None if it cannot be read,
/// or cannot be true: the numbers of all entries go from 0 up.
fn chain(
    memory: &Memory<impl Host>,
    [data, size, next]: [usize; 3],
    [first, end, used]: [u32; 3],
) -> Option<u32> {
    let mut page: Option<(usize, Block)> = None;
    let (mut at, mut count, mut highest) = (first, 0, 0);
    while at != end {
        (count, highest) = (count + 1, at.max(highest));
        if at >= MOST || count >= MOST {
            return None;
        }
        let to = data + at as usize * size + next;
        let start = to & !0xFFF;
        if page.as_ref().is_none_or(|p| p.0 != start) {
            page = memory.block(start, 0, 0x1000).map(|b| (start, b));
        }
        at = match &page {
            Some((start, page)) => page.word(to - start),
            // The end of the table is no whole page.
            None => memory.block(to, 0, 4)?.word(0),
        };
    }
    (count == 0 || highest < used.checked_add(count)?).then_some(count)
}

/// The free places of a store of files (0x2226CA0, 0x6DA2F0), and of its names
/// (0x55AAA90, 0x55AA720).
fn free(memory: &Memory<impl Host>, store: usize) -> Result<Free, String> {
    let head = || memory.block(memory.image, store, 0xA8);
    let names = if store == TYPES { [12, 8] } else { [16, 12] };
    // The title may register a file while we count.
    for _ in 0..3 {
        let Some(s) = head() else { break };
        let size = s.word(0x40) as usize;
        if s.pointer(0x38) == 0 || s.pointer(0x80) == 0 || !(8..=0x1000).contains(&size) {
            break;
        }
        let places = [
            chain(
                memory,
                [s.pointer(0x38), size, 0],
                [s.word(0x58), u32::MAX - 1, s.word(0x48)],
            ),
            chain(
                memory,
                [s.pointer(0x80), names[0], names[1]],
                [s.word(0x9C), u32::MAX, s.word(0xA0)],
            ),
        ];
        let same = head().is_some_and(|b| b.0 == s.0);
        if let ([Some(files), Some(names)], true) = (places, same) {
            return Ok(Free([files, names]));
        }
    }
    Err("the free places of the title cannot be counted".into())
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// To register the model file, the type file, and to ask for the latter.
    Model,
    Types,
    Mount,
    /// Until the title has it.
    Loading,
    Known,
    Failed(String),
}

/// One floor that the title has heard of, or is to hear of.
struct Own {
    name: String,
    /// The model file and the type file, and their slots.
    paths: [CString; 2],
    slots: [u32; 2],
    step: Step,
    /// When it was first asked for in the step `Loading`.
    since: Option<u64>,
    /// Somebody has asked for it since the last call into the title.
    wanted: bool,
    /// The log has said how the title draws it.
    seen: bool,
}

pub(super) struct Maker {
    image: usize,
    /// A break in the passes does not count for `TAKES`.
    passes: Passes,
    time: u64,
    /// Of the model files and of the type files.
    watches: [Watch; 2],
    /// When the stock models were last asked for.
    asked: Option<u64>,
    /// Read once.
    looks: Option<Result<Arc<Looks>, String>>,
    /// The free places of both stores at our first look.
    first: Option<[Free; 2]>,
    /// How many new models may still come of those that `room` let through.
    granted: u32,
    /// When the log last had the free places.
    said: Option<u64>,
    /// When to look for our models in the ray tracing.
    rays: Option<u64>,
    models: Vec<Own>,
}

impl Maker {
    /// `Err` beside a loading test, and for a title that we do not know.
    fn begin(host: &impl Host, image: usize) -> Result<Self, String> {
        let tests = ["measure", "load", "box", "floor"];
        if tests.iter().any(|t| asked(host, t)) {
            return Err("the loading tests need runs of their own".into());
        }
        let build = Memory { host, image }.build();
        if build != Some((STAMP, IMAGE_SIZE)) {
            return Err(format!("another build of the title: {build:X?}"));
        }
        Ok(Self {
            image,
            passes: Passes::default(),
            time: 0,
            watches: STORES.map(Watch::new),
            asked: None,
            looks: None,
            first: None,
            granted: 0,
            said: None,
            rays: None,
            models: Vec::new(),
        })
    }

    /// Whether `pack` can work. Once a pass while a house of ours stands or is
    /// wanted: it also keeps the stock models loaded and watches the title. No
    /// run has shown a model of ours without the stock ones whose pictures it
    /// has.
    fn ready(&mut self, host: &impl Host, natives: &impl Natives, now: u64) -> Result<bool, Fail> {
        self.time = self.passes.on(now);
        let memory = Memory {
            host,
            image: self.image,
        };
        for watch in &mut self.watches {
            watch.look(&memory, now);
        }
        let missing: Vec<_> = Looks::wanted()
            .map(|w| mm3(w.1))
            .filter(|key| stock::drawable(&memory, *key).is_err())
            .collect();
        if !missing.is_empty() && self.asked.is_none_or(|t| now >= t + AGAIN) {
            self.asked = Some(now);
            missing.iter().for_each(|key| natives.ask(*key));
        }
        if self.looks.is_none() {
            if !missing.is_empty() {
                return Ok(false);
            }
            self.looks = Some(self.read(host).map(Arc::new));
        }
        self.report(host, now);
        // They are read once, so a fault in them stays.
        match &self.looks {
            Some(Err(why)) => Err(Fail::Always(why.clone())),
            looks => Ok(looks.is_some()),
        }
    }

    fn read(&self, host: &impl Host) -> Result<Looks, String> {
        let memory = Memory {
            host,
            image: self.image,
        };
        let began = Instant::now();
        let (looks, names): (Vec<_>, Vec<_>) = Looks::wanted().unzip();
        let found = looks::read(&memory, &names, |l| host.note(&format!("house: {l}")));
        let looks = Looks::of(looks.into_iter().zip(found));
        host.note(&format!(
            "house: read {} stock models in {} ms",
            names.len(),
            began.elapsed().as_millis()
        ));
        let whole = looks.check();
        for line in looks.lines() {
            let line = format!("house: {line}");
            // They say what is missing.
            match whole {
                Ok(()) => host.note(&line),
                Err(_) => host.say(&line),
            }
        }
        whole.map(|()| looks)
    }

    /// The lines of the log that come by themselves: the free places, how the
    /// title draws each new model, and whether the ray tracing has them. A
    /// player's log only has a model that the title draws in a wrong way.
    fn report(&mut self, host: &impl Host, now: u64) {
        let memory = Memory {
            host,
            image: self.image,
        };
        // Without this count `room` makes the first one, before any model of ours.
        if host.tested() && self.said.is_none_or(|t| now >= t + COUNT) {
            self.said = Some(now);
            host.say(&match self.places(&memory) {
                Ok(places) => format!("house: free places {}", self.line(places)),
                Err(why) => format!("house: FAILED: {why}"),
            });
        }
        for m in self
            .models
            .iter_mut()
            .filter(|m| m.step == Step::Known && !m.seen)
        {
            let key = mm3(&m.name);
            if stock::drawable(&memory, key).is_err() {
                continue;
            }
            m.seen = true;
            self.rays = host.tested().then_some(now + RAYS);
            let (name, passes) = (&m.name, stock::passes(&memory, key));
            match stock::placed(&memory, key) {
                Ok(line) => host.note(&format!(
                    "house: {name} is loaded: passes {passes:X?}; {line}"
                )),
                Err(line) => host.say(&format!("house: {name} FAILED: passes {passes:X?}; {line}")),
            }
        }
        if self.rays.is_some_and(|t| now >= t) {
            self.rays = None;
            // The control: a stock model of garage doors. If the title has no
            // record of it, the others get no verdict.
            let doors = [Look::Plaster, Look::Timber].map(|l| mm3(SHEETS[l as usize]));
            let there = |key: &u64| stock::drawable(&memory, *key).is_ok();
            let mut all = vec![("garage doors", doors[usize::from(!there(&doors[0]))])];
            let own = self.models.iter().filter(|m| m.seen);
            all.extend(own.map(|m| (&*m.name, mm3(&m.name))));
            for line in rays::lines(&memory, &all) {
                host.say(&format!("house: {line}"));
            }
            if hits::wanted(host) {
                let sheets: Vec<_> = Looks::wanted().map(|(_, name)| (name, mm3(name))).collect();
                for line in hits::lines(&memory, &sheets, &all) {
                    host.say(&format!("house: {line}"));
                }
            }
        }
    }

    /// The free places of both stores. The first ones are kept.
    fn places(&mut self, memory: &Memory<impl Host>) -> Result<[Free; 2], String> {
        let [models, types] = STORES.map(|s| free(memory, s));
        let both = [models?, types?];
        self.first.get_or_insert(both);
        Ok(both)
    }

    fn line(&self, [models, types]: [Free; 2]) -> String {
        format!(
            "for model files {}, their names {}, for type files {}, their names {}; {} models of ours",
            models.0[0],
            models.0[1],
            types.0[0],
            types.0[1],
            self.models.len()
        )
    }

    /// Whether so many new models may come, each with one file in each store.
    /// Before the first `known` of a house.
    fn room(&mut self, host: &impl Host, new: usize) -> Result<(), Fail> {
        self.granted = 0;
        let memory = Memory {
            host,
            image: self.image,
        };
        let now = self.places(&memory)?;
        let first = self.first.unwrap_or(now);
        let new = u32::try_from(new).map_err(|e| e.to_string())?;
        // Those that failed may have taken a place too.
        let ours = self.models.len() as u32;
        // And those without one yet will.
        let at = |step| self.models.iter().filter(|m| m.step == step).count() as u32;
        let waiting = [at(Step::Model), at(Step::Model) + at(Step::Types)];
        let line = format!("{new} new models, free places {}", self.line(now));
        for i in 0..2 {
            let share = first[i].least() / SHARE;
            let left = now[i].least().checked_sub(waiting[i] + new);
            if ours + new > share || left.is_none_or(|left| left < RESERVE) {
                return Err(Fail::Always(format!(
                    "no room in the title: {line}; we take at most {share}, and {RESERVE} stay free"
                )));
            }
        }
        self.granted = new;
        host.note(&format!("house: room for {line}"));
        Ok(())
    }

    /// Whether the title has the model. The first call hands its files over,
    /// and they go on only while somebody asks.
    fn known(
        &mut self,
        host: &impl Host,
        natives: &impl Natives,
        name: &str,
        files: [&Path; 2],
    ) -> Result<bool, String> {
        let memory = Memory {
            host,
            image: self.image,
        };
        let at = match self.models.iter().position(|m| m.name == name) {
            Some(at) => at,
            None => {
                if self.granted == 0 {
                    return Err(format!("nobody has asked for room for {name}"));
                }
                // The title finds a file by its name.
                for (file, end) in files.iter().zip(["zdr", "ztyp"]) {
                    if file.file_name().and_then(|n| n.to_str()) != Some(&format!("{name}.{end}")) {
                        return Err(format!("{} is not of {name}", file.display()));
                    }
                }
                // There is no drive `G:` or `T:` in our runs, so one of them can
                // try their kind of path with the drive that it has.
                let every =
                    host.tested() && host.var("LARP_HOUSE_PATH").as_deref() == Some("device");
                let paths = [title_path(files[0], every)?, title_path(files[1], every)?];
                for path in &paths {
                    let path = path.to_string_lossy();
                    host.note(&format!("house: the title gets the path {path}"));
                }
                self.granted -= 1;
                self.models.push(Own {
                    name: name.to_owned(),
                    paths,
                    slots: [0; 2],
                    step: Step::Model,
                    since: None,
                    wanted: false,
                    seen: false,
                });
                self.models.len() - 1
            }
        };
        let time = self.time;
        let m = &mut self.models[at];
        m.wanted = true;
        let key = mm3(name);
        match &m.step {
            Step::Failed(why) => return Err(why.clone()),
            Step::Known if memory.archetype_slot(key).is_some() => return Ok(true),
            Step::Known => return Err(format!("the title has lost {name}")),
            Step::Loading => {}
            Step::Model | Step::Types | Step::Mount => return Ok(false),
        }
        let loaded = memory.object(TYPES, m.slots[1]).is_some();
        let Some(a) = archetype(&memory, key).filter(|_| loaded) else {
            if time < *m.since.get_or_insert(time) + TAKES {
                return Ok(false);
            }
            let why = format!("the title does not have it after {} s", TAKES / 1_000);
            host.say(&format!("house: {name} FAILED: {why}"));
            m.step = Step::Failed(why.clone());
            return Err(why);
        };
        let why = not_ours(&memory, name, m.slots[0], &a).or_else(|| {
            let known = natives.known(key);
            (known != [true; 2]).then(|| format!("in the image, an object: {known:?}"))
        });
        if let Some(why) = why {
            host.say(&format!("house: {name} FAILED: {why}"));
            m.step = Step::Failed(why.clone());
            return Err(why);
        }
        m.step = Step::Known;
        host.note(&format!("house: the title knows {name}"));
        // The free places after it.
        self.said = None;
        Ok(true)
    }

    /// The calls that change something in the title. Only from its frame step.
    fn load(&mut self, host: &impl Host, loader: &impl Loader) {
        let memory = Memory {
            host,
            image: self.image,
        };
        let next =
            |m: &&mut Own| m.wanted && matches!(m.step, Step::Model | Step::Types | Step::Mount);
        let Some(m) = self.models.iter_mut().find(next) else {
            return;
        };
        // Later then. It is no fault of the model.
        if m.step != Step::Mount && busy(&memory).is_some() {
            return;
        }
        m.wanted = false;
        let kind = usize::from(m.step != Step::Model);
        let done = if m.step == Step::Mount {
            Checked::look(&m.paths[1]).map(|(file, _)| {
                loader.mount(self.image, &file);
                Step::Loading
            })
        } else if !self.watches[kind].still(&memory) {
            return;
        } else {
            let key = mm3(&m.name);
            let find = || match kind {
                0 => model_file(&memory, key),
                _ => type_file(&memory, &m.name),
            };
            let label = format!("house: {}.{}", m.name, ["zdr", "ztyp"][kind]);
            let watch = &mut self.watches[kind];
            register(&memory, loader, watch, &m.paths[kind], [&label; 2], find)
                .map(|slot| {
                    m.slots[kind] = slot;
                    [Step::Types, Step::Mount][kind].clone()
                })
                .map_err(|e| e.1)
        };
        m.step = done.unwrap_or_else(|why| {
            host.say(&format!("house: {} FAILED: {why}", m.name));
            Step::Failed(why)
        });
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static MAKER: Mutex<Option<Maker>> = Mutex::new(None);

fn held() -> MutexGuard<'static, Option<Maker>> {
    MAKER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the floors of a drawn house are to be models, and who says so.
/// `setting` is the line in pandamart.ini. Without `LARP_TEST_DND` the other
/// variable does nothing, so that no player gets into a test.
fn wanted(host: &impl Host, setting: bool) -> (bool, &'static str) {
    let switch = host.var("PANDAMART_ONE_MODEL").filter(|v| !v.is_empty());
    match switch.filter(|_| host.tested()) {
        Some(_) => (asked(host, "house"), "switch"),
        None if setting => (true, "default"),
        None => (false, "settings"),
    }
}

/// `folder` is that of the mod's own saves, where the guard has its file. The
/// scripts of our runs look for the line "house kind". There is one in each
/// session, before any save is loaded.
fn start(
    host: &impl Host,
    image: usize,
    setting: bool,
    folder: Option<&Path>,
) -> Option<(Maker, Guard)> {
    let kind = |models: bool, who: &str| {
        let kind = if models { "models" } else { "parts" };
        host.say(&format!("house kind: {kind} ({who})"));
    };
    let (models, who) = wanted(host, setting);
    if !models {
        kind(false, who);
        return None;
    }
    let maker = match Maker::begin(host, image) {
        Ok(maker) => maker,
        Err(why) => {
            kind(false, "refused");
            host.say(&format!("house: refused, {why}"));
            return None;
        }
    };
    // Here as well as before the first house, so that the line below is true.
    if let Some(Err(why)) = folder.map(files::folder) {
        kind(false, "refused");
        host.say(&format!("house: refused, {why}"));
        return None;
    }
    let Some(folder) = folder else {
        kind(false, "guard");
        host.say(
            "house: there is no folder for the guard, so every house is built of single parts",
        );
        return None;
    };
    let (guard, found) = Guard::open(folder, guard::build(host, image));
    if let Err(e) = host.hook(image + FRAME, image + FRAME_END) {
        kind(false, "refused");
        host.say(&format!("house: refused, the title's frame step: {e}"));
        return None;
    }
    kind(true, who);
    host.say("house: on, each floor of a drawn house is one model");
    found
        .into_iter()
        .for_each(|line| host.say(&format!("house: {line}")));
    Some((maker, guard))
}

/// Once, with the title mapped at `image`.
pub(super) fn install(image: usize) {
    let setting = shopconfig::int(shopconfig::K::HOUSE_FLOORS) != 0;
    let folder = larp_hle::modules::xgamesave::mod_folder();
    if let Some((maker, guard)) = start(&Title, image, setting, folder.as_deref()) {
        *held() = Some(maker);
        guard::install(guard);
        ON.store(true, Ordering::Release);
    }
}

/// In front of the title's frame step. Never waits.
pub(super) fn on_frame() {
    if !on() {
        return;
    }
    guard::on_frame();
    if let Ok(mut held) = MAKER.try_lock()
        && let Some(maker) = held.as_mut()
    {
        maker.load(&Title, &Title);
    }
}

struct Script(usize);

impl Natives for Script {
    fn ask(&self, model: u64) {
        // SAFETY: only `Handle` makes one, in the two calls that come on the
        // mod's script thread inside a native call. It takes a model key.
        unsafe { super::super::call(self.0 + REQUEST_MODEL, &[model]) };
    }
    fn known(&self, model: u64) -> [bool; 2] {
        use super::super::{IS_MODEL_AN_OBJECT, IS_MODEL_IN_CDIMAGE, call};
        // SAFETY: as above.
        [IS_MODEL_IN_CDIMAGE, IS_MODEL_AN_OBJECT]
            .map(|native| unsafe { call(self.0 + native, &[model])[0] & 0xFF != 0 })
    }
}

/// The one maker of this session.
struct Handle;

/// Whether the floors of the houses of this session are models of ours.
pub(in super::super) fn on() -> bool {
    ON.load(Ordering::Acquire)
}

/// What makes the floors of a house models of ours. None if `start` has decided
/// for single parts.
pub(in super::super) fn packer() -> Option<Box<dyn Packer>> {
    on().then(|| Box::new(Handle) as _)
}

fn with<T>(work: impl FnOnce(&mut Maker) -> Result<T, Fail>) -> Result<T, Fail> {
    match held().as_mut() {
        Some(maker) => work(maker),
        None => Err(Fail::Always("there is no maker of models".into())),
    }
}

fn read_looks() -> Result<Arc<Looks>, Fail> {
    with(|m| match &m.looks {
        Some(looks) => looks.clone().map_err(Fail::Always),
        None => Err("the materials are not read yet".into()),
    })
}

impl Packer for Handle {
    fn ready(&self) -> Result<bool, Fail> {
        with(|m| m.ready(&Title, &Script(m.image), crate::shop::now_ms()))
    }

    fn version(&self) -> u64 {
        read_looks().map_or(0, |l| l.version())
    }

    fn pack(&self, name: &str, floor: &Storey) -> Result<[Vec<u8>; 2], Fail> {
        // The title's frame step does not wait for this.
        let packed = read_looks()?.pack(name, floor);
        let (files, drawn) = packed.map_err(Fail::Always)?;
        Title.note(&format!(
            "house: packed {name}: {} parts, {} materials, {} vertices, {} boxes, {} and {} bytes",
            drawn.parts.len(),
            drawn.materials.len(),
            floor
                .meshes
                .iter()
                .map(|m| m.1.vertices.len())
                .sum::<usize>(),
            drawn.solids.len(),
            files[0].len(),
            files[1].len()
        ));
        Ok(files)
    }

    fn begin(&self) -> Result<(), Fail> {
        guard::begin()
    }

    fn room(&self, models: usize) -> Result<(), Fail> {
        with(|m| m.room(&Title, models))
    }

    fn known(&self, name: &str, files: [&Path; 2]) -> Result<bool, Fail> {
        // It has gone if the player left between the plan and this call.
        guard::begin()?;
        with(|m| Ok(m.known(&Title, &Script(m.image), name, files)?))
    }

    fn pass(&self, floors: Option<bool>, loaded: bool, now: u64) -> Result<(), Fail> {
        guard::pass(floors, loaded, now)
    }

    fn dare(&self) {
        guard::dare();
    }
}

#[cfg(test)]
mod tests {
    use super::super::floor::storey;
    use super::super::own::tests::{Break, World};
    use super::super::stock::tests::IMAGE;
    use super::super::trial::QUIET;
    use super::super::trial::tests::{FOLDERS, Folder};
    use super::*;
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicU32;

    struct Script<'a> {
        asked: RefCell<Vec<u64>>,
        world: &'a World,
    }

    impl Natives for Script<'_> {
        fn ask(&self, model: u64) {
            self.asked.borrow_mut().push(model);
        }
        fn known(&self, _: u64) -> [bool; 2] {
            [true, self.world.wrong != Break::NotAnObject]
        }
    }

    /// A session of the made-up title, with files of two floors.
    struct Session<'a> {
        world: &'a World,
        script: Script<'a>,
        maker: Maker,
        now: u64,
        files: Vec<(String, [PathBuf; 2])>,
    }

    impl<'a> Session<'a> {
        fn new(world: &'a World) -> Self {
            Self {
                world,
                script: Script {
                    asked: RefCell::default(),
                    world,
                },
                maker: Maker::begin(world, IMAGE).unwrap(),
                now: 0,
                files: Vec::new(),
            }
        }
        /// One pass, and the frames up to the next one.
        fn pass(&mut self) -> Result<bool, Fail> {
            self.now += 100;
            let ready = self.maker.ready(self.world, &self.script, self.now);
            for _ in 0..3 {
                self.world.thread.set(2);
                self.maker.load(self.world, self.world);
                self.world.thread.set(1);
            }
            ready
        }
        fn rest(&mut self) {
            for _ in 0..QUIET / 100 + 2 {
                assert_eq!(self.pass(), Ok(true));
            }
        }
        /// Writes the files of a floor as shopmansionfiles.rs does.
        fn floor(&mut self, dir: &Path, name: &str) -> usize {
            let looks = self.maker.looks.clone().unwrap().unwrap();
            let bytes = looks.pack(name, &storey().unwrap()).unwrap().0;
            let files = ["zdr", "ztyp"].map(|end| dir.join(format!("{name}.{end}")));
            for (file, bytes) in files.iter().zip(bytes) {
                std::fs::write(file, bytes).unwrap();
            }
            self.files.push((name.into(), files));
            self.files.len() - 1
        }
        fn known(&mut self, n: usize) -> Result<bool, String> {
            let (name, files) = &self.files[n];
            let files = files.each_ref().map(|f| &**f);
            self.maker.known(self.world, &self.script, name, files)
        }
        /// Asks for these floors in each pass until all are there.
        fn all(&mut self, floors: &[usize]) -> Result<(), String> {
            for _ in 0..300 {
                let known: Result<Vec<_>, _> = floors.iter().map(|n| self.known(*n)).collect();
                if known?.iter().all(|k| *k) {
                    return Ok(());
                }
                self.pass()?;
            }
            Err("never".into())
        }
        fn calls(&self) -> Vec<String> {
            self.world.calls.borrow().clone()
        }
    }

    const PLENTY: [[u32; 2]; 2] = [[2_000, 3_000], [1_500, 4_000]];

    fn with(wrong: Break, free: [[u32; 2]; 2], then: impl FnOnce(&World, &Path)) {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = Folder::new(&format!("maker-{}", COUNT.fetch_add(1, Ordering::Relaxed)));
        let mut world = World::with(wrong, &dir.0, free);
        world.vars[0].1 = "house".into();
        then(&world, &dir.0);
    }

    #[test]
    fn a_house_of_two_floors_comes_into_the_title_and_stays() {
        with(Break::Nothing, PLENTY, |world, dir| {
            let mut s = Session::new(world);
            assert_eq!(s.pass(), Ok(true));
            assert!(s.script.asked.borrow().is_empty());
            let floors = ["pm_a_0", "pm_a_1"].map(|n| s.floor(dir, n));
            // Not before somebody has asked for room, and not before the title
            // has rested.
            assert!(s.known(0).unwrap_err().contains("room"));
            s.maker.room(world, 2).unwrap();
            for _ in 0..50 {
                assert_eq!(s.known(0), Ok(false));
                s.pass().unwrap();
            }
            assert!(s.calls().is_empty());
            s.all(&floors).unwrap();
            let wanted = |n: &str| {
                [
                    format!("register {n}.zdr"),
                    format!("register {n}.ztyp"),
                    format!("mount {n}"),
                ]
            };
            let (calls, both) = (s.calls(), ["pm_a_0", "pm_a_1"].map(wanted));
            assert_eq!(calls.len(), 6, "{calls:?}");
            for one in &both {
                let own = calls.iter().filter(|c| one.contains(c));
                assert!(own.eq(one), "{calls:?}");
            }
            // The house goes and comes again: nothing new for the title.
            for _ in 0..700 {
                s.pass().unwrap();
            }
            assert_eq!([s.known(0), s.known(1)], [Ok(true), Ok(true)]);
            // Another drawing: one floor is the old one. The room of the first
            // house is used up.
            let new = s.floor(dir, "pm_b_1");
            assert!(s.known(new).unwrap_err().contains("room"));
            s.maker.room(world, 1).unwrap();
            s.all(&[0, new]).unwrap();
            assert_eq!(s.calls().len(), 9);
            s.pass().unwrap();
            let lines = world.lines.borrow();
            let has = |part: &str| lines.iter().filter(|l| l.contains(part)).count();
            assert_eq!(has("FAILED"), 0, "{lines:#?}");
            assert_eq!(has("the title knows pm_"), 3);
            assert_eq!(has("all parts go by the object"), 3, "{lines:#?}");
            // At the start, after each house, and once a minute.
            assert!(
                has(
                    "free places for model files 2000, their names 3000, for type files 1500, their names 4000; 0 models"
                ) > 0
            );
            drop(lines);
            let last = world
                .lines
                .borrow()
                .iter()
                .rev()
                .find(|l| l.contains("free places for"))
                .cloned();
            let last = last.unwrap();
            assert!(
                last.contains(
                    "files 1997, their names 2997, for type files 1497, their names 3997; 3 models"
                ),
                "{last}"
            );
        });
    }

    /// The same house in a test run and in a player's game: the title gets the
    /// same, and the player's log has none of the measurements.
    #[test]
    fn the_log_of_a_player_has_no_measurements() {
        let house = |test: bool, wrong: Break| {
            let mut out = (Vec::new(), Vec::new(), Ok(()));
            with(wrong, PLENTY, |_, dir| {
                let mut world = World::with(wrong, dir, PLENTY);
                world.vars.clear();
                if test {
                    world.vars.push(("LARP_TEST_DND", "1".into()));
                }
                let mut s = Session::new(&world);
                s.pass().unwrap();
                let floors = ["pm_a_0", "pm_a_1"].map(|n| s.floor(dir, n));
                s.maker.room(&world, 2).unwrap();
                let end = s.all(&floors);
                // The free places come once a minute.
                for _ in 0..700 {
                    s.pass().unwrap();
                }
                assert_eq!(s.maker.first, Some(PLENTY.map(Free)));
                let calls = s.calls();
                out = (calls, world.lines.take(), end);
            });
            out
        };
        let [test, player] = [true, false].map(|t| house(t, Break::Nothing));
        assert_eq!((&test.0, &test.2), (&player.0, &player.2));
        for part in [
            "free places",
            "sheet ",
            "look ",
            "registers the file",
            "passed: index",
            "passed: slot",
            "room for",
            "the title knows",
            "is loaded: ",
            "rays, ",
        ] {
            assert!(test.1.iter().any(|l| l.contains(part)), "{part}: {test:#?}");
        }
        assert_eq!(player.1, [""; 0]);
        // What goes wrong is there for both.
        let [test, player] = [true, false].map(|t| house(t, Break::OtherAsset));
        assert!(test.2.is_err() && test.2 == player.2);
        assert!(!player.1.is_empty());
        assert!(player.1.iter().all(|l| l.contains("FAILED")), "{player:#?}");
    }

    /// `World` opens the files at the paths that the title gets.
    #[test]
    fn a_house_comes_into_the_title_from_a_folder_of_any_name() {
        for name in FOLDERS {
            with(Break::Nothing, PLENTY, |world, dir| {
                let dir = dir.join(name);
                std::fs::create_dir(&dir).unwrap();
                let mut s = Session::new(world);
                s.pass().unwrap();
                let floor = s.floor(&dir, "pm_a_0");
                s.maker.room(world, 1).unwrap();
                assert_eq!(s.all(&[floor]), Ok(()), "{name}");
                assert_eq!(s.calls().len(), 3);
            });
        }
    }

    /// The word is for a test alone, and its log shows both paths.
    #[cfg(windows)]
    #[test]
    fn a_run_can_try_the_path_for_the_drives_of_the_host() {
        for (test, word, device) in [
            (true, "device", true),
            (true, "", false),
            (false, "device", false),
        ] {
            with(Break::Nothing, PLENTY, |_, dir| {
                let mut world = World::with(Break::Nothing, dir, PLENTY);
                world.vars = vec![("LARP_HOUSE_PATH", word.into())];
                if test {
                    world.vars.push(("LARP_TEST_DND", "1".into()));
                }
                let mut s = Session::new(&world);
                s.pass().unwrap();
                let floor = s.floor(dir, "pm_a_0");
                s.maker.room(&world, 1).unwrap();
                assert_eq!(s.all(&[floor]), Ok(()));
                assert_eq!(s.calls().len(), 3);
                let lines = world.lines.borrow();
                for path in &s.maker.models[0].paths {
                    let path = path.to_str().unwrap();
                    assert_eq!(path.starts_with(r"\\.\"), device, "{path}");
                    let line = format!("house: the title gets the path {path}");
                    assert_eq!(lines.contains(&line), test, "{lines:#?}");
                }
            });
        }
    }

    #[test]
    fn a_file_that_nobody_asks_for_any_more_does_not_go_to_the_title() {
        with(Break::Nothing, PLENTY, |world, dir| {
            let mut s = Session::new(world);
            s.pass().unwrap();
            let floor = s.floor(dir, "pm_a_0");
            s.maker.room(world, 1).unwrap();
            assert_eq!(s.known(floor), Ok(false));
            s.rest();
            assert!(s.calls().is_empty());
        });
    }

    /// Each store and its names may be the one that is short.
    #[test]
    fn a_house_needs_its_places_and_the_reserve() {
        // Two floors: exactly enough, and one too few, for the reserve and for
        // our share.
        for (least, good) in [
            (1_000, true),
            (502, true),
            (501, false),
            (3, false),
            (0, false),
        ] {
            for short in 0..4 {
                let mut free = [[5_000; 2]; 2];
                free[short / 2][short % 2] = least;
                with(Break::Nothing, free, |world, _| {
                    let mut s = Session::new(world);
                    s.pass().unwrap();
                    let room = s.maker.room(world, 2);
                    assert_eq!(room.is_ok(), good, "{least} {short}: {room:?}");
                });
            }
        }
        with(Break::Nothing, [[1_010; 2]; 2], |world, _| {
            let mut s = Session::new(world);
            s.pass().unwrap();
            // The reserve is the closer one here: 510 of 1,010.
            assert_eq!(s.maker.room(world, 505), Ok(()));
            let Err(Fail::Always(why)) = s.maker.room(world, 506) else {
                panic!("another try")
            };
            assert!(why.contains("at most 505"), "{why}");
        });
    }

    #[test]
    fn floors_that_wait_count_and_half_is_the_most_for_a_session() {
        with(Break::Nothing, [[504; 2]; 2], |world, dir| {
            let mut s = Session::new(world);
            s.pass().unwrap();
            let floors = ["pm_a_0", "pm_a_1", "pm_a_2"].map(|n| s.floor(dir, n));
            s.maker.room(world, 3).unwrap();
            // Before and after the title has them, one more has room and two
            // have not.
            for n in floors {
                assert_eq!(s.known(n), Ok(false));
            }
            for _ in 0..2 {
                assert!(s.maker.room(world, 2).is_err());
                assert_eq!(s.maker.room(world, 1), Ok(()));
                s.all(&floors).unwrap();
            }
        });
    }

    /// The title fills up between our two files, or right before the first.
    #[test]
    fn a_table_that_fills_up_later_stops_the_house_and_not_the_title() {
        for (kind, calls) in [(0, 0), (1, 1)] {
            with(Break::Nothing, PLENTY, |world, dir| {
                let mut s = Session::new(world);
                s.pass().unwrap();
                let floor = s.floor(dir, &format!("pm_a_{kind}"));
                s.maker.room(world, 1).unwrap();
                s.rest();
                world.parts.word(IMAGE + STORES[kind] + 0x9C, u32::MAX);
                // The count is another one now, so the rest starts anew.
                let why = s.all(&[floor]).unwrap_err();
                assert!(why.contains("no room for another file"), "{why}");
                assert_eq!(s.calls().len(), calls);
                // It stays so.
                assert_eq!(s.known(floor), Err(why));
                s.pass().unwrap();
                assert_eq!(s.calls().len(), calls);
            });
        }
    }

    #[test]
    fn a_count_that_cannot_be_true_is_no_count() {
        with(Break::Nothing, PLENTY, |world, _| {
            let p = &world.parts;
            let memory = Memory {
                host: world,
                image: IMAGE,
            };
            assert_eq!(free(&memory, DRAWABLES), Ok(Free(PLENTY[0])));
            assert_eq!(free(&memory, TYPES), Ok(Free(PLENTY[1])));
            let mut s = Session::new(world);
            s.pass().unwrap();
            for store in STORES {
                // A chain that never ends, one that leads out of the table, and
                // more in use than there are: fewer of them.
                let first = p.read(IMAGE + store + 0x58, 4).unwrap();
                let data = p.see(IMAGE + store + 0x38);
                let at = data + 16 * u32::from_le_bytes(first[..4].try_into().unwrap()) as usize;
                let own = p.read(at, 4).unwrap();
                for wrong in [&first[..], &100_000u32.to_le_bytes(), &MOST.to_le_bytes()] {
                    p.write(at, wrong);
                    assert!(free(&memory, store).is_err(), "{wrong:?}");
                    assert!(s.maker.room(world, 1).is_err());
                }
                p.write(at, &own);
                let used = p.read(IMAGE + store + 0x48, 4).unwrap();
                p.word(IMAGE + store + 0x48, 0);
                assert!(free(&memory, store).is_err());
                p.write(IMAGE + store + 0x48, &used);
                // A table that cannot be read.
                let names = p.see(IMAGE + store + 0x80);
                p.long(IMAGE + store + 0x80, 0x7FFF_0000_0000);
                assert!(free(&memory, store).is_err());
                p.long(IMAGE + store + 0x80, names);
                assert!(s.maker.room(world, 1).is_ok());
            }
            // Full is a count: none.
            p.word(IMAGE + TYPES + 0x9C, u32::MAX);
            assert_eq!(free(&memory, TYPES), Ok(Free([PLENTY[1][0], 0])));
            assert!(s.maker.room(world, 1).is_err());
        });
    }

    #[test]
    fn what_goes_wrong_in_the_title_ends_the_house() {
        for (wrong, part) in [
            (Break::NotRegistered, "does not take the file"),
            (Break::OtherIndex, "by index"),
            (Break::NoResource, "for a resource"),
            (Break::OtherAsset, "+58 should be"),
            (Break::RaysFile, "+58 should be"),
            (Break::NotAnObject, "an object: [true, false]"),
            (Break::NotLoaded, "does not have it after 10 s"),
            (Break::NoArchetype, "does not have it after 10 s"),
        ] {
            with(wrong, PLENTY, |world, dir| {
                let mut s = Session::new(world);
                s.pass().unwrap();
                let floor = s.floor(dir, "pm_a_0");
                s.maker.room(world, 1).unwrap();
                let why = s.all(&[floor]).unwrap_err();
                assert!(why.contains(part), "{wrong:?}: {why}");
            });
        }
        // The title has the name from somewhere else.
        with(Break::ModelTaken, PLENTY, |world, dir| {
            let mut s = Session::new(world);
            s.pass().unwrap();
            let floor = s.floor(dir, "pm_test_b1");
            s.maker.room(world, 1).unwrap();
            let why = s.all(&[floor]).unwrap_err();
            assert!(why.contains("already has the name"), "{why}");
            assert!(s.calls().is_empty());
            // Files of another model, and a path that the title cannot take.
            s.maker.room(world, 1).unwrap();
            let other = s.files[floor].1.clone();
            let other = other.each_ref().map(|f| &**f);
            let why = s.maker.known(world, &s.script, "pm_a_0", other);
            assert!(why.unwrap_err().ends_with("is not of pm_a_0"));
            let long = "h\u{fc}tte".repeat(42);
            let path = |end| PathBuf::from(format!("Z:/{long}/pm_c.{end}"));
            s.files.push(("pm_c".into(), ["zdr", "ztyp"].map(path)));
            assert!(
                s.known(1)
                    .unwrap_err()
                    .contains("bytes, the title takes 255")
            );
        });
    }

    /// A task or a script of the title is over by one of the next frames.
    #[test]
    fn a_busy_title_gets_the_files_later() {
        for wrong in [Break::TasksRun, Break::ScriptsRun] {
            with(wrong, PLENTY, |world, dir| {
                let mut s = Session::new(world);
                s.pass().unwrap();
                let floor = s.floor(dir, "pm_a_0");
                s.maker.room(world, 1).unwrap();
                assert_eq!(s.all(&[floor]), Err("never".into()), "{wrong:?}");
                assert!(s.calls().is_empty());
                world.rest();
                assert_eq!(s.all(&[floor]), Ok(()), "{wrong:?}");
                assert_eq!(s.calls().len(), 3);
                assert!(!world.lines.borrow().iter().any(|l| l.contains("FAILED")));
            });
        }
    }

    /// The passes stop while a save loads. A minute of that is one pass.
    #[test]
    fn a_break_does_not_count_for_a_file_that_loads() {
        with(Break::NotLoaded, PLENTY, |world, dir| {
            let mut s = Session::new(world);
            s.pass().unwrap();
            let floor = s.floor(dir, "pm_a_0");
            s.maker.room(world, 1).unwrap();
            while s.calls().len() < 3 {
                assert_eq!(s.known(floor), Ok(false));
                s.pass().unwrap();
            }
            for _ in 0..5 {
                assert_eq!(s.known(floor), Ok(false));
                s.now += 60_000;
                s.pass().unwrap();
            }
            assert_eq!(s.known(floor), Ok(false));
            // This was 5 s for the maker, and here are 5 more.
            for _ in 0..50 {
                s.pass().unwrap();
            }
            assert!(s.known(floor).unwrap_err().contains("after 10 s"));
        });
    }

    #[test]
    fn missing_stock_models_are_asked_for_and_a_bad_one_refuses_all() {
        with(Break::NoGrey, PLENTY, |world, _| {
            let mut s = Session::new(world);
            for _ in 0..25 {
                assert_eq!(s.pass(), Ok(false));
            }
            // Once a second.
            assert_eq!(*s.script.asked.borrow(), [mm3(looks::SHEETS[1]); 3]);
        });
        // The timber goes on the marble's effect, so that must not be only for
        // instances.
        with(Break::OnlyInstances, PLENTY, |world, _| {
            let mut s = Session::new(world);
            for _ in 0..2 {
                let Err(Fail::Always(why)) = s.pass() else {
                    panic!("another try")
                };
                assert!(why.contains("only for instances"), "{why}");
            }
            let read = |l: &&String| l.contains("stock models in");
            assert_eq!(world.lines.borrow().iter().filter(read).count(), 1);
        });
    }

    #[test]
    fn a_crash_does_not_keep_a_session_without_models() {
        with(Break::Nothing, PLENTY, |world, dir| {
            let said = |all: &[&str]| {
                let lines = std::mem::take(&mut *world.lines.borrow_mut());
                let fits = lines.iter().zip(all).all(|(l, a)| l.starts_with(a));
                assert!(lines.len() == all.len() && fits, "{lines:?}");
            };
            let start = |folder| start(world, IMAGE, true, folder);
            assert!(start(None).is_none());
            said(&[
                "house kind: parts (guard)",
                "house: there is no folder for the guard, so every house",
            ]);
            let on = [
                "house kind: models (switch)",
                "house: on, each floor of a drawn house is one model",
            ];
            // The game crashes each time.
            for crash in [
                None,
                Some("house: the game ended once while"),
                Some("house: the game ended 2 times in a row while"),
            ] {
                let (_, mut guard) = start(Some(dir)).unwrap();
                said(&on.into_iter().chain(crash).collect::<Vec<_>>());
                guard.dare();
                guard.begin().unwrap();
            }
        });
    }

    /// `LARP_TEST_DND` is set in all our runs and for no player.
    #[test]
    fn models_are_the_default_and_only_a_test_run_has_the_switch() {
        const MODELS: &str = "models (default)";
        for (setting, dnd, switch, kind) in [
            // What a player gets, and the same in a run without the switch.
            (true, "", None, MODELS),
            (true, "1", None, MODELS),
            (true, "1", Some(""), MODELS),
            (false, "", None, "parts (settings)"),
            (false, "1", None, "parts (settings)"),
            // The switch does nothing without the other variable.
            (true, "", Some("parts"), MODELS),
            (true, "0", Some("parts"), MODELS),
            (true, "", Some("floor"), MODELS),
            (false, "", Some("house"), "parts (settings)"),
            // It wins over the setting.
            (true, "1", Some("house"), "models (switch)"),
            (false, "1", Some("house"), "models (switch)"),
            (false, "1", Some("house+textures"), "models (switch)"),
            (true, "1", Some("parts"), "parts (switch)"),
            (true, "1", Some("houses"), "parts (switch)"),
            (true, "1", Some("floor"), "parts (switch)"),
            (true, "1", Some("house+floor"), "parts (refused)"),
        ] {
            with(Break::Nothing, PLENTY, |_, dir| {
                let mut world = World::with(Break::Nothing, dir, PLENTY);
                world.vars = vec![("LARP_TEST_DND", dnd.into())];
                if let Some(v) = switch {
                    world.vars.push(("PANDAMART_ONE_MODEL", v.into()));
                }
                let begun = start(&world, IMAGE, setting, Some(dir));
                let lines = world.lines.borrow();
                let said: Vec<_> = lines
                    .iter()
                    .filter_map(|l| l.strip_prefix("house kind: "))
                    .collect();
                assert_eq!(said, [kind], "{setting} {dnd:?} {switch:?}");
                assert_eq!(begun.is_some(), said[0].starts_with("models"));
                // Nothing is changed in the title for single parts.
                assert_eq!(world.calls.borrow().is_empty(), begun.is_none());
            });
        }
        // Another build of the title.
        with(Break::Nothing, PLENTY, |world, dir| {
            assert!(start(world, IMAGE + 0x1000, true, Some(dir)).is_none());
            let lines = world.lines.borrow();
            assert_eq!(lines[0], "house kind: parts (refused)");
            assert!(lines[1].starts_with("house: refused, another build"));
        });
    }

    /// The first line says what the houses of this session are made of, so it
    /// has to know of a folder that the title cannot take.
    #[test]
    fn a_folder_that_the_title_cannot_take_means_single_parts_from_the_start() {
        let long = "C:/".to_owned() + &"a".repeat(219);
        for (folder, why) in [
            (
                &*long,
                "the path has 256 bytes, the title takes 255: C:/aaa",
            ),
            ("saves", "the path is not a whole one: saves"),
        ] {
            with(Break::Nothing, PLENTY, |world, _| {
                assert!(start(world, IMAGE, true, Some(Path::new(folder))).is_none());
                let lines = world.lines.borrow();
                assert_eq!(lines.len(), 2, "{lines:?}");
                assert_eq!(lines[0], "house kind: parts (refused)");
                let start = format!("house: refused, no folder for models: {why}");
                assert!(lines[1].starts_with(&start), "{}", lines[1]);
                assert!(world.calls.borrow().is_empty());
            });
        }
    }

    #[test]
    fn nothing_works_without_a_maker() {
        install(IMAGE);
        on_frame();
        assert!(packer().is_none() && held().is_none());
        assert!(Handle.ready().is_err() && Handle.room(1).is_err());
        let files = [Path::new("a.zdr"), Path::new("a.ztyp")];
        assert!(Handle.known("a", files).is_err());
        assert_eq!(Handle.version(), 0);
    }
}
