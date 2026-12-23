//! Looks at a finished house from every side before any of it is spawned. A
//! house with an open room, a bare panel outside or a deck in the air is
//! refused whole. Works on the boxes of the visible pieces. No game calls.
use super::super::Role;
use super::super::mansionplan::Rect;
use super::{
    Extra, Plan, WALL_HEIGHT, choice::Side, facade, finish, floor, jamb, mm3, sheet, site, tread,
};

type Box3 = [[f32; 3]; 2];

/// What the look around the house found.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Sound {
    /// Points inside with a finished ceiling over them, and all points.
    pub roofed: [usize; 2],
    /// Lines of sight from outside which end on a bare panel, and all lines.
    pub bare: [usize; 2],
    /// Points along the edges of the lowest decks with stone down to the
    /// ground, and all points.
    pub grounded: [usize; 2],
    /// Share of glass by floor, in the order of `Side::ALL`.
    pub glass: Vec<[f32; 4]>,
    /// Lines of sight across the rooms which end on a bare panel, and all.
    pub inside: [usize; 2],
    /// Joints and open lines in the walls which daylight or the next room
    /// shows through, and the places looked at.
    pub joints: [usize; 2],
    /// The first of them.
    leak: Option<[f32; 3]>,
    /// Where the first fault was seen, in house metres.
    at: Option<[f32; 3]>,
    /// The first raw face seen from inside.
    raw: Option<[f32; 3]>,
}

/// Is this one of the partitions a house is made of, not a finish on it?
fn panel(p: &Extra) -> bool {
    p.role == Role::Structure
        || p.model == mm3(floor::MODEL)
        || [
            "prefab_am_wall_partition_04a",
            "prefab_am_wall_partition_03d",
            "prefab_am_wall_partition_03a",
            "prefab_am_wall_partition_02a",
            "prop_am_wall_partition_01a",
        ]
        .iter()
        .any(|n| p.model == mm3(n))
}

/// Where the finished side of a leaf or a marble slab looks. The back of a
/// grey leaf is not drawn (HomeScout 20261222-031305-329). The back of a slab
/// is black with rods in it (HomeScout 20261222-000753-174).
fn faces(p: &Extra) -> Option<[f32; 3]> {
    let normal = if p.model == mm3(jamb::MODEL) {
        [0., -1., 0.]
    } else if let Some(stone) = sheet::Stone::ALL
        .into_iter()
        .find(|s| !s.two_sided() && p.model == mm3(s.model()))
    {
        stone.normal()
    } else if [finish::MODEL, tread::MODEL]
        .iter()
        .any(|n| p.model == mm3(n))
    {
        [1., 0., 0.]
    } else {
        return None;
    };
    Some(site::turned(normal, &super::explicit(p)))
}

struct Piece {
    at: Box3,
    glass: bool,
    bare: bool,
    faces: Option<[f32; 3]>,
    /// The open line of a leaf: its axis, its place on it and half its width.
    line: Option<(usize, f32, f32)>,
}

struct Scene {
    pieces: Vec<Piece>,
}

/// The first thing on a line of sight.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    Nothing,
    Bare,
    /// The raw back of a stone leaf or a marble slab.
    Back,
    Glass,
    Finished,
}

impl Scene {
    fn new(pieces: &[Extra], hidden: &[Extra]) -> Self {
        let shown = pieces.iter().filter(|p| !hidden.contains(p));
        let pieces = shown.filter_map(|p| {
            // The ramp inside the entrance steps slopes and has no true box.
            let e = super::explicit(p);
            if [e.tilt, e.pitch].iter().any(|a| a.rem_euclid(90.) != 0.) {
                return None;
            }
            let (glass, at) = facade::bounds(p)?;
            let at = sheet::slender(p.model, at);
            Some(Piece {
                at,
                glass,
                bare: panel(p),
                faces: faces(p),
                line: sheet::open_line(&e).map(|(at, across, half)| {
                    let axis = (0..3).find(|&i| across[i].abs() > 0.5).unwrap_or(2);
                    (axis, at[axis], half)
                }),
            })
        });
        Self {
            pieces: pieces.collect(),
        }
    }

    /// Slits in a wall along `axis` on the line `at`, seen from straight
    /// ahead on the side of `sign`. Returns the places looked at and those
    /// which are open.
    ///
    /// Every leaf has an open line, and from behind none of it can be seen.
    /// Daylight fell through the line of the inner leaf in the dining room of
    /// HomeScout 20261222-012519-057, although the outer leaf was closed there.
    fn slits(
        &self,
        (axis, at, along): (usize, f32, [f32; 2]),
        up: [f32; 2],
        sign: f32,
    ) -> (usize, Vec<[f32; 3]>) {
        /// Half the depth of a wall with the stone on both sides.
        const DEEP: f32 = 0.20;
        const STEP: f32 = 0.005;
        /// A wider opening is a door or a window.
        const SLIT: f32 = 0.25;
        let near: Vec<&Piece> = self
            .pieces
            .iter()
            .filter(|p| {
                let b = p.at;
                b[0][1 - axis] < at + DEEP
                    && b[1][1 - axis] > at - DEEP
                    && b[1][2] > up[0]
                    && b[0][2] < up[1]
                    && b[1][axis] > along[0]
                    && b[0][axis] < along[1]
                    && (p.line.is_none() || p.faces.is_none_or(|n| n[1 - axis] * sign > -0.5))
            })
            .collect();
        let shut = |x: f32, z: f32| {
            near.iter().any(|p| {
                let b = p.at;
                let v = [x, z];
                let on = [axis, 2]
                    .iter()
                    .zip(v)
                    .all(|(&i, v)| b[0][i] <= v && v <= b[1][i]);
                on && !p.line.is_some_and(|(i, line, half)| {
                    let v = if i == axis {
                        x
                    } else if i == 2 {
                        z
                    } else {
                        return false;
                    };
                    (v - line).abs() < half
                })
            })
        };
        let (mut looked, mut open) = (0, Vec::new());
        let ranges = [along, up];
        for way in 0..2 {
            let [lo, hi] = ranges[way];
            let [a, b] = ranges[1 - way];
            let n = ((hi - lo) / STEP) as usize;
            for other in points(a, b, 0.6) {
                looked += 1;
                let mut from: Option<f32> = None;
                for i in 0..=n {
                    let v = lo + i as f32 * STEP;
                    let closed = if way == 0 {
                        shut(v, other)
                    } else {
                        shut(other, v)
                    };
                    match (closed, from) {
                        (false, None) => from = Some(v),
                        (true, Some(start)) => {
                            if v - start < SLIT && (i > 0 && start > lo) {
                                let mid = (start + v) * 0.5;
                                let mut p = [0.; 3];
                                let [x, z] = if way == 0 { [mid, other] } else { [other, mid] };
                                p[axis] = x;
                                p[1 - axis] = at;
                                p[2] = z;
                                open.push(p);
                            }
                            from = None;
                        }
                        _ => {}
                    }
                }
            }
        }
        (looked, open)
    }

    /// From a point along an axis. Returns the distance as well.
    fn look(&self, from: [f32; 3], axis: usize, sign: f32) -> (Seen, f32) {
        let (seen, d, _) = self.piece(from, axis, sign);
        (seen, d)
    }

    /// The same, without the raw edge of a leaf or a slab which shows as an
    /// upright line of less than 3 cm beside its neighbour, and without the
    /// level joints of a deck edge.
    fn wide(&self, from: [f32; 3], axis: usize, sign: f32) -> (Seen, f32) {
        let (seen, d) = self.look(from, axis, sign);
        let beside = |by: f32| {
            let mut from = from;
            from[1 - axis] += by;
            self.look(from, axis, sign).0 == Seen::Back
        };
        let above = |by: f32| {
            let mut from = from;
            from[2] += by;
            self.look(from, axis, sign).0 == Seen::Bare
        };
        const JOINT: f32 = super::envelope::BAND_JOINT + 0.0005;
        let line = match seen {
            Seen::Back => !beside(0.03) && !beside(-0.03),
            Seen::Bare => !above(JOINT) && !above(-JOINT),
            _ => false,
        };
        if line { (Seen::Finished, d) } else { (seen, d) }
    }

    /// The same with the height of what was seen.
    fn piece(&self, from: [f32; 3], axis: usize, sign: f32) -> (Seen, f32, f32) {
        let mut best = (Seen::Nothing, f32::INFINITY, 0.);
        for q in &self.pieces {
            let b = q.at;
            let across = (0..3)
                .filter(|i| *i != axis)
                .all(|i| b[0][i] <= from[i] && from[i] <= b[1][i]);
            if !across {
                continue;
            }
            let near = if sign > 0. { b[0][axis] } else { b[1][axis] };
            let far = if sign > 0. { b[1][axis] } else { b[0][axis] };
            if (far - from[axis]) * sign < 0. {
                continue;
            }
            let d = ((near - from[axis]) * sign).max(0.);
            if d < best.1 {
                // Of two slabs back to back one stands out by a hair.
                let behind = q.faces.is_some_and(|n| n[axis] * sign > 0.5)
                    && !self.pieces.iter().any(|r| {
                        let near = if sign > 0. {
                            r.at[0][axis]
                        } else {
                            r.at[1][axis]
                        };
                        r.faces.is_some_and(|n| n[axis] * sign < -0.5)
                            && (near - from[axis]) * sign > 0.
                            && (near - from[axis]) * sign < d + 0.02
                            && (0..3).filter(|i| *i != axis).all(|i| {
                                r.at[0][i] - 0.003 <= from[i] && from[i] <= r.at[1][i] + 0.003
                            })
                    });
                let seen = match (q.bare, behind, q.glass) {
                    (true, ..) => Seen::Bare,
                    (_, true, _) => Seen::Back,
                    (.., true) => Seen::Glass,
                    _ => Seen::Finished,
                };
                best = (seen, d, b[1][2] - b[0][2]);
            }
        }
        best
    }
}

/// Heights between every two level edges of the pieces, so that no open line
/// is missed, and a grid in between.
fn heights(pieces: &[Piece], lo: f32, hi: f32) -> Vec<f32> {
    let mut edges: Vec<f32> = pieces.iter().flat_map(|p| p.at.map(|c| c[2])).collect();
    edges.retain(|z| (lo..hi).contains(z));
    edges.extend([lo, hi]);
    edges.sort_by(f32::total_cmp);
    edges.dedup_by(|a, b| *a - *b < 0.015);
    let between = edges.windows(2);
    between.flat_map(|e| points(e[0], e[1], 0.4)).collect()
}

/// Points at most `step` apart over a range, away from its ends.
fn points(lo: f32, hi: f32, step: f32) -> impl Iterator<Item = f32> {
    let n = ((hi - lo) / step).ceil().max(1.) as usize;
    (0..n).map(move |i| lo + (hi - lo) * (i as f32 + 0.5) / n as f32)
}

/// `open` are the openings over the stairs by the floor under them, where
/// nothing closes the ceiling. `tanks` are the wall tanks by floor and room
/// with the ground they cover. `apron` is the space before the garage which the
/// slope of its drive closes. The slope itself has no true box.
pub(super) fn look(
    plans: &[Plan],
    pieces: &[Extra],
    hidden: &[Extra],
    open: &[(usize, Rect)],
    drop: f32,
    tanks: &[(usize, usize, Rect)],
    apron: Option<Box3>,
) -> Sound {
    let mut out = Sound::default();
    let Some(ground) = plans.first() else {
        return out;
    };
    let mut scene = Scene::new(pieces, hidden);
    let boxes = tanks.iter().map(|&(level, _, at)| {
        let base = level as f32 * WALL_HEIGHT;
        let up = |z: f32, [x, y]: [f32; 2]| [x, y, base + z];
        [up(0., at.min), up(WALL_HEIGHT - 0.5, at.max)]
    });
    scene.pieces.extend(boxes.chain(apron).map(|at| Piece {
        at,
        glass: false,
        bare: false,
        faces: None,
        line: None,
    }));
    let garage = ground.garage.floor;
    for (level, plan) in plans.iter().enumerate() {
        let base = level as f32 * WALL_HEIGHT;
        let mut areas: Vec<Rect> = plan.rooms.iter().map(|r| r.floor).collect();
        areas.push(plan.house);
        areas.extend((level == 0 && !ground.garage.bays.is_empty()).then_some(garage));
        for a in areas {
            for x in points(a.min[0], a.max[0], 0.7) {
                for y in points(a.min[1], a.max[1], 0.7) {
                    let stairs = open.iter().any(|(l, r)| {
                        *l == level
                            && (r.min[0]..r.max[0]).contains(&x)
                            && (r.min[1]..r.max[1]).contains(&y)
                    });
                    if stairs {
                        continue;
                    }
                    let from = [x, y, base + 2.6];
                    let (seen, d) = scene.look(from, 2, 1.);
                    if d < 0.3 {
                        // Inside a wall.
                        continue;
                    }
                    out.roofed[1] += 1;
                    if seen == Seen::Finished && d < 1.2 {
                        out.roofed[0] += 1;
                    } else {
                        out.at.get_or_insert(from);
                    }
                }
            }
        }
        // Across every room and hall, from places a player can stand at.
        for x in points(plan.house.min[0], plan.house.max[0], 0.9) {
            for y in points(plan.house.min[1], plan.house.max[1], 0.9) {
                for z in [0.4, 1.5, 3.2] {
                    let from = [x, y, base + z];
                    let ways = [(0, -1.), (0, 1.), (1, -1.), (1, 1.)];
                    let seen = ways.map(|(i, sign)| scene.wide(from, i, sign));
                    if seen.iter().any(|s| s.1 < 0.25) {
                        // In a wall or right at one.
                        continue;
                    }
                    for (way, (seen, d)) in ways.into_iter().zip(seen) {
                        let mut at = from;
                        at[way.0] += way.1 * d;
                        out.inside[1] += 1;
                        // Only furniture is this low. The doors of the
                        // garage have no back, so a bay looks open from here.
                        let bay = seen == Seen::Back
                            && (0..2).all(|i| {
                                garage.min[i] - 0.3 < at[i] && at[i] < garage.max[i] + 0.3
                            });
                        let raw = matches!(seen, Seen::Bare | Seen::Back) && !bay;
                        if raw && scene.piece(from, way.0, way.1).2 > 1. {
                            out.inside[0] += 1;
                            out.raw.get_or_insert(at);
                        }
                    }
                }
            }
        }
        out.glass.push(
            Side::ALL.map(|side| facade::visible_glass(pieces, hidden, plan.house, side, level)),
        );
    }

    // Along every wall, for lines of light.
    for (level, plan) in plans.iter().enumerate() {
        let base = level as f32 * WALL_HEIGHT;
        let mut walls: Vec<(usize, f32, [f32; 2])> = Vec::new();
        for r in std::iter::once(plan.house).chain(plan.rooms.iter().map(|r| r.floor)) {
            for axis in 0..2 {
                for at in [r.min[1 - axis], r.max[1 - axis]] {
                    let wall = (axis, at, [r.min[axis] + 0.2, r.max[axis] - 0.2]);
                    if !walls.contains(&wall) {
                        walls.push(wall);
                    }
                }
            }
        }
        for (axis, at, along) in walls {
            for sign in [-1., 1.] {
                let (looked, open) =
                    scene.slits((axis, at, along), [base + 0.05, base + 3.3], sign);
                out.joints[0] += open.len();
                out.joints[1] += looked;
                out.leak = out.leak.or(open.first().copied());
            }
        }
    }

    // From outside, level with every part of the house and the garage, and
    // from above.
    let whole = Rect {
        min: std::array::from_fn(|i| ground.house.min[i].min(garage.min[i])),
        max: std::array::from_fn(|i| ground.house.max[i].max(garage.max[i])),
    };
    let top = plans.len() as f32 * WALL_HEIGHT + 0.6;
    let levels = heights(&scene.pieces, -drop.min(3.), top);
    for axis in 0..2 {
        let i = 1 - axis;
        for sign in [-1., 1.] {
            for u in points(whole.min[i] - 1.5, whole.max[i] + 1.5, 0.23) {
                for &z in &levels {
                    let mut from = [0., 0., z];
                    from[i] = u;
                    from[axis] = if sign > 0. {
                        whole.min[axis] - 8.
                    } else {
                        whole.max[axis] + 8.
                    };
                    let (seen, d) = scene.wide(from, axis, sign);
                    from[axis] += sign * d;
                    out.outside(seen, from);
                }
            }
        }
    }
    for x in points(whole.min[0] - 1.5, whole.max[0] + 1.5, 0.31) {
        for y in points(whole.min[1] - 1.5, whole.max[1] + 1.5, 0.31) {
            let (mut seen, d) = scene.look([x, y, top + 4.], 2, -1.);
            if seen == Seen::Back {
                // The stone under an eave is a hand's breadth wider than the
                // stone on it.
                let near = |i: usize| {
                    let [u, v] = [[1., 0.], [0., 1.], [0.7, 0.7], [0.7, -0.7]][i / 2];
                    let by = if i % 2 == 0 { 0.3 } else { -0.3 };
                    let from = [x + by * u, y + by * v, top + 4.];
                    scene.look(from, 2, -1.).0 == Seen::Finished
                };
                if (0..8).any(near) {
                    seen = Seen::Finished;
                }
            }
            out.outside(seen, [x, y, top + 4. - d]);
        }
    }

    // Down from the decks, the stone around them has to reach the ground.
    for a in [ground.house, garage] {
        for axis in 0..2 {
            let i = 1 - axis;
            for sign in [-1., 1.] {
                for u in points(a.min[i], a.max[i], 0.5) {
                    for z in [-0.15, -(drop - 0.1).max(0.16)] {
                        let mut from = [0., 0., z];
                        from[i] = u;
                        from[axis] = if sign > 0. {
                            whole.min[axis] - 8.
                        } else {
                            whole.max[axis] + 8.
                        };
                        out.grounded[1] += 1;
                        let (seen, _) = scene.look(from, axis, sign);
                        if seen == Seen::Finished {
                            out.grounded[0] += 1;
                        } else {
                            out.at.get_or_insert(from);
                        }
                    }
                }
            }
        }
    }
    out
}

impl Sound {
    fn outside(&mut self, seen: Seen, at: [f32; 3]) {
        self.bare[1] += 1;
        if matches!(seen, Seen::Bare | Seen::Back) {
            self.bare[0] += 1;
            self.at.get_or_insert(at);
        }
    }

    /// Why this house must not go up, if anything.
    pub fn fault(&self) -> Option<String> {
        let [x, y, z] = self.at.or(self.raw).or(self.leak)?;
        self.reason()
            .map(|why| format!("{why}, first at {x:.1} {y:.1} {z:.1}"))
    }

    fn reason(&self) -> Option<String> {
        let [roofed, points] = self.roofed;
        if roofed < points {
            let open = points - roofed;
            return Some(format!("{open} of {points} points inside have no ceiling"));
        }
        if self.bare[0] > 0 {
            return Some(format!("{} bare panels show outside", self.bare[0]));
        }
        let [closed, all] = self.grounded;
        if closed < all {
            return Some(format!("{} gaps in the base", all - closed));
        }
        if self.inside[0] > 0 {
            return Some(format!("{} bare panels show inside", self.inside[0]));
        }
        if self.joints[0] > 0 {
            return Some(format!("{} joints let light through", self.joints[0]));
        }
        None
    }

    /// The least glass on a street or garden front, any floor, in percent.
    fn fronts(&self) -> f32 {
        let fronts = self.glass.iter().flat_map(|g| &g[..2]);
        fronts.copied().fold(1., f32::min) * 100.
    }

    pub fn line(&self) -> String {
        format!(
            "ceiling over {} of {} points, {} of {} lines from outside end on a bare panel, base closed at {} of {} points, at least {:.0} % glass to the street and the garden, {} of {} lines inside end on a bare panel, light through {} of {} joints",
            self.roofed[0],
            self.roofed[1],
            self.bare[0],
            self.bare[1],
            self.grounded[0],
            self.grounded[1],
            self.fronts(),
            self.inside[0],
            self.inside[1],
            self.joints[0],
            self.joints[1]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::house::{
        Choices, House, resolve, standing,
        tests::{GAME, control},
    };
    use super::super::sheet;
    use super::super::site::Site;
    use super::*;

    fn built() -> House {
        resolve(&control(), Default::default(), Site::SURVEY, GAME).unwrap()
    }

    fn again(h: &House, keep: impl Fn(&Extra, &Box3) -> bool) -> Sound {
        let hidden: Vec<_> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
        let left: Vec<_> = h
            .shell
            .pieces
            .iter()
            .filter(|p| facade::bounds(p).is_none_or(|(_, b)| keep(p, &b)))
            .copied()
            .collect();
        let hidden = [hidden, h.shell.climb.hidden.clone()].concat();
        look(
            &h.plans,
            &left,
            &hidden,
            &h.shell.climb.openings(),
            h.shell.drop,
            &standing(&h.shell, &h.plans),
            h.shell.drive.as_ref().map(|d| d.closed()),
        )
    }

    #[test]
    fn a_house_without_its_roof_or_one_face_is_refused() {
        let h = built();
        assert_eq!(again(&h, |_, _| true).fault(), None);
        // No ceiling, as the compact and the wide house went up at dd0ea45.
        // The box of a blind as long as this house, 28 m, hangs 0.125 m under
        // the ceiling at 7.505 m.
        let open = again(&h, |_, b| b[0][2] < 7.35).fault().unwrap();
        assert!(open.contains("points inside have no ceiling"), "{open}");
        // Nothing between the edges of a floor and the ceiling under it, as at
        // 57bf81f. The steel of the deck shows.
        // Around the stairs this edge is of walnut.
        let between = |b: &Box3| b[0][2] > 3.5 && b[0][2] < 4.;
        let edge = |p: &Extra| [sheet::PLASTER, sheet::WALNUT].map(mm3).contains(&p.model);
        let bare = again(&h, |p, b| !edge(p) || !between(b)).fault().unwrap();
        assert!(bare.contains("bare panels show outside"), "{bare}");
        // A deck in the air.
        let up = again(&h, |_, b| b[0][2] > -2.).fault().unwrap();
        assert!(
            up.contains("outside") || up.contains("gaps in the base"),
            "{up}"
        );
    }

    #[test]
    fn a_wall_of_one_grey_leaf_is_open_from_behind() {
        use super::super::choice::{Exterior, Style};
        let choices = Choices {
            exterior: Exterior::styled(Style::DarkClub),
            ..Choices::default()
        };
        let h = resolve(&control(), choices, Site::SURVEY, GAME).unwrap();
        let house = h.plans[0].house;
        // The walls between two rooms in one leaf.
        let single = |p: &Extra| {
            let (_, [a, b]) = facade::bounds(p)?;
            let thin = (0..2).find(|&i| b[i] - a[i] < 0.12)?;
            let inner = (0..2).all(|i| a[i] > house.min[i] - 0.4 && b[i] < house.max[i] + 0.4);
            let deep = a[thin] - house.min[thin] > 0.5 && house.max[thin] - b[thin] > 0.5;
            let wall = p.model == mm3(sheet::WALNUT) && b[2] - a[2] > 1.5 && inner && deep;
            wall.then(|| {
                let mid: [f32; 3] = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
                (mid, if thin == 0 { 0. } else { 90. }, b[2] - a[2])
            })
        };
        let hidden: Vec<_> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
        let hidden = [hidden, h.shell.climb.hidden.clone()].concat();
        let open = |stone: sheet::Stone| {
            let mut walls = 0;
            let pieces: Vec<_> = h
                .shell
                .pieces
                .iter()
                .map(|p| match single(p) {
                    Some((mid, yaw, high)) => {
                        walls += 1;
                        let k = high / stone.size()[0];
                        sheet::leaf(stone, mid, sheet::Look::Side(yaw), false, k)
                    }
                    None => *p,
                })
                .collect();
            assert!(walls > 1, "{walls}");
            let tanks = standing(&h.shell, &h.plans);
            let open = h.shell.climb.openings();
            look(
                &h.plans,
                &pieces,
                &hidden,
                &open,
                h.shell.drop,
                &tanks,
                None,
            )
            .inside[0]
        };
        assert_eq!(open(sheet::Stone::Pale), 0);
        assert!(open(sheet::Stone::Grey) > 20);
    }

    #[test]
    fn every_partition_model_counts_as_bare_and_stone_does_not() {
        let deck = sheet::deck([0., 0.], false, 0., 1.);
        let stone = sheet::leaf(
            sheet::Stone::Pale,
            [0.; 3],
            sheet::Look::Side(0.),
            false,
            1.,
        );
        assert!(panel(&deck));
        assert!(!panel(&stone));
        assert_eq!(stone.model, mm3(sheet::PALE));
    }
}
