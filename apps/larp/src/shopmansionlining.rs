//! Upright decorative facing for intact interior room edges. The caller
//! disables collision and ground snapping. The partitions remain load-bearing.
use super::{Axis, Plan, Rect, Span};

pub const MODEL: &str = super::finish::MODEL;
pub const SCALE: f32 = 1.22;
const WIDTH: f32 = 1.51709 * SCALE;
const LAP: f32 = 0.010;
// HomeScout 20261219-211546-658. The loaded mesh extends another 8.24 mm
// past the visible edge on local -Y. Keep the ends inside the corner.
const END: f32 = 0.014;
const LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    pub at: [f32; 3],
    pub heading: f32,
}

fn band(w: Span, a: f32, b: f32) -> Rect {
    match w.axis {
        Axis::X => Rect::between([w.low, w.at + a], [w.high, w.at + b]),
        Axis::Y => Rect::between([w.at + a, w.low], [w.at + b, w.high]),
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

/// Leave door-bearing edges bare, including openings cut by a neighbour.
/// Adjacent rooms can share one continuous finish on the same side of a
/// wall. Opposite faces of a solid divider are two independent runs.
pub fn build(plan: &Plan) -> Option<Vec<Panel>> {
    let valid = |s: Span| {
        s.low < s.high
            && [s.low, s.high, s.at]
                .into_iter()
                .all(|v| (-256.0..=256.).contains(&v))
    };
    if plan.rooms.len() > 16 || plan.doors.iter().any(|d| !valid(d.span)) {
        return None;
    }
    let mut clear: Vec<_> = plan.doors.iter().map(|d| band(d.span, -0.6, 0.6)).collect();
    clear.extend([plan.garage.floor, plan.garage.driveway]);
    let mut edges = Vec::new();
    for room in &plan.rooms {
        let r = room.floor;
        for s in r.edges() {
            if !valid(s) {
                return None;
            }
            let positive = s.at == r.min[usize::from(s.axis == Axis::X)];
            let area = band(s, 0., if positive { 0.15 } else { -0.15 });
            if plan
                .walls
                .iter()
                .any(|w| w.collinear(s) && w.low <= s.low && w.high >= s.high)
                && !clear.iter().any(|&p| overlaps(p, area))
            {
                edges.push((s, positive));
            }
        }
    }
    edges.sort_by(|(a, p), (b, q)| {
        (a.axis, p)
            .cmp(&(b.axis, q))
            .then_with(|| a.at.total_cmp(&b.at))
            .then_with(|| a.low.total_cmp(&b.low))
    });
    let mut runs: Vec<(Span, bool)> = Vec::new();
    for (s, positive) in edges {
        if let Some((prev, side)) = runs.last_mut()
            && *side == positive
            && prev.collinear(s)
            && s.low <= prev.high
        {
            prev.high = prev.high.max(s.high);
        } else {
            runs.push((s, positive));
        }
    }

    let mut panels = Vec::new();
    for (s, positive) in runs {
        let length = s.high - s.low - 2. * END;
        let count = ((length - LAP) / (WIDTH - LAP)).ceil() as usize;
        // Decorative work is optional. Never leave a half-finished run.
        if length < WIDTH || panels.len() + count > LIMIT {
            continue;
        }
        let (normal, heading) = match (s.axis, positive) {
            (Axis::X, true) => ([0., 1.], 90.),
            (Axis::X, false) => ([0., -1.], 270.),
            (Axis::Y, true) => ([1., 0.], 0.),
            (Axis::Y, false) => ([-1., 0.], 180.),
        };
        let step = (length - WIDTH) / (count - 1).max(1) as f32;
        for i in 0..count {
            let along = s.low + END + WIDTH * 0.5 + i as f32 * step;
            let [x, y] = match s.axis {
                Axis::X => [along, s.at],
                Axis::Y => [s.at, along],
            };
            // Local +X is the polished face. Clear the widest staggered
            // partition (134.91 mm) and keep the loaded mesh within 150 mm.
            let out = 0.138 + (i % 2) as f32 * 0.002 - 0.021484 * SCALE;
            let offset = 0.157471 * SCALE;
            let [nx, ny] = normal;
            panels.push(Panel {
                at: [
                    x + nx * out + ny * offset,
                    y + ny * out - nx * offset,
                    1.68408 * SCALE - 0.003,
                ],
                heading,
            });
        }
    }
    Some(panels)
}

#[cfg(test)]
mod tests {
    use super::super::{
        Design, RoomDoor,
        edit::{Edge, Layout},
    };
    use super::*;

    fn add(layout: &mut Layout, a: [f32; 2], b: [f32; 2], door: Edge) {
        let mut r = Layout::from_design(&Design::default()).unwrap().rooms[layout.rooms.len()];
        r.room.floor = Rect::between(a, b);
        r.room.spec.door = RoomDoor::Single;
        r.door_edge = door;
        r.offset_m = 0.;
        layout.rooms.push(r);
    }

    fn xy(p: Panel, x: f32, y: f32) -> [f32; 2] {
        let (sin, cos) = p.heading.to_radians().sin_cos();
        [
            p.at[0] + SCALE * (x * cos - y * sin),
            p.at[1] + SCALE * (x * sin + y * cos),
        ]
    }

    fn check(plan: &Plan) -> Vec<Panel> {
        let panels = build(plan).unwrap();
        assert!(panels.len() <= LIMIT);
        for (i, &p) in panels.iter().enumerate() {
            assert!(!panels[..i].contains(&p));
            assert!((p.at[2] - 1.68408 * SCALE).abs() < 0.004);
            assert!((p.at[2] + 1.26611 * SCALE - 3.59424).abs() < 0.003);
            let loaded = Rect::between(
                xy(p, -0.015464218, -0.6093121),
                xy(p, 0.029526446, 0.916016),
            );
            for door in &plan.doors {
                assert!(
                    !overlaps(loaded, band(door.span, -0.6, 0.6)),
                    "{p:?} {door:?}"
                );
            }
            assert!(!overlaps(loaded, plan.garage.floor));
            assert!(!overlaps(loaded, plan.garage.driveway));
        }
        panels
    }

    // Recover the finished edge from both visible corners of the stone.
    fn run(panels: &[Panel], heading: f32, wall: f32, low: f32, high: f32) {
        let along = usize::from(heading == 0. || heading == 180.);
        let inward = if heading == 0. || heading == 90. {
            1.
        } else {
            -1.
        };
        let spans = panels
            .iter()
            .filter(|p| p.heading == heading)
            .map(|&p| Rect::between(xy(p, 0.021484, -0.601074), xy(p, 0.021484, 0.916016)));
        let mut end = low + END;
        let mut last = 0.;
        for s in spans {
            let face = (s.min[1 - along] - wall) * inward;
            assert!((0.1379..0.1401).contains(&face));
            assert!((face - last).abs() > 0.0019);
            assert!(s.min[along] >= low && s.min[along] <= end + 0.0001);
            end = s.max[along];
            last = face;
        }
        assert!((end - high + END).abs() < 0.0001);
    }

    #[test]
    fn adjoining_rooms_share_intact_runs_and_leave_both_door_walls_bare() {
        let mut layout = Layout::blank(28, 18, Design::default().garage);
        add(&mut layout, [-14., 0.], [-8., 4.], Edge::Right);
        add(&mut layout, [-8., 0.], [-4., 4.], Edge::Right);
        let plan = layout.plan().unwrap();
        let panels = check(&plan);
        assert_eq!(panels.len(), 15);
        run(&panels, 90., 0., -14., -4.);
        run(&panels, 270., 4., -14., -4.);
        run(&panels, 0., -14., 0., 4.);
        layout.rooms.reverse();
        assert_eq!(check(&layout.plan().unwrap()), panels);
    }

    #[test]
    fn solid_divider_has_two_inward_faces_and_no_duplicate_panels() {
        let mut layout = Layout::blank(28, 18, Design::default().garage);
        add(&mut layout, [-10., 3.], [-5., 8.], Edge::Rear);
        add(&mut layout, [-5., 3.], [2., 8.], Edge::Rear);
        let panels = check(&layout.plan().unwrap());
        let shared: Vec<_> = panels
            .into_iter()
            .filter(|p| (p.at[0] + 5.).abs() < 0.2 && p.heading != 90.)
            .collect();
        assert_eq!(shared.len(), 6);
        run(&shared, 0., -5., 3., 8.);
        run(&shared, 180., -5., 3., 8.);
    }

    #[test]
    fn blank_presets_and_large_drawings_keep_clearance_and_whole_runs() {
        for design in [Design::default(), Design::guest_wing()] {
            assert!(!check(&design.plan().unwrap()).is_empty());
        }
        let mut layout = Layout::blank(80, 80, Design::default().garage);
        assert!(check(&layout.plan().unwrap()).is_empty());
        add(&mut layout, [-30., 10.], [30., 70.], Edge::Rear);
        let mut plan = layout.plan().unwrap();
        let panels = check(&plan);
        // Only one whole 60 m side fits. A second would exceed the cap.
        assert_eq!(panels.len(), 33);
        run(&panels, 90., 10., -30., 30.);
        plan.doors[0].span.at = f32::NAN;
        assert!(build(&plan).is_none());
    }
}
