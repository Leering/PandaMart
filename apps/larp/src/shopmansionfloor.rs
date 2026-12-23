//! Full-size structural deck. All coordinates and headings are relative to
//! the plan, with the finished surface at Z = 0. The caller places the props
//! without ground snapping and applies the same scale and tilt as Motor Gallery.
use super::{Plan, Rect};

pub const MODEL: &str = "prefab_am_wall_partition_04d";
// Keep the drawing, stone finish and stair opening on the nominal grid.
// Collision at an exact butt joint can miss both panels (the kitchen
// threshold and centre at Y=9). Extend each side by 7.2 / 12 mm.
pub const GRID_SCALE: f32 = 2.08;
pub const SCALE: f32 = GRID_SCALE + 0.004;
pub const SHORT_OVERHANG: f32 = 1.8 * (SCALE - GRID_SCALE);
pub const LONG_OVERHANG: f32 = 3. * (SCALE - GRID_SCALE);
pub const TILT: f32 = 90.;

// shopgallery::tower uses this panel pitched about local X. After the pitch
// its original height runs toward -Y, or toward +X with 90 degrees of yaw.
const SHORT: f32 = 3.6 * GRID_SCALE;
const LONG: f32 = 6. * GRID_SCALE;
const PIVOT: f32 = 0.005859 * SCALE - SHORT_OVERHANG;
const HALF_THICKNESS: f32 = 0.105957 * SCALE;

// At any grid phase a rectangle can touch at most ceil(side / pitch) + 1
// cells per axis. House <= 80 x 80, garage <= 32 x 16 (either direction),
// detached walkway 5 x 3. Never allocate for a malformed, unbounded plan.
const MAX_SPAN: f32 = 80. + 5. + 32.;
const MAX_SLABS: usize = 12 * 8 + 6 * 3 + 2 * 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slab {
    /// Prop pivot, including the offset below the walk surface.
    pub at: [f32; 3],
    pub heading: f32,
    /// Nominal coverage, excluding the small physical overlap at seams.
    pub floor: Rect,
}

fn overlaps(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

fn tile(regions: &[Rect], bounds: Rect, turned: bool) -> Option<(f32, Vec<Slab>)> {
    let pitch = if turned { [SHORT, LONG] } else { [LONG, SHORT] };
    let span = [0, 1].map(|i| bounds.max[i] - bounds.min[i]);
    if span.iter().any(|&s| s > MAX_SPAN) {
        return None;
    }
    let count = [0, 1].map(|i| (span[i] / pitch[i]).ceil() as usize);
    let centre = bounds.center();
    let edge =
        |axis: usize, i: usize| centre[axis] + (i as f32 - 0.5 * count[axis] as f32) * pitch[axis];
    let mut slabs = Vec::new();
    for x in 0..count[0] {
        for y in 0..count[1] {
            // Both neighbours compute their shared edge from the same index.
            // A cell crossing a threshold is emitted just once.
            let floor = Rect {
                min: [edge(0, x), edge(1, y)],
                max: [edge(0, x + 1), edge(1, y + 1)],
            };
            if !regions.iter().any(|&r| overlaps(floor, r)) {
                continue;
            }
            if slabs.len() == MAX_SLABS {
                return None;
            }
            let [cx, cy] = floor.center();
            let (at, heading) = if turned {
                ([floor.min[0] + PIVOT, cy, -HALF_THICKNESS], 90.)
            } else {
                ([cx, floor.max[1] - PIVOT, -HALF_THICKNESS], 0.)
            };
            slabs.push(Slab { at, heading, floor });
        }
    }
    let excess = [0, 1].map(|i| count[i] as f32 * pitch[i] - span[i]);
    Some((excess[0].max(excess[1]), slabs))
}

/// Tile the house, garage and connecting path in one grid. The driveway
/// stays on site ground. The panels have fixed dimensions, so check the
/// union of the returned floors when testing plot clearance.
pub fn build(plan: &Plan) -> Option<Vec<Slab>> {
    let mut regions = vec![plan.house, plan.garage.floor];
    regions.extend(plan.garage.path);
    if regions.iter().any(|r| {
        (0..2).any(|i| !(r.min[i] < r.max[i] && r.min[i] >= -MAX_SPAN && r.max[i] <= MAX_SPAN))
    }) {
        return None;
    }
    let bounds = plan.house.union(plan.garage.floor);
    // The two floors share a wall or are joined by a path whose full
    // width meets both walls. A gap must not rely on accidental overhang.
    let (left, right) = if plan.house.min[0] < plan.garage.floor.min[0] {
        (plan.house, plan.garage.floor)
    } else {
        (plan.garage.floor, plan.house)
    };
    let low = left.min[1].max(right.min[1]);
    let high = left.max[1].min(right.max[1]);
    let joined = match plan.garage.path {
        Some(path) => {
            path.min[0] == left.max[0]
                && path.max[0] == right.min[0]
                && path.min[1] >= low
                && path.max[1] <= high
        }
        None => left.max[0] == right.min[0] && low < high,
    };
    if !joined {
        return None;
    }
    cover(&regions, bounds)
}

/// Upper levels are enclosed by the house facade only. Plot bounds still
/// include the garage for the desk projection, but it has no upper storey.
pub fn upper(house: Rect) -> Option<Vec<Slab>> {
    if (0..2).any(|i| !(house.min[i] < house.max[i] && house.min[i] >= -80. && house.max[i] <= 80.))
    {
        return None;
    }
    cover(&[house], house)
}

fn cover(regions: &[Rect], bounds: Rect) -> Option<Vec<Slab>> {
    // Balance overhang on opposite edges, preferring the orientation with
    // the smaller worst overhang, then the lower prop count.
    [true, false]
        .into_iter()
        .filter_map(|turned| tile(regions, bounds, turned))
        .min_by(|(a, p), (b, q)| a.total_cmp(b).then_with(|| p.len().cmp(&q.len())))
        .map(|(_, slabs)| slabs)
}

#[cfg(test)]
mod tests {
    use super::super::{Attachment, Axis, Design, Drive, Entrance, GarageSpec, Side, edit::Layout};
    use super::*;

    fn area(a: Rect, b: Rect) -> f64 {
        (0..2)
            .map(|i| {
                let hi = f64::from(a.max[i].min(b.max[i]));
                let lo = f64::from(a.min[i].max(b.min[i]));
                (hi - lo).max(0.)
            })
            .product()
    }

    fn check(plan: &Plan) -> Vec<Slab> {
        let slabs = build(plan).unwrap();
        assert!((1..=MAX_SLABS).contains(&slabs.len()));
        let regions = [plan.house, plan.garage.floor]
            .into_iter()
            .chain(plan.garage.path);
        let mut deck = slabs[0].floor;
        for (i, s) in slabs.iter().enumerate() {
            deck = deck.union(s.floor);
            assert!(regions.clone().any(|r| area(r, s.floor) > 0.));
            for t in &slabs[..i] {
                assert_eq!(area(s.floor, t.floor), 0., "overlap {s:?} {t:?}");
            }
        }
        // With disjoint rectangles, equal covered area also rules out a
        // hairline gap at any seam, including seams inside the walkway.
        for region in regions {
            let covered: f64 = slabs.iter().map(|s| area(region, s.floor)).sum();
            assert!((covered - area(region, region)).abs() < 1e-6);
        }
        let envelope = plan.house.union(plan.garage.floor);
        for i in 0..2 {
            let low = envelope.min[i] - deck.min[i];
            let high = deck.max[i] - envelope.max[i];
            assert!((low - high).abs() < 0.0001);
            assert!((0.0..LONG / 2.).contains(&low));
        }
        for door in &plan.doors {
            let internal = matches!(
                door.entrance,
                Entrance::Room(_) | Entrance::HouseSide | Entrance::GarageSide
            );
            let normal = if door.span.axis == Axis::X { 1 } else { 0 };
            for step in [-0.5, 0., 0.5] {
                if !internal && step != 0. {
                    continue;
                }
                let mut p = door.span.center();
                p[normal] += step;
                assert!(
                    slabs
                        .iter()
                        .any(|s| (0..2).all(|i| s.floor.min[i] <= p[i] && p[i] <= s.floor.max[i])),
                    "no support at {door:?} {p:?}"
                );
            }
        }
        slabs
    }

    #[test]
    fn kitchen_door_and_centre_are_inside_both_hulls_at_the_joint() {
        let deck = upper(Rect::between([-14., 0.], [14., 18.])).unwrap();
        for x in [4., 6.5] {
            let count = deck
                .iter()
                .filter(|s| {
                    assert_eq!(s.heading, 90.);
                    let cx = s.at[0] + (1.8 - 0.005859) * SCALE;
                    (x - cx).abs() + 0.010 < 1.8 * SCALE
                        && (9. - s.at[1]).abs() + 0.010 < 3. * SCALE
                })
                .count();
            assert_eq!(count, 2);
        }
    }

    #[test]
    fn presets_and_editor_use_both_panel_orientations() {
        let balanced = Design::default();
        let wide = check(&balanced.plan().unwrap());
        let deep = check(&Layout::blank(28, 18, balanced.garage).plan().unwrap());
        assert_eq!(wide.len(), 11);
        assert_eq!(deep.len(), 12);
        for (slabs, heading) in [(wide, 0.), (deep, 90.)] {
            for s in slabs {
                assert_eq!(s.heading, heading);
                let [x, y, z] = s.at;
                let offset = (1.8 - 0.005859) * SCALE;
                let (center, size) = if heading == 90. {
                    ([x + offset, y], [7.488, 12.48])
                } else {
                    ([x, y - offset], [12.48, 7.488])
                };
                for i in 0..2 {
                    assert!((s.floor.center()[i] - center[i]).abs() < 0.0001);
                    assert!((s.floor.max[i] - s.floor.min[i] - size[i]).abs() < 0.0001);
                }
                assert!((z + 0.105957 * SCALE).abs() < 0.0001);
            }
        }
        check(&Design::guest_wing().plan().unwrap());
    }

    #[test]
    fn attached_and_detached_walks_reach_both_sides_and_drives() {
        for side in [Side::Left, Side::Right] {
            for attachment in [Attachment::Attached, Attachment::Detached] {
                for drive in [Drive::Front, Drive::OuterSide] {
                    for bays in [1, 2, 4, 8] {
                        let garage = GarageSpec {
                            side,
                            attachment,
                            drive,
                            bays,
                            depth_m: 16,
                        };
                        let mut layout = Layout::blank(28, 18, garage);
                        layout.garage_y = if drive == Drive::Front { 2. } else { 16. };
                        check(&layout.plan().unwrap());
                    }
                }
            }
        }
    }

    #[test]
    fn largest_offset_house_and_eight_bays_stay_bounded() {
        for drive in [Drive::Front, Drive::OuterSide] {
            let garage = GarageSpec {
                side: Side::Right,
                attachment: Attachment::Detached,
                drive,
                bays: 8,
                depth_m: 16,
            };
            let mut layout = Layout::blank(80, 80, garage);
            layout.house = Rect::between([0., 0.], [80., 80.]);
            layout.front_x = 32.;
            layout.garden_x = 48.;
            layout.garage_y = if drive == Drive::Front { 2. } else { 78. };
            check(&layout.plan().unwrap());
        }
    }

    #[test]
    fn refuses_unbounded_degenerate_or_disconnected_geometry() {
        let original = Design::guest_wing().plan().unwrap();
        for edge in [f32::NAN, f32::INFINITY, 1e9, original.house.min[0]] {
            let mut plan = original.clone();
            plan.house.max[0] = edge;
            assert!(build(&plan).is_none());
        }
        let mut plan = original;
        plan.garage.path.as_mut().unwrap().min[0] += 0.5;
        assert!(build(&plan).is_none());
        plan.garage.path = None;
        assert!(build(&plan).is_none());
    }
}
