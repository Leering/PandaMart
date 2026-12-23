//! Building plots: measured ground a drawn house can stand on. The first part
//! works on recorded heights and needs no game. shopplotsurvey.rs records
//! them in the game, and only when LARP_PLOT_SURVEY names a list of places.
//!
//! A plot uses the frame of shopmansionsite.rs. The door is the origin, the
//! house lies along +Y, the garden is behind it and the street is on -Y. A
//! house turned by `yaw` therefore has its garden facing heading `yaw`.
use super::islandclear;
use super::mansiontrial::drive::Slope;
use crate::shopconfig::K;
use std::collections::VecDeque;

#[path = "shopplotsurvey.rs"]
mod survey;
pub(super) use survey::tick;
#[path = "shopplotfind.rs"]
mod find;
#[path = "shopplothide.rs"]
mod hide;
use find::{Ground, Reasons};
use hide::clearing;
pub(super) use find::{Annex, Plant, Shape, Stance};
pub(super) use hide::{Hide, tick as hide_plants, want as want_hidden};

pub(super) type Point = [f32; 3];

/// The entrance steps reach this far down: twelve of 0.17 m, MOST_RISES in
/// shopmansionstyle.rs.
const STEP_LIMIT: f32 = 2.04;
/// The floor lies this far above the highest ground under it. On level ground
/// that is two steps. The builder leaves out a flight with only one.
const LIFT: f32 = 0.20;
const GRID: f32 = 2.;
/// Half the diagonal of a grid square is 1.41 m, so every point of an area
/// has a sample within the area grown by this much.
const GROW: f32 = 1.;
/// Clear height a house needs: three walls of 4 m, the roof and the lift.
const HEADROOM: u8 = 15;
/// Depth of the terrace behind the house and of the yard before it. A garage
/// needs 8 m of drive, and its doors stand up to 3.5 m before the house.
const TERRACE: f32 = 6.;
const YARD: f32 = 12.;
const STEPS: [f32; 2] = [3., 4.];
/// Three bays of 4 m.
const GARAGE: f32 = 12.;
/// A car climbs a fifth. The yard is 12 m deep.
const YARD_RISE: f32 = 2.4;
/// Water a house may stand in and a person can wade through, measured from the
/// highest wave. The stone base goes down to the lowest ground, at most
/// STEP_LIMIT under the floor. With the floor FREEBOARD above the water that
/// leaves 1.24 m.
const WADE: f32 = 1.2;
/// Floor and terrace lie this far above the highest water. At West Key the
/// waves moved the waterline by 0.2 m.
const FREEBOARD: f32 = 0.8;
/// The steps and as much again to stand on. It has to be dry also where the
/// rest of the yard is water.
const LANDING: f32 = 8.;
/// Rays find every tree of West Key and miss the outer 2 to 4 m of its crown
/// (picture from above of run vk-services-homescout-20261222-014015-776). They
/// meet no tree more than 75 m from the player there, so a house is looked at
/// again with him in it.
const CROWN: f32 = 3.;
/// Hits from this height up are branches and not bushes or kerbs.
const BRANCH: u8 = 2;
/// Greatest step between two samples that can still be walked.
const WALK_RISE: f32 = 1.2;
/// A bought house is built when the player comes within 275 m, as the villa of
/// Panda Key, and removed when they are 350 m away.
pub(super) const HOUSE_BUILT: f32 = 275.;
pub(super) const HOUSE_SHOWN: f32 = 350.;

const WATER: u8 = 1;
const ROAD: u8 = 2;
const INDOORS: u8 = 4;
const OBJECT: u8 = 8;
/// The ground around it answered and this sample did not, also when asked
/// again. Star Point has two of these in 10201 samples.
const NOTHING: u8 = 16;
/// Water deeper than WADE when it was measured, or without a bed.
const DEEP: u8 = 32;
/// Nobody walks here, except through shallow water.
const BARRED: u8 = WATER | INDOORS | NOTHING;
const FLAGS: [(u8, char); 6] =
    [(WATER, 'w'), (ROAD, 'r'), (INDOORS, 'i'), (OBJECT, 'o'), (NOTHING, 'x'), (DEEP, 'd')];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Footprint {
    pub width: f32,
    pub depth: f32,
}

/// Small, the reviewed control house, and the largest.
const FOOTPRINTS: [Footprint; 3] = [
    Footprint { width: 18., depth: 14. },
    Footprint { width: 28., depth: 18. },
    Footprint { width: 36., depth: 24. },
];

/// Another place where the mod builds. `solid` is the ground it stands on,
/// `shown` how far from it the player can be while its objects exist.
struct Keep {
    name: &'static str,
    at: [f32; 2],
    solid: f32,
    shown: f32,
}

/// Radii: shoplot.rs GO, shopgallery.rs set_site 150, shopislandclear.rs 275.
/// The airfield pad makes no lasting objects and needs room for aircraft.
const KEEPS: [Keep; 4] = [
    Keep { name: "the parking lot", at: [-60.85, 17.16], solid: 70., shown: 200. },
    Keep { name: "The Motor Gallery", at: [-1604., -1793.], solid: 50., shown: 150. },
    Keep { name: "the Panda Key house", at: [-7632.7, -5602.2], solid: 60., shown: 275. },
    Keep { name: "the airfield pad", at: [-4220.5, 5564.], solid: 60., shown: 0. },
];

/// The grass strip of Northern Airfield, from the ends that run
/// vk-services-homescout-20261221-234429-554 measured. Its ruts lie from y 5538
/// to 5554, the parked aircraft south of them and the pad of shophangar.rs at
/// y 5564. The ground is level and clear, so only this keeps a house off it.
const STRIP: ([f32; 2], [f32; 2]) = ([-4401., 5550.], [-4073., 5550.]);
const STRIP_HALF: f32 = 22.;
const STRIP_NAME: &str = "the airfield strip";

fn on_strip(at: [f32; 2]) -> bool {
    let (a, b) = STRIP;
    let along = [b[0] - a[0], b[1] - a[1]];
    let t = ((at[0] - a[0]) * along[0] + (at[1] - a[1]) * along[1]) / (along[0].powi(2) + along[1].powi(2));
    let t = t.clamp(0., 1.);
    flat(at, [a[0] + along[0] * t, a[1] + along[1] * t]) <= STRIP_HALF
}

/// The first place whose objects could exist together with a house at `at`,
/// with the distance to it and the distance needed.
fn clash(at: [f32; 2]) -> Option<(&'static str, f32, f32)> {
    KEEPS.iter().filter(|k| k.shown > 0.).find_map(|k| {
        let (d, need) = (flat(at, k.at), k.shown + HOUSE_SHOWN);
        (d < need).then_some((k.name, d, need))
    })
}

pub(super) fn flat(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Why a house cannot stand somewhere.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Refusal {
    Unmeasured,
    NoGround,
    Water,
    Building,
    Object,
    Road,
    CutOff,
    /// Metres from the floor to the lowest ground under the house or steps.
    Steep(f32),
    Yard,
    Near(&'static str),
    TooLarge,
    NoGarage,
}

impl Refusal {
    const KINDS: usize = 12;

    fn kind(self) -> usize {
        match self {
            Self::Unmeasured => 0,
            Self::Water => 1,
            Self::Building => 2,
            Self::Object => 3,
            Self::Road => 4,
            Self::CutOff => 5,
            Self::Steep(_) => 6,
            Self::Yard => 7,
            Self::Near(_) => 8,
            Self::TooLarge => 9,
            Self::NoGarage => 10,
            Self::NoGround => 11,
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unmeasured => write!(f, "The ground here is not surveyed."),
            Self::NoGround => write!(f, "There is no ground here."),
            Self::Water => write!(f, "Part of the plot is under water."),
            Self::Building => write!(f, "A building is in the way."),
            Self::Object => write!(f, "Something is in the way."),
            Self::Road => write!(f, "A road is in the way."),
            Self::CutOff => write!(f, "You cannot walk to this ground."),
            Self::Steep(drop) => write!(
                f,
                "The ground is too steep. It drops {drop:.1} m and the entrance steps reach {STEP_LIMIT:.1} m."
            ),
            Self::Yard => write!(f, "The ground before the door is too steep for a drive."),
            Self::Near(name) => write!(f, "This is too close to {name}."),
            Self::TooLarge => write!(f, "The house is too large for this plot. Draw a smaller one."),
            Self::NoGarage => write!(f, "The garage does not fit on this plot. Draw fewer bays or change its side."),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Cell {
    z: f32,
    /// Clear metres above the ground, counted up to HEADROOM.
    above: u8,
    flags: u8,
}

impl Cell {
    fn blocked(&self) -> Option<Refusal> {
        if self.flags & NOTHING != 0 {
            Some(Refusal::NoGround)
        } else if self.flags & WATER != 0 {
            Some(Refusal::Water)
        } else if self.flags & INDOORS != 0 {
            Some(Refusal::Building)
        } else if self.flags & OBJECT != 0 || self.above < HEADROOM {
            Some(Refusal::Object)
        } else if self.flags & ROAD != 0 {
            Some(Refusal::Road)
        } else {
            None
        }
    }
}

/// Samples every 2 m, rows from south to north. A gap is ground that was not
/// loaded when it was measured.
#[derive(Clone, PartialEq, Debug)]
struct Field {
    west: f32,
    south: f32,
    columns: usize,
    rows: usize,
    cells: Vec<Option<Cell>>,
    /// Highest level of the sea or lake here, waves included.
    sea: Option<f32>,
    /// By the water and with no road within reach.
    island: bool,
}

/// The highest reading of the water that covers most of `readings`, for a
/// field of `samples`. Waves moved the waterline of West Key by 0.2 m, and a
/// garden pool lies higher. With under a twentieth of water there is no sea.
fn sea_level(mut readings: Vec<f32>, samples: usize) -> Option<f32> {
    if readings.is_empty() || readings.len() * 20 < samples {
        return None;
    }
    readings.sort_unstable_by(f32::total_cmp);
    let middle = readings[readings.len() / 2];
    readings.into_iter().rfind(|w| *w <= middle + 0.5)
}

/// A rectangle in the drawn frame, from its near left to its far right.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Area(pub [f32; 2], pub [f32; 2]);

impl Area {
    fn grown(self) -> Self {
        Self(self.0.map(|v| v - GROW), self.1.map(|v| v + GROW))
    }
}

/// Where to stand, and the samples to ask for again from there.
type Tile = ([f32; 2], Vec<usize>);

impl Field {
    /// An unmeasured square reaching `half` metres to each side of `at`.
    fn around(at: [f32; 2], half: f32) -> Self {
        let n = (half / GRID) as usize * 2 + 1;
        let reach = (n / 2) as f32 * GRID;
        Self { west: at[0] - reach, south: at[1] - reach, columns: n, rows: n, cells: vec![None; n * n], sea: None, island: false }
    }

    /// Ground that the highest water covers, and shallow enough to stand in.
    fn shallow(&self, c: &Cell) -> bool {
        let barred = c.flags & (INDOORS | NOTHING | DEEP) != 0;
        !barred && self.sea.is_some_and(|w| (c.flags & WATER != 0 || c.z < w + 0.05) && w - c.z <= WADE)
    }

    fn at(&self, i: usize) -> [f32; 2] {
        [self.west + (i % self.columns) as f32 * GRID, self.south + (i / self.columns) as f32 * GRID]
    }

    fn nearest(&self, at: [f32; 2]) -> Option<usize> {
        let u = ((at[0] - self.west) / GRID).round();
        let v = ((at[1] - self.south) / GRID).round();
        (u >= 0. && v >= 0. && u < self.columns as f32 && v < self.rows as f32)
            .then(|| v as usize * self.columns + u as usize)
    }

    /// Height of the ground between the samples.
    fn height(&self, at: [f32; 2]) -> Option<f32> {
        let [u, v] = [(at[0] - self.west) / GRID, (at[1] - self.south) / GRID];
        let (i, j) = (u.floor(), v.floor());
        if i < 0. || j < 0. || i + 1. >= self.columns as f32 || j + 1. >= self.rows as f32 {
            return None;
        }
        let z = |di: usize, dj: usize| {
            let row = j as usize + dj;
            self.cells[row * self.columns + i as usize + di].map(|c| c.z)
        };
        let (s, t) = (u - i, v - j);
        let near = z(0, 0)? * (1. - s) + z(1, 0)? * s;
        let far = z(0, 1)? * (1. - s) + z(1, 1)? * s;
        Some(near * (1. - t) + far * t)
    }

    /// First and last column and row that `area` of a house at `door` can
    /// touch, or None when part of it lies outside the field.
    fn bounds(&self, door: [f32; 2], yaw: f32, area: Area) -> Option<[[usize; 2]; 2]> {
        let (s, c) = yaw.to_radians().sin_cos();
        let Area(near, far) = area.grown();
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for [u, v] in [near, [far[0], near[1]], far, [near[0], far[1]]] {
            let p = [door[0] + c * u - s * v, door[1] + s * u + c * v];
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let first = [((low[0] - self.west) / GRID).ceil(), ((low[1] - self.south) / GRID).ceil()];
        let last = [((high[0] - self.west) / GRID).floor(), ((high[1] - self.south) / GRID).floor()];
        if first[0] < 0. || first[1] < 0. || last[0] >= self.columns as f32 || last[1] >= self.rows as f32 {
            return None;
        }
        Some([first.map(|v| v as usize), last.map(|v| v as usize)])
    }

    /// Samples in `area` of a house at `door`, or None when part of it lies
    /// outside the field.
    fn covered(&self, door: [f32; 2], yaw: f32, area: Area) -> Option<Vec<usize>> {
        let [first, last] = self.bounds(door, yaw, area)?;
        let (s, c) = yaw.to_radians().sin_cos();
        let Area(near, far) = area.grown();
        let mut out = Vec::new();
        for j in first[1]..=last[1] {
            for i in first[0]..=last[0] {
                let index = j * self.columns + i;
                let p = self.at(index);
                let d = [p[0] - door[0], p[1] - door[1]];
                let (u, v) = (c * d[0] + s * d[1], c * d[1] - s * d[0]);
                if u >= near[0] && u <= far[0] && v >= near[1] && v <= far[1] {
                    out.push(index);
                }
            }
        }
        Some(out)
    }

    /// Ground that can be walked to from `start`, also through shallow water.
    /// A flat roof is level too, and this is what keeps a house off it.
    fn reached(&self, start: Point) -> Vec<bool> {
        let mut seen = vec![false; self.cells.len()];
        let mut queue = VecDeque::new();
        let stand = |c: &Option<Cell>| c.filter(|c| c.flags & BARRED == 0 || self.shallow(c));
        for (i, cell) in self.cells.iter().enumerate() {
            if let Some(c) = stand(cell)
                && flat(self.at(i), [start[0], start[1]]) <= 8.
                && (c.z - start[2]).abs() <= 2.5
            {
                seen[i] = true;
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let Some(here) = self.cells[i] else { continue };
            let (u, v) = (i % self.columns, i / self.columns);
            let next = [
                (u > 0).then(|| i - 1),
                (u + 1 < self.columns).then(|| i + 1),
                (v > 0).then(|| i - self.columns),
                (v + 1 < self.rows).then(|| i + self.columns),
            ];
            for n in next.into_iter().flatten() {
                if !seen[n] && stand(&self.cells[n]).is_some_and(|c| (c.z - here.z).abs() <= WALK_RISE) {
                    seen[n] = true;
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// Gaps whose surroundings answered have no ground. Ground that is not
    /// loaded is missing in whole blocks: the first survey of Starfish Island
    /// had 9531 such gaps of 10201 samples and none of them stood alone.
    fn close_gaps(&mut self) {
        let known: Vec<bool> = self.cells.iter().map(Option::is_some).collect();
        for i in 0..self.cells.len() {
            let (u, v) = (i % self.columns, i / self.columns);
            let (mut around, mut answered) = (0, 0);
            for b in v.saturating_sub(1)..=(v + 1).min(self.rows - 1) {
                for a in u.saturating_sub(1)..=(u + 1).min(self.columns - 1) {
                    if (a, b) != (u, v) {
                        around += 1;
                        answered += usize::from(known[b * self.columns + a]);
                    }
                }
            }
            if !known[i] && answered * 4 >= around * 3 {
                self.cells[i] = Some(Cell { z: 0., above: 0, flags: NOTHING });
            }
        }
    }

    /// Squares of 50 m that still have gaps, with what to ask for again in
    /// each. Sea is asked for again too when its bed did not answer (`bed`).
    /// Before land is loaded it can pass for sea.
    fn tiles(&self, bed: &[bool]) -> Vec<Tile> {
        const SIDE: usize = 25;
        let mut out = Vec::new();
        for v in (0..self.rows).step_by(SIDE) {
            for u in (0..self.columns).step_by(SIDE) {
                let (right, top) = ((u + SIDE).min(self.columns), (v + SIDE).min(self.rows));
                let inside = || (v..top).flat_map(move |j| (u..right).map(move |i| j * self.columns + i));
                if inside().any(|i| self.cells[i].is_none()) {
                    let middle = self.at((v + top) / 2 * self.columns + (u + right) / 2);
                    out.push((middle, inside().filter(|&i| self.cells[i].is_none() || !bed[i]).collect()));
                }
            }
        }
        out
    }

    /// Whether so much is missing that the lack of a place says nothing.
    fn unloaded(&self) -> bool {
        self.cells.iter().filter(|c| c.is_none()).count() * 20 > self.cells.len()
    }
}

/// A house that can stand, with the heights its base and steps need.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Fit {
    size: Footprint,
    door: Point,
    yaw: f32,
    /// Lowest ground where the entrance steps come down.
    street_z: f32,
    /// Lowest and highest ground under the house and terrace.
    low: f32,
    high: f32,
    /// Room for a three bay garage on the drawn left and right.
    garage: [bool; 2],
    view: f32,
    score: f32,
}

impl Fit {
    /// Ground height for the builder. It brings both the base and the steps
    /// down to it, so it is the lower of the two.
    fn base_z(&self) -> f32 {
        self.street_z.min(self.low)
    }

    fn drop(&self) -> f32 {
        self.door[2] - self.base_z()
    }

    /// A drawn point `u` right of the door, `v` behind it and `h` above the
    /// floor.
    fn point(&self, u: f32, v: f32, h: f32) -> Point {
        let (s, c) = self.yaw.to_radians().sin_cos();
        [self.door[0] + c * u - s * v, self.door[1] + s * u + c * v, self.door[2] + h]
    }
}

/// Whether a house of `size` can stand with its door at `door`.
fn judge(field: &Field, reached: &[bool], size: Footprint, door: [f32; 2], yaw: f32) -> Result<Fit, Refusal> {
    let half = size.width * 0.5;
    // Lowest and highest ground of an area. `wade` allows shallow water in it.
    let check = |area, wade: bool| -> Result<[f32; 2], Refusal> {
        let covered = field.covered(door, yaw, area).ok_or(Refusal::Unmeasured)?;
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for i in covered {
            let mut cell = field.cells[i].ok_or(Refusal::Unmeasured)?;
            if field.shallow(&cell) {
                if !wade {
                    return Err(Refusal::Water);
                }
                cell.flags &= !WATER;
            }
            if let Some(why) = cell.blocked() {
                return Err(why);
            }
            if on_strip(field.at(i)) {
                return Err(Refusal::Near(STRIP_NAME));
            }
            if !reached[i] {
                return Err(Refusal::CutOff);
            }
            low = low.min(cell.z);
            high = high.max(cell.z);
        }
        if low > high { Err(Refusal::Unmeasured) } else { Ok([low, high]) }
    };
    let [low, high] = check(Area([-half, 0.], [half, size.depth + TERRACE]), true)?;
    let [street_z, step_high] = check(Area([-STEPS[0], -STEPS[1]], [STEPS[0], 0.]), false)?;
    let crown = Area([-half - CROWN + GROW, -CROWN + GROW], [half + CROWN - GROW, size.depth + TERRACE + CROWN - GROW]);
    let branch = |c: &Cell| (BRANCH..HEADROOM).contains(&c.above) && c.flags & NOTHING == 0;
    if field.covered(door, yaw, crown).ok_or(Refusal::Unmeasured)?.into_iter().any(|i| field.cells[i].as_ref().is_some_and(branch)) {
        return Err(Refusal::Object);
    }
    let floor = high.max(step_high) + LIFT;
    let floor = field.sea.map_or(floor, |w| floor.max(w + FREEBOARD));
    let yard = |[a, b]: [f32; 2]| b <= floor + 0.5 && b - street_z <= YARD_RISE && street_z - a <= YARD_RISE;
    let mut fit = Fit {
        size,
        door: [door[0], door[1], floor],
        yaw,
        street_z,
        low,
        high,
        garage: [false; 2],
        view: 0.,
        score: 0.,
    };
    if fit.drop() > STEP_LIMIT {
        return Err(Refusal::Steep(fit.drop()));
    }
    // Without a road no car drives up, so there only the way in stays dry.
    if field.island {
        check(Area([-STEPS[0], -LANDING], [STEPS[0], 0.]), false)?;
    }
    if !yard(check(Area([-half, -YARD], [half, 0.]), field.island)?) {
        return Err(Refusal::Yard);
    }
    if field.island {
        return Ok(fit);
    }
    let side = |from: f32, to: f32| {
        let stands = |[a, b]: [f32; 2]| b <= floor && floor - a <= STEP_LIMIT;
        check(Area([from, -STEPS[1]], [to, size.depth]), false).is_ok_and(stands)
            && check(Area([from, -YARD], [to, 0.]), false).is_ok_and(yard)
    };
    fit.garage = [side(-half - GARAGE, -half), side(half, half + GARAGE)];
    Ok(fit)
}

/// How good the outlook is every 10 degrees, from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
struct View([f32; 36]);

impl View {
    /// `open` metres of free sight up to 200, the share `wet` of water and the
    /// metres the land falls away.
    fn score(open: f32, wet: f32, fall: f32) -> f32 {
        0.5 * (open / 200.).clamp(0., 1.) + 0.3 * wet.clamp(0., 1.) + 0.2 * (fall / 20.).clamp(0., 1.)
    }

    /// What a garden front facing `heading` sees, 40 degrees to each side.
    fn towards(&self, heading: f32) -> f32 {
        let k = (heading / 10.).round() as i32;
        (-4..=4).map(|d| self.0[(k + d).rem_euclid(36) as usize]).sum::<f32>() / 9.
    }
}

/// The view from the nearest place where it was measured.
fn view_at(views: &[([f32; 2], View)], at: [f32; 2]) -> Option<&View> {
    views.iter().min_by(|a, b| flat(a.0, at).total_cmp(&flat(b.0, at))).map(|v| &v.1)
}

/// The best place for `size` in the field, or the reason met most often.
/// The order of the search is fixed and only a higher score replaces an
/// earlier one, so the same field always gives the same place.
fn best(field: &Field, start: Point, views: &[([f32; 2], View)], size: Footprint) -> Result<Fit, Refusal> {
    let reached = field.reached(start);
    let mut found: Option<Fit> = None;
    let mut why = Reasons::default();
    for v in (0..field.rows).step_by(2) {
        for u in (0..field.columns).step_by(2) {
            let index = v * field.columns + u;
            let door = field.at(index);
            // Placements that fail at their own door say nothing about why
            // the rest of the ground is unsuitable.
            if field.cells[index].is_none_or(|c| c.blocked().is_some()) || !reached[index] {
                continue;
            }
            for turn in 0..24 {
                let yaw = turn as f32 * 15.;
                let (s, c) = yaw.to_radians().sin_cos();
                // Nor do those that leave the surveyed ground. At Star Point
                // and Port Gellhorn Heights they outnumbered the real reason.
                let plot = Area([-size.width * 0.5, -YARD], [size.width * 0.5, size.depth + TERRACE]);
                if field.bounds(door, yaw, plot).is_none() {
                    continue;
                }
                let mid = size.depth * 0.5;
                let centre = [door[0] - s * mid, door[1] + c * mid];
                if let Some(k) = KEEPS.iter().find(|k| flat(centre, k.at) < k.solid + size.width) {
                    why.note(Refusal::Near(k.name));
                    continue;
                }
                if let Some((name, ..)) = clash(door) {
                    why.note(Refusal::Near(name));
                    continue;
                }
                match judge(field, &reached, size, door, yaw) {
                    Err(e) => why.note(e),
                    Ok(mut fit) => {
                        fit.view = view_at(views, centre).map_or(0., |v| v.towards(yaw));
                        let garage = if fit.garage[0] || fit.garage[1] { 0.4 } else { 0. };
                        fit.score = 2. * fit.view + garage
                            - 0.5 * fit.drop()
                            - 0.003 * flat(centre, [start[0], start[1]]);
                        if found.is_none_or(|b| fit.score > b.score) {
                            found = Some(fit);
                        }
                    }
                }
            }
        }
    }
    found.ok_or_else(|| why.commonest())
}

/// A place to survey. Every one was stood on or measured in an earlier run.
#[derive(Clone, PartialEq, Debug)]
struct Candidate {
    id: String,
    name: String,
    price: u32,
    at: Point,
    evidence: String,
}

/// `id | name | price | x y z | evidence`, one a line. `#` starts a comment.
fn candidates(text: &str) -> Result<Vec<Candidate>, String> {
    let mut out: Vec<Candidate> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("line {}: {what}", n + 1);
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        let [id, name, price, at, evidence] = parts[..] else { return Err(bad("expected five fields")) };
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
            return Err(bad("the id takes a-z and 0-9"));
        }
        if name.is_empty() || evidence.is_empty() {
            return Err(bad("the name and the evidence may not be empty"));
        }
        if out.iter().any(|c| c.id == id) {
            return Err(bad("this id is used twice"));
        }
        out.push(Candidate {
            id: id.to_owned(),
            name: name.to_owned(),
            price: price.parse().map_err(|_| bad("the price is a whole number"))?,
            at: numbers(at).ok_or_else(|| bad("the place is x y z"))?,
            evidence: evidence.to_owned(),
        });
    }
    Ok(out)
}

fn numbers<const N: usize>(text: &str) -> Option<[f32; N]> {
    let v: Vec<f32> = text.split_whitespace().map(|t| t.parse().ok()).collect::<Option<_>>()?;
    let v: [f32; N] = v.try_into().ok()?;
    v.iter().all(|x| x.is_finite()).then_some(v)
}

/// A plant or other object that rays met, with the samples it stands over.
#[derive(Clone, PartialEq, Debug)]
struct Thing {
    model: u64,
    at: Point,
    cells: Vec<usize>,
}

/// What a finished survey says about one place.
#[derive(Clone, PartialEq, Debug)]
struct Record {
    id: String,
    at: Point,
    field: Field,
    things: Vec<Thing>,
    views: Vec<([f32; 2], View)>,
    road: Option<Point>,
    fits: [Result<Fit, String>; 3],
    /// Highest wanted level seen, and the seconds it was watched.
    wanted: (i32, u32),
}

impl Record {
    /// Heights are whole centimetres. A letter marks what is there, and `a7`
    /// that the ground is clear for 7 m only.
    fn write(&self) -> String {
        use std::fmt::Write;
        let id = &self.id;
        let f = &self.field;
        let mut out = String::new();
        let [x, y, z] = self.at;
        let _ = writeln!(out, "place {id} {x} {y} {z}");
        let _ = writeln!(out, "grid {id} {} {} {} {}", f.west, f.south, f.columns, f.rows);
        for row in f.cells.chunks(f.columns) {
            let _ = write!(out, "row {id}");
            for cell in row {
                let Some(c) = cell else {
                    out.push_str(" .");
                    continue;
                };
                let _ = write!(out, " {:.0}", c.z * 100.);
                out.extend(FLAGS.iter().filter(|(bit, _)| c.flags & bit != 0).map(|(_, letter)| letter));
                if c.above < HEADROOM {
                    let _ = write!(out, "a{}", c.above);
                }
            }
            out.push('\n');
        }
        for t in &self.things {
            let [x, y, z] = t.at;
            let cells: Vec<_> = t.cells.iter().map(usize::to_string).collect();
            let _ = writeln!(out, "thing {id} {:016x} {x:.1} {y:.1} {z:.1} {}", t.model, cells.join(","));
        }
        if let Some(w) = f.sea {
            let _ = writeln!(out, "sea {id} {w:.2}");
        }
        for ([x, y], view) in &self.views {
            let _ = write!(out, "view {id} {x} {y}");
            for v in view.0 {
                let _ = write!(out, " {v:.3}");
            }
            out.push('\n');
        }
        if let Some([x, y, z]) = self.road {
            let _ = writeln!(out, "road {id} {x:.2} {y:.2} {z:.2}");
        }
        for (size, fit) in FOOTPRINTS.iter().zip(&self.fits) {
            let (w, d) = (size.width, size.depth);
            let _ = match fit {
                Ok(t) => {
                    let [x, y, z] = t.door;
                    let garage = ["none", "right", "left", "both"][usize::from(t.garage[0]) * 2 + usize::from(t.garage[1])];
                    writeln!(
                        out,
                        "fit {id} {w} {d} {x:.2} {y:.2} {z:.2} {} {:.2} {:.2} {:.2} {:.3} {:.3} {garage}",
                        t.yaw, t.street_z, t.low, t.high, t.view, t.score
                    )
                }
                Err(why) => writeln!(out, "none {id} {w} {d} {why}"),
            };
        }
        let _ = writeln!(out, "wanted {id} {} {}", self.wanted.0, self.wanted.1);
        // PlotSurvey.ps1 takes a place up again unless it ended with ok.
        let lost = self.field.unloaded() && self.fits.iter().all(Result::is_err);
        let _ = writeln!(out, "end {id} {}", if lost { "not loaded" } else { "ok" });
        out
    }

    /// Finished places of a results file. The last survey of a place counts.
    /// One cut short by the end of a run has no `end` and is left out.
    fn read(text: &str) -> Result<Vec<Self>, String> {
        let text = &text[..text.rfind('\n').map_or(0, |i| i + 1)];
        let mut done: Vec<Self> = Vec::new();
        let mut open: Option<Self> = None;
        for (n, line) in text.lines().enumerate() {
            let bad = || format!("line {}: {}", n + 1, line.chars().take(60).collect::<String>());
            let Some((kind, rest)) = line.split_once(' ') else { continue };
            let (id, rest) = rest.split_once(' ').unwrap_or((rest, ""));
            if kind == "place" {
                open = Some(Self {
                    id: id.to_owned(),
                    at: numbers(rest).ok_or_else(bad)?,
                    field: Field::around([0.; 2], 0.),
                    things: Vec::new(),
                    views: Vec::new(),
                    road: None,
                    fits: std::array::from_fn(|_| Err("not recorded".to_owned())),
                    wanted: (0, 0),
                });
                continue;
            }
            let Some(r) = open.as_mut().filter(|r| r.id == id) else { continue };
            match kind {
                "grid" => {
                    let [west, south, columns, rows] = numbers(rest).ok_or_else(bad)?;
                    let (columns, rows) = (columns as usize, rows as usize);
                    r.field = Field { west, south, columns, rows, cells: Vec::new(), sea: None, island: false };
                }
                "row" => {
                    let row: Vec<_> = rest.split(' ').map(cell).collect::<Option<_>>().ok_or_else(bad)?;
                    if row.len() != r.field.columns {
                        return Err(bad());
                    }
                    r.field.cells.extend(row);
                }
                "view" => {
                    let v: [f32; 38] = numbers(rest).ok_or_else(bad)?;
                    r.views.push(([v[0], v[1]], View(std::array::from_fn(|i| v[i + 2]))));
                }
                "thing" => {
                    let (model, rest) = rest.split_once(' ').ok_or_else(bad)?;
                    let (at, cells) = rest.rsplit_once(' ').ok_or_else(bad)?;
                    r.things.push(Thing {
                        model: u64::from_str_radix(model, 16).map_err(|_| bad())?,
                        at: numbers(at).ok_or_else(bad)?,
                        cells: cells.split(',').map(|c| c.parse().ok()).collect::<Option<_>>().ok_or_else(bad)?,
                    });
                }
                "sea" => {
                    let [w] = numbers(rest).ok_or_else(bad)?;
                    r.field.sea = Some(w);
                }
                "road" => r.road = Some(numbers(rest).ok_or_else(bad)?),
                "fit" | "none" => {
                    let mut parts = rest.splitn(3, ' ');
                    let mut next = || parts.next().ok_or_else(bad);
                    let size = [next()?, next()?].map(|t| t.parse::<f32>().unwrap_or(0.));
                    let rest = next()?;
                    let i = FOOTPRINTS.iter().position(|f| [f.width, f.depth] == size).ok_or_else(bad)?;
                    r.fits[i] = if kind == "none" {
                        Err(rest.to_owned())
                    } else {
                        let (values, garage) = rest.rsplit_once(' ').ok_or_else(bad)?;
                        let v: [f32; 9] = numbers(values).ok_or_else(bad)?;
                        Ok(Fit {
                            size: FOOTPRINTS[i],
                            door: [v[0], v[1], v[2]],
                            yaw: v[3],
                            street_z: v[4],
                            low: v[5],
                            high: v[6],
                            view: v[7],
                            score: v[8],
                            garage: [matches!(garage, "left" | "both"), matches!(garage, "right" | "both")],
                        })
                    };
                }
                "wanted" => {
                    let [level, seconds] = numbers(rest).ok_or_else(bad)?;
                    r.wanted = (level as i32, seconds as u32);
                }
                "end" => {
                    let Some(mut r) = open.take() else { continue };
                    r.field.island = r.field.sea.is_some() && r.road.is_none();
                    if rest == "ok" {
                        if r.field.cells.len() != r.field.columns * r.field.rows {
                            return Err(bad());
                        }
                        done.retain(|d| d.id != r.id);
                        done.push(r);
                    }
                }
                _ => {}
            }
        }
        Ok(done)
    }
}

/// One sample of a `row` line. The outer None is a fault in the line.
fn cell(text: &str) -> Option<Option<Cell>> {
    if text == "." {
        return Some(None);
    }
    let end = text.find(|c: char| c.is_ascii_lowercase()).unwrap_or(text.len());
    let (z, mut rest) = text.split_at(end);
    let mut c = Cell { z: z.parse::<i32>().ok()? as f32 / 100., above: HEADROOM, flags: 0 };
    while let Some(letter) = rest.chars().next() {
        rest = &rest[1..];
        if letter == 'a' {
            c.above = rest.parse().ok()?;
            break;
        }
        c.flags |= FLAGS.iter().find(|f| f.1 == letter)?.0;
    }
    Some(Some(c))
}

/// Ground a player can buy and build on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plot {
    pub id: &'static str,
    pub name: &'static str,
    pub price: K,
    /// Its ground, as the survey wrote it. Get-PlotGround.ps1 takes it from
    /// the results of a run whose pictures were reviewed.
    survey: &'static str,
    /// Models of the plants that make room for a house. Those of Panda Key
    /// came back in full when their hides were ended, 108 at once (run
    /// vk-services-islandscout-20261216-093001-281).
    clears: &'static [u64],
    /// How to get there, for a plot without a road.
    pub way: Option<&'static str>,
    /// Label of the survey run.
    pub evidence: &'static str,
}

pub(super) static PLOTS: &[Plot] = &[
    // Open meadow on a cypress lagoon, with a street 120 m away. shopgrass.rs
    // keeps its knee high grass out of the house.
    Plot {
        id: "watson",
        name: "Watson Bay",
        price: K::PLOT_WATSON,
        survey: include_str!("shopplot-watson.txt"),
        clears: &[],
        way: None,
        evidence: "vk-services-homescout-20261222-022634-027",
    },
    // Sand and mangroves in shallow water, without a road. All 160 plants of
    // the survey are of models that also grow on Panda Key.
    Plot {
        id: "westkey",
        name: "West Key",
        price: K::PLOT_WESTKEY,
        survey: include_str!("shopplot-westkey.txt"),
        clears: islandclear::MODELS,
        way: Some("Reach this plot by boat or helicopter."),
        evidence: "vk-services-homescout-20261222-022634-027",
    },
];

/// A drawing on its plot.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Placed {
    pub stance: Stance,
    /// False when the drawing has a garage and no car could drive to it.
    pub garage: bool,
    /// Plants to hide while it stands.
    pub clear: Vec<Hide>,
}

impl Plot {
    fn record(&self) -> Option<Record> {
        Record::read(self.survey).ok()?.pop()
    }

    /// The place the survey stood at.
    pub fn middle(&self) -> Point {
        let first = self.survey.split_once('\n').map_or("", |l| l.0);
        first.splitn(3, ' ').nth(2).and_then(numbers).expect("checked by a test")
    }

    /// A drawing at the place where it was built before, also when a place
    /// has to meet other rules by now.
    pub fn again(&self, drawing: &Shape, was: &Stance) -> Result<Placed, Refusal> {
        let record = self.record().ok_or(Refusal::Unmeasured)?;
        let garage = record.road.is_some();
        let shape = Shape { garage: drawing.garage.filter(|_| garage), ..*drawing };
        let mut stance = was.clone();
        stance.hide = Ground::new(record, self.clears).plants_at(&shape, was);
        let clear = clearing(self.clears, find::stone(&shape), &stance);
        Ok(Placed { stance, garage, clear })
    }

    /// The drive from a garage of a house that stands at `s`, or None where
    /// the ground lies too deep for it.
    pub fn slope(&self, g: &Annex, s: &Stance) -> Option<Slope> {
        find::slope(&self.record()?.field, g, s.door, s.yaw)
    }

    /// Height of the ground over the floor of a house that stands at `s`.
    #[cfg(test)]
    pub fn height(&self, s: &Stance, at: [f32; 2]) -> Option<f32> {
        let [x, y, z] = s.world(at);
        Some(self.record()?.field.height([x, y])? - z)
    }

    /// The best place for a drawing, or what about it does not fit. A plot
    /// without a road takes the house without its garage.
    pub fn stand(&self, drawing: &Shape) -> Result<Placed, Refusal> {
        let record = self.record().ok_or(Refusal::Unmeasured)?;
        let bare = Shape { garage: None, ..*drawing };
        let garage = record.road.is_some();
        let ground = Ground::new(record, self.clears);
        let shape = if garage { drawing } else { &bare };
        let why = match ground.best(shape) {
            Ok(stance) => {
                let clear = clearing(self.clears, find::stone(shape), &stance);
                return Ok(Placed { stance, garage, clear });
            }
            Err(why) => why,
        };
        let house = garage && drawing.garage.is_some() && ground.best(&bare).is_ok();
        let said = if house { Refusal::NoGarage } else { Refusal::TooLarge };
        tracing::info!("plots: {}: {said} Most places: {why}", self.id);
        Err(said)
    }
}

#[cfg(test)]
#[path = "shopplots_tests.rs"]
pub(super) mod tests;
