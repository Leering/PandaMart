//! Finds the best place for a drawing on the surveyed ground of a plot. It
//! takes the real outline of the house with its terraces, entrance steps and
//! garage, and tries every door position and heading.
use super::{
    Area, BRANCH, CROWN, Cell, FREEBOARD, Field, GRID, HEADROOM, KEEPS, LANDING, LIFT, OBJECT, Point, Record, Refusal,
    STEP_LIMIT, STRIP_NAME, TERRACE, View, WALK_RISE, YARD, YARD_RISE, clash, flat, on_strip, view_at,
};
use std::collections::VecDeque;

use super::super::mansiontrial::drive::{Slope, fit};

/// Marble around the house and its garage: left, front, right and back. The
/// floor plates of shopmansionenvelope.rs reach 2.9 m before the doors and
/// 0.9 m past the sides, those of a garage 1.2 and 0.9 m.
const TERRACES: [f32; 4] = [0.9, 2.9, 0.9, 2.9];
const APRON: [f32; 4] = [0.9, 1.2, 0.9, 1.2];
/// Twelve entrance steps of 0.30 m, from the edge of the front terrace.
const FLIGHT: f32 = 3.6;
/// Half the width of the steps.
const FLIGHT_HALF: f32 = 2.;
/// Headings that are tried first, and the turns to each side of the best one.
const TURNS: usize = 24;
const NUDGE: f32 = 5.;
/// Water on the way to the house is at most this deep.
const PUDDLE: f32 = 0.2;
/// Height of the player's eyes, and half the width of a free view.
const EYES: f32 = 1.6;
const ASIDE: f32 = 0.7;
/// Clear metres under a tree or a wire that neither stop the player nor hide
/// the house. At Watson Bay some crowns hang 11 m over the ground.
const UNDER: u8 = 3;

/// What a drawn house takes up on the ground, in its own frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Shape {
    pub house: Area,
    /// Middle of the front door across the front.
    pub entrance: f32,
    pub garage: Option<Annex>,
}

/// A garage with the ground before its doors.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Annex {
    pub floor: Area,
    pub drive: Area,
    /// Covered way from the house to a detached garage.
    pub path: Option<Area>,
}

/// A plant that has to go. Its model, and its place as the survey wrote it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Plant {
    pub model: u64,
    pub at: Point,
}

/// Where a drawn house stands.
#[derive(Clone, PartialEq, Debug)]
pub(in super::super) struct Stance {
    /// The origin of the drawing, at the ground floor.
    pub door: Point,
    /// Heading the garden faces. The drawing is turned by as much.
    pub yaw: f32,
    /// Lowest ground under the house, its terraces and its garage.
    pub ground: f32,
    /// Lowest ground where the entrance steps come down.
    pub street: f32,
    /// Open ground in sight of the front door, with a dry way to its steps.
    /// Where there is room it lies behind a camera which shows the whole house.
    pub arrive: Point,
    /// How good the view from the garden is, from 0 to 1.
    pub view: f32,
    /// Share of the ground under the house and terraces that is wet.
    pub wet: f32,
    /// Plants which have to be hidden while the house stands.
    pub hide: Vec<Plant>,
    score: f32,
}

impl Stance {
    /// The place of a house that was built before.
    pub fn known(door: Point, yaw: f32, ground: f32, street: f32, arrive: Point) -> Self {
        Self { door, yaw, ground, street, arrive, view: 0., wet: 0., hide: Vec::new(), score: 0. }
    }

    /// A point of the drawing at the height of the ground floor.
    pub(super) fn world(&self, [u, v]: [f32; 2]) -> Point {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let [x, y, z] = self.door;
        [x + c * u - s * v, y + s * u + c * v, z]
    }
}

/// One sample as a house sees it.
#[derive(Clone, Copy)]
enum Soil {
    Open { z: f32, wet: bool, plants: Set },
    Barred(Refusal),
}

/// Plants of a plot by their number. West Key has 160.
#[derive(Clone, Copy, Default, PartialEq)]
struct Set([u64; 4]);

impl Set {
    fn one(n: usize) -> Option<Self> {
        let mut s = Self::default();
        *s.0.get_mut(n / 64)? = 1 << (n % 64);
        Some(s)
    }

    fn has(&self, n: usize) -> bool {
        self.0[n / 64] >> (n % 64) & 1 != 0
    }
}

impl std::ops::BitOr for Set {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] | other.0[i]))
    }
}

/// Lowest and highest ground of an area, its wet samples and its plants.
struct Stretch {
    low: f32,
    high: f32,
    wet: usize,
    all: usize,
    plants: Set,
}

/// Samples of an area, in columns and rows from the one at the door.
type Zone = Vec<[i32; 2]>;

/// The areas of one drawing at one heading.
struct Turn {
    yaw: f32,
    stone: Zone,
    crown: Zone,
    garden: Zone,
    steps: Zone,
    landing: Zone,
    yard: Zone,
    /// What the garden looks out on.
    front: Zone,
    /// The floor with its apron and path, and the drive.
    garage: Option<[Zone; 2]>,
}

/// The surveyed ground of a plot, ready for any drawing.
pub(in super::super) struct Ground {
    field: Field,
    views: Vec<([f32; 2], View)>,
    start: Point,
    soil: Vec<Soil>,
    /// Plants with branches over a sample. None when something else is there.
    over: Vec<Option<Set>>,
    plants: Vec<Plant>,
}

impl Shape {
    /// The house and its garage with marble and steps.
    pub fn reach(&self) -> Area {
        let mut all = stone(self);
        all.0[1] -= FLIGHT;
        let g = self.garage.iter().flat_map(|g| std::iter::once(g.floor).chain(g.path));
        for Area(a, b) in g.map(|a| grown(a, APRON)) {
            for i in 0..2 {
                all.0[i] = all.0[i].min(a[i]);
                all.1[i] = all.1[i].max(b[i]);
            }
        }
        all
    }
}

/// The house with the marble around it.
pub(super) fn stone(shape: &Shape) -> Area {
    grown(shape.house, TERRACES)
}

fn grown(Area(a, b): Area, [left, front, right, back]: [f32; 4]) -> Area {
    Area([a[0] - left, a[1] - front], [b[0] + right, b[1] + back])
}

/// The drive from the garage `g` down to the ground, for a house whose door
/// stands at `door`.
pub(super) fn slope(field: &Field, g: &Annex, [x, y, z]: Point, yaw: f32) -> Option<Slope> {
    let (s, c) = yaw.to_radians().sin_cos();
    let ground = |[u, v]: [f32; 2]| Some(field.height([x + c * u - s * v, y + s * u + c * v])? - z);
    fit([g.floor.0, g.floor.1], [g.drive.0, g.drive.1], ground)
}

/// The samples of `area` of a house whose door is on a sample. As
/// `Field::covered`, for every door at once.
fn zone(yaw: f32, area: Area) -> Zone {
    let (s, c) = yaw.to_radians().sin_cos();
    let Area(near, far) = area.grown();
    let reach = [near, far, [near[0], far[1]], [far[0], near[1]]].map(|p| p[0].hypot(p[1]));
    let n = (reach.into_iter().fold(0., f32::max) / GRID) as i32 + 1;
    let within = |i: i32, j: i32| {
        let d = [i as f32 * GRID, j as f32 * GRID];
        let (u, v) = (c * d[0] + s * d[1], c * d[1] - s * d[0]);
        u >= near[0] && u <= far[0] && v >= near[1] && v <= far[1]
    };
    (-n..=n).flat_map(|j| (-n..=n).map(move |i| [i, j])).filter(|&[i, j]| within(i, j)).collect()
}

/// Samples from 6 to 60 m behind the middle of the back wall, 40 degrees to
/// each side.
fn outlook(yaw: f32, [u, v]: [f32; 2]) -> Zone {
    let (s, c) = yaw.to_radians().sin_cos();
    let far = |aside: i32, d: i32| {
        let (a, b) = (aside as f32 * 10.).to_radians().sin_cos();
        let (u, v) = (u + a * d as f32 * 6., v + b * d as f32 * 6.);
        [c * u - s * v, s * u + c * v].map(|m| (m / GRID).round() as i32)
    };
    (-4..=4).flat_map(|aside| (1..=10).map(move |d| far(aside, d))).collect()
}

impl Turn {
    fn new(shape: &Shape, yaw: f32) -> Self {
        let Area([left, front], [right, back]) = shape.house;
        let edge = front - TERRACES[1];
        let door = |half: f32, from: f32, to: f32| Area([shape.entrance - half, from], [shape.entrance + half, to]);
        let garage = shape.garage.map(|g| {
            let mut floor = zone(yaw, grown(g.floor, APRON));
            for p in g.path.map(|p| zone(yaw, grown(p, APRON))).into_iter().flatten() {
                if !floor.contains(&p) {
                    floor.push(p);
                }
            }
            [floor, zone(yaw, g.drive)]
        });
        Self {
            yaw,
            stone: zone(yaw, stone(shape)),
            crown: zone(yaw, grown(shape.house, [CROWN - 1., CROWN, CROWN - 1., TERRACE + CROWN - 1.])),
            garden: zone(yaw, Area([left, back], [right, back + TERRACE])),
            steps: zone(yaw, door(FLIGHT_HALF, edge - FLIGHT + 1., edge)),
            landing: zone(yaw, door(FLIGHT_HALF + 1., front - LANDING, front)),
            yard: zone(yaw, Area([left, front - YARD], [right, front])),
            front: outlook(yaw, [(left + right) * 0.5, back]),
            garage,
        }
    }
}

impl Ground {
    /// Plants of the models `clears` may be hidden for a house.
    pub fn new(mut record: Record, clears: &[u64]) -> Self {
        let count = record.field.cells.len();
        // None is something that stays.
        let mut stood = vec![Some(Set::default()); count];
        let mut touched = vec![false; count];
        let mut plants = Vec::new();
        for t in &record.things {
            let one = Set::one(plants.len()).filter(|_| clears.contains(&t.model));
            if one.is_some() {
                plants.push(Plant { model: t.model, at: t.at });
            }
            for &i in &t.cells {
                touched[i] = true;
                stood[i] = stood[i].zip(one).map(|(a, b)| a | b);
            }
        }
        let branch = |c: &Cell| (BRANCH..HEADROOM).contains(&c.above) && c.flags & super::NOTHING == 0;
        let mut over = vec![Some(Set::default()); count];
        for (i, cell) in record.field.cells.iter_mut().enumerate() {
            let Some(c) = cell else { continue };
            let free = stood[i].filter(|_| touched[i]);
            if branch(c) {
                over[i] = free;
            }
            if free.is_some() {
                (c.above, c.flags) = (HEADROOM, c.flags & !OBJECT);
            }
        }
        let field = record.field;
        let reached = field.reached(record.at);
        let soil = (0..count)
            .map(|i| {
                let Some(mut c) = field.cells[i] else { return Soil::Barred(Refusal::Unmeasured) };
                let wet = field.shallow(&c);
                if wet {
                    c.flags &= !super::WATER;
                }
                match c.blocked() {
                    Some(why) => Soil::Barred(why),
                    None if on_strip(field.at(i)) => Soil::Barred(Refusal::Near(STRIP_NAME)),
                    None if !reached[i] => Soil::Barred(Refusal::CutOff),
                    None => Soil::Open { z: c.z, wet, plants: stood[i].unwrap_or_default() },
                }
            })
            .collect();
        Self { field, views: record.views, start: record.at, soil, over, plants }
    }

    fn sample(&self, door: usize, [i, j]: [i32; 2]) -> Option<usize> {
        let u = (door % self.field.columns) as i32 + i;
        let v = (door / self.field.columns) as i32 + j;
        let inside = u >= 0 && v >= 0 && (u as usize) < self.field.columns && (v as usize) < self.field.rows;
        inside.then(|| v as usize * self.field.columns + u as usize)
    }

    /// `wade` allows shallow water in it.
    fn stretch(&self, door: usize, zone: &Zone, wade: bool) -> Result<Stretch, Refusal> {
        let mut out = Stretch { low: f32::MAX, high: f32::MIN, wet: 0, all: zone.len(), plants: Set::default() };
        for &p in zone {
            match self.soil[self.sample(door, p).ok_or(Refusal::Unmeasured)?] {
                Soil::Barred(why) => return Err(why),
                Soil::Open { wet: true, .. } if !wade => return Err(Refusal::Water),
                Soil::Open { z, wet, plants } => {
                    out.low = out.low.min(z);
                    out.high = out.high.max(z);
                    out.wet += usize::from(wet);
                    out.plants = out.plants | plants;
                }
            }
        }
        if out.low > out.high { Err(Refusal::Unmeasured) } else { Ok(out) }
    }

    /// Share of an outlook that is water, as far as it was surveyed.
    fn water(&self, door: usize, front: &Zone) -> f32 {
        let seen = front.iter().filter_map(|&p| self.field.cells[self.sample(door, p)?].as_ref());
        let (wet, all) = seen.fold((0, 0), |(wet, all), c| (wet + u32::from(c.flags & super::WATER != 0), all + 1));
        wet as f32 / f32::max(all as f32, 1.)
    }

    /// The plants in the way of a house that stands at `s`.
    pub fn plants_at(&self, shape: &Shape, s: &Stance) -> Vec<Plant> {
        let Some(door) = self.field.nearest([s.door[0], s.door[1]]) else { return Vec::new() };
        let turn = Turn::new(shape, s.yaw);
        let mut found = Set::default();
        for &p in turn.steps.iter().chain(&turn.stone).chain(&turn.garden) {
            if let Some(Soil::Open { plants, .. }) = self.sample(door, p).map(|i| self.soil[i]) {
                found = found | plants;
            }
        }
        for &p in &turn.crown {
            found = found | self.sample(door, p).and_then(|i| self.over[i]).unwrap_or_default();
        }
        self.listed(found)
    }

    fn listed(&self, plants: Set) -> Vec<Plant> {
        (0..self.plants.len()).filter(|&n| plants.has(n)).map(|n| self.plants[n]).collect()
    }

    /// Whether the drawing can stand with its origin on sample `door`.
    fn judge(&self, shape: &Shape, turn: &Turn, door: usize) -> Result<Stance, Refusal> {
        let steps = self.stretch(door, &turn.steps, false)?;
        let house = self.stretch(door, &turn.stone, true)?;
        let garden = self.stretch(door, &turn.garden, true)?;
        let mut plants = steps.plants | house.plants | garden.plants;
        for &p in &turn.crown {
            let i = self.sample(door, p).ok_or(Refusal::Unmeasured)?;
            plants = plants | self.over[i].ok_or(Refusal::Object)?;
        }
        let (mut low, mut high) = (house.low, house.high.max(steps.high));
        let garage = turn.garage.as_ref().map(|[floor, drive]| {
            let (floor, drive) = (self.stretch(door, floor, false)?, self.stretch(door, drive, false)?);
            Ok::<_, Refusal>((floor, drive))
        });
        let garage = garage.transpose()?;
        if let Some((floor, _)) = &garage {
            (low, high) = (low.min(floor.low), high.max(floor.high));
        }
        let floor = self.field.sea.map_or(high + LIFT, |w| (high + LIFT).max(w + FREEBOARD));
        let deepest = low.min(steps.low);
        if floor - deepest > STEP_LIMIT {
            return Err(Refusal::Steep(floor - deepest));
        }
        // Without a road no car drives up. There only the way in has to be
        // clear and dry, and mangroves may stand beside it.
        let yard = self.stretch(door, if self.field.island { &turn.landing } else { &turn.yard }, false)?;
        let level = |s: &Stretch| s.high - steps.low <= YARD_RISE && steps.low - s.low <= YARD_RISE;
        if garden.high > floor + 0.5 || yard.high > floor + 0.5 || !level(&yard) {
            return Err(Refusal::Yard);
        }
        let at = self.field.at(door);
        let mut climb = 0.;
        if let Some(((_, drive), g)) = garage.as_ref().zip(shape.garage.as_ref()) {
            let stands = [at[0], at[1], floor];
            if drive.high > floor || slope(&self.field, g, stands, turn.yaw).is_none() {
                return Err(Refusal::Yard);
            }
            climb = floor - drive.low;
        }
        let Area(a, b) = shape.house;
        let (s, c) = turn.yaw.to_radians().sin_cos();
        let world = |[u, v]: [f32; 2]| [at[0] + c * u - s * v, at[1] + s * u + c * v];
        let centre = world([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
        if let Some(k) = KEEPS.iter().find(|k| flat(centre, k.at) < k.solid + b[0] - a[0]) {
            return Err(Refusal::Near(k.name));
        }
        let view = view_at(&self.views, centre).map_or(0., |v| v.towards(turn.yaw));
        let water = self.water(door, &turn.front);
        let wet = house.wet as f32 / house.all as f32;
        let hide = self.listed(plants);
        // A metre of steps costs as much as a quarter of the view, or as water
        // before half of the garden. Dry ground under the terrace comes
        // before all of them.
        let score = 2. * view
            + water
            - 0.5 * (floor - steps.low)
            - 0.25 * (floor - low)
            - 0.25 * climb
            - if wet > 0. { 0.5 + wet } else { 0. }
            - 0.02 * hide.len() as f32
            - 0.003 * flat(centre, [self.start[0], self.start[1]]);
        Ok(Stance {
            door: [at[0], at[1], floor],
            yaw: turn.yaw,
            ground: low.min(steps.low),
            street: steps.low,
            arrive: [at[0], at[1], floor],
            view,
            wet,
            hide,
            score,
        })
    }

    /// The best place for a drawing, or the reason met most often. The order
    /// is fixed and only a higher score replaces an earlier one, so the same
    /// drawing always gets the same place.
    pub fn best(&self, shape: &Shape) -> Result<Stance, Refusal> {
        let mut found: Option<(Stance, usize)> = None;
        let mut why = Reasons::default();
        let mut attempt = |turn: &Turn, door: usize, found: &mut Option<(Stance, usize)>| {
            // A place that fails at its own door says nothing about the rest.
            if matches!(self.soil[door], Soil::Barred(_)) {
                return;
            }
            let at = self.field.at(door);
            if let Some((name, ..)) = clash(at) {
                why.note(Refusal::Near(name));
                return;
            }
            match self.judge(shape, turn, door) {
                // Nor does one that leaves the surveyed ground.
                Err(Refusal::Unmeasured) => {}
                Err(e) => why.note(e),
                Ok(mut s) => {
                    if found.as_ref().is_none_or(|(b, _)| s.score > b.score) {
                        let Some(p) = self.arrival(shape, turn, door, &s) else {
                            why.note(Refusal::CutOff);
                            return;
                        };
                        s.arrive = p;
                        *found = Some((s, door));
                    }
                }
            }
        };
        let (columns, rows) = (self.field.columns, self.field.rows);
        // Every 4 m, then every 2 m and 5 degrees where that finds nothing.
        for (step, count) in [(2, TURNS), (1, TURNS * 3)] {
            if found.is_some() {
                break;
            }
            let turns: Vec<_> = (0..count).map(|n| Turn::new(shape, n as f32 * 360. / count as f32)).collect();
            for v in (0..rows).step_by(step) {
                for u in (0..columns).step_by(step) {
                    for turn in &turns {
                        attempt(turn, v * columns + u, &mut found);
                    }
                }
            }
        }
        // Closer around the best one.
        if let Some((s, door)) = found.clone() {
            let (u, v) = ((door % columns) as i32, (door / columns) as i32);
            for n in -2..=2 {
                let turn = Turn::new(shape, (s.yaw + n as f32 * NUDGE).rem_euclid(360.));
                for j in (v - 2).max(0)..=(v + 2).min(rows as i32 - 1) {
                    for i in (u - 2).max(0)..=(u + 2).min(columns as i32 - 1) {
                        attempt(&turn, j as usize * columns + i as usize, &mut found);
                    }
                }
            }
        }
        found.map(|(s, _)| s).ok_or_else(|| why.commonest())
    }

    /// Dry open ground nearest to 34 m before the entrance, in sight of the
    /// door and joined to its steps. The camera of a house 36 m wide stands
    /// 25 m away. At West Key the ground 34 m before a door lay across a
    /// channel 1 m deep (HomeScout 20261222-070404-430).
    fn arrival(&self, shape: &Shape, turn: &Turn, door: usize, at: &Stance) -> Option<Point> {
        let gone = self.plants.iter().enumerate().filter(|(_, p)| at.hide.contains(p));
        let gone = gone.filter_map(|(n, _)| Set::one(n)).fold(Set::default(), |a, b| a | b);
        let samples = |z: &Zone| z.iter().filter_map(|&p| self.sample(door, p)).collect::<Vec<_>>();
        let mut marble = vec![false; self.soil.len()];
        samples(&turn.stone).into_iter().for_each(|i| marble[i] = true);
        let mut garage = vec![false; self.soil.len()];
        turn.garage.iter().flat_map(|g| samples(&g[0])).for_each(|i| garage[i] = true);

        // What stands on a sample or hangs low over it, but for the plants that
        // go. The ground of a hidden plant counts as clear in `cells`.
        let taken = |i: usize| {
            let Some(c) = self.field.cells[i] else { return true };
            let grows = matches!(self.soil[i], Soil::Open { plants, .. } if plants | gone != gone);
            grows || c.above < UNDER || c.flags & (OBJECT | super::INDOORS) != 0
        };
        let open = |i: usize| {
            let c = self.field.cells[i].filter(|_| !taken(i) && !marble[i] && !garage[i])?;
            // Closed for a house, but not under a high crown for the player.
            let ground = matches!(self.soil[i], Soil::Open { .. } | Soil::Barred(Refusal::Object));
            let shallow = !self.field.shallow(&c) || self.field.sea.is_some_and(|w| w - c.z <= PUDDLE);
            (ground && shallow).then_some(c.z)
        };
        // All that can be walked to from the steps, around the outside.
        let mut joined = vec![false; self.soil.len()];
        let mut queue: VecDeque<_> = samples(&turn.steps).into_iter().chain(samples(&turn.landing)).collect();
        queue.retain(|&i| open(i).is_some() && !std::mem::replace(&mut joined[i], true));
        while let Some(i) = queue.pop_front() {
            let Some(here) = open(i) else { continue };
            for n in [[-1, 0], [1, 0], [0, -1], [0, 1]].into_iter().filter_map(|p| self.sample(i, p)) {
                if !joined[n] && open(n).is_some_and(|z| (z - here).abs() <= WALK_RISE) {
                    joined[n] = true;
                    queue.push_back(n);
                }
            }
        }

        let [x, y, floor] = at.door;
        let (s, c) = turn.yaw.to_radians().sin_cos();
        let front = shape.house.0[1];
        let world = |u: f32, v: f32| [x + c * u - s * v, y + s * u + c * v];
        let target = world(shape.entrance, front);
        let mut places = Vec::new();
        for i in (0..self.soil.len()).filter(|&i| joined[i]) {
            // The hidden plants are back when the house is gone.
            let Soil::Open { z, wet: false, plants } = self.soil[i] else { continue };
            let p = self.field.at(i);
            let d = [p[0] - x, p[1] - y];
            let (u, v) = (c * d[0] + s * d[1] - shape.entrance, c * d[1] - s * d[0] - front);
            // Off the house and its steps.
            if plants == Set::default() && (z - floor).abs() < 3. && v < -TERRACES[1] - FLIGHT - 3. {
                places.push((u.hypot(v + 34.), [p[0], p[1], z]));
            }
        }
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let seen = |p: &Point| {
            let d = [target[0] - p[0], target[1] - p[1]];
            let far = d[0].hypot(d[1]);
            let steps = (far * 2.) as usize;
            (1..steps).all(|n| {
                let f = n as f32 / steps as f32;
                let line = p[2] + (floor - p[2]) * f + EYES;
                [-ASIDE, 0., ASIDE].into_iter().all(|a| {
                    let on = [p[0] + d[0] * f - d[1] / far * a, p[1] + d[1] * f + d[0] / far * a];
                    self.field.nearest(on).is_some_and(|i| {
                        let hill = self.field.cells[i].is_none_or(|c| c.z > line);
                        marble[i] || !(garage[i] || hill || taken(i))
                    })
                })
            })
        };
        places.into_iter().map(|p| p.1).find(seen)
    }
}

/// How often each reason was met.
pub(super) struct Reasons([(u32, Refusal); Refusal::KINDS]);

impl Default for Reasons {
    fn default() -> Self {
        Self([(0, Refusal::Unmeasured); Refusal::KINDS])
    }
}

impl Reasons {
    pub fn note(&mut self, why: Refusal) {
        let r = &mut self.0[why.kind()];
        // The gentlest slope says most about ground that is too steep.
        let keep = matches!((r.1, why), (Refusal::Steep(old), Refusal::Steep(new)) if old <= new);
        *r = (r.0 + 1, if keep { r.1 } else { why });
    }

    pub fn commonest(&self) -> Refusal {
        let mut top = (0, Refusal::CutOff);
        for &r in &self.0 {
            if r.0 > top.0 {
                top = r;
            }
        }
        top.1
    }
}
