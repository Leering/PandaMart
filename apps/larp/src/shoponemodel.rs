//! Measuring runs for the study "a drawn house as one object": how the title
//! keeps plain stock models which it loaded by itself. The log gets offsets,
//! counts, flags and names. It never gets vertices, indices, pixels or shader
//! constants, and their pointers are not followed.
//!
//! Off unless `PANDAMART_ONE_MODEL=measure` and `LARP_TEST_DND=1` are both
//! set: then no hook, no read, no line. Another build of the title is refused.
//! Every address is read with ReadProcessMemory, so a wrong one prints `bad`.
//! The one detour, on the title's start of its streaming tasks, counts its
//! calls, notes their thread and looks whether tasks still run. It does no
//! work there.
//!
//! The first run (22 December 2026) found that both sheets are fragments. So
//! the second one also lists the kinds of the house's models, counts those of
//! all known models, and picks a drawable with a collision by itself. It could
//! not read the textures, and its last lines were cut off. For these there is
//! `PANDAMART_ONE_MODEL=textures`: a short list without the detour and the
//! count, which can go along with any other run, also as `load+textures`.
//!
//! Below it, for the steps after that run: writers for the title's files
//! (shopmodelfile.rs, shopmodeltypes.rs, shopmodeldraw.rs) and the first
//! loading test (shopmodeltrial.rs, `PANDAMART_ONE_MODEL=load`). They refuse
//! to work as long as a value of the measuring run is missing. Then boxes of
//! ours (shopmodelbox.rs, `box`) and one floor of a house (shopmodelfloor.rs,
//! `floor`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use super::furnitureplan as plan;
use crate::modaddr::{self, Addr, internal};
use super::{f32_at, mm3, u32_at, u64_at};

#[path = "shopmodelcheck.rs"]
mod check;
#[path = "shopmodelcheckdraw.rs"]
mod checkdraw;
#[path = "shopmodeldraw.rs"]
mod draw;
#[path = "shopmodelfile.rs"]
mod file;
/// The first floor of a house as one object.
#[path = "shopmodelfloor.rs"]
mod floor;
/// What happens after a crash on a model of ours.
#[path = "shopmodelguard.rs"]
mod guard;
/// What a ray finds at a part of ours. Not for players.
#[path = "shopmodelhits.rs"]
mod hits;
#[path = "shopmodellooks.rs"]
mod looks;
/// Makes the floors of a player's house models.
#[path = "shopmodelmaker.rs"]
mod maker;
#[cfg(test)]
pub(super) use looks::packed;
pub(super) use maker::{on, packer};
/// Before drawn houses are one object only the made-up one uses it.
#[allow(dead_code)]
#[path = "shopmodelmesh.rs"]
pub(super) mod mesh;
/// Test (b): a mesh of ours.
#[path = "shopmodelbox.rs"]
mod own;
#[path = "shopmodelpack.rs"]
mod pack;
/// Whether the ray tracing has a model of ours.
#[path = "shopmodelrays.rs"]
mod rays;
#[path = "shopmodelstock.rs"]
mod stock;
#[path = "shopmodeltrial.rs"]
pub(super) mod trial;
#[path = "shopmodeltypes.rs"]
mod types;

/// The build all offsets below were read in.
const STAMP: u32 = 0x6AF7_83D4;
const IMAGE_SIZE: u32 = 0x0B06_D000;

/// The places in the title this file and its parts read (the last two in
/// shopmodeltrial.rs and shopmodelhits.rs), by their names in
/// the table of `crates\modsig`. The constants below are their offsets in
/// that one build, for the readers here, which take an offset into the
/// image and are tried on made-up images. `places_stand` says before the
/// first read whether the table found each of them there.
const PLACES: [Addr; 13] = [
    internal::STREAMING_TASKS_START,
    internal::UPDATE_TASKS,
    internal::STREAMING_TASKS,
    internal::ARCHETYPE_STORE,
    internal::ARCHETYPE_KEYS,
    internal::FRAGMENT_STORE,
    internal::DRAWABLE_STORE,
    internal::DRAWABLE_VTABLE,
    internal::EFFECTS_BY_NAME,
    internal::EFFECT_BASE,
    internal::CLASS_SIGNATURES,
    internal::TYPE_FILE_STORE,
    internal::RAY_FRAME_RECORDS,
];

/// The first place the table does not have at its offset of that build, as
/// `at` answers for it: a mod that is off, a table that did not find it.
fn missing_place(image: usize, at: impl Fn(usize, Addr) -> usize) -> Option<Addr> {
    PLACES.into_iter().find(|&a| at(image, a) != image + a.key())
}

/// Whether every place stands where this file reads it, in the game.
fn places_stand(image: usize) -> Result<(), String> {
    match missing_place(image, modaddr::at) {
        None => Ok(()),
        Some(a) => Err(format!("refused: the table of addresses does not have title+{a:x} there")),
    }
}

/// The title's start of its streaming tasks, the place in its frame where
/// neither its update tasks nor its streaming tasks run. One of the functions
/// it calls in turn on its main thread each frame (list at 0x589F200, called
/// by 0x54267A0): 0x67B730 waits for the update tasks before it, 0x470A10
/// waits for the streaming tasks after it. Takes no arguments; starts with a
/// push and a 4-byte `sub rsp`. (0x9D8EC0, counted in the first run, is the
/// form of the streaming update for loading screens.)
const FRAME: usize = internal::STREAMING_TASKS_START.key();
/// Its last byte but one: the function is 0x62 bytes long.
const FRAME_END: usize = FRAME + 0x61;
/// The two groups of tasks: where the pointer to each is, and its byte whose
/// low bit is 1 from its start to the end of the wait for it.
const TASKS: [(usize, usize); 2] = [(internal::UPDATE_TASKS.key(), 0x6F8), (internal::STREAMING_TASKS.key(), 0x480)];
/// Archetypes: the store, and its table from model key to slot.
const ARCHETYPES: usize = internal::ARCHETYPE_STORE.key();
const ARCHETYPE_KEYS: usize = internal::ARCHETYPE_KEYS.key();
/// The store of the fragment files. A fragment has its drawable at +0x18
/// (0x4E91330, which gives the drawable of an archetype).
const FRAGMENTS: usize = internal::FRAGMENT_STORE.key();
/// The store of the `.zdr` files, and the method table of a drawable.
const DRAWABLES: usize = internal::DRAWABLE_STORE.key();
const DRAWABLE_TABLE: usize = internal::DRAWABLE_VTABLE.key();
/// Effects by name: capacity, then the pointer to entries {hash, offset}; an
/// effect is at its offset from this base.
const EFFECTS: usize = internal::EFFECTS_BY_NAME.key();
const EFFECT_BASE: usize = internal::EFFECT_BASE.key();
/// The title's own class signatures: capacity, then the entries' pointer.
const SIGNATURES: usize = internal::CLASS_SIGNATURES.key();
/// CMapTypes and CBaseArchetypeDef.
const CLASSES: [u32; 2] = [0xD98B_B561, 0x82D6_FC83];

/// The sheet to measure, and the one for the case that it is a fragment.
const PROPS: [&str; 2] = [
    "prop_am_drywall_sheet_01a",
    "prop_am_bk04_marble_03a_1m186x3",
];
/// The drawable with a collision that the second run picked. The test houses
/// have it in their hall.
const RUG: &str = "mint_rug_08a";
/// The title makes another kind of object for this texture parameter
/// (0x3256B1, 0x249AA50). Its fields are not known.
const OTHER_TEXTURE: u32 = 0x2C8D_7182;
/// Set in the address of a texture which the title found by its name
/// (0x3257A0).
const BY_NAME: usize = 1 << 63;
const NO_SLOT: u32 = 0x3F_FFFF;
const FRAGMENT: u8 = 1;
const DRAWABLE: u8 = 2;
/// Set in an archetype's kind byte if its type file names a collision.
const PHYSICS: u8 = 0x20;
/// From the first sheet to the report (ms).
const WAIT: u64 = 5_000;
const LINES: usize = 40;
/// How many archetypes are looked at in one call, so that no frame gets long,
/// and the time for all (ms).
const PORTION: usize = 500;
const SEARCH: u64 = 60_000;
/// Models of the house in one line, and lines at most.
const ROW: usize = 16;
const ROWS: usize = 6;
/// The part of a buffer in front of the pointer to its data.
const BUFFER_HEAD: usize = 0x18;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Calls {
    first: u32,
    all: u64,
    other: u64,
    /// Calls with update tasks, with streaming tasks still running.
    busy: [u64; 2],
}

/// What the study needs from outside, so that the tests can stand in for it.
trait Host {
    fn var(&self, name: &str) -> Option<String>;
    fn read(&self, at: usize, len: usize) -> Option<Vec<u8>>;
    fn say(&self, line: &str);
    /// One of our own test runs. Their scripts set this word, also for a run as
    /// a player's, and nobody else has it.
    fn tested(&self) -> bool {
        self.var("LARP_TEST_DND").as_deref() == Some("1")
    }
    /// A line for our own runs alone: their scripts read it, or it is a
    /// measurement. A player's log has none of them.
    fn note(&self, line: &str) {
        if self.tested() {
            self.say(line);
        }
    }
    fn hook(&self, at: usize, end: usize) -> Result<(), String>;
    fn thread(&self) -> u32;
    fn calls(&self) -> Calls;
}

struct Study {
    image: usize,
    /// Only the lines M9 and M12, for `RUG` and the first sheet.
    short: bool,
    hooked: bool,
    at: Stage,
}

enum Stage {
    Waiting,
    /// The first sheet stands since then, with so many calls before.
    Seen(u64, Calls),
    /// Goes through all known models.
    Search(Box<Search>),
    Done,
}

/// The stock models of the mod's own furniture list, each once.
fn furniture() -> Vec<&'static str> {
    let all: Vec<_> = (0..plan::CATALOG.len() as u16)
        .map(|kind| plan::Placement {
            kind,
            x: 0.,
            y: 0.,
            heading: 0.,
        })
        .collect();
    let mut names: Vec<_> = plan::pieces(&all).iter().map(|p| p.0).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// What is said about the calls, and the way through the archetypes.
struct Search {
    since: u64,
    calls: String,
    models: Vec<u64>,
    bucket: u32,
    buckets: u32,
    /// By the low three bits of the kind byte: all, and with a collision.
    kinds: [[u32; 2]; 8],
    /// Drawables in memory, and those with a bound of their own.
    loaded: [u32; 2],
    /// The simplest ones with a bound: (not of the house, shaders, levels), key.
    best: Vec<((bool, u16, usize), u64)>,
}

/// Whether `what` is one of the works asked for, as in `load+textures`.
fn asked(host: &impl Host, what: &str) -> bool {
    host.var("PANDAMART_ONE_MODEL")
        .is_some_and(|v| v.split('+').any(|w| w == what))
        && host.var("LARP_TEST_DND").as_deref() == Some("1")
}

impl Study {
    fn begin(host: &impl Host, image: usize) -> Option<Self> {
        let short = !asked(host, "measure");
        if short && !asked(host, "textures") {
            return None;
        }
        let memory = Memory { host, image };
        let build = memory.build();
        if build != Some((STAMP, IMAGE_SIZE)) {
            host.say(&format!(
                "refused: stamp and image size {build:X?}, written for {STAMP:08X} {IMAGE_SIZE:08X}"
            ));
            return None;
        }
        if short {
            host.say("on: read only, the short list");
            return Some(Self {
                image,
                short,
                hooked: false,
                at: Stage::Waiting,
            });
        }
        let hook = host.hook(image + FRAME, image + FRAME_END);
        host.say(&match &hook {
            Ok(()) => format!("on: read only; the frame step at title+{FRAME:x} is counted"),
            Err(e) => format!("on: read only; the frame step is not counted: {e}"),
        });
        Some(Self {
            image,
            short,
            hooked: hook.is_ok(),
            at: Stage::Waiting,
        })
    }

    /// `models`: the models of the props that stand.
    fn tick(&mut self, host: &impl Host, now: u64, models: impl Fn() -> Vec<u64>) {
        let memory = Memory {
            host,
            image: self.image,
        };
        match &mut self.at {
            Stage::Waiting if models().contains(&mm3(PROPS[0])) => {
                self.at = Stage::Seen(now, host.calls());
            }
            Stage::Seen(since, _) if self.short && now >= *since + WAIT => {
                let mut log = Log::new(memory, true);
                log.host();
                log.prop(RUG, mm3(RUG));
                log.sheet();
                log.raw();
                self.at = Stage::Done;
            }
            Stage::Seen(since, before) if now >= *since + WAIT => {
                let calls = if self.hooked {
                    memory.calls(*before, now - *since)
                } else {
                    "M2 frame step: not counted".into()
                };
                self.at = Stage::Search(Box::new(Search::new(&memory, now, calls, models())));
            }
            Stage::Search(search) => {
                if search.go_on(&memory) || now >= search.since + SEARCH {
                    search.report(memory);
                    self.at = Stage::Done;
                }
            }
            _ => {}
        }
    }
}

impl Search {
    fn new<H: Host>(memory: &Memory<H>, since: u64, calls: String, mut models: Vec<u64>) -> Self {
        models.sort_unstable();
        models.dedup();
        let table = memory.block(memory.image, ARCHETYPE_KEYS, 8);
        Self {
            since,
            calls,
            models,
            bucket: 0,
            buckets: table.map_or(0, |t| t.word(4)).min(0x10_0000),
            kinds: [[0; 2]; 8],
            loaded: [0; 2],
            best: Vec::new(),
        }
    }

    /// The next buckets of the title's table of models; true at its end.
    fn go_on<H: Host>(&mut self, memory: &Memory<H>) -> bool {
        let mut left = PORTION;
        while self.bucket < self.buckets {
            for (key, slot) in memory.bucket(self.bucket) {
                left = left.saturating_sub(1);
                if let Some(at) = memory.object(ARCHETYPES, slot) {
                    self.look(memory, key, at);
                }
            }
            self.bucket += 1;
            // So that a table of empty buckets has an end as well.
            left = left.saturating_sub(1);
            if left == 0 {
                break;
            }
        }
        self.bucket >= self.buckets
    }

    fn look<H: Host>(&mut self, memory: &Memory<H>, key: u64, at: usize) {
        let Some(a) = memory.block(at, 0x58, 0x30).filter(|a| a.long(8) == key) else {
            return;
        };
        let kind = a.byte(0x2C);
        let count = &mut self.kinds[usize::from(kind & 7)];
        count[0] += 1;
        count[1] += u32::from(kind & PHYSICS != 0);
        if kind & 7 != DRAWABLE {
            return;
        }
        let Some(d) = memory
            .object(DRAWABLES, a.word(0) & NO_SLOT)
            .and_then(|at| memory.block(at, 0, 0xE0))
        else {
            return;
        };
        self.loaded[0] += 1;
        if d.pointer(0xC8) == 0 || d.pointer(0) != memory.image + DRAWABLE_TABLE {
            return;
        }
        self.loaded[1] += 1;
        let Some(group) = memory.block(d.pointer(0x10), 0, 0x20) else {
            return;
        };
        let levels = (0..4).filter(|i| d.long(0x50 + 8 * i) != 0).count();
        let strange = self.models.binary_search(&key).is_err();
        if group.half(0x18) == 0 || levels == 0 {
            return;
        }
        self.best.push(((strange, group.half(0x18), levels), key));
        self.best.sort_unstable();
        self.best.truncate(6);
    }

    fn report<H: Host>(&mut self, memory: Memory<H>) {
        let mut log = Log::new(memory, false);
        log.host();
        log.say(std::mem::take(&mut self.calls));
        log.signatures();
        log.models(&self.models);
        let counts = |n: usize| self.kinds.map(|k| k[n].to_string()).join(" ");
        let best: Vec<_> = self.best.iter().map(|b| log.memory.name(b.1)).collect();
        log.say(format!(
            "M14 all models ({} of {} buckets): kinds 0 to 7: {}; with a collision: {}; drawables in memory {}, with a bound {}, the simplest: {}",
            self.bucket,
            self.buckets,
            counts(0),
            counts(1),
            self.loaded[0],
            self.loaded[1],
            if best.is_empty() { "none".into() } else { best.join(" ") }
        ));
        log.furniture(&furniture());
        let (found, sheet) = (self.best.first().map(|b| b.1), mm3(PROPS[0]));
        if let Some(found) = found {
            log.prop("found", found);
        }
        if found != Some(sheet) {
            log.sheet();
        }
        log.raw();
    }
}

struct Memory<'a, H: Host> {
    host: &'a H,
    image: usize,
}

struct Block(Vec<u8>);

impl Block {
    fn byte(&self, at: usize) -> u8 {
        self.0.get(at).copied().unwrap_or(0)
    }
    fn half(&self, at: usize) -> u16 {
        u16::from(self.byte(at)) | u16::from(self.byte(at + 1)) << 8
    }
    fn word(&self, at: usize) -> u32 {
        u32_at(&self.0, at)
    }
    fn long(&self, at: usize) -> u64 {
        u64_at(&self.0, at)
    }
    fn pointer(&self, at: usize) -> usize {
        self.long(at) as usize
    }
    fn floats<const N: usize>(&self, at: usize) -> [f32; N] {
        std::array::from_fn(|i| f32_at(&self.0, at + 4 * i))
    }
    fn words<const N: usize>(&self, at: usize) -> [u32; N] {
        std::array::from_fn(|i| self.word(at + 4 * i))
    }
    /// Which of these pointers are set, as `90:1 A0:0`.
    fn set(&self, at: &[usize]) -> String {
        at.iter()
            .map(|&a| format!("{a:X}:{}", u8::from(self.long(a) != 0)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl<H: Host> Memory<'_, H> {
    /// `len` bytes at `base + to`; none if they cannot be read.
    fn block(&self, base: usize, to: usize, len: usize) -> Option<Block> {
        self.host
            .read(base.checked_add(to)?, len)
            .filter(|b| b.len() == len)
            .map(Block)
    }

    fn build(&self) -> Option<(u32, u32)> {
        let header = self.block(self.image, 0x3C, 4)?.word(0) as usize;
        let b = self.block(self.image, header, 0x54)?;
        (b.word(0) == 0x4550).then(|| (b.word(8), b.word(0x50)))
    }

    /// Whether the title's update and its streaming tasks run just now.
    fn running(&self) -> String {
        TASKS
            .map(|(group, flag)| {
                self.block(self.image, group, 8)
                    .and_then(|g| self.block(g.pointer(0), flag, 1))
                    .map_or_else(|| "bad".into(), |b| (b.byte(0) & 1).to_string())
            })
            .join(" and ")
    }

    fn calls(&self, before: Calls, ms: u64) -> String {
        let c = self.host.calls();
        format!(
            "M2 frame step: first thread {}, {} calls in {ms} ms, {} in all, {} on other threads; calls while update tasks ran {}, streaming tasks {}; in the script's call they run: {}",
            c.first,
            c.all.wrapping_sub(before.all),
            c.all,
            c.other,
            c.busy[0],
            c.busy[1],
            self.running()
        )
    }

    /// The keys in one bucket of the archetypes' table, with their slots.
    fn bucket(&self, bucket: u32) -> Vec<(u64, u32)> {
        let look = || {
            let b = self.block(self.image, ARCHETYPE_KEYS + bucket as usize * 0x58, 0x58)?;
            let count = b.word(0xC) as usize;
            if count == 0 || count > 0x1_0000 {
                return None;
            }
            let keys = self.block(b.pointer(0x10), 0, count * 8)?;
            let slots = self.block(b.pointer(0x20), 0, count * 4)?;
            let entry = |i| (keys.long(8 * i), slots.word(4 * i) & NO_SLOT);
            Some((0..count).map(entry).collect())
        };
        look().unwrap_or_default()
    }

    fn archetype(&self, key: u64) -> Option<usize> {
        self.object(ARCHETYPES, self.archetype_slot(key)?)
    }

    /// The hash of a model's name, as its archetype has it.
    fn name(&self, key: u64) -> String {
        self.archetype(key)
            .and_then(|at| self.block(at, 0x68, 4))
            .map_or_else(|| "bad".into(), |b| format!("{:08X}", b.word(0)))
    }

    /// The object in `slot` of the store at `store`, if the slot is in use.
    fn object(&self, store: usize, slot: u32) -> Option<usize> {
        if slot >= NO_SLOT {
            return None;
        }
        let s = self.block(self.image, store, 0x68)?;
        let used = self.block(s.pointer(0x60), slot as usize / 8, 1)?.byte(0);
        if used >> (slot & 7) & 1 == 0 {
            return None;
        }
        let to = slot as usize * s.word(0x40) as usize;
        Some(self.block(s.pointer(0x38), to, 8)?.pointer(0)).filter(|&p| p != 0)
    }

    /// As the title's own lookup at 0xBF810, which takes no lock either.
    fn archetype_slot(&self, key: u64) -> Option<u32> {
        let buckets = self.block(self.image, ARCHETYPE_KEYS, 8)?.word(4);
        let bucket = key.checked_rem(u64::from(buckets))? as usize;
        let b = self.block(self.image, ARCHETYPE_KEYS + bucket * 0x58, 0x58)?;
        let count = b.word(0xC) as usize;
        if count == 0 || count > 0x1_0000 {
            return None;
        }
        let keys = self.block(b.pointer(0x10), 0, count * 8)?;
        let at = (0..count).find(|&i| keys.long(i * 8) == key)?;
        let slot = self.block(b.pointer(0x20), at * 4, 4)?.word(0) & NO_SLOT;
        let hidden = b.word(0x2C) as usize;
        if hidden != 0 {
            let list = self.block(b.pointer(0x30), 0, hidden.min(0x1_0000) * 4)?;
            if (0..hidden.min(0x1_0000)).any(|i| list.word(i * 4) & NO_SLOT == slot) {
                return None;
            }
        }
        (slot != NO_SLOT).then_some(slot)
    }

    /// The name of a texture: a chain of nodes, each with its kind in the
    /// low three bits of the link (5: pointer to the text, 6: hash, 0: the
    /// text itself, 0x325914).
    fn texture_name(&self, mut node: usize) -> String {
        let mut hash = None;
        for _ in 0..8 {
            if node == 0 {
                break;
            }
            let Some(b) = self.block(node, 0, 0x10) else {
                return "bad".into();
            };
            match b.long(0) & 7 {
                5 => return self.text(b.pointer(8)),
                0 => return self.text(node + 8),
                6 => hash = Some(b.word(8)),
                _ => {}
            }
            node = b.pointer(0) & !7;
        }
        hash.map_or_else(|| "none".into(), |h| format!("{h:08X}"))
    }

    fn text(&self, at: usize) -> String {
        let mut out = String::new();
        while out.len() < 64 {
            match self.block(at, out.len(), 1).map(|b| b.byte(0)) {
                Some(0) => return out,
                Some(c) if c.is_ascii_graphic() => out.push(char::from(c)),
                _ => return "bad".into(),
            }
        }
        out
    }

    /// The name hash of a loaded effect, from the title's table of effects.
    fn effect_hash(&self, effect: usize) -> String {
        let look = || {
            let base = self.block(self.image, EFFECT_BASE, 8)?.pointer(0);
            let table = self.block(self.image, EFFECTS, 0x10)?;
            let size = table.word(0).min(0x1_0000) as usize;
            let entries = self.block(table.pointer(8), 0, size * 8)?;
            let offset = effect.checked_sub(base)?;
            let at = (0..size)
                .find(|&i| entries.word(8 * i) != 0 && entries.word(8 * i + 4) as usize == offset);
            Some(at.map_or_else(
                || "not in the table".into(),
                |i| format!("{:08X}", entries.word(8 * i)),
            ))
        };
        look().unwrap_or_else(|| "bad".into())
    }

    /// The signature the title keeps for a class: only a look, never made.
    fn signature(&self, class: u32) -> String {
        let look = || {
            let table = self.block(self.image, SIGNATURES, 0x10)?;
            let (size, entries) = (table.word(0), table.pointer(8));
            if !size.is_power_of_two() {
                return None;
            }
            for i in 0..size.min(64) {
                let at = class.wrapping_add(i) & (size - 1);
                let e = self.block(entries, at as usize * 8, 8)?;
                match e.word(0) {
                    c if c == class => return Some(format!("{:08X}", e.word(4))),
                    0 => break,
                    _ => {}
                }
            }
            Some("none".into())
        };
        look().unwrap_or_else(|| "bad".into())
    }
}

struct Log<'a, H: Host> {
    memory: Memory<'a, H>,
    left: usize,
    /// The first structure of each kind, for the lines M12.
    heads: Vec<(&'static str, usize, usize)>,
    /// Behind the number of each line: `f` for what belongs to a fragment.
    mark: &'static str,
    short: bool,
}

impl<'a, H: Host> Log<'a, H> {
    fn new(memory: Memory<'a, H>, short: bool) -> Self {
        Self {
            memory,
            left: LINES,
            heads: Vec::new(),
            mark: "",
            short,
        }
    }

    fn host(&mut self) {
        self.say(format!(
            "M1 host: stamp {STAMP:08X}, image size {IMAGE_SIZE:08X}, script thread {}",
            self.memory.host.thread()
        ));
    }

    /// The sheet which a wall of a house would look like.
    fn sheet(&mut self) {
        self.mark = "f";
        self.prop(PROPS[0], mm3(PROPS[0]));
        self.mark = "";
    }

    fn say(&mut self, line: String) {
        // What the second run already answered, unless it cannot be read.
        let known = ["M4", "M5", "M6", "M7", "M8", "M10"];
        if self.short
            && known.iter().any(|n| line.starts_with(n))
            && !line.ends_with("bad")
            && !line.ends_with("not loaded")
        {
            return;
        }
        if self.left > 0 {
            self.left -= 1;
            let line = line.replacen(' ', &format!("{} ", self.mark), 1);
            self.memory.host.say(&line);
        }
    }

    /// The drawables with a collision among models which the mod can place on
    /// purpose. They need not be in memory for that.
    fn furniture(&mut self, names: &[&'static str]) {
        let kinds: Vec<_> = names
            .iter()
            .filter_map(|&name| {
                let at = self.memory.archetype(mm3(name))?;
                Some((name, self.memory.block(at, 0x84, 1)?.byte(0)))
            })
            .collect();
        let count = |kind| kinds.iter().filter(|k| k.1 & 7 == kind).count();
        let solid: Vec<_> = kinds
            .iter()
            .filter(|k| k.1 & (7 | PHYSICS) == DRAWABLE | PHYSICS)
            .map(|k| k.0)
            .collect();
        self.say(format!(
            "M15 furniture list: {} of {} models known; fragments {}, drawables {}, of these with a collision {}: {}",
            kinds.len(),
            names.len(),
            count(FRAGMENT),
            count(DRAWABLE),
            solid.len(),
            solid[..solid.len().min(12)].join(" ")
        ));
    }

    /// The kind byte and the asset of each model, by the hash of its name.
    fn models(&mut self, models: &[u64]) {
        let found: Vec<_> = models
            .iter()
            .map(|&key| {
                let at = self.memory.archetype(key);
                at.and_then(|at| self.memory.block(at, 0x58, 0x30))
                    .map_or_else(
                        || format!("{key:016X}:bad"),
                        |a| {
                            format!(
                                "{:08X}:{:02X}:{:08X}",
                                a.word(0x10),
                                a.byte(0x2C),
                                a.word(0)
                            )
                        },
                    )
            })
            .collect();
        let rows = found.len().div_ceil(ROW);
        for (i, row) in found.chunks(ROW).take(ROWS).enumerate() {
            self.say(format!(
                "M13 the house's models, {} of {rows} (name:+84:asset): {}",
                i + 1,
                row.join(" ")
            ));
        }
    }

    fn head(&mut self, what: &'static str, at: usize, len: usize) {
        if at != 0 && self.heads.iter().all(|h| h.0 != what) {
            self.heads.push((what, at, len));
        }
    }

    /// Not in the first plan: the numbers in the first structure of each
    /// kind, as they stand, for the fields without a line of their own.
    /// Nothing they point at is read.
    fn raw(&mut self) {
        for (what, at, len) in std::mem::take(&mut self.heads) {
            let what = format!("M12 {what}");
            if let Some(b) = self.part(&what, at, 0, len) {
                let words: Vec<_> = (0..len)
                    .step_by(4)
                    .filter(|&i| b.word(i) != 0)
                    .map(|i| format!("{i:X}:{:08X}", b.word(i)))
                    .collect();
                // Of a buffer also whether two more pointers are set. The one
                // to its data and the one for the graphics card are not read.
                let more = if len == BUFFER_HEAD {
                    let b = self.memory.block(at, 0x28, 0x10);
                    b.map_or_else(
                        || "; bad".into(),
                        |b| {
                            let set = [0, 8].map(|i| u8::from(b.long(i) != 0));
                            format!("; set 28:{} 30:{}", set[0], set[1])
                        },
                    )
                } else {
                    String::new()
                };
                self.say(format!("{what} ({len:X} bytes): {}{more}", words.join(" ")));
            }
        }
    }

    /// A part of `len` bytes, or a line which says that it cannot be read.
    fn part(&mut self, what: &str, base: usize, to: usize, len: usize) -> Option<Block> {
        let b = self.memory.block(base, to, len);
        if b.is_none() {
            self.say(format!("{what}: bad"));
        }
        b
    }

    /// Lines M3 to M10 for one model.
    fn prop(&mut self, name: &str, key: u64) {
        let Some(at) = self.memory.archetype(key) else {
            self.say(format!("M3 archetype {name}: not found by its key"));
            return;
        };
        let Some(a) = self.part("M3 archetype", at, 0, 0xA0) else {
            return;
        };
        let asset = a.word(0x58);
        self.say(format!(
            "M3 archetype {name}: key {:016X} (asked {key:016X}), name {:08X}, sphere {:?}, box {:?} {:?}, lod {}, hd {}, flags {:016X}, asset {asset:08X}, index {:08X}, guid {}, rt {:08X}, +84 {:02X}, +99 {:02X}",
            a.long(0x60),
            a.word(0x68),
            a.floats::<4>(0x20),
            a.floats::<3>(0x30),
            a.floats::<3>(0x40),
            a.floats::<1>(0x3C)[0],
            a.floats::<1>(0x4C)[0],
            a.long(0x50),
            a.word(0x5C),
            u8::from(a.long(0x70) != 0),
            a.word(0x78),
            a.byte(0x84),
            a.byte(0x99),
        ));
        let (what, from) = match a.byte(0x84) & 7 {
            _ if a.long(0x60) != key => return,
            FRAGMENT => ("fragment", FRAGMENTS),
            DRAWABLE => ("drawable", DRAWABLES),
            _ => return,
        };
        self.head("archetype", at, 0xA8);
        let Some(store) = self.part("M4 store", self.memory.image, from, 0x10) else {
            return;
        };
        let store = store.word(0xC) & 0x3F;
        if asset >> 22 != store {
            self.say(format!(
                "M4 {what}: asset of store {}, this one is store {store}",
                asset >> 22
            ));
            return;
        }
        let Some(mut at) = self.memory.object(from, asset & NO_SLOT) else {
            self.say(format!("M4 {what}: not loaded"));
            return;
        };
        if from == FRAGMENTS {
            let Some(f) = self.part("M4 fragment", at, 0, 0x20) else {
                return;
            };
            at = f.pointer(0x18);
        }
        self.drawable(at, from == FRAGMENTS);
    }

    fn drawable(&mut self, at: usize, of_fragment: bool) {
        let Some(d) = self.part("M4 drawable", at, 0, 0xE0) else {
            return;
        };
        let table = d.pointer(0).wrapping_sub(self.memory.image);
        self.say(format!(
            "M4 drawable: table title+{table:x}, centre {:?}, box {:?} {:?}, distances {:?}, masks {:X?}, set {}",
            d.floats::<4>(0x20),
            d.floats::<4>(0x30),
            d.floats::<4>(0x40),
            d.floats::<4>(0x70),
            d.words::<4>(0x80),
            d.set(&[0x10, 0x18, 0x90, 0xA0, 0xA8, 0xB0, 0xC0, 0xC8, 0xD0, 0xD8]),
        ));
        // That of a fragment has a table of its own, with the same fields here.
        if table != DRAWABLE_TABLE && !of_fragment {
            self.say("M4 drawable: another table than expected, nothing below it is read".into());
            return;
        }
        self.head("drawable", at, 0xE0);
        self.head("shader group", d.pointer(0x10), 0x20);
        let mut geometries = Vec::new();
        for i in 0..4 {
            match d.pointer(0x50 + 8 * i) {
                0 => {}
                at => self.level(i, at, &mut geometries),
            }
        }
        for &at in geometries.iter().take(2) {
            self.geometry(at);
        }
        self.shaders(d.pointer(0x10));
        // That of a fragment has something else there: its collision is in the
        // fragment's physics.
        if of_fragment {
            return;
        }
        match d.pointer(0xC8) {
            0 => self.say("M10 bound: none in the drawable".into()),
            at => self.bound("bound", at),
        }
    }

    fn level(&mut self, number: usize, at: usize, geometries: &mut Vec<usize>) {
        let what = format!("M5 level {number}");
        let Some(level) = self.part(&what, at, 0, 0x10) else {
            return;
        };
        let count = level.half(8);
        let mut line = format!("{what}: {count} models");
        for i in 0..usize::from(count.min(4)) {
            let at = self
                .memory
                .block(level.pointer(0), 8 * i, 8)
                .map_or(0, |p| p.pointer(0));
            let Some(m) = self.memory.block(at, 0, 0x38) else {
                line += "; bad";
                continue;
            };
            self.head("model", at, 0x38);
            self.head("model box", m.pointer(0x18), 0x20);
            let parts = m.half(0x36);
            line += &format!(
                "; +10 {}, +30 {:08X?}, +36 {parts}, set {}",
                m.half(0x10),
                m.words::<2>(0x30),
                m.set(&[0x18, 0x20, 0x28])
            );
            for n in 0..usize::from(parts.min(4)) {
                match self.memory.block(m.pointer(8), 8 * n, 8) {
                    Some(p) => geometries.push(p.pointer(0)),
                    None => line += ", geometry bad",
                }
            }
        }
        self.say(line);
    }

    /// The head of a vertex or index buffer, up to its flags. The data
    /// pointers behind them are not read.
    fn buffer(&self, at: usize) -> String {
        if at == 0 {
            return "none".into();
        }
        self.memory.block(at, 0, 0x14).map_or_else(
            || "bad".into(),
            |b| {
                format!(
                    "{} of {} bytes (+C {:04X}, +E {:04X}, +10 {:08X})",
                    b.word(8),
                    b.half(0xC) & 0xFFF,
                    b.half(0xC),
                    b.half(0xE),
                    b.word(0x10)
                )
            },
        )
    }

    fn geometry(&mut self, at: usize) {
        let Some(g) = self.part("M6 geometry", at, 0, 0x48) else {
            return;
        };
        let (vertices, indices, packed) = (g.pointer(8), g.pointer(0x10), g.pointer(0x40));
        self.head("geometry", at, 0x48);
        self.head("vertices", vertices, BUFFER_HEAD);
        self.head("indices", indices, BUFFER_HEAD);
        let packed = match packed {
            0 => "no".into(),
            at => self.memory.block(at, 0xA, 4).map_or_else(
                || "bad".into(),
                |b| format!("{} triangles", b.word(0) & 0x7F_FFFF),
            ),
        };
        let line = format!(
            "M6 geometry: vertices {}, indices {}, packed {packed}, set {}",
            self.buffer(vertices),
            self.buffer(indices),
            g.set(&[0x18, 0x20, 0x28, 0x30, 0x38])
        );
        self.say(line);
        let format = self
            .memory
            .block(vertices, 0x40, 8)
            .map_or(0, |b| b.pointer(0));
        let Some(f) = self.part("M7 layout", format, 0, 0x140) else {
            return;
        };
        let elements: Vec<_> = (0..52)
            .filter(|&i| f.byte(0xD0 + i) != 0)
            .map(|i| {
                format!(
                    "{i}@{} {}b type {:02X}",
                    f.word(4 * i),
                    f.byte(0xD0 + i),
                    f.byte(0x104 + i)
                )
            })
            .collect();
        let end = f.word(0x138);
        self.say(format!(
            "M7 layout: {}; +138 {end:08X} = {} bytes, {} vertices",
            elements.join(", "),
            end >> 2 & 0xFF,
            end >> 10
        ));
    }

    fn shaders(&mut self, group: usize) {
        let Some(g) = self.part("M8 shader group", group, 0, 0x20) else {
            return;
        };
        let count = g.half(0x18);
        let mut textures = if self.short { 8 } else { 4 };
        for i in 0..usize::from(count.min(2)) {
            let at = self
                .memory
                .block(g.pointer(0x10), 8 * i, 8)
                .map_or(0, |b| b.pointer(0));
            let Some(s) = self.part("M8 shader", at, 0, 0x40) else {
                continue;
            };
            self.head("shader", at, 0x40);
            // On load the title puts the effect's address in place of the
            // file's effect hash (0x32529E). The parameter list of the file
            // is not kept; the effect's own one is used from then on.
            let effect = s.pointer(0);
            let inside = self.memory.block(effect, 0, 8).map_or(0, |b| b.pointer(0));
            let Some(e) = self.part("M8 effect", inside, 0, 0x58) else {
                continue;
            };
            let all = usize::from(e.byte(4));
            let Some(list) = self.part("M8 parameters", e.pointer(0x50), 0, all * 16) else {
                continue;
            };
            let first: Vec<_> = (0..all.min(8))
                .map(|n| {
                    format!(
                        "{:08X}:{}/{}",
                        list.word(16 * n + 4),
                        list.byte(16 * n + 12),
                        list.half(16 * n + 8)
                    )
                })
                .collect();
            let hash = self.memory.effect_hash(effect);
            self.say(format!(
                "M8 shader {} of {count}: effect {hash}, {} buffers, {} textures, {all} parameters, {} bytes of values, +38 {:04X}, +3A {:04X}, +3C {:08X}, first (name:kind/number) {}",
                i + 1,
                e.byte(0),
                e.byte(1),
                e.half(6),
                s.half(0x38),
                s.half(0x3A),
                s.word(0x3C),
                first.join(" ")
            ));
            for n in (0..all).filter(|n| list.byte(16 * n + 12) == 0) {
                if textures == 0 {
                    break;
                }
                textures -= 1;
                self.texture(
                    list.word(16 * n + 4),
                    s.pointer(0x10),
                    usize::from(list.half(16 * n + 8)) * 8,
                );
            }
        }
    }

    fn texture(&mut self, parameter: u32, list: usize, to: usize) {
        let what = format!("M9 texture {parameter:08X}");
        let Some(p) = self.part(&what, list, to, 8) else {
            return;
        };
        if p.long(0) == 0 {
            self.say(format!("{what}: none"));
            return;
        }
        if parameter == OTHER_TEXTURE {
            self.say(format!("{what}: set, an object of another kind"));
            return;
        }
        let Some(t) = self.part(&what, p.pointer(0) & !BY_NAME, 0, 0x38) else {
            return;
        };
        let kind = t.half(0x10) & 0x1F80;
        self.say(format!(
            "{what}: {}, bit 63 {}, +8 {:08X}, kind {kind:04X}, by name {}, head {:04X?}",
            self.memory.texture_name(t.pointer(0x30)),
            p.long(0) >> 63,
            t.word(8),
            u8::from(kind == 0x980 && t.word(8) == 0),
            (0..12).map(|i| t.half(0x10 + 2 * i)).collect::<Vec<_>>()
        ));
    }

    fn bound(&mut self, what: &str, at: usize) {
        let what = format!("M10 {what}");
        let Some(b) = self.part(&what, at, 0, 0x60) else {
            return;
        };
        let kind = b.byte(0x10);
        let mut line = format!(
            "{what}: type {kind}, margin {}, box {:?} {:?}, +4C {:08X}, +5C {:08X}",
            b.floats::<1>(0x2C)[0],
            b.floats::<3>(0x30),
            b.floats::<3>(0x20),
            b.word(0x4C),
            b.word(0x5C)
        );
        // 6 is a composite. Its children are never composites.
        let more = if kind == 6 && what == "M10 bound" {
            self.memory.block(at, 0, 0xA0)
        } else {
            None
        };
        self.head(
            if more.is_some() { "composite" } else { "bound" },
            at,
            if more.is_some() { 0xA0 } else { 0x70 },
        );
        let Some(more) = more else {
            self.say(line);
            return;
        };
        let count = more.half(0x98);
        line += &format!(", {count} children");
        self.say(line);
        for i in 0..usize::from(count.min(3)) {
            match self.memory.block(more.pointer(0x70), 8 * i, 8) {
                Some(p) => self.bound(&format!("child {}", i + 1), p.pointer(0)),
                None => self.say(format!("M10 child {}: bad", i + 1)),
            }
        }
    }

    /// The class keys computed offline are right for these two (first run).
    /// More of the title's own, to compare further classes with.
    fn signatures(&mut self) {
        let [types, archetype] = CLASSES.map(|c| self.memory.signature(c));
        let more = || {
            let table = self.memory.block(self.memory.image, SIGNATURES, 0x10)?;
            let size = table.word(0).min(0x4000) as usize;
            let entries = self.memory.block(table.pointer(8), 0, size * 8)?;
            Some(
                (0..size)
                    .map(|i| (entries.word(8 * i), entries.word(8 * i + 4)))
                    .filter(|e| e.0 != 0 && !CLASSES.contains(&e.0))
                    .take(24)
                    .map(|e| format!("{:08X}:{:08X}", e.0, e.1))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        let more = more().unwrap_or_else(|| "bad".into());
        self.say(format!(
            "M11 class keys: {:08X} {types}, {:08X} {archetype}; others {more}",
            CLASSES[0], CLASSES[1]
        ));
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

static ON: AtomicBool = AtomicBool::new(false);
static STUDY: Mutex<Option<Study>> = Mutex::new(None);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static FIRST: AtomicU32 = AtomicU32::new(0);
static ALL: AtomicU64 = AtomicU64::new(0);
static OTHER: AtomicU64 = AtomicU64::new(0);
static BUSY: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Where the title is mapped; set in front of the detour.
static MAPPED: AtomicUsize = AtomicUsize::new(0);

/// In place of the title's frame step: counts, then the title's own.
extern "win64" fn frame(a: usize, b: usize, c: usize, d: usize) -> usize {
    // SAFETY: takes nothing and cannot fail.
    let me = unsafe { GetCurrentThreadId() };
    ALL.fetch_add(1, Ordering::Relaxed);
    if FIRST
        .compare_exchange(0, me, Ordering::Relaxed, Ordering::Relaxed)
        .is_err_and(|first| first != me)
    {
        OTHER.fetch_add(1, Ordering::Relaxed);
    }
    let image = MAPPED.load(Ordering::Acquire);
    if image != 0 {
        for ((group, flag), busy) in TASKS.into_iter().zip(&BUSY) {
            // SAFETY: two pointers in the title's mapped image. The title
            // sets both when it starts and follows them itself in this step
            // and in the wait in front of it.
            let running = unsafe {
                let group = ((image + group) as *const usize).read_volatile();
                group != 0 && ((group + flag) as *const u8).read_volatile() & 1 != 0
            };
            busy.fetch_add(u64::from(running), Ordering::Relaxed);
        }
    }
    trial::on_frame();
    // SAFETY: the detour's copy of the function's start, stored before the
    // jump was written. The function takes no arguments; the four registers
    // are passed on all the same.
    let original: extern "win64" fn(usize, usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    original(a, b, c, d)
}

struct Title;

impl Host for Title {
    fn var(&self, name: &str) -> Option<String> {
        larp_core::given::var(name)
    }
    fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
        super::read(at, len)
    }
    fn say(&self, line: &str) {
        tracing::info!("onemodel: {line}");
    }
    fn hook(&self, at: usize, end: usize) -> Result<(), String> {
        // Every part that works in the title hooks this step first.
        places_stand(at - FRAME)?;
        MAPPED.store(at - FRAME, Ordering::Release);
        // SAFETY: the whole function `[at, end)` of this exact build (begin
        // checks it first); `frame` has its shape. The displaced bytes are
        // found by decoding and refused if they hold a branch.
        unsafe { larp_loader::detour_found(at, end, frame as *const () as usize, &ORIGINAL) }
            .map_err(|e| e.to_string())
    }
    fn thread(&self) -> u32 {
        // SAFETY: as above.
        unsafe { GetCurrentThreadId() }
    }
    fn calls(&self) -> Calls {
        Calls {
            first: FIRST.load(Ordering::Relaxed),
            all: ALL.load(Ordering::Relaxed),
            other: OTHER.load(Ordering::Relaxed),
            busy: [0, 1].map(|i: usize| BUSY[i].load(Ordering::Relaxed)),
        }
    }
}

/// Once, with the title mapped at `image`.
pub(crate) fn install(image: usize) {
    if let Some(study) = Study::begin(&Title, image) {
        *STUDY.lock().unwrap_or_else(|e| e.into_inner()) = Some(study);
        ON.store(true, Ordering::Release);
    }
    trial::install(image);
}

/// From the rooms' work; `models` gives the models of the props that stand.
pub(super) fn tick(now: u64, models: impl Fn() -> Vec<u64>) {
    if !ON.load(Ordering::Acquire) {
        return;
    }
    if let Some(study) = STUDY.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        study.tick(&Title, now, models);
        if matches!(study.at, Stage::Done) {
            ON.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    const IMAGE: usize = 0x1_4000_0000;

    /// Made-up memory. No number in it comes from the game's files.
    #[derive(Default)]
    struct Fake {
        vars: Vec<(&'static str, &'static str)>,
        parts: BTreeMap<usize, Vec<u8>>,
        reads: RefCell<Vec<(usize, usize)>>,
        lines: RefCell<Vec<String>>,
        hooks: RefCell<Vec<(usize, usize)>>,
        calls: Cell<Calls>,
    }

    impl Host for Fake {
        fn var(&self, name: &str) -> Option<String> {
            self.vars
                .iter()
                .find(|v| v.0 == name)
                .map(|v| v.1.to_owned())
        }
        fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
            self.reads.borrow_mut().push((at, len));
            let (start, bytes) = self.parts.range(..=at).next_back()?;
            bytes
                .get(at - start..(at - start).checked_add(len)?)
                .map(<[u8]>::to_vec)
        }
        fn say(&self, line: &str) {
            self.lines.borrow_mut().push(line.to_owned());
        }
        fn hook(&self, at: usize, end: usize) -> Result<(), String> {
            self.hooks.borrow_mut().push((at, end));
            Ok(())
        }
        fn thread(&self) -> u32 {
            77
        }
        fn calls(&self) -> Calls {
            self.calls.get()
        }
    }

    impl Fake {
        fn put(&mut self, at: usize, len: usize, fields: &[(usize, &[u8])]) {
            let mut b = vec![0u8; len];
            for (to, bytes) in fields {
                b[*to..to + bytes.len()].copy_from_slice(bytes);
            }
            assert!(self.parts.insert(at, b).is_none());
        }
        fn header(&mut self, stamp: u32) {
            self.put(IMAGE + 0x3C, 4, &[(0, &0x100u32.to_le_bytes())]);
            self.put(
                IMAGE + 0x100,
                0x54,
                &[
                    (0, b"PE\0\0"),
                    (8, &stamp.to_le_bytes()),
                    (0x50, &IMAGE_SIZE.to_le_bytes()),
                ],
            );
        }
        fn asked() -> Self {
            let mut f = Self {
                vars: vec![("PANDAMART_ONE_MODEL", "measure"), ("LARP_TEST_DND", "1")],
                ..Self::default()
            };
            f.header(STAMP);
            f
        }
        fn found(&self, start: &str) -> String {
            self.lines
                .borrow()
                .iter()
                .find(|l| l.starts_with(start))
                .unwrap_or_else(|| panic!("{start}: {:#?}", self.lines.borrow()))
                .clone()
        }
    }

    fn p(v: usize) -> [u8; 8] {
        (v as u64).to_le_bytes()
    }
    fn w(v: u32) -> [u8; 4] {
        v.to_le_bytes()
    }
    fn h(v: u16) -> [u8; 2] {
        v.to_le_bytes()
    }
    fn fl(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// Where the made-up vertices, indices and textures would lie.
    const DATA: usize = 0x7_0000_0000;

    /// A sheet of asset type `kind` in slot 9 of store 5, the store of that
    /// type.
    fn sheet(f: &mut Fake, kind: u8) {
        let key = mm3(PROPS[0]);
        let o = |n: usize| 0x2_0000_0000 + n * 0x1000;
        // The update tasks run, the streaming tasks do not.
        f.put(IMAGE + TASKS[0].0, 8, &[(0, &p(o(40)))]);
        f.put(o(40), 0x700, &[(TASKS[0].1, &[1])]);
        f.put(IMAGE + TASKS[1].0, 8, &[(0, &p(o(41)))]);
        f.put(o(41), 0x500, &[]);
        let (store, other) = if kind == FRAGMENT {
            (FRAGMENTS, DRAWABLES)
        } else {
            (DRAWABLES, FRAGMENTS)
        };
        f.put(IMAGE + other, 0x68, &[(0xC, &w(0x46))]);
        // One bucket, so every key falls into it.
        f.put(
            IMAGE + ARCHETYPE_KEYS,
            0x58,
            &[(4, &w(1)), (0xC, &w(2)), (0x10, &p(o(1))), (0x20, &p(o(2)))],
        );
        f.put(o(1), 16, &[(0, &p(1)), (8, &key.to_le_bytes())]);
        f.put(o(2), 8, &[(0, &w(4)), (4, &w(0x0040_0003))]);
        f.put(
            IMAGE + ARCHETYPES,
            0x68,
            &[(0x38, &p(o(3))), (0x40, &w(16)), (0x60, &p(o(4)))],
        );
        f.put(o(3), 64, &[(48, &p(o(5)))]);
        f.put(o(4), 1, &[(0, &[0b1000])]);
        f.put(
            o(5),
            0xA8,
            &[
                (0x30, &fl(&[-1., -2., 0., 60.])),
                (0x40, &fl(&[1., 2., 0.5])),
                (0x58, &w(5 << 22 | 9)),
                (0x60, &key.to_le_bytes()),
                (0x78, &w(NO_SLOT)),
                (0x84, &[0x20 | kind]),
            ],
        );
        f.put(
            IMAGE + store,
            0x68,
            &[
                (0xC, &w(0x45)),
                (0x38, &p(o(6))),
                (0x40, &w(32)),
                (0x60, &p(o(7))),
            ],
        );
        if kind == FRAGMENT {
            f.put(o(6), 32 * 10, &[(32 * 9, &p(o(42)))]);
            f.put(o(42), 0x20, &[(0x18, &p(o(8)))]);
        } else {
            f.put(o(6), 32 * 10, &[(32 * 9, &p(o(8)))]);
        }
        f.put(o(7), 2, &[(1, &[0b10])]);
        f.put(
            o(8),
            0xE0,
            &[
                (0, &p(IMAGE + DRAWABLE_TABLE)),
                (0x10, &p(o(9))),
                (0x50, &p(o(10))),
                (0x70, &fl(&[99.])),
                (0xC8, &p(o(20))),
            ],
        );
        f.put(o(9), 0x20, &[(0x10, &p(o(14))), (0x18, &h(1))]);
        f.put(o(10), 0x10, &[(0, &p(o(11))), (8, &h(1))]);
        f.put(o(11), 8, &[(0, &p(o(12)))]);
        f.put(
            o(12),
            0x38,
            &[(8, &p(o(13))), (0x18, &p(o(34))), (0x36, &h(1))],
        );
        f.put(o(34), 0x20, &[(0, &fl(&[-1., -2., 0.]))]);
        f.put(o(13), 8, &[(0, &p(o(30)))]);
        f.put(o(30), 0x48, &[(8, &p(o(31))), (0x10, &p(o(32)))]);
        f.put(
            o(31),
            0x48,
            &[
                (8, &w(24)),
                (0xC, &h(0x1020)),
                (0x18, &p(DATA)),
                (0x30, &p(1)),
                (0x38, &p(DATA)),
                (0x40, &p(o(33))),
            ],
        );
        f.put(
            o(32),
            0x48,
            &[
                (8, &w(36)),
                (0xC, &h(2)),
                (0x18, &p(DATA)),
                (0x38, &p(DATA)),
            ],
        );
        f.put(
            o(33),
            0x140,
            &[
                (4 * 4, &w(12)),
                (0xD0, &[12]),
                (0xD4, &[4]),
                (0x104, &[6]),
                (0x108, &[0x1C]),
                (0x138, &w(24 << 10 | 32 << 2 | 1)),
            ],
        );
        f.put(o(14), 8, &[(0, &p(o(15)))]);
        f.put(
            o(15),
            0x40,
            &[
                (0, &p(o(24))),
                (0x10, &p(o(17))),
                // The address in the file, as the title leaves it.
                (0x20, &p(0x5000_0100)),
            ],
        );
        f.put(o(24), 8, &[(0, &p(o(16)))]);
        f.put(
            o(16),
            0x58,
            &[(0, &[1, 2]), (4, &[2]), (6, &h(0x90)), (0x50, &p(o(25)))],
        );
        // A texture (kind 0, number 1), a block of values (kind 3).
        f.put(
            o(25),
            32,
            &[(4, &w(0xAA)), (8, &h(1)), (20, &w(0xBB)), (28, &[3])],
        );
        f.put(IMAGE + EFFECT_BASE, 8, &[(0, &p(o(24) - 0x40))]);
        f.put(IMAGE + EFFECTS, 0x10, &[(0, &w(3)), (8, &p(o(26)))]);
        f.put(
            o(26),
            24,
            &[
                (4, &w(0x40)),
                (8, &w(0xD)),
                (12, &w(0x80)),
                (16, &w(0xE)),
                (20, &w(0x40)),
            ],
        );
        // As the title leaves the address of a texture it found by name.
        f.put(o(17), 16, &[(8, &p(o(18) | BY_NAME))]);
        f.put(o(18), 0x38, &[(0x10, &h(0x0981)), (0x30, &p(o(19)))]);
        f.put(o(19), 0x10, &[(0, &p(5)), (8, &p(o(19) + 0x20))]);
        f.put(o(19) + 0x20, 8, &[(0, b"made_up\0")]);
        f.put(
            o(20),
            0xA0,
            &[(0x10, &[6]), (0x70, &p(o(21))), (0x98, &h(1))],
        );
        f.put(o(21), 8, &[(0, &p(o(22)))]);
        f.put(
            o(22),
            0x70,
            &[(0x10, &[3]), (0x20, &fl(&[1., 2., 0.5, 0.04]))],
        );
        f.put(IMAGE + SIGNATURES, 0x10, &[(0, &w(4)), (8, &p(o(23)))]);
        // CMapTypes would sit at 1, where another class is: it is at 2.
        f.put(
            o(23),
            32,
            &[
                (8, &w(0x55)),
                (12, &w(0x66)),
                (16, &w(CLASSES[0])),
                (20, &w(0x1234)),
            ],
        );
    }

    fn run(f: &Fake) {
        let mut study = Study::begin(f, IMAGE).expect("asked for, and the right build");
        let sheet = || vec![mm3(PROPS[0])];
        study.tick(f, 1_000, || vec![1]);
        study.tick(f, 90_000, sheet);
        f.calls.set(Calls {
            first: 78,
            all: 300,
            ..Calls::default()
        });
        for now in [94_999, 95_000] {
            study.tick(f, now, sheet);
            assert_eq!(
                f.lines.borrow().len(),
                1,
                "only the first line before all models are looked at"
            );
        }
        let ends = (0..=60).find(|n| {
            study.tick(f, 95_001 + n * 1_000, sheet);
            matches!(study.at, Stage::Done)
        });
        assert!(ends.is_some(), "it ends in any case");
        let lines = f.lines.borrow().len();
        assert!(lines <= LINES + 1);
        study.tick(f, 200_000, sheet);
        assert_eq!(f.lines.borrow().len(), lines, "once only");
    }

    #[test]
    fn off_unless_both_variables_have_their_exact_values() {
        let (one, dnd) = ("PANDAMART_ONE_MODEL", "LARP_TEST_DND");
        for vars in [
            vec![],
            vec![(one, "measure")],
            vec![(dnd, "1")],
            vec![(one, "1"), (dnd, "1")],
            vec![(one, ""), (dnd, "1")],
            vec![(one, "Measure"), (dnd, "1")],
            vec![(one, "measure "), (dnd, "1")],
            vec![(one, "measure"), (dnd, "0")],
            vec![(one, "measure"), (dnd, "")],
            vec![(one, "measure"), (dnd, "true")],
        ] {
            let mut f = Fake {
                vars: vars.clone(),
                ..Fake::default()
            };
            f.header(STAMP);
            sheet(&mut f, DRAWABLE);
            assert!(Study::begin(&f, IMAGE).is_none(), "{vars:?}");
            assert!(
                f.reads.borrow().is_empty()
                    && f.hooks.borrow().is_empty()
                    && f.lines.borrow().is_empty(),
                "{vars:?}"
            );
        }
    }

    extern "win64" fn stand_in(a: usize, b: usize, c: usize, d: usize) -> usize {
        a + 10 * b + 100 * c + 1000 * d
    }

    #[test]
    fn the_real_entry_points_stay_off_and_the_hook_only_counts() {
        // This process has no such variable: address 0x10 would be refused or
        // fault if anything were read or hooked.
        assert_eq!(larp_core::given::var("PANDAMART_ONE_MODEL"), None);
        install(0x10);
        tick(1, || panic!("nothing may be asked"));
        assert!(!ON.load(Ordering::Relaxed) && STUDY.lock().unwrap().is_none());
        assert_eq!(
            (ORIGINAL.load(Ordering::Relaxed), Title.calls()),
            (0, Calls::default())
        );

        ORIGINAL.store(stand_in as *const () as usize, Ordering::Release);
        assert_eq!(frame(1, 2, 3, 4), 4321);
        assert_eq!(frame(0, 0, 0, 0), 0);
        std::thread::spawn(|| frame(0, 0, 0, 0)).join().unwrap();
        assert_eq!(
            Title.calls(),
            Calls {
                first: Title.thread(),
                all: 3,
                other: 1,
                busy: [0; 2],
            }
        );
    }

    /// The offsets this file reads are the table's: a table that has each
    /// place there passes, and one that lost a place, or a mod that is off
    /// (every name gives 0), names the first one that is missing.
    #[test]
    fn a_place_the_table_does_not_have_is_named() {
        assert_eq!(missing_place(IMAGE, |image, a| image + a.key()), None);
        assert_eq!(missing_place(IMAGE, |_, _| 0), Some(internal::STREAMING_TASKS_START));
        let lost = internal::DRAWABLE_STORE;
        assert_eq!(missing_place(IMAGE, |image, a| if a == lost { 0 } else { image + a.key() }), Some(lost));
        // Found, and somewhere else than this file reads it.
        assert_eq!(missing_place(IMAGE, |image, a| image + a.key() + usize::from(a == lost) * 8), Some(lost));
        assert_eq!(FRAME, 0xCA_3370);
        assert_eq!(FRAME_END, 0xCA_33D1);
    }

    #[test]
    fn another_build_is_refused_before_any_hook() {
        for stamp in [Some(STAMP + 1), None] {
            let mut f = Fake {
                vars: Fake::asked().vars,
                ..Fake::default()
            };
            if let Some(stamp) = stamp {
                f.header(stamp);
            }
            assert!(Study::begin(&f, IMAGE).is_none());
            assert!(f.hooks.borrow().is_empty());
            assert!(
                f.reads.borrow().iter().all(|r| r.0 < IMAGE + 0x200),
                "only the image's header"
            );
            assert_eq!(f.lines.borrow().len(), 1);
            assert!(f.found("refused").contains("6AF783D4"));
        }
    }

    #[test]
    fn a_made_up_sheet_is_read_field_by_field() {
        let mut f = Fake::asked();
        sheet(&mut f, DRAWABLE);
        f.calls.set(Calls {
            first: 78,
            all: 100,
            ..Calls::default()
        });
        run(&f);
        assert_eq!(*f.hooks.borrow(), [(IMAGE + FRAME, IMAGE + FRAME_END)]);
        assert_eq!(
            f.found("M1"),
            "M1 host: stamp 6AF783D4, image size 0B06D000, script thread 77"
        );
        assert_eq!(
            f.found("M2"),
            "M2 frame step: first thread 78, 200 calls in 5000 ms, 300 in all, 0 on other threads; calls while update tasks ran 0, streaming tasks 0; in the script's call they run: 1 and 0"
        );
        let m3 = f.found("M3");
        assert!(
            m3.contains("box [-1.0, -2.0, 0.0] [1.0, 2.0, 0.5], lod 60")
                && m3.contains("asset 01400009")
                && m3.contains("rt 003FFFFF, +84 22"),
            "{m3}"
        );
        assert!(
            f.found("M4").contains("table title+61fffd0")
                && f.found("M4")
                    .contains("set 10:1 18:0 90:0 A0:0 A8:0 B0:0 C0:0 C8:1 D0:0 D8:0")
        );
        assert_eq!(
            f.found("M5"),
            "M5 level 0: 1 models; +10 0, +30 [00000000, 00010000], +36 1, set 18:1 20:0 28:0"
        );
        assert!(f.found("M6").starts_with("M6 geometry: vertices 24 of 32 bytes (+C 1020, +E 0000, +10 00000000), indices 36 of 2 bytes"));
        assert_eq!(
            f.found("M7"),
            "M7 layout: 0@0 12b type 06, 4@12 4b type 1C; +138 00006081 = 32 bytes, 24 vertices"
        );
        assert!(
            f.found("M8").contains(
                "effect 0000000E, 1 buffers, 2 textures, 2 parameters, 144 bytes of values"
            )
        );
        assert!(f.found("M8").ends_with("000000AA:0/1 000000BB:3/0"));
        assert!(f.found("M9").starts_with(
            "M9 texture 000000AA: made_up, bit 63 1, +8 00000000, kind 0980, by name 1"
        ));
        assert!(
            f.found("M10 bound").contains("type 6") && f.found("M10 bound").ends_with("1 children")
        );
        assert!(f.found("M10 child 1").contains("type 3, margin 0.04"));
        assert_eq!(
            f.found("M11"),
            "M11 class keys: D98BB561 00001234, 82D6FC83 none; others 00000055:00000066"
        );
        assert_eq!(
            f.found("M13"),
            "M13 the house's models, 1 of 1 (name:+84:asset): 00000000:22:01400009"
        );
        assert_eq!(
            f.found("M14"),
            "M14 all models (1 of 1 buckets): kinds 0 to 7: 0 0 1 0 0 0 0 0; with a collision: 0 0 1 0 0 0 0 0; drawables in memory 1, with a bound 1, the simplest: 00000000"
        );
        assert_eq!(
            f.found("M12 bound"),
            "M12 bound (70 bytes): 10:00000003 20:3F800000 24:40000000 28:3F000000 2C:3D23D70A"
        );
        assert!(
            f.found("M12 vertices")
                .ends_with("(18 bytes): 8:00000018 C:00001020; set 28:0 30:1")
        );
        assert_eq!(f.lines.borrow().len(), 16 + 11);
        assert!(f.lines.borrow().iter().all(|l| !l.contains("bad")));
        // Vertex, index and texture data are never touched, nor the words
        // which point at them.
        assert!(f.reads.borrow().iter().all(|&(at, _)| at < DATA));
        for buffer in [31, 32].map(|n| 0x2_0000_0000 + n * 0x1000) {
            assert!(
                f.reads
                    .borrow()
                    .iter()
                    .all(|&(at, len)| at + len <= buffer + 0x18
                        || at >= buffer + 0x40
                        || (at, len) == (buffer + 0x28, 0x10))
            );
        }
    }

    #[test]
    fn a_texture_name_is_found_in_all_three_forms() {
        let mut f = Fake::asked();
        let o = |n: usize| 0x2_0000_0000 + n * 0x1000;
        // The text itself; a hash, then a pointer to the text; only a hash.
        f.put(o(1), 0x18, &[(8, b"in_place\0")]);
        f.put(o(2), 0x10, &[(0, &p(o(3) | 6)), (8, &w(0xABC))]);
        f.put(o(3), 0x10, &[(0, &p(5)), (8, &p(o(4)))]);
        f.put(o(4), 0x10, &[(0, b"elsewhere\0")]);
        f.put(o(5), 0x10, &[(0, &p(6)), (8, &w(0xABC))]);
        let memory = Memory {
            host: &f,
            image: IMAGE,
        };
        assert_eq!(memory.texture_name(o(1)), "in_place");
        assert_eq!(memory.texture_name(o(2)), "elsewhere");
        assert_eq!(memory.texture_name(o(5)), "00000ABC");
        assert_eq!(memory.texture_name(0), "none");
        assert_eq!(memory.texture_name(o(9)), "bad");
    }

    #[test]
    fn the_added_lines_come_last_and_never_push_out_one_of_the_plan() {
        let mut f = Fake::asked();
        sheet(&mut f, DRAWABLE);
        run(&f);
        let lines = f.lines.borrow().clone();
        let first = lines.iter().position(|l| l.starts_with("M12")).unwrap();
        assert!(lines[..first].iter().any(|l| l.starts_with("M11")));
        assert!(lines[first..].iter().all(|l| l.starts_with("M12")));
        // With only some lines left, the lines of the plan get them.
        let memory = || Memory {
            host: &f,
            image: IMAGE,
        };
        for left in 0..lines.len() {
            f.lines.borrow_mut().clear();
            let mut log = Log {
                memory: memory(),
                left,
                heads: Vec::new(),
                mark: "",
                short: false,
            };
            log.prop("found", mm3(PROPS[0]));
            log.raw();
            let plan = &lines[7..first];
            let got = f.lines.borrow();
            assert!(got.len() <= left);
            let n = left.min(plan.len());
            assert_eq!(got[..n], plan[..n], "{left} lines left");
        }
    }

    #[test]
    fn every_missing_part_is_a_bad_line_and_never_more() {
        let full = |f: &mut Fake| sheet(f, DRAWABLE);
        let mut whole = Fake::asked();
        full(&mut whole);
        // Without each part in turn, and with each part full of ones.
        let needed = |k: usize| k >= IMAGE + 0x200 && k != IMAGE + FRAGMENTS;
        for &gone in whole.parts.keys().filter(|&&k| needed(k)) {
            let mut f = Fake::asked();
            full(&mut f);
            f.parts.remove(&gone);
            run(&f);
            assert!(
                f.lines
                    .borrow()
                    .iter()
                    .any(|l| ["bad", "not found", "not loaded"]
                        .iter()
                        .any(|w| l.contains(w))),
                "{gone:x}: {:#?}",
                f.lines.borrow()
            );
            let mut f = Fake::asked();
            full(&mut f);
            f.parts.get_mut(&gone).unwrap().fill(0xFF);
            run(&f);
        }
    }

    #[test]
    fn the_short_list_is_only_what_is_still_missing() {
        let mut f = Fake::asked();
        f.vars[0].1 = "load+textures";
        sheet(&mut f, DRAWABLE);
        let mut study = Study::begin(&f, IMAGE).unwrap();
        let sheet = || vec![mm3(PROPS[0])];
        for now in [0, WAIT - 1] {
            study.tick(&f, now, sheet);
        }
        assert_eq!(f.lines.borrow().len(), 1);
        study.tick(&f, WAIT, sheet);
        assert!(matches!(study.at, Stage::Done) && f.hooks.borrow().is_empty());
        let lines = f.lines.borrow();
        let starts: Vec<_> = lines
            .iter()
            .map(|l| l.split([' ', ':']).next().unwrap())
            .collect();
        assert_eq!(starts[..5], ["on", "M1", "M3", "M3f", "M9f"], "{lines:#?}");
        assert_eq!(lines[2], "M3 archetype mint_rug_08a: not found by its key");
        // It is the one which the second run logged.
        assert_eq!(mm3(RUG), 0x0630_70B4_0555_E415);
        assert!(starts.len() == 16 && starts[5..].iter().all(|s| *s == "M12"));
    }

    #[test]
    fn the_texture_of_another_kind_is_not_followed() {
        let mut f = Fake::asked();
        let at = 0x2_0000_0000;
        f.put(at, 16, &[(8, &p(DATA | BY_NAME))]);
        let mut log = Log::new(
            Memory {
                host: &f,
                image: IMAGE,
            },
            true,
        );
        log.texture(OTHER_TEXTURE, at, 8);
        log.texture(OTHER_TEXTURE, at, 0);
        assert_eq!(
            *f.lines.borrow(),
            [
                "M9 texture 2C8D7182: set, an object of another kind",
                "M9 texture 2C8D7182: none"
            ]
        );
        assert!(f.reads.borrow().iter().all(|r| r.0 < DATA));
    }

    #[test]
    fn a_fragment_is_read_through_its_drawable() {
        let mut f = Fake::asked();
        sheet(&mut f, FRAGMENT);
        run(&f);
        assert!(f.found("M14").contains("kinds 0 to 7: 0 1 0 0 0 0 0 0;"));
        assert!(f.found("M14").ends_with("the simplest: none"));
        assert!(f.found("M3f").contains("+84 21"));
        assert!(f.found("M4f drawable").contains("table title+61fffd0"));
        assert!(f.found("M9f").contains("made_up"));
        f.found("M12 drawable");
        // Its collision is not the drawable's: +0xC8 is something else there.
        assert!(!f.lines.borrow().iter().any(|l| l.starts_with("M10")));
        let lines = f.lines.borrow();
        assert!(
            lines
                .iter()
                .all(|l| !l.starts_with("M3 ") && !l.contains("bad"))
        );
    }

    #[test]
    fn furniture_that_is_a_solid_drawable_is_named() {
        assert!(furniture().len() > 500);
        for (kind, line) in [
            (
                DRAWABLE,
                "1 of 2 models known; fragments 0, drawables 1, of these with a collision 1: prop_am_drywall_sheet_01a",
            ),
            (
                FRAGMENT,
                "1 of 2 models known; fragments 1, drawables 0, of these with a collision 0: ",
            ),
        ] {
            let mut f = Fake::asked();
            sheet(&mut f, kind);
            let mut log = Log {
                memory: Memory {
                    host: &f,
                    image: IMAGE,
                },
                left: 1,
                heads: Vec::new(),
                mark: "",
                short: false,
            };
            log.furniture(&["not_there", PROPS[0]]);
            assert_eq!(f.found("M15"), format!("M15 furniture list: {line}"));
        }
    }

    #[test]
    fn the_simplest_drawable_is_taken_and_one_of_the_house_first() {
        let mut f = Fake::asked();
        sheet(&mut f, DRAWABLE);
        let memory = Memory {
            host: &f,
            image: IMAGE,
        };
        let sheet = mm3(PROPS[0]);
        for (models, strange) in [(vec![sheet, sheet, 7], false), (vec![7], true)] {
            let mut search = Search::new(&memory, 0, String::new(), models);
            assert!(search.go_on(&memory));
            assert_eq!(search.best, [((strange, 1, 1), sheet)]);
        }
    }
}
