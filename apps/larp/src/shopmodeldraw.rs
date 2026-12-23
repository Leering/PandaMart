//! Writes a model file (`.zdr`) from meshes of ours: one model with a part for
//! each material, and a box or a list of boxes as collision. A material is one
//! of the title's own effects with its own textures, both only by number.
//!
//! Read in the title's code: the drawable (0x54BF10), its levels (0x4EC4DC0),
//! model (0x4EC5110), geometry (0x4EC52E0), buffers (0x4EC5580, 0x6DC20),
//! shader (0x325270), box (0x7A940) and list of boxes (0x47CAAA0). The title
//! works out the masks of the levels itself (0x4FF0730). It makes the shader's
//! own store of values with the effect's defaults, and then takes from the
//! file only the parameters that the file names (0x3254B3): the textures, and
//! the numbers of the stock material (0x325504).
//!
//! How points, directions and triangles are packed is in shopmodelpack.rs.
//! These effects draw with mesh shaders. A part without the packed list of its
//! triangles is left out without a word (0x33CC0), so there is no index buffer.
//!
//! What no code shows comes from a stock model that the title has loaded:
//! `Material` and its `Form`, read by shopmodelstock.rs in the same run.

use super::checkdraw::{self, Drawn, SLOTS};
use super::file::{PIECES, Part, Writer};
use super::pack::{
    self, Facing, Frame, GROUP as LIST_GROUP, HEAD, HEAD_OF, LIST, List, OFFSET, ORDER, REPEAT,
    SCALE,
};

pub(super) const VERSION: u8 = 0xB1;
const DRAWABLE: usize = 0xE0;
const GROUP: usize = 0x40;
const SHADER: usize = 0x40;
const TEXTURE: usize = 0x50;
const MODEL: usize = 0x38;
const GEOMETRY: usize = 0x48;
const BUFFER: usize = 0x48;
/// What a buffer needs beside it: the title makes an object in this place
/// that tells the graphics card how to read the buffer (0x4EC549A, its size at
/// 0x6B9AE6). It makes none if the file has no place for it, and then stops at
/// 0x4EE06A4, as soon as the file is loaded.
const VIEW: usize = 0x20;
const FORMAT: usize = 0x140;
const PACKED: usize = 0x10;
const BOUND: usize = 0x70;
const LIST_BOUND: usize = 0xB0;
/// The table of how fine the pictures have to be (`fine`), and one of its boxes.
pub(super) const TABLE: usize = 0x70;
pub(super) const TABLE_BOX: usize = 0x50;
/// The first of the places in the pictures, among the elements of a vertex.
/// The table has room for four.
const PICTURES: u8 = 28;
/// The title stops the game if a shader does not have it (0x3252C4).
const META: u32 = u32::from_le_bytes(*b"atem");
/// `+10` of a texture which is only a name (0x325565).
const BY_NAME: u16 = 0x980;
/// The kind of a texture's name that is a key of 64 bits (0x3255C2).
const BY_KEY: u64 = 5;
/// "TintPaletteTex": colours that the mesh shader multiplies with. If the file
/// names it and has no texture for it, the title puts in its own palette, all
/// white (0x32581E, 0x55AD160). If the file does not name it, the place stays
/// empty and the model is black, as on 22 December 2026 at 20:11.
pub(super) const PALETTE: u32 = 0x2C8D_7182;
/// The kind of a parameter that is a number (0x3254FF).
pub(super) const NUMBER: u32 = 3;
/// A box and a list, by the title's table at 0x676D700.
const BOX: u8 = 3;
const BOXES: u8 = 6;
/// Of the stock rug `mint_rug_08a`, measured on 22 December 2026: +0x30 and
/// +0x34 of its model, +0xB8 of the drawable, the material word of its box and
/// the margin. The last level of a drawable reaches as far as it is shown.
const PART: [u32; 2] = [0x2000, 0xFF];
const LAYERS: u32 = 0x103;
const MATTER: u32 = 0x144;
const MARGIN: f32 = 0.0025;
const FAR: f32 = 9998.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub texture: [f32; 2],
}

/// One mesh in one material, with one box as collision.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

impl Model {
    /// A box with six flat sides. The texture repeats every `metres`.
    pub(super) fn slab(min: [f32; 3], max: [f32; 3], metres: f32) -> Self {
        let mut out = Self {
            min,
            max,
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        for axis in 0..3 {
            for up in [false, true] {
                let mut normal = [0.; 3];
                normal[axis] = if up { 1. } else { -1. };
                // Along the side: x, or y on the sides that face along x.
                let along = usize::from(axis == 0);
                let mut tangent = [0.; 3];
                tangent[along] = 1.;
                let second = cross(normal, tangent);
                let other = 3 - axis - along;
                let first = out.vertices.len() as u16;
                for (a, b) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                    let mut at = if up { max } else { min };
                    at[along] = if a == 1 { max } else { min }[along];
                    // Counter-clockwise as seen from outside.
                    let high = (b == 1) == (second[other] > 0.);
                    at[other] = if high { max } else { min }[other];
                    out.vertices.push(Vertex {
                        at,
                        normal,
                        tangent: [tangent[0], tangent[1], tangent[2], 1.],
                        texture: [
                            at[along] / metres,
                            at[other] * second[other].signum() / metres,
                        ],
                    });
                }
                out.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            }
        }
        out
    }

    pub(super) fn check(&self) -> Result<(), String> {
        let count = self.vertices.len();
        if count < 3 || count > usize::from(u16::MAX) {
            return Err(format!("{count} vertices"));
        }
        if self.indices.is_empty() || !self.indices.len().is_multiple_of(3) {
            return Err(format!("{} indices", self.indices.len()));
        }
        if self.indices.iter().any(|&i| usize::from(i) >= count) {
            return Err("an index without a vertex".into());
        }
        if (0..3).any(|i| !(self.min[i] < self.max[i])) {
            return Err("the box is empty".into());
        }
        let inside = |v: &Vertex| {
            (0..3).all(|i| (self.min[i] - 1e-4..=self.max[i] + 1e-4).contains(&v.at[i]))
        };
        if !self.vertices.iter().all(inside) {
            return Err("a vertex outside the box".into());
        }
        Ok(())
    }
}

/// A run of one element in the vertex data of a stock mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Element {
    /// Its place in the title's list of 52, which says what it is.
    pub slot: u8,
    /// Its DXGI format.
    pub kind: u8,
    pub size: u8,
    /// The low five bits of its word in the head, and the number of that word.
    pub code: u8,
    pub place: u8,
}

/// How a stock mesh of one effect is laid out. The meaning of some words is
/// not known. They are the same in two meshes of different size, so ours has
/// them too.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Form {
    /// In the order of their slots.
    pub elements: Vec<Element>,
    /// What every vertex of ours has in an element that shopmodelpack.rs does
    /// not know: the slot, and the value that most vertices of the stock mesh
    /// have. The shaders read it without asking whether it is there.
    pub rest: Vec<(u8, Vec<u8>)>,
    /// The words of the head between the known elements and the frame, but for
    /// those of `rest`.
    pub spare: Vec<u32>,
    /// +0xC, +0xE and +0x10 of both buffers.
    pub vertices: [u16; 3],
    pub list: [u16; 3],
    /// Bit 39 beside the pointer to the packed list.
    pub flag: bool,
    /// Whether the corners of a triangle run counter-clockwise as seen from
    /// the side that its normals point to.
    pub counter: bool,
    /// The mark of a vertex whose texture grows along normal x tangent.
    pub mark: bool,
    pub colour: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Material {
    pub effect: u32,
    /// +0x38 and +0x3C of the shader.
    pub marks: (u16, u32),
    /// Bytes of its store of values.
    pub store: u16,
    /// Parameter, and the key of the texture's name. The palette has none: 0.
    pub textures: Vec<(u32, u64)>,
    /// What its own numbers lie in, as long as the title makes these buffers.
    pub buffers: Vec<Vec<u8>>,
    pub values: Vec<Value>,
    pub form: Form,
}

/// A number that a material sets, or a few: its parameter, and where it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Value {
    pub parameter: u32,
    pub buffer: u8,
    pub start: u16,
    pub len: u16,
}

impl Material {
    /// Its effect is only for instances (`checkdraw::INSTANCED`).
    pub(super) fn instanced(&self) -> bool {
        self.marks.0 & checkdraw::INSTANCED != 0
    }

    /// The palette is none.
    pub(super) fn shows_a_picture(&self) -> bool {
        self.textures.iter().any(|t| t.0 != PALETTE)
    }

    /// This one with the pictures of another. All that this one has must be
    /// there; one more, such as a height, is left out.
    pub(super) fn with_pictures(&self, of: &Self) -> Result<Self, String> {
        let mut out = self.clone();
        for t in out.textures.iter_mut().filter(|t| t.0 != PALETTE) {
            let found = of.textures.iter().find(|o| o.0 == t.0);
            *t = *found.ok_or_else(|| format!("no picture for {:08X}", t.0))?;
        }
        Ok(out)
    }

    /// Each parameter with its bytes.
    pub(super) fn numbers(&self) -> Vec<(u32, Vec<u8>)> {
        let bytes = |v: &Value| {
            let from = usize::from(v.start);
            let all = self.buffers.get(usize::from(v.buffer))?;
            all.get(from..from + usize::from(v.len)).map(<[u8]>::to_vec)
        };
        self.values
            .iter()
            .map(|v| (v.parameter, bytes(v).unwrap_or_default()))
            .collect()
    }
}

/// Lowest and highest corner.
pub(super) type Solid = [[f32; 3]; 2];

/// How many square metres one picture covers where it is stretched the most,
/// for each of the four places in the pictures that a vertex may have. 0 for
/// one that it does not have, and for one that we do not know (`Form::rest`):
/// that is the same everywhere, so it shows none of a picture. The title's own
/// table has 0 there too, for the pillar's third place.
///
/// Worked out from the corners as they stand in the file, so the check can ask
/// for the same number. From the places before they are rounded it would differ
/// by some percent for a narrow slab.
pub(super) type Covered = [f32; 4];

fn covered(model: &Model, material: &Material, frame: &Frame) -> Result<Covered, String> {
    let repeat = repeat(model);
    let points = model.vertices.iter().map(|v| {
        let words = frame.packed(v.at.map(f64::from));
        Some(frame.point(words?))
    });
    let points: Option<Vec<_>> = points.collect();
    let points = points.ok_or("a corner outside the box of the model")?;
    let mut out = [0.; 4];
    for (n, to) in out.iter_mut().enumerate() {
        let slot = PICTURES + n as u8;
        let own = material.form.elements.iter().find(|e| e.slot == slot);
        let Some(own) = own.filter(|_| HEAD_OF.contains(&slot.into())) else {
            continue;
        };
        let corner = |i: &u16| {
            let i = usize::from(*i);
            let place = model.vertices[i].texture.map(|t| match own.size {
                4 => pack::place(pack::steps(t, repeat), repeat),
                _ => t,
            });
            (points[i], place.map(f64::from))
        };
        let all = model.indices.as_chunks::<3>().0;
        let one = pack::largest(all.iter().map(|t| t.each_ref().map(corner)), pack::SLIM);
        // A house has pictures between a few centimetres and some metres.
        *to = match one.filter(|m| (1e-4..1e4).contains(m)) {
            Some(one) => one as f32,
            None if !material.shows_a_picture() => 0.,
            None => return Err("a part whose corners lie nowhere in its picture".into()),
        };
    }
    Ok(out)
}

/// A model for one file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Whole {
    /// Each with the number of its material.
    pub parts: Vec<(Model, usize)>,
    pub materials: Vec<Material>,
    pub solids: Vec<Solid>,
}

/// Which kinds of things a collision is one of, and which it stops.
///
/// A ray names the kinds that it looks for and those that it leaves out. Every
/// ray of the script leaves out bit 46 (0xD0639). The title gives a collision
/// that says nothing all kinds, so this one too (0xE451EF), and then no ray
/// ever meets the model (0x95816): our first box, on 22 December 2026.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Marks {
    /// 0 in the file. The title puts in what goes with the definition of the
    /// model (0x376A063), kinds 3E for ours (0x17CA3AA).
    #[default]
    Definition,
    Written([u64; 2]),
    /// Says nothing. Only to show once more what then happens.
    Missing,
}

impl Marks {
    /// In the file.
    pub(super) fn words(self) -> Option<[u64; 2]> {
        match self {
            Self::Definition => Some([0; 2]),
            Self::Written(words) => Some(words),
            Self::Missing => None,
        }
    }
}

/// The words 0x40 to 0x6C of a box bound, and its radius: the middle of the
/// box, a material word, the centre of mass, a word which is 0, the resistance
/// to turning per mass, the volume. The stock rug has the same numbers but for
/// its material.
fn bound_words([min, max]: Solid) -> (f32, [f32; 12]) {
    let half: [f32; 3] = std::array::from_fn(|i| (max[i] - min[i]) / 2.);
    let [x, y, z] = std::array::from_fn(|i| (max[i] + min[i]) / 2.);
    let [a, b, c] = half.map(|h| h * h);
    let turn = [(b + c) / 3., (a + c) / 3., (a + b) / 3.];
    let volume = 8. * half[0] * half[1] * half[2];
    let radius = (a + b + c).sqrt();
    (
        radius,
        [x, y, z, 0., x, y, z, 0., turn[0], turn[1], turn[2], volume],
    )
}

fn around(all: impl Iterator<Item = Solid>) -> Solid {
    all.reduce(|[a, b], [c, d]| {
        [
            std::array::from_fn(|i| a[i].min(c[i])),
            std::array::from_fn(|i| b[i].max(d[i])),
        ]
    })
    .unwrap_or_default()
}

impl Whole {
    /// The box of everything that is drawn.
    pub(super) fn size(&self) -> Solid {
        around(self.parts.iter().map(|p| [p.0.min, p.0.max]))
    }

    fn check(&self) -> Result<(), String> {
        if self.parts.is_empty() || self.parts.len() > 32 || self.solids.is_empty() {
            return Err(format!(
                "{} parts, {} boxes",
                self.parts.len(),
                self.solids.len()
            ));
        }
        for (model, material) in &self.parts {
            model.check()?;
            if *material >= self.materials.len() {
                return Err(format!("a part has no material {material}"));
            }
        }
        let sound =
            |s: &Solid| (0..3).all(|i| s[0][i] < s[1][i] && (s[1][i] - s[0][i]).is_finite());
        if !self.solids.iter().all(sound) {
            return Err("a box of the collision is empty".into());
        }
        Ok(())
    }
}

/// The file. shopmodelcheck.rs has gone through it, and what that found in it
/// is what was wanted.
pub(super) fn checked(whole: &Whole) -> Result<(Vec<u8>, Drawn), String> {
    checked_with(whole, Marks::default())
}

pub(super) fn checked_with(whole: &Whole, marks: Marks) -> Result<(Vec<u8>, Drawn), String> {
    let (bytes, drawn) = maybe_mixed(whole, marks)?;
    drawn.one_way()?;
    Ok((bytes, drawn))
}

/// Without the rule of `Drawn::one_way`. Only for the box of the loading test
/// that shows what the rule is for.
pub(super) fn maybe_mixed(whole: &Whole, marks: Marks) -> Result<(Vec<u8>, Drawn), String> {
    whole.check()?;
    let bytes = write(whole, marks)?;
    let drawn = checkdraw::drawable(&bytes)?;
    compare(whole, marks, &drawn)?;
    Ok((bytes, drawn))
}

fn write(whole: &Whole, marks: Marks) -> Result<Vec<u8>, String> {
    let mut w = Writer::new();
    let root = w.main.room(DRAWABLE, 16);
    let pieces = w.main.room(PIECES, 16);
    w.main.long(root, 8, pieces);

    let count = whole.materials.len();
    let group = w.main.room(GROUP, 16);
    w.main.long(root, 0x10, group);
    let shaders = w.main.room(8 * count, 16);
    w.main.long(group, 0x10, shaders);
    w.main.half(group, 0x18, count as u16);
    w.main.half(group, 0x1A, count as u16);
    for (i, material) in whole.materials.iter().enumerate() {
        let at = shader(&mut w, material)?;
        w.main.long(shaders, 8 * i, at);
    }

    let size = whole.size();
    let (radius, words) = bound_words(size);
    let m = &mut w.main;
    m.floats(root, 0x20, &[words[0], words[1], words[2], radius]);
    m.floats(root, 0x30, &size[0]);
    m.floats(root, 0x40, &size[1]);
    m.floats(root, 0x70, &[FAR; 4]);
    let table = fine(m, whole)?;
    m.long(root, 0xB0, table);
    m.word(root, 0xB8, LAYERS);
    let level = m.room(0x10, 16);
    m.long(root, 0x50, level);
    let models = m.room(8, 16);
    m.long(level, 0, models);
    m.half(level, 8, 1);
    m.half(level, 10, 1);
    let part = m.room(MODEL, 16);
    m.long(models, 0, part);
    let parts = whole.parts.len();
    let geometries = m.room(8 * parts, 16);
    m.long(part, 8, geometries);
    m.half(part, 0x10, parts as u16);
    m.half(part, 0x12, parts as u16);
    // The box of all, then one for each part. The fourth number is x again,
    // as in the stock model.
    let boxes = m.room(0x20 * (parts + 1), 16);
    m.long(part, 0x18, boxes);
    let which = m.room(2 * parts, 16);
    m.long(part, 0x20, which);
    m.word(part, 0x30, PART[0]);
    m.half(part, 0x34, PART[1] as u16);
    m.half(part, 0x36, parts as u16);
    let own = whole.parts.iter().map(|p| [p.0.min, p.0.max]);
    for (i, solid) in std::iter::once(size).chain(own).enumerate() {
        for (n, [x, y, z]) in solid.into_iter().enumerate() {
            m.floats(boxes, 0x20 * i + 0x10 * n, &[x, y, z, x]);
        }
    }

    let frame = Frame::of(size[0], size[1]);
    for (i, (model, material)) in whole.parts.iter().enumerate() {
        w.main.half(which, 2 * i, *material as u16);
        let at = geometry(&mut w, model, &whole.materials[*material].form, &frame)?;
        w.main.long(geometries, 8 * i, at);
    }
    let bound = match (&whole.solids[..], marks.words()) {
        ([one], None) => solid(&mut w, *one),
        (all, words) => solids(&mut w, all, words),
    };
    w.main.long(root, 0xC8, bound);
    w.file(VERSION)
}

/// How fine the pictures of each part have to be.
///
/// The title goes through the models in view and asks for the pictures of each
/// part as fine as its distance needs (0x21F9B10). It takes the distance to the
/// part's box in this table, and the metres that one picture covers. Without
/// the table it leaves the part out (0x55A9BB0). Then the pictures are only as
/// fine as another object needs them: the marble of our floors was blurred
/// unless a stock slab stood near, on 23 December 2026.
///
/// The title counts on from level to model to part, and leaves out what lies
/// behind the end of a list. It writes into the boxes while the game runs: +1C
/// when the file is loaded, +C if a part has no picture (0x21FB2F0).
fn fine(m: &mut Part, whole: &Whole) -> Result<u64, String> {
    let parts = whole.parts.len();
    let table = m.room(TABLE, 16);
    let mut list = |to: usize, count: usize, size: usize| {
        let at = m.room(count * size, 16);
        m.long(table, to, at);
        m.half(table, to + 8, count as u16);
        m.half(table, to + 10, count as u16);
        at
    };
    let covers = list(0, 4 * parts, 4);
    let levels = list(0x10, 1, 4);
    let models = list(0x20, 1, 4);
    let own = list(0x30, parts, 4);
    let boxes = list(0x40, parts, TABLE_BOX);
    // Each from here to there: models, parts, boxes.
    m.half(levels, 2, 1);
    m.half(models, 2, parts as u16);
    let size = whole.size();
    let frame = Frame::of(size[0], size[1]);
    for (i, (model, material)) in whole.parts.iter().enumerate() {
        m.half(own, 4 * i, i as u16);
        m.half(own, 4 * i + 2, i as u16 + 1);
        let covered = covered(model, &whole.materials[*material], &frame)?;
        m.floats(covers, 16 * i, &covered);
        m.floats(boxes, TABLE_BOX * i, &model.min);
        m.floats(boxes, TABLE_BOX * i + 0x10, &model.max);
        // Which way the box stands: like the model.
        for axis in 0..3 {
            m.floats(boxes, TABLE_BOX * i + 0x20 + 0x14 * axis, &[1.]);
        }
    }
    Ok(table)
}

fn shader(w: &mut Writer, material: &Material) -> Result<u64, String> {
    let (names, values) = (material.textures.len(), material.values.len());
    if names > 16 || values > 200 || material.buffers.len() > 16 {
        return Err(format!("{names} textures and {values} numbers"));
    }
    let m = &mut w.main;
    let shader = m.room(SHADER, 16);
    m.word(shader, 0, material.effect);
    m.word(shader, 4, META);
    // The title copies its finished store in here (0x325CE0).
    let store = m.room(usize::from(material.store), 16);
    m.long(shader, 8, store);
    m.half(shader, 0x38, material.marks.0);
    m.half(shader, 0x3A, material.store);
    m.word(shader, 0x3C, material.marks.1);
    let all = names + values;
    let list = m.room(8 + 8 * all, 16);
    m.long(shader, 0x20, list);
    // The buffers of the numbers, the textures, and all parameters.
    let buffers = material.buffers.len();
    m.put(list, 0, &[buffers as u8, names as u8, 0, 0, all as u8]);
    // In the store, as the title lays it out (0x55AD1D0): where each buffer
    // is, then the buffers.
    let mut to = 8 * buffers;
    for (i, bytes) in material.buffers.iter().enumerate() {
        if to + bytes.len() > usize::from(material.store) {
            return Err(format!(
                "the numbers of effect {:08X} need more than {:X} bytes",
                material.effect, material.store
            ));
        }
        // Never behind the store: the title stops at such a pointer.
        let at = if bytes.is_empty() { 8 * buffers } else { to };
        m.long(store, 8 * i, store + at as u64);
        m.put(store, to, bytes);
        to += bytes.len();
    }
    for (i, v) in material.values.iter().enumerate() {
        let (start, len) = (u32::from(v.start), u32::from(v.len));
        if v.buffer >= 64 || start >> 12 != 0 || len >> 12 != 0 {
            return Err(format!("a number that the list has no room for: {v:X?}"));
        }
        let what = NUMBER | u32::from(v.buffer) << 2 | start << 8 | len << 20;
        m.word(list, 8 + 8 * (names + i), v.parameter);
        m.word(list, 12 + 8 * (names + i), what);
    }
    if names == 0 {
        return Ok(shader);
    }
    let textures = m.room(8 * names, 16);
    m.long(shader, 0x10, textures);
    for (i, (parameter, key)) in material.textures.iter().enumerate() {
        // Kind 0 is a texture; from bit 2 on its number.
        m.word(list, 8 + 8 * i, *parameter);
        m.word(list, 12 + 8 * i, (i as u32) << 2);
        if *parameter == PALETTE {
            continue;
        }
        let texture = m.room(TEXTURE, 16);
        m.long(textures, 8 * i, texture);
        m.half(texture, 0x10, BY_NAME);
        let node = m.room(0x10, 16);
        m.long(texture, 0x30, node);
        m.long(node, 0, BY_KEY);
        m.long(node, 8, *key);
    }
    Ok(shader)
}

/// The largest place in the pictures, or 1.
fn repeat(model: &Model) -> f32 {
    let texture = model.vertices.iter().flat_map(|v| v.texture);
    texture.fold(1., |m, t| m.max(t.abs()))
}

/// The bytes of one vertex in one element.
fn element(e: Element, v: &Vertex, form: &Form, frame: &Frame, repeat: f32) -> Option<Vec<u8>> {
    let words = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect();
    Some(match (e.slot, e.size) {
        (0, 8) => words(&frame.packed(v.at.map(f64::from))?),
        (4, 4) => {
            let [x, y, z, side] = v.tangent.map(f64::from);
            let facing = Facing {
                normal: v.normal.map(f64::from),
                tangent: [x, y, z],
                mark: form.mark == (side >= 0.),
            };
            words(&[facing.packed()?])
        }
        (24, 4) => words(&[form.colour]),
        (28 | 29, 8) => words(&v.texture.map(f32::to_bits)),
        (28 | 29, 4) => v
            .texture
            .iter()
            .flat_map(|t| pack::steps(*t, repeat).to_le_bytes())
            .collect(),
        _ => {
            let value = &form.rest.iter().find(|r| r.0 == e.slot)?.1;
            (value.len() == usize::from(e.size)).then(|| value.clone())?
        }
    })
}

fn geometry(w: &mut Writer, model: &Model, form: &Form, frame: &Frame) -> Result<u64, String> {
    let count = model.vertices.len();
    let each: usize = form.elements.iter().map(|e| usize::from(e.size)).sum();
    let bytes = HEAD + count * each;
    if form.elements.is_empty() || !bytes.is_multiple_of(4) {
        return Err(format!("{each} bytes for each vertex"));
    }
    let repeat = repeat(model);

    // A graphics program may start a view of it anywhere, but only aligned.
    let data = w.data.room(bytes, 256);
    let d = &mut w.data;
    let format = w.main.room(FORMAT, 16);
    for (i, v) in form.spare.iter().enumerate() {
        d.word(data, 4 * (HEAD_OF.len() + i), *v);
    }
    d.floats(data, OFFSET, &frame.offset);
    d.word(data, ORDER, frame.order);
    d.floats(data, SCALE, &frame.scale);
    d.floats(data, REPEAT, &[repeat]);
    // An element that is not there has the place of the first one, as in the
    // stock files (+20 in 13 of 13 records on 23 December 2026, all elements
    // in 4 formats of memory dumps). The rays need it for element 8: the title
    // gives them its place, or 0 and 1 if the normals have the format 0x18
    // (0x4EE06F9). With 0 here they took ours for that format, and a floor in
    // the sun gave the ceiling over it a fifth of the light.
    (0..SLOTS).for_each(|slot| w.main.word(format, 4 * slot, HEAD as u32));
    let mut start = HEAD;
    for e in &form.elements {
        let (slot, size) = (usize::from(e.slot), usize::from(e.size));
        let place = usize::from(e.place);
        if place >= OFFSET / 4 {
            return Err(format!(
                "vertex element {slot} has word {place} of the head"
            ));
        }
        let word = u32::from(e.code) | (size as u32 / 4) << 5 | (start as u32 / 4) << 9;
        d.word(data, 4 * place, word);
        w.main.word(format, 4 * slot, start as u32);
        w.main.put(format, 0xD0 + slot, &[e.size]);
        w.main.put(format, 0x104 + slot, &[e.kind]);
        for (n, v) in model.vertices.iter().enumerate() {
            let value = element(*e, v, form, frame, repeat);
            let value = value.ok_or_else(|| format!("vertex {n}: element {slot} fails"))?;
            d.put(data, start + n * size, &value);
        }
        start += size * count;
    }
    let end = (count as u32) << 10 | (each as u32) << 2 | 1;
    w.main.word(format, 0x138, end);

    let mut indices = model.indices.clone();
    if !form.counter {
        indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    }
    // The balls go around the points as the shader gets them.
    let points = model.vertices.iter().map(|v| v.at.map(f64::from));
    let points: Option<Vec<_>> = points
        .map(|p| Some(frame.point(frame.packed(p)?)))
        .collect();
    let list = List::of(&points.ok_or("a vertex outside the box")?, &indices)?;
    let packed = list.bytes();
    let triangles = w.data.room(packed.len(), 256);
    w.data.put(triangles, 0, &packed);

    let m = &mut w.main;
    let geometry = m.room(GEOMETRY, 16);
    let beside = m.room(PACKED, 16);
    m.long(geometry, 0x40, beside);
    m.long(beside, 8, list.counts(form.flag));
    for (owner, to, len, words, at) in [
        (geometry, 8, bytes, form.vertices, data),
        (beside, 0, packed.len(), form.list, triangles),
    ] {
        let step = usize::from(words[0] & 0xFFF);
        if step == 0 {
            return Err("a buffer with entries of no size".into());
        }
        let buffer = m.room(BUFFER, 16);
        m.long(owner, to, buffer);
        m.word(buffer, 8, len.div_ceil(step) as u32);
        m.half(buffer, 0xC, words[0]);
        m.half(buffer, 0xE, words[1]);
        m.half(buffer, 0x10, words[2]);
        m.long(buffer, 0x18, at);
        let view = m.room(VIEW, 16);
        m.long(buffer, 0x28, view);
        if to == 8 {
            m.long(buffer, 0x40, format);
        }
    }
    Ok(geometry)
}

fn bound(w: &mut Writer, kind: u8, len: usize, size: Solid, words: &[f32; 12]) -> u64 {
    let m = &mut w.main;
    let bound = m.room(len, 16);
    let [min, max] = size;
    m.put(bound, 0x10, &[kind, 1]);
    m.floats(bound, 0x14, &[bound_words(size).0]);
    m.floats(bound, 0x20, &[max[0], max[1], max[2], MARGIN]);
    m.floats(bound, 0x30, &min);
    // How many hold it: the drawable, or the list.
    m.word(bound, 0x3C, 1);
    m.floats(bound, 0x40, words);
    bound
}

fn solid(w: &mut Writer, size: Solid) -> u64 {
    let at = bound(w, BOX, BOUND, size, &bound_words(size).1);
    w.main.word(at, 0x4C, MATTER);
    at
}

/// A list of boxes, all with the same marks (+0x88). It has no names of boxes
/// (+0x90) and no search tree (+0xA0: then the title goes through all of them,
/// 0x31B3F5).
fn solids(w: &mut Writer, all: &[Solid], marks: Option<[u64; 2]>) -> u64 {
    let size = around(all.iter().copied());
    let mut words = bound_words(size).1;
    words[11] = all.iter().map(|s| bound_words(*s).1[11]).sum();
    let list = bound(w, BOXES, LIST_BOUND, size, &words);
    let children = w.main.room(8 * all.len(), 16);
    let places = w.main.room(0x40 * all.len(), 16);
    for (i, one) in all.iter().enumerate() {
        let at = solid(w, *one);
        w.main.long(children, 8 * i, at);
        // Each stands where its corners say.
        for axis in 0..3 {
            w.main.floats(places, 0x40 * i + 0x14 * axis, &[1.]);
        }
    }
    let m = &mut w.main;
    m.long(list, 0x70, children);
    m.long(list, 0x78, places);
    m.long(list, 0x80, places);
    if let Some(words) = marks {
        let marks = m.room(16 * all.len(), 16);
        m.long(list, 0x88, marks);
        for i in 0..all.len() {
            m.long(marks, 16 * i, words[0]);
            m.long(marks, 16 * i + 8, words[1]);
        }
    }
    m.half(list, 0x98, all.len() as u16);
    m.half(list, 0x9A, all.len() as u16);
    m.put(list, 0x9C, &[4]);
    list
}

/// What the check found in the file against what was wanted.
fn compare(whole: &Whole, marks: Marks, drawn: &Drawn) -> Result<(), String> {
    if drawn.marks != marks.words() {
        return Err(format!(
            "a collision with the marks {:X?}, wanted {marks:X?}; without marks no ray meets it",
            drawn.marks
        ));
    }
    let materials: Vec<_> = whole
        .materials
        .iter()
        .map(|m| (m.effect, m.textures.clone(), m.numbers()))
        .collect();
    if (&drawn.size, &drawn.solids, &drawn.materials) != (&whole.size(), &whole.solids, &materials)
    {
        return Err("the file has another box, collision or material than wanted".into());
    }
    let instanced = whole.materials.iter().map(Material::instanced);
    if !instanced.eq(drawn.instanced.iter().copied()) {
        return Err("the file says of another material that it is for instances".into());
    }
    if drawn.parts.len() != whole.parts.len() {
        return Err(format!("{} parts in the file", drawn.parts.len()));
    }
    let [min, max] = whole.size();
    let frame = Frame::of(min, max);
    for (i, (part, (model, material))) in drawn.parts.iter().zip(&whole.parts).enumerate() {
        let wanted = covered(model, &whole.materials[*material], &frame)?;
        if drawn.covered.get(i) != Some(&wanted) {
            return Err(format!("part {i} asks for its pictures in another size"));
        }
        let form = &whole.materials[*material].form;
        let mut indices = model.indices.clone();
        if !form.counter {
            indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        }
        let found: Vec<u16> = part.triangles.iter().flatten().copied().collect();
        if (part.material, part.points.len(), found) != (*material, model.vertices.len(), indices) {
            return Err("a part has other triangles or another material".into());
        }
        for (n, v) in model.vertices.iter().enumerate() {
            // Less than a step of the packed numbers.
            let near = |i: usize| {
                let step = f64::from(max[i] - min[i]) / if i == 2 { 65_535. } else { 4e6 };
                (part.points[n][i] - f64::from(v.at[i])).abs() <= step + 1e-6
            };
            let [x, y, z, side] = v.tangent.map(f64::from);
            let facing = Facing {
                normal: pack::unit(v.normal.map(f64::from)).unwrap_or_default(),
                tangent: pack::unit([x, y, z]).unwrap_or_default(),
                mark: form.mark == (side >= 0.),
            };
            let texture = |t: &[f32; 2]| {
                (0..2).all(|i| (t[i] - v.texture[i]).abs() <= v.texture[i].abs().max(1.) * 1e-3)
            };
            if part.rest != form.rest
                || !(0..3).all(near)
                || !part.facings[n].close(&facing)
                || !part.textures.iter().all(|run| texture(&run[n]))
            {
                return Err(format!("vertex {n} came back as another one"));
            }
        }
    }
    Ok(())
}

/// Bytes of a file with these counts, as it is planned with. Not exact.
#[cfg(test)]
fn expected(vertices: usize, triangles: usize, groups: usize) -> usize {
    HEAD + 32 * vertices + LIST + LIST_GROUP * groups + 4 * triangles + 2 * vertices
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::check::tests::{at, long, with};
    use super::super::file::MAIN;
    use super::*;

    /// NOT a stock mesh: numbers made up to run the writer, but for the five
    /// elements, which are laid out as measured.
    pub(in super::super) fn form(counter: bool) -> Form {
        let element = |slot, kind, size, code| Element {
            slot,
            kind,
            size,
            code,
            place: match slot {
                16 => 12,
                _ => HEAD_OF.iter().position(|&s| s == slot.into()).unwrap() as u8,
            },
        };
        Form {
            elements: vec![
                element(0, 16, 8, 3),
                element(4, 41, 4, 5),
                element(24, 28, 4, 6),
                element(28, 16, 8, 2),
                element(29, 16, 8, 2),
            ],
            rest: Vec::new(),
            spare: vec![7; 19],
            vertices: [4, 9, 0x1601],
            list: [4, 1, 0x1600],
            flag: true,
            counter,
            mark: !counter,
            colour: 0x1234_5678,
        }
    }

    pub(in super::super) fn material(counter: bool) -> Material {
        Material {
            effect: 0x1234_5678,
            marks: (0, 0x7F01),
            store: 0x1D0,
            textures: vec![(0xAA, 0x1111_2222_3300_0444), (0xBB, 0x555), (PALETTE, 0)],
            buffers: vec![(0..=0xFF).collect(), vec![7; 0x20]],
            values: vec![
                Value {
                    parameter: 0xCC,
                    buffer: 0,
                    start: 0x30,
                    len: 4,
                },
                Value {
                    parameter: 0xDD,
                    buffer: 1,
                    start: 0,
                    len: 32,
                },
            ],
            form: form(counter),
        }
    }

    /// How the corners of a stock part are laid out, for each effect that our
    /// looks use: number, format, bytes, code and word of the head of every
    /// element. Before it the bytes of its store. Read on 23 December 2026 in
    /// floors that the mod had written, which are laid out as the stock parts.
    /// The log has the same in its lines about the sheets.
    pub(in super::super) const LAYOUTS: [(u32, u16, &[[u8; 5]]); 4] = [
        // Pale, Grey, Veined, and Timber with the marble's effect.
        (0xBCF0_3FC1, 0x158, WITH_ONE_PLACE),
        // Walnut.
        (0x75D0_99A3, 0x170, WITH_TWO_PLACES),
        // Cloth.
        (0x8402_7B84, 0x178, WITH_TWO_PLACES),
        // White, and Plaster with it.
        (
            0x77D8_AB27,
            0x278,
            &[
                [0, 16, 8, 2, 0],
                [4, 41, 4, 1, 2],
                [9, 24, 4, 7, 11],
                [24, 28, 4, 6, 1],
                [25, 28, 4, 6, 12],
                [28, 38, 4, 8, 3],
                [29, 38, 4, 8, 4],
                [30, 38, 4, 8, 14],
            ],
        ),
    ];
    const WITH_ONE_PLACE: &[[u8; 5]] = &[
        [0, 16, 8, 2, 0],
        [4, 41, 4, 1, 2],
        [16, 28, 4, 6, 6],
        [20, 30, 4, 5, 8],
        [24, 28, 4, 6, 1],
        [28, 38, 4, 8, 3],
    ];
    const WITH_TWO_PLACES: &[[u8; 5]] = &[
        [0, 16, 8, 2, 0],
        [4, 41, 4, 1, 2],
        [16, 28, 4, 6, 6],
        [20, 30, 4, 5, 8],
        [24, 28, 4, 6, 1],
        [28, 38, 4, 8, 3],
        [29, 38, 4, 8, 4],
    ];

    /// The made-up material, laid out like the stock parts of this effect.
    pub(in super::super) fn laid_out(effect: u32) -> Material {
        let (_, store, elements) = LAYOUTS.into_iter().find(|l| l.0 == effect).unwrap();
        let mut out = Material {
            effect,
            store,
            ..material(true)
        };
        out.form.elements = (elements.iter())
            .map(|&[slot, kind, size, code, place]| Element {
                slot,
                kind,
                size,
                code,
                place,
            })
            .collect();
        // What we do not know has one value, here a made-up one.
        out.form.rest = (elements.iter())
            .filter(|e| !HEAD_OF.contains(&e[0].into()))
            .map(|e| (e[0], vec![e[0]; e[2].into()]))
            .collect();
        out.form.spare = vec![0; 19];
        out
    }

    pub(in super::super) fn slab() -> Whole {
        let (min, max) = ([-0.5, -0.5, 0.], [0.5, 0.5, 1.]);
        Whole {
            parts: vec![(Model::slab(min, max, 1.), 0)],
            materials: vec![material(true)],
            solids: vec![[min, max]],
        }
    }

    /// Two boxes of 30 x 20 m on each other, in two materials.
    pub(in super::super) fn floors() -> Whole {
        let solids = vec![
            [[-15., -10., -0.3], [15., 10., 0.]],
            [[-15., -10., 0.], [3., 10., 3.7]],
        ];
        Whole {
            parts: (0..2)
                .map(|i| (Model::slab(solids[i][0], solids[i][1], 1.2), i))
                .collect(),
            materials: vec![material(true), material(false)],
            solids,
        }
    }

    #[test]
    fn a_box_is_written_and_found_again() {
        let (bytes, drawn) = checked(&slab()).unwrap();
        assert_eq!(&bytes[4..8], &0x1FB1u32.to_le_bytes());
        // The nibbles of the version, in the sizes.
        assert_eq!((bytes[8] & 15, bytes[12] & 15), (0xB, 1));
        assert_eq!(bytes, checked(&slab()).unwrap().0);
        assert_eq!((drawn.parts.len(), drawn.parts[0].groups), (1, 1));
        assert_eq!(drawn.parts[0].points.len(), 24);
        assert_eq!(drawn.passed.pieces.len(), 2);
        assert_eq!(expected(24, 12, 1), 896 + 124);
        // The other way round, and with the other mark.
        let mut other = slab();
        other.materials[0] = material(false);
        let turned = checked(&other).unwrap().1;
        assert_ne!(turned.parts[0].triangles, drawn.parts[0].triangles);
        assert_ne!(turned.parts[0].facings, drawn.parts[0].facings);
    }

    /// The fault of the first floor: each part comes back right, and the title
    /// still puts some of them elsewhere.
    #[test]
    fn a_mixed_file_is_refused() {
        let mut whole = floors();
        assert_eq!(checked(&whole).unwrap().1.instanced, [false; 2]);
        whole.materials[1].marks.0 = 0x8200;
        let e = checked(&whole).unwrap_err();
        assert!(e.starts_with("1 of 2 materials are only for inst"), "{e}");
        let (bytes, drawn) = maybe_mixed(&whole, Marks::default()).unwrap();
        assert_eq!(drawn.instanced, [false, true]);
        assert_eq!(drawn.parts.len(), 2);
        // The file alone says so too, and another one than wanted is found.
        let e = compare(&floors(), Marks::default(), &drawn).unwrap_err();
        assert!(e.contains("for instances"), "{e}");
        assert!(checkdraw::drawable(&bytes).unwrap().one_way().is_err());
        whole.materials[0].marks.0 = 0x8000;
        assert_eq!(checked(&whole).unwrap().1.instanced, [true; 2]);
    }

    #[test]
    fn a_material_takes_the_pictures_of_another() {
        let marble = material(true);
        let mut plaster = material(false);
        plaster.effect = 0x77;
        plaster.marks.0 = 0x8000;
        plaster.textures = vec![(0xEE, 5), (0xBB, 6), (PALETTE, 0), (0xAA, 7)];
        let both = marble.with_pictures(&plaster).unwrap();
        assert_eq!(both.textures, [(0xAA, 7), (0xBB, 6), (PALETTE, 0)]);
        let textures = marble.textures.clone();
        assert_eq!(Material { textures, ..both }, marble);
        plaster.textures.pop();
        let e = marble.with_pictures(&plaster).unwrap_err();
        assert_eq!(e, "no picture for 000000AA");
    }

    #[test]
    fn the_words_of_the_box_are_those_worked_out_by_hand() {
        let bytes = checked(&slab()).unwrap().0;
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let main = (word(8) & 0xFFFF_FFF0) as usize;
        let data = 16 + main;
        // Runs at 128, 416, 320, 512 and 704, in steps of 8, 4, 4, 8 and 8.
        let head: Vec<u32> = (0..5).map(|i| word(data + 4 * i)).collect();
        assert_eq!(head, [0x4043, 0xD026, 0xA025, 0x1_0042, 0x1_6042]);
        let float = |at: usize| f32::from_bits(word(data + at));
        assert_eq!([float(0x60), float(0x64), float(0x68)], [-0.5, -0.5, 0.]);
        assert_eq!(word(data + 0x6C), 2);
        assert!((float(0x70) - 1. / 16_777_215.).abs() < 1e-12);
        assert!((float(0x78) - 1. / 65_535.).abs() < 1e-9);
        // The list: 1 group, 12 triangles, 24 places for vertices.
        let list = data + 1024;
        assert_eq!([word(list), word(list + 4), word(list + 8)], [1, 12, 24]);
        assert_eq!(word(list + 12) & 0x3FFF, 23 | 11 << 7);
    }

    #[test]
    fn two_materials_share_their_edge_and_two_boxes_are_solid() {
        let whole = floors();
        let (_, drawn) = checked(&whole).unwrap();
        assert_eq!(drawn.solids, whole.solids);
        assert_eq!(drawn.parts[1].material, 1);
        let shared = [-15., -10., 0.];
        let [a, b] = [0, 1].map(|n| {
            let near = |q: &&[f64; 3]| (0..3).all(|i| (q[i] - shared[i]).abs() < 1e-3);
            *drawn.parts[n].points.iter().find(near).unwrap()
        });
        assert_eq!(a, b);
    }

    /// Our first box had no marks, and no ray met it.
    #[test]
    fn a_collision_says_whom_it_stops() {
        let bound = |f: &[u8]| at(f, 16 + 0xC8);
        for whole in [slab(), floors()] {
            let (bytes, drawn) = checked(&whole).unwrap();
            assert_eq!(drawn.marks, Some([0; 2]));
            assert_eq!(drawn.solids, whole.solids);
            let list = bound(&bytes);
            assert_eq!(bytes[list + 0x10], BOXES);
            let marks = at(&bytes, list + 0x88);
            let len = 16 * whole.solids.len();
            assert_eq!(bytes[marks..marks + len], vec![0; len]);
            // Bit 46 in one of them, then in all.
            let mut bad = with(&bytes, marks + 5, &[0x40]);
            for i in 1..whole.solids.len() {
                let e = checkdraw::drawable(&bad).unwrap_err();
                assert!(e.contains("other marks"), "{e}");
                bad = with(&bad, marks + 16 * i + 5, &[0x40]);
            }
            let e = checkdraw::drawable(&bad).unwrap_err();
            assert!(e.contains("no ray meets"), "{e}");
            // Without the list: only if it is asked for.
            let bare = with(&bytes, list + 0x88, &[0; 8]);
            let e = checkdraw::drawable(&bare).and_then(|d| compare(&whole, Marks::Definition, &d));
            assert!(e.unwrap_err().contains("without marks no ray meets it"));

            let own = Marks::Written([0x3E, 0x20_07F3_3E40]);
            let drawn = checked_with(&whole, own).unwrap().1;
            assert_eq!(drawn.marks, own.words());
            let (bytes, drawn) = checked_with(&whole, Marks::Missing).unwrap();
            assert_eq!(drawn.marks, None);
            let kind = if whole.solids.len() == 1 { BOX } else { BOXES };
            assert_eq!(bytes[bound(&bytes) + 0x10], kind);
        }
    }

    #[test]
    fn numbers_and_the_palette_go_into_the_file() {
        let whole = slab();
        let (bytes, drawn) = checked(&whole).unwrap();
        let (effect, textures, numbers) = &drawn.materials[0];
        assert_eq!((*effect, textures.len()), (0x1234_5678, 3));
        assert_eq!(textures[2], (PALETTE, 0));
        assert_eq!(numbers[0], (0xCC, vec![0x30, 0x31, 0x32, 0x33]));
        assert_eq!(numbers[1], (0xDD, vec![7; 32]));
        let shader = at(&bytes, at(&bytes, at(&bytes, 16 + 0x10) + 0x10));
        let list = at(&bytes, shader + 0x20);
        assert_eq!(bytes[list..list + 8], [2, 3, 0, 0, 5, 0, 0, 0]);
        let word = |to: usize| u32::from_le_bytes(bytes[to..to + 4].try_into().unwrap());
        let words: Vec<_> = (0..5).map(|n| word(list + 12 + 8 * n)).collect();
        assert_eq!(words, [0, 4, 8, 0x0040_3003, 0x0200_0007]);
        // No texture for the palette, but one for the others.
        let places = at(&bytes, shader + 0x10);
        assert_eq!(
            [0, 1, 2].map(|i| long(&bytes, places + 8 * i) == 0),
            [false, false, true]
        );
        let store = long(&bytes, shader + 8);
        let place = at(&bytes, shader + 8);
        assert_eq!(long(&bytes, place), store + 16);
        assert_eq!(long(&bytes, place + 8), store + 0x110);

        let bad = |to: usize, new: &[u8]| checkdraw::drawable(&with(&bytes, to, new)).unwrap_err();
        assert!(bad(places, &[0; 8]).contains("no piece of the file"));
        assert!(bad(list + 12 + 24, &[0x0B]).contains("no number"));
        assert!(bad(list + 12 + 24, &[0]).contains("no number"));
        assert!(bad(list + 12 + 25, &[0xFF, 0x4F]).contains("a number outside the store"));
        assert!(bad(place, &store.to_le_bytes()).contains("outside the store"));
        assert!(bad(place + 8, &(store + 0x1C0).to_le_bytes()).contains("outside the store"));
        assert!(bad(list + 8, &[0xBB]).contains("there twice"));
        // A buffer that no number lies in has to be there too.
        let mut empty = whole.clone();
        let m = &mut empty.materials[0];
        m.values.truncate(1);
        m.buffers[1].clear();
        m.store = 0x110;
        let (bytes, _) = checked(&empty).unwrap();
        let store = at(&bytes, shader + 8);
        let end = (long(&bytes, shader + 8) + 0x110).to_le_bytes();
        let e = checkdraw::drawable(&with(&bytes, store + 8, &end)).unwrap_err();
        assert!(e.contains("a buffer of numbers outside the store"), "{e}");
        let mut small = whole.clone();
        small.materials[0].store = 0x100;
        assert!(
            checked(&small)
                .unwrap_err()
                .contains("need more than 100 bytes")
        );
        small.materials[0].buffers.clear();
        assert!(checked(&small).is_err());
        small.materials[0].values.clear();
        assert_eq!(checked(&small).unwrap().1.materials[0].2, []);
    }

    #[test]
    fn a_slab_has_flat_sides_that_face_outwards() {
        let s = Model::slab([-1., -2., -3.], [4., 5., 6.], 2.);
        assert_eq!((s.vertices.len(), s.indices.len()), (24, 36));
        s.check().unwrap();
        let mut area = 0.;
        for t in s.indices.chunks(3) {
            let [a, b, c] = std::array::from_fn(|i| s.vertices[usize::from(t[i])]);
            let side = |p: Vertex| std::array::from_fn(|i| p.at[i] - a.at[i]);
            let n = cross(side(b), side(c));
            let len = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            area += len / 2.;
            for (n, wanted) in n.iter().zip(a.normal) {
                assert!((n / len - wanted).abs() < 1e-6);
            }
            // The texture is as large in the world on every side, and never
            // mirrored: normal x tangent is the way in which v grows.
            let second = cross(a.normal, [a.tangent[0], a.tangent[1], a.tangent[2]]);
            for p in [b, c] {
                let d: [f32; 3] = side(p);
                let along: f32 = (0..3).map(|i| d[i] * a.tangent[i]).sum();
                let up: f32 = (0..3).map(|i| d[i] * second[i]).sum();
                assert!(((p.texture[0] - a.texture[0]) * 2. - along).abs() < 1e-5);
                assert!(((p.texture[1] - a.texture[1]) * 2. - up).abs() < 1e-5);
            }
        }
        assert!((area - 2. * (5. * 7. + 5. * 9. + 7. * 9.)).abs() < 1e-3);
    }

    #[test]
    fn the_box_of_the_stock_rug_follows_our_rule() {
        // M10 and M12 of the run of 22 December 2026, 17:37.
        let (radius, w) = bound_words([[-3.35328, -2.0069957, -0.01], [3.35328, 2.0069957, 0.01]]);
        for (ours, stock) in [
            (radius, 0x407A_1CFF),
            (w[8], 0x3FAB_DDF2),
            (w[9], 0x406F_E270),
            (w[10], 0x40A2_E828),
            (w[11], 0x3F09_D4AE),
        ] {
            let stock = f32::from_bits(stock);
            assert!((ours - stock).abs() < 1e-5, "{ours} {stock}");
        }
    }

    #[test]
    fn meshes_that_cannot_work_are_refused() {
        let bad = |change: fn(&mut Whole)| {
            let mut m = slab();
            change(&mut m);
            checked(&m).unwrap_err()
        };
        assert!(bad(|m| m.parts[0].0.indices[3] = 24).contains("without a vertex"));
        assert!(bad(|m| m.parts[0].0.indices.truncate(35)).contains("35 indices"));
        assert!(bad(|m| m.parts[0].0.vertices.clear()).contains("0 vertices"));
        assert!(bad(|m| m.parts[0].0.vertices[5].at[2] = 2.).contains("outside the box"));
        assert!(bad(|m| m.parts[0].0.max[0] = f32::NAN).contains("box is empty"));
        assert!(bad(|m| m.parts[0].0.vertices[5].normal = [0.; 3]).contains("fails"));
        assert!(bad(|m| m.parts[0].1 = 1).contains("no material 1"));
        assert!(bad(|m| m.parts.clear()).contains("0 parts"));
        assert!(bad(|m| m.solids.clear()).contains("0 boxes"));
        assert!(bad(|m| m.solids[0][1][2] = 0.).contains("collision is empty"));
        assert!(bad(|m| m.materials[0].form.elements[1].slot = 5).contains("element 5 fails"));
        assert!(bad(|m| m.materials[0].form.elements.truncate(1)).contains("no directions"));
        assert!(bad(|m| m.materials[0].form.list[0] = 0).contains("no size"));
        assert!(bad(|m| m.materials[0].effect = 0).contains("effect 00000000"));
    }

    /// Where the numbers of the one part lie: its head, format, vertex data,
    /// counts and list.
    fn places(f: &[u8]) -> [usize; 5] {
        let data = |f: &[u8], to: usize| {
            let main = u32::from_le_bytes(f[8..12].try_into().unwrap()) & 0xFFFF_FFF0;
            (long(f, to) - super::super::file::DATA) as usize + 16 + main as usize
        };
        let level = at(f, 16 + 0x50);
        let model = at(f, at(f, level));
        let part = at(f, at(f, model + 8));
        let (head, packed) = (at(f, part + 8), at(f, part + 0x40));
        [
            head,
            at(f, head + 0x40),
            data(f, head + 0x18),
            packed + 8,
            data(f, at(f, packed) + 0x18),
        ]
    }

    #[test]
    fn a_number_the_graphics_card_would_trip_over_is_refused() {
        let good = checked(&slab()).unwrap().0;
        let [head, format, data, counts, list] = places(&good);
        let bad =
            |to: usize, bytes: &[u8]| checkdraw::drawable(&with(&good, to, bytes)).unwrap_err();
        let word = |to: usize| u32::from_le_bytes(good[to..to + 4].try_into().unwrap());
        // A triangle with a vertex that its group does not have.
        let first = list + LIST + LIST_GROUP;
        assert!(bad(first, &(word(first) | 0x7F).to_le_bytes()).contains("a vertex too many"));
        assert!(bad(first, &(word(first) | 1 << 21).to_le_bytes()).contains("says 1"));
        // A group with one vertex, or one triangle, more than there are.
        let group = list + LIST;
        assert!(bad(group, &(word(group) + 1).to_le_bytes()).contains("ends early"));
        assert!(!bad(group, &(word(group) + (1 << 7)).to_le_bytes()).is_empty());
        assert!(bad(group + 4, &[1]).contains("does not start"));
        // A ball that is too small, or stands elsewhere.
        assert!(bad(group + 2, &[0, 0x30]).contains("outside its ball"));
        assert!(bad(group + 8, &[0xFF, 0x0F]).contains("outside its ball"));
        // A vertex that the buffer does not have.
        let vertices = first + 4 * 12;
        assert!(bad(vertices, &[24]).contains("has vertex 24 of 24"));
        // Counts beside the pointer and at the start of the list.
        assert!(bad(counts, &[2]).contains("beside the pointer"));
        assert!(bad(counts + 2, &[13]).contains("beside the pointer"));
        assert!(bad(counts + 5, &[25]).contains("the head says"));
        assert!(bad(list, &[0]).contains("beside the pointer"));
        // The head of the vertices.
        assert!(bad(data, &word(data).wrapping_add(1 << 9).to_le_bytes()).contains("head says"));
        assert!(bad(data + ORDER, &[3]).contains("frame"));
        assert!(bad(data + SCALE, &f32::NAN.to_le_bytes()).contains("frame"));
        assert!(bad(data + SCALE, &1f32.to_le_bytes()).contains("outside"));
        assert!(bad(format + 0x138, &(25u32 << 10 | 32 << 2 | 1).to_le_bytes()).contains("beyond"));
        assert!(bad(format + 0xD0, &[4]).contains("not known here"));
        assert!(bad(format, &[0x84]).contains("the head says"));
        // The place of an element that is not there: 0 for the tangents makes
        // the rays read the normals wrongly.
        let places: Vec<_> = (0..52).map(|n| word(format + 4 * n)).collect();
        assert_eq!((places[0], places[8], places[51]), (0x80, 0x80, 0x80));
        for slot in [1, 8, 51] {
            assert!(bad(format + 4 * slot, &[0]).contains("is not there"));
            assert!(bad(format + 0x104 + slot, &[41]).contains("is not there"));
        }
        // Sizes of a buffer.
        assert!(bad(head + 8, &[0xDF]).contains("beyond"));
        assert!(bad(head + 8, &[0, 0, 0, 1]).contains("bytes"));
        assert!(bad(head + 0x18, &(MAIN + 0x100).to_le_bytes()).contains("not in the part"));
    }

    #[test]
    fn a_file_the_title_would_stop_at_is_refused() {
        let good = checked(&slab()).unwrap().0;
        let bad =
            |to: usize, bytes: &[u8]| checkdraw::drawable(&with(&good, to, bytes)).unwrap_err();
        assert!(bad(4, &[0]).contains("no resource file"));
        assert!(bad(4, &[1]).contains("version"));
        let root = 16;
        assert!(bad(root + 8, &[0; 8]).contains("list of pieces"));
        assert!(bad(root + 0x18, &[1]).contains("not known here"));
        let group = at(&good, root + 0x10);
        let shader = at(&good, at(&good, group + 0x10));
        assert!(bad(shader + 4, &[0]).contains("the title stops at 325379"));
        assert!(bad(shader + 0x3A, &[0xF0, 0xFF]).contains("beyond their piece"));
        let texture = at(&good, at(&good, shader + 0x10));
        assert!(bad(texture + 0x10, &[0]).contains("no name"));
        assert!(bad(at(&good, texture + 0x30), &[6]).contains("no key"));
        let part = at(
            &good,
            at(&good, at(&good, at(&good, at(&good, root + 0x50))) + 8),
        );
        assert!(bad(part + 0x40, &[0; 8]).contains("does not draw it"));
        let bound = at(&good, root + 0xC8);
        assert!(bad(bound + 0x10, &[4]).contains("type 4"));
        assert!(bad(bound + 0x3C, &[0]).contains("a box of the collision"));
    }

    /// The first files had no such table, and the marble was blurred.
    #[test]
    fn each_part_says_how_fine_its_pictures_have_to_be() {
        // `slab` has a picture for each metre, `floors` one for each 1.2 m.
        assert_eq!(checked(&slab()).unwrap().1.covered, [[1., 1., 0., 0.]]);
        let (bytes, drawn) = checked(&floors()).unwrap();
        for own in &drawn.covered {
            assert!((own[0] - 1.44).abs() < 1e-3, "{own:?}");
            assert_eq!(own[1..], [own[0], 0., 0.]);
        }
        // As the title counts: sizes, levels, models, parts, boxes.
        let table = at(&bytes, 16 + 0xB0);
        let half = |to: usize| u16::from_le_bytes([bytes[to], bytes[to + 1]]);
        let counts = [0, 1, 2, 3, 4].map(|i| half(table + 0x10 * i + 8));
        assert_eq!(counts, [8, 1, 1, 2, 2]);
        let list = |i: usize| at(&bytes, table + 0x10 * i);
        let pair = |i: usize, n: usize| [0, 2].map(|to| half(list(i) + 4 * n + to));
        assert_eq!([pair(1, 0), pair(2, 0)], [[0, 1], [0, 2]]);
        assert_eq!([pair(3, 0), pair(3, 1)], [[0, 1], [1, 2]]);
        let floats = |to: usize| -> [f32; 3] {
            std::array::from_fn(|i| {
                f32::from_le_bytes(bytes[to + 4 * i..to + 4 * i + 4].try_into().unwrap())
            })
        };
        let second = list(4) + TABLE_BOX;
        assert_eq!(floats(second), [-15., -10., 0.]);
        assert_eq!(floats(second + 0x10), [3., 10., 3.7]);
        assert_eq!(floats(second + 0x30), [0., 1., 0.]);
        // In the part of the file that the title may write to.
        for i in 0..5 {
            let to = long(&bytes, table + 0x10 * i);
            assert!((MAIN..super::super::file::DATA).contains(&to));
        }
    }

    /// A part with two slabs: a small one with a picture for each metre, and a
    /// large one with one for each 9 m.
    pub(in super::super) fn stretched() -> Whole {
        let ([a, b], [c, d]) = (
            [[-15., -10., 0.], [-14., -9., 1.]],
            [[-13., -10., 0.], [15., 10., 0.3]],
        );
        let (mut one, two) = (Model::slab(a, b, 1.), Model::slab(c, d, 9.));
        let first = one.vertices.len() as u16;
        one.indices.extend(two.indices.iter().map(|i| first + i));
        one.vertices.extend(two.vertices);
        (one.min, one.max) = (a, [d[0], d[1], b[2]]);
        Whole {
            parts: vec![(one, 0)],
            materials: vec![material(true)],
            solids: vec![[a, b], [c, d]],
        }
    }

    /// Its pictures were as fine as the average needs, 23 December 2026.
    #[test]
    fn the_most_stretched_slab_of_a_part_says_how_fine() {
        let whole = stretched();
        let (good, drawn) = checked(&whole).unwrap();
        assert!(
            (drawn.covered[0][0] - 81.).abs() < 0.01,
            "{:?}",
            drawn.covered
        );
        // The average is refused, and so is a number that is too large.
        let to = at(&good, at(&good, 16 + 0xB0));
        let model = &whole.parts[0].0;
        let average = pack::covers(model.indices.as_chunks::<3>().0.iter().map(|t| {
            t.map(|i| {
                let v = &model.vertices[usize::from(i)];
                (v.at.map(f64::from), v.texture.map(f64::from))
            })
        }));
        let average = average.unwrap() as f32;
        assert!((50. ..65.).contains(&average), "{average}");
        // Right to the last digits: a thousandth off is refused.
        let right = drawn.covered[0][0];
        for says in [average, 100., right * 0.999, right * 1.001] {
            let e = checkdraw::drawable(&with(&good, to, &says.to_le_bytes())).unwrap_err();
            assert!(e.contains("a picture covers"), "{e}");
        }
    }

    #[test]
    fn a_table_that_leaves_a_part_out_is_refused() {
        let good = checked(&floors()).unwrap().0;
        let bad =
            |to: usize, bytes: &[u8]| checkdraw::drawable(&with(&good, to, bytes)).unwrap_err();
        assert!(bad(16 + 0xB0, &[0; 8]).contains("would show them blurred"));
        assert!(bad(16 + 0xB8, &[2]).contains("a table for pictures of kind 2"));
        let table = at(&good, 16 + 0xB0);
        let half = |to: usize| u16::from_le_bytes([good[to], good[to + 1]]);
        let list = |i: usize| at(&good, table + 0x10 * i);
        for i in 0..5 {
            // One entry less, or room for less.
            for to in [8, 10] {
                let to = table + 0x10 * i + to;
                let less = (half(to) - 1).to_le_bytes();
                assert!(bad(to, &less).contains("instead of"));
            }
            assert!(bad(table + 0x10 * i, &[0; 8]).contains("no piece of the file"));
        }
        // The part that comes after, or none.
        for to in [list(1), list(2), list(2) + 2, list(3), list(3) + 6] {
            let other = (half(to) ^ 1).to_le_bytes();
            assert!(bad(to, &other).contains("counts its parts in another way"));
        }
        assert!(bad(table + 0x58, &[1]).contains("not known here"));
        // No size, or that of a picture twice as large.
        for part in 0..2 {
            for size in [0f32, 2.88, f32::NAN] {
                let to = list(0) + 16 * part;
                assert!(bad(to, &size.to_le_bytes()).contains("a picture covers"));
            }
            // A place in the pictures that no vertex has.
            let to = list(0) + 16 * part + 8;
            assert!(bad(to, &1f32.to_le_bytes()).contains("it covers 0.0000"));
        }
        // A box that is too small, turned, or already written to.
        let own = list(4) + TABLE_BOX;
        for (to, v) in [(0, 0f32), (0x10, 2.), (0x20, 0.), (0x34, 0.9), (0x44, 1.)] {
            let e = bad(own + to, &v.to_le_bytes());
            assert!(e.contains("the box of part 1"), "{e}");
        }
        for to in [0xC, 0x1C] {
            assert!(bad(own + to, &[1]).contains("the box of part 1"));
        }
    }

    /// The game refused a floor with the white of the pillar on 23 December
    /// 2026: that has a third place in the pictures. We do not know what it is
    /// for and write one value there, but the table had a number for it. A third
    /// or fourth place that is not the same everywhere is never written, and the
    /// check refuses a file that has one.
    #[test]
    fn a_place_that_is_the_same_everywhere_has_no_picture() {
        for (effect, _, elements) in LAYOUTS {
            let mut whole = floors();
            whole.materials = vec![laid_out(effect); 2];
            let drawn = checked(&whole).map_err(|e| format!("{effect:08X}: {e}"));
            let second = elements.iter().any(|e| e[0] == 29);
            for own in drawn.unwrap().1.covered {
                assert!((own[0] - 1.44).abs() < 0.01, "{effect:08X}: {own:?}");
                let wanted = [own[0], if second { own[0] } else { 0. }, 0., 0.];
                assert_eq!(own, wanted, "{effect:08X}");
            }
        }
        // A number for it is refused, and so is a file that uses it.
        let mut whole = slab();
        whole.materials = vec![laid_out(0x77D8_AB27)];
        let good = checked(&whole).unwrap().0;
        let bad =
            |to: usize, bytes: &[u8]| checkdraw::drawable(&with(&good, to, bytes)).unwrap_err();
        let third = at(&good, at(&good, 16 + 0xB0)) + 8;
        let e = bad(third, &1f32.to_le_bytes());
        assert!(e.contains("covers 1 m2, it covers 0.0000"), "{e}");
        let [_, format, data, ..] = places(&good);
        let run = format + 4 * 30;
        let run = data + u32::from_le_bytes(good[run..run + 4].try_into().unwrap()) as usize;
        let e = bad(run + 4 * 5, &[31]);
        assert!(e.contains("element 30 is not the same everywhere"), "{e}");
    }

    /// A part with nothing but colour has a place in the table all the same,
    /// or those behind it would get the numbers of others.
    #[test]
    fn a_part_without_a_picture_keeps_its_place_in_the_table() {
        let mut whole = floors();
        for v in &mut whole.parts[0].0.vertices {
            v.texture = [0.; 2];
        }
        let e = checked(&whole).unwrap_err();
        assert!(e.contains("lie nowhere in its picture"), "{e}");
        whole.materials[0].textures = vec![(PALETTE, 0)];
        let drawn = checked(&whole).unwrap().1;
        assert_eq!(drawn.covered[0], [0.; 4]);
        assert!((drawn.covered[1][0] - 1.44).abs() < 1e-3);
        // And with places that no picture uses.
        whole.parts[0] = floors().parts[0].clone();
        assert!(checked(&whole).unwrap().1.covered[0][0] > 1.4);
    }

    /// The game stopped at the first file without them, on 22 December 2026.
    #[test]
    fn a_buffer_without_a_place_for_its_view_is_refused() {
        for whole in [slab(), floors()] {
            let good = checked(&whole).unwrap().0;
            let model = at(&good, at(&good, at(&good, 16 + 0x50)));
            let mut views = Vec::new();
            for n in 0..whole.parts.len() {
                let part = at(&good, at(&good, model + 8) + 8 * n);
                views.push(at(&good, part + 8) + 0x28);
                views.push(at(&good, at(&good, part + 0x40)) + 0x28);
            }
            let mut rooms: Vec<_> = views.iter().map(|&v| at(&good, v)).collect();
            assert!(
                rooms
                    .iter()
                    .all(|&r| r % 16 == 0 && good[r..r + VIEW] == [0; VIEW])
            );
            rooms.sort_unstable();
            assert!(rooms.windows(2).all(|r| r[1] - r[0] >= VIEW));
            for &v in &views {
                let bad = |bytes: &[u8]| {
                    let bad = with(&good, v, bytes);
                    checkdraw::drawable(&bad).unwrap_err()
                };
                assert!(bad(&[0; 8]).contains("the title stops at 4EE06A4"));
                // Room for the graphics card, which the title does not write.
                assert!(bad(&0x6000_0000u64.to_le_bytes()).contains("view"));
                assert!(checkdraw::drawable(&with(&good, at(&good, v) + 0x11, &[1])).is_err());
            }
            // Two buffers with the same place.
            let first = good[views[0]..views[0] + 8].to_vec();
            assert!(checkdraw::drawable(&with(&good, views[1], &first)).is_err());
        }
    }

    /// Every byte of what a graphics program goes by, once.
    #[test]
    fn a_changed_byte_in_the_lists_never_goes_unnoticed() {
        let whole = slab();
        let good = checked(&whole).unwrap().0;
        let [head, format, data, counts, list] = places(&good);
        let quiet = |from: usize, len: usize| -> Vec<usize> {
            (from..from + len)
                .filter(|&i| {
                    let bad = with(&good, i, &[good[i] ^ 0x40]);
                    let marks = Marks::default();
                    checkdraw::drawable(&bad).is_ok_and(|d| compare(&whole, marks, &d).is_ok())
                })
                .map(|i| i - from)
                .collect()
        };
        assert_eq!(quiet(counts, 8), []);
        assert_eq!(quiet(format, FORMAT), []);
        // The buffer: only what is taken from the stock model.
        assert_eq!(quiet(head + 8, 8), [5, 6, 7]);
        // The list: a ball that got larger or moved a little.
        let lists = quiet(list, LIST + LIST_GROUP + 4 * 12 + 2 * 24);
        assert!(lists.iter().all(|i| (14..24).contains(i)), "{lists:?}");
        // The head: five words, then those of the stock model, then the frame
        // and the repeat, which nothing uses here.
        let heads = quiet(data, HEAD);
        assert!(!heads.iter().any(|&i| i < 20 && i % 4 != 0), "{heads:?}");
        assert!(!heads.contains(&ORDER) && !heads.contains(&(SCALE + 3)));
    }
}
