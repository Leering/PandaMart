//! Optional finishes on the surveyed 8 × 6 m garden pair only.
use super::super::{furnish, luxe, walls};
use super::{ACCENT, Extra, Placement, Plan, SURFACE, Shell, WALL_HEIGHT, catalog, mm3, world};

pub(super) const COUNT: usize = 14;
const SIDE_TABLE: u16 = 557;
const DINNER_TABLE: u16 = 211;

fn prop(kind: u16, x: f32, y: f32, heading: f32) -> Placement {
    Placement {
        kind,
        x,
        y,
        heading,
    }
}

// Keep the entrance axis empty. The two side tables sit ahead of the
// ivory armchairs, in the existing pools of light. The candle group's
// pivot is offset from its centre by 8 cm across the tabletop.
fn schedule([left, right]: [Placement; 2]) -> [(Placement, f32); COUNT] {
    let side = catalog::height(SIDE_TABLE);
    let oak = catalog::height(DINNER_TABLE);
    [
        (left, 0.),
        (right, 0.),
        (prop(SIDE_TABLE, -10.39, 13.16, 90.), 0.),
        (prop(SIDE_TABLE, -10.39, 16.84, 90.), 0.),
        (prop(233, -10.39, 13.16, 90.), side), // nautical books
        (prop(455, -10.417, 16.76, 90.), side), // low votives
        (prop(260, 12.48, 12.66, 180.), 0.),   // drinks trolley
        (prop(391, 12.76, 16.93, 0.), 0.),     // fan palm, clear of the glass
        // One dome per chair. Keep the seashell bowl and the view
        // across the table free of tall candle holders.
        (prop(181, 9.37, 14.74, 0.), oak),
        (prop(181, 9.37, 15.26, 0.), oak),
        (prop(181, 10.93, 14.74, 0.), oak),
        (prop(181, 10.93, 15.26, 0.), oak),
        (prop(625, 9.74, 15., 0.), oak),
        (prop(625, 10.56, 15., 0.), oak),
    ]
}

pub(super) fn accents(s: &Shell, plan: &Plan, seats: [Placement; 2]) -> Option<[Extra; COUNT]> {
    // The table and bowl may have been dropped for lack of space. Match
    // the actual placements before laying anything on a missing surface.
    let panels = walls::panels(plan).ok()?;
    for room in &plan.rooms {
        let mut fitted = furnish::room_set(plan, room, &panels, 1)?;
        if room.spec.kind == super::super::super::mansionplan::RoomKind::Dining {
            fitted.push(furnish::centerpiece(&fitted)?);
        }
        if !fitted.iter().all(|f| s.pieces.contains(&f.prop)) {
            return None;
        }
    }
    let setup = schedule(seats);
    let objects = catalog::pieces(&setup.map(|(p, _)| p));
    if objects.len() != COUNT {
        return None;
    }
    let group: [Extra; COUNT] = std::array::from_fn(|i| {
        let (name, [x, y, lift], heading) = objects[i];
        Extra {
            model: mm3(name),
            at: world([x, y, WALL_HEIGHT + SURFACE + setup[i].1 + lift]),
            heading,
            tilt: ACCENT,
            nosnap: true,
            ..Extra::PLAIN
        }
    });
    for (i, p) in group.iter().enumerate() {
        if !p.at.into_iter().all(f32::is_finite)
            || s.pieces
                .iter()
                .chain(&group[..i])
                .any(|q| q.model == p.model && q.at == p.at)
        {
            return None;
        }
    }
    Some(group)
}

#[cfg(test)]
mod tests {
    use super::super::super::super::{
        RESERVE_FOR_GAME,
        mansionplan::{
            Design, Rect, RoomDoor, RoomKind,
            edit::{Edge, Layout},
        },
    };
    use super::super::super::{finished_stack, garden_window};
    use super::super::{garden_lounge, garden_seats};
    use super::*;

    fn bays() -> [Plan; 2] {
        let d = Design::default();
        let mut l = Layout::blank(28, 18, d.garage);
        let ground = l.plan().unwrap();
        l.upstairs = true;
        let source = Layout::from_design(&d).unwrap();
        for (i, (x, kind, edge)) in [
            (-14., RoomKind::Aquarium, Edge::Right),
            (6., RoomKind::Dining, Edge::Left),
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = source.rooms[i];
            p.room.floor = Rect::between([x, 12.], [x + 8., 18.]);
            p.room.spec.kind = kind;
            p.room.spec.door = RoomDoor::Double;
            p.door_edge = edge;
            p.offset_m = 0.;
            l.rooms.push(p);
        }
        [ground, l.plan().unwrap()]
    }

    #[test]
    fn lounge_is_atomic_with_the_game_reserve() {
        let plans = bays();
        let mut shell = finished_stack(&plans, false).unwrap();
        // Only the reserve of the game counts here.
        shell.terms.most = usize::MAX;
        let original = shell.pieces.clone();
        let finishes = shell.finishes;
        let cap = (original.len() + COUNT + RESERVE_FOR_GAME as usize) as u32;
        assert!(!garden_lounge(&mut shell, &plans, None));
        assert!(!garden_lounge(&mut shell, &plans, Some((1, cap))));
        assert_eq!(shell.pieces, original);
        assert!(garden_lounge(&mut shell, &plans, Some((0, cap))));
        assert_eq!(shell.pieces.len(), original.len() + COUNT);
        assert_eq!(shell.finishes, finishes + COUNT);
        assert!(shell.pieces.starts_with(&original));
        assert_eq!(
            shell.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [12, 6]
        );
        assert!(
            shell.pieces[original.len()..]
                .iter()
                .all(|q| q.tilt == ACCENT && q.nosnap)
        );
        assert!(shell.street.as_ref().unwrap().has_garden());
        assert!(!garden_lounge(&mut shell, &plans, Some((0, u32::MAX))));
        assert_eq!(shell.pieces.len(), original.len() + COUNT);
    }

    #[test]
    fn garden_glass_alone_does_not_authorize_a_changed_room_or_missing_support() {
        let mut plans = bays();
        let mut s = finished_stack(&plans, false).unwrap();
        let pool = Some((0, u32::MAX));
        plans[1].rooms[1].spec.door = RoomDoor::Single;
        assert!(garden_window(&plans[1]).is_some());
        assert!(!garden_lounge(&mut s, &plans, pool));
        plans[1].rooms[1].spec.door = RoomDoor::Double;
        let table = mm3("prop_am_table_dining_08a");
        s.pieces.retain(|p| p.model != table);
        let before = (s.pieces.len(), s.finishes);
        assert!(!garden_lounge(&mut s, &plans, pool));
        assert_eq!((s.pieces.len(), s.finishes), before);
    }

    #[test]
    fn lounge_seats_clear_the_whole_tank_front_and_face_it() {
        let plans = bays();
        let plan = &plans[1];
        let tank = super::super::super::super::mansionplan::reef::display(plan, &plan.rooms[0])
            .unwrap()
            .footprint();
        let seats = garden_seats(plan).unwrap();
        for (i, (p, _)) in schedule(seats).into_iter().enumerate().take(6) {
            let near = catalog::footprint(p)
                .into_iter()
                .map(|[x, _]| x)
                .fold(f32::INFINITY, f32::min);
            // The chairs leave an aisle along the glass. The tables only
            // have to stay off the stone.
            let gap = near - tank.max[0];
            assert!(gap > if i < 2 { 0.90 } else { 0.02 }, "{i} {gap}");
        }
        for p in seats {
            let (s, c) = p.heading.to_radians().sin_cos();
            // Local -Y is the front of a seat.
            let t = (tank.max[0] - p.x) / s;
            assert!(t > 0. && (p.y - c * t - 15.).abs() < 1.5);
        }
    }

    #[test]
    fn both_aisles_are_open_and_every_tabletop_piece_has_a_margin() {
        let plans = bays();
        let set = schedule(garden_seats(&plans[1]).unwrap());
        let dinner = prop(DINNER_TABLE, 10.15, 15., 0.);
        let bowl = prop(443, 10.149997, 15.003298, 0.);
        for (i, &(p, z)) in set.iter().enumerate() {
            assert_eq!(catalog::slots(&[p]), 1);
            for &(other, base) in &set[..i] {
                if base == z {
                    assert!(!catalog::overlaps(p, other));
                }
            }
            if z == 0. {
                for [x, y] in catalog::footprint(p) {
                    assert!((12.35..17.65).contains(&y));
                    if x < 0. {
                        assert!((-10.89..-7.30).contains(&x) && (y - 15.).abs() > 1.08);
                    } else {
                        assert!((11.75..13.65).contains(&x) && (y - 15.).abs() > 1.20);
                    }
                }
                continue;
            }
            let support = match i {
                4 | 5 => set[i - 2].0,
                _ => {
                    assert!(!catalog::overlaps(p, bowl));
                    dinner
                }
            };
            assert_eq!(z, catalog::height(support.kind));
            let [a, _, c, _] = catalog::footprint(support);
            let top = Rect::between(a, c);
            for point in catalog::footprint(p) {
                for j in 0..2 {
                    assert!(point[j] > top.min[j] + 0.05 && point[j] < top.max[j] - 0.05);
                }
            }
        }
    }
}
