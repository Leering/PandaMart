//! The drive from the garage floor down to the ground of the plot. Without it
//! the floor ended 0.36 to 0.47 m over the ground in front of the doors
//! (HomeScout 20261222-091535-477), and no car got in.
use super::super::mansionplan::{Entrance, Plan, Rect};
use super::fabric::{self, Solid};
use super::sheet::{self, Stone};
use super::{Extra, ORIGIN, site, world};

/// A car climbs this much for each metre.
const STEEP: f32 = 1. / 6.;
/// Flatter than this it is so thin at its far end that grass grows through.
const GENTLE: f32 = 0.11;
/// How far its far end lies under the measured ground. The grid of a plot has
/// one height every 2 m.
const UNDER: f32 = 0.08;
/// The garage floor ends between these distances from the wall, clear of the
/// boards of the doors, and the slope begins there.
pub(super) const START: [f32; 2] = [0.75, 1.2];
/// A plot keeps this much free before the doors.
const CLEARED: f32 = 8.;
/// The slope runs this far past the garage on both sides, behind the kerbs.
pub(super) const ASIDE: f32 = 0.13;
/// Larger the veins of the stone are blotches.
const MOST: f32 = 7.5;
/// How far the ground before its end is cleared.
const APPROACH: f32 = 3.;
/// Between two points of a check, and how much higher the next may lie.
const PACE: f32 = 0.10;
const STEP: f32 = 0.05;

/// What the player is told where no slope reaches the ground.
pub(super) const TOO_DEEP: &str =
    "The ground before the garage lies too deep for a drive. Draw the house without its garage.";

/// The ground in front of the garage.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Drive {
    /// Nobody measured it, as on the test field, or there is no garage.
    #[default]
    Unknown,
    TooDeep,
    Down(Slope),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Slope {
    /// Metres down for each metre out.
    pub fall: f32,
    /// From here on it lies under the ground, in metres from the wall.
    pub reach: f32,
    /// Leaves of stone beside each other.
    pub leaves: usize,
}

/// Whether a car gets into the garage of this house. The same reason stops
/// the house itself.
pub(super) fn check(plans: &[Plan], site: &site::Site) -> Result<(), &'static str> {
    let garage = plans.first().is_some_and(|p| !p.garage.bays.is_empty());
    match site.drive {
        Drive::TooDeep if garage => Err(TOO_DEEP),
        _ => Ok(()),
    }
}

/// Scale of `n` leaves of stone beside each other over `wide` metres.
fn scale(n: usize, wide: f32) -> f32 {
    let more = (n - 1) as f32;
    let strip = more * Stone::Pale.strip();
    (wide + more * sheet::LAP) / (n as f32 * Stone::Pale.size()[0] - strip)
}

/// The slope from a garage to the ground, each a near and a far corner in the
/// drawing. `drive` lies before the doors. `ground` is the height there over
/// the floor of the house, or None where it was not measured.
pub(in super::super) fn fit(
    garage: [[f32; 2]; 2],
    drive: [[f32; 2]; 2],
    ground: impl Fn([f32; 2]) -> Option<f32>,
) -> Option<Slope> {
    let away = |i: usize| (drive[0][i] + drive[1][i] - garage[0][i] - garage[1][i]) * 0.5;
    let i = usize::from(away(1).abs() > away(0).abs());
    let sign = away(i).signum();
    let wall = if sign > 0. {
        garage[1][i]
    } else {
        garage[0][i]
    };
    let sides = [garage[0][1 - i] - ASIDE, garage[1][1 - i] + ASIDE];
    let wide = sides[1] - sides[0];
    let points = wide.ceil() as usize;
    let lowest = |d: f32| {
        let heights = (0..=points).map(|n| {
            let mut at = [0.; 2];
            at[1 - i] = sides[0] + wide * n as f32 / points as f32;
            at[i] = wall + sign * d;
            ground(at)
        });
        heights.reduce(|a, b| Some(a?.min(b?))).flatten()
    };
    let leaves = (1..=4).find(|&n| scale(n, wide) <= MOST)?;
    let long = scale(leaves, wide) * Stone::Pale.size()[1] * 0.95;
    // Under the ground from the end of the cleared ground on.
    let mut fall = GENTLE;
    let mut d = CLEARED.min(START[1] + long);
    while d <= START[1] + long {
        match lowest(d) {
            Some(z) => fall = fall.max((UNDER - z) / (d - START[1])),
            // Farther out it only has to stay out of sight.
            None if d > CLEARED + 1. => {}
            None => return None,
        }
        d += 0.5;
    }
    if fall > STEEP {
        return None;
    }
    let under = |d: f32| lowest(d).is_some_and(|z| z - UNDER * 0.5 >= -fall * (d - START[1]));
    let mut reach = CLEARED;
    while reach > START[1] + 0.5 && under(reach - 0.25) {
        reach -= 0.25;
    }
    Some(Slope {
        fall,
        reach,
        leaves,
    })
}

/// A slope as it was built.
#[derive(Clone, Debug)]
pub(super) struct Track {
    /// 0 if the wall with the doors runs along X.
    along: usize,
    wall: f32,
    out: f32,
    /// Where it begins and ends, in metres from the wall.
    from: f32,
    reach: f32,
    fall: f32,
    /// Height of the garage floor.
    top: f32,
    /// How far it goes along the wall.
    sides: [f32; 2],
    /// Middle of each door.
    bays: Vec<f32>,
}

/// The lines a survey looks along to every door: its middle and where the
/// wheels of a car run.
const TRACKS: [f32; 3] = [0., -0.8, 0.8];

/// A look down before a door.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rut {
    pub bay: usize,
    /// Which of the lines to that door.
    track: usize,
    pub at: [f32; 2],
    /// Height of the drive one sees there, None on the ground.
    top: Option<f32>,
}

impl Rut {
    /// Its place in the drawing and the height of the drive there.
    #[cfg(test)]
    pub fn seen(&self) -> ([f32; 2], Option<f32>) {
        (self.at, self.top)
    }

    pub fn world(&self) -> [[f32; 3]; 2] {
        let [x, y] = self.at;
        [0.35, -3.].map(|z| world([x, y, z]))
    }
}

impl Track {
    /// `wall` is the line of the doors, which looks along X or Y by `out`.
    pub fn new(plan: &Plan, along: usize, wall: f32, out: f32, s: &Slope, sides: [f32; 2]) -> Self {
        let bays = plan.doors.iter().filter_map(|d| match d.entrance {
            Entrance::Vehicle(_) => Some(d.span.center()[along]),
            _ => None,
        });
        Self {
            along,
            wall,
            out,
            from: START[0],
            reach: s.reach,
            fall: s.fall,
            top: 0.,
            sides,
            bays: bays.collect(),
        }
    }

    /// It begins at the edge of the floor, whose stone lies at `top`.
    pub fn begin(&mut self, from: f32, top: f32) {
        (self.from, self.top) = (from, top);
    }

    fn at(&self, along: f32, d: f32) -> [f32; 2] {
        let mut p = [along; 2];
        p[1 - self.along] = self.wall + self.out * d;
        p
    }

    /// Height of its stone, and of the floor before it.
    pub fn height(&self, d: f32) -> f32 {
        self.top - self.fall * (d - self.from).max(0.)
    }

    /// The stone, the sheets under it which carry, and the kerbs, which start
    /// at the distances `kerbs` from the wall.
    pub fn pieces(&self, leaves: usize, sheet: Stone, kerbs: [f32; 2]) -> Vec<Extra> {
        let yaw = self.outward();
        let lean = self.fall.atan().to_degrees();
        let (sin, cos) = self.fall.atan().sin_cos();
        // A point of the slope, `far` along it and `deep` under its face.
        let point = |along: f32, far: f32, deep: f32| {
            let [x, y] = self.at(along, self.from + cos * far - sin * deep);
            [x, y, self.top - sin * far - cos * deep]
        };
        let wide = self.sides[1] - self.sides[0];
        let mut out = Vec::new();
        let k = scale(leaves, wide);
        let [broad, long] = Stone::Pale.size().map(|v| v * k);
        // The dark edge of each leaf lies under the next one. It looks this
        // way along the wall, and so do the faces of the kerbs.
        let dark = if self.along == 0 { self.out } else { -self.out };
        for i in 0..leaves {
            let along = if leaves == 1 {
                (self.sides[0] + self.sides[1]) * 0.5
            } else {
                self.sides[0] + broad * 0.5 + (wide - broad) * i as f32 / (leaves - 1) as f32
            };
            let last = if dark > 0. { leaves - 1 - i } else { i };
            let at = point(along, long * 0.5, last as f32 * sheet::LAYER);
            let p = sheet::visual(Stone::Pale.model(), at, [0., -90. - lean, yaw + 180.], k);
            out.push(sheet::pinned(p, Stone::Pale.front(), at));
        }
        // It carries, so it lies a hair under the stone. As many sheets as
        // leaves are shorter than these, whose far end `fit` keeps under the
        // ground.
        let broad = (wide - 0.02 + (leaves - 1) as f32 * sheet::LAP) / leaves as f32;
        let k = broad / sheet.size()[0];
        for i in 0..leaves {
            let along = self.sides[0] + 0.01 + broad * 0.5 + (broad - sheet::LAP) * i as f32;
            let deep = sheet::LAYER * (leaves + i) as f32 + 0.001;
            let at = point(along, sheet.size()[1] * k * 0.5, deep);
            let mut p = sheet::visual(sheet.model(), at, [-lean, 0., yaw - 90.], k);
            p.collision = true;
            out.push(sheet::pinned(p, sheet.front(), at));
        }
        // A kerb on each side closes the wedge under it.
        for (i, begin) in kerbs.into_iter().enumerate() {
            let k = (self.reach - begin + 0.4) / (cos * Stone::Pale.size()[1]);
            let [[back, ..], [front, ..]] = Stone::Pale.bounds();
            let outer = if (i == 1) == (dark > 0.) { front } else { back };
            let x = self.sides[i] + [-1., 1.][i] * 0.024;
            let [x, y] = self.at(x, begin);
            let z = self.top - self.fall * (begin - self.from) + 0.03;
            let at = [x, y, z];
            let p = sheet::visual(Stone::Pale.model(), at, [-90. - lean, 0., yaw - 90.], k);
            out.push(sheet::pinned(p, [outer, 0., 0.], at));
        }
        out
    }

    /// The same as parts: the slope, and a wedge on each side of it which goes
    /// down into the ground. They are only seen. The file of a model has no
    /// place for a tilted box, so the sheets which carry a car stay objects.
    pub fn parts(&self, leaves: usize, kerbs: [f32; 2]) -> Vec<Solid> {
        /// Thickness of the slope.
        const DEEP: f32 = 0.12;
        /// Breadth of a kerb, whose outer face is that of its leaf.
        const KERB: f32 = 0.05;
        let k = scale(leaves, self.sides[1] - self.sides[0]);
        let (sin, cos) = self.fall.atan().sin_cos();
        // Its own X runs along the wall and its own Y down the slope.
        let mut across = [0.; 3];
        across[self.along] = 1.;
        let mut down = [0., 0., -sin];
        down[1 - self.along] = self.out * cos;
        let mut up = [0., 0., cos];
        up[1 - self.along] = self.out * sin;
        // Right-handed for a slope towards +Y, and turned round otherwise.
        let hand = across[0] * (down[1] * up[2] - down[2] * up[1])
            - across[1] * (down[0] * up[2] - down[2] * up[0]);
        if hand < 0. {
            across[self.along] = -1.;
        }
        let part = |sides: [f32; 2], from: f32, lift: f32, deep: f32| {
            let long = (self.reach - from) / cos + 0.4;
            let begin = self.top - self.fall * (from - self.from).max(0.) + lift;
            let [x, y] = self.at((sides[0] + sides[1]) * 0.5, from);
            let half = [(sides[1] - sides[0]) * 0.5, long * 0.5, deep * 0.5];
            Solid {
                middle: std::array::from_fn(|i| {
                    [x, y, begin][i] + down[i] * half[1] - up[i] * half[2]
                }),
                half,
                axes: [across, down, up],
                skins: [Some(fabric::skin(Stone::Pale, k, false)); 6],
                stops: false,
                drawn: true,
                floor: 0,
            }
        };
        let mut out = vec![part(self.sides, self.from, 0., DEEP)];
        for (i, begin) in kerbs.into_iter().enumerate() {
            let face = self.sides[i] + [-0.024, 0.024][i];
            let inner = face + [KERB, -KERB][i];
            let sides = [face.min(inner), face.max(inner)];
            // As high as a leaf of this scale is broad.
            let deep = (self.reach - begin + 0.4) / cos / Stone::Pale.size()[1];
            let deep = deep * Stone::Pale.size()[0];
            out.push(part(sides, begin, 0.03, deep));
        }
        out
    }

    /// Direction out of the garage as a heading.
    fn outward(&self) -> f32 {
        let yaw = [90., 0.][self.along];
        if self.out > 0. { yaw } else { yaw + 180. }
    }

    /// The space under the floor in front of the doors, which the slope and
    /// its kerbs close on all sides.
    pub fn closed(&self) -> [[f32; 3]; 2] {
        let a = self.at(self.sides[0], 0.2);
        let b = self.at(self.sides[1], self.from);
        [
            [a[0].min(b[0]), a[1].min(b[1]), -4.],
            [a[0].max(b[0]), a[1].max(b[1]), -0.03],
        ]
    }

    /// What it covers on the ground.
    pub fn area(&self) -> Rect {
        self.ahead(0.)
    }

    /// What has to stay free of plants: the slope and the ground a car comes
    /// from. Bushes stood over its end in the pictures of HomeScout
    /// 20261222-141748-655.
    pub fn cleared(&self) -> Rect {
        self.ahead(APPROACH)
    }

    fn ahead(&self, more: f32) -> Rect {
        let a = self.at(self.sides[0], 0.);
        let b = self.at(self.sides[1], self.reach + more);
        Rect::between(
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        )
    }

    /// Looks down along the way to every door, from the ground into the garage.
    pub fn ruts(&self) -> Vec<Rut> {
        let n = ((self.reach + 2.5) / PACE) as usize;
        let mut out = Vec::new();
        for (bay, &along) in self.bays.iter().enumerate() {
            for (track, aside) in TRACKS.iter().enumerate() {
                out.extend((0..n).map(|i| {
                    let d = self.reach + 1.5 - i as f32 * PACE;
                    Rut {
                        bay,
                        track,
                        at: self.at(along + aside, d),
                        top: (d < self.reach).then(|| self.height(d)),
                    }
                }));
            }
        }
        out
    }

    /// What the looks down before one door found, in the order of `ruts`.
    /// None means that nothing was hit.
    pub fn passed(&self, found: &[(Rut, Option<[f32; 3]>)]) -> Passed {
        let mut out = Passed::default();
        let mut last: Option<f32> = None;
        let mut track = None;
        for (rut, hit) in found {
            // Every line begins on the ground again.
            if track.replace(rut.track) != Some(rut.track) {
                last = None;
            }
            let Some(z) = hit.map(|h| h[2] - ORIGIN[2]) else {
                out.open += 1;
                continue;
            };
            out.points += 1;
            if let Some(b) = last
                && (z - b).abs() > out.step
            {
                out.step = (z - b).abs();
                out.place = [rut.at[0], rut.at[1], b, z];
            }
            last = Some(z);
            // The ground may lie over its thin end.
            if let Some(top) = rut.top.filter(|t| z < t + 0.02) {
                out.sink = out.sink.max(top - z);
            }
        }
        out
    }
}

/// How a car gets over the drive to one door.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Passed {
    points: usize,
    /// Places without anything to drive on.
    open: usize,
    /// Greatest change of height from one point to the next.
    step: f32,
    /// Where that was in the drawing, and the heights before and after it on
    /// the way in.
    place: [f32; 4],
    /// How far under the stone one sees it carries at the most.
    sink: f32,
}

impl Passed {
    pub fn good(&self) -> bool {
        self.open == 0 && self.points > 20 && self.step <= STEP && self.sink <= STEP
    }

    /// Where the greatest step is.
    pub fn at(&self) -> [f32; 2] {
        [self.place[0], self.place[1]]
    }

    pub fn line(&self) -> String {
        let [x, y, from, to] = self.place;
        format!(
            "{} points {PACE:.2} m apart on 3 lines, {} open, largest step {:.3} m at [{x:.2}, {y:.2}] from {from:.2} to {to:.2} m, carries {:.3} m under its stone",
            self.points, self.open, self.step, self.sink
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GARAGE: [[f32; 2]; 2] = [[17., -3.], [25., 7.]];
    const BEFORE: [[f32; 2]; 2] = [[17., -11.], [25., -3.]];

    #[test]
    fn a_slope_reaches_the_ground_or_there_is_none() {
        let even = |z: f32| fit(GARAGE, BEFORE, move |_| Some(z));
        // 0.48 m down at Watson Bay. The gentlest one does.
        let s = even(-0.48).unwrap();
        assert_eq!((s.fall, s.leaves), (GENTLE, 1));
        assert!((s.reach - 1.2 - 0.52 / GENTLE).abs() < 0.26, "{s:?}");
        // In 6.8 m of cleared ground it comes down 1.13 m at the most.
        let s = even(-1.0).unwrap();
        assert!((s.fall - 1.08 / 6.8).abs() < 0.001, "{s:?}");
        assert!(even(-1.1).is_none());
        // One side lies deeper than the other.
        let side = |deep: f32| {
            fit(GARAGE, BEFORE, move |[x, _]| {
                Some(if x > 24. { deep } else { -0.3 })
            })
        };
        assert!(side(-1.0).is_some() && side(-1.2).is_none());
        assert!(fit(GARAGE, BEFORE, |_| None).is_none());
        // Ground that falls away behind the cleared part would show its end.
        let edge = |[_, y]: [f32; 2]| Some(if y < -12. { -4. } else { -0.4 });
        assert!(fit(GARAGE, BEFORE, edge).is_none());
        // Twelve metres take two leaves.
        let s = fit([[0., 0.], [12., 10.]], [[0., 10.], [12., 18.]], |_| {
            Some(-0.3)
        })
        .unwrap();
        assert_eq!(s.leaves, 2);
    }

    #[test]
    fn the_steps_on_the_way_into_a_garage_are_measured() {
        let track = Track {
            along: 0,
            wall: 0.,
            out: -1.,
            from: 1.,
            reach: 5.,
            fall: 0.12,
            top: 0.,
            sides: [0., 8.],
            bays: vec![2., 6.],
        };
        let ruts = track.ruts();
        // From 6.5 m before the door to 1 m behind it, on three lines.
        assert_eq!(ruts.iter().filter(|r| r.bay == 0).count(), 3 * 75);
        let run = |down: f32| {
            let hit = |r: &Rut| {
                let top = r.top.unwrap_or(-9.).max(-0.45);
                [
                    0.,
                    0.,
                    ORIGIN[2] + if r.top.is_none() { -0.45 } else { top - down },
                ]
            };
            let found: Vec<_> = ruts
                .iter()
                .filter(|r| r.bay == 0)
                .map(|r| (*r, Some(hit(r))))
                .collect();
            track.passed(&found)
        };
        assert!(run(0.01).good(), "{:?}", run(0.01));
        assert!(!run(0.06).good(), "{:?}", run(0.06));
        // Without the drive a car stands before the edge of the floor.
        let edge: Vec<_> = ruts[..75]
            .iter()
            .map(|r| {
                let z = if r.at[1] > -1. { 0. } else { -0.45 };
                (Rut { top: None, ..*r }, Some([0., 0., ORIGIN[2] + z]))
            })
            .collect();
        assert!((track.passed(&edge).step - 0.45).abs() < 0.001);
        // A stone in the way of one wheel is found, and where it lies.
        let stone = ruts
            .iter()
            .rposition(|r| r.bay == 0 && r.top.is_none())
            .unwrap();
        let found: Vec<_> = ruts
            .iter()
            .enumerate()
            .filter(|(_, r)| r.bay == 0)
            .map(|(i, r)| {
                let up = if i == stone { 0.175 } else { 0. };
                let z = r.top.unwrap_or(track.height(track.reach)) + up;
                (*r, Some([0., 0., ORIGIN[2] + z]))
            })
            .collect();
        let passed = track.passed(&found);
        assert!(!passed.good() && passed.step > 0.17, "{passed:?}");
        assert_eq!(passed.at(), ruts[stone].at);
        assert!(!track.passed(&edge).good());
    }
}
