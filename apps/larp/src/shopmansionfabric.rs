//! The solid parts of a finished shell, for one model per floor in place of its
//! leaves. The builder notes a part wherever it decides what a leaf has to
//! cover, so both have the same faces and the same openings. Glass, doors,
//! lamps and furniture are no parts and stay objects.
//!
//! Everything is in the metres of the drawing, neither mirrored nor turned.
use super::super::mansionplan::{Rect, shaft::Shaft};
use super::super::onemodel::mesh::{self, SQUARE};
pub(super) use super::super::onemodel::mesh::{Skin, Solid};
use super::sheet::{Pane, Stone};
use super::{
    Extra, Shell, WALL_HEIGHT, climb, cloth, envelope::grown, facade, flightmesh, jamb, mm3,
};

type Range = [f32; 2];

/// What stands for the leaves of a house.
#[derive(Clone, Debug, Default)]
pub(super) struct Fabric {
    pub parts: Vec<Solid>,
    /// How many of the parts are built-in furniture. These are the last ones.
    pub built_in: usize,
    /// Those leaves, with the hidden walls and the stairs.
    leaves: Vec<Extra>,
    /// The glass of the stairs beside their parts.
    glass: Vec<Extra>,
}

/// How a stone looks on a part. All cuts of a stone show the same one.
pub(super) fn look(stone: Stone) -> mesh::Look {
    use mesh::Look;
    match stone {
        Stone::Grey => Look::Grey,
        Stone::Pale | Stone::Pale106 | Stone::Pale97 | Stone::Pale84 | Stone::SlimPale => {
            Look::Pale
        }
        Stone::Walnut | Stone::SlimWalnut => Look::Walnut,
        Stone::Plaster => Look::Plaster,
        Stone::Blind => Look::Cloth,
        Stone::Timber => Look::Timber,
    }
}

/// The picture of a leaf of this scale. It lies as the leaf does.
pub(super) fn skin(stone: Stone, k: f32, lies: bool) -> Skin {
    Skin {
        look: look(stone),
        k,
        turned: lies,
    }
}

/// The white veined marble as high as a storey.
pub(super) fn veined(k: f32) -> Skin {
    Skin {
        look: mesh::Look::Veined,
        k,
        turned: true,
    }
}

/// The white post.
pub(super) fn white(k: f32) -> Skin {
    Skin {
        look: mesh::Look::White,
        k,
        turned: false,
    }
}

/// The storey whose model shows what lies at this height. A deck belongs to
/// the floor on it, and a roof to the one under it.
pub(super) fn storey(z: f32) -> usize {
    ((z + 0.1) / WALL_HEIGHT).max(0.) as usize
}

/// A flat part from `low` to `high`.
pub(super) fn slab(floor: usize, r: Rect, [low, high]: Range, skin: Skin) -> Solid {
    Solid::between(
        floor,
        [r.min[0], r.min[1], low],
        [r.max[0], r.max[1], high],
        [Some(skin); 6],
    )
}

/// The box around a piece which stands square to the house, cut off at the
/// heights `up`.
pub(super) fn around(p: &Extra, up: Range, skin: Skin) -> Option<Solid> {
    let (_, [mut lo, mut hi]) = facade::bounds(p)?;
    (lo[2], hi[2]) = (lo[2].max(up[0]), hi[2].min(up[1]));
    let floor = storey((up[0] + up[1]) * 0.5);
    (lo[2] < hi[2]).then(|| Solid::between(floor, lo, hi, [Some(skin); 6]))
}

/// Corners of a part which is square to the house.
pub(super) fn corners(s: &Solid) -> [[f32; 3]; 2] {
    [-1., 1.].map(|sign| std::array::from_fn(|i| s.middle[i] + sign * s.half[i]))
}

/// Cuts `hole` out of every flat part between two heights. The sides around it
/// are never drawn, because the lining of the stairs stands before them.
fn open(parts: &mut Vec<Solid>, hole: Rect, up: Range) {
    let mut out = Vec::with_capacity(parts.len() + 8);
    for s in std::mem::take(parts) {
        let [lo, hi] = corners(&s);
        let flat = s.axes == SQUARE && lo[2] > up[0] && hi[2] < up[1];
        if !flat || (0..2).any(|i| hi[i] <= hole.min[i] || lo[i] >= hole.max[i]) {
            out.push(s);
            continue;
        }
        // On the street and the garden side from end to end, then beside it.
        let mid = [lo[1].max(hole.min[1]), hi[1].min(hole.max[1])];
        for (axis, high, [a, b]) in [
            (1, false, [lo[0], hi[0]]),
            (1, true, [lo[0], hi[0]]),
            (0, false, mid),
            (0, true, mid),
        ] {
            let (mut from, mut to, mut skins) = (lo, hi, s.skins);
            (from[1 - axis], to[1 - axis]) = (a, b);
            if high {
                from[axis] = hole.max[axis];
            } else {
                to[axis] = hole.min[axis];
            }
            skins[2 * axis + usize::from(!high)] = None;
            if axis == 0 {
                (skins[2], skins[3]) = (None, None);
            }
            if (0..2).all(|i| to[i] - from[i] > LEAST) {
                out.push(Solid {
                    middle: std::array::from_fn(|i| (from[i] + to[i]) * 0.5),
                    half: std::array::from_fn(|i| (to[i] - from[i]) * 0.5),
                    skins,
                    ..s
                });
            }
        }
    }
    *parts = out;
}

/// A wall or a roof which ends in the plane of a pane ends a finger before it.
/// Else its end flickers with the glass over it.
fn end_before(s: &mut Solid, [lo, hi]: [[f32; 3]; 2]) {
    const CLEAR: f32 = 0.015;
    let n = usize::from(hi[1] - lo[1] < hi[0] - lo[0]);
    let at = (lo[n] + hi[n]) * 0.5;
    let [a, b] = corners(s);
    let beside = |i: usize| b[i] <= lo[i] || a[i] >= hi[i];
    // The wall of the pane itself is thinner. Its halves meet in this plane.
    if s.axes != SQUARE || s.half[n] < 0.1 || beside(1 - n) || beside(2) {
        return;
    }
    for (face, sign) in [(a[n], 1.), (b[n], -1.)] {
        let more = CLEAR - (face - at) * sign;
        // Up to as far on the other side of the plane.
        if more > 0. && more < 2. * CLEAR {
            s.middle[n] += sign * more * 0.5;
            s.half[n] -= more * 0.5;
        }
    }
}

/// A strip narrower than this is left out.
const LEAST: f32 = 0.006;

/// A step before the front door. It goes on down to `low` and back to `back`.
pub(super) fn step(p: &Extra, low: f32, back: f32) -> Option<Solid> {
    if p.model != mm3(jamb::MODEL) {
        return None;
    }
    let (_, [mut lo, mut hi]) = facade::bounds(p)?;
    lo[2] = low;
    hi[1] = hi[1].max(back);
    let skin = Skin {
        turned: false,
        ..veined(p.scale)
    };
    Some(Solid::between(0, lo, hi, [Some(skin); 6]))
}

/// The same parts with left and right exchanged, for a house which was laid out
/// the other way round (`site::Stand`). No box becomes its mirror image.
pub(super) fn mirrored(parts: &[Solid]) -> Vec<Solid> {
    let one = |s: &Solid| {
        let mut out = *s;
        out.middle[0] = -out.middle[0];
        out.axes.iter_mut().for_each(|a| a[0] = -a[0]);
        // Its own X the other way, which makes the axes right-handed again.
        out.axes[0] = out.axes[0].map(|v| if v == 0. { 0. } else { -v });
        out.axes.iter_mut().flatten().for_each(|v| *v += 0.);
        out.skins.swap(0, 1);
        out
    };
    parts.iter().map(one).collect()
}

impl Fabric {
    /// What is built in, if anything is.
    pub fn furniture(&self) -> &[Solid] {
        &self.parts[self.parts.len().saturating_sub(self.built_in)..]
    }

    /// For a house which was made without them.
    pub fn take_furniture(&mut self) {
        let shell = self.parts.len().saturating_sub(self.built_in);
        self.parts.truncate(shell);
        self.built_in = 0;
    }

    /// The shell is finished with its stairs. All of these pieces are parts but
    /// for its panes and those which are `kept`. The stairs have other panes.
    pub fn replace(&mut self, pieces: &[Extra], kept: &[Extra]) {
        let own = |p: &Extra| Pane::of(p.model).is_some() || kept.contains(p);
        let leaves = pieces.iter().filter(|p| !own(p));
        self.leaves = leaves.copied().collect();
        for p in pieces.iter().filter(|p| Pane::of(p.model).is_some()) {
            if let Some((_, pane)) = facade::bounds(p) {
                self.parts.iter_mut().for_each(|s| end_before(s, pane));
            }
        }
    }

    /// The smooth ceiling of a floor with its face at `z`. The shadow gap along
    /// the outside walls is the narrowest one of the blinds.
    pub fn ceiling(&mut self, level: usize, house: Rect, z: f32, blinds: &[Extra]) {
        let Some(first) = blinds.first() else { return };
        let r = grown(house, [-cloth::GAPS[0]; 4]);
        // Up into the deck, which stops what this one does not.
        let up = [z, z + cloth::UNDER + 0.003];
        self.parts.push(Solid {
            stops: false,
            ..slab(
                level,
                r,
                up,
                skin(Stone::Blind, first.scale, lies(first, Stone::Blind)),
            )
        });
        self.leaves.extend(blinds);
    }

    /// The floor of a room in another stone, with its face at `z`. It lies on
    /// the one of the house, which stops the player.
    pub fn floor(&mut self, level: usize, laid: &[Extra], stone: Stone, z: f32) {
        let boxes = laid
            .iter()
            .filter_map(facade::bounds)
            .map(|(_, [a, b])| Rect {
                min: [a[0], a[1]],
                max: [b[0], b[1]],
            });
        let (Some(r), Some(first)) = (boxes.reduce(Rect::union), laid.first()) else {
            return;
        };
        let base = level as f32 * WALL_HEIGHT;
        self.parts.push(Solid {
            stops: false,
            ..slab(
                level,
                r,
                [base + 0.01, base + z],
                skin(stone, first.scale, lies(first, stone)),
            )
        });
        self.leaves.extend(laid);
    }

    /// Cuts the stairs out of the decks and puts their parts in. `under` is the
    /// face of the ceiling over the deck above it, for each flight, and `rail`
    /// the side of their rail as for `ship::flight`.
    pub fn climb(&mut self, shafts: &[Shaft], under: &[f32], rail: f32) {
        for (level, (&shaft, &under)) in shafts.iter().zip(under).enumerate() {
            let top = (level + 1) as f32 * WALL_HEIGHT;
            // From under the smooth ceiling to over the floor of a room.
            let deck = [top - 0.6, top + 0.1];
            open(&mut self.parts, flightmesh::hole(shaft), deck);
            self.parts
                .extend(flightmesh::parts(shaft, level, under, rail));
            let glass = flightmesh::glass().into_iter();
            self.glass
                .extend(glass.map(|p| climb::stage(shaft, level, p)));
        }
    }

    /// Puts the edges of the hidden parts in the walls onto those of the drawn
    /// parts less than 2 mm away. `mesh::build` makes one edge of both, and
    /// that moved what one sees by up to 2 mm.
    pub fn align(&mut self) {
        use mesh::{JOIN, STEP};
        // Both ends of a part along an axis of the house, in steps.
        let ends = |s: &Solid, i: usize, half: f32| {
            let [middle, half] = [s.middle[i], half].map(|v| f64::from(v) / STEP);
            [middle - half, middle + half].map(|v| v.round() as i32)
        };
        let mut edges = [const { Vec::new() }; 3];
        for s in self.parts.iter().filter(|s| s.drawn) {
            for (i, edges) in edges.iter_mut().enumerate() {
                // Of a tilted part only the axis which stays level has edges.
                let own = (0..3).find(|&j| s.axes[j][i].abs() > 1. - 1e-6);
                edges.extend(own.into_iter().flat_map(|j| ends(s, i, s.half[j])));
            }
        }
        // The guards beside the glass of the stairs are 1 cm thick and stay.
        let thick = |s: &Solid| s.half.iter().all(|h| *h > 0.02);
        let hidden = |s: &&mut Solid| !s.drawn && s.axes == SQUARE && thick(s);
        for s in self.parts.iter_mut().filter(hidden) {
            for (i, edges) in edges.iter().enumerate() {
                let own = ends(s, i, s.half[i]);
                let [lo, hi] = own.map(|v| {
                    let nearest = edges.iter().min_by_key(|e| (**e - v).abs());
                    *nearest.filter(|e| (**e - v).abs() < JOIN).unwrap_or(&v)
                });
                if [lo, hi] != own {
                    s.middle[i] = (f64::from(lo + hi) * 0.5 * STEP) as f32;
                    s.half[i] = (f64::from(hi - lo) * 0.5 * STEP) as f32;
                }
            }
        }
    }

    /// Whether a point of the drawing is in a part which stops the player.
    pub fn within(&self, p: [f32; 3]) -> bool {
        let solid = |s: &&Solid| s.stops && s.axes == SQUARE;
        let holds = |s: &Solid| (0..3).all(|i| (p[i] - s.middle[i]).abs() < s.half[i]);
        self.parts.iter().filter(solid).any(holds)
    }

    /// The pieces of a house which stay objects. A pane stops the player by
    /// itself, since the hidden wall behind it is no part.
    pub fn rest<'a>(&'a self, s: &'a Shell) -> impl Iterator<Item = Extra> + 'a {
        let own = s.pieces.iter().filter(|p| !self.leaves.contains(p));
        own.chain(&self.glass).map(|&p| Extra {
            collision: p.collision || Pane::of(p.model).is_some(),
            ..p
        })
    }
}

/// Does the second side of a flat leaf (`Stone::size`) follow X? That is the
/// longer one, but of a blind the shorter.
fn lies(p: &Extra, stone: Stone) -> bool {
    let [first, second] = stone.size();
    let long = |[a, b]: [[f32; 3]; 2]| b[0] - a[0] > b[1] - a[1];
    facade::bounds(p).is_some_and(|b| long(b.1) == (second > first))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::super::mansionplan::{Axis, Plan};
    use super::super::super::plots::PLOTS;
    use super::super::choice::Style;
    use super::super::flightmesh::hole;
    use super::super::house::{
        self, Choices, House,
        tests::{GAME, control},
    };
    use super::super::interior::Interior;
    use super::super::plot::on;
    use super::super::property::drawings;
    use super::super::site::Site;
    use super::super::site::turned;
    use super::super::{ORIGIN, envelope::FLANK, explicit, floor, luxe, sheet};
    use super::*;

    /// Least distance between two edges which one tells apart in a wall.
    const EDGE: f32 = 0.04;
    /// A face may differ by this. Leaves which overlap lie up to 15 mm behind
    /// each other, and a part has one face.
    const SAME: f32 = 0.0155;

    /// A box in its own axes.
    #[derive(Debug)]
    pub(in super::super) struct Body {
        pub middle: [f32; 3],
        pub half: [f32; 3],
        pub axes: [[f32; 3]; 3],
        /// What it is a leaf of.
        pub of: Option<Extra>,
    }

    impl Body {
        pub fn leaf(p: &Extra) -> Option<Self> {
            let (_, around) = facade::bounds(p)?;
            let (mut from, mut raw) = (
                *p,
                facade::loaded(p.model)?.1.map(|c| c.map(|v| v * p.scale)),
            );
            // What stands out of a broad leaf is its grain. Its face lies lower.
            if [Stone::Grey, Stone::Pale]
                .iter()
                .any(|s| p.model == mm3(s.broad()))
            {
                raw[1][0] = Stone::Pale.broad_middle()[0] * p.scale;
            }
            // Uneven stone underfoot is drawn over the face of its box.
            let grey = [Stone::Grey.model(), Stone::Grey.broad()].map(mm3);
            let up = turned(Stone::Grey.normal(), p)[2] > 0.99;
            if grey.contains(&p.model) && up {
                raw[1][0] += Stone::Grey.rise()[0] * p.scale;
            }
            if p.model == mm3(sheet::BLIND) {
                // Its cloth, without the boxes along its long edges.
                raw = around;
                raw[0][2] += sheet::BOX[0] * p.scale;
                (from.heading, from.tilt, from.pitch) = (0., 0., 0.);
            }
            let middle: [f32; 3] = std::array::from_fn(|i| (raw[0][i] + raw[1][i]) * 0.5);
            let from = if p.model == mm3(sheet::BLIND) {
                from
            } else {
                explicit(p)
            };
            let place = if p.model == mm3(sheet::BLIND) {
                middle
            } else {
                let q = turned(middle, &from);
                std::array::from_fn(|i| q[i] + from.at[i] - ORIGIN[i])
            };
            Some(Self {
                middle: place,
                half: std::array::from_fn(|i| (raw[1][i] - raw[0][i]) * 0.5),
                axes: std::array::from_fn(|i| {
                    turned(std::array::from_fn(|j| f32::from(u8::from(i == j))), &from)
                }),
                of: Some(*p),
            })
        }

        /// How far a ray runs before it meets this.
        pub fn meets(&self, from: [f32; 3], way: [f32; 3], most: f32) -> Option<f32> {
            let mut span = [0., most];
            for i in 0..3 {
                let dot = |v: [f32; 3]| (0..3).map(|j| v[j] * self.axes[i][j]).sum::<f32>();
                let at = dot(std::array::from_fn(|j| from[j] - self.middle[j]));
                let (by, half) = (dot(way), self.half[i]);
                if by.abs() < 1e-5 {
                    if at.abs() >= half {
                        return None;
                    }
                    continue;
                }
                let [a, b] = [(-half - at) / by, (half - at) / by];
                span = [span[0].max(a.min(b)), span[1].min(a.max(b))];
            }
            (span[0] < span[1]).then_some(span[0])
        }

        /// Its largest reach along an axis of the house.
        fn reach(&self, i: usize) -> f32 {
            (0..3).map(|j| (self.axes[j][i] * self.half[j]).abs()).sum()
        }
    }

    /// What one sees of the leaves for which the parts stand.
    fn leaves(h: &House) -> Vec<Body> {
        let hidden = [luxe::PLAIN, floor::MODEL, "prop_am_wall_partition_01a"].map(mm3);
        let seen = h.shell.fabric.leaves.iter();
        let seen = seen.filter(|p| h.shell.pieces.contains(p) && !hidden.contains(&p.model));
        seen.filter_map(Body::leaf).collect()
    }

    fn parts(h: &House) -> Vec<Body> {
        let seen = h.shell.fabric.parts.iter().filter(|s| s.drawn);
        seen.map(|s| Body {
            middle: s.middle,
            half: s.half,
            axes: s.axes,
            of: None,
        })
        .collect()
    }

    /// How far a ray along `axis` runs before it meets one of these.
    fn meets(all: &[Body], from: [f32; 3], axis: usize, sign: f32, most: f32) -> Option<f32> {
        let mut way = [0.; 3];
        way[axis] = sign;
        let near = all.iter().filter_map(|b| b.meets(from, way, most));
        near.reduce(f32::min)
    }

    /// Lines of sight to the walls, the floors and the ceilings of a house:
    /// what they look at, where they begin, their axis and their direction.
    fn sights(plans: &[Plan], shafts: &[Shaft]) -> Vec<(String, [f32; 3], usize, f32, f32)> {
        let mut out = Vec::new();
        let steps = |a: f32, b: f32, by: f32| {
            let n = ((b - a) / by) as usize;
            (0..=n).map(move |i| a + 0.013 + (b - a - 0.026) * i as f32 / n.max(1) as f32)
        };
        for (level, plan) in plans.iter().enumerate() {
            let base = level as f32 * WALL_HEIGHT;
            let stairs: Vec<_> = shafts
                .iter()
                .enumerate()
                .filter(|(i, _)| *i == level || i + 1 == level)
                .map(|(_, s)| grown(s.end(true).barrier.union(hole(*s)), [0.3; 4]))
                .collect();
            let clear = |x: f32, y: f32| {
                let on = |r: &Rect| r.min[0] < x && x < r.max[0] && r.min[1] < y && y < r.max[1];
                !stairs.iter().any(on)
            };
            let house = plan.house;
            let mut look = |what: String, at: [f32; 3], axis: usize, sign: f32, far: f32| {
                let mut end = at;
                end[axis] += sign * far;
                if clear(at[0], at[1]) && clear(end[0], end[1]) {
                    out.push((what, at, axis, sign, far));
                }
            };
            // Both sides of every outside wall.
            for (axis, sign) in [(1, 1.), (1, -1.), (0, 1.), (0, -1.)] {
                let line = if sign > 0. { house.min } else { house.max }[axis];
                for x in steps(house.min[1 - axis] - 0.1, house.max[1 - axis] + 0.1, 0.11) {
                    for up in [0.3, 1.3, 2.4, 3.2] {
                        for (name, from) in [("outside", -1.6), ("inside", 1.2)] {
                            let mut at = [x, x, base + up];
                            at[axis] = line + sign * from;
                            let [a, b] = [house.min, house.max].map(|p| p[1 - axis]);
                            // The corner between the inner faces is hollow as
                            // leaves.
                            if a < x && x < a + 0.16 || b - 0.16 < x && x < b {
                                continue;
                            }
                            let within = x > a && x < b;
                            if from > 0. && !within {
                                continue;
                            }
                            let far = if from > 0. { 1.4 } else { 1.8 };
                            let what = format!("{name} of the wall, floor {level}");
                            look(what, at, axis, if from > 0. { -sign } else { sign }, far);
                        }
                    }
                }
            }
            // Both sides of every wall between rooms.
            for w in &plan.walls {
                let i = usize::from(w.axis == Axis::Y);
                let inner = w.at > house.min[1 - i] + 0.05 && w.at < house.max[1 - i] - 0.05;
                // Not in the stone of an outside wall.
                let ends = [
                    w.low.max(house.min[i] + 0.2),
                    w.high.min(house.max[i] - 0.2),
                ];
                // Nor in a wall which runs across.
                let crosses = |x: f32| {
                    let mut others = plan.walls.iter().filter(|q| q.axis != w.axis);
                    others.any(|q| (q.at - x).abs() < 0.16)
                };
                let inner = inner && ends[0] < ends[1];
                let all = steps(ends[0], ends[1], 0.17);
                for x in all.filter(|&x| inner && !crosses(x)) {
                    for up in [0.3, 1.3, 2.4, 3.2] {
                        for sign in [1., -1.] {
                            let mut at = [x, x, base + up];
                            at[1 - i] = w.at - sign * 0.6;
                            look(format!("inside wall, floor {level}"), at, 1 - i, sign, 0.6);
                        }
                    }
                }
            }
            // Down on the floors and up to the ceilings, the terrace included.
            for x in steps(house.min[0] - 0.3, house.max[0] + 0.3, 0.31) {
                for y in steps(house.min[1] - 1.7, house.max[1] + 1.7, 0.31) {
                    // The parts are solid from the face outside to the one inside.
                    let line = |v: f32, i: usize| {
                        (v - house.min[i]).abs() < 0.16 || (v - house.max[i]).abs() < 0.16
                    };
                    if line(x, 0) || line(y, 1) {
                        continue;
                    }
                    look(format!("floor {level}"), [x, y, base + 0.25], 2, -1., 0.7);
                    look(format!("ceiling {level}"), [x, y, base + 2.2], 2, 1., 1.8);
                }
            }
        }
        let first = &plans[0];
        if !first.garage.bays.is_empty() {
            let r = first.garage.floor;
            for x in steps(r.min[0] + 0.2, r.max[0] - 0.2, 0.31) {
                for y in steps(r.min[1] + 0.2, r.max[1] - 0.2, 0.31) {
                    out.push(("garage floor".into(), [x, y, 0.25], 2, -1., 0.7));
                    out.push(("garage ceiling".into(), [x, y, 2.2], 2, 1., 1.8));
                }
            }
            let house = grown(first.house, [0.3; 4]);
            let on = |r: Rect, [x, y, _]: [f32; 3]| {
                r.min[0] < x && x < r.max[0] && r.min[1] < y && y < r.max[1]
            };
            for (axis, sign) in [(1, 1.), (1, -1.), (0, 1.), (0, -1.)] {
                let line = if sign > 0. { r.min } else { r.max }[axis];
                for x in steps(r.min[1 - axis] + 0.2, r.max[1 - axis] - 0.2, 0.13) {
                    for up in [0.3, 1.7, 3.] {
                        let mut at = [x, x, up];
                        at[axis] = line - sign * 0.8;
                        if !on(house, at) {
                            out.push(("outside of the garage".into(), at, axis, sign, 1.));
                        }
                        at[axis] = line + sign * 0.8;
                        out.push(("inside of the garage".into(), at, axis, -sign, 1.));
                    }
                }
            }
        }
        out
    }

    /// Where the leaves and the parts of a house differ.
    fn differ(h: &House) -> (usize, Vec<String>) {
        let (old, new) = (leaves(h), parts(h));
        let all = sights(&h.plans, &h.shell.climb.shafts);
        let n = all.len();
        let (mut out, mut wider, mut edges) = (Vec::new(), 0, 0);
        for (what, at, axis, sign, far) in all {
            let look = |at: [f32; 3]| {
                let [a, b] = [&old, &new].map(|all| meets(all, at, axis, sign, far));
                let near = |v: f32| v > far - SAME;
                let same = match (a, b) {
                    (Some(a), Some(b)) => (a - b).abs() < SAME,
                    (None, None) => true,
                    (Some(v), None) | (None, Some(v)) => near(v),
                };
                (a, b, same)
            };
            let (a, b, same) = look(at);
            if same {
                continue;
            }
            let beside = |by: f32| {
                (0..3)
                    .filter(move |&i| i != axis && (i < 2 || axis == 2))
                    .flat_map(move |i| {
                        [-by, by].map(|by| {
                            let mut at = at;
                            at[i] += by;
                            at
                        })
                    })
            };
            // The stone behind a timber pier runs out over the glass to hide its
            // raw back. A part has none, so there is more glass beside it.
            let flank = a.is_some()
                && b.is_none()
                && axis < 2
                && what.contains("of the wall")
                && beside(FLANK + 0.01).any(|at| meets(&new, at, axis, sign, far).is_some());
            // Leaves end a finger beyond or before each other.
            if flank {
                wider += 1;
            } else if beside(EDGE).any(|at| look(at).2) {
                edges += 1;
            } else {
                out.push(format!(
                    "{what} at {at:.2?} along {axis} by {sign}: {a:.3?} and {b:.3?}"
                ));
            }
        }
        println!("{wider} of {n} sights look through more glass, {edges} at an edge");
        (n, out)
    }

    /// Walls which end less than 1 cm inside of what lies under and over them.
    /// The outer sheet of a garage which comes out in front of the house stands
    /// up to 14 cm before the edge of its lid, as its leaf does, and the lid may
    /// end 1.5 cm before a pane.
    fn loose(parts: &[Solid]) -> Vec<String> {
        let solid = || parts.iter().filter(|s| s.stops && s.axes == SQUARE);
        let flat: Vec<_> = solid().filter(|s| s.half[2] < 0.3).map(corners).collect();
        let mut out = Vec::new();
        for s in solid().filter(|s| s.half[2] > 1.2) {
            let [lo, hi] = corners(s);
            // How far beside the nearest of them it stands.
            let off = |z: f32| {
                let level = flat
                    .iter()
                    .filter(|[a, b]| a[2] < z + 0.001 && z - 0.001 < b[2]);
                let beside = level.map(|[a, b]| {
                    let by = |i: usize| (a[i] - s.middle[i]).max(s.middle[i] - b[i]);
                    by(0).max(by(1))
                });
                beside.fold(f32::INFINITY, f32::min)
            };
            let top = off(hi[2] - 0.01);
            if top > 0.16 {
                out.push(format!("top of {lo:.3?} {hi:.3?} by {top:.3}"));
            }
            // A garage goes down into the ground.
            let foot = off(lo[2] + 0.01);
            if foot > 0.05 && lo[2] > -0.2 {
                out.push(format!("foot of {lo:.3?} {hi:.3?} by {foot:.3}"));
            }
        }
        out
    }

    /// Faces of the parts which can be seen and lie closer than this to the
    /// plane of a pane in front of them would flicker. Returns how close the
    /// nearest one is, and which are too close.
    fn flush(parts: &[Solid], pieces: &[Extra]) -> (f32, Vec<String>) {
        /// The largest pane is 5.4 times its natural size, and its glass was hit
        /// up to 6 mm from its middle.
        const NEAR: f32 = 0.010;
        const STEP: f32 = 0.1;
        let boxes: Vec<_> = parts
            .iter()
            .filter(|s| s.drawn && s.axes == SQUARE)
            .map(corners)
            .collect();
        let (mut least, mut out) = (f32::INFINITY, Vec::new());
        for p in pieces.iter().filter(|p| Pane::of(p.model).is_some()) {
            let (_, [lo, hi]) = facade::bounds(p).unwrap();
            let n = usize::from(hi[1] - lo[1] < hi[0] - lo[0]);
            let at = (lo[n] + hi[n]) * 0.5;
            for [a, b] in &boxes {
                for (face, sign) in [(a[n], -1.), (b[n], 1.)] {
                    let off = (face - at).abs();
                    if off >= least.max(NEAR) {
                        continue;
                    }
                    let i = 1 - n;
                    let from = [a[i].max(lo[i]), a[2].max(lo[2])];
                    let to = [b[i].min(hi[i]), b[2].min(hi[2])];
                    let count = [0, 1].map(|j| ((to[j] - from[j]) / STEP).ceil().max(0.) as usize);
                    let shows = |k: usize| {
                        let mut q = [0.; 3];
                        q[n] = face + sign * 0.001;
                        for (j, (axis, k)) in [(i, k % count[0]), (2, k / count[0])]
                            .into_iter()
                            .enumerate()
                        {
                            let part = (k as f32 + 0.5) / count[j] as f32;
                            q[axis] = from[j] + (to[j] - from[j]) * part;
                        }
                        let within =
                            |[c, d]: &&[[f32; 3]; 2]| (0..3).all(|j| c[j] < q[j] && q[j] < d[j]);
                        (!boxes.iter().any(|b| within(&b))).then_some(q)
                    };
                    let seen = (0..count[0] * count[1]).find_map(shows);
                    if let Some(q) = seen {
                        least = least.min(off);
                        if off < NEAR {
                            out.push(format!("{off:.4} m from the glass {lo:.3?} {hi:.3?} at {q:.3?}, the part {a:.3?} {b:.3?}"));
                        }
                    }
                }
            }
        }
        (least, out)
    }

    #[test]
    fn a_mirrored_house_has_mirrored_parts() {
        let h = house::resolve(&control(), Choices::default(), Site::SURVEY, GAME).unwrap();
        let parts = &h.shell.fabric.parts;
        let other = mirrored(parts);
        let mut faces = 0;
        for (a, b) in parts.iter().zip(&other) {
            assert_eq!(a.axes == SQUARE, b.axes == SQUARE);
            // Every face lies where the mirror shows it, with the same look.
            for side in 0..6 {
                let face = |s: &Solid, side: usize| -> [f32; 3] {
                    let by = if side % 2 == 0 { -1. } else { 1. } * s.half[side / 2];
                    std::array::from_fn(|i| s.middle[i] + by * s.axes[side / 2][i])
                };
                let [x, y, z] = face(a, side);
                let same = if side < 2 { 1 - side } else { side };
                let there = face(b, same);
                let off = [x + there[0], y - there[1], z - there[2]];
                assert!(off.iter().all(|v| v.abs() < 1e-4), "{a:?} {b:?}");
                assert_eq!(a.skins[side], b.skins[same]);
                faces += 1;
            }
        }
        assert!(faces > 600);
        assert_eq!(&mirrored(&other), parts);
    }

    /// Every drawing on one real plot: `part` of `parts` of them.
    fn on_plot(id: &str, part: usize, parts: usize) {
        let plot = PLOTS.iter().find(|p| p.id == id).unwrap();
        let drawn = drawings()
            .into_iter()
            .map(|d| (format!("{}", d.seed), d.plans));
        let named = [("control".to_string(), control())];
        let (mut seen, mut wrong) = (0, 0);
        for (name, plans) in named.into_iter().chain(drawn).skip(part).step_by(parts) {
            let Ok(l) = on(plot, &plans) else { continue };
            let Ok(h) = house::resolve(&plans, Choices::default(), l.site, GAME) else {
                continue;
            };
            let (n, out) = differ(&h);
            let fabric = &h.shell.fabric;
            // As the game gets them, so a mirrored house is built mirrored.
            let (solids, rest) = h.parts();
            let (rest, all) = (rest.len(), h.shell.pieces.len());
            let floors = h.plans.len();
            println!(
                "{id} {name}: {floors} floors, {} of {n} sights differ, {} parts, {rest} of {all} objects stay",
                out.len(),
                fabric.parts.len()
            );
            for w in out.iter().take(12) {
                println!("  {w}");
            }
            let begin = std::time::Instant::now();
            let built = match mesh::build(&solids, true) {
                Ok(b) => b,
                Err(e) => {
                    println!("{id} {name}: {e}");
                    let thin = |s: &&Solid| s.half.iter().any(|h| *h < 0.0035);
                    for s in fabric.parts.iter().filter(thin) {
                        println!("  thin {:.4?} {:.4?} {:?}", s.middle, s.half, s.skins);
                    }
                    wrong += 1;
                    continue;
                }
            };
            let took = begin.elapsed().as_millis();
            for s in &built.storeys {
                // The file of a model takes no other boxes.
                let tilted = s.obstacles.iter().filter(|o| o.axes != SQUARE);
                wrong += tilted.count();
                let corners: usize = s.meshes.iter().map(|m| m.1.vertices.len()).sum();
                let boxes = s.obstacles.len();
                println!(
                    "  floor {}: {boxes} boxes, {corners} corners in {} looks",
                    s.floor,
                    s.meshes.len()
                );
            }
            println!("  {took} ms");
            let loose = loose(&fabric.parts);
            for w in loose.iter().take(6) {
                println!("  loose {w}");
            }
            let (least, flush) = flush(&fabric.parts, &h.shell.pieces);
            println!("  the nearest face to a pane is {least:.4} m away");
            for w in flush.iter().take(6) {
                println!("  flush {w}");
            }
            wrong += out.len() + loose.len() + flush.len();
            seen += 1;
        }
        assert!(seen > 5 && wrong == 0, "{wrong} in {seen} houses");
    }

    #[test]
    fn parts_look_like_the_leaves_at_watson_a() {
        on_plot("watson", 0, 2);
    }

    #[test]
    fn parts_look_like_the_leaves_at_watson_b() {
        on_plot("watson", 1, 2);
    }

    #[test]
    fn parts_look_like_the_leaves_at_westkey_a() {
        on_plot("westkey", 0, 2);
    }

    #[test]
    fn parts_look_like_the_leaves_at_westkey_b() {
        on_plot("westkey", 1, 2);
    }

    #[test]
    fn parts_look_like_the_leaves_in_every_style() {
        for style in Style::ALL {
            let mut interior = Interior::default();
            interior.style = Some(style);
            let choices = Choices::styled(None, interior);
            let h = house::resolve(&control(), choices, Site::SURVEY, GAME).unwrap();
            let (n, out) = differ(&h);
            println!(
                "{style:?}: {} of {n} sights differ, {} parts",
                out.len(),
                h.shell.fabric.parts.len()
            );
            for w in out.iter().take(12) {
                println!("  {w}");
            }
            assert!(out.is_empty(), "{style:?}: {}", out.len());
        }
    }
}
