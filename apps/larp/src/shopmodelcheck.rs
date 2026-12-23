//! Goes through a finished type file in the steps of the title's own loader,
//! before the title gets it. The title does not refuse a bad file: it stops
//! the game, or reads somewhere else. So everything it relies on is looked at
//! here, and what this check does not know is refused as well.
//!
//! The first loading test (22 December 2026) stopped the game: the version in
//! the head was 0, and the reader in shopmodeltypes.rs, which knows what the
//! writer meant, had nothing against it. This check knows nothing of the
//! writer. It only has the bytes, and the title's rules with their places in
//! its code.
//!
//! What it cannot show: that the rules were read correctly and are complete.
//! No stock type file lies on the disk outside the encrypted archives, so it
//! has never seen one.

use std::collections::BTreeMap;

use super::Block;

const MAIN: u64 = 0x5000_0000;
const DATA: u64 = 0x6000_0000;
/// In front of the content of a resource file (0x25934B8, 0x2594582).
const HEAD: usize = 0x10;
const ROOT: u64 = 0x60;
const RECORD: usize = 0x20;
const MEMBER: usize = 0x10;
const CHOICE: usize = 0x18;
/// The kind of a block of ids, and of a single id.
const ID: u8 = 7;
const STRUCT: u8 = 5;
const ARRAY: u8 = 0x52;
/// Every kind of member whose data the title changes after loading (the
/// tables at 0x6763EE0, 0x6763F04 and 0x6763F24, used at 0xC0F8E0).
const CHANGED: [u8; 25] = [
    0x04, 0x05, 0x07, 0x0A, 0x0C, 0x42, 0x44, 0x47, 0x49, 0x50, 0x52, 0x53, 0x54, 0x56, 0x58, 0x5A,
    0x5C, 0x5E, 0x66, 0x67, 0x71, 0x73, 0x75, 0x76, 0x77,
];
/// The type list, and the archetype. The title compares the key in the file
/// with its own (0x47BC20). These two are measured in the running title.
const TYPES: u32 = 0xD98B_B561;
const KNOWN: [Known; 2] = [
    Known {
        name: TYPES,
        key: 0x5F69_E035,
        size: 0x50,
        lists: &[8, 0x18, 0x30, 0x40],
    },
    Known {
        name: 0x82D6_FC83,
        key: 0x5EA0_EAC2,
        size: 0xB8,
        lists: &[0x90],
    },
];

/// What the title's own code expects of a class. It uses its lists without a
/// look at the file's description, but only turns those into pointers which
/// the description names.
struct Known {
    name: u32,
    key: u32,
    size: usize,
    lists: &'static [usize],
}

/// What the check has gone through, for the log.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Passed {
    pub version: u8,
    /// The size of each piece.
    pub pieces: Vec<u64>,
    pub pointers: usize,
    pub ids: usize,
    pub models: usize,
}

/// One piece of memory which the title loads a part of the file into.
struct Piece {
    base: u64,
    len: u64,
    /// Its first byte in the file.
    from: usize,
}

pub(super) struct Loaded<'a> {
    file: &'a [u8],
    pieces: Vec<Piece>,
    /// What pointers led to: start, end, whether the title writes there.
    rooms: Vec<(u64, u64, bool, &'static str)>,
    pub(super) pointers: usize,
}

/// `Ok` if the title would load these bytes and find a list of models.
pub(super) fn types(file: &[u8]) -> Result<Passed, String> {
    let head = Block(file.get(..HEAD).ok_or("shorter than its head")?.to_vec());
    let magic = head.word(0);
    let version = head.byte(4);
    // 0x28C6A60 and 0xF63B0. Without these two the title still loads the file,
    // but with its head, as one plain piece (0x4EFC79E).
    let plain = if magic != u32::from_le_bytes(*b"RSC8") {
        Some(format!("magic {magic:08X}"))
    } else if version == 0 {
        Some("version 0".to_owned())
    } else {
        None
    };
    if let Some(why) = plain {
        let pieces = vec![Piece {
            base: MAIN,
            len: file.len() as u64,
            from: 0,
        }];
        let then = match Loaded::new(file, pieces).walk(version) {
            Ok(_) => "it would load, but not as meant".to_owned(),
            Err(e) => e,
        };
        return Err(format!(
            "{why}: the title does not take the file for a resource and loads it with its head; {then}"
        ));
    }
    let (_, loaded) = open(file)?;
    loaded.walk(version)
}

/// The rules for every resource file: its head, and the pieces it has.
pub(super) fn open(file: &[u8]) -> Result<(u8, Loaded<'_>), String> {
    let head = Block(file.get(..HEAD).ok_or("shorter than its head")?.to_vec());
    let [magic, kind, sizes @ ..] = head.words::<4>(0);
    let version = head.byte(4);
    if magic != u32::from_le_bytes(*b"RSC8") || version == 0 {
        return Err("no resource file for the title".into());
    }
    // 0xF6360 looks at five bits, all set in a file that is not compressed.
    // Nothing is known about the bits above them.
    if kind >> 8 != 0x1F {
        return Err(format!(
            "{kind:08X} says that the content is compressed, or something unknown"
        ));
    }
    // 0x258E292. The type store takes any version (its +2C is 0), so this
    // rule is ours.
    if (sizes[0] & 15) << 4 | sizes[1] & 15 != u32::from(version) {
        return Err(format!("the sizes do not hold version {version:X}"));
    }
    let pieces = pieces(sizes)?;
    // The title reads as much as the pieces hold (0x25944F0).
    let wanted = HEAD as u64 + pieces.iter().map(|p| p.len).sum::<u64>();
    if wanted != file.len() as u64 {
        return Err(format!(
            "the head says {wanted} bytes, the file has {}",
            file.len()
        ));
    }
    Ok((version, Loaded::new(file, pieces)))
}

/// 0x4EFCAA0: each of the two parts can have a big and a small piece.
fn pieces(sizes: [u32; 2]) -> Result<Vec<Piece>, String> {
    if sizes[0] >> 31 != 0 {
        return Err("the highest bit of the first size is set".into());
    }
    let mut out = Vec::new();
    let mut from = HEAD;
    for (start, size) in [MAIN, DATA].into_iter().zip(sizes) {
        let mut base = start;
        for len in [size & 0xFFFF_0000, size & 0xFFF0] {
            if len != 0 {
                let len = u64::from(len);
                out.push(Piece { base, len, from });
                base += len;
                from += len as usize;
            }
        }
    }
    Ok(out)
}

/// 0x528FA50: the letters of the platforms whose files need no conversion.
fn known_letter(letter: u8) -> bool {
    let n = letter.wrapping_sub(b'a');
    n < 26 && 0x0304_E049_u32 >> n & 1 == 1
}

/// Names that stand for an element of a list, or for nothing (0xC0F688).
fn nameless(name: u32) -> bool {
    name == 0 || (0x100..0xD00).contains(&name)
}

/// One class as the file describes it.
struct Class {
    size: usize,
    lists: &'static [usize],
    members: Block,
}

impl Class {
    fn all(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.members.0.len()).step_by(MEMBER)
    }
}

/// The packed data: its blocks, with kind and content.
struct Packed {
    blocks: Vec<(u32, Block)>,
    classes: BTreeMap<u32, Class>,
    ids: usize,
}

impl Packed {
    /// The block an id leads to and the place in it, or none for the empty id
    /// (0x4E95B70). `len` bytes have to be there.
    fn follow(
        &mut self,
        what: &str,
        id: u64,
        len: usize,
    ) -> Result<Option<(usize, usize)>, String> {
        if id << 8 == 0 {
            return Ok(None);
        }
        self.ids += 1;
        let (n, to) = (
            (id & 0xF_FFFF) as usize,
            (id >> 20 & 0xF_FFFF_FFFF) as usize,
        );
        let block = n.checked_sub(1).filter(|&n| n < self.blocks.len());
        let Some(block) = block else {
            return Err(format!(
                "{what}: id {id:X} names block {n} of {}",
                self.blocks.len()
            ));
        };
        let room = self.blocks[block].1.0.len();
        if to.checked_add(len).is_none_or(|end| end > room) {
            return Err(format!(
                "{what}: id {id:X} leads to {to:X} in a block of {room:X} bytes"
            ));
        }
        Ok(Some((block, to)))
    }

    /// The start of an object of a class (0x4E95360 sets its method table).
    fn object(&mut self, what: &str, id: u64) -> Result<(usize, usize), String> {
        let (block, to) = self
            .follow(what, id, 1)?
            .ok_or_else(|| format!("{what}: an empty id, the title reads at address 0"))?;
        let kind = self.blocks[block].0;
        match self.classes.get(&kind) {
            Some(class) if to % class.size == 0 => Ok((block, to)),
            _ => Err(format!("{what}: id {id:X} leads to no object")),
        }
    }

    /// A list of `count` elements of the kind which `element` describes.
    fn list(&mut self, id: u64, count: usize, element: Option<(u8, u32)>) -> Result<(), String> {
        if id << 8 == 0 {
            return match count {
                0 => Ok(()),
                _ => Err(format!("a list of {count} without an id")),
            };
        }
        let (kind, size) = match element {
            Some((ID, _)) => (u32::from(ID), 8),
            Some((STRUCT, class)) => (class, self.classes.get(&class).map_or(1, |c| c.size)),
            _ => return Err("a list of a kind that this check does not know".into()),
        };
        match self.follow("a list", id, (count * size).max(1))? {
            Some((block, _)) if self.blocks[block].0 == kind => Ok(()),
            _ => Err(format!("the list {id:X} leads to a block of another kind")),
        }
    }

    /// 0x4E95360: what the title changes in each block.
    fn change(&mut self) -> Result<(), String> {
        for n in 0..self.blocks.len() {
            let (kind, len) = (self.blocks[n].0, self.blocks[n].1.0.len());
            if kind <= 0xFF {
                // 0x4E96010, which looks up every id without asking whether
                // there is such a block.
                if kind == u32::from(ID) {
                    if len % 8 != 0 {
                        return Err(format!("block {}: {len:X} bytes of ids", n + 1));
                    }
                    for to in (0..len).step_by(8) {
                        let id = self.blocks[n].1.long(to);
                        self.follow("an id", id, 1)?;
                    }
                } else if CHANGED.contains(&(kind as u8)) {
                    return Err(format!("block {}: kind {kind:X} is not known here", n + 1));
                }
                continue;
            }
            let Some(class) = self.classes.get(&kind) else {
                return Err(format!("block {}: no class {kind:08X} in the file", n + 1));
            };
            // The title steps through the block by this size.
            if len % class.size != 0 {
                return Err(format!(
                    "block {}: {len:X} bytes are no whole objects of {:X}",
                    n + 1,
                    class.size
                ));
            }
            let mut fixes = Vec::new();
            for m in class.all() {
                let (name, place) = (class.members.word(m), class.members.word(m + 4) as usize);
                let kind = class.members.byte(m + 8);
                if nameless(name) || !CHANGED.contains(&kind) {
                    continue;
                }
                let (long, element) = match kind {
                    ID => (8, None),
                    ARRAY => {
                        let e = usize::from(class.members.half(m + 10)) * MEMBER;
                        let known = e < class.members.0.len();
                        let element = (class.members.byte(e + 8), class.members.word(e + 12));
                        (16, known.then_some(element))
                    }
                    _ => {
                        return Err(format!(
                            "member {name:08X}: kind {kind:X} is not known here"
                        ));
                    }
                };
                if place.checked_add(long).is_none_or(|end| end > class.size) {
                    return Err(format!("member {name:08X} lies outside its class"));
                }
                fixes.push((place, kind, element));
            }
            for list in class.lists {
                if !fixes.iter().any(|f| (f.0, f.1) == (*list, ARRAY)) {
                    return Err(format!(
                        "class {kind:08X}: its list at +{list:X} is not described"
                    ));
                }
            }
            let size = class.size;
            for object in (0..len).step_by(size) {
                for &(place, kind, element) in &fixes {
                    let id = self.blocks[n].1.long(object + place);
                    if kind == ARRAY {
                        let count = usize::from(self.blocks[n].1.half(object + place + 8));
                        self.list(id, count, element)?;
                    } else {
                        self.follow("an id", id, 1)?;
                    }
                }
            }
        }
        Ok(())
    }
}

impl<'a> Loaded<'a> {
    fn new(file: &'a [u8], pieces: Vec<Piece>) -> Self {
        Self {
            file,
            pieces,
            rooms: Vec::new(),
            pointers: 0,
        }
    }

    /// The `len` bytes that a pointer in the file leads to. `written`: the
    /// title changes something there.
    pub(super) fn follow(
        &mut self,
        what: &'static str,
        at: u64,
        len: u64,
        written: bool,
    ) -> Result<Block, String> {
        // 0x4DA62D0.
        let piece = self
            .pieces
            .iter()
            .find(|p| p.base <= at && at < p.base + p.len)
            .ok_or_else(|| {
                format!("{what}: {at:X} lies in no piece of the file, the title stops at 4DA6315")
            })?;
        let to = at - piece.base;
        let from = piece.from + to as usize;
        let bytes = (len <= piece.len - to)
            .then(|| self.file.get(from..from + len as usize))
            .flatten()
            .ok_or_else(|| format!("{what}: {len:X} bytes at {at:X} go beyond their piece"))?;
        if at % 8 != 0 {
            return Err(format!("{what}: {at:X} is no multiple of 8"));
        }
        self.pointers += 1;
        self.rooms.push((at, at + len, written, what));
        Ok(Block(bytes.to_vec()))
    }

    /// One byte that a pointer leads to, to see what comes there.
    pub(super) fn byte(&self, at: u64) -> Option<u8> {
        let piece = self.pieces.iter().find(|p| p.base <= at)?;
        let to = usize::try_from(at - piece.base).ok()?;
        self.file.get(piece.from + to).copied()
    }

    /// The same for a list, whose pointer may be 0 if it is empty.
    fn list(
        &mut self,
        what: &'static str,
        at: u64,
        len: u64,
        written: bool,
    ) -> Result<Block, String> {
        match (at, len) {
            (0, 0) => Ok(Block(Vec::new())),
            (0, _) => Err(format!("{what}: {len:X} bytes, but no pointer to them")),
            _ => self.follow(what, at, len, written),
        }
    }

    /// The size of each piece.
    pub(super) fn sizes(&self) -> Vec<u64> {
        self.pieces.iter().map(|p| p.len).collect()
    }

    /// From the root on: 0x4E8B270.
    fn walk(mut self, version: u8) -> Result<Passed, String> {
        let root = self.follow("the root", MAIN, ROOT, true)?;
        self.pointers = 0;
        // 0x465AA0. An unknown letter means an old form with short pointers:
        // the title moves the word at +4 to +8.
        let letter = root.byte(0x14);
        let list = if known_letter(letter) {
            root.long(8)
        } else {
            u64::from(root.word(4))
        };
        // 0x4DA6330 writes 10 bytes, and 8 more for each piece.
        let room = 0x10 + 8 * self.pieces.len() as u64;
        if list != 0 {
            self.follow("the list of pieces (root +8)", list, room, true)?;
        }
        if !known_letter(letter) {
            return Err(format!(
                "root +14 is {letter:02X}, the title takes the file for an old one"
            ));
        }
        // 0x465B40. Two more pointers, which no file of ours has.
        if root.long(0x40) != 0 || root.long(0x50) != 0 {
            return Err("root +40 or +50 is in use, which this check does not know".into());
        }
        let [classes, choices, blocks] = [(0x48, RECORD), (0x4A, CHOICE), (0x4C, 0x10)]
            .map(|(at, size)| u64::from(root.half(at)) * size as u64);
        let records = self.list("the classes (root +28)", root.long(0x28), classes, true)?;
        let choices = self.list("the enums (root +30)", root.long(0x30), choices, true)?;
        let table = self.list("the blocks (root +38)", root.long(0x38), blocks, true)?;

        let mut packed = Packed {
            blocks: Vec::new(),
            classes: BTreeMap::new(),
            ids: 0,
        };
        for r in (0..records.0.len()).step_by(RECORD) {
            let (name, key) = (records.word(r), records.word(r + 4));
            // 0x47BC20. With another key the title converts the data in ways
            // that were not read (0x1B164C0).
            let Some(known) = KNOWN.iter().find(|k| (k.name, k.key) == (name, key)) else {
                return Err(format!(
                    "class {name:08X}: key {key:08X} is not the title's"
                ));
            };
            let len = u64::from(records.half(r + 0x1E)) * MEMBER as u64;
            let members = self.list("members", records.long(r + 0x10), len, false)?;
            // The title steps by the size in the file (0x4E95411), 0 would keep
            // it there for ever.
            let size = records.word(r + 0x18) as usize;
            if size != known.size {
                return Err(format!(
                    "class {name:08X}: size {size:X}, the title has {:X}",
                    known.size
                ));
            }
            // The first of a name counts (0x4E95640).
            packed.classes.entry(name).or_insert(Class {
                size,
                lists: known.lists,
                members,
            });
        }
        for c in (0..choices.0.len()).step_by(CHOICE) {
            let len = u64::from(choices.half(c + 0x10)) * 0x10;
            self.list("the values of an enum", choices.long(c + 8), len, false)?;
        }
        for t in (0..table.0.len()).step_by(0x10) {
            let len = u64::from(table.word(t + 4));
            let block = self.list("a block", table.long(t + 8), len, true)?;
            packed.blocks.push((table.word(t), block));
        }
        self.apart()?;
        packed.change()?;
        let ids = packed.ids + 1;

        // 0x9DFD80 gives any root object back. 0x4E8B2FF takes it for the
        // list of models, without a look at its class.
        let (block, to) = packed.object("the root object (root +20)", root.long(0x20))?;
        let (kind, object) = &packed.blocks[block];
        if *kind != TYPES {
            return Err(format!(
                "the root object is a {kind:08X}, no list of models"
            ));
        }
        let (models, list) = (usize::from(object.half(to + 0x20)), object.long(to + 0x18));
        if models == 0 {
            return Err("a type file without a model".into());
        }
        let (list, from) = packed
            .follow("the models", list, 8 * models)?
            .ok_or("the models: an empty id")?;
        for i in 0..models {
            // The title calls a method of each (0x4E8B39F).
            let id = packed.blocks[list].1.long(from + 8 * i);
            let (block, _) = packed.object("a model", id)?;
            if packed.blocks[block].0 == TYPES {
                return Err("a model: a list of models in its place".into());
            }
        }
        Ok(Passed {
            version,
            pieces: self.sizes(),
            pointers: self.pointers,
            ids,
            models,
        })
    }

    /// Nothing may lie in something else. Only what the title does not write
    /// to may be used twice, and only as a whole.
    pub(super) fn apart(&mut self) -> Result<(), String> {
        self.rooms.retain(|r| r.0 < r.1);
        self.rooms.sort_unstable();
        let mut last = (0, 0, true);
        for &(start, end, written, what) in &self.rooms {
            if start < last.1 && (written || last != (start, end, false)) {
                return Err(format!("{what}: something else lies at {start:X} too"));
            }
            last = (start, end, written);
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::types::tests::test_a;
    use super::*;

    const GOOD: usize = 1392;

    /// `file` with other bytes at `to`.
    pub(in super::super) fn with(file: &[u8], to: usize, bytes: &[u8]) -> Vec<u8> {
        let mut out = file.to_vec();
        out[to..to + bytes.len()].copy_from_slice(bytes);
        out
    }

    pub(in super::super) fn long(file: &[u8], to: usize) -> u64 {
        u64::from_le_bytes(file[to..to + 8].try_into().unwrap())
    }

    /// Where in the file a pointer of it leads.
    pub(in super::super) fn at(file: &[u8], to: usize) -> usize {
        (long(file, to) - MAIN) as usize + HEAD
    }

    /// The file of the run of 22 December 2026, byte for byte.
    fn refused_by_the_game() -> Vec<u8> {
        let file = with(&with(&test_a(), 4, &[0]), 12, &[0]);
        let sum = file.iter().fold(0xCBF2_9CE4_8422_2325_u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
        });
        // FNV-1a of the file in the run's folder.
        assert_eq!((file.len(), sum), (GOOD, 0xC270_BC71_89FC_20CD));
        file
    }

    #[test]
    fn it_refuses_the_file_that_stopped_the_game_for_the_same_reason() {
        // The game: exception at 4DA6315, with 1F00 in rdx and rdi, and one
        // piece from 50000000 on.
        assert_eq!(
            types(&refused_by_the_game()).unwrap_err(),
            "version 0: the title does not take the file for a resource and loads it with its \
             head; the list of pieces (root +8): 1F00 lies in no piece of the file, the title \
             stops at 4DA6315"
        );
    }

    #[test]
    fn it_lets_the_corrected_file_through() {
        let file = test_a();
        assert_eq!(file.len(), GOOD);
        // Two bytes make the difference to the file of the run.
        let old = refused_by_the_game();
        let other: Vec<_> = (0..GOOD).filter(|&i| file[i] != old[i]).collect();
        assert_eq!(other, [4, 12]);
        assert_eq!(
            types(&file),
            Ok(Passed {
                version: 1,
                pieces: vec![0x560],
                pointers: 11,
                ids: 3,
                models: 1,
            })
        );
    }

    /// Every place of the file which holds a pointer.
    fn pointers(f: &[u8]) -> Vec<usize> {
        let mut out: Vec<usize> = [8, 0x28, 0x30, 0x38].map(|p| HEAD + p).into();
        for (list, size, place, count) in [
            (0x28, RECORD, 0x10, 0x48),
            (0x30, CHOICE, 8, 0x4A),
            (0x38, 0x10, 8, 0x4C),
        ] {
            let n = usize::from(f[HEAD + count]);
            out.extend((0..n).map(|i| at(f, HEAD + list) + i * size + place));
        }
        out
    }

    #[test]
    fn every_pointer_outside_its_piece_is_refused() {
        let file = test_a();
        let places = pointers(&file);
        assert_eq!(places.len(), 11);
        for to in places {
            for bad in [1, 0x1F00, MAIN - 8, MAIN + 0x560, DATA, u64::MAX] {
                let e = types(&with(&file, to, &bad.to_le_bytes())).unwrap_err();
                assert!(e.ends_with("the title stops at 4DA6315"), "{to:X}: {e}");
            }
            // Inside, but at its very end or on top of the root.
            for bad in [MAIN + 0x558, MAIN] {
                assert!(types(&with(&file, to, &bad.to_le_bytes())).is_err());
            }
            let none = types(&with(&file, to, &[0; 8]));
            // Only the list of pieces may be missing (0x4DA637C).
            assert_eq!(none.is_ok(), to == HEAD + 8, "{to:X}: {none:?}");
        }
    }

    #[test]
    fn the_head_has_to_fit_the_file() {
        let file = test_a();
        let refused = |to: usize, bytes: &[u8], why: &str| {
            let e = types(&with(&file, to, bytes)).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        refused(0, b"RSC7", "magic 37435352: the title does not take");
        refused(4, &[2], "do not hold version 2");
        refused(5, &[0], "compressed");
        refused(5, &[0x1E], "compressed");
        refused(6, &[1], "something unknown");
        refused(8, &[0x50], "the head says 1376 bytes, the file has 1392");
        refused(8, &[0x70], "the head says 1408 bytes, the file has 1392");
        refused(10, &[1], "the head says 66928 bytes");
        refused(11, &[0x80], "the highest bit");
        refused(12, &[0x11], "the head says 1408 bytes");
        for len in [0, 15, 16, 100, GOOD - 1] {
            assert!(types(&file[..len]).is_err(), "{len}");
        }
        assert!(types(&[&file[..], &[0; 16]].concat()).is_err());
    }

    #[test]
    fn the_pieces_are_those_of_the_title() {
        let all = |sizes| {
            let list = pieces(sizes).unwrap();
            list.iter()
                .map(|p| (p.base, p.len, p.from))
                .collect::<Vec<_>>()
        };
        assert_eq!(all([0x560, 1]), [(MAIN, 0x560, 16)]);
        // Version B1 in the low digits, both parts in two pieces.
        assert_eq!(
            all([0x0002_003B, 0x0001_0451]),
            [
                (MAIN, 0x2_0000, 16),
                (MAIN + 0x2_0000, 0x30, 0x2_0010),
                (DATA, 0x1_0000, 0x2_0040),
                (DATA + 0x1_0000, 0x450, 0x3_0040),
            ]
        );
        for (letter, known) in [
            (b'z', true),
            (b'a', true),
            (b'b', false),
            (0, false),
            (b'{', false),
        ] {
            assert_eq!(known_letter(letter), known, "{letter}");
        }
    }

    #[test]
    fn a_wrong_class_id_or_size_is_refused() {
        let file = test_a();
        let (records, table) = (at(&file, HEAD + 0x28), at(&file, HEAD + 0x38));
        let members = at(&file, records + 0x10);
        let [root, ids, model] = [0, 1, 2].map(|i| at(&file, table + 0x10 * i + 8));
        let id = |block: u64, to: u64| (block | to << 20).to_le_bytes();
        for (to, bytes, why) in [
            // The root class.
            (HEAD + 0x20, id(3, 0), "is a 82D6FC83, no list of models"),
            (
                HEAD + 0x20,
                id(0, 0),
                "an empty id, the title reads at address 0",
            ),
            (HEAD + 0x20, id(4, 0), "names block 4 of 3"),
            (HEAD + 0x20, id(2, 0), "leads to no object"),
            (HEAD + 0x20, id(1, 8), "leads to no object"),
            // Its list of models, and the model.
            (root + 0x18, id(0, 0), "a list of 1 without an id"),
            (root + 0x18, id(3, 0), "a block of another kind"),
            (root + 0x18, id(2, 8), "leads to 8 in a block of 8 bytes"),
            (ids, id(0, 0), "a model: an empty id"),
            (ids, id(9, 0), "names block 9 of 3"),
            (ids, id(3, 8), "a model: id 800003 leads to no object"),
            (ids, id(1, 0), "a list of models in its place"),
            // An empty list in the model which is said to have entries.
            (
                model + 0x98,
                1_u64.to_le_bytes(),
                "a list of 1 without an id",
            ),
            // Blocks: another kind, another length.
            (
                table,
                (0x560_u64 << 32 | 0x1234_5678).to_le_bytes(),
                "go beyond",
            ),
            (
                table,
                (0x50_u64 << 32 | 0x1234_5678).to_le_bytes(),
                "no class 12345678",
            ),
            (
                table,
                (0x48_u64 << 32 | 0xD98B_B561).to_le_bytes(),
                "no whole objects of 50",
            ),
            (
                table,
                (0x50_u64 << 32 | 0x52).to_le_bytes(),
                "kind 52 is not known here",
            ),
        ] {
            let e = types(&with(&file, to, &bytes)).unwrap_err();
            assert!(e.contains(why), "{to:X}: {e}");
        }
        for (to, value, why) in [
            (records + 4, 1_u32, "is not the title's"),
            (records + 0x20, 1, "class 00000001"),
            (records + 0x18, 0, "size 0, the title has 50"),
            (records + 0x18, 8, "size 8, the title has 50"),
            // The fourth member is the list of models: without a name, then of
            // another kind.
            (members + 0x30, 0x100, "its list at +18 is not described"),
            (members + 0x38, 0x4A, "its list at +18 is not described"),
            (HEAD + 0x40, 1, "root +40 or +50"),
            (HEAD + 0x14, 0, "root +14 is 00"),
            (root + 0x20, 0, "without a model"),
            (root + 0x20, 2, "leads to 0 in a block of 8 bytes"),
        ] {
            let e = types(&with(&file, to, &value.to_le_bytes())).unwrap_err();
            assert!(e.contains(why), "{to:X}: {e}");
        }
    }

    /// It may refuse or let through what it likes, but must never panic: it
    /// runs inside the game.
    #[test]
    fn it_never_panics() {
        let file = test_a();
        let mut let_through = Vec::new();
        for to in 0..GOOD {
            for bit in 0..8 {
                if types(&with(&file, to, &[file[to] ^ 1 << bit])).is_ok() {
                    let_through.push(to);
                }
            }
            for value in [[0xFF; 8], [0; 8], [1, 0, 0, 0, 0, 0, 0, 0], *b"RSC8RSC8"] {
                if to + 8 <= GOOD {
                    let _ = types(&with(&file, to, &value));
                }
            }
        }
        // None of the head, and none of the pointers. (The list of pieces has
        // more room than it needs, so its pointer may be 8 higher.)
        assert!(let_through.iter().all(|to| *to >= HEAD));
        let places = pointers(&file).split_off(1);
        let near = |to: usize| places.iter().any(|&p| (p..p + 8).contains(&to));
        assert!(!let_through.iter().any(|&to| near(to)));
    }
}
