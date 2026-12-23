//! What a saved drawing should turn into, worked out without the game. The
//! survey script reads this record for its counts, camera and shots.
use super::super::mansionplan::edit::Edge;
use super::super::mansionplan::{Axis, Entrance, Rect, Room, shaft::Shaft};
use super::super::{architect, grass};
use super::house::{self, Choices};
use super::{
    Extra, ORIGIN, Plan, Shell, WALL_HEIGHT, choice, facade, furnish, lights, rooms, site, stroll,
    world,
};
use std::fmt::Write;

/// The first view starts once the house has been checked, 16 s after the
/// player reaches the site. Each one is held for 4.4 s and shot after 1.35 s.
const FIRST: f32 = 26.;
/// The same for a tall house of models. The player arrives after 10 s, 7,000
/// checks take up to 40 s, and the rest is for the plan of five floors, to write
/// its models and to load them.
const TALL_FIRST: f32 = 90.;
const HOLD: f32 = 4.4;
const SETTLE: f32 = 1.35;
/// Two minutes of views. More rooms than this need a second plan file.
const MAX_VIEWS: usize = 27;
const EYE: f32 = 1.65;
/// Slowest walk, and the time to turn and to stop. He took 6 s for the 7.2 m
/// of a flight (HomeScout 20261222-110603-675).
const WALK: f32 = 1.3;
const TURN: f32 = 4.;
/// When he begins the upper half of a flight, up and down, and is on the lower
/// half on his way down. Between two pictures of the upper half.
const UPPER: [f32; 2] = [3.0, 0.5];
const LOWER: f32 = 4.7;
const CLOSE: f32 = 0.5;

fn mark(i: u8) -> String {
    char::from(b'a' + i).into()
}
const RETURN: &str = "1194.8,-1510.49,2.1,0";
/// The knee of the player over the hall floor, for the grass of a plot.
const KNEE: f32 = 0.5;
/// The 240 objects of the largest house are gone within this time, and the
/// grass has grown back.
const CLEARED: f32 = 12.;

/// A close picture of a tank: its floor and room, its name, and in the drawn
/// frame where it is taken from and what it looks at.
type Close = (usize, usize, &'static str, [f32; 3], [f32; 3]);

/// The pictures of every tank from one of its seats and through its middle.
/// The seats of a tank along the wall stand 1.4 m from its middle and 0.95 m
/// before it. One more picture goes along its two panes, which stand behind each
/// other: the game may draw them in the wrong order from there.
///
/// A case on a table is seen from a seat 2.2 m before it, and by a
/// player who stands 0.6 m away.
fn close(plans: &[Plan], shell: &Shell) -> Vec<Close> {
    let mut out = Vec::new();
    for (level, i, d) in &shell.tanks {
        let (front, z) = (d.tank.front(), *level as f32 * WALL_HEIGHT);
        let at = |[u, out, up]: [f32; 3]| {
            let [x, y] = d.point(u, out);
            [x, y, z + up]
        };
        let seat = [[-1.4, front + 0.95, 1.2], [0.6, front * 0.5, 1.7]].map(at);
        let glass = [[0., front + 0.6, EYE], [0., front * 0.5, 1.75]].map(at);
        let end = d.width * 0.5;
        let side = [
            [0.45 - end, front + 0.45, EYE],
            [end - 0.6, front - 1.3, 1.6],
        ]
        .map(at);
        out.push((*level, *i, "seat", seat[0], seat[1]));
        out.push((*level, *i, "glass", glass[0], glass[1]));
        out.push((*level, *i, "side", side[0], side[1]));
    }
    for p in shell.furnishings.iter().flatten() {
        let Some((case, heading)) = furnish::small_tank(p) else {
            continue;
        };
        let mut rooms = plans[p.level].rooms.iter();
        let Some(i) = rooms.position(|r| p.within(r.floor)) else {
            continue;
        };
        let (s, c) = heading.to_radians().sin_cos();
        let at = |[u, out, up]: [f32; 3]| {
            let v = [c * u + s * out, s * u - c * out, up];
            std::array::from_fn(|i| case[i] - ORIGIN[i] + v[i])
        };
        let front = furnish::CASE_FRONT;
        // Eyes at 1.2 m in the seat, and at 1.65 m before the glass.
        let seat = [[-1.4, front + 2.2, 0.25], [0.3, 0., 0.35]].map(at);
        let glass = [[-0.2, front + 0.6, 0.70], [-0.2, 0., 0.38]].map(at);
        out.push((p.level, i, "seat", seat[0], seat[1]));
        out.push((p.level, i, "glass", glass[0], glass[1]));
    }
    out
}

struct View {
    name: String,
    eye: [f32; 3],
    look: [f32; 3],
}

/// Before the door of a room, in the hall.
fn before_door(plan: &Plan, room: &Room) -> Option<[f32; 2]> {
    let mut doors = plan.doors.iter();
    let door = doors.find(|d| d.entrance == Entrance::Room(room.id))?;
    let (axis, sign) = room.inward(plan)?;
    let mut eye = door.span.center();
    eye[axis] -= sign * 0.4;
    Some(eye)
}

/// The wall a room is furnished for, as its line in the report has it: which
/// coordinate runs across the wall, and where the wall is.
fn main_wall(report: &[String], [level, i]: [usize; 2], floor: Rect) -> Option<(usize, f32)> {
    let name = format!("room {} {} ", level + 1, i + 1);
    let line = report.iter().find(|l| l.starts_with(&name))?;
    let mut edges = [Edge::Front, Edge::Rear, Edge::Left, Edge::Right].into_iter();
    let wall = edges.find(|e| line.contains(&format!("for the {e:?} wall")))?;
    let wall = wall.wall(floor);
    Some((usize::from(wall.axis == Axis::X), wall.at))
}

/// A place in the corner of a room across from its door where a player can
/// stand with a free view to `look`. Of the two corners there it is the one
/// farther from the main wall. `boxes` are those of all furniture on this
/// floor, over it.
fn far_corner(
    floor: Rect,
    door: [f32; 2],
    main: Option<(usize, f32)>,
    look: [f32; 2],
    boxes: &[[[f32; 3]; 2]],
) -> [f32; 2] {
    /// From the wall line, 0.15 m of it stone.
    const IN: f32 = 0.45;
    /// The camera sees into a piece which is nearer than this.
    const FREE: f32 = 0.25;
    let far = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
    let free = |q: [f32; 2]| {
        !boxes.iter().any(|[a, b]| {
            let off = |i: usize| (a[i] - q[i]).max(q[i] - b[i]).max(0.);
            a[2] < EYE + 0.2 && b[2] > EYE - 0.4 && off(0).hypot(off(1)) < FREE
        })
    };
    let steps = |i: usize| ((floor.max[i] - floor.min[i] - 2. * IN) / 0.1) as usize;
    let at = |i: usize, n: usize| floor.min[i] + IN + n as f32 * 0.1;
    let places = (0..=steps(0)).flat_map(|x| (0..=steps(1)).map(move |y| [at(0, x), at(1, y)]));
    let seen = |p: &[f32; 2]| {
        let long = far(*p, look).max(0.1);
        let ahead = (0..=15).map(|n| (n as f32 * 0.1 / long).min(1.));
        let mut ahead = ahead.map(|t| [0, 1].map(|i| p[i] + (look[i] - p[i]) * t));
        ahead.all(free)
    };
    // At half its value, or the camera comes back to the door of a room whose
    // main wall is the one across from it.
    let score =
        |p: &[f32; 2]| far(*p, door) + main.map_or(0., |(i, wall)| (p[i] - wall).abs()) * 0.5;
    let best = places
        .filter(seen)
        .max_by(|p, q| score(p).total_cmp(&score(q)));
    best.unwrap_or(floor.center())
}

/// Each room from its door and from a corner across from it, and nothing of the
/// house. For a drawing which only shows the furniture.
fn room_views(h: &house::House) -> Vec<View> {
    let mut out = Vec::new();
    for (level, plan) in h.plans.iter().enumerate() {
        let z = level as f32 * WALL_HEIGHT;
        let mine = h.shell.furnishings.iter().flatten();
        let boxes: Vec<_> = mine
            .filter(|p| p.level == level)
            .filter_map(|p| rooms::bounds(&p.prop))
            .map(|b| b.map(|[x, y, up]| [x, y, up - z]))
            .collect();
        for (i, room) in plan.rooms.iter().enumerate() {
            let Some(door) = before_door(plan, room) else {
                continue;
            };
            let name = format!("{:?}{}{}", room.spec.kind, level + 1, i + 1).to_lowercase();
            let main = main_wall(&h.report, [level, i], room.floor);
            // Between the middle and a main wall at the side of the door, which
            // otherwise is at the edge of the picture.
            let mut look = room.floor.center();
            let ahead = room.inward(plan).map(|(axis, _)| axis);
            if let Some((i, wall)) = main.filter(|m| Some(m.0) != ahead) {
                look[i] = (look[i] + wall) * 0.5;
            }
            let far = far_corner(room.floor, door, main, look, &boxes);
            let mut add = |name: String, [x, y]: [f32; 2], low: f32| {
                out.push(View {
                    name,
                    eye: h.stand.point(world([x, y, z + EYE])),
                    look: h.stand.point(world([look[0], look[1], z + low])),
                });
            };
            add(name.clone(), door, 1.3);
            add(format!("{name}far"), far, 1.1);
        }
    }
    out
}

/// Half the width and half the height of a picture, 1 m away, less a little for
/// its edge.
const FRAME: [f32; 2] = [0.70, 0.39];

/// A furnished room as one wants to see it: from across its main group, 4 to 6 m
/// away and a little from the side, with the lamp over it in the picture. In the
/// drawn frame, the eye and what it looks at.
fn facing(h: &house::House, [level, i]: [usize; 2]) -> Option<[[f32; 3]; 2]> {
    /// From the wall lines. What is built in reaches up to 0.7 m into a room.
    const IN: f32 = 0.85;
    const FREE: f32 = 0.35;
    let floor = h.plans[level].rooms[i].floor;
    let z = level as f32 * WALL_HEIGHT;
    // Its lamp, its floor and what swims in its tank can be sets of their own.
    let mut own = Vec::new();
    let mut lamps = Vec::new();
    for set in &h.shell.furnishings {
        let mut here = Vec::new();
        let mine = |p: &&furnish::Piece| p.level == level && p.within(floor);
        for p in set.iter().filter(mine) {
            let Some([a, b]) = rooms::bounds(&p.prop) else {
                continue;
            };
            let body = [[a[0], a[1], a[2] - z], [b[0], b[1], b[2] - z]];
            if super::interior::is_fixture(p.name) && body[0][2] > 2. {
                lamps.push(body);
            } else if body[0][2] < 0.6 && body[1][2] > 0.25 {
                here.push(body);
            }
        }
        // The largest one first, since it has the main group.
        if here.len() > own.len() {
            std::mem::swap(&mut here, &mut own);
        }
        own.extend(here);
    }
    let gap = |a: &[[f32; 3]; 2], b: &[[f32; 3]; 2]| {
        let by = |i: usize| (a[0][i] - b[1][i]).max(b[0][i] - a[1][i]).max(0.);
        by(0).hypot(by(1))
    };
    // A set begins with what it is arranged around. A piano further off is no
    // part of that group.
    let first = *own.first()?;
    let (group, other): (Vec<_>, Vec<_>) = own.iter().partition(|b| gap(b, &first) < 1.4);
    let edge = |n: usize, i: usize| {
        let all = group.iter().map(|b: &[[f32; 3]; 2]| b[n][i]);
        all.reduce(if n == 0 { f32::min } else { f32::max })
            .unwrap_or(first[n][i])
    };
    let [low, high]: [[f32; 3]; 2] = [0, 1].map(|n| [0, 1, 2].map(|i| edge(n, i)));
    let to = [0, 1].map(|i| (low[i] + high[i]) * 0.5);
    let far = |b: &&[[f32; 3]; 2]| {
        let off = [0, 1].map(|i| (b[0][i] + b[1][i]) * 0.5 - to[i]);
        off[0].hypot(off[1])
    };
    let lamp = lamps.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    let mut shown = Vec::new();
    for b in [Some(&[low, high]), lamp].into_iter().flatten() {
        shown.extend((0..8).map(|n| [0, 1, 2].map(|i| b[n >> i & 1][i])));
    }
    let main = main_wall(&h.report, [level, i], floor);
    let out = main.map(|(axis, wall)| {
        let mut out = [0., 0.];
        out[axis] = (floor.center()[axis] - wall).signum();
        out
    });
    let off = |b: &[[f32; 3]; 2], q: [f32; 2]| {
        let by = |i: usize| (b[0][i] - q[i]).max(q[i] - b[1][i]).max(0.);
        by(0).hypot(by(1))
    };
    let view = |eye: [f32; 2]| {
        let v = [0, 1].map(|i| to[i] - eye[i]);
        let long = v[0].hypot(v[1]);
        let on = |p: &[f32; 3], v: [f32; 2]| {
            let d = [p[0] - eye[0], p[1] - eye[1]];
            let ahead = (d[0] * v[0] + d[1] * v[1]).max(0.3);
            [(d[0] * v[1] - d[1] * v[0]) / ahead, (p[2] - EYE) / ahead]
        };
        let ends = |v: [f32; 2], i: usize| {
            let all = shown.iter().map(|p| on(p, v)[i]);
            all.fold([f32::MAX, f32::MIN], |[a, b], x| [a.min(x), b.max(x)])
        };
        // Turn until as much of it is on the left as on the right.
        let mut v = v.map(|a| a / long);
        for _ in 0..4 {
            let [a, b] = ends(v, 0);
            let (s, c) = (-(a + b) * 0.5).atan().sin_cos();
            v = [c * v[0] - s * v[1], s * v[0] + c * v[1]];
        }
        let ([a, b], [c, d]) = (ends(v, 0), ends(v, 1));
        let up = ((c + d) * 0.5).clamp(-0.35, 0.12);
        let over = (b - a) * 0.5 - FRAME[0];
        let over = over.max(0.) + (d - up - FRAME[1]).max(up - c - FRAME[1]).max(0.);
        let look = [eye[0] + v[0] * long, eye[1] + v[1] * long, EYE + up * long];
        (long, over, look)
    };
    let steps = |i: usize| ((floor.max[i] - floor.min[i] - 2. * IN) / 0.2).max(0.) as usize;
    let places = (0..=steps(0)).flat_map(|x| (0..=steps(1)).map(move |y| [x, y]));
    let mut best: Option<(f32, [[f32; 3]; 2])> = None;
    for n in places {
        let eye = [0, 1].map(|i| floor.min[i] + IN + n[i] as f32 * 0.2);
        let clear = |b: &[[f32; 3]; 2]| b[1][2] < 0.9 || off(b, eye) > FREE;
        let stands = own.iter().all(|b| off(b, eye) > 0.15 && clear(b));
        if !stands || h.shell.fabric.within([eye[0], eye[1], z + EYE]) {
            continue;
        }
        let (long, over, look) = view(eye);
        // Something high of another group before it.
        let hidden = (1..10).any(|n| {
            let on = [0, 1].map(|i| eye[i] + (to[i] - eye[i]) * n as f32 * 0.1);
            other.iter().any(|b| b[1][2] > 1.1 && off(b, on) < 0.1)
        });
        // Straight on a picture is flat. Best is 20 degrees from the side.
        let side = out.map_or(0., |o| {
            let cos = ((eye[0] - to[0]) * o[0] + (eye[1] - to[1]) * o[1]) / long.max(0.1);
            (cos.clamp(-1., 1.).acos().to_degrees() - 20.).abs() / 30.
        });
        let away = (long - long.clamp(4., 6.)).abs();
        let score = side + away * 1.5 + over * 8. + if hidden { 2. } else { 0. };
        if best.as_ref().is_none_or(|b| score < b.0) {
            best = Some((
                score,
                [[eye[0], eye[1], z + EYE], [look[0], look[1], z + look[2]]],
            ));
        }
    }
    best.map(|b| b.1)
}

/// The pictures of a house of models alone show each room from across what it is
/// furnished with, and from a place where somebody can stand.
#[test]
fn a_picture_faces_the_main_group_of_a_room() {
    let mut plans = house::tests::control();
    plans.resize(5, plans[1].clone());
    let caps = house::Caps {
        models: true,
        alone: true,
        ..house::tests::GAME
    };
    let h = house::resolve(&plans, Choices::default(), site::Site::SURVEY, caps).unwrap();
    let mut shown = 0;
    for (level, plan) in h.plans.iter().enumerate() {
        for (i, room) in plan.rooms.iter().enumerate() {
            let mine = h.shell.furnishings.iter().flatten();
            let mine = mine.filter(|p| p.level == level && p.within(room.floor));
            let boxes: Vec<_> = mine.filter_map(|p| rooms::bounds(&p.prop)).collect();
            let Some([eye, look]) = facing(&h, [level, i]) else {
                assert!(boxes.len() < 2, "{level} {i}: {boxes:?}");
                continue;
            };
            shown += 1;
            let of = |b: &&[[f32; 3]; 2]| {
                (0..2).all(|i| b[0][i] < eye[i] && eye[i] < b[1][i]) && b[1][2] > eye[2] - 0.7
            };
            assert_eq!(boxes.iter().find(of), None, "{level} {i}: {eye:?}");
            for i in 0..2 {
                assert!(room.floor.min[i] + 0.8 < eye[i] && eye[i] < room.floor.max[i] - 0.8);
            }
            assert!(!h.shell.fabric.within(eye), "{level} {i}: {eye:?}");
            let away = (look[0] - eye[0]).hypot(look[1] - eye[1]);
            assert!((1.5..8.).contains(&away), "{level} {i}: {away}");
            // Something of the furniture is in the middle of the picture.
            let on = [0, 1].map(|i| (look[i] - eye[i]) / away);
            let hit = |b: &[[f32; 3]; 2]| {
                (0..90).any(|n| {
                    let p = [0, 1].map(|i| eye[i] + on[i] * n as f32 * 0.1);
                    (0..2).all(|i| b[0][i] - 0.4 < p[i] && p[i] < b[1][i] + 0.4)
                })
            };
            assert!(boxes.iter().any(hit), "{level} {i}: {eye:?} {look:?}");
        }
    }
    assert!(shown > 5, "{shown}");
}

/// One piece of furniture of each name from close to the floor, to see whether
/// it stands on it: from 0.15 m over the finished floor, and 2 to 3 m away
/// where the room has that much space.
fn low_views(h: &house::House, names: &[&str]) -> Result<Vec<View>, String> {
    /// The finished floor is 18 mm over the drawn one.
    const LOW: f32 = 0.15 + 0.018;
    /// From the wall line, 0.15 m of it stone.
    const IN: f32 = 0.40;
    let pieces: Vec<_> = h.shell.furnishings.iter().flatten().collect();
    let mut out = Vec::new();
    for name in names {
        let mut best: Option<(f32, View)> = None;
        for p in pieces.iter().filter(|p| p.name == *name) {
            let z = p.level as f32 * WALL_HEIGHT;
            let mut rooms = h.plans[p.level].rooms.iter().map(|r| r.floor);
            let (Some(own), Some(room)) = (rooms::bounds(&p.prop), rooms.find(|r| p.within(*r)))
            else {
                continue;
            };
            // What the camera would stand in or look at in place of the piece.
            let near = pieces
                .iter()
                .filter(|q| q.level == p.level && q.prop.at != p.prop.at);
            let near: Vec<_> = near
                .filter_map(|q| rooms::bounds(&q.prop))
                .filter(|[a, b]| a[2] - z < 0.45 && b[2] - z > 0.08)
                .collect();
            let off = |[a, b]: [[f32; 3]; 2], q: [f32; 2]| {
                let by = |i: usize| (a[i] - q[i]).max(q[i] - b[i]).max(0.);
                by(0).hypot(by(1))
            };
            let clear = |q: [f32; 2], by: f32| near.iter().all(|b| off(*b, q) > by);
            let look: [f32; 2] = std::array::from_fn(|i| (own[0][i] + own[1][i]) * 0.5);
            let steps = |i: usize| ((room.max[i] - room.min[i] - 2. * IN) / 0.1) as usize;
            for (x, y) in (0..=steps(0)).flat_map(|x| (0..=steps(1)).map(move |y| (x, y))) {
                let q = [(0, x), (1, y)].map(|(i, n)| room.min[i] + IN + n as f32 * 0.1);
                let away = off(own, q);
                if away < 0.5 || !clear(q, 0.3) {
                    continue;
                }
                // Lines to the middle and to all four feet, as far as the piece.
                let ends = [0, 1, 2, 3].map(|n| [own[n & 1][0], own[n >> 1][1]]);
                let seen = ends.iter().chain([&look]).filter(|end| {
                    let mut on = (0..=30).map(|n| n as f32 / 30.);
                    on.all(|t| {
                        let at = [0, 1].map(|i| q[i] + (end[i] - q[i]) * t);
                        off(own, at) < 0.05 || clear(at, 0.02)
                    })
                });
                let score = seen.count() as f32 - (away - away.clamp(2., 3.)).abs() * 2.;
                if best.as_ref().is_none_or(|b| b.0 < score) {
                    let at = |[x, y]: [f32; 2]| h.stand.point(world([x, y, z + LOW]));
                    let view = View {
                        name: format!("low{}", name.replace('_', "")),
                        eye: at(q),
                        look: at(look),
                    };
                    best = Some((score, view));
                }
            }
        }
        out.push(
            best.ok_or_else(|| format!("{name} stands nowhere in this house"))?
                .1,
        );
    }
    Ok(out)
}

/// Names of the drawn left and right walls as they stand on the ground.
fn sides(stand: &site::Stand) -> [&'static str; 2] {
    if stand.mirrored {
        ["right", "left"]
    } else {
        ["left", "right"]
    }
}

/// Every facade, the entrance, each hall, the first flight of stairs from the
/// front door, each flight from its foot and its head, each room from its own
/// door, and the whole house from above the street with the land behind it. The
/// close pictures of a tank come after the one of its room.
fn views(plans: &[Plan], tanks: &[Close], shafts: &[Shaft], stand: &site::Stand) -> Vec<View> {
    let mut out = Vec::new();
    let mut add = |name: String, eye: [f32; 3], look: [f32; 3]| {
        out.push(View {
            name,
            eye: stand.point(world(eye)),
            look: stand.point(world(look)),
        });
    };
    let ground = &plans[0];
    let h = ground.house;
    let whole = h.union(ground.garage.floor);
    let [cx, cy] = h.center();
    let top = plans.len() as f32 * WALL_HEIGHT;
    let size = |i: usize| h.max[i] - h.min[i];
    // The camera sees about 50 degrees upright and 80 across.
    let back = |across: f32| (across * 0.62).max(top * 1.3) + 3.;
    let mid = top * 0.5;
    let front = ground
        .doors
        .iter()
        .find(|d| matches!(d.entrance, Entrance::Front(_)))
        .map_or([cx, h.min[1]], |d| d.span.center());
    let corner = [whole.min[0] - 6.5, whole.min[1] - 20., 2.5];
    add("corner".into(), corner, [cx, cy * 0.3, mid]);
    let y = whole.min[1].min(h.min[1]) - back(size(0));
    add("street".into(), [cx, y, mid + 1.5], [cx, h.min[1], mid]);
    let y = whole.max[1] + back(size(0));
    add("garden".into(), [cx, y, mid + 1.5], [cx, h.max[1], mid]);
    for (name, x, wall) in [
        (sides(stand)[0], whole.min[0] - back(size(1)), h.min[0]),
        (sides(stand)[1], whole.max[0] + back(size(1)), h.max[0]),
    ] {
        // An attached garage hides the ground floor. Look over its roof.
        let z = if (x - wall).abs() > back(size(1)) + 1. {
            mid + 6.
        } else {
            mid + 1.5
        };
        add(name.into(), [x, cy, z], [wall, cy, mid]);
    }
    let [x, y] = front;
    add("entrance".into(), [x, y - 7., 1.7], [x, y + 3., 1.7]);
    for (level, plan) in plans.iter().enumerate() {
        let z = level as f32 * WALL_HEIGHT;
        let n = level + 1;
        let deep = plan.house.max[1] - 1.;
        add(
            format!("hall{n}"),
            [x, y + 1.2, z + EYE],
            [x, deep, z + 1.4],
        );
        if let Some(shaft) = shafts.get(level) {
            let mut climb = |end: &str, eye: [f32; 3], look: [f32; 3]| {
                let [eye, look] = [eye, look].map(|[u, v, up]| {
                    let [x, y] = shaft.point(u, v);
                    [x, y, z + up]
                });
                add(format!("stairs{n}{end}"), eye, look);
            };
            // The landing at the foot, then the one at the head.
            let size = shaft.size();
            if level == 0 {
                let [u, v] = shaft.seen([x, y + 0.6]);
                climb("hall", [u, v, EYE], [0., size.run * 0.5, 1.6]);
            }
            climb("foot", [0., size.foot + 0.4, EYE], [0., size.run / 3., 2.4]);
            let steps = [0., size.run * 2. / 3., 2.];
            climb("head", [0., -1.3, WALL_HEIGHT + EYE], steps);
        }
        for (i, room) in plan.rooms.iter().enumerate() {
            let Some(eye) = before_door(plan, room) else {
                continue;
            };
            let [u, v] = room.floor.center();
            let name = format!("{:?}{n}{}", room.spec.kind, i + 1).to_lowercase();
            add(name.clone(), [eye[0], eye[1], z + EYE], [u, v, z + 1.3]);
            for (.., which, eye, look) in tanks.iter().filter(|t| (t.0, t.1) == (level, i)) {
                add(format!("{name}{which}"), *eye, *look);
            }
        }
    }
    let above = [whole.min[0] - 8., whole.min[1] - 20., top + 6.];
    add("above".into(), above, [cx, cy, mid]);
    out
}

/// The first visit, on the ground under the house.
fn terrain(stand: &site::Stand) -> String {
    let [x, y, _] = stand.site.floor;
    let z = stand.site.street_z + 1.9;
    format!("{},{},{z:.0},0@w10", x - 1., y + 2.)
}

/// The hall of the street floor at knee height, down its whole length.
fn knee(plans: &[Plan], stand: &site::Stand, name: &str) -> View {
    let h = plans[0].house;
    let at = |y: f32, z: f32| stand.point(world([h.center()[0], y, z]));
    View {
        name: name.into(),
        eye: at(h.min[1] + 1.2, KNEE),
        look: at(h.max[1] - 1., KNEE - 0.2),
    }
}

/// The floor beside the middle of the hall, from standing height towards the
/// glass of the garden, where the sky is mirrored in it.
fn floor(plans: &[Plan], stand: &site::Stand) -> View {
    let h = plans[0].house;
    let free = |x: &f32| {
        let mut rooms = plans[0].rooms.iter().map(|r| r.floor);
        !rooms.any(|r| r.min[0] < x + 1. && x - 1. < r.max[0])
    };
    let across = [0.25, 0.75].map(|by| h.min[0] + (h.max[0] - h.min[0]) * by);
    let x = across.into_iter().find(free).unwrap_or(h.center()[0]);
    let at = |y: f32, z: f32| stand.point(world([x, y, z]));
    View {
        name: "floor".into(),
        eye: at(h.min[1] + 1.2, EYE),
        look: at(h.max[1] - 1., 0.),
    }
}

/// The large panes from close by: along the street front, one of them at arm's
/// length, a joint upstairs, the sky through them from the upper hall, and from
/// both sides the end of a pane at the front door.
fn panes(plans: &[Plan], stand: &site::Stand, place: [f32; 3]) -> Vec<View> {
    let h = plans[0].house;
    let up = (plans.len() - 1) as f32 * WALL_HEIGHT;
    let [x, _, _] = place;
    let y = h.min[1];
    let mut doors = plans[0].doors.iter();
    let front = doors.find(|d| matches!(d.entrance, Entrance::Front(_)));
    let door = front.map_or(x, |d| d.span.low);
    let at = |p: [f32; 3]| stand.point(world(p));
    let view = |name: &str, eye, look| View {
        name: name.into(),
        eye: at(eye),
        look: at(look),
    };
    vec![
        view(
            "glassflat",
            [h.max[0] - 1., y - 1.6, 1.7],
            [x, y + 0.1, 2.6],
        ),
        view("glassclose", [x, y - 1.8, 1.6], [x + 0.8, y, 1.9]),
        view("glassjoint", [-8., y - 6., 2.], [-4., y, up + 1.8]),
        view("glasssky", [-3., y + 6., up + EYE], [-5., y, up + 3.]),
        view("glassover", [x, y - 7., 1.7], [x, y, WALL_HEIGHT]),
        view("doorout", [door - 0.9, y - 1.7, 1.6], [door - 0.1, y, 1.6]),
        view("doorin", [door - 1.3, y + 1.9, 1.6], [door - 0.1, y, 1.6]),
    ]
}

/// The first view starts at `first`. `ground` adds the views of the hall floor
/// and of the grass on a plot, and `shot_from` is the place from which the survey
/// shoots at a large pane. Returns when the last view is over.
fn camera(
    out: &mut String,
    plans: &[Plan],
    all: &[View],
    first: f32,
    ground: bool,
    shot_from: Option<[f32; 3]>,
    stand: &site::Stand,
) -> f32 {
    let mut shown: Vec<_> = all.iter().take(MAX_VIEWS).collect();
    // On a plot the last two views are of the hall floor, and once the house is
    // gone the camera looks at the meadow there, and another from the street.
    let meadow = ground && grass::reaches(stand.site.drop()) && shot_from.is_none();
    let [low, bare] = ["knee", "meadow"].map(|name| knee(plans, stand, name));
    let low = [floor(plans, stand), low, bare];
    let gone = first + HOLD * (shown.len() + 2) as f32;
    let street = all.iter().find(|v| v.name == "street").map(|v| View {
        name: "meadowstreet".into(),
        ..*v
    });
    let before = shown.len() + 2;
    if meadow {
        shown.extend(low.iter().chain(&street));
    }
    let start = |i: usize| {
        let wait = if meadow && i >= before { CLEARED } else { 0. };
        first + HOLD * i as f32 + wait
    };
    let end = start(shown.len());
    let mut stretch = String::from("LARP_STRETCH=");
    let mut shots = String::from("w24=terrain");
    let three = |p: [f32; 3]| format!("{:.2},{:.2},{:.2}", p[0], p[1], p[2]);
    for (i, v) in shown.iter().enumerate() {
        let at = start(i);
        let (eye, look) = (three(v.eye), three(v.look));
        write!(stretch, "view:{eye}:{look}@w{at:.1}|").unwrap();
        write!(shots, ",w{:.2}=plan{:02}{}", at + SETTLE, i + 1, v.name).unwrap();
    }
    write!(stretch, "chaseoff@w{end:.1}").unwrap();
    // The shots take the player to the glass and need the house until then.
    let mut home = end + 6.;
    let mut before = String::new();
    if let Some(place) = shot_from {
        let [x, y, z] = stand.point(world(place));
        let (z, yaw) = (stand.site.street_z.max(z - 1.) + 1.2, stand.site.yaw);
        write!(before, "{x:.2},{y:.2},{z:.2},{yaw:.0}@w{:.0}|", end + 1.).unwrap();
        for (i, wait) in [6., 12., 18., 24., 30.].into_iter().enumerate() {
            write!(shots, ",w{:.0}=shots{}", end + wait, i + 1).unwrap();
        }
        home = end + 36.;
        writeln!(out, "shooting {x:.2} {y:.2} {z:.2}").unwrap();
    }
    write!(shots, ",w{:.0}=returned", home + 9.).unwrap();
    writeln!(out, "views {} of {}", shown.len(), all.len()).unwrap();
    if meadow {
        writeln!(out, "gone LARP_MANSION_GONE=w{gone:.1}").unwrap();
    }
    writeln!(out, "seconds {:.0}", home + 14.).unwrap();
    writeln!(
        out,
        "goto LARP_SHOP_GOTO={}|{before}{RETURN}@w{:.0}",
        terrain(stand),
        home
    )
    .unwrap();
    writeln!(out, "stretch {stretch}").unwrap();
    writeln!(out, "shots {shots}").unwrap();
    end
}

/// Every flight and where it starts and ends, and a walk from the front door up
/// all of them and back after the last view, at `end`. The survey only takes
/// the walk when it is asked to, and then leaves the house where it is.
fn stairs(out: &mut String, h: &house::House, end: f32) {
    let (climb, stand) = (&h.shell.climb, &h.stand);
    let ends = climb.ends(stand);
    if ends.is_empty() {
        return;
    }
    writeln!(
        out,
        "stairs {} flights, headroom {:.2}, contacts {}",
        ends.len(),
        climb.headroom,
        climb.probes.len()
    )
    .unwrap();
    let place = |p: [f32; 3]| format!("{:.2},{:.2},{:.2}", p[0], p[1], p[2]);
    for (i, [foot, head]) in ends.into_iter().enumerate() {
        let n = i + 1;
        writeln!(out, "stop foot{n} {}", place(foot)).unwrap();
        writeln!(out, "stop head{n} {}", place(head)).unwrap();
    }
    let legs = match stroll::legs(h) {
        Ok(legs) => legs,
        Err(why) => {
            writeln!(out, "nowalk {why}").unwrap();
            return;
        }
    };
    let there = |p: [f32; 3]| stand.point(world(p));
    // Put down in the front door, looking along the first leg.
    let mut at = end + 1.;
    let [from, to] = [legs[0].from, legs[0].to].map(there);
    let heading = (from[0] - to[0]).atan2(to[1] - from[1]);
    let heading = heading.to_degrees().rem_euclid(360.).round();
    let mut goto = format!("LARP_SHOP_GOTO={}", terrain(stand));
    write!(goto, "|{},{heading}@w{at:.1}", place(from)).unwrap();
    at += 5.;
    let (mut walk, mut shots) = (Vec::new(), Vec::new());
    for leg in &legs {
        let name = &leg.name;
        let last = (leg.long() / WALK + TURN).ceil();
        let [from, to, aim] = [leg.from, leg.to, leg.aim()].map(|p| place(there(p)));
        // The height of his place lies between those of the two ends.
        writeln!(
            out,
            "leg {name} from {from} to {to} at {at:.1} for {last:.0}"
        )
        .unwrap();
        walk.push(format!("{name}:{aim}@w{at:.1}"));
        // One picture, and on a flight one more every half second of its upper
        // half, where the camera behind him goes through the opening.
        let mut own = vec![(1.2, String::new())];
        let upper = |from: f32| (0..7u8).map(move |i| (from + f32::from(i) * CLOSE, mark(i)));
        if name.starts_with("up") {
            own.extend(upper(UPPER[0]));
        } else if name.starts_with("down") {
            own = upper(UPPER[1]).chain([(LOWER, String::new())]).collect();
        }
        for (after, mark) in own {
            shots.push(format!("w{:.1}=walk{name}{mark}", at + after));
        }
        at += last;
    }
    writeln!(out, "walkseconds {:.0}", at + 14.).unwrap();
    writeln!(out, "walkgoto {goto}|{RETURN}@w{at:.0}").unwrap();
    writeln!(out, "walkto LARP_WALK_TO={}", walk.join("|")).unwrap();
    writeln!(out, "walkshots {}", shots.join(",")).unwrap();
}

/// Every place to look from, for a run which picks its own: `place`, its name,
/// the eye and what it looks at. Then the corners of the house and of its garage
/// on the ground floor, street left, street right, garden right and garden left
/// as drawn, and the height of the top of the house.
fn places(out: &mut String, h: &house::House) {
    let (plans, shell, stand) = (&h.plans, &h.shell, &h.stand);
    let three = |p: [f32; 3]| format!("{:.2},{:.2},{:.2}", p[0], p[1], p[2]);
    let first = views(plans, &close(plans, shell), &shell.climb.shafts, stand);
    let mut more = room_views(h);
    for (level, plan) in plans.iter().enumerate() {
        for (i, room) in plan.rooms.iter().enumerate() {
            let name = format!("{:?}{}{}far", room.spec.kind, level + 1, i + 1).to_lowercase();
            let mine = more.iter_mut().find(|v| v.name == name);
            if let (Some(v), Some(at)) = (mine, facing(h, [level, i])) {
                [v.eye, v.look] = at.map(|p| stand.point(world(p)));
            }
        }
    }
    for v in &mut more {
        if first.iter().any(|f| f.name == v.name) {
            v.name.push_str("door");
        }
    }
    for v in first.iter().chain(&more) {
        let [eye, look] = [v.eye, v.look].map(three);
        writeln!(out, "place {} {eye} {look}", v.name).unwrap();
    }
    let ground = &plans[0];
    let garage = (!ground.garage.bays.is_empty()).then_some(ground.garage.floor);
    let house = [("house", Some(ground.house)), ("garage", garage)];
    for (name, r) in house.into_iter().filter_map(|(n, r)| Some((n, r?))) {
        let [[x0, y0], [x1, y1]] = [r.min, r.max];
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let corners = corners.map(|[x, y]| three(stand.point(world([x, y, 0.]))));
        writeln!(out, "ground {name} {}", corners.join(" ")).unwrap();
    }
    let drawn = shell.fabric.parts.iter().filter(|s| s.drawn);
    let top = drawn.map(|s| {
        let up = (0..3).map(|i| s.half[i] * s.axes[i][2].abs());
        s.middle[2] + up.sum::<f32>()
    });
    let top = top.fold(0., f32::max);
    writeln!(out, "roof {:.2}", stand.site.floor[2] + top).unwrap();
}

/// The record of one house, one fact on each line. `inside` shows its rooms
/// from two sides each and nothing else, and `low` the pieces it names. Both
/// can stand in one record. With `caps.models` each floor is one object in place
/// of its shell. `part` is 0 for the first pictures of a house with more than
/// one run can take, 1 for the next ones and so on.
fn record(
    plans: &[Plan],
    choices: Choices,
    caps: house::Caps,
    site: site::Site,
    inside: bool,
    low: &[&str],
    part: usize,
) -> Result<String, String> {
    let models = caps.models;
    let h = house::resolve(plans, choices, site, caps)?;
    let plans = &h.plans;
    let s = &h.shell;
    let furniture: Vec<_> = s.furnishings.iter().flatten().collect();
    let walls = s.pieces.len() - furniture.len() - s.slabs - s.finishes - s.lined - s.caps;
    let mut out = String::new();
    let rooms: usize = plans.iter().map(|p| p.rooms.len()).sum();
    writeln!(out, "floors {}", plans.len()).unwrap();
    if models {
        let (parts, rest) = h.parts();
        let storeys = super::super::onemodel::mesh::build(&parts, true)?.storeys;
        let floors = storeys.len();
        writeln!(out, "models {floors}").unwrap();
        writeln!(out, "objects {}", rest.len() + floors).unwrap();
        if caps.alone {
            // Nothing takes the place of a model, so this has to be known here.
            let made = super::models::write(&h, &super::inspect_tests::Willing, false)?;
            assert_eq!((made.len(), floors), (plans.len(), plans.len()));
            assert_eq!(h.objects(true), rest.len() + floors);
            for s in &storeys {
                let corners: usize = s.meshes.iter().map(|m| m.1.vertices.len()).sum();
                writeln!(
                    out,
                    "model level {} boxes {} materials {} corners {corners}",
                    s.floor + 1,
                    s.obstacles.len(),
                    s.meshes.len()
                )
                .unwrap();
            }
        }
    } else {
        writeln!(out, "objects {}", s.pieces.len()).unwrap();
    }
    writeln!(out, "furniture {}", furniture.len()).unwrap();
    writeln!(out, "lights {}", h.lights.len()).unwrap();
    writeln!(
        out,
        "staged mansion trial: staged {rooms} rooms, {} slabs, {walls} walls, {} finishes, {} linings, {} jamb panels",
        s.slabs, s.finishes, s.lined, s.caps
    )
    .unwrap();
    if let Some(sound) = &h.sound {
        writeln!(out, "finished mansion trial: {}", sound.line()).unwrap();
    }
    for f in &h.features {
        let (name, level) = match f.want {
            Some(want) => (format!("{want:?}"), want.level()),
            None => ("Structure".into(), 0),
        };
        write!(
            out,
            "feature level {} {name} objects {} lights {}",
            level + 1,
            f.objects,
            f.lights
        )
        .unwrap();
        match f.refused {
            Some(why) => writeln!(out, " left out: {why}").unwrap(),
            None => out.push('\n'),
        }
    }
    for line in h.report.iter().filter(|l| l.starts_with("room ")) {
        writeln!(out, "{line}").unwrap();
    }
    let hidden: Vec<Extra> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
    let [left, right] = sides(&h.stand);
    for (level, plan) in plans.iter().enumerate() {
        for (name, side) in [
            ("street", choice::Side::Street),
            ("garden", choice::Side::Garden),
            (left, choice::Side::Left),
            (right, choice::Side::Right),
        ] {
            let share = facade::visible_glass(&s.pieces, &hidden, plan.house, side, level);
            writeln!(
                out,
                "glass level {} {name} {:.1} %",
                level + 1,
                share * 100.
            )
            .unwrap();
        }
    }
    for pane in super::sheet::Pane::ALL {
        let mine = |p: &&Extra| p.model == super::mm3(pane.model());
        let count = s.pieces.iter().filter(mine).count();
        writeln!(out, "panes {} {count}", pane.model()).unwrap();
    }
    for f in &furniture {
        // In the drawn frame, as the survey logs them.
        let p = super::explicit(&f.prop);
        let [x, y, z]: [f32; 3] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
        writeln!(
            out,
            "pose level {} {} at {x:.3} {y:.3} {z:.3} heading {:.1} scale {:.3}",
            f.level + 1,
            f.name,
            p.heading,
            p.scale
        )
        .unwrap();
    }
    let sheets = |p: &&Extra| p.role == super::Role::Glass;
    let glass: Vec<_> = s.pieces.iter().filter(sheets).copied().collect();
    let looks = super::panes::looks(plans, &s.pieces, &glass);
    // What the survey has to find: a way in for a car to every door of the
    // garage, and as many looks at the glass.
    let bays = plans[0].garage.bays.len();
    writeln!(out, "drive {}", if s.drive.is_some() { bays } else { 0 }).unwrap();
    writeln!(out, "looks {}", looks.len()).unwrap();
    let ruts = s.drive.iter().map(|d| d.ruts().len()).sum::<usize>();
    let edges = super::kerb::kerbs(s).len() + super::kerb::feet(s).len();
    let checks = s.probes.len() + s.climb.probes.len() + edges + ruts + looks.len();
    writeln!(out, "checks {checks}").unwrap();
    // A fifth of the time stays free for slower frames.
    let within = |patience: u64| super::lasts(checks) * 5 <= patience * 4;
    let tall = caps.alone || caps.models && !within(super::PATIENCE);
    if !within(if tall {
        super::TALL_PATIENCE
    } else {
        super::PATIENCE
    }) {
        return Err(format!("nobody waits for {checks} checks"));
    }
    let first = if tall { TALL_FIRST } else { FIRST };
    let mut all = if inside {
        room_views(&h)
    } else if low.is_empty() {
        views(plans, &close(plans, s), &s.climb.shafts, &h.stand)
    } else {
        Vec::new()
    };
    if caps.alone {
        places(&mut out, &h);
    }
    let usual = !inside && low.is_empty();
    let shot_from = super::panes::target(&looks, &glass)
        .filter(|_| s.shoot && usual)
        .map(|t| t.place);
    all.extend(
        shot_from
            .iter()
            .flat_map(|&at| self::panes(plans, &h.stand, at)),
    );
    all.extend(low_views(&h, low)?);
    let all = all.split_off(all.len().min(part * MAX_VIEWS));
    let mut film = String::new();
    let end = camera(&mut film, plans, &all, first, usual, shot_from, &h.stand);
    stairs(&mut out, &h, end);
    out.push_str(&film);
    Ok(out)
}

/// The offline tool behind Get-MansionPlan.ps1. It reads the plan file and
/// writes the record next to it, both named by the caller.
#[test]
#[ignore = "needs PANDAMART_MANSION_PLAN and PANDAMART_MANSION_RECORD"]
fn write_the_record_of_a_plan_file() {
    let path = std::env::var("PANDAMART_MANSION_PLAN").unwrap();
    let plans = architect::plan_file(&path, None).unwrap();
    let lot = super::plot::chosen(&plans).unwrap();
    let here = lot.as_ref().map_or(site::Site::SURVEY, |l| l.site);
    let plans = lot.as_ref().map_or(plans, |l| l.plans.clone());
    let used = std::env::var("PANDAMART_MANSION_POOL").map_or(12, |v| v.parse().unwrap());
    let layouts = architect::file_layouts(&path, None).unwrap();
    let choices = super::preview::surveyed(&layouts, Some(&path), None).unwrap();
    let lines = std::fs::read_to_string(&path).unwrap();
    let inside = lines.lines().any(|l| l == "pm_survey 1 views rooms");
    let low = lines
        .lines()
        .find_map(|l| l.strip_prefix("pm_survey 1 low "));
    let low: Vec<_> = low.unwrap_or_default().split_whitespace().collect();
    let on = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
    let models = on("PANDAMART_MANSION_MODELS");
    let alone = models && on("PANDAMART_MODELS_ALONE");
    // The two words for more objects and lamps, as the game reads them.
    let most = super::models::Most::asked(|name| match name {
        "PANDAMART_ONE_MODEL" => alone.then(|| "house".into()),
        "LARP_TEST_DND" => Some("1".into()),
        _ => std::env::var(name).ok(),
    });
    let caps = house::Caps {
        pool: Some((used, 400)),
        glazing: true,
        models,
        alone,
        down: 0,
        most,
    };
    let part = std::env::var("PANDAMART_MANSION_PART").map_or(1, |v| v.parse().unwrap());
    let start = std::time::Instant::now();
    let text = record(&plans, choices, caps, here, inside, &low, part - 1).unwrap();
    println!("record made in {} ms", start.elapsed().as_millis());
    if caps.alone {
        // Every ray of the inspection, before the game has to do it.
        let wrong = super::inspect_tests::alone(&plans, choices, here, most);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
    let text = super::plot::with_visit(text, lot.as_ref());
    std::fs::write(std::env::var("PANDAMART_MANSION_RECORD").unwrap(), text).unwrap();
    // The box of every piece in the drawn frame, for an elevation.
    if let Ok(path) = std::env::var("PANDAMART_MANSION_BOXES") {
        let caps = house::Caps {
            pool: Some((used, 400)),
            glazing: true,
            models: caps.alone,
            alone: caps.alone,
            down: 0,
            most,
        };
        let h = house::resolve(&plans, choices, here, caps).unwrap();
        let hidden: Vec<Extra> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
        let mut out = String::new();
        for note in h.shell.notes.iter().chain(&h.report) {
            writeln!(out, "note {note}").unwrap();
        }
        for p in &h.shell.pieces {
            let Some((_, [a, b])) = facade::bounds(p) else {
                continue;
            };
            let kind = if hidden.contains(p) {
                "hidden"
            } else {
                "shown"
            };
            writeln!(out, "box {kind} {:?} {:016x} {a:?} {b:?}", p.role, p.model).unwrap();
        }
        for l in &h.lights {
            let at: [f32; 3] = std::array::from_fn(|i| l.position()[i] - super::ORIGIN[i]);
            let (color, range, power) = l.source();
            writeln!(out, "lamp {at:?} {color:?} {range} {power}").unwrap();
        }
        std::fs::write(path, out).unwrap();
    }
}

#[test]
fn a_plot_is_photographed_with_the_house_and_without_it() {
    let plans = house::tests::control();
    let field = site::Site::SURVEY;
    let on = |drop: f32| site::Stand {
        site: site::Site {
            street_z: field.floor[2] - drop,
            ..field
        },
        mirrored: false,
    };
    let of = |stand: &site::Stand| {
        let mut out = String::new();
        camera(
            &mut out,
            &plans,
            &views(&plans, &[], &[], stand),
            FIRST,
            true,
            None,
            stand,
        );
        out
    };
    let (plot, far) = (of(&on(1.9)), of(&on(8.)));
    assert!(!far.contains("gone") && !far.contains("knee"));
    // Eleven views as before, two of the hall floor, and two of the same places
    // again 12 s after the house has gone.
    assert!(plot.contains("\nviews 15 of 11\n") || plot.starts_with("views 15 of 11\n"));
    assert!(plot.contains("\ngone LARP_MANSION_GONE=w83.2\n"), "{plot}");
    for shot in [
        "w75.75=plan12floor,",
        "w80.15=plan13knee,",
        "w96.55=plan14meadow,",
        "w100.95=plan15meadowstreet,",
    ] {
        assert!(plot.contains(shot), "{shot} {plot}");
    }
    assert!(plot.contains("|chaseoff@w104.0\n"), "{plot}");
    let stretch = plot.lines().find(|l| l.starts_with("stretch ")).unwrap();
    let views: Vec<_> = stretch
        .split("view:")
        .skip(1)
        .map(|v| v.split('@').next().unwrap())
        .collect();
    assert_eq!(views[12], views[13]);
    assert_eq!(views[1], views[14]);
}

/// The house of plans\table-tank.txt. One aquarium keeps to its table by
/// choice, and one is too narrow for a tank along the wall.
#[test]
fn a_tank_on_its_table_is_photographed_from_a_seat_and_from_close_up() {
    let lines = [
        "pm_architect 2 draft 0 1 2 1 0 0 0 0",
        "pm_architect 2 floor 0 0 0 -14 0 14 18 double 0 0 limestone right attached \
         front 3 11 9 flat 0",
        "pm_architect 2 floor 0 1 2 -14 0 14 18 double 0 0 limestone right attached \
         front 3 11 9 flat 0 \
         room left 0 rear -14 12 -6 18 aquarium limestone double right 0 \
         room right 0 rear 10 12 14 18 aquarium limestone double front 0",
        "pm_interior 1 room 1 0 wall off",
    ];
    let interior = super::interior::Interior::read(lines).unwrap();
    let choices = Choices::styled(None, interior);
    let layouts = architect::layouts(&lines.map(str::to_owned)).unwrap();
    let plans: Vec<_> = layouts.iter().map(|l| l.plan().unwrap()).collect();
    let h = house::resolve(&plans, choices, site::Site::SURVEY, house::tests::GAME).unwrap();
    assert!(h.shell.tanks.is_empty());
    let shots = close(&plans, &h.shell);
    let named: Vec<_> = shots.iter().map(|s| (s.0, s.1, s.2)).collect();
    let both = [
        (1, 0, "seat"),
        (1, 0, "glass"),
        (1, 1, "seat"),
        (1, 1, "glass"),
    ];
    assert_eq!(named, both);
    let cases = h.shell.furnishings.iter().flatten();
    let cases: Vec<_> = cases.filter_map(furnish::small_tank).collect();
    assert_eq!(cases.len(), 2);
    for ((at, yaw), pair) in cases.iter().zip(shots.chunks(2)) {
        let (s, c) = yaw.to_radians().sin_cos();
        let at: [f32; 3] = std::array::from_fn(|i| at[i] - ORIGIN[i]);
        // Before the middle of the front pane.
        let before = |p: [f32; 3]| s * (p[0] - at[0]) - c * (p[1] - at[1]) - furnish::CASE_FRONT;
        assert!((before(pair[1].3) - 0.6).abs() < 0.001);
        // Eyes at 1.2 m in the seat and at 1.65 m before the glass.
        let floor = WALL_HEIGHT + furnish::SURFACE;
        assert!((pair[0].3[2] - floor - 1.2).abs() < 0.02);
        assert!((pair[1].3[2] - floor - 1.65).abs() < 0.02);
        for (level, i, _, eye, _) in pair {
            let r = plans[*level].rooms[*i].floor;
            assert!((0..2).all(|i| r.min[i] + 0.3 < eye[i] && eye[i] < r.max[i] - 0.3));
        }
        // Its own three lamps leave the outside of the front pane dark, and what
        // comes there from the lamps of the halls is faint. With the lamps of the
        // room it may be 900: the pane was clear at 570 (HomeScout
        // 20261222-120233-351), and the stones behind it are 1.6 times as bright.
        let pane: [f32; 3] = [at[0] + s * 0.281, at[1] - c * 0.281, at[2] + 0.4];
        let (mut own, mut halls, mut all) = (0, 0., 0.);
        for l in &h.lights {
            let q = l.position();
            let q: [f32; 3] = std::array::from_fn(|i| q[i] - ORIGIN[i]);
            let far = (0..3).map(|i| (q[i] - pane[i]).powi(2)).sum::<f32>().sqrt();
            let left = (1. - (far / l.range()).powi(4)).max(0.).powi(2);
            let on = l.power() * before(q).max(0.) / far.powi(3) * left;
            if l.is_water() && far < 2. {
                assert!(before(q) < 0., "{q:?} lights {pane:?}");
                own += 1;
            }
            all += on;
            // The lamps of this room are mirrored behind the frame or beside the
            // clear part of the pane, which ends 0.715 m up.
            for (level, i, view, eye, _) in pair {
                let r = plans[*level].rooms[*i].floor;
                let inside = (0..2).all(|i| r.min[i] < q[i] && q[i] < r.max[i]) && q[2] > at[2];
                if !inside || before(q) < 0. {
                    continue;
                }
                let part = before(*eye) / (before(*eye) + before(q));
                let on: [f32; 3] = std::array::from_fn(|i| eye[i] + (q[i] - eye[i]) * part - at[i]);
                let across = c * on[0] + s * on[1];
                assert!(across.abs() > 1.5 || on[2] > 0.715, "{view} {on:?}");
            }
            if !(far < 4. && q[2] > at[2]) {
                halls += on;
            }
        }
        assert!(
            own == 3 && halls < 700. && all < 900.,
            "{own} {halls} {all}"
        );
    }
}

#[test]
fn the_record_covers_every_room_and_keeps_the_shots_in_their_holds() {
    let plans = house::tests::control();
    let choices = Choices::surveyed();
    let here = site::Site::SURVEY;
    let text = record(&plans, choices, house::tests::GAME, here, false, &[], 0).unwrap();
    let caps = house::tests::GAME;
    let h = house::resolve(&plans, choices, site::Site::SURVEY, caps).unwrap();
    let objects = h.shell.pieces.len();
    assert!(text.contains(&format!("\nobjects {objects}\n")));
    assert!(text.contains(&format!("staged 2 rooms, {} slabs, ", h.shell.slabs)));
    let sound = h.sound.unwrap().line();
    assert!(text.contains(&format!("\nfinished mansion trial: {sound}\n")));
    let stand = site::Stand {
        site: site::Site::SURVEY,
        mirrored: false,
    };
    // Corner, four sides, entrance, two halls, two rooms, the tank from a seat,
    // from close up and along its panes, and from above.
    let v = views(&plans, &close(&plans, &h.shell), &[], &stand);
    assert_eq!(v.len(), 14);
    assert!(v.iter().any(|v| v.name == "aquarium21"));
    // Fourteen views of 4.4 s from 26 s on end at 87.6 s.
    let line = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key))
            .unwrap()
            .to_owned()
    };
    assert!(line("stretch ").ends_with("|chaseoff@w87.6"));
    let shots = line("shots ");
    for at in ["w27.35=", "w31.75=", "w84.55=", "w103=returned"] {
        assert!(shots.contains(at), "{shots}");
    }
    assert!(line("goto ").ends_with("-4246.5,5555,110,0@w10|1194.8,-1510.49,2.1,0@w94"));
    assert_eq!(line("seconds "), "108");
    assert_eq!(line("lights "), lights::layout(&plans).len().to_string());
}

#[test]
fn the_record_shows_every_flight_from_both_ends() {
    let plans = house::tests::control();
    let text = record(
        &plans,
        Choices::default(),
        house::tests::GAME,
        site::Site::SURVEY,
        false,
        &[],
        0,
    )
    .unwrap();
    let lines = |key: &str| text.lines().filter(|l| l.starts_with(key)).count();
    assert_eq!([lines("stairs 1 flights"), lines("stop ")], [1, 2]);
    for name in ["stairs1foot", "stairs1head"] {
        assert_eq!(text.matches(name).count(), 1, "{name}");
    }
    // Three views more than without stairs and three close ones of the tank. All
    // 17 begin 26 s after the start and take 4.4 s each.
    assert_eq!(text.matches("stairs1hall").count(), 1);
    assert!(text.contains("|chaseoff@w100.8\n"), "{text}");
    // Then he is put down in the front door, a second after the last view, and
    // walks to the flight, up, through the upper hall and back the same way.
    let line = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).unwrap();
    let legs = text.lines().filter_map(|l| l.strip_prefix("leg "));
    let legs: Vec<Vec<&str>> = legs.map(|l| l.split(' ').collect()).collect();
    let up = legs.iter().position(|l| l[0] == "up1").unwrap();
    let down = legs.iter().position(|l| l[0] == "down1").unwrap();
    let (foot, head) = (line("stop foot1 "), line("stop head1 "));
    assert_eq!([legs[up][2], legs[up][4]], [foot, head]);
    assert_eq!([legs[down][2], legs[down][4]], [head, foot]);
    assert!(up > 0 && down > up + 2 && legs.len() == up + down + 1);
    // The door is in the middle of the house, on the ground floor.
    assert_eq!(legs[0][2], "-4245.50,5553.40,118.05");
    assert_eq!(legs[legs.len() - 1][4], legs[0][2]);
    let mut at = 100.8 + 1. + 5.;
    for (i, l) in legs.iter().enumerate() {
        assert!(i == 0 || l[2] == legs[i - 1][4], "{legs:?}");
        assert_eq!(l[6].parse::<f32>().unwrap(), (at * 10f32).round() / 10.);
        at += l[8].parse::<f32>().unwrap();
    }
    assert_eq!(line("walkto ").matches('|').count() + 1, legs.len());
    // One picture of every other walk. On the 7.2 m of the flight he takes 6 s,
    // with one picture of the lower half and one every half second of the upper
    // half, from 0 to 3 s of it.
    let shots: Vec<_> = line("walkshots ").split(',').collect();
    let when = |s: &str| s[1..].split_once('=').unwrap().0.parse::<f32>().unwrap();
    assert!(
        shots.windows(2).all(|w| when(w[1]) - when(w[0]) > 0.45),
        "{shots:?}"
    );
    for (name, n) in [("up1", 8), ("down1", 8), ("floor1a", 1)] {
        let mine = shots.iter().filter(|s| s.contains(&format!("=walk{name}")));
        assert_eq!(mine.count(), n, "{shots:?}");
    }
    let goto = line("walkgoto ");
    assert!(goto.contains("|-4245.50,5553.40,118.05,") && goto.contains("@w101.8|"));
    assert!(goto.ends_with(&format!("|{RETURN}@w{at:.0}")), "{goto}");
    assert_eq!(line("walkseconds "), format!("{:.0}", at + 14.));
}

/// The camera would show the inside of a wardrobe, or the back of a shelf.
#[test]
fn a_room_is_seen_from_its_door_and_from_a_free_place_across_it() {
    for style in choice::Style::ALL {
        let choices = Choices::styled(Some(style), Default::default());
        let plans = house::tests::control();
        let h = house::resolve(&plans, choices, site::Site::SURVEY, house::tests::GAME).unwrap();
        let shot = room_views(&h);
        let named: Vec<_> = shot.iter().map(|v| v.name.as_str()).collect();
        let both = ["aquarium21", "aquarium21far", "dining22", "dining22far"];
        assert_eq!(named, both);
        for (i, (pair, room)) in shot.chunks(2).zip(&plans[1].rooms).enumerate() {
            assert!(main_wall(&h.report, [1, i], room.floor).is_some());
            let from = |p: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - ORIGIN[i]) };
            let [door, far] = [0, 1].map(|i| from(pair[i].eye));
            let r = room.floor;
            assert!((0..2).all(|i| r.min[i] + 0.4 < far[i] && far[i] < r.max[i] - 0.4));
            // More than half of the diagonal of a room lies between the two.
            let long = (r.max[0] - r.min[0]).hypot(r.max[1] - r.min[1]);
            let apart = (door[0] - far[0]).hypot(door[1] - far[1]);
            assert!(apart > long * 0.5, "{}: {apart} of {long}", style.id());
            for p in h.shell.furnishings.iter().flatten() {
                let Some([a, b]) = rooms::bounds(&p.prop) else {
                    continue;
                };
                let hit = (0..3).all(|i| a[i] - 0.2 < far[i] && far[i] < b[i] + 0.2);
                assert!(!hit, "{}: {} before the camera", style.id(), p.name);
            }
        }
    }
}

/// From the floor a gap of a finger under a piece is plain to see.
#[test]
fn a_piece_is_seen_from_close_to_the_floor() {
    let choices = house::Choices::styled(Some(choice::Style::Classic), Default::default());
    let plans = house::tests::control();
    let h = house::resolve(&plans, choices, site::Site::SURVEY, house::tests::GAME).unwrap();
    let pieces: Vec<_> = h.shell.furnishings.iter().flatten().collect();
    let names = ["prop_am_chair_ornate_01a"];
    let shot = low_views(&h, &names).unwrap();
    assert_eq!(shot.len(), names.len());
    for (v, name) in shot.iter().zip(names) {
        let from = |p: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - ORIGIN[i]) };
        let (eye, look) = (from(v.eye), from(v.look));
        let over = eye[2].rem_euclid(WALL_HEIGHT);
        assert!((over - 0.168).abs() < 0.001 && eye[2] == look[2], "{over}");
        let far = (eye[0] - look[0]).hypot(eye[1] - look[1]);
        assert!((2. ..4.).contains(&far), "{name}: {far}");
        let mut boxes = pieces.iter().filter_map(|p| rooms::bounds(&p.prop));
        assert!(boxes.all(|[a, b]| {
            (0..3).any(|i| eye[i] < a[i] - if i < 2 { 0.2 } else { 0. } || eye[i] > b[i] + 0.2)
        }));
    }
    assert!(low_views(&h, &["prop_am_piano_99z"]).is_err());
}
