//! The ceiling of a floor: roller blinds under the plaster, whose cloth is
//! smooth from wall to wall. The box of a blind runs along each long side and
//! hangs a little under the cloth like a flat beam. No joint shows, because a
//! blind that reaches over the next one ends at its box.
use super::super::mansionplan::{Axis, Entrance, Plan, Rect};
use super::sheet::{self, LAP, Look, Stone};
use super::{Extra, WALL_HEIGHT, envelope::grown, facade, rooms};

/// The cloth lies this far under the plaster.
pub(super) const UNDER: f32 = 0.01;
/// How far a box reaches past the cloth at natural size, on its back, which
/// looks down, and on its front, and how wide it is. By eye in HomeScout
/// 20261222-081148-215.
pub(super) const BACK: f32 = 0.022;
const FRONT: f32 = 0.048;
const WIDE: f32 = 0.06;
/// From the lines of the outside walls. A shadow gap stays along the glass. A
/// wider one moves the boxes in the middle of a room aside.
pub(super) const GAPS: [f32; 5] = [0.21, 0.29, 0.37, 0.45, 0.53];
/// More blinds than this cost more than the smooth ceiling is worth.
const MOST: usize = 8;
/// A lamp taller than this hangs from a rod in its middle, whose rosette
/// reaches this far, by eye in the same run.
const TALL: f32 = 0.6;
const ROD: f32 = 0.1;

pub(super) type Box3 = [[f32; 3]; 2];

/// Blinds of one size side by side and end to end. A box runs along their long
/// side, which is the broad one of a leaf.
#[derive(Clone, Debug)]
struct Laid {
    /// Their long side runs along X.
    flat: bool,
    k: f32,
    at: Vec<[f32; 2]>,
}

/// Middles of `n` stretches of `long` which cover `from` to `to` evenly.
fn spread(from: f32, to: f32, long: f32, n: usize) -> Vec<f32> {
    let (mid, free) = ((from + to) * 0.5, (to - from - long).max(0.));
    let share = |i: usize| match n {
        1 => 0.,
        _ => i as f32 / (n - 1) as f32 - 0.5,
    };
    (0..n).map(|i| mid + free * share(i)).collect()
}

/// Every way to cover `r`, which may grow by `past` beyond its sides.
fn ways(r: Rect, past: [f32; 2]) -> Vec<Laid> {
    let [long, broad] = Stone::Blind.size();
    let mut out = Vec::new();
    for flat in [true, false] {
        // Along the blinds and across them.
        let [a, b] = if flat { [0, 1] } else { [1, 0] };
        let size = |i: usize| r.max[i] - r.min[i];
        for (n, m) in (1..=MOST).flat_map(|n| (1..=MOST / n).map(move |m| (n, m))) {
            let need =
                |i: usize, n: usize, one: f32| (size(i) + (n - 1) as f32 * LAP) / (n as f32 * one);
            let k = need(a, m, long).max(need(b, n, broad));
            let fits = |i: usize, one: f32| one * k <= size(i) + 2. * past[i] + 0.001;
            if k > Stone::Blind.most() || !fits(a, long) || !fits(b, broad) {
                continue;
            }
            let along = spread(r.min[a], r.max[a], long * k, m);
            let across = spread(r.min[b], r.max[b], broad * k, n);
            let at = across.iter().flat_map(|&v| {
                along
                    .iter()
                    .map(move |&u| if flat { [u, v] } else { [v, u] })
            });
            out.push(Laid {
                flat,
                k,
                at: at.collect(),
            });
        }
    }
    out
}

impl Laid {
    /// The boxes under the cloth at `z`.
    fn boxes(&self, z: f32) -> impl Iterator<Item = Box3> + '_ {
        let [long, broad] = Stone::Blind.size().map(|v| v * self.k * 0.5);
        let half = if self.flat {
            [long, broad]
        } else {
            [broad, long]
        };
        let across = usize::from(self.flat);
        self.at.iter().flat_map(move |at| {
            [-1., 1.].map(|side| {
                let mut b = [[0.; 3], [0.; 3]];
                for i in 0..2 {
                    (b[0][i], b[1][i]) = (at[i] - half[i], at[i] + half[i]);
                }
                let inner = at[across] + side * (half[across] - WIDE * self.k);
                b[usize::from(side < 0.)][across] = inner;
                (b[0][2], b[1][2]) = (z - BACK * self.k, z + FRONT * self.k);
                b
            })
        })
    }

    fn pieces(&self, z: f32) -> impl Iterator<Item = Extra> + '_ {
        self.at.iter().enumerate().map(move |(i, at)| {
            // Where two of them overlap, one is a hair higher and smaller, so
            // that they do not flicker.
            let layer = (i % 4) as f32;
            let k = self.k * (1. - 0.0004 * layer);
            let top = z + FRONT * self.k + layer * sheet::LAYER;
            sheet::leaf(Stone::Blind, [at[0], at[1], top], Look::Up, !self.flat, k)
        })
    }
}

/// What of a lamp or a piece of furniture on the floor at `base` can meet the
/// ceiling. Of a chandelier only its rod reaches it.
pub(super) fn at_ceiling([mut a, mut b]: Box3, base: f32) -> Box3 {
    if b[2] - a[2] > TALL && a[2] > base + 1.5 {
        for i in 0..2 {
            let mid = (a[i] + b[i]) * 0.5;
            (a[i], b[i]) = (mid - ROD, mid + ROD);
        }
    }
    [a, b]
}

/// What a box of a floor may not meet: the lamps with the furniture up to
/// there, and the ways through the doors.
pub(super) fn taken(plan: &Plan, base: f32, pieces: &[Extra]) -> [Vec<Box3>; 2] {
    let lamps = pieces.iter().filter(|p| facade::bounds(p).is_none());
    let lamps = lamps
        .filter_map(rooms::bounds)
        .filter(|[a, b]| a[2] >= base && b[2] <= base + WALL_HEIGHT);
    let lamps = lamps.map(|b| at_ceiling(b, base));
    let doors = plan
        .doors
        .iter()
        .filter(|d| !matches!(d.entrance, Entrance::Vehicle(_)));
    let doors = doors.map(|d| {
        let i = usize::from(d.span.axis == Axis::Y);
        let (mut a, mut b) = ([0., 0., base], [0., 0., base + WALL_HEIGHT]);
        (a[i], b[i]) = (d.span.low, d.span.high);
        (a[1 - i], b[1 - i]) = (d.span.at - 0.2, d.span.at + 0.2);
        [a, b]
    });
    [lamps.collect(), doors.collect()]
}

/// How high the plaster of a floor lies over its deck. `ceilings` are the
/// heights of the cloth.
pub(super) fn over(ceilings: &[f32], level: usize) -> f32 {
    let own = ceilings.get(level);
    own.map_or(super::refit::CEILING, |cloth| cloth + UNDER)
}

/// How far a box can hang under the plaster in this house. No blind is longer
/// than the house.
pub(super) fn hangs(house: Rect) -> f32 {
    let long = (0..2).map(|i| house.max[i] - house.min[i]);
    UNDER + BACK * long.fold(0., f32::max) / Stone::Blind.size()[0]
}

/// The ceiling of the floor `level` with its cloth at `z`: the fewest blinds
/// whose boxes meet nothing.
#[cfg(test)]
pub(super) fn lay(plan: &Plan, level: usize, z: f32, pieces: &[Extra]) -> Option<Vec<Extra>> {
    around(plan, z, &taken(plan, level as f32 * WALL_HEIGHT, pieces))
}

/// `lay` with what the boxes may not meet (`taken`).
pub(super) fn around(plan: &Plan, z: f32, taken: &[Vec<Box3>; 2]) -> Option<Vec<Extra>> {
    let gaps = (0..GAPS.len()).flat_map(|x| (0..GAPS.len()).map(move |y| [x, y]));
    let cuts = |w: &Laid| {
        let cut = |b: &Box3, t: &Box3| (0..3).all(|i| b[0][i] < t[1][i] && t[0][i] < b[1][i]);
        let met = |all: &Vec<Box3>, b: &Box3| all.iter().filter(|t| cut(b, t)).count();
        let each = taken.each_ref();
        each.map(|all| w.boxes(z).map(|b| met(all, &b)).sum::<usize>())
    };
    let all = gaps.flat_map(|[i, j]| {
        let [x, y] = [GAPS[i], GAPS[j]];
        let ways = ways(grown(plan.house, [-x, -y, -x, -y]), [0.02; 2]);
        ways.into_iter().map(move |w| (i + j, w))
    });
    let (_, best) = all.min_by_key(|(gap, w)| (cuts(w), w.at.len(), !w.flat, *gap))?;
    Some(best.pieces(z).collect())
}
