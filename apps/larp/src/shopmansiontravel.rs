//! Test-only paired stair route. Keep inactive until the new DLL passes
//! its own camera survey and all live identities are checked again.
pub type Point = [f32; 3];
pub const ENTRY: Point = [-4247.1, 5563.35, 118.05];
const LEFT: Point = [-4247.1, 5555.15, 122.05];
const NEAR: Point = [-4245.5, 5555.15, 122.05];
const FAR: Point = [-4245.5, 5563.35, 122.05];
const RIGHT: Point = [-4243.9, 5563.35, 122.05];
const TOP: Point = [-4243.9, 5555.15, 126.05];

// Arrival is a single placement on a confirmed contact. Every point below
// is a required stop, including the short lateral turns at each end.
pub const LEGS: [(&str, u64, Point); 10] = [
    ("westup", 44, LEFT),
    ("near", 59, NEAR),
    ("across", 65, FAR),
    ("east", 79, RIGHT),
    ("eastup", 85, TOP),
    ("eastdown", 100, RIGHT),
    ("far", 115, FAR),
    ("back", 121, NEAR),
    ("west", 135, LEFT),
    ("westdown", 141, ENTRY),
];

pub fn route() -> String {
    LEGS.iter()
        .map(|(name, t, [x, y, z])| format!("{name}:{x},{y},{z}@w{t}"))
        .collect::<Vec<_>>()
        .join("|")
}

// The native task coasts past its XY target: 0.51–0.57 m after a turn
// in 024901-220 and 0.57–0.58 m after a ramp in 044844-620. Aim short
// along the actual approach. Authorize and judge the original stop.
pub fn aim(from: Point, to: Point) -> Point {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let scale = 0.54 / dx.hypot(dy).max(0.54);
    [to[0] - scale * dx, to[1] - scale * dy, to[2]]
}

fn dist(a: Point, b: Point) -> f32 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

// Give the native deceleration room on the open side of a landing only.
// The inside edge must still leave the pedestrian clear of the side guard.
fn at_turn(y: f32, stop: f32) -> bool {
    if stop == NEAR[1] {
        (5554.45..=5555.45).contains(&y)
    } else {
        (5563.05..=5564.05).contains(&y)
    }
}

#[derive(Default)]
pub struct Travel {
    sent: usize,
    rest: Option<(u64, Point)>,
    last: Option<(u64, Point)>,
    furthest: f32,
    samples: [u32; 2],
    failed: bool,
}

impl Travel {
    fn path(&self) -> (Point, Point) {
        let point = |i: usize| if i == 0 { ENTRY } else { LEGS[i - 1].2 };
        (point(self.sent.saturating_sub(1)), point(self.sent))
    }

    // Once rejected, a late arrival or a later task cannot restart the route.
    pub fn observe(&mut self, t: u64, p: Point) -> bool {
        if self.failed {
            return false;
        }
        let (a, b) = self.path();
        let [x, y, z] = p;
        let rise = a[2] != b[2];
        let axis = usize::from(a[0] == b[0]);
        let length = (b[axis] - a[axis]).abs();
        let progress = (p[axis] - a[axis]) * (b[axis] - a[axis]).signum();
        let h = if rise {
            a[2].min(b[2]) - 0.03 + ((5562.33689 - y) * 4. / 5.98689).clamp(0., 4.)
        } else {
            b[2] - 0.03
        };
        let aisle = axis == 1 && b[0] == NEAR[0];
        let outside = self
            .last
            .map_or(!(39_000..=39_500).contains(&t), |(prev, q)| {
                let dt = t.saturating_sub(prev);
                let d = dist(p, q);
                t < prev || dt > 500 || d > 0.85 || d > 0.0057 * dt as f32
            });
        if !p.into_iter().all(f32::is_finite)
            || outside
            || t >= 160_000
            || LEGS.get(self.sent).is_some_and(|leg| t / 1000 > leg.1)
            || (z - h).abs() > 0.35
            || !(5554.45..=5564.05).contains(&y)
            || ((axis == 0 || self.sent == 0) && !at_turn(y, b[1]))
            || (axis == 1 && (x - b[0]).abs() > if aisle { 0.12 } else { 0.30 })
            || (axis == 0 && (progress < -0.30 || progress > length + 0.30))
            || (self.sent > 0 && self.furthest - progress > 0.40)
        {
            self.failed = true;
            return false;
        }
        if rise && self.last.is_some_and(|v| v.0 < t) {
            // Require actual vertical travel in each half, excluding
            // the flat ends and the middle joint.
            let dz = z - a[2].min(b[2]);
            if (0.35..2.).contains(&dz) {
                self.samples[0] += 1;
            } else if (2.0..3.65).contains(&dz) {
                self.samples[1] += 1;
            }
        }
        self.last = Some((t, p));
        self.furthest = self.furthest.max(progress);
        let dx = if b[0] == NEAR[0] { 0.12 } else { 0.30 };
        if dist(p, b) > 0.70
            || (x - b[0]).abs() > dx
            || !at_turn(y, b[1])
            || (z - b[2]).abs() > 0.20
            || (rise && self.samples.iter().any(|n| *n < 2))
        {
            self.rest = None;
        } else if self.rest.is_none_or(|(_, q)| dist(p, q) > 0.15) {
            self.rest = Some((t, p));
        }
        true
    }

    fn settled(&self, t: u64) -> bool {
        !self.failed
            && self.last.is_some_and(|v| v.0 == t)
            && self.rest.is_some_and(|v| t >= v.0 + 1500)
    }

    pub fn permit(&mut self, name: &str, to: Point, t: u64) -> bool {
        if !self.settled(t)
            || !LEGS
                .get(self.sent)
                .is_some_and(|&(label, time, goal)| name == label && t / 1000 == time && to == goal)
        {
            self.failed = true;
            return false;
        }
        self.sent += 1;
        // A valid stop may be up to 70 cm beyond the nominal end in Y.
        // Start each reversal at the measured location, not a nominal zero.
        let (a, b) = self.path();
        let axis = usize::from(a[0] == b[0]);
        self.furthest = self.last.unwrap().1[axis] - a[axis];
        self.furthest *= (b[axis] - a[axis]).signum();
        self.samples = [0; 2];
        self.rest = None;
        true
    }

    pub fn complete(&self, t: u64) -> bool {
        self.sent == LEGS.len() && t >= 156_000 && self.settled(t)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn must_stop_at_each_corner_and_return_by_both_ramps() {
        let mut tr = Travel::default();
        let mut start = ENTRY;
        let mut tick = 39000;
        let mut since = tick;
        for &(name, time, goal) in &LEGS {
            while tick <= time * 1000 {
                let f = ((tick - since) as f32 / 2500.).min(1.0);
                let mut p = std::array::from_fn(|i| start[i] + f * (tr.path().1[i] - start[i]));
                if tr.path().1[2] != start[2] {
                    p[2] = start[2].min(tr.path().1[2]) - 0.03
                        + ((5562.33689 - p[1]) * 4. / 5.98689).clamp(0., 4.);
                }
                assert!(tr.observe(tick, p), "{name} at {tick} {p:?}");
                tick += 100;
            }
            assert!(!tr.complete(tick - 100));
            assert!(tr.permit(name, goal, tick - 100), "{name}");
            start = tr.path().0;
            since = tick - 100;
        }
        while tick <= 156000 {
            let f = ((tick - since) as f32 / 4000.).min(1.);
            let y = LEFT[1] + f * (ENTRY[1] - LEFT[1]);
            let z = 118.02 + ((5562.33689 - y) * 4. / 5.98689).clamp(0., 4.);
            assert!(tr.observe(tick, [ENTRY[0], y, z]));
            tick += 100;
        }
        assert!(tr.complete(156000));
        assert_eq!(route().split('|').count(), 10);
    }

    #[test]
    fn failed_turn_and_wrong_order_latch() {
        let mut tr = Travel {
            sent: 3,
            last: Some((65_900, NEAR)),
            ..Default::default()
        };
        assert!(!tr.observe(66000, [NEAR[0] + 0.13, 5555.25, 122.02]));
        assert!(!tr.observe(66100, NEAR));
        let mut tr = Travel::default();
        for t in (39000..=44000).step_by(100) {
            assert!(tr.observe(t, ENTRY));
        }
        assert!(!tr.permit("near", NEAR, 44000));
        assert!(!tr.permit("westup", LEFT, 44000));
    }

    fn waiting() -> Travel {
        let mut tr = Travel::default();
        for t in (39_000..=44_000).step_by(200) {
            assert!(tr.observe(t, [ENTRY[0], 5563.11, 118.02]));
        }
        tr
    }

    #[test]
    fn native_coasting_reaches_both_stairs_and_all_four_turns() {
        let mut tr = waiting();
        let mut from = [ENTRY[0], 5563.11, 118.02];
        // Simulate the measured range of overshoot after ramps and turns.
        let coast = [0.58, 0.57, 0.54, 0.57, 0.58, 0.57, 0.51, 0.58, 0.51, 0.57];
        for (i, &(name, at, to)) in LEGS.iter().enumerate() {
            let mut t = at * 1000;
            assert!(tr.permit(name, to, t), "{name}");
            let target = aim(from, to);
            let d = (to[0] - from[0]).hypot(to[1] - from[1]);
            let mut stop = target;
            for j in 0..2 {
                stop[j] += coast[i] * (to[j] - from[j]) / d;
            }
            assert_eq!(target[2], to[2]);
            stop[2] -= 0.03;
            let end = LEGS.get(i + 1).map_or(156_000, |leg| leg.1 * 1000);
            let duration = if d < 2. { 3200. } else { 8800. };
            let mut n = 0;
            while t < end {
                // Consecutive log samples are not evenly spaced.
                t = end.min(t + [170, 224, 265, 192][n % 4]);
                n += 1;
                let f = ((t - at * 1000) as f32 / duration).min(1.);
                let mut p: Point = std::array::from_fn(|j| from[j] + f * (stop[j] - from[j]));
                if (from[2] - stop[2]).abs() > 2. {
                    let upper = from[2].max(stop[2]);
                    p[2] = upper - ((p[1] - 5556.35) / 5.98689).clamp(0., 1.) * 4.;
                }
                assert!(tr.observe(t, p), "{name} {t} {p:?}");
            }
            assert!(tr.settled(end));
            from = stop;
        }
        assert!(tr.complete(156_000));
        assert!(!tr.complete(156_001));
    }

    #[test]
    fn measured_open_side_stops_do_not_trigger_a_false_reversal() {
        for (sent, stop, next, goal, at) in [
            (1, [LEFT[0], 5554.57, 122.02], "near", NEAR, 59_000),
            (5, [TOP[0], 5554.57, 126.02], "eastdown", RIGHT, 100_000),
            (6, [RIGHT[0], 5563.92, 122.02], "far", FAR, 115_000),
            (10, [ENTRY[0], 5563.92, 118.02], "", ENTRY, 156_000),
        ] {
            let mut tr = Travel {
                sent,
                samples: [6, 7],
                last: Some((at - 2200, stop)),
                ..Default::default()
            };
            for t in (at - 2000..=at).step_by(200) {
                assert!(tr.observe(t, stop));
            }
            if sent == 10 {
                assert!(tr.complete(at));
            } else {
                assert!(tr.permit(next, goal, at));
                assert!(tr.observe(at + 120, stop));
            }
        }
        assert!(!at_turn(5555.55, NEAR[1]));
        assert!(!at_turn(5562.98, FAR[1]));
    }

    #[test]
    fn missed_clock_or_wrong_task_cannot_be_retried() {
        assert!(!Travel::default().observe(39_501, ENTRY));
        for t in [43_999, 44_501] {
            let mut tr = waiting();
            assert!(!tr.observe(t, ENTRY));
            assert!(!tr.observe(44_200, ENTRY));
        }
        let mut tr = waiting();
        assert!(!tr.permit("westup", LEFT, 44_001)); // no same-frame observation
        assert!(!tr.permit("westup", LEFT, 44_000));
        let mut tr = waiting();
        assert!(!tr.permit("westup", aim(ENTRY, LEFT), 44_000));
        let mut tr = waiting();
        for t in [44_250, 44_500, 44_750] {
            assert!(tr.observe(t, [ENTRY[0], 5563.11, 118.02]));
        }
        assert!(!tr.observe(45_000, [ENTRY[0], 5563.11, 118.02]));
        assert!(!tr.permit("westup", LEFT, 45_000));
    }

    #[test]
    fn jumps_reversals_falls_and_unsettled_turns_stop_the_next_leg() {
        for bad in [
            [ENTRY[0], 5562.10, 118.02], // jump
            [ENTRY[0], 5563.11, 117.61], // fall
            [ENTRY[0], 5563.11, f32::NAN],
            [ENTRY[0] + 0.31, 5563.11, 118.02],
        ] {
            let mut tr = waiting();
            assert!(tr.permit("westup", LEFT, 44_000));
            assert!(!tr.observe(44_200, bad));
            assert!(!tr.observe(44_300, ENTRY));
        }
        let mut tr = waiting();
        assert!(tr.permit("westup", LEFT, 44_000));
        assert!(tr.observe(44_200, [ENTRY[0], 5562.60, 118.02]));
        assert!(!tr.observe(44_400, [ENTRY[0], 5563.11, 118.02]));
        let mut tr = Travel {
            sent: 2,
            last: Some((63_000, NEAR)),
            ..Default::default()
        };
        for t in (63_200..=64_800).step_by(200) {
            assert!(tr.observe(t, NEAR));
        }
        assert!(tr.observe(65_000, [NEAR[0], NEAR[1] + 0.18, NEAR[2]]));
        assert!(!tr.permit("across", FAR, 65_000));
    }

    #[test]
    fn waiting_at_a_goal_cannot_replace_crossing_both_halves_of_the_incline() {
        for samples in [[0, 0], [6, 1], [1, 6]] {
            let mut tr = Travel {
                sent: 1,
                samples,
                last: Some((56_800, LEFT)),
                ..Default::default()
            };
            for t in (57_000..=59_000).step_by(200) {
                assert!(tr.observe(t, LEFT));
            }
            assert!(!tr.permit("near", NEAR, 59_000));
        }
    }

    #[test]
    fn duplicate_frames_cannot_add_samples_or_hide_a_position_change() {
        let p = [ENTRY[0], 5560.84, 119.02];
        let mut tr = Travel {
            sent: 1,
            last: Some((46_800, p)),
            ..Default::default()
        };
        for _ in 0..4 {
            assert!(tr.observe(47_000, p));
        }
        assert_eq!(tr.samples, [1, 0]);
        assert!(!tr.observe(47_000, [p[0], p[1] - 0.01, p[2]]));
        assert!(!tr.observe(47_100, p));
    }
}
