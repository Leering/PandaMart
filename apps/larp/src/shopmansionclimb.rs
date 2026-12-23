//! The stairs of a house, from the places `shaft` found for them. An oak
//! flight has 19 rises of 0.21 m between glass on both sides. The player walks
//! on a hidden slope through the middle of the treads, and hidden walls stand
//! in the glass. `ship` builds the other kind. Every deck, floor and ceiling
//! over a flight is cut open and closed again around it with whole props.
//!
//! A flight is laid out as if its head were the origin: `u` across, `v`
//! towards the foot, `z` over the floor it leaves.
use super::super::mansionplan::{
    Axis, Entrance, Plan, Rect, finish, floor,
    shaft::{self, Make, Prefer, RUN, Shaft},
    stair::{Check, Part, Probe},
    tread,
};
use super::budget::Want;
use super::sheet::Stone;
use super::well::{self, Floor, cut};
use super::{
    Extra, ORIGIN, Role, Sample, Shell, WALL_HEIGHT, cloth, facade, interior, luxe, mm3, oak,
    rooms, ship, site, world,
};

const RISES: usize = 19;
pub(super) const TREADS: usize = RISES - 1;
/// So many pieces more than a plain slope.
pub(super) const STEPS: usize = TREADS - 2;
const RISE: f32 = WALL_HEIGHT / RISES as f32;
const GOING: f32 = RUN / RISES as f32;
/// The slope meets both floors half a tread before the first and after the
/// last nose, so a foot is never more than half a rise off the stone.
pub(super) const SHIFT: f32 = GOING * 0.5;
/// Polished floor over the raw deck.
const FLOOR: f32 = 0.012;

const PANEL: &str = "prop_am_wall_partition_01a";
const PANEL_SCALE: f32 = 1.10;
const PANEL_TOP: f32 = 3.59424;
const PANEL_FACE: f32 = 0.109863;
/// Oak blocks 1.91 m wide, 1.39 m deep and 208 mm thick. That is nearly one
/// rise, so the steps are closed. A marble slab is thinner and shows its raw
/// back between two steps.
const TREAD: f32 = 4.33;
/// Marble leaves as wide as the treads.
const LEAF: f32 = 1.2526;
const LEAF_FACE: f32 = 0.021484;
const LEAF_MIDDLE: f32 = 0.754408;
const LEAF_LONG: f32 = 2.9502;
/// From the line of the noses straight down to the ceiling under the flight.
/// The back edge of a tread is 1.111 m below that line.
const UNDER: f32 = 1.13;
/// The slope without treads is a sheet of this thickness.
const SHEET: f32 = 0.07;

/// Inner faces of the hidden walls.
const GUARD: f32 = 0.827;
const PANE: f32 = 0.962;
const RAIL: f32 = 1.10;
/// The lower glass begins here. Before it there is 2.1 m of headroom under
/// the flight, and a hidden wall stops the player at its low part.
const LOW: f32 = 1.45;
const FOOT: f32 = 6.;
const FAR: f32 = cut(Make::Oak).far;
const LIP: f32 = cut(Make::Oak).lip;

/// Stairs of a finished house, for the survey.
#[derive(Clone, Default)]
pub(super) struct Climb {
    pub shafts: Vec<Shaft>,
    /// Slopes and guards. They keep their collision and are not shown.
    pub hidden: Vec<Extra>,
    pub probes: Vec<Probe>,
    pub headroom: f32,
    /// The house stands mirrored on its site.
    pub mirrored: bool,
}

impl Climb {
    /// Floor of a storey which the flights and the walk to them take.
    pub fn floor(&self, level: usize) -> impl Iterator<Item = Rect> {
        let all = shaft::taken(&self.shafts, level + 1).into_iter();
        all.filter(move |r| r.0 == level).map(|r| r.1)
    }

    /// The openings by the floor under them, with the flight in them.
    pub fn openings(&self) -> Vec<(usize, Rect)> {
        let shafts = self.shafts.iter().enumerate();
        shafts
            .map(|(level, s)| {
                let (run, half) = (s.size().run, cut(s.make).half);
                (level, s.rect([-half, half], [0., run]))
            })
            .collect()
    }

    /// Where a person stands before the foot and after the head of every
    /// flight on that site. The height is that of a player's own position.
    pub fn ends(&self, stand: &site::Stand) -> Vec<[[f32; 3]; 2]> {
        let shafts = self.shafts.iter().enumerate();
        shafts
            .map(|(level, &shaft)| {
                let foot = shaft.size().run + 1.;
                [[0., foot, 1.05], [0., -1.2, WALL_HEIGHT + 1.05]]
                    .map(|p| stand.point(world(lift(shaft, level, p))))
            })
            .collect()
    }

    pub fn report(&self) -> Vec<String> {
        if self.shafts.is_empty() {
            return Vec::new();
        }
        vec![format!(
            "stairs with {} flights, {:.2} m of headroom and {} contacts to check",
            self.shafts.len(),
            self.headroom,
            self.probes.len()
        )]
    }
}

/// Which side of a turned piece goes where along one axis.
#[derive(Clone, Copy)]
enum At {
    Lo(f32),
    Mid(f32),
    Hi(f32),
}
use At::{Hi, Lo, Mid};

/// A piece with its pose, standing at the origin.
fn posed(name: &str, [tilt, pitch, heading]: [f32; 3], scale: f32, role: Role) -> Extra {
    Extra {
        model: mm3(name),
        at: [0.; 3],
        heading,
        nosnap: true,
        tilt,
        pitch,
        scale,
        collision: role == Role::Structure,
        role,
    }
}

/// Move a piece so that its loaded box lies as asked.
fn set(mut p: Extra, to: [At; 3]) -> Extra {
    let home = Extra { at: ORIGIN, ..p };
    let Some((_, [lo, hi])) = facade::around_pose(&home) else {
        return p;
    };
    p.at = std::array::from_fn(|i| match to[i] {
        Lo(v) => v - lo[i],
        Mid(v) => v - (lo[i] + hi[i]) * 0.5,
        Hi(v) => v - hi[i],
    });
    p
}

fn slope() -> (f32, f32) {
    WALL_HEIGHT.atan2(RUN).sin_cos()
}

/// Height of the slope under a foot.
fn height(v: f32) -> f32 {
    (RUN + SHIFT - v) * WALL_HEIGHT / RUN
}

/// `s` metres up the slope from the lower floor.
fn along(s: f32) -> [f32; 2] {
    let (sin, cos) = slope();
    [RUN + SHIFT - s * cos, s * sin]
}

fn ramps() -> [Extra; 2] {
    let (sin, cos) = slope();
    let k = PANEL_SCALE;
    let whole = RUN.hypot(WALL_HEIGHT);
    // The spare length goes into the floor at the foot.
    [-0.36, whole + 0.004 - PANEL_TOP * k].map(|from| {
        let [v, z] = along(from);
        let tilt = 90. - WALL_HEIGHT.atan2(RUN).to_degrees();
        let mut p = posed(PANEL, [tilt, 0., 0.], k, Role::Structure);
        p.at = [0., v - sin * PANEL_FACE * k, z - cos * PANEL_FACE * k];
        p
    })
}

/// Two marble leaves along the slope. `face` gives their polished side at
/// distance `s`, `down` turns it to the floor below, `ends` are the
/// distances which both together reach.
fn leaves(down: bool, ends: [f32; 2], drop: f32) -> [Extra; 2] {
    let angle = WALL_HEIGHT.atan2(RUN).to_degrees();
    let pitch = if down { 90. + angle } else { angle - 90. };
    let long = LEAF_LONG * LEAF;
    let (_, cos) = slope();
    std::array::from_fn(|i| {
        let mut p = posed(tread::MODEL, [0., pitch, 90.], LEAF, Role::Finish);
        // The leaf runs up from its pivot, or down from it.
        let s = match (i, down) {
            (0, false) => ends[0],
            (_, false) => ends[1] - long,
            (0, true) => ends[0] + long,
            (_, true) => ends[1],
        };
        let [v, z] = along(s);
        let anchor = site::turned([LEAF_FACE * LEAF, LEAF_MIDDLE * LEAF, 0.], &p);
        let lift = i as f32 * 0.004 / cos;
        p.at = [-anchor[0], v - anchor[1], z - drop + lift - anchor[2]];
        p
    })
}

/// Where each step of a flight begins, from the lowest and as its distance
/// from the head. A slope has none.
pub(super) fn noses(make: Make, stepped: bool) -> Vec<f32> {
    match make {
        Make::Oak if !stepped => Vec::new(),
        Make::Oak => (0..TREADS).map(|i| RUN - i as f32 * GOING).collect(),
        Make::Ship => ship::steps().map(|s| s[0]).collect(),
    }
}

/// The stone of one flight, on treads or as a plain slope.
fn stone(treads: bool) -> Vec<Extra> {
    let (sin, cos) = slope();
    let mut out = Vec::new();
    // Both leaves of the ceiling end inside the decks, or at the top edge.
    let ceiling = |drop: f32| {
        let top = ((3.63 + drop) / sin).max((RUN + SHIFT - LIP) / cos);
        leaves(true, [(drop - 0.05) / sin, top], drop)
    };
    if treads {
        let block = posed(oak::MODEL, [0.; 3], TREAD, Role::Finish);
        out.extend((0..TREADS).map(|i| {
            let nose = Hi(RUN - i as f32 * GOING);
            set(block, [Mid(0.), nose, Hi((i + 1) as f32 * RISE + FLOOR)])
        }));
        // The noses lie half a rise over the slope.
        out.extend(ceiling(UNDER - RISE * 0.5 - FLOOR));
    } else {
        let whole = RUN.hypot(WALL_HEIGHT);
        out.extend(leaves(false, [-0.10, whole - 0.02], -FLOOR));
        out.extend(ceiling(SHEET / slope().1));
    }
    out
}

/// Glass on both sides and at the far end of the opening, each sheet with
/// a hidden wall in it.
fn guards() -> (Vec<Extra>, Vec<Extra>) {
    let top = WALL_HEIGHT + RAIL;
    let pane = |long: f32, heading, to| {
        let p = posed(
            luxe::GLASS,
            [0., 0., heading],
            long / luxe::WIDTH,
            Role::Glass,
        );
        set(p, to)
    };
    let wall = |long: f32, heading, to| {
        let p = posed(floor::MODEL, [0., 0., heading], long / 6., Role::Structure);
        set(p, to)
    };
    let mut glass = Vec::new();
    let mut walls = Vec::new();
    for side in [-1., 1.] {
        let heading = if side < 0. { 270. } else { 90. };
        let inner = if side < 0. { Hi(-GUARD) } else { Lo(GUARD) };
        // The sheets lap by 73 mm, a few millimetres apart.
        glass.push(pane(
            FAR,
            heading,
            [Mid(side * (PANE + 0.003)), Lo(0.), Hi(top)],
        ));
        walls.push(wall(FAR, heading, [inner, Lo(0.), Hi(top)]));
        let long = FOOT - LOW;
        glass.push(pane(
            long,
            heading,
            [Mid(side * (PANE - 0.003)), Hi(FOOT), Hi(2.39)],
        ));
        walls.push(wall(long, heading, [inner, Hi(FOOT), Hi(2.404)]));
    }
    glass.push(pane(1.94, 0., [Mid(0.), Mid(FAR + 0.035), Hi(top)]));
    walls.push(wall(1.98, 0., [Mid(0.), Lo(FAR), Hi(top)]));
    // On end, as wide as the flight.
    let under = posed(floor::MODEL, [0., 90., 0.], 0.53, Role::Structure);
    walls.push(set(under, [Mid(0.), Lo(LOW + 0.02), Hi(2.)]));
    (glass, walls)
}

/// From the flight's own frame to house metres on `level`.
pub(super) fn lift(shaft: Shaft, level: usize, [u, v, z]: [f32; 3]) -> [f32; 3] {
    let [x, y] = shaft.point(u, v);
    [x, y, z + level as f32 * WALL_HEIGHT]
}

pub(super) fn stage(shaft: Shaft, level: usize, mut p: Extra) -> Extra {
    p.at = world(lift(shaft, level, p.at));
    p.heading = (p.heading + f32::from(shaft.turn)).rem_euclid(360.);
    p
}

fn part(p: &Extra) -> Option<Part> {
    let model = [PANEL, floor::MODEL, oak::MODEL]
        .into_iter()
        .chain(Stone::ALL.map(Stone::model))
        .chain(ship::SOLID)
        .find(|m| mm3(m) == p.model)?;
    Some(Part {
        model,
        at: std::array::from_fn(|i| p.at[i] - ORIGIN[i]),
        heading: p.heading,
        tilt: p.tilt,
    })
}

fn flat([lo, hi]: [[f32; 3]; 2]) -> Rect {
    Rect {
        min: [lo[0], lo[1]],
        max: [hi[0], hi[1]],
    }
}

fn holds(r: Rect, p: [f32; 2]) -> bool {
    (0..2).all(|i| r.min[i] < p[i] && p[i] < r.max[i])
}

fn shrunk(r: Rect, by: f32) -> Rect {
    Rect {
        min: r.min.map(|v| v + by),
        max: r.max.map(|v| v - by),
    }
}

/// Move flights for their looks alone, where neither the steps nor the opening
/// over them take objects. The first one goes to the nearest place at which the
/// front door sees its steps. The others stay where they are if they can.
pub(super) fn show(flat: &Shell, plans: &[Plan], prefer: Prefer, shafts: &mut [Shaft]) {
    for level in 0..shafts.len() {
        let house = plans[level + 1].house;
        let Some(floor) = Floor::find(&flat.pieces, level + 1, house) else {
            continue;
        };
        let floor = floor.keeping(heads(flat, plans, level));
        let cost = |s: Shaft| {
            floor.open(s, None).ok()?;
            Some(if level == 0 {
                shaft::plain(&plans[0], s)
            } else {
                0
            })
        };
        if cost(shafts[level]) != Some(0)
            && let Some(best) = shaft::cheapest(plans, prefer, shafts, level, cost)
        {
            shafts[level] = best;
        }
    }
}

/// Move flights to where their openings take the fewest pieces. `flat` is the
/// same house without stairs. The places are not far from the first ones. A
/// few pieces more are worth a flight which shows its steps to the front door,
/// if it is to be `shown`.
pub(super) fn thrift(
    flat: &Shell,
    plans: &[Plan],
    prefer: Prefer,
    shown: bool,
    shafts: &mut [Shaft],
) {
    for level in 0..shafts.len() {
        let house = plans[level + 1].house;
        let Some(floor) = Floor::find(&flat.pieces, level + 1, house) else {
            continue;
        };
        let floor = floor.keeping(heads(flat, plans, level));
        let cost = |s: Shaft| floor.open(s, None).map_or(i32::MAX, |o| o.cost());
        if shafts[level].make != Make::Oak {
            // Shorter ones have more places, and any direction will do.
            // The next best ones are kept, for the best may stand in the way.
            let most = std::cell::Cell::new(None);
            let cost = |s: Shaft| {
                let plain = if shown && level == 0 {
                    shaft::plain(&plans[0], s)
                } else {
                    0
                };
                let limit = most.get().map(|m: i32| m + 3 - plain);
                let cost = floor.open(s, limit).ok()?.cost() + plain;
                most.set(Some(most.get().map_or(cost, |m| m.min(cost))));
                Some(cost)
            };
            let best = shaft::cheapest(plans, prefer, shafts, level, cost);
            shafts[level] = best.unwrap_or(shafts[level]);
            continue;
        }
        let near = shaft::near(plans, prefer, shafts, level);
        // Of equal ones the first and nearest.
        if let Some((_, best)) = [shafts[level]]
            .into_iter()
            .chain(near)
            .map(|s| (cost(s), s))
            .min_by_key(|s| s.0)
        {
            shafts[level] = best;
        }
    }
}

/// What reaches up to the ceiling of a floor: its doors, and the lamps which
/// already hang there.
pub(super) fn heads(s: &Shell, plans: &[Plan], level: usize) -> Vec<Rect> {
    let doors = plans[level].doors.iter();
    let doors = doors.filter(|d| !matches!(d.entrance, Entrance::Vehicle(_)));
    let doors = doors.map(|d| {
        let [x, y] = d.span.center();
        let long = (d.span.high - d.span.low) * 0.5;
        let half = if d.span.axis == Axis::X {
            [long, 0.2]
        } else {
            [0.2, long]
        };
        Rect::between([x - half[0], y - half[1]], [x + half[0], y + half[1]])
    });
    let lamps = s.furnishings.iter().flatten().filter(|p| p.level == level);
    let lamps = lamps.filter(|p| interior::is_fixture(p.name));
    let lamps = lamps.filter_map(|p| rooms::bounds(&p.prop));
    let base = level as f32 * WALL_HEIGHT;
    let hangs = |b: &[[f32; 3]; 2]| b[1][2] > base + 3.3;
    let lamps = lamps.filter(hangs).map(|b| cloth::at_ceiling(b, base));
    doors.chain(lamps.map(flat)).collect()
}

/// How many objects each of these flights would add to `flat`, a shell without
/// stairs: its own pieces and what the floor over it takes more with the
/// opening. Nothing is placed. None if one of them does not fit.
#[cfg(test)]
pub(super) fn objects(flat: &Shell, plans: &[Plan], shafts: &[Shaft]) -> Option<Vec<usize>> {
    let one = |(level, &shaft): (usize, &Shaft)| {
        let floor = Floor::find(&flat.pieces, level + 1, plans[level + 1].house)?;
        let floor = floor.keeping(heads(flat, plans, level));
        let own = match shaft.make {
            Make::Oak => {
                let (glass, walls) = guards();
                ramps().len() + glass.len() + walls.len() + stone(true).len()
            }
            Make::Ship => ship::flight(1., floor.stone()).len(),
        };
        usize::try_from(floor.open(shaft, None).ok()?.cost() + own as i32).ok()
    };
    shafts.iter().enumerate().map(one).collect()
}

/// A ray in the frame of a flight and what it has to meet there.
pub(super) struct Contact {
    pub check: Check,
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// Which of the pieces of the flight.
    pub owner: usize,
    pub expected: [f32; 3],
}

/// Build every flight into a finished shell.
pub(super) fn raise(s: &mut Shell, plans: &[Plan]) -> Result<(), String> {
    if s.climb.shafts.is_empty() {
        s.climb = Climb::default();
    }
    for level in 0..s.climb.shafts.len() {
        let heads = heads(s, plans, level);
        flight(s, plans, level, heads)?;
    }
    Ok(())
}

/// The flight from `level` to the next floor, after all those below it. `heads`
/// as the function of this name. Of the furniture and the terms it reads only
/// these and whether its own steps are asked for (`Want::Treads`).
pub(super) fn flight(
    s: &mut Shell,
    plans: &[Plan],
    level: usize,
    heads: Vec<Rect>,
) -> Result<(), String> {
    let mut climb = std::mem::take(&mut s.climb);
    if level == 0 {
        climb.headroom = f32::INFINITY;
    }
    let shaft = climb.shafts[level];
    let house = plans[level + 1].house;
    let floor = Floor::find(&s.pieces, level + 1, house).ok_or_else(|| {
        let n = level + 2;
        format!("floor {n}: no finished floor at the head of the stairs")
    })?;
    let floor = floor.keeping(heads);
    let under = floor.open(shaft, None)?.put(s);
    // Those with collision first, then what is only looked at.
    let (mut new, solid, contacts) = match shaft.make {
        Make::Oak => {
            let (glass, walls) = guards();
            let mut new: Vec<Extra> = ramps().into_iter().chain(walls).collect();
            let solid = new.len();
            new.extend(glass);
            new.extend(stone(s.terms.takes(Want::Treads(level))));
            (new, solid, contacts())
        }
        Make::Ship => {
            // The other hand once more if the whole house is turned.
            let rail = if climb.mirrored { -1. } else { 1. };
            let new = ship::flight(rail, floor.stone());
            (new, 0, ship::contacts(rail))
        }
    };
    for p in &mut new {
        *p = stage(shaft, level, *p);
    }
    s.finishes += new.len();
    s.pieces.extend_from_slice(&new);
    survey(s, level, shaft, &new, contacts, under, &mut climb)
        .map_err(|e| format!("floor {}: {e}", level + 1))?;
    climb.hidden.extend_from_slice(&new[..solid]);
    s.climb = climb;
    Ok(())
}

/// A piece and its box.
type Walked<'a> = (&'a Extra, [[f32; 3]; 2]);

/// The piece which carries a player at a point of a floor, and its box. None
/// at the edge of one or where two are level: a contact has to name one of
/// them.
/// `pieces` are those which one walks on there (`well::walked`).
fn support<'a>(pieces: &[Walked<'a>], at: [f32; 2]) -> Option<Walked<'a>> {
    let height = |b: &[[f32; 3]; 2]| b[1][2];
    let mut all: Vec<_> = pieces
        .iter()
        .copied()
        .filter(|(_, b)| holds(shrunk(flat(*b), -0.02), at))
        .collect();
    all.sort_by(|a, b| height(&b.1).total_cmp(&height(&a.1)));
    let first = *all.first()?;
    let alone = all
        .get(1)
        .is_none_or(|b| height(&first.1) - height(&b.1) > 0.0007);
    (alone && holds(shrunk(flat(first.1), 0.02), at)).then_some(first)
}

/// Where rays have to meet the hidden slope and walls of an oak flight.
fn contacts() -> Vec<Contact> {
    let mut out = Vec::new();
    let upper = RUN.hypot(WALL_HEIGHT) - PANEL_TOP * PANEL_SCALE;
    for s in [0.2, 1.1, 2.1, 3.1, 3.7, 4.7, 5.7, 6.8] {
        let [v, z] = along(s);
        for u in [-0.6, 0.6] {
            out.push(Contact {
                check: Check::Ramp,
                from: [u, v, z + 1.],
                to: [u, v, z - 0.4],
                owner: usize::from(s > upper),
                expected: [u, v, z],
            });
        }
    }
    let mut guard = |from: [f32; 3], to: [f32; 3], owner, expected| {
        out.push(Contact {
            check: Check::Guard,
            from,
            to,
            owner,
            expected,
        });
    };
    // Upper glass at the opening and beside the slope, then the lower one.
    for (i, side) in [(2, -1.), (4, 1.)] {
        let mut look = |i: usize, v: f32, z: f32| {
            guard([0., v, z], [side * 0.95, v, z], i, [side * GUARD, v, z]);
        };
        for v in [0.2, 2.3, 4.3] {
            look(i, v, WALL_HEIGHT + 0.6);
        }
        for v in [0.8, 2.6] {
            look(i, v, height(v) + 0.6);
        }
        for v in [4.7, 5.8] {
            look(i + 1, v, height(v) + 0.6);
        }
    }
    for u in [-0.5, 0.5] {
        let z = WALL_HEIGHT + 0.6;
        guard([u, 3.9, z], [u, FAR + 0.06, z], 6, [u, FAR, z]);
    }
    guard([0., 0.9, 1.], [0., LOW + 0.1, 1.], 7, [0., LOW + 0.02, 1.]);
    out
}

/// Replace the floor samples in the way of the flight, and add its own.
fn survey(
    s: &mut Shell,
    level: usize,
    shaft: Shaft,
    new: &[Extra],
    contacts: Vec<Contact>,
    under: f32,
    climb: &mut Climb,
) -> Result<(), &'static str> {
    let (size, cut) = (shaft.size(), cut(shaft.make));
    let below = shaft.rect([-1.05, 1.05], [-0.1, size.run + 0.6]);
    let above = shaft.rect([-1.05, 1.05], [0., cut.far + 0.15]);
    let solid = new.iter().filter(|p| p.collision);
    let boxes: Vec<_> = solid.filter_map(facade::around_pose).map(|b| b.1).collect();
    // A wall sample next to the glass looks at the wall from its other side.
    let blocked = |p: &Sample| {
        let ray = p
            .ray()
            .map(|q| -> [f32; 3] { std::array::from_fn(|i| q[i] - ORIGIN[i]) });
        boxes.iter().any(|[lo, hi]| {
            (0..3).all(|i| {
                lo[i] < ray[0][i].max(ray[1][i]) + 0.02 && hi[i] > ray[0][i].min(ray[1][i]) - 0.02
            })
        })
    };
    s.probes.retain_mut(|p| match p.check {
        super::Check::Floor => {
            let up = p.level == level + 1;
            !(p.level == level && holds(below, p.at) || up && holds(above, p.at))
        }
        super::Check::Door => true,
        super::Check::Wall => {
            if blocked(p) {
                if let Some((_, face)) = &mut p.across {
                    *face = -*face;
                }
            }
            !blocked(p)
        }
    });

    let point = |p: [f32; 3]| lift(shaft, level, p);
    let mut out = Vec::new();
    for c in contacts {
        out.push(Probe {
            check: c.check,
            from: point(c.from),
            to: point(c.to),
            owner: part(&new[c.owner]).ok_or("unknown support of the stairs")?,
            expected: point(c.expected),
        });
    }
    // The floors at both ends, and all around the opening.
    let lower = [[0., size.foot - 0.4], [0., size.foot]];
    let around = [
        [0., cut.head - 0.08],
        [-0.6, -0.4],
        [0.6, -0.4],
        [0., -1.2],
        [-1.1, 0.6],
        [1.1, 0.6],
        [-1.1, cut.far - 0.6],
        [1.1, cut.far - 0.6],
        [0., cut.far + 0.25],
    ];
    let walls: Vec<[[f32; 3]; 2]> = s
        .pieces
        .iter()
        .filter(|p| p.collision && p.tilt == 0.)
        .filter_map(facade::bounds)
        .map(|(_, b)| b)
        .collect();
    let walked = [level, level + 1].map(|level| -> Vec<Walked> {
        let all = s.pieces.iter();
        all.filter_map(|p| Some((p, well::walked(p, level)?)))
            .collect()
    });
    // A little aside if the place itself is a joint.
    let near = |at: [f32; 2], l: usize| {
        let steps = [0., 0.09, -0.09, 0.2, -0.2, 0.31, -0.31];
        steps
            .iter()
            .flat_map(|x| steps.map(|y| [at[0] + x, at[1] + y]))
            .find_map(|at| Some((at, support(&walked[l - level], at)?)))
    };
    let places = lower
        .map(|p| (level, p, Check::Ground))
        .into_iter()
        .chain(around.map(|p| (level + 1, p, Check::Upper)));
    for (l, [u, v], check) in places {
        // Somebody's wall may stand right behind the glass.
        let at = shaft.point(u, v);
        let z = l as f32 * WALL_HEIGHT;
        let wall = |[lo, hi]: &[[f32; 3]; 2]| lo[2] < z + 0.5 && hi[2] > z + 0.1;
        if walls
            .iter()
            .filter(|b| wall(b))
            .any(|b| holds(shrunk(flat(*b), -0.05), at))
        {
            continue;
        }
        let Some((at, (p, b))) = near(at, l) else {
            continue;
        };
        let z = b[1][2];
        out.push(Probe {
            check,
            from: [at[0], at[1], z + 0.5],
            to: [at[0], at[1], z - 0.3],
            owner: part(p).ok_or("unknown floor beside the stairs")?,
            expected: [at[0], at[1], z],
        });
    }
    climb.probes.extend(out);
    // From a nose to the marble at the far end of the opening.
    let headroom = match shaft.make {
        Make::Oak => WALL_HEIGHT + under - height(cut.end()) - RISE * 0.5 - FLOOR,
        Make::Ship => ship::headroom(cut.end(), under),
    };
    climb.headroom = climb.headroom.min(headroom);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Furniture of the wrong size is taken out of a house (`Staged::furniture`).
    /// A step or a rail never is.
    #[test]
    fn no_piece_of_a_flight_counts_as_furniture() {
        let (glass, walls) = guards();
        let mut all: Vec<Extra> = ramps().into_iter().chain(glass).chain(walls).collect();
        all.extend(stone(true).into_iter().chain(stone(false)));
        for rail in [-1., 1.] {
            all.extend(Stone::ALL.into_iter().flat_map(|s| ship::flight(rail, s)));
        }
        assert!(all.len() > 100);
        for p in all {
            assert!(p.role != Role::Plain, "{p:?}");
        }
    }
}
