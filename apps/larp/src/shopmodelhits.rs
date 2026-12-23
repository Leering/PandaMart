//! NOT FOR PLAYERS: a measurement for one question. The ceiling of a house of
//! models gets too little light from below. When a ray hits a part, its program
//! reads a record of 0x74 bytes about that part. Is there a word in ours that
//! differs from the record of the stock sheet with the same look?
//!
//! Off unless `PANDAMART_RAY_WORDS=1` and `LARP_TEST_DND=1` are both set. It
//! only reads memory. Nothing in the title is called or changed.
//!
//! The title fills the record while a model is loading (0x52ED350, 0x4EE0570)
//! and keeps it. In each frame it copies it into the table of that frame
//! (0x2926EC) and puts the object into a list, with a mask that says which rays
//! see it (0x4E93BD0). Both are looked at as well.

use super::{Block, Host, Memory, rays, stock};
use crate::modaddr::internal;

/// Holds the records made while loading; they begin where +20 points.
const POOL: usize = 0x840_63E0;
/// The records of this frame.
const FRAME: usize = internal::RAY_FRAME_RECORDS.key();
/// Room in it (0x4EE01BD).
const ROOM: usize = 0x4000;
/// The list of the objects in the scene for rays: room, count, place.
const OBJECTS: usize = 0x840_A520;
const OBJECT: usize = 0x60;
/// Records name lists, corners and pictures by a number: 32 bytes each, from
/// here on. The first is for the mesh, the second for pictures.
const VIEWS: usize = 0xA94_3AA0;
/// The white picture that a record gets if its own is not there (0x4EE072F).
const WHITE: usize = 0x9F3_61D0;
/// What the title has of each pack of pictures, 16 bytes each (0x4EE12BC).
const PICTURES: usize = 0x9C3_E108;
const RECORD: usize = 0x74;
const WORDS: usize = RECORD / 4;
/// How many looks at a frame that the title is just at work on.
const LOOKS: u32 = 60;

/// Words of an archetype that can decide how its object gets into the scene.
/// The names and pointers between them are left out.
const TYPE: [usize; 11] = [
    0x50, 0x54, 0x80, 0x84, 0x88, 0x8C, 0x90, 0x94, 0x98, 0x9C, 0xA0,
];

/// Where in the record, and what it is.
const LIST: usize = 0x0C / 4;
const CORNERS: usize = 0x10 / 4;
const PICTURE: usize = 0x34 / 4;
const COLOUR: usize = 0x44 / 4;
/// What each mesh and each material has of its own, so it says nothing about
/// the difference to a stock sheet: the frame, the list, the corners, the place
/// of the normals behind the points, and the places of two sets of numbers. The
/// word at +5C is never written for such objects (0x4EE0570).
const OWN: [usize; 7] = [
    0x08 / 4,
    LIST,
    CORNERS,
    0x24 / 4,
    0x40 / 4,
    0x5C / 4,
    0x60 / 4,
];
const NAMES: [&str; WORDS] = [
    "row and marks",
    "marks and levels of the picture",
    "frame",
    "list",
    "corners",
    "second corners",
    "packed list",
    "place of the points",
    "step of the points",
    "place of the normals",
    "step of the normals",
    "place of element 8",
    "step of element 8",
    "picture",
    "second picture",
    "third picture",
    "numbers",
    "red",
    "green",
    "blue",
    "alpha",
    "rough",
    "word of the object",
    "tint",
    "more numbers",
    "own corners",
    "old corners",
    "fourth picture",
    "fifth picture",
];

type Words = [u32; WORDS];

fn words(b: &Block, n: usize) -> Words {
    b.words(RECORD * n)
}

pub(super) fn wanted(host: &impl Host) -> bool {
    let is_1 = |name| host.var(name).as_deref() == Some("1");
    is_1("PANDAMART_RAY_WORDS") && is_1("LARP_TEST_DND")
}

/// The picture of a part as the title would find it now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Picture {
    number: u32,
    /// As the record has it in the upper four bits of its second word.
    levels: u32,
    size: [u16; 2],
}

/// What a record of this part should say, from the loaded model.
struct Part {
    effect: u32,
    /// The place of its picture. Two parts with the same look have the same.
    slot: usize,
    now: Option<Picture>,
    /// The numbers of its list and of its corners.
    views: [u32; 2],
}

fn picture(memory: &Memory<impl Host>, object: usize) -> Option<Picture> {
    let first = memory.block(memory.image, VIEWS + 8, 8)?.long(0);
    let o = memory.block(object, 0, 0x20)?;
    let what = memory.block(o.pointer(8), 0x38, 0xB)?;
    let size = [what.half(0), what.half(2)];
    let small = size[0] <= 4 && size[1] < 5;
    Some(Picture {
        number: (o.long(0x18).wrapping_sub(first) >> 5) as u32,
        levels: if small { 9 } else { what.byte(10).into() },
        size,
    })
}

/// The object of a picture that a material names, if it is loaded (0x4EE12A0).
fn loaded(memory: &Memory<impl Host>, slot: usize) -> Option<usize> {
    if slot & super::BY_NAME == 0 {
        return Some(slot).filter(|&s| s != 0);
    }
    let pack = memory.block(slot & !super::BY_NAME, 6, 2)?.half(0);
    let packs = memory.block(memory.image, PICTURES, 8)?.pointer(0);
    let p = memory.block(packs, 16 * usize::from(pack), 16)?;
    let there = p.byte(12) != 0;
    let there = there.then(|| memory.block(p.pointer(0), 0x28, 8))??;
    Some(there.pointer(0))
}

fn part(memory: &Memory<impl Host>, at: usize, (geometry, number): (usize, usize)) -> Option<Part> {
    let group = memory.block(at, 0x10, 8)?.pointer(0);
    let list = memory.block(group, 0x10, 8)?.pointer(0);
    let s = memory.block(list, 8 * number, 8)?.pointer(0);
    let s = memory.block(s, 0, 0x40)?;
    let effect = memory.block(s.pointer(0), 0, 8)?.pointer(0);
    let row = memory.block(s.pointer(0), stock::RAY_NUMBER, 2)?.half(0);
    let rows = memory.block(memory.image, stock::RAY_ROWS, 8)?.pointer(0);
    let row = memory.block(rows, 0x30 * usize::from(row), 0x30)?;
    // Which of the effect's names is the picture; 0 for none.
    let slot = match usize::from(row.byte(8)) {
        0 => 0,
        n => {
            let names = memory.block(effect, 0x50, 8)?.pointer(0);
            let name = memory.block(names, 16 * (n - 1), 16)?;
            let place = 8 * usize::from(name.half(8));
            match name.byte(12) {
                0 => memory.block(s.pointer(0x10), place, 8)?.pointer(0),
                _ => 0,
            }
        }
    };
    let first = memory.block(memory.image, VIEWS, 8)?.long(0);
    let view = |buffer: usize| {
        let view = memory.block(buffer, 0x28, 8)?.pointer(0);
        let to = memory.block(view, 0x18, 8)?.long(0);
        Some((to.wrapping_sub(first) >> 5) as u32)
    };
    let g = memory.block(geometry, 0, 0x48)?;
    let list = memory.block(g.pointer(0x40), 0, 8)?.pointer(0);
    let hash = memory.effect_hash(s.pointer(0));
    Some(Part {
        effect: u32::from_str_radix(&hash, 16).unwrap_or(0),
        slot,
        now: loaded(memory, slot).and_then(|o| picture(memory, o)),
        views: [view(list)?, view(g.pointer(8))?],
    })
}

/// A model with its records as they were made while it was loading.
struct Model {
    label: String,
    /// The level that the records are of.
    level: u16,
    kind: [u32; TYPE.len()],
    parts: Vec<Part>,
    records: Vec<Words>,
}

fn model(memory: &Memory<impl Host>, label: &str, key: u64) -> Result<Model, String> {
    let bad = |what: &str| format!("{what} cannot be read");
    let at = stock::drawable(memory, key)?;
    let a = memory.archetype(key).ok_or("not known")?;
    let kind = memory.block(a, 0, 0xA4).ok_or_else(|| bad("its type"))?;
    let a = memory.block(a, 0xB8, 8).ok_or_else(|| bad("its records"))?;
    let (count, from) = (a.half(0), a.word(4));
    let level = count >> 14;
    let count = usize::from(count & 0x3FFF);
    if from == u32::MAX || count == 0 || count > 256 {
        return Err(format!("no records: {count} at {from:X}"));
    }
    // The rays can take the second level, as they do for the stock sheets
    // (0x52ECF70). The parts have to be of the same level as the records.
    let parts: Option<Vec<_>> = stock::parts_of(memory, at, level)
        .ok_or_else(|| bad("the level of its records"))?
        .into_iter()
        .map(|p| part(memory, at, p))
        .collect();
    let all = || {
        let pool = memory.block(memory.image, POOL, 8)?.pointer(0);
        let first = memory.block(pool, 0x20, 8)?.pointer(0);
        memory.block(first, from as usize, RECORD * count)
    };
    let all = all().ok_or_else(|| bad("the store of the records"))?;
    Ok(Model {
        label: label.into(),
        level,
        kind: TYPE.map(|at| kind.word(at)),
        parts: parts.ok_or_else(|| bad("a part"))?,
        records: (0..count).map(|n| words(&all, n)).collect(),
    })
}

/// Where two records differ, leaving out what is always the mesh's own.
fn differ(a: &Words, b: &Words, leave: &[usize]) -> String {
    let all: Vec<_> = (0..WORDS)
        .filter(|i| a[*i] != b[*i] && !leave.contains(i))
        .map(|i| {
            format!(
                "+{:02X} {}: {:08X}, not {:08X}",
                4 * i,
                NAMES[i],
                a[i],
                b[i]
            )
        })
        .collect();
    match all.is_empty() {
        true => "no word".into(),
        false => all.join("; "),
    }
}

fn hex(r: &Words) -> String {
    r.map(|w| format!("{w:X}")).join(" ")
}

impl Model {
    /// Which part a record is of, by its list and its corners.
    fn part_of(&self, r: &Words) -> Option<usize> {
        let views = [r[LIST], r[CORNERS]];
        self.parts.iter().position(|p| p.views == views)
    }

    fn picture(&self, r: &Words, p: &Part, white: Option<Picture>) -> String {
        let levels = r[1] >> 28;
        let said = match (p.now, white) {
            (Some(now), _) if now.number == r[PICTURE] => {
                let same = if now.levels & 15 == levels {
                    ""
                } else {
                    "NOT "
                };
                format!(
                    "its own, {}x{}, {same}the same levels",
                    now.size[0], now.size[1]
                )
            }
            (now, Some(white)) if white.number == r[PICTURE] => {
                format!("the title's WHITE one, its own would be {now:?}")
            }
            (now, _) => format!("ANOTHER one, its own would be {now:?}"),
        };
        format!("picture {:X} with {levels} levels: {said}", r[PICTURE])
    }

    /// One line for each record: what it holds, and against the stock sheet
    /// with the same picture, by its name or by the number in the record.
    fn lines(&self, sheets: &[Self], white: Option<Picture>) -> Vec<String> {
        let mut out = vec![format!(
            "ray words, {}: {} records for {} parts of level {}; type {}",
            self.label,
            self.records.len(),
            self.parts.len(),
            self.level,
            TYPE.iter()
                .zip(self.kind)
                .map(|(at, w)| format!("{at:X}:{w:X}"))
                .collect::<Vec<_>>()
                .join(" ")
        )];
        for (n, r) in self.records.iter().enumerate() {
            let label = format!("ray words, {} {n}", self.label);
            let Some(i) = self.part_of(r) else {
                out.push(format!(
                    "{label}: the list or the corners are of NO part; {}",
                    hex(r)
                ));
                continue;
            };
            let p = &self.parts[i];
            let colour: [f32; 4] = std::array::from_fn(|c| f32::from_bits(r[COLOUR + c]));
            out.push(format!(
                "{label}: part {i}, effect {:08X}; {}; colour {colour:?}; {}",
                p.effect,
                self.picture(r, p, white),
                hex(r)
            ));
            let same = sheets.iter().find_map(|s| {
                let of = |o: &&Words| {
                    o[PICTURE] == r[PICTURE]
                        || s.part_of(o).is_some_and(|i| s.parts[i].slot == p.slot)
                };
                Some((s, s.records.iter().find(of)?))
            });
            if let Some((sheet, other)) = same.filter(|_| p.slot != 0) {
                out.push(format!(
                    "{label} against {}: {}",
                    sheet.label,
                    differ(r, other, &OWN)
                ));
            }
        }
        out
    }

    /// The same records in the table of this frame, and how the object is in
    /// the scene. `None` if the title was at work on it.
    fn frame(&self, memory: &Memory<impl Host>, key: u64) -> Option<Vec<String>> {
        let at = rays::scene(memory, key)?;
        let table = memory.block(memory.image, FRAME, 8)?.pointer(0);
        let (first, count) = (usize::from(at.first), self.records.len());
        if first + count > ROOM {
            return None;
        }
        let now = memory.block(table, RECORD * first, RECORD * count)?;
        let now: Vec<_> = (0..count).map(|n| words(&now, n)).collect();
        let same = |(a, b): (&Words, &Words)| [a[LIST], a[CORNERS]] == [b[LIST], b[CORNERS]];
        if !now.iter().zip(&self.records).all(same) {
            return None;
        }
        let label = format!("ray words, {} in this frame", self.label);
        let mut out: Vec<_> = now
            .iter()
            .zip(&self.records)
            .enumerate()
            .map(|(n, (a, b))| format!("{label} {n}: {}", differ(a, b, &[])))
            .collect();
        let head = memory.block(memory.image, OBJECTS, 16)?;
        let count = (head.word(4) as usize)
            .min(head.word(0) as usize)
            .min(0x4000);
        let list = memory.block(head.pointer(8), 0, OBJECT * count)?;
        // How many objects there are with each mask.
        let mut masks = std::collections::BTreeMap::new();
        let mut found = Vec::new();
        for o in (0..count).map(|i| OBJECT * i) {
            let more = list.long(o + 0x48);
            let kind = (list.byte(o + 0x43), more >> 24 & 0x7_FFFF_FFFF, more >> 59);
            *masks.entry(kind).or_insert(0) += 1;
            if at.structures.contains(&list.pointer(o + 0x50)) {
                found.push((kind, more & 0xFF_FFFF));
            }
        }
        if found.is_empty() {
            return None;
        }
        for ((mask, scenes, marks), record) in found {
            out.push(format!(
                "{label}: in the scene with mask {mask:02X}, scenes {scenes:X}, marks {marks:X}, first record {record} of {first}"
            ));
        }
        let mut masks: Vec<_> = masks.into_iter().collect();
        masks.sort_by_key(|m| std::cmp::Reverse(m.1));
        let masks: Vec<_> = masks
            .iter()
            .take(8)
            .map(|((mask, scenes, marks), n)| format!("{n} with {mask:02X} {scenes:X} {marks:X}"))
            .collect();
        out.push(format!("{label}: {count} objects, {}", masks.join(", ")));
        Some(out)
    }
}

/// All lines of the measurement. `sheets` are the stock sheets that our looks
/// come from, `all` the models that stand: label and key.
pub(super) fn lines(
    memory: &Memory<impl Host>,
    sheets: &[(&str, u64)],
    all: &[(&str, u64)],
) -> Vec<String> {
    let white = || {
        let at = memory.block(memory.image, WHITE, 8)?.pointer(0);
        picture(memory, memory.block(at, 0x28, 8)?.pointer(0))
    };
    let white = white();
    let mut out = vec![format!(
        "ray words: the title's white picture is {white:X?}"
    )];
    let mut known = Vec::new();
    for (label, key) in sheets {
        match model(memory, label, *key) {
            Ok(m) => {
                out.extend(m.lines(&[], white));
                known.push(m);
            }
            Err(why) => out.push(format!("ray words, {label}: {why}")),
        }
    }
    for (label, key) in all {
        let m = match model(memory, label, *key) {
            Ok(m) => m,
            Err(why) => {
                out.push(format!("ray words, {label}: {why}"));
                continue;
            }
        };
        out.extend(m.lines(&known, white));
        match (0..LOOKS).find_map(|_| m.frame(memory, *key)) {
            Some(lines) => out.extend(lines),
            None => out.push(format!(
                "ray words, {label} in this frame: NOT SEEN in {LOOKS} looks"
            )),
        }
    }
    out
}

#[cfg(test)]
#[path = "shopmodelhits_tests.rs"]
mod tests;
