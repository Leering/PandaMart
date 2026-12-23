//! Finishes and furniture for the open floor of any drawing. Every place
//! comes from the plan: the front door, the room walls which face a hall and
//! the free floor between them. A group goes in whole or not at all, and
//! never into a door, a room or the space kept for the stairs. All of it is
//! visual only.
use super::super::furnitureplan as catalog;
use super::super::mansionplan::{Axis, Entrance, Rect, Span, edit::LANDING, reef};
use super::budget::{Group, Want};
use super::{
    Extra, Plan, Shell, WALL_HEIGHT, facade, finish, furnish, garden, mm3, refit, salon, style,
    tread, world,
};

const RUG: &str = "mint_rug_artisan_01a";
/// Red medallion, 1.5 m across.
pub(super) const MEDALLION: &str = "mint_rug_19a";
const CONSOLE: &str = "prop_am_table_console_05a";
const SOFA: &str = "prop_am_sofa_modern_01a";
const TABLE: &str = "prop_am_table_coffee_31a";
/// Clipped ball in a pot, 1.25 m wide, 1.02 m deep and 2.09 m high.
const TOPIARY: &str = "veg_pot_topiary_ball_med_02";
const RUG_HALF: [f32; 2] = [1.5, 2.];
/// The 9.7 mm rug lies on the highest course of the floor stone.
const RUG_LIFT: f32 = 0.034;

fn inside(r: Rect, by: f32) -> Rect {
    Rect {
        min: r.min.map(|v| v + by),
        max: r.max.map(|v| v - by),
    }
}

fn holds(r: Rect, q: Rect) -> bool {
    (0..2).all(|i| r.min[i] <= q.min[i] && q.max[i] <= r.max[i])
}

fn meets(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

/// A door with the floor in front of it on both sides.
pub(super) fn approach(s: Span, deep: f32) -> Rect {
    match s.axis {
        Axis::X => Rect::between([s.low, s.at - deep], [s.high, s.at + deep]),
        Axis::Y => Rect::between([s.at - deep, s.low], [s.at + deep, s.high]),
    }
}

/// Open hall floor, clear of walls, rooms and door approaches.
fn open(plan: &Plan, r: Rect, deep: f32) -> bool {
    holds(inside(plan.house, 0.15), r)
        && !plan.rooms.iter().any(|q| meets(inside(q.floor, -0.15), r))
        && !plan.doors.iter().any(|d| meets(approach(d.span, deep), r))
}

fn lift(name: &str) -> f32 {
    catalog::kind_of(mm3(name)).map_or(0., |kind| {
        catalog::pieces(&[catalog::Placement {
            kind,
            x: 0.,
            y: 0.,
            heading: 0.,
        }])[0]
            .1[2]
    })
}

/// Inner face of the marble pier beside the front door, from the wall line.
const PIER_FACE: f32 = 0.100;
/// A little less than the pier is wide.
const PIER: f32 = 1.85;

/// Centre of the space beside the front door for the console, on the right
/// if it is free there. A pier stands outside of both sides of the door.
fn beside_door(plan: &Plan, door: Span) -> Option<f32> {
    let half = PIER * 0.5;
    [1., -1.].into_iter().find_map(|side| {
        let edge = if side > 0. { door.high } else { door.low };
        let x = edge + side * (0.035 + half);
        let [a, b] = [x - half, x + half];
        let solid = plan
            .walls
            .iter()
            .any(|w| w.axis == Axis::X && w.at == door.at && w.low <= a && w.high >= b);
        let area = Rect::between([a, door.at + 0.151], [b, door.at + 0.75]);
        (solid && open(plan, area, 0.6)).then_some(x)
    })
}

fn front_door(plan: &Plan) -> Option<Span> {
    let mut doors = plan.doors.iter();
    let front = doors.find(|d| matches!(d.entrance, Entrance::Front(_)));
    front.map(|d| d.span)
}

/// Floor around the last piece of a group.
fn covered(group: &[Extra], half: [f32; 2]) -> Option<Rect> {
    let p = group.last()?;
    let [x, y]: [f32; 2] = std::array::from_fn(|i| p.at[i] - super::ORIGIN[i]);
    Some(Rect::between(
        [x - half[0], y - half[1]],
        [x + half[0], y + half[1]],
    ))
}

/// Floor of the entrance group.
fn reserved(plan: &Plan) -> Vec<Rect> {
    let [console, rug] = entrance(plan);
    let both = [covered(&console, [0.95, 0.75]), covered(&rug, RUG_HALF)];
    both.into_iter().flatten().collect()
}

/// Floor of the rug inside the front door.
pub(super) fn inside_door(plan: &Plan) -> Option<Rect> {
    covered(&entrance(plan)[1], RUG_HALF)
}

/// A console with a round medallion over it, and a rug inside the door.
fn entrance(plan: &Plan) -> [Vec<Extra>; 2] {
    let mut out: [Vec<Extra>; 2] = Default::default();
    let Some(door) = front_door(plan) else {
        return out;
    };
    if let Some(x) = beside_door(plan, door) {
        out[0] = vec![
            // Centred 1.50 m up. At 1.13 m it is 0.70 of the console's width.
            refit::part(
                MEDALLION,
                [x, door.at + PIER_FACE + 0.030, 1.50],
                180.,
                refit::across(0.75),
            ),
            refit::part(
                CONSOLE,
                [
                    x,
                    door.at + PIER_FACE + 0.323,
                    furnish::SURFACE + lift(CONSOLE),
                ],
                180.,
                style::ACCENT,
            ),
        ];
    }
    // 3 m wide and 4 m long, from 0.85 m inside the door.
    let [x, _] = door.center();
    let y = door.at + 2.85;
    let area = Rect::between([x - 1.5, y - 2.], [x + 1.5, y + 2.]);
    let others = plan.doors.iter().filter(|d| d.span != door);
    if holds(inside(plan.house, 0.15), area)
        && !plan
            .rooms
            .iter()
            .any(|q| meets(inside(q.floor, -0.15), area))
        && !others
            .into_iter()
            .any(|d| meets(approach(d.span, 0.6), area))
    {
        out[1] = vec![refit::part(RUG, [x, y, RUG_LIFT], 0., style::ACCENT)];
    }
    out
}

/// A clipped tree in a pot, or the plant of the style, on each side of the
/// front door on the covered terrace. Nothing if the terrace is too narrow.
fn plants(plan: &Plan, s: &Shell) -> Vec<Extra> {
    // Past the jamb of the door, and off the glass.
    const BESIDE: f32 = 1.15;
    const OUT: f32 = 0.95;
    let front = |d: &&super::super::mansionplan::Door| matches!(d.entrance, Entrance::Front(_));
    let Some(door) = plan.doors.iter().find(front).map(|d| d.span) else {
        return Vec::new();
    };
    let styled = s.terms.rooms.as_ref().map(|r| salon::terrace(r));
    let name = styled.map_or(TOPIARY, |m| m.name);
    let up = styled.map_or_else(|| lift(TOPIARY), |m| -m.min[2]);
    let y = door.at - OUT;
    let places = [door.low - BESIDE, door.high + BESIDE];
    let fits = places.iter().all(|&x| {
        let r = Rect::between([x - 0.63, y - 0.52], [x + 0.63, y + 0.52]);
        let floor = s.pieces.iter().filter_map(facade::bounds).any(|(_, b)| {
            let flat = Rect::between([b[0][0], b[0][1]], [b[1][0], b[1][1]]);
            // The box of a broad leaf is thicker than the leaf.
            holds(flat, r) && (0. ..0.30).contains(&b[1][2])
        });
        floor && plan.house.min[0] < r.min[0] && r.max[0] < plan.house.max[0]
    });
    if !fits {
        return Vec::new();
    }
    places
        .map(|x| {
            let at = [x, y, furnish::SURFACE + up];
            refit::part(name, at, 0., 0.)
        })
        .into()
}

/// A sofa with a low table on a rug of 4 by 3 m, its front legs on the rug.
/// It prefers the middle of the house, two thirds of the way back, looking
/// at the street windows, and keeps 1 m free to walk past on one side.
fn seats(plan: &Plan, taken: &[Rect]) -> Option<([f32; 2], f32)> {
    const STEP: f32 = 0.25;
    // About the centre of the rug, looking along -Y.
    const AREA: [[f32; 2]; 2] = [[-2., -1.5], [2., 2.202]];
    let house = plan.house;
    let front = plan
        .doors
        .iter()
        .find(|d| matches!(d.entrance, Entrance::Front(_)));
    let aim = [
        front.map_or(house.center()[0], |d| d.span.center()[0]),
        house.min[1] + (house.max[1] - house.min[1]) * 2. / 3.,
    ];
    let mut best: Option<(f32, [f32; 2], f32)> = None;
    for (turn, heading) in [0., 180., 90., 270.].into_iter().enumerate() {
        let (s, c) = f32::to_radians(heading).sin_cos();
        let place = |[x, y]: [f32; 2], [u, v]: [f32; 2]| [x + c * u - s * v, y + s * u + c * v];
        let free =
            |r: Rect| open(plan, r, 1.2) && !taken.iter().any(|&q| meets(inside(q, -0.25), r));
        let count = |i: usize| ((house.max[i] - house.min[i]) / STEP) as usize;
        for i in 0..=count(0) {
            for j in 0..=count(1) {
                let at = [
                    house.min[0] + i as f32 * STEP,
                    house.min[1] + j as f32 * STEP,
                ];
                let [a, b] = AREA.map(|p| place(at, p));
                let area = Rect::between(a, b);
                let mid = area.center();
                let score = (mid[0] - aim[0]).hypot(mid[1] - aim[1]) + turn as f32 * 0.4;
                if best.is_some_and(|(least, ..)| score >= least - 0.001) || !free(area) {
                    continue;
                }
                let way = [[-3., -2.], [2., 3.]].iter().any(|&[u, v]| {
                    free(Rect::between(
                        place(at, [u, AREA[0][1]]),
                        place(at, [v, AREA[1][1]]),
                    ))
                });
                if way {
                    best = Some((score, at, heading));
                }
            }
        }
    }
    best.map(|(_, at, heading)| (at, heading))
}

fn lounge(at: [f32; 2], heading: f32, base: f32) -> Vec<Extra> {
    let (s, c) = heading.to_radians().sin_cos();
    [
        // The rug's long side runs along the sofa.
        (RUG, 0., 90., RUG_LIFT),
        (SOFA, 1.65, 0., furnish::SURFACE + lift(SOFA)),
        (TABLE, 0.35, 0., RUG_LIFT + lift(TABLE)),
    ]
    .map(|(name, v, turn, z)| {
        refit::part(
            name,
            [at[0] - s * v, at[1] + c * v, base + z],
            (heading + turn).rem_euclid(360.),
            style::ACCENT,
        )
    })
    .into()
}

/// Furniture of the halls. Returns the number of pieces added.
pub(super) fn dress(s: &mut Shell, plans: &[Plan]) -> usize {
    let [console, rug] = entrance(&plans[0]);
    // Floor which the entrance group and the stairs need.
    let mut taken = Vec::new();
    if plans.len() > 1 {
        taken.push(LANDING);
    }
    let mut ground = taken.clone();
    ground.extend(reserved(&plans[0]));
    // The rug in the taste of the house.
    let rug = match (&s.terms.rooms, rug.first()) {
        (Some(rooms), Some(p)) => {
            let [x, y]: [f32; 2] = std::array::from_fn(|i| p.at[i] - super::ORIGIN[i]);
            salon::entry(rooms, [x, y])
        }
        _ => rug,
    };
    let chosen = s.terms.rooms.as_ref().and_then(|r| r.interior.garden);
    // Nobody looks for a place for what does not come.
    let takes = |g: Group| s.terms.takes(Want::Hall(g));
    let of =
        |g: Group, group: &dyn Fn() -> Vec<Extra>| (g, if takes(g) { group() } else { Vec::new() });
    let mut groups = vec![
        (Group::Console, console),
        (Group::Rug, rug),
        of(Group::Plants, &|| plants(&plans[0], s)),
        of(Group::Terrace, &|| garden::pieces(&plans[0], s, chosen)),
    ];
    let floors = if takes(Group::Seats) { plans.len() } else { 0 };
    groups.extend((0..floors).rev().find_map(|level| {
        let mut taken = if level == 0 { &ground } else { &taken }.clone();
        taken.extend(s.climb.floor(level));
        let (at, heading) = seats(&plans[level], &taken)?;
        let set = lounge(at, heading, level as f32 * WALL_HEIGHT);
        Some((Group::Seats, set))
    }));
    let before = s.pieces.len();
    for (name, group) in groups {
        let clash = group
            .iter()
            .any(|p| s.pieces.iter().any(|q| q.model == p.model && q.at == p.at));
        if s.terms.takes(Want::Hall(name)) && !clash {
            s.finishes += group.len();
            s.pieces.extend(group);
        }
    }
    s.pieces.len() - before
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::{
        Attachment, Design, Drive, GarageSpec, RoomDoor, RoomKind, Side,
        edit::{Edge, Layout},
    };
    use super::super::{MAX_CLOSED, MAX_PIECES, ORIGIN, build, finished_stack};
    use super::*;

    type Drawn = (RoomKind, RoomDoor, [f32; 2], [f32; 2], Edge);

    fn drawing(w: u8, d: u8, garage: GarageSpec, rooms: &[Drawn]) -> Layout {
        let mut l = Layout::blank(w, d, garage);
        let source = Layout::from_design(&Design::default()).unwrap();
        for (i, &(kind, door, a, b, edge)) in rooms.iter().enumerate() {
            let mut r = source.rooms[i];
            r.room.floor = Rect::between(a, b);
            r.room.spec.kind = kind;
            r.room.spec.door = door;
            r.door_edge = edge;
            r.offset_m = 0.;
            l.rooms.push(r);
        }
        l
    }

    fn storeys(mut l: Layout, n: usize) -> Vec<Plan> {
        if n == 1 {
            return vec![l.plan().unwrap()];
        }
        let rooms = std::mem::take(&mut l.rooms);
        let mut plans = vec![l.plan().unwrap()];
        l.upstairs = true;
        l.rooms = rooms;
        plans.resize(n, l.plan().unwrap());
        plans
    }

    fn houses() -> Vec<(&'static str, Vec<Plan>)> {
        use RoomDoor::*;
        use RoomKind::*;
        let right = Design::default().garage;
        let left = GarageSpec {
            side: Side::Left,
            ..right
        };
        let apart = GarageSpec {
            attachment: Attachment::Detached,
            drive: Drive::OuterSide,
            ..right
        };
        let pair = |kind| {
            [
                (kind, Double, [-14., 12.], [-6., 18.], Edge::Right),
                (Dining, Double, [6., 12.], [14., 18.], Edge::Left),
            ]
        };
        vec![
            // One floor, without street glass or the space for a stair.
            (
                "small",
                storeys(
                    drawing(
                        14,
                        12,
                        right,
                        &[
                            (Living, Single, [-7., 7.], [-2., 12.], Edge::Front),
                            (Kitchen, Single, [2., 8.], [7., 12.], Edge::Left),
                        ],
                    ),
                    1,
                ),
            ),
            ("left", storeys(drawing(28, 18, left, &pair(Aquarium)), 2)),
            (
                "survey",
                storeys(drawing(28, 18, right, &pair(Aquarium)), 2),
            ),
            // Without a tank, so the room keeps all of its stone.
            ("dry", storeys(drawing(28, 18, right, &pair(Library)), 2)),
            (
                "side drive",
                storeys(
                    drawing(
                        20,
                        14,
                        apart,
                        &[(Bedroom, Single, [-10., 8.], [-4., 14.], Edge::Front)],
                    ),
                    2,
                ),
            ),
            (
                "crowded",
                storeys(
                    drawing(
                        28,
                        18,
                        right,
                        &[
                            (Cinema, Double, [-14., 10.], [-6., 18.], Edge::Right),
                            (Aquarium, Double, [6., 10.], [14., 18.], Edge::Left),
                            (Bedroom, Single, [-14., 3.], [-8., 9.], Edge::Right),
                            (Library, Single, [8., 3.], [14., 9.], Edge::Left),
                        ],
                    ),
                    2,
                ),
            ),
        ]
    }

    /// Footprint of one piece of this pass in house metres, and its heights.
    fn footprint(p: &Extra) -> (Rect, [f32; 2]) {
        if let Some((_, [a, b])) = facade::bounds(p) {
            return (Rect::between([a[0], a[1]], [b[0], b[1]]), [a[2], b[2]]);
        }
        let at: [f32; 3] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
        // A shallow box where the medallion hangs.
        let half = [
            (RUG, [1.5, 2.]),
            (SOFA, [1.65, 0.552]),
            (TABLE, [0.502, 0.364]),
            (CONSOLE, [0.809, 0.283]),
            (MEDALLION, [0.57, 0.02]),
        ]
        .into_iter()
        .find(|(n, _)| p.model == mm3(n))
        .unwrap()
        .1;
        let half = if p.heading.rem_euclid(180.) == 90. {
            [half[1], half[0]]
        } else {
            half
        };
        let r = Rect::between(
            [at[0] - half[0], at[1] - half[1]],
            [at[0] + half[0], at[1] + half[1]],
        );
        (r, [at[2], at[2] + 0.5])
    }

    #[test]
    fn hall_furniture_keeps_clear_of_doors_rooms_and_the_stairs() {
        for (name, plans) in houses() {
            let mut s = Shell::default();
            let n = dress(&mut s, &plans);
            assert_eq!((s.pieces.len(), s.finishes), (n, n));
            assert!(n >= 3, "{name} {n}");
            for p in &s.pieces {
                let (r, [low, high]) = footprint(p);
                let level = ((low + high) * 0.5 / WALL_HEIGHT) as usize;
                let plan = &plans[level];
                for d in &plan.doors {
                    // The rug may lie inside the front door, nothing else.
                    let front = matches!(d.entrance, Entrance::Front(_));
                    if p.model == mm3(RUG) && front {
                        continue;
                    }
                    let area = approach(d.span, 0.60);
                    assert!(!meets(inside(area, 0.004), r), "{name} {p:?} {r:?} {d:?}");
                }
                for q in &plan.rooms {
                    assert!(!meets(inside(q.floor, -0.15), r), "{name} {r:?} {q:?}");
                }
                if plans.len() > 1 && p.model != mm3(RUG) {
                    assert!(!meets(LANDING, r), "{name} {r:?}");
                }
            }
        }
    }

    #[test]
    fn a_group_goes_in_whole_or_stays_out() {
        let (_, plans) = houses().remove(2);
        let count = |without: &[Want]| {
            let mut s = Shell {
                terms: super::super::budget::Terms::counted(without.to_vec(), None),
                ..Shell::default()
            };
            dress(&mut s, &plans)
        };
        let all = count(&[]);
        let [a, b, c] =
            [Group::Console, Group::Rug, Group::Seats].map(|g| all - count(&[Want::Hall(g)]));
        assert_eq!((a, b, a + b + c), (2, 1, all));
        assert!(c > 2);
    }
}
