//! Turns the solid parts of a drawn house into the shapes of its own models:
//! for each floor one mesh for every look, and the boxes which stop the
//! player. Pure numbers, no game calls.
//!
//! The parts may touch, overlap and stand inside each other. Only what can be
//! seen from outside of all of them becomes a face. Everything is in metres in
//! the house's own frame until the last step, which moves each floor to its
//! own origin.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

use super::draw::{Material, Whole};
pub use super::draw::{Model, Vertex};
pub use sample::sample;

/// A house for tests, also for one in the game.
#[path = "shopmodelsample.rs"]
mod sample;

/// Part of the key of a house. Count it up when the same parts give another
/// shape than before.
const VERSION: u32 = 2;
/// All corners lie on whole steps of 0.1 mm. So corners which belong together
/// are the same numbers, and no rounding opens a gap.
pub const STEP: f64 = 1e-4;
/// Edges nearer to each other than this become one, at the lower of them: 2 mm.
pub const JOIN: i32 = 20;
/// Corners from the cuts of a tilted part are the same if they are nearer to
/// each other than this: 0.3 mm. An edge takes them in if they lie this far
/// beside it, and a step more, so that it also takes in a moved one.
const SAME: i32 = 3;
/// No triangle is thinner than this: 1 mm.
const LEAST: f64 = 10.;
/// How far an obstacle stays behind every upright face: 2 mm.
const FREE: i32 = 20;
/// Boxes which stop the player overlap by this at least where they meet: 1 cm.
const LAP: i32 = 100;
/// The origins lie on an eighth of a metre, which an f32 holds exactly.
const ORIGIN: i32 = 1250;
/// How far from a wall the place of a `Joint` may lie: 2 cm.
const REACH: f64 = 200.;
/// No house is larger, in steps from its middle: 200 m.
const FAR: f64 = 2e6;
/// Corners of one mesh.
const MOST: usize = 65_535;
/// More corners around one face than this, and it is cut in two.
const AROUND: usize = 40;

/// The materials, by the stock models they come from. New ones go at the end:
/// their number is part of the key of a house.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Look {
    /// `prop_am_bk04_marble_03a_1m186x3`
    Pale,
    /// `prop_am_bk04_stonepanel_08a_1_186x3m`
    Grey,
    /// `prop_am_bk04_wood_01a`
    Walnut,
    /// `prop_am_gate_res_57a`
    Timber,
    /// `prop_am_drywall_sheet_01a`
    Plaster,
    /// The smooth cloth of `prop_am_blinds_roller_01a`, for ceilings. Matte.
    Cloth,
    /// White veined marble, `prop_am_ld_mission_ds13_marble_01a`.
    Veined,
    /// The plain white of `mint_rt_pillar_low_01a`.
    White,
}

impl Look {
    pub const ALL: [Self; 8] = [
        Self::Pale,
        Self::Grey,
        Self::Walnut,
        Self::Timber,
        Self::Plaster,
        Self::Cloth,
        Self::Veined,
        Self::White,
    ];

    /// What one picture covers at natural size: across, then up. It is the
    /// size of the stock model. That a model shows its picture just once is
    /// NOT MEASURED YET, and neither is which part of it the cloth shows.
    pub fn size(self) -> [f32; 2] {
        match self {
            Self::Pale => [1.1855, 2.9497],
            Self::Grey => [1.1850, 2.9502],
            Self::Walnut => [1.2500, 2.9502],
            Self::Timber => [5.5691, 1.6006],
            Self::Plaster => [1.2216, 2.4404],
            Self::Cloth => [5.3623, 2.6025],
            Self::Veined => [0.9946, 0.5527],
            Self::White => [0.2622, 3.6016],
        }
    }
}

/// What one side of a part shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub look: Look,
    /// Scale of the picture, as the scale of a leaf today.
    pub k: f32,
    /// The picture stands upright on a wall, and its height runs along Y on a
    /// floor or ceiling. Turned, its height runs level, and along X. On a
    /// tilted part these are its own X, Y and Z: turned, boards follow the
    /// slope on its sides, and not turned on its upper and lower face.
    pub turned: bool,
}

impl Skin {
    /// For a side without a look of its own, such as the end of a wall. It
    /// gets that of the wall beside it in the same plane, so that no strip
    /// shows at the corner of a house. If there is none, as in a doorway, it
    /// gets that of the largest side of its own part.
    pub const BESIDE: Self = Self {
        look: Look::White,
        k: 0.,
        turned: false,
    };

    /// The same order in a house and in its mirror image.
    fn order(self) -> (Look, u32, bool) {
        (self.look, self.k.to_bits(), self.turned)
    }
}

/// Where two pictures shall meet, such as at a corner or beside a door. The
/// others on that wall follow from there.
///
/// Without one the joints lie as a tiler lays them: no joint on what one
/// picture covers. On a longer wall they are the same from both ends, and the
/// pieces at the ends as wide as can be. Upwards the pictures begin at the
/// lower edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    /// A place in the house on the visible face, up to 2 cm off. Best in the
    /// middle of its height, away from the floor and the ceiling.
    pub at: [f32; 3],
    /// The axis of the house on which this place counts: 0 or 1 for an upright
    /// joint, 2 for a level one.
    pub axis: usize,
}

/// One solid part of the house: a box, as a rule square to the house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub middle: [f32; 3],
    pub half: [f32; 3],
    /// Where its own X, Y and Z point: unit vectors, square to each other and
    /// right-handed. `SQUARE` for all but a slope.
    pub axes: [[f32; 3]; 3],
    /// Its sides -X, +X, -Y, +Y, -Z, +Z in its own axes. None is never drawn.
    /// For `Skin::BESIDE` the look is found.
    pub skins: [Option<Skin>; 6],
    /// The player cannot walk through it.
    pub stops: bool,
    /// It can be seen. Only such a part hides the faces of others.
    pub drawn: bool,
    /// Its storey, from 0. The model of that storey gets its faces.
    pub floor: usize,
}

pub const SQUARE: [[f32; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

impl Solid {
    /// A part between two corners, drawn and in the player's way.
    pub fn between(floor: usize, lo: [f32; 3], hi: [f32; 3], skins: [Option<Skin>; 6]) -> Self {
        Self {
            middle: std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5),
            half: std::array::from_fn(|i| (hi[i] - lo[i]) * 0.5),
            axes: SQUARE,
            skins,
            stops: true,
            drawn: true,
            floor,
        }
    }
}

/// A box which stops the player, by its middle from the origin of its floor.
/// Its axes are `SQUARE` but for a tilted part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub middle: [f32; 3],
    pub half: [f32; 3],
    pub axes: [[f32; 3]; 3],
}

/// One storey. All its numbers but the origin are from its origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Storey {
    pub floor: usize,
    /// Middle of the storey in the house. The object goes there.
    pub origin: [f32; 3],
    /// Around all meshes and obstacles.
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Each with the box above as its own. A look comes twice only if one mesh
    /// would get too many corners.
    pub meshes: Vec<(Look, Model)>,
    pub obstacles: Vec<Obstacle>,
}

impl Storey {
    /// This floor as the writer of the file takes it, with those of the
    /// materials which it uses. The title's list has only upright boxes, so a
    /// tilted one is refused: made upright it would stop the player where
    /// nothing is, and left out it would let them through.
    pub(super) fn whole(&self, materials: &[(Look, Material)]) -> Result<Whole, String> {
        let mut own: Vec<Look> = Vec::new();
        let mut out = Whole {
            parts: Vec::new(),
            materials: Vec::new(),
            solids: Vec::new(),
        };
        for (look, model) in &self.meshes {
            let number = own.iter().position(|l| l == look).unwrap_or(own.len());
            if number == own.len() {
                let found = materials.iter().find(|m| m.0 == *look);
                let none = || format!("floor {}: no material for {look:?}", self.floor);
                out.materials.push(found.ok_or_else(none)?.1.clone());
                own.push(*look);
            }
            out.parts.push((model.clone(), number));
        }
        for (n, o) in self.obstacles.iter().enumerate() {
            if o.axes != SQUARE {
                return Err(format!(
                    "floor {}: box {n} at {:.2?} is tilted, and the file takes only upright ones",
                    self.floor, o.middle
                ));
            }
            let end = |sign: f32| std::array::from_fn(|i| o.middle[i] + sign * o.half[i]);
            out.solids.push([end(-1.), end(1.)]);
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct House {
    /// From the parts, the joints, the switch and `VERSION`: another design,
    /// another key.
    pub key: u64,
    /// The numbers of the joints which lie on no visible wall.
    pub lost: Vec<usize>,
    /// In order, and only those which have a part.
    pub storeys: Vec<Storey>,
}

type Point = [i32; 3];
type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

fn unit(a: V3) -> V3 {
    let long = dot(a, a).sqrt();
    a.map(|v| v / long)
}

fn real(p: Point) -> V3 {
    p.map(f64::from)
}

fn whole(p: V3) -> Point {
    p.map(|v| v.round() as i32)
}

/// A part square to the house, in steps. They stay in the order of the list:
/// where two faces lie in one plane, the earlier part wins.
struct Part {
    /// Its number in the list.
    index: usize,
    lo: Point,
    hi: Point,
    skins: [Option<Skin>; 6],
    drawn: bool,
    stops: bool,
    floor: usize,
}

/// A tilted part, in steps along its own axes.
struct Slope {
    index: usize,
    axes: [V3; 3],
    lo: V3,
    hi: V3,
    skins: [Option<Skin>; 6],
    drawn: bool,
    stops: bool,
    floor: usize,
}

/// The six planes of a drawn part: normal, and distance along it.
struct Hull {
    planes: [(V3, f64); 6],
    skins: [Option<Skin>; 6],
    /// The box around it.
    lo: V3,
    hi: V3,
}

impl Slope {
    fn corner(&self, high: [bool; 3]) -> V3 {
        let own: V3 = std::array::from_fn(|j| if high[j] { self.hi[j] } else { self.lo[j] });
        std::array::from_fn(|i| (0..3).map(|j| self.axes[j][i] * own[j]).sum())
    }

    fn corners(&self) -> [V3; 8] {
        std::array::from_fn(|n| self.corner([n & 1 != 0, n & 2 != 0, n & 4 != 0]))
    }

    fn around(&self) -> [V3; 2] {
        let all = self.corners();
        [f64::min, f64::max]
            .map(|pick| std::array::from_fn(|i| all.iter().map(|c| c[i]).reduce(pick).unwrap()))
    }

    fn hull(&self) -> Hull {
        let [lo, hi] = self.around();
        Hull {
            planes: std::array::from_fn(|s| {
                let a = self.axes[s / 2];
                if s % 2 == 1 {
                    (a, self.hi[s / 2])
                } else {
                    (a.map(|v| -v), -self.lo[s / 2])
                }
            }),
            skins: self.skins,
            lo,
            hi,
        }
    }
}

impl Part {
    fn hull(&self) -> Hull {
        Hull {
            planes: std::array::from_fn(|s| {
                let mut n = [0.; 3];
                n[s / 2] = if s % 2 == 1 { 1. } else { -1. };
                let at = if s % 2 == 1 { self.hi } else { self.lo };
                (n, f64::from(at[s / 2]) * n[s / 2])
            }),
            skins: self.skins,
            lo: real(self.lo),
            hi: real(self.hi),
        }
    }
}

/// The edges along each axis, with at least `JOIN` between two of them.
struct Edges([Vec<i32>; 3]);

impl Edges {
    /// The edge for a number that was given to `sorted`: the last one below.
    fn below(&self, axis: usize, v: i32) -> i32 {
        let e = &self.0[axis];
        e[e.partition_point(|&e| e <= v).saturating_sub(1)]
    }

    fn nearest(&self, axis: usize, v: i32) -> i32 {
        let e = &self.0[axis];
        let i = e.partition_point(|&e| e <= v);
        let near = [i.wrapping_sub(1), i].into_iter().filter_map(|i| e.get(i));
        near.copied().min_by_key(|&e| (e - v).abs()).unwrap_or(v)
    }

    /// `more` as further edges, but none within `JOIN` of another.
    fn add(&mut self, axis: usize, mut more: Vec<i32>) {
        more.sort_unstable();
        let mut last = i32::MIN / 2;
        more.retain(|&v| {
            let new = v - last >= JOIN && (self.nearest(axis, v) - v).abs() >= JOIN;
            last = if new { v } else { last };
            new
        });
        self.0[axis].extend(more);
        self.0[axis].sort_unstable();
    }
}

fn sorted(mut v: Vec<i32>) -> Vec<i32> {
    v.sort_unstable();
    let mut out: Vec<i32> = Vec::new();
    for v in v {
        if out.last().is_none_or(|&l| v - l >= JOIN) {
            out.push(v);
        }
    }
    out
}

/// The parts in steps, with near edges made one.
fn measure(solids: &[Solid]) -> Result<(Vec<Part>, Vec<Slope>, Edges), String> {
    let mut parts = Vec::new();
    let mut slopes = Vec::new();
    for (index, s) in solids.iter().enumerate() {
        let bad = |what: &str| Err(format!("part {index}: {what}"));
        let numbers = s.middle.iter().chain(&s.half).chain(s.axes.as_flattened());
        if !numbers.clone().all(|v| v.is_finite()) {
            return bad("a number is missing");
        }
        if !s.drawn && !s.stops {
            continue;
        }
        if s.half.iter().any(|&h| h <= 0.) {
            return bad("it has no size");
        }
        let axes = s.axes.map(|a| a.map(f64::from));
        let turned = cross(axes[0], axes[1]);
        let off = |a: V3, b: V3| (0..3).any(|i| (a[i] - b[i]).abs() > 1e-3);
        if (0..3).any(|i| {
            (dot(axes[i], axes[i]) - 1.).abs() > 1e-3
                || dot(axes[i], axes[(i + 1) % 3]).abs() > 1e-3
        }) || off(turned, axes[2])
        {
            return bad("its axes are not square to each other, or a mirror image");
        }
        if s.skins
            .iter()
            .flatten()
            .any(|s| *s != Skin::BESIDE && !(0.05..=100.).contains(&s.k))
        {
            return bad("the scale of a picture");
        }
        let middle = s.middle.map(|v| f64::from(v) / STEP);
        let half = s.half.map(|v| f64::from(v) / STEP);
        if (0..3).any(|i| middle[i].abs() + half.iter().sum::<f64>() > FAR) {
            return bad("too far away");
        }
        // Which axis of the house each own axis follows, if it is square: less
        // than half a millimetre off at its end.
        let along: [usize; 3] = std::array::from_fn(|j| {
            let a = axes[j].map(f64::abs);
            (0..3).fold(0, |m, i| if a[i] > a[m] { i } else { m })
        });
        let square = (0..3).all(|j| {
            let far = half[j].max(1e4);
            (0..3).all(|i| i == along[j] || axes[j][i].abs() * far < 5.)
        });
        if square {
            let (mut lo, mut hi, mut skins) = ([0; 3], [0; 3], [None; 6]);
            for j in 0..3 {
                let i = along[j];
                lo[i] = (middle[i] - half[j]).round() as i32;
                hi[i] = (middle[i] + half[j]).round() as i32;
                let flip = usize::from(axes[j][i] < 0.);
                for side in 0..2 {
                    skins[2 * i + (side ^ flip)] = s.skins[2 * j + side];
                }
            }
            if let Some(i) = (0..3).find(|&i| hi[i] - lo[i] < JOIN) {
                return bad(&format!("thinner than 2 mm along {}", ["X", "Y", "Z"][i]));
            }
            if s.stops && (0..2).any(|i| hi[i] - lo[i] < 3 * FREE) {
                return bad("too thin to stop the player");
            }
            parts.push(Part {
                index,
                lo,
                hi,
                skins,
                drawn: s.drawn,
                stops: s.stops,
                floor: s.floor,
            });
        } else {
            if half.iter().any(|&h| 2. * h < f64::from(JOIN)) {
                return bad("thinner than 2 mm");
            }
            // Exactly square to each other, which an f32 is not.
            let x = unit(axes[0]);
            let z = unit(cross(x, axes[1]));
            let axes = [x, cross(z, x), z];
            let own: V3 = std::array::from_fn(|j| dot(axes[j], middle));
            slopes.push(Slope {
                index,
                axes,
                lo: std::array::from_fn(|j| own[j] - half[j]),
                hi: std::array::from_fn(|j| own[j] + half[j]),
                skins: s.skins,
                drawn: s.drawn,
                stops: s.stops,
                floor: s.floor,
            });
        }
    }
    // A slope that is only turned around one axis has two sides square to it.
    let level = |a: V3| (0..3).find(|&i| a[i].abs() > 1. - 1e-9);
    let edges = Edges(std::array::from_fn(|i| {
        let mut v: Vec<i32> = parts.iter().flat_map(|p| [p.lo[i], p.hi[i]]).collect();
        for s in slopes.iter().filter(|s| s.drawn) {
            for j in (0..3).filter(|&j| level(s.axes[j]) == Some(i)) {
                let ends = [s.lo[j], s.hi[j]].map(|v| (v * s.axes[j][i]).round() as i32);
                v.extend(ends);
            }
        }
        sorted(v)
    }));
    for p in &mut parts {
        for i in 0..3 {
            (p.lo[i], p.hi[i]) = (edges.below(i, p.lo[i]), edges.below(i, p.hi[i]));
        }
    }
    for s in slopes.iter_mut().filter(|s| s.drawn) {
        for j in 0..3 {
            if let Some(i) = level(s.axes[j]) {
                let up = s.axes[j][i];
                for v in [&mut s.lo[j], &mut s.hi[j]] {
                    *v = f64::from(edges.below(i, (*v * up).round() as i32)) * up;
                }
            }
        }
    }
    name(&mut parts, &mut slopes)?;
    Ok((parts, slopes, edges))
}

/// Finds a look for every side which is `BESIDE`.
fn name(parts: &mut [Part], slopes: &mut [Slope]) -> Result<(), String> {
    let named = |s: Option<Skin>| s.filter(|&s| s != Skin::BESIDE);
    // The largest, and among equals always the same one.
    let first = |all: &mut dyn Iterator<Item = (f64, Skin)>| {
        let best = all.min_by(|a, b| {
            let equal = || a.1.order().cmp(&b.1.order());
            b.0.total_cmp(&a.0).then_with(equal)
        });
        best.map(|b| b.1)
    };
    let own = |skins: &[Option<Skin>; 6], size: V3| {
        let area = |side: usize| size[(side / 2 + 1) % 3] * size[(side / 2 + 2) % 3];
        first(&mut (0..6).filter_map(|n| Some((area(n), named(skins[n])?))))
    };
    let none = |index: usize| format!("part {index}: none of its sides has a look of its own");
    let mut found = Vec::new();
    for (n, p) in parts.iter().enumerate().filter(|(_, p)| p.drawn) {
        for side in (0..6).filter(|&i| p.skins[i] == Some(Skin::BESIDE)) {
            let axis = side / 2;
            let at = |q: &Part| if side % 2 == 1 { q.hi } else { q.lo }[axis];
            // Beside it for half of its height at least.
            let next = |q: &Part| {
                let along = 1 - axis;
                let high = q.hi[2].min(p.hi[2]) - q.lo[2].max(p.lo[2]);
                let touch = q.lo[along] <= p.hi[along] && q.hi[along] >= p.lo[along];
                let good = q.drawn && q.floor == p.floor && at(q) == at(p) && touch;
                let skin = named(q.skins[side])?;
                (good && 2 * high >= p.hi[2] - p.lo[2]).then_some((f64::from(high), skin))
            };
            let beside = (axis < 2).then(|| first(&mut parts.iter().filter_map(next)));
            let size = std::array::from_fn(|i| f64::from(p.hi[i] - p.lo[i]));
            let skin = beside.flatten().or_else(|| own(&p.skins, size));
            found.push((n, side, skin.ok_or_else(|| none(p.index))?));
        }
    }
    for (n, side, skin) in found {
        parts[n].skins[side] = Some(skin);
    }
    for s in slopes.iter_mut().filter(|s| s.drawn) {
        if s.skins.contains(&Some(Skin::BESIDE)) {
            let size = std::array::from_fn(|i| s.hi[i] - s.lo[i]);
            let skin = own(&s.skins, size).ok_or_else(|| none(s.index))?;
            for side in s.skins.iter_mut().flatten() {
                if *side == Skin::BESIDE {
                    *side = skin;
                }
            }
        }
    }
    Ok(())
}

/// A plane with drawn faces. Seen from outside `right` runs to the right and
/// `up` upwards: along Z on a side of a part, along Y above and below it.
#[derive(Clone, Copy)]
struct Plane {
    normal: V3,
    right: V3,
    up: V3,
    at: f64,
}

impl Plane {
    /// One side of a part with these axes.
    fn new(axes: &[V3; 3], side: usize, (normal, at): (V3, f64)) -> Self {
        let up = axes[if side / 2 == 2 { 1 } else { 2 }];
        Self {
            normal,
            right: cross(up, normal),
            up,
            at,
        }
    }

    /// Ways in which the picture grows, and how much of the house one covers.
    fn picture(&self, skin: Skin) -> [(V3, f64); 2] {
        let [across, high] = skin.look.size().map(|v| f64::from(v * skin.k) / STEP);
        if skin.turned {
            [(self.up, across), (self.right.map(|v| -v), high)]
        } else {
            [(self.right, across), (self.up, high)]
        }
    }

    fn flat(&self, p: Point) -> [f64; 2] {
        [dot(self.right, real(p)), dot(self.up, real(p))]
    }
}

/// A visible face without a hollow: its corners, counter-clockwise as seen
/// from outside.
#[derive(Clone)]
struct Piece {
    plane: usize,
    skin: Skin,
    floor: usize,
    /// Where picture 0 begins, in steps along the ways of the picture.
    start: [f64; 2],
    /// The picture it shows, if faces are cut there.
    sheet: Option<[f64; 2]>,
    corners: Vec<Point>,
}

/// Where a joint lies on a stretch from `lo` to `hi` with pictures of this
/// size, if nobody asks for one: see `Joint`.
fn tiled(lo: f64, hi: f64, size: f64, upwards: bool) -> f64 {
    let join = f64::from(JOIN);
    if hi - lo < size + join {
        // As from 0 of the house, so that the steps of a stair do not look all
        // the same. A joint in between goes to the nearer end.
        let last = (lo / size).floor() * size;
        let next = last + size;
        return if next > hi - join {
            last
        } else if next - lo < hi - next {
            lo
        } else {
            hi
        };
    }
    if upwards {
        return lo;
    }
    // What is left at both ends with a joint in the middle or a picture there.
    let rest = |half: f64| {
        let r = half.rem_euclid(size);
        if r < join { size } else { r }
    };
    let (middle, half) = ((lo + hi) / 2., (hi - lo) / 2.);
    if rest(half) >= rest(half - size / 2.) {
        middle
    } else {
        middle - size / 2.
    }
}

/// Lines between two pictures along `axis`, as they are and as edges.
fn joints(edges: &Edges, axis: usize, size: f64, start: f64, ends: [i32; 2]) -> Vec<(i32, f64)> {
    let [lo, hi] = ends.map(|v| (f64::from(v) - start) / size);
    let mut out = Vec::new();
    let mut n = lo.floor();
    while n <= hi.ceil() {
        out.push((edges.nearest(axis, (start + n * size).round() as i32), n));
        n += 1.;
    }
    out
}

/// What one sees of a plane in one stretch: cells which touch, look the same
/// and belong to the same floor. As a rule a wall between two corners.
struct Wall {
    plane: usize,
    /// The axis square to it, then those along the wall and up, or X and Y.
    axes: [usize; 3],
    at: i32,
    floor: usize,
    skin: Skin,
    /// The lines between its cells along both.
    lines: [Vec<i32>; 2],
    /// Which cells are its own, row by row.
    own: Vec<bool>,
    /// Where a joint lies along both, in steps.
    start: [f64; 2],
}

impl Wall {
    fn ends(&self, n: usize) -> [i32; 2] {
        let v = &self.lines[n];
        [v[0], v[v.len() - 1]]
    }

    /// How much one picture covers along both.
    fn size(&self, planes: &[Plane]) -> [f64; 2] {
        let [a, b] = planes[self.plane].picture(self.skin).map(|p| p.1);
        if self.skin.turned { [b, a] } else { [a, b] }
    }

    /// Places the pictures. Marks each joint that lies here.
    fn tile(&mut self, planes: &[Plane], wanted: &[Joint], met: &mut [bool]) {
        let size = self.size(planes);
        for n in 0..2 {
            let [lo, hi] = self.ends(n).map(f64::from);
            self.start[n] = tiled(lo, hi, size[n], self.axes[n + 1] == 2);
        }
        for (j, met) in wanted.iter().zip(met) {
            let at = j.at.map(|v| f64::from(v) / STEP);
            let here = (at[self.axes[0]] - f64::from(self.at)).abs() < REACH
                && (0..2).all(|n| {
                    let [lo, hi] = self.ends(n).map(f64::from);
                    (lo - REACH..=hi + REACH).contains(&at[self.axes[n + 1]])
                });
            if let Some(n) = (0..2).find(|&n| here && self.axes[n + 1] == j.axis) {
                self.start[n] = at[j.axis];
                *met = true;
            }
        }
    }
}

/// All that one sees of the square parts, each plane on its own: a grid of all
/// edges in it, the cells painted by the parts whose face lies there, then
/// cleared where a part stands in front.
fn walls(parts: &[Part], planes: &mut Vec<Plane>) -> Vec<Wall> {
    let mut out = Vec::new();
    let drawn: Vec<&Part> = parts.iter().filter(|p| p.drawn).collect();
    for side in 0..6 {
        let (axis, high) = (side / 2, side % 2 == 1);
        let mut groups: BTreeMap<i32, Vec<&Part>> = BTreeMap::new();
        for &p in drawn.iter().filter(|p| p.skins[side].is_some()) {
            let at = if high { p.hi } else { p.lo }[axis];
            groups.entry(at).or_default().push(p);
        }
        // Along the wall and up, or X and Y.
        let (s, t) = [(1, 2), (0, 2), (0, 1)][axis];
        for (at, own) in groups {
            let mut normal = [0.; 3];
            normal[axis] = if high { 1. } else { -1. };
            let square = SQUARE.map(|a| a.map(f64::from));
            let plane = Plane::new(&square, side, (normal, f64::from(at) * normal[axis]));
            let around = |i: usize| {
                let lo = own.iter().map(|p| p.lo[i]).min().unwrap_or(0);
                (lo, own.iter().map(|p| p.hi[i]).max().unwrap_or(0))
            };
            let (sides, ups) = (around(s), around(t));
            let front: Vec<&&Part> = drawn
                .iter()
                .filter(|p| {
                    (if high {
                        p.lo[axis] <= at && at < p.hi[axis]
                    } else {
                        p.lo[axis] < at && at <= p.hi[axis]
                    }) && p.lo[s] < sides.1
                        && p.hi[s] > sides.0
                        && p.lo[t] < ups.1
                        && p.hi[t] > ups.0
                })
                .collect();
            // Faces which look the same and belong to the same floor are one.
            let mut looks: Vec<(usize, Skin)> = Vec::new();
            let mut look_of = Vec::new();
            for p in &own {
                let Some(skin) = p.skins[side] else { continue };
                let n = looks.iter().position(|&l| l == (p.floor, skin));
                look_of.push(n.unwrap_or(looks.len()));
                if n.is_none() {
                    looks.push((p.floor, skin));
                }
            }
            let lines = |i: usize, (lo, hi): (i32, i32)| {
                let all = own.iter().chain(front.iter().copied());
                let mut v: Vec<i32> = all.flat_map(|p| [p.lo[i], p.hi[i]]).collect();
                v.retain(|v| (lo..=hi).contains(v));
                v.sort_unstable();
                v.dedup();
                v
            };
            let (us, vs) = (lines(s, sides), lines(t, ups));
            let wide = us.len() - 1;
            let mut grid = vec![usize::MAX; wide * (vs.len() - 1)];
            let mut paint = |p: &Part, with: usize| {
                let from = |v: &[i32], at: i32| v.partition_point(|&v| v < at).min(v.len() - 1);
                for j in from(&vs, p.lo[t])..from(&vs, p.hi[t]) {
                    grid[j * wide..][from(&us, p.lo[s])..from(&us, p.hi[s])].fill(with);
                }
            };
            for (p, look) in own.iter().zip(&look_of).rev() {
                paint(p, *look);
            }
            for p in front {
                paint(p, usize::MAX);
            }
            let id = planes.len();
            planes.push(plane);
            for first in 0..grid.len() {
                let look = grid[first];
                if look == usize::MAX {
                    continue;
                }
                // All cells which hang together with this one. They are taken
                // out of the grid.
                grid[first] = usize::MAX;
                let (mut cells, mut next) = (vec![first], 0);
                let [mut lo, mut hi] = [[first % wide, first / wide]; 2];
                while next < cells.len() {
                    let c = cells[next];
                    next += 1;
                    let at = [c % wide, c / wide];
                    for i in 0..2 {
                        (lo[i], hi[i]) = (lo[i].min(at[i]), hi[i].max(at[i]));
                    }
                    let beside = [
                        (at[0] > 0).then(|| c - 1),
                        (at[0] + 1 < wide).then_some(c + 1),
                        c.checked_sub(wide),
                        Some(c + wide),
                    ];
                    for c in beside.into_iter().flatten() {
                        if grid.get(c) == Some(&look) {
                            grid[c] = usize::MAX;
                            cells.push(c);
                        }
                    }
                }
                let row = hi[0] + 1 - lo[0];
                let mut own = vec![false; row * (hi[1] + 1 - lo[1])];
                for c in cells {
                    own[(c / wide - lo[1]) * row + c % wide - lo[0]] = true;
                }
                let (floor, skin) = looks[look];
                out.push(Wall {
                    plane: id,
                    axes: [axis, s, t],
                    at,
                    floor,
                    skin,
                    lines: [
                        us[lo[0]..=hi[0] + 1].to_vec(),
                        vs[lo[1]..=hi[1] + 1].to_vec(),
                    ],
                    own,
                    start: [0.; 2],
                });
            }
        }
    }
    out
}

/// The faces of the walls, with `sheets` cut where a picture ends.
fn faces(walls: &[Wall], planes: &[Plane], edges: &Edges, sheets: bool) -> Vec<Piece> {
    let mut out = Vec::new();
    for w in walls {
        let [axis, s, t] = w.axes;
        let plane = &planes[w.plane];
        let size = w.size(planes);
        let cuts: [Vec<(i32, f64)>; 2] = std::array::from_fn(|n| {
            if sheets {
                joints(edges, w.axes[n + 1], size[n], w.start[n], w.ends(n))
            } else {
                Vec::new()
            }
        });
        let lines: [Vec<i32>; 2] = std::array::from_fn(|n| {
            let [lo, hi] = w.ends(n);
            let inside = cuts[n].iter().map(|c| c.0);
            let inside = inside.filter(|v| (lo..hi).contains(v));
            let mut v: Vec<i32> = inside.chain(w.lines[n].iter().copied()).collect();
            v.sort_unstable();
            v.dedup();
            v
        });
        // For each step between two lines the cell of the wall and the number
        // of the picture.
        let steps: [Vec<(usize, f64)>; 2] = std::array::from_fn(|n| {
            let of = |&v: &i32| {
                let picture = cuts[n].iter().rev().find(|c| c.0 <= v);
                let cell = w.lines[n].partition_point(|&l| l <= v) - 1;
                (cell, picture.map_or(0., |c| c.1))
            };
            lines[n].iter().map(of).collect()
        });
        let wide = w.lines[0].len() - 1;
        let cell = |i: usize, j: usize| {
            let ((x, m), (y, n)) = (steps[0][i], steps[1][j]);
            w.own[y * wide + x].then_some([m, n])
        };
        // From steps along the house to steps along the picture.
        let ways = plane.picture(w.skin).map(|(way, _)| {
            let n = usize::from(way[s] == 0.);
            (n, way[[s, t][n]])
        });
        let start = ways.map(|(n, sign)| sign * w.start[n]);
        let [us, vs] = &lines;
        for ([a, b], numbers) in rectangles(us.len() - 1, vs.len() - 1, cell) {
            let mut corners = [[us[a[0]], vs[a[1]]], [us[b[0]], vs[a[1]]]].to_vec();
            corners.extend([[us[b[0]], vs[b[1]]], [us[a[0]], vs[b[1]]]]);
            if plane.right[s] < 0. {
                corners.reverse();
            }
            let sheet = ways.map(|(n, sign)| {
                if sign > 0. {
                    numbers[n]
                } else {
                    -numbers[n] - 1.
                }
            });
            let point = |c: [i32; 2]| {
                let mut p = [0; 3];
                (p[axis], p[s], p[t]) = (w.at, c[0], c[1]);
                p
            };
            out.push(Piece {
                plane: w.plane,
                skin: w.skin,
                floor: w.floor,
                start,
                sheet: sheets.then_some(sheet),
                corners: corners.into_iter().map(point).collect(),
            });
        }
    }
    out
}

/// Few rectangles over all equal cells: from each free cell as far along as it
/// goes and then up, or first up and then along, whichever takes fewer.
fn rectangles<T: PartialEq + Copy>(
    wide: usize,
    tall: usize,
    cell: impl Fn(usize, usize) -> Option<T>,
) -> Vec<([[usize; 2]; 2], T)> {
    let run = |up_first: bool| {
        let mut out = Vec::new();
        let mut taken = vec![false; wide * tall];
        for j in 0..tall {
            for i in 0..wide {
                let Some(look) = cell(i, j).filter(|_| !taken[j * wide + i]) else {
                    continue;
                };
                let free = |taken: &[bool], a: [usize; 2], b: [usize; 2]| {
                    b[0] <= wide
                        && b[1] <= tall
                        && (a[1]..b[1]).all(|j| {
                            (a[0]..b[0]).all(|i| !taken[j * wide + i] && cell(i, j) == Some(look))
                        })
                };
                let mut to = [i + 1, j + 1];
                for way in if up_first { [1, 0] } else { [0, 1] } {
                    loop {
                        let (mut a, mut b) = ([i, j], to);
                        a[way] = to[way];
                        b[way] += 1;
                        if !free(&taken, a, b) {
                            break;
                        }
                        to = b;
                    }
                }
                for j in j..to[1] {
                    taken[j * wide..][i..to[0]].fill(true);
                }
                out.push(([[i, j], to], look));
            }
        }
        out
    };
    let (a, b) = (run(false), run(true));
    if b.len() < a.len() { b } else { a }
}

/// The part of a face on each side of a plane: below `at` along `way`, above.
fn split(face: &[V3], way: V3, at: f64) -> [Vec<V3>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    for (i, &p) in face.iter().enumerate() {
        let q = face[(i + 1) % face.len()];
        let (a, b) = (dot(way, p) - at, dot(way, q) - at);
        // Within a hundredth of a step a corner lies on the line.
        let side = |v: f64| if v.abs() < 0.01 { 0 } else { v.signum() as i32 };
        let (sa, sb) = (side(a), side(b));
        if sa <= 0 {
            out[0].push(p);
        }
        if sa >= 0 {
            out[1].push(p);
        }
        if sa * sb < 0 {
            // From the same end for both neighbours of an edge.
            let (from, to, a, b) = if p < q { (p, q, a, b) } else { (q, p, b, a) };
            let cut = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * (a / (a - b)));
            out.iter_mut().for_each(|o| o.push(cut));
        }
    }
    out.map(|o| if o.len() < 3 { Vec::new() } else { o })
}

/// Twice the area over the longest way across: below `LEAST` it is a line.
fn thickness(face: &[V3], normal: V3) -> f64 {
    let mut area = 0.;
    let mut long = 1e-9f64;
    for (i, &p) in face.iter().enumerate() {
        area += dot(cross(p, face[(i + 1) % face.len()]), normal);
        for q in &face[..i] {
            let d: V3 = std::array::from_fn(|i| p[i] - q[i]);
            long = long.max(dot(d, d).sqrt());
        }
    }
    area / long
}

/// What is left of a face, in convex pieces, after a part has covered it. If
/// that part has a face in the same plane, `wins` says which of both stays.
fn uncovered(faces: Vec<Vec<V3>>, plane: &Plane, by: &Hull, wins: bool) -> Vec<Vec<V3>> {
    // A part covers what lies right in front of the plane inside of it.
    let mut sides = Vec::new();
    for (s, &(n, at)) in by.planes.iter().enumerate() {
        let along = dot(n, plane.normal);
        if along > 1. - 1e-6 {
            let same = (at - plane.at).abs() < LEAST;
            if !(if same {
                wins && by.skins[s].is_some()
            } else {
                plane.at < at
            }) {
                return faces;
            }
        } else if along < 1e-6 - 1. {
            if -plane.at > at + LEAST {
                return faces;
            }
        } else {
            sides.push((n, at));
        }
    }
    let mut out = Vec::new();
    for face in faces {
        // Mostly a face lies beside the part.
        let beside = |&(n, at): &(V3, f64)| face.iter().all(|&p| dot(n, p) > at - 0.01);
        if sides.iter().any(beside) {
            out.push(face);
            continue;
        }
        let covered = sides.iter().fold(face.clone(), |f, &(n, at)| {
            let [inside, _] = split(&f, n, at);
            inside
        });
        if covered.is_empty() || thickness(&covered, plane.normal) < 1. {
            out.push(face);
            continue;
        }
        let mut rest = face;
        for &(n, at) in &sides {
            let [inside, outside] = split(&rest, n, at);
            if !outside.is_empty() && thickness(&outside, plane.normal) > 0.1 {
                out.push(outside);
            }
            rest = inside;
        }
    }
    out
}

/// Corners which came out of a cut. One that lies within `SAME` of another is
/// the same.
#[derive(Default)]
struct Weld {
    corners: HashMap<Point, Vec<Point>>,
    /// Where each corner went. The same one comes again from the neighbour, a
    /// rounding apart, and has to go to the same place although there may be a
    /// nearer one by then.
    moved: HashMap<Point, Vec<[Point; 2]>>,
}

impl Weld {
    /// Corners are looked up in boxes this wide.
    const WIDE: i32 = 64;

    fn keep(&mut self, p: Point) {
        let cell = p.map(|v| v.div_euclid(Self::WIDE));
        let own = self.corners.entry(cell).or_default();
        if !own.contains(&p) {
            own.push(p);
        }
    }

    fn near(&mut self, p: Point) -> Point {
        let far = |q: Point| -> i32 { (0..3).map(|i| (p[i] - q[i]).pow(2)).sum() };
        let [lo, hi] = [-SAME, SAME].map(|by| p.map(|v| (v + by).div_euclid(Self::WIDE)));
        let mut around = Vec::new();
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                around.extend((lo[2]..=hi[2]).map(|z| [x, y, z]));
            }
        }
        let moved = around.iter().filter_map(|c| self.moved.get(c)).flatten();
        if let Some([_, to]) = moved.min_by_key(|m| far(m[0])).filter(|m| far(m[0]) <= 12) {
            return *to;
        }
        let there = around.iter().filter_map(|c| self.corners.get(c)).flatten();
        let best = there.copied().min_by_key(|&q| (far(q), q));
        let to = best.filter(|&q| far(q) < SAME * SAME).unwrap_or(p);
        self.keep(to);
        let cell = p.map(|v| v.div_euclid(Self::WIDE));
        self.moved.entry(cell).or_default().push([p, to]);
        to
    }
}

/// Faces cut into strips, each with the number of its picture along `way`.
/// Picture 0 begins at `start`.
fn strips(faces: Vec<Vec<V3>>, (way, size): (V3, f64), start: f64) -> Vec<(f64, Vec<V3>)> {
    let mut out = Vec::new();
    for mut face in faces {
        let ends = |f: &[V3], pick: fn(f64, f64) -> f64| {
            f.iter().map(|&p| dot(way, p)).reduce(pick).unwrap_or(0.)
        };
        // No strip narrower than a joint.
        let least = f64::from(JOIN);
        let mut n = ((ends(&face, f64::min) - start + least) / size).floor();
        while ends(&face, f64::max) > start + (n + 1.) * size + least {
            let [below, above] = split(&face, way, start + (n + 1.) * size);
            out.push((n, below));
            face = above;
            n += 1.;
        }
        out.push((n, face));
    }
    out.retain(|(_, f)| !f.is_empty());
    out
}

/// The faces of tilted parts, and what these cover of the others. Where the
/// face of a square part and of a tilted one lie in one plane, the first stays.
fn tilt(
    parts: &[Part],
    slopes: &[Slope],
    sheets: bool,
    planes: &mut Vec<Plane>,
    pieces: Vec<Piece>,
) -> (Vec<Piece>, Vec<Point>) {
    let square: Vec<Hull> = parts.iter().filter(|p| p.drawn).map(Part::hull).collect();
    let tilted: Vec<Hull> = slopes.iter().filter(|s| s.drawn).map(Slope::hull).collect();
    let near = |face: &[V3], h: &Hull| {
        (0..3).all(|i| {
            face.iter().any(|p| p[i] > h.lo[i] - LEAST)
                && face.iter().any(|p| p[i] < h.hi[i] + LEAST)
        })
    };
    let mut weld = Weld::default();
    for p in &pieces {
        p.corners.iter().for_each(|&c| weld.keep(c));
    }
    let mut kept = Vec::new();
    let mut cut: Vec<(Piece, Vec<Vec<V3>>)> = Vec::new();
    for p in pieces {
        let face: Vec<V3> = p.corners.iter().map(|&c| real(c)).collect();
        let mut left = vec![face.clone()];
        for h in tilted.iter().filter(|h| near(&face, h)) {
            left = uncovered(left, &planes[p.plane], h, false);
        }
        if left.len() == 1 && left[0] == face {
            kept.push(p);
        } else {
            cut.push((p, left));
        }
    }
    for (n, s) in slopes.iter().filter(|s| s.drawn).enumerate() {
        for side in 0..6 {
            let Some(skin) = s.skins[side] else { continue };
            let plane = Plane::new(&s.axes, side, tilted[n].planes[side]);
            let (j, k) = ((side / 2 + 1) % 3, (side / 2 + 2) % 3);
            let mut face: Vec<V3> = [(false, false), (true, false), (true, true), (false, true)]
                .map(|(a, b)| {
                    let mut high = [side % 2 == 1; 3];
                    (high[j], high[k]) = (a, b);
                    s.corner(high)
                })
                .to_vec();
            if side % 2 == 0 {
                face.reverse();
            }
            let whole = face.clone();
            let mut left = vec![face];
            let others = square.iter().map(|h| (h, true));
            for (h, wins) in others.chain(tilted.iter().enumerate().map(|(m, h)| (h, m < n))) {
                if !std::ptr::eq(h, &tilted[n]) && near(&whole, h) {
                    left = uncovered(left, &plane, h, wins);
                }
            }
            let id = planes.len();
            planes.push(plane);
            let ways = plane.picture(skin);
            let start = ways.map(|(way, size)| {
                let [lo, hi] = [f64::min, f64::max].map(|pick| {
                    let along = whole.iter().map(|&p| dot(way, p));
                    along.reduce(pick).unwrap_or(0.)
                });
                tiled(lo, hi, size, false)
            });
            let piece = |sheet| Piece {
                plane: id,
                skin,
                floor: s.floor,
                start,
                sheet,
                corners: Vec::new(),
            };
            if !sheets {
                cut.push((piece(None), left));
                continue;
            }
            for (m, f) in strips(left, ways[0], start[0]) {
                for (n, f) in strips(vec![f], ways[1], start[1]) {
                    cut.push((piece(Some([m, n])), vec![f]));
                }
            }
        }
    }
    let mut loose = Vec::new();
    for (p, left) in cut {
        for face in left {
            let mut corners: Vec<Point> = face.iter().map(|&c| weld.near(whole(c))).collect();
            corners.dedup();
            if corners.len() > 1 && corners[0] == corners[corners.len() - 1] {
                corners.pop();
            }
            loose.extend(&corners);
            if corners.len() > 2 {
                let mut p = p.clone();
                p.corners = corners;
                kept.push(p);
            }
        }
    }
    loose.sort_unstable();
    loose.dedup();
    (kept, loose)
}

/// All corners, by the lines along the axes on which they lie.
#[derive(Default)]
struct Corners {
    lines: HashMap<(usize, i32, i32), Vec<i32>>,
    /// Those from cuts by tilted planes. They may lie a hair beside an edge.
    loose: Sorted,
    /// All of them, if there is a loose one.
    all: Sorted,
    count: usize,
}

/// Corners in order along each axis.
#[derive(Default)]
struct Sorted([Vec<Point>; 3]);

impl Sorted {
    fn new(p: &[Point]) -> Self {
        Self(std::array::from_fn(|i| {
            let mut p = p.to_vec();
            p.sort_unstable_by_key(|p| p[i]);
            p
        }))
    }

    fn add(&mut self, p: Point) {
        for (i, v) in self.0.iter_mut().enumerate() {
            v.insert(v.partition_point(|q| q[i] < p[i]), p);
        }
    }

    fn is_empty(&self) -> bool {
        self.0[0].is_empty()
    }

    /// Those between two places along the axis which leaves the fewest.
    fn between(&self, lo: Point, hi: Point) -> &[Point] {
        let along = self.0.iter().enumerate().map(|(i, v)| {
            let from = v.partition_point(|p| p[i] < lo[i]);
            &v[from..from.max(v.partition_point(|p| p[i] <= hi[i]))]
        });
        along.min_by_key(|v| v.len()).unwrap_or(&[])
    }
}

impl Corners {
    fn add(&mut self, p: Point) -> bool {
        let mut new = false;
        for axis in 0..3 {
            let line = (axis, p[(axis + 1) % 3], p[(axis + 2) % 3]);
            let line = self.lines.entry(line).or_default();
            if let Err(at) = line.binary_search(&p[axis]) {
                line.insert(at, p[axis]);
                new = true;
            }
        }
        if new {
            self.count += 1;
            if !self.loose.is_empty() {
                self.all.add(p);
            }
        }
        new
    }

    /// The corners which lie on the way from `a` to `b`, without these. The
    /// same ones, backwards, on the way back.
    fn between(&self, a: Point, b: Point, out: &mut Vec<Point>) {
        let first = out.len();
        let mut differ = (0..3).filter(|&i| a[i] != b[i]);
        let (axis, more) = (differ.next().unwrap_or(0), differ.next());
        if more.is_none()
            && let Some(line) = self
                .lines
                .get(&(axis, a[(axis + 1) % 3], a[(axis + 2) % 3]))
        {
            let (lo, hi) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
            let from = line.partition_point(|&v| v <= lo);
            let to = line.partition_point(|&v| v < hi);
            out.extend(line[from..to].iter().map(|&v| {
                let mut p = a;
                p[axis] = v;
                p
            }));
        }
        if !self.loose.is_empty() {
            let (from, to) = (real(a.min(b)), real(a.max(b)));
            let way: V3 = std::array::from_fn(|i| to[i] - from[i]);
            let long = dot(way, way);
            let others = if more.is_none() {
                &self.loose
            } else {
                &self.all
            };
            let lo = std::array::from_fn(|i| a[i].min(b[i]) - SAME - 1);
            let hi = std::array::from_fn(|i| a[i].max(b[i]) + SAME + 1);
            for &p in others.between(lo, hi) {
                if (0..3).any(|i| p[i] < lo[i] || p[i] > hi[i]) {
                    continue;
                }
                let d: V3 = std::array::from_fn(|i| f64::from(p[i]) - from[i]);
                let along = dot(d, way);
                let beside = dot(d, d) - along * along / long;
                if along > 0.
                    && along < long
                    && beside < f64::from((SAME + 1) * (SAME + 1))
                    && p != a
                    && p != b
                    && !out[first..].contains(&p)
                {
                    out.push(p);
                }
            }
        }
        let way: V3 = std::array::from_fn(|i| f64::from(b[i] - a[i]));
        out[first..].sort_by(|&p, &q| dot(way, real(p)).total_cmp(&dot(way, real(q))));
    }

    /// All corners around a face, with those of its neighbours. Where it comes
    /// back to a corner, it is two faces. A hair's breadth in between vanishes.
    fn around(&self, face: &[Point]) -> Vec<Vec<Point>> {
        let mut ring = Vec::new();
        for (i, &a) in face.iter().enumerate() {
            ring.push(a);
            self.between(a, face[(i + 1) % face.len()], &mut ring);
        }
        if self.loose.is_empty() {
            return vec![ring];
        }
        let mut out = Vec::new();
        let mut open: Vec<Point> = Vec::new();
        for p in ring {
            if let Some(at) = open.iter().position(|&q| q == p) {
                out.push(open.split_off(at));
            }
            open.push(p);
        }
        out.push(open);
        out.retain(|r| r.len() > 2);
        out
    }
}

/// The triangles of a face with all corners around it, none thinner than
/// `least`: of all ways the one with the shortest cuts.
fn triangles(ring: &[[f64; 2]], least: f64) -> Option<Vec<[usize; 3]>> {
    let n = ring.len();
    let far = |i: usize, j: usize| {
        let [a, b] = [ring[i], ring[j]];
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    };
    // Counter-clockwise, and high enough over its longest side.
    let good = |i: usize, j: usize, k: usize| {
        let [a, b, c] = [ring[i], ring[j], ring[k]];
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        area > 0. && area >= least * far(i, j).max(far(j, k)).max(far(i, k))
    };
    if n == 4 && good(0, 1, 2) && good(0, 2, 3) {
        return Some(vec![[0, 1, 2], [0, 2, 3]]);
    }
    let mut cost = vec![0f64; n * n];
    let mut by = vec![0usize; n * n];
    for wide in 2..n {
        for i in 0..n - wide {
            let k = i + wide;
            let mut best = (f64::INFINITY, 0);
            for j in i + 1..k {
                let c = cost[i * n + j] + cost[j * n + k];
                if c < best.0 && good(i, j, k) {
                    best = (c, j);
                }
            }
            cost[i * n + k] = best.0 + far(i, k);
            by[i * n + k] = best.1;
        }
    }
    if !cost[n - 1].is_finite() {
        return None;
    }
    let mut out = Vec::new();
    let mut open = vec![(0, n - 1)];
    while let Some((i, k)) = open.pop() {
        if k - i > 1 {
            let j = by[i * n + k];
            out.push([i, j, k]);
            open.extend([(j, k), (i, j)]);
        }
    }
    Some(out)
}

/// Where to cut a face whose corners are too close to each other for good
/// triangles, or too many: across its edge at one of them.
fn cut_at(piece: &Piece, plane: &Plane, ring: &[Point]) -> Option<(V3, f64)> {
    let flat: Vec<[f64; 2]> = ring.iter().map(|&p| plane.flat(p)).collect();
    let ends = [0, 1].map(|i| {
        let all = piece.corners.iter().map(|&p| plane.flat(p)[i]);
        [f64::min, f64::max].map(|pick| all.clone().reduce(pick).unwrap_or(0.))
    });
    let ways = [plane.right, plane.up];
    let space = |i: usize, v: f64| (v - ends[i][0]).min(ends[i][1] - v);
    let least = f64::from(JOIN) - 0.5;
    if ring.len() > AROUND {
        let i = usize::from(ends[1][1] - ends[1][0] > ends[0][1] - ends[0][0]);
        let v = flat.iter().map(|p| p[i]);
        let best = v.max_by(|a, b| space(i, *a).total_cmp(&space(i, *b)))?;
        return (space(i, best) >= least).then(|| (ways[i], best));
    }
    let mut edges: Vec<(f64, [f64; 2], [f64; 2])> = flat
        .iter()
        .enumerate()
        .map(|(n, &a)| {
            let b = flat[(n + 1) % flat.len()];
            (((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt(), a, b)
        })
        .collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, a, b) in edges {
        let i = usize::from((a[1] - b[1]).abs() > (a[0] - b[0]).abs());
        let best = if space(i, a[i]) >= space(i, b[i]) {
            a[i]
        } else {
            b[i]
        };
        if space(i, best) >= least {
            return Some((ways[i], best));
        }
    }
    None
}

/// A face with its triangles.
struct Face {
    piece: Piece,
    corners: Vec<Point>,
    triangles: Vec<[usize; 3]>,
}

/// Gives every face all corners which lie on its edges, and cuts it in two
/// where no good triangles are left. Such a cut makes a new corner for the
/// neighbour, so this goes on until nothing changes.
fn settle(planes: &[Plane], mut pieces: Vec<Piece>, loose: Vec<Point>) -> Vec<Face> {
    let mut corners = Corners::default();
    corners.loose = Sorted::new(&loose);
    for p in &pieces {
        p.corners.iter().for_each(|&c| {
            corners.add(c);
        });
    }
    let mut done: Vec<Vec<(Vec<Point>, Vec<[usize; 3]>)>> = Vec::new();
    loop {
        let before = corners.count;
        let mut i = 0;
        while i < pieces.len() {
            let plane = planes[pieces[i].plane];
            let rings = corners.around(&pieces[i].corners);
            if done.len() == i {
                done.push(Vec::new());
            } else if done[i].iter().map(|d| &d.0).eq(rings.iter()) && !rings.is_empty() {
                i += 1;
                continue;
            }
            let mut own = Vec::new();
            let mut halves = None;
            for ring in rings {
                let flat: Vec<[f64; 2]> = ring.iter().map(|&p| plane.flat(p)).collect();
                let good = (ring.len() <= AROUND)
                    .then(|| triangles(&flat, LEAST))
                    .flatten();
                let good = good.or_else(|| {
                    halves = halves.take().or_else(|| halve(&pieces[i], &plane, &ring));
                    if halves.is_some() {
                        return None;
                    }
                    // Only at a tilted part, where corners lie anywhere.
                    triangles(&flat, 1e-3)
                });
                own.push((ring, good.unwrap_or_default()));
            }
            done[i] = own;
            if let Some([a, b]) = halves {
                for &c in a.corners.iter().chain(&b.corners) {
                    if corners.add(c) && !corners.loose.is_empty() {
                        corners.loose.add(c);
                    }
                }
                done[i] = Vec::new();
                pieces[i] = a;
                pieces.push(b);
                continue;
            }
            i += 1;
        }
        if corners.count == before {
            break;
        }
    }
    let faces = pieces.into_iter().zip(done);
    faces
        .flat_map(|(piece, rings)| {
            rings.into_iter().map(move |(corners, triangles)| Face {
                piece: piece.clone(),
                corners,
                triangles,
            })
        })
        .collect()
}

fn halve(piece: &Piece, plane: &Plane, ring: &[Point]) -> Option<[Piece; 2]> {
    let (way, at) = cut_at(piece, plane, ring)?;
    let face: Vec<V3> = piece.corners.iter().map(|&c| real(c)).collect();
    let halves = split(&face, way, at);
    if halves.iter().any(Vec::is_empty) {
        return None;
    }
    // Where the edge that is cut goes through a corner from a tilted part right
    // there, the cut ends in it. The neighbour has the same edge.
    let end = |p: V3| {
        let p = whole(p);
        let far = |q: Point| -> i64 { (0..3).map(|i| i64::from(p[i] - q[i]).pow(2)).sum() };
        if piece.corners.contains(&p) {
            return p;
        }
        let place = |p: &Point| ring.iter().position(|q| q == p);
        let mut own = Vec::new();
        for (i, a) in piece.corners.iter().enumerate() {
            let b = &piece.corners[(i + 1) % piece.corners.len()];
            let way: V3 = std::array::from_fn(|i| f64::from(b[i] - a[i]));
            let off: V3 = std::array::from_fn(|i| f64::from(p[i] - a[i]));
            let beside = cross(way, off);
            // On this edge, but for the rounding.
            if let (Some(from), Some(to)) = (place(a), place(b))
                && dot(beside, beside) < 1.5 * dot(way, way)
                && (0.0..=dot(way, way)).contains(&dot(way, off))
            {
                let to = if to < from { to + ring.len() } else { to };
                own.extend((from + 1..to).map(|n| ring[n % ring.len()]));
            }
        }
        let near = own.into_iter().min_by_key(|&q| (far(q), q));
        near.filter(|&q| far(q) <= 2 * i64::from(SAME + 1).pow(2))
            .unwrap_or(p)
    };
    let halves = halves.map(|h| {
        let mut corners: Vec<Point> = h.into_iter().map(end).collect();
        corners.dedup();
        if corners.first() == corners.last() {
            corners.pop();
        }
        Piece {
            corners,
            ..piece.clone()
        }
    });
    halves.iter().all(|h| h.corners.len() > 2).then_some(halves)
}

/// Takes out triangles thinner than `LEAST`. Only cuts by tilted parts leave
/// some, because their corners lie anywhere. Either two corners become one, in
/// all faces at once, or the triangle beyond the longest edge takes the third
/// corner in. Both leave every edge as often there as back. A corner moves by
/// up to `JOIN`.
fn tidy(planes: &[Plane], faces: &mut Vec<Face>, square: &HashSet<Point>) {
    let mut all: Vec<(usize, [Point; 3])> = Vec::new();
    for (n, f) in faces.iter().enumerate() {
        all.extend(f.triangles.iter().map(|t| (n, t.map(|i| f.corners[i]))));
    }
    // Twice the area, negative if it is turned over, and the longest edge.
    let shape = |&(f, t): &(usize, [Point; 3])| {
        let [a, b, c] = t.map(real);
        let less = |a: V3, b: V3| -> V3 { std::array::from_fn(|i| a[i] - b[i]) };
        let normal = planes[faces[f].piece.plane].normal;
        let long = [(a, b), (b, c), (c, a)].map(|(p, q)| {
            let d = less(q, p);
            dot(d, d).sqrt()
        });
        (dot(cross(less(b, a), less(c, a)), normal), long)
    };
    let height = |t: &(usize, [Point; 3])| {
        let (area, long) = shape(t);
        area / long.into_iter().fold(1e-9, f64::max)
    };
    // Every step takes a thin triangle away or makes none thinner, but a step
    // can undo another one, so their number has an end.
    for _ in 0..20 {
        let mut at: HashMap<Point, Vec<usize>> = HashMap::new();
        for (n, (_, t)) in all.iter().enumerate() {
            t.iter().for_each(|&p| at.entry(p).or_default().push(n));
        }
        let mut gone = vec![false; all.len()];
        // What a step has touched waits for the next round.
        let mut busy: HashSet<Point> = HashSet::new();
        let mut more = Vec::new();
        for n in 0..all.len() {
            let (f, t) = all[n];
            let own = height(&all[n]);
            if own >= LEAST || t.iter().any(|p| busy.contains(p)) {
                continue;
            }
            let (_, long) = shape(&all[n]);
            let short = (0..3)
                .min_by(|&a, &b| long[a].total_cmp(&long[b]))
                .unwrap_or(0);
            let (p, q) = (t[short], t[(short + 1) % 3]);
            // The corner of a square part stays where it is.
            let ways = if square.contains(&p) {
                [(q, p), (p, q)]
            } else {
                [(p, q), (q, p)]
            };
            // The thinnest triangle that a corner leaves behind if it moves.
            let leaves = |from: Point, to: Point| {
                let others = at[&from].iter().filter(|&&m| !all[m].1.contains(&to));
                let new = others.map(|&m| {
                    let (f, t) = all[m];
                    height(&(f, t.map(|v| if v == from { to } else { v })))
                });
                new.fold(LEAST, f64::min)
            };
            // Better a thin one less than none, as long as nothing turns over.
            let step = ways
                .into_iter()
                .filter(|_| long[short] < f64::from(JOIN))
                .map(|(from, to)| (leaves(from, to), from, to))
                .filter(|w| w.0 >= LEAST || w.0 > own.max(1.))
                .reduce(|a, b| if b.0 > a.0 { b } else { a })
                .map(|(_, from, to)| (from, to));
            if let Some((from, to)) = step {
                for &m in at[&from].iter().chain(&at[&to]) {
                    busy.extend(all[m].1);
                }
                for &m in &at[&from] {
                    if all[m].1.contains(&to) {
                        gone[m] = true;
                    } else {
                        all[m].1 = all[m].1.map(|v| if v == from { to } else { v });
                    }
                }
                continue;
            }
            let wide = (0..3)
                .max_by(|&a, &b| long[a].total_cmp(&long[b]))
                .unwrap_or(0);
            let (a, b, c) = (t[wide], t[(wide + 1) % 3], t[(wide + 2) % 3]);
            // The neighbour goes from `b` to `a`. One in the same face first.
            let mut beyond = at[&a].clone();
            beyond.retain(|&m| {
                let t = all[m].1;
                !gone[m] && (0..3).any(|i| t[i] == b && t[(i + 1) % 3] == a)
            });
            beyond.sort_by_key(|&m| (all[m].0 != f, m));
            let step = beyond.into_iter().find_map(|m| {
                let (f, t) = all[m];
                let d = *t.iter().find(|&&v| v != a && v != b)?;
                let new = [(f, [b, c, d]), (f, [c, a, d])];
                let least = LEAST.min(own * 1.01).min(height(&all[m]));
                (d != c && new.iter().all(|t| height(t) >= least.max(0.01))).then_some((m, new))
            });
            if let Some((m, new)) = step {
                busy.extend(t);
                busy.extend(all[m].1);
                (gone[n], gone[m]) = (true, true);
                more.extend(new);
            }
        }
        if busy.is_empty() {
            break;
        }
        let mut left = gone.into_iter();
        all.retain(|_| !left.next().unwrap_or(false));
        all.extend(more);
    }
    for f in faces.iter_mut() {
        (f.corners, f.triangles) = (Vec::new(), Vec::new());
    }
    for (f, t) in all {
        let f = &mut faces[f];
        let t = t.map(|p| {
            f.corners.iter().position(|&q| q == p).unwrap_or_else(|| {
                f.corners.push(p);
                f.corners.len() - 1
            })
        });
        f.triangles.push(t);
    }
    faces.retain(|f| !f.triangles.is_empty());
}

fn corners_of(p: &Part) -> [Point; 8] {
    std::array::from_fn(|n| {
        std::array::from_fn(|i| if n >> i & 1 == 0 { p.lo[i] } else { p.hi[i] })
    })
}

/// A number which is close for places close to each other.
fn place(p: Point) -> u64 {
    let mut out = 0;
    for bit in (0..10).rev() {
        for v in p {
            // Steps of half a metre.
            let v = (v / 5000 + 512).clamp(0, 1023) as u64;
            out = out << 1 | (v >> bit & 1);
        }
    }
    out
}

/// The meshes of one floor. Faces close to each other are close in the list,
/// and each face is in one piece.
fn meshes(
    planes: &[Plane],
    faces: &[&Face],
    origin: Point,
    most: usize,
    model: impl Fn() -> Model,
) -> Vec<(Look, Model)> {
    // Picture positions stay near 0, where a short number is exact: each wall
    // is moved by whole pictures.
    let position = |f: &Face, p: Point| -> [f64; 2] {
        let ways = planes[f.piece.plane].picture(f.piece.skin);
        std::array::from_fn(|i| (dot(ways[i].0, real(p)) - f.piece.start[i]) / ways[i].1)
    };
    let mut ends = BTreeMap::new();
    let same = |p: &Piece| (p.plane, p.skin.order(), p.start.map(f64::to_bits));
    for f in faces.iter().filter(|f| f.piece.sheet.is_none()) {
        let e = ends
            .entry(same(&f.piece))
            .or_insert([[f64::INFINITY, f64::NEG_INFINITY]; 2]);
        for &p in &f.corners {
            let at = position(f, p);
            for i in 0..2 {
                e[i] = [e[i][0].min(at[i]), e[i][1].max(at[i])];
            }
        }
    }
    let mut out = Vec::new();
    for look in Look::ALL {
        let mut own: Vec<(u64, usize, Point, &Face)> = faces
            .iter()
            .filter(|f| f.piece.skin.look == look && !f.triangles.is_empty())
            .map(|f| {
                let [lo, hi] = [i32::min, i32::max].map(|pick| -> Point {
                    std::array::from_fn(|i| {
                        f.corners.iter().map(|c| c[i]).reduce(pick).unwrap_or(0)
                    })
                });
                let middle = std::array::from_fn(|i| (lo[i] + hi[i]) / 2 - origin[i]);
                (place(middle), f.piece.plane, lo, *f)
            })
            .collect();
        own.sort_by(|a, b| {
            let key = |f: &(u64, usize, Point, &Face)| (f.0, f.1, f.2);
            key(a)
                .cmp(&key(b))
                .then_with(|| a.3.corners.cmp(&b.3.corners))
        });
        let mut mesh = model();
        // Each corner once for each plane and picture. A turned one has another
        // tangent, also where both begin.
        let mut known: HashMap<(usize, bool, Point, [u32; 2]), u16> = HashMap::new();
        for (_, _, _, f) in own {
            if mesh.vertices.len() + f.corners.len() > most {
                out.push((look, std::mem::replace(&mut mesh, model())));
                known.clear();
            }
            let plane = &planes[f.piece.plane];
            let ways = plane.picture(f.piece.skin);
            let base = f.piece.sheet.unwrap_or_else(|| {
                ends.get(&same(&f.piece))
                    .map_or([0.; 2], |e| e.map(|[lo, hi]| ((lo + hi) / 2.).round()))
            });
            let numbers: Vec<u16> = f
                .corners
                .iter()
                .map(|&p| {
                    let at = position(f, p);
                    let texture = std::array::from_fn(|i| {
                        let v = at[i] - base[i];
                        // An edge near a joint took its place, up to 2 mm off.
                        (if f.piece.sheet.is_some() {
                            v.clamp(0., 1.)
                        } else {
                            v
                        }) as f32
                    });
                    *known
                        .entry((
                            f.piece.plane,
                            f.piece.skin.turned,
                            p,
                            texture.map(f32::to_bits),
                        ))
                        .or_insert_with(|| {
                            let [x, y, z] = ways[0].0.map(|v| v as f32 + 0.);
                            mesh.vertices.push(Vertex {
                                at: metres(p, origin),
                                normal: plane.normal.map(|v| v as f32 + 0.),
                                tangent: [x, y, z, 1.],
                                texture,
                            });
                            (mesh.vertices.len() - 1) as u16
                        })
                })
                .collect();
            for t in &f.triangles {
                mesh.indices.extend(t.map(|i| numbers[i]));
            }
        }
        if !mesh.indices.is_empty() {
            out.push((look, mesh));
        }
    }
    out
}

fn metres(p: Point, origin: Point) -> [f32; 3] {
    std::array::from_fn(|i| (f64::from(p[i] - origin[i]) * STEP) as f32)
}

/// Cells between edges, each full or empty, and how many are full below and
/// before every corner of them.
struct Cells {
    edges: [Vec<i32>; 3],
    size: [usize; 3],
    full: Vec<bool>,
    sums: Vec<i32>,
}

type Block = [[usize; 3]; 2];

impl Cells {
    /// `full` for each cell, row by row along X and then layer by layer.
    fn new(edges: [Vec<i32>; 3], full: Vec<bool>) -> Self {
        let size: [usize; 3] = std::array::from_fn(|i| edges[i].len().saturating_sub(1));
        let (wide, layer) = (size[0] + 1, (size[0] + 1) * (size[1] + 1));
        let mut sums = vec![0; layer * (size[2] + 1)];
        for (n, cells) in full.chunks(size[0].max(1)).enumerate() {
            let (y, z) = (n % size[1], n / size[1]);
            let (before, own) = sums.split_at_mut(layer * (z + 1) + wide * (y + 1));
            let next = &before[before.len() - wide..];
            let below = &before[layer * z..][wide * y..][..2 * wide];
            let mut row = 0;
            for (x, &on) in cells.iter().enumerate() {
                row += i32::from(on);
                own[x + 1] = row + next[x + 1] + below[wide + x + 1] - below[x + 1];
            }
        }
        Self {
            edges,
            size,
            full,
            sums,
        }
    }

    fn corner(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * (self.size[1] + 1) + y) * (self.size[0] + 1) + x
    }

    fn cell(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.size[1] + y) * self.size[0] + x
    }

    fn count(&self, [a, b]: Block) -> i32 {
        let mut out = 0;
        for n in 0..8usize {
            let pick = std::array::from_fn(|i| if n >> i & 1 == 1 { a[i] } else { b[i] });
            let sign = 1 - 2 * (n.count_ones() as i32 & 1);
            out += sign * self.sums[self.corner(pick)];
        }
        out
    }

    fn is_full(&self, b: Block) -> bool {
        self.count(b) == (0..3).map(|i| (b[1][i] - b[0][i]) as i32).product()
    }

    /// The same block, as large as it gets along each axis in turn.
    fn grown(&self, mut b: Block, order: [usize; 3]) -> Block {
        for axis in order {
            loop {
                let mut layer = b;
                if b[0][axis] == 0 {
                    break;
                }
                (layer[0][axis], layer[1][axis]) = (b[0][axis] - 1, b[0][axis]);
                if !self.is_full(layer) {
                    break;
                }
                b[0][axis] -= 1;
            }
            loop {
                let mut layer = b;
                if b[1][axis] == self.size[axis] {
                    break;
                }
                (layer[0][axis], layer[1][axis]) = (b[1][axis], b[1][axis] + 1);
                if !self.is_full(layer) {
                    break;
                }
                b[1][axis] += 1;
            }
        }
        b
    }

    fn each(&self, b: Block, mut run: impl FnMut([usize; 3])) {
        for z in b[0][2]..b[1][2] {
            for y in b[0][1]..b[1][1] {
                for x in b[0][0]..b[1][0] {
                    run([x, y, z]);
                }
            }
        }
    }

    fn volume(&self, c: [usize; 3]) -> i64 {
        (0..3)
            .map(|i| i64::from(self.edges[i][c[i] + 1] - self.edges[i][c[i]]))
            .product()
    }
}

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// Few boxes which together fill the parts, but stay `FREE` behind every
/// upright face. They overlap: a ray along a joint between two boxes would
/// find neither, so every joint inside lies in the middle of a further box.
fn boxes(parts: &[&Part]) -> Vec<[Point; 2]> {
    if parts.is_empty() {
        return Vec::new();
    }
    // The ends of all parts along an axis, moved inwards.
    let edges = |i: usize, by: i32| {
        let ends = parts.iter().flat_map(|p| [p.lo[i] + by, p.hi[i] - by]);
        let mut v: Vec<i32> = ends.collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let raw_edges: [Vec<i32>; 3] = std::array::from_fn(|i| edges(i, 0));
    let at = |axis: usize, v: i32| raw_edges[axis].partition_point(|&e| e < v);
    let size: [usize; 3] = std::array::from_fn(|i| raw_edges[i].len() - 1);
    let mut full = vec![false; size.iter().product()];
    for p in parts {
        let [a, b]: [[usize; 3]; 2] = [p.lo, p.hi].map(|c| std::array::from_fn(|i| at(i, c[i])));
        for z in a[2]..b[2] {
            for y in a[1]..b[1] {
                full[(z * size[1] + y) * size[0]..][a[0]..b[0]].fill(true);
            }
        }
    }
    // The parts without a skin of `FREE` on their upright faces: full where
    // everything within that distance is full. First along X, then along Y.
    let finer = [edges(0, FREE), edges(1, FREE), raw_edges[2].clone()];
    let reach: [Vec<[usize; 2]>; 2] = std::array::from_fn(|i| {
        let ends = finer[i].windows(2);
        ends.map(|w| {
            let (lo, hi) = (w[0] - FREE, w[1] + FREE);
            let e = &raw_edges[i];
            if lo < e[0] || hi > e[e.len() - 1] {
                return [0; 2];
            }
            let first = e.partition_point(|&e| e <= lo) - 1;
            [first, e.partition_point(|&e| e < hi)]
        })
        .collect()
    });
    let wide = reach[0].len();
    let mut inner = Vec::with_capacity(wide * reach[1].len() * size[2]);
    for layer in full.chunks(size[0] * size[1]) {
        let mut rows = Vec::with_capacity(wide * size[1]);
        for row in layer.chunks(size[0]) {
            rows.extend(
                reach[0]
                    .iter()
                    .map(|&[a, b]| a < b && row[a..b].iter().all(|f| *f)),
            );
        }
        for &[c, d] in &reach[1] {
            let from = inner.len();
            inner.resize(from + wide, c < d);
            for y in c..d {
                let row = &rows[y * wide..][..wide];
                inner[from..].iter_mut().zip(row).for_each(|(i, r)| *i &= r);
            }
        }
    }
    let cells = Cells::new(finer, inner);

    let index = |axis: usize, v: i32| cells.edges[axis].partition_point(|&e| e < v);
    let mut large: Vec<Block> = Vec::new();
    for p in parts {
        let block = [
            [
                index(0, p.lo[0] + FREE),
                index(1, p.lo[1] + FREE),
                index(2, p.lo[2]),
            ],
            [
                index(0, p.hi[0] - FREE),
                index(1, p.hi[1] - FREE),
                index(2, p.hi[2]),
            ],
        ];
        large.extend(ORDERS.map(|o| cells.grown(block, o)));
    }
    large.sort_unstable();
    large.dedup();

    // What has to lie in one box: every full cell, and every full block of a
    // cell and the next one along one, two or three axes. A bit for each, at
    // its lowest cell. The first eight bits are the blocks up to the very next
    // cell, the others go on for `LAP` at least.
    let next: [Vec<[usize; 2]>; 3] = std::array::from_fn(|i| {
        let e = &cells.edges[i];
        let one = |c: usize| {
            let near = (c + 2).min(e.len() - 1);
            let mut far = near;
            while far + 1 < e.len() && e[far] - e[c + 1] < LAP {
                far += 1;
            }
            [near, far]
        };
        (0..cells.size[i]).map(one).collect()
    });
    let block = |c: [usize; 3], n: usize| -> Block {
        let to = |i: usize| {
            if n >> i & 1 == 1 {
                next[i][c[i]][n / 8]
            } else {
                c[i] + 1
            }
        };
        [c, std::array::from_fn(to)]
    };
    // For every cell of a box which it shares with another one: which of the
    // sixteen blocks from there on end in the box.
    let each = |b: &Block, with: &Block, run: &mut dyn FnMut(usize, u16)| {
        let bits: [Vec<u16>; 3] = std::array::from_fn(|i| {
            let without = [0x55u16, 0x33, 0x0F][i];
            let one = |c: usize| {
                let ends = next[i][c].iter().enumerate();
                ends.filter(|(_, to)| **to > b[1][i])
                    .fold(0xFFFF, |m, (far, _)| m & !((!without & 0xFF) << (8 * far)))
            };
            (b[0][i].max(with[0][i])..b[1][i].min(with[1][i]))
                .map(one)
                .collect()
        });
        let from: [usize; 3] = std::array::from_fn(|i| b[0][i].max(with[0][i]));
        for (z, m) in bits[2].iter().enumerate() {
            for (y, n) in bits[1].iter().enumerate() {
                let at = cells.cell([from[0], from[1] + y, from[2] + z]);
                bits[0]
                    .iter()
                    .enumerate()
                    .for_each(|(x, o)| run(at + x, m & n & o));
            }
        }
    };

    let mut covered = vec![0u16; cells.full.len()];
    let mut chosen: Vec<Block> = Vec::new();
    let take = |b: Block, covered: &mut Vec<u16>, chosen: &mut Vec<Block>| {
        each(&b, &b, &mut |at, bits| covered[at] |= bits);
        chosen.push(b);
    };
    // The box with the most new volume first. What a box adds only gets less,
    // so an old number which is still the largest after counting again wins.
    let gain = |b: Block, covered: &[u16]| {
        let mut sum = 0;
        cells.each(b, |c| {
            if covered[cells.cell(c)] == 0 {
                sum += cells.volume(c);
            }
        });
        sum
    };
    let mut open: BinaryHeap<(i64, Reverse<usize>)> = large
        .iter()
        .enumerate()
        .map(|(i, &b)| (gain(b, &covered), Reverse(i)))
        .collect();
    while let Some((_, Reverse(i))) = open.pop() {
        let now = gain(large[i], &covered);
        if now == 0 {
            continue;
        }
        if open.peek().is_some_and(|&next| next > (now, Reverse(i))) {
            open.push((now, Reverse(i)));
            continue;
        }
        take(large[i], &mut covered, &mut chosen);
    }
    // Then what still lies across a joint.
    let mut wanted = vec![0u16; cells.full.len()];
    let whole = [[0; 3], cells.size];
    cells.each(whole, |c| {
        let at = cells.cell(c);
        if cells.full[at] && covered[at] != 0xFFFF {
            wanted[at] = (0..16)
                .filter(|&n| covered[at] >> n & 1 == 0 && cells.is_full(block(c, n)))
                .fold(0, |w, n| w | 1 << n);
        }
    });
    cells.each(whole, |c| {
        let at = cells.cell(c);
        while let n @ 1.. = wanted[at] & !covered[at] {
            let block = block(c, 15 - n.leading_zeros() as usize);
            let new = |b: &Block| {
                let mut sum = 0;
                each(b, b, &mut |at, bits| {
                    sum += (bits & wanted[at] & !covered[at]).count_ones();
                });
                sum
            };
            let mut best = (0, block);
            for o in ORDERS {
                let b = cells.grown(block, o);
                let sum = new(&b);
                if sum > best.0 {
                    best = (sum, b);
                }
            }
            take(best.1, &mut covered, &mut chosen);
        }
    });
    // A box is not needed if the others hold all of it. The smallest first.
    // What lies in one box at least, and what in two.
    let mut times = vec![[0u16; 2]; cells.full.len()];
    let add = |b: &Block, with: &Block, times: &mut Vec<[u16; 2]>| {
        each(b, with, &mut |at, bits| {
            let [once, twice] = &mut times[at];
            *twice |= *once & bits;
            *once |= bits;
        });
    };
    chosen.iter().for_each(|b| add(b, b, &mut times));
    let mut order: Vec<usize> = (0..chosen.len()).collect();
    let volume = |b: &Block| -> i64 {
        (0..3)
            .map(|i| i64::from(cells.edges[i][b[1][i]] - cells.edges[i][b[0][i]]))
            .product()
    };
    order.sort_by_key(|&i| (volume(&chosen[i]), i));
    let mut needed = vec![true; chosen.len()];
    for i in order {
        let b = chosen[i];
        let mut spare = true;
        each(&b, &b, &mut |at, bits| spare &= bits & !times[at][1] == 0);
        if spare {
            needed[i] = false;
            each(&b, &b, &mut |at, _| times[at] = [0; 2]);
            for (o, _) in chosen.iter().zip(&needed).filter(|(_, n)| **n) {
                add(o, &b, &mut times);
            }
        }
    }
    let kept = chosen.iter().zip(needed).filter(|(_, n)| *n);
    kept.map(|(b, _)| b.map(|c| std::array::from_fn(|i| cells.edges[i][c[i]])))
        .collect()
}

/// FNV-1a over all that a shape comes from.
fn key(solids: &[Solid], joints: &[Joint], sheets: bool) -> u64 {
    let mut out = 0xCBF2_9CE4_8422_2325u64;
    let mut add = |v: u32| {
        for b in v.to_le_bytes() {
            out = (out ^ u64::from(b)).wrapping_mul(0x100_0000_01B3);
        }
    };
    add(VERSION);
    add(u32::from(sheets));
    for s in solids {
        for v in s.middle.iter().chain(&s.half).chain(s.axes.as_flattened()) {
            // The same for 0 and -0.
            add((v + 0.).to_bits());
        }
        for skin in s.skins {
            add(skin.map_or(0, |s| 1 + s.look as u32 * 2 + u32::from(s.turned)));
            add(skin.map_or(0, |s| s.k.to_bits()));
        }
        add(u32::from(s.stops) | u32::from(s.drawn) << 1);
        add(s.floor as u32);
    }
    for j in joints {
        j.at.iter().for_each(|v| add((v + 0.).to_bits()));
        add(j.axis as u32);
    }
    out
}

/// The shapes of a house. With `sheets` every face is cut where one picture
/// ends and the next begins, for textures which do not repeat.
pub fn build(solids: &[Solid], sheets: bool) -> Result<House, String> {
    build_with(solids, &[], sheets)
}

/// The same with joints between the pictures where one wants them. If two lie
/// on one wall, the later one counts. They do not count on a tilted part.
pub fn build_with(solids: &[Solid], joints: &[Joint], sheets: bool) -> Result<House, String> {
    shaped(solids, joints, sheets, MOST)
}

fn shaped(solids: &[Solid], joints: &[Joint], sheets: bool, most: usize) -> Result<House, String> {
    let bad = |j: &Joint| j.axis > 2 || !j.at.iter().all(|v| v.is_finite());
    if let Some(n) = joints.iter().position(bad) {
        return Err(format!("joint {n}: a number makes no sense"));
    }
    let (parts, slopes, mut edges) = measure(solids)?;
    let mut planes = Vec::new();
    let mut walls = walls(&parts, &mut planes);
    let mut met = vec![false; joints.len()];
    for w in &mut walls {
        w.tile(&planes, joints, &mut met);
    }
    if sheets {
        let mut more = [const { Vec::new() }; 3];
        for w in &walls {
            let size = w.size(&planes);
            for n in 0..2 {
                let [lo, hi] = w.ends(n);
                let steps = |v: i32| (f64::from(v) - w.start[n]) / size[n];
                let all = steps(lo).floor() as i32..=steps(hi).ceil() as i32;
                let all = all.map(|i| (w.start[n] + f64::from(i) * size[n]).round() as i32);
                more[w.axes[n + 1]].extend(all.filter(|v| (lo..hi).contains(v)));
            }
        }
        for (axis, more) in more.into_iter().enumerate() {
            edges.add(axis, more);
        }
    }
    let mut pieces = faces(&walls, &planes, &edges, sheets);
    let mut loose = Vec::new();
    if slopes.iter().any(|s| s.drawn) {
        (pieces, loose) = tilt(&parts, &slopes, sheets, &mut planes, pieces);
    }
    let tilted = !loose.is_empty();
    let mut faces = settle(&planes, pieces, loose);
    if tilted {
        let square: HashSet<Point> = parts.iter().flat_map(corners_of).collect();
        tidy(&planes, &mut faces, &square);
    }

    let mut floors: Vec<usize> = parts.iter().map(|p| p.floor).collect();
    floors.extend(slopes.iter().map(|s| s.floor));
    floors.sort_unstable();
    floors.dedup();
    let mut storeys = Vec::new();
    for floor in floors {
        let own: Vec<&Face> = faces.iter().filter(|f| f.piece.floor == floor).collect();
        let stops: Vec<&Part> = parts
            .iter()
            .filter(|p| p.stops && p.floor == floor)
            .collect();
        let blocks = boxes(&stops);
        let tilted: Vec<&Slope> = slopes
            .iter()
            .filter(|s| s.stops && s.floor == floor)
            .collect();
        // Around everything in steps, rounded outwards.
        let mut ends = [[i32::MAX; 3], [i32::MIN; 3]];
        let mut reach = |p: Point| {
            for i in 0..3 {
                ends[0][i] = ends[0][i].min(p[i]);
                ends[1][i] = ends[1][i].max(p[i]);
            }
        };
        own.iter().flat_map(|f| &f.corners).for_each(|&c| reach(c));
        blocks.iter().flatten().for_each(|&c| reach(c));
        for c in tilted.iter().flat_map(|s| s.corners()) {
            reach(c.map(|v| v.floor() as i32));
            reach(c.map(|v| v.ceil() as i32));
        }
        if ends[0][0] > ends[1][0] {
            continue;
        }
        let origin: Point = std::array::from_fn(|i| {
            let middle = (ends[0][i] + ends[1][i]) / 2;
            (middle + ORIGIN / 2).div_euclid(ORIGIN) * ORIGIN
        });
        let [min, max] = ends.map(|e| metres(e, origin));
        let square = blocks.iter().map(|&[lo, hi]| {
            let ends = [lo, hi].map(real);
            Obstacle {
                middle: std::array::from_fn(|i| {
                    (((ends[0][i] + ends[1][i]) / 2. - f64::from(origin[i])) * STEP) as f32
                }),
                half: std::array::from_fn(|i| ((ends[1][i] - ends[0][i]) / 2. * STEP) as f32),
                axes: SQUARE,
            }
        });
        let tilted = tilted.iter().map(|s| Obstacle {
            middle: std::array::from_fn(|i| {
                let own = |j: usize| s.axes[j][i] * (s.lo[j] + s.hi[j]) / 2.;
                (((0..3).map(own).sum::<f64>() - f64::from(origin[i])) * STEP) as f32
            }),
            half: std::array::from_fn(|j| ((s.hi[j] - s.lo[j]) / 2. * STEP) as f32),
            axes: s.axes.map(|a| a.map(|v| v as f32)),
        });
        let obstacles = square.chain(tilted).collect();
        storeys.push(Storey {
            floor,
            origin: metres(origin, [0; 3]),
            min,
            max,
            meshes: meshes(&planes, &own, origin, most, || Model {
                min,
                max,
                vertices: Vec::new(),
                indices: Vec::new(),
            }),
            obstacles,
        });
    }
    Ok(House {
        key: key(solids, joints, sheets),
        lost: (0..met.len()).filter(|&n| !met[n]).collect(),
        storeys,
    })
}

#[cfg(test)]
#[path = "shopmodelmesh_tests.rs"]
mod tests;
