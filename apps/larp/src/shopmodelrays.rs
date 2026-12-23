//! Does the ray tracing of the title have a model? For the loading tests of
//! the study in shoponemodel.rs: looks up the record that the title keeps of
//! each mesh it has built a structure for, and says what is in it (R4 to R6).
//! It only reads memory, through `Memory`. Nothing in the title is called.
//!
//! The title finds a record by a number which it works out from two pointers,
//! the mesh in a level of the drawable and the drawable's materials
//! (0x4DE62D0). `key` does the same.
//!
//! The table has two halves. In each frame the title moves the records it
//! needs again from one half to the other and then empties the first one
//! (0x291A00, 0x54933C0). So a record that is there was asked for in this
//! frame or in the one before. It does so on other threads while we look, so
//! a look counts only if the table is still the same after it.

use super::{Block, Host, Memory, stock};

/// The heads of the two halves: number of buckets, entries in use, and where
/// the buckets are; and which half the title fills (0x291A00).
const HALVES: usize = 0x840_D850;
const FILLED: usize = 0x840_D8A8 - HALVES;
/// A bucket has a mark for each of its places, then the entries: the key, and
/// the record of 0x70 bytes, which has the key as well.
const PLACES: usize = 16;
const ENTRY: usize = 0x78;
const BUCKET: usize = PLACES + PLACES * ENTRY;
/// The mark of a place that was never used. The search ends at a bucket that
/// has one (0x326D6E3).
const EMPTY: u8 = 0x80;
/// More buckets than this, or so many full ones in a row, and the table is not
/// what we take it for.
const BUCKETS: u32 = 0x1_0000;
const ROW: u32 = 64;
/// The levels of a drawable, and the most meshes looked at in one.
const LEVELS: [usize; 4] = [0x50, 0x58, 0x60, 0x68];
const MESHES: u16 = 8;
/// A mesh without this bit at +0x34 is left out (0x3263A5B).
const IN_RAYS: u16 = 0x20;
/// The title has records of several kinds for one mesh. The ordinary one is 0.
const KINDS: u32 = 3;
/// In a record: made from a file, not from the mesh.
const FROM_FILE: u32 = 0x200;
/// How often one call looks at most.
const LOOKS: u32 = 20;

fn two(a: u64, b: u64) -> u64 {
    const BY: u64 = 0x9DDF_EA08_EB38_2D69;
    let first = (a ^ b).wrapping_mul(BY);
    let second = (b ^ first ^ first >> 47).wrapping_mul(BY);
    (second ^ second >> 47).wrapping_mul(BY)
}

/// As 0x4DE62D0, for the kinds below 4.
fn key(mesh: usize, materials: usize, kind: u32) -> u64 {
    const MORE: u64 = 0x651E_95C4_D06F_BFB1;
    let both = two((materials as u64).wrapping_add(MORE), mesh as u64);
    two(both.wrapping_add(MORE), 0x0100_0000 << kind)
}

/// Where a key belongs: seven bits for the mark, then the bucket (0x326D62A).
fn spread(key: u64) -> u64 {
    let a = (key ^ key >> 33).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    let b = (a ^ a >> 33).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    b ^ b >> 33
}

#[derive(Debug, PartialEq)]
enum Stop {
    /// The title was at work on it. Look again.
    Moving,
    /// It is not as it was read in the program.
    Other(String),
}

fn other(what: &str) -> impl Fn() -> Stop + '_ {
    move || Stop::Other(format!("{what} cannot be read"))
}

#[derive(Clone, Copy, Debug)]
struct Half {
    buckets: u32,
    used: u32,
    at: usize,
}

#[derive(Clone, Copy, Debug)]
struct Table {
    filled: usize,
    halves: [Half; 2],
}

impl Table {
    fn read(memory: &Memory<impl Host>) -> Result<Self, Stop> {
        let b = memory.block(memory.image, HALVES, FILLED + 4);
        let b = b.ok_or_else(other("the table"))?;
        let table = Self {
            filled: b.word(FILLED) as usize,
            halves: [0, 16].map(|i| Half {
                buckets: b.word(i),
                used: b.word(i + 4),
                at: b.pointer(i + 8),
            }),
        };
        let good = |h: &Half| {
            let n = h.buckets;
            n == 0 || n.is_power_of_two() && n <= BUCKETS && h.used <= n * PLACES as u32
        };
        if table.filled > 1 || !table.halves.iter().all(good) {
            return Err(Stop::Other(format!("no such table: {table:X?}")));
        }
        Ok(table)
    }

    /// Entries come and go all the time. That alone does not lose one.
    fn same(&self, new: &Self) -> bool {
        let place = |t: &Self| (t.filled, t.halves.map(|h| (h.buckets, h.at)));
        place(self) == place(new)
    }

    /// The entry with this key, and whether it is in the half that is filled.
    fn find(&self, memory: &Memory<impl Host>, key: u64) -> Result<Option<(bool, Block)>, Stop> {
        let spread = spread(key);
        let mark = (spread & 0x7F) as u8;
        // The title copies a record before it takes the old one away. In this
        // order we cannot miss it.
        for half in [1 - self.filled, self.filled] {
            let Half { buckets, at, .. } = self.halves[half];
            for i in 0..buckets {
                if i == ROW {
                    return Err(Stop::Other(format!("{ROW} full buckets in a row")));
                }
                let n = (spread as u32 >> 7).wrapping_add(i) & (buckets - 1);
                let to = BUCKET * n as usize;
                let b = memory.block(at, to, BUCKET);
                let b = b.ok_or_else(other("a bucket"))?;
                for place in (0..PLACES).filter(|&p| b.byte(p) == mark) {
                    let e = PLACES + ENTRY * place;
                    if b.long(e) != key {
                        continue;
                    }
                    // A new entry has its key first and the rest later.
                    let again = memory.block(at, to + e, ENTRY);
                    return match again {
                        Some(a) if a.0 == b.0[e..e + ENTRY] && a.long(0x10) == key => {
                            Ok(Some((half == self.filled, a)))
                        }
                        _ => Err(Stop::Moving),
                    };
                }
                if (0..PLACES).any(|p| b.byte(p) == EMPTY) {
                    break;
                }
            }
        }
        Ok(None)
    }
}

/// What the title keeps of one mesh.
#[derive(Clone, Debug, PartialEq)]
struct Record {
    /// Level, number in it, and kind.
    mesh: [usize; 3],
    filled: bool,
    from_file: bool,
    /// Where the structure is, and its bytes: as built, and the smaller copy
    /// that takes its place some frames later (0x293993, 0x2938E5).
    built: (u64, u64),
    copy: (u64, u64),
    /// What the build needs beside it. 0 until the host has said how much.
    working: u32,
    parts: u32,
    /// Its first record for hits in the table of this frame (0x3267B96).
    first: u16,
}

/// Where a model is in the scene of this frame.
pub(super) struct Place {
    pub first: u16,
    pub structures: Vec<usize>,
}

/// None if it is not there, or while the title is at work on it.
pub(super) fn scene(memory: &Memory<impl Host>, model: u64) -> Option<Place> {
    let records = look(memory, model).ok()?.records;
    let r = records
        .into_iter()
        .find(|r| r.filled && r.ready() && r.first != u16::MAX)?;
    let structures = [r.built.0, r.copy.0].into_iter().filter(|a| *a != 0);
    Some(Place {
        first: r.first,
        structures: structures.map(|a| a as usize).collect(),
    })
}

impl Record {
    fn new(mesh: [usize; 3], (filled, entry): (bool, Block)) -> Self {
        // The record is behind the key.
        let e = &entry;
        Self {
            mesh,
            filled,
            from_file: e.word(8) & FROM_FILE != 0,
            built: (e.long(0x20), e.word(0x38).into()),
            copy: (e.long(0x28), e.long(0x40) & 0xFFFF_FFFF_FFFF),
            working: e.word(0x3C),
            parts: e.word(0x48) & 0x1FFF,
            first: e.half(0xA),
        }
    }

    /// The title's own test before it puts a mesh into the scene (0x326D729).
    fn ready(&self) -> bool {
        self.built.0 != 0 || self.copy.0 != 0
    }

    fn line(&self) -> String {
        let [level, number, kind] = self.mesh;
        let from = match self.from_file {
            true => "from a file (bit 200 is 1)",
            false => "built from the mesh (bit 200 is 0)",
        };
        let what = match (self.built, self.copy) {
            ((0, _), (0, _)) if self.working == 0 => {
                "NO structure and no sizes: not built yet, or the host refused the mesh".into()
            }
            ((0, _), (0, _)) => "NO structure, but sizes: there was no memory for it".into(),
            ((0, _), (at, size)) => format!("{size} bytes at {at:X}, the smaller copy"),
            ((at, size), _) => format!("{size} bytes at {at:X}, as built"),
        };
        format!(
            "level {level}, mesh {number}, kind {kind}, {} half; R5 {from}; R6 {what}, parts {}, working memory {}",
            if self.filled { "new" } else { "old" },
            self.parts,
            self.working
        )
    }
}

/// What one look finds.
#[derive(Debug, PartialEq)]
struct Seen {
    meshes: usize,
    /// How many of them have the bit for rays.
    in_rays: usize,
    /// Entries in both halves, of all models.
    used: [u32; 2],
    records: Vec<Record>,
}

/// Looks for all meshes of a model once.
fn look(memory: &Memory<impl Host>, model: u64) -> Result<Seen, Stop> {
    let at = stock::drawable(memory, model).map_err(Stop::Other)?;
    let meshes = || {
        let d = memory.block(at, 0, 0x70)?;
        let mut all = Vec::new();
        for (level, to) in LEVELS.into_iter().enumerate() {
            if d.pointer(to) == 0 {
                continue;
            }
            let list = memory.block(d.pointer(to), 0, 0x10)?;
            for n in 0..usize::from(list.half(8).min(MESHES)) {
                let mesh = memory.block(list.pointer(0), 8 * n, 8)?.pointer(0);
                let marks = memory.block(mesh, 0x34, 2)?.half(0);
                all.push((level, n, mesh, marks & IN_RAYS != 0));
            }
        }
        Some((d.pointer(0x10), all))
    };
    let (materials, meshes) = meshes().ok_or_else(other("the model"))?;
    let table = Table::read(memory)?;
    let find = || -> Result<_, Stop> {
        let mut records = Vec::new();
        for &(level, n, mesh, _) in &meshes {
            for kind in 0..KINDS {
                let found = table.find(memory, key(mesh, materials, kind))?;
                records.extend(found.map(|e| Record::new([level, n, kind as usize], e)));
            }
        }
        Ok(records)
    };
    let records = find();
    if !table.same(&Table::read(memory)?) {
        return Err(Stop::Moving);
    }
    Ok(Seen {
        meshes: meshes.len(),
        in_rays: meshes.iter().filter(|m| m.3).count(),
        used: table.halves.map(|h| h.used),
        records: records?,
    })
}

/// How many looks it took, how many of them did not count, and the last that
/// did. Looks again while the title is at work on the table, and also if there
/// is no record: one that is just being put into a larger table is not there
/// for a moment.
fn looks(memory: &Memory<impl Host>, model: u64) -> (u32, u32, Result<Seen, String>) {
    let mut moving = 0;
    let mut end = Err("the title moved the table each time".into());
    for n in 1..=LOOKS {
        match look(memory, model) {
            Ok(seen) if !seen.records.is_empty() => return (n, moving, Ok(seen)),
            Ok(seen) => end = Ok(seen),
            Err(Stop::Moving) => moving += 1,
            Err(Stop::Other(why)) => return (n, moving, Err(why)),
        }
    }
    (LOOKS, moving, end)
}

/// One line for the log about each of these models: label, and the key of its
/// name. The first is the control, a stock model that stands in the same hall.
/// It must have a record, or there is no verdict on the others.
///
/// Says what is there now, on any thread, and does not wait. A model that has
/// just been put up has no record yet. So call it some seconds later, and once
/// more before the models go.
pub(super) fn lines(memory: &Memory<impl Host>, models: &[(&str, u64)]) -> Vec<String> {
    let mut control = None;
    let one = |&(label, model): &(&str, u64)| {
        let (looks, moving, end) = looks(memory, model);
        let found = end.as_ref().is_ok_and(|s| !s.records.is_empty());
        let first = control.is_none();
        let works = *control.get_or_insert(found);
        let line = match &end {
            Ok(seen) if found => {
                let ready = seen.records.iter().find(|r| r.ready());
                let record = ready.unwrap_or(&seen.records[0]);
                format!("R4 found, {} in all: {}", seen.records.len(), record.line())
            }
            _ if !works && !first => "no verdict, the control has no record".into(),
            Ok(seen) => format!(
                "R4 no record; {} of {} meshes have the bit for rays, the title has {} and {} records of all models",
                seen.in_rays, seen.meshes, seen.used[0], seen.used[1]
            ),
            Err(why) => format!("R4 not known: {why}"),
        };
        let more = match (first, works, found) {
            (true, true, _) => "; this is the control, so the look-up works",
            (true, false, _) => "; this is the control, so there is no verdict on the others",
            (false, false, true) => "; found although the control has none",
            _ => "",
        };
        format!("rays, {label}: {line}; look {looks}, {moving} while the table moved{more}")
    };
    models.iter().map(one).collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::draw;
    use super::super::stock::tests::{IMAGE, Parts, made_up_rug};
    use super::super::{Calls, DRAWABLES, mm3};
    use super::*;
    use std::cell::Cell;

    const HEAP: usize = 0x2_0000_0000;
    const MODEL: usize = 0x3_0000_0000;
    const TABLE: usize = 0x8_0000_0000;
    const NAME: &str = "pm_test_b1";

    fn memory<H: Host>(host: &H) -> Memory<'_, H> {
        Memory { host, image: IMAGE }
    }

    /// Both halves of the title's table, with so many empty buckets each.
    pub(in super::super) fn table(p: &Parts, buckets: [u32; 2]) {
        p.put(IMAGE + HALVES, &[0; FILLED + 4]);
        for (i, n) in buckets.into_iter().enumerate() {
            let at = TABLE + 0x1_0000_0000 * i;
            p.word(IMAGE + HALVES + 16 * i, n);
            p.long(IMAGE + HALVES + 16 * i + 8, at);
            let mut bucket = [0; BUCKET];
            bucket[..PLACES].fill(EMPTY);
            p.put(at, &bucket.repeat(n as usize));
        }
    }

    /// A record of a structure of 0x900 bytes for one part.
    fn built() -> [u8; 0x70] {
        let mut r = [0; 0x70];
        r[0x18..0x20].copy_from_slice(&0x12_3456_7800u64.to_le_bytes());
        r[0x30..0x34].copy_from_slice(&0x900u32.to_le_bytes());
        r[0x34..0x38].copy_from_slice(&0x400u32.to_le_bytes());
        r[0x40..0x44].copy_from_slice(&0x1_4001u32.to_le_bytes());
        r
    }

    /// As the title does it. Gives the place of the entry.
    fn add(p: &Parts, half: usize, key: u64, record: &[u8; 0x70]) -> usize {
        let head = Block(p.read(IMAGE + HALVES + 16 * half, 16).unwrap());
        let (n, x) = (head.word(0), spread(key));
        for i in 0..n {
            let bucket = ((x as u32 >> 7).wrapping_add(i) & (n - 1)) as usize;
            let at = head.pointer(8) + BUCKET * bucket;
            let marks = p.read(at, PLACES).unwrap();
            if let Some(place) = marks.iter().position(|&m| m == EMPTY) {
                p.write(at + place, &[(x & 0x7F) as u8]);
                p.word(IMAGE + HALVES + 16 * half + 4, head.word(4) + 1);
                let e = at + PLACES + ENTRY * place;
                p.write(e + 8, record);
                p.long(e, key as usize);
                p.long(e + 0x10, key as usize);
                return e;
            }
        }
        panic!("full");
    }

    /// The first mesh of a loaded model and its materials.
    fn pointers(p: &Parts, at: usize) -> [usize; 2] {
        [p.see(p.see(p.see(at + 0x50))), p.see(at + 0x10)]
    }

    /// The title has this model in its scene for rays, if it is loaded.
    pub(in super::super) fn in_scene(p: &Parts, model: u64) {
        if let Ok(at) = stock::drawable(&memory(p), model) {
            let [mesh, materials] = pointers(p, at);
            add(p, 0, key(mesh, materials, 0), &built());
        }
    }

    /// A model of ours is loaded, and the table is empty. Gives its key.
    fn stand(buckets: [u32; 2]) -> (Parts, u64) {
        let p = Parts::default();
        p.store(DRAWABLES, HEAP);
        p.effect(HEAP + 0x30_0000, false, 0x12);
        p.archetypes(HEAP + 0x40_0000);
        let model = made_up_rug(true);
        p.archetype(mm3(NAME), 0x2A, 3 << 22 | 1, model.size());
        p.loaded(&draw::checked(&model).unwrap().0, MODEL);
        p.fill(DRAWABLES, 1, MODEL);
        table(&p, buckets);
        let [mesh, materials] = pointers(&p, MODEL);
        (p, key(mesh, materials, 0))
    }

    fn records(p: &impl Host) -> Vec<Record> {
        look(&memory(p), mm3(NAME)).unwrap().records
    }

    /// Worked out by the instructions of the title.
    #[test]
    fn the_key_is_the_title_s() {
        let of = |kind| key(0x1122_3344_5566_7788, 0x99AA_BBCC_DDEE_FF00, kind);
        assert_eq!(of(0), 0xDA40_E11A_DF56_CE76);
        assert_eq!(of(2), 0xAF5A_7C76_BA37_C9B9);
        assert_eq!(spread(of(0)), 0xEDEF_F8F9_1756_2126);
        assert_eq!((BUCKET, IMAGE + HALVES + FILLED), (0x790, 0x1_4840_D8A8));
    }

    #[test]
    fn a_record_is_found_in_either_half() {
        for (filled, half) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let (p, key) = stand([4, 8]);
            p.word(IMAGE + HALVES + FILLED, filled);
            add(&p, half, key, &built());
            let wanted = Record {
                mesh: [0; 3],
                filled: filled as usize == half,
                from_file: false,
                built: (0x12_3456_7800, 0x900),
                copy: (0, 0),
                working: 0x400,
                parts: 1,
                first: 0,
            };
            assert!(wanted.ready());
            assert_eq!(records(&p), [wanted]);
        }
        // Another kind, in a half beside one that has no buckets yet.
        let (p, _) = stand([0, 1]);
        let [mesh, materials] = pointers(&p, MODEL);
        add(&p, 1, super::key(mesh, materials, 2), &built());
        assert_eq!(records(&p)[0].mesh, [0, 0, 2]);
    }

    /// Full buckets, taken-away entries and equal marks do not stop the search.
    #[test]
    fn a_record_is_found_behind_a_full_bucket() {
        let (p, key) = stand([2, 0]);
        let first = (spread(key) as u32 >> 7 & 1) as usize;
        let at = TABLE + BUCKET * first;
        p.write(at, &[(spread(key) & 0x7F) as u8; PLACES]);
        p.write(at + 3, &[0xFE]);
        let e = add(&p, 0, key, &built());
        assert_eq!(e, TABLE + BUCKET * (1 - first) + PLACES);
        assert!(records(&p)[0].ready());
        // One place there that was never used, and the title stops as well.
        p.write(at + 3, &[EMPTY]);
        assert_eq!(records(&p), []);
    }

    #[test]
    fn what_the_record_holds_is_told_apart() {
        let line = |change: &dyn Fn(&mut [u8; 0x70])| {
            let (p, key) = stand([1, 1]);
            let mut r = built();
            change(&mut r);
            add(&p, 0, key, &r);
            let r = records(&p).remove(0);
            (r.ready(), r.line())
        };
        let has = |(ready, line): (bool, String), wanted: bool, parts: &[&str]| {
            assert_eq!(ready, wanted, "{line}");
            assert!(parts.iter().all(|p| line.contains(p)), "{line}");
        };
        let as_built = "R6 2304 bytes at 1234567800, as built, parts 1, working memory 1024";
        has(line(&|_| {}), true, &["(bit 200 is 0)", as_built]);
        has(line(&|r| r[1] = 6), true, &["from a file (bit 200 is 1)"]);
        // The smaller copy. The upper bits of its size are something else.
        let copied = line(&|r| {
            r[0x18..0x20].fill(0);
            r[0x30..0x34].fill(0);
            r[0x20..0x28].copy_from_slice(&0x55_0000u64.to_le_bytes());
            r[0x38..0x40].copy_from_slice(&0xABCD_0000_0000_0480u64.to_le_bytes());
        });
        has(copied, true, &["1152 bytes at 550000, the smaller copy"]);
        let no_memory = line(&|r| r[0x18..0x20].fill(0));
        has(no_memory, false, &["NO structure, but sizes"]);
        let refused = line(&|r| r[0x18..0x38].fill(0));
        has(refused, false, &["NO structure and no sizes"]);
    }

    #[test]
    fn no_record_is_no_record() {
        let (p, key) = stand([4, 4]);
        let seen = look(&memory(&p), mm3(NAME)).unwrap();
        assert_eq!((seen.records.len(), seen.used), (0, [0, 0]));
        assert!(seen.meshes > 0 && seen.in_rays == seen.meshes);
        // The same mark in the same bucket, but another key.
        let e = add(&p, 0, key, &built());
        p.long(e, key as usize ^ 1);
        assert_eq!(records(&p), []);
        let seen = look(&memory(&p), mm3(NAME)).unwrap();
        assert_eq!(seen.used, [1, 0]);
        let unknown = look(&memory(&p), mm3("pm_test_b2")).unwrap_err();
        assert!(matches!(unknown, Stop::Other(_)));
    }

    #[test]
    fn another_table_is_not_searched() {
        let head = IMAGE + HALVES;
        let stop = |change: &dyn Fn(&Parts)| {
            let (p, _) = stand([4, 4]);
            change(&p);
            match look(&memory(&p), mm3(NAME)) {
                Err(Stop::Other(why)) => why,
                other => panic!("{other:?}"),
            }
        };
        for (at, v) in [(FILLED, 2), (0, 3), (16, 2 * BUCKETS), (4, 65)] {
            assert!(stop(&|p| p.word(head + at, v)).starts_with("no such table"));
        }
        let why = stop(&|p| p.long(head + 8, 0x9_9000_0000));
        assert_eq!(why, "a bucket cannot be read");
        // No place in it was never used.
        let full = stop(&|p| {
            table(p, [128, 128]);
            p.put(TABLE + 0x1_0000_0000, &vec![0; 128 * BUCKET]);
        });
        assert_eq!(full, "64 full buckets in a row");
    }

    /// Something happens to the title's memory in front of one of the reads.
    struct Busy<F: Fn(&Parts)> {
        parts: Parts,
        wait: Cell<u32>,
        what: F,
    }

    impl<F: Fn(&Parts)> Host for Busy<F> {
        fn var(&self, _: &str) -> Option<String> {
            None
        }
        fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
            self.wait.set(self.wait.get().wrapping_sub(1));
            if self.wait.get() == 0 {
                (self.what)(&self.parts);
            }
            self.parts.read(at, len)
        }
        fn say(&self, _: &str) {}
        fn hook(&self, _: usize, _: usize) -> Result<(), String> {
            unreachable!()
        }
        fn thread(&self) -> u32 {
            1
        }
        fn calls(&self) -> Calls {
            Calls::default()
        }
    }

    /// The change at each read of a look in turn. Gives how many looks found
    /// the record, and how many said that it moved.
    fn at_each_read(before: impl Fn(&Parts, u64), change: impl Fn(&Parts, u64)) -> [u32; 2] {
        let mut ends = [0; 2];
        for wait in 1.. {
            let (parts, key) = stand([4, 4]);
            before(&parts, key);
            let busy = Busy {
                parts,
                wait: Cell::new(wait),
                what: |p: &Parts| change(p, key),
            };
            match look(&memory(&busy), mm3(NAME)) {
                Ok(seen) => {
                    assert_eq!(seen.records.len(), 1, "missed at read {wait}");
                    ends[0] += 1;
                }
                Err(Stop::Moving) => ends[1] += 1,
                Err(other) => panic!("at read {wait}: {other:?}"),
            }
            // The look was over before the change.
            if busy.wait.get() as i32 > 0 {
                break;
            }
        }
        ends
    }

    /// Whenever it happens, the record is found or it is said to move.
    #[test]
    fn a_table_that_is_being_moved_never_looks_empty() {
        let take = |p: &Parts, half: usize, key: u64| {
            let x = spread(key);
            let at = TABLE + 0x1_0000_0000 * half;
            let at = at + BUCKET * (x as u32 >> 7 & 3) as usize;
            p.write(at, &[0xFE]);
        };
        let old = |p: &Parts, key: u64| _ = add(p, 1, key, &built());
        // From one half into the other: always found.
        let [found, moving] = at_each_read(old, |p, key| {
            add(p, 0, key, &built());
            take(p, 1, key);
        });
        assert!(found > 4 && moving == 0, "{found} {moving}");
        // The halves change places, and the old one is emptied.
        let [found, moving] = at_each_read(
            |p, key| _ = add(p, 0, key, &built()),
            |p, key| {
                p.word(IMAGE + HALVES + FILLED, 1);
                add(p, 1, key, &built());
                take(p, 0, key);
            },
        );
        assert!(found > 0 && moving > 0, "{found} {moving}");
        // The half gets larger: new buckets with the same entries.
        let [found, moving] = at_each_read(old, |p, key| {
            table(p, [4, 16]);
            add(p, 1, key, &built());
        });
        assert!(found > 0 && moving > 0, "{found} {moving}");
        // The entry is filled in: its key, then the rest.
        let [found, moving] = at_each_read(
            |p, key| {
                let e = add(p, 1, key, &[0; 0x70]);
                p.long(e + 0x10, 0);
            },
            |p, key| {
                let at = TABLE + 0x1_0000_0000 + BUCKET * (spread(key) as u32 >> 7 & 3) as usize;
                p.write(at + PLACES + 8, &built());
                p.long(at + PLACES + 0x10, key as usize);
            },
        );
        assert!(found > 0 && moving > 0, "{found} {moving}");
    }

    const CONTROL: &str = "mint_grill_commercial_01a";

    /// What is said if these two have a record.
    fn both(control: bool, ours: bool) -> Vec<String> {
        let (p, _) = stand([4, 4]);
        let stock = MODEL + 0x1000_0000;
        p.archetype(mm3(CONTROL), 0x2A, 3 << 22 | 2, [[0.; 3]; 2]);
        p.loaded(&draw::checked(&made_up_rug(true)).unwrap().0, stock);
        p.fill(DRAWABLES, 2, stock);
        for (name, wanted) in [(CONTROL, control), (NAME, ours)] {
            if wanted {
                in_scene(&p, mm3(name));
            }
        }
        lines(
            &memory(&p),
            &[("the grill", mm3(CONTROL)), ("ours", mm3(NAME))],
        )
    }

    #[test]
    fn without_a_record_of_the_control_there_is_no_verdict() {
        let is = |line: &str, start: &str, end: &str| {
            assert!(line.starts_with(start) && line.ends_with(end), "{line}");
        };
        let works = "; look 1, 0 while the table moved; this is the control, so the look-up works";
        let all = both(true, true);
        assert_eq!(all.len(), 2);
        is(
            &all[0],
            "rays, the grill: R4 found, 1 in all: level 0, ",
            works,
        );
        is(
            &all[1],
            "rays, ours: R4 found, 1 in all: level 0, ",
            "working memory 1024; look 1, 0 while the table moved",
        );
        let all = both(true, false);
        is(&all[0], "rays, the grill: R4 found, ", works);
        is(
            &all[1],
            "rays, ours: R4 no record; 1 of 1 meshes have the bit for rays, the title has 1 and 0 ",
            "; look 20, 0 while the table moved",
        );
        let all = both(false, false);
        is(
            &all[0],
            "rays, the grill: R4 no record; ",
            "; this is the control, so there is no verdict on the others",
        );
        is(
            &all[1],
            "rays, ours: no verdict, the control has no record; ",
            "",
        );
        let all = both(false, true);
        is(
            &all[1],
            "rays, ours: R4 found, ",
            "; found although the control has none",
        );
    }

    /// A control that is not loaded, and a list of nothing.
    #[test]
    fn a_control_that_is_not_there_is_no_control() {
        let (p, key) = stand([4, 4]);
        let of = |name: &str| lines(&memory(&p), &[("a", mm3(name)), ("b", mm3(NAME))]);
        let all = of("pm_test_b2");
        assert!(all[0].contains("R4 not known: not known to the title"));
        assert!(all[0].ends_with("no verdict on the others"), "{all:?}");
        assert!(all[1].contains("no verdict"), "{all:?}");
        assert!(lines(&memory(&p), &[]).is_empty());
        // One that has a record, but no structure.
        add(&p, 1, key, &[0; 0x70]);
        assert!(of(NAME)[1].contains("R6 NO structure and no sizes"));
    }

    /// The table changes during the first look: one call is enough.
    #[test]
    fn a_call_looks_again_until_it_counts() {
        for wait in 1..200 {
            let (parts, key) = stand([4, 4]);
            let busy = Busy {
                parts,
                wait: Cell::new(wait),
                what: |p: &Parts| {
                    p.word(IMAGE + HALVES + FILLED, 1);
                    add(p, 1, key, &built());
                },
            };
            let (n, moving, end) = looks(&memory(&busy), mm3(NAME));
            assert_eq!(end.unwrap().records.len(), 1, "{wait}");
            assert!(n < LOOKS && moving <= 1, "{wait}: {n} {moving}");
        }
        // It never stands still.
        let (parts, _) = stand([4, 4]);
        let busy = Restless(parts, Cell::new(0));
        let (n, moving, end) = looks(&memory(&busy), mm3(NAME));
        assert_eq!((n, moving), (LOOKS, LOOKS));
        assert_eq!(end.unwrap_err(), "the title moved the table each time");
    }

    /// The halves change places in front of each read.
    struct Restless(Parts, Cell<u32>);

    impl Host for Restless {
        fn var(&self, _: &str) -> Option<String> {
            None
        }
        fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
            if at == IMAGE + HALVES {
                self.1.set(1 - self.1.get());
                self.0.word(IMAGE + HALVES + FILLED, self.1.get());
            }
            self.0.read(at, len)
        }
        fn say(&self, _: &str) {}
        fn hook(&self, _: usize, _: usize) -> Result<(), String> {
            unreachable!()
        }
        fn thread(&self) -> u32 {
            1
        }
        fn calls(&self) -> Calls {
            Calls::default()
        }
    }
}
