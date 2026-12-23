//! The first floor of a house as one object, for `PANDAMART_ONE_MODEL=floor`:
//! what it is, where it stands, what the rays have to meet, and the way of the
//! player over it. shopmodelbox.rs loads it, with the steps of the boxes.
//!
//! It is the ground floor of the made-up house of shopmodelsample.rs with a
//! ceiling of its own, on free ground beside the house of the survey. That
//! house has to stand anyway: its sheets are the materials.
//!
//! All places here are in the made-up house: X along its front from 0 to 12,
//! Y from its front to its garden from 0 to 8, Z from the top of its floor.

use super::draw::Model;
use super::mesh::{self, Look, Skin, Solid, Storey};
use super::stock::Fit;
use super::trial::{Scene, Spot};

pub(super) const NAME: &str = "pm_test_f";
/// Where the corner X 0, Y 0 lies in the drawing of the survey, with the top of
/// the floor. The ground there is 3.35 to 3.54 m high by the plot's survey, and
/// the floor comes to 4.10 m: its lower side is just over the ground.
pub(super) const CORNER: [f32; 3] = [14., -42., 2.37];
/// The lower side of the floor.
const UNDER: f32 = -0.5;
/// The ground may be this far below the lower side, and this far above.
const GROUND: [f32; 2] = [0.6, 0.3];

/// Stock things beside it: model, place and heading. The sheets hang on walls
/// of ours to compare them, and the lamp under our ceiling. The marble comes
/// first: shopmodelbox.rs asks for its record for ray tracing.
///
/// The stone panel has its zero point in its middle, 1.739 m above its lower
/// edge and 0.697 m from its side.
///
/// The last one is under the ground and only there to be loaded.
pub(super) const BESIDE: [(&str, [f32; 3], f32); 6] = [
    ("prop_am_bk04_marble_03a_1m186x3", [3.65, -0.002, 0.], 270.),
    (
        "prop_am_bk04_stonepanel_08a_1_186x3m",
        [7.197, -0.002, 1.739],
        270.,
    ),
    ("prop_am_bk04_wood_01a", [4.216, 3.4, 0.], 270.),
    ("prop_am_drywall_sheet_01a", [7., 6., 0.002], 0.),
    (
        "prop_am_light_chandelier_semiflush_14a",
        [7.4, 4.5, 3.155],
        0.,
    ),
    ("prop_am_blinds_roller_01a", [9., 4., -8.], 0.),
];
/// Three boxes on it, between the stock plaster sheet and the stair.
pub(super) const BOXES: [[f32; 3]; 3] = [[9.3, 4.1, 0.], [9.3, 5.5, 0.], [9.3, 6.9, 0.]];
/// Where the light of that lamp is.
pub(super) const LIGHT: [f32; 3] = [7.4, 4.5, 1.9];

/// A ray: what it is about, from, to, and where it has to end. With None it
/// must meet nothing.
pub(super) type Ray = (&'static str, [f32; 3], [f32; 3], Option<[f32; 3]>);

pub(super) const RAYS: [Ray; 8] = [
    ("floor", [2., 6., 1.5], [2., 6., -0.4], Some([2., 6., 0.])),
    ("ceiling", [2., 6., 1.], [2., 6., 4.], Some([2., 6., 3.2])),
    (
        "front wall",
        [11.2, -1.5, 1.2],
        [11.2, 1., 1.2],
        Some([11.2, 0., 1.2]),
    ),
    (
        "west wall",
        [-1.5, 1.5, 1.2],
        [1., 1.5, 1.2],
        Some([0., 1.5, 1.2]),
    ),
    ("front door", [5.6, -1.5, 1.], [5.6, 1.5, 1.], None),
    ("inner door", [3., 2.5, 1.], [5.5, 2.5, 1.], None),
    ("garden door", [5.5, 6., 1.], [5.5, 9.5, 1.], None),
    (
        "step",
        [11.1, 4.375, 3.],
        [11.1, 4.375, 1.],
        Some([11.1, 4.375, 1.75]),
    ),
];

/// The ground floor. Its pictures have their natural size, so that they can be
/// compared with the stock sheets.
fn solids() -> Vec<Solid> {
    let mut all = mesh::sample();
    all.retain(|s| s.floor == 0);
    let side = |look| {
        Some(Skin {
            look,
            k: 1.,
            turned: false,
        })
    };
    let edge = side(Look::Grey);
    let skins = [
        edge,
        edge,
        edge,
        edge,
        side(Look::Plaster),
        side(Look::Pale),
    ];
    // Around the hole over the stair, as in the whole house.
    for [x, y, u, v] in [
        [0., 0., 12., 2.75],
        [0., 6.75, 12., 8.],
        [0., 2.75, 10.5, 6.75],
        [11.7, 2.75, 12., 6.75],
    ] {
        all.push(Solid::between(0, [x, y, 3.2], [u, v, 3.5], skins));
    }
    for skin in all.iter_mut().flat_map(|s| s.skins.iter_mut().flatten()) {
        if *skin != Skin::BESIDE {
            skin.k = 1.;
        }
        // The hand rail.
        if skin.look == Look::Timber {
            skin.look = Look::Walnut;
        }
    }
    all
}

pub(super) fn storey() -> Result<Storey, String> {
    let house = mesh::build(&solids(), false)?;
    let one = <[Storey; 1]>::try_from(house.storeys);
    let [storey] = one.map_err(|s| format!("{} storeys", s.len()))?;
    Ok(storey)
}

/// From places in the made-up house to those in the world, and back.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    corner: [f32; 3],
    heading: f32,
    /// Its X and Y in the world.
    axes: [[f32; 2]; 2],
}

impl Frame {
    /// None while there is no house of the survey.
    pub(super) fn of(scene: &impl Scene) -> Option<Self> {
        let place = |x: f32, y: f32| {
            let [u, v, z] = CORNER;
            scene.place([u + x, v + y, z])
        };
        let Spot { at, heading } = place(0., 0.)?;
        let way = |p: Spot| [p.at[0] - at[0], p.at[1] - at[1]];
        Some(Self {
            corner: at,
            heading,
            axes: [way(place(1., 0.)?), way(place(0., 1.)?)],
        })
    }

    pub(super) fn world(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [i, j] = self.axes;
        [
            self.corner[0] + x * i[0] + y * j[0],
            self.corner[1] + x * i[1] + y * j[1],
            self.corner[2] + z,
        ]
    }

    pub(super) fn spot(&self, at: [f32; 3], turn: f32) -> Spot {
        Spot {
            at: self.world(at),
            heading: (self.heading + turn) % 360.,
        }
    }

    fn local(&self, at: [f32; 3]) -> [f32; 3] {
        let [x, y] = [at[0] - self.corner[0], at[1] - self.corner[1]];
        let [i, j] = self.axes.map(|a| x * a[0] + y * a[1]);
        [i, j, at[2] - self.corner[2]]
    }
}

/// Whether the ground under the floor is where the plot's survey has it.
pub(super) fn ground(scene: &impl Scene, frame: &Frame) -> Result<String, String> {
    let mut all = Vec::new();
    for y in [0.5, 4., 7.5] {
        for x in [0.5, 6., 11.5] {
            let ends = [3., -3.].map(|z| frame.world([x, y, z]));
            all.push(scene.ground(ends[0], ends[1]));
        }
    }
    let line = format!("nine rays down meet the ground at {all:.2?}");
    let under = frame.corner[2] + UNDER;
    let good = |z: &Option<f32>| z.is_some_and(|z| z > under - GROUND[0] && z < under + GROUND[1]);
    if all.iter().all(good) {
        Ok(line)
    } else {
        Err(format!(
            "{line}, and the lower side of the floor is at {under:.2}"
        ))
    }
}

/// The player's place is about this much above what they stand on (m): 4.20 on
/// the meadow at 3.18 in the run of 22 December, 20:11.
const STANDS: f32 = 1.02;
const START: [f32; 2] = [2.2, 1.5];
/// Behind the west wall. Its inner side is at X 0.3.
const BEHIND: [f32; 2] = [-2., 1.5];
/// In front of the inner door, and behind it. The door goes from Y 2 to 3, and
/// its wall from X 4 to 4.2.
const BEFORE: [f32; 2] = [2.2, 2.5];
const PASSED: [f32; 2] = [8., 2.5];
const DOOR: f32 = 4.1;
const FOOT: [f32; 2] = [11.1, 1.2];
/// On the tenth step.
const STEP: [f32; 2] = [11.1, 4.375];
const STEP_HIGH: f32 = 1.75;

/// How high the step under this Y of the stair is: nineteen steps from Y 2
/// on, each 0.25 deep and 0.175 high. 0 in front of it.
fn step_under(y: f32) -> f32 {
    0.175 * (((y - 2.) / 0.25).floor() + 1.).clamp(0., 19.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Put,
    Go([f32; 2]),
    Look(u8),
    Home,
}

/// What happens when (ms after the walk begins).
const WAY: [(u64, Act); 12] = [
    (0, Act::Put),
    (1_500, Act::Look(1)),
    (1_500, Act::Go(BEHIND)),
    (5_000, Act::Look(2)),
    (5_000, Act::Go(BEFORE)),
    (8_000, Act::Go(PASSED)),
    (13_500, Act::Look(3)),
    (13_500, Act::Go(FOOT)),
    (16_500, Act::Go(STEP)),
    (21_000, Act::Look(4)),
    (21_000, Act::Home),
    (22_500, Act::Look(5)),
];
/// When the first of them comes (ms after the checks of the house): after the
/// fourth picture, so that the player stands at the wall in the fifth.
pub(super) const WALK: u64 = 38_100;

/// The player on the floor.
#[derive(Debug)]
pub(super) struct Walk {
    began: u64,
    next: usize,
    /// Where they were before, and their heading.
    home: Spot,
    away: bool,
    /// Where they were last, in the made-up house.
    last: Option<[f32; 3]>,
    /// Where on Y they went through the wall with the inner door.
    door: Option<f32>,
    pub failed: u32,
}

fn off(at: [f32; 3], to: [f32; 2]) -> f32 {
    (at[0] - to[0]).hypot(at[1] - to[1])
}

impl Walk {
    /// None if there is no player.
    pub(super) fn begin(scene: &impl Scene, now: u64) -> Option<Self> {
        Some(Self {
            began: now,
            next: 0,
            home: scene.player()?,
            away: false,
            last: None,
            door: None,
            failed: 0,
        })
    }

    /// Whether the whole way is over, with the look at home.
    pub(super) fn done(&self) -> bool {
        self.next >= WAY.len()
    }

    /// Back to where they came from. Also when the test has to end early.
    pub(super) fn home(&mut self, scene: &mut impl Scene) {
        if std::mem::take(&mut self.away) {
            let Spot {
                at: [x, y, z],
                heading,
            } = self.home;
            // Their place is above the ground, and the title adds that.
            let at = [x, y, z - STANDS + 0.05];
            scene.put(Spot { at, heading });
        }
    }

    /// Gives lines for the log.
    pub(super) fn step(&mut self, scene: &mut impl Scene, frame: &Frame, now: u64) -> Vec<String> {
        let mut lines = Vec::new();
        let at = scene.player().map(|p| frame.local(p.at));
        if let (Some(a), Some(b)) = (self.last, at)
            && (a[0] < DOOR) != (b[0] < DOOR)
        {
            let t = (DOOR - a[0]) / (b[0] - a[0]);
            self.door = Some(a[1] + t * (b[1] - a[1]));
        }
        self.last = at;
        while let Some((_, act)) = WAY.get(self.next).filter(|w| now >= self.began + w.0) {
            self.next += 1;
            match *act {
                Act::Put => {
                    let [x, y] = START;
                    self.away = true;
                    scene.put(frame.spot([x, y, 0.05], 0.));
                }
                Act::Go(to) => {
                    let high = if to == STEP { STEP_HIGH } else { 0. };
                    scene.go(frame.world([to[0], to[1], high + STANDS]));
                }
                Act::Home => self.home(scene),
                Act::Look(step) => {
                    let Some(at) = at else {
                        self.failed += 1;
                        lines.push(format!("W{step} FAILED: no player"));
                        continue;
                    };
                    let (good, line) = self.look(step, at, frame);
                    let z = at[2] + frame.corner[2];
                    let end = if good { "passed" } else { "FAILED" };
                    lines.push(format!(
                        "W{step} {end}: at {at:.2?} in the house, world z {z:.2}; {line}"
                    ));
                    if good {
                        continue;
                    }
                    self.failed += 1;
                    if step == 1 {
                        lines.push("W2 to W4 are left out, the player goes home".into());
                        self.home(scene);
                        // Only the look at home is left.
                        self.next = WAY.len() - 1;
                        self.began = now - WAY[self.next - 1].0;
                    }
                }
            }
        }
        lines
    }

    fn look(&self, step: u8, at: [f32; 3], frame: &Frame) -> (bool, String) {
        let level = |high: f32, more: f32| (at[2] - high - STANDS).abs() <= more;
        match step {
            1 => (level(0., 0.1), "stands on the floor".into()),
            2 => (
                (0.45..=0.95).contains(&at[0]) && level(0., 0.1),
                format!("sent to {BEHIND:?}, the wall begins at x 0.3"),
            ),
            3 => (
                self.door.is_some_and(|y| (2. ..=3.).contains(&y))
                    && off(at, PASSED) <= 0.6
                    && level(0., 0.1),
                format!(
                    "sent to {PASSED:?}, through the wall at y {:.2?}, its door goes from 2 to 3",
                    self.door
                ),
            ),
            // They go on for about 0.5 m, so they may be some steps higher.
            4 => {
                let under = step_under(at[1]);
                (
                    (at[0] - STEP[0]).abs() <= 0.5 && level(under, 0.2) && under > STEP_HIGH - 0.01,
                    format!(
                        "sent to {STEP:?}, the step under them is {under:.2} m high, at least {STEP_HIGH} is wanted"
                    ),
                )
            }
            _ => {
                let home = frame.local(self.home.at);
                let far = off(at, [home[0], home[1]]);
                (
                    far <= 1. && (at[2] - home[2]).abs() <= 1.,
                    format!("{far:.2} m from where they were before"),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_one_storey_with_a_ceiling_and_four_looks() {
        let s = storey().unwrap();
        let looks: Vec<_> = s.meshes.iter().map(|m| m.0).collect();
        let wanted = [Look::Pale, Look::Grey, Look::Walnut, Look::Plaster];
        assert_eq!(looks, wanted);
        let end = |i: usize| [s.origin[i] + s.min[i], s.origin[i] + s.max[i]];
        // The hand rail goes up through the hole in the ceiling.
        let [x, y, [low, high]] = [0, 1, 2].map(end);
        assert_eq!((x, y, low), ([0., 12.], [0., 8.], UNDER));
        assert!((high - 4.154).abs() < 1e-3, "{high}");
        assert!(s.obstacles.iter().all(|o| o.axes == mesh::SQUARE));
        assert_eq!(s.obstacles.len(), 45);
    }

    /// The boxes that stop the player are where the rays look for them, and
    /// nothing stock hangs before a ray.
    #[test]
    fn the_rays_end_at_the_boxes_of_the_floor() {
        let s = storey().unwrap();
        for (what, from, to, end) in RAYS {
            let mut first = 1f32;
            for o in &s.obstacles {
                let (mut a, mut b) = (0f32, 1f32);
                for i in 0..3 {
                    let middle = s.origin[i] + o.middle[i];
                    let (lo, hi) = (middle - o.half[i], middle + o.half[i]);
                    let d = to[i] - from[i];
                    if d == 0. {
                        if from[i] <= lo || from[i] >= hi {
                            b = -1.;
                        }
                        continue;
                    }
                    let (p, q) = ((lo - from[i]) / d, (hi - from[i]) / d);
                    a = a.max(p.min(q));
                    b = b.min(p.max(q));
                }
                if a < b {
                    first = first.min(a);
                }
            }
            match end {
                None => assert_eq!(first, 1., "{what}"),
                Some(end) => {
                    for i in 0..3 {
                        let met = from[i] + first * (to[i] - from[i]);
                        // A box stays 2 mm behind an upright face.
                        assert!((met - end[i]).abs() < 3e-3, "{what}: {met} {end:?}");
                    }
                }
            }
            for (name, at, _) in BESIDE {
                // None of the stock things is wider than that.
                let far = off(at, [from[0], from[1]]).min(off(at, [to[0], to[1]]));
                assert!(far > 1.3, "{what} {name}");
            }
        }
    }

    /// The fourth look at the player goes by the step under them, but not by
    /// one that is lower than wanted.
    #[test]
    fn the_player_has_to_be_up_on_the_stair() {
        let frame = Frame {
            corner: [0.; 3],
            heading: 0.,
            axes: [[1., 0.], [0., 1.]],
        };
        let walk = Walk {
            began: 0,
            next: 0,
            home: frame.spot([0.; 3], 0.),
            away: false,
            last: None,
            door: None,
            failed: 0,
        };
        let steps: Vec<_> = mesh::sample()
            .into_iter()
            .filter(|s| s.floor == 0 && s.skins == [s.skins[0]; 6] && s.stops)
            .collect();
        assert_eq!(steps.len(), 19);
        for s in steps {
            let top = s.middle[2] + s.half[2];
            assert!((step_under(s.middle[1]) - top).abs() < 1e-4, "{s:?}");
        }
        assert_eq!([step_under(1.9), step_under(1.)], [0.; 2]);
        for (y, feet, good) in [
            // As in the run of 22 December, 21:57.
            (4.86, 2.11, true),
            (4.375, 1.75, true),
            (4.375, 1.5, false),
            (4.2, 1.575, false),
            (1.2, 0., false),
            (4.86, 0., false),
            (4.86, 3.5, false),
        ] {
            let at = [11.02, y, feet + STANDS];
            let (found, line) = walk.look(4, at, &frame);
            assert_eq!(found, good, "{y} {feet}: {line}");
        }
        assert!(!walk.look(4, [9.5, 4.86, 2.1 + STANDS], &frame).0);
    }

    #[test]
    fn the_way_is_in_order_and_ends_at_home() {
        assert!(WAY.windows(2).all(|w| w[0].0 <= w[1].0));
        let looks: Vec<_> = WAY
            .iter()
            .filter_map(|w| match w.1 {
                Act::Look(n) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(looks, [1, 2, 3, 4, 5]);
        assert_eq!(WAY[WAY.len() - 2].1, Act::Home);
    }
}
