//! The complete outside of any drawn house: decks, floors, ceilings, a roof,
//! glass and stone on every outside wall, the base down to the ground, and
//! the garage. Everything comes from the plan, never from one house. No game
//! calls here.
use super::super::mansionplan::{
    Axis, Door, Entrance, Plan, Rect, Room, RoomKind, Span, edit::LANDING, reef,
};
use super::choice::{Exterior, Side, Style, Windows};
use super::fabric::{self, Skin, Solid};
use super::interior::Material;
use super::sheet::{self, Field, Look, Plate, Stone, Tile};
use super::site::Site;
use super::{
    Check, Extra, Sample, WALL_HEIGHT, cloth,
    drive::{self, Drive, Track},
    facade::{self, Front},
    kerb::Deck,
    mm3, panes, style, walls,
};

/// Top of the highest floor's ceiling over its own floor. The largest tank
/// and its lid need 3.396 m.
const CEILING: f32 = 3.505;
/// Finished floor over the deck.
const FLOOR: f32 = 0.018;
const GARAGE_FLOOR: f32 = 0.014;
const PATH_FLOOR: f32 = 0.010;
/// The garage ceiling stays under the ceiling and the eaves of the house.
const GARAGE_CEILING: f32 = 3.36;
/// Faces of the outside stone and of a marble pier, out from the wall line.
const OUTER: f32 = 0.155;
const PIER: f32 = 0.130;
/// Polished face inside, in front of a partition.
const INNER: f32 = 0.142;
/// Inner face of the partition which stops the player at an outside wall.
const GUARD: f32 = 0.150;
/// Largest scale of a wall guard.
const MOST_GUARD: f32 = 2.6;
/// The ceiling under an upper floor lies up to this high, so that the sheets
/// of the floor and the ceiling fill the white edge on their own. Panes and
/// stone are still clear at this height.
pub(super) const HIGHEST: f32 = 3.66;
/// Top of the partitions.
const TOP: f32 = 3.594;
/// Smallest opening worth a pane, and the longest run without a pier.
const LEAST_GLASS: f32 = 0.80;
const MOST_GLASS: f32 = 14.2;
/// Window of a room which wants privacy.
const SLIM: f32 = 1.30;
/// Wall beside a tank which stays closed, out from its front. Daylight there
/// mirrors in the tank glass and hides the fish (the fin of the control
/// house was 3.7 m deep for the same reason).
const TANK_SHADE: f32 = 3.5;
/// Half of the wall which stays closed where a tank looks out through the
/// door of its room. That daylight was a white patch over the fish
/// (HomeScout 20261222-000753-174).
const TANK_GLARE: f32 = 1.5;
/// A post narrower than this stands between two garage doors.
const POST: f32 = 1.20;
/// Half the depth of an inside wall with its stone.
const WALL_END: f32 = 0.16;
/// Width of a marble slab on edge, with a hair of space, and how far it
/// reaches in and out where nothing asks for more.
const FIN: f32 = 0.24;
const FIN_IN: f32 = 0.30;
const FIN_OUT: f32 = 0.30;
/// Covered terrace in front of the street and garden doors, which leaves a
/// marble portal room to stand out.
const DEEP: f32 = 1.80;
const DEEPEST: f32 = 2.9;
/// Stone narrower than this is made of slabs on edge.
const NARROW: f32 = 0.70;
/// A pier of two leaves: back of the outer one, out from the line of the wall,
/// and face of the inner one, in from it. A pane takes 0.06 on both sides of
/// that line. Farther apart they looked like two loose sheets (HomeScout
/// 20261222-030829-098).
const PIER_FACE: f32 = 0.064;
const PIER_BACK: f32 = 0.088;
/// How far the stone behind a timber pier may run out over the glass.
pub(super) const FLANK: f32 = 0.13;
/// The white sheet around the edge of a floor reaches this much farther out
/// than the stone, which lies in it with only its face showing.
/// The edge of the marble is rough and brown along one side (HomeScout
/// 20261222-051624-099).
const HEM: f32 = 0.034;
/// The lowest leaf of the stone looks out of the sheet by this much.
pub(super) const PROUD: f32 = 0.003;
/// Two sheets on top of each other may leave a joint of this width.
pub(super) const BAND_JOINT: f32 = 0.005;
/// Face of the posts between vehicle doors, out from the line of the wall.
const BAY: f32 = 0.19;
/// Space beside a post which only makes a doorway wider.
const SLIT: f32 = 0.18;
/// How far a leaf may run into the ground below the lowest floor.
const BURIED: f32 = 14.;
/// The base lies a hand's breadth behind the edge of its deck.
const BACK: f32 = 0.22;
/// Two solid parts which meet overlap by this. Where it is less than 1 cm the
/// model of the house gets a third box over the joint.
const JOIN: f32 = 0.012;
/// Half of what stops the player at least in a wall of a model. The box of a
/// leaf inside is only 6 mm thick, and nobody has run against one.
const CORE: f32 = 0.05;
/// The same for a leaf which stands alone, with the 5 mm of `behind` at the far
/// side and some to spare.
const THICK: f32 = 0.11;
/// What carries at least under the ground floor of a model. Nothing solid lies
/// under its plate around the garage, which can be 5 cm thin, and a car stands
/// on it.
const FOOTING: f32 = 0.12;
/// Thickness of the base as a part.
const SOLID_BASE: f32 = 0.25;
/// How far it runs at least below the lowest ground of the plot.
const UNDERGROUND: f32 = 0.25;

/// The stone of one house style.
#[derive(Clone, Copy)]
struct Palette {
    wall: Stone,
    floor: Stone,
    ceiling: Stone,
    roof: Stone,
    base: Stone,
    inside: Stone,
    /// Beside the doors.
    trim: Stone,
    pier: Pier,
    /// The doors of the garage.
    bay: Stone,
}

/// What stands between the windows.
#[derive(Clone, Copy, PartialEq)]
enum Pier {
    /// A leaf outside and one inside, with the glass between them.
    Leaves(Stone),
    /// A slab of white veined marble with a leaf behind it.
    Marble,
    /// One slender white post.
    Post,
}

fn palette(style: Style) -> Palette {
    use Stone::{Grey, Pale, Plaster, Timber, Walnut};
    // The rooms count on this floor too.
    let floor = style.ground().stone();
    let of = |wall, roof, base, inside, trim, pier, bay| Palette {
        wall,
        floor,
        ceiling: Plaster,
        roof,
        base,
        inside,
        trim,
        pier,
        bay,
    };
    let leaves = Pier::Leaves;
    // Base, roof edge and piers are what the street sees of a style.
    match style {
        Style::WarmModern => {
            // The walnut is nearly black in the sun.
            of(Pale, Pale, Pale, Pale, Walnut, leaves(Timber), Timber)
        }
        Style::LightMarble => of(Pale, Pale, Pale, Pale, Pale, Pier::Marble, Plaster),
        Style::DarkClub => of(Grey, Walnut, Grey, Grey, Walnut, leaves(Walnut), Plaster),
        Style::Classic => of(Grey, Pale, Grey, Pale, Walnut, Pier::Post, Plaster),
    }
}

/// Heights of one storey over the street floor.
#[derive(Clone, Copy, Debug)]
struct Storey {
    floor: f32,
    ceiling: f32,
    /// Hidden below the floor and above the ceiling, for pieces which are
    /// taller than the room.
    low: f32,
    high: f32,
}

impl Storey {
    fn level(&self) -> usize {
        (self.floor / WALL_HEIGHT) as usize
    }

    /// A wall as a part. It reaches into the decks under and over it.
    fn clear(&self) -> Range {
        [self.floor - 0.03, self.ceiling + 0.05]
    }
}

/// One outside wall of the house or the garage.
#[derive(Clone, Copy, Debug)]
struct Wall {
    side: Side,
    /// 0 along X, 1 along Y.
    along: usize,
    at: f32,
    lo: f32,
    hi: f32,
}

/// Height of the roof stone over a ceiling, so that their edges meet and
/// neither comes out through the face of the other. At 0.06 more the sky
/// showed between them (HomeScout 20261222-011037-193).
fn lid_over(ceiling: f32, below: &Plate, roof: &Plate, look: Palette) -> f32 {
    ceiling + look.ceiling.deep() * below.k + look.roof.deep() * roof.k - 0.01
}

fn walls_of(r: Rect) -> [Wall; 4] {
    Side::ALL.map(|side| {
        let (along, at) = match side {
            Side::Street => (0, r.min[1]),
            Side::Garden => (0, r.max[1]),
            Side::Left => (1, r.min[0]),
            Side::Right => (1, r.max[0]),
        };
        Wall {
            side,
            along,
            at,
            lo: r.min[along],
            hi: r.max[along],
        }
    })
}

impl Wall {
    /// Direction out of the building along the wall's normal.
    fn out(&self) -> f32 {
        if matches!(self.side, Side::Street | Side::Left) {
            -1.
        } else {
            1.
        }
    }

    /// Whether a room ends at this wall.
    fn touches(&self, r: Rect) -> bool {
        let line = if self.out() < 0. { r.min } else { r.max };
        (line[1 - self.along] - self.at).abs() < 0.01
    }

    /// The same line seen from its other side.
    fn behind(self) -> Self {
        let side = match self.side {
            Side::Street => Side::Garden,
            Side::Garden => Side::Street,
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
        Self { side, ..self }
    }

    fn yaw(&self, outward: bool) -> f32 {
        let y = match self.side {
            Side::Right => 0.,
            Side::Garden => 90.,
            Side::Left => 180.,
            Side::Street => 270.,
        };
        if outward { y } else { (y + 180.) % 360. }
    }

    /// `out` metres outside the wall line.
    fn point(&self, along: f32, out: f32, z: f32) -> [f32; 3] {
        let across = self.at + self.out() * out;
        if self.along == 0 {
            [along, across, z]
        } else {
            [across, along, z]
        }
    }

    fn holds(&self, d: &Door) -> bool {
        usize::from(d.span.axis == Axis::Y) == self.along
            && (d.span.at - self.at).abs() < 0.01
            && d.span.low < self.hi
            && d.span.high > self.lo
    }

    /// Does this wall own the pier at a corner? Two of the four do.
    fn owns_corners(&self) -> bool {
        self.along == 0
    }
}

type Range = [f32; 2];

/// The walls between rooms and halls. A run of the drawing may continue into
/// the garage in one line.
fn inner_walls(plan: &Plan) -> Vec<Span> {
    let h = plan.house;
    plan.walls
        .iter()
        .filter_map(|w| {
            let i = usize::from(w.axis == Axis::Y);
            let (low, high) = (w.low.max(h.min[i]), w.high.min(h.max[i]));
            (w.at > h.min[1 - i] + 0.05 && w.at < h.max[1 - i] - 0.05 && high - low > 0.05)
                .then(|| Span::new(w.axis, w.at, low, high))
        })
        .collect()
}

fn merged(mut spans: Vec<Range>) -> Vec<Range> {
    spans.retain(|s| s[1] - s[0] > 0.001);
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<Range> = Vec::new();
    for [a, b] in spans {
        match out.last_mut() {
            Some(last) if a <= last[1] + 0.005 => last[1] = last[1].max(b),
            _ => out.push([a, b]),
        }
    }
    out
}

/// What is left of a range outside the given ones.
pub(super) fn without([lo, hi]: Range, spans: &[Range]) -> Vec<Range> {
    let mut start = lo;
    let mut out = Vec::new();
    for [a, b] in merged(spans.to_vec()) {
        if a > start {
            out.push([start, a.min(hi)]);
        }
        start = start.max(b);
    }
    if hi > start {
        out.push([start, hi]);
    }
    out.retain(|s| s[1] - s[0] > 0.02);
    out
}

/// One storey of one outside wall, before any object is made.
#[derive(Clone, Debug, Default)]
struct Bays {
    glass: Vec<Range>,
    /// Middle of each broad marble pier.
    piers: Vec<f32>,
    /// Middle and outer end of each slab or block on edge beside a door.
    fins: Vec<[f32; 2]>,
    /// Line, outer end and half the thickness of each inside wall which runs
    /// out through the glass.
    runs: Vec<[f32; 3]>,
    /// Middle of each stretch beside a door which is too narrow for a guard
    /// along the wall, and how far one on edge may stand out there.
    posts: Vec<[f32; 2]>,
    /// Middle of each leaf in front of a post between two vehicle doors.
    faces: Vec<f32>,
    doors: Vec<Range>,
    /// How far a slab on edge stands out if nothing holds it.
    proud: f32,
    /// Interior walls which end at this wall.
    ends: Vec<f32>,
    /// Vehicles drive in through this wall.
    vehicles: bool,
    /// Narrow jambs beside its door.
    slim: bool,
}

/// Wall which has to stay closed behind a room, and the narrow window of a
/// private one. In metres along the wall. Whoever wants the most glass gets it
/// behind everything but a vault, the screen of a cinema and a tank which
/// really stands there. The furniture goes to the other walls.
fn shut(plan: &Plan, room: &Room, w: &Wall, want: Windows) -> Vec<Range> {
    let zone = [room.floor.min[w.along], room.floor.max[w.along]];
    let normal = 1 - w.along;
    let Some((axis, sign)) = room.inward(plan) else {
        return vec![zone];
    };
    let behind = axis == normal && sign == w.out();
    let slim = || {
        let mid = (zone[0] + zone[1]) * 0.5;
        vec![[zone[0], mid - SLIM * 0.5], [mid + SLIM * 0.5, zone[1]]]
    };
    match room.spec.kind {
        RoomKind::Vault => vec![zone],
        RoomKind::Cinema if behind => vec![zone],
        _ if want == Windows::Most => Vec::new(),
        RoomKind::Dining | RoomKind::Kitchen if behind => vec![zone],
        RoomKind::Aquarium => shade(plan, room, w).into_iter().collect(),
        RoomKind::Bathroom | RoomKind::Dressing | RoomKind::Cinema => slim(),
        _ => Vec::new(),
    }
}

/// Wall which an aquarium needs closed for its tank: all of the one behind it,
/// and as much of a side wall as would throw light on its glass.
fn shade(plan: &Plan, room: &Room, w: &Wall) -> Option<Range> {
    let zone = [room.floor.min[w.along], room.floor.max[w.along]];
    let (axis, sign) = room.inward(plan)?;
    if axis != w.along {
        return (sign == w.out()).then_some(zone);
    }
    let front = reef::display(plan, room).map_or(2., |d| d.tank.front());
    let deep = (front + TANK_SHADE).min(zone[1] - zone[0]);
    Some(if sign > 0. {
        [zone[1] - deep, zone[1]]
    } else {
        [zone[0], zone[0] + deep]
    })
}

/// The stretch of an outside wall which a wall tank mirrors through the open
/// door of its room.
fn glare(plan: &Plan, w: &Wall) -> Vec<Range> {
    let normal = 1 - w.along;
    let seen = |room: &Room| {
        let (axis, sign) = room.inward(plan)?;
        reef::display(plan, room)?;
        let door = plan
            .doors
            .iter()
            .find(|d| d.entrance == Entrance::Room(room.id))?;
        let x = door.span.center()[w.along];
        let other = |r: &&Room| r.floor.min[w.along] < x && x < r.floor.max[w.along];
        let between = |r: &Room| {
            let mid = r.floor.center()[normal];
            r.id != room.id && (mid - door.span.at) * (mid - w.at) < 0.
        };
        let open =
            axis == normal && sign == -w.out() && !plan.rooms.iter().filter(other).any(between);
        open.then_some([(x - TANK_GLARE).max(w.lo), (x + TANK_GLARE).min(w.hi)])
    };
    plan.rooms.iter().filter_map(seen).collect()
}

/// How far a slab on edge has to stand out where an inside wall ends. It is
/// buried in that wall up to the first doorway. None if it would have to
/// stand out farther than `reach`.
fn fin_out(plan: &Plan, w: &Wall, x: f32, size: Rhythm) -> Option<[f32; 2]> {
    let inside = |v: f32| (w.at - v) * w.out();
    let runs = inner_walls(plan);
    let run = runs
        .iter()
        .filter(|s| usize::from(s.axis == Axis::Y) != w.along && (s.at - x).abs() < 0.01);
    let ends = run.map(|s| [inside(s.low), inside(s.high)]);
    let wall = ends
        .filter(|e| e[0].min(e[1]) < 0.01)
        .map(|e| e[0].max(e[1]))
        .reduce(f32::max)?;
    let s = size.storey;
    let long = wall + FIN_OUT;
    // Walnut is the thickest leaf.
    let half =
        Stone::Walnut.deep() * lining(Stone::Walnut, [0., long], [0.; 2], s).first()?.k * 0.5;
    (FIN_OUT <= size.reach).then_some([FIN_OUT, half])
}

/// The fewest leaves over one side of a wall. Their excess goes where a deck
/// or the ground hides it.
fn lining(stone: Stone, along: Range, past: Range, s: Storey) -> Vec<Tile> {
    sheet::leaves(side_of(along, past, s), stone).unwrap_or_default()
}

fn side_of(along: Range, past: Range, s: Storey) -> Field {
    Field {
        along,
        up: [s.floor - 0.01, s.ceiling + 0.01],
        past: [past[0], past[1], s.floor - s.low, s.high - s.ceiling],
    }
}

/// Sizes for the bays of one storey.
#[derive(Clone, Copy)]
struct Rhythm {
    /// Width of a broad pier, which is also the depth of a slab on edge.
    pier: f32,
    /// How far a slab may stand out under the deck above.
    reach: f32,
    /// Thickness and depth of what stands on edge beside a door.
    jamb: [f32; 2],
    /// The same beside the door to the garage, which no deck covers.
    small: [f32; 2],
    storey: Storey,
}

/// Where one storey of a wall is glass, a pier, a door or closed stone.
fn bays(plan: &Plan, w: &Wall, want: Windows, closed: &[Range], size: Rhythm) -> Bays {
    let Rhythm { pier, small, .. } = size;
    // The door to the garage has narrow jambs, up to which the glass or the
    // stone runs on.
    let aside = plan
        .doors
        .iter()
        .any(|d| w.holds(d) && d.entrance == Entrance::HouseSide);
    let size = if aside {
        Rhythm {
            jamb: small,
            reach: size.reach.max(small[1] - FIN_IN),
            ..size
        }
    } else {
        size
    };
    let Rhythm { reach, jamb, .. } = size;
    let vehicles = plan
        .doors
        .iter()
        .any(|d| w.holds(d) && matches!(d.entrance, Entrance::Vehicle(_)));
    let mut doors: Vec<Range> = plan
        .doors
        .iter()
        .filter(|d| w.holds(d))
        .map(|d| [d.span.low, d.span.high])
        .collect();
    doors.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut ends: Vec<f32> = inner_walls(plan)
        .iter()
        .filter(|s| {
            usize::from(s.axis == Axis::Y) != w.along
                && s.at > w.lo + 0.05
                && s.at < w.hi - 0.05
                && ((s.low - w.at).abs() < 0.01 || (s.high - w.at).abs() < 0.01)
        })
        .map(|s| s.at)
        .collect();
    ends.sort_by(f32::total_cmp);
    ends.dedup();
    let slim: Vec<_> = ends.iter().map(|&x| fin_out(plan, w, x, size)).collect();
    let fin = |x: f32| {
        let i = ends.iter().position(|e| *e == x)?;
        slim[i]
    };
    let portal = jamb[1] - FIN_IN <= reach;
    let mut solid = closed.to_vec();
    if want == Windows::None {
        solid.push([w.lo, w.hi]);
    }
    for room in plan.rooms.iter().filter(|r| w.touches(r.floor)) {
        solid.extend(shut(plan, room, w, want));
    }
    solid.extend(glare(plan, w));
    if !portal && !vehicles {
        solid.extend(doors.iter().flat_map(|d| {
            let before = [(d[0] - pier).max(w.lo), d[0]];
            [before, [d[1], (d[1] + pier).min(w.hi)]]
        }));
    }
    // What a wall end of its own neighbour or a corner takes.
    let corner = if w.owns_corners() { pier - PIER } else { 0.09 };
    let mut halved = want != Windows::Some;
    loop {
        solid = merged(std::mem::take(&mut solid));
        let mut cuts = solid.clone();
        cuts.extend(&doors);
        let mut glass = Vec::new();
        let mut shut_now = Vec::new();
        for [a, b] in without([w.lo, w.hi], &cuts) {
            let mut stops = vec![a];
            stops.extend(
                ends.iter()
                    .copied()
                    .filter(|e| *e > a + 0.01 && *e < b - 0.01),
            );
            stops.push(b);
            for s in stops.windows(2) {
                let [from, to] = [s[0], s[1]];
                let inset = |x: f32, low: bool| {
                    if x == w.lo || x == w.hi {
                        corner
                    } else if doors.iter().any(|d| d[usize::from(low)] == x) {
                        if portal { jamb[0] } else { pier }
                    } else if let Some([_, half]) = fin(x) {
                        half - 0.012
                    } else if ends.contains(&x) {
                        // The pier hides the end of the wall behind it.
                        if solid.iter().any(|c| c.contains(&x)) {
                            WALL_END
                        } else {
                            pier * 0.5
                        }
                    } else {
                        0.
                    }
                };
                let bay = [from + inset(from, true), to - inset(to, false)];
                // Beside a slab on edge the sheet of the next bay runs on.
                let joined = [from, to]
                    .into_iter()
                    .any(|x| fin(x).is_some() && !solid.iter().any(|c| c.contains(&x)));
                let least = if joined { 0.10 } else { LEAST_GLASS };
                if bay[1] - bay[0] < least {
                    shut_now.push([from, to]);
                } else {
                    glass.push((bay, [from, to]));
                }
            }
        }
        if !shut_now.is_empty() {
            solid.extend(shut_now);
            continue;
        }
        if !halved {
            // Half of every wide opening, with stone on both sides of it.
            halved = true;
            for ([a, b], _) in &glass {
                let part = (b - a) * 0.25;
                if part > pier * 0.5 {
                    solid.push([*a, a + part]);
                    solid.push([b - part, *b]);
                }
            }
            continue;
        }
        let mut out = Bays::default();
        for (bay, stops) in glass {
            split(&mut out, bay, pier);
            for (x, stop, side) in [(bay[0], stops[0], -1.), (bay[1], stops[1], 1.)] {
                if let Some([reach, half]) = fin(stop) {
                    out.runs.push([stop, reach, half]);
                } else if !doors.iter().any(|d| d.contains(&stop)) {
                    // A closed stretch narrower than a pier has it in the
                    // middle.
                    let narrow = solid.iter().find(|c| {
                        (c[usize::from(side < 0.)] - x).abs() < WALL_END + 0.01
                            && c[1] - c[0] < pier
                    });
                    out.piers
                        .push(narrow.map_or(x + side * pier * 0.5, |c| (c[0] + c[1]) * 0.5));
                }
            }
        }
        out.doors = doors;
        out.ends = ends;
        out.vehicles = vehicles;
        out.slim = aside;
        out.proud = if portal { jamb[1] - FIN_IN } else { 0.35 };
        frame_doors(&mut out, w, size, portal, vehicles);
        // The corner pier of a side wall belongs to the street or the garden.
        out.piers
            .retain(|&p| w.owns_corners() || p > w.lo && p < w.hi);
        out.piers.sort_by(f32::total_cmp);
        out.piers.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        out.faces.sort_by(f32::total_cmp);
        out.faces.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        for list in [&mut out.fins, &mut out.posts] {
            list.sort_by(|a, b| a[0].total_cmp(&b[0]));
            list.dedup_by(|a, b| (a[0] - b[0]).abs() < 0.05);
        }
        out.runs.sort_by(|a, b| a[0].total_cmp(&b[0]));
        out.runs.dedup_by(|a, b| (a[0] - b[0]).abs() < 0.05);
        // One sheet passes behind the slabs at the ends of inside walls.
        let mut glass: Vec<Range> = Vec::new();
        for [a, b] in std::mem::take(&mut out.glass) {
            match glass.last_mut() {
                Some(last)
                    if a - last[1] < FIN + 0.01
                        && out.ends.iter().any(|e| last[1] < *e && *e < a) =>
                {
                    last[1] = b;
                }
                _ => glass.push([a, b]),
            }
        }
        out.glass = glass;
        return out;
    }
}

/// Glass of one opening, with a pier wherever it gets too long.
fn split(out: &mut Bays, [a, b]: Range, pier: f32) {
    let n = ((b - a + pier) / (MOST_GLASS + pier)).ceil().max(1.) as usize;
    let bay = (b - a - (n - 1) as f32 * pier) / n as f32;
    for i in 0..n {
        let from = a + i as f32 * (bay + pier);
        out.glass.push([from, from + bay]);
        if i > 0 {
            out.piers.push(from - pier * 0.5);
        }
    }
}

/// Marble at both sides of every door. A portal stands out under the deck
/// above. Vehicle doors share one slab on edge between them.
fn frame_doors(out: &mut Bays, w: &Wall, size: Rhythm, portal: bool, vehicles: bool) {
    let Rhythm { pier, jamb, .. } = size;
    for (i, d) in out.doors.iter().enumerate() {
        let before = if i == 0 { w.lo } else { out.doors[i - 1][1] };
        let after = out.doors.get(i + 1).map_or(w.hi, |n| n[0]);
        for (x, room, side) in [(d[0], d[0] - before, -1.), (d[1], after - d[1], 1.)] {
            let end = if side < 0. { before } else { after };
            let corner = end == w.lo || end == w.hi;
            if room < POST {
                let at = if corner && vehicles {
                    end
                } else {
                    (x + end) * 0.5
                };
                let proud = if vehicles { BAY } else { out.proud };
                out.posts.push([at, proud]);
                if vehicles {
                    // On a corner the end of the side wall shows. A finger
                    // more stands outside of it.
                    let post = if corner { end - side * 0.08 } else { at };
                    out.faces.push(post);
                    if !corner {
                        out.fins.push([at, BAY - 0.035]);
                    }
                    continue;
                }
            }
            if portal || room < POST {
                out.fins.push([x + side * jamb[0] * 0.5, out.proud]);
            } else {
                out.piers.push(x + side * pier * 0.5);
            }
        }
    }
}

/// What a piece of the outside is there for, in the order of the log line.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Guard,
    Plate,
    Glass,
    Pier,
    Outside,
    Inside,
    Room,
    Base,
    Step,
    Door,
}

/// Parts of a finished outside.
#[derive(Clone, Default)]
pub(super) struct Envelope {
    pub pieces: Vec<Extra>,
    pub finishes: usize,
    pub probes: Vec<Sample>,
    pub decks: Vec<Deck>,
    pub drive: Option<Track>,
    pub front: Front,
    /// Share of glass wanted by wall, floor by floor, for the log.
    pub notes: Vec<String>,
    /// Outside walls without any glass for the sake of a room although the
    /// player wants the most of it there, by floor and room.
    pub closed: Vec<(usize, usize, Side)>,
    /// Pieces of the walls between the rooms.
    pub lined: usize,
    /// Heights of the finished ceilings over their own floors.
    pub ceilings: Vec<f32>,
    /// The solid parts for which its leaves stand, and what is no part among
    /// its pieces: the front doors, and what carries a car on the drive.
    pub parts: Vec<Solid>,
    pub kept: Vec<Extra>,
    /// Pieces of each kind.
    tally: [usize; 10],
}

/// What the rooms ask of the shell around them.
#[derive(Clone, Copy)]
pub(super) struct Inside<'a> {
    /// Wall tanks which went in, by floor and room, with the ground they
    /// cover. They close the wall behind them.
    pub tanks: &'a [(usize, usize, Rect)],
    /// Walls which the player chose for the cases of a room, by floor. They
    /// stay closed unless the player wants the most glass there.
    pub cases: &'a [(usize, Rect, Side)],
    /// Boxes of the furniture which stops the player, by floor. A survey ray
    /// must not meet it before the wall or the deck.
    pub solid: &'a [(usize, [[f32; 3]; 2])],
    /// Rooms with another stone on their walls than the house.
    pub walls: &'a [(usize, Rect, Stone)],
    /// What the garden needs of the terrace on its side, at least `DEEP`.
    pub garden: f32,
}

struct Work<'a> {
    plans: &'a [Plan],
    inside: Inside<'a>,
    look: Palette,
    drop: f32,
    storeys: Vec<Storey>,
    out: Envelope,
    guards: Vec<Guard>,
    glass: Vec<Extra>,
    /// The openings of the four sides of the house. Their panes wait for all
    /// of its floors.
    faces: [panes::Face; 4],
}

/// A hidden partition of an outside wall, by the part of the wall it stops.
struct Guard {
    wall: Wall,
    along: Range,
    up: Range,
    /// Its outer face, out from the wall line.
    face: f32,
    /// Stands in the middle of an inside wall, so either side will do.
    middle: bool,
    piece: Extra,
}

pub(super) fn grown(r: Rect, [left, street, right, garden]: [f32; 4]) -> Rect {
    Rect {
        min: [r.min[0] - left, r.min[1] - street],
        max: [r.max[0] + right, r.max[1] + garden],
    }
}

impl Work<'_> {
    fn add(&mut self, kind: Kind, p: Extra) {
        self.out.pieces.push(p);
        self.out.tally[kind as usize] += 1;
        match kind {
            Kind::Guard | Kind::Room => {}
            _ => self.out.finishes += 1,
        }
    }

    fn plate(&mut self, p: &Plate, stone: Stone, z: f32, down: bool) {
        self.flat(p, stone, z, down);
        self.lay(p, stone, z, down);
    }

    /// Only its leaves.
    fn lay(&mut self, p: &Plate, stone: Stone, z: f32, down: bool) {
        for q in p.lay(stone, z, down).collect::<Vec<_>>() {
            self.add(Kind::Plate, q);
        }
    }

    /// A plate as one part, with the same face.
    fn flat(&mut self, p: &Plate, stone: Stone, z: f32, down: bool) {
        let far = stone.deep() * p.k;
        let up = if down { [z, z + far] } else { [z - far, z] };
        let part = fabric::slab(fabric::storey(z), p.area, up, p.skin(stone));
        self.out.parts.push(part);
    }

    /// A stretch of the wall `w` between two planes, each `out` metres from its
    /// line, with what one sees outside and inside. Its ends look as the wall
    /// beside them.
    fn part(&mut self, w: &Wall, along: Range, out: Range, up: Range, seen: [Option<Skin>; 2]) {
        let (a, b) = (
            w.point(along[0], out[0], up[0]),
            w.point(along[1], out[1], up[1]),
        );
        let [outer, inner] = seen;
        let mut skins = [outer.or(inner); 6];
        skins[2 * w.along..][..2].fill(outer.or(inner).and(Some(Skin::BESIDE)));
        let n = 2 * (1 - w.along);
        let far = usize::from(w.out() > 0.);
        (skins[n + far], skins[n + 1 - far]) = (outer, inner);
        self.out.parts.push(Solid::between(
            fabric::storey((up[0] + up[1]) * 0.5),
            std::array::from_fn(|i| a[i].min(b[i])),
            std::array::from_fn(|i| a[i].max(b[i])),
            skins,
        ));
    }

    /// The white sheet of a floor. It carries the player up to the edge one
    /// sees, because the slab under it ends behind that.
    fn carry(&mut self, p: &Plate, z: f32) {
        let stone = self.look.ceiling;
        self.flat(p, stone, z, false);
        if z < 1. && stone.deep() * p.k < FOOTING {
            let under = fabric::slab(0, p.area, [z - FOOTING, z], p.skin(stone));
            self.out.parts.push(Solid {
                drawn: false,
                ..under
            });
        }
        for mut q in p.lay(stone, z, false).collect::<Vec<_>>() {
            q.collision = true;
            self.add(Kind::Plate, q);
        }
    }

    /// The stone of a floor with its white sheet, which reaches `hem` farther
    /// out on the left, the street, the right and the garden side, and may
    /// reach `more` yet. Returns the sheet and the height of its face. A pale
    /// floor is that sheet itself. The stone does not stop the player: its
    /// collision lay 4 to 7 cm over its face (HomeScout 20261222-080648-367).
    /// Its box lies lower by as much as all of it is drawn over that. In a model
    /// it is smooth and lies as high as marble.
    fn ground(&mut self, p: &Plate, hem: [f32; 4], more: [f32; 4], z: f32) -> Option<(Plate, f32)> {
        if self.look.floor == self.look.ceiling {
            self.carry(p, z);
            return Some((p.clone(), z));
        }
        let stone = self.look.floor;
        self.flat(p, stone, z, false);
        self.lay(p, stone, z - stone.rise()[0] * p.k, false);
        let least = grown(p.area, hem);
        let sheet = Plate::edge(self.look.ceiling, least, grown(least, more))?;
        let z = z - PROUD - p.step();
        self.carry(&sheet, z);
        Some((sheet, z))
    }

    /// What one sees of a floor from above.
    fn open(&mut self, name: &'static str, level: usize, seen: Rect, z: f32) {
        self.out.decks.push(Deck {
            name,
            level,
            seen,
            top: z,
        });
    }

    /// The survey looks down on the floor in the middle of every 5 m of it.
    fn floors(&mut self, r: Rect, level: usize) {
        let n = [0, 1].map(|i| ((r.max[i] - r.min[i]) / 5.).ceil().max(1.));
        let at = |i: usize, j: f32| r.min[i] + (r.max[i] - r.min[i]) * (j + 0.5) / n[i];
        for (x, y) in (0..n[0] as u8).flat_map(|x| (0..n[1] as u8).map(move |y| (x, y))) {
            self.floor([at(0, f32::from(x)), at(1, f32::from(y))], level);
        }
    }

    fn floor(&mut self, at: [f32; 2], level: usize) {
        // The slab under a wall or an outside edge is out of reach.
        let plan = &self.plans[level];
        let near = |at: [f32; 2], r: Rect| {
            (0..2).all(|i| at[i] > r.min[i] + 0.40 && at[i] < r.max[i] - 0.40)
        };
        let reached = |at: [f32; 2]| {
            let clear = !plan.walls.iter().any(|w| {
                let i = usize::from(w.axis == Axis::Y);
                (at[1 - i] - w.at).abs() < 0.30 && at[i] > w.low - 0.30 && at[i] < w.high + 0.30
            });
            let garage = level == 0 && near(at, plan.garage.floor);
            let path = level == 0 && plan.garage.path.is_some_and(|p| p.center() == at);
            (near(at, plan.house) && clear) || garage && clear || path
        };
        if !reached(at) {
            return;
        }
        // The ray starts just above the floor. Step aside from furniture.
        let free = |at: &[f32; 2]| {
            !self.inside.solid.iter().any(|(l, [a, b])| {
                *l == level && (0..2).all(|i| at[i] > a[i] - 0.05 && at[i] < b[i] + 0.05)
            })
        };
        let around = (0..=12).flat_map(|ring| {
            let far = ring as f32 * 0.25;
            let turns = if ring == 0 { 1 } else { 8 };
            (0..turns).map(move |i| {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                [at[0] + far * c, at[1] + far * s]
            })
        });
        let found = around.into_iter().find(|&q| reached(q) && free(&q));
        if let Some(at) = found {
            self.out.probes.push(Sample {
                at,
                check: Check::Floor,
                level,
                across: None,
            });
        }
    }

    /// Stone on the inside of a wall which runs along `w` at `out` metres
    /// from its line.
    fn faced(&self, w: &Wall, along: Range, out: f32, level: usize) -> Stone {
        let of = |t: f32| {
            let [x, y, _] = w.point(along[0] + (along[1] - along[0]) * t, out, 0.);
            let room = self.inside.walls.iter().find(|(l, r, _)| {
                *l == level && r.min[0] < x && x < r.max[0] && r.min[1] < y && y < r.max[1]
            });
            room.map(|r| r.2)
        };
        let own = of(0.5).filter(|_| of(0.1) == of(0.9));
        own.unwrap_or(self.look.inside)
    }

    /// A stretch of stone outside. Behind a wall tank it is the whole wall, and
    /// the matte sheets of the tank stand close behind it.
    fn stone(&mut self, w: &Wall, s: Storey, along: Range, past: Range, tanks: &[Range]) {
        let first = self.lined(w, s, along, past, self.look.wall, OUTER);
        let Some((skin, deep)) = first else { return };
        let full = without(along, tanks);
        let thin = without(along, &full).into_iter().map(|r| (r, OUTER - deep));
        for (r, back) in full.iter().map(|&r| (r, -JOIN)).chain(thin) {
            self.part(w, r, [back, OUTER], s.clear(), [Some(skin); 2]);
            if back > 0. {
                // Behind the leaf it is as solid as beside the tank.
                self.core(w, r, [-JOIN, OUTER], s);
            }
        }
    }

    /// The hidden part of a leaf which stands alone. Its edges lie 5 mm behind
    /// the ones of the leaf, so it narrows no door.
    fn behind(&mut self, w: &Wall, along: Range, out: Range, s: Storey) {
        let less = |r: Range| [r[0] + 0.005, r[1] - 0.005];
        self.core(w, less(along), less(out), s);
    }

    /// A part which stops the player and is never seen.
    fn core(&mut self, w: &Wall, along: Range, out: Range, s: Storey) {
        self.part(w, along, out, s.clear(), [None; 2]);
        let last = self.out.parts.last_mut();
        last.expect("it was just added").drawn = false;
    }

    /// A stretch of stone on one side of a wall, by its face.
    fn leaves(&mut self, w: &Wall, s: Storey, along: Range, past: Range, stone: Stone, face: f32) {
        let tiles = self.lined(w, s, along, past, stone, face);
        // Both halves of a wall meet in its line.
        let seen = tiles.map(|(skin, _)| skin);
        self.part(w, along, [face.min(0.), face.max(0.)], s.clear(), [seen; 2]);
    }

    /// Only its leaves, and how the first one looks and how deep it is.
    fn lined(
        &mut self,
        w: &Wall,
        s: Storey,
        along: Range,
        past: Range,
        stone: Stone,
        face: f32,
    ) -> Option<(Skin, f32)> {
        let outward = face > 0.;
        let yaw = w.yaw(outward);
        let look = Look::Side(yaw);
        let mut tiles = lining(stone, along, past, s);
        let mut stone = stone;
        if stone == Stone::Pale
            && tiles.len() > 1
            && let Some((cut, t)) = sheet::single(side_of(along, past, s))
        {
            (stone, tiles) = (cut, vec![t]);
        }
        let first = tiles.first().map(|t| {
            let skin = fabric::skin(stone, t.k, t.upright);
            (skin, stone.deep() * t.k)
        });
        for t in tiles {
            let behind = t.layer_on(yaw) as f32 * 0.003;
            let at = w.point(t.along, face - face.signum() * behind, t.up);
            let p = sheet::leaf(stone, at, look, t.upright, t.k);
            self.add(if outward { Kind::Outside } else { Kind::Inside }, p);
        }
        first
    }

    /// What stands on edge beside a door: its thickness and its depth.
    fn jamb(&self, s: Storey) -> [f32; 2] {
        let trim = self.look.trim;
        let k = (s.ceiling - s.floor + 0.09) / trim.size()[1];
        [trim.deep() * k, trim.size()[0] * k]
    }

    /// The same of the narrow cut.
    fn small(&self, s: Storey) -> [f32; 2] {
        let trim = self.look.trim.slim();
        let k = (s.ceiling - s.floor + 0.09) / trim.size()[1];
        [trim.deep() * k, trim.size()[0] * k]
    }

    /// A narrow leaf as high as the storey, with the middle of its face at `at`.
    fn slim(&mut self, stone: Stone, at: [f32; 3], yaw: f32, s: Storey) {
        let slim = stone.slim();
        let k = (s.ceiling - s.floor + 0.09) / slim.size()[1];
        let p = sheet::leaf(slim, at, Look::Side(yaw), false, k);
        // Two piers behind each other end at the same door.
        let same = |q: &Extra| q.model == p.model && q.at == p.at;
        if !self.out.pieces.iter().any(same) {
            self.add(Kind::Pier, p);
            self.stand(&p, s, fabric::skin(slim, k, false));
        }
    }

    /// The part of a piece which stands in the wall on its own.
    fn stand(&mut self, p: &Extra, s: Storey, skin: Skin) {
        self.out.parts.extend(fabric::around(p, s.clear(), skin));
    }

    fn slim_width(&self, s: Storey) -> f32 {
        let [wide, high] = self.look.trim.slim().size();
        (s.ceiling - s.floor + 0.09) / high * wide
    }

    /// Scale and width of a broad pier.
    fn pier(&self, s: Storey) -> [f32; 2] {
        let [wide, high] = match self.look.pier {
            // Along the height of the wall runs the longer side.
            Pier::Leaves(stone) => {
                let [a, b] = stone.size();
                [a.min(b), a.max(b)]
            }
            Pier::Marble => [sheet::SLAB_WIDE, sheet::SLAB_HIGH],
            Pier::Post => [sheet::POST_WIDE, sheet::POST_HIGH],
        };
        let k = (s.ceiling - s.floor + 0.09) / high;
        [k, wide * k]
    }

    /// One storey of an outside wall, except for its guards.
    fn face(&mut self, w: &Wall, s: Storey, b: &Bays, corners: [bool; 2], tanks: &[Range]) {
        let [k, pier] = self.pier(s);
        // Back of a pier on the corner, in from the end of a side wall.
        let back = match self.look.pier {
            Pier::Leaves(_) => 0.005 - PIER_FACE,
            Pier::Marble => 0.09,
            Pier::Post => pier * 0.5 - 0.01,
        };
        let middle = (s.floor + s.ceiling) * 0.5;
        let mut taken: Vec<Range> = Vec::new();
        let mut piers = b.piers.clone();
        let edges = if w.owns_corners() {
            [w.lo - PIER + pier * 0.5, w.hi + PIER - pier * 0.5]
        } else {
            // Behind the corner pier of the street or the garden.
            [w.lo + back + pier * 0.5, w.hi - back - pier * 0.5]
        };
        piers
            .iter_mut()
            .for_each(|p| *p = p.max(edges[0]).min(edges[1]));
        for (corner, x) in corners.into_iter().zip(edges) {
            // It moves over to close a narrow line beside the corner.
            for p in &mut piers {
                if (*p - x).abs() < pier + SLIT && (*p - x).abs() > pier {
                    *p = x + (*p - x).signum() * pier;
                }
            }
            if corner && w.owns_corners() {
                piers.retain(|p| (p - x).abs() > 0.05);
                piers.push(x);
            }
        }
        let (trim, [thick, deep]) = if b.slim {
            (self.look.trim.slim(), self.small(s))
        } else {
            (self.look.trim, self.jamb(s))
        };
        for x in &mut piers {
            // Never into a doorway or its jamb.
            for d in &b.doors {
                let [lo, hi] = d.map(|e| {
                    let jamb = b.fins.iter().any(|f| (f[0] - e).abs() < thick);
                    if jamb { thick * 0.75 } else { 0. }
                });
                // Nor so close to it that a line stays open.
                let near = |x: f32, at: f32| {
                    if (x - at).abs() < SLIT { at } else { x }
                };
                if *x > (d[0] + d[1]) * 0.5 {
                    let least = d[1] + hi + pier * 0.5;
                    *x = near(x.max(least), least);
                } else {
                    let most = d[0] - lo - pier * 0.5;
                    *x = near(x.min(most), most);
                }
            }
            // Up to the end of an inside wall beside it.
            for &[line, _, half] in &b.runs {
                let gap = (line - *x).abs() - pier * 0.5 - half + 0.01;
                if (0. ..SLIT).contains(&gap) {
                    *x += gap * (line - *x).signum();
                }
            }
        }
        piers.sort_by(f32::total_cmp);
        // One more behind two which leave a narrow stretch between them.
        let between: Vec<f32> = piers
            .windows(2)
            .filter(|p| {
                let [a, z] = [p[0] + pier * 0.5, p[1] - pier * 0.5];
                let open = b.glass.iter().chain(&b.doors);
                (SLIT..NARROW).contains(&(z - a))
                    && !open.into_iter().any(|o| o[0] < z - 0.01 && o[1] > a + 0.01)
            })
            .map(|p| (p[0] + p[1]) * 0.5)
            .collect();
        piers.extend(between);
        piers.sort_by(f32::total_cmp);
        // Along the wall toward its low end.
        let low = [180., 270.][w.along];
        let mut closed: Vec<Range> = Vec::new();
        for (i, &x) in piers.iter().enumerate() {
            let range = [x - pier * 0.5, x + pier * 0.5];
            taken.push(range);
            // Beside a door without a jamb its narrow side can be seen.
            let at_door = |e: usize| {
                let edge = |d: &Range| (d[1 - e] - range[e]).abs() < 0.03;
                let jamb = b.fins.iter().any(|f| (f[0] - range[e]).abs() < thick);
                b.doors.iter().any(edge) && !jamb
            };
            for e in [0, 1].into_iter().filter(|&e| at_door(e)) {
                let (yaw, x) = if e == 0 {
                    (low, range[e] - 0.022)
                } else {
                    (low + 180., range[e] + 0.022)
                };
                self.slim(self.look.trim, w.point(x, 0.0065, middle), yaw, s);
            }
            // Down to the stone inside, with the glass in it.
            let (out, skin) = match self.look.pier {
                Pier::Leaves(stone) => {
                    let [a, b] = stone.size();
                    let out = [-JOIN, PIER_FACE + stone.deep() * k];
                    (out, fabric::skin(stone, k, a > b))
                }
                Pier::Marble => {
                    let back = (PIER - sheet::SLAB_DEEP * k).min(-JOIN);
                    ([back, PIER], fabric::veined(k))
                }
                Pier::Post => ([-pier * 0.5, pier * 0.5], fabric::white(k)),
            };
            for r in without(range, tanks) {
                self.part(w, r, out, s.clear(), [Some(skin); 2]);
            }
            // Behind a wall tank the pier is no deeper than its leaf.
            let near = match self.look.pier {
                Pier::Leaves(stone) => out[1] - stone.deep() * k,
                Pier::Marble | Pier::Post => out[0],
            };
            for r in without(range, &without(range, tanks)) {
                self.part(w, r, [near, out[1]], s.clear(), [Some(skin); 2]);
                if near > 0. {
                    self.core(w, r, [-JOIN, out[1]], s);
                }
            }
            let p = match self.look.pier {
                // Close to the glass, which runs on behind it.
                Pier::Leaves(stone) => {
                    let out = PIER_FACE + stone.deep() * k;
                    let at = w.point(x, out - (i % 2) as f32 * 0.004, middle);
                    let [a, b] = stone.size();
                    sheet::leaf(stone, at, Look::Side(w.yaw(true)), a > b, k)
                }
                Pier::Marble => {
                    let out = PIER - sheet::SLAB_DEEP * k * 0.5 - (i % 2) as f32 * 0.004;
                    sheet::slab(w.point(x, out, middle), w.yaw(true), k)
                }
                Pier::Post => sheet::post(w.point(x, 0., middle), k),
            };
            self.add(Kind::Pier, p);
            self.glass.push(p);
        }
        for &x in &b.faces {
            let at = w.point(x, BAY, middle);
            self.slim(self.look.trim, at, w.yaw(true), s);
            let half = self.slim_width(s) * 0.5;
            // A car meets this one first.
            self.behind(w, [x - half, x + half], [BAY - THICK, BAY], s);
            taken.push([x - half, x + half]);
            closed.push([x - half, x + half]);
        }
        // An open line between such a jamb and the end of an inside wall
        // goes over to the side of the door.
        let mut fins = b.fins.clone();
        for [x, _] in &mut fins {
            for run in &b.runs {
                let gap = (run[0] - *x).abs() - run[2] - 0.01 - thick * 0.5;
                if (0. ..SLIT).contains(&gap) {
                    *x += gap * (run[0] - *x).signum();
                }
            }
        }
        for &[x, reach] in &fins {
            // On a corner the stone around it hides its broad side.
            let over = (thick * 0.5 - OUTER + 0.02).max(0.);
            let x = if x <= w.lo + 0.01 {
                w.lo + over
            } else if x >= w.hi - 0.01 {
                w.hi - over
            } else {
                x
            };
            closed.push([x - thick * 0.25, x + thick * 0.25]);
            // On a corner only the side toward the door can be seen.
            let at = w.point(x - thick * 0.5, reach - deep * 0.5, middle);
            let k = deep / trim.size()[0];
            let p = sheet::leaf(trim, at, Look::Side(low), false, k);
            self.add(Kind::Pier, p);
            self.stand(&p, s, fabric::skin(trim, k, false));
            // Thicker on the side away from the door, so that stays as wide.
            let at = |e: usize| b.doors.iter().any(|d| (d[e] - x).abs() < thick);
            let along = match [at(0), at(1)] {
                [true, false] => [x + thick * 0.5 - THICK, x + thick * 0.5],
                [false, true] => [x - thick * 0.5, x - thick * 0.5 + THICK],
                _ => [x - thick * 0.5, x + thick * 0.5],
            };
            self.behind(w, along, [reach - deep, reach], s);
            // Beside the front door a single leaf on edge looked like a loose
            // sheet (HomeScout 20261222-030406-043). A post makes it the end
            // of a wall.
            let front = !b.vehicles && s.level() == 0 && w.side == Side::Street;
            let edge = b
                .doors
                .iter()
                .flatten()
                .copied()
                .find(|d| (d - x).abs() < thick && front && reach > PIER);
            if let Some(d) = edge {
                let k = (s.ceiling - s.floor + 0.09) / sheet::POST_HIGH;
                let half = sheet::POST_WIDE * k * 0.5;
                let x = d + (x - d).signum() * (half - 0.004);
                let p = sheet::post(w.point(x, reach - half + 0.01, middle), k);
                self.add(Kind::Pier, p);
                self.stand(&p, s, fabric::white(k));
            }
        }
        taken.extend(&closed);
        taken.extend(b.runs.iter().map(|r| {
            let half = r[2] + 0.01;
            [r[0] - half, r[0] + half]
        }));
        // A side wall ends behind the corner pier of the street or garden.
        let past = corners.map(|pier| match (pier, w.owns_corners()) {
            (true, true) => 0.12,
            (true, false) => -back,
            _ => OUTER - 0.01,
        });
        let [from, to] = [w.lo - past[0], w.hi + past[1]];
        let mut glass = b.glass.clone();
        if matches!(self.look.pier, Pier::Leaves(_)) && !w.owns_corners() {
            for g in &mut glass {
                if corners[0] && (g[0] - w.lo - 0.09).abs() < 0.02 {
                    g[0] = from;
                }
                if corners[1] && (w.hi - 0.09 - g[1]).abs() < 0.02 {
                    g[1] = to;
                }
            }
        }
        let mut shut = taken.clone();
        shut.extend(&glass);
        shut.extend(&b.doors);
        for [a, z] in without([from, to], &shut) {
            let whole = [a - 0.01, z + 0.01];
            // A garage has no doors to hang, so its bays go up to the posts.
            if z - a < SLIT || b.vehicles && z - a < NARROW {
                taken.push(whole);
                // It makes a window or a doorway a little wider.
                let near = |g: &Range| (g[1] - a).abs() < 0.03 || (g[0] - z).abs() < 0.03;
                if let Some(g) = glass.iter_mut().find(|g| near(g)) {
                    *g = [g[0].min(a), g[1].max(z)];
                } else if b.doors.iter().any(near) {
                    closed.push(whole);
                }
            } else if z - a < NARROW {
                let stone = match self.look.pier {
                    Pier::Leaves(stone) => stone,
                    _ => Stone::Pale,
                };
                let half = self.slim_width(s) * 0.5;
                let n = ((z - a) / (half * 2. - 0.02)).ceil() as usize;
                let door = |x: f32| {
                    b.doors
                        .iter()
                        .any(|d| d.iter().any(|e| (e - x).abs() < 0.03))
                };
                for i in 0..n {
                    // Its ends lie behind the stone or over the glass beside
                    // it, and never in a doorway.
                    let mut x = a + (z - a) * (i as f32 + 0.5) / n as f32;
                    if door(a) {
                        x = x.max(a + half);
                    }
                    if door(z) {
                        x = x.min(z - half);
                    }
                    let out = 0.105 + (i % 2) as f32 * 0.004;
                    self.slim(stone, w.point(x, out, middle), w.yaw(true), s);
                    self.behind(w, [x - half, x + half], [out - THICK, out], s);
                }
                taken.push(whole);
                closed.push(whole);
            }
        }
        let mut open = glass.clone();
        open.extend(&b.doors);
        for &[a, z] in &glass {
            // Glass may run on behind stone, up to the next opening.
            let before = open.iter().map(|o| o[1]).filter(|x| *x <= a + 0.001);
            let after = open.iter().map(|o| o[0]).filter(|x| *x >= z - 0.001);
            // Into the thin slab beside a door, but not through it. The game
            // rounds places to 0.5 mm, and a pane which only meets the slab
            // leaves a line of light.
            let into = |gap: f32| (gap - 0.05).max((gap * 0.5).min(panes::BEHIND));
            let low = into(a - before.fold(f32::MIN, f32::max)).min(a - w.lo - 0.03);
            let high = into(after.fold(f32::MAX, f32::min) - z).min(w.hi - z - 0.03);
            let [low, high] = [low.max(0.), high.max(0.)];
            // At least a finger behind the stone, or light falls past its edge.
            // An inside wall which runs out here can be half as thick as
            // `fin_out` takes it, so there almost up to its line.
            let wall = |x: f32| {
                let near = b.runs.iter().filter(|r| (r[0] - x).abs() < r[2] + 0.02);
                near.map(|r| (r[0] - x).abs() - 0.01).fold(0.03, f32::max)
            };
            let lap = [low.min(wall(a)), high.min(wall(z))];
            let f = Field {
                along: [a - lap[0], z + lap[1]],
                up: [s.floor - 0.01, s.ceiling + 0.01],
                past: [
                    low - lap[0],
                    high - lap[1],
                    (s.floor - s.low).min(0.42),
                    s.high - s.ceiling,
                ],
            };
            self.faces[w.side as usize].open.push(f);
        }
        // Everything else is stone on both sides.
        taken.extend(&open);
        let lap = |x: f32, low: bool| {
            // Over the pier beside it, but never into a door or a bay.
            let beside = open.iter().any(|o| (o[usize::from(low)] - x).abs() < 0.01);
            if beside || x == from || x == to {
                0.
            } else {
                0.06
            }
        };
        for [a, z] in without([from, to], &taken) {
            // A broad pier hides what runs on behind it.
            let behind = |x: f32| {
                let near = piers
                    .iter()
                    .any(|p| ((p - x).abs() - pier * 0.5).abs() < 0.02);
                if near { pier - 0.20 } else { 0. }
            };
            let past = [behind(a), behind(z)];
            self.stone(w, s, [a - lap(a, true), z + lap(z, false)], past, tanks);
        }
        // Inside it also hides the raw backs of the piers and runs on through
        // the ends of the inside walls. The matte sheets of a wall tank close
        // its own wall.
        let mut cover = closed.clone();
        cover.extend(&open);
        let mut cover = without([w.lo, w.hi], &cover);
        cover.extend(
            piers
                .iter()
                .map(|p| [(p - pier * 0.5).max(w.lo), (p + pier * 0.5).min(w.hi)]),
        );
        closed.extend(tanks);
        for range in merged(cover) {
            // A post is finished all round.
            let posts: Vec<_> = piers
                .iter()
                .map(|p| [p - pier * 0.5 - 0.01, p + pier * 0.5 + 0.01])
                .collect();
            if self.look.pier == Pier::Post && without(range, &posts).is_empty() {
                continue;
            }
            // A pier with glass on both sides is no thicker than it must be.
            let clear = |x: f32, i: usize| glass.iter().any(|g| (g[i] - x).abs() < 0.03);
            // Behind timber the stone goes on over the glass, or the raw back
            // of the timber shows in the room.
            let timber = matches!(self.look.pier, Pier::Leaves(_));
            let over = |x: f32, i: usize, stone: Stone| {
                if timber && stone.two_sided() && clear(x, i) {
                    FLANK
                } else {
                    0.
                }
            };
            let only = |p: &f32| {
                (p - pier * 0.5 - range[0]).abs() < 0.03 && (p + pier * 0.5 - range[1]).abs() < 0.03
            };
            if clear(range[0], 1) && clear(range[1], 0) && piers.iter().any(only) {
                let back = match self.look.pier {
                    Pier::Leaves(_) => PIER_BACK,
                    // Close to the back of the slab, which is black.
                    Pier::Marble => 0.126,
                    Pier::Post => continue,
                };
                let stone = self.faced(w, range, -0.30, s.level());
                let past = [over(range[0], 1, stone), over(range[1], 0, stone)];
                self.leaves(w, s, range, past, stone, -back);
                continue;
            }
            let doors = b.doors.iter().map(|d| [d[0] - 0.005, d[1] + 0.005]);
            let mut closed = closed.clone();
            closed.extend(doors);
            for along in without(range, &closed) {
                let stone = self.faced(w, along, -0.30, s.level());
                let past = [over(along[0], 1, stone), over(along[1], 0, stone)];
                self.leaves(w, s, along, past, stone, -INNER);
            }
        }
    }

    fn pane(&mut self, w: &Wall, kind: sheet::Pane, t: &Tile) {
        let at = w.point(t.along, 0., t.up);
        let p = sheet::pane(kind, at, w.along == 1, t.upright, t.k);
        self.add(Kind::Glass, p);
        self.glass.push(p);
        self.out.front.panes += 1;
    }

    /// The panes of the whole house, once every floor has its openings.
    fn panes(&mut self, house: Rect) {
        let mut faces = std::mem::take(&mut self.faces);
        for w in walls_of(house) {
            let face = &mut faces[w.side as usize];
            for (plan, s) in self.plans.iter().zip(&self.storeys) {
                let mine = plan.doors.iter().filter(|d| w.holds(d));
                let up = [s.floor - 0.10, s.ceiling];
                face.doors
                    .extend(mine.map(|d| [[d.span.low, d.span.high], up]));
            }
            let top = self.storeys.last().map_or(0., |s| s.high);
            // Beside a corner the glass runs on behind its pier.
            let ends = face.open.iter().map(|f| f.along);
            let low = ends.clone().map(|a| a[0]).fold(w.lo - 0.02, f32::min);
            let high = ends.map(|a| a[1]).fold(w.hi + 0.02, f32::max);
            face.limit = [[low, high], [-BURIED, top]];
            for (kind, t) in panes::cover(face) {
                self.pane(&w, kind, &t);
            }
        }
    }

    /// Partitions which stop the player, behind the whole height of a wall.
    /// `low` is how much they have to stay under their full height.
    fn guard(&mut self, w: &Wall, doors: &[Range], levels: usize, low: f32) {
        let top = (levels - 1) as f32 * WALL_HEIGHT + TOP - low;
        let guards = &mut self.guards;
        let mut place = |f: Field| {
            for t in sheet::cover(f, sheet::DECK, 0.01, MOST_GUARD)
                .into_iter()
                .flatten()
            {
                let deep = sheet::PANEL_DEEP * t.k;
                // Its outer face stays outside the wall line, where the
                // survey looks for it.
                let back = GUARD.min(deep - 0.03);
                let [u, v] = sheet::DECK.map(|s| s * t.k * 0.5);
                let [u, v] = if t.upright { [v, u] } else { [u, v] };
                guards.push(Guard {
                    wall: *w,
                    along: [t.along - u, t.along + u],
                    up: [t.up - v, t.up + v],
                    face: deep - back,
                    middle: false,
                    piece: sheet::guard(
                        w.point(t.along, deep * 0.5 - back, t.up),
                        w.along == 1,
                        t.upright,
                        t.k,
                    ),
                });
            }
        };
        for along in without([w.lo, w.hi], doors) {
            if along[1] - along[0] < POST {
                continue;
            }
            place(Field {
                along,
                up: [0., top],
                past: [0., 0., BURIED, 0.05],
            });
        }
        for &[a, b] in doors {
            for level in 1..levels {
                let base = level as f32 * WALL_HEIGHT;
                place(Field {
                    along: [a - 0.05, b + 0.05],
                    up: [base, base + TOP],
                    past: [a - w.lo, w.hi - b, 0.45, 0.05],
                });
            }
        }
    }

    /// A narrow post has its guard on edge, inside the marble.
    fn guard_posts(&mut self, w: &Wall, posts: &[[f32; 2]]) {
        // Over the head is enough. A higher one is also deeper.
        const HIGH: f32 = 2.40;
        for &[x, proud] in posts {
            let face = proud - 0.02;
            let k = HIGH / sheet::DECK[0];
            let deep = sheet::DECK[1] * k;
            let half = sheet::PANEL_DEEP * k * 0.5;
            self.guards.push(Guard {
                wall: *w,
                along: [x - half, x + half],
                up: [0., HIGH],
                face,
                middle: false,
                piece: sheet::guard(
                    w.point(x, face - deep * 0.5, HIGH * 0.5),
                    w.along == 0,
                    true,
                    k,
                ),
            });
        }
    }

    /// Drops every guard whose whole wall is closed by glass and stone which
    /// stops the player as well, and lets those pieces do it.
    fn stand_in(&mut self, guards: &mut Vec<Guard>, levels: usize) {
        const LINE: f32 = 0.06;
        /// Lines of this many steps in a row, 0.3 m, let nobody through. The
        /// player is about 0.7 m wide.
        const OPEN: usize = 5;
        const HEAD: f32 = 2.2;
        let boxes: Vec<(usize, [[f32; 3]; 2])> = self
            .out
            .pieces
            .iter()
            .enumerate()
            // Upright plaster is a door of the garage, and a car drives
            // through it.
            .filter(|(_, p)| sheet::stops(p.model) && p.model != mm3(sheet::PLASTER))
            .filter_map(|(i, p)| Some((i, facade::bounds(p)?.1)))
            // A floor or a ceiling is no wall.
            .filter(|(_, [a, b])| b[2] - a[2] > 1.)
            .collect();
        let mut used = Vec::new();
        guards.retain(|g| {
            let (i, n) = (g.wall.along, 1 - g.wall.along);
            let mut mine = Vec::new();
            let [from, to] = g.along;
            let steps = ((to - from) / LINE).ceil() as usize;
            for level in 0..levels {
                let base = level as f32 * WALL_HEIGHT;
                for up in [0.2, 0.7, 1.2, 1.7, HEAD] {
                    let z = base + up;
                    if z < g.up[0] || z > g.up[1] {
                        continue;
                    }
                    let mut open = 0;
                    for step in 0..=steps {
                        let x = from + (to - from) * step as f32 / steps as f32;
                        let there = boxes.iter().filter(|(_, [a, b])| {
                            a[i] - LINE * 0.5 < x
                                && x < b[i] + LINE * 0.5
                                && a[2] < z
                                && z < b[2]
                                && a[n] < g.wall.at + 0.20
                                && b[n] > g.wall.at - 0.20
                        });
                        let before = mine.len();
                        mine.extend(there.map(|b| (level, b.0)));
                        open = if mine.len() == before { open + 1 } else { 0 };
                        if open > OPEN {
                            return true;
                        }
                    }
                }
            }
            used.append(&mut mine);
            false
        });
        used.sort_unstable();
        used.dedup();
        for &(_, i) in &used {
            self.out.pieces[i].collision = true;
        }
        self.prove(&used);
    }

    /// Survey rays for each of these pieces, by floor, from where nothing
    /// else is in front of it. Stone gets one. Glass gets one from each side
    /// in its middle and near both of its ends, so that a sheet which stops
    /// the player only halfway, or a gap between two sheets, is found.
    fn prove(&mut self, pieces: &[(usize, usize)]) {
        /// From the end of a sheet.
        const END: f32 = 0.03;
        let boxes: Vec<_> = self
            .out
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.collision)
            .filter_map(|(i, p)| Some((i, sheet::solid(p.model, facade::bounds(p)?.1))))
            .collect();
        for &(level, i) in pieces {
            let Some(&(_, [lo, hi])) = boxes.iter().find(|b| b.0 == i) else {
                continue;
            };
            let z = level as f32 * WALL_HEIGHT + 1.4;
            let n = usize::from(hi[1] - lo[1] < hi[0] - lo[0]);
            let free = |x: f32, sign: f32| {
                let face = if sign > 0. { hi[n] } else { lo[n] };
                // The ray and a hair around it.
                let mut a = [x - 0.02, x - 0.02, z - 0.02];
                let mut b = [x + 0.02, x + 0.02, z + 0.02];
                (a[n], b[n]) = (face.min(face + 0.26 * sign), face.max(face + 0.26 * sign));
                let meets = |[p, q]: &[[f32; 3]; 2]| (0..3).all(|k| p[k] < b[k] && a[k] < q[k]);
                let house = boxes.iter().any(|(j, q)| *j != i && meets(q));
                let solid = self.inside.solid.iter();
                !house && !solid.clone().any(|(l, q)| *l == level && meets(q))
            };
            if !(lo[2] < z && z < hi[2]) {
                continue;
            }
            const STEPS: usize = 24;
            let middle = |sides: &[f32]| {
                (0..=STEPS).find_map(|s| {
                    let f = s.div_ceil(2) as f32 / (STEPS / 2) as f32 * 0.45;
                    let f = 0.5 + if s % 2 == 0 { f } else { -f };
                    let x = lo[1 - n] + (hi[1 - n] - lo[1 - n]) * f;
                    let side = sides.iter().find(|&&sign| free(x, sign));
                    side.map(|&sign| (x, sign))
                })
            };
            let rays: Vec<_> = if sheet::Pane::of(self.out.pieces[i].model).is_some() {
                // A little farther in if the slab beside a door hides the end.
                let ends = [(lo[1 - n] + END, 0.005), (hi[1 - n] - END, -0.005)];
                let ends = ends.into_iter().flat_map(|x| [(x, 1.), (x, -1.)]);
                let ends = ends.filter_map(|((x, by), sign)| {
                    let x = [x, x + by].into_iter().find(|&x| free(x, sign));
                    x.map(|x| (x, sign))
                });
                let both = [middle(&[1.]), middle(&[-1.])];
                both.into_iter().flatten().chain(ends).collect()
            } else {
                middle(&[1., -1.]).into_iter().collect()
            };
            self.out.probes.extend(rays.into_iter().map(|(x, sign)| {
                let mut at = [x; 2];
                at[n] = (lo[n] + hi[n]) * 0.5;
                Sample {
                    at,
                    check: Check::Wall,
                    level,
                    across: Some((n, sign * (hi[n] - lo[n]) * 0.5)),
                }
            }));
        }
    }

    /// Every guard goes in once, with a check of its own on every floor
    /// where it is the only thing a player could walk into.
    fn finish_guards(&mut self, levels: usize) {
        let mut guards = std::mem::take(&mut self.guards);
        self.stand_in(&mut guards, levels);
        let stone: Vec<_> = self
            .out
            .pieces
            .iter()
            .filter(|p| p.collision && sheet::stops(p.model))
            .filter_map(|p| Some(facade::bounds(p)?.1))
            .collect();
        let mut i = 0;
        while i < guards.len() {
            let g = &guards[i];
            let over = |q: &Guard, a: f32, z: f32, by: f32| {
                a > q.along[0] - by && a < q.along[1] + by && z > q.up[0] - by && z < q.up[1] + by
            };
            let furniture = self.inside.solid;
            let look = |w: &Wall, level: usize, furnished: bool| {
                let z = level as f32 * WALL_HEIGHT + 1.4;
                let mid = (g.along[0] + g.along[1]) * 0.5;
                let half = (g.along[1] - g.along[0]) * 0.5 - 0.06;
                // The line of sight must not cross another wall.
                let blocked = |a: f32| {
                    let [x, y, _] = w.point(a, g.face + 0.11, 0.);
                    guards.iter().any(|q| {
                        let i = q.wall.along;
                        let p = [x, y];
                        i != w.along
                            && z > q.up[0]
                            && z < q.up[1]
                            && p[i] > q.along[0] - 0.05
                            && p[i] < q.along[1] + 0.05
                            && (p[1 - i] - q.wall.at).abs() < 0.30
                    })
                };
                // Nor a cabinet in front of it, nor stone which stops the
                // player itself.
                let hidden = |a: f32| {
                    let furniture = furniture.iter().filter(|_| furnished);
                    let furniture = furniture.filter(|f| f.0 == level).map(|f| f.1);
                    let ends = [0., 0.24].map(|out| w.point(a, g.face + out, z));
                    furniture.chain(stone.iter().copied()).any(|[lo, hi]| {
                        (0..3).all(|i| {
                            let [p, q] = [ends[0][i].min(ends[1][i]), ends[0][i].max(ends[1][i])];
                            q > lo[i] - 0.02 && p < hi[i] + 0.02
                        })
                    })
                };
                const STEPS: usize = 24;
                (0..=STEPS)
                    .map(|n| {
                        // The middle first, then to both sides.
                        let f = n.div_ceil(2) as f32 / (STEPS / 2) as f32;
                        mid + half * if n % 2 == 0 { f } else { -f }
                    })
                    .find(|&a| {
                        over(g, a, z, -0.05)
                            && !blocked(a)
                            && !hidden(a)
                            && !guards.iter().enumerate().any(|(j, q)| {
                                let turned = g.middle && q.wall.along == w.along;
                                j != i
                                    && (q.wall.side == w.side || turned)
                                    && q.wall.at == w.at
                                    && over(q, a, z, 0.05)
                            })
                    })
            };
            let sides = [Some(g.wall), g.middle.then(|| g.wall.behind())];
            let mut found = Vec::new();
            for level in 0..levels {
                let sides = sides.iter().flatten();
                let seen = sides
                    .clone()
                    .find_map(|w| look(w, level, true).map(|a| (*w, a)))
                    .or_else(|| look(&g.wall, level, false).map(|a| (g.wall, a)));
                found.extend(seen.map(|(w, a)| (level, w, a)));
            }
            if found.is_empty() {
                guards.remove(i);
                continue;
            }
            for (level, w, along) in found {
                let [x, y, _] = w.point(along, 0., 0.);
                self.out.probes.push(Sample {
                    at: [x, y],
                    check: Check::Wall,
                    level,
                    across: Some((1 - w.along, w.out() * g.face)),
                });
                self.out.front.support(level, [x, y], g.piece);
            }
            let piece = g.piece;
            self.add(Kind::Guard, piece);
            i += 1;
        }
    }

    /// The front door, standing open into the hall. One leaf for a narrow
    /// opening and two for a broad one.
    fn entrance(&mut self, d: &Door) {
        /// Degrees from the wall. The walnut can be seen from the street.
        const OPEN: f32 = 80.;
        /// Over the rug which lies inside the door.
        const FOOT: f32 = 0.045;
        let high = sheet::DOOR_BOX[1][2] - sheet::DOOR_BOX[0][2];
        // The open leaves reach under the box of a blind along the glass.
        let free = self.storeys[0].ceiling - cloth::hangs(self.plans[0].house);
        let k = (free.min(CEILING) - 0.01 - FOOT) / high;
        let [a, b] = [d.span.low, d.span.high];
        // Clear of the jamb with its handle.
        let hinges = [(a + 0.108, OPEN), (b - 0.108, 180. - OPEN)];
        let leaves = if b - a < 2. { 1 } else { 2 };
        for &(x, heading) in &hinges[..leaves] {
            // Behind the line of the wall, along the inner end of the jamb.
            let at = [x, d.span.at + 0.24, FOOT];
            let p = sheet::door(at, heading, k);
            self.out.kept.push(p);
            self.add(Kind::Door, p);
        }
    }

    /// A side of the garage without vehicle doors: stone whose back is as good
    /// as its face, or a leaf inside too, and a slab on edge at both sides of a
    /// door. Outside it is `long`. It goes on down to the ground, except on
    /// `level` ground, which is the stretch with another floor in front of it.
    fn shed(&mut self, w: &Wall, long: &Wall, s: Storey, doors: &[Range], level: Range) {
        let stone = self.look.wall;
        // Two sides meet at the corner, in line with their faces.
        let ends = [long.lo - OUTER + 0.01, long.hi + OUTER - 0.01];
        for along in without(ends, doors) {
            let hidden = level[0] <= along[0] && along[1] <= level[1];
            let outer = Storey {
                floor: if hidden {
                    s.floor
                } else {
                    -self.drop - UNDERGROUND
                },
                ..s
            };
            // Of the cuts of this stone the one which takes the fewest leaves.
            let laid = |stone: &Stone| lining(*stone, along, [0.; 2], outer).len();
            let cuts = stone.cuts().iter().copied();
            let cut = cuts.filter(|c| laid(c) > 0).min_by_key(laid);
            let before = self.out.pieces.len();
            let first = self.lined(w, outer, along, [0.; 2], cut.unwrap_or(stone), OUTER);
            if let Some((skin, deep)) = first {
                let out = [OUTER - deep, OUTER];
                self.part(w, along, out, outer.clear(), [Some(skin); 2]);
                if deep < 2. * CORE {
                    // A leaf whose back is as good is the whole wall, 2.4 cm
                    // thick, and a car can drive against it.
                    self.core(w, along, [OUTER - 2. * CORE, OUTER], outer);
                }
            }
            // It is the base of the garage as well, and no slab ends behind it.
            for p in self.out.pieces.iter_mut().skip(before).filter(|_| !hidden) {
                p.collision = true;
            }
        }
        if !stone.two_sided() {
            for along in without([w.lo, w.hi], doors) {
                self.leaves(w, s, along, [0.; 2], self.look.inside, -INNER);
            }
        }
        let [thick, deep] = self.small(s);
        let trim = self.look.trim.slim();
        let low = [180., 270.][w.along];
        for &[a, b] in doors {
            let thicker = [[a - THICK, a], [b, b + THICK]];
            for (x, along) in [a - thick, b].into_iter().zip(thicker) {
                self.behind(w, along, [0.35 - deep, 0.35], s);
                let at = w.point(x, 0.35 - deep * 0.5, (s.floor + s.ceiling) * 0.5);
                let k = deep / trim.size()[0];
                let p = sheet::leaf(trim, at, Look::Side(low), false, k);
                self.add(Kind::Pier, p);
                self.stand(&p, s, fabric::skin(trim, k, false));
            }
        }
    }

    /// Closed doors in the bays of the garage, between the posts. Nothing
    /// opens them yet, so they have no collision and a car passes.
    fn garage(&mut self, w: &Wall, doors: &[Range], s: Storey) {
        let yaw = w.yaw(true);
        let laid = |stone, along: Range, past: f32| {
            let f = Field {
                along: [along[0] - 0.02, along[1] + 0.02],
                up: [s.floor - 0.01, s.ceiling + 0.01],
                // Its foot stays inside the floor.
                past: [past, past, 0.05, s.high - s.ceiling],
            };
            sheet::leaves(f, stone).unwrap_or_default()
        };
        // Long boards run behind the posts from the first bay to the last.
        let whole = [doors[0][0], doors[doors.len() - 1][1]];
        let stone = self.look.bay;
        let each: Vec<_> = doors.iter().flat_map(|&d| laid(stone, d, 0.05)).collect();
        // A post at the end hides this much.
        let one = laid(stone, whole, 0.12);
        let tiles = if one.is_empty() || each.len() <= one.len() {
            each
        } else {
            one
        };
        for t in tiles {
            let at = w.point(t.along, 0.07 - t.layer_on(yaw) as f32 * 0.003, t.up);
            let p = sheet::leaf(stone, at, Look::Side(yaw), t.upright, t.k);
            self.add(Kind::Door, p);
            // Seen from both sides, and still no collision.
            let skin = fabric::skin(stone, t.k, t.upright);
            let part = fabric::around(&p, [s.low, s.high], skin);
            self.out
                .parts
                .extend(part.map(|q| Solid { stops: false, ..q }));
        }
    }

    /// Stone from just under a deck down into the ground, along one side. It
    /// may run on by `past` where another base stands in front of it.
    fn base(&mut self, w: &Wall, along: Range, past: Range, top: f32) {
        let f = Field {
            along,
            up: [-self.drop - UNDERGROUND, top],
            past: [past[0], past[1], BURIED, 0.],
        };
        let stone = self.look.base;
        let look = Look::Side(w.yaw(true));
        let tiles = sheet::leaves(f, stone).unwrap_or_default();
        if let Some(t) = tiles.first() {
            let skin = Some(fabric::skin(stone, t.k, t.upright));
            self.part(w, along, [-SOLID_BASE, 0.], f.up, [skin, None]);
        }
        for t in tiles {
            let behind = t.layer_on(w.yaw(true)) as f32 * 0.004;
            let at = w.point(t.along, -behind, t.up);
            let mut p = sheet::leaf(stone, at, look, t.upright, t.k);
            // The slab ends behind it.
            p.collision = true;
            self.add(Kind::Base, p);
        }
    }
}

/// What stands at one end of an inside wall.
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    /// A doorway of this width.
    Door(f32),
    /// The wall runs out through the glass, up to here.
    Fin(f32),
    Outside,
    /// Another inside wall runs past.
    Crossing,
    /// The wall turns around a corner.
    Corner,
}

impl Work<'_> {
    /// The walls between the rooms of a floor, finished on both sides and at
    /// every doorway.
    fn rooms(&mut self, level: usize, s: Storey, outer: &[(usize, f32, f32)]) {
        let plan = &self.plans[level];
        let runs = inner_walls(plan);
        for run in &runs {
            let i = usize::from(run.axis == Axis::Y);
            let end = |x: f32| {
                let door = plan.doors.iter().find(|d| {
                    d.span.axis == run.axis
                        && (d.span.at - run.at).abs() < 0.01
                        && ((d.span.low - x).abs() < 0.01 || (d.span.high - x).abs() < 0.01)
                });
                if let Some(d) = door {
                    return End::Door(d.span.high - d.span.low);
                }
                if (x - plan.house.min[i]).abs() < 0.01 || (x - plan.house.max[i]).abs() < 0.01 {
                    let low = x < plan.house.center()[i];
                    let out = outer
                        .iter()
                        .find(|f| f.0 == i && (f.1 - run.at).abs() < 0.01 && (f.2 < x) == low);
                    return out.map_or(End::Outside, |f| End::Fin(f.2));
                }
                let passes = runs.iter().any(|q| {
                    q.axis != run.axis
                        && (q.at - x).abs() < 0.01
                        && q.low < run.at - 0.01
                        && q.high > run.at + 0.01
                });
                if passes { End::Crossing } else { End::Corner }
            };
            let ends = [end(run.low), end(run.high)];
            self.room_guard(run, i, ends, level);
            let mut along = [run.low, run.high];
            let mut past = [0.; 2];
            for (n, e) in ends.into_iter().enumerate() {
                let by = match e {
                    End::Door(_) => 0.,
                    End::Fin(x) => (x - along[n]).abs(),
                    // Behind the stone of the outside wall.
                    End::Outside => -0.05,
                    // Into the thinnest wall which may run past.
                    End::Crossing => {
                        past[n] = 0.04;
                        -0.02
                    }
                    End::Corner => {
                        let end = |q: &Span| (q.low - run.at).abs().min((q.high - run.at).abs());
                        let x = along[n];
                        let turn = runs
                            .iter()
                            .filter(|q| q.axis != run.axis && (q.at - x).abs() < 0.01);
                        let turn = turn.min_by(|a, b| end(a).total_cmp(&end(b)));
                        turn.map_or(0., |q| {
                            let along = [q.low, q.high];
                            let i = usize::from(q.axis == Axis::Y);
                            self.room_wall(q.at, i, along, [0.; 2], [false; 2], s).1
                        })
                    }
                };
                along[n] += [-by, by][n];
            }
            let open = ends.map(|e| matches!(e, End::Door(_) | End::Fin(_)));
            let (pieces, _, (half, seen)) = self.room_wall(run.at, i, along, past, open, s);
            for p in pieces {
                self.add(Kind::Room, p);
                self.out.lined += 1;
            }
            let w = Wall {
                side: [Side::Garden, Side::Right][i],
                along: i,
                at: run.at,
                lo: along[0],
                hi: along[1],
            };
            // To the middle of a wall which runs past.
            let to = |n: usize| match ends[n] {
                End::Crossing => [run.low, run.high][n],
                _ => along[n],
            };
            self.part(&w, [to(0), to(1)], [-half, half], s.clear(), seen);
            // As long as `room_guard`, which a house of models goes without, and
            // out through the glass with the end of the wall.
            if half < CORE {
                let along = [run.low.min(to(0)), run.high.max(to(1))];
                self.core(&w, along, [-CORE, CORE], s);
            }
        }
    }

    /// An inside wall and half its thickness. One leaf is finished on both
    /// sides. A stub too narrow for it is white posts. Last the same as a part:
    /// half its thickness, and what one sees from its high and its low side.
    fn room_wall(
        &self,
        at: f32,
        i: usize,
        along: Range,
        past: Range,
        open: [bool; 2],
        s: Storey,
    ) -> (Vec<Extra>, f32, (f32, [Option<Skin>; 2])) {
        let sides = [[Side::Street, Side::Garden], [Side::Left, Side::Right]][i].map(|side| Wall {
            side,
            along: i,
            at,
            lo: along[0],
            hi: along[1],
        });
        let mut stones = [0, 1].map(|n| self.faced(&sides[n], along, 0.30, s.level()));
        // One leaf has to look good from both rooms.
        if stones[0] == stones[1] && !stones[0].two_sided() {
            stones = [Stone::Walnut; 2];
        }
        let tiles = stones.map(|stone| lining(stone, along, past, s));
        let one = stones[0] == stones[1];
        // Leaves for a stub of 0.3 m are 4 mm thick at most, and five lie over
        // each other.
        let sheet = |k: &f32| one && stones[0].deep() * k < 0.01;
        if let Some(k) = tiles[0].first().map(|t| t.k).filter(|k| !sheet(k)) {
            let deep = stones[0].deep() * k;
            let half = if one { deep * 0.5 } else { deep + 0.002 };
            let shown = if one { 1 } else { 2 };
            let mut out = Vec::new();
            for n in 0..shown {
                let (w, stone) = (&sides[n], stones[n]);
                for t in &tiles[n] {
                    let yaw = w.yaw(true);
                    let behind = t.layer_on(yaw) as f32 * 0.003;
                    let at = w.point(t.along, half - behind, t.up);
                    let look = Look::Side(yaw);
                    out.push(sheet::leaf(stone, at, look, t.upright, t.k));
                }
            }
            let skin = |n: usize| {
                let t = tiles[n].first()?;
                Some(fabric::skin(stones[n], t.k, t.upright))
            };
            return (out, half, (half, [skin(1), skin(0)]));
        }
        // Finished all round, like those beside the front door.
        let k = (s.ceiling - s.floor + 0.09) / sheet::POST_HIGH;
        let half = sheet::POST_WIDE * k * 0.5;
        let [low, high] = along;
        let count = ((high - low) / (half * 2.)).ceil().max(1.);
        // A single wider one hides its excess in the wall at the corner.
        let ends = match (count > 1. || !open[1], open[0] || !open[1]) {
            (true, _) => [low + half, (high - half).max(low + half)],
            (false, false) => [high - half; 2],
            (false, true) => [(low + high) * 0.5; 2],
        };
        let posts = (0..count as usize).map(|n| {
            let t = n as f32 / (count - 1.).max(1.);
            // Where two overlap, one stands 3 mm beside the other.
            let out = (n % 2) as f32 * 0.003;
            let x = ends[0] + (ends[1] - ends[0]) * t;
            sheet::post(sides[0].point(x, out, (s.floor + s.ceiling) * 0.5), k)
        });
        let part = (half, [Some(fabric::white(k)); 2]);
        (posts.collect(), half, part)
    }

    /// What stops the player at an inside wall. It is hidden like the ones
    /// outside and need not reach the ceiling.
    fn room_guard(&mut self, run: &Span, i: usize, ends: [End; 2], level: usize) {
        // The player may brush against the marble of a stub beside a door.
        if run.high - run.low < 0.45 {
            return;
        }
        let base = level as f32 * WALL_HEIGHT;
        let mut w = Wall {
            side: [Side::Street, Side::Left][i],
            along: i,
            at: run.at,
            lo: run.low,
            hi: run.high,
        };
        // It is checked from the hall, where no furniture stands in the way.
        let [x, y, _] = w.point((run.low + run.high) * 0.5, 0.5, 0.);
        let inside = |r: Rect| r.min[0] < x && x < r.max[0] && r.min[1] < y && y < r.max[1];
        if self.plans[level].rooms.iter().any(|r| inside(r.floor)) {
            w.side = [Side::Garden, Side::Right][i];
        }
        let inset = ends.map(|e| if matches!(e, End::Door(_)) { 0. } else { 0.10 });
        let f = Field {
            along: [run.low, run.high],
            up: [base, base + 2.2],
            past: [inset[0], inset[1], 0.30, 1.50],
        };
        for t in sheet::cover(f, sheet::DECK, 0.01, 1.3)
            .into_iter()
            .flatten()
        {
            let [u, v] = sheet::DECK.map(|s| s * t.k * 0.5);
            let [u, v] = if t.upright { [v, u] } else { [u, v] };
            self.guards.push(Guard {
                wall: w,
                along: [t.along - u, t.along + u],
                up: [t.up - v, t.up + v],
                face: sheet::PANEL_DEEP * t.k * 0.5,
                middle: true,
                piece: sheet::guard(w.point(t.along, 0., t.up), i == 1, t.upright, t.k),
            });
        }
    }
}

/// The outside wall behind a wall tank and its range.
fn behind_tank(plan: &Plan, room: &Room, tank: Rect) -> Option<(Side, Range)> {
    let (axis, sign) = room.inward(plan)?;
    let far = |r: Rect| if sign > 0. { r.max[axis] } else { r.min[axis] };
    if (far(room.floor) - far(plan.house)).abs() > 0.01 {
        return None;
    }
    let side = match (axis, sign > 0.) {
        (0, false) => Side::Left,
        (0, true) => Side::Right,
        (_, false) => Side::Street,
        _ => Side::Garden,
    };
    Some((side, [tank.min[1 - axis], tank.max[1 - axis]]))
}

/// The whole outside, and the walls between the rooms.
pub(super) fn build(
    plans: &[Plan],
    choice: &Exterior,
    site: &Site,
    inside: Inside,
) -> Result<Envelope, &'static str> {
    let drop = site.drop();
    let ground = plans.first().ok_or("no floors")?;
    if plans.iter().any(|p| p.house != ground.house) {
        return Err("inconsistent floor plates");
    }
    let house = ground.house;
    // Without a garage the house stands free, like one with a detached
    // garage, and the parts for the garage are measured on it and left out.
    let parked = !ground.garage.bays.is_empty();
    let garage = if parked { ground.garage.floor } else { house };
    let attached = parked && ground.garage.path.is_none();
    let mut look = palette(choice.style);
    if let Some(floor) = choice.floor {
        look.floor = floor.stone();
    }
    if choice.pale_floor {
        look.floor = Stone::Plaster;
    }
    let levels = plans.len();
    let mut w = Work {
        plans,
        inside,
        look,
        drop,
        storeys: Vec::new(),
        out: Envelope::default(),
        guards: Vec::new(),
        glass: Vec::new(),
        faces: Default::default(),
    };
    const NO_PLATE: &str = "no floor or roof of this size";
    let plate = |stone, least, most| Plate::fit(stone, least, most).ok_or(NO_PLATE);
    let rim = |stone, p: &Plate| {
        // The next plate of the same edge, a hand's breadth farther out.
        plate(stone, grown(p.area, [0.03; 4]), grown(p.area, [0.25; 4]))
    };

    // The street floor and its terrace, then the garage and the path.
    let beside = if attached { [0.13, 0.30] } else { [0.35, 0.9] };
    let street = Plate::floor(
        look.floor,
        grown(house, [0.35, DEEP, beside[0], inside.garden.max(DEEP)]),
        grown(
            house,
            [0.9, DEEPEST, beside[1], DEEPEST.max(inside.garden + 0.5)],
        ),
    )
    .ok_or(NO_PLATE)?;
    let terrace = street.area;
    // An attached garage hides the right side.
    let hem = [HEM, HEM, if attached { -0.03 } else { HEM }, HEM];
    let (sheet, _) = w.ground(&street, hem, [0.03; 4], FLOOR).ok_or(NO_PLATE)?;
    w.open("ground floor", 0, sheet.area, FLOOR);
    w.floors(house, 0);
    // Where an attached garage stands forward of the house or behind it.
    let proud = if attached {
        without(
            [garage.min[1], garage.max[1]],
            &[[house.min[1], house.max[1]]],
        )
    } else {
        Vec::new()
    };
    // Its floor is plain plaster, which carries at the height one sees. It ends
    // inside its walls, and they go on down to the ground, unless it takes more
    // leaves to end just there.
    let gate = ground
        .doors
        .iter()
        .filter(|d| matches!(d.entrance, Entrance::Vehicle(_)))
        .find_map(|d| walls_of(garage).into_iter().find(|w| w.holds(d)));
    // The side with the doors, in the order of `grown`.
    let way = gate.map_or(1, |w| match w.side {
        Side::Left => 0,
        Side::Street => 1,
        Side::Right => 2,
        Side::Garden => 3,
    });
    let yard = |[a, b]: [f32; 2], more: f32| {
        let beside = |own: f32, x: f32| if attached { own } else { x };
        let mut least = [beside(0.02, a), a, a, a];
        let mut most = [beside(0.10, b), b, b, b + more];
        [least[way], most[way]] = drive::START;
        Plate::fit(look.ceiling, grown(garage, least), grown(garage, most))
    };
    let within = yard([0.095, OUTER - 0.01], 0.);
    let ledge = yard([0.35, 0.9], 0.3);
    let few = |p: &Option<Plate>| p.as_ref().map_or(usize::MAX, |p| p.leaves.len());
    // The ledge takes a base on at least two sides more.
    let sunk = few(&within) <= few(&ledge).saturating_add(2);
    let yard = if parked {
        if sunk { within } else { ledge }.ok_or(NO_PLATE)?
    } else {
        street.clone()
    };
    if parked {
        w.carry(&yard, GARAGE_FLOOR);
        w.open("garage", 0, yard.area, GARAGE_FLOOR);
        w.floors(garage, 0);
    }
    let slope = match site.drive {
        Drive::Down(slope) => gate.filter(|_| parked).zip(Some(slope)),
        _ => None,
    };
    if let Some((wall, slope)) = slope {
        let area = yard.area;
        let edge = [area.min[0], area.min[1], area.max[0], area.max[1]][way];
        let from = (edge - wall.at) * wall.out();
        let mut sides = [wall.lo - drive::ASIDE, wall.hi + drive::ASIDE];
        // Its kerbs go on from the walls beside the doors. The terrace of the
        // house covers the first part of an attached one.
        let mut kerbs = [OUTER - 0.01; 2];
        if attached && wall.along == 0 {
            let edge = if wall.out() < 0. {
                terrace.min
            } else {
                terrace.max
            };
            let over = (edge[1] - wall.at) * wall.out();
            if over > from {
                sides[0] = terrace.max[0] - 0.01;
                kerbs[0] = over - 0.2;
            } else {
                kerbs[0] = kerbs[0].max(over);
            }
        }
        let mut track = Track::new(ground, wall.along, wall.at, wall.out(), &slope, sides);
        track.begin(from, GARAGE_FLOOR - 0.002);
        w.out.parts.extend(track.parts(slope.leaves, kerbs));
        let pieces = track.pieces(slope.leaves, look.ceiling, kerbs);
        for (i, p) in pieces.into_iter().enumerate() {
            let flat = i < 2 * slope.leaves;
            if flat && p.collision {
                w.out.kept.push(p);
            }
            w.add(if flat { Kind::Plate } else { Kind::Base }, p);
        }
        w.out.drive = Some(track);
    }
    if let Some(path) = ground.garage.path {
        let p = plate(
            look.floor,
            grown(path, [0.10, 0.12, 0.10, 0.12]),
            grown(path, [0.9, 0.6, 0.9, 0.6]),
        )?;
        // The ends of its sheet lie under the floors on both sides.
        let (hem, more) = ([-0.03, HEM, -0.03, HEM], [0.9, 0.05, 0.9, 0.05]);
        let (sheet, z) = w.ground(&p, hem, more, PATH_FLOOR).ok_or(NO_PLATE)?;
        let (x, y) = (p.area, sheet.area);
        let seen = Rect {
            min: [x.min[0], y.min[1]],
            max: [x.max[0], y.max[1]],
        };
        w.open("path", 0, seen, PATH_FLOOR);
        w.floors(path, 0);
        for side in walls_of(p.area).iter().filter(|s| s.along == 0) {
            let inset = Wall {
                at: side.at - side.out() * 0.03,
                ..*side
            };
            w.base(
                &inset,
                [path.min[0] - 0.4, path.max[0] + 0.4],
                [0.; 2],
                z + 0.01 - look.ceiling.deep() * sheet.k,
            );
        }
    }

    // The decks and ceilings between the floors, and the roof.
    let mut heights = vec![FLOOR];
    let mut ceilings = Vec::new();
    let mut edges = vec![terrace];
    for level in 1..levels {
        let base = level as f32 * WALL_HEIGHT;
        let floor = Plate::floor(
            look.floor,
            grown(house, [0.45, DEEP, 0.45, DEEP]),
            grown(house, [0.9, DEEPEST, 0.9, DEEPEST]),
        )
        .ok_or(NO_PLATE)?;
        let sheet = w.ground(&floor, [HEM; 4], [0.03; 4], base + FLOOR);
        let (sheet, z) = sheet.ok_or(NO_PLATE)?;
        w.open("upper floor", level, sheet.area, base + FLOOR);
        w.floors(house, level);
        edges.push(floor.area);
        heights.push(base + FLOOR);
        // Sheets on top of each other from the ceiling to the floor make one
        // white edge out of the whole deck. Walnut there looked torn (HomeScout
        // 20261222-051624-099).
        let under = plate(look.ceiling, sheet.area, grown(sheet.area, [0.03; 4]))?;
        let between = Plate::edge(look.ceiling, sheet.area, grown(sheet.area, [0.03; 4]));
        let between = between.ok_or(NO_PLATE)?;
        let deep = |p: &Plate| look.ceiling.deep() * p.k;
        let high = z - deep(&sheet);
        let [thick, deep] = [deep(&under), deep(&between)];
        let below = |n: usize| high - thick - deep * n as f32 - BAND_JOINT * (n + 1) as f32;
        let [least, most] = [CEILING, HIGHEST].map(|c| base - WALL_HEIGHT + c);
        let n = (0..9).find(|&n| below(n) <= most).ok_or(NO_PLATE)?;
        let face = below(n).max(least);
        ceilings.push(face);
        // One solid deck, whose white edge has no joints.
        let deck = fabric::slab(level, sheet.area, [face, z], under.skin(look.ceiling));
        w.out.parts.push(deck);
        w.lay(&under, look.ceiling, face, true);
        // They share out what is open or doubled, so no joint is wider than
        // that.
        let joint = (high - face - thick - deep * n as f32) / (n + 1) as f32;
        for i in 0..n {
            let top = high - joint - (deep + joint) * i as f32;
            w.lay(&between.inside(i + 1), look.ceiling, top, false);
        }
    }
    let top = (levels - 1) as f32 * WALL_HEIGHT + CEILING;
    let roof = plate(
        look.roof,
        grown(house, [0.55, DEEP + 0.1, 0.55, DEEP + 0.1]),
        grown(house, [1.1, DEEPEST + 0.2, 1.1, DEEPEST + 0.2]),
    )?
    .turned();
    let below = rim(look.ceiling, &roof)?;
    let cap = lid_over(top, &below, &roof, look);
    w.plate(&below, look.ceiling, top, true);
    w.plate(&roof, look.roof, cap, false);
    ceilings.push(top);
    edges.push(roof.area);
    w.storeys = (0..levels)
        .map(|i| Storey {
            floor: heights[i],
            ceiling: ceilings[i],
            low: if i == 0 {
                -BURIED
            } else {
                ceilings[i - 1] + 0.05
            },
            high: heights.get(i + 1).map_or(cap, |f| *f) - 0.06,
        })
        .collect();
    let shelter = if parked {
        plate(
            look.roof,
            grown(garage, [if attached { 0. } else { 0.45 }, 0.6, 0.45, 0.45]),
            grown(garage, [if attached { 0.10 } else { 1. }, 1.6, 1., 1.4]),
        )?
        .turned()
    } else {
        roof.clone()
    };
    let lid = if attached {
        plate(
            look.ceiling,
            grown(shelter.area, [0., 0.03, 0.03, 0.03]),
            grown(shelter.area, [0.02, 0.25, 0.25, 0.25]),
        )?
    } else {
        rim(look.ceiling, &shelter)?
    };
    let garage_cap = lid_over(GARAGE_CEILING, &lid, &shelter, look);
    if parked {
        w.plate(&lid, look.ceiling, GARAGE_CEILING, true);
        w.plate(&shelter, look.roof, garage_cap, false);
    }

    // Inside walls which run out through the glass: the axis along them,
    // their line and their outer end.
    let mut runs: Vec<Vec<(usize, f32, f32)>> = vec![Vec::new(); levels];
    // Outside walls of every floor, the glass first.
    let past = |r: &Rect, side: &Wall| {
        let line = if side.out() < 0. { r.min } else { r.max };
        (line[1 - side.along] - side.at) * side.out()
    };
    let reach = |level: usize, side: &Wall| {
        past(&edges[level], side).min(past(&edges[level + 1], side)) - 0.10
    };
    let reaches = walls_of(house).map(|side| reach(0, &side));
    for (level, plan) in plans.iter().enumerate() {
        let s = w.storeys[level];
        let [_, pier] = w.pier(s);
        let (jamb, small) = (w.jamb(s), w.small(s));
        let sides = walls_of(house);
        let laid = sides.map(|side| {
            let mut closed = Vec::new();
            if level == 0 && attached && side.side == Side::Right {
                closed.push([garage.min[1] - 0.15, garage.max[1] + 0.15]);
            }
            let drive = closed.first().copied();
            let want = choice.windows(level, side.side);
            let most = want == Windows::Most;
            let mut kept = Vec::new();
            for (i, room) in plan.rooms.iter().enumerate() {
                if !side.touches(room.floor) {
                    continue;
                }
                let zone = [room.floor.min[side.along], room.floor.max[side.along]];
                let tank = inside.tanks.iter().any(|t| (t.0, t.1) == (level, i));
                let tank = tank.then(|| shade(plan, room, &side)).flatten();
                closed.extend(tank);
                let case = (level, room.floor, side.side);
                if !most && inside.cases.contains(&case) {
                    closed.push(zone);
                }
                let own = shut(plan, room, &side, want).into_iter().chain(tank);
                let garage = drive.is_some_and(|g| g[0] <= zone[0] && zone[1] <= g[1]);
                if most && !garage && own.count() > 0 {
                    kept.push((i, zone));
                }
            }
            let size = Rhythm {
                pier,
                reach: reach(level, &side),
                jamb,
                small,
                storey: s,
            };
            let laid = bays(plan, &side, want, &closed, size);
            let open = |z: Range| {
                let mut panes = laid.glass.iter();
                panes.any(|g| g[0].max(z[0]) < g[1].min(z[1]) - 0.01)
            };
            let kept = kept.into_iter().filter(|k| !open(k.1));
            w.out.closed.extend(kept.map(|k| (level, k.0, side.side)));
            laid
        });
        let touches = |i: usize, x: f32| {
            laid[i]
                .glass
                .iter()
                .any(|g| g.iter().any(|v| (v - x).abs() < pier))
        };
        for (i, side) in sides.iter().enumerate() {
            // A corner needs its pier as soon as one side of it is glass.
            let corners = [side.lo, side.hi].map(|x| {
                let j = if side.along == 0 {
                    if x == house.min[0] { 2 } else { 3 }
                } else if x == house.min[1] {
                    0
                } else {
                    1
                };
                touches(i, x) || touches(j, side.at)
            });
            let behind: Vec<Range> = inside
                .tanks
                .iter()
                .filter(|t| t.0 == level)
                .filter_map(|t| behind_tank(plan, &plan.rooms[t.1], t.2))
                .filter(|t| t.0 == side.side)
                .map(|t| t.1)
                .collect();
            w.face(side, s, &laid[i], corners, &behind);
            for &[x, out, _] in &laid[i].runs {
                runs[level].push((1 - side.along, x, side.at + side.out() * out));
            }
            let glass: f32 = laid[i].glass.iter().map(|g| g[1] - g[0]).sum();
            w.out.notes.push(format!(
                "level {} {:?} wall {:.1} m of glass in {} bays",
                level + 1,
                side.side,
                glass,
                laid[i].glass.len()
            ));
        }
    }
    w.panes(house);
    for (i, side) in walls_of(house).into_iter().enumerate() {
        let size = Rhythm {
            pier: w.pier(w.storeys[0])[1],
            reach: reaches[i],
            jamb: w.jamb(w.storeys[0]),
            small: w.small(w.storeys[0]),
            storey: w.storeys[0],
        };
        let b = bays(ground, &side, Windows::None, &[], size);
        w.guard(&side, &b.doors, levels, 0.);
        w.guard_posts(&side, &b.posts);
    }

    // The garage has stone on both sides and posts between its doors.
    let s = Storey {
        floor: GARAGE_FLOOR,
        ceiling: GARAGE_CEILING,
        low: -BURIED,
        high: garage_cap - 0.06,
    };
    let mut plain = ground.clone();
    plain.rooms.clear();
    let posts = walls_of(garage).map(|side| {
        let size = Rhythm {
            pier: w.pier(s)[1],
            reach: 0.,
            jamb: w.jamb(s),
            small: w.small(s),
            storey: s,
        };
        (side, bays(&plain, &side, Windows::None, &[], size).posts)
    });
    // How far the stone of a side runs on to cover the post on its corner.
    let around = |side: &Wall, x: f32| {
        let post = posts
            .iter()
            .filter(|(q, _)| q.at == x && q.along != side.along);
        post.flat_map(|(_, posts)| posts)
            .filter(|f| (f[0] - side.at).abs() < 0.01)
            .map(|f| f[1] - 0.025 - (OUTER - 0.01))
            .fold(0., f32::max)
    };
    for side in walls_of(garage).into_iter().filter(|_| parked) {
        // The base goes down there, or the floor of the house or the path lies
        // in front.
        let level = match (sunk, side.side, ground.garage.path) {
            (false, ..) => [f32::NEG_INFINITY, f32::INFINITY],
            (true, Side::Left, Some(path)) => [path.min[1] - 0.15, path.max[1] + 0.15],
            (true, Side::Left, None) => [terrace.min[1] + BACK, terrace.max[1] - BACK],
            _ => [0.; 2],
        };
        let parts = if attached && side.side == Side::Left {
            let part = |r: &Range| Wall {
                lo: r[0],
                hi: r[1],
                ..side
            };
            let parts = proud.iter().map(part);
            parts.filter(|w| w.hi - w.lo > 0.1).collect()
        } else {
            vec![side]
        };
        for side in parts {
            let size = Rhythm {
                pier: w.pier(s)[1],
                reach: 0.,
                jamb: w.jamb(s),
                small: w.small(s),
                storey: s,
            };
            let b = bays(&plain, &side, Windows::None, &[], size);
            let long = Wall {
                lo: side.lo - around(&side, side.lo),
                hi: side.hi + around(&side, side.hi),
                ..side
            };
            if b.vehicles {
                // One board runs behind all of the posts, or one behind each
                // bay from post to post.
                let mut b = b.clone();
                b.fins.clear();
                w.face(&long, s, &b, [false; 2], &[]);
                w.garage(&side, &b.doors, s);
            } else {
                w.shed(&side, &long, s, &b.doors, level);
            }
            w.guard(&side, &b.doors, 1, (TOP - s.high).max(0.));
            w.guard_posts(&side, &b.posts);
        }
    }
    for level in 0..levels {
        let s = w.storeys[level];
        let runs = std::mem::take(&mut runs[level]);
        w.rooms(level, s, &runs);
    }
    w.finish_guards(levels);

    // The base.
    // Its top ends inside the edge of the floor stone, whatever its thickness.
    let under = |top: f32, p: &Plate| top + 0.01 - look.floor.deep() * p.k;
    // The garage stone runs down behind its base. Where it goes down to the
    // ground itself, only the side of the doors has a base, right in front of
    // it, and none if a drive goes down there.
    let shed = {
        let stone = grown(garage, [OUTER + 0.02; 4]);
        let mut edge = if sunk {
            stone
        } else {
            grown(yard.area, [-BACK; 4])
        };
        for i in 0..2 {
            edge.min[i] = edge.min[i].min(stone.min[i]);
            edge.max[i] = edge.max[i].max(stone.max[i]);
        }
        if attached {
            edge.min[0] = stone.min[0];
        }
        edge
    };
    let mut edge = grown(terrace, [-BACK; 4]);
    if attached {
        // Up to the stone beside the garage.
        edge.max[0] = house.max[0] + 0.11;
    }
    for side in walls_of(edge) {
        let mut covered = Vec::new();
        if attached && side.side == Side::Right {
            covered.push([shed.min[1] + 0.03, shed.max[1] - 0.03]);
        }
        for along in without([side.lo, side.hi], &covered) {
            let behind = |x: f32| {
                let beside = covered.iter().any(|c| c.contains(&x));
                if beside {
                    covered[0][1] - covered[0][0]
                } else {
                    0.
                }
            };
            w.base(&side, along, along.map(behind), under(FLOOR, &street));
        }
    }
    for side in walls_of(shed).into_iter().filter(|_| parked) {
        let doors = gate.is_some_and(|w| w.side == side.side);
        if sunk && (!doors || slope.is_some()) {
            continue;
        }
        if !(attached && side.side == Side::Left) {
            w.base(
                &side,
                [side.lo, side.hi],
                [0.; 2],
                under(GARAGE_FLOOR, &yard),
            );
            continue;
        }
        for &[a, b] in &proud {
            // Under the house it is out of sight.
            let on = |x: f32| {
                if x > house.min[1] && x < house.max[1] {
                    3.
                } else {
                    0.
                }
            };
            // The corners of the garage belong to its street and garden base.
            let along = [
                if a == garage.min[1] {
                    side.lo
                } else {
                    a - 0.25
                },
                if b == garage.max[1] {
                    side.hi
                } else {
                    b + 0.25
                },
            ];
            w.base(&side, along, along.map(on), under(GARAGE_FLOOR, &yard));
        }
    }
    let door = ground
        .doors
        .iter()
        .find(|d| matches!(d.entrance, Entrance::Front(_)));
    if let Some(d) = door {
        let steps = style::steps(
            d.span.center()[0],
            terrace.min[1],
            terrace.min[1] + 0.35,
            drop,
        );
        let foot = -drop - UNDERGROUND;
        for p in steps {
            w.add(Kind::Step, p);
            if let Some(step) = fabric::step(&p, foot, terrace.min[1] + BACK + 0.1) {
                w.out.parts.push(step);
            }
        }
        w.entrance(d);
    }

    // Survey points on the finished decks.
    for (level, plan) in plans.iter().enumerate() {
        let inner = (level == 0 && parked).then_some(garage);
        for area in std::iter::once(plan.house).chain(inner) {
            for x in [area.min[0] + 0.45, area.max[0] - 0.45] {
                for y in [area.min[1] + 0.45, area.max[1] - 0.45] {
                    w.floor([x, y], level);
                }
            }
        }
        for room in &plan.rooms {
            w.floor(room.floor.center(), level);
        }
        if levels > 1 {
            w.floor(LANDING.center(), level);
        }
        if let Some(path) = plan.garage.path.filter(|_| level == 0) {
            w.floor(path.center(), level);
        }
        for door in &plan.doors {
            let along = usize::from(door.span.axis == Axis::Y);
            for offset in [-0.35, 0., 0.35] {
                let mut at = door.span.center();
                at[along] += offset;
                w.out.probes.push(Sample {
                    at,
                    check: Check::Door,
                    level,
                    across: None,
                });
            }
        }
    }
    // A corner beside a door may be filled by the marble and its guard.
    let solid: Vec<_> = w
        .out
        .pieces
        .iter()
        .filter(|p| p.collision)
        .filter_map(facade::bounds)
        .map(|b| b.1)
        .collect();
    w.out.probes.retain(|p| {
        let z = p.level as f32 * WALL_HEIGHT + 0.03;
        let [x, y] = p.at;
        p.across.is_some()
            || !solid.iter().any(|[a, b]| {
                (a[0]..b[0]).contains(&x) && (a[1]..b[1]).contains(&y) && (a[2]..b[2]).contains(&z)
            })
    });
    w.out.ceilings = (0..levels)
        .map(|i| w.storeys[i].ceiling - i as f32 * WALL_HEIGHT - cloth::UNDER)
        .collect();
    let [
        guard,
        plate,
        glass,
        pier,
        outside,
        inside,
        room,
        base,
        step,
        door,
    ] = w.out.tally;
    w.out.notes.push(format!(
        "finished shell of {} pieces: {guard} hidden walls, {plate} floor and roof leaves, {glass} panes, {pier} piers, {outside} outer and {inside} inner leaves, {room} for the inside walls, {base} base leaves, {step} steps, {door} door leaves",
        w.out.pieces.len()
    ));
    // As they went in, since some of them stop the player by now.
    let same = |g: &Extra| {
        let mut all = w.out.pieces.iter();
        all.find(|p| p.model == g.model && p.at == g.at).copied()
    };
    let fitted = w.glass.iter().filter_map(same).collect();
    w.out.front.fit(fitted);
    Ok(w.out)
}
