//! Camera-only stair geometry, using real, unscaled partition panels.
//! All vectors are in local metres from the GROUND deck, except upper slabs,
//! which use their own deck datum for finish::build and storey assembly.
//! These are proposed collisions to measure, never permission to walk.
use super::{
    Attachment, Drive, Finish, GarageSpec, Plan, Rect, Room, RoomDoor, RoomId, RoomKind, RoomSpec,
    Row, Side, WALL_HEIGHT,
    edit::{self, Edge, Layout, Placement},
    finish, floor, walls,
};

#[path = "shopmansionpair.rs"]
pub mod pair;

pub type Point = [f32; 3];
const X: f32 = 1.60;
const LIP: f32 = 3.35;
const SEAM: f32 = 7.85;
const CEILING_EDGE: f32 = SEAM - floor::LONG_OVERHANG;
const ENTRY: f32 = 10.35;
const EXIT: f32 = 2.15;
const GUARD: f32 = 0.24;
const RADIUS: f32 = 0.45;

// IslandBuy 20261216-105133-933:912. +Y is the walking face after rotation.
// HomeScout 20261219-211546-658:483 supplies the scaled 04d underside.
const PANEL: &str = "prop_am_wall_partition_01a";
const HALF: f32 = 0.75;
const FACE: f32 = 0.109863;
const END: f32 = 0.005859;
const LENGTH: f32 = 3.59424 + END;
const DEPTH: f32 = (0.10998924 + 0.105957) * floor::SCALE;
#[cfg(test)]
const LEFT: f32 = X - HALF;
#[cfg(test)]
const RIGHT: f32 = X + HALF;

// Compare the two loaded plans with the exact OfficeSuite JUNCTION records
// (021636-885). Never substitute the reference layouts for the saved ones.
fn junction() -> Result<[Plan; 2], &'static str> {
    let base = Layout::blank(
        28,
        18,
        GarageSpec {
            side: Side::Right,
            attachment: Attachment::Attached,
            drive: Drive::Front,
            bays: 3,
            depth_m: 11,
        },
    );
    let mut top = base.clone();
    top.upstairs = true;
    top.rooms = vec![
        Placement {
            room: Room {
                id: RoomId {
                    side: Side::Left,
                    pair: 0,
                    row: Row::Front,
                },
                floor: Rect::between([-8., 4.], [-4., 8.]),
                spec: RoomSpec {
                    kind: RoomKind::Living,
                    finish: Finish::Oak,
                    door: RoomDoor::Single,
                },
            },
            door_edge: Edge::Right,
            offset_m: 0.,
            choice: edit::RoomChoice::default(),
        },
        Placement {
            room: Room {
                id: RoomId {
                    side: Side::Left,
                    pair: 0,
                    row: Row::Rear,
                },
                floor: Rect::between([-8., 8.], [0., 14.]),
                spec: RoomSpec {
                    kind: RoomKind::Cinema,
                    finish: Finish::Walnut,
                    door: RoomDoor::Double,
                },
            },
            door_edge: Edge::Front,
            offset_m: 1.5,
            choice: edit::RoomChoice::default(),
        },
    ];
    Ok([
        base.plan().map_err(|_| "invalid ground fixture")?,
        top.plan().map_err(|_| "invalid upstairs fixture")?,
    ])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub model: &'static str,
    pub at: Point,
    pub heading: f32,
    pub tilt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Ground,
    Upper,
    Ramp,
    Bridge,
    Seam,
    Headroom,
    Guard,
}

#[derive(Clone, Copy, Debug)]
pub struct Probe {
    pub check: Check,
    pub from: Point,
    pub to: Point,
    /// Require the first hit on this exact staged entity at this point.
    pub owner: Part,
    pub expected: Point,
}

impl Probe {
    /// Pass the first contact in site coordinates AFTER matching its entity
    /// to the exact staged owner. Opposing headroom errors of 4 cm still
    /// leave more than 2 m. A missing contact is always a failure.
    pub fn accepts(&self, hit: Point) -> bool {
        hit.into_iter()
            .zip(self.expected)
            .all(|(a, b)| (a - b).abs() <= 0.04)
    }
}

#[derive(Debug)]
pub struct Stair {
    pub upper: Vec<floor::Slab>,
    /// Two inclined panels, flat bridge, then ground and upper guard trios.
    pub parts: [Part; 9],
    pub probes: Vec<Probe>,
    pub opening: Rect,
    pub headroom: f32,
    pub entry: Point,
    pub exit: Point,
    pub corner: Point,
    pub run: f32,
}

impl Stair {
    pub fn height(&self, y: f32) -> f32 {
        self.entry[2] + WALL_HEIGHT * (1. - (y - LIP) / self.run).clamp(0., 1.)
    }

    /// Pass the complete shell count AFTER replacing the upper deck and
    /// rebuilding finishes, including all furniture, before adding parts.
    pub fn budget(&self, shell: usize, trim: bool, cap: usize) -> Result<usize, &'static str> {
        // 20 slabs, 25 facing tiles, 77 walls, 21 linings, 7 furnishings.
        let expected = 20 + 25 + 77 + 21 + 7 + if trim { 24 } else { 12 };
        if shell != expected {
            return Err("unexpected JUNCTION shell count");
        }
        shell
            .checked_add(self.parts.len())
            .filter(|&n| n <= cap)
            .ok_or("insufficient space for the complete guarded flight")
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.max[i] > b.min[i] && a.min[i] < b.max[i])
}

fn shifted_deck(house: Rect, x: f32) -> Result<Vec<floor::Slab>, &'static str> {
    let mut deck = floor::upper(house).ok_or("unsupported deck")?;
    let mid = house.center()[1];
    if deck.len() != 8 {
        return Err("unexpected upper slab count");
    }
    for s in &mut deck {
        let r = s.floor;
        if s.heading != 90.
            || (r.max[0] - r.min[0] - 7.488).abs() > 0.0001
            || (r.max[1] - r.min[1] - 12.48).abs() > 0.0001
            || (r.min[1] != mid && r.max[1] != mid)
        {
            return Err("unsupported upper slab size or orientation");
        }
        // Each front pair moves as one. Rear panels still share one course.
        let dx = if r.min[1] == mid {
            0.
        } else if r.max[0] <= 0. {
            x - HALF
        } else {
            x + HALF
        };
        let y = |v: f32| SEAM + (v - mid);
        s.floor.min = [r.min[0] + dx, y(r.min[1])];
        s.floor.max = [r.max[0] + dx, y(r.max[1])];
        s.at[0] += dx;
        s.at[1] = y(s.at[1]);
    }
    if finish::build(&deck).is_none_or(|tiles| tiles.len() != 11) {
        return Err("unsupported stone courses");
    }
    Ok(deck)
}

// Rotate (0, FACE, -END) about X, then put it at the desired low edge.
fn support(x: f32, y: f32, z: f32, sin: f32, cos: f32) -> Part {
    Part {
        model: PANEL,
        at: [x, y - FACE * cos - END * sin, z - FACE * sin + END * cos],
        heading: 0.,
        tilt: sin.atan2(cos).to_degrees(),
    }
}

// Stock partitions as full-height side guards. Measured asymmetric bounds
// from walls::STOCK. At heading +90, local Y maps to negative plan X.
// Ground guard shields the underside at the high end. Upstairs the far
// guard blocks the drop at the deck edge. Leave the opposite ends open.
fn guards(x: f32, upper: bool) -> [Part; 3] {
    let (model, y, z, neg, pos) = if upper {
        (
            "prefab_am_wall_partition_03a",
            (SEAM + LIP) * 0.5,
            WALL_HEIGHT,
            0.11010009,
            0.116904095,
        )
    } else {
        (
            "prefab_am_wall_partition_04a",
            LIP + 3.,
            0.,
            0.109990455,
            0.105957,
        )
    };
    let side = |x| Part {
        model,
        at: [x, y, z],
        heading: 90.,
        tilt: 0.,
    };
    let end = if upper { SEAM + FACE } else { LIP - FACE };
    [
        side(x - HALF - neg),
        side(x + HALF + pos),
        Part {
            model: PANEL,
            at: [x, end, z],
            heading: 0.,
            tilt: 0.,
        },
    ]
}

pub fn build(plans: &[Plan]) -> Result<Stair, &'static str> {
    let [base, top] = plans else {
        return Err("expected two floors");
    };
    if WALL_HEIGHT != 4. || plans != junction()?.as_slice() {
        return Err("expected the inspected JUNCTION plans");
    }
    let ground = floor::build(base).ok_or("unsupported ground slabs")?;
    span(base, top, &ground, X, None)
}

// Coordinates are measured from the lowest deck. Keep both slab arrays
// deck-local so the existing storey assembler applies elevation just once.
fn span(
    base: &Plan,
    top: &Plan,
    ground: &[floor::Slab],
    x: f32,
    incoming: Option<&Stair>,
) -> Result<Stair, &'static str> {
    let datum = incoming.map_or(0., |s| s.exit[2]);
    let left = x - HALF;
    let right = x + HALF;
    let upper = shifted_deck(top.house, x)?;
    let cos = WALL_HEIGHT / (2. * LENGTH);
    let sin = (1. - cos * cos).sqrt();
    let run = 2. * LENGTH * sin;
    let foot = LIP + run;
    let opening = Rect::between([left, LIP], [right, SEAM]);
    let headroom = (CEILING_EDGE - edit::WALK_CLEARANCE - LIP) / run * WALL_HEIGHT - DEPTH;
    let lower = Rect::between([left - GUARD, LIP - GUARD], [right + GUARD, LIP + 6.]);
    let higher = Rect::between([left - GUARD, LIP - 0.001], [right + GUARD, SEAM + GUARD]);
    if headroom < 2.
        || LIP - LENGTH > top.house.min[1]
        || ENTRY - foot < edit::WALK_CLEARANCE
        || EXIT + edit::WALK_CLEARANCE >= LIP
        || x.abs() != X
        || x.abs() - HALF - GUARD < edit::WALK_CLEARANCE
        || upper.iter().any(|s| overlaps(s.floor, opening))
    {
        return Err("insufficient clearance for flight");
    }
    for (plan, block) in [(base, lower), (top, higher)] {
        if overlaps(edit::LANDING, block)
            || plan.rooms.iter().any(|r| overlaps(r.floor, block))
            || walls::panels(plan)
                .map_err(|_| "invalid walls")?
                .iter()
                .any(|w| overlaps(w.footprint(), block))
        {
            return Err("flight overlaps the landing, a room or a wall");
        }
    }
    let [a, b, c] = guards(x, false);
    let [d, e, f] = guards(x, true);
    let mut stair = Stair {
        upper,
        parts: [
            support(x, foot, 0., sin, cos),
            support(x, LIP + run * 0.5, WALL_HEIGHT * 0.5, sin, cos),
            support(x, LIP, WALL_HEIGHT, 1., 0.),
            a,
            b,
            c,
            d,
            e,
            f,
        ],
        probes: Vec::new(),
        opening,
        headroom,
        entry: [x, ENTRY, datum],
        exit: [x, EXIT, datum + WALL_HEIGHT],
        corner: [0., EXIT, datum + WALL_HEIGHT],
        run,
    };
    for p in &mut stair.parts {
        p.at[2] += datum;
    }
    stair.probes = survey(&stair, ground, incoming)?;
    Ok(stair)
}

// Reject an ambiguous owner instead of accepting either side of a seam.
fn slab(deck: &[floor::Slab], x: f32, y: f32, z: f32) -> Result<Part, &'static str> {
    let mut matches = deck.iter().filter(|s| {
        let r = s.floor;
        r.min[0] < x && x < r.max[0] && r.min[1] < y && y < r.max[1]
    });
    let s = matches.next().ok_or("probe misses deck")?;
    if matches.next().is_some() {
        return Err("ambiguous deck support");
    }
    Ok(Part {
        model: floor::MODEL,
        at: [s.at[0], s.at[1], z + s.at[2]],
        heading: s.heading,
        tilt: floor::TILT,
    })
}

// Only the bridge supports the front strip between the offset slab courses.
// At the next ascent, that same bridge also carries part of its lower landing.
fn deck_owner(stair: &Stair, x: f32, y: f32) -> Result<Part, &'static str> {
    if (x - stair.exit[0]).abs() < HALF && (LIP - LENGTH..LIP).contains(&y) {
        Ok(stair.parts[2])
    } else {
        slab(&stair.upper, x, y, stair.exit[2])
    }
}

fn survey(
    stair: &Stair,
    ground: &[floor::Slab],
    incoming: Option<&Stair>,
) -> Result<Vec<Probe>, &'static str> {
    let mut probes = Vec::new();
    let [center, _, bottom] = stair.entry;
    let top = stair.exit[2];
    let left = center - HALF;
    let right = center + HALF;
    let upper = |x, y| deck_owner(stair, x, y);
    let base = |x, y| match incoming {
        Some(s) => deck_owner(s, x, y),
        None => slab(ground, x, y, bottom),
    };
    let [low, high, bridge, ..] = stair.parts;
    let foot = LIP + stair.run;
    let join = LIP + stair.run * 0.5;
    let ceiling = top - DEPTH;
    let mut vertical = |check, owner, x, y, z, start, end| {
        probes.push(Probe {
            check,
            owner,
            from: [x, y, start],
            to: [x, y, end],
            expected: [x, y, z],
        });
    };
    for x in [center - RADIUS, center, center + RADIUS] {
        // Inside the aperture start above deck height. An accidental
        // uncut floor, overhang or other collider fails first contact.
        for y in [
            ENTRY,
            foot + 0.04,
            foot - 0.04,
            (SEAM + foot) * 0.5,
            SEAM + 0.04,
            SEAM - 0.04,
            join + 0.04,
            join - 0.04,
            (LIP + join) * 0.5,
            LIP + 0.04,
            LIP - 0.04,
            EXIT,
        ] {
            let (kind, owner) = if y > foot {
                (Check::Ground, base(x, y)?)
            } else if y > join {
                (Check::Ramp, low)
            } else if y > LIP {
                (Check::Ramp, high)
            } else {
                (Check::Bridge, bridge)
            };
            let z = stair.height(y);
            let start = if y < SEAM { top + 0.12 } else { ceiling - 0.04 };
            vertical(kind, owner, x, y, z, start, z - 0.12);
        }
        // Positive ceiling contacts, never "clear because the ray missed".
        // Start above the walking surface and measure the actual underside.
        for y in [SEAM + 0.04, (SEAM + foot) * 0.5, foot - 0.04] {
            vertical(
                Check::Headroom,
                upper(x, y)?,
                x,
                y,
                ceiling,
                stair.height(y) + 0.15,
                ceiling + 0.12,
            );
        }
        let underside = top - 2. * FACE;
        vertical(
            Check::Headroom,
            bridge,
            x,
            EXIT,
            underside,
            bottom + 0.15,
            underside + 0.12,
        );
        let y = SEAM + GUARD + 0.12;
        vertical(Check::Upper, upper(x, y)?, x, y, top, top + 0.1, top - 0.1);
    }

    // Verify both entire reserved landings, including the portion of the
    // upper landing carried by the bridge, and both edges of the turn.
    let r = edit::LANDING;
    for x in [r.min[0], r.center()[0], r.max[0]] {
        for y in [r.min[1], r.center()[1], r.max[1]] {
            vertical(
                Check::Ground,
                base(x, y)?,
                x,
                y,
                bottom,
                bottom + 2.05,
                bottom - 0.1,
            );
            vertical(Check::Upper, upper(x, y)?, x, y, top, top + 2.05, top - 0.1);
        }
    }
    for edge in [left, right] {
        for y in [1., EXIT, 3.] {
            for x in [edge - 0.04, edge + 0.04] {
                vertical(Check::Seam, upper(x, y)?, x, y, top, top + 0.1, top - 0.1);
            }
        }
    }

    // Staggered front/rear strips have seven shared intervals. Test both
    // sides of EVERY interval, including the short ones at the T junctions.
    // 15 mm here keeps the north probes south of the Theater wall at y=8.
    let mut intervals = 0;
    for a in stair.upper.iter().filter(|s| s.floor.max[1] == SEAM) {
        for b in stair.upper.iter().filter(|s| s.floor.min[1] == SEAM) {
            let lo = a.floor.min[0].max(b.floor.min[0]);
            let hi = a.floor.max[0].min(b.floor.max[0]);
            if lo < hi {
                intervals += 1;
                let x = (lo + hi) * 0.5;
                for y in [SEAM - 0.015, SEAM + 0.015] {
                    vertical(Check::Seam, upper(x, y)?, x, y, top, top + 0.1, top - 0.1);
                }
            }
        }
    }
    if intervals != 7 {
        return Err("unexpected shared edges");
    }

    // Three chest-height contacts per guard. Cast inward from the ground
    // hall outside the two cheeks so the slope cannot mask their faces.
    // On the upper floor measure the inside faces around the full opening.
    for up in [false, true] {
        let start = if up { 6 } else { 3 };
        let z = if up { top + 1.4 } else { bottom + 1.4 };
        let end = if up { SEAM } else { LIP + 6. };
        for i in 0..2 {
            let outside = if i == 0 { -1. } else { 1. };
            let edge = if i == 0 { left } else { right };
            let x = if up {
                edge
            } else {
                edge + outside * (0.109990455 + 0.105957)
            };
            let dir = if up { -outside } else { outside };
            let owner = stair.parts[start + i];
            for y in [LIP + 0.25, (LIP + end) * 0.5, end - 0.25] {
                probes.push(Probe {
                    check: Check::Guard,
                    owner,
                    from: [x + dir * 0.22, y, z],
                    to: [owner.at[0], y, z],
                    expected: [x, y, z],
                });
            }
        }
        let owner = stair.parts[start + 2];
        let y = owner.at[1] - FACE;
        for x in [center - RADIUS, center, center + RADIUS] {
            probes.push(Probe {
                check: Check::Guard,
                owner,
                from: [x, y - 0.22, z],
                to: [x, owner.at[1], z],
                expected: [x, y, z],
            });
        }
    }
    Ok(probes)
}

#[cfg(test)]
mod tests {
    use super::super::{Entrance, jamb, lining};
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.00002, "{a} != {b}");
    }

    fn stair() -> Stair {
        build(&junction().unwrap()).unwrap()
    }

    #[test]
    fn exact_junction_only_no_implicit_plan_edits() {
        let pair = junction().unwrap();
        let before = pair.clone();
        assert!(build(&pair).is_ok());
        assert_eq!(before, pair);
        let doors: Vec<_> = pair[1]
            .doors
            .iter()
            .map(|d| {
                assert!(matches!(d.entrance, Entrance::Room(_)));
                d.span.center()
            })
            .collect();
        assert_eq!(doors.len(), 2);
        assert!(doors.contains(&[-4., 6.]) && doors.contains(&[-2.5, 8.]));
        assert!(build(&[]).is_err());
        assert!(build(&pair[0..1]).is_err());
        assert!(build(&[pair[0].clone(), pair[1].clone(), pair[1].clone()]).is_err());
        let mut wrong = pair.clone();
        wrong[1].rooms[0].spec.finish = Finish::Walnut;
        assert!(build(&wrong).is_err());
        wrong = pair.clone();
        wrong[1].doors[1].span.low -= 0.25;
        assert!(build(&wrong).is_err());
        wrong = pair;
        wrong[0].garage.floor.min[1] += 1.;
        assert!(build(&wrong).is_err());
    }

    fn area(a: Rect, b: Rect) -> f64 {
        (0..2)
            .map(|i| {
                (f64::from(a.max[i].min(b.max[i])) - f64::from(a.min[i].max(b.min[i]))).max(0.)
            })
            .product()
    }

    #[test]
    fn whole_landing_supported_and_only_the_flight_open() {
        let s = stair();
        let house = junction().unwrap()[1].house;
        let bridge = Rect::between([LEFT, LIP - LENGTH], [RIGHT, LIP]);
        let mut supports: Vec<_> = s
            .upper
            .iter()
            .map(|part| {
                assert_eq!(part.heading, 90.);
                close(
                    part.at[0] - 0.005859 * floor::SCALE,
                    part.floor.min[0] - floor::SHORT_OVERHANG,
                );
                close(part.at[1], part.floor.center()[1]);
                close(part.at[2], -0.105957 * floor::SCALE);
                part.floor
            })
            .collect();
        supports.push(bridge);
        for (i, &r) in supports.iter().enumerate() {
            assert!(!overlaps(r, s.opening));
            assert!(supports[..i].iter().all(|&q| !overlaps(q, r)));
        }
        for r in [house, edit::LANDING] {
            let coverage = supports.iter().map(|&q| area(r, q)).sum::<f64>();
            assert!((coverage + area(r, s.opening) - area(r, r)).abs() < 0.0001);
        }
        assert!(!overlaps(s.opening, edit::LANDING));
        close(area(s.opening, house) as f32, 6.75);
        let clear = Rect::between([LEFT + 0.01, LIP], [RIGHT - 0.01, SEAM - 0.02]);
        for tile in finish::build(&s.upper).unwrap() {
            let k = finish::SCALE;
            let x = tile.at[0] - 0.157471 * k;
            let y = tile.at[1] + 0.208985 * k;
            let w = 1.51709 * k * 0.5;
            let h = 2.95019 * k * 0.5;
            assert!(!overlaps(
                clear,
                Rect::between([x - w, y - h], [x + w, y + h])
            ));
        }
    }

    // Reconstruct each walking face from measured native mesh bounds.
    fn face(p: Part, z: f32) -> Point {
        let (sin, cos) = p.tilt.to_radians().sin_cos();
        [
            p.at[0],
            p.at[1] + FACE * cos - z * sin,
            p.at[2] + FACE * sin + z * cos,
        ]
    }

    #[test]
    fn the_two_rises_bridge_and_overhead_meet_their_marks() {
        let s = stair();
        close(s.run, 5.98689);
        close(s.headroom, 2.147644);
        assert!(s.headroom - 2. * 0.04 > 2.);
        let mut end = [1.60, 9.33689, 0.];
        for (i, p) in s.parts[..3].iter().copied().enumerate() {
            assert_eq!(p.model, PANEL);
            assert_eq!(p.heading, 0.);
            close(p.tilt, if i < 2 { 56.252064 } else { 90. });
            let start = face(p, -0.005859);
            for axis in 0..3 {
                close(start[axis], end[axis]);
            }
            end = face(p, 3.59424);
            close(end[2] - start[2], if i < 2 { 2. } else { 0. });
            assert!(end[1] < start[1]);
            close(s.height(end[1]), end[2]);
        }
        assert!(end[1] < 0.);
        assert_eq!(s.entry, [1.60, 10.35, 0.]);
        assert_eq!(s.exit, [1.60, 2.15, 4.]);
        assert_eq!(s.corner, [0., 2.15, 4.]);
        close(
            4. - DEPTH - s.height(CEILING_EDGE - edit::WALK_CLEARANCE),
            s.headroom,
        );
    }

    #[test]
    fn guards_stop_outside_the_flight_landing_and_both_turns() {
        let s = stair();
        for i in [3, 6] {
            let up = i == 6;
            let (neg, pos, lo, hi) = if up {
                (0.11010009, 0.116904095, -2.250249, 2.2502651)
            } else {
                (0.109990455, 0.105957, -3., 3.0000055)
            };
            let [left, right, end] = [s.parts[i], s.parts[i + 1], s.parts[i + 2]];
            close(left.at[0] + neg, LEFT);
            close(right.at[0] - pos, RIGHT);
            assert!(left.at[0] - pos > edit::WALK_CLEARANCE);
            assert!(right.at[0] + neg < RIGHT + GUARD);
            let y = if up { EXIT } else { ENTRY };
            let turn = Rect::between([-RADIUS, y - RADIUS], [X + RADIUS, y + RADIUS]);
            let cap = Rect::between([LEFT, end.at[1] - FACE], [RIGHT, end.at[1] + FACE]);
            assert!(!overlaps(cap, turn) && !overlaps(cap, edit::LANDING));
            close(
                if up { cap.min[1] } else { cap.max[1] },
                if up { SEAM } else { LIP },
            );
            for side in [left, right] {
                let [x, y, z] = side.at;
                assert_eq!((side.heading, side.tilt), (90., 0.));
                assert_eq!(z, if up { WALL_HEIGHT } else { 0. });
                let r = Rect::between([x - pos, y + lo], [x + neg, y + hi]);
                assert!(!overlaps(turn, r) && !overlaps(edit::LANDING, r));
                assert!(r.min[1] <= LIP + 0.0001);
                assert!(r.max[1] >= if up { SEAM } else { LIP + s.run });
            }
        }
    }

    #[test]
    fn contact_grid_checks_each_support_ceiling_guard_and_staggered_seam() {
        let s = stair();
        assert_eq!(s.probes.len(), 113);
        for (check, n) in [
            (Check::Ground, 15),
            (Check::Upper, 12),
            (Check::Ramp, 24),
            (Check::Bridge, 6),
            (Check::Seam, 26),
            (Check::Headroom, 12),
            (Check::Guard, 18),
        ] {
            assert_eq!(s.probes.iter().filter(|p| p.check == check).count(), n);
        }
        for owner in &s.parts {
            assert!(s.probes.iter().filter(|p| p.owner == *owner).count() >= 3);
        }
        for p in &s.probes {
            assert!(p.accepts(p.expected));
            assert!(!p.accepts([f32::NAN; 3]));
            let [x, y, z] = p.expected;
            assert!(!p.accepts([x, y, z + 0.05]));
            for j in 0..3 {
                assert!(p.expected[j] >= p.from[j].min(p.to[j]));
                assert!(p.expected[j] <= p.from[j].max(p.to[j]));
            }
            match p.check {
                Check::Headroom => assert!(p.from[2] < z && p.to[2] > z),
                Check::Guard => assert_eq!(p.from[2], p.to[2]),
                Check::Ramp => {
                    let a = face(p.owner, -0.005859);
                    let b = face(p.owner, 3.59424);
                    let t = (y - a[1]) / (b[1] - a[1]);
                    assert!((0. ..=1.).contains(&t));
                    close(z, a[2] + t * (b[2] - a[2]));
                    if y < SEAM {
                        assert!(p.from[2] > WALL_HEIGHT);
                    }
                }
                _ => assert!(p.from[2] > z && p.to[2] < z),
            }
        }
    }

    #[test]
    fn all_nine_parts_fit_both_complete_shells_or_reject() {
        let s = stair();
        let plans = junction().unwrap();
        for trim in [false, true] {
            // JUNCTION has two Living and five Theater furnishings.
            let mut count = 7;
            for (level, plan) in plans.iter().enumerate() {
                let deck = if level == 0 {
                    floor::build(plan).unwrap()
                } else {
                    s.upper.clone()
                };
                let walls = walls::panels(plan).unwrap();
                let caps = if trim && level > 0 {
                    jamb::trial(plan, level, 2, 32).unwrap().caps
                } else {
                    jamb::build(plan, &walls)
                };
                count += deck.len()
                    + finish::build(&deck).unwrap().len()
                    + walls.len()
                    + lining::build(plan).unwrap().len()
                    + caps.len();
            }
            let expected = if trim { 183 } else { 171 };
            assert_eq!(s.budget(count, trim, 200), Ok(expected));
            assert!(s.budget(count, trim, expected - 1).is_err());
            assert!(s.budget(count - 1, trim, 200).is_err());
            assert!(s.budget(count, !trim, 200).is_err());
            assert!(s.budget(usize::MAX, trim, 200).is_err());
        }
    }
}
