//! Furniture for the halls of a styled house. Seats on a large rug under a
//! chandelier take the middle, then sculptures, a piano and more seats go
//! wherever the floor is still bare. Every place comes from the drawing. A
//! group keeps a way free on all of its open sides, so whatever stands in a
//! hall, the doors and the stairs stay connected.
use super::super::mansionplan::{
    Axis, Entrance, Plan, Rect,
    edit::{Edge, LANDING},
    reef,
};
use super::furnish::{self, Piece};
use super::interior::Interior;
use super::rooms::{
    BEFORE_GLASS, Bare, Fitted, Footing, Frame, Glow, Hung, Item, Model, Part, Pose, Rooms, Set,
    Space, lay,
};
use super::{Extra, hall, paint, sets};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// The rug inside the front door, which `hall` places.
    Entry,
    /// A curved sofa, 6.7 m wide.
    Grand,
    /// Two tall plants behind the ends of that sofa.
    Ends,
    /// Two sofas which face each other.
    Lounge,
    /// Two armchairs at a low table.
    Chairs,
    /// A table with a lamp against a wall, and art over it.
    Console,
    /// Art on its own.
    Art,
    /// A sculpture on a large rug.
    Statue,
    /// A sculpture for the floor between two ways.
    Figure,
    /// A piano and two chairs which face its open side.
    Piano,
    /// A chandelier, over another group or over bare floor. It is a group of
    /// its own, so that a hall has light even without the furniture.
    Light,
    /// Also on both sides of the front door, where `hall` places it.
    Plant,
}

/// One group in its place.
#[derive(Clone, Debug)]
pub(super) struct Suite {
    pub level: usize,
    pub kind: Kind,
    /// 0 goes in right after the smallest sets of the rooms. After that the
    /// entrance hall comes before the others, and then the floors take turns.
    pub rank: u8,
    /// Smaller than the group before it in the list, for a house which has no
    /// objects for that one. Never both.
    pub instead: bool,
    items: Vec<Item>,
    pub lamps: Vec<Glow>,
    /// The floor it takes, in the drawing.
    #[cfg_attr(not(test), allow(dead_code))]
    pub area: Rect,
}

impl Suite {
    /// The group in the middle of its hall, or the one in place of it.
    pub fn is_main(&self) -> bool {
        self.rank == 0 && matches!(self.kind, Kind::Grand | Kind::Lounge | Kind::Chairs)
    }

    pub fn pieces(&self, on: Footing) -> Vec<Piece> {
        self.items.iter().map(|p| p.piece(self.level, on)).collect()
    }

    /// Whether this piece of the house is one of its own.
    pub fn has(&self, p: &Piece) -> bool {
        let on = Footing {
            stand: 0.,
            rug: 0.,
            low: 0.,
        };
        self.pieces(on).iter().any(|q| {
            let by = |i: usize| (q.prop.at[i] - p.prop.at[i]).abs() < 0.001;
            q.level == p.level && q.name == p.name && by(0) && by(1)
        })
    }
}

/// The floor of a storey outside its rooms, in square metres.
fn open_floor(plan: &Plan) -> f32 {
    let area = |r| size(r).into_iter().product::<f32>();
    area(plan.house) - plan.rooms.iter().map(|r| area(r.floor)).sum::<f32>()
}

/// Whether there is more than a passage outside the rooms of this storey.
pub(super) fn is_hall(plan: &Plan) -> bool {
    open_floor(plan) >= PASSAGE
}

/// Way past a group, in metres. A door is 0.9 m wide at least.
const WAY: f32 = 1.;
/// Free floor in front of a door in a hall.
const DOORSTEP: f32 = 1.2;
/// The lining of a wall ends 0.15 m from its line.
const LINED: f32 = 0.17;
/// Space on both sides of a group on its wall.
const BESIDE: f32 = 0.15;
/// Groups are centred between obstacles up to this far away.
const LOOK: f32 = 3.;
const STEP: f32 = 0.5;
/// Between two plants.
const APART: f32 = 5.;
/// Square metres from which on a hall has space for a piano.
const LARGE: f32 = 180.;
/// A smaller hall is only a passage.
const PASSAGE: f32 = 10.;
/// Bare floor up to this wide is a way through, not a gap in the furniture.
const BARE: f32 = 4.;
/// Groups on one floor besides the first.
const MORE: usize = 5;
/// A chandelier in a hall lights the floor up to here.
const POOL: f32 = 4.;
/// Square metres of dark floor which are worth another chandelier.
const DARK: f32 = 12.;
/// The same in a passage, where nothing else gives light. It is up to so wide.
const DARK_PASSAGE: f32 = 4.;
const NARROW: f32 = 3.2;
const LAMPS: usize = 9;
/// Farther from its nearest chandelier a hall is dark, whatever its other
/// lamps do.
const FAR: f32 = 6.;
/// The lamp under a chandelier of a hall washes the ceiling and the walls as
/// well as the floor: its power on the ground floor and on those above, which
/// have a storey below as well, and its reach.
const WASH_POWER: [f32; 2] = [20_400., 18_750.];
const WASH_REACH: f32 = 13.;
/// Its height over the ground floor, halfway between a table and the ceiling.
/// On the storeys above it keeps the height of its set, 2.2 m at most.
const WASH_HIGH: f32 = 2.05;
/// From a chandelier to a wall and to the stairs.
const CLEAR: f32 = 1.2;
/// From a chandelier to a sculpture of up to 2.9 m.
const HEAD: f32 = 2.2;

/// What a lamp of a set gives in a hall on `level`.
fn wash(mut lamp: Glow, level: usize) -> Glow {
    // A table lamp is no light for a hall.
    if lamp.range <= POOL {
        return lamp;
    }
    lamp.range = WASH_REACH;
    lamp.power = WASH_POWER[level.min(1)];
    if level == 0 {
        lamp.at[2] = lamp.at[2].min(WASH_HIGH);
    }
    lamp
}

fn grown(r: Rect, by: f32) -> Rect {
    Rect {
        min: r.min.map(|v| v - by),
        max: r.max.map(|v| v + by),
    }
}

fn holds(r: Rect, q: Rect) -> bool {
    (0..2).all(|i| r.min[i] <= q.min[i] && q.max[i] <= r.max[i])
}

fn meets(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

fn joined(a: Rect, b: Rect) -> Rect {
    Rect {
        min: std::array::from_fn(|i| a.min[i].min(b.min[i])),
        max: std::array::from_fn(|i| a.max[i].max(b.max[i])),
    }
}

fn size(r: Rect) -> [f32; 2] {
    std::array::from_fn(|i| r.max[i] - r.min[i])
}

/// One storey while its hall fills up.
struct Floor<'a> {
    plan: &'a Plan,
    space: Space,
    panes: Vec<Rect>,
    solid: Vec<Rect>,
    /// Floor in front of the doors. Nothing stands there, but it may be part
    /// of the way past a group.
    doors: Vec<Rect>,
    plants: Vec<Rect>,
    /// Boxes under the ceiling which no lamp may hang in.
    rails: Vec<Rect>,
    /// Middles of the groups which stand there.
    groups: Vec<[f32; 2]>,
}

impl<'a> Floor<'a> {
    fn new(plans: &'a [Plan], level: usize, shell: &Bare) -> Self {
        let plan = &plans[level];
        let mine = |all: &[(usize, Rect)]| -> Vec<Rect> {
            let here = all.iter().filter(|p| p.0 == level);
            here.map(|p| p.1).collect()
        };
        let inner = grown(plan.house, -LINED);
        let mut solid: Vec<_> = plan.rooms.iter().map(|r| grown(r.floor, LINED)).collect();
        let stone = mine(&shell.proud).into_iter();
        let covered: Vec<Rect> = solid.clone();
        solid.extend(stone.filter(|&r| meets(r, inner) && !covered.iter().any(|&q| holds(q, r))));
        let doors = plan.doors.iter().map(|d| {
            let deep = joined(reef::approach(d), hall::approach(d.span, DOORSTEP));
            grown(deep, 0.05)
        });
        if plans.len() > 1 {
            solid.push(LANDING);
        }
        solid.extend(mine(&shell.stairs));
        if level == 0 {
            solid.extend(hall::inside_door(plan));
        }
        let ceiling = shell.ceilings.get(level).copied().unwrap_or(3.36);
        Self {
            plan,
            space: Space {
                half: [0.; 2],
                glass: 0.,
                high: ceiling - furnish::SURFACE,
            },
            panes: mine(&shell.panes),
            solid,
            doors: doors.collect(),
            plants: Vec::new(),
            rails: mine(&shell.rails),
            groups: Vec::new(),
        }
    }

    /// Nothing to walk into.
    fn clear(&self, r: Rect) -> bool {
        holds(grown(self.plan.house, -LINED), r) && !self.solid.iter().any(|&q| meets(q, r))
    }

    /// Clear, and not in front of a door.
    fn free(&self, r: Rect) -> bool {
        self.clear(r) && !self.doors.iter().any(|&d| meets(d, r))
    }

    /// Whether a place is outside every room and so far from every wall.
    fn is_open(&self, q: [f32; 2], by: f32) -> bool {
        let r = Rect { min: q, max: q };
        let mut rooms = self.plan.rooms.iter();
        holds(grown(self.plan.house, -by), r) && !rooms.any(|p| meets(grown(p.floor, by), r))
    }

    /// Whether there are walls close by on two sides.
    fn is_passage(&self, q: [f32; 2]) -> bool {
        let steps = |axis: usize, by: f32| {
            let at = |n: usize| {
                let mut at = q;
                at[axis] += by * n as f32;
                at
            };
            let most = (NARROW / STEP) as usize + 1;
            (1..=most).take_while(|&n| self.is_open(at(n), 0.)).count()
        };
        [0, 1]
            .iter()
            .any(|&axis| (steps(axis, STEP) + steps(axis, -STEP)) as f32 * STEP < NARROW)
    }

    /// Whether a lamp at one place lights the other: it is no farther away than
    /// `reach`, and no room stands between them. A wall is no shade in the
    /// game, but the light behind it leaves the walls of a passage dark.
    fn lights(&self, from: [f32; 2], to: [f32; 2], reach: f32) -> bool {
        let way = [to[0] - from[0], to[1] - from[1]];
        let blocks = |r: Rect| {
            let mut part = [0.0_f32, 1.];
            for i in 0..2 {
                if way[i].abs() < 1e-3 {
                    if from[i] <= r.min[i] || r.max[i] <= from[i] {
                        return false;
                    }
                    continue;
                }
                let ends = [r.min[i], r.max[i]].map(|v| (v - from[i]) / way[i]);
                part[0] = part[0].max(ends[0].min(ends[1]));
                part[1] = part[1].min(ends[0].max(ends[1]));
            }
            part[0] < part[1]
        };
        way.iter().all(|v| v.abs() < reach)
            && way[0].hypot(way[1]) < reach
            && !self.plan.rooms.iter().any(|r| blocks(r.floor))
    }

    /// The floor of the halls and passages, one place for every `STEP`.
    fn open_points(&self) -> Vec<[f32; 2]> {
        let house = self.plan.house;
        let n = size(house).map(|v| (v / STEP) as usize);
        let all = (0..=n[0]).flat_map(|i| (0..=n[1]).map(move |j| [i, j]));
        let all = all.map(|c| [0, 1].map(|a| house.min[a] + c[a] as f32 * STEP));
        all.filter(|&q| self.is_open(q, LINED)).collect()
    }

    /// Clear floor past each side, low and high along both axes.
    fn gaps(&self, r: Rect, most: f32) -> [[f32; 2]; 2] {
        const FINE: f32 = 0.25;
        std::array::from_fn(|axis| {
            std::array::from_fn(|end| {
                let mut gap = 0.;
                while gap < most {
                    let mut strip = r;
                    if end == 0 {
                        strip.max[axis] = r.min[axis] - gap;
                        strip.min[axis] = strip.max[axis] - FINE;
                    } else {
                        strip.min[axis] = r.max[axis] + gap;
                        strip.max[axis] = strip.min[axis] + FINE;
                    }
                    if !self.clear(strip) {
                        break;
                    }
                    gap += FINE;
                }
                gap
            })
        })
    }

    /// Where a visitor looks first: in line with the front door, two thirds
    /// of the way back.
    fn aim(&self) -> [f32; 2] {
        let house = self.plan.house;
        let mut doors = self.plan.doors.iter();
        let front = doors.find(|d| matches!(d.entrance, Entrance::Front(_)));
        [
            front.map_or(house.center()[0], |d| d.span.center()[0]),
            house.min[1] + (house.max[1] - house.min[1]) * 2. / 3.,
        ]
    }

    /// The widest square of bare floor beyond the ones in `skip`. Of several
    /// about as wide it is the one furthest from the groups which are there,
    /// so that they spread over both sides of a hall.
    fn bare(&self, skip: &[Rect]) -> Option<Rect> {
        /// Metres of width which 1 m further away is worth.
        const AWAY: f32 = 0.1;
        const FINE: f32 = 0.25;
        let inner = grown(self.plan.house, -LINED);
        let [w, d] = size(inner).map(|v| (v / FINE) as usize);
        let at = |i: usize, j: usize| {
            [
                inner.min[0] + i as f32 * FINE,
                inner.min[1] + j as f32 * FINE,
            ]
        };
        let mut wide = vec![0u16; (w + 1) * (d + 1)];
        let mut best = (0., 0, 0, 0);
        for j in 1..=d {
            for i in 1..=w {
                let cell = Rect::between(at(i - 1, j - 1), at(i, j));
                let all = self.solid.iter().chain(skip);
                if all.into_iter().any(|&q| meets(q, cell)) {
                    continue;
                }
                let before = [(i - 1, j), (i, j - 1), (i - 1, j - 1)];
                let least = before.map(|(i, j)| wide[j * (w + 1) + i]);
                let n = least.into_iter().min().unwrap_or(0) + 1;
                wide[j * (w + 1) + i] = n;
                let half = f32::from(n) * 0.5;
                let mid = [i, j].map(|v| v as f32 - half);
                let mid: [f32; 2] = std::array::from_fn(|a| inner.min[a] + mid[a] * FINE);
                let near = self.groups.iter();
                let near = near.map(|g| (g[0] - mid[0]).hypot(g[1] - mid[1]));
                let score = f32::from(n) * FINE + AWAY * near.fold(20., f32::min);
                if score > best.0 + 0.001 {
                    best = (score, n, i, j);
                }
            }
        }
        let (_, n, i, j) = best;
        let n = usize::from(n);
        (n as f32 * FINE > BARE).then(|| Rect::between(at(i - n, j - n), at(i, j)))
    }

    /// Places in the open for a group which covers `own` about its middle, as
    /// close to `aim` as the ways past it allow.
    fn open(&self, kind: Kind, own: Rect, aim: [f32; 2]) -> Option<(Frame, Rect)> {
        let house = self.plan.house;
        let step = if kind == Kind::Plant { 0.25 } else { STEP };
        let count = size(house).map(|v| (v / step) as usize);
        let turns: &[Edge] = match kind {
            // The same from every side, or made to be seen from the door.
            Kind::Plant | Kind::Figure => &[Edge::Rear],
            Kind::Lounge | Kind::Statue | Kind::Chairs => &[Edge::Rear, Edge::Left],
            _ => &[Edge::Rear, Edge::Front, Edge::Left, Edge::Right],
        };
        let mut best: Option<(f32, Frame, Rect)> = None;
        for (turn, &edge) in turns.iter().enumerate() {
            for i in 0..=count[0] {
                for j in 0..=count[1] {
                    let at = [
                        house.min[0] + i as f32 * step,
                        house.min[1] + j as f32 * step,
                    ];
                    let frame = Frame::about(at, edge);
                    let area = Rect::between(frame.out(own.min), frame.out(own.max));
                    let mid = area.center();
                    let away = (mid[0] - aim[0]).hypot(mid[1] - aim[1]);
                    let score = if kind == Kind::Plant {
                        // In a corner, with a way past its open sides.
                        let near = |q: &Rect| {
                            let [x, y] = q.center();
                            (mid[0] - x).hypot(mid[1] - y) < APART
                        };
                        if !self.free(area) || self.plants.iter().any(near) {
                            continue;
                        }
                        let gaps = self.gaps(area, WAY);
                        let tight = gaps.map(|g| g[0].min(g[1]));
                        let wide = gaps.map(|g| g[0].max(g[1]));
                        if tight.iter().any(|&g| g > 0.3) || wide.iter().any(|&g| g < WAY) {
                            continue;
                        }
                        away * 0.05 - tight[0] - tight[1]
                    } else {
                        let ring = grown(area, WAY);
                        if !self.free(area) || !self.clear(ring) {
                            continue;
                        }
                        let gaps = self.gaps(ring, LOOK);
                        let uneven = |g: [f32; 2]| (g[0] - g[1]).abs();
                        let even = uneven(gaps[0]) + uneven(gaps[1]);
                        -away - even * 0.2 - turn as f32 * 0.4
                    };
                    if best.as_ref().is_none_or(|b| score > b.0 + 0.001) {
                        best = Some((score, frame, area));
                    }
                }
            }
        }
        best.map(|(_, frame, area)| (frame, area))
    }

    /// Where a chandelier lights the most of the hall which has no lamp yet.
    /// One of the `spots` is better if it lights nearly as much. `own` is the
    /// chandelier seen from above, around its middle. A `narrow` one goes into
    /// a passage.
    fn dark(
        &self,
        own: Rect,
        narrow: bool,
        lit: &[[f32; 2]],
        spots: &[[f32; 2]],
        tall: &[[f32; 2]],
        stairs: Option<Rect>,
    ) -> Option<[f32; 2]> {
        let house = self.plan.house;
        let hall = |q: [f32; 2], by: f32| self.is_open(q, by);
        let near = |a: [f32; 2], b: [f32; 2]| self.lights(a, b, POOL);
        let all = self.open_points();
        let unlit = all.iter().filter(|&&q| !lit.iter().any(|&l| near(l, q)));
        let unlit: Vec<_> = unlit.copied().collect();
        let mut best: Option<(usize, [f32; 2])> = None;
        // A passage may be too narrow for the usual space around it.
        for by in if narrow { [0.6, 0.3] } else { [CLEAR, 0.6] } {
            let free = |q: [f32; 2]| {
                let [x, y] = q;
                let hung = Rect::between(
                    [x + own.min[0], y + own.min[1]],
                    [x + own.max[0], y + own.max[1]],
                );
                hall(q, by)
                    && (!narrow || self.is_passage(q))
                    && !self.rails.iter().any(|&r| meets(r, hung))
                    && !stairs.is_some_and(|s| meets(grown(s, by), Rect { min: q, max: q }))
                    && tall.iter().all(|t| (t[0] - q[0]).hypot(t[1] - q[1]) > HEAD)
            };
            // They come from low X to high X, and a large hall has thousands.
            let gain = |q: [f32; 2]| {
                let [from, to] = [-POOL - STEP, POOL + STEP].map(|by| {
                    let before = |p: &[f32; 2]| p[0] < q[0] + by;
                    unlit.partition_point(before)
                });
                unlit[from..to].iter().filter(|&&p| near(p, q)).count()
            };
            // A lamp in line with a wall which begins beside it leaves that
            // wall dark. 1 is right in line, 0 a metre away.
            let along = |q: [f32; 2]| -> f32 {
                let near = self.plan.rooms.iter().map(|r| r.floor);
                let near = near.filter(|&r| holds(grown(r, POOL), Rect { min: q, max: q }));
                let faces = near.flat_map(|r| [0, 1].map(|a| [(a, r.min[a]), (a, r.max[a])]));
                let off = faces.flatten().map(|(a, v)| (q[a] - v).abs());
                (1. - off.fold(1., f32::min)).max(0.)
            };
            // In square metres. In line with the others the chandeliers make
            // an even pattern, and two close together look like a mistake.
            let mid = house.center();
            let worth = |g: usize, q: [f32; 2]| -> f32 {
                let to = |a: usize| {
                    let lines = lit.iter().map(|l| l[a]).chain([mid[a]]);
                    lines.map(|l| (l - q[a]).abs()).fold(9., f32::min)
                };
                let next = lit.iter().map(|&l| (l[0] - q[0]).hypot(l[1] - q[1]));
                let close = (POOL + 1. - next.fold(9., f32::min)).max(0.);
                g as f32 * STEP * STEP - 3. * (to(0) + to(1)) - 8. * close - 8. * along(q)
            };
            let gains = all.iter().filter(|&&q| free(q)).map(|&q| (gain(q), q));
            best = gains
                .filter(|g| g.0 > 0)
                .max_by(|a, b| worth(a.0, a.1).total_cmp(&worth(b.0, b.1)));
            for &q in spots.iter().filter(|&&q| free(q)) {
                let gain = gain(q);
                if best.is_some_and(|b| gain * 3 > b.0 * 2) {
                    best = Some((gain, q));
                    break;
                }
            }
            if best.is_some() {
                break;
            }
        }
        let least = match lit.is_empty() {
            true => 0.,
            false if narrow => DARK_PASSAGE,
            false => DARK,
        };
        best.filter(|b| b.0 as f32 * STEP * STEP > least)
            .map(|b| b.1)
    }

    /// Places against a closed wall near `aim`, for a group with its origin at
    /// the foot of that wall.
    fn against(&self, own: Rect, aim: [f32; 2]) -> Option<(Frame, Rect)> {
        let mut best: Option<(f32, Frame, Rect)> = None;
        for w in &self.plan.walls {
            let along = usize::from(w.axis == Axis::Y);
            for edge in match w.axis {
                Axis::X => [Edge::Rear, Edge::Front],
                Axis::Y => [Edge::Right, Edge::Left],
            } {
                let half = own.max[0].max(-own.min[0]) + BESIDE;
                let [lo, hi] = [w.low + LINED + half, w.high - LINED - half];
                let n = ((hi - lo) / 0.25).floor();
                if n < 0. {
                    continue;
                }
                for i in 0..=n as usize {
                    let mut at = [w.at; 2];
                    at[along] = lo + i as f32 * 0.25 + (hi - lo - n * 0.25) * 0.5;
                    let frame = Frame::about(at, edge);
                    let area = Rect::between(
                        frame.out([-half, own.min[1]]),
                        frame.out([half, -LINED - 0.005]),
                    );
                    let front = Rect::between(
                        frame.out([-half, own.min[1] - WAY]),
                        frame.out([half, -LINED - 0.005]),
                    );
                    let wall = Rect::between(frame.out([-half, -0.35]), frame.out([half, 0.35]));
                    let glass = self.panes.iter().any(|&p| meets(p, wall));
                    // The glass of the next wall may reach up to the corner.
                    let glass = glass || self.panes.iter().any(|&p| meets(before(p), area));
                    if glass || !self.free(area) || !self.clear(front) {
                        continue;
                    }
                    let mid = area.center();
                    let away = (mid[0] - aim[0]).hypot(mid[1] - aim[1]);
                    let off = (at[along] - (w.low + w.high) * 0.5).abs();
                    let score = -away * 0.1 - off * 0.3;
                    if best.as_ref().is_none_or(|b| score > b.0 + 0.001) {
                        best = Some((score, frame, area));
                    }
                }
            }
        }
        best.map(|(_, frame, area)| (frame, area))
    }
}

/// The floor on both sides of a pane which stays empty.
fn before(pane: Rect) -> Rect {
    let mut r = pane;
    let thin = usize::from(size(pane)[1] < size(pane)[0]);
    r.min[thin] = pane.center()[thin] - BEFORE_GLASS;
    r.max[thin] = pane.center()[thin] + BEFORE_GLASS;
    r
}

/// The floor which a group covers, from its own origin.
pub(super) fn footprint(set: &Set, space: Space) -> Rect {
    let on_floor = |p: &&Part| p.stands() || p.pose == Pose::Rug;
    // Art on its own takes the floor in front of it.
    let alone = set.parts.len() == 1;
    let parts = set.parts.iter().filter(|p| alone || on_floor(p));
    let all = parts.map(|p| lay(p, space, false, 0.).body.reach());
    all.reduce(joined).unwrap_or(Rect {
        min: [0.; 2],
        max: [0.; 2],
    })
}

/// The rug inside the front door, about a point of the ground floor.
pub(super) fn entry(rooms: &Rooms, at: [f32; 2]) -> Vec<Extra> {
    let of = &rooms.interior;
    let set = sets::hall(Kind::Entry, of.style.unwrap_or(of.house));
    let frame = Frame::about(at, Edge::Rear);
    let space = Space {
        half: [0.; 2],
        glass: 0.,
        high: 0.,
    };
    let items = set.parts.iter().map(|p| {
        let item = Item::new(p, &lay(p, space, false, 0.), &frame);
        item.piece(0, paint::hall(rooms)).prop
    });
    items.collect()
}

/// The plant on both sides of the front door.
pub(super) fn terrace(rooms: &Rooms) -> &'static Model {
    let of = &rooms.interior;
    let set = sets::hall(Kind::Plant, of.style.unwrap_or(of.house));
    set.parts[0].model
}

/// Let the chandeliers come first which bring light to every part of the
/// halls, and as few of them as do.
fn sort_lights(lights: &mut [Suite], floor: &Floor, level: usize) {
    let mut dark = floor.open_points();
    let near = |s: &Suite, q: &[f32; 2]| {
        let mut lamps = s.lamps.iter();
        lamps.any(|l| floor.lights([l.at[0], l.at[1]], *q, FAR))
    };
    for s in lights.iter_mut() {
        s.rank = if level == 0 { 1 } else { 2 };
    }
    loop {
        let rest = lights.iter_mut().filter(|s| s.rank > 0);
        let gain = rest.filter_map(|s| {
            let area = dark.iter().filter(|q| near(s, q)).count() as f32 * STEP * STEP;
            let narrow = floor.is_passage(s.area.center());
            (area > if narrow { DARK_PASSAGE } else { DARK }).then_some((area, s))
        });
        // The first of equals.
        let Some((_, s)) = gain.reduce(|a, b| if b.0 > a.0 { b } else { a }) else {
            return;
        };
        s.rank = 0;
        dark.retain(|q| !near(s, q));
    }
}

/// A lamp under the ceiling, a group of its own.
fn hung_alone(set: &'static Set, level: usize, at: [f32; 2], space: Space) -> Suite {
    let frame = Frame::about(at, Edge::Rear);
    let parts = set.parts.iter();
    let lamps = set.lamps.iter();
    Suite {
        level,
        kind: Kind::Light,
        rank: 0,
        instead: false,
        items: parts
            .map(|p| Item::new(p, &lay(p, space, false, 0.), &frame))
            .collect(),
        lamps: lamps
            .map(|l| wash(l.lit(set, space, &frame), level))
            .collect(),
        area: Rect { min: at, max: at },
    }
}

/// Two lamps for the middle of every room, a chandelier for one without any
/// furniture and a spot for one whose own lamp has no place.
pub(super) fn bare(
    plans: &[Plan],
    interior: &Interior,
    shell: &Bare,
) -> Vec<(usize, usize, [Suite; 2])> {
    let mut out = Vec::new();
    for (level, plan) in plans.iter().enumerate() {
        let space = Floor::new(plans, level, shell).space;
        for (i, room) in plan.rooms.iter().enumerate() {
            let (at, style) = (room.floor.center(), interior.style_of(level, i));
            let both = [sets::hall(Kind::Light, style), sets::spot(style)];
            out.push((level, i, both.map(|set| hung_alone(set, level, at, space))));
        }
    }
    out
}

/// Everything the halls of a house have a place for, however much of it the
/// house can carry.
pub(super) fn furnish(
    plans: &[Plan],
    interior: &Interior,
    shell: &Bare,
    fitted: &[Fitted],
    hung: &mut Hung,
) -> Vec<Suite> {
    let style = interior.style.unwrap_or(interior.house);
    let mut out: Vec<Suite> = Vec::new();
    let mut piano = fitted.iter().any(|f| f.has("prop_am_piano_01a"));
    for (level, plan) in plans.iter().enumerate() {
        let hall = open_floor(plan);
        let mut floor = Floor::new(plans, level, shell);
        let stairs = (plans.len() > 1).then_some(LANDING);
        let middle = floor.aim();
        let front = plan.doors.iter().map(|d| (d.entrance, d.span));
        let mut front = front.filter(|d| matches!(d.0, Entrance::Front(_)));
        let front = front.next().map(|(_, s)| [s.center()[0], s.at]);
        let mut lit: Vec<[f32; 2]> = Vec::new();
        // Groups without a chandelier of their own, and sculptures which reach
        // too high for one.
        let mut spots: Vec<[f32; 2]> = Vec::new();
        let mut tall: Vec<[f32; 2]> = Vec::new();
        let mut lights: Vec<Suite> = Vec::new();
        let mut add = |kind, rank, instead, frame: Frame, area, high: Space| {
            let set = sets::hall(kind, style);
            let laid = |p| Item::new(p, &lay(p, high, false, 0.), &frame);
            let items = set.parts.iter().map(|p| {
                if !p.gallery {
                    return laid(p);
                }
                let mut all: Vec<Item> = vec![laid(p)];
                all.extend(sets::GALLERY.iter().map(laid));
                let best = hung.choose(all.iter()).cloned();
                best.unwrap_or_else(|| laid(p))
            });
            let (over, items): (Vec<_>, Vec<_>) =
                items.partition(|p: &Item| p.part.pose == Pose::Ceiling);
            let lamps = set.lamps.iter();
            let lamps = lamps.map(|l| wash(l.lit(set, high, &frame), level));
            // A table lamp is no light for a hall.
            let (wide, lamps): (Vec<_>, Vec<_>) = lamps.partition(|l| l.range > POOL);
            let lit: Vec<_> = wide.iter().map(|l| [l.at[0], l.at[1]]).collect();
            let group = |kind, items, lamps, area| Suite {
                level,
                kind,
                rank,
                instead,
                items,
                lamps,
                area,
            };
            if kind != Kind::Light {
                out.push(group(kind, items, lamps, area));
            }
            // The smaller group is under the same chandelier.
            if let Some(&at) = lit.first().filter(|_| !instead) {
                lights.push(group(Kind::Light, over, wide, Rect { min: at, max: at }));
            }
            lit
        };
        let mut put =
            |floor: &mut Floor, kinds: &[Kind], rank: u8, aim: [f32; 2], on: Option<Rect>| {
                kinds.iter().find_map(|&kind| {
                    let own = footprint(sets::hall(kind, style), floor.space);
                    let (frame, area) = match kind {
                        Kind::Console | Kind::Art => floor.against(own, aim)?,
                        _ => floor.open(kind, own, aim)?,
                    };
                    // Somewhere else it leaves this floor as bare as before.
                    if on.is_some_and(|r| !meets(area, grown(r, -1.))) {
                        return None;
                    }
                    floor.solid.push(area);
                    match kind {
                        Kind::Plant => floor.plants.push(area),
                        Kind::Console | Kind::Art => {}
                        _ => floor.groups.push(area.center()),
                    }
                    match kind {
                        Kind::Statue | Kind::Figure => tall.push(area.center()),
                        Kind::Piano => spots.push(area.center()),
                        _ => {}
                    }
                    lit.extend(add(kind, rank, false, frame, area, floor.space));
                    if kind == Kind::Grand {
                        let later = if level == 0 { 1 } else { 2 };
                        add(Kind::Ends, rank + later, false, frame, area, floor.space);
                    }
                    if kind == Kind::Lounge {
                        // Its chandelier and lamp hang at the same place.
                        let own = footprint(sets::hall(Kind::Chairs, style), floor.space);
                        let less = Rect::between(frame.out(own.min), frame.out(own.max));
                        if holds(area, less) {
                            add(Kind::Chairs, rank, true, frame, less, floor.space);
                        }
                    }
                    Some(kind)
                })
            };
        if is_hall(plan) {
            // The middle of every hall comes before its corners.
            put(
                &mut floor,
                &[Kind::Grand, Kind::Lounge, Kind::Chairs],
                0,
                middle,
                None,
            );
            put(&mut floor, &[Kind::Art], 0, middle, None);
            let at = front.map_or(middle, |[x, y]| [x, y + 2.]);
            put(&mut floor, &[Kind::Console], 1, at, None);
            let mut skip = Vec::new();
            let mut n = 0;
            while let Some(r) = floor.bare(&skip).filter(|_| n < MORE) {
                // Groups on a rug come before anything which stands alone.
                let mut kinds = vec![Kind::Lounge, Kind::Chairs];
                kinds.rotate_left((n + level) % 2);
                if hall > LARGE && !piano && n > 0 {
                    kinds.insert(0, Kind::Piano);
                }
                let alone = [Kind::Statue, Kind::Figure];
                if n > 1 {
                    kinds.splice(0..0, alone);
                } else {
                    kinds.extend(alone);
                }
                // One group beside the first is lost in a large hall at the
                // entrance, so the next there comes as early.
                let entrance = level == 0 && hall > LARGE;
                let rank = if entrance { n.max(1) } else { n + 1 };
                match put(&mut floor, &kinds, rank as u8, r.center(), Some(r)) {
                    Some(kind) => {
                        piano |= kind == Kind::Piano;
                        n += 1;
                    }
                    None => skip.push(r),
                }
            }
            let later = if level == 0 { 1 } else { 2 };
            put(&mut floor, &[Kind::Plant], later, middle, None);
        }
        // Over the rug inside the front door, then wherever it is dark.
        let over = front.filter(|_| level == 0).map(|[x, y]| [x, y + 2.85]);
        let over = over.filter(|&[x, y]| {
            let own = Rect::between([x - 0.9, y - 0.9], [x + 0.9, y + 0.9]);
            holds(plan.house, own) && !plan.rooms.iter().any(|r| meets(r.floor, own))
        });
        let high = floor.space;
        let mut hang = |at: [f32; 2]| {
            let area = Rect { min: at, max: at };
            add(
                Kind::Light,
                0,
                false,
                Frame::about(at, Edge::Rear),
                area,
                high,
            )
        };
        if let Some(at) = over {
            lit.extend(hang(at));
        }
        let own = footprint(sets::hall(Kind::Light, style), floor.space);
        for _ in 0..LAMPS {
            let Some(at) = floor.dark(own, false, &lit, &spots, &tall, stairs) else {
                break;
            };
            lit.extend(hang(at));
        }
        // Where not even that has a place, a spot in the ceiling has one.
        let small = footprint(sets::spot(style), floor.space);
        for _ in 0..LAMPS {
            let Some(at) = floor.dark(small, true, &lit, &[], &[], stairs) else {
                break;
            };
            lit.push(at);
            lights.push(hung_alone(sets::spot(style), level, at, high));
        }
        sort_lights(&mut lights, &floor, level);
        out.extend(lights);
    }
    out
}
