//! Three-deck SUITE geometry for a separate, camera-only inspection.
//! Never reachable via the approved JUNCTION build or either walk gate.
//! Both flight heights, probe endpoints and owners use the ground datum.
//! Deck slabs keep their storey-local poses for the ordinary shell builder.
use super::super::{flight, tread};
use super::*;

// 12 + 8 + 8 slabs, 14 + 8 + 8 stone tiles, 33 + 26 + 34 walls.
// Reserve the two whole flights before furniture or optional trim. Both
// five-piece sets and the Theater's 14 lining panels remain in place.
pub const PARTS: usize = 18;
pub const MARBLE: usize = 2 * tread::BACKING;
pub const TOTAL: usize = 28 + 30 + 93 + PARTS + 10 + 14 + MARBLE;
// 14.98844 x 7.70758 m polished face. A 6.22 mm overlap on each
// end stays within the structural slab's 7.2 mm overhang at the shaft.
pub const TILE_SCALE: f32 = 5.0805;
const DECK_TILES: usize = 8;
pub const REPLACEMENTS: usize = 2 * DECK_TILES + MARBLE;
const CROSSING: usize = 58;
// Ground, upper, ramp, bridge, seam, headroom and guard as in stair_index.
pub const COUNTS: [usize; 7] = [30, 24, 48, 12, 52 + CROSSING, 24, 36];

#[derive(Debug)]
pub struct Pair {
    pub flights: [Stair; 2],
    pub transfer: Vec<Probe>,
}

impl Pair {
    pub fn parts(&self) -> impl Iterator<Item = Part> + '_ {
        self.flights.iter().flat_map(|s| s.parts)
    }

    pub fn probes(&self) -> impl Iterator<Item = &Probe> {
        self.flights
            .iter()
            .flat_map(|s| s.probes.iter())
            .chain(&self.transfer)
    }

    /// Check the ordinary staged shell before the one-for-one exchange:
    /// 22 original upper tiles become 16 wide tiles and six marble faces.
    pub fn budget(&self, shell: usize, cap: usize) -> Result<usize, &'static str> {
        shell
            .checked_add(self.parts().count())
            .filter(|&n| n == TOTAL && n <= cap)
            .ok_or("expected the complete three-floor SUITE shell and both flights")
    }

    pub fn backing(&self) -> Result<[Part; MARBLE], &'static str> {
        let [a, b] = &self.flights;
        if a.entry[2] != 0. || a.exit[2] != b.entry[2] || b.exit[2] != 2. * WALL_HEIGHT {
            return Err("incorrect marble landing elevations");
        }
        let [low, high, turn] = tread::backing(a)?;
        let [low2, high2, turn2] = tread::backing(b)?;
        Ok([low, high, turn, low2, high2, turn2])
    }
}

/// Cover the four side-by-side slab pairs on a shifted upper deck.
/// The rear course runs continuously across the house. The front two
/// pairs remain independent, leaving the shaft and bridge to the flight.
/// Deck-local Z, like finish::build. The outward-facing loaded edge
/// lip (local -Y) stays away from the seam over the stair head.
pub fn tiles(s: &Stair) -> Result<[finish::Tile; DECK_TILES], &'static str> {
    const SHORT: f32 = 3.6 * floor::GRID_SCALE;
    const LONG: f32 = 6. * floor::GRID_SCALE;
    const WIDTH: f32 = 1.51709 * TILE_SCALE;
    // Keep a full centimetre of lap after world-coordinate rounding.
    const EDGE: f32 = 0.006;
    let x = s.entry[0];
    if s.upper.len() != DECK_TILES
        || x.abs() != X
        || s.opening != Rect::between([x - HALF, LIP], [x + HALF, SEAM])
    {
        return Err("unexpected paired opening");
    }
    let mut deck = s.upper.clone();
    deck.sort_by(|a, b| {
        a.floor.min[1]
            .total_cmp(&b.floor.min[1])
            .then_with(|| a.floor.min[0].total_cmp(&b.floor.min[0]))
    });
    for (i, slab) in deck.iter().enumerate() {
        let dx = match i {
            0 | 1 => x - HALF,
            2 | 3 => x + HALF,
            _ => 0.,
        };
        let left = (i % 4) as f32 * SHORT - 2. * SHORT + dx;
        let front = if i < 4 { SEAM - LONG } else { SEAM };
        let expected = Rect::between([left, front], [left + SHORT, front + LONG]);
        if slab.heading != 90.
            || !(0..2).all(|a| {
                (slab.floor.min[a] - expected.min[a]).abs() < 0.0001
                    && (slab.floor.max[a] - expected.max[a]).abs() < 0.0001
            })
        {
            return Err("unexpected paired slab course");
        }
    }
    Ok(std::array::from_fn(|i| {
        let start = 2 * (i / 2);
        let first = deck[start].floor;
        let second = deck[start + 1].floor;
        let rear = i >= 4;
        let sign = if rear { -1. } else { 1. };
        let cx = (first.min[0] + second.max[0]) * 0.5;
        let cy = if i % 2 == 0 {
            first.min[1] + WIDTH * 0.5 - EDGE
        } else {
            first.max[1] - WIDTH * 0.5 + EDGE
        };
        // Each course overlaps along Y. Where the two back pairs meet,
        // use distinct heights even at their four-way intersection.
        let lift = [0.012, 0.014, 0.012, 0.014, 0.016, 0.012, 0.018, 0.014][i];
        finish::Tile {
            at: [
                cx - sign * 0.208985 * TILE_SCALE,
                cy - sign * 0.157471 * TILE_SCALE,
                lift - 0.021484 * TILE_SCALE,
            ],
            heading: if rear { 180. } else { 0. },
        }
    }))
}

/// Reference only. Always inspect the submitted plans, never this fixture
/// as a substitute for a missing, invalid or earlier saved drawing.
pub fn suite() -> Result<[Plan; 3], &'static str> {
    let ground = Layout::blank(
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
    let level = |min, max, kind, finish, door| {
        let mut layout = ground.clone();
        layout.upstairs = true;
        layout.rooms.push(Placement {
            room: Room {
                id: RoomId {
                    side: Side::Left,
                    pair: 0,
                    row: Row::Front,
                },
                floor: Rect::between(min, max),
                spec: RoomSpec { kind, finish, door },
            },
            door_edge: Edge::Right,
            offset_m: 0.,
            choice: edit::RoomChoice::default(),
        });
        layout.plan().map_err(|_| "invalid SUITE room")
    };
    Ok([
        ground.plan().map_err(|_| "invalid SUITE base")?,
        level(
            [-12., 4.],
            [-4., 10.],
            RoomKind::Cinema,
            Finish::Walnut,
            RoomDoor::Double,
        )?,
        level(
            [-8., 4.],
            [-2., 8.],
            RoomKind::Aquarium,
            Finish::Limestone,
            RoomDoor::Single,
        )?,
    ])
}

fn resolve(plans: &[Plan; 3]) -> Result<flight::Route, &'static str> {
    let checks: [_; 3] = std::array::from_fn(|i| flight::assess(&plans[i], i, plans.len()));
    flight::resolve(&checks)
        .map_err(|_| "no connected route through the three floors")?
        .ok_or("missing stair route")
}

/// Compare both ends against the same resolved office route. The opening
/// must be on the arrival side, even on a floor carrying a second ascent.
fn matches_route(stair: &Stair, up: flight::End, down: flight::End) -> bool {
    let [x, y, _] = stair.entry;
    let lip = stair.opening.min[1];
    up.side == down.side
        && [x, y] == up.stop
        && [stair.exit[0], stair.exit[1]] == down.stop
        && stair.opening == down.steps
        && up.steps.min == [x - HALF, lip]
        && up.steps.max[0] == x + HALF
        && (up.steps.max[1] - lip - stair.run).abs() < 0.00002
        && stair.headroom - 2. * 0.04 > 2.
}

// The centre passage between the two guarded shafts is only 1.22 m.
// Check three swept rectangles including the inside corners. The office
// grid proves reachability, but that alone does not prove this direct path.
fn transfer(
    plan: &Plan,
    ends: flight::OnFloor,
    arrival: &Stair,
    departure: &Stair,
) -> Result<Vec<Probe>, &'static str> {
    let a = ends.down.ok_or("missing incoming flight")?;
    let b = ends.up.ok_or("missing outgoing flight")?;
    let [x0, y0, z] = arrival.exit;
    let [x1, y1, z1] = departure.entry;
    let clear = edit::WALK_CLEARANCE;
    let sweep = |p, q| {
        let r = Rect::between(p, q);
        Rect {
            min: r.min.map(|v| v - clear),
            max: r.max.map(|v| v + clear),
        }
    };
    let walls = walls::panels(plan).map_err(|_| "invalid middle floor")?;
    if z1 != z
        || x0 != -x1
        || [
            sweep([x0, y0], [0., y0]),
            sweep([0., y0], [0., y1]),
            sweep([0., y1], [x1, y1]),
        ]
        .into_iter()
        .any(|aisle| {
            !edit::fits(plan.house, aisle)
                || overlaps(a.barrier, aisle)
                || overlaps(b.barrier, aisle)
                || plan.rooms.iter().any(|r| overlaps(r.floor, aisle))
                || walls.iter().any(|w| overlaps(w.footprint(), aisle))
        })
    {
        return Err("blocked middle-floor turn");
    }
    let mut checks = Vec::with_capacity(CROSSING);
    let mut add = |x, y| -> Result<(), &'static str> {
        checks.push(Probe {
            check: Check::Seam,
            owner: deck_owner(arrival, x, y)?,
            from: [x, y, z + 2.10],
            to: [x, y, z - 0.10],
            expected: [x, y, z],
        });
        Ok(())
    };
    // The rear courses meet at x=0. Sample both real owners 40 mm either
    // side, never guess which one a centre-line ray would touch first.
    for x in [-RADIUS, -0.04, 0.04, RADIUS] {
        for y in [
            y0,
            LIP - 0.30,
            LIP + 0.25,
            5.60,
            SEAM - 0.04,
            SEAM + 0.04,
            SEAM + 0.45,
            9.10,
            9.60,
            y1,
        ] {
            add(x, y)?;
        }
    }
    // Across both turns, include the bridge seam and the exact stops.
    for (x, y) in [(x0, y0), (x1, y1)] {
        for u in [
            x,
            x - x.signum() * (HALF - 0.04),
            x - x.signum() * (HALF + 0.04),
        ] {
            for v in [y - RADIUS, y, y + RADIUS] {
                add(u, v)?;
            }
        }
    }
    Ok(checks)
}

// The middle deck's left seam interval [-9.838, -7.488] has its midpoint
// under a sofa. Move BOTH rays into the aisle between the rows and require
// the original owners on opposite sides of the join. Keep JUNCTION intact.
fn clear_sofa(stair: &mut Stair) -> Result<(), &'static str> {
    let mut moved = 0;
    for p in &mut stair.probes {
        let [x, y, z] = p.expected;
        if p.check == Check::Seam && (x + 8.663).abs() < 0.001 {
            let aisle = -8.10;
            if (y - SEAM).abs() > 0.016 || slab(&stair.upper, aisle, y, z)? != p.owner {
                return Err("unexpected Theater seam");
            }
            p.from[0] = aisle;
            p.to[0] = aisle;
            p.expected[0] = aisle;
            moved += 1;
        }
    }
    if moved != 2 {
        return Err("missing Theater seam checks");
    }
    Ok(())
}

pub fn build(plans: &[Plan]) -> Result<Pair, &'static str> {
    let plans: &[Plan; 3] = plans.try_into().map_err(|_| "expected three floors")?;
    if WALL_HEIGHT != 4. || plans != &suite()? {
        return Err("expected the three-floor SUITE plans");
    }
    let route = resolve(plans)?;
    if route.first != Side::Left {
        return Err("expected a left-hand first ascent in the three-floor SUITE");
    }
    let ground = floor::build(&plans[0]).ok_or("unsupported foundation")?;
    let lift = |index: usize, slabs: &[floor::Slab], previous: Option<&Stair>| {
        let up = route
            .floor(index)
            .and_then(|ends| ends.up)
            .ok_or("missing ascent")?;
        let down = route
            .floor(index + 1)
            .and_then(|ends| ends.down)
            .ok_or("missing descent")?;
        let s = span(
            &plans[index],
            &plans[index + 1],
            slabs,
            up.stop[0],
            previous,
        )?;
        if s.probes.len() != 113 || !matches_route(&s, up, down) {
            return Err("unexpected flight geometry or contacts");
        }
        Ok(s)
    };
    let mut first = lift(0, &ground, None)?;
    clear_sofa(&mut first)?;
    let second = lift(1, &first.upper, Some(&first))?;
    let middle = route.floor(1).ok_or("missing middle floor")?;
    let transfer = transfer(&plans[1], middle, &first, &second)?;
    if transfer.len() != CROSSING {
        return Err("incomplete transfer survey");
    }
    Ok(Pair {
        flights: [first, second],
        transfer,
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::{jamb, lining};
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.00002, "{a} != {b}");
    }

    // Recover the upward polished face from the native model bounds and
    // pivot. The loaded edge lip extends past the face on local -Y only.
    fn face(tile: finish::Tile, loaded: bool) -> (Rect, f32) {
        let [x, y, z] = tile.at;
        let (sin, cos) = tile.heading.to_radians().sin_cos();
        let lift = z + 0.021484 * TILE_SCALE;
        let vertex = |u: f32, v: f32| {
            [
                x + (cos * u - sin * v) * TILE_SCALE,
                y + (sin * u + cos * v) * TILE_SCALE,
            ]
        };
        let extra = if loaded { 0.008274138 } else { 0. };
        (
            Rect::between(
                vertex(0.208985 - 2.95019 / 2., 0.157471 - 1.51709 / 2. - extra),
                vertex(0.208985 + 2.95019 / 2., 0.157471 + 1.51709 / 2.),
            ),
            lift,
        )
    }

    #[test]
    fn both_upper_courses_cover_every_slab_without_crossing_the_opening() {
        let pair = build(&suite().unwrap()).unwrap();
        for s in &pair.flights {
            let cover = tiles(s).unwrap();
            let clear = Rect::between(
                [s.opening.min[0] + floor::SHORT_OVERHANG, s.opening.min[1]],
                [
                    s.opening.max[0] - floor::SHORT_OVERHANG,
                    s.opening.max[1] - floor::LONG_OVERHANG,
                ],
            );
            let faces = cover.map(|p| face(p, false));
            for (i, &(area, h)) in faces.iter().enumerate() {
                assert!((0.0119..0.0181).contains(&h));
                assert!(!overlaps(face(cover[i], true).0, clear));
                let anchors: Vec<_> = s
                    .upper
                    .iter()
                    .map(|p| p.floor)
                    .filter(|r| {
                        area.min[0] <= r.min[0]
                            && area.max[0] >= r.max[0]
                            && area.min[1] > r.min[1] - 0.015
                            && area.max[1] < r.max[1] + 0.015
                    })
                    .collect();
                assert_eq!(anchors.len(), 2);
                let supported = anchors[0].union(anchors[1]);
                assert!(supported.min[0] - area.min[0] < floor::SHORT_OVERHANG);
                assert!(area.max[0] - supported.max[0] < floor::SHORT_OVERHANG);
                for &(other, z) in &faces[..i] {
                    if overlaps(area, other) {
                        assert!((z - h).abs() >= 0.0019);
                        for axis in 0..2 {
                            let lap = area.max[axis].min(other.max[axis])
                                - area.min[axis].max(other.min[axis]);
                            assert!(lap > 0.011);
                        }
                    }
                }
            }
            // Each slab has two full-width faces. Their Y intervals must
            // lap and cover both ends, including the exposed edge strips.
            for slab in &s.upper {
                let r = slab.floor;
                let mut strips: Vec<_> = faces
                    .iter()
                    .map(|&(rect, _)| rect)
                    .filter(|a| {
                        a.min[0] <= r.min[0]
                            && a.max[0] >= r.max[0]
                            && a.min[1] <= r.max[1] - 0.02
                            && a.max[1] >= r.min[1] + 0.02
                    })
                    .collect();
                assert_eq!(strips.len(), 2);
                strips.sort_by(|a, b| a.min[1].total_cmp(&b.min[1]));
                assert!(strips[0].min[1] < r.min[1] && strips[1].max[1] > r.max[1]);
                assert!(strips[0].max[1] > strips[1].min[1] + 0.01);
            }
        }
    }

    #[test]
    fn changed_courses_or_invalid_heights_have_no_paired_finish() {
        let mut pair = build(&suite().unwrap()).unwrap();
        let s = &mut pair.flights[0];
        let original = tiles(s).unwrap();
        s.upper.reverse();
        assert_eq!(original, tiles(s).unwrap());
        let slab = s.upper[0];
        s.upper[0].floor.min[0] += 0.1;
        assert!(tiles(s).is_err());
        s.upper[0] = slab;
        s.upper[0].heading = 0.;
        assert!(tiles(s).is_err());
        s.upper.pop();
        assert!(tiles(s).is_err());
        pair.flights[1].entry[2] = 0.;
        assert!(pair.backing().is_err());
    }

    #[test]
    fn six_marble_faces_follow_the_two_measured_assemblies() {
        let pair = build(&suite().unwrap()).unwrap();
        let skins = pair.backing().unwrap();
        assert_eq!(skins.len(), 6);
        for (s, faces) in pair.flights.iter().zip(skins.chunks_exact(3)) {
            let mid = s.entry[0];
            let vertex = |p: Part, y: f32, z: f32| {
                assert_eq!(p.model, tread::MODEL);
                let ([roll, pitch, yaw], k) = tread::pose(p.tilt, p.heading);
                assert_eq!((roll, yaw), (0., 90.));
                let (sin, cos) = pitch.to_radians().sin_cos();
                [
                    p.at[0] - y * k,
                    p.at[1] + (0.021484 * cos + z * sin) * k,
                    p.at[2] + (z * cos - 0.021484 * sin) * k,
                ]
            };
            for (p, lift) in [(faces[0], 0.013), (faces[1], 0.009)] {
                for z in [0., 1.4751, 2.9502] {
                    let [left, y, h] = vertex(p, 1.51709, z);
                    let right = vertex(p, -0.008274138, z)[0];
                    assert!((mid - HALF - GUARD..mid - HALF).contains(&left));
                    assert!((mid + HALF..mid + HALF + GUARD).contains(&right));
                    close(h - s.height(y), lift);
                }
            }
            close(vertex(faces[0], 0., 0.)[1], LIP + s.run);
            close(vertex(faces[1], 0., 2.9502)[1], LIP);
            let lap = vertex(faces[1], 0., 0.)[1] - vertex(faces[0], 0., 2.9502)[1];
            assert!((0.02..0.03).contains(&lap));
            let near = vertex(faces[2], 0., 0.);
            let far = vertex(faces[2], 1.51709, 2.9502);
            assert!(near[0] > mid + HALF && far[0] < mid - HALF);
            assert!(near[1] > LIP && far[1] < 0. && far[1] > -0.1);
            close(near[2], s.exit[2] + 0.026);
            close(far[2], s.exit[2] + 0.026);
            assert!(s.headroom - 0.013 - 2. * 0.04 > 2.);
        }
        assert!(pair.probes().all(|p| p.owner.model != tread::MODEL));
    }

    #[test]
    fn only_the_reviewed_suite_uses_the_new_branch() {
        let plans = suite().unwrap();
        let copy = plans.clone();
        let pair = build(&plans).unwrap();
        assert_eq!(plans, copy);
        assert_eq!(resolve(&plans).unwrap().first, Side::Left);
        assert_eq!(plans[1].doors[0].span.center(), [-4., 7.]);
        assert_eq!(plans[2].doors[0].span.center(), [-2., 6.]);
        assert_eq!(pair.flights[0].entry, [-1.60, 10.35, 0.]);
        assert_eq!(pair.flights[0].exit, [-1.60, 2.15, 4.]);
        assert_eq!(pair.flights[1].entry, [1.60, 10.35, 4.]);
        assert_eq!(pair.flights[1].exit, [1.60, 2.15, 8.]);
        assert!(build(&[]).is_err() && build(&plans[..2]).is_err());
        assert!(super::super::build(&plans).is_err());
        let old = junction().unwrap();
        assert!(build(&old).is_err());
        let approved = super::super::build(&old).unwrap();
        assert_eq!(approved.entry, [1.6, 10.35, 0.]);
        assert_eq!(approved.probes.len(), 113);
        let mut wrong = plans.clone();
        wrong[2].rooms[0].spec.finish = Finish::Oak;
        assert!(build(&wrong).is_err());
        let mut wrong = plans;
        wrong[1].doors[0].span.low -= 0.25;
        assert!(build(&wrong).is_err());
    }

    #[test]
    fn the_original_theater_blocks_the_middle_transfer_even_with_a_clear_ground_floor() {
        let mut plans = suite().unwrap();
        let mut floor = Layout::blank(28, 18, super::super::super::Design::default().garage);
        floor.upstairs = true;
        let mut theater = plans[1].rooms[0];
        theater.floor = Rect::between([-8., 4.], [0., 10.]);
        floor.rooms.push(Placement {
            room: theater,
            door_edge: Edge::Right,
            offset_m: 0.,
            choice: edit::RoomChoice::default(),
        });
        plans[1] = floor.plan().unwrap();
        assert!(resolve(&plans).is_err());
        assert!(build(&plans).is_err());
    }

    fn area(r: Rect, s: Rect) -> f64 {
        (0..2)
            .map(|i| {
                (f64::from(r.max[i].min(s.max[i])) - f64::from(r.min[i].max(s.min[i]))).max(0.)
            })
            .product()
    }

    #[test]
    fn each_deck_has_exactly_one_void_and_supports_the_whole_landing() {
        let plans = suite().unwrap();
        let pair = build(&plans).unwrap();
        let route = resolve(&plans).unwrap();
        for (i, s) in pair.flights.iter().enumerate() {
            let lower = route.floor(i).unwrap().up.unwrap();
            let upper = route.floor(i + 1).unwrap().down.unwrap();
            assert!(matches_route(s, lower, upper));
            assert_eq!(s.opening, upper.steps);
            assert!(!overlaps(s.opening, edit::LANDING));
            close(s.headroom, 2.147644);
            close(s.height(LIP + s.run), 4. * i as f32);
            close(s.height(LIP), 4. * (i + 1) as f32);
            let mut supports: Vec<_> = s
                .upper
                .iter()
                .map(|p| {
                    close(
                        p.at[0] - 0.005859 * floor::SCALE,
                        p.floor.min[0] - floor::SHORT_OVERHANG,
                    );
                    close(p.at[1], p.floor.center()[1]);
                    close(p.at[2], -0.105957 * floor::SCALE);
                    p.floor
                })
                .collect();
            let x = s.exit[0];
            supports.push(Rect::between([x - HALF, LIP - LENGTH], [x + HALF, LIP]));
            for (n, &r) in supports.iter().enumerate() {
                assert!(!overlaps(r, s.opening));
                assert!(supports[..n].iter().all(|&other| !overlaps(r, other)));
            }
            for r in [plans[i + 1].house, edit::LANDING] {
                let covered: f64 = supports.iter().map(|&q| area(q, r)).sum();
                assert!((covered + area(r, s.opening) - area(r, r)).abs() < 0.0001);
            }
            // Independently project the loaded stone face into the void.
            let clear = Rect::between([x - 0.74, LIP], [x + 0.74, SEAM - 0.02]);
            for tile in finish::build(&s.upper).unwrap() {
                let k = finish::SCALE;
                let u = tile.at[0] - 0.157471 * k;
                let v = tile.at[1] + 0.208985 * k;
                let w = 1.51709 * k * 0.5;
                let h = 2.95019 * k * 0.5;
                assert!(!overlaps(
                    clear,
                    Rect::between([u - w, v - h], [u + w, v + h])
                ));
            }
        }
        assert!(!overlaps(pair.flights[0].opening, pair.flights[1].opening));
    }

    // Transform a complete ray back into the measured local hull. This
    // catches a cast hidden behind another deck, rail or ramp, even when
    // the expected owner also exists at the nominated point.
    fn contact(p: &Probe, part: Part) -> Option<f32> {
        let (lo, hi, k) = match part.model {
            PANEL => ([-0.75, -0.109863, -0.005859], [0.75, 0.109863, 3.59424], 1.),
            "prefab_am_wall_partition_03a" => (
                [-2.250249, -0.11010009, -0.005859],
                [2.2502651, 0.116904095, 3.59424],
                1.,
            ),
            "prefab_am_wall_partition_04a" => (
                [-3., -0.109990455, -0.005859],
                [3.0000055, 0.105957, 3.59424],
                1.,
            ),
            floor::MODEL => (
                [-3., -0.10998924, -0.005859],
                [3.0000055, 0.105957, 3.59424],
                floor::SCALE,
            ),
            _ => panic!("unmeasured support"),
        };
        let local = |at: Point| {
            let [x, y, z] = std::array::from_fn(|i| at[i] - part.at[i]);
            let (s, c) = part.heading.to_radians().sin_cos();
            let (u, v) = part.tilt.to_radians().sin_cos();
            let r = c * y - s * x;
            [c * x + s * y, v * r + u * z, v * z - u * r]
        };
        let (a, b) = (local(p.from), local(p.to));
        let (mut start, mut end) = (0.0_f32, 1.0_f32);
        for i in 0..3 {
            let d = b[i] - a[i];
            if d.abs() < 1e-6 {
                if a[i] < k * lo[i] || a[i] > k * hi[i] {
                    return None;
                }
            } else {
                let x = (k * lo[i] - a[i]) / d;
                let y = (k * hi[i] - a[i]) / d;
                start = start.max(x.min(y));
                end = end.min(x.max(y));
            }
        }
        (start <= end).then_some(start)
    }

    #[test]
    fn all_284_contacts_hit_their_registered_support_first() {
        let plans = suite().unwrap();
        let pair = build(&plans).unwrap();
        let ground = floor::build(&plans[0]).unwrap();
        let mut owners: Vec<_> = pair.parts().collect();
        let decks = [&ground, &pair.flights[0].upper, &pair.flights[1].upper];
        for (i, deck) in decks.into_iter().enumerate() {
            owners.extend(deck.iter().map(|s| Part {
                model: floor::MODEL,
                at: [s.at[0], s.at[1], i as f32 * 4. + s.at[2]],
                heading: s.heading,
                tilt: floor::TILT,
            }));
        }
        assert_eq!(owners.len(), 46);
        for (i, p) in owners.iter().enumerate() {
            assert!(
                !owners[..i]
                    .iter()
                    .any(|q| p.model == q.model && p.at == q.at)
            );
        }
        let mut counts = [0; 7];
        for p in pair.probes() {
            counts[p.check as usize] += 1;
            let (t, first) = owners
                .iter()
                .copied()
                .filter_map(|o| contact(p, o).map(|t| (t, o)))
                .min_by(|l, r| l.0.total_cmp(&r.0))
                .expect("missed stair contact");
            assert_eq!(first, p.owner, "{p:?}");
            for i in 0..3 {
                close(p.from[i] + t * (p.to[i] - p.from[i]), p.expected[i]);
            }
        }
        assert_eq!(counts, COUNTS);
        assert_eq!(pair.probes().count(), 284);
        let [a, b] = &pair.flights;
        assert_eq!(
            b.probes
                .iter()
                .filter(|p| p.check == Check::Ground && p.owner == a.parts[2])
                .count(),
            3
        );
        assert_eq!(
            pair.transfer
                .iter()
                .filter(|p| p.owner == a.parts[2])
                .count(),
            6
        );
        assert!(
            pair.transfer
                .iter()
                .all(|p| p.expected[2] == 4. && p.from[2] > 6. && p.to[2] < 4.)
        );
    }

    #[test]
    fn middle_handoff_and_staggered_seam_rays_clear_the_actual_rooms() {
        let plans = suite().unwrap();
        let pair = build(&plans).unwrap();
        let mut ends = resolve(&plans).unwrap().floor(1).unwrap();
        let [first, second] = &pair.flights;
        // Closing just 2 cm of the central aisle loses the swept clearance.
        ends.up.as_mut().unwrap().barrier.min[0] -= 0.02;
        assert!(transfer(&plans[1], ends, first, second).is_err());
        for (level, s) in pair.flights.iter().enumerate() {
            let panels = walls::panels(&plans[level + 1]).unwrap();
            for p in s.probes.iter().filter(|p| p.check == Check::Seam) {
                let [x, y, _] = p.expected;
                let cast = Rect::between([x - 0.005, y - 0.005], [x + 0.005, y + 0.005]);
                assert!(panels.iter().all(|w| !overlaps(w.footprint(), cast)));
                if level == 0 {
                    // #408 rotated 270 degrees about each sofa pivot.
                    for u in [-9., -7.2] {
                        assert!(!overlaps(
                            cast,
                            Rect::between([u - 0.42795, 7. - 1.20584], [u + 0.46458, 7. + 1.20816])
                        ));
                    }
                } else {
                    // #389 under the Aquarium. All fish are inside the case.
                    assert!(!overlaps(
                        cast,
                        Rect::between([-7.644, 4.198], [-6.436, 7.802])
                    ));
                }
            }
        }
    }

    #[test]
    fn both_flights_and_two_whole_room_sets_fit_before_optional_lining() {
        let plans = suite().unwrap();
        let pair = build(&plans).unwrap();
        let ground = floor::build(&plans[0]).unwrap();
        let mut core = 0;
        let mut trim = vec![];
        for (i, deck) in [&ground, &pair.flights[0].upper, &pair.flights[1].upper]
            .into_iter()
            .enumerate()
        {
            let plan = &plans[i];
            let walls = walls::panels(plan).unwrap();
            let tiles = finish::build(deck).unwrap();
            assert_eq!(
                [deck.len(), tiles.len(), walls.len()],
                [[12, 14, 33], [8, 11, 26], [8, 11, 34]][i]
            );
            core += deck.len() + tiles.len() + walls.len();
            trim.push((
                lining::build(plan).unwrap().len(),
                jamb::build(plan, &walls).len(),
            ));
        }
        assert_eq!(trim, [(0, 0), (14, 0), (11, 8)]);
        let mandatory = core + 5 + 5 + PARTS;
        assert_eq!(mandatory, 185);
        assert_eq!(mandatory + trim[1].0, TOTAL);
        let revised = pair
            .flights
            .iter()
            .map(|s| tiles(s).unwrap().len())
            .sum::<usize>();
        assert_eq!(revised, 16);
        assert_eq!(revised + pair.backing().unwrap().len(), REPLACEMENTS);
        assert_eq!(REPLACEMENTS, 22);
        assert!(TOTAL + trim[2].0 > 200 && TOTAL + 4 > 200);
        assert_eq!(pair.budget(181, 200), Ok(199));
        for (shell, cap) in [(181, 198), (180, 200), (182, 200), (usize::MAX, 200)] {
            assert!(pair.budget(shell, cap).is_err());
        }
    }
}
