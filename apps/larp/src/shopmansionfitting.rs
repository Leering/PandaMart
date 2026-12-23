//! Rules for the furniture of every room a player can draw. The geometry
//! here is worked out again from the finished poses, not taken from `rooms`.
use super::super::Role;
use super::super::furnitureplan as catalog;
use super::super::mansionplan::{
    Axis, Design, Entrance, Plan, Rect, RoomDoor, RoomKind, Side,
    edit::{Edge, LANDING, Layout},
    reef,
};
use super::budget::Want;
use super::choice::Style;
use super::collection::{self, Collection};
use super::furnish::FitIssue;
use super::house::{self, Choices, FULL, House, tests::control};
use super::interior::{self, Feature, Furniture, Interior, Material, RoomChoice};
use super::property::{Dice, alike, blocked, drawings, drawn, leaving, reflected};
use super::rooms::{self, Arranged, Bare, Fitted, Item, Pose, Rooms, Step, Wall};
use super::sheet::{self, Stone};
use super::{
    Extra, MAX_CLOSED, ORIGIN, WALL_HEIGHT, cloth, facade, furnish, mm3, refit, sets, site::Site,
};
use std::f32::consts::PI;

const KINDS: [RoomKind; 14] = [
    RoomKind::Living,
    RoomKind::Dining,
    RoomKind::Kitchen,
    RoomKind::Bedroom,
    RoomKind::Bathroom,
    RoomKind::Dressing,
    RoomKind::Study,
    RoomKind::Library,
    RoomKind::Cinema,
    RoomKind::Gym,
    RoomKind::Bar,
    RoomKind::Vault,
    RoomKind::Empty,
    RoomKind::Aquarium,
];

/// Metres over the deck. Where the furniture stands plays no part here.
const FOOTING: rooms::Footing = rooms::Footing {
    stand: 0.018,
    rug: 0.034,
    low: 0.019,
};

type Point = [f32; 2];
type Point3 = [f32; 3];

/// One room in a corner of a house: rear left if its door is in the front or
/// the right wall, otherwise front right.
fn one(kind: RoomKind, size: Point, door: RoomDoor, edge: Edge, offset: f32) -> Option<Vec<Plan>> {
    let design = Design::default();
    let mut l = Layout::blank(34, 18, design.garage);
    let mut p = Layout::from_design(&design).unwrap().rooms[0];
    (p.room.spec.kind, p.room.spec.door) = (kind, door);
    (p.door_edge, p.offset_m) = (edge, offset);
    let ([left, front], [right, rear]) = (l.house.min, l.house.max);
    p.room.floor = if at_the_rear(edge) {
        Rect::between([left, rear - size[1]], [left + size[0], rear])
    } else {
        Rect::between([right - size[0], front], [right, front + size[1]])
    };
    l.rooms.push(p);
    l.plan().ok().map(|p| vec![p])
}

fn at_the_rear(door: Edge) -> bool {
    matches!(door, Edge::Front | Edge::Right)
}

fn styled(style: Style, choice: RoomChoice) -> Interior {
    let mut out = Interior::default();
    out.style = Some(style);
    assert!(out.set_room(0, 0, choice));
    out
}

fn with(furniture: Furniture) -> RoomChoice {
    RoomChoice {
        furniture,
        ..RoomChoice::default()
    }
}

/// A shell without windows, as high as the top floor of every house.
fn open() -> Bare {
    Bare {
        ceilings: vec![3.505],
        ..Bare::default()
    }
}

/// A piece seen from above as a polygon, with its height.
struct Shape {
    outline: Vec<Point>,
    z: [f32; 2],
}

fn shape(p: &Extra, round: bool) -> Shape {
    let [low, high] = rooms::bounds(p).unwrap();
    let z = [low[2], high[2]];
    let outline = if round {
        let m = rooms::box_of(p.model).unwrap();
        let side = |i: usize| (m.max[i] - m.min[i]) * 0.5 * p.scale;
        let r = side(0).max(side(1));
        let c = [0, 1].map(|i| (low[i] + high[i]) * 0.5);
        (0..24)
            .map(|i| {
                let (s, k) = (i as f32 * PI / 12.).sin_cos();
                [c[0] + r * k, c[1] + r * s]
            })
            .collect()
    } else if p.tilt == 0. && p.pitch == 0. {
        let m = rooms::box_of(p.model).unwrap();
        let (s, c) = p.heading.to_radians().sin_cos();
        [
            [m.min[0], m.min[1]],
            [m.max[0], m.min[1]],
            [m.max[0], m.max[1]],
            [m.min[0], m.max[1]],
        ]
        .map(|[x, y]| {
            let [x, y] = [x * p.scale, y * p.scale];
            [
                p.at[0] - ORIGIN[0] + c * x - s * y,
                p.at[1] - ORIGIN[1] + s * x + c * y,
            ]
        })
        .to_vec()
    } else {
        let [[a, b, _], [c, d, _]] = [low, high];
        vec![[a, b], [c, b], [c, d], [a, d]]
    };
    Shape { outline, z }
}

/// Across which axis a painting or a mirror is thin.
fn thin(p: &Extra) -> Option<usize> {
    let [a, b] = rooms::bounds(p)?;
    let by = |i: usize| b[i] - a[i];
    let i = usize::from(by(1) < by(0));
    (by(i) < 0.2 && by(1 - i) > 0.4 && by(2) > 0.5).then_some(i)
}

fn flat(r: Rect) -> Vec<Point> {
    let ([a, b], [c, d]) = (r.min, r.max);
    vec![[a, b], [c, b], [c, d], [a, d]]
}

/// The area two convex outlines share, by cutting one along the other.
fn shared(a: &[Point], b: &[Point]) -> f32 {
    let mut rest = a.to_vec();
    for i in 0..b.len() {
        let (p, q) = (b[i], b[(i + 1) % b.len()]);
        let side = |v: Point| (q[0] - p[0]) * (v[1] - p[1]) - (q[1] - p[1]) * (v[0] - p[0]);
        let mut next = Vec::new();
        for j in 0..rest.len() {
            let (u, v) = (rest[j], rest[(j + 1) % rest.len()]);
            let (du, dv) = (side(u), side(v));
            if du >= 0. {
                next.push(u);
            }
            if (du >= 0.) != (dv >= 0.) {
                let t = du / (du - dv);
                next.push([u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t]);
            }
        }
        rest = next;
    }
    let n = rest.len();
    let twice: f32 = (0..n)
        .map(|i| {
            let (u, v) = (rest[i], rest[(i + 1) % n]);
            u[0] * v[1] - u[1] * v[0]
        })
        .sum();
    twice * 0.5
}

/// From a point to an outline, 0 inside.
fn away(p: Point, outline: &[Point]) -> f32 {
    let n = outline.len();
    let mut inside = true;
    let mut least = f32::INFINITY;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let (e, d) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        inside &= e[0] * d[1] - e[1] * d[0] >= 0.;
        let t = ((d[0] * e[0] + d[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0., 1.);
        least = least.min((d[0] - e[0] * t).hypot(d[1] - e[1] * t));
    }
    if inside { 0. } else { least }
}

/// Whether a panel closes the front of a unit and hangs on no wall. All of it
/// is then over that unit.
fn closes(a: &Arranged, p: &Item) -> bool {
    let unit = p.needs.filter(|_| p.part.is_hung() && p.part.inside);
    let unit = unit.map(|j| &a.items[j]).filter(|u| u.part.stands());
    unit.is_some_and(|u| {
        let [panel, unit] = [p, u].map(|i| shape(&i.piece(0, FOOTING).prop, i.part.round));
        let mut ends = panel.outline.iter();
        ends.all(|&q| away(q, &unit.outline) == 0.)
    })
}

/// Check one step of an arrangement against its room, which is `high` metres
/// from the deck to the ceiling. `why` names the room.
fn check(
    (plan, r, high): (&Plan, Rect, f32),
    a: &Arranged,
    least: u8,
    tank: Option<Rect>,
    panes: &[Rect],
    why: &str,
) {
    let items = a.from(least);
    let props: Vec<Extra> = items.iter().map(|p| p.piece(0, FOOTING).prop).collect();
    let here = |j: usize| items.iter().any(|p| std::ptr::eq(*p, &a.items[j]));
    let shapes: Vec<Shape> = items
        .iter()
        .zip(&props)
        .map(|(p, e)| shape(e, p.part.round))
        .collect();
    let name = |i: usize| items[i].part.model.name;
    let stands: Vec<usize> = (0..items.len())
        .filter(|&i| items[i].part.stands())
        .collect();
    for (i, p) in items.iter().enumerate() {
        let s = &shapes[i];
        let hung = p.part.is_hung();
        // Clear of the walls, or on the finished face of one.
        let by = if p.part.stands() {
            0.19
        } else if hung && p.part.model.name.contains("_gate_") {
            // The feature wall of thick boards, let into the wall behind it.
            0.05
        } else if hung {
            0.14
        } else {
            0.10
        };
        for q in &s.outline {
            for a in 0..2 {
                let ok = r.min[a] + by < q[a] && q[a] < r.max[a] - by;
                assert!(ok, "{why}: {} leaves the room at {q:?}", name(i));
            }
        }
        // A lamp hangs from the ceiling, over a table if a player would walk
        // into it. A rug shows 20 mm of its pile over the marble, or more if
        // it is thicker than that and lies on the marble itself.
        // Anything else stays between the two, and only what hangs on a wall
        // may end behind the ceiling.
        let c = [0, 1].map(|a| {
            let all = s.outline.iter().map(|q| q[a]);
            all.sum::<f32>() / s.outline.len() as f32
        });
        let over = stands.iter().any(|&j| away(c, &shapes[j].outline) == 0.);
        let [low, top] = match p.part.pose {
            Pose::Ceiling => [if over { 1.4 } else { 2. }, high],
            Pose::Rug => [0.0189, 0.11],
            _ if hung => [0.01, high + 0.09],
            _ => [0.01, high],
        };
        let touches = match p.part.pose {
            // The leaves of a ceiling are up to 15 mm apart in height.
            Pose::Ceiling => s.z[1] > high - 0.0151,
            Pose::Rug => s.z[1] > 0.0379 && s.z[0] < 0.0341,
            _ => true,
        };
        assert!(
            s.z[0] > low && s.z[1] < top + 0.0001 && touches,
            "{why}: {} {:?} under {high}",
            name(i),
            s.z
        );
        if hung && !closes(a, p) {
            // On a wall which has neither a door nor a window behind it.
            let gap = |a: usize| {
                let far = |m: f32| {
                    s.outline
                        .iter()
                        .map(|q| (q[a] - m).abs())
                        .fold(9., f32::min)
                };
                far(r.min[a]).min(far(r.max[a]))
            };
            let a = usize::from(gap(1) < gap(0));
            assert!(gap(a) < 0.25, "{why}: {} hangs in the air", name(i));
            let [low, high] =
                [f32::min, f32::max].map(|f| s.outline.iter().map(|q| q[1 - a]).reduce(f).unwrap());
            let at = s.outline[0][a];
            for d in &plan.doors {
                let along = usize::from(d.span.axis == Axis::Y);
                let here = along == 1 - a && (d.span.at - at).abs() < 0.5;
                let over = d.span.low < high && low < d.span.high;
                assert!(!(here && over), "{why}: {} over a door", name(i));
            }
            for g in panes {
                let here = g.min[a] - 0.5 < at && at < g.max[a] + 0.5;
                let over = g.min[1 - a] < high && low < g.max[1 - a];
                let long = g.max[1 - a] - g.min[1 - a] > 0.4;
                assert!(!(here && over && long), "{why}: {} over a window", name(i));
            }
        }
        // Whatever it stands on or belongs to is there.
        for (wanted, found) in [(p.part.needs, p.needs), (p.part.twin, p.twin)] {
            let alone = wanted.is_some() && !found.is_some_and(here);
            assert!(!alone, "{why}: {} alone", name(i));
        }
    }
    for (n, &i) in stands.iter().enumerate() {
        for d in &plan.doors {
            let front = shared(&shapes[i].outline, &flat(reef::approach(d)));
            assert!(front < 0.012, "{why}: {} before a door, {front}", name(i));
        }
        if let Some(t) = tank {
            assert!(
                shared(&shapes[i].outline, &flat(t)) < 0.002,
                "{why}: {} in the tank",
                name(i)
            );
        }
        for &j in &stands[..n] {
            let (s, t) = (&shapes[i], &shapes[j]);
            let inside = |p: &Item, q: &Item| {
                p.part.inside && p.needs.is_some_and(|k| std::ptr::eq(&a.items[k], q))
            };
            let level = s.z[0] < t.z[1] && t.z[0] < s.z[1];
            if level && !inside(items[i], items[j]) && !inside(items[j], items[i]) {
                let common = shared(&s.outline, &t.outline);
                assert!(
                    common < 0.002,
                    "{why}: {} in {}, {common}",
                    name(i),
                    name(j)
                );
            }
        }
    }
    // Fewer pieces of the same set only leave more space.
    if least > 0 && items.len() < a.items.len() {
        return;
    }
    let outline = |i: &usize| shapes[*i].outline.clone();
    let blocks: Vec<Vec<Point>> = stands.iter().map(outline).chain(tank.map(flat)).collect();
    // The core of the set or a seat at it, and then every main piece.
    let core = |p: &Item| p.part.drop >= 7;
    let goals = stands.iter().filter(|&&i| {
        let at = items[i].needs.map(|j| &a.items[j]);
        core(items[i]) || at.is_some_and(core)
    });
    let goals: Vec<_> = goals.map(outline).collect();
    let found = entered(plan, r, &blocks, 0.43, &goals);
    let found = found.map(|f| goals.is_empty() || f.contains(&true));
    assert_eq!(found, Some(true), "{why}: no way in");
    let main = stands.iter().filter(|&&i| items[i].part.drop == 10);
    let main: Vec<_> = main.map(outline).collect();
    let found = entered(plan, r, &blocks, 0.26, &main).unwrap();
    assert!(!found.contains(&false), "{why}: nobody gets to {found:?}");
}

/// Seats which one uses from every side.
const STOOLS: [&str; 7] = [
    "mint_footstool_01a",
    "prop_am_bench_int_01a",
    "prop_am_bench_int_08a",
    "prop_am_bench_int_11a",
    "prop_am_piano_bench_01a",
    "prop_am_table_makeup_stool_01a",
    "prop_am_weight_bench_01b",
];

/// Which way along its own Y one looks from a seat with a back. The sofa of
/// the yachts has its back on the other side than all the rest (HomeScout
/// 20261222-202246-616).
fn front_of(name: &str) -> Option<f32> {
    let words = ["chair", "sofa", "seat", "stool", "bench"];
    let seat = words.iter().any(|w| name.contains(w)) && !STOOLS.contains(&name);
    let front = if name == "mint_yacht_seat_01a" {
        1.
    } else {
        -1.
    };
    seat.then_some(front)
}

/// Every seat in every set looks at the middle of its group and never at a wall
/// close before it. The middle is its table, the screen, the tank, or else the
/// larger pieces around it.
#[test]
fn every_seat_looks_at_its_group_and_not_at_a_wall() {
    use super::salon::Kind;
    /// Metres before a seat. A sofa turned to the wall had 1.1.
    const FREE: f32 = 1.5;
    let (mut seats, mut wrong) = (0, Vec::new());
    let mut check = |set: &rooms::Set, tank: bool, around: &[&rooms::Part], what: String| {
        let size = set.least.map(|v| if v == 0. { 5. } else { v });
        let half = size.map(|v| v * 0.5);
        let space = rooms::Space {
            half,
            glass: half[1] - 2.,
            high: 3.487,
        };
        let place = |p: &rooms::Part| rooms::lay(p, space, false, 0.).body;
        let turned = |yaw: f32| yaw.to_radians().sin_cos();
        for (i, p) in set.parts.iter().enumerate() {
            let Some(front) = front_of(p.model.name).filter(|_| p.stands()) else {
                continue;
            };
            seats += 1;
            let own = place(p);
            let table = p.needs.map(|j| &set.parts[usize::from(j)]);
            let screen = set.parts.iter().find(|q| q.pose == Pose::Screen);
            let to = if let Some(t) = table.filter(|t| t.stands()) {
                // The nearest place at its edge, or the middle of a round one.
                let t_at = place(t);
                let (s, k) = turned(t_at.yaw);
                let by = [0, 1].map(|n| own.middle[n] - t_at.middle[n]);
                let by = [by[0] * k + by[1] * s, by[1] * k - by[0] * s];
                let by = [0, 1].map(|n| {
                    let edge = if t.round { 0. } else { t_at.half[n] };
                    by[n].clamp(-edge, edge)
                });
                [
                    t_at.middle[0] + by[0] * k - by[1] * s,
                    t_at.middle[1] + by[0] * s + by[1] * k,
                ]
            } else if let Some(s) = screen {
                place(s).middle
            } else if tank {
                [0., space.glass]
            } else {
                let rest = set.parts.iter().enumerate().filter(|&(j, _)| j != i);
                let mut large: Vec<&rooms::Part> = rest.map(|(_, q)| q).collect();
                if !around.is_empty() {
                    large = around.to_vec();
                }
                large.retain(|q| q.stands() && q.drop >= 6);
                let large: Vec<_> = large.into_iter().map(|q| place(q).middle).collect();
                assert!(!large.is_empty(), "{what}: {} is alone", p.model.name);
                [0, 1].map(|n| large.iter().map(|q| q[n]).sum::<f32>() / large.len() as f32)
            };
            let to = [0, 1].map(|n| to[n] - own.middle[n]);
            let (s, k) = turned(own.yaw);
            let out = [-s * front, k * front];
            let facing = (out[0] * to[0] + out[1] * to[1]) / to[0].hypot(to[1]);
            // Straight on to the wall of the smallest room for the set.
            let free = |n: usize| (half[n] - own.middle[n] * out[n].signum()) / out[n].abs();
            let free = free(0).min(free(1));
            let hall = set.least[0] == 0.;
            if facing < 0.6 || !hall && free < FREE {
                let name = p.model.name;
                wrong.push(format!(
                    "{what}: {name} {facing:.2}, {free:.1} m to the wall"
                ));
            }
        }
    };
    for style in Style::ALL {
        for full in [false, true] {
            for kind in KINDS {
                for (n, set) in sets_of(kind, false, style, full).into_iter().enumerate() {
                    let what = format!("{kind:?} {} {full} {n}", style.id());
                    check(set, kind == RoomKind::Aquarium, &[], what);
                }
            }
            let what = format!("before the table {} {full}", style.id());
            check(sets::before_table(style, full), true, &[], what);
        }
        let halls = [
            Kind::Entry,
            Kind::Grand,
            Kind::Ends,
            Kind::Lounge,
            Kind::Chairs,
            Kind::Console,
            Kind::Art,
            Kind::Statue,
            Kind::Figure,
            Kind::Piano,
            Kind::Light,
            Kind::Plant,
        ];
        for kind in halls {
            // The chairs behind the ends of the curved sofa belong to its group.
            let around = match kind {
                Kind::Ends => sets::hall(Kind::Grand, style).parts,
                _ => &[],
            };
            let around = around.iter().filter(|q| front_of(q.model.name).is_none());
            let around: Vec<_> = around.collect();
            let what = format!("hall {kind:?} {}", style.id());
            check(sets::hall(kind, style), false, &around, what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(seats > 250, "{seats}");
}

/// Seats look at the table they stand around.
fn check_seats(a: &Arranged, why: &str) {
    let named = |p: &Item, what: &str| p.part.stands() && p.part.model.name.contains(what);
    let place = |p: &Item| {
        let prop = p.piece(0, FOOTING).prop;
        let [low, high] = rooms::bounds(&prop).unwrap();
        (low, high, prop.heading)
    };
    let low = a.items.iter().find(|p| named(p, "coffee"));
    for p in a.items.iter().filter(|p| p.part.stands()) {
        let Some(front) = front_of(p.part.model.name) else {
            continue;
        };
        let Some(table) = p.needs.map(|i| &a.items[i]).or(low) else {
            continue;
        };
        let (min, max, _) = place(table);
        let (low, high, heading) = place(p);
        let (s, k) = heading.to_radians().sin_cos();
        let to = [0, 1].map(|i| {
            let c = (low[i] + high[i]) * 0.5;
            if table.part.round {
                (min[i] + max[i]) * 0.5 - c
            } else {
                c.clamp(min[i], max[i]) - c
            }
        });
        let facing = front * (k * to[1] - s * to[0]) / to[0].hypot(to[1]);
        assert!(facing > 0.6, "{why}: {} looks away", p.part.model.name);
    }
}

/// Which goals a disc gets up to from the door, on a grid of its own. None
/// if it cannot get from one door to another.
fn entered(
    plan: &Plan,
    r: Rect,
    blocks: &[Vec<Point>],
    radius: f32,
    goals: &[Vec<Point>],
) -> Option<Vec<bool>> {
    const STEP: f32 = 0.05;
    let n = [0, 1].map(|a| ((r.max[a] - r.min[a]) / STEP) as usize);
    let at = |i: usize, j: usize| [r.min[0] + i as f32 * STEP, r.min[1] + j as f32 * STEP];
    let around: Vec<[Point; 2]> = blocks
        .iter()
        .map(|b| {
            [f32::min, f32::max].map(|f| [0, 1].map(|a| b.iter().map(|q| q[a]).reduce(f).unwrap()))
        })
        .collect();
    let free = |q: Point| {
        (0..2).all(|a| q[a] - r.min[a] > 0.15 + radius && r.max[a] - q[a] > 0.15 + radius)
            && !blocks.iter().zip(&around).any(|(b, [low, high])| {
                (0..2).all(|a| low[a] - radius < q[a] && q[a] < high[a] + radius)
                    && away(q, b) <= radius
            })
    };
    let mine = plan.doors.iter().filter(|d| {
        let c = d.span.center();
        (0..2).all(|a| r.min[a] - 0.01 <= c[a] && c[a] <= r.max[a] + 0.01)
    });
    let starts: Vec<Point> = mine
        .map(|d| {
            let mut c = d.span.center();
            let a = usize::from(d.span.axis == Axis::X);
            c[a] += if (c[a] - r.min[a]).abs() < 0.01 {
                0.65
            } else {
                -0.65
            };
            c
        })
        .collect();
    let first = *starts.first()?;
    let mut seen = vec![false; (n[0] + 1) * (n[1] + 1)];
    let cell = |q: Point| {
        let i = [0, 1].map(|a| ((q[a] - r.min[a]) / STEP).round() as usize);
        i[1] * (n[0] + 1) + i[0]
    };
    let mut next = vec![cell(first)];
    while let Some(c) = next.pop() {
        let (i, j) = (c % (n[0] + 1), c / (n[0] + 1));
        if seen[c] || !free(at(i, j)) {
            continue;
        }
        seen[c] = true;
        for (a, b) in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] {
            next.push(b * (n[0] + 1) + a);
        }
    }
    let near = |goal: &Vec<Point>| {
        let mut all = (0..=n[1]).flat_map(|j| (0..=n[0]).map(move |i| (i, j)));
        all.any(|(i, j)| seen[j * (n[0] + 1) + i] && away(at(i, j), goal) < radius + 0.45)
    };
    let joined = starts.iter().all(|&s| seen[cell(s)]);
    joined.then(|| goals.iter().map(near).collect())
}

/// The most light on the foot of a wall on the storey above, and on the one
/// below. Both are 1.6 times what a white wall may get, because the walls of a
/// house are of travertine or darker (`lights::more_on`).
const THROUGH: [f32; 2] = [2240., 1120.];

/// Whether a lamp leaves the other storeys alone. It lights only what faces
/// it, so of those only the feet of the walls, over the next deck and down
/// on the floor below. On a wall the light is brightest where it stands
/// 0.71 of the height away, with 0.385 of the power over the square of the
/// height.
fn spares(z: f32, range: f32, power: f32) -> bool {
    let [up, down] = THROUGH;
    z + range < WALL_HEIGHT || far(WALL_HEIGHT - z, power) < up && far(z + 0.5, power) < down
}

fn far(deep: f32, power: f32) -> f32 {
    0.385 * power / (deep * deep)
}

/// The set of a room in both its looks or arrangements, which are often the
/// same, or the one before an aquarium on its table.
fn sets_of(kind: RoomKind, table: bool, style: Style, full: bool) -> [&'static rooms::Set; 2] {
    if table {
        [sets::before_table(style, full); 2]
    } else {
        let row = sets::in_a_row(kind, style, full);
        let second = row.unwrap_or_else(|| sets::set_with(kind, style, full, true));
        [sets::set(kind, style, full), second]
    }
}

#[test]
fn every_set_names_recorded_models_and_whole_groups() {
    let table = (RoomKind::Aquarium, true);
    let mut smaller = 0;
    for m in sets::MODELS {
        // Those which are not on sale have their own records.
        let Some(kind) = catalog::kind_of(mm3(m.name)) else {
            continue;
        };
        let corners = catalog::footprint(catalog::Placement {
            kind,
            x: 0.,
            y: 0.,
            heading: 0.,
        });
        // The box of what is seen lies inside the one the shop records.
        let mut most = catalog::height(kind) - (m.max[2] - m.min[2]);
        assert!(most > -0.001, "{}", m.name);
        for i in 0..2 {
            for by in [m.min[i] - corners[0][i], corners[2][i] - m.max[i]] {
                assert!(by > -0.001, "{}", m.name);
                most = most.max(by);
            }
        }
        smaller += usize::from(most > 0.002);
    }
    assert_eq!(smaller, 62);
    let unsold = sets::MODELS.iter();
    let unsold = unsold.filter(|m| catalog::kind_of(mm3(m.name)).is_none());
    assert_eq!(unsold.count(), 57);
    for (kind, table) in KINDS.map(|k| (k, false)).into_iter().chain([table]) {
        for style in Style::ALL {
            let sets = [false, true].map(|full| sets_of(kind, table, style, full));
            for set in sets.into_iter().flatten() {
                let why = format!("{kind:?} {} {:?} {table}", style.id(), set.least);
                assert!(
                    set.parts.iter().any(|p| (7..rooms::LAMP).contains(&p.drop)),
                    "{why}"
                );
                assert!(!set.lamps.is_empty(), "{why}");
                assert!(set.lamps.iter().all(|l| spares(l.z, l.range, l.given())));
                // Its offset counts from the fixture and not from the room.
                let mut at = set.lamps.iter().filter(|l| l.of.is_some());
                assert!(at.all(|l| l.offset[0].hypot(l.offset[1]) < 0.6), "{why}");
                for (i, p) in set.parts.iter().enumerate() {
                    let lamp = set.lamps.iter().any(|l| l.of == Some(i as u8));
                    let fixture = p.model.name.contains("_light_");
                    assert_eq!(fixture, lamp, "{why}: {} is dark", p.model.name);
                }
                for (i, p) in set.parts.iter().enumerate() {
                    if let Some(j) = p.needs.map(usize::from) {
                        assert!(j != i && set.parts[j].needs != Some(i as u8), "{why}");
                    }
                    if let Some(j) = p.twin.map(usize::from) {
                        assert_eq!(set.parts[j].twin, Some(i as u8), "{why}");
                    }
                    let atop = p.z > 0. && p.pose == Pose::Stand;
                    assert!(!atop || p.needs.is_some(), "{why}: {} floats", p.model.name);
                }
            }
        }
    }
}

/// A player could take it on every visit, and its place would stay empty.
#[test]
fn no_furniture_of_a_house_is_loot() {
    let sold = |model: u64| catalog::kind_of(model).is_some();
    for name in crate::shopstash::LOOT {
        assert!(rooms::box_of(mm3(name)).is_none(), "{name} is in a set");
        assert!(!sold(mm3(name)), "{name} is on sale");
    }
    let known = |p: &rooms::Part| rooms::box_of(mm3(p.model.name)).is_some();
    let rooms = KINDS.into_iter().map(|k| (k, false));
    for (kind, table) in rooms.chain([(RoomKind::Aquarium, true)]) {
        for style in Style::ALL {
            let sets = [false, true].map(|full| sets_of(kind, table, style, full));
            assert!(sets.iter().flatten().all(|s| s.parts.iter().all(known)));
        }
    }
}

/// Lowest point of what is seen, from the survey of the models, for every piece
/// which the shop records more than 4 mm lower. By those records the sideboard
/// stood 9 cm above the floor (HomeScout 20261222-141748-655) and the marble
/// table 7 cm (20261222-030406-043).
const LOWEST: [(&str, f32); 21] = [
    ("mint_sideboard_wood_01a", -0.001),
    ("mint_table_marble_01a", 0.),
    ("mint_table_side_marble_01a", 0.),
    ("mint_toilet_01a", -0.0039),
    ("prop_am_chair_arm_06a", 0.),
    ("prop_am_chair_arm_12a", 0.),
    ("prop_am_chair_arm_15a", 0.),
    ("prop_am_chair_arm_18a", 0.),
    ("prop_am_chair_office_06a", 0.),
    ("prop_am_chair_ornate_01a", 0.),
    ("prop_am_jewel_bust_01a", 0.),
    ("prop_am_piano_01a", 0.),
    ("prop_am_sofa_13a_2s", 0.),
    ("prop_am_statue_lion_01a", 0.),
    ("prop_am_table_console_05a", 0.),
    ("prop_am_table_dining_02b", 0.),
    ("prop_am_table_modern_03a", 0.),
    ("prop_am_wine_displayrack_01a", 0.),
    ("veg_pot_philodendron_int_01", 0.),
    ("veg_pot_snakeplant_int_02", 0.),
    ("veg_pot_zamioculous_int_01", 0.),
];

#[test]
fn no_piece_floats_over_the_floor() {
    use super::salon::Kind;
    let space = rooms::Space {
        half: [3.; 2],
        glass: 0.,
        high: 3.37,
    };
    let rooms = KINDS.into_iter().flat_map(|k| {
        let sets = move |s| [false, true].map(|full| sets_of(k, false, s, full));
        Style::ALL.into_iter().flat_map(sets).flatten()
    });
    let tables = Style::ALL
        .into_iter()
        .flat_map(|s| [false, true].map(|full| sets::before_table(s, full)));
    let halls = [
        Kind::Entry,
        Kind::Grand,
        Kind::Ends,
        Kind::Lounge,
        Kind::Chairs,
        Kind::Console,
        Kind::Statue,
        Kind::Figure,
        Kind::Piano,
        Kind::Plant,
    ];
    let halls = halls
        .into_iter()
        .flat_map(|k| Style::ALL.map(|s| sets::hall(k, s)));
    let mut met = Vec::new();
    for p in rooms.chain(tables).chain(halls).flat_map(|s| s.parts) {
        if p.pose != Pose::Stand {
            continue;
        }
        let known = LOWEST.iter().find(|l| l.0 == p.model.name);
        let low = known.map_or(p.model.min[2], |l| l.1);
        met.extend(known.map(|l| l.0));
        let over = rooms::lay(p, space, false, 0.).lift + low * p.scale;
        assert!(
            (0. ..0.01).contains(&(over + 0.0001)),
            "{}: {over}",
            p.model.name
        );
    }
    for (name, _) in LOWEST {
        assert!(met.contains(&name), "{name}");
    }
}

/// Chairs stand with their front 7 cm from the edge of a round table, by the
/// boxes of what is seen. That is also what they do at the long tables.
#[test]
fn chairs_stand_at_the_edge_of_a_round_table() {
    let space = rooms::Space {
        half: [3.; 2],
        glass: 0.,
        high: 3.37,
    };
    let mut seats = 0;
    for style in Style::ALL {
        for full in [false, true] {
            let set = sets::set(RoomKind::Dining, style, full);
            let laid = |p| rooms::lay(p, space, false, 0.).body;
            let Some((i, table)) = (0..).zip(set.parts).find(|(_, p)| p.round && p.stands()) else {
                continue;
            };
            let edge = laid(table).half[0];
            assert!(edge > 0.6);
            for p in set
                .parts
                .iter()
                .filter(|p| p.needs == Some(i) && p.stands())
            {
                let (at, chair) = (laid(table).middle, laid(p));
                let from = (chair.middle[0] - at[0]).hypot(chair.middle[1] - at[1]);
                let gap = from - chair.half[1] - edge;
                assert!((gap - 0.07).abs() < 0.005, "{}: {gap}", p.model.name);
                seats += 1;
            }
        }
    }
    assert_eq!(seats, 4 * 4 + 8);
}

/// The furniture of one style can stand between the walls and under the ceiling
/// lamp of another. Nothing of the one group needs a piece of the other.
#[test]
fn furniture_comes_apart_from_what_hangs() {
    use RoomKind::{Bedroom, Dining, Living, Study};
    for kind in [Living, Dining, Bedroom, Study] {
        for style in Style::ALL {
            for full in [false, true] {
                let set = sets::set(kind, style, full);
                let hangs = |i: u8| {
                    let p = &set.parts[usize::from(i)];
                    p.is_hung() || p.pose == Pose::Ceiling
                };
                for (i, p) in set.parts.iter().enumerate() {
                    let why = format!("{kind:?} {} {full}: {}", style.id(), p.model.name);
                    for other in [p.needs, p.twin].into_iter().flatten() {
                        assert_eq!(hangs(i as u8), hangs(other), "{why}");
                    }
                    assert!(!p.is_hung() || p.wall == Wall::Feature, "{why}");
                }
                // A second one for the far half of a large room.
                let lamps = set.parts.iter().filter(|p| p.pose == Pose::Ceiling);
                let most = 1 + usize::from(full);
                assert_eq!(lamps.count(), most, "{kind:?} {} {full}", style.id());
            }
        }
    }
}

/// The dark table stands where the pale one does and is no larger, so that all
/// around it fits as before. Apart from the kitchen no other set has a second
/// look.
#[test]
fn the_long_dining_table_comes_in_two_colours() {
    const PALE: &str = "mint_yacht_dining_table_01a";
    const DARK: &str = "mint_yacht_dining_table_01b";
    for kind in KINDS.into_iter().filter(|k| *k != RoomKind::Kitchen) {
        for style in Style::ALL {
            for full in [false, true] {
                let why = format!("{kind:?} {} {full}", style.id());
                let pale = sets::set(kind, style, full);
                let dark = sets::set_with(kind, style, full, true);
                assert!(std::ptr::eq(pale, sets::set_with(kind, style, full, false)));
                let long =
                    kind == RoomKind::Dining && pale.parts.iter().any(|p| p.model.name == PALE);
                assert_eq!(!long, std::ptr::eq(pale, dark), "{why}");
                if !long {
                    continue;
                }
                assert_eq!(
                    (pale.least, pale.lamps.len()),
                    (dark.least, dark.lamps.len())
                );
                assert_eq!(pale.parts.len(), dark.parts.len());
                let space = rooms::Space {
                    half: pale.least.map(|v| v * 0.5),
                    glass: 0.,
                    high: 3.37,
                };
                for (p, d) in pale.parts.iter().zip(dark.parts) {
                    let [a, b] = [p, d].map(|p| rooms::lay(p, space, false, 0.).body);
                    assert_eq!((p.drop, p.needs, p.twin), (d.drop, d.needs, d.twin));
                    if p.model.name == PALE {
                        assert_eq!(d.model.name, DARK);
                        let [a, b] = [a, b].map(|b| b.reach());
                        assert!((0..2).all(|i| b.min[i] >= a.min[i] - 0.001));
                        assert!((0..2).all(|i| b.max[i] <= a.max[i] + 0.001));
                        continue;
                    }
                    assert_eq!(p.model.name, d.model.name);
                    assert_eq!((a.middle, a.half, a.yaw), (b.middle, b.half, b.yaw));
                    // What stands on the table stands on its top.
                    let up = if p.needs == Some(1) && p.z > 0. {
                        0.015
                    } else {
                        0.
                    };
                    assert!((b.z[0] - a.z[0] - up).abs() < 0.001, "{}", p.model.name);
                }
            }
        }
    }
}

/// Units, sink and the wood behind them are as wide as each other, with nothing
/// of the wall between them.
#[test]
fn the_black_kitchen_is_closed_from_end_to_end() {
    for full in [false, true] {
        let set = sets::set_with(RoomKind::Kitchen, Style::DarkClub, full, true);
        let space = rooms::Space {
            half: set.least.map(|v| v * 0.5),
            glass: 0.,
            high: 3.487,
        };
        let named = |name: &str| -> Vec<_> {
            let named = set.parts.iter().filter(|p| p.model.name.contains(name));
            let laid = named.map(|p| rooms::lay(p, space, false, 0.).body);
            laid.map(|b| (b.reach(), b.z)).collect()
        };
        let units = named("_fridge_");
        let [(sink, _)] = named("_sink_")[..] else {
            panic!("{full}");
        };
        assert_eq!(units.len(), if full { 2 } else { 1 });
        let mut ends = [sink.min[0], sink.max[0]];
        for (u, _) in &units {
            let gap = (u.min[0] - sink.max[0]).max(sink.min[0] - u.max[0]);
            assert!((0. ..0.01).contains(&gap), "{gap}");
            ends = [ends[0].min(u.min[0]), ends[1].max(u.max[0])];
        }
        let wood = named("_wood_");
        for (w, _) in &wood {
            assert!((w.min[0] - ends[0]).abs() < 0.03, "{w:?} {ends:?}");
            assert!((w.max[0] - ends[1]).abs() < 0.03, "{w:?} {ends:?}");
            assert!(w.min[1] > units[0].0.max[1], "{w:?}");
        }
        // To the ceiling, or as high as the unit.
        let (low, top) = if full { (0., 3.487) } else { (0.957, 2.42) };
        assert!((wood[0].1[0] - low).abs() < 0.001);
        assert!((wood[wood.len() - 1].1[1] - top).abs() < 0.003);
        assert!(wood.windows(2).all(|w| w[1].1[0] < w[0].1[1]));
        // In a room of its smallest size and in a larger one no piece is in the
        // way of another.
        for size in [set.least, [6., 6.]] {
            let plans = one(RoomKind::Kitchen, size, RoomDoor::Double, Edge::Front, 0.);
            let furniture = if full {
                Furniture::Full
            } else {
                Furniture::Small
            };
            let choice = RoomChoice {
                second: true,
                ..with(furniture)
            };
            let mut r = Rooms::new(&plans.unwrap(), styled(Style::DarkClub, choice), &open());
            let f = r.fitted.pop().unwrap();
            let a = f.sets[0][usize::from(full)].as_ref().unwrap();
            // The second lamp is for rooms from 5.5 m on.
            let less = usize::from(full && size[0] < 5.5);
            assert_eq!(a.items.len() + less, set.parts.len(), "{full} {size:?}");
        }
    }
}

/// Two rows of one slab, up to the ceiling and at least 4 m wide, in a dining
/// room with a painting on them. A room less than 5 m wide keeps its painting
/// alone. No rug hangs on a wall.
#[test]
fn rooms_to_sit_or_sleep_in_have_one_feature_wall() {
    /// The line of light over it.
    const TUBE: &str = "le_tube_led_26mm";
    /// It runs on rollers, which take the lowest 0.083 m of its box. Between
    /// two rows at 0.93 they hung in a pale strip of 0.076 m (HomeScout
    /// 20261222-061418-259 and 20261222-141748-655). The lower row is upside
    /// down, so that the boards meet and each row hides the rollers of the
    /// other.
    const GATE: &str = "prop_am_gate_res_18a";
    const DARK_ART: &str = "mint_art_canvas_04a";
    let size = |p: &rooms::Part| [0, 1, 2].map(|i| (p.model.max[i] - p.model.min[i]) * p.scale);
    for kind in KINDS {
        for style in Style::ALL {
            for full in [false, true] {
                let set = sets::set(kind, style, full);
                let why = format!("{kind:?} {} {full}", style.id());
                let hung = set.parts.iter().filter(|p| p.is_hung());
                assert!(hung.clone().all(|p| !p.model.name.contains("rug")), "{why}");
                use RoomKind::{Bedroom, Dining, Living, Study};
                if !matches!(kind, Living | Dining | Bedroom | Study) || set.least[0] < 5. {
                    continue;
                }
                let on_it = hung.filter(|p| p.wall == Wall::Feature && p.model.name != TUBE);
                let mut on_it: Vec<_> = on_it.collect();
                if kind == Dining {
                    // It hangs on the upper row and goes in with it. The dark
                    // house always has the same one.
                    let own = |p: &&rooms::Part| p.gallery || p.model.name == DARK_ART;
                    let i = on_it.iter().position(own).expect(&why);
                    let art = on_it.remove(i);
                    let slab = &set.parts[usize::from(art.needs.unwrap())];
                    assert!(on_it.iter().any(|p| std::ptr::eq(*p, slab)), "{why}");
                    let space = rooms::Space {
                        half: set.least.map(|v| v * 0.5),
                        glass: 0.,
                        high: 3.37,
                    };
                    let [art_v, slab_v] = [art, slab].map(|p| {
                        let r = rooms::lay(p, space, false, 0.).body.reach();
                        [r.min[1], r.max[1]]
                    });
                    assert!(art_v[1] < slab_v[0] + 0.001, "{why}: {art_v:?} {slab_v:?}");
                    assert!(on_it.iter().all(|p| p.drop >= art.drop), "{why}");
                }
                let [low, high] = on_it[..] else {
                    panic!("{why}: {} pieces on the feature wall", on_it.len());
                };
                assert_eq!((low.model, low.scale), (high.model, high.scale), "{why}");
                assert!(low.twin.is_some() && high.twin.is_some(), "{why}");
                let mut by = size(low);
                by.sort_by(f32::total_cmp);
                let [_, tall, long] = by;
                assert!(long > 4. && long < set.least[0] - 0.3, "{why}: {long}");
                // The boards of both rows meet with up to 5 mm to spare.
                let gate = low.model.name == GATE;
                assert_eq!((low.over, high.over), (gate, false), "{why}");
                let (rollers, most) = if gate {
                    (0.083 * low.scale, 0.005)
                } else {
                    (0., 0.002)
                };
                let lap = low.z + tall - high.z - 2. * rollers;
                assert!((-0.002..=most).contains(&lap), "{why}: {lap}");
                // A gate less than 5 m long is too low for the wall. It
                // leaves a base of stone open and ends at the ceiling.
                assert!(
                    low.z < if gate && long < 5. { 0.28 } else { 0.01 },
                    "{why}: {}",
                    low.z
                );
                // The finished ceiling is 3.487 m over the finished floor.
                assert!(
                    (high.z + tall - 3.487).abs() < 0.03,
                    "{why}: {}",
                    high.z + tall
                );
            }
        }
    }
}

/// With the door in the middle, as the sets were drawn, all of it fits. So does
/// what a set has in place of the wall unit.
#[test]
fn every_set_fits_the_room_it_was_drawn_for() {
    let mut less = Vec::new();
    let mut each = |kind, table, style, full, units| {
        let least = sets_of(kind, table, style, full)[0].least;
        let size = least.map(|v| if v == 0. { 5. } else { v });
        let plans = one(kind, size, RoomDoor::Double, Edge::Front, 0.).unwrap();
        let furniture = [Furniture::Small, Furniture::Full][usize::from(full)];
        let interior = styled(style, with(furniture));
        let r = Rooms::beside(units, &plans, interior, &open());
        let why = format!("{kind:?} {} {full} {units} {size:?}", style.id());
        // The first is the one before the table, the others are for wall tanks.
        let sets = &r.fitted[0].sets;
        let sets = if table { &sets[..1] } else { &sets[..] };
        for pair in sets {
            let a = pair[usize::from(full)]
                .as_ref()
                .unwrap_or_else(|| panic!("{why}"));
            if a.items.len() < a.whole {
                assert_eq!(a.items.len() + 1, a.whole, "{why}");
                less.push(why.clone());
            }
        }
        r.fitted[0].has(rooms::UNIT)
    };
    for kind in KINDS {
        for style in Style::ALL {
            for full in [false, true] {
                if each(kind, false, style, full, 0) {
                    let second = each(kind, false, style, full, rooms::UNITS);
                    assert!(!second, "{kind:?}");
                }
            }
        }
    }
    for style in Style::ALL {
        for full in [false, true] {
            each(RoomKind::Aquarium, true, style, full, 0);
        }
    }
    // A plant next to the armchair, and in a room 5 m wide the rug between
    // the screen and sofas which take 4 m.
    assert!(less.len() <= 3, "{less:?}");
}

/// What is added to the first group of a hall later stands on the floor which
/// that group keeps free, and no rug is stretched until its weave shows.
#[test]
fn additions_stay_on_the_floor_of_their_group_and_rugs_near_their_size() {
    use super::salon::{Kind, footprint};
    const MOST: f32 = 1.3;
    let space = rooms::Space {
        half: [0.; 2],
        glass: 0.,
        high: 3.37,
    };
    for style in Style::ALL {
        let [on, more] = [Kind::Grand, Kind::Ends].map(|k| footprint(sets::hall(k, style), space));
        let inside = (0..2).all(|i| on.min[i] <= more.min[i] && more.max[i] <= on.max[i]);
        assert!(inside, "{}: {more:?} beyond {on:?}", style.id());
        let halls = [
            Kind::Entry,
            Kind::Grand,
            Kind::Lounge,
            Kind::Chairs,
            Kind::Statue,
            Kind::Piano,
        ];
        let halls = halls.map(|k| sets::hall(k, style));
        let rooms = KINDS.map(|k| [false, true].map(|full| sets::set(k, style, full)));
        let tables = [false, true].map(|full| sets::before_table(style, full));
        let all = halls.iter().chain(rooms.iter().flatten()).chain(&tables);
        for p in all.flat_map(|s| s.parts).filter(|p| p.pose == Pose::Rug) {
            assert!(p.scale <= MOST, "{} at {}", p.model.name, p.scale);
        }
    }
}

/// A house with nothing but bars, each of which would take the wall unit.
#[test]
fn a_house_shows_the_wall_unit_in_two_rooms_at_most() {
    let mut plans = crowded();
    for r in plans.iter_mut().flat_map(|p| &mut p.rooms) {
        r.spec.kind = RoomKind::Bar;
    }
    for style in Style::ALL {
        let r = Rooms::new(&plans, styled(style, RoomChoice::default()), &open());
        let units = r.fitted.iter().filter(|f| f.has(rooms::UNIT)).count();
        let others = r.fitted.iter().filter(|f| f.has("prop_am_bar_fridge_01a"));
        let others = others.count();
        assert_eq!(units, rooms::UNITS, "{}", style.id());
        assert!(others > 2, "{}: {others}", style.id());
    }
}

/// Glass in the two outside walls of a room, in one of them or neither.
fn windows(d: &mut Dice, r: Rect, rear: bool) -> Vec<Rect> {
    let mut out = Vec::new();
    let outside = if rear {
        [(0, r.max[1]), (1, r.min[0])]
    } else {
        [(0, r.min[1]), (1, r.max[0])]
    };
    for (a, at) in outside {
        if d.roll(2) == 0 {
            let whole = r.max[a] - r.min[a] - 1.2;
            let wide = whole * d.pick(&[0.4, 1.]);
            let from = r.min[a] + 0.6 + (whole - wide) * d.pick(&[0., 0.5, 1.]);
            let (mut p, mut q) = ([at - 0.05; 2], [at + 0.05; 2]);
            (p[a], q[a]) = (from, from + wide);
            out.push(Rect::between(p, q));
        }
    }
    out
}

struct Sample {
    plans: Vec<Plan>,
    panes: Vec<Rect>,
    /// A stone fin which reaches into the room beside a window.
    fin: Option<Rect>,
    style: Style,
    /// From the deck to the ceiling. Not every floor has the same height.
    high: f32,
    /// Rooms of the house which have the wall unit already.
    units: usize,
    why: String,
}

/// Rooms of 3 to 14 m with a door anywhere in any wall.
fn samples(n: usize) -> Vec<Sample> {
    let mut d = Dice(7_919);
    let mut out = Vec::new();
    while out.len() < n {
        let kind = d.pick(&KINDS);
        let size = [d.roll(23), d.roll(23)].map(|v| 3. + v as f32 * 0.5);
        let door = d.pick(&[RoomDoor::Single, RoomDoor::Double, RoomDoor::Open]);
        let edge = d.pick(&[Edge::Front, Edge::Right, Edge::Rear, Edge::Left]);
        let along = size[usize::from(matches!(edge, Edge::Left | Edge::Right))];
        let offset = ((d.roll(100) as f32 / 100. - 0.5) * along * 4.).round() / 4.;
        let style = d.pick(&Style::ALL);
        let Some(plans) = one(kind, size, door, edge, offset) else {
            continue;
        };
        let floor = plans[0].rooms[0].floor;
        let panes = windows(&mut d, floor, at_the_rear(edge));
        let fin = (d.roll(3) == 0).then(|| {
            let x = floor.min[0] + size[0] * d.pick(&[0.25, 0.5, 0.75]);
            let y = if at_the_rear(edge) {
                floor.max[1] - 0.30
            } else {
                floor.min[1]
            };
            Rect::between([x - 0.05, y], [x + 0.05, y + 0.30])
        });
        let why = format!(
            "{kind:?} {} {size:?} {door:?} {edge:?} {offset} {panes:?}",
            style.id()
        );
        out.push(Sample {
            plans,
            panes,
            fin,
            style,
            high: [3.505, 3.37][out.len() % 2],
            units: out.len() / 2 % 2 * rooms::UNITS,
            why,
        });
    }
    out
}

fn fitted(s: &Sample, choice: RoomChoice) -> Option<Fitted> {
    let bare = Bare {
        panes: s.panes.iter().map(|&r| (0, r)).collect(),
        rails: Vec::new(),
        proud: s.fin.map(|r| (0, r)).into_iter().collect(),
        stairs: Vec::new(),
        ceilings: vec![s.high],
        grain: Some(0.),
    };
    let mut r = Rooms::beside(s.units, &s.plans, styled(s.style, choice), &bare);
    r.fitted.pop()
}

#[test]
fn furniture_leaves_every_door_open_and_never_overlaps() {
    let n = 800;
    let (mut full, mut small, mut none, mut dark) = (0, 0, 0, 0);
    for s in samples(n) {
        let plan = &s.plans[0];
        let room = &plan.rooms[0];
        // An empty room gets nothing unless the player asks for a gallery.
        let empty = room.spec.kind == RoomKind::Empty;
        assert!(!empty || fitted(&s, RoomChoice::default()).is_none());
        let mut choice = with([Furniture::Auto, Furniture::Full][usize::from(empty)]);
        choice.second = s.units > 0;
        let Some(f) = fitted(&s, choice) else {
            none += 1;
            continue;
        };
        match f.steps.last() {
            Some(Step::Set { full: true, .. }) => full += 1,
            Some(Step::Set { .. }) => small += 1,
            _ => none += 1,
        }
        for (i, pair) in f.sets.iter().enumerate() {
            let tank = (f.sets.len() == 3).then(|| f.tanks[i]);
            for &step in &f.steps {
                let size = [reef::Size::Table, reef::Size::One, reef::Size::Full][i];
                if let Some((a, least)) = f.set(step, size) {
                    let why = format!("{} tank {i} {step:?} {:?}", s.why, a.feature);
                    // Before a tank the first step is only its lamp.
                    let bare = matches!(step, Step::Tank);
                    assert!(bare || !a.from(least).is_empty(), "{why}");
                    check((plan, room.floor, s.high), a, least, tank, &s.panes, &why);
                    for p in a.from(least).into_iter().filter(|p| p.part.stands()) {
                        let b = shape(&p.piece(0, FOOTING).prop, p.part.round);
                        let hit = s.fin.is_some_and(|r| shared(&b.outline, &flat(r)) > 0.002);
                        assert!(!hit, "{why}: {} in the fin", p.part.model.name);
                    }
                }
            }
            for a in pair.iter().flatten() {
                if matches!(room.spec.kind, RoomKind::Living | RoomKind::Dining) {
                    check_seats(a, &s.why);
                }
                let floor = room.floor;
                let inside = |l: &rooms::Glow| {
                    (0..2).all(|i| floor.min[i] < l.at[i] && l.at[i] < floor.max[i])
                };
                assert!(a.lamps.iter().all(inside), "{}", s.why);
                // The house hangs a spot in a room where no lamp has a place.
                dark += usize::from(a.lamps.is_empty());
            }
        }
        // The steps only ever grow.
        let mut before = 0;
        for &step in &f.steps[usize::from(f.steps[0] == Step::Tank)..] {
            let (a, least) = f.set(step, reef::Size::Table).unwrap();
            let n = a.from(least).len();
            assert!(f.sets.len() == 3 || n > before, "{}", s.why);
            before = n;
        }
    }
    println!("{full} full, {small} small, {none} without, {dark} dark");
    assert!(full > n / 2 && small > n / 10 && none < n / 5 && dark < n / 25);
}

/// The furniture of one style before the walls of another. It finds a place
/// wherever it does between its own walls, and as many pieces of it. Only the
/// ceiling lamp and what hangs are those of the room.
#[test]
fn chosen_furniture_fits_as_it_does_in_its_own_style() {
    let (mut all, mut full, mut none, mut less) = (0, 0, 0, 0);
    let several = |s: &Sample| {
        let kind = s.plans[0].rooms[0].spec.kind;
        !collection::offered(kind).is_empty()
    };
    for mut s in samples(800).into_iter().filter(several) {
        let walls = s.style;
        for from in Style::ALL.into_iter().filter(|&f| f != walls) {
            let mixed = fitted(
                &s,
                RoomChoice {
                    collection: Some(Collection(from)),
                    ..RoomChoice::default()
                },
            );
            s.style = from;
            let own = fitted(&s, RoomChoice::default());
            s.style = walls;
            assert_eq!(mixed.is_some(), own.is_some(), "{} {from:?}", s.why);
            let (Some(f), Some(own)) = (mixed, own) else {
                none += 1;
                continue;
            };
            for &step in &f.steps {
                let (a, least) = f.set(step, reef::Size::Table).unwrap();
                let why = format!("{} {from:?} {step:?} {:?}", s.why, a.feature);
                let room = (&s.plans[0], s.plans[0].rooms[0].floor, s.high);
                check(room, a, least, None, &s.panes, &why);
            }
            // The largest state of both rooms.
            let standing = |f: &Fitted| {
                let step = *f.steps.last().unwrap();
                let (a, least) = f.set(step, reef::Size::Table).unwrap();
                let on_floor = |p: &&Item| !p.part.is_hung() && p.part.pose != Pose::Ceiling;
                let n = a.from(least).into_iter().filter(on_floor).count();
                (matches!(step, Step::Set { full: true, .. }), n)
            };
            let (now, before) = (standing(&f), standing(&own));
            all += 1;
            full += usize::from(now.0);
            less += usize::from(now < before);
        }
    }
    println!("{all} rooms, {full} full, {none} without, {less} with fewer pieces");
    assert!(full > 300 && all - full > 60);
    assert!(less * 50 < all);
}

#[test]
fn a_bed_stands_neither_in_the_door_nor_against_glass() {
    let mut seen = 0;
    for s in samples(400) {
        let room = &s.plans[0].rooms[0];
        if room.spec.kind != RoomKind::Bedroom {
            continue;
        }
        let Some(f) = fitted(&s, RoomChoice::default()) else {
            continue;
        };
        for a in f.sets[0].iter().flatten() {
            let bed = a.items.iter().find(|p| p.part.model.name.contains("bed"));
            let b = shape(&bed.unwrap().piece(0, FOOTING).prop, false).outline;
            for d in &s.plans[0].doors {
                assert!(shared(&b, &flat(reef::approach(d))) < 0.001, "{}", s.why);
            }
            for g in &s.panes {
                let near = |i: usize| {
                    let low = b.iter().map(|q| q[i]).fold(f32::INFINITY, f32::min);
                    let high = b.iter().map(|q| q[i]).fold(f32::NEG_INFINITY, f32::max);
                    low - 0.4 < g.max[i] && g.min[i] < high + 0.4
                };
                // Glass beside the bed is a view. Behind the head it is not.
                let (dx, dy) = head(bed.unwrap());
                let behind = if dx.abs() > dy.abs() {
                    g.max[0] - g.min[0] < 0.2
                } else {
                    g.max[1] - g.min[1] < 0.2
                };
                let c = [0, 1].map(|i| (g.min[i] + g.max[i]) * 0.5);
                let m = [0, 1].map(|i| b.iter().map(|q| q[i]).sum::<f32>() / 4.);
                let ahead = (c[0] - m[0]) * dx + (c[1] - m[1]) * dy > 0.;
                assert!(!(behind && ahead && near(0) && near(1)), "{}", s.why);
            }
            seen += 1;
        }
    }
    assert!(seen > 20, "{seen}");
}

/// Which way the head of a bed points. Every model has its foot on local -Y.
fn head(p: &Item) -> (f32, f32) {
    let heading = p.piece(0, FOOTING).prop.heading.to_radians();
    (-heading.sin(), heading.cos())
}

/// Choices for every room of a drawing, the same for the same numbers.
fn choices(d: &mut Dice, plans: &[Plan]) -> Interior {
    let some = [None, None].into_iter().chain(Style::ALL.map(Some));
    let some: Vec<_> = some.collect();
    let mut out = Interior::default();
    out.style = d.pick(&some);
    for (level, plan) in plans.iter().enumerate() {
        for i in 0..plan.rooms.len() {
            let choice = RoomChoice {
                style: d.pick(&some),
                furniture: d.pick(&[
                    Furniture::Auto,
                    Furniture::Auto,
                    Furniture::Small,
                    Furniture::Full,
                    Furniture::None,
                ]),
                feature: d.pick(&[
                    Feature::Auto,
                    Feature::Auto,
                    Feature::Off,
                    Feature::On(Edge::Front),
                    Feature::On(Edge::Rear),
                    Feature::On(Edge::Left),
                    Feature::On(Edge::Right),
                ]),
                second: (level + i) % 2 == 1,
                ..RoomChoice::default()
            };
            assert!(out.set_room(level, i, choice));
        }
    }
    out
}

fn raise(plans: &[Plan], interior: Interior, objects: i32) -> Result<House, String> {
    let choices = Choices::styled(None, interior);
    house::resolve(plans, choices, Site::SURVEY, leaving(objects))
}

/// The same without stairs. Their steps come before any room, so a larger
/// budget may spend on them what a small room had.
fn raise_flat(plans: &[Plan], interior: Interior, objects: i32) -> Result<House, String> {
    let choices = Choices {
        flat: true,
        ..Choices::styled(None, interior)
    };
    house::resolve(plans, choices, Site::SURVEY, leaving(objects))
}

/// Box of the framed pane before a wall tank, if this is one.
fn framed(p: &Extra) -> Option<[Point3; 2]> {
    let mut out = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for i in 0..8 {
        let corner = std::array::from_fn(|j| refit::FRONT_BOX[i >> j & 1][j] * p.scale);
        let at = super::site::turned(corner, p);
        for j in 0..3 {
            let v = at[j] + p.at[j] - ORIGIN[j];
            out[0][j] = out[0][j].min(v);
            out[1][j] = out[1][j].max(v);
        }
    }
    (p.model == mm3(refit::FRONT)).then_some(out)
}

/// The first line of sight into the wall tank `d` which nothing stops within
/// 0.35 m of it, from eyes at three places across it, three from its front and
/// two heights. Gives the number of lines otherwise.
fn through(h: &House, level: usize, room: Rect, d: &reef::Display) -> Result<usize, String> {
    let base = level as f32 * WALL_HEIGHT;
    let hidden: Vec<_> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
    let boxed = |p: &Extra| {
        let stone = facade::bounds(p).filter(|b| !b.0).map(|b| b.1);
        framed(p).or(stone)
    };
    let seen = h.shell.pieces.iter().filter(|p| !hidden.contains(p));
    let near = |(_, [a, b]): &(&Extra, [[f32; 3]; 2])| {
        let beside = (0..2).all(|i| a[i] < room.max[i] + 0.3 && b[i] > room.min[i] - 0.3);
        beside && a[2] < base + 3.8 && b[2] > base - 0.3
    };
    // 5 mm less on every side.
    let walls: Vec<_> = seen
        .filter_map(|p| Some((p, boxed(p)?)))
        .filter(near)
        .map(|(p, [a, b])| (p, [a.map(|v| v + 0.005), b.map(|v| v - 0.005)]))
        .collect();
    let steps = |from: f32, to: f32, step: f32| {
        let n = ((to - from) / step).ceil() as i32;
        (0..=n).map(move |i| from + (to - from) * i as f32 / n as f32)
    };
    let (half, front, at) = (d.width * 0.5, d.tank.front(), d.footprint());
    let point = |u: f32, v: f32, z: f32| {
        let [x, y] = d.point(u, v);
        [x, y, base + z]
    };
    let mut lines = 0;
    // No slit beside, under or over the pane. Behind the stone at its ends
    // nobody sees one.
    let ends = beside(h, level, d);
    for u in steps(ends[0] + 0.01 - half, half - ends[1] - 0.01, 0.05) {
        for z in steps(0.05, 3.40, 0.05) {
            let [a, b] = [0.15, -0.25].map(|v| point(u, front + v, z));
            let shut = |(_, [p, q]): &(&Extra, [[f32; 3]; 2])| {
                // Without the 5 mm.
                let on =
                    |i: usize| p[i] - 0.005 <= a[i].max(b[i]) && a[i].min(b[i]) <= q[i] + 0.005;
                (0..3).all(on)
            };
            if !walls.iter().any(shut) {
                return Err(format!("a slit at {u} {z}"));
            }
        }
    }
    for u in [0.4 - half, 0., half - 0.4] {
        for (far, z) in [(0.5, 1.1), (1.5, 1.7), (2.6, 1.1), (2.6, 1.7)] {
            let eye = point(u, front + far, z);
            for u in steps(0.25 - half, half - 0.25, 0.15) {
                // Over the edge of the stone front.
                for z in steps(furnish::SURFACE + d.tank.base + 0.056, 3.40, 0.1) {
                    let to = point(u, front, z);
                    let to: [f32; 3] = std::array::from_fn(|i| to[i] - eye[i]);
                    let meets = |(p, [a, b]): &(&Extra, [[f32; 3]; 2])| {
                        let mut t = [1., f32::INFINITY];
                        for i in 0..3 {
                            // Along the wall it never gets there.
                            let step = if to[i].abs() < 1e-5 { 1e-5 } else { to[i] };
                            let [p, q] = [a[i], b[i]].map(|v| (v - eye[i]) / step);
                            t = [t[0].max(p.min(q)), t[1].min(p.max(q))];
                        }
                        let own = (0..2).all(|i| {
                            let v = eye[i] + to[i] * t[0];
                            v > at.min[i] - 0.35 && v < at.max[i] + 0.35
                        });
                        let clear = p.model == mm3(refit::FRONT);
                        t[0] <= t[1] && own && !clear && refit::drawn(p, to)
                    };
                    lines += 1;
                    if !walls.iter().any(meets) {
                        return Err(format!("from {eye:?} through {u} {z}"));
                    }
                }
            }
        }
    }
    Ok(lines)
}

/// How far the leaves on the walls at both ends of a tank stand from the wall
/// lines, beside its water at the height of the eyes.
fn beside(h: &House, level: usize, d: &reef::Display) -> [f32; 2] {
    let wall = |side: f32| {
        let at = |u: f32| d.point(side * (d.width * 0.5 - u), d.tank.front() - 0.05);
        let (line, inside) = (at(0.), at(1.));
        let thin = usize::from((line[1] - inside[1]).abs() > 0.5);
        let way = (inside[thin] - line[thin]).signum();
        let z = level as f32 * WALL_HEIGHT + 1.6;
        let leaves = h.shell.pieces.iter().filter(|p| p.role == Role::Finish);
        let boxes = leaves.filter_map(facade::bounds).map(|b| b.1);
        let of = boxes.filter(|[a, b]| {
            let far = d.point(side * d.width * 0.5, 0.4);
            let [p, q] = [line[1 - thin], far[1 - thin]];
            let over = a[1 - thin] < p.max(q) && p.min(q) < b[1 - thin];
            over && a[2] < z && z < b[2] && b[thin] - a[thin] < 0.3
        });
        let faces = of.map(|[a, b]| (if way > 0. { b[thin] } else { a[thin] } - line[thin]) * way);
        faces.filter(|f| *f < 0.4).fold(-1., f32::max)
    };
    [-1., 1.].map(wall)
}

/// How much of the glass a visitor at the door of the room sees past the
/// furniture: the middle half of its width, and all of it. The last number is
/// the highest hidden point of the middle over the floor.
fn from_the_door(h: &House, level: usize, room: usize, d: &reef::Display) -> [f32; 3] {
    const EYES: f32 = 1.65;
    let plan = &h.plans[level];
    let room = &plan.rooms[room];
    let own = Entrance::Room(room.id);
    let door = plan.doors.iter().find(|p| p.entrance == own).unwrap();
    let [x, y] = door.span.center();
    let eye = [x, y, level as f32 * WALL_HEIGHT + EYES];
    // What stands behind the line of the glass belongs to the tank.
    let (wall, front) = (d.point(0., 0.), d.point(0., d.tank.front() + 0.02));
    let out = [front[0] - wall[0], front[1] - wall[1]];
    let line = out[0] * out[0] + out[1] * out[1];
    let past = |x: f32, y: f32| (x - wall[0]) * out[0] + (y - wall[1]) * out[1] > line;
    let all = h.shell.furnishings.iter().flatten();
    let all = all.filter(|p| p.level == level && p.within(room.floor));
    let stands = all.filter_map(|p| rooms::bounds(&p.prop));
    let stands =
        stands.filter(|[a, b]| [a[0], b[0]].iter().any(|&x| past(x, a[1]) || past(x, b[1])));
    let stands: Vec<_> = stands.collect();
    let (mut seen, mut count, mut top) = ([0; 2], [0; 2], 0_f32);
    for i in -20_i32..=20 {
        for j in 0..=20 {
            let [x, y] = d.point(d.width * 0.47 * i as f32 / 20., d.tank.front() + 0.02);
            let z = eye[2] - EYES + d.tank.base + 0.1 + 0.13 * j as f32;
            let free = !stands.iter().any(|b| crosses(eye, [x, y, z], *b));
            let middle = i.abs() <= 10;
            if middle && !free {
                top = top.max(z - eye[2] + EYES);
            }
            for n in usize::from(!middle)..2 {
                count[n] += 1;
                seen[n] += usize::from(free);
            }
        }
    }
    let [middle, all] = [0, 1].map(|n| seen[n] as f32 / count[n] as f32);
    [middle, all, top]
}

/// Whether the line between two points meets a box.
fn crosses(from: Point3, to: Point3, [low, high]: [Point3; 2]) -> bool {
    let (mut start, mut end) = (0_f32, 1_f32);
    for i in 0..3 {
        let way = to[i] - from[i];
        if way.abs() < 1e-6 {
            if from[i] < low[i] || from[i] > high[i] {
                return false;
            }
            continue;
        }
        let (a, b) = ((low[i] - from[i]) / way, (high[i] - from[i]) / way);
        (start, end) = (start.max(a.min(b)), end.min(a.max(b)));
    }
    start < end
}

#[test]
fn nobody_looks_through_a_tank_into_the_garden() {
    let mut houses = vec![(control(), Style::DarkClub), (control(), Style::Classic)];
    let edges = [Edge::Left, Edge::Right, Edge::Rear, Edge::Front];
    let sizes = [[8., 6.], [6., 6.], [7., 5.], [6.5, 8.]];
    for (i, (edge, size)) in edges.into_iter().zip(sizes).enumerate() {
        for turned in [size, [size[1], size[0]]] {
            let style = Style::ALL[(i + houses.len()) % 4];
            let plans = one(RoomKind::Aquarium, turned, RoomDoor::Double, edge, 0.);
            houses.extend(plans.map(|p| (p, style)));
        }
    }
    let mut tanks = 0;
    for (plans, style) in houses {
        let mut interior = Interior::default();
        interior.style = Some(style);
        let Ok(h) = raise(&plans, interior, MAX_CLOSED as i32) else {
            continue;
        };
        for (level, i, d) in &h.shell.tanks {
            let room = h.plans[*level].rooms[*i].floor;
            // Both posts of its frame show beside the stone of the walls.
            let faces = beside(&h, *level, d);
            let post = refit::ends(&h.plans[*level], d);
            for (face, end) in faces.into_iter().zip(post) {
                // The post begins at most 4 mm before `end`.
                let inside = face - end + 0.004;
                assert!(
                    (0.0..0.045).contains(&inside),
                    "{room:?} {style:?}: {face} {end}"
                );
            }
            let lines = through(&h, *level, room, d);
            assert!(
                lines.as_ref().is_ok_and(|&n| n > 5_000),
                "{room:?} {style:?}: {lines:?}"
            );
            tanks += 1;
            // The seats stand at its sides, and nothing in front of its middle
            // reaches higher than 0.75 m.
            let [middle, all, top] = from_the_door(&h, *level, *i, d);
            let why = format!("{room:?} {style:?}: {middle} {all} {top}");
            assert!(top < 0.75 && middle > 0.95 && all > 0.90, "{why}");
            // Its four lamps burn in every style.
            let water = h.lights.iter().filter(|l| l.is_water());
            assert_eq!(water.count(), 4, "{room:?} {style:?}");
        }
    }
    assert!(tanks > 6, "{tanks}");
}

/// One case where the wall takes two has a passage at each end, and the stone
/// which closes it there stands in the passage. With that stone the whole tank
/// needs no more objects in these rooms, so no house here ends up with one case
/// and the furniture is looked at without the house.
#[test]
fn the_ends_of_a_free_tank_keep_clear_of_seats_and_lamps() {
    // From a piece to the stone, so that a light under a lamp stays out of it.
    const CLEAR: f32 = 0.05;
    let sizes = [[8., 7.], [8., 8.], [9., 9.], [10., 8.]];
    let doors = [RoomDoor::Single, RoomDoor::Double];
    let (mut seen, mut nearest) = ([0; 2], f32::INFINITY);
    for (size, door) in sizes.into_iter().flat_map(|s| doors.map(|d| (s, d))) {
        let plans = one(RoomKind::Aquarium, size, door, Edge::Front, 0.).unwrap();
        let (plan, room) = (&plans[0], &plans[0].rooms[0]);
        let d = reef::one_case(plan, room, &super::walls::panels(plan).unwrap()).unwrap();
        assert!(d.width < size[0] - 1.);
        for style in Style::ALL {
            let shell = open();
            let r = Rooms::new(&plans, styled(style, RoomChoice::default()), &shell);
            let floor = [0., cloth::over(&shell.ceilings, 0)];
            let ends = refit::free_ends(&d, floor, style.wall());
            let ends: Vec<_> = ends.iter().map(|p| facade::bounds(p).unwrap().1).collect();
            assert!(ends.len() >= 2);
            let f = r.of(0, 0).unwrap();
            for &step in &f.steps {
                for p in f.pieces(step, reef::Size::One, FOOTING, true) {
                    let [a, b] = rooms::bounds(&p.prop).unwrap();
                    for [c, e] in &ends {
                        let gap = (0..2).map(|i| (c[i] - b[i]).max(a[i] - e[i]));
                        let gap = gap.fold(f32::NEG_INFINITY, f32::max);
                        nearest = nearest.min(gap);
                        assert!(gap > CLEAR, "{size:?} {style:?}: {} {gap}", p.name);
                    }
                    seen[usize::from(interior::is_fixture(p.name))] += 1;
                }
            }
        }
    }
    println!("{seen:?} pieces and lamps beside a free tank, the nearest at {nearest:.2} m");
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

/// The ceiling under an upper floor can hang 0.14 m higher than the one under a
/// roof. The front of a wall tank ends in both.
#[test]
fn no_slot_stays_open_over_a_wall_tank() {
    let [mut low, mut raised] = [0; 2];
    let tank = |p: &Plan| p.rooms.iter().any(|r| r.spec.kind == RoomKind::Aquarium);
    let drawn = drawings().into_iter().filter(|d| d.plans.iter().any(tank));
    for d in drawn {
        let Ok(h) = raise(&d.plans, Interior::default(), MAX_CLOSED as i32) else {
            continue;
        };
        for (level, _, area) in house::standing(&h.shell, &h.plans) {
            let own = h.shell.tanks.iter().find(|t| {
                let c = t.2.footprint().center();
                t.0 == level && (0..2).all(|i| area.min[i] < c[i] && c[i] < area.max[i])
            });
            let (d, base) = (own.unwrap().2, level as f32 * WALL_HEIGHT);
            for across in [-0.35, 0., 0.35] {
                let at = d.point(across * d.width, d.tank.front() - 0.03);
                let spot = Rect::between(at.map(|v| v - 0.01), at.map(|v| v + 0.01));
                let over = ceiling(&h.shell.pieces, spot, base);
                let near = |[a, b]: &[[f32; 3]; 2]| {
                    let up = [a[2], b[2]].map(|z| z - base);
                    let here = (0..2).all(|i| a[i] - 0.10 < at[i] && at[i] < b[i] + 0.10);
                    here && up[0] < 3.3 && (3.3..3.9).contains(&up[1])
                };
                let boxes = h.shell.pieces.iter().filter_map(|p| {
                    let stone = facade::bounds(p).map(|b| b.1);
                    framed(p).or(stone).filter(near)
                });
                let top = boxes.map(|b| b[1][2] - base).fold(0., f32::max);
                assert!(top > over, "{:?} on floor {level}: {top} under {over}", d);
                *if over > 3.55 { &mut raised } else { &mut low } += 1;
            }
        }
    }
    println!("{low} places under a low ceiling, {raised} under a raised one");
    assert!(low > 0 && raised > 0, "{low} {raised}");
}

/// The glass of one floor which can be seen between the stone it runs on
/// behind, looked at every 5 cm at the height of the eyes.
fn seen_glass(pieces: &[Extra], base: f32) -> Vec<Rect> {
    let eyes = base + 1.5;
    let of = |role| {
        let all = pieces.iter().filter(move |p| p.role == role);
        let boxes = all.filter_map(facade::bounds).map(|b| b.1);
        boxes.filter(|[a, b]| a[2] < eyes && eyes < b[2])
    };
    let stone: Vec<_> = of(Role::Finish).collect();
    let mut out = Vec::new();
    for [a, b] in of(Role::Glass) {
        let along = usize::from(b[1] - a[1] > b[0] - a[0]);
        let line = (a[1 - along] + b[1 - along]) * 0.5;
        let shut = |v: f32| {
            stone.iter().any(|[lo, hi]| {
                let near = lo[1 - along] < line + 0.35 && line - 0.35 < hi[1 - along];
                near && lo[along] <= v && v <= hi[along]
            })
        };
        let steps = ((b[along] - a[along]) / 0.05) as usize;
        let mut from = None;
        for i in 0..=steps + 1 {
            let v = a[along] + i as f32 * 0.05;
            let open = i <= steps && !shut(v);
            if open && from.is_none() {
                from = Some(v);
            }
            if let (false, Some(start)) = (open, from) {
                let mut r = Rect::between([a[0], a[1]], [b[0], b[1]]);
                (r.min[along], r.max[along]) = (start, v - 0.05);
                out.push(r);
                from = None;
            }
        }
    }
    out
}

/// The lowest polished face over the middle of a room, from the deck. A leaf
/// turned to look down has its face 0.021484 of its scale below its pivot. The
/// boxes of a blind hang under its cloth.
fn ceiling(pieces: &[Extra], room: Rect, base: f32) -> f32 {
    let c = room.center();
    let over = pieces.iter().filter_map(|p| {
        let (_, [a, b]) = facade::bounds(p)?;
        let boxes = if p.model == mm3(sheet::BLIND) {
            cloth::BACK
        } else {
            0.
        };
        let face = a[2] - base + boxes * p.scale;
        let spans = (0..2).all(|i| a[i] < c[i] && c[i] < b[i]);
        // The floor above looks up, so its leaves are turned the other way.
        let down = p.role == Role::Finish && p.pitch != -90. && b[2] - a[2] < 0.6;
        (down && spans && face > 2.6).then_some(face)
    });
    over.fold(9., f32::min)
}

/// Every so many of the drawings. A debug build looks at the same ones as a
/// release build, or it passes where the release build does not.
const EVERY: usize = 1;

#[test]
fn any_house_with_any_choices_keeps_the_rules() {
    let (mut built, mut furnished, mut refused, mut cut_off) = (0, 0, 0, 0);
    for d in drawings().into_iter().step_by(EVERY) {
        // Then with little and very little left by the shell of that house.
        let mut bare = 0;
        for more in [MAX_CLOSED, 30, 8] {
            let objects = MAX_CLOSED.min(bare + more) as i32;
            let interior = choices(&mut Dice(d.seed * 104_729), &d.plans);
            let h = match raise(&d.plans, interior, objects) {
                Ok(h) => h,
                Err(why) => {
                    let stairs = why.ends_with(house::NO_STAIRS);
                    cut_off += usize::from(more == MAX_CLOSED && stairs);
                    continue;
                }
            };
            built += 1;
            if more == MAX_CLOSED {
                bare = h.features[0].objects;
            }
            let why = format!("seed {} with {objects}", d.seed);
            let s = &h.shell;
            let count = s.pieces.len();
            assert!(count <= MAX_CLOSED, "{why}");
            assert!(count <= objects as usize && h.lights.len() <= 24, "{why}");
            assert_eq!(blocked(&h), None, "{why}");
            let sum: usize = h.features.iter().map(|f| f.objects).sum();
            assert_eq!(sum, count, "{why}");
            for (i, p) in s.pieces.iter().enumerate() {
                assert!(p.at.iter().all(|v| v.is_finite()) && p.scale > 0., "{why}");
                let twin = |q: &&Extra| q.model == p.model && q.at == p.at;
                let twin = s.pieces[..i].iter().find(twin);
                assert!(twin.is_none(), "{why}: two pieces at {p:?}");
            }

            let rooms = s.terms.rooms.as_ref().unwrap();
            let ours = |p: &Extra| s.furnishings.iter().flatten().any(|f| f.prop == *p);
            let shell = s
                .pieces
                .iter()
                .filter(|p| !ours(p))
                .filter_map(facade::bounds);
            let shell: Vec<_> = shell.map(|b| b.1).collect();
            for (level, plan) in h.plans.iter().enumerate() {
                let base = level as f32 * WALL_HEIGHT;
                let panes = seen_glass(&s.pieces, base);
                for (i, room) in plan.rooms.iter().enumerate() {
                    let why = format!("{why}, room {level} {i} {:?}", room.spec.kind);
                    let here =
                        |p: &&super::furnish::Piece| p.level == level && p.within(room.floor);
                    let own: Vec<_> = s.furnishings.iter().flatten().filter(here).collect();
                    let core = Some(Want::Room(level, i));
                    let core = h.features.iter().find(|f| f.want == core);
                    let Some(f) = rooms.of(level, i).filter(|_| {
                        let taken = core.is_some_and(|c| c.refused.is_none());
                        refused += usize::from(core.is_some() && !taken);
                        taken
                    }) else {
                        // Nothing but its lamp.
                        let lamp = own.iter().all(|p| p.name.contains("_light_"));
                        assert!(own.len() <= 1 && lamp, "{why}: {} pieces", own.len());
                        continue;
                    };
                    furnished += 1;
                    assert!(own.iter().all(|p| s.pieces.contains(&p.prop)), "{why}");
                    let lamps = h.lights.iter().filter(|l| l.within(level, room.floor));
                    assert!(lamps.count() > 0, "{why}: dark");

                    // What stands there is one step of its set, all of it.
                    let (step, size) = (f.step(&s.terms), f.tank(&s.terms));
                    let Some((a, least)) = f.set(step, size) else {
                        assert_eq!(room.spec.kind, RoomKind::Aquarium, "{why}");
                        continue;
                    };
                    let has = |p: &&Item| {
                        let q = p.piece(level, FOOTING).prop;
                        own.iter().any(|o| {
                            // A painting goes back to the leaf of its wall.
                            let slack = if thin(&q).is_some() { 0.16 } else { 0.001 };
                            let near = (0..2).all(|i| (o.prop.at[i] - q.at[i]).abs() < slack);
                            near && o.prop.model == q.model
                        })
                    };
                    let front = |p: &super::furnish::Piece| {
                        a.items.iter().filter(|i| closes(a, i)).any(|i| {
                            let q = i.piece(level, FOOTING).prop;
                            let near = (0..2).all(|i| (p.prop.at[i] - q.at[i]).abs() < 0.001);
                            near && p.prop.model == q.model
                        })
                    };
                    // The leaves around a tank are not hung.
                    let hung = own.iter().filter(|p| p.prop.role != Role::Finish);
                    for p in hung.filter(|p| !front(p)) {
                        let Some(i) = thin(&p.prop) else { continue };
                        let [a, b] = rooms::bounds(&p.prop).unwrap();
                        let mid = |j: usize| (a[j] + b[j]) * 0.5;
                        let gap = shell.iter().filter(|[c, d]| {
                            [1 - i, 2].iter().all(|&j| c[j] < mid(j) && mid(j) < d[j])
                        });
                        let gap = gap.map(|[c, d]| (a[i] - d[i]).max(c[i] - b[i]));
                        let gap = gap.fold(9., f32::min);
                        assert!((0. ..0.03).contains(&gap), "{why}: {} {gap} m off", p.name);
                    }
                    let kept = a.from(least);
                    // With too few lamps to go round some fixtures stay out.
                    let dark = |p: &&&Item| !p.part.model.name.contains("_light_");
                    assert!(kept.iter().filter(dark).all(has), "{why}");
                    let tank = (f.sets.len() == 3).then(|| f.tanks[size as usize]);
                    let high = ceiling(&s.pieces, room.floor, base);
                    check((plan, room.floor, high), a, least, tank, &panes, &why);
                    for p in kept.iter().filter(|p| p.part.stands()) {
                        let b = shape(&p.piece(level, FOOTING).prop, p.part.round);
                        for [low, high] in &shell {
                            // The rim of a floor leaf is 0.0081 of its scale
                            // higher than its face, and 12.5 is the largest.
                            if low[2] > b.z[1] || high[2] < b.z[0] + 0.102 {
                                continue;
                            }
                            let r = Rect::between([low[0], low[1]], [high[0], high[1]]);
                            let common = shared(&b.outline, &flat(r));
                            assert!(common < 0.002, "{why}: {} in the wall", p.part.model.name);
                        }
                    }
                }
            }

            // A survey ray starts clear of the furniture.
            for p in &s.probes {
                let mut q = p.at;
                let mut z = p.level as f32 * WALL_HEIGHT + 0.03;
                if let Some((axis, face)) = p.across {
                    q[axis] += face + 0.21 * face.signum();
                    z += 1.37;
                }
                let hit = s.furnishings.iter().flatten().find(|f| {
                    let [a, b] = rooms::bounds(&f.prop).unwrap_or([[0.; 3]; 2]);
                    let over = |i: usize| a[i] < q[i] && q[i] < b[i];
                    f.prop.collision && over(0) && over(1) && a[2] < z && z < b[2]
                });
                assert!(
                    hit.is_none(),
                    "{why}: {} before {q:?} on floor {}, {:?}",
                    hit.unwrap().name,
                    p.level,
                    p.across
                );
            }
        }
    }
    println!("{built} houses, {furnished} rooms furnished, {refused} without space");
    println!("{cut_off} drawings have no place for their stairs");
    // The stairs of 6.3 m fit into all of the 60 drawings. The oak ones of 12 m
    // did not fit into 11 of them. 168 of the 180 houses are built, the others
    // have more objects in the shell than they may have. 125 rooms are furnished.
    assert_eq!(cut_off, 0);
    assert!(built >= 150 && furnished >= 110 && refused > 0);
}

#[test]
fn a_larger_budget_keeps_every_room_a_smaller_one_furnished() {
    let mut grown = 0;
    for d in drawings().into_iter().step_by(5 * EVERY) {
        let interior = choices(&mut Dice(d.seed * 104_729), &d.plans);
        let mut before: Vec<(usize, usize)> = Vec::new();
        for objects in (50..=250).step_by(10) {
            let Ok(h) = raise_flat(&d.plans, interior, objects) else {
                assert!(before.is_empty(), "seed {}", d.seed);
                continue;
            };
            assert!(h.shell.pieces.len() <= objects as usize);
            let now = h.features.iter().filter(|f| f.refused.is_none());
            let now: Vec<_> = now
                .filter_map(|f| match f.want {
                    Some(Want::Room(level, i)) => Some((level, i)),
                    _ => None,
                })
                .collect();
            let kept = before.iter().all(|r| now.contains(r));
            assert!(
                kept,
                "seed {} at {objects}: {before:?} then {now:?}",
                d.seed
            );
            grown += usize::from(now.len() > before.len());
            // No room gets a larger set while another has nothing.
            let core = |w: Option<Want>| matches!(w, Some(Want::Room(..)));
            let left = |f: &&house::Feature| core(f.want) && f.refused == Some(FULL);
            if h.features.iter().any(|f| left(&f)) {
                let more = h.features.iter().filter(|f| {
                    f.refused.is_none() && f.objects > 0 && matches!(f.want, Some(Want::Step(..)))
                });
                let more = more.count();
                assert!(
                    more <= 2,
                    "seed {} at {objects}: {more} larger sets",
                    d.seed
                );
            }
            before = now;
        }
    }
    assert!(grown > 0);
}

#[test]
fn the_same_drawing_gives_the_same_house() {
    for d in drawings().into_iter().step_by(10 * EVERY) {
        let interior = choices(&mut Dice(d.seed), &d.plans);
        let two = [(); 2].map(|_| raise(&d.plans, interior, 220));
        if let [Ok(a), Ok(b)] = two {
            assert_eq!(a.shell.pieces, b.shell.pieces, "seed {}", d.seed);
            assert_eq!(a.lights, b.lights, "seed {}", d.seed);
            assert_eq!(a.report, b.report, "seed {}", d.seed);
        }
    }
}

/// A garage on the left turns the whole house round, choices included.
#[test]
fn a_reflected_drawing_gets_the_reflected_furniture() {
    let mut pieces = 0;
    for d in drawings().into_iter().step_by(3 * EVERY) {
        let interior = choices(&mut Dice(d.seed * 104_729), &d.plans);
        let (layout, floors) = reflected(&d.layout, &d.floors);
        let other = drawn(&layout, &floors).unwrap();
        let [Ok(a), Ok(b)] = [(&d.plans, interior), (&other, interior.mirrored())]
            .map(|(plans, interior)| raise(plans, interior, MAX_CLOSED as i32))
        else {
            continue;
        };
        assert!(alike(&a, &b), "seed {}", d.seed);
        for p in a.shell.furnishings.iter().flatten() {
            let ends = [&a, &b].map(|h| rooms::bounds(&h.stand.piece(&p.prop)));
            // Leaves and fish have no recorded box here.
            if let [Some([a, b]), Some([c, d])] = ends {
                // Seven models are up to 6 mm off the middle their pose uses.
                assert!((a[0] + d[0]).abs() < 0.013, "{}", p.name);
                assert!((b[0] + c[0]).abs() < 0.013, "{}", p.name);
                assert!(
                    (a[1] - c[1]).abs() + (b[1] - d[1]).abs() < 0.026,
                    "{}",
                    p.name
                );
                assert!(
                    (a[2] - c[2]).abs() + (b[2] - d[2]).abs() < 0.026,
                    "{}",
                    p.name
                );
                pieces += 1;
            }
        }
    }
    assert!(pieces * EVERY > 50, "{pieces}");
}

#[test]
pub(super) fn choices_are_read_from_a_plan_file() {
    let read = |text: &str| Interior::read(text.lines());
    // A drawing without any keeps the automatic ones.
    assert_eq!(
        read("pm_architect 1 28 18\nroom 1 2 3"),
        Ok(Interior::default())
    );
    assert_eq!(read(""), Ok(Interior::default()));
    let all = read(
        "pm_interior 1 house light_marble\n\
         pm_interior 1 room 1 0 style dark_club set full wall left\n\
         pm_interior 1 room 0 2 set none\n\
         pm_interior 1 room 0 3 wall off style auto look second",
    )
    .unwrap();
    assert_eq!(all.style, Some(Style::LightMarble));
    let club = all.room(1, 0);
    assert_eq!(club.style, Some(Style::DarkClub));
    assert_eq!(club.furniture, Furniture::Full);
    assert_eq!(club.feature, Feature::On(Edge::Left));
    assert_eq!(all.room(0, 2).furniture, Furniture::None);
    assert_eq!(all.room(0, 3).feature, Feature::Off);
    assert!(all.room(0, 3).second && !all.room(0, 2).second);
    assert_eq!(all.room(0, 0), RoomChoice::default());
    assert_eq!(all.style_of(1, 0), Style::DarkClub);
    assert_eq!(all.style_of(0, 3), Style::LightMarble);
    assert_eq!(all.mirrored().room(1, 0).feature, Feature::On(Edge::Right));
    assert_eq!(all.mirrored().mirrored(), all);
    let auto = read(
        "pm_interior 1 house auto\npm_interior 1 room 0 0 style auto set auto wall auto look auto",
    );
    assert_eq!(auto, Ok(Interior::default()));
    assert_eq!(Interior::default().style_of(0, 0), Style::WarmModern);
    for wrong in [
        "pm_interior",
        "pm_interior 2 house classic",
        "pm_interior 1 house modern",
        "pm_interior 1 room 0 0 style",
        "pm_interior 1 room 0 16 set none",
        "pm_interior 1 room 19 0 set none",
        "pm_interior 1 room 0 -1 set none",
        "pm_interior 1 room 0 0 set huge",
        "pm_interior 1 room 0 0 wall up",
        "pm_interior 1 garden classic",
    ] {
        assert!(read(wrong).unwrap_err().contains(wrong), "{wrong}");
    }
}

#[test]
fn a_room_follows_the_choices_made_for_it() {
    let fit = |kind, size, choice| {
        let plans = one(kind, size, RoomDoor::Double, Edge::Front, 0.).unwrap();
        let mut r = Rooms::new(&plans, styled(Style::Classic, choice), &open());
        r.fitted.pop()
    };
    let size = [8., 8.];
    let auto = RoomChoice::default();
    let whole = |f: &Fitted| matches!(f.steps.last(), Some(Step::Set { full: true, .. }));
    for kind in KINDS {
        assert!(fit(kind, size, with(Furniture::None)).is_none(), "{kind:?}");
        let small = fit(kind, size, with(Furniture::Small)).unwrap();
        assert!(!whole(&small), "{kind:?}");
        let full = fit(kind, size, with(Furniture::Full)).unwrap();
        assert!(whole(&full), "{kind:?}");
        // The core of the set alone is not what the player asked for, so the
        // rest of it is no extra either. Before a wall tank it is one plant.
        let tank = kind == RoomKind::Aquarium;
        assert!(full.whole() > 0 || full.steps.len() == 1 || tank, "{kind:?}");
        let f = fit(kind, size, auto);
        assert_eq!(f.is_none(), kind == RoomKind::Empty);
        assert!(f.is_none_or(|f| whole(&f)), "{kind:?}");
    }

    // The wall which was asked for, and nothing on it if it is off.
    for edge in [Edge::Rear, Edge::Left, Edge::Right] {
        let feature = Feature::On(edge);
        let f = fit(RoomKind::Living, size, RoomChoice { feature, ..auto }).unwrap();
        assert!(f.sets[0].iter().flatten().all(|a| a.feature == edge));
    }
    let feature = Feature::Off;
    for kind in KINDS {
        let Some(f) = fit(kind, size, RoomChoice { feature, ..auto }) else {
            continue;
        };
        for a in f.sets[0].iter().flatten() {
            let art = a.items.iter().any(|p| {
                let art = p.part.is_hung() && p.part.pose != Pose::Screen;
                art && p.part.wall == Wall::Feature
            });
            assert!(!art, "{kind:?}");
        }
        assert!(f.table_only);
    }

    // One room in another style than its house, down to the floor and with
    // its own stone on the walls.
    let plans = control();
    let mut interior = Interior::default();
    interior.style = Some(Style::LightMarble);
    let club = RoomChoice {
        style: Some(Style::DarkClub),
        ..auto
    };
    let (level, i) = (1, 1);
    assert!(interior.set_room(level, i, club));
    assert_eq!(
        interior.floor_of(level, i, plans[level].rooms[i].spec.finish),
        Material::Stone
    );
    let h = raise(&plans, interior, MAX_CLOSED as i32).unwrap();
    let r = h.shell.terms.rooms.as_ref().unwrap();
    assert_eq!(r.of(level, i).unwrap().style, Style::DarkClub);
    assert_eq!(r.of(level, 0).unwrap().style, Style::LightMarble);
    for (i, stone) in [(0, false), (1, true)] {
        let room = h.plans[level].rooms[i].floor;
        let base = level as f32 * WALL_HEIGHT;
        let grey = h.shell.pieces.iter().filter(|p| {
            let wall = p.role == Role::Finish && p.pitch == 0.;
            let near = |[a, b]: [[f32; 3]; 2]| {
                (0..2).all(|i| room.min[i] - 0.05 < a[i] && b[i] < room.max[i] + 0.05)
                    && base < b[2]
                    && a[2] < base + 3.
            };
            wall && p.model == mm3(Stone::Grey.model())
                && facade::bounds(p).is_some_and(|b| near(b.1))
        });
        assert_eq!(grey.count() > 0, stone, "room {i}");
    }
}

/// The points of a hall which somebody 0.9 m wide gets to from the first of
/// `starts`, on a grid of its own.
fn walked(house: Rect, blocks: &[Vec<Point>], starts: &[Point]) -> Vec<bool> {
    const STEP: f32 = 0.1;
    const RADIUS: f32 = 0.45;
    let n = [0, 1].map(|a| ((house.max[a] - house.min[a]) / STEP).round() as usize + 1);
    let at = |c: usize| {
        let i = [c % n[0], c / n[0]];
        [0, 1].map(|a| house.min[a] + i[a] as f32 * STEP)
    };
    // A lined outer wall ends 0.15 m from its line.
    let free: Vec<bool> = (0..n[0] * n[1])
        .map(|c| {
            let q = at(c);
            let wall = 0.15 + RADIUS;
            (0..2).all(|a| house.min[a] + wall <= q[a] && q[a] <= house.max[a] - wall)
                && blocks.iter().all(|b| away(q, b) >= RADIUS)
        })
        .collect();
    let mut seen = vec![false; free.len()];
    let by = |q: Point, c: usize| (0..2).all(|a| (at(c)[a] - q[a]).abs() < 0.16);
    let first = starts.first().copied();
    let mut next: Vec<usize> = first.map_or(Vec::new(), |q| {
        (0..free.len()).filter(|&c| free[c] && by(q, c)).collect()
    });
    while let Some(c) = next.pop() {
        if seen[c] || !free[c] {
            continue;
        }
        seen[c] = true;
        // The outermost points are never free.
        next.extend([c + 1, c - 1, c + n[0], c - n[0]]);
    }
    let reached = |&q: &Point| (0..free.len()).any(|c| seen[c] && by(q, c));
    starts.iter().map(reached).collect()
}

#[test]
fn halls_stay_open_between_all_doors_and_keep_off_the_glass() {
    let (mut groups, mut storeys) = (0, 0);
    for d in drawings().into_iter().step_by(EVERY) {
        let mut interior = choices(&mut Dice(d.seed * 104_729), &d.plans);
        interior.style = interior.style.or(Some(Style::LightMarble));
        let Ok(h) = raise(&d.plans, interior, MAX_CLOSED as i32) else {
            continue;
        };
        let rooms = h.shell.terms.rooms.as_ref().unwrap();
        let red = |p: &&Extra| p.model == mm3(super::hall::MEDALLION);
        let red = h.shell.pieces.iter().filter(red).count();
        assert_eq!(red, 0, "seed {}: medallions", d.seed);
        for (level, plan) in h.plans.iter().enumerate() {
            let why = format!("seed {} floor {level}", d.seed);
            // What the house shows, and the groups it had no objects for.
            let inside = |p: &super::furnish::Piece| plan.rooms.iter().any(|r| p.within(r.floor));
            let shown = h.shell.furnishings.iter().flatten().copied();
            let mut all: Vec<_> = shown.filter(|p| p.level == level && !inside(p)).collect();
            for suite in rooms.halls.iter().filter(|s| s.level == level) {
                groups += 1;
                // Only a storey which is there can be lit through a deck.
                for l in &suite.lamps {
                    let up = level + 1 == h.plans.len()
                        || far(WALL_HEIGHT - l.at[2], l.power) < THROUGH[0];
                    let down = level == 0 || far(l.at[2] + 0.5, l.power) < THROUGH[1];
                    let ends = l.at[2] + l.range < WALL_HEIGHT;
                    assert!(ends || up && down, "{why}: {:?} {l:?}", suite.kind);
                }
                for p in suite.pieces(FOOTING) {
                    let near = |q: &super::furnish::Piece| {
                        let by = |i: usize| (q.prop.at[i] - p.prop.at[i]).abs() < 0.001;
                        q.prop.model == p.prop.model && by(0) && by(1)
                    };
                    if !all.iter().any(near) {
                        all.push(p);
                    }
                }
            }
            storeys += usize::from(!all.is_empty());
            let base = level as f32 * WALL_HEIGHT;
            // Anything from the ankle to the head is in the way.
            let solid: Vec<_> = all
                .iter()
                .map(|p| (p.name, shape(&p.prop, false)))
                .filter(|(_, s)| s.z[0] < base + 1.9 && s.z[1] > base + 0.12)
                .collect();
            // The floor up to 0.9 m in front of the glass.
            let views: Vec<_> = seen_glass(&h.shell.pieces, base)
                .into_iter()
                .map(|mut r| {
                    let thin = usize::from(r.max[1] - r.min[1] < r.max[0] - r.min[0]);
                    // The box of a pane is thicker than its glass.
                    let middle = r.center()[thin];
                    r.min[thin] = middle - 0.9;
                    r.max[thin] = middle + 0.9;
                    flat(r)
                })
                .collect();
            for (name, s) in &solid {
                for r in &plan.rooms {
                    let common = shared(&s.outline, &flat(r.floor));
                    assert!(common < 0.002, "{why}: {name} in {:?}", r.spec.kind);
                }
                if h.plans.len() > 1 {
                    let common = shared(&s.outline, &flat(LANDING));
                    assert!(common < 0.002, "{why}: {name} on the stairs");
                }
                for ground in h.shell.climb.floor(level) {
                    let common = shared(&s.outline, &flat(ground));
                    assert!(common < 0.002, "{why}: {name} in the way up");
                }
                for door in &plan.doors {
                    let common = shared(&s.outline, &flat(reef::approach(door)));
                    assert!(common < 0.012, "{why}: {name} before a door");
                }
                // A plant may stand in the corner beside a window.
                let clear = |q: &Vec<Point>| shared(&s.outline, q) < 0.002;
                let plant = name.starts_with("veg_");
                assert!(
                    plant || views.iter().all(clear),
                    "{why}: {name} at the glass"
                );
            }

            // Whatever is joined in an empty hall stays joined.
            let wall = |r: Rect| {
                let [min, max] = [r.min.map(|v| v - 0.15), r.max.map(|v| v + 0.15)];
                flat(Rect { min, max })
            };
            let mut blocks: Vec<_> = plan.rooms.iter().map(|r| wall(r.floor)).collect();
            let shafts = &h.shell.climb.shafts;
            let up = shafts.get(level).map(|s| s.end(true));
            let down = level.checked_sub(1).map(|i| shafts[i].end(false));
            let flights: Vec<_> = up.into_iter().chain(down).collect();
            blocks.extend(flights.iter().map(|e| flat(e.barrier)));
            let mut starts: Vec<Point> = flights.iter().map(|e| e.stop).collect();
            for door in &plan.doors {
                let a = usize::from(door.span.axis == Axis::X);
                let both = [0.65, -0.65].map(|v| {
                    let mut c = door.span.center();
                    c[a] += v;
                    c
                });
                let within = |r: Rect, q: Point| (0..2).all(|i| r.min[i] < q[i] && q[i] < r.max[i]);
                let hall = |q: &Point| {
                    within(plan.house, *q) && !plan.rooms.iter().any(|r| within(r.floor, *q))
                };
                starts.extend(both.into_iter().find(hall));
            }
            let empty = walked(plan.house, &blocks, &starts);
            blocks.extend(solid.into_iter().map(|(_, s)| s.outline));
            let full = walked(plan.house, &blocks, &starts);
            assert_eq!(empty, full, "{why}: a way is closed, {starts:?}");
        }
    }
    println!("{groups} groups in the halls of {storeys} storeys");
    assert!(groups * EVERY >= 80 && storeys * EVERY >= 60);
}

/// Two floors with rooms along both sides, more than the lamps go round.
fn crowded() -> Vec<Plan> {
    let design = Design::default();
    let source = Layout::from_design(&design).unwrap().rooms[0];
    let mut l = Layout::blank(20, 18, design.garage);
    let (low, high) = (l.house.min, l.house.max);
    let mut floors = Vec::new();
    for level in 0..2 {
        let mut rooms = Vec::new();
        for i in 0..5 {
            let mut p = source;
            p.room.id.side = [Side::Left, Side::Right][i % 2];
            p.room.id.pair = i / 2;
            p.room.spec.kind = KINDS[level * 6 + i];
            p.room.spec.door = RoomDoor::Single;
            (p.door_edge, p.offset_m) = ([Edge::Right, Edge::Left][i % 2], 0.);
            let x = [low[0], high[0] - 5.][i % 2];
            let y = high[1] - 6. * (i / 2 + 1) as f32;
            p.room.floor = Rect::between([x, y], [x + 5., y + 6.]);
            l.rooms.clone_from(&rooms);
            l.rooms.push(p);
            l.upstairs = level > 0;
            l.plan().unwrap();
            rooms.push(p);
        }
        floors.push(rooms);
    }
    drawn(&l, &floors).unwrap()
}

#[test]
fn a_crowded_house_lights_every_room_and_gives_each_its_turn() {
    let both = crowded();
    for floors in 1..=2 {
        let plans = &both[..floors];
        let furnished = turns(plans);
        let all: usize = plans.iter().map(|p| p.rooms.len()).sum();
        // One floor has space for all of them. The finished shell of both
        // leaves what the smallest sets have to share, the smallest first.
        let h = raise_flat(plans, Interior::default(), MAX_CLOSED as i32).unwrap();
        let mut spare = MAX_CLOSED - h.features[0].objects;
        let rooms = h.shell.terms.rooms.as_ref().unwrap();
        let least = |f: &Fitted| match f.set(f.steps[0], reef::Size::Table) {
            // Without its lamp, which comes after the furniture of all rooms.
            Some((set, least)) => set.with(least, false).len(),
            None => panic!("no set for {} {}", f.level, f.room),
        };
        let mut sizes: Vec<_> = rooms.fitted.iter().map(least).collect();
        sizes.sort_unstable();
        let fit = sizes.iter().take_while(|&&n| {
            let ok = n <= spare;
            spare = spare.saturating_sub(n);
            ok
        });
        assert_eq!(furnished, fit.count(), "{floors} floors: {sizes:?}");
        assert!(rooms.fitted.len() == all && (floors == 2 || furnished == all));
    }
}

/// What a house does without first: extras, the full sets of the rooms, the
/// middle of the halls upstairs, the entrance hall, which counts as a room, and
/// last what the player chose, here the tanks.
#[test]
fn extras_come_after_the_stairs_the_tanks_and_the_rooms() {
    let drawn = drawings().into_iter().step_by(EVERY).map(|d| d.plans);
    const LAST: usize = 9;
    let mut counts = [0; 10];
    for plans in drawn.chain([control(), crowded()]) {
        let Ok(h) = raise(&plans, Interior::default(), MAX_CLOSED as i32) else {
            continue;
        };
        assert!(h.shell.pieces.len() <= 240);
        let rooms = h.shell.terms.rooms.as_ref().unwrap();
        let light = |n: usize| {
            let h = &rooms.halls[n];
            h.rank == 0 && h.kind == super::salon::Kind::Light
        };
        let first = |n: usize| {
            let level = rooms.halls[n].level;
            light(n) && !(0..n).any(|m| light(m) && rooms.halls[m].level == level)
        };
        let rank = |want: Want| match want {
            Want::Room(..) => 0,
            Want::Lamp(..) => 1,
            Want::Salon(_, n) if first(n) => 2,
            Want::Tank(.., reef::Size::One) => 3,
            Want::Salon(0, n) if rooms.halls[n].is_main() => 4,
            Want::Salon(_, n) if rooms.halls[n].is_main() => 5,
            Want::Salon(_, n) if light(n) => 6,
            Want::Tank(.., reef::Size::Full) => 7,
            Want::Step(level, i, n) => {
                let all = &rooms.fitted;
                let f = all.iter().find(|f| (f.level, f.room) == (level, i));
                let before = &f.unwrap().steps[..n];
                let whole = |s: &Step| matches!(s, Step::Set { full: true, .. });
                // A plant is all that an aquarium still misses then.
                let tank = matches!(before[0], Step::Tank) && before.len() > 1;
                if tank || before.iter().any(whole) {
                    LAST
                } else {
                    7
                }
            }
            Want::Salon(_, n) if rooms.halls[n].rank == 0 => 8,
            _ => LAST,
        };
        let wants = h.features.iter().filter_map(|f| f.want);
        let ranks: Vec<_> = wants.map(rank).collect();
        let kept = ranks.iter().filter(|&&r| r < LAST);
        assert!(kept.is_sorted(), "{ranks:?}");
        for r in ranks {
            counts[r] += 1;
        }
    }
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
}

/// One floor of a layout with these rooms, each with a double door in the
/// middle of an edge.
fn storey(l: &mut Layout, rooms: &[(RoomKind, Point, Point, Edge)]) -> Plan {
    let source = Layout::from_design(&Design::default()).unwrap();
    let place = |(i, &(kind, low, high, edge)): (usize, &(RoomKind, Point, Point, Edge))| {
        let mut p = source.rooms[i];
        p.room.floor = Rect::between(low, high);
        p.room.spec.kind = kind;
        p.room.spec.door = RoomDoor::Double;
        (p.door_edge, p.offset_m) = (edge, 0.);
        p
    };
    l.rooms = rooms.iter().enumerate().map(place).collect();
    l.plan().unwrap()
}

/// The compact plan of the surveys: one floor of 18 x 12 m with the garage on
/// the left.
pub(super) fn compact() -> Vec<Plan> {
    use super::super::mansionplan::{Attachment, Drive, FrontDoor, GarageSpec};
    let garage = GarageSpec {
        side: Side::Left,
        attachment: Attachment::Attached,
        drive: Drive::Front,
        bays: 2,
        depth_m: 10,
    };
    let mut l = Layout::blank(18, 12, garage);
    (l.front, l.front_x, l.garden_x, l.garage_y) = (FrontDoor::Sliding, 2.5, -1., 5.5);
    let rooms = [
        (RoomKind::Kitchen, [-9., 0.], [-4., 4.], Edge::Right),
        (RoomKind::Living, [-9., 7.], [-3., 12.], Edge::Right),
        (RoomKind::Bedroom, [3., 6.], [9., 12.], Edge::Left),
    ];
    vec![storey(&mut l, &rooms)]
}

/// The wide plan of the surveys, which has two vehicles: two floors of 34 x
/// 16 m with an aquarium and a detached garage.
fn wide(vehicles: u8) -> Vec<Plan> {
    use super::super::mansionplan::{Attachment, Drive, GarageSpec};
    let garage = GarageSpec {
        side: Side::Right,
        attachment: Attachment::Detached,
        drive: Drive::Front,
        bays: vehicles.max(1),
        depth_m: 10,
    };
    let mut l = Layout::blank(34, 16, garage);
    (l.front_x, l.garden_x, l.garage_y) = (-2., 2., 8.);
    let ground = [
        (RoomKind::Dining, [-17., 10.], [-10., 16.], Edge::Right),
        (RoomKind::Study, [11., 10.], [17., 16.], Edge::Left),
    ];
    let above = [
        (RoomKind::Aquarium, [9., 10.], [17., 16.], Edge::Left),
        (RoomKind::Bedroom, [-17., 10.], [-11., 16.], Edge::Right),
    ];
    let ground = storey(&mut l, &ground);
    l.upstairs = true;
    let plans = vec![ground, storey(&mut l, &above)];
    let bare = |p: Plan| p.without_garage().unwrap();
    match vehicles {
        0 => plans.into_iter().map(bare).collect(),
        _ => plans,
    }
}

/// A plan on a plot, without its garage where no road leads to it.
fn on_plot(id: &str, plans: &[Plan]) -> (Vec<Plan>, Site) {
    let plot = super::super::plots::PLOTS.iter().find(|p| p.id == id);
    let lot = super::plot::on(plot.unwrap(), plans).unwrap();
    (lot.plans, lot.site)
}

/// The rooms and entrance halls without furniture of a plan on a plot, in every
/// style, and the objects of the empty house.
fn left_empty(id: &str, plans: &[Plan]) -> Vec<String> {
    let (plans, site) = on_plot(id, plans);
    let mut out = Vec::new();
    for style in Style::ALL {
        let mut interior = Interior::default();
        interior.style = Some(style);
        let choices = Choices::styled(None, interior);
        let h = house::resolve(&plans, choices, site, leaving(MAX_CLOSED as i32)).unwrap();
        // Whatever the resolver says, a piece stands in every other room.
        let empty = h.empty_rooms();
        let shell = h.features[0].objects;
        let halls = &h.shell.terms.rooms.as_ref().unwrap().halls;
        let mut main = halls.iter().filter(|s| s.level == 0 && s.is_main());
        let all = || h.shell.furnishings.iter().flatten();
        let bare = !main.any(|s| all().any(|p| s.has(p)));
        assert_eq!(bare, h.empty_entrance().is_some(), "{id} {style:?}");
        if bare {
            out.push(format!("{style:?} with {shell}: entrance hall"));
        }
        for (level, plan) in h.plans.iter().enumerate() {
            for (i, room) in plan.rooms.iter().enumerate() {
                let mut all = h.shell.furnishings.iter().flatten();
                let bare = !all.any(|p| p.level == level && p.within(room.floor));
                let said = empty.iter().any(|e| (e.0, e.1) == (level, i));
                let kind = room.spec.kind;
                assert_eq!(bare, said, "{id} {style:?}: {kind:?} on floor {level}");
                if bare {
                    out.push(format!("{style:?} with {shell}: {kind:?} on floor {level}"));
                }
            }
        }
    }
    out
}

#[test]
fn no_drawn_room_stays_empty() {
    for (name, plans) in [("control", control()), ("compact", compact())] {
        for id in ["watson", "westkey"] {
            assert_eq!(left_empty(id, &plans), [""; 0], "{name} at {id}");
        }
    }
    // Without the large panes and the smaller garage the shell of the wide
    // house and its stairs had 216 or 217 objects at Watson. Its four rooms
    // with their lamps need 218 or fewer and its entrance hall 215 or 214.
    for id in ["watson", "westkey"] {
        assert_eq!(left_empty(id, &wide(2)), [""; 0], "wide at {id}");
    }
}

/// What the wide house has with this many objects in its shell and its stairs.
/// A player can have 240, and the house buys in this order:
///
/// | Bought | Objects | Shell up to |
/// |---|---|---|
/// | Smallest set of every room | 5 + 5 + 3 + 3 = 16 | 240 - 16 = 224 |
/// | A lamp for 4 rooms and 2 halls | 16 + 4 + 2 = 22 | 240 - 22 = 218 |
/// | Group of the entrance hall | 22 + 3 = 25, or 22 + 4 = 26 | 215, or 214 |
/// | Tank along the wall in place of the group | 22 + 15 = 37 | 240 - 37 = 203 |
/// | Both | 37 + 3 = 40, or 37 + 4 = 41 | 200, or 199 |
///
/// A bound of two values comes from the group of the entrance hall. It has 1
/// sofa in two of the styles and 2 in the others. The tank goes before the
/// group, because it belongs to a room which the player drew. Over 203 it
/// stands on its table.
fn check_wide(h: &House, style: Style, shell: usize, why: &str) {
    let free = 240 - shell;
    // The smallest sets of the dining room, the aquarium with the tank on its
    // table and without seats, the study and the bedroom.
    let rooms = 5 + 5 + 3 + 3;
    // One for each of them and for the hall of both floors. They hang clear of
    // the boxes of the 6 blinds downstairs and the 2 upstairs, so none of them
    // costs another blind.
    let lamps = rooms + 4 + 2;
    // One curved sofa, a table and a rug, or two sofas, a table and a rug.
    let hall = match style {
        Style::WarmModern | Style::LightMarble => 3,
        Style::DarkClub | Style::Classic => 4,
    };
    // 4 stones of the plinth, the bed, 2 panes, 2 leaves over them, the back,
    // the blue pane, 5 fish and 5 plants are 21 objects, with 2 lamps before
    // them. The 5 of the tank on its table and its lamp go, and so do 2 leaves
    // which the wall behind the tank no longer needs.
    let tank = lamps + (4 + 1 + 2 + 2 + 1 + 1 + 5 + 5) + 2 - 5 - 1 - 2;
    let entrance = if free < tank { lamps } else { tank } + hall;
    assert_eq!(h.empty_rooms().is_empty(), free >= rooms, "{why}");
    assert_eq!(h.empty_entrance().is_none(), free >= entrance, "{why}");
    let table = (free < tank).then_some(FULL);
    if free >= rooms {
        assert_eq!(h.aquariums(), [(1, 0, table)], "{why}");
        assert_eq!(h.shell.tanks.len(), usize::from(table.is_none()), "{why}");
    }
    assert_eq!(h.without_lamp().is_empty(), free >= lamps, "{why}");
    // 240 - 41: everything, also with two sofas.
    if shell <= 199 {
        assert!(h.empty_rooms().is_empty() && h.empty_entrance().is_none() && table.is_none());
    }
}

/// The tank along the wall goes in by itself as soon as the shell leaves it
/// the objects, and a house without it says so.
#[test]
fn a_smaller_shell_brings_the_entrance_hall_and_then_the_wall_tank() {
    let built = |(plans, site): &(Vec<Plan>, Site), style, most: usize| {
        let mut interior = Interior::default();
        interior.style = Some(style);
        let choices = Choices::styled(None, interior);
        house::resolve(plans, choices, *site, leaving(most as i32)).unwrap()
    };
    // Real shells: without a garage and with a small and a large one.
    for vehicles in [0, 2, 6] {
        let plans = wide(vehicles);
        for (n, place) in [(plans.clone(), Site::SURVEY), on_plot("watson", &plans)]
            .iter()
            .enumerate()
        {
            for style in [Style::WarmModern, Style::Classic] {
                let h = built(place, style, 240);
                let shell = h.features[0].objects;
                let why = format!("{vehicles} vehicles, {style:?}, place {n}, shell {shell}");
                check_wide(&h, style, shell, &why);
            }
        }
    }
    // Objects taken off the 240 are as good as objects in the shell.
    let place = (wide(0), Site::SURVEY);
    for style in Style::ALL {
        let own = built(&place, style, 240).features[0].objects;
        for shell in [199, 200, 201, 203, 204, 214, 215, 216, 218, 219, 224, 225] {
            let h = built(&place, style, 240 + own - shell);
            // Before its entrance hall stays empty, the stairs go where they
            // need fewer objects. And without the lamp of a set which finds no
            // place, the ceiling around the stairs can take a blind more.
            let shell = shell + h.features[0].objects - own;
            check_wide(&h, style, shell, &format!("{style:?} with {shell}"));
        }
    }
}

/// The second group of the entrance hall, or two armchairs in its place where
/// the house has one object too few, and only then more for upstairs.
#[test]
fn the_entrance_hall_is_full_before_the_one_upstairs() {
    use super::salon::Kind;
    // Two sofas, a table, a rug and a plant. The armchairs go without the
    // plant.
    const SOFAS: usize = 5;
    const CHAIRS: usize = 4;
    let bare = control().into_iter().map(|p| p.without_garage().unwrap());
    let mut seen = 0;
    for plans in [control(), bare.collect()] {
        for style in Style::ALL {
            // What stands there with this many objects for the house, and how
            // many the house has before it.
            let look = |budget: usize| {
                let mut interior = Interior::default();
                interior.style = Some(style);
                let h = raise(&plans, interior, budget as i32).unwrap();
                let halls = &h.shell.terms.rooms.as_ref().unwrap().halls;
                let why = format!("{style:?} with {budget}");
                let second = |s: &super::salon::Suite| s.level == 0 && s.kind == Kind::Lounge;
                let n = halls.iter().position(second).expect(&why);
                assert!(halls[n + 1].instead && halls[n + 1].kind == Kind::Chairs);
                let at = |n: usize| {
                    let want = Some(Want::Salon(halls[n].level, n));
                    h.features.iter().position(|f| f.want == want).expect(&why)
                };
                let order = |level: usize| {
                    let all = halls.iter().enumerate();
                    let more = all.filter(move |(_, s)| s.level == level && s.rank == 1);
                    more.map(|(n, _)| at(n))
                };
                assert!(order(0).max() < order(1).min(), "{why}");
                let used: usize = h.features[..at(n)].iter().map(|f| f.objects).sum();
                (used, [n, n + 1].map(|n| h.features[at(n)].objects))
            };
            let (before, full) = look(240);
            println!("{style:?}: {before} before {full:?}");
            // One with a garage can be full before the turn of this group.
            if full != [SOFAS, 0] {
                assert!(
                    240 < before + 1 + SOFAS,
                    "{style:?} after {before}: {full:?}"
                );
                continue;
            }
            // A fixture which gets no lamp is taken down at the end. The count
            // is one lower then than it was when this group had its turn.
            let first = before + CHAIRS;
            let turn = [0, 1].map(|dark| look(first + dark).1);
            let dark = turn.iter().position(|&t| t == [0, CHAIRS]);
            let dark = dark.unwrap_or_else(|| panic!("{style:?} after {before}: {turn:?}"));
            assert_eq!(look(first + dark - 1).1, [0, 0], "{style:?} after {before}");
            assert_eq!(
                look(first + dark + 1).1,
                [SOFAS, 0],
                "{style:?} after {before}"
            );
            seen += 1;
        }
    }
    assert!(seen >= 4, "{seen}");
}

/// Rooms with furniture in the largest house, while its budget grows.
fn turns(plans: &[Plan]) -> usize {
    let mut before = 0;
    for objects in (60..=MAX_CLOSED as i32).step_by(3 * EVERY) {
        let Ok(h) = raise_flat(plans, Interior::default(), objects) else {
            assert_eq!(before, 0);
            continue;
        };
        assert!(h.lights.len() <= 24);
        let mut now = 0;
        for f in &h.features {
            if let (Some(Want::Room(level, i)), None) = (f.want, f.refused) {
                assert!(f.lights > 0, "{level} {i} is dark with {objects}");
                now += 1;
            }
        }
        assert!(now >= before, "{now} rooms with {objects}, {before} before");
        before = now;
    }
    before
}

/// No ring, pendant or table lamp stands dark in a house, and what hangs
/// leaves the head free.
#[test]
fn every_fixture_in_a_house_has_a_lamp_of_its_own() {
    let mut fixtures = 0;
    let mut houses: Vec<_> = drawings()
        .into_iter()
        .step_by(EVERY)
        .map(|d| d.plans)
        .collect();
    houses.extend([control(), crowded()]);
    for (n, plans) in houses.iter().enumerate() {
        for style in Style::ALL {
            let mut interior = Interior::default();
            interior.style = Some(style);
            let Ok(h) = raise(plans, interior, MAX_CLOSED as i32) else {
                continue;
            };
            assert!(h.lights.len() <= 24);
            let mut free: Vec<Point3> = h.lights.iter().map(|l| l.position()).collect();
            for p in h.shell.pieces.iter() {
                let Some(m) = rooms::box_of(p.model).filter(|m| m.name.contains("_light_")) else {
                    continue;
                };
                let why = format!("house {n} {}: {} at {:?}", style.id(), m.name, p.at);
                let [low, high] = rooms::bounds(p).unwrap();
                let c = [0, 1].map(|i| (low[i] + high[i]) * 0.5 + ORIGIN[i]);
                let away = |l: &Point3| (l[0] - c[0]).hypot(l[1] - c[1]);
                let deck = (low[2] / WALL_HEIGHT).floor() * WALL_HEIGHT;
                let hangs = low[2] - deck > 1.9;
                let own = free.iter().position(|l| {
                    let under = low[2] - (l[2] - ORIGIN[2]);
                    if hangs {
                        // The lamp of a flat one is 2.05 m over the floor, and
                        // under an upper floor the ceiling can be this high.
                        let most = super::envelope::HIGHEST - 2.05;
                        away(l) < 0.05 && (0.04..most).contains(&under)
                    } else {
                        // Beside the shade, in the upper half of the lamp.
                        away(l) < 0.45 && (low[2] - high[2]) < under && under < 0.
                    }
                });
                let Some(own) = own else {
                    panic!("{why}: dark");
                };
                // One lamp does not make two fixtures shine.
                free.swap_remove(own);
                fixtures += 1;
            }
        }
    }
    println!("{fixtures} fixtures in {} drawings", houses.len());
    assert!(fixtures * EVERY > 500);
}

/// The mean, the most of the darkest tenth, and the most of all.
fn spread(mut light: Vec<f32>) -> [f32; 3] {
    light.sort_by(f32::total_cmp);
    let n = light.len();
    [
        light.iter().sum::<f32>() / n as f32,
        light[n / 10],
        light[n - 1],
    ]
}

/// The light on the walls and on the floor of one room, or of all halls of a
/// floor, and the most of both as if all stone was white. What stands behind
/// the front of a wall tank does not count.
///
/// The most is about stone which burns out, and that needs red, green and blue
/// at 250 or more together. The lamps in the water are blue and most of them
/// have no red at all, so for the most they count as the eye sees them, with
/// 0.18 and 0.55 of their light (`Light::as_seen`). In HomeScout 20261222-151122-667 the wall before a tank
/// took 31,600 from them and showed 186 226 239. How dark a room may be is
/// still measured with all of their light.
fn light_in(h: &House, level: usize, room: Option<usize>) -> ([[f32; 3]; 2], [f32; 2]) {
    const STEP: f32 = 0.5;
    let (plan, base) = (&h.plans[level], level as f32 * WALL_HEIGHT);
    let tank = h
        .shell
        .tanks
        .iter()
        .find(|t| t.0 == level && Some(t.1) == room);
    let within = |r: Rect, p: [f32; 2], by: f32| {
        (0..2).all(|i| r.min[i] + by < p[i] && p[i] < r.max[i] - by)
    };
    let mine = |p: [f32; 2]| {
        let at = plan.rooms.iter().position(|r| within(r.floor, p, 0.));
        at == room
            && within(plan.house, p, 0.)
            && !tank.is_some_and(|t| within(t.2.footprint(), p, -0.3))
    };
    let area = room.map_or(plan.house, |i| plan.rooms[i].floor);
    let n = [0, 1].map(|i| ((area.max[i] - area.min[i]) / STEP).round() as usize);
    let rooms = h.shell.terms.rooms.as_ref().unwrap();
    let stones = interior::faces(&h.plans, &h.shell, rooms);
    let seen: Vec<_> = h.lights.iter().map(|l| l.as_seen()).collect();
    let (mut walls, mut floor, mut most) = (Vec::new(), Vec::new(), [0f32; 2]);
    for c in (0..n[0]).flat_map(|x| (0..n[1]).map(move |y| [x, y])) {
        let at = [0, 1].map(|i| area.min[i] + (c[i] as f32 + 0.5) * STEP);
        if !mine(at) {
            continue;
        }
        let light = super::lights::on(&h.lights, [at[0], at[1], base], [0., 0., 1.]);
        let [under, inner, outer] = stones.more(plan, level, at);
        let bright = super::lights::on(&seen, [at[0], at[1], base], [0., 0., 1.]);
        most[1] = most[1].max(bright / under);
        floor.push(light);
        for (i, out) in [(0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
            let mut next = at;
            next[i] -= out * STEP;
            if mine(next) || tank.is_some_and(|t| within(t.2.footprint(), next, -0.3)) {
                continue;
            }
            let mut face = [0.; 3];
            face[i] = out;
            let mut foot = at;
            foot[i] -= out * STEP * 0.5;
            let outside = super::lights::is_outer(plan, foot, [face[0], face[1]]);
            for z in [0.4, 1., 1.6, 2.2, 2.8] {
                let on = [foot[0], foot[1], base + z];
                let light = super::lights::on(&h.lights, on, face);
                let bright = super::lights::on(&seen, on, face);
                most[0] = most[0].max(bright / if outside { outer } else { inner });
                walls.push(light);
            }
        }
    }
    ([spread(walls), spread(floor)], most)
}

#[test]
fn no_room_and_no_passage_of_a_finished_house_is_dark() {
    let named = [control(), compact(), wide(0), crowded()];
    let mut houses: Vec<_> = Style::ALL
        .into_iter()
        .flat_map(|style| named.iter().map(move |p| (p.clone(), style)))
        .collect();
    let more = drawings().into_iter().zip(Style::ALL.into_iter().cycle());
    houses.extend(more.map(|(d, style)| (d.plans, style)));
    for (n, (plans, style)) in houses.iter().enumerate() {
        let mut interior = Interior::default();
        interior.style = Some(*style);
        let Ok(h) = raise(plans, interior, MAX_CLOSED as i32) else {
            continue;
        };
        assert!(h.lights.len() <= super::lights::LIMIT);
        for (level, plan) in h.plans.iter().enumerate() {
            for room in (0..plan.rooms.len()).map(Some).chain([None]) {
                let what = room.map(|i| plan.rooms[i].spec.kind);
                let ([walls, floor], most) = light_in(&h, level, room);
                let why = format!(
                    "house {n} {} level {level} {what:?}: {walls:.0?} {floor:.0?}",
                    style.id()
                );
                // Stone with 400 on it is grey 58 of 255 in the picture. The case on
                // its table shows its water only in a darker room.
                let least = match what {
                    Some(RoomKind::Aquarium) => 300.,
                    _ => 400.,
                };
                assert!(walls[0] > least && floor[0] > least, "{why}");
                assert!(walls[1] > 100. && floor[1] > 75., "{why}");
                // White stone burns out from about 4600 on.
                assert!(most[1] < 4000. && most[0] < 5000., "{why}: {most:.0?}");
            }
        }
    }
}

/// The tank along a wall lights its room only in a survey which asks for it,
/// and nothing else in the house changes.
#[test]
fn a_survey_can_let_the_tank_light_its_room() {
    use super::lights::{Glow, Light, on};
    let built = |glow| {
        let mut interior = Interior::default();
        (interior.style, interior.glow) = (Some(Style::WarmModern), glow);
        raise(&control(), interior, MAX_CLOSED as i32).unwrap()
    };
    let glow = |pale, blue| built(Glow { pale, blue });
    let usual = built(Interior::default().glow);
    assert_eq!(usual.lights, glow(false, false).lights);
    let [lit, blue] = [glow(true, false), glow(false, true)];
    let both = glow(true, true);
    let pieces = |h: &House| {
        let inside = h.shell.furnishings.iter().flatten().map(|p| &p.prop);
        let all = h.shell.pieces.iter().chain(inside);
        all.map(|p| (p.model, p.at.map(f32::to_bits)))
            .collect::<Vec<_>>()
    };
    // Two lamps for each kind, with the same power and at the same places.
    for (h, lamps, ranges) in [
        (&lit, 2, [5.; 2]),
        (&blue, 2, [7.; 2]),
        (&both, 4, [5., 7.]),
    ] {
        assert_eq!(pieces(&usual), pieces(h));
        assert_eq!(usual.lights.len(), h.lights.len());
        let pairs = usual.lights.iter().zip(&h.lights);
        let changed: Vec<_> = pairs.filter(|(a, b)| a != b).collect();
        assert_eq!(changed.len(), lamps);
        for (a, b) in changed {
            assert!(a.is_water() && b.is_water());
            assert_eq!((a.position(), a.power()), (b.position(), b.power()));
            assert!(a.range() < 4.1 && ranges.contains(&b.range()));
        }
    }
    // On the floor in front of the middle of the pane.
    let (level, _, d) = &usual.shell.tanks[0];
    let floor = |h: &House, out: f32| {
        let water: Vec<Light> = h.lights.iter().filter(|l| l.is_water()).copied().collect();
        let [x, y] = d.point(0., d.tank.front() + out);
        on(&water, [x, y, *level as f32 * WALL_HEIGHT], [0., 0., 1.])
    };
    assert_eq!([1.5, 2.5, 2.9].map(|out| floor(&usual, out)), [0.; 3]);
    assert!(floor(&lit, 1.5) > 600. && floor(&lit, 2.9) > 100.);
    assert!(floor(&blue, 1.5) > 200. && floor(&both, 1.5) > floor(&lit, 1.5) + 200.);
}

/// The desk calls a room empty exactly if the finished house leaves it so.
#[test]
fn the_desk_tells_which_rooms_stay_empty() {
    let mut empty = [0; 3];
    for d in drawings() {
        let Ok(h) = raise(&d.plans, Interior::default(), MAX_CLOSED as i32) else {
            continue;
        };
        let rooms = h.shell.terms.rooms.as_ref().unwrap();
        for (level, plan) in d.plans.iter().enumerate() {
            let check = house::fit_checker(plan);
            for (i, room) in plan.rooms.iter().enumerate() {
                let what = format!("seed {} floor {level} room {i}", d.seed);
                let issue = check(room);
                let bare = rooms.of(level, i).is_none();
                let drawn = room.spec.kind == RoomKind::Empty;
                assert_eq!(issue.is_some(), bare && !drawn, "{what} {issue:?}");
                empty[match issue {
                    None => 0,
                    Some(FitIssue::Space) => 1,
                    Some(FitIssue::Door(e)) => {
                        let door = plan.doors.iter().find(|d| d.entrance == e).unwrap();
                        let [a, b] = [reef::approach(door), room.floor];
                        let meet = (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i]);
                        assert!(meet, "{what} {e:?}");
                        2
                    }
                }] += 1;
            }
        }
    }
    assert!(empty.iter().all(|&n| n > 0), "{empty:?}");
}
