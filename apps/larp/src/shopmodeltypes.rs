//! Writes a type file (`.ztyp`): the definition which makes the title know a
//! model. And reads it back the way the title does.
//!
//! The file is one block of packed data in the common container. The block
//! brings the entries of its classes with it. If their keys are the title's
//! own (0x47BC20), the title uses the data where it lies (0x9DFD80,
//! 0x4E95360): it sets the method tables itself and turns each block id into
//! a pointer. An id is the number of a data block, from 1 on, in the low 20
//! bits, and the place inside it above them (0x4E95B70).
//!
//! The class entries were computed from the title's own class tables. No
//! game file was used. The running title has the same two keys (measured on
//! 22 December 2026); that of the second class also covers both enums.

use super::file::{MAIN, PIECES, Reader, Writer, measured, same};
use super::{Block, DRAWABLE, FRAGMENT, PHYSICS, mm3};
use crate::shop::joaat;

/// The store of the type files takes any version (its +0x2C is 0). But a file
/// with version 0 is no resource file for the title (0xF63B0): it loaded the
/// first test file with its head as plain bytes and stopped.
const VERSION: u8 = 1;
/// As the title's own block starts (0x788594, 0x7885A7).
const MAGIC: u32 = 0x5052_4430;
const PLATFORM: u8 = b'z';
const HEAD: usize = 0x60;
/// The type number of a block of ids.
const IDS: u32 = 7;
const RECORD: usize = 0x20;
const MEMBER: usize = 0x10;
const CHOICE: usize = 0x18;

/// Name, place, type, and three numbers which only some types use.
type Member = (u32, u32, u8, u8, u16, u32);

#[derive(Debug, PartialEq)]
struct Class {
    name: u32,
    key: u32,
    size: u32,
    members: &'static [Member],
}

/// An enum. Its values count from 0.
#[derive(Debug, PartialEq)]
struct Choice {
    name: u32,
    key: u32,
    entries: &'static [u32],
}

/// CMapTypes, the root. The archetypes are at 0x18, the name at 0x28.
const ROOT: Class = Class {
    name: 0xD98B_B561,
    key: 0x5F69_E035,
    size: 0x50,
    members: &[
        (0x0000_0100, 0x00, 0x07, 0, 0, 0),
        (0xF17E_7F28, 0x08, 0x52, 0, 0, 0),
        (0x0000_0100, 0x00, 0x07, 0, 0, 0),
        (0x018A_3B1B, 0x18, 0x52, 0, 2, 0),
        (0xE6E1_7F14, 0x28, 0x4A, 0, 0, 0),
        (0x0000_0100, 0x00, 0x4A, 0, 0, 0),
        (0x3C6F_8844, 0x30, 0x52, 0, 5, 0),
        (0x0000_0100, 0x00, 0x05, 0, 0, 0x46AD_6DFF),
        (0x65E9_D4EB, 0x40, 0x52, 0, 7, 0),
    ],
};

/// CBaseArchetypeDef, one model.
const MODEL: Class = Class {
    name: 0x82D6_FC83,
    key: 0x5EA0_EAC2,
    size: 0xB8,
    members: &[
        (0x8BFB_6095, 0x08, 0x4F, 5, 0, 0),
        (0x3594_390A, 0x10, 0x4F, 2, 0, 0),
        (0x4101_BA4D, 0x18, 0x4F, 6, 0, 0),
        (0x99D5_6B7B, 0x20, 0x4F, 3, 0, 0),
        (0xD76A_C020, 0x28, 0x4F, 7, 0, 0),
        (0xC067_A638, 0x30, 0x17, 0, 0, 0),
        (0xBF74_DFA7, 0x38, 0x21, 0, 0, 0),
        (0x6C15_23E4, 0x3C, 0x15, 0, 0, 0),
        (0xD9EF_8236, 0x40, 0x32, 0, 0, 0),
        (0xE78A_A618, 0x4C, 0x32, 0, 0, 0),
        (0xD618_72FF, 0x58, 0x32, 0, 0, 0),
        (0x82E8_C5DE, 0x64, 0x21, 0, 0, 0),
        (0x67D2_6872, 0x68, 0x15, 0, 0, 0),
        (0x8F21_5E15, 0x6C, 0x15, 0, 0, 0),
        (0xAD5D_5B4C, 0x70, 0x21, 0, 0, 0),
        (0x66D9_CB52, 0x74, 0x4A, 0, 0, 0),
        (0xE6E1_7F14, 0x78, 0x4A, 0, 0, 0),
        (0x1947_1791, 0x7C, 0x4A, 0, 0, 0),
        (0xD3C7_17FC, 0x80, 0x4A, 0, 0, 0),
        (0x0690_04B2, 0x84, 0x62, 0, 0, 0x76BA_F7C7),
        (0x9A77_C7C5, 0x88, 0x4A, 0, 0, 0),
        (0x96B4_753E, 0x8C, 0x4A, 0, 0, 0),
        (0x0000_0100, 0x00, 0x07, 0, 0, 0),
        (0xF17E_7F28, 0x90, 0x52, 0, 0x16, 0),
        (0x9A7B_6E6D, 0xA0, 0x17, 0, 0, 0),
        (0x1B60_404D, 0xA8, 0x08, 0, 0, 0),
        (0x07D1_64A8, 0xB0, 0x62, 0, 0, 0x0795_25DA),
    ],
};
const CLASSES: [Class; 2] = [ROOT, MODEL];

const CHOICES: [Choice; 2] = [
    // What the model is: 1 a fragment, 2 a drawable, 3 one of a dictionary.
    Choice {
        name: 0x76BA_F7C7,
        key: 0x5D19_BE6B,
        entries: &[
            0x0B4F_1FED,
            0x2209_7FE7,
            0x07C0_CB71,
            0x5E2F_6A14,
            0xF805_1E71,
        ],
    },
    // Of the field at 0xB0. Only the first value is used here.
    Choice {
        name: 0x0795_25DA,
        key: 0xB80E_C510,
        entries: &[
            0x9B93_1532,
            0xAD1E_ED63,
            0x1934_1C87,
            0x7CD1_64E4,
            0x7006_9A13,
            0x2BE5_C1FB,
            0x65D4_F74A,
            0x8301_70E5,
        ],
    },
];

measured! {
    /// What a type file takes from a stock model.
    Stock => Values {
        /// The title's own keys of the two classes.
        keys: [u32; 2], "M11";
        name32: u32, "M3 name";
        kind: u8, "M3 +84";
        flags: u64, "M3 flags";
        lod: f32, "M3 lod";
        hd: f32, "M3 hd";
        /// The centre, then the radius.
        sphere: [f32; 4], "M3 sphere";
        min: [f32; 3], "M3 box";
        max: [f32; 3], "M3 box";
    }
}

pub(super) const PLASTER_NAME: &str = "prop_am_drywall_sheet_01a";
/// The plaster sheet, as the measuring run of 22 December 2026 logged it. It
/// is a fragment (kind 1) with a collision (20), and was loaded (8).
pub(super) const PLASTER: Stock = Stock {
    keys: Some([0x5F69_E035, 0x5EA0_EAC2]),
    name32: Some(0xF49A_1F2C),
    kind: Some(0x29),
    flags: Some(0x0112_0100),
    lod: Some(80.),
    hd: Some(12.),
    sphere: Some([0., 0., 0.009033, 1.364595]),
    min: Some([-0.61084, -1.22021, 0.]),
    max: Some([0.61084, 1.22021, 0.018169984]),
};

/// One model as the title knows it. What is not here is 0 in the file: the
/// texture dictionary (0 leaves the one of the stock model alone, 0x2AF231),
/// models of a dictionary, animation files, extensions.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Definition {
    pub key: u64,
    pub name32: u32,
    /// `FRAGMENT` or `DRAWABLE`: the store which has the model file.
    pub kind: u8,
    /// The model file, by its 64-bit and its 32-bit name.
    pub file: u64,
    pub file32: u32,
    /// Whether it has a collision. The definition names a physics file for
    /// that. The title only looks whether the name is 0 (0x517DE60) and then
    /// takes the collision out of the model itself: for a drawable from its
    /// +0xC8 (0xB9517, 0x2055660), for a fragment from its physics.
    pub solid: bool,
    pub flags: u64,
    /// The title copies it to +0x90 of the archetype. Stock props have 10
    /// there. What it does is not known.
    pub more: u32,
    pub lod: f32,
    pub hd: f32,
    pub centre: [f32; 3],
    pub radius: f32,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Definition {
    /// `name` for a model which is the stock model `stock` in all but name.
    pub(super) fn like(name: &str, stock: &str, v: &Values) -> Result<Self, String> {
        same(
            "the title's class keys",
            v.keys,
            [CLASSES[0].key, CLASSES[1].key],
        )?;
        same(
            "the stock model's short name",
            v.name32,
            joaat(stock.as_bytes()),
        )?;
        let kind = v.kind & 7;
        if ![FRAGMENT, DRAWABLE].contains(&kind) {
            return Err(format!("the stock model's kind: {kind}"));
        }
        let [x, y, z, radius] = v.sphere;
        let numbers = [v.lod, v.hd, x, y, z, radius];
        if !numbers
            .iter()
            .chain(&v.min)
            .chain(&v.max)
            .all(|n| n.is_finite())
            || v.lod <= 0.
            || radius <= 0.
            || (0..3).any(|i| v.min[i] >= v.max[i])
        {
            return Err("a distance, the sphere or the box makes no sense".into());
        }
        Ok(Self {
            key: mm3(name),
            name32: joaat(name.as_bytes()),
            kind,
            file: mm3(stock),
            file32: joaat(stock.as_bytes()),
            solid: v.kind & PHYSICS != 0,
            flags: v.flags,
            more: 0,
            lod: v.lod,
            hd: v.hd,
            centre: [x, y, z],
            radius,
            min: v.min,
            max: v.max,
        })
    }

    /// For a model file of ours with the same name and a collision.
    pub(super) fn own(name: &str, [min, max]: [[f32; 3]; 2], flags: u32, far: [f32; 2]) -> Self {
        let half = |i: usize| (max[i] - min[i]) / 2.;
        Self {
            key: mm3(name),
            name32: joaat(name.as_bytes()),
            kind: DRAWABLE,
            file: mm3(name),
            file32: joaat(name.as_bytes()),
            solid: true,
            flags: flags.into(),
            more: 0x10,
            lod: far[0],
            hd: far[1],
            centre: std::array::from_fn(|i| min[i] + half(i)),
            radius: (0..3).map(|i| half(i) * half(i)).sum::<f32>().sqrt(),
            min,
            max,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct TypeFile {
    /// The 32-bit name of the file itself.
    pub name: u32,
    pub models: Vec<Definition>,
}

fn id(block: usize, to: usize) -> u64 {
    (block as u64 + 1) | (to as u64) << 20
}

/// Where a definition has the name of its model file (0x517DEA5, 0x517DEC4).
fn place(kind: u8) -> usize {
    if kind == FRAGMENT { 0x28 } else { 0x20 }
}

/// The file, read back and compared before it is given out.
pub(super) fn checked(file: &TypeFile) -> Result<Vec<u8>, String> {
    let bytes = write(file)?;
    same("the type file read back", &read(&bytes)?, file)?;
    Ok(bytes)
}

fn write(file: &TypeFile) -> Result<Vec<u8>, String> {
    let count = u16::try_from(file.models.len()).map_err(|_| "too many models")?;
    if count == 0 {
        return Err("a type file without a model".into());
    }
    let mut w = Writer::new();
    let m = &mut w.main;
    let head = m.room(HEAD, 16);
    let pieces = m.room(PIECES, 16);
    m.long(head, 8, pieces);
    m.word(head, 0x10, MAGIC);
    m.put(head, 0x14, &[PLATFORM]);
    m.long(head, 0x20, id(0, 0));

    let records = m.room(CLASSES.len() * RECORD, 16);
    m.long(head, 0x28, records);
    m.half(head, 0x48, CLASSES.len() as u16);
    for (i, class) in CLASSES.iter().enumerate() {
        let to = i * RECORD;
        let members = m.room(class.members.len() * MEMBER, 16);
        m.word(records, to, class.name);
        m.word(records, to + 4, class.key);
        // Aligned to 2^3 bytes.
        m.put(records, to + 9, &[3]);
        m.long(records, to + 0x10, members);
        m.word(records, to + 0x18, class.size);
        m.half(records, to + 0x1E, class.members.len() as u16);
        for (n, &(name, place, kind, a, b, c)) in class.members.iter().enumerate() {
            let to = n * MEMBER;
            m.word(members, to, name);
            m.word(members, to + 4, place);
            m.put(members, to + 8, &[kind, a]);
            m.half(members, to + 10, b);
            m.word(members, to + 12, c);
        }
    }

    let choices = m.room(CHOICES.len() * CHOICE, 16);
    m.long(head, 0x30, choices);
    m.half(head, 0x4A, CHOICES.len() as u16);
    for (i, choice) in CHOICES.iter().enumerate() {
        let to = i * CHOICE;
        let entries = m.room(choice.entries.len() * 0x10, 16);
        m.word(choices, to, choice.name);
        m.word(choices, to + 4, choice.key);
        m.long(choices, to + 8, entries);
        m.half(choices, to + 0x10, choice.entries.len() as u16);
        for (n, &name) in choice.entries.iter().enumerate() {
            m.long(entries, n * 0x10, n as u64);
            m.word(entries, n * 0x10 + 8, name);
        }
    }

    let size = MODEL.size as usize;
    let blocks = [
        (ROOT.name, ROOT.size as usize),
        (IDS, file.models.len() * 8),
        (MODEL.name, file.models.len() * size),
    ];
    let table = m.room(blocks.len() * 0x10, 16);
    m.long(head, 0x38, table);
    m.half(head, 0x4C, blocks.len() as u16);
    let [root, ids, models] = std::array::from_fn(|i| {
        let (kind, len) = blocks[i];
        let at = m.room(len, 16);
        m.word(table, i * 0x10, kind);
        m.word(table, i * 0x10 + 4, len as u32);
        m.long(table, i * 0x10 + 8, at);
        at
    });
    m.long(root, 0x18, id(1, 0));
    m.half(root, 0x20, count);
    m.half(root, 0x22, count);
    m.word(root, 0x28, file.name);
    for (i, d) in file.models.iter().enumerate() {
        let to = i * size;
        m.long(ids, i * 8, id(2, to));
        m.long(models, to + 0x08, d.key);
        m.long(models, to + place(d.kind), d.file);
        m.long(models, to + 0x30, d.flags);
        m.floats(models, to + 0x38, &[d.lod]);
        m.floats(models, to + 0x40, &d.min);
        m.floats(models, to + 0x4C, &d.max);
        m.floats(models, to + 0x58, &d.centre);
        m.floats(models, to + 0x64, &[d.radius, 0., 0., d.hd]);
        m.word(models, to + 0x6C, d.more);
        // The title copies the first one into the archetype (0x517DDF7).
        // The second one is the field called `name`.
        m.word(models, to + 0x74, d.name32);
        m.word(models, to + 0x78, d.name32);
        m.word(models, to + 0x80, if d.solid { d.file32 } else { 0 });
        m.word(models, to + 0x84, u32::from(d.kind));
        m.word(models, to + 0x88, d.file32);
        m.long(models, to + 0xA0, d.key);
    }
    w.file(VERSION)
}

/// Every pointer and every id is followed, every record compared, and
/// nothing may be left over.
pub(super) fn read(bytes: &[u8]) -> Result<TypeFile, String> {
    let r = Reader::open(bytes, VERSION)?;
    let head = r.room("head", MAIN, HEAD, 16)?;
    same("magic", head.word(0x10), MAGIC)?;
    same("platform", head.word(0x14), u32::from(PLATFORM))?;
    for to in [0, 0x18, 0x40, 0x50, 0x58] {
        same("a part of the head that is not used", head.long(to), 0)?;
    }
    let pieces = r.room("pieces", head.long(8), PIECES, 16)?;
    if pieces.0.iter().any(|&b| b != 0) {
        return Err("the list of pieces is not empty".into());
    }

    same("classes", usize::from(head.half(0x48)), CLASSES.len())?;
    let records = r.room("classes", head.long(0x28), CLASSES.len() * RECORD, 16)?;
    for (i, class) in CLASSES.iter().enumerate() {
        let to = i * RECORD;
        same("class name", records.word(to), class.name)?;
        same("class key", records.word(to + 4), class.key)?;
        same("class flags and alignment", records.long(to + 8), 3 << 8)?;
        same("class size", records.long(to + 0x18) as u32, class.size)?;
        same("class +1C", records.half(to + 0x1C), 0)?;
        same(
            "class members",
            usize::from(records.half(to + 0x1E)),
            class.members.len(),
        )?;
        let len = class.members.len() * MEMBER;
        let members = r.room("members", records.long(to + 0x10), len, 16)?;
        for (n, member) in class.members.iter().enumerate() {
            let to = n * MEMBER;
            let found: Member = (
                members.word(to),
                members.word(to + 4),
                members.byte(to + 8),
                members.byte(to + 9),
                members.half(to + 10),
                members.word(to + 12),
            );
            same("member", found, *member)?;
        }
    }

    same("enums", usize::from(head.half(0x4A)), CHOICES.len())?;
    let choices = r.room("enums", head.long(0x30), CHOICES.len() * CHOICE, 16)?;
    for (i, choice) in CHOICES.iter().enumerate() {
        let to = i * CHOICE;
        same("enum name", choices.word(to), choice.name)?;
        same("enum key", choices.word(to + 4), choice.key)?;
        let count = choice.entries.len();
        same("enum entries", choices.long(to + 0x10), count as u64)?;
        let entries = r.room("entries", choices.long(to + 8), count * 0x10, 16)?;
        for (n, &name) in choice.entries.iter().enumerate() {
            let found = (entries.long(n * 0x10), entries.long(n * 0x10 + 8));
            same("enum entry", found, (n as u64, u64::from(name)))?;
        }
    }

    let count = usize::from(head.half(0x4C));
    same("head +4E", head.half(0x4E), 0)?;
    let table = r.room("table", head.long(0x38), count * 0x10, 16)?;
    let blocks = (0..count)
        .map(|i| {
            let to = i * 0x10;
            let len = table.word(to + 4) as usize;
            let block = r.room("data", table.long(to + 8), len, 16)?;
            Ok((table.word(to), block))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut used = vec![0; count];
    // `len` bytes of type `kind` at an id: the block, and the place in it.
    let mut follow = |what: &str, id: u64, kind: u32, len: usize| {
        let (n, to) = ((id & 0xF_FFFF) as usize, (id >> 20) as usize);
        let found = n.checked_sub(1).and_then(|n| Some((n, blocks.get(n)?)));
        match found {
            Some((n, b)) if b.0 == kind && to + len <= b.1.0.len() && id >> 56 == 0 => {
                used[n] += len;
                Ok((&b.1, to))
            }
            _ => Err(format!("{what}: the id {id:X} leads nowhere")),
        }
    };

    let (root, to) = follow("root", head.long(0x20), ROOT.name, ROOT.size as usize)?;
    same("place of the root", to, 0)?;
    let models = usize::from(root.half(0x20));
    same("room for models", usize::from(root.half(0x22)), models)?;
    rest_is_empty("root", root, 0, &[(0x18, 12), (0x28, 4)])?;
    let (ids, from) = follow("models", root.long(0x18), IDS, models * 8)?;
    let mut out = TypeFile {
        name: root.word(0x28),
        models: Vec::new(),
    };
    for i in 0..models {
        let size = MODEL.size as usize;
        let (b, to) = follow("model", ids.long(from + 8 * i), MODEL.name, size)?;
        out.models.push(definition(b, to)?);
    }
    for (used, block) in used.iter().zip(&blocks) {
        same("bytes in use", *used, block.1.0.len())?;
    }
    r.finish()?;
    Ok(out)
}

fn definition(b: &Block, to: usize) -> Result<Definition, String> {
    let key = b.long(to + 8);
    let name32 = b.word(to + 0x74);
    same("the second short name", b.word(to + 0x78), name32)?;
    let kind = b.byte(to + 0x84);
    if ![FRAGMENT, DRAWABLE].contains(&kind) {
        return Err(format!("asset type {kind}"));
    }
    let file32 = b.word(to + 0x88);
    let solid = b.word(to + 0x80) != 0;
    if solid {
        same("the name of the physics file", b.word(to + 0x80), file32)?;
    }
    same("guid", b.long(to + 0xA0), key)?;
    rest_is_empty(
        "model",
        b,
        to,
        &[
            (0x08, 8),
            (place(kind), 8),
            (0x30, 12),
            (0x40, 40),
            (0x6C, 16),
            (0x80, 5),
            (0x88, 4),
            (0xA0, 8),
        ],
    )?;
    Ok(Definition {
        key,
        name32,
        kind,
        file: b.long(to + place(kind)),
        file32,
        solid,
        flags: b.long(to + 0x30),
        more: b.word(to + 0x6C),
        lod: b.floats::<1>(to + 0x38)[0],
        hd: b.floats::<1>(to + 0x70)[0],
        centre: b.floats(to + 0x58),
        radius: b.floats::<1>(to + 0x64)[0],
        min: b.floats(to + 0x40),
        max: b.floats(to + 0x4C),
    })
}

/// All bytes but the `known` places (start, length) have to be 0.
fn rest_is_empty(
    what: &str,
    b: &Block,
    from: usize,
    known: &[(usize, usize)],
) -> Result<(), String> {
    let size = if what == "root" {
        ROOT.size
    } else {
        MODEL.size
    } as usize;
    match (0..size).find(|&i| {
        b.byte(from + i) != 0 && !known.iter().any(|&(at, len)| (at..at + len).contains(&i))
    }) {
        Some(i) => Err(format!("{what}: something at {i:X}")),
        None => Ok(()),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Made-up numbers, apart from the keys and the name.
    pub(in super::super) fn made_up() -> Stock {
        Stock {
            keys: Some([0x5F69_E035, 0x5EA0_EAC2]),
            name32: Some(joaat(PLASTER_NAME.as_bytes())),
            kind: Some(0x29),
            flags: Some(0x1234_5678_9ABC_DEF0),
            lod: Some(77.),
            hd: Some(-1.),
            sphere: Some([0.1, 0.2, 0.3, 4.]),
            min: Some([-1., -2., -3.]),
            max: Some([1.5, 2.5, 3.5]),
        }
    }

    /// The file of test (a), from the numbers of the running title.
    pub(in super::super) fn test_a() -> Vec<u8> {
        let v = PLASTER.complete().unwrap();
        checked(&TypeFile {
            name: joaat(b"pm_test_a"),
            models: vec![Definition::like("pm_test_a", PLASTER_NAME, &v).unwrap()],
        })
        .unwrap()
    }

    fn file(models: &[&str]) -> TypeFile {
        let values = made_up().complete().unwrap();
        TypeFile {
            name: joaat(b"pm_test_a"),
            models: models
                .iter()
                .map(|n| Definition::like(n, PLASTER_NAME, &values).unwrap())
                .collect(),
        }
    }

    /// As the plaster sheet, but not measured.
    pub(in super::super) fn unmeasured() -> Stock {
        Stock {
            keys: None,
            flags: None,
            max: None,
            ..PLASTER
        }
    }

    #[test]
    fn nothing_is_written_while_a_value_is_missing() {
        let e = unmeasured().complete().unwrap_err();
        for part in ["keys (M11)", "flags (M3 flags)", "max (M3 box)"] {
            assert!(e.contains(part), "{e}");
        }
        assert!(!e.contains("lod"), "{e}");
    }

    #[test]
    fn the_plaster_sheet_as_measured_gives_a_file() {
        let v = PLASTER.complete().unwrap();
        let d = Definition::like("pm_test_a", PLASTER_NAME, &v).unwrap();
        assert_eq!((d.kind, d.solid), (FRAGMENT, true));
        let f = TypeFile {
            name: joaat(b"pm_test_a"),
            models: vec![d],
        };
        assert_eq!(read(&checked(&f).unwrap()), Ok(f));
    }

    #[test]
    fn a_drawable_comes_back_as_one_with_and_without_collision() {
        for (kind, solid) in [(2, false), (0x22, true)] {
            let mut stock = made_up();
            stock.kind = Some(kind);
            let v = stock.complete().unwrap();
            let d = Definition::like("pm_test_b", PLASTER_NAME, &v).unwrap();
            assert_eq!((d.kind, d.solid), (DRAWABLE, solid));
            checked(&TypeFile {
                name: 1,
                models: vec![d],
            })
            .unwrap();
        }
    }

    #[test]
    fn values_that_do_not_fit_are_refused() {
        let like = |change: fn(&mut Stock)| {
            let mut s = made_up();
            change(&mut s);
            Definition::like("pm_test_a", PLASTER_NAME, &s.complete().unwrap()).unwrap_err()
        };
        assert!(like(|s| s.keys = Some([0x5F69_E035, 1])).contains("class keys"));
        assert!(like(|s| s.name32 = Some(1)).contains("short name"));
        assert!(like(|s| s.kind = Some(0x23)).contains("kind"));
        assert!(like(|s| s.kind = Some(0x24)).contains("kind"));
        for change in [
            (|s| s.lod = Some(0.)) as fn(&mut Stock),
            |s| s.hd = Some(f32::NAN),
            |s| s.sphere = Some([0.; 4]),
            |s| s.max = Some([1., 2., -3.]),
        ] {
            assert!(like(change).contains("no sense"));
        }
    }

    #[test]
    fn a_file_comes_back_field_by_field() {
        for names in [&["pm_test_a"][..], &["pm_test_a", "pm_test_b", "pm_test_c"]] {
            let f = file(names);
            let bytes = checked(&f).unwrap();
            assert_eq!(bytes[..8], *b"RSC8\x01\x1F\0\0");
            assert_eq!(bytes.len() % 16, 0);
            // Not a byte of it depends on chance.
            assert_eq!(bytes, checked(&f).unwrap());
        }
        let f = file(&["pm_test_a"]);
        assert_eq!(f.models[0].key, mm3("pm_test_a"));
        assert_eq!(f.models[0].file, 0xE029_B9C8_2855_83DE);
        assert_eq!(f.models[0].file32, 0xF49A_1F2C);
        assert!(checked(&file(&[])).is_err());
    }

    /// What the title's own code would read, from the bare bytes.
    #[test]
    fn the_places_are_those_the_title_reads() {
        let bytes = checked(&file(&["pm_test_a"])).unwrap();
        let b = Block(bytes[16..].to_vec());
        let at = |p: u64| (p - MAIN) as usize;
        let block = |id: u64| {
            let n = (id & 0xF_FFFF) as usize - 1;
            at(b.long(at(b.long(0x38)) + 0x10 * n + 8)) + (id >> 20) as usize
        };
        let root = block(b.long(0x20));
        assert_eq!(b.half(root + 0x20), 1);
        let model = block(b.long(block(b.long(root + 0x18))));
        assert_eq!(b.long(model + 8), mm3("pm_test_a"));
        assert_eq!(b.word(model + 0x84), 1);
        assert_eq!(b.long(model + 0x20), 0);
        assert_eq!(b.long(model + 0x28), mm3(PLASTER_NAME));
        assert_ne!(b.word(model + 0x80), 0);
        assert_eq!(b.floats::<4>(model + 0x58), [0.1, 0.2, 0.3, 4.]);
        assert_eq!(b.floats::<1>(model + 0x70), [-1.]);
        // The letter which keeps the title from moving numbers (0x465AA0).
        assert_eq!(b.byte(0x14), b'z');
    }

    #[test]
    fn every_flipped_bit_is_noticed() {
        let f = file(&["pm_test_a"]);
        let good = checked(&f).unwrap();
        for i in 0..good.len() {
            for bit in [0, 3, 7] {
                let mut bad = good.clone();
                bad[i] ^= 1 << bit;
                assert_ne!(read(&bad), Ok(f.clone()), "byte {i:X} bit {bit}");
            }
        }
    }
}
