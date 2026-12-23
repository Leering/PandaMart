//! Every flight of stairs in houses from a fixed sequence, walked, looked at
//! and measured on the boxes of the pieces. No game calls.
use super::super::Role;
use super::super::mansionplan::{
    Attachment, Design, Drive, Entrance, Finish, GarageSpec, Plan, Rect, Room, RoomDoor, RoomId,
    RoomKind, RoomSpec, Row, Side,
    edit::{Edge, LANDING, Layout, Placement},
    flight::Issue,
    floor, jamb,
    shaft::{self, Make, Prefer, Shaft},
};
use super::super::onemodel::mesh;
use super::choice::{Exterior, Style, Windows};
use super::house::{Choices, House, resolve};
use super::interior::Interior;
use super::property::{Dice, Floor, alike, drawn, leaving, reflected, sketch, storey};
use super::sheet::{self, Stone};
use super::{
    Extra, MAX_CLOSED, ORIGIN, Shell, WALL_HEIGHT, budget::Want, climb, cloth, envelope, facade,
    finish, kerb, mm3, ship, site, tread, way, well, world,
};
use site::Site;

const RISE: f32 = WALL_HEIGHT / 19.;

/// A piece as a turned box.
struct Solid {
    piece: Extra,
    /// As its builder made it.
    raw: Extra,
    at: [f32; 3],
    axes: [[f32; 3]; 3],
    size: [[f32; 3]; 2],
    glass: bool,
    hidden: bool,
}

/// In the frame of the house.
fn solids(h: &House) -> Vec<Solid> {
    posed(h, |p| {
        let e = super::explicit(p);
        let at = std::array::from_fn(|i| e.at[i] - ORIGIN[i]);
        Extra { at, ..e }
    })
}

/// Every piece where `pose` puts it, and as what.
fn posed(h: &House, pose: impl Fn(&Extra) -> Extra) -> Vec<Solid> {
    let mut hidden: Vec<Extra> = h.shell.climb.hidden.clone();
    hidden.extend(h.front.iter().flat_map(|f| f.hidden_parts()));
    let pieces = h.shell.pieces.iter();
    pieces
        .flat_map(|p| boxes(p, pose(p), hidden.contains(p)))
        .collect()
}

/// The boxes of the piece `p`, which stands as `e` says.
fn boxes(p: &Extra, e: Extra, hidden: bool) -> Vec<Solid> {
    let Some((glass, size)) = facade::loaded(e.model) else {
        return Vec::new();
    };
    let parts = if e.model == mm3(sheet::BLIND) {
        rolled(size)
    } else {
        ship::parts(e.model).unwrap_or(vec![size])
    };
    parts
        .into_iter()
        .map(|mut size| {
            // Only one edge of a leaf stands out over its face.
            if [finish::MODEL, tread::MODEL]
                .iter()
                .any(|m| mm3(m) == p.model)
            {
                size[1][0] = Stone::Grey.broad_middle()[0];
            }
            let axis = |i: usize| {
                let mut v = [0.; 3];
                v[i] = 1.;
                site::turned(v, &e)
            };
            Solid {
                at: e.at,
                axes: [axis(0), axis(1), axis(2)],
                size: size.map(|c| c.map(|v| v * e.scale)),
                piece: e,
                raw: *p,
                glass,
                hidden,
            }
        })
        .collect()
}

/// What one meets on a flight of the model for a whole house.
pub(super) struct Climb(Vec<Solid>);

impl Climb {
    /// The parts of the model, and the pieces which stand beside them.
    pub fn new(parts: &[mesh::Solid], pieces: &[Extra]) -> Self {
        let part = |p: &mesh::Solid| {
            let piece = Extra {
                model: 0,
                at: p.middle,
                heading: 0.,
                nosnap: true,
                tilt: 0.,
                pitch: 0.,
                scale: 1.,
                collision: p.stops,
                role: Role::Structure,
            };
            Solid {
                piece,
                raw: piece,
                at: p.middle,
                axes: p.axes,
                size: [p.half.map(|v| -v), p.half],
                glass: false,
                hidden: !p.drawn,
            }
        };
        let pieces = pieces.iter().flat_map(|p| boxes(p, *p, false));
        Self(parts.iter().map(part).chain(pieces).collect())
    }

    pub fn faults(&self, shaft: Shaft, level: usize) -> Vec<String> {
        // Some of its places lie exactly on the front of a step, where the
        // last digit decides between two boxes. So it goes a millimetre on.
        let lip = shaft.point(0., 0.001);
        stepped(&self.0, Shaft { lip, ..shaft }, level)
    }

    /// Height of what carries a foot under a place.
    pub fn carries(&self, [x, y, z]: [f32; 3]) -> Option<f32> {
        let hit = first(&self.0, [x, y, z], [x, y, z - 1.], |s| s.piece.collision);
        Some(hit?.1[2])
    }
}

/// The cloth of a blind and the boxes along its edges. The boxes reach further
/// out, on one side more than on the other. Which one does not matter here: the
/// cloth is as thick as if both sides were the closer one.
fn rolled(size: [[f32; 3]; 2]) -> Vec<[[f32; 3]; 2]> {
    let long = |i: usize| size[1][i] - size[0][i];
    let mut axes = [0, 1, 2];
    axes.sort_by(|&a, &b| long(a).total_cmp(&long(b)));
    let [thin, broad, _] = axes;
    let [mut cloth, mut low, mut high] = [size; 3];
    cloth[0][thin] += sheet::BOX[0];
    cloth[1][thin] -= sheet::BOX[0];
    low[1][broad] = size[0][broad] + sheet::BOX_WIDE;
    high[0][broad] = size[1][broad] - sheet::BOX_WIDE;
    vec![cloth, low, high]
}

impl Solid {
    /// Where a line enters the box, as a share of its length. It passes
    /// through the open line of a grey leaf.
    fn sight(&self, from: [f32; 3], to: [f32; 3]) -> Option<f32> {
        let t = self.enters(from, to)?;
        let across: f32 = (0..3)
            .map(|i| (from[i] + (to[i] - from[i]) * t - self.at[i]) * self.axes[1][i])
            .sum();
        let open = self.size[1][1] - 0.416 * self.piece.scale;
        let line = self.raw.model == mm3(finish::MODEL)
            && (across - open).abs() < 0.005 * self.piece.scale;
        (!line).then_some(t)
    }

    /// Where a line enters the box, as a share of its length.
    fn enters(&self, from: [f32; 3], to: [f32; 3]) -> Option<f32> {
        let (mut near, mut far) = (0f32, 1f32);
        for (axis, [lo, hi]) in self
            .axes
            .iter()
            .zip([0, 1, 2].map(|i| self.size.map(|c| c[i])))
        {
            let along = |p: [f32; 3]| (0..3).map(|i| (p[i] - self.at[i]) * axis[i]).sum::<f32>();
            let (a, b) = (along(from), along(to));
            if (b - a).abs() < 1e-6 {
                if a < lo || a > hi {
                    return None;
                }
                continue;
            }
            let (s, t) = ((lo - a) / (b - a), (hi - a) / (b - a));
            near = near.max(s.min(t));
            far = far.min(s.max(t));
        }
        // A line which starts inside does not hit it.
        (near < far && near > 0.).then_some(near)
    }
}

fn first<'a>(
    all: &'a [Solid],
    from: [f32; 3],
    to: [f32; 3],
    of: impl Fn(&Solid) -> bool,
) -> Option<(&'a Solid, [f32; 3])> {
    let hit = all
        .iter()
        .filter(|s| of(s))
        .filter_map(|s| Some((s, s.enters(from, to)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let at = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * hit.1);
    Some((hit.0, at))
}

/// Does a look meet the raw back of a leaf and not its rim, or a marble slab
/// anywhere but on its one polished side?
fn back(s: &Solid, from: [f32; 3], to: [f32; 3], at: [f32; 3]) -> bool {
    let is = |m| s.raw.model == mm3(m);
    let on = |axis: usize, p: [f32; 3]| (0..3).map(|i| p[i] * s.axes[axis][i]).sum::<f32>();
    let deep = |axis: usize| on(axis, at) - on(axis, s.at);
    if is(jamb::MODEL) {
        return deep(1) - s.size[0][1] > 0.0003;
    }
    if let Some(stone) = Stone::ALL.into_iter().find(|s| is(s.model())) {
        // Its good side looks towards the low end of one axis of the model or
        // the high end of the other. The edges are finished.
        let axis = stone.across();
        let front = stone.normal()[axis];
        let end = if front > 0. { 0 } else { 1 };
        return !stone.two_sided()
            && (on(axis, to) - on(axis, from)) * front > 0.
            && (deep(axis) - s.size[end][axis]).abs() < 0.0003;
    }
    // The ceiling at the opening stands out 3 mm under the rims above it.
    let edge = (deep(1) - s.size[0][1]).min(s.size[1][1] - deep(1));
    (is(finish::MODEL) || is(tread::MODEL))
        && edge > 0.004
        && on(0, to) > on(0, from)
        && deep(0) - s.size[0][0] < 0.0003
}

/// A look which ends on a raw panel or on a raw back.
fn bare(all: &[Solid], from: [f32; 3], to: [f32; 3]) -> Option<([f32; 3], Extra)> {
    let (s, t) = all
        .iter()
        .filter(|s| !s.hidden && !s.glass)
        .filter_map(|s| Some((s, s.sight(from, to)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let at = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
    let raw = s.raw.model == mm3(floor::MODEL) || s.piece.role == Role::Structure;
    (raw || back(s, from, to, at)).then_some((at, s.raw))
}

type Drawing = (u64, Layout, Vec<Floor>, Vec<Plan>);

/// Every so many of the drawings, always the same ones. A test by hand takes
/// all of them.
const EVERY: usize = 8;

/// Houses of two to five floors.
fn towers(n: usize, every: usize) -> Vec<Drawing> {
    (1..4_000)
        .filter_map(|seed| {
            let mut d = Dice(seed * 6_607);
            let (mut l, mut floors) = sketch(&mut d);
            let count = 2 + d.roll(4) as usize;
            while floors.len() < count {
                floors.push(storey(&mut d, &mut l));
            }
            floors.truncate(count);
            l.rooms.clear();
            let plans = drawn(&l, &floors)?;
            Some((seed, l, floors, plans))
        })
        .take(n)
        .step_by(every)
        .collect()
}

fn at(shaft: Shaft, level: usize, [u, v, z]: [f32; 3]) -> [f32; 3] {
    let [x, y] = shaft.point(u, v);
    [x, y, z + level as f32 * WALL_HEIGHT]
}

fn inside(r: Rect, [x, y, _]: [f32; 3], by: f32) -> bool {
    r.min[0] + by < x && x < r.max[0] - by && r.min[1] + by < y && y < r.max[1] - by
}

/// The walk over the hidden slope of an oak flight, and its rails.
fn slope(all: &[Solid], shaft: Shaft, level: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |what: String| out.push(what);
    let to = |p| at(shaft, level, p);
    let solid = |s: &Solid| s.piece.collision;
    let opaque = |s: &Solid| !s.glass && !s.hidden;
    // The stone at the head begins over the slope, which gets 0.67 m higher
    // on each metre, and the player steps 4.3 cm up on it.
    let (rate, cut) = (WALL_HEIGHT / shaft::RUN, well::cut(shaft.make));
    let ledge = (cut.lip - cut.head) * rate + well::FACE;
    // Walk up in three lines.
    for u in [-0.6, 0., 0.6] {
        let mut z = 0.;
        for i in 0..=174 {
            let v = 7.4 - i as f32 * 0.05;
            let Some((_, [.., now])) = first(all, to([u, v, z + 0.6]), to([u, v, z - 0.4]), solid)
            else {
                say(format!("flight {level} has no floor at {u} {v:.2}"));
                break;
            };
            let now = now - level as f32 * WALL_HEIGHT;
            let most = if (v..v + 0.05).contains(&cut.lip) {
                0.05 * rate + ledge + 0.001
            } else {
                0.045
            };
            if (now - z).abs() > most {
                say(format!(
                    "flight {level} steps from {z:.3} to {now:.3} at {u} {v:.2}"
                ));
            }
            z = now;
            if i > 0 {
                for up in [0.35, 1., 1.75] {
                    let from = to([u, v + 0.05, z + up]);
                    if let Some((s, _)) = first(all, from, to([u, v, z + up]), solid) {
                        say(format!(
                            "flight {level} blocked at {u} {v:.2} by {:?}",
                            s.raw
                        ));
                    }
                }
            }
            // From the highest place a foot can have there.
            let foot = z + 0.12;
            let high = to([u, v, foot + 2.1]);
            if let Some((s, _)) = first(all, to([u, v, foot]), high, |s| !s.glass) {
                say(format!("flight {level} is low at {u} {v:.2}: {:?}", s.raw));
            }
            // The stone a foot stands on is near the slope under it.
            if (0.2..6.1).contains(&v) {
                let seen = first(all, to([u, v, z + 0.6]), to([u, v, z - 0.5]), opaque);
                let off = seen.map(|s| s.1[2] - to([0., 0., z])[2]);
                if off.is_none_or(|d| d.abs() > 0.135) {
                    say(format!(
                        "flight {level} shows its steps {off:?} away at {u} {v:.2}"
                    ));
                }
            }
        }
        if (z - WALL_HEIGHT).abs() > 0.03 {
            say(format!("flight {level} ends at {z}"));
        }
    }
    // Rails at every open edge, from the floor above and on the way up.
    let stops = |from: [f32; 3], end: [f32; 3]| first(all, to(from), to(end), solid).is_some();
    for i in 0..18 {
        let v = 0.20 + i as f32 * 0.25;
        for up in [0.25, 0.6, 1.] {
            let z = WALL_HEIGHT + up;
            for side in [-1., 1.] {
                if !stops([side * 1.4, v, z], [side * 0.7, v, z]) {
                    say(format!("flight {level} open at {side} {v:.2} {up}"));
                }
            }
        }
    }
    for i in 0..23 {
        let v = 0.3 + i as f32 * 0.25;
        for up in [0.3, 0.6, 0.9] {
            let z = (RUN_LINE - v) * WALL_HEIGHT / shaft::RUN + up;
            for side in [-1., 1.] {
                if !stops([0., v, z], [side * 0.95, v, z]) {
                    say(format!(
                        "flight {level} open beside the step at {side} {v:.2} {up}"
                    ));
                }
            }
        }
    }
    for u in [-0.75, -0.4, 0., 0.4, 0.75] {
        for up in [0.25, 0.6, 1.] {
            let z = WALL_HEIGHT + up;
            if !stops([u, 5.2, z], [u, 4.2, z]) {
                say(format!("flight {level} open at its far end at {u} {up}"));
            }
        }
    }
    // Space to walk under the high end.
    for u in [-0.9, 0., 0.9] {
        for v in [-0.5, 0., 0.5, 1., 1.4] {
            let hit = first(all, to([u, v, 0.4]), to([u, v, 2.1]), |s| !s.glass);
            if let Some((s, _)) = hit {
                say(format!(
                    "too low under flight {level} at {u} {v}: {:?}",
                    s.raw
                ));
            }
        }
    }
    // And a stop before its low part.
    for z in [0.5, 1.1, 1.8] {
        if !stops([0., 1., z], [0., 1.7, z]) {
            say(format!("the low part under flight {level} is open at {z}"));
        }
    }
    out
}

/// The walk over the steps of the other flights, and their rails.
fn stepped(all: &[Solid], shaft: Shaft, level: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |what: String| out.push(what);
    let to = |p| at(shaft, level, p);
    let solid = |s: &Solid| s.piece.collision;
    let cut = well::cut(shaft.make);
    let blinds = all.iter().any(|s| s.raw.model == mm3(sheet::BLIND));
    let free = UNDER - if blinds { CLOTH } else { 0. };
    for u in [-0.6, 0., 0.6] {
        let mut z = 0.;
        let mut rises = 0;
        for i in 0..=320 {
            let v = shaft.size().run + 0.99 - i as f32 * 0.02;
            let Some((_, [.., now])) = first(all, to([u, v, z + 0.6]), to([u, v, z - 0.4]), solid)
            else {
                // The raw deck ends 3 cm behind the last nose. Nobody falls
                // in there.
                if (cut.head..0.).contains(&v) {
                    continue;
                }
                say(format!("flight {level} has no floor at {u} {v:.2}"));
                break;
            };
            let now = now - level as f32 * WALL_HEIGHT;
            let up = now - z;
            // A rise, or oak over the stone of a floor.
            if (0.15..0.225).contains(&up) {
                rises += 1;
            } else if up.abs() > 0.045 {
                say(format!(
                    "flight {level} steps from {z:.3} to {now:.3} at {u} {v:.2}"
                ));
            }
            z = now;
            if i > 0 {
                for up in [0.3, 1., 1.75] {
                    let from = to([u, v + 0.02, z + up]);
                    if let Some((s, _)) = first(all, from, to([u, v, z + up]), solid) {
                        say(format!(
                            "flight {level} blocked at {u} {v:.2} by {:?}",
                            s.raw
                        ));
                    }
                }
            }
            let foot = to([u, v, z + 0.02]);
            if let Some((s, _)) = first(all, foot, to([u, v, z + free]), |s| !s.glass) {
                say(format!("flight {level} is low at {u} {v:.2}: {:?}", s.raw));
            }
        }
        if rises != ship::steps().count() + 1 || (z - WALL_HEIGHT).abs() > 0.045 {
            say(format!("flight {level} ends at {z} after {rises} rises"));
        }
    }
    let stops = |from: [f32; 3], end: [f32; 3]| first(all, to(from), to(end), solid).is_some();
    let along = |from: f32, end: f32| {
        let n = ((end - from) / 0.2).ceil();
        (0..=n as usize).map(move |i| from + (end - from) * i as f32 / n)
    };
    for side in [-1., 1.] {
        for v in along(0.05, cut.far - 0.03) {
            for up in [0.25, 0.6, 1.] {
                let z = WALL_HEIGHT + up;
                if !stops([side * 1.4, v, z], [side * 0.7, v, z]) {
                    say(format!("flight {level} open at {side} {v:.2} {up}"));
                }
            }
        }
        // The three steps at the foot are 0.6 m high and have none.
        let beside = |v: f32, up: f32| {
            let z = ship::height(v) + up;
            stops([0., v, z], [side * 1.1, v, z])
        };
        for v in along(1.25, 3.35) {
            for up in [0.3, 0.6, 0.9] {
                if !beside(v, up) {
                    say(format!(
                        "flight {level} open beside the step at {side} {v:.2} {up}"
                    ));
                }
            }
        }
        // The hand rail and the raked glass end under the floor above. No
        // hole there is large enough for a body, 0.8 m high and 0.2 m long.
        let mut last = 0;
        for v in along(0.05, 1.25) {
            let free = (1..=10).map(|i| !beside(v, i as f32 * 0.1));
            let run = free.scan(0, |n, open| {
                *n = if open { *n + 1 } else { 0 };
                Some(*n)
            });
            let run = run.max().unwrap_or(0);
            if run.min(last) > 7 {
                say(format!("flight {level} has a hole at {side} {v:.2}"));
            }
            last = run;
        }
    }
    for u in [-0.9, -0.4, 0., 0.4, 0.9] {
        for up in [0.25, 0.6, 1.] {
            let z = WALL_HEIGHT + up;
            if !stops([u, cut.far + 0.6, z], [u, cut.far - 0.3, z]) {
                say(format!("flight {level} open at its far end at {u} {up}"));
            }
        }
    }
    // Space to walk under the high end. The steps stop whoever goes on.
    for u in [-0.9, 0., 0.9] {
        for v in [-0.5, 0., 0.5, 1.] {
            let hit = first(all, to([u, v, 0.4]), to([u, v, 2.1]), |s| !s.glass);
            if let Some((s, _)) = hit {
                say(format!(
                    "too low under flight {level} at {u} {v}: {:?}",
                    s.raw
                ));
            }
        }
    }
    for z in [0.5, 1.1, 1.8] {
        if !stops([0., 1., z], [0., 4., z]) {
            say(format!("the low part under flight {level} is open at {z}"));
        }
    }
    out
}

/// Everything a flight has to be, or what is wrong with it.
fn faults(h: &House) -> Vec<String> {
    let all = solids(h);
    let climb = &h.shell.climb;
    let mut out = Vec::new();
    let mut say = |what: String| {
        if out.len() < 12 {
            out.push(what);
        }
    };
    let solid = |s: &Solid| s.piece.collision;
    // In any other size nobody can climb it (`shopmansionship.rs`).
    let scaled = |p: &&Extra| p.scale != 1. && ship::MODELS.iter().any(|m| p.model == mm3(m));
    if let Some(p) = h.shell.pieces.iter().find(scaled) {
        say(format!("the flight has a scale of {}", p.scale));
    }
    // The checks of the survey meet the pieces they name.
    for p in &climb.probes {
        let owner = |s: &Solid| {
            mm3(p.owner.model) == s.raw.model
                && (0..3).all(|i| (p.owner.at[i] - s.at[i]).abs() < 0.001)
                && (s.raw.heading, s.raw.tilt) == (p.owner.heading, p.owner.tilt)
        };
        match first(&all, p.from, p.to, solid) {
            Some((s, hit))
                if owner(s) && (0..3).all(|i| (hit[i] - p.expected[i]).abs() < 0.012) => {}
            other => say(format!("{p:?} meets {:?}", other.map(|o| (o.1, o.0.raw)))),
        }
    }
    // Nor does anybody sink into the edge of a floor which was laid again.
    let decks = h.shell.decks.iter().map(|d| d.level);
    for level in decks.filter(|&l| l > 0) {
        let edge = level as f32 * WALL_HEIGHT + well::FACE;
        let mine = kerb::kerbs(&h.shell).into_iter();
        let mine: Vec<_> = mine.filter(|k| (k.seen[2] - edge).abs() < 0.1).collect();
        if mine.len() < 8 {
            say(format!("{} rays at the edge of floor {level}", mine.len()));
        }
        for k in mine {
            let stop = first(&all, k.ray[0], k.ray[1], solid).map(|s| s.1);
            if stop.is_none_or(|at| !k.met(world(at), 0.)) {
                say(format!("{k:?} stopped at {stop:?}"));
            }
        }
    }
    for (level, &shaft) in climb.shafts.iter().enumerate() {
        let to = |p| at(shaft, level, p);
        let (run, cut) = (shaft.size().run, well::cut(shaft.make));
        let [below, above] = [&h.plans[level], &h.plans[level + 1]];
        for (plan, end) in [(below, shaft.end(true)), (above, shaft.end(false))] {
            for r in [end.barrier, end.approach] {
                let house = plan.house;
                if (0..2).any(|i| r.min[i] < house.min[i] || r.max[i] > house.max[i]) {
                    say(format!("flight {level} outside the house"));
                }
                let meets = |q: Rect| {
                    (0..2).all(|i| r.min[i] < q.max[i] - 0.001 && r.max[i] > q.min[i] + 0.001)
                };
                if plan.rooms.iter().any(|q| meets(q.floor)) {
                    say(format!("flight {level} in a room"));
                }
                if r == end.barrier
                    && (meets(LANDING) || shaft::passages(plan).into_iter().any(meets))
                {
                    say(format!("flight {level} in front of a door"));
                }
            }
        }
        if level == 0
            && let Some(d) = below
                .doors
                .iter()
                .find(|d| matches!(d.entrance, Entrance::Front(_)))
        {
            let (r, x) = (shaft.end(true).barrier, d.span.center()[0]);
            let view = r.min[0] < x + 0.55 && r.max[0] > x - 0.55;
            if view && shaft::leaves_view(&h.plans, shaft.make) {
                say("the first flight stands in the view from the front door".into());
            }
        }
        let mut wrong = if shaft.make == Make::Oak {
            slope(&all, shaft, level)
        } else {
            stepped(&all, shaft, level)
        };
        wrong.truncate(12);
        wrong.into_iter().for_each(&mut say);
        // Straight down on the floor above and up to the ceiling below, in
        // steps finer than an open line.
        let house = above.house;
        let [a, b] = [shaft.seen(house.min), shaft.seen(house.max)];
        let lo = [0, 1].map(|i| a[i].min(b[i]));
        let hi = [0, 1].map(|i| a[i].max(b[i]));
        let deck = ((level + 1) as f32) * WALL_HEIGHT;
        let mut raw = 0;
        let places = [lo[1] + 0.3, -1.7, 1.1, 3.3, 5.2, 7.3, hi[1] - 0.3];
        let within = lo[1] + 0.2..hi[1] - 0.2;
        for v in places.into_iter().filter(|v| within.contains(v)) {
            let near: Vec<_> = all
                .iter()
                .filter(|s| (s.at[2] - deck).abs() < 1.5)
                .collect();
            let mut u = lo[0] + 0.2;
            while u < hi[0] - 0.2 {
                for (from, end) in [(5., 3.7), (3.1, 3.7)] {
                    // Between the steps and the ceiling under them.
                    if from < 4. && u.abs() < 1.05 && (-1.0..run + 0.2).contains(&v) {
                        continue;
                    }
                    let (from, end) = (to([u, v, from]), to([u, v, end]));
                    let found = near
                        .iter()
                        .filter(|s| !s.hidden && !s.glass)
                        .filter_map(|s| Some((s, s.sight(from, end)?)))
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    let shows = |&(s, t): &(&&Solid, f32)| {
                        let at = std::array::from_fn(|i| from[i] + (end[i] - from[i]) * t);
                        s.raw.model == mm3(floor::MODEL) || back(s, from, end, at)
                    };
                    let gap = found.is_none() && !(u.abs() < 1.05 && (0.0..run + 0.2).contains(&v));
                    if gap || found.as_ref().is_some_and(shows) {
                        raw += 1;
                        if raw < 3 {
                            say(format!(
                                "floor {} open at {u:.2} {v:.2} from {:.1}: {:?}",
                                level + 1,
                                from[2],
                                found.map(|f| f.0.raw)
                            ));
                        }
                    }
                }
                u += 0.02;
            }
        }
        // The raised lip of the stone stays outside.
        for s in all.iter().filter(|s| {
            [finish::MODEL, tread::MODEL]
                .iter()
                .any(|m| s.raw.model == mm3(m))
                && s.piece.scale > 2.
                && s.axes[0][2].abs() > 0.9
                // The marble in a tank lies higher, with its lip in front.
                && (-1.0..0.2).contains(&(s.at[2] - deck))
        }) {
            let edge = s.size[0][1];
            let middle = (s.size[0][2] + s.size[1][2]) * 0.5;
            let p: [f32; 3] =
                std::array::from_fn(|i| s.at[i] + s.axes[1][i] * edge + s.axes[2][i] * middle);
            let house = Rect {
                min: house.min.map(|v| v + 0.1),
                max: house.max.map(|v| v - 0.1),
            };
            // The own floor of a room has its lip at the wall, up to 8 cm in
            // front of it (`paint::EDGE`).
            let mut rooms = above.rooms.iter().map(|r| r.floor);
            let own = rooms.any(|r| inside(r, p, -0.03) && !inside(r, p, 0.085));
            if s.axes[0][2] > 0. && inside(house, p, 0.) && !own {
                say(format!("a lip in the floor {} at {p:?}", level + 1));
            }
        }
        // Looks into the opening from both floors.
        let mut seen = 0;
        for eye in [
            [0., 7.4, 1.65],
            [0., -1.3, WALL_HEIGHT + 1.65],
            [-2.2, 2.3, WALL_HEIGHT + 1.65],
            [2.2, 2.3, WALL_HEIGHT + 1.65],
            [0., 6.4, WALL_HEIGHT + 1.65],
            [-2.6, 3.4, 1.65],
            [2.6, 3.4, 1.65],
            [0., -1.4, 1.65],
            [-2., 0., 1.65],
            [2., 0., 1.65],
        ] {
            let from = to(eye);
            if !inside(below.house, from, 0.4) {
                continue;
            }
            let mut rim = Vec::new();
            let (near, long) = (cut.lip + 0.005, cut.far - cut.lip);
            for z in [3.42, 3.5, 3.62, 3.75, 3.88, 3.97] {
                for i in 0..=20 {
                    let f = i as f32 / 20.;
                    rim.extend([
                        [-1.06, near + f * long, z],
                        [1.06, near + f * long, z],
                        [-1. + 2. * f, cut.lip - 0.145, z],
                        [-1. + 2. * f, cut.far + 0.1, z],
                    ]);
                }
            }
            for p in rim {
                let end = to(p);
                let far = std::array::from_fn(|i| end[i] + (end[i] - from[i]) * 0.05);
                let Some((hit, piece)) = bare(&all, from, far) else {
                    continue;
                };
                let [u, v] = shaft.seen([hit[0], hit[1]]);
                let around = cut.lip - 0.175..cut.far + 0.15;
                if u.abs() < 1.15 && around.contains(&v) && hit[2] > to([0., 0., 3.35])[2] {
                    seen += 1;
                    if seen < 3 {
                        say(format!(
                            "flight {level} shows {piece:?} at {u:.2} {v:.2} from {eye:?}"
                        ));
                    }
                }
            }
        }
    }
    out
}

/// Free height over the one-piece stairs. Their opening ends at the beam of the
/// model, 2.65 m from the head. The nose before that is 1.359 m high, and the
/// lowest ceiling hangs 3.369 m over its floor. That leaves 2.01 m.
const UNDER: f32 = 2.;
/// The cloth of the blinds hangs this far under it, 1 cm and the step between
/// two that overlap. That leaves 1.998 m.
const CLOTH: f32 = 0.012;

const RUN_LINE: f32 = shaft::RUN * (1. + 0.5 / 19.);

fn raised(plans: &[Plan], stair: Prefer, make: Make) -> Result<House, String> {
    let choices = Choices {
        stair,
        make,
        ..Choices::default()
    };
    resolve(plans, choices, Site::SURVEY, leaving(MAX_CLOSED as i32))
}

/// How many rooms have their first set.
fn rooms(h: &House) -> usize {
    let room = |w| matches!(w, Some(Want::Room(..)));
    let set = h.features.iter().filter(|f| room(f.want));
    set.filter(|f| f.refused.is_none()).count()
}

/// The most objects which a flight and its opening add to a house.
fn most(make: Make) -> usize {
    match make {
        // With 16 for the steps.
        Make::Oak => 61,
        // 14 for the flight and 23 for the opening, the largest of 254 in each
        // style.
        Make::Ship => 37,
    }
}

/// Climb one house in `every` with stairs of this make, in one style or in
/// each in turn. A house goes without only if there is no place for them, or
/// not enough objects.
fn climbed(make: Make, every: usize, style: Option<Style>) {
    let mut built = [0; 6];
    // Three floors with rooms take more objects than a house may have. So two
    // flights over each other are climbed in an empty house.
    let empty = [Side::Left, Side::Right].map(|s| (0, tall(make, s)));
    let drawn = towers(120, every).into_iter().map(|d| (d.0, d.3));
    for (i, (seed, plans)) in drawn.chain(empty).enumerate() {
        // Each style has its own stone.
        let style = style.unwrap_or(Style::ALL[i % Style::ALL.len()]);
        let choices = Choices {
            stair: Prefer::ALL[i % 3],
            make,
            ..Choices::styled(Some(style), Interior::default())
        };
        let get = |flat| {
            let c = Choices { flat, ..choices };
            resolve(&plans, c, Site::SURVEY, leaving(MAX_CLOSED as i32))
        };
        let flights = plans.len() - 1;
        let why = format!("seed {seed} {make:?} {style:?}");
        match get(false) {
            Ok(h) => {
                let climb = &h.shell.climb;
                assert_eq!(climb.shafts.len(), flights, "{why}");
                let least = if make == Make::Oak { 2.1 } else { UNDER };
                assert!(climb.headroom >= least, "{why}: {}", climb.headroom);
                let wrong = faults(&h);
                assert!(wrong.is_empty(), "{why}: {wrong:#?}");
                built[plans.len()] += 1;
            }
            Err(e) => {
                assert!(!e.contains("closed around"), "{why}: {e}");
                if e.contains("no place for the stairs") {
                    continue;
                }
                let Ok(flat) = get(true) else { continue };
                let need = flat.features[0].objects + flights * most(make);
                assert!(need > MAX_CLOSED, "{why}: {need}, {e}");
            }
        }
    }
    println!("{make:?} built by floors {built:?}");
    // Two flights of oak take 122 objects. Hardly any of these houses has them.
    assert!(
        built[2] > 0 && (make == Make::Oak || built[3] > 0),
        "{built:?}"
    );
}

#[test]
fn any_house_can_be_climbed_to_its_top_floor_or_is_refused() {
    climbed(Make::Oak, EVERY, None);
}

#[test]
fn any_house_can_be_climbed_on_the_ship_stairs() {
    climbed(Make::Ship, EVERY, None);
}

/// All drawings on all stairs in all styles. Many tests, so that they can run
/// side by side and one can stop between them.
macro_rules! every_house {
    ($($make:ident $style:ident $name:ident;)*) => {$(
        #[test]
        #[ignore = "one of eight which take minutes each"]
        fn $name() {
            climbed(Make::$make, 1, Some(Style::$style));
        }
    )*};
}

every_house! {
    Oak WarmModern every_house_on_oak_stairs_in_warm_modern;
    Oak LightMarble every_house_on_oak_stairs_in_light_marble;
    Oak DarkClub every_house_on_oak_stairs_in_dark_club;
    Oak Classic every_house_on_oak_stairs_in_classic;
    Ship WarmModern every_house_on_ship_stairs_in_warm_modern;
    Ship LightMarble every_house_on_ship_stairs_in_light_marble;
    Ship DarkClub every_house_on_ship_stairs_in_dark_club;
    Ship Classic every_house_on_ship_stairs_in_classic;
}

/// Steps come with these flights, so a house pays for them first and still
/// has its furniture.
#[test]
fn a_house_with_one_piece_stairs_keeps_its_rooms() {
    let mut costs = Vec::new();
    for (seed, .., plans) in towers(120, EVERY) {
        let choices = Choices {
            make: Make::Ship,
            ..Choices::default()
        };
        let get = |flat| {
            let c = Choices { flat, ..choices };
            resolve(&plans, c, Site::SURVEY, leaving(MAX_CLOSED as i32))
        };
        let (Ok(flat), Ok(h)) = (get(true), get(false)) else {
            continue;
        };
        let [before, after] = [&flat, &h].map(rooms);
        // Only a house which is full without any furniture loses all rooms.
        let sets = flat
            .features
            .iter()
            .filter(|f| f.refused.is_none() && matches!(f.want, Some(Want::Room(..))));
        let least = sets.map(|f| f.objects).min().unwrap_or(0);
        let full = h.features[0].objects + least > MAX_CLOSED;
        assert!(
            after > 0 || before == 0 || full,
            "seed {seed}: {before} rooms"
        );
        let more = h.features[0].objects - flat.features[0].objects;
        costs.push(more / (plans.len() - 1));
    }
    // The flight itself has 14 pieces: the model, 6 leaves of stone, 4 sheets
    // beside it and 3 boards of walnut. The rest closes the floor around it.
    // Three rings of 5 leaves, 4 sides of 3 strips and a lining of 3 take the
    // place of the 14 pieces of a small floor, which are 16 more. The ceiling
    // around the opening takes 4 to 7 blinds instead of 1 to 3, which was 3.5
    // to 5.5 more for each flight.
    let mean = costs.iter().sum::<usize>() as f32 / costs.len() as f32;
    let largest = costs.iter().max();
    assert!(
        mean < 30.5 + 5.5 && largest <= Some(&most(Make::Ship)),
        "{mean} {costs:?}"
    );
}

/// The drawings wide.txt and control.txt of the surveys.
fn surveyed(wide: bool) -> Vec<Plan> {
    use Side::{Left, Right};
    let (w, h) = if wide { (34, 16) } else { (28, 18) };
    let mut l = Layout::blank(w, h, Design::default().garage);
    l.garage = GarageSpec {
        side: Right,
        attachment: if wide {
            Attachment::Detached
        } else {
            Attachment::Attached
        },
        drive: Drive::Front,
        bays: if wide { 2 } else { 3 },
        depth_m: if wide { 10 } else { 11 },
    };
    l.garage_y = if wide { 8. } else { 9. };
    if wide {
        (l.front_x, l.garden_x) = (-2., 2.);
    }
    let room = |side, a: [f32; 2], b: [f32; 2], kind, finish| Placement {
        room: Room {
            id: RoomId {
                side,
                pair: 0,
                row: Row::Rear,
            },
            floor: Rect::between(a, b),
            spec: RoomSpec {
                kind,
                finish,
                door: RoomDoor::Double,
            },
        },
        door_edge: if side == Left {
            Edge::Right
        } else {
            Edge::Left
        },
        offset_m: 0.,
        choice: Default::default(),
    };
    use Finish::{Limestone, Oak, Walnut};
    use RoomKind::{Aquarium, Bedroom, Dining, Study};
    let floors = if wide {
        [
            vec![
                room(Left, [-17., 10.], [-10., 16.], Dining, Oak),
                room(Right, [11., 10.], [17., 16.], Study, Walnut),
            ],
            vec![
                room(Right, [9., 10.], [17., 16.], Aquarium, Limestone),
                room(Left, [-17., 10.], [-11., 16.], Bedroom, Oak),
            ],
        ]
    } else {
        let above = vec![
            room(Left, [-14., 12.], [-6., 18.], Aquarium, Limestone),
            room(Right, [6., 12.], [14., 18.], Dining, Oak),
        ];
        [Vec::new(), above]
    };
    let floors = floors.into_iter().enumerate().map(|(i, rooms)| {
        l.upstairs = i > 0;
        l.rooms = rooms;
        l.plan().unwrap()
    });
    floors.collect()
}

#[test]
fn the_surveyed_houses_keep_every_room_in_every_style() {
    for wide in [true, false] {
        let plans = surveyed(wide);
        let all = plans.iter().map(|p| p.rooms.len()).sum::<usize>();
        for style in Style::ALL {
            let choices = Choices {
                make: Make::Ship,
                ..Choices::styled(Some(style), Interior::default())
            };
            let h = resolve(&plans, choices, Site::SURVEY, leaving(MAX_CLOSED as i32)).unwrap();
            assert_eq!(h.shell.climb.shafts.len(), 1);
            assert_eq!(rooms(&h), all, "wide {wide} {style:?}");
        }
    }
}

fn blank(w: u8, h: u8, floors: usize, side: Side) -> Vec<Plan> {
    let mut garage = Design::default().garage;
    garage.side = side;
    let floor = |i: usize| {
        let mut l = Layout::blank(w, h, garage);
        l.upstairs = i > 0;
        l.plan().unwrap()
    };
    (0..floors).map(floor).collect()
}

#[test]
fn stairs_stand_behind_any_windows() {
    // Three floors without any window are too many pieces.
    let plans = blank(18, 12, 2, Side::Right);
    let all = [Windows::None, Windows::Some, Windows::Most];
    for (make, to) in Make::ALL.into_iter().flat_map(|m| all.map(|w| (m, w))) {
        let mut exterior = Exterior::default();
        for level in 0..plans.len() {
            for side in super::choice::Side::ALL {
                exterior.set_windows(level, side, to);
            }
        }
        let choices = Choices {
            exterior,
            make,
            ..Choices::default()
        };
        let caps = leaving(MAX_CLOSED as i32);
        let h = resolve(&plans, choices, Site::SURVEY, caps).unwrap();
        assert_eq!(h.shell.climb.shafts.len(), 1);
        let wrong = faults(&h);
        assert!(wrong.is_empty(), "{make:?} {to:?}: {wrong:#?}");
    }
}

/// As many floors as an empty house can have on these stairs. A third one on
/// oak takes over 250 objects at any size.
fn tall(make: Make, garage: Side) -> Vec<Plan> {
    match make {
        Make::Oak => blank(28, 18, 2, garage),
        Make::Ship => blank(20, 14, 3, garage),
    }
}

#[test]
fn the_player_picks_the_side_of_the_first_flight() {
    use Side::{Left, Right};
    for garage in [Left, Right] {
        for (prefer, side) in [(None, garage), (Some(Left), Left), (Some(Right), Right)] {
            let prefer = Prefer::from(prefer);
            let other = if side == Left { Right } else { Left };
            for make in Make::ALL {
                let plans = tall(make, garage);
                let h = raised(&plans, prefer, make).unwrap();
                let x = h.shell.climb.shafts.iter().map(|s| {
                    let [x, y] = s.lip;
                    h.stand.point(super::world([x, y, 0.]))[0] - ORIGIN[0]
                });
                let sides: Vec<_> = x.map(|x| if x < 0. { Left } else { Right }).collect();
                // Without a wish the small ones go where they cost the least.
                if make == Make::Oak || prefer != Prefer::Auto {
                    let expected = &[side, other][..plans.len() - 1];
                    assert_eq!(sides, expected, "{prefer:?} with a garage {garage:?}");
                }
                let shown: Vec<_> = h.ways().iter().map(|w| w.side).collect();
                assert_eq!(shown, sides, "{make:?} {prefer:?} {garage:?}");
            }
        }
    }
}

/// The desk draws its stairs from the house. They are where the pieces are.
#[test]
fn a_drawing_shows_the_flights_which_are_built() {
    for (make, side) in Make::ALL
        .map(|m| [(m, Side::Left), (m, Side::Right)])
        .as_flattened()
    {
        let plans = tall(*make, *side);
        let h = raised(&plans, Prefer::Auto, *make).unwrap();
        let ways = h.ways();
        assert_eq!(ways.len(), plans.len() - 1);
        for (level, w) in ways.iter().enumerate() {
            let why = format!("{make:?} {side:?} {w:?}");
            assert_eq!(w.level, level);
            let stepped = *make != Make::Oak || h.shell.terms.takes(Want::Treads(level));
            let steps = if *make == Make::Oak { 18 } else { 20 };
            assert_eq!(w.steps.len(), if stepped { steps } else { 0 }, "{why}");
            // One tread after the other, all inside, from the foot on up.
            let on = |p: [f32; 2]| p[0] * w.up[0] + p[1] * w.up[1];
            let house = plans[level].house;
            for (i, r) in w.steps.iter().enumerate() {
                let c = r.center();
                assert!(inside(w.ground, [c[0], c[1], 0.], 0.1), "{why}");
                assert!(i == 0 || on(c) > on(w.steps[i - 1].center()) + 0.1, "{why}");
            }
            for r in [w.ground, w.opening] {
                assert!((0..2).all(|i| house.min[i] < r.min[i] && r.max[i] < house.max[i]));
            }
            assert_eq!(w.up[0].abs() + w.up[1].abs(), 1.);
            assert!(on(w.opening.center()) > on(w.ground.center()), "{why}");
            // A piece which carries a player lies under the middle of a tread.
            let Some(r) = w.steps.get(9) else { continue };
            let [x, y] = r.center();
            let z = ORIGIN[2] + level as f32 * WALL_HEIGHT;
            let on_it = h.shell.pieces.iter().filter(|p| p.collision).any(|p| {
                let Some((_, [a, b])) = facade::bounds(&h.stand.piece(p)) else {
                    return false;
                };
                let [x, y] = [x + ORIGIN[0], y + ORIGIN[1]];
                let over = |i: usize, v: f32| a[i] + ORIGIN[i] < v && v < b[i] + ORIGIN[i];
                over(0, x) && over(1, y) && a[2] + ORIGIN[2] < z + 2.2 && b[2] + ORIGIN[2] > z + 1.
            });
            assert!(on_it, "{why}");
        }
    }
    // Nothing is named for one floor, or for a drawing with a way up.
    let c = Choices::default();
    assert_eq!(way::refused(&blank(28, 18, 1, Side::Right), c), None);
    assert_eq!(way::refused(&blank(28, 18, 3, Side::Right), c), None);
    // And the reason is the one of the house.
    let mut named = 0;
    let every = 2;
    let both = Make::ALL.map(|make| Choices { make, ..c });
    let all = towers(120, every);
    for ((seed, .., plans), c) in all.iter().flat_map(|d| both.map(|c| (d, c))) {
        if let Some(blocked) = way::refused(plans, c) {
            let house = resolve(plans, c, Site::SURVEY, leaving(MAX_CLOSED as i32));
            let why = house.err().unwrap();
            let level = blocked.level;
            // Walls which cannot stand are no fault of the stairs.
            if let Issue::Walls(e) = blocked.issue {
                assert_eq!(why, e.reason(), "seed {seed}");
                assert_eq!(blocked.advice(), why);
                continue;
            }
            let floor = format!("floor {}: no place for the stairs", level + 1);
            assert!(why.starts_with(&floor), "seed {seed}: {why}");
            // It names a room of the drawing and where the flight would go.
            let room = blocked.room();
            assert!(room.is_none_or(|id| plans[level].rooms.iter().any(|r| r.id == id)));
            if let Some(r) = blocked.place {
                assert!((0..2).all(|i| plans[level].house.min[i] < r.max[i]));
                assert!(r.center()[1] < plans[level].house.max[1], "seed {seed}");
            }
            assert!(
                blocked.advice().ends_with(" for the stairs."),
                "seed {seed}"
            );
            named += 1;
        }
    }
    assert!(named * every >= 10, "{named}");
}

#[test]
fn a_drawing_gives_the_same_stairs_every_time_and_mirrored_ones_mirrored() {
    let (mut both, every) = (0, 2);
    for (i, (seed, l, floors, plans)) in towers(60, every).into_iter().enumerate() {
        let make = Make::ALL[i % 2];
        let raised = |plans: &[Plan], prefer| raised(plans, prefer, make);
        let (Ok(a), Ok(b)) = (raised(&plans, Prefer::Auto), raised(&plans, Prefer::Auto)) else {
            continue;
        };
        assert_eq!(a.shell.pieces, b.shell.pieces, "seed {seed}");
        let (l, floors) = reflected(&l, &floors);
        let other = drawn(&l, &floors).unwrap();
        let c = raised(&other, Prefer::Auto).unwrap();
        assert_ne!(a.stand.mirrored, c.stand.mirrored);
        assert_eq!(a.shell.climb.shafts, c.shell.climb.shafts, "seed {seed}");
        assert!(alike(&a, &c), "seed {seed}");
        both += 1;
    }
    assert!(both * every >= 12, "{both}");
}

/// Plans of the surveys and one random drawing in so many.
fn some(every: usize) -> Vec<(u64, Vec<Plan>)> {
    let drawn = towers(120, every).into_iter().map(|d| (d.0, d.3));
    let surveys = [false, true].map(|wide| (0, surveyed(wide)));
    surveys.into_iter().chain(drawn).collect()
}

/// Blinds go on up to the lining of an opening. They stop nobody, and even
/// their boxes hang clear of a head on the steps below.
#[test]
fn blinds_around_the_stairs_carry_nobody_and_leave_room_for_a_head() {
    let mut seen = 0;
    for (i, (seed, plans)) in some(2).into_iter().enumerate() {
        let make = Make::Ship;
        let c = Choices {
            make,
            stair: Prefer::ALL[i % 3],
            ..Choices::default()
        };
        let Ok(h) = resolve(&plans, c, Site::SURVEY, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        let blinds = h.shell.pieces.iter();
        let blinds = blinds.filter(|p| p.model == mm3(sheet::BLIND));
        // Turned over: what is 4.8 cm of the natural size over the cloth, the
        // cloth, and the lowest part of its boxes.
        let blinds: Vec<_> = blinds
            .map(|p| {
                assert!(!super::explicit(p).collision, "seed {seed}: {p:?}");
                let [a, b] = facade::bounds(p).unwrap().1;
                (a, b, b[2] - 0.048 * p.scale, 0.06 * p.scale)
            })
            .collect();
        let mut least = f32::INFINITY;
        for (level, shaft) in h.shell.climb.shafts.iter().enumerate() {
            let base = level as f32 * WALL_HEIGHT;
            let here = blinds.iter();
            let here = here.filter(|b| (3.2..3.8).contains(&(b.2 - base)));
            let here: Vec<_> = here.collect();
            let cut = well::cut(make);
            let hole = shaft.rect([-cut.side(), cut.side()], [cut.lip, cut.end()]);
            let above = |b: &([f32; 3], [f32; 3], f32, f32), [x, y]: [f32; 2]| {
                b.0[0] <= x && x <= b.1[0] && b.0[1] <= y && y <= b.1[1]
            };
            // The lowest part over a point, if there is one.
            let low = |p: [f32; 2]| {
                let all = here.iter().filter(|b| above(b, p)).map(|b| {
                    let i = usize::from(b.1[0] - b.0[0] > b.1[1] - b.0[1]);
                    let boxed = p[i] < b.0[i] + b.3 || p[i] > b.1[i] - b.3;
                    if boxed { b.0[2] } else { b.2 }
                });
                all.reduce(f32::min)
            };
            let cloth = here.iter().map(|b| b.2).fold(f32::INFINITY, f32::min);
            // The highest step which goes on under a ceiling. The lowest plaster
            // hangs at 3.369 m, and the cloth 12 mm under it.
            let over = cloth - base - 1.359;
            least = least.min(over);
            assert!(over > 1.99, "seed {seed}: {over}");
            for [nose, top] in ship::steps() {
                for v in 0..=8 {
                    let v = nose - 0.2 + 0.025 * v as f32;
                    for u in -7..=7 {
                        let at = shaft.point(0.11 * u as f32, v);
                        // The highest ones lie in the floor above.
                        if v < cut.lip {
                            continue;
                        }
                        let Some(z) = low(at) else {
                            assert!(v < cut.end() + 0.02, "seed {seed}: bare at {at:?}");
                            continue;
                        };
                        assert!(z - base - top > over - 0.001, "seed {seed}: {z} at {at:?}");
                    }
                }
            }
            // Nothing hangs into the opening, and all around it is covered.
            let [a, b] = [hole.min, hole.max];
            // At its corners they reach into the lining.
            for i in 1..20 {
                let t = i as f32 / 20.;
                let [x, y] = [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
                let sides = [[x, a[1]], [x, b[1]], [a[0], y], [b[0], y]];
                for (n, at) in sides.into_iter().enumerate() {
                    let off = |by: f32| {
                        let out = if n % 2 == 0 { -by } else { by };
                        let mut p = at;
                        p[1 - n / 2] += out;
                        p
                    };
                    assert!(low(off(-0.05)).is_none(), "seed {seed}: in the opening");
                    let ends = [0, 1].map(|i| {
                        let lo = here.iter().map(|b| b.0[i]).fold(f32::INFINITY, f32::min);
                        let hi = here
                            .iter()
                            .map(|b| b.1[i])
                            .fold(f32::NEG_INFINITY, f32::max);
                        [lo, hi]
                    });
                    let p = off(0.05);
                    if (0..2).all(|i| ends[i][0] < p[i] && p[i] < ends[i][1]) {
                        assert!(low(p).is_some(), "seed {seed}: bare at {p:?}");
                    }
                }
            }
            seen += 1;
        }
        let said = h.shell.climb.headroom;
        assert!((least - said).abs() < 0.002, "seed {seed}: {least} {said}");
        if i % 5 < 2 {
            let wrong = faults(&h);
            assert!(wrong.is_empty(), "seed {seed}: {wrong:#?}");
        }
    }
    assert!(seen > 15, "{seen}");
}

/// Whoever comes in through the front door sees the steps, not their underside
/// and not a wall in front of them. In a house where that costs too many pieces
/// they stand elsewhere.
#[test]
fn the_stairs_show_their_steps_to_the_front_door() {
    let ground = &surveyed(false)[0];
    let plain = |lip, turn| {
        let make = Make::Ship;
        shaft::plain(ground, Shaft { lip, turn, make })
    };
    // Away from the door, across the hall, and towards the door.
    assert_eq!(plain([5.25, 7.29], 180), 0);
    assert_eq!(plain([6.29, 4.25], 90), 0);
    assert!(plain([5.25, 4.21], 0) > 0);
    // Beside the door, where one has to turn around for it.
    assert!(plain([10.25, 5.29], 180) > plain([5.25, 4.21], 0));
    let mut seen = [0; 2];
    for (_, plans) in some(2) {
        let mut s = Shell::default();
        let inside = envelope::Inside {
            tanks: &[],
            cases: &[],
            solid: &[],
            walls: &[],
            garden: 0.,
        };
        let exterior = Choices::default().exterior;
        let Ok(e) = envelope::build(&plans, &exterior, &Site::SURVEY, inside) else {
            continue;
        };
        s.pieces = e.pieces;
        let Ok(mut shafts) = shaft::find(&plans, Prefer::Auto, Make::Ship) else {
            continue;
        };
        climb::thrift(&s, &plans, Prefer::Auto, true, &mut shafts);
        seen[usize::from(shaft::plain(&plans[0], shafts[0]) > 0)] += 1;
    }
    // Before they were chosen for it, more than half of them did not.
    assert!(seen[0] > 30 && seen[1] * 3 < seen[0], "{seen:?}");
}

/// What the desk offers for a drawing without a place for its stairs, against
/// every other room which could be smaller.
#[test]
fn a_smaller_room_is_the_least_change_for_the_stairs() {
    use super::super::mansionplan::flight::Issue;
    use super::smaller::{Smaller, smaller};
    use super::{house::furniture, way};
    let stands = |layouts: &[Layout]| {
        let plans: Vec<_> = layouts.iter().map(|l| l.plan().unwrap()).collect();
        way::stairs(&plans, None).map_err(|b| b.issue)
    };
    let mut offers = Vec::new();
    for (seed, l, floors, all) in towers(400, 1) {
        for n in 2..=all.len().min(3) {
            let floors = floors[..n].iter().enumerate().map(|(level, rooms)| Layout {
                upstairs: level > 0,
                rooms: rooms.clone(),
                ..l.clone()
            });
            let layouts: Vec<_> = floors.collect();
            let offer = smaller(&layouts);
            match stands(&layouts) {
                Ok(_) => {
                    assert_eq!(offer, None, "seed {seed}");
                    continue;
                }
                // The doorway has to move.
                Err(Issue::Walls(_)) => continue,
                Err(_) => {}
            }
            let mut least: Option<(usize, usize, Smaller)> = None;
            for metres in [0.5, 1., 1.5] {
                let mut order = 0;
                for level in 0..n {
                    for room in 0..layouts[level].rooms.len() {
                        for side in [Edge::Front, Edge::Rear, Edge::Left, Edge::Right] {
                            let one = Smaller {
                                level,
                                room,
                                side,
                                metres,
                            };
                            let Some(changed) = one.apply(&layouts[level]) else {
                                continue;
                            };
                            let mut next = layouts.clone();
                            next[level] = changed;
                            if stands(&next).is_err() {
                                continue;
                            }
                            order += 1;
                            let pieces = |l: &Layout| furniture(l, room).unwrap_or(0);
                            let [before, after] = [&layouts, &next].map(|l| pieces(&l[level]));
                            if after == 0 && before > 0 {
                                continue;
                            }
                            let lost = before.saturating_sub(after);
                            if least.is_none_or(|l| lost < l.0) {
                                least = Some((lost, order, one));
                            }
                        }
                    }
                }
                if least.is_some() {
                    break;
                }
            }
            assert_eq!(offer, least.map(|l| l.2), "seed {seed}, {n} floors");
            offers.push((seed, n, least));
        }
    }
    for o in &offers {
        println!("{o:?}");
    }
    let helped = offers.iter().filter(|o| o.2.is_some()).count();
    assert!(helped * 2 > offers.len(), "{helped} of {}", offers.len());
}

/// The view from the front door to the garden is given up only for an upper
/// floor which the house would not get otherwise.
#[test]
fn stairs_stand_in_the_view_only_for_want_of_another_place() {
    let mut seen = 0;
    for (seed, layouts) in super::generated() {
        let plans: Result<Vec<_>, _> = layouts.iter().map(Layout::plan).collect();
        let Ok(plans) = plans else { continue };
        let Ok(shafts) = shaft::find(&plans, Prefer::Auto, Make::Ship) else {
            continue;
        };
        if shafts.is_empty() || shaft::leaves_view(&plans, Make::Ship) {
            continue;
        }
        let h = raised(&plans, Prefer::Auto, Make::Ship).unwrap();
        let wrong = faults(&h);
        assert!(wrong.is_empty(), "seed {seed}: {wrong:#?}");
        seen += 1;
    }
    assert!(seen > 0);
}

/// The builder compares places by what a flight costs there. That is what it
/// adds to the house.
#[test]
fn the_objects_of_a_flight_are_known_before_it_is_built() {
    let mut seen = 0;
    for (i, (seed, plans)) in some(4).into_iter().enumerate() {
        for make in Make::ALL {
            let exterior = Choices::default().exterior;
            let mut s = Shell::default();
            let inside = envelope::Inside {
                tanks: &[],
                cases: &[],
                solid: &[],
                walls: &[],
                garden: 0.,
            };
            let Ok(e) = envelope::build(&plans, &exterior, &Site::SURVEY, inside) else {
                continue;
            };
            (s.pieces, s.finishes) = (e.pieces, e.finishes);
            for (level, (plan, high)) in plans.iter().zip(&e.ceilings).enumerate() {
                let z = level as f32 * WALL_HEIGHT + high;
                if i % 2 == 0 {
                    let all = cloth::lay(plan, level, z, &s.pieces);
                    s.pieces.extend(all.unwrap());
                }
            }
            let Ok(shafts) = shaft::find(&plans, Prefer::Auto, make) else {
                continue;
            };
            let Some(said) = climb::objects(&s, &plans, &shafts) else {
                continue;
            };
            let before = s.pieces.len();
            s.climb.shafts = shafts;
            climb::raise(&mut s, &plans).unwrap();
            let added = s.pieces.len() - before;
            assert_eq!(said.iter().sum::<usize>(), added, "seed {seed} {make:?}");
            seen += 1;
        }
    }
    assert!(seen > 20, "{seen}");
}

/// The checks name places in the frame of the drawing. On the ground the
/// turned or mirrored pieces have to be there.
#[test]
fn the_checks_of_the_stairs_hold_on_any_site() {
    for (side, make) in Make::ALL
        .map(|m| [(Side::Left, m), (Side::Right, m)])
        .concat()
    {
        let mut h = raised(&tall(make, side), Prefer::Auto, make).unwrap();
        for yaw in [0., 37., 90., -145., 180.] {
            h.stand.site = Site {
                floor: [812.25, -1440.5, 23.75],
                yaw,
                street_z: 22.9,
                ..Site::SURVEY
            };
            let all = posed(&h, |p| h.stand.piece(p));
            let other = |s: &Solid| s.piece.model == mm3(ship::MODELS[1]);
            assert!(!all.iter().any(other), "{side:?} {yaw}");
            for p in &h.shell.climb.probes {
                let [from, to, expected] =
                    [p.from, p.to, p.expected].map(|v| h.stand.point(super::world(v)));
                let hit = first(&all, from, to, |s| s.piece.collision);
                let near = |a: [f32; 3]| (0..3).all(|i| (a[i] - expected[i]).abs() < 0.02);
                assert!(
                    hit.as_ref()
                        .is_some_and(|(s, at)| s.raw.model == mm3(p.owner.model) && near(*at)),
                    "{side:?} {yaw}: {p:?} meets {:?}",
                    hit.map(|h| (h.1, h.0.raw))
                );
            }
        }
    }
}
