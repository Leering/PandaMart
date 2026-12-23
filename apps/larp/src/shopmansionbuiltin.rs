//! Built-in furniture: bookcases, kitchens and fireplaces as solid parts of
//! the model of their floor. They cost no object, only corners and boxes.
//!
//! They come last, around the furniture, the doors and the glass of a finished
//! house, and nothing of the house depends on them. While a house stands as
//! single parts they are missing.
//!
//! Lengths are metres of the drawing. On a wall, `u` runs along it with the
//! coordinate of the house, `d` from its visible face into the room, and `z`
//! up from the deck of the floor.
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::super::mansionplan::{Rect, RoomKind, Span, edit::Edge, reef, shaft};
use super::super::onemodel::mesh::{self, JOIN, Look, SQUARE, STEP};
use super::choice::Style;
use super::fabric::{Skin, Solid};
use super::house::{Caps, House};
use super::rooms::{self, Bare};
use super::{Axis, Extra, ORIGIN, Plan, WALL_HEIGHT, envelope, facade, joinery};

pub(super) type Range = [f32; 2];
type Box3 = [[f32; 3]; 2];

/// Boxes which stop the player on one floor, with those of the shell. The
/// title takes a floor with 256 (`models::write`). The rest is for what the
/// count here cannot see, which leaves out the parts that stop nobody.
pub(super) const BOXES: usize = 200;
/// Whether every drawn house gets built-ins, or only one of models alone.
const EVERY_HOUSE: bool = true;

/// The tests can go through all houses with the switch on.
fn every_house() -> bool {
    EVERY_HOUSE || cfg!(test) && std::env::var("PANDAMART_EVERY_HOUSE").is_ok_and(|v| v == "1")
}

/// Edges of built-ins lie on whole steps of 5 mm, in the steps of the mesh.
const GRID: i32 = 50;
/// How far an edge of a wall can stand out of its line.
const PROUD: f32 = 0.40;
/// The visible face of an outside wall, from its line.
const LINING: f32 = 0.15;
/// Between a wall line and the back of a built-in, which is in the wall.
const IN_WALL: f32 = 0.01;
/// Free way before a piece of furniture.
const WAY: f32 = 0.90;
/// Furniture lower than this is a rug. The highest one ends 7 cm over the deck.
const RUG: f32 = 0.10;
/// Around a piece whose size is not known.
const UNKNOWN: f32 = 0.6;
/// No way reaches higher than this, so a beam may cross it.
const HEAD: f32 = 3.2;

/// Where the edges of the shell are, in steps of the mesh.
pub(super) struct Edges([Vec<i32>; 3]);

impl Edges {
    fn of(parts: &[Solid]) -> Self {
        let mut all = [const { Vec::new() }; 3];
        for s in parts.iter().filter(|s| s.drawn || s.stops) {
            for (i, all) in all.iter_mut().enumerate() {
                // Of a tilted part only the axis which stays level has edges.
                let Some(j) = (0..3).find(|&j| s.axes[j][i].abs() > 1. - 1e-6) else {
                    continue;
                };
                let [middle, half] = [s.middle[i], s.half[j]].map(|v| f64::from(v) / STEP);
                all.extend([middle - half, middle + half].map(|v| v.round() as i32));
            }
        }
        for all in &mut all {
            all.sort_unstable();
            all.dedup();
        }
        Self(all)
    }

    /// The place for an edge of a built-in: on the grid, or on an edge of the
    /// shell if one is nearer to that than `mesh::JOIN`. The mesh makes one of
    /// such edges, and what one sees of the shell must not move for it.
    fn put(&self, axis: usize, v: f32) -> f32 {
        let own = (f64::from(v) / STEP / f64::from(GRID)).round() as i32 * GRID;
        let all = &self.0[axis];
        let i = all.partition_point(|&e| e < own);
        let near = [i.checked_sub(1), Some(i)].into_iter().flatten();
        let near = near.filter_map(|i| all.get(i));
        let near = near.min_by_key(|e| (**e - own).abs());
        let at = *near.filter(|e| (**e - own).abs() < JOIN).unwrap_or(&own);
        (f64::from(at) * STEP) as f32
    }
}

/// What something is made of, and which way its picture runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stuff {
    look: Look,
    k: f32,
    lies: bool,
}

impl Stuff {
    /// The height of the picture runs upwards.
    pub const fn up(look: Look, k: f32) -> Self {
        Self {
            look,
            k,
            lies: false,
        }
    }

    /// It runs along the wall.
    pub const fn lying(look: Look, k: f32) -> Self {
        Self {
            look,
            k,
            lies: true,
        }
    }

    /// For a part which is longest along X (0) or Y (1). On its top and bottom
    /// the picture runs that way, and that of the timber has its boards across.
    fn skins(self, along: usize) -> [Option<Skin>; 6] {
        let skin = |turned| {
            Some(Skin {
                look: self.look,
                k: self.k,
                turned,
            })
        };
        let flat = skin((along == 0) != (self.look == Look::Timber));
        let side = skin(self.lies);
        [side, side, side, side, flat, flat]
    }
}

/// Something which a built-in goes around.
#[derive(Clone, Copy, Debug)]
struct Block {
    at: Box3,
    /// Kept free between it and a wall with a built-in, and to its sides.
    before: f32,
    beside: f32,
    /// The same all around, for an island.
    around: f32,
}

/// One wall of a room, seen from inside.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wall {
    pub edge: Edge,
    /// The axis which runs along it.
    along: usize,
    /// Where its line is, and which way the room lies.
    line: f32,
    sign: f32,
    pub ends: Range,
}

impl Wall {
    const ALL: [Edge; 4] = [Edge::Front, Edge::Rear, Edge::Left, Edge::Right];

    fn new(edge: Edge, r: Rect) -> Self {
        let (along, line, sign) = match edge {
            Edge::Front => (0, r.min[1], 1.),
            Edge::Rear => (0, r.max[1], -1.),
            Edge::Left => (1, r.min[0], 1.),
            Edge::Right => (1, r.max[0], -1.),
        };
        Self {
            edge,
            along,
            line,
            sign,
            ends: [r.min[along], r.max[along]],
        }
    }

    /// How far a box reaches along the wall, and from its line into the room.
    fn seen(&self, [a, b]: Box3) -> [Range; 2] {
        let n = 1 - self.along;
        let [c, d] = [a[n], b[n]].map(|v| (v - self.line) * self.sign);
        [[a[self.along], b[self.along]], [c.min(d), c.max(d)]]
    }

    fn boxed(&self, u: Range, d: Range, z: Range) -> Box3 {
        let [c, e] = d.map(|d| self.line + d * self.sign);
        let n = 1 - self.along;
        let mut out = [[0.; 3]; 2];
        for (i, out) in out.iter_mut().enumerate() {
            out[self.along] = u[i];
            out[n] = if i == 0 { c.min(e) } else { c.max(e) };
            out[2] = z[i];
        }
        out
    }
}

fn overlap([a, b]: Range, [c, d]: Range) -> bool {
    a < d && c < b
}

/// A place on a wall for something as wide as `u`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub wall: Wall,
    pub u: Range,
    /// Its visible face, from the line of the wall.
    face: f32,
}

impl Place {
    pub fn long(&self) -> f32 {
        self.u[1] - self.u[0]
    }

    /// A part of it.
    pub fn cut(&self, u: Range) -> Self {
        Self { u, ..*self }
    }

    /// Its middle, if it is longer than this.
    pub fn at_most(&self, long: f32) -> Self {
        let mid = (self.u[0] + self.u[1]) * 0.5;
        let half = self.long().min(long) * 0.5;
        self.cut([mid - half, mid + half])
    }
}

/// One room or hall while its built-ins are made.
pub(super) struct Fitter<'a> {
    /// None is a hall.
    pub kind: Option<RoomKind>,
    pub style: Style,
    /// The wall which its furniture is arranged for.
    pub feature: Option<Edge>,
    /// Face of the ceiling over the deck.
    pub high: f32,
    /// Whether the floor has boxes left for what stops the player. Without them
    /// a room gets its panels and beams.
    solid: bool,
    level: usize,
    floor: Rect,
    shell: &'a [Solid],
    edges: &'a Edges,
    blocks: Vec<Block>,
    /// Where its sides have no wall, because the next hall begins there.
    gaps: Vec<(Edge, Range)>,
    chance: u64,
    parts: Vec<Solid>,
}

/// Behind every face, for the back of something on a wall.
pub(super) const WALL: f32 = -1.;

impl Fitter<'_> {
    /// A number below `n`, the same ones in the same order for the same room.
    pub fn pick(&mut self, n: usize) -> usize {
        // SplitMix64.
        self.chance = self.chance.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut v = self.chance;
        v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((v ^ (v >> 31)) % n as u64) as usize
    }

    fn base(&self) -> f32 {
        self.level as f32 * WALL_HEIGHT
    }

    /// How far the shell stands out of the line of a wall between these places
    /// and heights.
    fn face(&self, wall: Wall, u: Range) -> f32 {
        let z = [0.3, 3.].map(|z| z + self.base());
        let mine = |s: &&Solid| s.axes == SQUARE && (s.drawn || s.stops);
        let faces = self.shell.iter().filter(mine).filter_map(|s| {
            let at = [-1., 1.].map(|k| std::array::from_fn(|i| s.middle[i] + k * s.half[i]));
            let [along, deep] = wall.seen(at);
            let here = overlap([at[0][2], at[1][2]], z) && overlap(along, u);
            (here && deep[0] < 0.1 && deep[1] > 0. && deep[1] < PROUD).then_some(deep[1])
        });
        faces.fold(0., f32::max)
    }

    /// Where a wall is free for something `deep` between these heights, longest
    /// first.
    pub fn free(&self, edge: Edge, deep: f32, z: Range) -> Vec<Place> {
        if !self.solid {
            return Vec::new();
        }
        self.places(edge, deep, z, false)
    }

    /// The same for panels which are so thin that furniture may stand before
    /// them. They only go around what touches the wall.
    pub fn thin(&self, edge: Edge, deep: f32, z: Range) -> Vec<Place> {
        self.places(edge, deep, z, true)
    }

    fn places(&self, edge: Edge, deep: f32, z: Range, thin: bool) -> Vec<Place> {
        let wall = Wall::new(edge, self.floor);
        let [lo, hi] = wall.ends;
        // From one of the walls beside it to the other.
        let beside = |low: bool| {
            let edge = Wall::ALL.into_iter().find(|&e| {
                let w = Wall::new(e, self.floor);
                w.along != wall.along && (w.sign > 0.) == low
            });
            edge.map_or(0., |e| {
                let line = wall.line;
                let end = line + wall.sign * (deep + PROUD);
                self.face(Wall::new(e, self.floor), [line.min(end), line.max(end)])
            })
        };
        let ends = [lo + beside(true), hi - beside(false)];
        let covers: Vec<_> = self
            .blocks
            .iter()
            .filter_map(|b| {
                let [along, from] = wall.seen(b.at);
                let before = if thin { 0.01 } else { b.before };
                let near = from[0] < deep + LINING + before && from[1] > 0.;
                (near && overlap([b.at[0][2], b.at[1][2]], z))
                    .then_some([along[0] - b.beside, along[1] + b.beside])
            })
            .collect();
        let mut out: Vec<_> = envelope::without(ends, &covers)
            .into_iter()
            .map(|u| Place {
                wall,
                u,
                face: self.face(wall, u),
            })
            .collect();
        out.sort_by(|a, b| b.long().total_cmp(&a.long()));
        out
    }

    fn add(&mut self, at: Box3, skins: [Option<Skin>; 6], drawn: bool) {
        let base = self.base();
        let put = |p: [f32; 3]| {
            let p = [p[0], p[1], p[2] + base];
            std::array::from_fn(|i| self.edges.put(i, p[i]))
        };
        let [lo, hi]: Box3 = at.map(put);
        // What is thinner than the grid is not worth its corners.
        if (0..3).any(|i| hi[i] - lo[i] < 0.004) {
            return;
        }
        self.parts.push(Solid {
            stops: !drawn,
            drawn,
            ..Solid::between(self.level, lo, hi, skins)
        });
    }

    fn at(&self, p: &Place, u: Range, d: Range, z: Range) -> Box3 {
        let d = d.map(|d| (p.face + d).max(IN_WALL));
        p.wall.boxed(u, d, z)
    }

    /// A visible part. It stops nobody: `stop` does that for the whole piece,
    /// so that a bookcase takes one box and not one for each book.
    pub fn put(&mut self, p: &Place, u: Range, d: Range, z: Range, stuff: Stuff) {
        let at = self.at(p, u, d, z);
        let [x, y] = [0, 1].map(|i| at[1][i] - at[0][i]);
        self.add(at, stuff.skins(usize::from(y > x)), true);
    }

    /// What the player cannot walk through. Later built-ins go around it.
    pub fn stop(&mut self, p: &Place, u: Range, d: Range, z: Range) {
        let at = self.at(p, u, d, z);
        self.add(at, [None; 6], false);
        self.blocks.push(Block {
            at,
            before: WAY,
            beside: 0.,
            around: WAY,
        });
    }

    /// Whether most of this side has no wall.
    pub fn open(&self, edge: Edge) -> bool {
        let wall = Wall::new(edge, self.floor);
        let gaps = self.gaps.iter().filter(|g| g.0 == edge);
        let long: f32 = gaps.map(|(_, u)| u[1] - u[0]).sum();
        long > (wall.ends[1] - wall.ends[0]) * 0.5
    }

    /// The whole of a wall. Here `d` counts from its line.
    pub fn whole(&self, edge: Edge) -> Place {
        let wall = Wall::new(edge, self.floor);
        Place {
            wall,
            u: wall.ends,
            face: 0.,
        }
    }

    /// Whether nothing of the house is in this box.
    pub fn clear(&self, p: &Place, u: Range, d: Range, z: Range) -> bool {
        let at = self.at(p, u, d, z);
        let meets = |b: &Block| (0..3).all(|i| overlap(b.at.map(|p| p[i]), at.map(|p| p[i])));
        !self.blocks.iter().any(meets)
    }

    /// The middle of a free piece of floor of this size (along the wall, and
    /// away from it) in front of `p`, as near as can be to the middle of it.
    /// `from` is how far it stays from the wall, and it has a way all around.
    pub fn island(&self, p: &Place, size: [f32; 2], from: f32) -> Option<Place> {
        let steps = (p.long() / 0.25) as i32;
        let mid = (p.u[0] + p.u[1]) * 0.5;
        let fits = |u: f32| {
            let u = [u - size[0] * 0.5, u + size[0] * 0.5];
            let d = [from, from + size[1]];
            let at = self.at(p, u, d, [0., 1.]);
            let inside = (0..2).all(|i| {
                at[0][i] > self.floor.min[i] + WAY + 0.1 && at[1][i] < self.floor.max[i] - WAY - 0.1
            });
            let clear = self.blocks.iter().all(|b| {
                let way = b.around;
                let beside =
                    |i: usize| b.at[1][i] + way <= at[0][i] || b.at[0][i] - way >= at[1][i];
                b.at[0][2] > 1. || (0..2).any(beside)
            });
            inside && clear
        };
        // From the middle to both sides.
        let mut all = (0..=steps)
            .flat_map(|i| [i, -i])
            .map(|i| mid + i as f32 * 0.125);
        let u = all.find(|&u| fits(u))?;
        Some(p.cut([u - size[0] * 0.5, u + size[0] * 0.5]))
    }
}

/// Boxes with which a floor of these parts stops the player. One that cannot be
/// made has too many.
fn boxes<'a>(parts: impl Iterator<Item = &'a Solid>, level: usize) -> usize {
    let own = parts.filter(|s| s.stops && s.floor == level);
    let hidden: Vec<_> = own.map(|s| Solid { drawn: false, ..*s }).collect();
    let made = mesh::build(&hidden, true);
    made.map_or(usize::MAX, |m| {
        m.storeys.iter().map(|s| s.obstacles.len()).sum()
    })
}

/// What is in the way of built-ins on one floor.
fn blocks(h: &House, level: usize, bare: &Bare) -> Vec<Block> {
    let shell = &h.shell;
    let base = level as f32 * WALL_HEIGHT;
    let mut out = Vec::new();
    let mut add = |at: Box3, [before, beside, around]: [f32; 3]| {
        out.push(Block {
            at: at.map(|p| [p[0], p[1], p[2] - base]),
            before,
            beside,
            around,
        });
    };
    let flat = |r: Rect, z: Range| {
        let z = z.map(|z| z + base);
        [[r.min[0], r.min[1], z[0]], [r.max[0], r.max[1], z[1]]]
    };
    for d in &h.plans[level].doors {
        add(flat(reef::approach(d), [0., HEAD]), [0., 0., 0.05]);
    }
    for (_, r) in bare.panes.iter().filter(|p| p.0 == level) {
        // The glass is in the wall or outside of it.
        let thin = usize::from(r.max[1] - r.min[1] < r.max[0] - r.min[0]);
        let mut r = *r;
        (r.min[thin], r.max[thin]) = (r.min[thin] - PROUD, r.max[thin] + PROUD);
        add(flat(r, [0., WALL_HEIGHT]), [0., 0.15, 0.05]);
    }
    for (_, _, r) in super::house::standing(shell, &h.plans)
        .into_iter()
        .filter(|t| t.0 == level)
    {
        add(flat(r, [0., WALL_HEIGHT]), [WAY, 0.2, WAY]);
    }
    let stairs = shaft::taken(&shell.climb.shafts, h.plans.len());
    for (_, r) in stairs.into_iter().filter(|s| s.0 == level) {
        add(flat(r, [0., WALL_HEIGHT]), [0.3; 3]);
    }
    for p in shell.furnishings.iter().flatten() {
        let p: &Extra = &p.prop;
        let known = rooms::bounds(p).or_else(|| facade::bounds(p).map(|b| b.1));
        let at = known.unwrap_or_else(|| {
            [-UNKNOWN, UNKNOWN].map(|by| std::array::from_fn(|i| p.at[i] - ORIGIN[i] + by))
        });
        let [low, high] = [at[0][2], at[1][2]].map(|z| z - base);
        if high < RUG || low > WALL_HEIGHT || high < 0. {
            continue;
        }
        // Nobody walks under a lamp close to the wall or before a painting.
        let hangs = low > 0.6;
        add(at, [if hangs { 0.25 } else { WAY }, 0.1, WAY]);
    }
    out
}

/// The rooms of a floor which show most come first, in case that there are not
/// boxes enough for all of them.
fn rank(kind: RoomKind) -> usize {
    use RoomKind::*;
    let order = [
        Library, Kitchen, Living, Bedroom, Bathroom, Dressing, Bar, Cinema, Vault, Study, Dining,
        Gym, Aquarium, Empty,
    ];
    order.iter().position(|k| *k == kind).unwrap_or(order.len())
}

/// Puts built-ins into the rooms of a finished house whose floors are models.
/// Whatever goes wrong here, the house stands without them. What the title
/// refuses later is left out by `models::write`.
pub(super) fn fit(h: &mut House, caps: Caps) {
    if !caps.alone && !(caps.models && every_house()) {
        return;
    }
    let all = catch_unwind(AssertUnwindSafe(|| made(h)));
    let Ok((parts, notes)) = all else {
        h.report.push("nothing built in after a fault".into());
        return;
    };
    h.shell.fabric.built_in = parts.len();
    h.shell.fabric.parts.extend(parts);
    h.report.extend(notes);
}

/// The parts for a house which has none yet, and what it does without.
fn made(h: &House) -> (Vec<Solid>, Vec<String>) {
    let (mut all, mut notes) = (Vec::new(), Vec::new());
    let Some(rooms) = &h.shell.terms.rooms else {
        return (all, notes);
    };
    let interior = &rooms.interior;
    let edges = Edges::of(&h.shell.fabric.parts);
    let bare = Bare::of(&h.shell.pieces, vec![0.; h.plans.len()]);
    for (level, plan) in h.plans.iter().enumerate() {
        let around = blocks(h, level, &bare);
        let mut spaces: Vec<_> = plan.rooms.iter().enumerate().collect();
        spaces.sort_by_key(|(i, r)| (rank(r.spec.kind), *i));
        // Who wants a room empty gets it empty.
        spaces.retain(|(i, r)| interior.furnishes(level, *i, r));
        let mut spaces: Vec<_> = spaces
            .into_iter()
            .map(|(i, r)| Space {
                name: format!("room {}", i + 1),
                kind: Some(r.spec.kind),
                style: interior.style_of(level, i),
                feature: rooms.of(level, i).and_then(|f| {
                    let mut sets = f.sets.iter().flatten().flatten();
                    sets.next().map(|s| s.feature)
                }),
                floor: r.floor,
                chance: (level * 64 + i) as u64,
            })
            .collect();
        spaces.extend(plan.halls.iter().enumerate().map(|(i, r)| Space {
            name: format!("hall {}", i + 1),
            kind: None,
            style: interior.house,
            feature: None,
            floor: *r,
            chance: (level * 64 + 48 + i) as u64,
        }));
        let mut own: Vec<_> = spaces
            .iter()
            .map(|s| s.parts(h, level, &edges, &around, true))
            .collect();
        // The last ones do without if the floor has not boxes enough.
        let mut left = spaces.len();
        loop {
            let parts = h.shell.fabric.parts.iter().chain(own.iter().flatten());
            let Some(over) = boxes(parts, level).checked_sub(BOXES).filter(|n| *n > 0) else {
                break;
            };
            let mut gone = 0;
            while left > 0 && gone < over {
                left -= 1;
                let stops = own[left].iter().filter(|s| s.stops).count();
                if stops == 0 {
                    continue;
                }
                gone += stops;
                own[left] = spaces[left].parts(h, level, &edges, &around, false);
                notes.push(format!(
                    "level {} {}: only panels built in, no boxes left for more",
                    level + 1,
                    spaces[left].name
                ));
            }
            if gone == 0 {
                break;
            }
        }
        all.extend(own.into_iter().flatten());
    }
    (all, notes)
}

/// Something with walls to build on.
struct Space {
    name: String,
    /// None is a hall.
    kind: Option<RoomKind>,
    style: Style,
    feature: Option<Edge>,
    floor: Rect,
    chance: u64,
}

impl Space {
    fn parts(
        &self,
        h: &House,
        level: usize,
        edges: &Edges,
        around: &[Block],
        solid: bool,
    ) -> Vec<Solid> {
        let r = self.floor;
        let near = |b: &&Block| {
            (0..2).all(|i| b.at[0][i] < r.max[i] + PROUD && b.at[1][i] > r.min[i] - PROUD)
        };
        let mut blocks: Vec<_> = around.iter().filter(near).copied().collect();
        let gaps = gaps(&h.plans[level], r);
        blocks.extend(gaps.iter().map(|&(edge, u)| Block {
            at: Wall::new(edge, r).boxed(u, [-PROUD, PROUD], [0., HEAD]),
            before: 0.,
            beside: 0.05,
            around: 0.,
        }));
        let mut fitter = Fitter {
            kind: self.kind,
            style: self.style,
            feature: self.feature,
            high: ceiling(h, level, r.center()),
            solid,
            level,
            floor: r,
            shell: &h.shell.fabric.parts,
            edges,
            blocks,
            gaps,
            chance: self.chance,
            parts: Vec::new(),
        };
        joinery::fit(&mut fitter);
        fitter.parts
    }
}

/// How high the ceiling is over this place of a floor.
fn ceiling(h: &House, level: usize, [x, y]: [f32; 2]) -> f32 {
    let base = level as f32 * WALL_HEIGHT;
    let over = h.shell.fabric.parts.iter().filter(|s| {
        let [dx, dy] = [(s.middle[0] - x).abs(), (s.middle[1] - y).abs()];
        s.drawn && s.axes == SQUARE && dx < s.half[0] && dy < s.half[1]
    });
    let under = over.map(|s| s.middle[2] - s.half[2] - base);
    under.filter(|z| *z > 2.5).fold(WALL_HEIGHT, f32::min)
}

/// Where the sides of a hall have neither wall nor door.
fn gaps(plan: &Plan, r: Rect) -> Vec<(Edge, Range)> {
    let mut out = Vec::new();
    for edge in Wall::ALL {
        let wall = Wall::new(edge, r);
        let closed = plan.walls.iter().chain(plan.doors.iter().map(|d| &d.span));
        let on = |s: &&Span| {
            usize::from(s.axis == Axis::Y) == wall.along && (s.at - wall.line).abs() < 0.01
        };
        let walls: Vec<_> = closed.filter(on).map(|s| [s.low, s.high]).collect();
        let open = envelope::without(wall.ends, &walls).into_iter();
        out.extend(open.filter(|u| u[1] - u[0] > 0.01).map(|u| (edge, u)));
    }
    out
}

#[cfg(test)]
#[path = "shopmansionbuiltin_tests.rs"]
pub(super) mod tests;
