//! Goes through a finished model file in the steps of the title's own loader,
//! before the title gets it, like shopmodelcheck.rs for the type file. It has
//! only the bytes and knows nothing of the writer. What it does not know, it
//! refuses.
//!
//! A bad type file stops the game. A bad model file may do worse: a mesh
//! shader takes numbers out of the buffers as addresses and as counts, and a
//! graphics program that runs wild can take the whole computer down. So every
//! such number is looked at, for every vertex and every triangle.

use super::Block;
use super::check::{Loaded, Passed, open};
use super::draw::{Covered, NUMBER, PALETTE, TABLE, TABLE_BOX};
use super::pack::{self, Facing, Frame, HEAD_OF, List};

const VERSION: u8 = 0xB1;
const MAIN: u64 = 0x5000_0000;
/// Buffers for the graphics card lie in the second part.
const DATA: u64 = 0x6000_0000;
const DRAWABLE: u64 = 0xE0;
const FORMAT: u64 = 0x140;
const VIEW: u64 = 0x20;
/// Elements a vertex format has room for, and words of the head for them.
pub(super) const SLOTS: usize = 52;
const WORDS: usize = pack::OFFSET / 4;
/// Size and DXGI format of the elements that stock meshes have, in the order
/// of `HEAD_OF`. Places in the textures come in two forms.
const KINDS: [&[(u8, u8)]; 5] = [
    &[(8, 0x10)],
    &[(4, 0x1C)],
    &[(4, 0x29)],
    &[(8, 0x10), (4, 0x26)],
    &[(8, 0x10), (4, 0x26)],
];
/// The bit of the ray tracing among those of the drawn passes. A level gets
/// its bits from its models and their materials (0x4FF0810).
const RAYS: u32 = 0x20;
const BOX: u8 = 3;
const BOXES: u8 = 6;
/// Far more than a house needs.
const MOST: usize = 4096;

/// One part of the mesh, as the shader gets it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shape {
    pub material: usize,
    pub points: Vec<[f64; 3]>,
    pub facings: Vec<Facing>,
    /// One run for each set of places in the textures.
    pub textures: Vec<Vec<[f32; 2]>>,
    /// Slot and value of each element that is not known.
    pub rest: Vec<(u8, Vec<u8>)>,
    pub triangles: Vec<[u16; 3]>,
    pub groups: usize,
}

/// What the check has found.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drawn {
    pub passed: Passed,
    pub size: [[f32; 3]; 2],
    pub parts: Vec<Shape>,
    pub materials: Vec<Stuff>,
    pub solids: Vec<[[f32; 3]; 2]>,
    /// What all boxes of the collision say about who meets them. None if they
    /// say nothing.
    pub marks: Option<[u64; 2]>,
    /// Which materials have an effect that the title draws only as instances.
    pub instanced: Vec<bool>,
    /// The square metres of a picture on each part, by which the title asks for
    /// the pictures.
    pub covered: Vec<Covered>,
}

/// In +0x38 of a material: its effect has `__rage_instanced` (0x1ADCF20). The
/// title keeps what the file says there (0x32548A).
pub(super) const INSTANCED: u16 = 0x8000;

impl Drawn {
    /// Whether the title draws all parts in one way.
    ///
    /// An effect for instances takes the place of a part from a list, all
    /// others from the object. The title makes such a list only for an object
    /// whose materials are ALL for instances (0x51E4620, 0xB7B9B, 0x118F1D2).
    /// In a mixed one those parts have none, and stood where another object of
    /// this kind stood: the inner walls of our first floor, on 22 December
    /// 2026. Each part alone was right, so only this finds it.
    pub(super) fn one_way(&self) -> Result<(), String> {
        let count = self.instanced.iter().filter(|i| **i).count();
        if count == 0 || count == self.instanced.len() {
            return Ok(());
        }
        Err(format!(
            "{count} of {} materials are only for instances: their parts would stand in another place",
            self.instanced.len()
        ))
    }
}

/// Of a material: its effect, the textures (parameter and key), and the
/// numbers that it sets itself (parameter and bytes).
pub(super) type Stuff = (u32, Vec<(u32, u64)>, Vec<(u32, Vec<u8>)>);

/// `b` holds nothing but the `known` places (start, length).
fn only(what: &str, b: &Block, known: &[(usize, usize)]) -> Result<(), String> {
    let strange =
        |i: &usize| b.byte(*i) != 0 && !known.iter().any(|&(at, len)| (at..at + len).contains(i));
    match (0..b.0.len()).find(strange) {
        Some(i) => Err(format!("{what}: something at {i:X} that is not known here")),
        None => Ok(()),
    }
}

/// A sphere around the box, and the box itself, both of real numbers.
fn solid_box([min, max]: [[f32; 3]; 2]) -> bool {
    (0..3).all(|i| min[i].is_finite() && max[i].is_finite() && min[i] < max[i])
}

fn holds([min, max]: [[f32; 3]; 2], p: [f64; 3]) -> bool {
    (0..3).all(|i| (f64::from(min[i]) - 1e-3..=f64::from(max[i]) + 1e-3).contains(&p[i]))
}

/// `Ok` if the title would load these bytes and draw what they say.
pub(super) fn drawable(file: &[u8]) -> Result<Drawn, String> {
    let (version, mut file) = open(file)?;
    // The store of the drawables takes no other (0x258E2A6).
    if version != VERSION {
        return Err(format!("version {version:X}, the title wants {VERSION:X}"));
    }
    let pieces = file.sizes();
    let root = file.follow("the root", MAIN, DRAWABLE, true)?;
    file.pointers = 0;
    only(
        "the root",
        &root,
        &[(8, 16), (0x20, 0x38), (0x70, 0x10), (0xB0, 12), (0xC8, 8)],
    )?;
    // 0x4DA6330 writes 10 bytes, and 8 more for each piece.
    let room = 0x10 + 8 * pieces.len() as u64;
    file.follow("the list of pieces (root +8)", root.long(8), room, true)?;
    let size = [root.floats(0x30), root.floats(0x40)];
    let [x, y, z, radius] = root.floats::<4>(0x20);
    let far = root.floats::<4>(0x70);
    if !solid_box(size) || !far.iter().all(|f| (0. ..=10_000.).contains(f)) {
        return Err(format!("the box {size:?} or the distances {far:?}"));
    }

    let (materials, instanced) = group(&mut file, root.long(0x10))?;
    let mut parts = Vec::new();
    let level = file.follow("level 0 (root +50)", root.long(0x50), 0x10, true)?;
    let models = usize::from(level.half(8));
    only("level 0", &level, &[(0, 12)])?;
    if models == 0 || models > 16 || level.half(10) < level.half(8) {
        return Err(format!("level 0 has {models} models"));
    }
    let models = file.follow("the models", level.long(0), 8 * models as u64, true)?;
    let mut ends = Vec::new();
    for i in 0..models.0.len() / 8 {
        model(
            &mut file,
            models.long(8 * i),
            materials.len(),
            size,
            &mut parts,
        )?;
        ends.push(parts.len());
    }
    let covered = fine(&mut file, &root, &ends, &parts, &materials)?;
    let centre = [x, y, z].map(f64::from);
    for p in parts.iter().flat_map(|p| &p.points) {
        let d: f64 = (0..3).map(|i| (p[i] - centre[i]).powi(2)).sum();
        if !(d.sqrt() <= f64::from(radius) + 1e-3) {
            return Err(format!(
                "a vertex at {p:?} lies outside the ball of the model"
            ));
        }
    }
    let (solids, marks) = bound(&mut file, root.long(0xC8), true)?;
    file.apart()?;
    Ok(Drawn {
        passed: Passed {
            version,
            pieces,
            pointers: file.pointers,
            ids: 0,
            models: parts.len(),
        },
        size,
        parts,
        materials,
        solids,
        marks,
        instanced,
        covered,
    })
}

/// How far a number of the table may be from the one that its corners give.
const ROOM: f64 = 1e-6;

/// 0x5312DB0, 0x55A9BB0 and 0x21F9B10: the table by which the title asks for
/// the pictures. It leaves a part out without a word if there is no table, or
/// if a list in it is too short; then the pictures stay blurred. So this takes
/// only a table that has every part, in the order of the models, and a box for
/// each. `ends`: how many parts there are up to the end of each model.
fn fine(
    file: &mut Loaded,
    root: &Block,
    ends: &[usize],
    parts: &[Shape],
    materials: &[Stuff],
) -> Result<Vec<Covered>, String> {
    if root.long(0xB0) == 0 {
        return Err("no table for its pictures (+B0): the title would show them blurred".into());
    }
    // From 3 on each part has four numbers (0x5C05A).
    if root.byte(0xB8) != 3 {
        return Err(format!("a table for pictures of kind {}", root.byte(0xB8)));
    }
    let table = file.follow(
        "the table for pictures",
        root.long(0xB0),
        TABLE as u64,
        true,
    )?;
    let count = parts.len();
    let lists = [
        ("the sizes of pictures", 4 * count, 4),
        ("the levels of the table", 1, 4),
        ("the models of the table", ends.len(), 4),
        ("the parts of the table", count, 4),
        ("the boxes of the table", count, TABLE_BOX),
    ];
    let known: Vec<_> = (0..lists.len()).map(|i| (0x10 * i, 12)).collect();
    only("the table for pictures", &table, &known)?;
    let mut found = Vec::new();
    for (i, (what, wanted, size)) in lists.into_iter().enumerate() {
        let to = 0x10 * i;
        let counts = [8, 10].map(|n| usize::from(table.half(to + n)));
        if counts != [wanted; 2] {
            return Err(format!("{what}: {counts:?} instead of {wanted}"));
        }
        found.push(file.follow(what, table.long(to), (wanted * size) as u64, true)?);
    }
    let pair = |b: &Block, i: usize| [0, 2].map(|n| usize::from(b.half(4 * i + n)));
    let starts = std::iter::once(0).chain(ends.iter().copied());
    let models = starts.zip(ends).map(|(from, to)| [from, *to]);
    if pair(&found[1], 0) != [0, ends.len()]
        || !models.eq((0..ends.len()).map(|i| pair(&found[2], i)))
        || (0..count).any(|i| pair(&found[3], i) != [i, i + 1])
    {
        return Err("the table for pictures counts its parts in another way".into());
    }
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let to = |n: usize| TABLE_BOX * i + n;
        let boxes = &found[4];
        let own = [boxes.floats(to(0)), boxes.floats(to(0x10))];
        // The title writes the fourth words itself (0x21FB2F0).
        let upright = (0..12).all(|n| {
            let wanted = if n % 5 == 0 { 1. } else { 0. };
            boxes.floats::<1>(to(0x20 + 4 * n)) == [wanted]
        });
        if !solid_box(own)
            || !upright
            || [0xC, 0x1C].iter().any(|n| boxes.word(to(*n)) != 0)
            || part.points.iter().any(|p| !holds(own, *p))
        {
            return Err(format!("the box of part {i} in the table for pictures"));
        }
        let covered: Covered = found[0].floats(16 * i);
        let pictures = materials[part.material].1.iter().any(|t| t.0 != PALETTE);
        for (n, says) in covered.iter().enumerate() {
            // The writer works with the corners as they stand in the file. What
            // is left is the f32 of the table (6e-8), and a triangle that starts
            // at another corner in the file (1e-12).
            let [low, high] = [1. + ROOM, 1. - ROOM].map(|by| {
                let places = part.textures.get(n)?;
                let corner = |v: u16| {
                    let v = usize::from(v);
                    (part.points[v], places[v].map(f64::from))
                };
                let all = part.triangles.iter().map(|t| t.map(corner));
                pack::largest(all, by * pack::SLIM)
            });
            let (low, high) = (low.unwrap_or(0.), high.unwrap_or(0.));
            let near = (low * (1. - ROOM)..=high * (1. + ROOM)).contains(&f64::from(*says));
            let missing = n == 0 && pictures && !(*says > 0.);
            if missing || !(near || !pictures && *says == 0.) {
                return Err(format!(
                    "part {i} says that a picture covers {says} m2, it covers {high:.4}"
                ));
            }
        }
        out.push(covered);
    }
    Ok(out)
}

/// 0x4EE1B00 and 0x325270: the materials.
fn group(file: &mut Loaded, at: u64) -> Result<(Vec<Stuff>, Vec<bool>), String> {
    // A dictionary of textures (+8) is not known here. 0 is (0x51E41F2).
    let group = file.follow("the materials (root +10)", at, 0x40, true)?;
    only("the materials", &group, &[(0x10, 12)])?;
    let count = usize::from(group.half(0x18));
    if count == 0 || count > 64 || group.half(0x1A) < group.half(0x18) {
        return Err(format!("{count} materials"));
    }
    let list = file.follow(
        "the list of materials",
        group.long(0x10),
        8 * count as u64,
        true,
    )?;
    let (mut out, mut instanced) = (Vec::new(), Vec::new());
    for i in 0..count {
        let s = file.follow("a material", list.long(8 * i), 0x40, true)?;
        only("a material", &s, &[(0, 0x18), (0x20, 8), (0x38, 8)])?;
        if s.word(0) == 0 || s.word(4) != 0x6D65_7461 {
            return Err(format!(
                "a material with effect {:08X} and mark {:08X}, the title stops at 325379",
                s.word(0),
                s.word(4)
            ));
        }
        if s.word(0x3C) >> 8 & RAYS == 0 {
            return Err(format!("a material without rays, +3C {:08X}", s.word(0x3C)));
        }
        // The title writes the finished values here if there is room enough,
        // else it takes room of its own (0x325CD9).
        let store = u64::from(s.half(0x3A));
        let mut stored = Block(Vec::new());
        if store != 0 {
            stored = file.follow("the store of a material", s.long(8), store, true)?;
        } else if s.long(8) != 0 {
            return Err("a store without a size".into());
        }
        let head = file.follow("the parameters", s.long(0x20), 8, false)?;
        let [buffers, textures, all] = [0, 1, 4].map(|i| usize::from(head.byte(i)));
        if textures > all || textures > 63 || 8 * buffers > stored.0.len() {
            return Err(format!(
                "{buffers} buffers, {textures} textures and {all} parameters"
            ));
        }
        only("the parameters", &head, &[(0, 2), (4, 1)])?;
        for i in 0..buffers {
            // The title follows each of them (0x325414).
            let from = stored.long(8 * i).wrapping_sub(s.long(8));
            if from < 8 * buffers as u64 || from >= store {
                return Err("a buffer of numbers outside the store".into());
            }
        }
        let (mut own, mut numbers) = (Vec::new(), Vec::new());
        let mut names = Block(Vec::new());
        if all != 0 {
            let len = 8 * all as u64;
            names = file.follow("the parameters", s.long(0x20) + 8, len, false)?;
        }
        let mut list = Block(Vec::new());
        if textures != 0 {
            list = file.follow("the textures", s.long(0x10), 8 * textures as u64, true)?;
        }
        for n in 0..all {
            let (name, what) = (names.word(8 * n), names.word(8 * n + 4));
            if name == super::stock::HIDDEN {
                return Err(format!("parameter {name:08X} hides a model from rays"));
            }
            if name == 0 || (0..n).any(|n| names.word(8 * n) == name) {
                return Err(format!(
                    "parameter {name:08X} without a name, or there twice"
                ));
            }
            if n >= textures {
                numbers.push((name, number(&stored, s.long(8), buffers, what)?));
                continue;
            }
            // Two bits for the kind, six for its place in the list.
            if what != (n as u32) << 2 {
                return Err(format!("parameter {name:08X} is {what:X}, no texture"));
            }
            // The title has colours of its own for this one (0x32581E). Any
            // other without a texture stays empty.
            own.push(match list.long(8 * n) {
                0 if name == PALETTE => (name, 0),
                _ if name == PALETTE => return Err("a palette with a texture".into()),
                at => (name, texture(file, at)?),
            });
        }
        out.push((s.word(0), own, numbers));
        instanced.push(s.half(0x38) & INSTANCED != 0);
    }
    Ok((out, instanced))
}

/// 0x325504: the bytes of a parameter that is a number. The file's pointers to
/// its buffers lead into the same store, which the title fixes one by one
/// (0x325414) and copies from without asking how long the buffer is.
fn number(store: &Block, base: u64, buffers: usize, what: u32) -> Result<Vec<u8>, String> {
    let [buffer, start, len] = [what >> 2 & 63, what >> 8 & 0xFFF, what >> 20].map(|v| v as usize);
    if what & 3 != NUMBER || buffer >= buffers || len == 0 {
        return Err(format!("a parameter with {what:08X} is no number"));
    }
    let from = (store.long(8 * buffer) - base) as usize + start;
    let bytes = store.0.get(from..from + len);
    let bytes = bytes.ok_or("a number outside the store")?;
    Ok(bytes.to_vec())
}

/// 0x32555B: a texture which is only a name, and that a key.
fn texture(file: &mut Loaded, at: u64) -> Result<u64, String> {
    let t = file.follow("a texture", at, 0x50, false)?;
    only("a texture", &t, &[(0x10, 2), (0x30, 8)])?;
    if t.half(0x10) != 0x980 {
        return Err(format!("a texture of kind {:04X}, no name", t.half(0x10)));
    }
    let node = file.follow("the name of a texture", t.long(0x30), 0x10, true)?;
    // The low three bits are the kind, the rest leads to the next one.
    if node.long(0) != 5 || node.long(8) == 0 {
        return Err("the name of a texture is no key".into());
    }
    Ok(node.long(8))
}

/// 0x4EC5110.
fn model(
    file: &mut Loaded,
    at: u64,
    materials: usize,
    size: [[f32; 3]; 2],
    out: &mut Vec<Shape>,
) -> Result<(), String> {
    let m = file.follow("a model", at, 0x38, true)?;
    only("a model", &m, &[(8, 12), (0x18, 16), (0x30, 5), (0x36, 2)])?;
    let count = usize::from(m.half(0x10));
    if count == 0 || count > 64 || m.half(0x12) < m.half(0x10) || m.half(0x36) != m.half(0x10) {
        return Err(format!("a model with {count} parts"));
    }
    if u32::from(m.half(0x34)) & RAYS == 0 {
        return Err(format!("a model without rays, +34 {:04X}", m.half(0x34)));
    }
    let long = count as u64;
    let list = file.follow("the parts", m.long(8), 8 * long, true)?;
    let boxes = file.follow(
        "the boxes of the parts",
        m.long(0x18),
        0x20 * (long + 1),
        false,
    )?;
    let which = file.follow("the materials of the parts", m.long(0x20), 2 * long, false)?;
    for i in 0..=count {
        let own = [boxes.floats(0x20 * i), boxes.floats(0x20 * i + 0x10)];
        if !solid_box(own) || own.iter().any(|c| !holds(size, c.map(f64::from))) {
            return Err(format!("the box of a part: {own:?}"));
        }
        let Some(n) = i.checked_sub(1) else { continue };
        let mut part = geometry(file, list.long(8 * n))?;
        part.material = usize::from(which.half(2 * n));
        if part.material >= materials {
            return Err(format!("a part has material {}", part.material));
        }
        if let Some(p) = part.points.iter().find(|p| !holds(own, **p)) {
            return Err(format!("a vertex at {p:?} lies outside its box"));
        }
        out.push(part);
    }
    Ok(())
}

/// 0x4EC5580: the head of a buffer, and its bytes.
///
/// It must have a place for its view, 0x20 bytes that the title fills
/// (0x4EC5540, 0x4EC5A70, 0x4EC5BB0). Without it nothing goes wrong until the
/// file is loaded; then the title enters the mesh in its list for the ray
/// tracing and reads the view of both buffers without asking (0x4EE0685 to
/// 0x4EE06BC). That stopped the game on 22 December 2026.
fn buffer(file: &mut Loaded, at: u64, known: &[(usize, usize)]) -> Result<(Block, Block), String> {
    let b = file.follow("a buffer", at, 0x48, true)?;
    only(
        "a buffer",
        &b,
        &[&[(8, 10), (0x18, 8), (0x28, 8)], known].concat(),
    )?;
    if b.long(0x28) == 0 {
        return Err("a buffer without a place for its view, the title stops at 4EE06A4".into());
    }
    let view = file.follow("the view of a buffer", b.long(0x28), VIEW, true)?;
    only("the view of a buffer", &view, &[])?;
    let len = u64::from(b.word(8)) * u64::from(b.half(0xC) & 0xFFF);
    if len == 0 || len > 0x0400_0000 {
        return Err(format!("a buffer of {len:X} bytes"));
    }
    if b.long(0x18) < DATA || b.long(0x18) % 256 != 0 {
        return Err(format!(
            "the bytes of a buffer at {:X}, not in the part for them",
            b.long(0x18)
        ));
    }
    // The title rounds up like this for some uses (0x6DC46).
    let room = len.next_multiple_of(16);
    let mut data = file.follow("the bytes of a buffer", b.long(0x18), room, false)?;
    data.0.truncate(len as usize);
    Ok((b, data))
}

/// 0x4EC52E0, and what the mesh shader does with it.
fn geometry(file: &mut Loaded, at: u64) -> Result<Shape, String> {
    let g = file.follow("a part", at, 0x48, true)?;
    if g.long(0x40) == 0 {
        return Err("a part without the packed list, the title does not draw it".into());
    }
    only("a part", &g, &[(8, 8), (0x40, 8)])?;
    let (head, data) = buffer(file, g.long(8), &[(0x40, 8)])?;
    let format = file.follow("the format", head.long(0x40), FORMAT, false)?;
    let mut out = vertices(&format, &data)?;
    let packed = file.follow("the packed list", g.long(0x40), 0x10, true)?;
    let (_, data) = buffer(file, packed.long(0), &[])?;
    let list = List::read(&data.0, packed.long(8), out.points.len())?;
    if !data.0.starts_with(&list.bytes()) {
        return Err("a bit of the packed list that is not known here".into());
    }
    for (n, g) in list.groups.iter().enumerate() {
        let own = &list.vertices[g.vertices.0..g.vertices.0 + g.vertices.1];
        let points = own.iter().map(|&v| out.points[usize::from(v)]);
        if !(g.ball.outside(points) <= 0.) {
            return Err(format!("group {n} has a vertex outside its ball"));
        }
        if g.cone != 0 {
            return Err(format!("group {n} has a cone, which is not known here"));
        }
    }
    out.triangles = list.indices();
    out.groups = list.groups.len();
    Ok(out)
}

fn vertices(format: &Block, data: &Block) -> Result<Shape, String> {
    let end = format.word(0x138);
    let (count, each) = ((end >> 10) as usize, (end >> 2 & 0xFF) as usize);
    if end & 3 != 1 || format.word(0x13C) != 0 || count < 3 || count > usize::from(u16::MAX) {
        return Err(format!("the format says {count} vertices, {end:08X}"));
    }
    let mut taken = vec![(0, pack::HEAD)];
    let mut sum = 0;
    let mut run = |slot: usize| -> Result<Option<(usize, usize)>, String> {
        let (start, step) = (format.word(4 * slot) as usize, format.byte(0xD0 + slot));
        let kind = format.byte(0x104 + slot);
        if step == 0 {
            // As the stock files have it. See `draw::geometry`.
            return match (start, kind) {
                (pack::HEAD, 0) => Ok(None),
                _ => Err(format!(
                    "vertex element {slot} is not there, but has place {start:X} and format {kind:X}"
                )),
            };
        }
        let known = HEAD_OF.iter().position(|s| *s == slot);
        let good = known.map_or(step % 4 == 0 && step <= 16, |place| {
            KINDS[place].contains(&(step, kind))
        });
        if !good {
            return Err(format!(
                "vertex element {slot}: {step} bytes of format {kind:X} are not known here"
            ));
        }
        let step = usize::from(step);
        // What the shader goes by has to say the same.
        let says = |n: usize| {
            let word = data.word(4 * n);
            [(word >> 5 & 15) as usize * 4, (word >> 9) as usize * 4] == [step, start]
        };
        let named = known.map_or_else(|| (HEAD_OF.len()..WORDS).any(says), says);
        if !named {
            return Err(format!(
                "vertex element {slot}: the head says something else"
            ));
        }
        if start + step * count > data.0.len() {
            return Err(format!("vertex element {slot} goes beyond its buffer"));
        }
        taken.push((start, start + step * count));
        sum += step;
        Ok(Some((start, step)))
    };
    let runs = (0..SLOTS).map(&mut run).collect::<Result<Vec<_>, _>>()?;
    if sum != each {
        return Err(format!("{sum} bytes for each vertex, not {each}"));
    }
    taken.sort_unstable();
    if taken.windows(2).any(|t| t[0].1 > t[1].0) {
        return Err("two vertex elements in one place".into());
    }
    let frame = Frame {
        offset: data.floats(pack::OFFSET),
        order: data.word(pack::ORDER),
        scale: data.floats(pack::SCALE),
    };
    let repeat = data.floats::<1>(pack::REPEAT)[0];
    if !frame.good() || !(repeat.is_finite() && repeat > 0.) {
        return Err(format!("the frame of the points: {frame:?}, {repeat}"));
    }
    let (Some((points, 8)), Some((facings, 4))) = (runs[0], runs[4]) else {
        return Err("no points, or no directions".into());
    };
    // Ray tracing does not go by the head. It takes the frame out of the 32
    // bytes in front of the first point (0x7573F).
    if points != pack::OFFSET + 0x20 {
        return Err(format!(
            "the points start at {points:X}, not behind their frame"
        ));
    }
    let mut out = Shape {
        points: (0..count)
            .map(|i| frame.point(data.words(points + 8 * i)))
            .collect(),
        ..Shape::default()
    };
    for i in 0..count {
        let (facing, form) = Facing::of(data.word(facings + 4 * i));
        if !form {
            return Err(format!("vertex {i}: directions in the shorter form"));
        }
        out.facings.push(facing);
    }
    // What is not known has one value for all vertices.
    for slot in (0..SLOTS).filter(|s| !HEAD_OF.contains(s)) {
        let Some((start, step)) = runs[slot] else {
            continue;
        };
        let all = &data.0[start..start + step * count];
        if all.chunks_exact(step).any(|v| v != &all[..step]) {
            return Err(format!("vertex element {slot} is not the same everywhere"));
        }
        out.rest.push((slot as u8, all[..step].to_vec()));
    }
    for run in [runs[28], runs[29]].into_iter().flatten() {
        let place = |i: usize| match run.1 {
            8 => data.floats::<2>(run.0 + 8 * i),
            _ => [0, 2].map(|n| pack::place(data.half(run.0 + 4 * i + n) as i16, repeat)),
        };
        let all: Vec<_> = (0..count).map(place).collect();
        if !all.iter().flatten().all(|v| v.abs() < 1e4) {
            return Err("places in the textures that make no sense".into());
        }
        out.textures.push(all);
    }
    Ok(out)
}

/// The boxes of a collision, and the marks that all of them have.
type Bound = (Vec<[[f32; 3]; 2]>, Option<[u64; 2]>);

/// 0x17DF60: a box (0x7A940), or a list of boxes (0x47CAAA0).
fn bound(file: &mut Loaded, at: u64, first: bool) -> Result<Bound, String> {
    let kind = file.byte(at.saturating_add(0x10)).unwrap_or(0);
    let (len, more): (u64, &[(usize, usize)]) = match (kind, first) {
        (BOX, _) => (0x70, &[]),
        (BOXES, true) => (0xB0, &[(0x70, 0x20), (0x98, 5)]),
        _ => return Err(format!("a collision of type {kind} is not known here")),
    };
    let b = file.follow("the collision", at, len, true)?;
    only(
        "the collision",
        &b,
        &[&[(0x10, 8), (0x20, 0x50)], more].concat(),
    )?;
    let size = [b.floats(0x30), b.floats(0x20)];
    let radius = b.floats::<1>(0x14)[0];
    let margin = b.floats::<1>(0x2C)[0];
    let half: f32 = (0..3)
        .map(|i| ((size[1][i] - size[0][i]) / 2.).powi(2))
        .sum();
    let numbers = b
        .floats::<3>(0x60)
        .into_iter()
        .chain([b.floats::<1>(0x6C)[0]]);
    if !solid_box(size)
        || !(0. ..0.1).contains(&margin)
        || !((radius - half.sqrt()).abs() < 1e-2)
        || !numbers.clone().all(|v| v.is_finite() && v > 0.)
        || b.word(0x3C) != 1
    {
        return Err(format!("a box of the collision: {size:?}, radius {radius}"));
    }
    if kind == BOX {
        return Ok((vec![size], None));
    }
    let count = usize::from(b.half(0x98));
    if count == 0 || count > MOST || b.half(0x9A) != b.half(0x98) {
        return Err(format!("a collision of {count} boxes"));
    }
    if b.long(0x78) != b.long(0x80) {
        return Err("two lists of places for the boxes".into());
    }
    let long = count as u64;
    let list = file.follow("the boxes", b.long(0x70), 8 * long, true)?;
    let places = file.follow("their places", b.long(0x78), 0x40 * long, true)?;
    // Kinds of things. The title fills in what is 0 (0xE451A6).
    let marks = match b.long(0x88) {
        0 => None,
        at => {
            let all = file.follow("the marks of the boxes", at, 0x10 * long, true)?;
            let own = [0, 8].map(|to| all.long(to));
            if (0..count).any(|i| [0, 8].map(|to| all.long(0x10 * i + to)) != own) {
                return Err("boxes with other marks in one collision".into());
            }
            // Every ray of the script leaves out this kind (0xD0639).
            if own[0] >> 46 & 1 != 0 {
                return Err(format!("a collision that no ray meets, marks {own:X?}"));
            }
            Some(own)
        }
    };
    let mut out = Vec::new();
    for i in 0..count {
        for n in 0..16 {
            let wanted = if n < 12 && n % 5 == 0 { 1. } else { 0. };
            if places.floats::<1>(0x40 * i + 4 * n) != [wanted] {
                return Err("a box that is turned or moved is not known here".into());
            }
        }
        let own = bound(file, list.long(8 * i), false)?.0;
        if own.iter().flatten().any(|c| !holds(size, c.map(f64::from))) {
            return Err("a box outside the box of the list".into());
        }
        out.extend(own);
    }
    Ok((out, marks))
}
