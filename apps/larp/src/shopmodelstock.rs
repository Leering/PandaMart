//! Reads one stock mesh of the running title, for test (b): how it is laid
//! out, and whether shopmodelpack.rs understands it. Everything is also turned
//! round: the numbers of the stock mesh are unpacked, packed again, and
//! compared with the words that the title has. Only counts of what is equal
//! go into the log. Nothing of the mesh or of a picture is kept or written.
//!
//! A material needs the names of its textures. The title keeps no names, only
//! places in its lists, and finds a place by a key of 64 bits (0x4F66AC0).
//! `keys` goes the other way. Eleven bits of a key the title never looks at:
//! they are 0 here.

use super::checkdraw::INSTANCED;
use super::draw::{Covered, Element, Form, Material, NUMBER, PALETTE, TABLE, Value};
use super::pack::{self, Facing, Frame, HEAD, HEAD_OF, List, cross, unit};
use super::{
    ARCHETYPES, BY_NAME, Block, DRAWABLE, DRAWABLES, FRAGMENT, FRAGMENTS, Host, Memory, NO_SLOT,
};

/// The title's list of textures by key. One byte says that it is ready; then
/// for each pack where its places are, for each of 4096 lists how long it is,
/// and where.
const READY: usize = 0x929_DF18;
const PACKS: usize = 0x929_CF20;
const COUNTS: usize = 0x929_DF20;
const LISTS: usize = 0x929_FF30;
const ALL_LISTS: usize = 0x1000;
/// An object whose effect has this texture is left out of the ordinary way of
/// the ray tracing (0xB7C6C, 0x32640CA).
pub(super) const HIDDEN: u32 = 0x1501_2CBE;
/// The title's rows of effects, 0x30 bytes each, by the number that an effect
/// has at +0xD14 (0x52ED168). They say how the ray tracing takes a mesh.
pub(super) const RAY_ROWS: usize = 0x842_0A48;
pub(super) const RAY_NUMBER: usize = 0xD14;
/// Where an effect says what its numbers are like (0x4F968BC), and how many
/// bytes one of each of the 15 kinds has (0x4F96A1A).
const NUMBERS: usize = 0xC88;
const NUMBER_SIZES: usize = 0x61E_DA10;
/// Goes with the palette, by its name.
const PALETTE_ROW: u32 = 0xFDD7_96CF;
/// The kind that is taken with an index buffer and not with the packed list
/// (0x4EE065F). Our models have none, and the title does not ask (0x4EE114A).
const BY_INDEX: u32 = 0xC;
/// What a list has sorted: the upper 41 bits of the key.
const UPPER: u64 = (1 << 41) - 1;
/// No stock model used here has as many bytes in one buffer.
const LARGEST: usize = 0x40_0000;

/// One material as the title keeps it.
#[derive(Clone, Debug, Default)]
pub(super) struct Shader {
    effect: u32,
    marks: (u16, u32),
    store: u16,
    /// Parameter, and where the title has the place of the texture; 0 if it
    /// did not find it by its name.
    textures: Vec<(u32, usize)>,
    /// All places for textures, as they are now.
    slots: Vec<usize>,
    /// Which of them is for the palette.
    palette_at: Option<usize>,
    /// Width and height of its own palette.
    palette: Option<[u16; 2]>,
    buffers: Vec<Vec<u8>>,
    values: Vec<Value>,
    /// How many numbers of the effect cannot be read.
    lost: usize,
    /// Its effect has a texture that keeps an object out of the ordinary way
    /// of the ray tracing.
    hidden: bool,
    /// How the ray tracing takes a mesh with this effect.
    kind: u32,
}

/// One part of a mesh as the title keeps it.
pub(super) struct Mesh {
    vertices: [u16; 3],
    data: Block,
    format: Block,
    list: [u16; 3],
    counts: u64,
    packed: Block,
    /// Whether the vertices and the packed list have a view.
    views: [bool; 2],
}

/// What came out of a stock mesh.
#[derive(Debug)]
pub(super) struct Tried {
    pub form: Form,
    /// For the log: heads, points, lists.
    pub lines: [String; 3],
    /// The parts of the textures that each side of the model shows.
    pub shown: String,
    /// Of all triangles (m2).
    pub area: f64,
    /// None if its largest side shows no picture.
    pub fit: Option<Fit>,
    /// The square metres that one picture covers by our sums, for the two
    /// places in the pictures that we know.
    pub covers: [Option<f64>; 2],
}

/// How a picture lies on the largest side of a stock mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fit {
    /// What one picture covers (m): level, then upright. Upright is y on a
    /// side that lies flat.
    pub size: [f64; 2],
    /// Its own width stands upright.
    pub turned: bool,
}

impl Fit {
    /// Of triangles: how the place in the picture grows with each metre, u
    /// then v, level then upright; and the size of the triangle.
    fn of(mut all: Vec<([[f64; 2]; 2], f64)>) -> Option<Self> {
        let half = all.iter().map(|t| t.1).sum::<f64>() / 2.;
        // The middle one by area. A few narrow edges do not move it.
        let mut middle = |i: usize, n: usize| {
            all.sort_by(|a, b| a.0[i][n].total_cmp(&b.0[i][n]));
            let mut sum = 0.;
            let found = all.iter().find(|t| {
                sum += t.1;
                sum >= half
            });
            found.map(|t| t.0[i][n].abs())
        };
        let [[ul, uu], [vl, vu]] = [
            [middle(0, 0)?, middle(0, 1)?],
            [middle(1, 0)?, middle(1, 1)?],
        ];
        let turned = uu + vl > ul + vu;
        let [level, upright] = if turned { [vl, uu] } else { [ul, vu] };
        // Below 1 cm or above 100 m it is no picture of a wall.
        let good = [level, upright].iter().all(|m| (0.01..100.).contains(m));
        good.then(|| Self {
            size: [1. / level, 1. / upright],
            turned,
        })
    }
}

fn bad(what: &str) -> impl Fn() -> String + '_ {
    move || format!("{what} cannot be read")
}

/// The loaded drawable of a model.
pub(super) fn drawable(memory: &Memory<impl Host>, key: u64) -> Result<usize, String> {
    let at = memory.archetype_slot(key).ok_or("not known to the title")?;
    let at = memory.object(ARCHETYPES, at).ok_or("not known")?;
    let a = memory.block(at, 0, 0xA0).ok_or_else(bad("the archetype"))?;
    let slot = a.word(0x58) & NO_SLOT;
    let store = match a.byte(0x84) & 7 {
        FRAGMENT => FRAGMENTS,
        DRAWABLE => DRAWABLES,
        kind => return Err(format!("a model of kind {kind}")),
    };
    let at = memory.object(store, slot).ok_or("not loaded")?;
    if store == DRAWABLES {
        return Ok(at);
    }
    let f = memory.block(at, 0x18, 8).ok_or_else(bad("the fragment"))?;
    Ok(f.pointer(0))
}

/// The parts of a drawable in its highest level, each with its material.
pub(super) fn parts(memory: &Memory<impl Host>, at: usize) -> Result<Vec<(usize, usize)>, String> {
    parts_of(memory, at, 0).ok_or_else(bad("the first level"))
}

/// The same for one of its four levels. None if it has no such level.
pub(super) fn parts_of(
    memory: &Memory<impl Host>,
    at: usize,
    level: u16,
) -> Option<Vec<(usize, usize)>> {
    let look = || {
        let place = 0x50 + 8 * usize::from(level & 3);
        let level = memory.block(at, place, 8)?.pointer(0);
        let l = memory.block(level, 0, 0x10)?;
        let mut out = Vec::new();
        for i in 0..usize::from(l.half(8).min(8)) {
            let m = memory.block(l.pointer(0), 8 * i, 8)?.pointer(0);
            let m = memory.block(m, 0, 0x38)?;
            for n in 0..usize::from(m.half(0x36).min(32)) {
                let part = memory.block(m.pointer(8), 8 * n, 8)?.pointer(0);
                let which = memory.block(m.pointer(0x20), 2 * n, 2)?.half(0);
                out.push((part, usize::from(which)));
            }
        }
        Some(out)
    };
    look().filter(|p: &Vec<_>| !p.is_empty())
}

/// What the title itself goes by when it asks for the pictures of a stock model
/// (`draw::fine`): how many square metres one picture covers, for each of the
/// parts that `parts` finds. None for a part that the table leaves out.
pub(super) fn covered(
    memory: &Memory<impl Host>,
    at: usize,
) -> Result<Vec<Option<Covered>>, String> {
    let look = || {
        let root = memory.block(at, 0xB0, 9)?;
        let level = memory.block(at, 0x50, 8)?.pointer(0);
        let l = memory.block(level, 0, 0x10)?;
        let kind = root.byte(8);
        let table = match root.pointer(0) {
            0 => return Some(Err("no table".into())),
            _ if kind < 3 => return Some(Err(format!("a table of kind {kind}"))),
            at => memory.block(at, 0, TABLE)?,
        };
        // An entry of the list at `to`, if it is long enough.
        let entry = |to: usize, i: usize| {
            let long = i < usize::from(table.half(to + 8));
            let entry = long.then(|| memory.block(table.pointer(to), 4 * i, 4))??;
            Some(usize::from(entry.half(0)))
        };
        let mut out = Vec::new();
        for i in 0..usize::from(l.half(8).min(8)) {
            let m = memory.block(l.pointer(0), 8 * i, 8)?.pointer(0);
            let m = memory.block(m, 0, 0x38)?;
            for n in 0..usize::from(m.half(0x36).min(32)) {
                let part = entry(0x10, 0).and_then(|first| entry(0x20, first + i));
                // The title looks at the length of each list, so this does too.
                let place = part.map(|first| first + n);
                let own = place.filter(|p| {
                    let long = |to: usize| usize::from(table.half(to + 8));
                    *p < long(0x30) && 4 * p + 4 <= long(0)
                });
                let own = own.and_then(|p| memory.block(table.pointer(0), 16 * p, 16));
                out.push(own.map(|b| b.floats(0)));
            }
        }
        Some(Ok(out))
    };
    look().ok_or_else(bad("the table for pictures"))?
}

pub(super) fn mesh(memory: &Memory<impl Host>, at: usize) -> Result<Mesh, String> {
    let g = memory.block(at, 0, 0x48).ok_or_else(bad("the part"))?;
    let buffer = |at: usize| {
        let b = memory.block(at, 0, 0x48)?;
        let len = (b.word(8) as usize).checked_mul(usize::from(b.half(0xC) & 0xFFF))?;
        let data = memory.block(b.pointer(0x18), 0, Some(len).filter(|&l| l <= LARGEST)?)?;
        Some((
            [b.half(0xC), b.half(0xE), b.half(0x10)],
            data,
            b.pointer(0x40),
            b.pointer(0x28) != 0,
        ))
    };
    if g.pointer(0x40) == 0 {
        return Err("no packed list".into());
    }
    let (vertices, data, format, view) = buffer(g.pointer(8)).ok_or_else(bad("the vertices"))?;
    let format = memory.block(format, 0, 0x140);
    let beside = memory.block(g.pointer(0x40), 0, 0x10);
    let beside = beside.ok_or_else(bad("the packed list"))?;
    let (list, packed, _, other) = buffer(beside.pointer(0)).ok_or_else(bad("the groups"))?;
    Ok(Mesh {
        vertices,
        data,
        format: format.ok_or_else(bad("the format"))?,
        list,
        counts: beside.long(8),
        packed,
        views: [view, other],
    })
}

pub(super) fn shader(
    memory: &Memory<impl Host>,
    drawable: usize,
    number: usize,
) -> Result<Shader, String> {
    let look = || {
        let group = memory.block(drawable, 0x10, 8)?.pointer(0);
        let list = memory.block(group, 0x10, 8)?.pointer(0);
        let s = memory.block(list, 8 * number, 8)?.pointer(0);
        let s = memory.block(s, 0, 0x40)?;
        let effect = memory.block(s.pointer(0), 0, 8)?.pointer(0);
        let number = memory.block(s.pointer(0), RAY_NUMBER, 2)?.half(0);
        let rows = memory.block(memory.image, RAY_ROWS, 8)?.pointer(0);
        let row = memory.block(rows, 0x30 * usize::from(number), 4)?;
        let e = memory.block(effect, 0, 0x58)?;
        let all = usize::from(e.byte(4));
        let names = memory.block(e.pointer(0x50), 0, all * 16)?;
        let hidden = (0..all).any(|n| names.word(16 * n + 4) == HIDDEN);
        let slots = match usize::from(e.byte(1)) {
            0 => Vec::new(),
            count => {
                let slots = memory.block(s.pointer(0x10), 0, 8 * count)?;
                (0..count).map(|i| slots.pointer(8 * i)).collect()
            }
        };
        let mut textures = Vec::new();
        let (mut palette, mut palette_at) = (None, None);
        for n in (0..all).filter(|n| names.byte(16 * n + 12) == 0) {
            let name = names.word(16 * n + 4);
            let place = usize::from(names.half(16 * n + 8));
            let p = *slots.get(place)?;
            if name == PALETTE {
                palette_at = Some(place);
                palette = (p != 0 && p & BY_NAME == 0)
                    .then(|| memory.block(memory.block(p, 8, 8)?.pointer(0), 0x38, 4))
                    .flatten()
                    .map(|b| [b.half(0), b.half(2)]);
                textures.push((name, 0));
            } else {
                textures.push((name, if p & BY_NAME == 0 { 0 } else { p & !BY_NAME }));
            }
        }
        let (buffers, values, lost) = numbers(memory, &s, &e, &names)?;
        Some((
            s.pointer(0),
            Shader {
                effect: 0,
                marks: (s.half(0x38), s.word(0x3C) & !0x8000),
                store: s.half(0x3A).max(e.half(6)),
                textures,
                slots,
                palette_at,
                palette,
                buffers,
                values,
                lost,
                hidden,
                kind: row.word(0) & 0x1C,
            },
        ))
    };
    let (effect, mut found) = look().ok_or_else(bad("the material"))?;
    let hash = memory.effect_hash(effect);
    found.effect = u32::from_str_radix(&hash, 16).map_err(|_| format!("the effect is {hash}"))?;
    Ok(found)
}

/// The numbers of a loaded material: its buffers as they are, and where in
/// them each parameter lies; and how many of them cannot be read. `s`: the
/// shader, `e`: its effect.
fn numbers(
    memory: &Memory<impl Host>,
    s: &Block,
    e: &Block,
    names: &Block,
) -> Option<(Vec<Vec<u8>>, Vec<Value>, usize)> {
    let mut buffers = Vec::new();
    let count = usize::from(e.byte(0));
    if count != 0 {
        let sizes = memory.block(e.pointer(0x18), 0, 2 * count)?;
        let to = memory.block(s.pointer(8), 0, 8 * count)?;
        for i in 0..count {
            let len = usize::from(sizes.half(2 * i));
            let at = Some(to.pointer(8 * i)).filter(|&at| at != 0 && len != 0);
            let bytes = at.and_then(|at| memory.block(at, 0, len));
            buffers.push(bytes.map_or_else(Vec::new, |b| b.0));
        }
    }
    let own: Vec<_> = (0..names.0.len() / 16)
        .filter(|n| u32::from(names.byte(16 * n + 12)) == NUMBER)
        .collect();
    if own.is_empty() {
        return Some((buffers, Vec::new(), 0));
    }
    let table = memory.block(s.pointer(0), NUMBERS, 8)?.pointer(0);
    let first = 0x18 * usize::from(memory.block(table, 0, 2)?.half(0));
    let sizes = memory.block(memory.image, NUMBER_SIZES, 4 * 15)?;
    let mut values = Vec::new();
    let mut lost = 0;
    for n in own {
        let buffer = names.half(16 * n + 8);
        let one = first + 0x18 * usize::from(names.half(16 * n + 10));
        let one = memory.block(table, one, 0x18)?;
        let each = sizes.word(4 * usize::from(one.byte(8)));
        let len = each * u32::from(one.half(10).max(1));
        let start = one.half(12);
        // The title itself does not look (0x4F96942).
        let room = buffers.get(usize::from(buffer)).map_or(0, Vec::len);
        // Nor does our file have room for more in one number.
        if len == 0 || len > 0xFFF || usize::from(start) + len as usize > room {
            lost += 1;
            continue;
        }
        values.push(Value {
            parameter: names.word(16 * n + 4),
            buffer: buffer as u8,
            start,
            len: len as u16,
        });
    }
    Some((buffers, values, lost))
}

/// The passes that a loaded model of ours is drawn in: of its first level, of
/// the model and of the first material.
pub(super) fn passes(memory: &Memory<impl Host>, key: u64) -> Option<[u32; 3]> {
    let at = drawable(memory, key).ok()?;
    let d = memory.block(at, 0, 0xE0)?;
    let level = memory.block(d.pointer(0x50), 0, 8)?.pointer(0);
    let model = memory.block(level, 0, 8)?.pointer(0);
    let model = memory.block(model, 0, 0x38)?;
    let group = memory.block(d.pointer(0x10), 0x10, 8)?.pointer(0);
    let shader = memory.block(group, 0, 8)?.pointer(0);
    let shader = memory.block(shader, 0, 0x40)?;
    Some([d.word(0x80), model.half(0x34).into(), shader.word(0x3C)])
}

/// By what the title places the parts of a loaded model: +0x38 of each
/// material, and whether its group says that all are only for instances
/// (0x51E4620). Then the parts go by a list of places, else by the object.
/// `Err` if some have no place of their own.
pub(super) fn placed(memory: &Memory<impl Host>, key: u64) -> Result<String, String> {
    let look = || {
        let at = drawable(memory, key).ok()?;
        let group = memory.block(memory.block(at, 0x10, 8)?.pointer(0), 0, 0x38)?;
        let count = usize::from(group.half(0x18));
        let list = memory.block(group.pointer(0x10), 0, 8 * count)?;
        let marks = (0..count).map(|i| Some(memory.block(list.pointer(8 * i), 0x38, 2)?.half(0)));
        Some((marks.collect::<Option<Vec<_>>>()?, group.byte(0x30) & 1))
    };
    let (marks, all) = look().ok_or("the materials cannot be read")?;
    let count = marks.iter().filter(|m| *m & INSTANCED != 0).count();
    let line = format!("+38 {marks:04X?}, the group's bit {all}");
    match (count, all) {
        (0, 0) => Ok(format!("{line}: all parts go by the object")),
        (n, 1) if n == marks.len() => Ok(format!("{line}: all parts go by a list for the object")),
        _ => Err(format!("{line}: {count} parts have no place of their own")),
    }
}

/// The place of a texture: its pack, and its number there.
fn place(memory: &Memory<impl Host>, at: usize) -> Option<(u64, u64)> {
    let pack = u64::from(memory.block(at, 4, 1)?.byte(0));
    let to = memory.block(memory.image, PACKS + 8 * pack as usize, 8)?;
    let base = memory.block(to.pointer(0), 0, 8)?.pointer(0);
    let bytes = at.checked_sub(base)?;
    (bytes.is_multiple_of(8) && bytes / 8 < 1 << 15).then_some((pack, bytes as u64 / 8))
}

/// The keys that lead the title to these textures. Goes once through all of
/// its lists.
pub(super) fn keys(memory: &Memory<impl Host>, at: &[usize]) -> Vec<Option<u64>> {
    let mut out = vec![None; at.len()];
    let wanted: Vec<_> = at.iter().map(|&at| place(memory, at)).collect();
    let ready = memory.block(memory.image, READY, 1);
    if wanted.iter().all(Option::is_none) || ready.is_none_or(|b| b.byte(0) == 0) {
        return out;
    }
    let heads = memory
        .block(memory.image, COUNTS, 2 * ALL_LISTS)
        .zip(memory.block(memory.image, LISTS, 8 * ALL_LISTS));
    let Some((counts, lists)) = heads else {
        return out;
    };
    for n in 0..ALL_LISTS {
        let count = usize::from(counts.half(2 * n));
        let Some(list) = memory.block(lists.pointer(8 * n), 0, 8 * count) else {
            continue;
        };
        for i in 0..count {
            let e = list.long(8 * i);
            let found = Some((e >> 41 & 0xFF, e >> 49));
            for (out, _) in out.iter_mut().zip(&wanted).filter(|w| *w.1 == found) {
                *out = Some((e & UPPER) << 23 | n as u64);
            }
        }
    }
    out
}

impl Shader {
    /// Where its textures are, for `keys`.
    pub(super) fn places(&self) -> Vec<usize> {
        self.textures.iter().map(|t| t.1).collect()
    }

    pub(super) fn effect(&self) -> u32 {
        self.effect
    }

    /// Why ray tracing would leave out a model of ours with this material, or
    /// stop the title.
    pub(super) fn not_in_rays(&self) -> Option<&'static str> {
        if self.hidden || self.marks.1 >> 8 & 0x20 == 0 {
            return Some("ray tracing would leave out a model with this material");
        }
        let message = "ray tracing wants an index buffer for this material, and stops without";
        (self.kind == BY_INDEX).then_some(message)
    }

    /// Whether a model of ours can have this material: drawn as solid things
    /// are, and there for ray tracing.
    pub(super) fn solid_and_in_rays(&self) -> bool {
        self.marks.1 & 0xFFFF == 0x7F01 && self.not_in_rays().is_none()
    }

    /// With the textures whose keys are known, and the palette without one.
    pub(super) fn material(&self, keys: &[Option<u64>], form: Form) -> Material {
        let named = self.textures.iter().zip(keys);
        let key = |t: &(u32, usize), k: &Option<u64>| k.or((t.0 == PALETTE).then_some(0));
        Material {
            effect: self.effect,
            marks: self.marks,
            store: self.store,
            textures: named.filter_map(|(t, k)| Some((t.0, key(t, k)?))).collect(),
            buffers: self.buffers.clone(),
            values: self.values.clone(),
            form,
        }
    }

    /// Whether a picture that it shows has no key. A palette of its own needs
    /// none.
    pub(super) fn lost(&self, keys: &[Option<u64>]) -> bool {
        let mut named = self.textures.iter().zip(keys);
        named.any(|(t, k)| k.is_none() && t.1 != 0 && t.0 != PALETTE)
    }

    /// This one with the pictures of another, as `Material::with_pictures`.
    pub(super) fn with_pictures(&self, of: &Self) -> Self {
        let mut out = self.clone();
        for t in out.textures.iter_mut().filter(|t| t.0 != PALETTE) {
            t.1 = of.textures.iter().find(|o| o.0 == t.0).map_or(0, |o| o.1);
        }
        out
    }

    /// Each number with its bytes.
    fn numbers(&self) -> Vec<(u32, Vec<u8>)> {
        let form = Form::default();
        self.material(&[], form).numbers()
    }

    /// What the title has made of a material of ours, against the stock one.
    pub(super) fn against(&self, stock: &Self) -> String {
        let set = |p: &usize| if *p == 0 { '0' } else { '1' };
        let (ours, theirs) = (self.numbers(), stock.numbers());
        let other: Vec<_> = ours
            .iter()
            .zip(&theirs)
            .filter(|(a, b)| a != b)
            .map(|((name, a), (_, b))| format!("{name:08X} {} not {}", hex(a), hex(b)))
            .collect();
        let named = self.textures.iter().zip(&stock.textures);
        let named: Vec<_> = named.filter(|t| t.0.0 != PALETTE).collect();
        format!(
            "places of textures set {}, the palette's is number {:?}; {} of {} textures as the stock material's; {} of {} numbers other{}{}",
            self.slots.iter().map(set).collect::<String>(),
            self.palette_at,
            named.iter().filter(|(a, b)| a == b).count(),
            named.len(),
            other.len(),
            ours.len(),
            if other.is_empty() { "" } else { ": " },
            other[..other.len().min(24)].join(", ")
        )
    }

    pub(super) fn line(&self, keys: &[Option<u64>]) -> String {
        let textures: Vec<_> = self
            .textures
            .iter()
            .zip(keys)
            .map(|(t, k)| match k {
                Some(k) => format!("{:08X}:{k:016X}", t.0),
                None if t.0 == PALETTE => format!("{:08X}:palette {:?}", t.0, self.palette),
                None if t.1 == 0 => format!("{:08X}:own", t.0),
                None => format!("{:08X}:no key", t.0),
            })
            .collect();
        format!(
            "effect {:08X}, +38 {:04X}, +3A {:04X}, +3C {:08X}, {HIDDEN:08X} {}, rays {:X}, textures {}; {} numbers and {} that cannot be read, {PALETTE_ROW:08X} {}",
            self.effect,
            self.marks.0,
            self.store,
            self.marks.1,
            if self.hidden { "YES" } else { "no" },
            self.kind,
            textures.join(" "),
            self.values.len(),
            self.lost,
            self.numbers()
                .iter()
                .find(|n| n.0 == PALETTE_ROW)
                .map_or_else(|| "none".into(), |n| hex(&n.1))
        )
    }
}

/// In words, as numbers of the title are written.
fn hex(bytes: &[u8]) -> String {
    let words = Block(bytes.to_vec());
    let words = (0..bytes.len().div_ceil(4)).map(|i| format!("{:X}", words.word(4 * i)));
    words.collect::<Vec<_>>().join(" ")
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// Of `all`, at least nine in ten.
fn most(some: usize, all: usize) -> bool {
    all > 0 && some * 10 >= all * 9
}

/// Everything that shopmodelpack.rs says about this mesh, tried out. `Err` if
/// something does not hold. `size`: the box of its model.
pub(super) fn try_out(mesh: &Mesh, size: [[f32; 3]; 2]) -> Result<Tried, String> {
    let (d, f) = (&mesh.data, &mesh.format);
    let end = f.word(0x138);
    let count = (end >> 10) as usize;
    let mut elements = Vec::new();
    let mut rest = Vec::new();
    let mut rest_line = String::new();
    let mut each = 0;
    for slot in (0..52).filter(|&s| f.byte(0xD0 + s) != 0) {
        let (start, size) = (f.word(4 * slot) as usize, f.byte(0xD0 + slot));
        let wanted = u32::from(size / 4) << 5 | (start as u32 / 4) << 9;
        let says = |n: &usize| d.word(4 * n) & !31 == wanted;
        let known = HEAD_OF.iter().position(|&s| s == slot);
        // Another element has one of the further words. No two start alike.
        let place = match known {
            Some(n) => Some(n).filter(says),
            None => (HEAD_OF.len()..pack::OFFSET / 4).find(says),
        };
        let Some(place) = place else {
            return Err(format!(
                "element {slot} at {start:X} with {size} bytes, its head says something else"
            ));
        };
        let word = d.word(4 * place);
        if start < HEAD || start + usize::from(size) * count > d.0.len() {
            return Err(format!("element {slot} goes beyond the buffer"));
        }
        if known.is_none() {
            let run = &d.0[start..start + usize::from(size) * count];
            let mut values = std::collections::BTreeMap::<&[u8], usize>::new();
            for value in run.chunks_exact(size.into()) {
                *values.entry(value).or_default() += 1;
            }
            if let Some((value, times)) = values.iter().max_by_key(|v| v.1) {
                rest.push((slot as u8, value.to_vec()));
                rest_line += &format!(
                    "; element {slot} by word {place}: {} values, most {:02X?} in {times} of {count}",
                    values.len(),
                    value
                );
            }
        }
        each += u32::from(size);
        elements.push(Element {
            slot: slot as u8,
            kind: f.byte(0x104 + slot),
            size,
            code: (word & 31) as u8,
            place: place as u8,
        });
    }
    if count == 0 || count > 0xFFFF || end & 0x3FF != each << 2 | 1 {
        return Err(format!("the format ends with {end:08X}"));
    }
    let own = |i: usize| elements.iter().any(|e: &Element| usize::from(e.place) == i);
    let spare = (HEAD_OF.len()..pack::OFFSET / 4)
        .map(|i| if own(i) { 0 } else { d.word(4 * i) })
        .collect();
    let frame = Frame {
        offset: d.floats(pack::OFFSET),
        order: d.word(pack::ORDER),
        scale: d.floats(pack::SCALE),
    };
    let repeat = d.floats::<1>(pack::REPEAT)[0];
    if !frame.good() {
        return Err(format!("the frame of the points: {frame:?}"));
    }
    let run = |slot: u8| {
        let e = elements.iter().find(|e| e.slot == slot)?;
        Some((f.word(4 * usize::from(slot)) as usize, usize::from(e.size)))
    };
    let (Some((at, 8)), Some((ways, 4))) = (run(0), run(4)) else {
        return Err("no points of 8 bytes, or no directions of 4".into());
    };

    let words: Vec<[u32; 2]> = (0..count).map(|i| d.words(at + 8 * i)).collect();
    let points: Vec<_> = words.iter().map(|w| frame.point(*w)).collect();
    let near = |p: &&[f64; 3]| {
        (0..3).all(|i| (f64::from(size[0][i]) - 0.02..f64::from(size[1][i]) + 0.02).contains(&p[i]))
    };
    let inside = points.iter().filter(near).count();
    let equal = points
        .iter()
        .zip(&words)
        .filter(|(p, w)| frame.packed(**p) == Some(**w))
        .count();
    let ways: Vec<u32> = (0..count).map(|i| d.word(ways + 4 * i)).collect();
    let facings: Vec<_> = ways.iter().map(|w| Facing::of(*w)).collect();
    let long = facings.iter().filter(|f| f.1).count();
    let again: Vec<_> = facings.iter().map(|f| f.0.packed()).collect();
    let same = (0..count).filter(|&i| again[i] == Some(ways[i])).count();
    let close = (0..count)
        .filter(|&i| again[i].is_some_and(|w| Facing::of(w).0.close(&facings[i].0)))
        .count();
    let points_line = format!(
        "{count} vertices: {inside} in the box, {equal} the same when packed again; directions: {long} in the longer form, packed again {same} the same word, {close} the same way"
    );
    if (inside, equal, close) != (count, count, count) {
        return Err(points_line);
    }

    let list = List::read(&mesh.packed.0, mesh.counts, count)?;
    let flag = mesh.counts >> 39 & 1 == 1;
    let bytes = list.bytes();
    // Bits of the head and of the groups that shopmodelpack.rs has no use for
    // are not in what it makes. They are no places and no counts.
    let front = pack::LIST + pack::GROUP * list.groups.len();
    let mut bits = [0; 7];
    let ours = Block(bytes);
    for i in 0..front / 4 {
        let at = if i < 3 { i } else { 3 + (i - 3) % 4 };
        bits[at] |= mesh.packed.word(4 * i) ^ ours.word(4 * i);
    }
    let same = mesh.packed.0.get(front..ours.0.len()) == Some(&ours.0[front..]);
    let counts = list.counts(flag) == mesh.counts;
    let out = |g: &pack::Group| {
        let own = &list.vertices[g.vertices.0..g.vertices.0 + g.vertices.1];
        g.ball.outside(own.iter().map(|&v| points[usize::from(v)]))
    };
    let outside = list
        .groups
        .iter()
        .map(out)
        .fold(f64::NEG_INFINITY, f64::max);
    let largest = |of: fn(&pack::Group) -> usize| list.groups.iter().map(of).max().unwrap_or(0);
    let lists_line = format!(
        "{} groups of at most {} vertices and {} triangles, {} triangles, {} places; packed again {}, bits not known {bits:X?}, counts {}; farthest vertex {outside:.4} m outside its ball; {} groups with a cone; buffer {:04X?}, views {:?}, {} of {} bytes in use, flag {}",
        list.groups.len(),
        largest(|g| g.vertices.1),
        largest(|g| g.triangles.1),
        list.triangles.len(),
        list.vertices.len(),
        if same { "the same" } else { "OTHERS" },
        if counts { "the same" } else { "OTHERS" },
        list.groups.iter().filter(|g| g.cone != 0).count(),
        mesh.list,
        mesh.views,
        list.size(),
        mesh.packed.0.len(),
        u8::from(flag),
    );
    // The title reads through both views without asking (0x4EE0685 to
    // 0x4EE06BC). A stock mesh without them would mean that this is misread.
    if !same || !counts || outside > 0.02 || mesh.views != [true; 2] {
        return Err(lists_line);
    }

    let texture = |slot: u8, i: usize| -> Option<[f64; 2]> {
        Some(match run(slot)? {
            (at, 8) => d.floats::<2>(at + 8 * i).map(f64::from),
            (at, _) => [0, 2]
                .map(|n| f64::from(d.half(at + 4 * i + n) as i16) / 32767. * f64::from(repeat)),
        })
    };
    // Which way round the corners go, and which way the texture lies.
    let [
        mut counter,
        mut along,
        mut up,
        mut marked,
        mut all,
        mut laid,
    ] = [0; 6];
    let mut area = 0.;
    let mut sides: [Vec<([[f64; 2]; 2], f64)>; 6] = Default::default();
    for t in list.indices() {
        let [a, b, c] = t.map(usize::from);
        let (p, q) = (sub(points[b], points[a]), sub(points[c], points[a]));
        let Some(face) = unit(cross(p, q)) else {
            continue;
        };
        let way = facings[a].0;
        let twice = cross(p, q);
        let size = dot(twice, twice).sqrt() / 2.;
        area += size;
        all += 1;
        counter += usize::from(dot(face, way.normal) > 0.);
        let [Some(ta), Some(tb), Some(tc)] = [a, b, c].map(|i| texture(28, i)) else {
            continue;
        };
        let [du, dv] = [0, 1].map(|i| [tb[i] - ta[i], tc[i] - ta[i]]);
        let turn = du[0] * dv[1] - du[1] * dv[0];
        if turn.abs() < 1e-12 {
            continue;
        }
        laid += 1;
        let u: [f64; 3] = std::array::from_fn(|i| (p[i] * dv[1] - q[i] * dv[0]) / turn);
        let v: [f64; 3] = std::array::from_fn(|i| (q[i] * du[0] - p[i] * du[1]) / turn);
        along += usize::from(dot(u, way.tangent) > 0.);
        let grows = dot(v, cross(way.normal, way.tangent)) > 0.;
        up += usize::from(grows);
        marked += usize::from(grows == way.mark);
        if let Some(axis) = (0..3).find(|&i| face[i].abs() > 0.9) {
            let upright = if axis == 2 { 1 } else { 2 };
            let level = 3 - axis - upright;
            let det = u[level] * v[upright] - v[level] * u[upright];
            if det.abs() > 1e-9 {
                let per = [
                    [v[upright] / det, -v[level] / det],
                    [-u[upright] / det, u[level] / det],
                ];
                sides[2 * axis + usize::from(face[axis] > 0.)].push((per, size));
            }
        }
    }
    let largest = sides
        .into_iter()
        .max_by(|a, b| {
            let area = |s: &Vec<(_, f64)>| s.iter().map(|t| t.1).sum::<f64>();
            area(a).total_cmp(&area(b))
        })
        .unwrap_or_default();
    let mut colours = std::collections::BTreeMap::new();
    if let Some((at, _)) = run(24) {
        for i in 0..count {
            *colours.entry(d.word(at + 4 * i)).or_insert(0) += 1;
        }
    }
    let colour = colours.iter().max_by_key(|c| c.1).map_or(!0, |c| *c.0);
    let both = (0..count)
        .filter(|&i| texture(28, i) == texture(29, i))
        .count();
    let covers = [28, 29].map(|slot| {
        let corner = |i: u16| Some((points[usize::from(i)], texture(slot, i.into())?));
        let all = list.indices();
        pack::covers(all.iter().filter_map(|t| {
            let [a, b, c] = t.map(corner);
            Some([a?, b?, c?])
        }))
    });
    let form = Form {
        elements: elements.clone(),
        rest,
        spare,
        vertices: mesh.vertices,
        list: mesh.list,
        flag,
        counter: counter * 2 > all,
        mark: marked * 2 > laid,
        colour,
    };
    let codes: Vec<_> = form
        .elements
        .iter()
        .map(|e| format!("{}:{}b/{:02X}/{:X}", e.slot, e.size, e.kind, e.code))
        .collect();
    let heads_line = format!(
        "elements (slot:bytes/format/code) {}, order {}, buffer {:04X?}, words 5 to 23 {}; of {all} triangles {counter} run counter-clockwise; of {laid} the texture goes {along} along the tangent, {up} along normal x tangent, {marked} of them as their mark says; {} colours, most {colour:08X}; second place the same for {both}{rest_line}",
        codes.join(" "),
        frame.order,
        mesh.vertices,
        words_line(&form.spare),
        colours.len(),
    );
    if !most(counter, all) && !most(all - counter, all) {
        return Err(heads_line);
    }
    Ok(Tried {
        shown: shown(&facings, |i| texture(28, i)),
        area,
        fit: Fit::of(largest),
        covers,
        form,
        lines: [heads_line, points_line, lists_line],
    })
}

/// Which are not 0, in short.
fn words_line(words: &[u32]) -> String {
    let set: Vec<_> = (words.iter().enumerate())
        .filter(|w| *w.1 != 0)
        .map(|(i, w)| format!("{}:{w:X}", i + HEAD_OF.len()))
        .collect();
    if set.is_empty() {
        "all 0".into()
    } else {
        set.join(" ")
    }
}

/// For each side of a model the part of the texture that it shows.
fn shown(facings: &[(Facing, bool)], texture: impl Fn(usize) -> Option<[f64; 2]>) -> String {
    let mut out = Vec::new();
    for axis in 0..3 {
        for (sign, up) in [("+", 1.), ("-", -1.)] {
            let own = (0..facings.len())
                .filter(|&i| facings[i].0.normal[axis] * up > 0.9)
                .filter_map(&texture);
            let mut range = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
            let mut count = 0;
            for t in own {
                count += 1;
                for i in 0..2 {
                    range[i] = [range[i][0].min(t[i]), range[i][1].max(t[i])];
                }
            }
            if count >= 3 {
                let [u, v] = range;
                out.push(format!(
                    "{sign}{} u {:.3} to {:.3} v {:.3} to {:.3}",
                    ["x", "y", "z"][axis],
                    u[0],
                    u[1],
                    v[0],
                    v[1]
                ));
            }
        }
    }
    out.join(", ")
}

/// What two meshes of one effect have in common. A word that differs depends
/// on the mesh in a way that is not known: ours gets 0 there.
pub(super) fn common(a: &Form, b: &Form) -> Result<(Form, String), String> {
    let mut form = a.clone();
    if (&a.elements, a.vertices, a.list, a.counter) != (&b.elements, b.vertices, b.list, b.counter)
    {
        return Err(format!("two parts of one effect differ: {a:X?} and {b:X?}"));
    }
    let mut others = Vec::new();
    for (i, (x, y)) in form.spare.iter_mut().zip(&b.spare).enumerate() {
        if x != y {
            others.push(format!("word {} of the head", i + HEAD_OF.len()));
            *x = 0;
        }
    }
    if a.flag != b.flag {
        others.push("flag".into());
        form.flag = false;
    }
    let line = if others.is_empty() {
        "the same words in both".into()
    } else {
        format!("others in the two, 0 in ours: {}", others.join(", "))
    };
    Ok((form, line))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::draw::{self, Model, Whole, tests::material};
    use super::super::file::{DATA, MAIN};
    use super::super::{ARCHETYPE_KEYS, Calls, EFFECT_BASE, EFFECTS};
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    pub(in super::super) const IMAGE: usize = 0x1_4000_0000;
    const EFFECT: u32 = 0x1234_5678;
    /// The two textures of the made-up material, their pack and their places.
    const PACK: u8 = 7;
    /// Where the shader finds its effect, from the start of all effects.
    const CELL: usize = 0x8000;
    const TEXTURES: usize = 0x7_0000_0000;
    /// The title's own palette.
    const WHITE: usize = 0x7_1000_0000;

    /// Memory made up of single parts.
    #[derive(Default)]
    pub(in super::super) struct Parts(RefCell<BTreeMap<usize, Vec<u8>>>);

    impl Parts {
        pub(in super::super) fn put(&self, at: usize, bytes: &[u8]) {
            self.0.borrow_mut().insert(at, bytes.to_vec());
        }
        pub(in super::super) fn write(&self, at: usize, bytes: &[u8]) {
            let mut parts = self.0.borrow_mut();
            let (start, part) = parts.range_mut(..=at).next_back().unwrap();
            part[at - start..at - start + bytes.len()].copy_from_slice(bytes);
        }
        pub(in super::super) fn word(&self, at: usize, v: u32) {
            self.write(at, &v.to_le_bytes());
        }
        pub(in super::super) fn long(&self, at: usize, v: usize) {
            self.write(at, &v.to_le_bytes());
        }
        pub(in super::super) fn floats(&self, at: usize, v: &[f32]) {
            let bytes: Vec<u8> = v.iter().flat_map(|v| v.to_le_bytes()).collect();
            self.write(at, &bytes);
        }
        pub(in super::super) fn see(&self, at: usize) -> usize {
            usize::from_le_bytes(self.read(at, 8).unwrap().try_into().unwrap())
        }
        /// A store with room for 32 objects in a part of its own.
        pub(in super::super) fn store(&self, store: usize, heap: usize) {
            self.put(IMAGE + store, &[0; 0xA8]);
            self.long(IMAGE + store + 0x38, heap);
            self.word(IMAGE + store + 0x40, 16);
            self.long(IMAGE + store + 0x60, heap + 0x800);
            self.put(heap, &[0; 16 * 32]);
            self.put(heap + 0x800, &[0; 4]);
        }
        pub(in super::super) fn fill(&self, store: usize, slot: u32, object: usize) {
            let heap = self.see(IMAGE + store + 0x38);
            self.long(heap + 16 * slot as usize, object);
            let used = self.see(IMAGE + store + 0x60) + slot as usize / 8;
            let bits = self.read(used, 1).unwrap()[0];
            self.write(used, &[bits | 1 << (slot & 7)]);
        }
        /// Archetypes in one bucket, at most 32.
        pub(in super::super) fn archetypes(&self, heap: usize) {
            self.store(ARCHETYPES, heap);
            self.put(IMAGE + ARCHETYPE_KEYS, &[0; 0x58]);
            self.word(IMAGE + ARCHETYPE_KEYS + 4, 1);
            self.long(IMAGE + ARCHETYPE_KEYS + 0x10, heap + 0x1000);
            self.long(IMAGE + ARCHETYPE_KEYS + 0x20, heap + 0x2000);
            self.put(heap + 0x1000, &[0; 8 * 32]);
            self.put(heap + 0x2000, &[0; 4 * 32]);
        }
        /// Gives the place of the archetype.
        pub(in super::super) fn archetype(
            &self,
            key: u64,
            kind: u8,
            asset: u32,
            size: [[f32; 3]; 2],
        ) -> usize {
            let heap = self.see(IMAGE + ARCHETYPES + 0x38);
            let count = IMAGE + ARCHETYPE_KEYS + 0xC;
            let n = self.read(count, 4).unwrap()[0];
            let at = heap + 0x1_0000 + 0x1000 * usize::from(n);
            self.put(at, &[0; 0xA8]);
            self.long(at + 0x60, key as usize);
            self.word(at + 0x58, asset);
            self.word(at + 0x78, NO_SLOT);
            self.word(at + 0x90, 0x10);
            self.write(at + 0x84, &[kind]);
            self.floats(at + 0x30, &size[0]);
            self.floats(at + 0x40, &size[1]);
            self.fill(ARCHETYPES, n.into(), at);
            self.long(heap + 0x1000 + 8 * usize::from(n), key as usize);
            self.word(heap + 0x2000 + 4 * usize::from(n), n.into());
            self.word(count, u32::from(n) + 1);
            at
        }
        /// The table of effects with one, and the lists of the textures.
        pub(in super::super) fn effect(&self, heap: usize, hidden: bool, kind: u8) {
            self.put(IMAGE + EFFECT_BASE, &heap.to_le_bytes());
            self.put(IMAGE + EFFECTS, &[0; 16]);
            self.word(IMAGE + EFFECTS, 2);
            self.long(IMAGE + EFFECTS + 8, heap + 0x1000);
            self.put(heap + 0x1000, &[0; 16]);
            self.word(heap + 0x1008, EFFECT);
            self.word(heap + 0x100C, CELL as u32);
            // A shader leads to a cell, and that to the effect: two textures,
            // the special one, and a value.
            self.put(heap + CELL, &[0; RAY_NUMBER + 2]);
            self.long(heap + CELL, heap + 0x100);
            // Two numbers in two buffers: one of 4 bytes, 32 of one byte.
            self.long(heap + CELL + NUMBERS, heap + 0x2800);
            self.put(heap + 0x2800, &[0; 0x18 * 3]);
            self.write(heap + 0x2800, &[1]);
            self.write(heap + 0x2818 + 8, &[1, 0, 0, 0, 0x30]);
            self.write(heap + 0x2830 + 8, &[2, 0, 32, 0, 0]);
            self.put(IMAGE + NUMBER_SIZES, &[0; 60]);
            self.word(IMAGE + NUMBER_SIZES + 4, 4);
            self.word(IMAGE + NUMBER_SIZES + 8, 1);
            self.put(heap + 0x2900, &[0, 1, 0x20, 0]);
            self.write(heap + CELL + RAY_NUMBER, &[2]);
            self.put(IMAGE + RAY_ROWS, &(heap + 0x2000).to_le_bytes());
            self.put(heap + 0x2000, &[0; 3 * 0x30]);
            self.write(heap + 0x2060, &[kind]);
            self.put(heap + 0x100, &[0; 0x58]);
            self.write(heap + 0x100, &[2, 3, 0, 0, 5, 0, 0xD0, 1]);
            self.long(heap + 0x118, heap + 0x2900);
            self.long(heap + 0x150, heap + 0x200);
            self.put(heap + 0x200, &[0; 80]);
            let third = if hidden { HIDDEN } else { PALETTE };
            for (i, name) in [0xAA, 0xBB, third, 0xCC, 0xDD].into_iter().enumerate() {
                self.word(heap + 0x204 + 16 * i, name);
                // Its place, or its buffer and its number there; and the kind.
                let place = if i < 3 { [i, 0] } else { [i - 3; 2] };
                let [a, b] = place.map(|v| v as u8);
                let kind = if i < 3 { 0 } else { 3 };
                self.write(heap + 0x208 + 16 * i, &[a, 0, b, 0, kind]);
            }
            self.put(IMAGE + READY, &[1]);
            self.put(IMAGE + PACKS, &[0; 8 * 256]);
            self.long(IMAGE + PACKS + 8 * usize::from(PACK), heap + 0x3000);
            self.put(heap + 0x3000, &TEXTURES.to_le_bytes());
            self.put(TEXTURES, &[0; 8 * 16]);
            self.put(IMAGE + COUNTS, &[0; 2 * ALL_LISTS]);
            self.put(IMAGE + LISTS, &[0; 8 * ALL_LISTS]);
            for (i, (_, key)) in material(true).textures[..2].iter().enumerate() {
                self.write(TEXTURES + 8 * (3 + i) + 4, &[PACK]);
                let list = (key % ALL_LISTS as u64) as usize;
                let entry = key >> 23 | u64::from(PACK) << 41 | (3 + i as u64) << 49;
                let heap = heap + 0x4000 + 0x100 * i;
                self.put(heap, &[0; 16]);
                self.long(heap, 1);
                self.long(heap + 8, entry as usize);
                self.write(IMAGE + COUNTS + 2 * list, &[2]);
                self.long(IMAGE + LISTS + 8 * list, heap);
            }
        }
        /// A file of ours as the title has it after loading: every pointer
        /// moved, effects and textures found. Gives the place of its root.
        pub(in super::super) fn loaded(&self, bytes: &[u8], heap: usize) -> usize {
            let main = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize & !15;
            let mut b = bytes[16..16 + main].to_vec();
            let data = heap + 0x100_0000;
            for i in (0..b.len()).step_by(8) {
                let v = u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
                let new = if (MAIN..MAIN + 0x10_0000).contains(&v) {
                    v - MAIN + heap as u64
                } else if (DATA..DATA + 0x10_0000).contains(&v) {
                    v - DATA + data as u64
                } else {
                    continue;
                };
                b[i..i + 8].copy_from_slice(&new.to_le_bytes());
            }
            self.put(heap, &b);
            self.put(data, &bytes[16 + main..]);
            let group = self.see(heap + 0x10);
            let count = self.read(group + 0x18, 2).unwrap()[0];
            for i in 0..usize::from(count) {
                let s = self.see(self.see(group + 0x10) + 8 * i);
                self.long(s, self.see(IMAGE + EFFECT_BASE) + CELL);
                let list = heap + 0x200_0000 + 0x100 * i;
                let named = self.see(s + 0x10);
                self.put(list, &[0; 24]);
                let names = self.see(s + 0x20);
                let head = self.read(names, 8).unwrap();
                let name = |n: u8| self.read(names + 8 + 8 * usize::from(n), 4).unwrap();
                if (0..head[1]).any(|n| name(n) == PALETTE.to_le_bytes()) {
                    self.long(list + 16, WHITE);
                }
                if head[0] == 0 {
                    // The effect's defaults.
                    let store = self.see(s + 8);
                    self.write(store, &[0x55; 0x130]);
                    self.long(store, store + 0x10);
                    self.long(store + 8, store + 0x110);
                }
                // Those that the file names; without a name, one after another.
                let known = material(true).textures;
                for n in 0..2 {
                    let texture = (n < usize::from(head[1])).then(|| self.see(named + 8 * n));
                    let key = texture
                        .filter(|t| *t != 0)
                        .map(|t| self.see(self.see(t + 0x30) + 8) as u64);
                    let place = known[..2].iter().position(|t| Some(t.1) == key);
                    let place = TEXTURES + 24 + 8 * place.unwrap_or(n);
                    self.long(list + 8 * n, place | BY_NAME);
                }
                self.long(s + 0x10, list);
            }
            // 0x51E4620: whether all of them are only for instances.
            let own = (0..usize::from(count)).map(|i| self.see(self.see(group + 0x10) + 8 * i));
            if own.fold(count != 0, |all, s| {
                all && self.read(s + 0x39, 1).unwrap()[0] & 0x80 != 0
            }) {
                self.write(group + 0x30, &[1]);
            }
            heap
        }
    }

    impl Host for Parts {
        fn var(&self, _: &str) -> Option<String> {
            None
        }
        fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
            let parts = self.0.borrow();
            let (start, bytes) = parts.range(..=at).next_back()?;
            let from = at - start;
            bytes.get(from..from.checked_add(len)?).map(<[u8]>::to_vec)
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

    /// NOT the rug: steps of a stair, 24 vertices each, in two parts.
    pub(in super::super) fn made_up_rug(counter: bool) -> Whole {
        let part = |x: f32, steps: usize| {
            let mut all = Model::slab([x, 0., 0.], [x + 1., 1., 0.1], 1.);
            for i in 1..steps {
                let z = 0.1 * i as f32;
                let one = Model::slab([x, z, z], [x + 1., 1. + z, z + 0.1], 1.);
                let first = all.vertices.len() as u16;
                all.vertices.extend(one.vertices);
                all.indices.extend(one.indices.iter().map(|n| n + first));
                all.max = one.max;
            }
            all
        };
        Whole {
            parts: vec![(part(-1., 15), 0), (part(0., 4), 1)],
            materials: vec![material(counter); 2],
            solids: vec![[[-1., 0., 0.], [1., 1., 1.]]],
        }
    }

    fn rug(counter: bool) -> (Parts, usize, Whole) {
        let whole = made_up_rug(counter);
        let parts = Parts::default();
        parts.effect(0x2_0000_0000, false, 0x12);
        let bytes = draw::checked(&whole).unwrap().0;
        let at = parts.loaded(&bytes, 0x3_0000_0000);
        (parts, at, whole)
    }

    fn memory(host: &Parts) -> Memory<'_, Parts> {
        Memory { host, image: IMAGE }
    }

    #[test]
    fn a_number_that_cannot_be_read_is_left_out_and_counted() {
        let (host, at, _) = rug(true);
        let memory = memory(&host);
        let read = || shader(&memory, at, 0).unwrap();
        let whole = read();
        assert_eq!((whole.values.len(), whole.lost), (2, 0));
        assert_eq!(whole.palette_at, Some(2));
        assert!(
            whole
                .line(&[])
                .contains("2 numbers and 0 that cannot be read")
        );
        // The second buffer is gone.
        let shader = host.see(host.see(host.see(at + 0x10) + 0x10));
        host.long(host.see(shader + 8) + 8, 0);
        let less = read();
        assert_eq!((less.values.len(), less.lost), (1, 1));
        assert_eq!(less.values[0], whole.values[0]);
        assert_eq!(less.buffers[1], []);
    }

    #[test]
    fn a_loaded_mesh_gives_back_the_form_it_was_written_in() {
        for counter in [true, false] {
            let (host, at, whole) = rug(counter);
            let memory = memory(&host);
            let parts = parts(&memory, at).unwrap();
            assert_eq!(parts.len(), 2);
            let mut forms = Vec::new();
            for (i, (part, number)) in parts.into_iter().enumerate() {
                assert_eq!(number, i);
                let shader = shader(&memory, at, number).unwrap();
                let keys = keys(&memory, &shader.places());
                let tried = try_out(&mesh(&memory, part).unwrap(), whole.size()).unwrap();
                let found = shader.material(&keys, tried.form.clone());
                assert_eq!(found, whole.materials[i]);
                assert_eq!(shader.not_in_rays(), None);
                let line = shader.line(&keys);
                assert!(
                    line.contains("15012CBE no, rays 10, textures 000000AA:1111"),
                    "{line}"
                );
                let all = whole.parts[i].0.vertices.len();
                let line = format!("{all} vertices: {all} in the box, {all} the same when");
                assert!(tried.lines[1].starts_with(&line), "{}", tried.lines[1]);
                assert!(tried.shown.contains("+z u "), "{}", tried.shown);
                forms.push(tried.form);
            }
            let (form, line) = common(&forms[0], &forms[1]).unwrap();
            assert_eq!(form, forms[0]);
            assert_eq!(line, "the same words in both");
            // What depends on the mesh is 0 in ours.
            forms[1].spare[3] += 1;
            forms[1].flag = !forms[1].flag;
            let (form, line) = common(&forms[0], &forms[1]).unwrap();
            assert_eq!((form.spare[3], form.flag), (0, false));
            assert!(line.ends_with("word 8 of the head, flag"), "{line}");
            forms[1].list[0] += 1;
            assert!(common(&forms[0], &forms[1]).is_err());
        }
    }

    /// The way back from the title's memory finds the same numbers as our sums.
    #[test]
    fn the_table_for_pictures_is_read_part_by_part() {
        let (host, at, _) = rug(true);
        let memory = memory(&host);
        let table = covered(&memory, at).unwrap();
        // From the corners as they are rounded in the file.
        for part in &table {
            let [first, second, rest @ ..] = part.unwrap();
            assert!((first - 1.).abs() < 1e-5, "{first}");
            assert_eq!((second, rest), (first, [0.; 2]));
        }
        for (part, _) in parts(&memory, at).unwrap() {
            let size = [[-1., 0., 0.], [1., 3., 3.]];
            let tried = try_out(&mesh(&memory, part).unwrap(), size).unwrap();
            for ours in tried.covers {
                assert!((ours.unwrap() - 1.).abs() < 1e-3, "{ours:?}");
            }
        }
        let place = host.see(at + 0xB0);
        // One part too few in the third list, then no numbers for the second.
        host.write(place + 0x38, &[1]);
        assert_eq!(covered(&memory, at).unwrap()[1], None);
        host.write(place + 0x38, &[2]);
        host.write(place + 8, &[4]);
        let table = covered(&memory, at).unwrap();
        assert_eq!([table[0].is_some(), table[1].is_some()], [true, false]);
        host.write(at + 0xB8, &[2]);
        assert_eq!(covered(&memory, at).unwrap_err(), "a table of kind 2");
        host.long(at + 0xB0, 0);
        assert_eq!(covered(&memory, at).unwrap_err(), "no table");
    }

    /// The rays take a mesh of one kind of effect with an index buffer, which
    /// ours have not. Bits beside the kind say nothing about it.
    #[test]
    fn a_material_whose_mesh_needs_an_index_buffer_is_named() {
        for (kind, fine) in [
            (0, true),
            (0xE3, true),
            (0x10, true),
            (0xC, false),
            (0xEF, false),
        ] {
            let (host, at, _) = rug(true);
            host.write(0x2_0000_2060, &[kind]);
            let shader = shader(&memory(&host), at, 0).unwrap();
            assert_eq!(shader.not_in_rays().is_none(), fine, "{kind:X}");
            assert!(
                shader
                    .line(&[])
                    .contains(&format!(" rays {:X},", kind & 0x1C))
            );
        }
    }

    #[test]
    fn a_mesh_that_is_not_as_read_is_no_pattern() {
        let (host, at, whole) = rug(true);
        let memory = memory(&host);
        let part = parts(&memory, at).unwrap()[0].0;
        let bad = |change: fn(&mut Mesh)| {
            let mut m = mesh(&memory, part).unwrap();
            change(&mut m);
            try_out(&m, whole.size()).map(|_| ()).unwrap_err()
        };
        assert!(bad(|m| m.data.0[1] ^= 0x10).contains("its head says"));
        assert!(bad(|m| m.data.0[pack::ORDER] = 3).contains("frame"));
        assert!(bad(|m| m.data.0[pack::SCALE + 3] = 0x41).contains("in the box"));
        assert!(bad(|m| m.packed.0[0] ^= 1).contains("beside the pointer"));
        assert!(bad(|m| m.counts += 1 << 40).contains("the head says"));
        assert!(bad(|m| m.format.0[0x138] ^= 4).contains("ends with"));
        assert!(bad(|m| m.data.0.truncate(200)).contains("beyond the buffer"));
        assert!(bad(|m| m.views[0] = false).contains("views [false, true]"));
        assert!(bad(|m| m.views[1] = false).contains("views [true, false]"));
        let m = mesh(&memory, part).unwrap();
        let e = try_out(&m, [[-9.; 3], [-8.; 3]]).unwrap_err();
        assert!(e.contains(" 0 in the box"), "{e}");
    }

    #[test]
    fn bits_of_a_group_without_a_meaning_are_only_named() {
        let (host, at, whole) = rug(true);
        let memory = memory(&host);
        let part = parts(&memory, at).unwrap()[0].0;
        let mut m = mesh(&memory, part).unwrap();
        let good = try_out(&m, whole.size()).unwrap();
        let line = &good.lines[2];
        assert!(
            line.contains("bits not known [0, 0, 0, 0, 0, 0, 0]"),
            "{line}"
        );
        m.packed.0[pack::LIST + 11] |= 2;
        let again = try_out(&m, whole.size()).unwrap();
        assert_eq!(again.form, good.form);
        let line = &again.lines[2];
        assert!(line.contains("[0, 0, 0, 0, 0, 2000000, 0]"), "{line}");
    }

    #[test]
    fn a_missing_table_gives_no_keys() {
        let (host, _, _) = rug(true);
        let memory = memory(&host);
        let [a, b] = [TEXTURES + 24, TEXTURES + 32];
        let wanted = material(true).textures;
        assert_eq!(
            keys(&memory, &[a, b]),
            [Some(wanted[0].1), Some(wanted[1].1)]
        );
        assert_eq!(keys(&memory, &[0, a + 1, a + 16]), [None; 3]);
        host.write(IMAGE + READY, &[0]);
        assert_eq!(keys(&memory, &[a]), [None]);
    }
}
