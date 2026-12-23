//! Optional display behind the unseated end of a top-floor dining table.
//! Visual accents only. Never allocate ahead of the fitted set or ceiling.
use super::super::{
    furnitureplan::{self as catalog, Placement},
    mansionplan::{Axis, Rect, Room, RoomKind, room_heading},
};
use super::{
    Extra, ORIGIN, Plan, Shell, WALL_HEIGHT, budget::Want, furnish, mm3, style, walls, world,
};

const SIDEBOARD: u16 = 352;
const SEAHORSE: u16 = 253;
const ORCHID: u16 = 474;
const COUNT: usize = 4;

fn bounds(p: Placement) -> Rect {
    let [a, b, c, d] = catalog::footprint(p);
    Rect::between(a, c).union(Rect::between(b, d))
}

fn contains(outer: Rect, inner: Rect, margin: f32) -> bool {
    (0..2).all(|i| outer.min[i] + margin <= inner.min[i] && inner.max[i] + margin <= outer.max[i])
}

// Keep the full furnishing approach on both sides, even for a door
// whose owner is the next room over.
fn clear(plan: &Plan, area: Rect, panels: &[walls::Panel]) -> bool {
    let touches = |b: Rect| (0..2).all(|i| area.min[i] < b.max[i] && area.max[i] > b.min[i]);
    !panels.iter().any(|w| touches(w.footprint()))
        && !plan.doors.iter().any(|door| {
            let d = door.span;
            let [l, r] = [d.low - 0.35, d.high + 0.35];
            let [a, b] = [d.at - 1.30, d.at + 1.30];
            touches(match d.axis {
                Axis::X => Rect::between([l, a], [r, b]),
                Axis::Y => Rect::between([a, l], [b, r]),
            })
        })
}

type Props = [(&'static str, [f32; 3], f32); COUNT];

// Keep the desk and the constructed room on the same checked floor layout.
// All positions are still in metres here, including the catalogue pivot lift.
fn layout(
    shell: Option<&Shell>,
    plan: &Plan,
    level: usize,
    room: &Room,
    panels: &[walls::Panel],
) -> Option<(Rect, Props)> {
    let inward @ (axis, sign) = room.inward(plan)?;
    let size = |i: usize| room.floor.max[i] - room.floor.min[i];
    // The 5 m deep orientation leaves only 485 mm behind the chairs.
    // The larger room gets the same display on the feature wall, leaving
    // another metre between it and the table. Preserve saved compact bays.
    if !matches!((size(axis), size(1 - axis)), (6., 5.) | (8., 6.) | (6., 8.)) {
        return None;
    }
    let yaw = room_heading(inward).rem_euclid(360.);
    let mut centre = room.floor.center();
    centre[axis] += sign * (size(axis) * 0.5 - 0.48);
    let (s, c) = yaw.to_radians().sin_cos();
    let at = |kind, across: f32, turn: f32| Placement {
        kind,
        x: centre[0] + c * across,
        y: centre[1] + s * across,
        heading: (yaw + turn).rem_euclid(360.),
    };
    let board = at(SIDEBOARD, 0., 0.);
    let area = bounds(board);
    if !contains(room.floor, area, 0.20) || !clear(plan, area, panels) {
        return None;
    }

    // Compare the exact applied set, including orientation, level, seats
    // and bowl. Another dining room may have received the last free slots.
    let mut expected = furnish::room_set(plan, room, panels, level)?;
    let bowl = furnish::centerpiece(&expected)?;
    expected.push(bowl);
    if let Some(shell) = shell
        && !shell.furnishings.iter().any(|set| {
            set.len() == expected.len()
                && set.iter().zip(&expected).all(|(a, b)| {
                    a.level == level && a.prop == b.prop && shell.pieces.contains(&a.prop)
                })
        })
    {
        return None;
    }
    for f in &expected {
        let p = f.prop;
        let b = bounds(Placement {
            kind: catalog::kind_of(p.model)?,
            x: p.at[0] - ORIGIN[0],
            y: p.at[1] - ORIGIN[1],
            heading: p.heading,
        });
        let gap = if sign > 0. {
            area.min[axis] - b.max[axis]
        } else {
            b.min[axis] - area.max[axis]
        };
        if gap < 0.60 {
            return None;
        }
    }

    // Centre the stone seahorse by its visible bounds. Turn the
    // second orchid so both blooms lean towards the plinth.
    let [lo, _, hi, _] = catalog::CATALOG[SEAHORSE as usize].bounds();
    let items = [
        board,
        at(SEAHORSE, -(lo + hi) * 0.5, 0.),
        at(ORCHID, -0.60, 0.),
        at(ORCHID, 0.60, 180.),
    ];
    let top = catalog::height(SIDEBOARD);
    for (i, &item) in items.iter().enumerate().skip(1) {
        if !contains(area, bounds(item), 0.05)
            || items[1..i].iter().any(|&p| catalog::overlaps(item, p))
            || furnish::SURFACE + top + catalog::height(item.kind) > 3.48
        {
            return None;
        }
    }
    let mut pieces: Props = catalog::pieces(&items).try_into().ok()?;
    for (_, p, _) in &mut pieces[1..] {
        p[2] += top;
    }
    Some((area, pieces))
}

pub(in super::super) fn display_on_plan(plan: &Plan, room: &Room) -> Option<(Rect, Props)> {
    if room.spec.kind != RoomKind::Dining {
        return None;
    }
    layout(None, plan, 1, room, &walls::panels(plan).ok()?)
}

fn display(
    shell: &Shell,
    plan: &Plan,
    level: usize,
    room: &Room,
    panels: &[walls::Panel],
) -> Option<[Extra; COUNT]> {
    let (_, pieces) = layout(Some(shell), plan, level, room, panels)?;
    let z = level as f32 * WALL_HEIGHT + furnish::SURFACE;
    let group = std::array::from_fn(|i| {
        let (name, [x, y, lift], heading) = pieces[i];
        Extra {
            model: mm3(name),
            at: world([x, y, z + lift]),
            heading,
            tilt: style::ACCENT,
            nosnap: true,
            ..Extra::PLAIN
        }
    });
    // The spawner identifies props by model and world position.
    (!group.iter().any(|q| {
        shell
            .pieces
            .iter()
            .any(|p| p.model == q.model && p.at == q.at)
    }))
    .then_some(group)
}

pub(super) fn dress(s: &mut Shell, plans: &[Plan]) {
    if plans.len() < 2
        || s.stair.is_some()
        || s.pair.is_some()
        || !s.terms.takes(Want::Sideboards)
        || s.pieces.len() + COUNT > s.terms.most
    {
        return;
    }
    let level = plans.len() - 1;
    let plan = &plans[level];
    let dining = |r: &&Room| r.spec.kind == RoomKind::Dining;
    let mut rooms = plan.rooms.iter().filter(dining).peekable();
    if rooms.peek().is_none() {
        return;
    }
    let Ok(panels) = walls::panels(plan) else {
        return;
    };
    for room in rooms {
        if s.pieces.len() + COUNT > s.terms.most {
            break;
        }
        if let Some(group) = display(s, plan, level, room, &panels) {
            s.pieces.extend(group);
            s.finishes += COUNT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::{
        Design, RoomDoor,
        edit::{Edge, Layout},
    };
    use super::super::MAX_PIECES;
    use super::*;

    fn suite(edge: Edge, size: [f32; 2]) -> ([Plan; 2], Shell) {
        let design = Design::default();
        let ground = Layout::blank(28, 18, design.garage);
        let mut upper = ground.clone();
        upper.upstairs = true;
        let mut dining = Layout::from_design(&design).unwrap().rooms[0];
        dining.room.floor = Rect::between([3., 6.], [3. + size[0], 6. + size[1]]);
        dining.room.spec.kind = RoomKind::Dining;
        dining.room.spec.door = RoomDoor::Double;
        dining.door_edge = edge;
        dining.offset_m = 0.;
        upper.rooms.push(dining);
        let plans = [ground.plan().unwrap(), upper.plan().unwrap()];
        let mut s = super::super::assemble(&plans, false).unwrap();
        style::tank_fronts(&mut s, &plans, &[]);
        assert_eq!(s.furnishings[0].len(), 6);
        (plans, s)
    }

    #[test]
    fn display_follows_the_room_not_the_table_on_all_four_walls() {
        for (edge, size, yaw, [x, y], [dx, dy]) in [
            (Edge::Left, [6., 5.], 270., [8.52, 8.5], [0., -1.]),
            (Edge::Right, [6., 5.], 90., [3.48, 8.5], [0., 1.]),
            (Edge::Front, [5., 6.], 0., [5.5, 11.52], [1., 0.]),
            (Edge::Rear, [5., 6.], 180., [5.5, 6.48], [-1., 0.]),
            (Edge::Left, [8., 6.], 270., [10.52, 9.], [0., -1.]),
            (Edge::Right, [8., 6.], 90., [3.48, 9.], [0., 1.]),
            (Edge::Front, [8., 6.], 0., [7., 11.52], [1., 0.]),
            (Edge::Rear, [8., 6.], 180., [7., 6.48], [-1., 0.]),
            (Edge::Front, [6., 8.], 0., [6., 13.52], [1., 0.]),
            (Edge::Rear, [6., 8.], 180., [6., 6.48], [-1., 0.]),
        ] {
            let (plans, mut s) = suite(edge, size);
            let (start, finishes) = (s.pieces.len(), s.finishes);
            dress(&mut s, &plans);
            assert_eq!(s.pieces.len(), start + 4);
            assert_eq!(s.finishes, finishes + 4);
            for (p, (name, u, z, turn)) in s.pieces[start..].iter().zip([
                ("mint_sideboard_wood_01a", 0., 4.097349846, 0.),
                ("prop_am_garden_ornament_seahorse_01a", 0., 4.997349946, 0.),
                ("veg_pot_orchid_int_01", -0.60, 4.997349946, 0.),
                ("veg_pot_orchid_int_01", 0.60, 4.997349946, 180.),
            ]) {
                assert!(p.nosnap && p.tilt == style::ACCENT);
                assert_eq!(p.model, mm3(name));
                let expected = world([x + dx * u, y + dy * u, z]);
                assert!((0..3).all(|i| (p.at[i] - expected[i]).abs() < 0.001));
                assert_eq!(p.heading, (yaw + turn) % 360.);
            }
            // A second pass must leave the group and counters untouched.
            dress(&mut s, &plans);
            assert_eq!((s.pieces.len(), s.finishes), (start + 4, finishes + 4));
        }
    }

    #[test]
    fn four_free_slots_and_a_complete_set_on_this_level_are_required() {
        let (plans, mut s) = suite(Edge::Left, [6., 5.]);
        let finishes = s.finishes;
        let first = s.pieces[0];
        s.pieces.resize(MAX_PIECES - 3, first);
        dress(&mut s, &plans);
        assert_eq!((s.pieces.len(), s.finishes), (MAX_PIECES - 3, finishes));
        s.pieces.pop();
        s.furnishings[0][1].level = 0;
        dress(&mut s, &plans);
        assert_eq!(s.finishes, finishes);
        s.furnishings[0][1].level = 1;
        let chair = s.furnishings[0][1].prop;
        let i = s.pieces.iter().position(|p| *p == chair).unwrap();
        s.pieces[i] = first;
        dress(&mut s, &plans);
        assert_eq!(s.finishes, finishes);
        s.pieces[i] = chair;
        dress(&mut s, &plans);
        assert_eq!((s.pieces.len(), s.finishes), (MAX_PIECES, finishes + 4));
    }

    #[test]
    fn a_shared_door_or_a_chair_against_the_back_wall_keeps_the_wall_clear() {
        use super::super::super::mansionplan::{Door, Entrance, Span};
        let (mut plans, mut s) = suite(Edge::Left, [6., 5.]);
        let (start, finishes) = (s.pieces.len(), s.finishes);
        let mut neighbor = plans[1].rooms[0].id;
        neighbor.pair += 1;
        plans[1].doors.push(Door {
            entrance: Entrance::Room(neighbor),
            span: Span::centered(Axis::Y, 9., 8.5, 1.5),
            height: 2.5,
        });
        let area = bounds(Placement {
            kind: SIDEBOARD,
            x: 8.52,
            y: 8.5,
            heading: 270.,
        });
        assert!(!clear(&plans[1], area, &[]));
        dress(&mut s, &plans);
        assert_eq!((s.pieces.len(), s.finishes), (start, finishes));
        let (plans, mut s) = suite(Edge::Left, [5., 6.]);
        let (start, finishes) = (s.pieces.len(), s.finishes);
        dress(&mut s, &plans);
        assert_eq!((s.pieces.len(), s.finishes), (start, finishes));
    }
}
