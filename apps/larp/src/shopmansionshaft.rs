//! Where the stairs of a house go. `flight` knows two places, beside the
//! front hall, and they come first here. Only if neither is free on every
//! floor does the search below try the rest of the open floor, in all four
//! directions. The view from the front door to the garden stays free as long as
//! there is any other place. Same input, same answer.
use super::{
    Entrance, Plan, Rect, Side,
    edit::{self, LANDING},
    flight::{self, End, Issue, OnFloor},
    walls::{self, Panel},
};

/// From the head of an oak flight to its foot, seen from above.
pub const RUN: f32 = 5.98689;
const WALK: f32 = edit::WALK_CLEARANCE;
const HEAD: f32 = -1.20;
/// Keep the windows and the walk along an outer wall free.
const WINDOWS: f32 = 0.90;
/// Stone on a hall wall stands out this far from the wall's middle.
const LINED: f32 = 0.16;
/// How far a flight may move to need fewer pieces.
const SLIDE: f32 = 5.;
/// The same for one without a slope.
const REACH: f32 = 8.;
/// Most places which are counted for that.
const SLIDES: usize = 16;
/// Most tries of the search. A try floods one floor.
const TRIES: usize = 400;
/// Most places for one flight which are followed to the floor above.
const BRANCHES: usize = 12;

/// Which side of the house the first flight should take. The next one goes
/// on the other side.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Prefer {
    /// The side of the garage, or for the small flights wherever the floor
    /// above takes the fewest pieces.
    #[default]
    Auto,
    Left,
    Right,
}

impl Prefer {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Left, Self::Right];

    /// The same wish in a house which is built mirrored.
    pub fn mirrored(self) -> Self {
        match self {
            Self::Auto => Self::Auto,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// The side a drawing asks for, seen from the street.
impl From<Option<Side>> for Prefer {
    fn from(side: Option<Side>) -> Self {
        match side {
            None => Self::Auto,
            Some(Side::Left) => Self::Left,
            Some(Side::Right) => Self::Right,
        }
    }
}

/// The stairs of every house. `StairProbe.ps1` measures the pieces of the ship
/// stairs, and the end of its log names the kind to put here.
pub const BUILT: Make = Make::Ship;

/// Which stairs a house gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Make {
    /// Oak treads over a hidden slope.
    Oak,
    /// One model with steps of its own, off the bridge of a ship.
    Ship,
}

/// What a flight needs of both its floors. Lengths run from the head towards
/// the foot.
#[derive(Debug)]
pub struct Size {
    /// To the first nose.
    pub run: f32,
    /// Half the width with the guards on both sides.
    half: f32,
    /// Both ends of what stands on the lower floor.
    head_guard: f32,
    foot_guard: f32,
    /// Far end of the opening with its guard.
    far_guard: f32,
    /// Where a person stands before the first step.
    pub foot: f32,
    /// Place of its lamp along the flight and over the lower floor.
    pub lamp: [f32; 2],
    /// Offsets of the head from the half-metre grid of the rooms, for a flight
    /// along the grid and against it. They leave the same gap on both sides.
    grid: [f32; 2],
}

impl Default for Make {
    fn default() -> Self {
        BUILT
    }
}

impl Make {
    pub const ALL: [Self; 2] = [Self::Oak, Self::Ship];

    pub fn size(self) -> &'static Size {
        match self {
            Self::Oak => &Size {
                run: RUN,
                half: 0.99,
                head_guard: -0.24,
                foot_guard: 6.,
                far_guard: 4.74,
                foot: 7.,
                lamp: [3.6, 2.35],
                grid: [0.40, 0.10],
            },
            Self::Ship => &Size {
                run: 4.005,
                half: 1.05,
                head_guard: -0.05,
                foot_guard: 4.28,
                far_guard: 2.70,
                foot: 5.10,
                lamp: [2.6, 2.30],
                grid: [0.21, 0.29],
            },
        }
    }
}

/// One straight flight. It climbs towards -Y, turned by `turn` degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaft {
    /// Middle of the top edge, where the upper floor begins.
    pub lip: [f32; 2],
    pub turn: u16,
    pub make: Make,
}

impl Shaft {
    /// Beside the front hall. The small flight is the wider one, and stands
    /// on the grid of the search so that it keeps out of the view from a front
    /// door in the middle.
    fn usual(make: Make, side: Side) -> Self {
        let steps = flight::end(side, false).steps;
        let lip = match make {
            Make::Oak => [steps.center()[0], steps.min[1]],
            Make::Ship => [side.sign() * 1.75, 3. + make.size().grid[0]],
        };
        Self { lip, turn: 0, make }
    }

    pub fn size(self) -> &'static Size {
        self.make.size()
    }

    /// `u` runs across the flight, `v` from its head towards its foot.
    pub fn point(self, u: f32, v: f32) -> [f32; 2] {
        let [x, y] = self.lip;
        match self.turn {
            0 => [x + u, y + v],
            90 => [x - v, y + u],
            180 => [x - u, y - v],
            _ => [x + v, y - u],
        }
    }

    /// A place on the floor as seen along the flight.
    pub fn seen(self, p: [f32; 2]) -> [f32; 2] {
        let [x, y] = [p[0] - self.lip[0], p[1] - self.lip[1]];
        match self.turn {
            0 => [x, y],
            90 => [y, -x],
            180 => [-x, -y],
            _ => [-y, x],
        }
    }

    pub fn rect(self, u: [f32; 2], v: [f32; 2]) -> Rect {
        let (a, b) = (self.point(u[0], v[0]), self.point(u[1], v[1]));
        Rect {
            min: [a[0].min(b[0]), a[1].min(b[1])],
            max: [a[0].max(b[0]), a[1].max(b[1])],
        }
    }

    /// What the flight takes of the floor it leaves, or of the one it
    /// arrives at.
    pub fn end(self, up: bool) -> End {
        for side in [Side::Right, Side::Left] {
            if self == Self::usual(Make::Oak, side) {
                return flight::end(side, up);
            }
        }
        let size = self.size();
        let (guard, stop, mouth) = if up {
            let guard = [size.head_guard, size.foot_guard];
            (guard, size.foot, size.foot_guard)
        } else {
            ([-0.001, size.far_guard], HEAD, -0.001)
        };
        let far = if up { size.run } else { size.far_guard - 0.24 };
        let past = stop + if up { WALK } else { -WALK };
        End {
            side: if self.lip[0] < 0. {
                Side::Left
            } else {
                Side::Right
            },
            steps: self.rect([-0.75, 0.75], [0., far]),
            barrier: self.rect([-size.half, size.half], guard),
            stop: self.point(0., stop),
            approach: self.rect([-WALK, WALK], [mouth.min(past), mouth.max(past)]),
        }
    }
}

/// Floor of the first storeys which the flights and the walk to them take.
pub fn taken(shafts: &[Shaft], storeys: usize) -> Vec<(usize, Rect)> {
    let ends = shafts
        .iter()
        .enumerate()
        .flat_map(|(i, s)| [(i, s.end(true)), (i + 1, s.end(false))]);
    ends.filter(|e| e.0 < storeys)
        .map(|(level, e)| (level, e.barrier.union(e.approach)))
        .collect()
}

/// Why a house has no way up. `level` counts from zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoStair {
    pub level: usize,
    pub issue: Issue,
}

impl NoStair {
    pub fn reason(&self, plans: &[Plan]) -> String {
        let why = match self.issue {
            // Said the same way as in a house of one floor.
            Issue::Walls(e) => return e.reason().into(),
            Issue::Room(id) => {
                let kind = plans[self.level].rooms.iter().find(|r| r.id == id);
                match kind {
                    Some(r) => format!("the {:?} is in the way", r.spec.kind).to_lowercase(),
                    None => "a room is in the way".into(),
                }
            }
            Issue::Door(_) => "a door needs the space".into(),
            Issue::Wall => "a wall is in the way".into(),
            Issue::Space => "the house is too small for them".into(),
            Issue::Layout(_) => "they would close off part of the floor".into(),
        };
        format!("floor {}: no place for the stairs, {why}", self.level + 1)
    }

    /// What the flight in question would take of its floor in the place which
    /// is tried first. None if it could be either of two flights.
    pub fn place(&self, plans: &[Plan], prefer: Prefer, make: Make) -> Option<Rect> {
        let plan = plans.get(self.level)?;
        let spot = match self.issue {
            Issue::Room(id) => plan.rooms.iter().find(|r| r.id == id)?.floor,
            Issue::Door(e) => {
                let door = plan.doors.iter().find(|d| d.entrance == e)?;
                walls::passage(plan, *door).ok()?
            }
            _ => return None,
        };
        let first = first(plans, prefer);
        let at = |i: usize| Shaft::usual(make, if i % 2 == 0 { first } else { other(first) });
        let up = (self.level + 1 < plans.len()).then(|| at(self.level).end(true));
        let down = self.level.checked_sub(1).map(|i| at(i).end(false));
        let mut hit = [up, down].into_iter().flatten().filter(|e| {
            let solid = edit::intersects(e.barrier, spot);
            solid || matches!(self.issue, Issue::Room(_)) && edit::intersects(e.approach, spot)
        });
        let end = hit.next()?;
        hit.next().is_none().then_some(end.barrier)
    }
}

/// Floor in front of and behind every door, for the checks of a house.
#[cfg(test)]
pub fn passages(plan: &Plan) -> Vec<Rect> {
    let doors = plan.doors.iter();
    doors
        .filter_map(|&d| walls::passage(plan, d).ok())
        .collect()
}

fn wider(r: Rect, by: f32) -> Rect {
    Rect {
        min: r.min.map(|v| v - by),
        max: r.max.map(|v| v + by),
    }
}

/// One floor with what every try on it needs.
struct Floor<'a> {
    plan: &'a Plan,
    panels: Vec<Panel>,
    /// The view from the front door to the garden, on the ground floor.
    axis: Option<(Entrance, Rect)>,
    /// Whether people come in by the front door. The desk can ask about an
    /// upper floor alone, which has none.
    street: bool,
}

impl<'a> Floor<'a> {
    fn new(plan: &'a Plan, level: usize) -> Result<Self, Issue> {
        let front = plan
            .doors
            .iter()
            .find(|d| matches!(d.entrance, Entrance::Front(_)))
            .filter(|_| level == 0);
        Ok(Self {
            plan,
            street: front.is_some(),
            panels: walls::panels(plan).map_err(Issue::Walls)?,
            axis: front.map(|d| {
                let x = d.span.center()[0];
                let [near, far] = [plan.house.min[1], plan.house.max[1]];
                let view = Rect::between([x - WALK, near], [x + WALK, far]);
                (d.entrance, view)
            }),
        })
    }

    fn in_view(&self, r: Rect) -> bool {
        self.axis.is_some_and(|a| edit::intersects(r, a.1))
    }

    /// Quick look at one end of a flight, before the floor is walked.
    fn clear(&self, shaft: Shaft, up: bool) -> bool {
        let e = shaft.end(up);
        let around = wider(e.barrier, LINED);
        let meets = |r: Rect| edit::intersects(around, r) || edit::intersects(e.approach, r);
        edit::fits(self.plan.house, wider(e.barrier, WINDOWS))
            && edit::fits(self.plan.house, wider(e.approach, 0.11))
            && !edit::intersects(e.barrier, LANDING)
            && !self.in_view(e.barrier)
            && !self.plan.rooms.iter().any(|r| meets(r.floor))
            && !self.panels.iter().any(|p| meets(p.footprint()))
            && !self.plan.doors.iter().any(|&d| {
                walls::passage(self.plan, d).is_ok_and(|a| edit::intersects(e.barrier, a))
            })
    }

    fn check(&self, down: Option<Shaft>, up: Option<Shaft>) -> Result<(), Issue> {
        let ends = OnFloor {
            up: up.map(|s| s.end(true)),
            down: down.map(|s| s.end(false)),
        };
        if let OnFloor {
            up: Some(a),
            down: Some(b),
        } = ends
            && (edit::intersects(wider(a.barrier, WALK), b.barrier)
                || edit::intersects(a.approach, b.barrier))
        {
            return Err(Issue::Space);
        }
        flight::check(self.plan, &self.panels, !self.street, ends)
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// The flights of a house from the ground up, one less than it has floors.
pub fn find(plans: &[Plan], prefer: Prefer, make: Make) -> Result<Vec<Shaft>, NoStair> {
    if plans.len() < 2 {
        return Ok(Vec::new());
    }
    let mut floors = Vec::with_capacity(plans.len());
    for (level, plan) in plans.iter().enumerate() {
        floors.push(Floor::new(plan, level).map_err(|issue| NoStair { level, issue })?);
    }
    let first = first(plans, prefer);
    let mut refused = None;
    for first in [first, other(first)] {
        match usual(&floors, first, make) {
            Ok(shafts) if make == Make::Oak => return Ok(shafts),
            // The small ones have more places on the side they should take,
            // and the search begins with this one.
            Ok(_) => {}
            // The preferred side has the more useful reason.
            Err(e) => refused = refused.or(Some(e)),
        }
    }
    if let Some(found) = search(&floors, first, make) {
        return Ok(found);
    }
    // Rather stairs in the view than no upper floor.
    if floors[0].axis.take().is_some()
        && let Some(found) = search(&floors, first, make)
    {
        return Ok(found);
    }
    let mut refused = refused.unwrap_or(NoStair {
        level: 0,
        issue: Issue::Space,
    });
    if matches!(refused.issue, Issue::Space) {
        // The ground floor alone is never too small.
        refused.level = refused.level.max(1);
    }
    Err(refused)
}

fn search(floors: &[Floor], first: Side, make: Make) -> Option<Vec<Shaft>> {
    let mut search = Search {
        first,
        ..Search::new(floors, make)
    };
    search.climb(0).then_some(search.found)
}

/// Whether the stairs of this house can leave the view through it free.
#[cfg(test)]
pub fn leaves_view(plans: &[Plan], make: Make) -> bool {
    let floors = (0..).zip(plans).map(|(level, p)| Floor::new(p, level));
    let floors: Result<Vec<_>, _> = floors.collect();
    floors.is_ok_and(|f| search(&f, first(plans, Prefer::Auto), make).is_some())
}

/// The floors of a house which has these stairs.
fn standing<'a>(plans: &'a [Plan], shafts: &[Shaft]) -> Option<Vec<Floor<'a>>> {
    let floors = (0..).zip(plans).map(|(level, p)| Floor::new(p, level));
    let mut floors: Vec<_> = floors.collect::<Result<_, _>>().ok()?;
    if floors[0].in_view(shafts[0].end(true).barrier) {
        // They stand there because there was no other place.
        floors[0].axis = None;
    }
    Some(floors)
}

/// The place for the flight up from `level` which costs the least, while all
/// the others stay. A wish for one side of the house is kept.
pub fn cheapest(
    plans: &[Plan],
    prefer: Prefer,
    shafts: &[Shaft],
    level: usize,
    cost: impl Fn(Shaft) -> Option<i32>,
) -> Option<Shaft> {
    let floors = standing(plans, shafts)?;
    let now = shafts[level];
    let search = Search {
        first: first(plans, prefer),
        ..Search::new(&floors, now.make)
    };
    let mut places = search.places(level);
    // One in every metre is enough. They come nearest first.
    let whole = |s: &Shaft| {
        let [x, y] = [0, 1].map(|i| (s.lip[i] * 2.).floor() as i32);
        x % 2 == 0 && y % 2 == 0
    };
    let far = |s: &Shaft| (s.lip[0] - now.lip[0]).hypot(s.lip[1] - now.lip[1]);
    let side = |s: &Shaft| prefer == Prefer::Auto || s.lip[0] * now.lip[0] > 0.;
    places.retain(|s| whole(s) && far(s) < REACH && side(s));
    let mut all: Vec<_> = [now]
        .into_iter()
        .chain(places)
        .enumerate()
        .filter_map(|(i, s)| Some((cost(s)?, i, s)))
        .collect();
    all.sort_by_key(|&(cost, i, _)| (cost, i));
    let all = all.into_iter().map(|a| a.2);
    all.take(TRIES).find(|&s| free(&floors, shafts, level, s))
}

/// What the flight up from the ground floor loses if somebody in the front door
/// does not see it, or only its underside. Counted in pieces, for that many
/// more are worth a better place.
pub fn plain(ground: &Plan, s: Shaft) -> i32 {
    const UNSEEN: i32 = 4;
    const UNDERSIDE: i32 = 3;
    let mut doors = ground.doors.iter();
    let Some(door) = doors.find(|d| matches!(d.entrance, Entrance::Front(_))) else {
        return 0;
    };
    let [from, middle] = [door.span.center(), s.point(0., s.size().run * 0.5)];
    let to = [middle[0] - from[0], middle[1] - from[1]];
    // The front door looks along Y. At more than 50 degrees beside it one has
    // to turn around for the stairs.
    let aside = to[0].abs() > to[1] * 1.2;
    let hidden = ground.rooms.iter().any(|r| {
        (0..=40).any(|i| {
            let p = [0, 1].map(|j| from[j] + to[j] * i as f32 / 40.);
            (0..2).all(|j| r.floor.min[j] < p[j] && p[j] < r.floor.max[j])
        })
    });
    if aside || hidden {
        return UNSEEN;
    }
    // One metre in the direction it climbs.
    let [a, b] = [s.point(0., 0.), s.point(0., -1.)];
    let up = [b[0] - a[0], b[1] - a[1]];
    let away = (up[0] * to[0] + up[1] * to[1]) / to[0].hypot(to[1]);
    if away < -0.5 { UNDERSIDE } else { 0 }
}

/// Can the flight up from `level` stand there while the others stay?
fn free(floors: &[Floor], shafts: &[Shaft], level: usize, s: Shaft) -> bool {
    let at = |i: usize| {
        if i == level {
            Some(s)
        } else {
            shafts.get(i).copied()
        }
    };
    [level, level + 1].iter().all(|&l| {
        let down = l.checked_sub(1).and_then(at);
        floors[l].check(down, at(l)).is_ok()
    })
}

/// Other places for the flight up from `level`, the nearest first, while all
/// the others stay.
pub fn near(plans: &[Plan], prefer: Prefer, shafts: &[Shaft], level: usize) -> Vec<Shaft> {
    let Some(floors) = standing(plans, shafts) else {
        return Vec::new();
    };
    let now = shafts[level];
    let search = Search {
        first: first(plans, prefer),
        ..Search::new(&floors, now.make)
    };
    let far = |s: &Shaft| (s.lip[0] - now.lip[0]).hypot(s.lip[1] - now.lip[1]);
    let mut places = search.places(level);
    // One in every metre is enough.
    let whole = |s: &Shaft| {
        let [x, y] = [0, 1].map(|i| ((s.lip[i] - now.lip[i]) * 2.).round() as i32);
        x % 2 == 0 && y % 2 == 0
    };
    places.retain(|s| s.turn == now.turn && far(s) < SLIDE && whole(s));
    places.sort_by(|a, b| far(a).total_cmp(&far(b)));
    places
        .into_iter()
        .filter(|&s| free(&floors, shafts, level, s))
        .take(SLIDES)
        .collect()
}

fn first(plans: &[Plan], prefer: Prefer) -> Side {
    match prefer {
        Prefer::Auto => flight::garage_side(&plans[0]),
        Prefer::Left => Side::Left,
        Prefer::Right => Side::Right,
    }
}

/// The places beside the front hall, alternating from `first`.
fn usual(floors: &[Floor], first: Side, make: Make) -> Result<Vec<Shaft>, NoStair> {
    let shafts: Vec<_> = (1..floors.len())
        .map(|i| Shaft::usual(make, if i % 2 == 1 { first } else { other(first) }))
        .collect();
    for (level, f) in floors.iter().enumerate() {
        let down = level.checked_sub(1).map(|i| shafts[i]);
        let up = shafts.get(level).copied();
        // A front door out of the middle may look straight at this flight.
        if let (Some(s), Some((door, view))) = (up, f.axis)
            && edit::intersects(s.end(true).barrier, view)
        {
            return Err(NoStair {
                level,
                issue: Issue::Door(door),
            });
        }
        f.check(down, up)
            .map_err(|issue| NoStair { level, issue })?;
    }
    Ok(shafts)
}

struct Search<'a> {
    floors: &'a [Floor<'a>],
    make: Make,
    first: Side,
    tries: usize,
    /// Places for each flight, best first, once they are needed.
    places: Vec<Option<Vec<Shaft>>>,
    found: Vec<Shaft>,
}

impl<'a> Search<'a> {
    fn new(floors: &'a [Floor<'a>], make: Make) -> Self {
        Self {
            floors,
            make,
            first: Side::Right,
            tries: 0,
            places: (1..floors.len()).map(|_| None).collect(),
            found: Vec::new(),
        }
    }

    fn climb(&mut self, level: usize) -> bool {
        let down = self.found.last().copied();
        if level + 1 == self.floors.len() {
            self.tries += 1;
            return self.floors[level].check(down, None).is_ok();
        }
        if self.places[level].is_none() {
            self.places[level] = Some(self.places(level));
        }
        let mut branches = 0;
        for i in 0.. {
            let Some(shaft) = self.places[level].as_ref().and_then(|p| p.get(i).copied()) else {
                break;
            };
            if self.tries >= TRIES || branches >= BRANCHES {
                break;
            }
            self.tries += 1;
            if self.floors[level].check(down, Some(shaft)).is_err() {
                continue;
            }
            branches += 1;
            self.found.push(shaft);
            if self.climb(level + 1) {
                return true;
            }
            self.found.pop();
        }
        false
    }

    fn places(&self, level: usize) -> Vec<Shaft> {
        let side = if level % 2 == 0 {
            self.first
        } else {
            other(self.first)
        };
        let size = self.make.size();
        let ends = [size.head_guard, size.foot_guard];
        let middle = |s: Shaft| s.rect([-size.half, size.half], ends).center();
        let goal = middle(Shaft::usual(self.make, side));
        let house = self.floors[0].plan.house;
        let mut out = Vec::new();
        for turn in [0, 90, 180, 270] {
            // Rooms stand on a half-metre grid.
            let [along, against] = size.grid;
            let offset = match turn {
                0 => [0.25, along],
                90 => [against, 0.25],
                180 => [0.25, against],
                _ => [along, 0.25],
            };
            let count = [0, 1].map(|i| ((house.max[i] - house.min[i]) * 2.) as usize);
            for j in 0..count[1] {
                for i in 0..count[0] {
                    let shaft = Shaft {
                        lip: [
                            house.min[0].floor() + offset[0] + i as f32 * 0.5,
                            house.min[1].floor() + offset[1] + j as f32 * 0.5,
                        ],
                        turn,
                        make: self.make,
                    };
                    if self.floors[level].clear(shaft, true)
                        && self.floors[level + 1].clear(shaft, false)
                    {
                        let [x, y] = middle(shaft);
                        let mut cost = (x - goal[0]).hypot(y - goal[1]);
                        if turn != 0 {
                            cost += 3.;
                        }
                        if x * side.sign() < 0. {
                            cost += 2.;
                        }
                        out.push((cost, shaft));
                    }
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, s)| s).collect()
    }
}
