//! Non-colliding finishes for the private full-size surveys. Complete the
//! load-bearing assembly and any scheduled flights before adding accents.
use super::super::furnitureplan::{self as catalog, Placement};
use super::budget::Want;
use super::{Extra, Plan, Shell, WALL_HEIGHT, cloth, finish, furnish::SURFACE, lining, mm3};
use super::{stair, world};

#[path = "shopmansionairy.rs"]
mod airy;

/// Shared, site-local pivots for a matching pair of miniature Plaza seats.
/// Only the two inspected garden bays have measured wall and aisle gaps.
pub(in super::super) fn garden_seats(plan: &Plan) -> Option<[Placement; 2]> {
    use super::super::mansionplan::{Entrance, Rect, RoomDoor, RoomKind};
    super::garden_window(plan)?;
    if plan.rooms.len() != 2 || plan.doors.len() != 2 {
        return None;
    }
    for (kind, x, sign) in [(RoomKind::Aquarium, -10., -1.), (RoomKind::Dining, 10., 1.)] {
        let room = plan.rooms.iter().find(|r| r.spec.kind == kind)?;
        let door = plan
            .doors
            .iter()
            .find(|d| d.entrance == Entrance::Room(room.id))?;
        if room.floor != Rect::between([x - 4., 12.], [x + 4., 18.])
            || room.inward(plan)? != (0, sign)
            || room.spec.door != RoomDoor::Double
            || door.span.center() != [sign * 6., 15.]
        {
            return None;
        }
    }
    // The chairs look at the centre of the fish tank. Leave a clear
    // view through the doors and 2.17 m between the inner arms.
    Some([-1., 1.].map(|side| Placement {
        kind: super::super::mansionplan::Room::READING_SEAT,
        x: -9.10,
        y: 15. + side * 1.79,
        heading: 270. + side * 28.,
    }))
}

/// Optional last pass for a finished garden inspection. Take the same
/// script pool snapshot as the regular budget check. The unadorned shell
/// remains usable if the ambient object pool cannot spare this group.
pub(super) fn garden_lounge(s: &mut Shell, plans: &[Plan], pool: Option<(i32, u32)>) -> bool {
    let [_, upper] = plans else { return false };
    if !s.terms.takes(Want::Lounge)
        || !s.terms.fits(pool, s.pieces.len() + airy::COUNT)
        || s.stair.is_some()
        || s.pair.is_some()
    {
        return false;
    }
    let Some(seats) = garden_seats(upper) else {
        return false;
    };
    let Some(group) = airy::accents(s, upper, seats) else {
        return false;
    };
    s.pieces.extend(group);
    s.finishes += airy::COUNT;
    true
}

pub(super) const COUNT: usize = 61;
pub(super) const TOTAL: usize = stair::pair::TOTAL + super::luxe::GUARDS + COUNT;
// A full turn is visually upright. This lets the maker distinguish trial
// accents from the same catalogue pieces in other furniture arrangements.
pub(super) const ACCENT: f32 = 360.;
pub(super) const RUNNER: &str = "mint_rug_runner_01a";
pub(super) const RUNNER_SCALE: f32 = 1.0175;
const THEATER: f32 = 90.;
const AQUARIUM: f32 = THEATER + 360.;
const APRON: f32 = 180.;
// The wall tank's front fits the room. Its tag is PLINTH plus the scale in
// ten-thousandths, far beyond every fixed tag below.
const PLINTH: f32 = 100_000.;
// One polished slab per stair edge. Its long side runs along the opening
// and its lower skirt hides the unfinished side of the supporting slab.
const FASCIA: f32 = APRON + 360.;
const FASCIA_SCALE: f32 = 4.50 / 2.95019;
const END_CAP: f32 = FASCIA + 360.;
const END_SCALE: f32 = 1.50 / 2.95019;
// Turn the long edge of a single BK04 across the arrival wall. The
// polished height covers the 3.59424 m partition with a 3 mm floor lap.
const ARRIVAL: f32 = END_CAP + 360.;
const ARRIVAL_SCALE: f32 = 3.599 / 1.51709;
const FOYER: f32 = ARRIVAL + 360.;
const LONG_WALL: f32 = FOYER + 360.;
const SHORT_WALL: f32 = LONG_WALL + 360.;
const STREET: f32 = SHORT_WALL + 360.;
const STREET_SCALE: f32 = 7.01 / 2.95019;
const HOUSE_EAVE: f32 = AQUARIUM + 360.;
const GARAGE_EAVE: f32 = HOUSE_EAVE + 360.;
const HOUSE_SCALE: f32 = 5.32;
const GARAGE_SCALE: f32 = 2.10;
/// Floor stone turned over, as one ceiling for a whole storey.
const OVERHEAD: f32 = THEATER + 4. * 360.;
const WALL_END: f32 = 0.014;
const LONG_SCALE: f32 = (6. - 2. * WALL_END) / 2.95019;
const SHORT_SCALE: f32 = (4. - 2. * WALL_END) / 2.95019;
// The 9.7 mm woven rug vanished over the higher stone course in 072021.
// Use the same 34 mm datum as the bedroom furniture over the stone deck.
const RUG_LIFT: f32 = 0.034 - SURFACE;
const SMALL: f32 = 2.045;
const LARGE: f32 = 2.72;
const BASE: f32 = 0.482;
const FACE: f32 = 0.021484;
/// Usable length of one leaf at natural size.
pub(super) const LENGTH: f32 = 2.95019;
const Y_CENTER: f32 = 0.157471;
const Z_CENTER: f32 = -0.208985;

pub(super) fn pose(tilt: f32, heading: f32) -> Option<([f32; 3], f32)> {
    let k = (tilt - PLINTH) / 10_000.;
    if (0.1..9.).contains(&k) {
        return Some(([90., 0., heading], k));
    }
    match tilt {
        THEATER => Some(([0., 90., heading], LARGE)),
        AQUARIUM => Some(([0., 90., heading], SMALL)),
        OVERHEAD => Some(([0., 90., heading], finish::BROAD)),
        HOUSE_EAVE => Some(([90., 0., heading], HOUSE_SCALE)),
        GARAGE_EAVE => Some(([90., 0., heading], GARAGE_SCALE)),
        STREET => Some(([90., 0., heading], STREET_SCALE)),
        APRON => Some(([90., 0., heading], BASE)),
        FASCIA => Some(([90., 0., heading], FASCIA_SCALE)),
        END_CAP => Some(([90., 0., heading], END_SCALE)),
        ARRIVAL | FOYER => Some(([90., 0., heading], ARRIVAL_SCALE)),
        LONG_WALL => Some(([90., 0., heading], LONG_SCALE)),
        SHORT_WALL => Some(([90., 0., heading], SHORT_SCALE)),
        t if PIER_SCALES.contains(&(t - UPRIGHT)) => Some(([0., 0., heading], t - UPRIGHT)),
        _ => None,
    }
}

fn stone(at: [f32; 3], heading: f32, tilt: f32) -> Extra {
    Extra {
        model: mm3(finish::MODEL),
        at: world(at),
        heading,
        tilt,
        nosnap: true,
        ..Extra::PLAIN
    }
}

/// Tag of a leaf on its side, `long` metres from end to end.
pub(super) fn sideways(long: f32) -> f32 {
    PLINTH + (long / LENGTH * 10_000.).round()
}

// Centre the polished span on an intact run. After the quarter turn
// local Y is vertical and the longer local Z follows the wall.
pub(super) fn course([x, y]: [f32; 2], yaw: f32, tag: f32, face: f32, top: f32) -> Extra {
    let (_, k) = pose(tag, yaw).unwrap();
    let (ny, nx) = yaw.to_radians().sin_cos();
    let inset = face - FACE * k;
    stone(
        [
            x + nx * inset - ny * Z_CENTER * k,
            y + ny * inset + nx * Z_CENTER * k,
            top - 0.916016 * k,
        ],
        yaw,
        tag,
    )
}

const CEILING_LAP: f32 = 0.052;

// Use the surveyed polished face for complete preset bays. Keep a
// resized or unsupported room clear rather than leaving a partial roof.
fn ceiling(r: super::super::mansionplan::Rect, level: usize) -> Option<[Extra; 2]> {
    let (w, d) = (r.max[0] - r.min[0], r.max[1] - r.min[1]);
    let tag = match (w.max(d), w.min(d)) {
        (6., 4. | 5.) => AQUARIUM,
        (8., 6.) => THEATER,
        _ => return None,
    };
    let [x, y] = r.center();
    let (_, s) = pose(tag, 0.)?;
    let step = (w.min(d) - 1.51709 * s) * 0.5 + CEILING_LAP;
    Some([-1., 1.].map(|side| {
        // Reverse the north leaf on small rooms to bury the bright seam
        // within the lap. Stagger the two polished faces by three mm.
        let reverse = tag == AQUARIUM && side > 0.;
        let sign = if reverse { -1. } else { 1. };
        let dx = if reverse { 0.003 } else { 0. } - sign * Z_CENTER * s;
        let dy = side * step - sign * Y_CENTER * s;
        let (u, v, yaw) = if d > w { (-dy, dx, 90.) } else { (dx, dy, 0.) };
        let z = level as f32 * WALL_HEIGHT + 3.505 + side * 0.0015;
        stone(
            [x + u, y + v, z + FACE * s],
            yaw + if reverse { 180. } else { 0. },
            tag,
        )
    }))
}

// One level stone front and a full-height return at both ends. All fronts
// share one top edge, so the grain and joints line up along the wall.
fn wall_tank(d: &super::super::mansionplan::reef::Display, level: usize, end: f32) -> Vec<Extra> {
    use super::super::mansionplan::reef::{END, REVEAL};
    const DROP: f32 = 0.41;
    let floor = level as f32 * WALL_HEIGHT;
    let span = d.width - 2. * end;
    let front = d.tank.front() + REVEAL;
    let top = SURFACE + d.tank.base + 0.055;
    // Hide the lower edge inside the deck without showing it below.
    let most = (top + DROP) / 1.51709;
    let count = ((span - 0.010) / (2.95019 * most - 0.010)).ceil().max(2.) as usize;
    let k = ((span + 0.010 * (count - 1) as f32) / (2.95019 * count as f32))
        .max((top + 0.02) / 1.51709);
    let k = (k * 10_000.).ceil() / 10_000.;
    let width = 2.95019 * k;
    let yaw = (d.heading - 90.).rem_euclid(360.);
    let mut out: Vec<_> = (0..count)
        .map(|i| {
            let across = (span - width) * (i as f32 / (count - 1) as f32 - 0.5);
            // 2 mm keeps the laps from flickering.
            let out = front - (i % 2) as f32 * 0.002;
            course(
                d.point(across, 0.),
                yaw,
                (PLINTH + k * 10_000.).round(),
                out,
                floor + top,
            )
        })
        .collect();
    // Polished stone at the ends mirrored the lamps. A deep case takes a
    // matte sheet there, which reaches from the wall to the front.
    if let Some(ends) = super::refit::curtains(d, floor) {
        out.extend(ends);
        return out;
    }
    let k = lining::SCALE;
    for side in [-1., 1.] {
        // Fill the slot between the wall lining and the end glass.
        let [x, y] = d.point(
            side * (d.width * 0.5 - END + 0.012 + FACE * k),
            front - 0.014 - 1.51709 * k * 0.5 - side * Y_CENTER * k,
        );
        out.push(stone(
            [x, y, floor + 1.68408 * k - 0.003],
            (d.heading + if side > 0. { 180. } else { 0. }).rem_euclid(360.),
            0.,
        ));
    }
    out
}

/// Stone in front of every wall tank and at the ends which stand free, and a
/// skirt around the table tanks. `ceilings` are those which `Rooms` got.
pub(super) fn tank_fronts(shell: &mut Shell, plans: &[Plan], ceilings: &[f32]) {
    use super::super::mansionplan::reef::{RETURN, TANK};
    let before = shell.pieces.len();
    for (level, room, d) in shell.tanks.clone() {
        let styled = shell.terms.rooms.is_some();
        // A styled room has thinner walls beside the tank.
        let end = if styled {
            super::refit::END_CLOTH
        } else {
            RETURN
        };
        let floor = [level as f32 * WALL_HEIGHT, cloth::over(ceilings, level)];
        let mut parts = wall_tank(&d, level, end);
        let weave = mm3(super::refit::WEAVE);
        if styled && parts.iter().any(|p| p.model == weave) {
            parts.retain(|p| p.model != weave);
            parts.extend(super::refit::water_ends(&d, floor, &shell.pieces));
        }
        if let Some(rooms) = &shell.terms.rooms {
            let area = plans[level].rooms[room].floor;
            let across = usize::from(d.heading.rem_euclid(180.) != 0.);
            if d.width < area.max[across] - area.min[across] - 0.1 {
                let stone = rooms.interior.style_of(level, room).wall();
                parts.extend(super::refit::free_ends(&d, floor, stone));
            }
        }
        if shell
            .furnishings
            .iter()
            .any(|set| super::furnish::has_wall_tank(set, level, &d))
        {
            shell.pieces.extend(parts);
        }
    }
    // Derive the skirt from the stand actually fitted, including its
    // heading. A set which failed to fit must never leave a false cabinet.
    for set in &shell.furnishings {
        let [stand, glass, ..] = set.as_slice() else {
            continue;
        };
        if stand.name != "mint_yacht_dining_table_01a" || glass.name != TANK {
            continue;
        }
        let [x, y, z] = stand.prop.at;
        let yaw = (stand.prop.heading - 90.).rem_euclid(360.);
        let (ny, nx) = yaw.to_radians().sin_cos();
        for i in [-1., 0., 1.] {
            let forward = 0.629 + if i == 0. { 0.004 } else { 0. } - FACE * BASE;
            let across = i * 1.07 + Z_CENTER * BASE;
            let mut panel = stone([0.; 3], yaw, APRON);
            panel.at = [
                x + nx * forward - ny * across,
                y + ny * forward + nx * across,
                z + (0.758545 - Y_CENTER) * BASE,
            ];
            shell.pieces.push(panel);
        }
    }
    shell.finishes += shell.pieces.len() - before;
}

#[test]
fn ceilings_rotate_and_skip_nonstandard_spans() {
    use super::super::mansionplan::Rect;
    for size in [[6., 4.], [6., 5.], [8., 6.]] {
        let [w, d] = size;
        let a = ceiling(Rect::between([0.; 2], size), 1).unwrap();
        let b = ceiling(Rect::between([-d, 0.], [0., w]), 1).unwrap();
        let o = world([0.; 3]);
        for (p, q) in a.iter().zip(b) {
            assert!((p.at[0] - o[0] - (q.at[1] - o[1])).abs() < 0.001);
            assert!((p.at[1] - o[1] + q.at[0] - o[0]).abs() < 0.001);
            assert_eq!(p.at[2], q.at[2]);
            assert_eq!(pose(q.tilt, q.heading).unwrap().0[2], p.heading + 90.);
        }
    }
    assert!(ceiling(Rect::between([0.; 2], [9., 5.]), 1).is_none());
}

#[test]
fn wall_tank_front_is_level_and_both_ends_are_closed() {
    use super::super::mansionplan::{
        Design, Rect, RoomDoor, RoomKind,
        edit::{Edge, Layout},
        reef,
    };
    for edge in [Edge::Front, Edge::Rear, Edge::Left, Edge::Right] {
        for (across, depth) in [(5., 6.), (5.5, 6.), (6., 5.), (6., 8.), (8., 6.), (9., 9.)] {
            let d = Design::default();
            let mut l = Layout::blank(28, 18, d.garage);
            l.upstairs = true;
            let mut r = Layout::from_design(&d).unwrap().rooms[0];
            r.room.spec.kind = RoomKind::Aquarium;
            r.room.spec.door = RoomDoor::Single;
            let [w, h] = match edge {
                Edge::Front | Edge::Rear => [across, depth],
                Edge::Left | Edge::Right => [depth, across],
            };
            r.room.floor = Rect::between([-12., 4.], [w - 12., 4. + h]);
            r.door_edge = edge;
            r.offset_m = 0.;
            l.rooms.push(r);
            let plan = l.plan().unwrap();
            let d = reef::display(&plan, &plan.rooms[0]).unwrap();
            let parts = wall_tank(&d, 1, reef::RETURN);
            let (wall, u) = (d.point(0., 0.), d.point(1., 0.));
            let (ux, uy) = (u[0] - wall[0], u[1] - wall[1]);
            // Frame of each loaded panel: across, out and height ranges.
            let bounds = |p: &Extra| {
                if p.model == mm3(super::refit::WEAVE) {
                    // Upright sheet. Its length is vertical and the pile
                    // faces away from the wall behind it.
                    let ([_, turn, _], k) = super::refit::pose(p.tilt, p.heading).unwrap();
                    assert_eq!(turn, -90.);
                    let (s, c) = p.heading.to_radians().sin_cos();
                    let o = world([wall[0], wall[1], WALL_HEIGHT]);
                    let [lo, hi] = [super::refit::WEAVE_MIN, super::refit::WEAVE_MAX];
                    let mut r = [[f32::INFINITY, f32::NEG_INFINITY]; 3];
                    for x in [lo[0], hi[0]] {
                        for y in [lo[1], hi[1]] {
                            for z in [lo[2], hi[2]] {
                                let q = [
                                    p.at[0] - o[0] + k * (-c * z - s * y),
                                    p.at[1] - o[1] + k * (-s * z + c * y),
                                ];
                                let q = [
                                    q[0] * ux + q[1] * uy,
                                    q[0] * uy - q[1] * ux,
                                    p.at[2] - o[2] + k * x,
                                ];
                                for (r, q) in r.iter_mut().zip(q) {
                                    *r = [r[0].min(q), r[1].max(q)];
                                }
                            }
                        }
                    }
                    return r;
                }
                let (angles, k) =
                    pose(p.tilt, p.heading).unwrap_or(([0., 0., p.heading], lining::SCALE));
                let (s, c) = p.heading.to_radians().sin_cos();
                let o = world([wall[0], wall[1], WALL_HEIGHT]);
                let mut r = [[f32::INFINITY, f32::NEG_INFINITY]; 3];
                for x in [-0.015464218, 0.029526446] {
                    for y in [-0.6093121, 0.916016] {
                        for z in [-1.68408, 1.26611] {
                            let (v, h) = if angles[0] == 90. { (-z, y) } else { (y, z) };
                            let q = [
                                p.at[0] - o[0] + k * (c * x - s * v),
                                p.at[1] - o[1] + k * (s * x + c * v),
                            ];
                            let q = [
                                q[0] * ux + q[1] * uy,
                                q[0] * uy - q[1] * ux,
                                p.at[2] - o[2] + k * h,
                            ];
                            for (r, q) in r.iter_mut().zip(q) {
                                *r = [r[0].min(q), r[1].max(q)];
                            }
                        }
                    }
                }
                r
            };
            let n = parts.len() - 2;
            let matte = parts[n].model == mm3(super::refit::WEAVE);
            let end = across * 0.5 - reef::RETURN;
            let mut last = -end;
            for p in &parts[..n] {
                let [a, o, z] = bounds(p);
                assert!((z[1] - SURFACE - d.tank.base - 0.055).abs() < 0.001);
                assert!((-0.43..0.).contains(&z[0]), "{across} {depth} {z:?}");
                assert!(o[0] > d.tank.front() + 0.005 && o[1] < d.tank.front() + 0.055);
                assert!(a[0] <= last + 0.002 && a[1] > last);
                last = a[1];
            }
            assert!((last - end).abs() < 0.003);
            for (p, side) in parts[n..].iter().zip([-1., 1.]) {
                let [a, o, z] = bounds(p);
                let [near, far] = if side > 0. { a } else { [-a[1], -a[0]] };
                assert!(near >= across * 0.5 - reef::END - 0.001);
                assert!(far <= across * 0.5 - 0.150);
                assert!(o[1] < d.tank.front() + 0.04 && o[1] > d.tank.front());
                if matte {
                    // One sheet from the wall to the front. The fringe is
                    // below the sand and above the finished ceiling.
                    let fringe = (z[1] - z[0]) * (1. - super::refit::WEAVE_PLAIN / 2.07324) * 0.5;
                    assert!((0.150..0.175).contains(&o[0]), "{o:?}");
                    assert!(z[0] + fringe < SURFACE + d.tank.base && z[0] > -0.44);
                    assert!(z[1] - fringe > 3.505 && z[1] < WALL_HEIGHT);
                    // The face stays behind the end glass.
                    assert!(near > across * 0.5 - reef::END);
                } else {
                    assert!(z[0] < SURFACE && (3.505..3.60).contains(&z[1]));
                }
            }
        }
    }
}

fn facing(plans: &[Plan]) -> Result<Vec<Extra>, &'static str> {
    use super::super::mansionplan::Entrance;
    let aquarium = plans.get(2).ok_or("missing upper suite")?;
    if lining::build(aquarium).is_none_or(|p| p.len() != 11) {
        return Err("incomplete aquarium lining");
    }
    let mut out = Vec::new();
    // Six horizontal courses cover the same three intact runs. The
    // upper courses stand 2 mm proud. Keep both loaded lips within 150 mm.
    let r = aquarium.rooms[0].floor;
    let [x, y] = r.center();
    for (at, yaw, tag, k) in [
        ([x, r.min[1]], 90., LONG_WALL, LONG_SCALE),
        ([x, r.max[1]], 270., LONG_WALL, LONG_SCALE),
        ([r.min[0], y], 0., SHORT_WALL, SHORT_SCALE),
    ] {
        let floor = 2. * WALL_HEIGHT;
        out.push(course(at, yaw, tag, 0.131, floor - 0.003 + 1.51709 * k));
        out.push(course(at, yaw, tag, 0.133, floor + 3.596));
    }
    // Back the original four screen leaves with a continuous polished
    // span inside the partition, below the ceiling and behind every lip.
    let cinema = plans[1].rooms[0].floor;
    out.push(course(
        [cinema.min[0], cinema.center()[1]],
        0.,
        LONG_WALL,
        0.067,
        WALL_HEIGHT + 3.596,
    ));
    // Keep the transom glass and the surveyed passages. The lower edge
    // of each leaf is buried inside the ground slab.
    for d in &plans[0].doors {
        let yaw = match d.entrance {
            Entrance::Front(_) => 90.,
            Entrance::Garden => 270.,
            _ => continue,
        };
        let half = 1.475095 * ARRIVAL_SCALE;
        for x in [d.span.low - 0.014 - half, d.span.high + 0.014 + half] {
            out.push(course([x, d.span.at], yaw, FOYER, 0.138, 3.20));
        }
    }
    if out.len() != 11 {
        return Err("missing entrance finishes");
    }
    for i in [1, 2] {
        out.extend(ceiling(plans[i].rooms[0].floor, i).ok_or("unknown suite ceiling")?);
    }
    // Three inset leaves hide the legs beneath the aquarium glass. The
    // centre leaf stands slightly proud. Keep the original stand intact.
    let [x, y] = plans[2].rooms[0].floor.center();
    for i in [-1., 0., 1.] {
        let front = x - 1.411 + if i == 0. { 0.004 } else { 0. };
        out.push(stone(
            [
                front - FACE * BASE,
                y + i * 1.07 + Z_CENTER * BASE,
                2. * WALL_HEIGHT + SURFACE + (0.758545 - Y_CENTER) * BASE,
            ],
            0.,
            APRON,
        ));
    }
    Ok(out)
}

// Calibrated from the loaded BK04 stone panel. Local +X is the polished
// surface, and local Y runs across it. Sign selects the face along Y.
fn return_panel(x: f32, face_y: f32, z: f32, sign: f32) -> Extra {
    let k = lining::SCALE;
    stone(
        [
            x + sign * Y_CENTER * k,
            face_y - sign * FACE * k,
            z + 1.68408 * k - 0.003,
        ],
        if sign > 0. { 90. } else { 270. },
        0.,
    )
}

// After a +90 degree roll and yaw, local (X,Y,Z) becomes (-Y,Z,-X).
// The one-sided stone finish disappeared from above in 143520. The
// structural deck model has both faces. Use separate, non-colliding
// copies with the same pivot correction as the floor and full width
// for the main roof, leaving two slots for the entrance glass.
pub(super) fn is_roof(tilt: f32) -> bool {
    matches!(tilt, HOUSE_EAVE | GARAGE_EAVE)
}

// Upright stone beside the upper street windows. The tag carries the
// scale, since each pier takes its width from the bay next to it.
const UPRIGHT: f32 = 1024.;
const PIER_SCALES: std::ops::RangeInclusive<f32> = 0.3..=1.8;

pub(super) fn upright(scale: f32) -> f32 {
    UPRIGHT + scale
}

pub(super) fn upright_scale(tilt: f32) -> Option<f32> {
    Some(tilt - UPRIGHT).filter(|k| PIER_SCALES.contains(k))
}
const LEAF: [f32; 2] = [1.51709, 2.95019];
/// One leaf, one storey high.
pub(super) const PIER: f32 = LEAF[0] * lining::SCALE;

/// Entrance steps, at most this high.
const STEP_RISE: f32 = 0.17;
const STEP_RUN: f32 = 0.30;
/// The marble slab at this scale is 2.59 m wide, 1.44 m deep and 0.169 m
/// thick, so every step rests on the one below it.
const STEP_SCALE: f32 = 2.60;
/// More than 2.04 m would need a stair with a rail.
const MOST_RISES: f32 = 12.;

/// Steps from the street, `drop` below the floor, up to the deck edge at
/// `edge`. `slab` is the front of the raw deck. None where the street is
/// within one rise of the floor or too far down. The slabs keep their
/// collision. A plain partition follows their inner corners as a ramp, so
/// the way up stays walkable even if a scaled slab does not carry the player.
pub(super) fn steps(x: f32, edge: f32, slab: f32, drop: f32) -> Vec<Extra> {
    let rises = (drop / STEP_RISE - 0.001).ceil();
    if !(2. ..=MOST_RISES).contains(&rises) {
        return Vec::new();
    }
    let rise = drop / rises;
    let mut out: Vec<_> = (1..rises as usize)
        .map(|i| {
            super::refit::step(
                x,
                edge - i as f32 * STEP_RUN,
                -(i as f32) * rise,
                STEP_SCALE,
            )
        })
        .collect();
    // It has to end before it rises out of the deck, and start behind the
    // deck's front.
    let run = STEP_RUN.hypot(rise);
    let (up, along) = (rise / run, STEP_RUN / run);
    const TOP: f32 = 3.59424;
    const SKIN: f32 = 0.105957;
    const UNDER: f32 = 0.004;
    let y = (edge + STEP_RUN).min(slab + 0.02);
    let z = (y - edge) * rise / STEP_RUN - rise - UNDER;
    out.push(Extra {
        model: mm3("prop_am_wall_partition_01a"),
        at: world([x, y - along * TOP + up * SKIN, z - up * TOP - along * SKIN]),
        heading: 180.,
        // From upright towards the house.
        tilt: along.atan2(up).to_degrees(),
        nosnap: true,
        ..Extra::PLAIN
    });
    out
}

pub(super) fn dress(mut s: Shell, plans: &[Plan]) -> Result<Shell, &'static str> {
    if s.pair.is_none()
        || s.pieces.len() != stair::pair::TOTAL + super::luxe::GUARDS
        || plans != stair::pair::suite()?
    {
        return Err("wrong suite for finish schedule");
    }
    let mut out = facing(plans)?;
    // Complete the short returns in the aquarium doorway on both sides.
    // Never extend into the opening or accept a cap as a wall contact.
    let structure = super::walls::panels(&plans[2]).map_err(|_| "missing door piers")?;
    let caps = super::jamb::build(&plans[2], &structure);
    if caps.len() != 8 {
        return Err("incomplete stone door returns");
    }
    for p in caps {
        let [x, y, z] = p.at;
        out.push(Extra {
            model: mm3(super::jamb::MODEL),
            at: world([x, y, z + 2. * WALL_HEIGHT]),
            heading: p.heading,
            tilt: p.face.tilt(),
            nosnap: true,
            ..Extra::PLAIN
        });
    }
    // Wrap the two exposed sides inside the aquarium doorway, between
    // the existing end caps. Keep the full surveyed opening in physics.
    let room = plans[2].rooms[0].floor;
    for side in [-1., 1.] {
        out.push(return_panel(
            room.max[0] - 0.16,
            room.center()[1] + side * 0.741,
            2. * WALL_HEIGHT,
            -side,
        ));
    }
    // One full-height end face replaces each stacked pair. Use the four
    // recovered slots to cover the exposed metal on both sides of both
    // openings without replacing any guard, pane, slab or hit owner.
    for flight in &s.pair.as_ref().unwrap().flights {
        for (i, sign) in [(5, -1.), (8, 1.)] {
            let [x, y, z] = flight.parts[i].at;
            out.push(return_panel(x, y + sign * 0.119863, z, sign));
        }
        let [x, y] = flight.opening.center();
        for side in [-1., 1.] {
            let k = FASCIA_SCALE;
            out.push(stone(
                [
                    x + side * (0.732 + FACE * k),
                    y - side * Z_CENTER * k,
                    flight.exit[2] - 0.25 - Y_CENTER * k,
                ],
                if side < 0. { 0. } else { 180. },
                FASCIA,
            ));
        }
        // Wrap the stamped short edge under the upper guard. Face -Y.
        // The lowest loaded lip sits 15 mm above the slab underside so
        // even the nearest corner clears the uphill approach.
        out.push(stone(
            [
                x + Z_CENTER * END_SCALE,
                flight.opening.max[1] - 0.022 + FACE * END_SCALE,
                flight.exit[2] - 0.435 + 0.6093121 * END_SCALE,
            ],
            270.,
            END_CAP,
        ));
    }
    let mut place = |level: usize, kind: u16, x: f32, y: f32, heading: f32, base: f32| {
        let p = Placement {
            kind,
            x,
            y,
            heading,
        };
        for (name, [a, b, lift], yaw) in catalog::pieces(&[p]) {
            out.push(Extra {
                model: mm3(name),
                at: world([a, b, level as f32 * WALL_HEIGHT + SURFACE + base + lift]),
                heading: yaw,
                tilt: ACCENT,
                nosnap: true,
                ..Extra::PLAIN
            });
        }
    };
    for side in [-1., 1.] {
        // The two end caps reuse the orchid slots. Keep the aisle clear.
        place(2, 391, -4.39, 6. + side * 1.16, 90., 0.);
        // Keep drinks tables clear and use the two standing lamps.
        place(1, 543, -8.18, 7. + side * 2.34, 90., 0.);
        place(1, 303, -7.20, 7. + side * 1.67, 90., 0.);
        place(1, 391, -10.28, 7. + side * 2.00, 90., 0.);
    }
    // Stage a lounge alongside the ground-floor approach for this exact
    // inspection. Nothing is added to an empty room in the saved drawing.
    let rug = RUG_LIFT + catalog::height(298);
    place(0, 298, -5.65, 9.25, 90., RUG_LIFT);
    place(0, 408, -6.85, 9.25, 90., rug);
    place(0, 408, -4.45, 9.25, 270., rug);
    place(0, 409, -5.65, 9.25, 90., rug);
    place(0, 474, -5.65, 9.25, 90., rug + catalog::height(409));
    place(0, 294, -7.20, 11.45, 0., 0.);
    place(1, 243, 0., 13.5, 0., 0.);
    // Two bookmatched leaves behind the sculpture, polished face south.
    let k = lining::SCALE;
    for side in [-1., 1.] {
        out.push(stone(
            [
                0.917 * side - Y_CENTER * k,
                14. + FACE * k + 0.002 * side,
                WALL_HEIGHT + 1.68408 * k - 0.003,
            ],
            270.,
            0.,
        ));
    }
    // Two 3.61 m lengths of the woven hall runner per incline. Its local
    // X points uphill. Preserve exposed stone on both edges of the ramp.
    for flight in &s.pair.as_ref().unwrap().flights {
        let [x, _, z] = flight.entry;
        let slope = flight.run.hypot(WALL_HEIGHT);
        let half = 1.77425 * RUNNER_SCALE;
        if !(0.018..0.025).contains(&(4. * half - slope)) {
            return Err("runner lap");
        }
        let pitch = -(WALL_HEIGHT.atan2(flight.run).to_degrees());
        for (distance, lift) in [(half, 0.021), (slope - half, 0.024)] {
            let f = distance / slope;
            out.push(Extra {
                model: mm3(RUNNER),
                at: world([
                    x,
                    flight.opening.min[1] + flight.run * (1. - f),
                    z + WALL_HEIGHT * f + lift,
                ]),
                heading: 270.,
                tilt: pitch,
                nosnap: true,
                ..Extra::PLAIN
            });
        }
    }
    // Both facades are solid above the entrance. With local (X,Y,Z)
    // mapped to (Z,X,Y), centre the polished span on the stair exit.
    // The loaded lip projects another 19.1 mm beyond the finished face.
    for (flight, upper) in s.pair.as_ref().unwrap().flights.iter().zip(&plans[1..]) {
        let [x, _, z] = flight.exit;
        let wall = upper.house.min[1];
        let k = ARRIVAL_SCALE;
        out.push(stone(
            [
                x - Z_CENTER * k,
                wall + 0.138 - FACE * k,
                z + 0.601074 * k - 0.003,
            ],
            90.,
            ARRIVAL,
        ));
    }
    if out.len() != COUNT {
        return Err("incomplete finish schedule");
    }
    for p in out {
        if !p.at.into_iter().all(f32::is_finite)
            || !p.heading.is_finite()
            || s.pieces.iter().any(|q| q.model == p.model && q.at == p.at)
        {
            return Err("invalid or duplicate suite accent");
        }
        s.pieces.push(p);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::super::{ORIGIN, luxe};
    use super::*;

    fn street_fixture(front_x: f32) -> [Plan; 2] {
        use super::super::super::mansionplan::{Design, edit::Layout};
        let mut layout = Layout::blank(28, 18, Design::default().garage);
        layout.front_x = front_x;
        let ground = layout.plan().unwrap();
        layout.upstairs = true;
        [ground, layout.plan().unwrap()]
    }

    #[test]
    fn finish_schedule_keeps_the_two_loaded_flights_and_all_furnishings() {
        let plans = stair::pair::suite().unwrap();
        let raw = luxe::build(&plans).unwrap();
        let parts = raw.pieces.clone();
        let final_set = dress(raw, &plans).unwrap();
        assert_eq!(final_set.pieces.len(), TOTAL);
        assert_eq!(final_set.pieces[..parts.len()], parts);
        let accents = &final_set.pieces[parts.len()..];
        assert!(accents.iter().all(|p| p.nosnap));
        assert_eq!(accents.iter().filter(|p| p.tilt == ACCENT).count(), 15);
        assert_eq!(
            accents
                .iter()
                .filter(|p| p.tilt == APRON && p.model == mm3(finish::MODEL))
                .count(),
            3
        );
        assert!(accents.iter().all(|p| {
            let [x, y, _] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
            x.abs() > 2.5
                || y > 12.
                || (p.model == mm3(finish::MODEL)
                    && (x < -1.95
                        || matches!(p.tilt, FASCIA | END_CAP | ARRIVAL)
                        || (p.tilt == 0. && (y < 3.3 || y > 7.90))))
                || p.model == mm3(super::super::jamb::MODEL)
                || p.model == mm3(RUNNER)
        }));
        let marble = mm3(super::super::jamb::MODEL);
        assert_eq!(accents.iter().filter(|p| p.model == marble).count(), 8);
        for p in accents.iter().filter(|p| p.model == marble) {
            let y = p.at[1] - ORIGIN[1];
            assert!(y < 5.25 || y > 6.75);
        }
        let runners: Vec<_> = accents.iter().filter(|p| p.model == mm3(RUNNER)).collect();
        assert_eq!(runners.len(), 4);
        for (flight, run) in final_set
            .pair
            .as_ref()
            .unwrap()
            .flights
            .iter()
            .zip(runners.chunks_exact(2))
        {
            for p in run {
                assert_eq!(p.at[0], world(flight.entry)[0]);
                let y = p.at[1] - ORIGIN[1];
                let dz = p.at[2]
                    - ORIGIN[2]
                    - flight.entry[2]
                    - (flight.opening.min[1] + flight.run - y) * WALL_HEIGHT / flight.run;
                assert!((0.019..0.026).contains(&dz));
                assert!((p.tilt + 33.747936).abs() < 0.001 && p.heading == 270.);
            }
        }
        // Repeating the decoration pass must never double bill the pool.
        assert!(dress(final_set, &plans).is_err());
        let mut changed = plans.clone();
        changed[2].rooms.clear();
        assert!(dress(luxe::build(&plans).unwrap(), &changed).is_err());
    }
    #[test]
    fn eleven_faces_line_the_tank_back_the_screen_and_frame_both_openings() {
        let plans = stair::pair::suite().unwrap();
        let shell = dress(luxe::build(&plans).unwrap(), &plans).unwrap();
        let faces = &shell.pieces[TOTAL - COUNT..TOTAL - COUNT + 11];
        // Recover the loaded world-space corners independently of course().
        let bounds = |p: &Extra| {
            assert!(p.nosnap && p.model == mm3(finish::MODEL));
            let (angles, k) = pose(p.tilt, p.heading).unwrap();
            assert_eq!(angles, [90., 0., p.heading]);
            let [x, y, z] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
            let (across, along, reverse) = match p.heading {
                0. => (x, y, true),
                90. => (y, x, false),
                270. => (-y, x, true),
                _ => panic!("unexpected facing"),
            };
            let (lo, hi) = if reverse {
                (along - 1.26611 * k, along + 1.68408 * k)
            } else {
                (along - 1.68408 * k, along + 1.26611 * k)
            };
            (
                [lo, hi],
                [
                    across - 0.015464218 * k,
                    across + 0.021484 * k,
                    across + 0.029526446 * k,
                ],
                [z - 0.6093121 * k, z - 0.601074 * k, z + 0.916016 * k],
            )
        };
        let floor = 2. * WALL_HEIGHT;
        for (rows, (yaw, wall, low, high)) in faces[..6].chunks_exact(2).zip([
            (90., 4., -8., -2.),
            (270., -8., -8., -2.),
            (0., -8., 4., 8.),
        ]) {
            let mut end = floor;
            let mut prior = wall;
            for p in rows {
                let ([lo, hi], [back, face, lip], [bottom, sill, top]) = bounds(p);
                assert_eq!(p.heading, yaw);
                assert!((lo - low - 0.014).abs() < 0.001);
                assert!((hi - high + 0.014).abs() < 0.001);
                assert!(back > wall && face > wall + 0.130 && lip < wall + 0.150);
                assert!(face > prior + 0.001);
                assert!(bottom > floor - 0.021 && sill < end && top > end);
                end = top;
                prior = face;
            }
            assert!((3.59424..3.60).contains(&(end - floor)));
        }
        let ([lo, hi], [back, _, lip], [bottom, _, top]) = bounds(&faces[6]);
        assert_eq!(faces[6].heading, 0.);
        assert!((4.013..4.015).contains(&lo) && (9.985..9.987).contains(&hi));
        let lining_back = -12. + 0.138 - (0.021484 + 0.015464218) * lining::SCALE;
        // The panel straddles the wall centre by 7.8 mm. The outer
        // partition surface remains over 90 mm behind the backing.
        assert!((-12.009..-12.007).contains(&back) && lip < lining_back - 0.008);
        assert!(bottom > WALL_HEIGHT && bottom < WALL_HEIGHT + 3.);
        assert!((3.59424..3.60).contains(&(top - WALL_HEIGHT)));
        let mut seen = [0; 2];
        for p in &faces[7..] {
            let ([lo, hi], [back, face, lip], [bottom, _, top]) = bounds(p);
            let rear = usize::from(p.heading == 270.);
            let (wall, jamb) = [(0., 1.25), (-18., 1.50)][rear];
            assert_eq!(p.tilt, FOYER);
            assert!(matches!(p.heading, 90. | 270.));
            assert!(back > wall && face > wall + 0.137 && lip < wall + 0.158);
            assert!((-0.43..-0.39).contains(&bottom) && (3.199..3.201).contains(&top));
            assert!(lo > -14. && hi < 14.);
            let side = if hi < 0. {
                assert!((-hi - jamb - 0.014).abs() < 0.001 && lo < -8.2);
                1
            } else {
                assert!((lo - jamb - 0.014).abs() < 0.001 && hi > 8.2);
                2
            };
            seen[rear] |= side;
        }
        assert_eq!(seen, [3, 3]);
    }

    #[test]
    fn landing_stone_covers_the_full_wall_height_and_clears_both_arrivals() {
        use super::super::super::mansionplan::Axis;
        use super::super::super::mansionplan::edit::{LANDING, WALK_CLEARANCE};
        let plans = stair::pair::suite().unwrap();
        let shell = dress(luxe::build(&plans).unwrap(), &plans).unwrap();
        let faces: Vec<_> = shell.pieces[TOTAL - COUNT..]
            .iter()
            .filter(|p| p.tilt == ARRIVAL)
            .collect();
        assert_eq!(faces.len(), 2);
        let glass: Vec<_> = shell
            .pieces
            .iter()
            .filter(|p| p.model == mm3(luxe::GLASS))
            .collect();
        assert_eq!(glass.len(), luxe::GUARDS);
        for (i, p) in faces.iter().enumerate() {
            let flight = &shell.pair.as_ref().unwrap().flights[i];
            let upper = &plans[i + 1];
            assert!(p.nosnap && p.model == mm3(finish::MODEL));
            let (angles, k) = pose(p.tilt, p.heading).unwrap();
            assert_eq!(angles, [90., 0., 90.]);
            let [x, y, z] = std::array::from_fn(|j| p.at[j] - ORIGIN[j]);
            // Loaded BK04 bounds. After X then Z quarter turns, the X
            // flange faces the hall and the negative Y lip points down.
            let left = x - 1.68408 * k;
            let right = x + 1.26611 * k;
            let back = y - 0.015464218 * k;
            let face = y + 0.021484 * k;
            let lip = y + 0.029526446 * k;
            let bottom = z - 0.6093121 * k;
            let sill = z - 0.601074 * k;
            let top = z + 0.916016 * k;
            let wall = upper.house.min[1];
            let centre = flight.exit[0];
            assert!(((left + right) * 0.5 - centre).abs() < 0.001);
            assert!(left < flight.opening.min[0] - 2.74);
            assert!(right > flight.opening.max[0] + 2.74);
            assert!(back > wall && (face - wall - 0.138).abs() < 0.001);
            assert!(lip <= wall + 0.158 && lip + WALK_CLEARANCE < LANDING.min[1]);
            assert!(lip + WALK_CLEARANCE < flight.exit[1]);
            let base = flight.exit[2];
            assert!((base - 0.023..base).contains(&bottom));
            assert!((sill - base + 0.003).abs() < 0.001);
            assert!((3.59424..3.6).contains(&(top - base)));
            // Protect both door approaches and the closest loaded edge
            // of every glass guard, including the reverse-facing panes.
            for door in &upper.doors {
                let near = match door.span.axis {
                    Axis::X => door.span.at,
                    Axis::Y => door.span.low,
                };
                assert!(lip + WALK_CLEARANCE < near);
            }
            for pane in &glass {
                let length = 2.13672 * pane.scale;
                let near = pane.at[1] - ORIGIN[1] - if pane.heading == 270. { length } else { 0. };
                assert!(lip + WALK_CLEARANCE < near);
            }
            // Retain the original wall behind the entire visible face.
            // Clear even the staggered structural panels at their lap.
            let mut covered = left;
            let panels = super::super::walls::panels(upper).unwrap();
            for panel in panels.iter().map(|p| p.footprint()) {
                if panel.min[1] <= wall
                    && panel.max[1] >= wall
                    && panel.min[0] <= covered
                    && panel.max[0] > covered
                {
                    assert!(face > panel.max[1] + 0.002);
                    covered = panel.max[0];
                    if covered >= right {
                        break;
                    }
                }
            }
            assert!(covered >= right);
        }
    }

    #[test]
    fn stone_wraps_both_stairs_and_door_without_narrowing_the_route() {
        let plans = stair::pair::suite().unwrap();
        let shell = dress(luxe::build(&plans).unwrap(), &plans).unwrap();
        let extras = &shell.pieces[TOTAL - COUNT..];
        let skirts: Vec<_> = extras.iter().filter(|p| p.tilt == FASCIA).collect();
        assert_eq!(skirts.len(), 4);
        for (flight, panels) in shell
            .pair
            .as_ref()
            .unwrap()
            .flights
            .iter()
            .zip(skirts.chunks_exact(2))
        {
            let [cx, cy] = flight.opening.center();
            for (p, sign) in panels.iter().zip([-1., 1.]) {
                let ([pitch, roll, yaw], k) = pose(p.tilt, p.heading).unwrap();
                assert_eq!([pitch, roll], [90., 0.]);
                assert_eq!(yaw, if sign < 0. { 0. } else { 180. });
                let [x, y, z] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
                assert!(((x - cx) * sign - FACE * k - 0.732).abs() < 0.001);
                assert!((x - cx) * sign - 0.029526446 * k > 0.71);
                assert!((y + sign * Z_CENTER * k - cy).abs() < 0.001);
                assert!((k * 2.95019 - 4.50).abs() < 0.001);
                assert!((z + Y_CENTER * k + 0.25 - flight.exit[2]).abs() < 0.001);
            }
        }
        let room = plans[2].rooms[0].floor;
        for sign in [-1., 1.] {
            let expected = return_panel(
                room.max[0] - 0.16,
                room.center()[1] + sign * 0.741,
                2. * WALL_HEIGHT,
                -sign,
            );
            assert_eq!(
                extras
                    .iter()
                    .filter(|p| p.at == expected.at
                        && p.heading == expected.heading
                        && p.model == expected.model)
                    .count(),
                1
            );
            assert!(
                (expected.at[1] - ORIGIN[1] - room.center()[1]) * sign
                    - 0.029526446 * lining::SCALE
                    > 0.73
            );
        }
    }

    #[test]
    fn end_caps_cover_the_stamped_edges_without_reducing_headroom_or_aisle_width() {
        use super::super::super::mansionplan::edit::WALK_CLEARANCE;
        let plans = stair::pair::suite().unwrap();
        let shell = dress(luxe::build(&plans).unwrap(), &plans).unwrap();
        let caps: Vec<_> = shell.pieces.iter().filter(|p| p.tilt == END_CAP).collect();
        assert_eq!(caps.len(), 2);
        for (flight, p) in shell.pair.as_ref().unwrap().flights.iter().zip(caps) {
            assert_eq!(p.model, mm3(finish::MODEL));
            let (angles, k) = pose(p.tilt, p.heading).unwrap();
            assert_eq!(angles, [90., 0., 270.]);
            let [x, y, z] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
            // The 270-degree end face maps local (X,Y,Z) to (-Z,-X,Y).
            let left = x - 1.26611 * k;
            let right = x + 1.68408 * k;
            assert!((left - flight.opening.min[0]).abs() < 0.001);
            assert!((right - flight.opening.max[0]).abs() < 0.001);
            assert!(left > WALK_CLEARANCE || right < -WALK_CLEARANCE);
            let near = y - 0.029526446 * k;
            let bottom = z - 0.6093121 * k;
            let top = z + 0.916016 * k;
            assert!((7.82..7.83).contains(&near));
            assert!(near > flight.exit[1] + WALK_CLEARANCE);
            assert!((bottom - flight.exit[2] + 0.435).abs() < 0.001);
            assert!(top > flight.exit[2] && top < flight.exit[2] + 0.35);
            let clear = bottom - flight.height(near - WALK_CLEARANCE);
            assert!(clear >= flight.headroom);
            // Include the sloped runner, weave and both probe tolerances.
            assert!(clear - 0.024 - catalog::height(297) - 2. * 0.04 > 2.);
        }
    }

    #[test]
    fn paired_lounge_sits_on_the_rug_and_leaves_the_approach_open() {
        let plans = stair::pair::suite().unwrap();
        let shell = dress(luxe::build(&plans).unwrap(), &plans).unwrap();
        let lounge: Vec<_> = shell.pieces[TOTAL - COUNT..]
            .iter()
            .filter(|p| p.tilt == ACCENT && p.at[2] < ORIGIN[2] + WALL_HEIGHT)
            .collect();
        assert_eq!(lounge.len(), 6);
        let rug = RUG_LIFT + catalog::height(298);
        for (p, (kind, base)) in lounge.iter().zip([
            (298, RUG_LIFT),
            (408, rug),
            (408, rug),
            (409, rug),
            (474, rug + catalog::height(409)),
            (294, 0.),
        ]) {
            let (name, [_, _, lift], _) = catalog::pieces(&[Placement {
                kind,
                x: 0.,
                y: 0.,
                heading: p.heading,
            }])[0];
            assert_eq!(p.model, mm3(name));
            assert!((p.at[2] - ORIGIN[2] - SURFACE - base - lift).abs() < 0.001);
            assert!(p.at[0] - ORIGIN[0] < -3.5);
        }
        assert_eq!(lounge[1].heading, 90.);
        assert_eq!(lounge[2].heading, 270.);
        assert_eq!(&lounge[3].at[..2], &lounge[4].at[..2]);
        let underside = lounge[0].at[2] - ORIGIN[2];
        assert!((0.015..0.017).contains(&(underside - SURFACE)));
        assert!((underside + catalog::height(298) - SURFACE - rug).abs() < 0.001);
    }

    #[test]
    fn ceilings_cover_both_feature_rooms_at_head_height_or_above() {
        let plans = stair::pair::suite().unwrap();
        let panels = facing(&plans).unwrap();
        for (level, tag) in [(1, THEATER), (2, AQUARIUM)] {
            let r = plans[level].rooms[0].floor;
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for p in panels.iter().filter(|p| p.tilt == tag) {
                let ([pitch, roll, yaw], s) = pose(tag, p.heading).unwrap();
                assert_eq!([pitch, roll], [0., 90.]);
                assert_eq!(yaw, p.heading);
                if tag == THEATER {
                    assert_eq!(yaw, 0.);
                }
                let sign = yaw.to_radians().cos();
                let x = p.at[0] - ORIGIN[0] + sign * Z_CENTER * s;
                let y = p.at[1] - ORIGIN[1] + sign * Y_CENTER * s;
                let z = p.at[2] - ORIGIN[2] - level as f32 * WALL_HEIGHT - FACE * s;
                assert!((3.50..3.51).contains(&z));
                assert!(x - 1.4751 * s <= r.min[0] && x + 1.4751 * s >= r.max[0]);
                lo = lo.min(y - 0.758545 * s);
                hi = hi.max(y + 0.758545 * s);
                assert!((y - r.center()[1]).abs() < 0.758545 * s);
            }
            assert!((lo - r.min[1] + CEILING_LAP).abs() < 0.001);
            assert!((hi - r.max[1] - CEILING_LAP).abs() < 0.001);
        }
    }
    #[test]
    fn aquarium_ceiling_backs_each_joint_with_the_other_leaf() {
        let plans = stair::pair::suite().unwrap();
        let shell = dress(luxe::build(&plans).unwrap(), &plans).unwrap();
        let ceiling: Vec<_> = shell
            .pieces
            .iter()
            .filter(|p| p.model == mm3(finish::MODEL) && p.tilt == AQUARIUM)
            .collect();
        assert_eq!(ceiling.len(), 2);
        let r = plans[2].rooms[0].floor;
        let mut ends = [[0.; 2]; 2];
        let mut bands = [[0.; 2]; 2];
        let mut heights = [0.; 2];
        let mut overlap = [r.min[1], r.max[1]];
        for (i, p) in ceiling.iter().enumerate() {
            let (angles, k) = pose(p.tilt, p.heading).unwrap();
            assert!(p.nosnap);
            assert_eq!(angles, [0., 90., [0., 180.][i]]);
            let [x, y, z] = std::array::from_fn(|j| p.at[j] - ORIGIN[j]);
            let sign = [1., -1.][i];
            // Recover the loaded ends and polished edges after both turns.
            let span = |pivot: f32, a: f32, b: f32| {
                let a = pivot + sign * a * k;
                let b = pivot + sign * b * k;
                [a.min(b), a.max(b)]
            };
            ends[i] = span(x, -1.68408, 1.26611);
            assert!((0.012..0.021).contains(&(r.min[0] - ends[i][0])));
            assert!((0.012..0.021).contains(&(ends[i][1] - r.max[0])));
            let loaded = span(y, -0.6093121, 0.916016);
            assert!(loaded[0] > r.min[1] - 0.070 && loaded[1] < r.max[1] + 0.070);
            let face = span(y, -0.601074, 0.916016);
            overlap[0] = overlap[0].max(face[0]);
            overlap[1] = overlap[1].min(face[1]);
            // Bound the inferred joint generously on each side of +0.50.
            bands[i] = span(y, 0.46, 0.54);
            let floor = 2. * WALL_HEIGHT;
            heights[i] = z - floor - 0.021484 * k;
            assert!(z - floor - 0.029526446 * k > 3.486);
            assert!(z - floor + 0.015464218 * k < 3.59424);
        }
        assert!(overlap[1] - overlap[0] > 2.09);
        assert!(
            bands
                .iter()
                .all(|b| b[0] > overlap[0] + 0.75 && b[1] < overlap[1] - 0.75)
        );
        assert!(bands[0][0] - bands[1][1] > 0.23);
        assert!((0.0029..0.0031).contains(&(heights[1] - heights[0])));
        assert!((0..2).all(|i| (0.002..0.004).contains(&(ends[1][i] - ends[0][i]))));
    }
    #[test]
    fn every_trial_keeps_the_same_game_entity_reserve() {
        use super::super::fits_pair;
        assert_eq!(TOTAL, 268);
        assert!(fits_pair(Some((12, 400)), TOTAL));
        assert!(!fits_pair(Some((13, 400)), TOTAL));
        let cap = super::super::super::RESERVE_FOR_GAME as u32 + TOTAL as u32 + 20;
        assert!(fits_pair(Some((20, cap)), TOTAL));
        assert!(!fits_pair(Some((21, cap)), TOTAL));
        assert!(!fits_pair(Some((1, cap)), TOTAL - 1));
        assert!(!fits_pair(None, TOTAL));
        assert!(!fits_pair(Some((-1, cap)), TOTAL));
    }
}
