//! Arranges the furniture of a room for its real doors, windows and size. The
//! sets in `sets` were drawn for a door in the middle of the opposite wall.
//! Here each one is tried on every wall and mirrored, loses the pieces which
//! are in the way, and is refused if its main piece has no place.
use super::super::mansionplan::{Door, Plan, Rect, Room, RoomKind, edit::Edge, reef, walls};
use super::choice::Style;
use super::furnish::{self, FitIssue, Piece, projector};
use super::interior::{Feature, Furniture, Interior, RoomChoice};
use super::salon::{self, Suite};
use super::sheet::{self, Stone};
use super::{
    Extra, ORIGIN, Role, WALL_HEIGHT, collection, envelope, facade, hall, mm3, sets, site, world,
};

/// Loaded box in metres about the pivot, at natural size.
#[derive(Debug, PartialEq)]
pub(super) struct Model {
    pub name: &'static str,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

pub(super) const fn m(name: &'static str, min: [f32; 3], max: [f32; 3]) -> Model {
    Model { name, min, max }
}

impl Model {
    /// Size along one axis.
    const fn across(&self, i: usize) -> f32 {
        self.max[i] - self.min[i]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Pose {
    /// On the floor or on another piece.
    Stand,
    Rug,
    /// Painting, mirror or panel on a wall, upright as it was made.
    Panel,
    /// The projector screen as it always hangs.
    Screen,
    /// Lamp which was made for a ceiling.
    Ceiling,
    /// Leaf of stone or wood on a wall, long side level.
    Slab,
}

/// Walls as seen from the door side, facing the feature wall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Wall {
    Feature,
    Right,
    /// The side of the door in the drawing of a set.
    Near,
    Left,
}

/// Second anchor of a position which counts from the front of the aquarium.
pub(super) const GLASS: i8 = 2;
/// Order of a piece which its set cannot go without.
pub(super) const KEEP: u8 = 10;
/// Pieces from this order on make the smallest set worth having.
const CORE: u8 = 7;
/// A lamp with a longer reach lights a whole room.
pub(super) const WIDE: f32 = 3.;
/// The feature wall of a room and what stands on its tables. A house which has
/// to furnish many rooms goes without.
const WALLS: u8 = 6;
/// The main lamp of a room. It is no part of the steps, because the furniture
/// of every room comes before the first lamp.
pub(super) const LAMP: u8 = 11;
/// Pieces from this order on make the first step of a full set.
const MAIN: u8 = 4;
/// The largest piece of several kinds of room. A house shows it in this many
/// of them, and the others have what their set names in place of it.
///
/// From its picture, to about 1 cm: a counter at 0.90 m which is 0.38 m deep
/// before the upper part, and boards at 1.37, 1.83 and 2.27 m in three bays of
/// 0.95 m. The middle bay has only the lowest of them. A board is 0.23 m deep.
pub(super) const UNIT: &str = "mint_bar_shelving_01a";
pub(super) const UNITS: usize = 2;
/// More than any other pieces of a set are worth together.
const UNIT_WORTH: f32 = 50.;

#[derive(Clone, Debug)]
pub(super) struct Part {
    pub model: &'static Model,
    pub pose: Pose,
    pub wall: Wall,
    anchor: [i8; 2],
    /// Pivot of a piece which stands, hangs from the ceiling or is the
    /// screen. Middle of any other.
    offset: [f32; 2],
    /// Degrees. 0 faces away from the feature wall, 90 to the right.
    yaw: f32,
    pub scale: f32,
    /// Lowest point over the finished floor.
    pub z: f32,
    /// The lowest goes first.
    pub drop: u8,
    /// The piece which this one stands on or belongs to.
    pub needs: Option<u8>,
    pub inside: bool,
    /// Hung upside down.
    pub over: bool,
    /// Both or neither.
    pub twin: Option<u8>,
    pub round: bool,
    /// Its back is open, so no window may be behind it, however low it is.
    pub whole_wall: bool,
    pub curtain: bool,
    /// Art which gives way to another piece if the house has it already.
    pub gallery: bool,
    /// Whether it joins only with the wall unit, or only without it.
    unit: Option<bool>,
    /// Width and depth of a room from which on it joins.
    least: [f32; 2],
}

pub(super) const fn p(model: &'static Model, anchor: [i8; 2], offset: [f32; 2], yaw: f32) -> Part {
    Part {
        model,
        pose: Pose::Stand,
        wall: Wall::Feature,
        anchor,
        offset,
        yaw,
        scale: 1.,
        z: 0.,
        drop: KEEP,
        needs: None,
        inside: false,
        over: false,
        twin: None,
        round: false,
        whole_wall: false,
        curtain: false,
        gallery: false,
        unit: None,
        least: [0.; 2],
    }
}

impl Part {
    pub const fn hung(mut self, pose: Pose, wall: Wall, scale: f32, z: f32) -> Self {
        (self.pose, self.wall, self.scale, self.z) = (pose, wall, scale, z);
        self
    }
    pub const fn screen(mut self) -> Self {
        (self.pose, self.scale) = (Pose::Screen, projector::SCALE);
        self
    }
    pub const fn ceiling(mut self) -> Self {
        self.pose = Pose::Ceiling;
        self
    }
    pub const fn rug(mut self, scale: f32) -> Self {
        (self.pose, self.scale) = (Pose::Rug, scale);
        self
    }
    pub const fn sized(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }
    pub const fn up(mut self, z: f32) -> Self {
        self.z = z;
        self
    }
    pub const fn whole_wall(mut self) -> Self {
        self.whole_wall = true;
        self
    }
    pub const fn round(mut self) -> Self {
        self.round = true;
        self
    }
    pub const fn drop(mut self, order: u8) -> Self {
        self.drop = order;
        self
    }
    pub const fn with(mut self, other: u8) -> Self {
        self.needs = Some(other);
        self
    }
    pub const fn inside(mut self, other: u8) -> Self {
        (self.needs, self.inside) = (Some(other), true);
        self
    }
    pub const fn over(mut self) -> Self {
        self.over = true;
        self
    }
    pub const fn twin(mut self, other: u8) -> Self {
        self.twin = Some(other);
        self
    }
    pub const fn least(mut self, room: [f32; 2]) -> Self {
        self.least = room;
        self
    }
    pub const fn curtain(mut self) -> Self {
        self.curtain = true;
        self
    }
    pub const fn gallery(mut self) -> Self {
        self.gallery = true;
        self
    }
    /// The wall unit, or what stands on it.
    pub const fn unit(mut self) -> Self {
        self.unit = Some(true);
        self
    }
    /// In a room without the wall unit.
    pub const fn instead(mut self) -> Self {
        self.unit = Some(false);
        self
    }

    pub fn is_hung(&self) -> bool {
        matches!(self.pose, Pose::Panel | Pose::Screen | Pose::Slab)
    }

    /// Stands on the floor and is in the way.
    pub fn stands(&self) -> bool {
        self.pose == Pose::Stand && self.z == 0.
    }

    /// Stops the player, resized or not. The game's own rays met the hidden
    /// guards at their scaled faces, from 0.21 to 3.01 of their natural size
    /// (HomeScout 20261222-002049-917). It is the same call for furniture,
    /// though no resized chair or table has been walked into yet.
    pub fn is_solid(&self) -> bool {
        self.stands()
    }
}

#[derive(Clone, Debug)]
pub(super) struct Lamp {
    anchor: [i8; 2],
    pub offset: [f32; 2],
    pub z: f32,
    pub color: [u64; 3],
    pub range: f32,
    power: f32,
    /// The fixture it shines for, by its place in the set. The offset then
    /// counts from the middle of that fixture.
    pub of: Option<u8>,
    /// Unseen, for a room in which none of the fixtures has a place.
    spare: bool,
    /// Under a spot which only makes a light room lighter. The rooms take
    /// turns for these.
    second: bool,
}

/// A lamp hangs this far below the lowest point of its fixture. A light in
/// the game shines on the side of a thing which faces it and casts no shadow,
/// so from here it fills the glass and the floor alike.
const BELOW: f32 = 0.12;

/// The lamps of whole rooms got half as much again. Rooms with walls and
/// floors of travertine were too dark with the power written in the sets
/// (HomeScout 20261222-201748-253 and 20261222-202246-616).
pub(super) const BRIGHT: f32 = 1.5;

impl Lamp {
    /// What it gives in a house.
    pub fn given(&self) -> f32 {
        self.power * if self.range > WIDE { BRIGHT } else { 1. }
    }

    fn glow(&self, [x, y]: [f32; 2]) -> Glow {
        Glow {
            at: [x, y, self.z],
            color: self.color,
            range: self.range,
            power: self.given(),
            of: None,
            second: self.second,
        }
    }

    /// At its fixture, `item` in the list of the set.
    fn at(&self, fixture: &Laid, pose: Pose, item: usize, frame: &Frame, mirror: bool) -> Glow {
        let [x, y] = fixture.body.middle;
        let u = if mirror {
            -self.offset[0]
        } else {
            self.offset[0]
        };
        let mut out = self.glow(frame.out([x + u, y + self.offset[1]]));
        if pose == Pose::Ceiling {
            out.at[2] = out.at[2].min(fixture.body.z[0] - BELOW);
        }
        out.of = Some(item);
        out
    }

    /// In a group with an origin of its own, where every piece has its place.
    pub fn lit(&self, set: &Set, space: Space, frame: &Frame) -> Glow {
        match self.of {
            None => self.glow(frame.out(self.offset)),
            Some(i) => {
                let part = &set.parts[usize::from(i)];
                let laid = lay(part, space, false, 0.);
                self.at(&laid, part.pose, usize::from(i), frame, false)
            }
        }
    }

    pub const fn spare(mut self) -> Self {
        self.spare = true;
        self
    }

    pub const fn second(mut self) -> Self {
        self.second = true;
        self
    }

    pub const fn of(mut self, fixture: u8) -> Self {
        self.of = Some(fixture);
        self
    }
}

pub(super) const fn l(
    anchor: [i8; 2],
    offset: [f32; 2],
    z: f32,
    color: [u64; 3],
    range: f32,
    power: f32,
) -> Lamp {
    Lamp {
        anchor,
        offset,
        z,
        color,
        range,
        power,
        of: None,
        spare: false,
        second: false,
    }
}

#[derive(Debug)]
pub(super) struct Set {
    /// Width and depth of the smallest room it was drawn for.
    pub least: [f32; 2],
    pub parts: &'static [Part],
    /// The most important first.
    pub lamps: &'static [Lamp],
}

/// Loaded box of a model in these sets.
pub(super) fn box_of(model: u64) -> Option<&'static Model> {
    static KEYS: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
    let keys = KEYS.get_or_init(|| sets::MODELS.iter().map(|m| mm3(m.name)).collect());
    let i = keys.iter().position(|&k| k == model)?;
    Some(sets::MODELS[i])
}

// Metres. The wall lining stands 0.15 m in from the wall line.
const LINING: f32 = 0.15;
/// Furniture keeps this far from the wall line. The sets are drawn to 0.20 m
/// and rounded to a millimetre.
const MARGIN: f32 = 0.195;
const GAP: f32 = 0.035;
/// A rug may lie in front of a door, but not under it.
const SILL: f32 = 0.45;
/// Anything higher than this hides a window which it stands in front of.
const LOW: f32 = 1.10;
pub(super) const BEFORE_GLASS: f32 = 0.90;
/// Wall on both sides of a bed.
const BESIDE_BED: f32 = 0.40;
/// Half the width of the way in, and of a gap between two pieces. The way in
/// leads to the first piece of the smallest set.
const WALKER: f32 = 0.45;
const SQUEEZE: f32 = 0.28;
const REACH: f32 = 0.40;
/// The lowest ceiling of any house, over the deck below it.
const LEAST_HIGH: f32 = 3.36;
/// A wall hanging may end behind the leaves of the ceiling, this far above
/// their face.
const BEHIND: f32 = 0.085;

fn meets(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

fn turn([x, y]: [f32; 2], yaw: f32) -> [f32; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [c * x - s * y, s * x + c * y]
}

/// Room metres across and along, seen from one of its walls.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    middle: [f32; 2],
    half: [f32; 2],
    /// Steps along the two axes in the drawing.
    right: [f32; 2],
    ahead: [f32; 2],
}

fn inward(edge: Edge) -> (usize, f32) {
    match edge {
        Edge::Front => (1, -1.),
        Edge::Rear => (1, 1.),
        Edge::Left => (0, -1.),
        Edge::Right => (0, 1.),
    }
}

impl Frame {
    fn new(floor: Rect, feature: Edge) -> Self {
        let (axis, sign) = inward(feature);
        let mut ahead = [0.; 2];
        ahead[axis] = sign;
        let size = |i: usize| (floor.max[i] - floor.min[i]) * 0.5;
        Self {
            middle: floor.center(),
            half: [size(1 - axis), size(axis)],
            right: [ahead[1], 0. - ahead[0]],
            ahead,
        }
    }

    /// Turned to a wall like a room, about a point of its own.
    pub fn about(middle: [f32; 2], feature: Edge) -> Self {
        Self::new(
            Rect {
                min: middle,
                max: middle,
            },
            feature,
        )
    }

    fn heading(&self) -> f32 {
        self.right[1].atan2(self.right[0]).to_degrees().round()
    }

    pub fn out(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| self.middle[i] + u * self.right[i] + v * self.ahead[i])
    }

    fn seen(&self, r: Rect) -> Rect {
        let to = |q: [f32; 2]| {
            let d = [q[0] - self.middle[0], q[1] - self.middle[1]];
            [self.right, self.ahead].map(|a| d[0] * a[0] + d[1] * a[1])
        };
        let (a, b) = (to(r.min), to(r.max));
        let i = |f: fn(f32, f32) -> f32| std::array::from_fn(|i| f(a[i], b[i]));
        Rect {
            min: i(f32::min),
            max: i(f32::max),
        }
    }
}

/// Upright box of a piece in the room frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub middle: [f32; 2],
    pub half: [f32; 2],
    pub yaw: f32,
    round: bool,
    pub z: [f32; 2],
}

impl Body {
    pub fn reach(&self) -> Rect {
        let half = if self.round {
            [self.half[0].max(self.half[1]); 2]
        } else {
            let (s, c) = self.yaw.to_radians().sin_cos();
            [
                self.half[0] * c.abs() + self.half[1] * s.abs(),
                self.half[0] * s.abs() + self.half[1] * c.abs(),
            ]
        };
        Rect {
            min: std::array::from_fn(|i| self.middle[i] - half[i]),
            max: std::array::from_fn(|i| self.middle[i] + half[i]),
        }
    }

    /// From a point to the nearest side, 0 inside.
    fn distance(&self, q: [f32; 2]) -> f32 {
        let d = [q[0] - self.middle[0], q[1] - self.middle[1]];
        if self.round {
            return (d[0].hypot(d[1]) - self.half[0].max(self.half[1])).max(0.);
        }
        let d = turn(d, -self.yaw);
        let out: [f32; 2] = std::array::from_fn(|i| (d[i].abs() - self.half[i]).max(0.));
        out[0].hypot(out[1])
    }

    /// Space between two pieces seen from above. Two boxes at an angle give a
    /// little less than there is.
    fn space(&self, o: &Self) -> f32 {
        if o.round {
            return self.distance(o.middle) - o.half[0].max(o.half[1]);
        }
        if self.round {
            return o.space(self);
        }
        let d = [o.middle[0] - self.middle[0], o.middle[1] - self.middle[1]];
        let across = |b: &Self, axis: [f32; 2]| {
            let [x, y] = turn(axis, -b.yaw);
            b.half[0] * x.abs() + b.half[1] * y.abs()
        };
        [self, o]
            .into_iter()
            .flat_map(|b| [turn([1., 0.], b.yaw), turn([0., 1.], b.yaw)])
            .map(|a| (d[0] * a[0] + d[1] * a[1]).abs() - across(self, a) - across(o, a))
            .fold(f32::NEG_INFINITY, f32::max)
    }

    /// The whole height of the room over a rectangle.
    fn of(r: Rect) -> Self {
        Self {
            middle: r.center(),
            half: std::array::from_fn(|i| (r.max[i] - r.min[i]) * 0.5),
            yaw: 0.,
            round: false,
            z: [0., WALL_HEIGHT],
        }
    }

    fn over(&self, r: Rect) -> bool {
        self.space(&Self::of(r)) < -0.005
    }
}

/// One piece in the room frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Laid {
    pub body: Body,
    pivot: [f32; 2],
    /// Pivot over its lowest point.
    pub lift: f32,
    /// Degrees about local X, Y and then Z.
    angles: [f32; 3],
    wall: Wall,
}

/// What a piece needs to know of its room: half the size, the front line of
/// the aquarium or the wall, and the face of the ceiling over the floor.
#[derive(Clone, Copy, Debug)]
pub(super) struct Space {
    pub half: [f32; 2],
    pub glass: f32,
    pub high: f32,
}

pub(super) fn lay(part: &Part, space: Space, mirror: bool, shift: f32) -> Laid {
    let (tilt, pitch, extra) = match part.pose {
        // The front of the stone looks along its own X, that of the wood
        // against its own Y. Both are long along Z.
        Pose::Slab if part.model.across(0) < part.model.across(1) => (90., 0., -90.),
        Pose::Slab => (0., 90., 0.),
        Pose::Panel if part.over => (0., 180., 0.),
        Pose::Stand | Pose::Rug | Pose::Panel | Pose::Screen | Pose::Ceiling => (0., 0., 0.),
    };
    let posed = Extra {
        tilt,
        pitch,
        ..Extra::PLAIN
    };
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for i in 0..8 {
        let m = part.model;
        let corner = std::array::from_fn(|j| [m.min, m.max][i >> j & 1][j] * part.scale);
        for (j, v) in site::turned(corner, &posed).into_iter().enumerate() {
            lo[j] = lo[j].min(v);
            hi[j] = hi[j].max(v);
        }
    }
    let own: [f32; 2] = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let mut middle = place(part.anchor, part.offset, space.half, space.glass);
    let yaw = part.yaw + extra;
    if matches!(
        part.pose,
        Pose::Stand | Pose::Rug | Pose::Screen | Pose::Ceiling
    ) {
        let [x, y] = turn(own, yaw);
        middle = [middle[0] + x, middle[1] + y];
    }
    let (yaw, wall) = if mirror {
        middle[0] = -middle[0];
        let wall = match part.wall {
            Wall::Left => Wall::Right,
            Wall::Right => Wall::Left,
            other => other,
        };
        (extra - part.yaw, wall)
    } else {
        (yaw, part.wall)
    };
    if part.anchor[0] == 0 {
        middle[0] += shift;
    }
    let [x, y] = turn(own, yaw);
    let height = hi[2] - lo[2];
    let z = match part.pose {
        Pose::Ceiling => space.high - height,
        Pose::Screen => projector::LIFT + lo[2],
        _ => part.z,
    };
    Laid {
        body: Body {
            middle,
            half: std::array::from_fn(|i| (hi[i] - lo[i]) * 0.5),
            yaw,
            round: part.round,
            z: [z, z + height],
        },
        pivot: [middle[0] - x, middle[1] - y],
        lift: -lo[2],
        angles: [tilt, pitch, yaw],
        wall,
    }
}

fn place(anchor: [i8; 2], offset: [f32; 2], half: [f32; 2], glass: f32) -> [f32; 2] {
    let v = match anchor[1] {
        GLASS => glass,
        a => f32::from(a) * half[1],
    };
    [f32::from(anchor[0]) * half[0] + offset[0], v + offset[1]]
}

/// Line the seats of an aquarium are placed from. They need 2.9 m between the
/// glass and the wall with the door. Where there is more, they stand back by
/// up to 1.3 m, for a view of the whole tank.
fn seats_from(half: f32, front: f32) -> f32 {
    let line = half - front - 0.05;
    line - (line + half - 2.9).clamp(0., 1.3)
}

/// What limits the furniture of a room, seen from its feature wall.
struct View {
    frame: Frame,
    /// See `seats_from`. The wall in a room without an aquarium.
    glass: f32,
    /// Face of the ceiling over the finished floor.
    high: f32,
    /// Floor which stays free in front of every door, and the part of it
    /// where not even a rug may lie.
    doors: Vec<(Rect, Rect)>,
    /// Where a visitor comes in.
    starts: Vec<[f32; 2]>,
    /// Short returns of the walls, and the aquarium.
    solid: Vec<Rect>,
    /// Openings and panes along the walls in the order of `Wall`.
    open: [Vec<[f32; 2]>; 4],
    panes: [Vec<[f32; 2]>; 4],
}

fn overlap([a, b]: [f32; 2], [c, d]: [f32; 2]) -> bool {
    a < d && c < b
}

impl View {
    fn new(room: &Room, feature: Edge, ground: &Ground, tank: Option<(f32, Rect)>) -> Self {
        let frame = Frame::new(room.floor, feature);
        let [hu, hv] = frame.half;
        // The strip along each wall, and the axis which runs along it.
        let strip = |i: usize, deep: f32| match i {
            0 => (Rect::between([-hu, hv - deep], [hu, hv + deep]), 0),
            1 => (Rect::between([hu - deep, -hv], [hu + deep, hv]), 1),
            2 => (Rect::between([-hu, -hv - deep], [hu, deep - hv]), 0),
            _ => (Rect::between([-hu - deep, -hv], [deep - hu, hv]), 1),
        };
        let along = |r: Rect, axis: usize| [r.min[axis], r.max[axis]];
        let inside = Rect::between([-hu, -hv], [hu, hv]);
        let mut out = Self {
            frame,
            glass: tank.map_or(hv, |(front, _)| seats_from(hv, front)),
            high: ground.ceiling - furnish::SURFACE,
            doors: Vec::new(),
            starts: Vec::new(),
            solid: Vec::new(),
            open: Default::default(),
            panes: Default::default(),
        };
        for d in ground.doors {
            let near = frame.seen(reef::approach(d));
            if !meets(near, inside) {
                continue;
            }
            let s = d.span;
            let mut ends = [s.center(); 2];
            let i = usize::from(s.axis == super::Axis::Y);
            (ends[0][i], ends[1][i]) = (s.low, s.high);
            let span = frame.seen(Rect::between(ends[0], ends[1]));
            let sill = Rect {
                min: std::array::from_fn(|i| near.min[i].max(span.min[i] - SILL)),
                max: std::array::from_fn(|i| near.max[i].min(span.max[i] + SILL)),
            };
            out.doors.push((near, sill));
            for w in 0..4 {
                let (r, axis) = strip(w, 0.02);
                let flat = (0..2).all(|i| span.min[i] <= r.max[i] && r.min[i] <= span.max[i]);
                if !flat || span.max[axis] - span.min[axis] < 0.1 {
                    continue;
                }
                out.open[w].push(along(span, axis));
                let mut at = span.center();
                // Just inside, clear of the lining on the same wall.
                at[1 - axis] -= at[1 - axis].signum() * (LINING + WALKER + 0.05);
                out.starts.push(at);
            }
        }
        for p in &ground.panels {
            let r = frame.seen(p.footprint());
            if meets(r, inside) {
                out.solid.push(r);
            }
        }
        let edge = LINING + 0.02;
        let clear = Rect::between([edge - hu, edge - hv], [hu - edge, hv - edge]);
        let proud = ground.proud.iter().map(|&r| frame.seen(r));
        out.solid.extend(proud.filter(|&r| meets(r, clear)));
        out.solid.extend(tank.map(|(_, body)| frame.seen(body)));
        for &pane in &ground.panes {
            let r = frame.seen(pane);
            for w in 0..4 {
                let (near, axis) = strip(w, 0.30);
                if meets(near, r) && r.max[axis] - r.min[axis] > 0.4 {
                    out.panes[w].push(along(r, axis));
                }
            }
        }
        out
    }

    fn space(&self) -> Space {
        Space {
            half: self.frame.half,
            glass: self.glass,
            high: self.high,
        }
    }

    /// Whether a piece may stay where it is, whatever stands beside it.
    fn takes(&self, part: &Part, laid: &Laid, bed: bool) -> bool {
        let r = laid.body.reach();
        let [hu, hv] = self.frame.half;
        let within = |by: f32| {
            r.min[0] >= by - hu && r.max[0] <= hu - by && r.min[1] >= by - hv && r.max[1] <= hv - by
        };
        let along = |w: usize| [0, 1, 0, 1].map(|i| [r.min[i], r.max[i]])[w];
        let clear = |w: usize, spans: &[Vec<[f32; 2]>; 4]| {
            let [a, b] = along(w);
            !spans[w].iter().any(|&s| overlap([a - 0.05, b + 0.05], s))
        };
        match part.pose {
            Pose::Ceiling => within(LINING),
            Pose::Rug => within(LINING + 0.01) && !self.doors.iter().any(|d| laid.body.over(d.1)),
            Pose::Panel | Pose::Screen | Pose::Slab => {
                let w = laid.wall as usize;
                let [a, b] = along(w);
                let end = self.frame.half[w % 2] - LINING;
                a >= -end
                    && b <= end
                    && laid.body.z[1] <= self.high + BEHIND
                    && clear(w, &self.open)
                    && clear(w, &self.panes)
            }
            Pose::Stand if part.z > 0. => within(LINING),
            Pose::Stand => {
                let high = bed || laid.body.z[1] > LOW;
                let near = [hv - r.max[1], hu - r.max[0], r.min[1] + hv, r.min[0] + hu];
                within(MARGIN)
                    && !self.doors.iter().any(|d| laid.body.over(d.0))
                    && !self.solid.iter().any(|&d| laid.body.over(d))
                    && !(0..4).any(|w| {
                        let [a, b] = along(w);
                        let beside = if bed { BESIDE_BED } else { 0. };
                        let behind = part.whole_wall && w == part.wall as usize;
                        (high || behind)
                            && near[w] < BEFORE_GLASS
                            && self.panes[w]
                                .iter()
                                .any(|&s| overlap([a - beside, b + beside], s))
                    })
            }
        }
    }

    /// A way 0.9 m wide from every door to the others and to the core set,
    /// and 0.56 m from there to every main piece.
    fn walkable(&self, stands: &[(Body, Rank)]) -> bool {
        let from = |least: Rank| -> Vec<Body> {
            let kept = stands.iter().filter(|b| b.1 >= least);
            kept.map(|b| b.0).collect()
        };
        let (bodies, around, main) = (from(Rank::Extra), from(Rank::Core), from(Rank::Main));
        let bodies = &bodies[..];
        let near = |goals: &[Body], q, r| goals.iter().any(|b| b.distance(q) < r + REACH);
        let Some(wide) = self.reached(bodies, WALKER) else {
            return false;
        };
        let doors = self.starts.iter().all(|&s| wide.contains(s));
        doors
            && (around.is_empty() || wide.points().any(|q| near(&around, q, WALKER)))
            && self.reached(bodies, SQUEEZE).is_some_and(|narrow| {
                let points: Vec<_> = narrow.points().collect();
                main.iter()
                    .all(|&m| points.iter().any(|&q| near(&[m], q, SQUEEZE)))
            })
    }

    /// Where the middle of a disc can get to from the first door.
    fn reached(&self, bodies: &[Body], radius: f32) -> Option<Reached> {
        let half = self.frame.half.map(|h| h - LINING - radius);
        if half.iter().any(|&h| h < 0.) {
            return None;
        }
        let n = half.map(|h| (2. * h / CELL) as usize + 1);
        let mut out = Reached {
            half,
            n,
            seen: vec![false; n[0] * n[1]],
        };
        let solid: Vec<Body> = self
            .solid
            .iter()
            .map(|&r| Body::of(r))
            .chain(bodies.iter().copied())
            .collect();
        let free = |q: [f32; 2]| !solid.iter().any(|b| b.distance(q) < radius - 0.001);
        let mut next = vec![out.cell(*self.starts.first()?)];
        if !free(out.at(next[0])) {
            return None;
        }
        out.seen[next[0]] = true;
        while let Some(i) = next.pop() {
            let (x, y) = (i % n[0], i / n[0]);
            let beside = [
                (x > 0).then(|| i - 1),
                (x + 1 < n[0]).then(|| i + 1),
                (y > 0).then(|| i - n[0]),
                (y + 1 < n[1]).then(|| i + n[0]),
            ];
            for j in beside.into_iter().flatten() {
                if !out.seen[j] && free(out.at(j)) {
                    out.seen[j] = true;
                    next.push(j);
                }
            }
        }
        Some(out)
    }
}

/// What a piece on the floor is to its set.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Rank {
    Extra,
    /// In the smallest set, or a seat at one of those.
    Core,
    Main,
}

fn rank(set: &Set, part: &Part) -> Rank {
    let core = |p: &Part| p.drop >= CORE;
    let at = part.needs.map(|i| &set.parts[usize::from(i)]);
    if part.drop == KEEP {
        Rank::Main
    } else if core(part) || at.is_some_and(core) {
        Rank::Core
    } else {
        Rank::Extra
    }
}

const CELL: f32 = 0.1;

struct Reached {
    half: [f32; 2],
    n: [usize; 2],
    seen: Vec<bool>,
}

impl Reached {
    fn at(&self, i: usize) -> [f32; 2] {
        [
            (i % self.n[0]) as f32 * CELL - self.half[0],
            (i / self.n[0]) as f32 * CELL - self.half[1],
        ]
    }

    fn cell(&self, q: [f32; 2]) -> usize {
        let i: [usize; 2] = std::array::from_fn(|i| {
            (((q[i] + self.half[i]) / CELL).round().max(0.) as usize).min(self.n[i] - 1)
        });
        i[1] * self.n[0] + i[0]
    }

    fn contains(&self, q: [f32; 2]) -> bool {
        self.seen[self.cell(q)]
    }

    fn points(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let all = self.seen.iter().enumerate();
        all.filter(|(_, s)| **s).map(|(i, _)| self.at(i))
    }
}

/// What the shell of a house puts into its rooms, by floor and in drawing
/// metres.
#[derive(Clone, Debug, Default)]
pub(super) struct Bare {
    pub panes: Vec<(usize, Rect)>,
    /// Stone which reaches out of a wall at the height of the furniture.
    pub proud: Vec<(usize, Rect)>,
    /// Floor of the flights of stairs and of the walk to them.
    pub stairs: Vec<(usize, Rect)>,
    /// The boxes along the sides of the blinds under a ceiling. They reach
    /// 0.07 m below it.
    pub rails: Vec<(usize, Rect)>,
    /// Face of each ceiling over the deck of its floor.
    pub ceilings: Vec<f32>,
    /// Largest scale of the grey stone underfoot, 0 on marble. None where the
    /// floors are models of ours, which are smooth.
    pub grain: Option<f32>,
}

impl Bare {
    /// Windows and other obstacles of a house without furniture. One piece
    /// may pass several floors.
    pub fn of(pieces: &[Extra], ceilings: Vec<f32>) -> Self {
        // The box of the largest floor leaf ends 0.12 m over the deck.
        const FURNISHED: [f32; 2] = [0.15, 2.2];
        // Of the scale of a blind, by eye.
        const RAIL: f32 = 0.06;
        let mut out = Self::default();
        let mut grain = 0f32;
        let blind = mm3(sheet::BLIND);
        for p in pieces.iter().filter(|p| p.model == blind) {
            let own = facade::bounds(p).map(|b| b.1).or_else(|| bounds(p));
            if let Some([a, b]) = own {
                let level = (a[2] / WALL_HEIGHT) as usize;
                let wide = RAIL * p.scale;
                let sides = [[a[0], a[0] + wide], [b[0] - wide, b[0]]];
                let rail = |[low, high]: [f32; 2]| Rect::between([low, a[1]], [high, b[1]]);
                out.rails.extend(sides.map(|s| (level, rail(s))));
            }
        }
        for p in pieces {
            let Some((_, at)) = facade::bounds(p) else {
                continue;
            };
            let [a, b] = sheet::slender(p.model, at);
            let r = Rect::between([a[0], a[1]], [b[0], b[1]]);
            let rough = p.model == mm3(Stone::Grey.model());
            let seen = sheet::drawn(p).filter(|_| rough && b[2] - a[2] < 1.);
            for level in 0..ceilings.len() {
                let base = level as f32 * WALL_HEIGHT;
                let floor = base + furnish::SURFACE;
                // The uppermost leaf, of which nothing is drawn lower.
                if seen.is_some_and(|[low, ..]| (low - floor).abs() < 0.001) {
                    grain = grain.max(p.scale);
                }
                if a[2] >= base + FURNISHED[1] || b[2] <= base + FURNISHED[0] {
                    continue;
                }
                let list = if p.role == Role::Glass {
                    &mut out.panes
                } else {
                    &mut out.proud
                };
                list.push((level, r));
            }
        }
        out.panes = out.panes.iter().flat_map(|&p| out.seen(p)).collect();
        out.ceilings = ceilings;
        out.grain = Some(grain);
        out
    }

    /// The parts of a pane between the stone which it runs on behind.
    fn seen(&self, (level, pane): (usize, Rect)) -> Vec<(usize, Rect)> {
        /// From the glass to the far side of the stone in front of it.
        const NEAR: f32 = 0.35;
        let size = |r: &Rect, i: usize| r.max[i] - r.min[i];
        let along = usize::from(size(&pane, 1) > size(&pane, 0));
        let out = 1 - along;
        let line = pane.center()[out];
        let stone = self.proud.iter().filter(|(l, r)| {
            *l == level
                && size(r, along) > size(r, out)
                && (r.min[out] - line).abs() < NEAR
                && (r.max[out] - line).abs() < NEAR
        });
        let covers: Vec<_> = stone.map(|(_, r)| [r.min[along], r.max[along]]).collect();
        let left = envelope::without([pane.min[along], pane.max[along]], &covers);
        let cut = |[a, b]: [f32; 2]| {
            let mut r = pane;
            (r.min[along], r.max[along]) = (a, b);
            (level, r)
        };
        left.into_iter().map(cut).collect()
    }
}

/// The same for every room of one floor.
struct Ground<'a> {
    doors: &'a [Door],
    panels: Vec<walls::Panel>,
    panes: Vec<Rect>,
    proud: Vec<Rect>,
    ceiling: f32,
}

impl<'a> Ground<'a> {
    /// None if the walls of the floor cannot be built.
    fn new(plan: &'a Plan, level: usize, shell: &Bare) -> Option<Self> {
        let mine = |all: &[(usize, Rect)]| {
            let here = all.iter().filter(|p| p.0 == level);
            here.map(|p| p.1).collect()
        };
        Some(Self {
            doors: &plan.doors,
            panels: walls::panels(plan).ok()?,
            panes: mine(&shell.panes),
            proud: mine(&shell.proud),
            ceiling: shell.ceilings.get(level).copied().unwrap_or(LEAST_HIGH),
        })
    }
}

/// Why a room would stand empty, if it would. A door only counts if the room
/// can be furnished without it.
pub(super) fn obstacle(
    plans: &[Plan],
    [level, i]: [usize; 2],
    interior: &Interior,
    shell: &Bare,
) -> Option<FitIssue> {
    let empty = |plans: &[Plan]| {
        let ground = Ground::new(&plans[level], level, shell)?;
        Some(Fitted::new(plans, [level, i], interior, &ground, true).is_none())
    };
    let room = &plans[level].rooms[i];
    if !interior.furnishes(level, i, room) || !empty(plans)? {
        return None;
    }
    for (n, d) in plans[level].doors.iter().enumerate() {
        if !meets(reef::approach(d), room.floor) {
            continue;
        }
        let mut without = plans.to_vec();
        without[level].doors.remove(n);
        if empty(&without) == Some(false) {
            return Some(FitIssue::Door(d.entrance));
        }
    }
    Some(FitIssue::Space)
}

/// Pieces of the largest set which fits into a room. None if it stands empty.
#[cfg_attr(not(test), allow(dead_code, reason = "for the advice of the desk"))]
pub(super) fn pieces(
    plans: &[Plan],
    at: [usize; 2],
    interior: &Interior,
    shell: &Bare,
) -> Option<usize> {
    let ground = Ground::new(&plans[at[0]], at[0], shell)?;
    let fitted = Fitted::new(plans, at, interior, &ground, true)?;
    let sets = fitted.sets.iter().flatten().flatten();
    sets.map(|s| s.items.len()).max()
}

/// A piece in its place in the drawing, with heights over the finished floor.
#[derive(Clone, Debug)]
pub(super) struct Item {
    pub part: &'static Part,
    pub needs: Option<usize>,
    pub twin: Option<usize>,
    at: [f32; 2],
    /// Height of the lowest point, and of the pivot over it.
    z: f32,
    lift: f32,
    angles: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Glow {
    pub at: [f32; 3],
    pub color: [u64; 3],
    pub range: f32,
    pub power: f32,
    /// Its fixture among the pieces of the set.
    pub of: Option<usize>,
    pub second: bool,
}

/// One set as this room takes it.
#[derive(Clone, Debug)]
pub(super) struct Arranged {
    pub full: bool,
    /// The wall it is arranged for.
    pub feature: Edge,
    pub items: Vec<Item>,
    /// Pieces of the set for a room of this size.
    pub whole: usize,
    pub lamps: Vec<Glow>,
    /// What else has space where the art hangs, in place of that item.
    art: Vec<(usize, Item)>,
}

struct Try {
    laid: Vec<Option<Laid>>,
    whole: usize,
    score: f32,
}

/// Take away a piece and everything which makes no sense without it. False if
/// that is the main piece.
fn remove(set: &Set, laid: &mut [Option<Laid>], i: usize) -> bool {
    let mut gone = vec![i];
    while let Some(i) = gone.pop() {
        if laid[i].take().is_none() {
            continue;
        }
        if set.parts[i].drop == KEEP {
            return false;
        }
        gone.extend(set.parts[i].twin.map(usize::from));
        gone.extend(
            (0..set.parts.len()).filter(|&j| set.parts[j].needs.map(usize::from) == Some(i)),
        );
    }
    true
}

fn has_unit(set: &Set, laid: &[Option<Laid>]) -> bool {
    let mut kept = set.parts.iter().zip(laid);
    kept.any(|(p, l)| l.is_some() && p.model.name == UNIT)
}

/// A table to dine at has two chairs at least.
fn seated(set: &Set, kind: RoomKind, laid: &[Option<Laid>]) -> bool {
    let chairs = set.parts.iter().zip(laid);
    let chairs = chairs.filter(|(p, l)| l.is_some() && p.stands() && p.needs.is_some());
    kind != RoomKind::Dining || chairs.count() >= 2
}

fn worth(part: &Part) -> f32 {
    f32::from(part.drop) + if part.drop == KEEP { 5. } else { 1. }
}

impl View {
    fn arrange(
        &self,
        set: &'static Set,
        kind: RoomKind,
        unit: bool,
        off: bool,
        mirror: bool,
        shift: f32,
    ) -> Option<Try> {
        let half = self.frame.half;
        let mut whole = 0;
        let mut laid: Vec<_> = set
            .parts
            .iter()
            .map(|part| {
                let joins = (0..2).all(|i| half[i] * 2. >= part.least[i] - 0.001);
                let skipped = off && part.is_hung() && part.wall == Wall::Feature;
                let skipped = skipped && part.pose != Pose::Screen;
                if !joins || skipped || part.unit.is_some_and(|u| u != unit) {
                    return None;
                }
                let l = lay(part, self.space(), mirror, shift);
                // A curtain belongs beside a window.
                if part.curtain && self.panes[l.wall as usize].is_empty() {
                    return None;
                }
                whole += 1;
                Some(l)
            })
            .collect();
        for i in 0..laid.len() {
            let part = &set.parts[i];
            let bed = kind == RoomKind::Bedroom && part.drop == KEEP;
            let orphan = part.needs.is_some_and(|j| laid[usize::from(j)].is_none());
            let fits = laid[i].is_none_or(|l| !orphan && self.takes(part, &l, bed));
            if !fits && !remove(set, &mut laid, i) {
                return None;
            }
        }
        // Of two pieces in each other's way the less important one goes, the
        // least important in the room first.
        loop {
            let mut worst: Option<(u8, usize)> = None;
            for (i, a) in laid.iter().enumerate() {
                for (j, b) in laid[..i].iter().enumerate() {
                    if let (Some(a), Some(b)) = (a, b)
                        && clash(set, (i, a), (j, b))
                    {
                        let [p, q] = [i, j].map(|k| set.parts[k].drop);
                        let next = if p <= q { (p, i) } else { (q, j) };
                        if worst.is_none_or(|w| next.0 < w.0) {
                            worst = Some(next);
                        }
                    }
                }
            }
            let Some((_, i)) = worst else { break };
            if !remove(set, &mut laid, i) {
                return None;
            }
        }
        seated(set, kind, &laid).then(|| Try {
            score: self.score(set, kind, &laid, shift),
            laid,
            whole,
        })
    }

    fn score(&self, set: &Set, kind: RoomKind, laid: &[Option<Laid>], shift: f32) -> f32 {
        let kept = set.parts.iter().zip(laid).filter(|(_, l)| l.is_some());
        let mut score = kept.map(|(p, _)| worth(p)).sum::<f32>() - 2. * shift.abs();
        let glazed = |w: Wall| !self.panes[w as usize].is_empty();
        if glazed(Wall::Feature) {
            score -= 6.;
        }
        // The sofa looks at the view.
        if kind == RoomKind::Living && glazed(Wall::Near) {
            score += 6.;
        }
        score
    }

    /// The set with a way in, at the cost of a few more pieces if need be.
    fn opened(&self, set: &Set, kind: RoomKind, mut t: Try, shift: f32) -> Option<Try> {
        let open = |laid: &[Option<Laid>]| {
            let kept = set.parts.iter().zip(laid);
            let bodies: Vec<_> = kept
                .filter(|(p, _)| p.stands())
                .filter_map(|(p, l)| l.map(|l| (l.body, rank(set, p))))
                .collect();
            self.walkable(&bodies)
        };
        while !open(&t.laid) {
            // The least important piece which is alone in the way, or else
            // the least important one.
            let mut order: Vec<usize> = (0..set.parts.len())
                .filter(|&i| {
                    let p = &set.parts[i];
                    p.stands() && p.drop < KEEP && t.laid[i].is_some()
                })
                .collect();
            order.sort_by_key(|&i| set.parts[i].drop);
            let without = |i: usize| {
                let mut laid = t.laid.clone();
                remove(set, &mut laid, i).then_some(laid)
            };
            let alone = order.iter().find_map(|&i| without(i).filter(|l| open(l)));
            t.laid = alone.or_else(|| without(*order.first()?))?;
        }
        t.score = self.score(set, kind, &t.laid, shift);
        seated(set, kind, &t.laid).then_some(t)
    }
}

fn clash(set: &Set, (i, a): (usize, &Laid), (j, b): (usize, &Laid)) -> bool {
    let (p, q) = (&set.parts[i], &set.parts[j]);
    let needs = |p: &Part, j: usize| p.inside && p.needs.map(usize::from) == Some(j);
    if needs(p, j) || needs(q, i) {
        return false;
    }
    let rugs = [p, q].iter().filter(|p| p.pose == Pose::Rug).count();
    if rugs == 1 {
        return false;
    }
    let gap = if p.stands() && q.stands() { GAP } else { 0. };
    // A lamp and the table under it touch.
    let level = a.body.z[0] < b.body.z[1] - 0.01 && b.body.z[0] < a.body.z[1] - 0.01;
    level && a.body.space(&b.body) < gap - 0.001
}

/// Everything one room is arranged from.
struct Brief<'a> {
    room: &'a Room,
    ground: &'a Ground<'a>,
    /// The wall with the room's own door.
    own: Edge,
    choice: RoomChoice,
    style: Style,
    /// Distance of the aquarium's front from its wall, and its footprint.
    tank: Option<(f32, Rect)>,
    /// Whether that aquarium stands on its table.
    table: bool,
    /// Whether it may have the wall unit.
    unit: bool,
}

const EDGES: [Edge; 4] = [Edge::Rear, Edge::Front, Edge::Left, Edge::Right];

fn opposite(edge: Edge) -> Edge {
    match edge {
        Edge::Front => Edge::Rear,
        Edge::Rear => Edge::Front,
        Edge::Left => Edge::Right,
        Edge::Right => Edge::Left,
    }
}

impl Brief<'_> {
    /// The best place for one set, or None. A wall the player chose is the
    /// only one to try, as long as the set has a place there.
    fn arrange(&self, full: bool) -> Option<Arranged> {
        if self.tank.is_some() {
            return self.on(&[opposite(self.own)], full);
        }
        if let Feature::On(edge) = self.choice.feature
            && let Some(found) = self.on(&[edge], full)
        {
            return Some(found);
        }
        self.on(&EDGES, full)
    }

    fn on(&self, edges: &[Edge], full: bool) -> Option<Arranged> {
        let kind = self.room.spec.kind;
        let set = if self.table {
            sets::before_table(self.style, full)
        } else {
            let pick = (self.choice.collection, self.choice.second);
            collection::set(kind, self.style, pick, full)
        };
        let off = self.choice.feature == Feature::Off;
        let units: &[bool] = if self.unit && set.parts.iter().any(|p| p.unit == Some(true)) {
            &[true, false]
        } else {
            &[false]
        };
        let row = sets::in_a_row(kind, self.style, full);
        let ways = [Some((set, units)), row.map(|s| (s, &[false][..]))];
        let mut views = Vec::new();
        let mut tries = Vec::new();
        for &edge in edges {
            // A bed there would stand in the way in or turn its back to it.
            if edge == self.own && kind == RoomKind::Bedroom {
                continue;
            }
            let view = View::new(self.room, edge, self.ground, self.tank);
            let half = view.frame.half;
            // Both arrangements need the same room.
            let small = (0..2).any(|i| half[i] * 2. < set.least[i] - 0.001);
            if full && small && self.choice.furniture != Furniture::Full {
                continue;
            }
            let place = match edge {
                e if e == opposite(self.own) => 8.,
                e if e == self.own => 0.,
                _ => 4.,
            };
            let steps: &[f32] = if self.tank.is_some() {
                &[0.]
            } else {
                &[0., 0.5, -0.5, 1., -1., 1.5, -1.5, 2., -2.]
            };
            for &shift in steps.iter().filter(|s| s.abs() <= (half[0] - 1.5).max(0.)) {
                for mirror in [false, true] {
                    let ways = ways.iter().flatten();
                    let ways = ways.flat_map(|&(set, units)| units.iter().map(move |&u| (set, u)));
                    for (set, unit) in ways {
                        let t = view.arrange(set, kind, unit, off, mirror, shift);
                        let Some(mut t) = t.filter(|t| !unit || has_unit(set, &t.laid)) else {
                            continue;
                        };
                        let place = if unit { place + UNIT_WORTH } else { place };
                        t.score += place;
                        tries.push((set, views.len(), mirror, shift, place, t));
                    }
                }
            }
            views.push((edge, view));
        }
        // A stable sort keeps the first of equals, so the result never changes.
        tries.sort_by(|a, b| b.5.score.total_cmp(&a.5.score));
        let mut found: Option<(&Set, usize, bool, f32, Try)> = None;
        for (set, i, mirror, shift, place, t) in tries {
            if found.as_ref().is_some_and(|f| f.4.score >= t.score) {
                break;
            }
            let whole = has_unit(set, &t.laid);
            let t = views[i].1.opened(set, kind, t, shift);
            if let Some(mut t) = t.filter(|t| !whole || has_unit(set, &t.laid)) {
                t.score += place;
                if found.as_ref().is_none_or(|f| t.score > f.4.score) {
                    found = Some((set, i, mirror, shift, t));
                }
            }
        }
        let (set, i, mirror, shift, t) = found?;
        let (feature, view) = &views[i];
        Some(view.finish(set, t, mirror, shift, full, *feature))
    }
}

impl View {
    fn finish(
        &self,
        set: &'static Set,
        t: Try,
        mirror: bool,
        shift: f32,
        full: bool,
        feature: Edge,
    ) -> Arranged {
        let half = self.frame.half;
        // Places in the shorter list.
        let mut n = 0;
        let to: Vec<Option<usize>> = t
            .laid
            .iter()
            .map(|l| {
                l.is_some().then(|| {
                    n += 1;
                    n - 1
                })
            })
            .collect();
        let link = |i: Option<u8>| i.and_then(|i| to[usize::from(i)]);
        let mut items = Vec::new();
        let mut art = Vec::new();
        for (i, (part, laid)) in set.parts.iter().zip(&t.laid).enumerate() {
            let Some(l) = laid else { continue };
            let item = |part, l: &Laid| Item {
                needs: link(set.parts[i].needs),
                twin: link(set.parts[i].twin),
                ..Item::new(part, l, &self.frame)
            };
            for other in sets::GALLERY.iter().filter(|_| part.gallery) {
                let l = lay(other, self.space(), mirror, shift);
                let mut rest = t.laid.iter().enumerate().filter(|(j, _)| *j != i);
                let alone = rest.all(|(j, b)| b.is_none_or(|b| !clash(set, (i, &l), (j, &b))));
                if alone && self.takes(other, &l, false) {
                    art.push((items.len(), item(other, &l)));
                }
            }
            items.push(item(part, l));
        }
        let hangs = |l: &Lamp| l.of.is_some_and(|i| t.laid[usize::from(i)].is_some());
        let dark = !set.lamps.iter().any(hangs);
        let lamps = set
            .lamps
            .iter()
            .filter(|l| !l.spare || dark)
            .filter_map(|l| {
                // Without its fixture a lamp goes too.
                if let Some(i) = l.of.map(usize::from) {
                    let (part, laid) = (&set.parts[i], t.laid[i].as_ref()?);
                    return Some(l.at(laid, part.pose, to[i]?, &self.frame, mirror));
                }
                let mut at = place(l.anchor, l.offset, half, self.glass);
                if mirror {
                    at[0] = -at[0];
                }
                if l.anchor[0] == 0 {
                    at[0] += shift;
                }
                let at = std::array::from_fn(|i| {
                    let most = (half[i] - 0.5).max(0.);
                    at[i].clamp(-most, most)
                });
                Some(l.glow(self.frame.out(at)))
            })
            .collect();
        Arranged {
            full,
            feature,
            items,
            whole: t.whole,
            lamps,
            art,
        }
    }
}

/// Box of a piece of furniture in the drawing.
pub(super) fn bounds(p: &Extra) -> Option<[[f32; 3]; 2]> {
    let m = box_of(p.model)?;
    let mut out = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for i in 0..8 {
        let corner = std::array::from_fn(|j| [m.min, m.max][i >> j & 1][j] * p.scale);
        let d = site::turned(corner, p);
        for j in 0..3 {
            let v = p.at[j] - ORIGIN[j] + d[j];
            out[0][j] = out[0][j].min(v);
            out[1][j] = out[1][j].max(v);
        }
    }
    Some(out)
}

impl Arranged {
    /// The pieces from `least` on, without any whose own support or partner
    /// is missing.
    pub fn from(&self, least: u8) -> Vec<&Item> {
        self.with(least, true)
    }

    /// The same, with the main lamp or without it.
    pub fn with(&self, least: u8, lamp: bool) -> Vec<&Item> {
        let kept = self.items.iter().zip(self.kept(least, lamp));
        kept.filter(|(_, k)| *k).map(|(p, _)| p).collect()
    }

    /// The lamps of those pieces and of the room itself.
    pub fn lit(&self, least: u8, lamp: bool) -> Vec<Glow> {
        let kept = self.kept(least, lamp);
        let lamps = self.lamps.iter().filter(|l| l.of.is_none_or(|i| kept[i]));
        lamps.copied().collect()
    }

    fn kept(&self, least: u8, lamp: bool) -> Vec<bool> {
        let taken = |p: &Item| p.part.drop >= least && (lamp || p.part.drop != LAMP);
        let mut kept: Vec<bool> = self.items.iter().map(taken).collect();
        loop {
            let lost = (0..kept.len()).find(|&i| {
                let p = &self.items[i];
                kept[i] && [p.needs, p.twin].into_iter().flatten().any(|j| !kept[j])
            });
            let Some(i) = lost else { break };
            kept[i] = false;
        }
        kept
    }
}

/// Heights over the deck of a storey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Footing {
    /// Feet of the furniture.
    pub stand: f32,
    /// Underside of a thin rug, clear of the stone below it.
    pub rug: f32,
    /// The lowest underside of a thick one. Most of a rug lies far below its
    /// highest fold, so none of it may go into the stone: of one let in by
    /// 15 mm only two folds showed in HomeScout 20261222-051624-099.
    pub low: f32,
}

impl Footing {
    /// Feet sink this far into a rug where that is possible.
    const PILE: f32 = 0.020;

    /// Underside of a rug of this thickness.
    fn under(&self, thick: f32) -> f32 {
        let deep = self.stand + Self::PILE - thick;
        deep.clamp(self.low, self.rug)
    }
}

impl Item {
    pub fn new(part: &'static Part, l: &Laid, frame: &Frame) -> Self {
        let [tilt, pitch, yaw] = l.angles;
        Self {
            part,
            needs: None,
            twin: None,
            at: frame.out(l.pivot),
            z: l.body.z[0],
            lift: l.lift,
            angles: [tilt, pitch, yaw + frame.heading()],
        }
    }

    pub fn piece(&self, level: usize, on: Footing) -> Piece {
        let part = self.part;
        let base = match part.pose {
            Pose::Rug => on.under((part.model.max[2] - part.model.min[2]) * part.scale),
            Pose::Stand => on.stand,
            _ => furnish::SURFACE,
        };
        let [x, y] = self.at;
        let z = level as f32 * WALL_HEIGHT + base + self.z + self.lift;
        let [tilt, pitch, heading] = self.angles;
        Piece {
            level,
            name: part.model.name,
            prop: Extra {
                model: mm3(part.model.name),
                at: world([x, y, z]),
                heading: heading.rem_euclid(360.),
                nosnap: true,
                tilt,
                pitch,
                scale: part.scale,
                collision: part.is_solid(),
                ..Extra::PLAIN
            },
        }
    }
}

/// One more complete state of a room, from the smallest to the largest.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Step {
    /// Only the aquarium.
    Tank,
    Set {
        full: bool,
        least: u8,
    },
}

/// A room with every set it can take.
#[derive(Clone, Debug)]
pub(super) struct Fitted {
    pub level: usize,
    pub room: usize,
    pub style: Style,
    /// Small and full. An aquarium has a pair for every size of its tank.
    pub sets: Vec<[Option<Arranged>; 2]>,
    /// The floor under each of those tanks.
    #[cfg(test)]
    pub tanks: Vec<Rect>,
    pub steps: Vec<Step>,
    /// Off keeps an aquarium on its table.
    pub table_only: bool,
    /// Whether an aquarium along the wall is wanted and has place here.
    along_wall: bool,
}

impl Fitted {
    fn new(
        plans: &[Plan],
        [level, i]: [usize; 2],
        of: &Interior,
        ground: &Ground,
        unit: bool,
    ) -> Option<Self> {
        let plan = &plans[level];
        let room = &plan.rooms[i];
        let choice = of.room(level, i);
        if !of.furnishes(level, i, room) {
            return None;
        }
        let (axis, sign) = room.inward(plan)?;
        let own = EDGES.into_iter().find(|&e| inward(e) == (axis, -sign))?;
        let table_only = choice.feature == Feature::Off;
        let brief = |tank, table| Brief {
            room,
            ground,
            own,
            choice,
            style: of.style_of(level, i),
            tank,
            table,
            unit,
        };
        let pair = |b: Brief| {
            let small = |b: &Brief| (choice.furniture != Furniture::Full).then(|| b.arrange(false));
            let full = (choice.furniture != Furniture::Small).then(|| b.arrange(true));
            let full = full.flatten();
            // The small set stands in for a full one which has no place.
            let small = small(&b).flatten().or_else(|| {
                let missing = full.is_none() && choice.furniture == Furniture::Full;
                missing.then(|| b.arrange(false)).flatten()
            });
            // A wall which the player chose goes before the larger set.
            let there = |s: &Option<Arranged>| {
                let at = s.as_ref().map(|s| Feature::On(s.feature));
                at == Some(choice.feature)
            };
            let moved = choice.furniture == Furniture::Auto && there(&small) && !there(&full);
            [small, full.filter(|_| !moved)]
        };
        #[cfg(test)]
        let mut tanks = Vec::new();
        let mut along_wall = false;
        let sets: Vec<_> = if room.spec.kind == RoomKind::Aquarium {
            [reef::Size::Table, reef::Size::One, reef::Size::Full]
                .into_iter()
                .map(|size| {
                    let d = furnish::fitted_tank(plan, room, &ground.panels, size);
                    if d.is_none() {
                        furnish::sized_set(plan, room, &ground.panels, level, None)?;
                    }
                    along_wall |= d.is_some() && !table_only;
                    let tank = front(room, own, d);
                    #[cfg(test)]
                    tanks.push(tank.1);
                    Some(pair(brief(Some(tank), d.is_none())))
                })
                .collect::<Option<_>>()?
        } else {
            vec![pair(brief(None, false))]
        };
        let mut steps = Vec::new();
        if room.spec.kind == RoomKind::Aquarium {
            steps.push(Step::Tank);
            for full in [false, true] {
                if sets.iter().any(|s| s[usize::from(full)].is_some()) {
                    steps.push(Step::Set { full, least: 0 });
                }
            }
        } else {
            let [small, full] = &sets[0];
            let mut most = 0;
            let mut add = |full: bool, least, set: &Option<Arranged>| {
                let n = set.as_ref().map_or(0, |s| s.from(least).len());
                if n > most {
                    most = n;
                    steps.push(Step::Set { full, least });
                }
            };
            add(false, CORE, small);
            if small.is_none() {
                add(true, CORE, full);
            }
            add(false, WALLS, small);
            add(false, 0, small);
            add(true, MAIN, full);
            add(true, 0, full);
        }
        (!steps.is_empty()).then_some(Self {
            level,
            room: i,
            style: of.style_of(level, i),
            sets,
            #[cfg(test)]
            tanks,
            steps,
            table_only,
            along_wall,
        })
    }

    /// The step with which the room has a full set. More than that is an extra.
    pub fn whole(&self) -> usize {
        // A room which was asked for a full one begins with a part of it.
        let full = |s: &Step| matches!(s, Step::Set { full: true, least } if *least <= MAIN);
        let first = self.steps.iter().position(full);
        // The full set before a wall tank only adds a plant to the small one,
        // the one before a table a second lamp as well.
        let tank = usize::from(self.along_wall);
        first.map_or(self.steps.len() - 1, |n| n - tank)
    }

    pub fn has(&self, model: &str) -> bool {
        let all = self.sets.iter().flatten().flatten();
        let mut items = all.flat_map(|s| &s.items);
        items.any(|p| p.part.model.name == model)
    }

    pub fn set(&self, step: Step, size: reef::Size) -> Option<(&Arranged, u8)> {
        let (full, least) = match step {
            Step::Set { full, least } => (full, least),
            Step::Tank => (false, LAMP),
        };
        let pair = self.sets.get(size as usize).or_else(|| self.sets.first())?;
        // A shallower room in front of a larger tank keeps the small set.
        let [small, whole] = pair;
        let found = if full {
            whole.as_ref().or(small.as_ref())
        } else {
            small.as_ref()
        };
        found.map(|s| (s, least))
    }

    /// Whether that set has a lamp for the whole room, which a small room may
    /// have no place for.
    pub fn has_lamp(&self, step: Step, size: reef::Size) -> bool {
        self.set(step, size).is_some_and(|(set, least)| {
            let lit = set.lit(least, true);
            lit.iter().any(|g| !g.second && g.range > WIDE)
        })
    }

    pub fn pieces(&self, step: Step, size: reef::Size, on: Footing, lamp: bool) -> Vec<Piece> {
        self.set(step, size).map_or_else(Vec::new, |(set, least)| {
            let kept = set.with(least, lamp);
            kept.into_iter().map(|p| p.piece(self.level, on)).collect()
        })
    }
}

/// Front and footprint of the aquarium as it stands at this size.
fn front(room: &Room, own: Edge, d: Option<reef::Display>) -> (f32, Rect) {
    if let Some(d) = d {
        return (d.tank.front(), d.footprint());
    }
    // The stand which `furnish` puts under the smallest tank.
    const MIDDLE: f32 = 0.96;
    let m = furnish::STAND;
    let half = [0, 1].map(|i| (m.max[i] - m.min[i]) * 0.5 * furnish::STAND_SCALE);
    let frame = Frame::new(room.floor, opposite(own));
    let v = frame.half[1] - MIDDLE;
    let body = Rect::between(
        frame.out([-half[0], v - half[1]]),
        frame.out([half[0], v + half[1]]),
    );
    (MIDDLE + half[1], body)
}

/// What hangs in a house, so that no two rooms show the same.
#[derive(Default)]
pub(super) struct Hung(Vec<&'static str>);

impl Hung {
    fn times(&self, part: &Part) -> usize {
        self.0.iter().filter(|n| **n == part.model.name).count()
    }

    /// The first of these pieces which the house has the least of.
    pub fn choose<'a>(&mut self, all: impl Iterator<Item = &'a Item>) -> Option<&'a Item> {
        let best = all.min_by_key(|a| self.times(a.part))?;
        self.0.push(best.part.model.name);
        Some(best)
    }
}

impl Fitted {
    /// Take other art where the house has the drawn one already. Every set
    /// of a room shows the same.
    fn hang(&mut self, hung: &mut Hung) {
        let mut chosen: Option<&'static str> = None;
        for set in self.sets.iter_mut().flatten().flatten() {
            let Some(i) = set.items.iter().position(|p| p.part.gallery) else {
                continue;
            };
            let all = || std::iter::once(&set.items[i]).chain(set.art.iter().map(|a| &a.1));
            let same = all().find(|a| Some(a.part.model.name) == chosen);
            let Some(best) = same.or_else(|| hung.choose(all())).cloned() else {
                continue;
            };
            chosen = Some(best.part.model.name);
            set.items[i] = best;
        }
    }
}

/// Every furnished room of a house, and the furniture of its halls.
#[derive(Clone, Debug)]
pub(super) struct Rooms {
    pub interior: Interior,
    pub fitted: Vec<Fitted>,
    pub halls: Vec<Suite>,
    /// See `salon::bare`.
    pub bare: Vec<(usize, usize, [Suite; 2])>,
    /// See `Bare::grain`.
    pub grain: Option<f32>,
    /// See `Bare::ceilings`.
    pub ceilings: Vec<f32>,
}

impl Rooms {
    pub fn new(plans: &[Plan], interior: Interior, shell: &Bare) -> Self {
        Self::beside(0, plans, interior, shell)
    }

    /// In a house which has the wall unit in so many rooms already.
    pub fn beside(mut units: usize, plans: &[Plan], interior: Interior, shell: &Bare) -> Self {
        let mut fitted = Vec::new();
        for (level, plan) in plans.iter().enumerate() {
            let Some(ground) = Ground::new(plan, level, shell) else {
                continue;
            };
            for i in 0..plan.rooms.len() {
                let new = |unit| Fitted::new(plans, [level, i], &interior, &ground, unit);
                // Better a third unit than an empty room.
                let room = new(units < UNITS).or_else(|| new(true));
                units += usize::from(room.as_ref().is_some_and(|f| f.has(UNIT)));
                fitted.extend(room);
            }
        }
        let mut hung = Hung::default();
        for f in &mut fitted {
            f.hang(&mut hung);
        }
        let halls = salon::furnish(plans, &interior, shell, &fitted, &mut hung);
        Self {
            interior,
            fitted,
            halls,
            bare: salon::bare(plans, &interior, shell),
            grain: shell.grain,
            ceilings: shell.ceilings.clone(),
        }
    }

    pub fn of(&self, level: usize, room: usize) -> Option<&Fitted> {
        self.fitted
            .iter()
            .find(|f| (f.level, f.room) == (level, room))
    }
}
